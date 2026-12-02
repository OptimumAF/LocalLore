import { useState, useSyncExternalStore } from "react";
import type { Controller } from "./controller";
import type { ForkController } from "./fork-controller";
import type { PlayView } from "./model";
import { sameScope } from "./model";
import { resumeTimeline, timelineContext } from "./timeline-controller";

const replayPrefix = "potion-replay-";

function potionDecision(play: PlayView) {
    const player = play.player.observer;
    for (const receipt of play.receipts) {
        const before = receipt.request.expected_revision;
        const after = receipt.events.at(-1)?.sequence;
        if (after === undefined || before >= after || after > play.revision)
            continue;

        for (const { outcome } of receipt.events) {
            if (
                !outcome ||
                typeof outcome !== "object" ||
                Array.isArray(outcome) ||
                outcome.item !== "potion"
            )
                continue;
            if (outcome.effect === "given" && outcome.from === player)
                return {
                    before,
                    after,
                    title:
                        outcome.to === "mira"
                            ? "You gave Mira the last healing potion."
                            : "You gave away the last healing potion.",
                    cost: "You no longer had it to treat your own injury.",
                };
            if (outcome.effect === "consumed" && outcome.actor === player)
                return {
                    before,
                    after,
                    title:
                        outcome.healed === "cut-hand"
                            ? "You used the last healing potion on your cut hand."
                            : "You drank the last healing potion.",
                    cost: "You no longer had it to give Mira.",
                };
        }
    }
    return null;
}

export function AdventureReplay({
    fork,
    gameplay,
    play,
}: {
    fork: ForkController;
    gameplay: Controller;
    play: PlayView;
}) {
    const state = useSyncExternalStore(fork.subscribe, fork.get, fork.get);
    const [prepareError, setPrepareError] = useState<string | null>(null);
    const [openError, setOpenError] = useState<string | null>(null);
    const [opening, setOpening] = useState(false);
    const context = timelineContext(gameplay);
    const decision = potionDecision(play);
    if (
        !context?.persistent ||
        context.view !== "play" ||
        !sameScope(context.scope, play.scope) ||
        context.revision !== play.revision ||
        !fork.matchesContext(context) ||
        !decision
    )
        return null;

    const currentContext = () =>
        gameplay.get().play === play &&
        fork.matchesContext(context) &&
        fork.matchesContext(timelineContext(gameplay));
    const current = () => currentContext() && fork.get() === state;
    const gameplayBusy = () => {
        const s = gameplay.get();
        return s.starting || !!s.pending || s.turnStatus?.phase === "unknown";
    };
    const request =
        state.request?.child_branch.startsWith(replayPrefix) &&
        sameScope(state.request.parent, play.scope) &&
        state.request.at_revision === decision.before
            ? state.request
            : null;
    const blocked =
        gameplayBusy() ||
        state.admissionBlocked ||
        state.busy ||
        state.boundaryBusy ||
        opening;
    const unresolved = ["pending", "uncertain"].includes(state.status);
    const canPrepare = !blocked && !unresolved;
    const canConfirm =
        !!request &&
        !state.lookupOnly &&
        !["complete", "not_found"].includes(state.status);
    const result = request ? state.result : null;

    const prepare = async () => {
        if (!current() || !canPrepare || gameplayBusy()) return;
        setPrepareError(null);
        setOpenError(null);
        const prior = state.request;
        await fork.refreshBoundaries(context);
        const updated = fork.get();
        if (!currentContext() || prior !== updated.request || gameplayBusy())
            return;
        const catalog = updated.boundaryCatalog;
        if (
            updated.boundaryError ||
            !catalog?.boundaries.includes(decision.before) ||
            !catalog.boundaries.includes(decision.after)
        ) {
            setPrepareError(
                "The saved replay point could not be verified. Try again.",
            );
            return;
        }
        fork.prepareFromCatalog(
            decision.before,
            `${replayPrefix}${crypto.randomUUID()}`,
            context,
            catalog,
        );
    };

    async function openReplay() {
        if (!current() || blocked || gameplayBusy() || !result) return;
        setOpening(true);
        setOpenError(null);
        try {
            await resumeTimeline(gameplay, result.scope);
        } catch (error) {
            if (currentContext() && fork.get().result === result)
                setOpenError(
                    error instanceof Error && error.message === "SessionLimit"
                        ? "Close an open story in the Story Library and try again."
                        : "The replay could not be opened. You can try again from here or the Story Library.",
                );
        } finally {
            setOpening(false);
        }
    }

    return (
        <section
            className="fork-panel"
            aria-labelledby="adventure-replay-title"
        >
            <h2 id="adventure-replay-title">Replay a choice</h2>
            <p>
                {decision.title} {decision.cost}
            </p>
            <p>
                Go back to just before that choice in a separate timeline. Your
                earlier choices and journal carry over, and your current
                timeline stays saved in the Story Library.
            </p>
            {(!request || state.status === "not_found") && (
                <button
                    type="button"
                    disabled={!canPrepare}
                    onClick={() => void prepare()}
                >
                    Replay the potion decision
                </button>
            )}
            {!request && unresolved && (
                <p role="status">
                    An earlier timeline request is still open. Check it from the
                    story where it began before starting another replay.
                </p>
            )}
            {state.boundaryBusy && (
                <p role="status">Checking the saved replay point.</p>
            )}
            {canConfirm && (
                <>
                    <label className="fork-consent">
                        <input
                            type="checkbox"
                            checked={state.consent}
                            disabled={blocked}
                            onChange={(event) => {
                                if (current() && !blocked && !gameplayBusy())
                                    fork.setConsent(event.target.checked);
                            }}
                        />
                        Keep this timeline and create a separate replay.
                    </label>
                    <button
                        type="button"
                        className="primary"
                        disabled={blocked || !state.consent}
                        onClick={() => {
                            if (
                                current() &&
                                !blocked &&
                                !gameplayBusy() &&
                                request
                            )
                                void fork.confirmExact(request, context);
                        }}
                    >
                        {state.status === "uncertain"
                            ? "Retry the same replay"
                            : "Create replay timeline"}
                    </button>
                </>
            )}
            {request && !result && (state.lookupOnly || unresolved) && (
                <button
                    type="button"
                    disabled={state.busy}
                    onClick={() => {
                        if (current() && !state.busy) void fork.lookup();
                    }}
                >
                    Check saved replay
                </button>
            )}
            {request && state.status === "pending" && state.busy && (
                <>
                    <p role="status">Creating the replay timeline.</p>
                    <button
                        type="button"
                        onClick={() => {
                            if (current()) void fork.cancel();
                        }}
                    >
                        Cancel replay setup
                    </button>
                </>
            )}
            {request && state.status === "not_found" && (
                <p role="status">The check found no saved replay.</p>
            )}
            {state.status === "error" && state.error && (
                <p role="alert">The replay could not be prepared. Try again.</p>
            )}
            {request && state.status === "uncertain" && state.error && (
                <p role="alert">
                    The replay’s save could not be confirmed. Check for the
                    saved replay before choosing whether to retry.
                </p>
            )}
            {result && (
                <>
                    <p role="status">Your replay is saved and ready to open.</p>
                    <button
                        type="button"
                        disabled={blocked}
                        onClick={() => void openReplay()}
                    >
                        {opening ? "Opening replay…" : "Open replay timeline"}
                    </button>
                </>
            )}
            {prepareError && <p role="alert">{prepareError}</p>}
            {openError && <p role="alert">{openError}</p>}
        </section>
    );
}
