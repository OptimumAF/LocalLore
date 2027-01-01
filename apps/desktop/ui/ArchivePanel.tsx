import { useSyncExternalStore } from "react";
import { editionLabel } from "./ListingMetadata";
import type { ArchiveController } from "./archive-controller";
import type { Controller } from "./controller";
import type { Scope } from "./model";

function playerArchiveError(error: string) {
    switch (error) {
        case "Conflict":
            return "This campaign is already in your library. Your existing save was kept. Choose another file or open this one in a different library.";
        case "IncompatibleEdition":
            return "LocalLore could not verify this edition against your saved adventure. Choose its original edition to export the existing history.";
        case "NativeTemplateRetirement":
            return "The adventure's original identity is reserved or this backup cannot restore it here. Use Restore a removed adventure with the matching private backup, or import a copy into another profile.";
        case "StoryActive":
            return "This adventure is still open. Close it before trying to restore it.";
        case "Malformed":
        case "Integrity":
            return "This archive could not be verified. Choose another copy of the archive.";
        case "Unsupported":
            return "This archive uses a format that this version of LocalLore cannot open.";
        case "TooLarge":
        case "ArchiveBudget":
            return "This archive is too large to import.";
        case "UnknownArchivePreview":
            return "The preview expired. Choose the archive file again before confirming.";
        case "ArchiveBusy":
        case "Busy":
            return "Another local operation is still running. Wait for it to finish, then try again.";
        case "ArchiveAcknowledgementUnavailable":
        case "Transport":
        case "Wire":
            return "LocalLore could not confirm the result. Check your library before trying again.";
        default:
            return "The archive could not be opened or saved. Check that the file is readable and the device has enough free space.";
    }
}

export function ArchivePanel({
    archive: a,
    controller: c,
    context,
    allowed,
    onOpenImportedStory,
    onOpenExistingStory,
    exportStory,
}: {
    archive: ArchiveController;
    controller: Controller;
    exportStory?: {
        title: string;
        editionCopyLabel?: string;
        capture: () => Promise<void>;
        preparing: boolean;
    };
    context: string;
    allowed: boolean;
    onOpenImportedStory?: (scope: Scope) => void;
    onOpenExistingStory?: (story: string) => void;
}) {
    const current = useSyncExternalStore(c.subscribe, c.get, c.get);
    const s = useSyncExternalStore(a.subscribe, a.get, a.get),
        play = current.play ?? current.playV2,
        session = c.selected();
    const player = !!onOpenImportedStory || !!exportStory;
    if (!allowed || !a.matchesContext(context)) return null;
    if (!s.shown)
        return (
            <button onClick={() => a.matchesContext(context) && a.show()}>
                {exportStory
                    ? "Show saved adventure export"
                    : player
                      ? "Show archive import"
                      : "Playable story archive"}
            </button>
        );
    const p = s.preview?.preview;
    const archiveEdition = s.preview?.title_edition;
    const capturedTitleLabel = archiveEdition
        ? `${editionLabel(archiveEdition.number)} · Title file ${archiveEdition.key.slice(-8)}`
        : exportStory?.editionCopyLabel;
    const restoreDigest = s.preview?.restore_file_sha256;
    // A collected identity is a reservation only. A retained parent also
    // appears in branch_heads and travels with the playable timelines.
    const includesRemovedHistory = p?.retired_branch_ids?.some((branch) =>
        Object.hasOwn(p.branch_heads, branch),
    );
    // Local preview only. A later commit in another window can still
    // introduce a conflict, so native import remains authoritative.
    const collision = s.preview?.kind === "import" &&
        current.workspace?.stories.some(story => story.scope.story === p?.story_id);
    const currentPanel = () => a.matchesContext(context) && a.get().shown;
    const currentPreview = () =>
        currentPanel() && !a.get().busy && a.get().preview === s.preview;
    return (
        <section
            className={`archive-panel${player ? " archive-panel-player" : ""}`}
            aria-labelledby="archive-title"
        >
            {exportStory ? (
                <>
                    <h3 id="archive-title">{exportStory.title}</h3>
                    <p>
                        This private copy includes every timeline and conversation. Changes after export stay in this Library.
                    </p>
                </>
            ) : player ? (
                <>
                    <h3 id="archive-title">Import a story</h3>
                    <p>Open a LocalLore archive file to review its story.</p>
                </>
            ) : (
                <>
                    <div className="panel-heading">
                        <h2 id="archive-title">Playable story archive</h2>
                        <button disabled={a.awaitingImport()} onClick={() => currentPanel() && a.hide()}>
                            Close playable archive
                        </button>
                    </div>
                    <p>
                        Full private, whole story. Includes hidden facts, every
                        branch, original accepted requests, narration and
                        provenance. Manual transfer is a snapshot, not
                        synchronization. Checksums show consistency, not
                        authenticity.
                    </p>
                    <p>
                        Excluded: noncommitted workflow keys/status, drafts,
                        private traces, caches and weights. Import never
                        restores pending work or loads a model. This is separate
                        from a D03 readable inspection snapshot.
                    </p>
                    <p>
                        Maximum 32 MiB · 32 physical branches · accepted history
                        only. Branch switching and author corrections are
                        unavailable in this panel.
                    </p>
                </>
            )}
            <div className="archive-actions">
                {!player && (
                    <>
                        <button
                            disabled={s.busy}
                            onClick={() => void c.library()}
                        >
                            Refresh saved story library
                        </button>
                        <button
                            disabled={s.busy || !session || !play}
                            onClick={() => {
                                if (!currentPanel() || !session || !play)
                                    return;
                                const currentSession = c.selected(),
                                    currentPlay =
                                        c.get().play ?? c.get().playV2;
                                // A retained callback cannot export a different selection
                                // or use an obsolete head after a newer render is available.
                                if (
                                    !currentSession ||
                                    !currentPlay ||
                                    currentSession.id !== session.id ||
                                    currentSession.scope.story !==
                                        session.scope.story ||
                                    currentSession.scope.branch !==
                                        session.scope.branch ||
                                    currentPlay.revision !== play.revision ||
                                    currentPlay.scope.story !==
                                        play.scope.story ||
                                    currentPlay.scope.branch !==
                                        play.scope.branch ||
                                    play.scope.story !== session.scope.story ||
                                    play.scope.branch !== session.scope.branch
                                )
                                    return;
                                void a.previewExport(
                                    session.id,
                                    session.scope,
                                    play.revision,
                                );
                            }}
                        >
                            Preview private export
                        </button>
                    </>
                )}
                {exportStory ? (
                    (exportStory.editionCopyLabel && s.preview) ? null : <button
                        type="button"
                        className="shell-primary"
                        disabled={s.busy || exportStory.preparing}
                        onClick={() => {
                            if (currentPanel()) void exportStory.capture();
                        }}
                    >
                        Review saved adventure
                    </button>
                ) : (
                    <button
                        type="button"
                        className={player ? "shell-primary" : undefined}
                        disabled={s.busy}
                        onClick={() => {
                            if (currentPanel()) void a.previewImport();
                        }}
                    >
                        {player
                            ? "Choose archive file…"
                            : "Choose playable archive to review"}
                    </button>
                )}
                {onOpenImportedStory && !exportStory && (
                    <button
                        type="button"
                        className="shell-secondary"
                        disabled={s.busy}
                        onClick={() => {
                            if (currentPanel()) void a.previewImport(true);
                        }}
                    >
                        Restore a removed adventure…
                    </button>
                )}
                {(!player || s.busy) && (
                    <button
                        type="button"
                        className={player ? "shell-secondary" : undefined}
                        disabled={
                            !s.status?.running ||
                            (player && s.status.phase === "choosing_input")
                        }
                        onClick={() => {
                            if (
                                currentPanel() &&
                                s.status?.running &&
                                a.get().status?.operation_id ===
                                    s.status.operation_id
                            )
                                void a.cancel();
                        }}
                    >
                        Cancel archive operation
                    </button>
                )}
            </div>
            {player && s.busy && (
                <p role="status">
                    {exportStory
                        ? "Preparing saved adventure…"
                        : s.status?.phase === "choosing_input"
                          ? "Waiting for you to choose a file."
                          : s.status?.phase === "validating" || !s.consent
                            ? "Reviewing archive…"
                            : restoreDigest
                              ? "Restoring your adventure. Keep this window open until confirmation."
                              : "Importing story…"}
                </p>
            )}
            {!player && s.status && (
                <p role="status">
                    Operation {s.status.operation_id}: {s.status.phase}
                    {s.busy ? " · working" : ""}
                </p>
            )}
            {p && (
                <div className="archive-preview">
                    <h3>
                        {restoreDigest
                            ? `Review original adventure restore: ${p.title}`
                            : player
                              ? p.title
                              : `${s.preview!.kind === "import" ? "Review private import" : "Review captured export"}: ${p.title}`}
                    </h3>
                    {capturedTitleLabel && (
                        <p>Edition in this private archive: {capturedTitleLabel}.{exportStory && " Your original adventure stays on its current edition."}</p>
                    )}
                    {player ? (
                        <dl>
                            <dt>Playable timelines</dt>
                            <dd>
                                {
                                    Object.keys(p.branch_heads).filter(
                                        (branch) =>
                                            !p.retired_branch_ids?.includes(
                                                branch,
                                            ),
                                    ).length
                                }
                            </dd>
                            <dt>History entries</dt>
                            <dd>{p.committed_turns}</dd>
                        </dl>
                    ) : (
                        <>
                            <dl>
                                <dt>Story identity</dt>
                                <dd>{p.story_id}</dd>
                                <dt>Root branch</dt>
                                <dd>{p.root_branch}</dd>
                                <dt>Archive version</dt>
                                <dd>{p.version}</dd>
                                <dt>
                                    {p.version === 3
                                        ? "Accepted records"
                                        : "Accepted turns"}
                                </dt>
                                <dd>{p.committed_turns}</dd>
                                <dt>Bytes</dt>
                                <dd>{p.bytes}</dd>
                                <dt>Payload SHA256</dt>
                                <dd>{p.payload_sha256}</dd>
                            </dl>
                            {p.version === 3 && (
                                <p>
                                    Accepted records include play and author
                                    corrections. This private archive includes
                                    correction reasons, prior truth and private
                                    discovery source bindings.
                                </p>
                            )}
                            <table>
                                <caption>
                                    Captured physical branch heads
                                </caption>
                                <thead>
                                    <tr>
                                        <th>Branch</th>
                                        <th>Revision</th>
                                        <th>Availability</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {Object.entries(p.branch_heads).map(
                                        ([branch, head]) => (
                                            <tr key={branch}>
                                                <td>{branch}</td>
                                                <td>{head}</td>
                                                <td>
                                                    {p.retired_branch_ids?.includes(
                                                        branch,
                                                    )
                                                        ? "Retired ancestry only"
                                                        : "Playable"}
                                                </td>
                                            </tr>
                                        ),
                                    )}
                                </tbody>
                            </table>
                            {p.retired_branch_ids && (
                                <p>
                                    Reserved retired identities:{" "}
                                    {p.retired_branch_ids.join(", ")}. Retained
                                    ancestors preserve original history;
                                    collected identities remain reserved and
                                    cannot be reopened.
                                </p>
                            )}
                        </>
                    )}
                    {player && includesRemovedHistory && (
                        <p>
                            This file includes shared history from removed timelines
                            that other timelines still need. Removed timelines stay closed.
                        </p>
                    )}
                    {restoreDigest && (
                        <dl>
                            {player && (
                                <>
                                    <dt>Original saved identity</dt>
                                    <dd>
                                        <code>{p.story_id}</code>
                                    </dd>
                                    <dt>Original root branch</dt>
                                    <dd>{p.root_branch}</dd>
                                    <dt>Root revision</dt>
                                    <dd>{p.branch_heads[p.root_branch]}</dd>
                                </>
                            )}
                            <dt>Selected restore file SHA-256</dt>
                            <dd>
                                <code style={{ overflowWrap: "anywhere" }}>{restoreDigest}</code>
                            </dd>
                        </dl>
                    )}
                    <p>{p.privacy_warning}</p>
                    <p>
                        {restoreDigest
                            ? "Restore returns this previously removed adventure to its original saved identity in this library, using this exact private backup. Other saved adventures remain as they are."
                            : exportStory
                              ? "Import into a library without this campaign. Other campaigns of the same title can coexist. The file can include story artwork. It can also include custom timeline names and your character’s name, appearance and portrait. Personal notes and drafts stay in the original profile."
                              : player
                                ? "This private snapshot does not sync later changes. Existing saves stay as they are."
                                : "Import is first validated and replayed in a new private staging Store, then applied atomically to this workspace. Existing story identity always conflicts; there is no overwrite, merge or remap."}
                    </p>
                    {collision ? (
                        <>
                            <p role="status">
                                This library already has this campaign. Your current
                                save will stay as it is. Choose another file above,
                                or use a different library to play this snapshot.
                            </p>
                            {a.needsReopen(p.story_id) ? (
                                <p role="alert">Restart LocalLore to read this campaign’s saved dialogue.</p>
                            ) : onOpenExistingStory && (
                                <button
                                    type="button"
                                    className="shell-secondary"
                                    disabled={s.busy || !!current.pending}
                                    onClick={() => {
                                        if (!currentPreview() || c.get().pending || c.get().disposed) return;
                                        const story = p.story_id;
                                        if (c.get().workspace?.stories.some(row => row.scope.story === story))
                                            onOpenExistingStory(story);
                                    }}
                                >
                                    Continue my local campaign
                                </button>
                            )}
                        </>
                    ) : (
                        <>
                            {player && <p>Confirm within ten minutes of previewing.</p>}
                            <label>
                                <input
                                    type="checkbox"
                                    checked={s.consent}
                                    disabled={s.busy}
                                    onChange={(e) => {
                                        if (currentPreview())
                                            a.consent(e.target.checked);
                                    }}
                                />{" "}
                                {exportStory
                                    ? capturedTitleLabel
                                        ? `I reviewed this private save and want to export all timelines with ${capturedTitleLabel}.`
                                        : "I reviewed this private save and want to export all timelines."
                                    : restoreDigest
                                      ? "I want to restore this exact private adventure to its original saved identity in this library."
                                      : player
                                        ? "I reviewed this archive and want to import the full private story."
                                        : "I reviewed this full-private snapshot and understand its identity and exclusions."}
                            </label>
                            <button
                                type="button"
                                className={player ? "shell-primary" : undefined}
                                disabled={!s.consent || s.busy}
                                onClick={() => {
                                    if (currentPreview() && s.consent) void a.confirm();
                                }}
                            >
                                {exportStory
                                    ? "Choose folder and save adventure"
                                    : restoreDigest
                                      ? "Restore original adventure"
                                      : player
                                        ? "Import story"
                                        : s.preview!.kind === "export"
                                          ? "Choose folder and export exact snapshot"
                                          : "Confirm staged import"}
                            </button>
                        </>
                    )}
                </div>
            )}
            {s.error && (
                <p className="error" role="alert">
                    {player ? (
                        s.unconfirmedImport ? s.notice : playerArchiveError(s.error)
                    ) : (
                        <>
                            Archive error: {s.error}.{" "}
                            {s.error === "Conflict"
                                ? "Existing story kept. Keep the original archive; copying to a new identity is unavailable."
                                : ""}
                        </>
                    )}
                </p>
            )}
            {!player && s.notice && <p role="status">{s.notice}</p>}
            {player && !s.error && s.result?.status === "cancelled" && (
                <p role="status">File selection cancelled.</p>
            )}
            {player && !s.error && s.result?.status === "restored" && (
                <p role="status">{s.notice}</p>
            )}
            {player && !s.error && s.result?.status === "imported" && (
                <p role="status">{s.notice}</p>
            )}
            {s.result?.status === "exported" && s.result.location && (
                <p className="storage-path">
                    Saved private file: {s.result.location}
                </p>
            )}
            {s.result?.staging_cleanup_complete === false && (
                <p role="alert">
                    {player
                        ? "LocalLore could not remove all temporary files from this import."
                        : "Private staging cleanup incomplete. Files remain in the app-owned archive-staging-v1 directory; no automatic deletion or secure-erasure guarantee."}
                </p>
            )}
            {s.result?.cleanup_complete === false && (
                <p role="alert">
                    Partial export cleanup incomplete in the selected folder.
                </p>
            )}
            {(s.result?.status === "imported" ||
                s.result?.status === "restored") &&
                s.result.root &&
                !a.needsReopen(s.result.root.story) && (
                    <button
                        type="button"
                        className={player ? "shell-primary" : undefined}
                        disabled={player && s.busy}
                        onClick={() => {
                            const root = s.result?.root;
                            if (
                                !root ||
                                !currentPanel() ||
                                a.get().result !== s.result
                            )
                                return;
                            if (onOpenImportedStory) onOpenImportedStory(root);
                            else void c.resume(root);
                        }}
                    >
                        {s.result.status === "restored"
                            ? "Open restored adventure"
                            : "Open imported story"}
                    </button>
                )}
            {!player && (
                <p>
                    Private export files remain where you save them. A process
                    interruption can retain private staging files; cleanup is
                    limited to known owned filenames. Outside copies and OS
                    backups are separate. Unsupported future archives are
                    rejected before staging.
                </p>
            )}
        </section>
    );
}
