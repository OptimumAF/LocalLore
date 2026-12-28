import {
    useEffect,
    useId,
    useMemo,
    useRef,
    useState,
    useSyncExternalStore,
    type ReactNode,
} from "react";
import { sessionLimit, type Controller } from "./controller";
import {
    getPlayerPreferenceEdit,
    subscribePlayerPreferences,
} from "./desktop-preferences";
import type { ForkController, ForkRequest } from "./fork-controller";
import { inputTooLong } from "./goal-turn-input";
import { sameScope, type PlayView, type Receipt } from "./model";
import { setReaderDraft } from "./reader-session";
import {
    acceptedTurnRange,
    availableResponseDirections,
    editableInput,
    nextResponse,
    originalResponse,
    readResponses,
    responseDirections,
    responseKey,
    responseParagraphs,
    writeResponses,
    type ResponseDirection,
    type ResponseHistory,
} from "./reader-timeline";
import { ReaderTurnOptions } from "./StoryReader";
import { resumeTimeline, timelineContext } from "./timeline-controller";

type TurnToolsProps = {
    controller: Controller;
    fork?: ForkController;
    play: PlayView;
    receipt: Receipt;
    disabled: boolean;
    narration?: string;
    input?: string;
    record?: { text?: string; source?: string };
    children?: ReactNode;
};
type Boundaries = NonNullable<ReturnType<typeof acceptedTurnRange>>;
type ForkMode = "edit" | "continue";

function paragraphs(value: string) {
    return value.split(/\n\s*\n/).filter((part) => part.trim());
}

export function TurnTools(props: TurnToolsProps) {
    const range = acceptedTurnRange(props.play, props.receipt);
    return range ? (
        <AcceptedTurnTools
            key={responseKey(props.play, props.receipt, range.after)}
            {...props}
            range={range}
        />
    ) : (
        (props.children ??
            paragraphs(props.narration ?? props.receipt.narration).map(
                (line, index) => (
                    <p className="lantern-prose" key={index}>
                        {line}
                    </p>
                ),
            ))
    );
}

function AcceptedTurnTools({
    controller,
    fork,
    play,
    receipt,
    disabled,
    narration = receipt.narration,
    input,
    record,
    children,
    range,
}: TurnToolsProps & { range: Boundaries }) {
    const key = responseKey(play, receipt, range.after);
    const persistent = controller.get().workspace?.persistent === true;
    const preference = useSyncExternalStore(subscribePlayerPreferences, () =>
        getPlayerPreferenceEdit(key),
    );
    const [temporaryHistory, setTemporaryHistory] = useState(originalResponse);
    const history = useMemo(
        () => (persistent ? readResponses(preference.value) : temporaryHistory),
        [persistent, preference.value, temporaryHistory],
    );
    const [direction, setDirection] = useState<ResponseDirection>();
    const [optionsOpened, setOptionsOpened] = useState(false);
    const directionId = useId();
    const versionId = useId();

    const variant = history.variants[history.selected];
    const response = variant ? responseParagraphs(play, receipt, variant) : [];
    const directions = availableResponseDirections(play, receipt);
    const requestedDirection = direction ?? variant?.direction ?? "balanced";
    const activeDirection = directions.includes(requestedDirection)
        ? requestedDirection
        : "balanced";
    const setResponse = (next: ResponseHistory) => {
        const live = controller.get();
        if (disabled || live.play !== play || live.pending || live.starting)
            return;
        if (persistent) void writeResponses(key, next).catch(() => {});
        else setTemporaryHistory(next);
    };

    return (
        <div className="reader-turn-tools">
            <div className="reader-turn-response" aria-live="polite">
                {response.length ? (
                    <>
                        {response.map((line, index) => (
                            <p className="lantern-prose" key={index}>
                                {line}
                            </p>
                        ))}
                        <small>
                            Alternate wording from this turn’s accepted events
                        </small>
                    </>
                ) : (
                    (children ??
                    paragraphs(narration).map((line, index) => (
                        <p className="lantern-prose" key={index}>
                            {line}
                        </p>
                    )))
                )}
            </div>
            {(record || directions.length > 0 || (fork && persistent)) && (
                <ReaderTurnOptions onOpen={() => setOptionsOpened(true)}>
                    {record && (
                        <div
                            className="reader-turn-option-group reader-turn-record"
                            role="group"
                            aria-label="Turn record"
                        >
                            {record.text && <p>{record.text}</p>}
                            {record.source && (
                                <small className="reader-narration-source">
                                    {record.source}
                                </small>
                            )}
                        </div>
                    )}
                    {directions.length > 0 && (
                        <div
                            className="reader-turn-option-group"
                            role="group"
                            aria-label="Response options"
                        >
                            <p>
                                Retell this turn using its accepted events. You
                                can return to the original response at any time.
                            </p>
                            <div className="reader-turn-option-actions">
                                <div className="reader-turn-option-field">
                                    <label htmlFor={directionId}>
                                        Response direction
                                    </label>
                                    <select
                                        id={directionId}
                                        value={activeDirection}
                                        disabled={disabled}
                                        onChange={(event) =>
                                            setDirection(
                                                event.target
                                                    .value as ResponseDirection,
                                            )
                                        }
                                    >
                                        {directions.map((option) => (
                                            <option key={option} value={option}>
                                                {responseDirections[option]}
                                            </option>
                                        ))}
                                    </select>
                                </div>
                                <button
                                    type="button"
                                    disabled={disabled}
                                    onClick={() =>
                                        setResponse(
                                            nextResponse(
                                                history,
                                                activeDirection,
                                            ),
                                        )
                                    }
                                >
                                    Regenerate response
                                </button>
                            </div>
                            {history.variants.length > 0 && (
                                <div className="reader-turn-option-field">
                                    <label htmlFor={versionId}>
                                        Response version
                                    </label>
                                    <select
                                        id={versionId}
                                        value={history.selected}
                                        disabled={disabled}
                                        onChange={(event) =>
                                            setResponse({
                                                ...history,
                                                selected: Number(
                                                    event.target.value,
                                                ),
                                            })
                                        }
                                    >
                                        <option value={-1}>
                                            Original response
                                        </option>
                                        {history.variants.map(
                                            (option, index) => (
                                                <option
                                                    key={index}
                                                    value={index}
                                                >
                                                    {option.wording === 0
                                                        ? "Alternate"
                                                        : "Shorter alternate"}{" "}
                                                    ·{" "}
                                                    {
                                                        responseDirections[
                                                            option.direction
                                                        ]
                                                    }
                                                </option>
                                            ),
                                        )}
                                    </select>
                                </div>
                            )}
                            {persistent && preference.status === "saving" && (
                                <p role="status">Saving response choice…</p>
                            )}
                            {persistent &&
                                preference.value !== null &&
                                preference.status === "error" && (
                                    <p role="status">
                                        This response choice could only be kept
                                        for this session.
                                    </p>
                                )}
                        </div>
                    )}
                    {fork && persistent && optionsOpened && (
                        <TurnForkOptions
                            controller={controller}
                            fork={fork}
                            play={play}
                            receipt={receipt}
                            disabled={disabled}
                            input={input}
                            range={range}
                        />
                    )}
                </ReaderTurnOptions>
            )}
        </div>
    );
}

function forkMode(
    request: ForkRequest | null,
    play: PlayView,
    range: Boundaries,
): ForkMode | null {
    if (!request || !sameScope(request.parent, play.scope)) return null;
    if (
        request.at_revision === range.before &&
        request.child_branch.startsWith("turn-edit-")
    )
        return "edit";
    if (
        request.at_revision === range.after &&
        request.child_branch.startsWith("turn-continue-")
    )
        return "continue";
    return null;
}

function TurnForkOptions({
    controller,
    fork,
    play,
    receipt,
    disabled,
    input,
    range,
}: Omit<TurnToolsProps, "fork"> & { fork: ForkController; range: Boundaries }) {
    const state = useSyncExternalStore(fork.subscribe, fork.get, fork.get);
    const context = timelineContext(controller);
    const [modeChoice, setMode] = useState<ForkMode | null>(null);
    const [draft, setDraft] = useState(
        () => editableInput(receipt, input).text,
    );
    const [problem, setProblem] = useState<string | null>(null);
    const [opening, setOpening] = useState(false);
    const openingRef = useRef(false);
    const editField = useRef<HTMLTextAreaElement>(null);
    const createButton = useRef<HTMLButtonElement>(null);
    const editId = useId();

    useEffect(() => {
        if (modeChoice === "edit") editField.current?.focus();
        if (modeChoice === "continue") createButton.current?.focus();
    }, [modeChoice]);

    if (
        !context?.persistent ||
        context.view !== "play" ||
        !sameScope(context.scope, play.scope) ||
        context.revision !== play.revision ||
        !fork.matchesContext(context)
    )
        return null;

    const original = editableInput(receipt, input);
    const requestMode = forkMode(state.request, play, range);
    const mode = modeChoice ?? requestMode;
    const request = mode && mode === requestMode ? state.request : null;
    const at = mode === "edit" ? range.before : range.after;
    const result = request ? state.result : null;
    const unresolved =
        state.status === "pending" || state.status === "uncertain";
    const needsLookup =
        request &&
        !result &&
        (state.status === "uncertain" ||
            (state.lookupOnly && state.status !== "not_found"));
    const unavailable = disabled || state.admissionBlocked || opening;
    const busy = state.busy || state.boundaryBusy;
    // Creating a child commits it before resume can place the revised draft.
    // Recovery can still look up a saved child or switch to an open session.
    const atCapacity = () => controller.get().sessions.length >= sessionLimit;
    const blocked = !result && !unresolved && !needsLookup && atCapacity();
    const editTooLong = mode === "edit" && inputTooLong(draft);
    const editBlank = mode === "edit" && !draft.trim();
    const editChanged =
        mode !== "edit" ||
        !original.text ||
        draft.trim() !== original.text.trim();

    const current = () => {
        const gameplay = controller.get();
        return (
            !gameplay.disposed &&
            !gameplay.starting &&
            !gameplay.pending &&
            gameplay.turnStatus?.phase !== "unknown" &&
            gameplay.visibleError !== "TransportUnknown" &&
            gameplay.play === play &&
            gameplay.play.receipts.includes(receipt) &&
            fork.matchesContext(context) &&
            fork.matchesContext(timelineContext(controller)) &&
            !fork.get().admissionBlocked
        );
    };

    const open = async (
        saved: NonNullable<typeof result>,
        applyDraft: boolean,
    ) => {
        if (!current() || openingRef.current || fork.get().result !== saved)
            return;
        if (applyDraft && (editBlank || editTooLong || !editChanged)) return;
        openingRef.current = true;
        setOpening(true);
        setProblem(null);
        try {
            await resumeTimeline(controller, saved.scope);
            const child = controller.get().play;
            const session = controller.selected();
            if (
                !child ||
                !session ||
                !sameScope(child.scope, saved.scope) ||
                !sameScope(session.scope, saved.scope)
            )
                return;
            const editing = applyDraft && child.revision === at;
            if (editing)
                setReaderDraft(controller, child, original.kind, draft);
            requestAnimationFrame(() => {
                if (
                    controller.selected()?.id !== session.id ||
                    controller.get().play !== child
                )
                    return;
                const composers =
                    original.kind === "goal" && editing
                        ? ["lantern-goal", "lantern-goal-turn", "lantern-input"]
                        : [
                              "lantern-goal-turn",
                              "lantern-input",
                              "lantern-goal",
                          ];
                for (const id of composers) {
                    const element = document.getElementById(id);
                    if (
                        element instanceof HTMLTextAreaElement &&
                        element.getClientRects().length
                    ) {
                        element.focus();
                        return;
                    }
                }
                document.getElementById("composer")?.focus();
            });
        } catch (error) {
            if (current() && fork.get().result === saved) {
                setProblem(
                    error instanceof Error && error.message === "SessionLimit"
                        ? "Close a session in Settings, then open the saved timeline from the Library."
                        : "This timeline is saved. Try opening it again here or from the Story Library.",
                );
            }
        } finally {
            openingRef.current = false;
            setOpening(false);
        }
    };

    const create = async () => {
        if (
            !mode ||
            atCapacity() ||
            unavailable ||
            busy ||
            unresolved ||
            editBlank ||
            editTooLong ||
            !editChanged ||
            !current() ||
            fork.get() !== state
        )
            return;
        setProblem(null);
        const prepared = state.request;
        await fork.refreshBoundaries(context);
        const refreshed = fork.get();
        if (
            !current() ||
            atCapacity() ||
            refreshed.request !== prepared ||
            refreshed.busy ||
            refreshed.boundaryBusy
        )
            return;
        const catalog = refreshed.boundaryCatalog;
        if (
            refreshed.boundaryError ||
            !catalog?.boundaries.includes(range.before) ||
            !catalog.boundaries.includes(range.after)
        ) {
            setProblem(
                "The story could not verify this turn’s saved boundaries. Try again.",
            );
            return;
        }
        const activeRequest =
            prepared === request &&
            !refreshed.lookupOnly &&
            prepared?.expected_parent_revision === context.revision;
        if (!activeRequest) {
            fork.prepareFromCatalog(
                at,
                "turn-" + mode + "-" + crypto.randomUUID(),
                context,
                catalog,
            );
        }
        const ready = fork.get();
        if (
            !current() ||
            atCapacity() ||
            ready.error ||
            !ready.request ||
            ready.status === "uncertain" ||
            forkMode(ready.request, play, range) !== mode ||
            (!activeRequest && ready.request === prepared)
        ) {
            if (current())
                setProblem(
                    "The alternate timeline could not be prepared. Try again.",
                );
            return;
        }
        const exact = ready.request;
        fork.setConsent(true);
        await fork.confirmExact(exact, context);
        const completed = fork.get();
        if (current() && completed.request === exact && completed.result)
            await open(completed.result, mode === "edit");
    };

    const choose = (next: ForkMode) => {
        setMode(next);
        setProblem(null);
    };

    return (
        <div
            className="reader-turn-option-group"
            role="group"
            aria-label="Timeline options"
        >
            {blocked && (
                <p role="status">
                    All {sessionLimit} sessions are open. Select another open
                    session in the Library. In Settings, choose Close session
                    and keep save. Then return to this timeline.
                </p>
            )}
            <div className="reader-turn-option-actions">
                <button
                    type="button"
                    aria-expanded={mode === "edit"}
                    disabled={unavailable || busy || blocked}
                    onClick={() => choose("edit")}
                >
                    Edit turn
                </button>
                <button
                    type="button"
                    aria-expanded={mode === "continue"}
                    disabled={unavailable || busy || blocked}
                    onClick={() => choose("continue")}
                >
                    Continue from here
                </button>
            </div>
            {mode === "edit" && (
                <>
                    <p>
                        Open a separate timeline just before this turn. Review
                        and send the revised input there. This timeline stays in
                        the Story Library.
                    </p>
                    <div className="reader-turn-option-field">
                        <label htmlFor={editId}>
                            {original.kind === "goal"
                                ? "Revised goal"
                                : original.kind === "dialogue"
                                  ? "Revised dialogue"
                                  : "Revised action"}
                        </label>
                        <textarea
                            ref={editField}
                            id={editId}
                            rows={3}
                            value={draft}
                            disabled={unavailable || busy || blocked}
                            onChange={(event) => setDraft(event.target.value)}
                        />
                    </div>
                    {original.reconstructed && (
                        <p>
                            {original.text
                                ? "The saved action is shown as a draft you can revise."
                                : "Write the action you want to take in the new timeline."}
                        </p>
                    )}
                    {editTooLong && (
                        <p role="status">
                            Shorten the revised input before continuing.
                        </p>
                    )}
                </>
            )}
            {mode === "continue" && (
                <p>
                    Open a separate timeline just after this turn. Later turns
                    stay in this timeline in the Story Library.
                </p>
            )}
            {mode && !result && !unresolved && !needsLookup && (
                <button
                    type="button"
                    className="primary"
                    ref={createButton}
                    disabled={
                        unavailable ||
                        busy ||
                        blocked ||
                        editTooLong ||
                        editBlank ||
                        !editChanged
                    }
                    onClick={() => void create()}
                >
                    {mode === "edit"
                        ? "Create timeline for edit"
                        : "Create alternate timeline"}
                </button>
            )}
            {state.boundaryBusy && mode && (
                <p role="status">Checking the saved turn.</p>
            )}
            {state.status === "pending" && request && (
                <>
                    <p role="status">Saving the alternate timeline.</p>
                    <button
                        type="button"
                        disabled={!state.busy}
                        onClick={() => {
                            if (current() && fork.get() === state)
                                void fork.cancel();
                        }}
                    >
                        Cancel timeline setup
                    </button>
                </>
            )}
            {needsLookup && (
                <>
                    <p role="status">
                        {state.status === "uncertain"
                            ? "The save could not be confirmed."
                            : "Check whether the alternate timeline was saved."}
                    </p>
                    <button
                        type="button"
                        disabled={unavailable || busy}
                        onClick={() => {
                            if (current() && fork.get() === state)
                                void fork.lookup();
                        }}
                    >
                        Check for saved timeline
                    </button>
                </>
            )}
            {unresolved && !request && mode && (
                <p role="status">
                    Finish checking the earlier timeline request before saving
                    another.
                </p>
            )}
            {state.status === "not_found" && request && (
                <p role="status">No saved timeline was found.</p>
            )}
            {result && (
                <>
                    <p role="status">
                        {opening
                            ? "Opening the alternate timeline."
                            : "The alternate timeline is saved."}
                    </p>
                    <button
                        type="button"
                        disabled={unavailable || busy}
                        onClick={() => {
                            if (current() && fork.get() === state)
                                void open(
                                    result,
                                    mode === "edit" &&
                                        result.head_revision === at &&
                                        !editBlank &&
                                        !editTooLong &&
                                        editChanged,
                                );
                        }}
                    >
                        Open saved timeline
                    </button>
                </>
            )}
            {problem && <p role="alert">{problem}</p>}
        </div>
    );
}
