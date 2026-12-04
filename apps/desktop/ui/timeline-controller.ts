import { category, sameScope } from "./model";
import type { Gateway, Scope } from "./model";
import type { Controller } from "./controller";
import { contextIdentity, decodeBranchCatalog } from "./timeline-model";
import type {
    TimelineBranch,
    TimelineCatalog,
    TimelineContext,
} from "./timeline-model";
import { decodeRetirementPreview } from "./timeline-retirement-model";
import type { RetirementPreview } from "./timeline-retirement-model";

function retirementAnchor(context: TimelineContext) {
    return {
        session: context.session,
        scope: context.scope,
        revision: context.revision,
    };
}
function message(error: unknown) {
    return error instanceof Error ? error.message : String(error);
}

export interface TimelineState {
    shown: boolean;
    busy: boolean;
    status:
        | "idle"
        | "loading"
        | "ready"
        | "empty"
        | "unsupported"
        | "unavailable"
        | "resuming"
        | "error";
    catalog: TimelineCatalog | null;
    error: string | null;
    notice: string;
    retirement: RetirementPreview | null;
    retirementConsent: boolean;
}
export function timelineContext(
    c: Pick<Controller, "selected" | "get">,
): TimelineContext | null {
    const s = c.get(),
        selected = c.selected();
    if (
        s.playV2 &&
        (!selected ||
            !sameScope(s.playV2.scope, selected.scope) ||
            s.playV2.revision !== selected.revision)
    )
        return null;
    return selected && !s.disposed
        ? {
              session: selected.id,
              scope: { ...selected.scope },
              revision:
                  s.playV2?.revision ?? s.play?.revision ?? selected.revision,
              view: s.view,
              observer: s.observer,
              persistent: s.workspace?.persistent === true,
          }
        : null;
}
// Application adapter: use the existing resume/switch path, never a second session owner.
// A successful target snapshot wins over any unrelated preexisting visibleError.
export async function resumeTimeline(
    c: Pick<Controller, "resume" | "selected" | "get">,
    scope: Scope,
): Promise<void> {
    const oldError = c.get().visibleError;
    await c.resume(scope);
    const s = c.get(),
        selected = c.selected(),
        play = s.play ?? s.playV2;
    if (
        selected &&
        sameScope(selected.scope, scope) &&
        play &&
        sameScope(play.scope, scope) &&
        selected.revision === play.revision
    )
        return;
    throw Error(
        s.visibleError && s.visibleError !== oldError
            ? category(s.visibleError)
            : "NotReady",
    );
}
export class TimelineController {
    private state: TimelineState = {
        shown: false,
        busy: false,
        status: "idle",
        catalog: null,
        error: null,
        notice: "",
        retirement: null,
        retirementConsent: false,
    };
    private context: TimelineContext | null = null;
    private key = "none";
    private epoch = 0;
    private disposed = false;
    private listeners = new Set<() => void>();
    constructor(
        private gateway: Gateway,
        private selectScope: (scope: Scope) => Promise<void>,
        private retire?: (request: Record<string, unknown>) => Promise<unknown>,
        private refreshLibrary?: () => Promise<unknown>,
    ) {}
    get = () => this.state;
    subscribe = (listener: () => void) => {
        this.listeners.add(listener);
        return () => {
            this.listeners.delete(listener);
        };
    };
    private patch(value: Partial<TimelineState>) {
        this.state = { ...this.state, ...value };
        for (const listener of this.listeners) listener();
    }
    matchesContext(context: TimelineContext | null) {
        try {
            return !this.disposed && this.key === contextIdentity(context);
        } catch {
            return false;
        }
    }
    contextChanged(context: TimelineContext | null) {
        if (this.disposed) return;
        let key: string;
        try {
            key = contextIdentity(context);
        } catch {
            this.epoch++;
            this.context = null;
            this.cancelRetirement();
            this.key = "invalid";
            this.patch({
                shown: false,
                busy: false,
                status: "error",
                catalog: null,
                error: "Wire",
                notice: "",
            });
            return;
        }
        if (key === this.key) return;
        this.cancelRetirement();
        this.key = key;
        this.context = context
            ? Object.freeze({
                  ...context,
                  scope: Object.freeze({ ...context.scope }),
              })
            : null;
        this.epoch++;
        this.patch({
            shown: false,
            busy: false,
            status: "idle",
            catalog: null,
            error: null,
            notice: "",
        });
    }
    async show() {
        if (this.disposed) return;
        this.patch({ shown: true });
        await this.refresh();
    }
    hide() {
        this.epoch++;
        this.cancelRetirement();
        this.patch({
            shown: false,
            busy: false,
            status: "idle",
            catalog: null,
            error: null,
            notice: "",
        });
    }
    private live(epoch: number) {
        return !this.disposed && this.state.shown && epoch === this.epoch;
    }
    async refresh() {
        if (
            this.disposed ||
            !this.state.shown ||
            this.state.status === "resuming"
        )
            return;
        const epoch = ++this.epoch,
            context = this.context;
        this.cancelRetirement();
        this.patch({ catalog: null, error: null, notice: "", busy: false });
        if (!context) {
            this.patch({
                status: "unavailable",
                notice: "Open a saved story to browse its timelines.",
            });
            return;
        }
        if (!context.persistent) {
            this.patch({
                status: "unsupported",
                notice: "Saved timeline browsing is unavailable for this in-memory session.",
            });
            return;
        }
        this.patch({ status: "loading", busy: true });
        try {
            const value = await this.gateway.call({
                op: "branches",
                story: context.scope.story,
            });
            if (!this.live(epoch)) return;
            const catalog = decodeBranchCatalog(value, context.scope.story);
            this.patch({
                catalog,
                busy: false,
                status: catalog.branches.length ? "ready" : "empty",
                notice: catalog.branches.length
                    ? "Validated metadata snapshot. Resume opens the latest accepted head; it does not replay future parent or sibling choices."
                    : "No timelines were returned for this saved story.",
            });
        } catch (error) {
            if (!this.live(epoch)) return;
            const name = category(error);
            this.patch({
                busy: false,
                status: name === "Unsupported" ? "unsupported" : "error",
                error: name,
                notice: "No timeline was resumed.",
            });
        }
    }
    async select(branch: string) {
        if (
            this.disposed ||
            !this.state.shown ||
            this.state.busy ||
            !this.context ||
            !this.state.catalog
        )
            return;
        const row = this.state.catalog.branches.find(
            (r) => r.scope.branch === branch,
        );
        if (!row || row.retired) {
            this.patch({
                error: row ? "Closed" : "NotFound",
                notice: row
                    ? "Retired timelines are retained ancestry metadata only."
                    : "Refresh the catalog before choosing a timeline.",
            });
            return;
        }
        if (sameScope(row.scope, this.context.scope)) return;
        this.cancelRetirement();
        const epoch = ++this.epoch;
        this.patch({
            busy: true,
            status: "resuming",
            error: null,
            notice: "Resuming through the shared saved-history owner…",
        });
        try {
            await this.selectScope({ ...row.scope });
            if (this.live(epoch))
                this.patch({
                    busy: false,
                    status: "ready",
                    notice: "Selection completed in the play view.",
                });
        } catch (error) {
            if (this.live(epoch))
                this.patch({
                    busy: false,
                    status: "error",
                    error: category(error),
                    notice: "The timeline could not be resumed. The play view reports the active session.",
                });
        }
    }
    canRetire(row: TimelineBranch) {
        return (
            this.retire !== undefined &&
            this.context?.view === "lab" &&
            this.context.persistent &&
            this.state.catalog !== null &&
            !row.retired &&
            row.scope.branch !== this.state.catalog.root_branch &&
            !sameScope(row.scope, this.context.scope)
        );
    }
    private discardToken(token: string) {
        void this.retire?.({ op: "discard", token }).catch(() => {});
    }
    cancelRetirement() {
        const preview = this.state.retirement;
        if (!preview) return;
        this.discardToken(preview.token);
        this.patch({ retirement: null, retirementConsent: false });
    }
    setRetirementConsent(preview: RetirementPreview, consent: boolean) {
        if (preview === this.state.retirement && !this.state.busy)
            this.patch({ retirementConsent: consent });
    }
    async previewRetirement(branch: string) {
        const context = this.context,
            catalog = this.state.catalog,
            retire = this.retire;
        const row = catalog?.branches.find(
            (entry) => entry.scope.branch === branch,
        );
        if (
            !retire ||
            !context ||
            !catalog ||
            !row ||
            !this.canRetire(row) ||
            !this.state.shown ||
            this.state.busy ||
            this.state.retirement
        )
            return;
        const epoch = ++this.epoch;
        const target = {
            scope: { ...row.scope },
            expected_revision: row.revision,
        };
        this.patch({
            busy: true,
            error: null,
            notice: "Reviewing what this removal would change…",
        });
        try {
            const preview = decodeRetirementPreview(
                await retire({
                    op: "preview",
                    anchor: retirementAnchor(context),
                    target,
                }),
                target,
                catalog.root_branch,
            );
            if (!this.live(epoch)) {
                this.discardToken(preview.token);
                return;
            }
            this.patch({
                retirement: preview,
                retirementConsent: false,
                notice: "",
            });
        } catch (error) {
            if (this.live(epoch)) {
                const active = message(error) === "BranchActive";
                this.patch({
                    error: active ? "BranchActive" : category(error),
                    notice: active
                        ? "Close the target’s open session and keep its save, then review removal from another timeline."
                        : "No timeline was removed. Refresh its saved revision before requesting another preview.",
                });
            }
        } finally {
            if (this.live(epoch)) this.patch({ busy: false });
        }
    }
    async confirmRetirement(preview: RetirementPreview) {
        const context = this.context,
            retire = this.retire;
        if (
            !context ||
            !retire ||
            context.view !== "lab" ||
            !this.state.shown ||
            this.state.busy ||
            preview !== this.state.retirement ||
            !this.state.retirementConsent
        )
            return;
        const epoch = ++this.epoch;
        this.patch({
            retirement: null,
            retirementConsent: false,
            busy: true,
            error: null,
            notice: "Saving the reviewed timeline removal…",
        });
        let confirmationError: string | null = null;
        try {
            await retire({
                op: "confirm",
                anchor: retirementAnchor(context),
                target: preview.target,
                token: preview.token,
                consent: true,
            });
        } catch (error) {
            confirmationError = message(error);
        }
        // An error can arrive after the transaction. Read the authoritative
        // catalog once and never reissue this destructive confirmation.
        if (!this.live(epoch)) return;
        try {
            const value = await this.gateway.call({
                op: "branches",
                story: context.scope.story,
            });
            if (!this.live(epoch)) return;
            const catalog = decodeBranchCatalog(value, context.scope.story);
            if (
                !catalog.branches.some(
                    (row) =>
                        row.scope.branch === catalog.root_branch &&
                        !row.retired,
                )
            )
                throw Error("NotFound");
            const target = catalog.branches.find((row) =>
                sameScope(row.scope, preview.target.scope),
            );
            const retired = !target || target.retired;
            this.patch({
                catalog,
                busy: false,
                status: "ready",
                error: retired ? null : "Retirement unconfirmed",
                notice: retired
                    ? "The refreshed catalog confirms this timeline is retired. Remaining timelines keep their retained history."
                    : confirmationError === "BranchActive"
                      ? "The timeline is still saved. Close its open session before reviewing a new removal."
                      : "The timeline is still saved. Review a fresh preview before attempting removal again.",
            });
            if (retired) void this.refreshLibrary?.().catch(() => {});
        } catch {
            if (this.live(epoch))
                this.patch({
                    catalog: null,
                    busy: false,
                    status: "error",
                    error: "Retirement unconfirmed",
                    notice: "The saved catalog could not be read. Refresh it to check the outcome. Removal was not retried.",
                });
        }
    }
    dispose() {
        this.cancelRetirement();
        this.disposed = true;
        this.epoch++;
        this.context = null;
        this.patch({
            shown: false,
            busy: false,
            status: "idle",
            catalog: null,
            error: null,
            notice: "",
        });
        this.listeners.clear();
    }
}
