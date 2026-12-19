import { useSyncExternalStore } from "react";
import type {
    MemoryContext,
    MemoryMaintenanceController,
} from "./memory-maintenance-controller";

export function MemoryMaintenancePanel({
    maintenance,
    context,
    receipt,
    statusOnly = false,
}: {
    maintenance: MemoryMaintenanceController;
    context: MemoryContext | null;
    receipt?: { turn: string; revision: number };
    statusOnly?: boolean;
}) {
    const s = useSyncExternalStore(
        maintenance.subscribe,
        maintenance.get,
        maintenance.get,
    );
    if (!context || !maintenance.matchesContext(context)) return null;
    const job = s.reply?.maintenance.job;
    const actorLabels =
        s.actors?.choices.map(
            (actor) => actor.label.trim() || actor.observer,
        ) ?? [];
    const actorNames = actorLabels.map((label) => label.toLowerCase());
    const selectedActor =
        context.actorRoot && !statusOnly && s.actorSlot !== null
            ? s.actors?.choices[s.actorSlot]
            : undefined;
    const title = statusOnly
        ? "current-memory-job-status-title"
        : "memory-maintenance-title";
    return (
        <section
            className="memory-maintenance-panel"
            aria-labelledby={title}
            style={{ minWidth: 0, overflowWrap: "anywhere" }}
        >
            <h2 id={title}>
                {statusOnly ? "Current derived memory job" : "Derived memory"}
            </h2>
            {statusOnly ? (
                <p>
                    Read status for the current accepted revision. The selected
                    turn keeps its recorded stages.
                </p>
            ) : (
                <p>
                    Summaries and search data derived from accepted history.
                    These controls do not change events or what characters know.
                </p>
            )}
            <dl>
                <dt>Selected story / timeline</dt>
                <dd>
                    <code>
                        {context.scope.story} / {context.scope.branch}
                    </code>
                </dd>
                <dt>Accepted revision</dt>
                <dd>{context.expected_head}</dd>
                {!context.actorRoot && (
                    <>
                        <dt>Player</dt>
                        <dd>
                            <code>{context.player}</code>
                        </dd>
                    </>
                )}
                <dt>Inspection observer</dt>
                <dd>
                    <code>{context.observer}</code> ({context.view})
                </dd>
                {selectedActor && (
                    <>
                        <dt>Selected memory actor</dt>
                        <dd>
                            <code>{selectedActor.observer}</code>
                            {selectedActor.observer === context.player
                                ? " (player)"
                                : " (character)"}
                        </dd>
                        <dt>Ordinary player generation</dt>
                        <dd>
                            {selectedActor.observer === context.player
                                ? "A completed player job may supply verified history. Check recorded context coverage on the accepted turn when available."
                                : "Character maintenance job. Ordinary player generation checks the player's completed job."}
                        </dd>
                    </>
                )}
                <dt>Job status</dt>
                <dd>{job?.status ?? (s.reply ? "No job" : "Not read")}</dd>
                {job && (
                    <>
                        <dt>Job generation</dt>
                        <dd>{job.generation}</dd>
                        <dt>Job basis</dt>
                        <dd>
                            r{job.basis_revision}
                            {job.basis_revision < context.expected_head
                                ? ` · earlier than accepted head r${context.expected_head}`
                                : ""}
                        </dd>
                        <dt>Job progress through revision</dt>
                        <dd>
                            {job.next_from} of {job.basis_revision}
                        </dd>
                        <dt>Progress meaning</dt>
                        <dd>
                            Recorded job progress. Verified summary coverage
                            and freshness require a separate inspection.
                        </dd>
                        {job.last_error && (
                            <>
                                <dt>Recorded limit / failure</dt>
                                <dd>
                                    {job.last_error}
                                    {job.status === "stale"
                                        ? " (from the earlier job)"
                                        : ""}
                                </dd>
                            </>
                        )}
                    </>
                )}
                <dt>Operation</dt>
                <dd>
                    {s.busy
                        ? "Waiting for acknowledgement"
                        : s.operation?.running
                          ? `${s.action} — ${s.operation.phase}`
                          : s.uncertain
                            ? "Outcome unknown"
                            : "Idle"}
                </dd>
            </dl>
            {!statusOnly && receipt && (
                <p className="memory-receipt">
                    Displayed player receipt: <code>{receipt.turn}</code>,
                    accepted revision {receipt.revision}.
                </p>
            )}
            {context.actorRoot && !statusOnly && (
                <div
                    style={{ display: "flex", flexWrap: "wrap", gap: "0.5rem" }}
                >
                    <button
                        disabled={!maintenance.canChooseActor()}
                        onClick={() => void maintenance.readActors()}
                    >
                        Read available actors
                    </button>
                    {s.actors && (
                        <label>
                            Memory to maintain
                            <select
                                value={s.actorSlot ?? ""}
                                disabled={!maintenance.canChooseActor()}
                                onChange={(event) =>
                                    maintenance.selectActor(
                                        event.target.value === ""
                                            ? null
                                            : Number(event.target.value),
                                    )
                                }
                            >
                                <option value="">Choose a character</option>
                                {s.actors.choices.map((actor, slot) => (
                                    <option value={slot} key={actor.observer}>
                                        {actorLabels[slot]}
                                        {actorNames.indexOf(
                                            actorNames[slot],
                                        ) !==
                                        actorNames.lastIndexOf(actorNames[slot])
                                            ? " (" + actor.observer + ")"
                                            : ""}
                                    </option>
                                ))}
                            </select>
                        </label>
                    )}
                </div>
            )}
            {(!context.persistent ||
                (!context.actorRoot &&
                    context.view !== "play" &&
                    context.observer !== context.player)) && (
                <p>
                    Open a saved story in the player view to use these controls.
                    Inspector access does not grant maintenance access.
                </p>
            )}
            <div style={{ display: "flex", flexWrap: "wrap", gap: "0.5rem" }}>
                <button
                    disabled={!maintenance.can("status")}
                    onClick={() => void maintenance.act("status")}
                >
                    {statusOnly
                        ? "Read current memory job status"
                        : "Read memory status"}
                </button>
                {!statusOnly && (
                    <>
                        <button
                            disabled={!maintenance.can("admit")}
                            onClick={() => void maintenance.act("admit")}
                        >
                            Prepare derived memory
                        </button>
                        <button
                            disabled={!maintenance.can("step")}
                            onClick={() => void maintenance.act("step")}
                        >
                            Process one chunk
                        </button>
                        <button
                            disabled={!maintenance.can("cancel")}
                            onClick={() => void maintenance.act("cancel")}
                        >
                            Cancel memory job
                        </button>
                        <button
                            disabled={!maintenance.can("prune")}
                            onClick={() => void maintenance.act("prune")}
                        >
                            Prune finished job
                        </button>
                        <button
                            disabled={s.busy || !s.operation?.running}
                            onClick={() => void maintenance.stop()}
                        >
                            Stop current operation
                        </button>
                    </>
                )}
            </div>
            {!statusOnly && (
                <>
                    <label style={{ display: "block", marginBlock: "0.75rem" }}>
                        <input
                            type="checkbox"
                            checked={s.consent}
                            disabled={
                                s.busy ||
                                !!s.operation?.running ||
                                s.uncertain ||
                                (!!context.actorRoot && s.actorSlot === null)
                            }
                            onChange={(e) =>
                                maintenance.consent(e.target.checked)
                            }
                        />{" "}
                        I approve preparing derived data or pruning this
                        finished job. Canonical history is preserved.
                    </label>
                    <p>
                        Each step processes one bounded chunk. Cancelled jobs
                        require explicit pruning and a new admission to restart.
                        Model-generated summaries are unavailable.
                    </p>
                    {job?.status === "stale" && (
                        <p>
                            Cancel this stale job first, then read its saved
                            outcome before pruning. A stale view alone does not
                            mark a pending job finished.
                        </p>
                    )}
                </>
            )}
            {s.error && <p role="alert">Memory operation: {s.error}</p>}
            {s.notice && <p role="status">{s.notice}</p>}
            {s.uncertain && (
                <p role="status">
                    The outcome is unknown. Only status recovery is available;
                    no maintenance action will be repeated automatically.
                </p>
            )}
        </section>
    );
}
