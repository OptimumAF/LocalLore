import {
    refreshImportedResponses,
    refreshRestoredReaderPreferences,
} from "./desktop-preferences";
import {
    archiveErrors,
    archiveBinding,
    decodeArchiveCompletion,
    decodePreview,
    decodeStatus,
} from "./archive-model";
import type {
    ArchiveCommand,
    ArchiveResult,
    ArchiveStatus,
    PreviewToken,
} from "./archive-model";
import type { Scope } from "./model";
type Invoke = (
    name: string,
    args?: Record<string, unknown>,
) => Promise<unknown>;
type ExportBasis = { session: string; scope: Scope; expectedRevision: number; editionStory?: string };
export class ArchiveController {
    private state = {
        shown: false,
        busy: false,
        consent: false,
        preview: null as PreviewToken | null,
        status: null as ArchiveStatus | null,
        result: null as ArchiveResult | null,
        error: null as string | null,
        notice: "",
        restoreNeedsReopen: false,
    };
    private listeners = new Set<() => void>();
    private epoch = 0;
    private context = "";
    private allowed = false;
    private exportAllowed = false;
    constructor(
        private invoke: Invoke,
        private refreshLibrary: () => Promise<unknown>,
    ) {}
    get = () => this.state;
    subscribe = (f: () => void) => {
        this.listeners.add(f);
        return () => {
            this.listeners.delete(f);
        };
    };
    matchesContext(context: string) {
        return this.context === context;
    }
    private patch(v: Partial<typeof this.state>) {
        this.state = { ...this.state, ...v };
        for (const f of this.listeners) f();
    }
    private discard(token: string) {
        void this.invoke("archive_discard", { token }).catch(() => {});
    }
    private invalidate() {
        const preview = this.state.preview,
            operation = this.state.status;
        this.epoch++;
        this.patch({
            shown: false,
            busy: false,
            preview: null,
            status: null,
            result: null,
            consent: false,
            error: null,
            notice: "",
            restoreNeedsReopen: false,
        });
        if (preview) this.discard(preview.token);
        if (operation?.running)
            void this.invoke("archive_cancel", {
                operationId: operation.operation_id,
            }).catch(() => {});
    }
    contextChanged(context: string, allowed: boolean, exportAllowed = allowed) {
        if (
            this.context === context &&
            this.allowed === allowed &&
            this.exportAllowed === exportAllowed
        )
            return;
        this.context = context;
        this.allowed = allowed;
        this.exportAllowed = exportAllowed;
        this.invalidate();
    }
    dispose() {
        this.allowed = false;
        this.invalidate();
    }
    show() {
        if (this.allowed) this.patch({ shown: true });
    }
    // A native commit can win a cancellation race. Keep polling until the
    // receipt has advanced the generation used by the next save.
    restoring = () => this.state.busy && !!this.state.preview?.restore_file_sha256;
    hide() {
        if (this.restoring()) return false;
        this.invalidate();
        return true;
    }
    consent(value: boolean) {
        this.patch({ consent: value });
    }
    private errorCode(e: unknown) {
        const n = e instanceof Error ? e.message : String(e);
        return archiveErrors.has(n) ? n : "Wire";
    }
    private async action(
        command: ArchiveCommand,
        basis?: ExportBasis,
        restoreRemoved = false,
    ) {
        if (
            !this.allowed ||
            this.state.busy ||
            (!this.exportAllowed && command.startsWith("archive_export"))
        )
            return;
        const isPreview = command.endsWith("preview"),
            preview = this.state.preview;
        if (!isPreview && (!preview || !this.state.consent)) return;
        const epoch = ++this.epoch;
        this.patch({
            busy: true,
            ...(isPreview ? { preview: null, consent: false } : {}),
            error: null,
            status: null,
            result: null,
            restoreNeedsReopen: false,
            notice: isPreview
                ? "Reading one private archive snapshot..."
                : "Explicit private transfer in progress. Native dialog cancellation uses its Cancel button.",
        });
        const completion = (status: ArchiveStatus) =>
            decodeArchiveCompletion(
                status,
                command,
                !isPreview && preview ? archiveBinding(preview) : undefined,
                basis
                    ? {
                          story: basis.scope.story,
                          branch: basis.scope.branch,
                          head: basis.expectedRevision,
                      }
                    : undefined,
            );
        const discardRetiredPreview = (status: ArchiveStatus) => {
            if (!status.result?.token) return;
            const { token } = completion(status);
            if (token && token !== this.state.preview?.token)
                this.discard(token);
        };
        try {
            if (isPreview && preview) this.discard(preview.token);
            if (epoch !== this.epoch) return;
            let status = decodeStatus(
                await this.invoke(
                    command,
                    isPreview
                        ? restoreRemoved
                            ? { restoreRemoved }
                            : (basis ?? {})
                        : {
                              token: preview!.token,
                              consent: true,
                              ...(preview!.restore_file_sha256
                                  ? {
                                        restoreFileSha256:
                                            preview!.restore_file_sha256,
                                    }
                                  : {}),
                          },
                ),
            );
            const operation = status.operation_id;
            if (epoch !== this.epoch) {
                if (status.running) {
                    if (this.state.status?.operation_id !== operation)
                        void this.invoke("archive_cancel", {
                            operationId: operation,
                        }).catch(() => {});
                } else discardRetiredPreview(status);
                return;
            }
            for (;;) {
                if (status.operation_id !== operation) throw Error("Wire");
                if (epoch !== this.epoch) {
                    discardRetiredPreview(status);
                    return;
                }
                if (!status.running) break;
                this.patch({ status });
                await new Promise((r) => setTimeout(r, 25));
                if (epoch !== this.epoch) return;
                status = decodeStatus(
                    await this.invoke("archive_status", {
                        operationId: operation,
                    }),
                );
            }
            if (status.error) {
                this.patch({ status });
                throw Error(status.error);
            }
            const result = completion(status);
            if (result.token && !!result.restore_file_sha256 !== restoreRemoved)
                throw Error("Wire");
            let wordingLoaded = true;
            if (result.status === "imported" && result.root) {
                try {
                    await refreshImportedResponses(result.root.story);
                } catch {
                    wordingLoaded = false;
                }
                if (epoch !== this.epoch) return;
            } else if (result.status === "restored") {
                try {
                    await refreshRestoredReaderPreferences(result.root!.story);
                } catch {
                    wordingLoaded = false;
                }
                if (epoch !== this.epoch) return;
            }
            if (result.token) {
                const p = decodePreview(result);
                this.patch({
                    status,
                    preview: p,
                    consent: false,
                    result: null,
                    error: null,
                    notice: "Review this exact captured snapshot before confirming. Preview expires ten minutes after creation.",
                });
            } else {
                this.patch({
                    status,
                    preview: null,
                    consent: false,
                    result,
                    restoreNeedsReopen:
                        result.status === "restored" && !wordingLoaded,
                    error:
                        result.status === "failed"
                            ? (result.error ?? "Wire")
                            : null,
                    notice:
                        result.status === "imported"
                            ? wordingLoaded
                                ? "Imported as a saved story. Open it to continue."
                                : "Adventure imported. Restart LocalLore to read its saved dialogue."
                            : result.status === "restored"
                              ? wordingLoaded
                                  ? "Original adventure restored. Open it from Library."
                                  : "Adventure restored. Close and reopen LocalLore to load its saved dialogue."
                              : result.status === "exported"
                                ? "Private playable archive published. This file preserves the captured history; later play does not update it."
                                : result.status === "cancelled"
                                  ? "Native file selection cancelled. No transfer occurred."
                                  : "Transfer failed. Check cleanup status; no automatic retry.",
                });
                if (
                    (result.status === "imported" ||
                        (result.status === "restored" && wordingLoaded)) &&
                    epoch === this.epoch
                ) {
                    // The native receipt confirms the commit, even when the
                    // Library cannot refresh its view of that saved adventure.
                    try {
                        await this.refreshLibrary();
                    } catch {
                        if (epoch !== this.epoch) return;
                        this.patch({
                            notice:
                                result.status === "restored"
                                    ? "Adventure restored. Library couldn't refresh. Open the restored adventure below or restart LocalLore to refresh the list."
                                    : wordingLoaded
                                      ? "Adventure imported. Library couldn't refresh. Open the imported story below or restart LocalLore to refresh the list."
                                      : "Adventure imported. Library couldn't refresh. Restart LocalLore to see the story and its saved dialogue.",
                        });
                    }
                }
            }
        } catch (e) {
            if (epoch === this.epoch)
                this.patch({
                    ...(isPreview ? {} : { preview: null, consent: false }),
                    error: this.errorCode(e),
                    notice: "No automatic retry. If acknowledgement was lost, check saved stories before trying this identity again.",
                });
        } finally {
            if (epoch === this.epoch) this.patch({ busy: false });
        }
    }
    previewExport(session: string, scope: Scope, expectedRevision: number, editionStory?: string) {
        return this.action("archive_export_preview", {
            session,
            scope: { ...scope },
            expectedRevision,
            ...(editionStory ? { editionStory } : {}),
        });
    }
    discardPreview() {
        if (this.state.busy || !this.state.preview) return;
        this.discard(this.state.preview.token);
        this.patch({ preview: null, consent: false, status: null, error: null, notice: "" });
    }
    previewImport(restoreRemoved = false) {
        return this.action("archive_import_preview", undefined, restoreRemoved);
    }
    confirm() {
        return this.action(
            this.state.preview?.kind === "export"
                ? "archive_export"
                : "archive_import",
        );
    }
    async cancel() {
        const s = this.state.status;
        if (!s?.running) return;
        const epoch = this.epoch;
        const ownsRunningStatus = () =>
            epoch === this.epoch &&
            this.state.status?.running &&
            this.state.status.operation_id === s.operation_id;
        try {
            const reply = decodeStatus(
                await this.invoke("archive_cancel", {
                    operationId: s.operation_id,
                }),
            );
            if (reply.operation_id !== s.operation_id) throw Error("Wire");
            if (reply.running && ownsRunningStatus())
                this.patch({
                    error: null,
                    notice: "Cancellation requested. A transaction that already committed wins; check the final result. Native picker dialogs must be cancelled in the dialog.",
                });
        } catch (e) {
            if (ownsRunningStatus())
                this.patch({
                    error: this.errorCode(e),
                    notice: "Cancellation could not be confirmed. Check the final transfer status before trying again.",
                });
        }
    }
}
