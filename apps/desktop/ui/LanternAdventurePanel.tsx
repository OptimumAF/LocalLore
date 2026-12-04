import {
    useEffect,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
    useSyncExternalStore,
} from "react";
import { AdventureInput, latestPrivateReply } from "./AdventureInput";
import type { Controller } from "./controller";
import { fieldworkResult, projectFieldPlaces } from "./field-places";
import type { ForkController } from "./fork-controller";
import { hasFrontierLead, projectFrontierWorld } from "./frontier-world";
import { GoalEntry, GoalTools } from "./GoalPlay";
import { projectAdventureWorld, projectGoalWorld } from "./goal-world";
import {
    LANTERN_QUAY_OPENING,
    projectLanternAdventure,
} from "./lantern-adventure";
import type { LanternAdventure } from "./lantern-adventure";
import {
    MemorySheet,
    memorySheetId,
    type MemorySheetHandle,
} from "./MemorySheet";
import { sameScope, type PlayView } from "./model";
import {
    rememberReaderBookmark,
    restoreReaderBookmark,
    revealNewReaderReply,
} from "./reader-bookmark";
import {
    readerScope,
    readerSession,
    recoverReaderTurn,
    retryReaderTurn,
    useReaderDrafts,
} from "./reader-session";
import {
    type OpenCharacter,
    ReaderPortrait,
    ReaderScene,
    ReaderSpeaker,
    ReaderTranscript,
    readerTurnId,
} from "./ReaderTranscript";
import { StoryReader } from "./StoryReader";

const placeArt = new Map([
    ["quay", { src: "/media/quay.webp", position: "center 48%" }],
    ["tower", { src: "/media/tower.webp", position: "center 11%" }],
    ["pier", { src: "/media/pier.webp", position: "center 48%" }],
    ["bellwake-isle", { src: "/media/island.webp", position: "center 34%" }],
]);

const turnErrors: Record<string, string> = {
    ClarificationRequired:
        "What do you want to try here? Name the place, person, or object you mean.",
    Inventory: "You reach for what you need, but you aren't carrying it.",
    Location: "You can't reach that from here. Where do you want to go?",
    Resource: "You don't have enough energy for that right now.",
    Ability: "You haven't learned how to do that yet.",
    Knowledge: "You need to learn more before you can do that.",
    Rule: "You can't do that under the current conditions. What will you try next?",
    UnknownReference:
        "You can't find what you're looking for here. Can you be more specific?",
    ModelUnavailable:
        "The local model is unavailable. You can choose a suggested action or try again when the model is ready.",
};

const pendingMessages: Record<string, string> = {
    generating: "Writing the next turn…",
    cancelling: "Cancelling the turn…",
    recovering: "Checking the last turn…",
};

type AdventurePanelProps = {
    controller: Controller;
    play: PlayView;
    fork?: ForkController;
    onOpenTimeline?: () => void;
    onModelSettings?: () => void;
    onNewStory?: () => void;
};

function Journal({
    entries,
    sources,
    onOpenTurn,
}: {
    entries: LanternAdventure["journal"];
    sources: ReadonlyMap<number, { id: string; turn: number }>;
    onOpenTurn: (sequence: number) => void;
}) {
    if (!entries.length) return null;
    return (
        <details className="reader-options reader-journal">
            <summary>Journal</summary>
            <ul>
                {entries.map((entry, index) => {
                    const source = sources.get(entry.sequence);
                    return (
                        <li key={entry.sequence + "-" + index}>
                            {entry.text}
                            {source && (
                                <button
                                    className="reader-source-link"
                                    type="button"
                                    onClick={() => onOpenTurn(entry.sequence)}
                                >
                                    View turn {source.turn}
                                </button>
                            )}
                        </li>
                    );
                })}
            </ul>
        </details>
    );
}

function ReaderCampaign({
    controller: c,
    play,
    fork,
    onOpenTimeline,
    onModelSettings,
    onNewStory,
    base,
    authoredNarration,
}: AdventurePanelProps & {
    base: LanternAdventure;
    authoredNarration: ReadonlyMap<number, string>;
}) {
    const state = useSyncExternalStore(c.subscribe, c.get, c.get);
    const session = readerSession(c, play);
    const displayed = useRef({ session, revision: play.revision });
    const { text: drafts } = useReaderDrafts(c, play);
    const history = useRef<HTMLDivElement>(null);
    const memorySheet = useRef<MemorySheetHandle>(null);
    const draftInput = useRef<HTMLTextAreaElement>(null);
    const [toolsOpen, setToolsOpen] = useState(drafts.goal !== undefined);
    const [nearLatest, setNearLatest] = useState(
        session.scroll?.nearLatest ?? true,
    );
    const [sourceReturn, setSourceReturn] = useState(session.sourceReturn);
    const [sourceFocus, setSourceFocus] = useState(() =>
        session.sourceId ? { id: session.sourceId } : null,
    );
    const sources = useMemo(() => {
        const indexed = new Map<number, { id: string; turn: number }>();
        play.receipts.forEach((receipt, index) => {
            const id = readerTurnId(receipt);
            for (const event of receipt.events)
                indexed.set(event.sequence, { id, turn: index + 1 });
        });
        return indexed;
    }, [play.receipts]);
    const pending = state.pending !== null;
    const uncertain = state.visibleError === "TransportUnknown";
    const disabled = state.starting || pending || uncertain;
    const incompleteModel = Boolean(state.model?.bundled && !state.model.imported);
    const waitingForModel = state.modelBusy || incompleteModel;
    const frontier = projectFrontierWorld(play);
    const field = projectFieldPlaces(play);
    const fieldResult = fieldworkResult(play);
    const frontierOpen = hasFrontierLead(play);
    const adventure = projectAdventureWorld(play, base, frontier, field);
    const { followup, ending } = adventure;
    const goal = projectGoalWorld(play, base, frontier, field);
    const activeGoal = goal?.goal.status === "active" ? goal : null;
    const scene =
        activeGoal ??
        (goal?.goal.status === "completed" &&
        goal.goal.updated_at === play.revision
            ? goal
            : adventure);
    const watchTitle = !activeGoal && !frontierOpen && followup?.title;
    const objective = activeGoal?.goal.text ?? scene.objective;
    const lead = activeGoal ? activeGoal.lead : adventure.lead;
    const journal = goal
        ? [...goal.journal, ...adventure.journal].sort(
              (a, b) => b.sequence - a.sequence,
          )
        : adventure.journal;
    const watchFinished =
        followup?.status === "kept" || followup?.status === "rehearsed";
    const latest = play.receipts.at(-1);
    const earlierProse = latest
        ? Array.from(authoredNarration.entries())
              .reverse()
              .find(
                  ([sequence]) => sequence <= latest.request.expected_revision,
              )?.[1]
        : undefined;
    const currentScene = [
        ...scene.scene.split("\n\n").filter((text) => text !== earlierProse),
        scene === adventure && watchFinished ? followup?.text : undefined,
    ]
        .filter(Boolean)
        .join("\n\n");
    const privateReply = !activeGoal
        ? latestPrivateReply(play, scene.people)
        : null;
    const turn = state.turnStatus;
    const previousDraft = session.attempt?.draft;
    const canRetry =
        !disabled &&
        session.attempt?.revision === play.revision &&
        (!previousDraft || drafts[previousDraft.kind] === previousDraft.text) &&
        turn?.expected_revision === play.revision &&
        sameScope(turn.scope, play.scope) &&
        (turn.phase === "failed" || turn.phase === "cancelled");
    const failedProviderTurn =
        canRetry && turn.phase === "failed" && turn.error === "Provider"
            ? turn.turn
            : null;
    useEffect(() => {
        if (failedProviderTurn) void c.refreshModel();
    }, [c, failedProviderTurn]);
    const localDialogueStopped =
        failedProviderTurn !== null &&
        !state.model?.loaded &&
        state.model?.resident &&
        state.model.phase === "failed" &&
        state.model.error === "Runtime";
    const restartingDialogue = failedProviderTurn !== null && state.modelBusy;
    const showObjective = Boolean(
        activeGoal || scene === adventure || frontierOpen,
    );

    const rememberScroll = () => {
        const area = history.current;
        if (!area || area.clientHeight === 0 || session.sourceId) return;
        const latest =
            area.scrollHeight - area.clientHeight - area.scrollTop < 56;
        session.scroll = { top: area.scrollTop, nearLatest: latest };
        setNearLatest(latest);
        rememberReaderBookmark(
            session.bookmarkKey,
            play.revision,
            area,
            latest,
        );
    };

    useLayoutEffect(() => {
        const area = history.current;
        const previous = displayed.current;
        displayed.current = { session, revision: play.revision };
        if (!area || session.sourceId) return;
        if (session.bookmark) {
            restoreReaderBookmark(area, session.bookmark);
            session.bookmark = null;
            session.scroll = { top: area.scrollTop, nearLatest: false };
            return;
        }
        if (session.scroll?.nearLatest === false || !play.receipts.length) {
            area.scrollTop = session.scroll?.top ?? 0;
        } else if (
            previous.session === session &&
            previous.revision < play.revision
        ) {
            revealNewReaderReply(area);
            rememberScroll();
        } else {
            area.scrollTop = area.scrollHeight;
        }
    }, [session, play.revision]);

    useLayoutEffect(() => {
        const area = history.current;
        if (!area || typeof ResizeObserver === "undefined") return;
        const resize = new ResizeObserver(() => {
            if (
                area.clientHeight &&
                play.receipts.length &&
                !session.sourceId &&
                session.scroll?.nearLatest !== false
            )
                area.scrollTop = area.scrollHeight;
        });
        resize.observe(area);
        return () => resize.disconnect();
    }, [session, play.receipts.length]);

    useLayoutEffect(() => {
        const area = history.current;
        const node = sourceFocus && document.getElementById(sourceFocus.id);
        if (!area || !node || !area.contains(node)) return;
        area.scrollTop +=
            node.getBoundingClientRect().top -
            area.getBoundingClientRect().top -
            12;
        node.focus({ preventScroll: true });
    }, [sourceFocus]);

    const openTurn = (sequence: number) => {
        const area = history.current;
        const source = sources.get(sequence);
        if (!area || !source) return;
        session.sourceReturn ??= area.scrollTop;
        session.sourceId = source.id;
        setSourceReturn(session.sourceReturn);
        setSourceFocus({ id: source.id });
        setToolsOpen(false);
    };
    const leaveSource = (latest: boolean) => {
        const area = history.current;
        if (!area) return;
        const returnTop = session.sourceReturn;
        session.sourceId = undefined;
        session.sourceReturn = null;
        setSourceFocus(null);
        setSourceReturn(null);
        area.focus({ preventScroll: true });
        area.scrollTop = latest
            ? area.scrollHeight
            : (returnTop ?? area.scrollTop);
        rememberScroll();
    };
    const openCharacter: OpenCharacter = (id, opener) =>
        memorySheet.current?.openCharacter(id, opener);
    const finishTools = () => {
        setToolsOpen(false);
        draftInput.current?.focus({ preventScroll: true });
    };

    const sceneContext = (
        <div className="reader-current-context">
            {showObjective && (
                <aside className="reader-lead" aria-label="Current objective">
                    <h2>{activeGoal ? "Goal" : "Objective"}</h2>
                    <p>{objective}</p>
                    {activeGoal && activeGoal.objective !== objective && (
                        <p>{activeGoal.objective}</p>
                    )}
                    {lead && lead !== scene.objective && <p>{lead}</p>}
                </aside>
            )}
            {!showObjective && lead && lead !== scene.objective && (
                <aside className="reader-lead" aria-label="Next lead">
                    <p>{lead}</p>
                </aside>
            )}
            {!activeGoal && goal && (
                <section className="reader-lead">
                    <h2>
                        {goal.goal.status === "completed"
                            ? "Goal completed"
                            : "Goal abandoned"}
                    </h2>
                    <p>{goal.goal.text}</p>
                    {fieldResult && <p>{fieldResult}</p>}
                    {goal.goal.status === "completed" &&
                        goal.lead &&
                        goal.lead !== lead && <p>{goal.lead}</p>}
                </section>
            )}
        </div>
    );
    const composerStatus = (
        <>
            {waitingForModel && !pending && !canRetry && (
                <div className="reader-model-line">
                    <span role="status">
                        {state.modelBusy
                            ? "Preparing local dialogue. Your draft stays here."
                            : "The included model is incomplete. Your draft stays here."}
                    </span>
                    {incompleteModel && !state.modelBusy && onModelSettings && (
                        <button type="button" className="shell-text-button" onClick={onModelSettings}>
                            Recover local dialogue
                        </button>
                    )}
                </div>
            )}
            {((!nearLatest && play.receipts.length > 0) ||
                sourceReturn !== null) && (
                <div className="reader-navigation">
                    {(!nearLatest || sourceReturn !== null) &&
                        play.receipts.length > 0 && (
                            <button
                                type="button"
                                className="reader-jump"
                                onClick={() => leaveSource(true)}
                            >
                                Jump to latest
                            </button>
                        )}
                    {sourceReturn !== null && (
                        <button
                            type="button"
                            className="reader-jump"
                            onClick={() => leaveSource(false)}
                        >
                            Return to reading position
                        </button>
                    )}
                </div>
            )}
            {pending && (
                <div className="reader-status">
                    <span role="status">
                        {pendingMessages[state.pending!.stage] ??
                            "Resolving your turn…"}
                    </span>
                    <button
                        type="button"
                        disabled={state.pending?.stage === "cancelling"}
                        onClick={() => void c.cancel()}
                    >
                        Cancel turn
                    </button>
                </div>
            )}
            {state.visibleError && (
                <div className="reader-status">
                    <span role="alert">
                        {uncertain
                            ? "The result of your last turn is uncertain."
                            : localDialogueStopped &&
                                state.visibleError === "Provider"
                              ? "Local dialogue stopped. Your draft is still here."
                              : Object.hasOwn(turnErrors, state.visibleError)
                                ? turnErrors[state.visibleError]
                                : "Your last turn could not be completed."}
                    </span>
                    {uncertain && (
                        <button
                            type="button"
                            disabled={pending}
                            onClick={() => void recoverReaderTurn(c, play)}
                        >
                            Check last turn
                        </button>
                    )}
                </div>
            )}
            {canRetry && (
                <div className="reader-status">
                    {turn.phase === "cancelled" && (
                        <span role="status">Turn cancelled. Draft kept.</span>
                    )}
                    {restartingDialogue ? (
                        <span role="status">Restarting local dialogue…</span>
                    ) : localDialogueStopped ? (
                        <button
                            type="button"
                            onClick={() => void c.startReaderModel()}
                        >
                            Restart local dialogue
                        </button>
                    ) : null}
                    <button
                        type="button"
                        disabled={localDialogueStopped || restartingDialogue}
                        onClick={() => void retryReaderTurn(c, play)}
                    >
                        Retry turn
                    </button>
                </div>
            )}
        </>
    );

    return (
        <StoryReader
            className="lantern-adventure"
            historyRef={history}
            onHistoryScroll={rememberScroll}
            headerArt={placeArt.get(adventure.locationId)}
            header={
                <>
                    <div className="reader-location">
                        <h1>{watchTitle || scene.location}</h1>
                        {(watchTitle || scene.location !== "Lantern Quay") && (
                            <p>
                                {watchTitle ? scene.location : "Lantern Quay"}
                            </p>
                        )}
                    </div>
                    <MemorySheet
                        sheetRef={memorySheet}
                        play={play}
                        currentGoal={objective}
                        onOpenTurn={openTurn}
                    />
                </>
            }
            composer={
                <AdventureInput
                    adventure={adventure}
                    activeGoal={activeGoal}
                    play={play}
                    controller={c}
                    disabled={disabled}
                    modelLoaded={Boolean(state.model?.loaded)}
                    waitingForModel={waitingForModel}
                    toolsOpen={toolsOpen}
                    setToolsOpen={setToolsOpen}
                    draftInput={draftInput}
                    status={composerStatus}
                    tools={
                        <>
                            {showObjective || lead || goal
                                ? sceneContext
                                : null}
                            {activeGoal ? (
                                <GoalTools
                                    key={activeGoal.goal.started_at}
                                    controller={c}
                                    play={play}
                                    world={activeGoal}
                                    disabled={disabled}
                                    onAccepted={finishTools}
                                />
                            ) : (
                                <details
                                    className="reader-options"
                                    open={
                                        drafts.goal !== undefined || undefined
                                    }
                                >
                                    <summary>
                                        {goal
                                            ? "Set another goal"
                                            : "Set a goal"}
                                    </summary>
                                    <GoalEntry
                                        key={goal?.goal.updated_at ?? "first"}
                                        controller={c}
                                        play={play}
                                        disabled={disabled}
                                        another={Boolean(goal)}
                                        onAccepted={finishTools}
                                    />
                                </details>
                            )}
                            <Journal
                                entries={journal}
                                sources={sources}
                                onOpenTurn={openTurn}
                            />
                            {!!scene.people.length && (
                                <details className="reader-options">
                                    <summary>People here</summary>
                                    <ul
                                        className="reader-presence"
                                        aria-label="People here"
                                    >
                                        {scene.people.map((person) => (
                                            <li key={person}>
                                                <ReaderSpeaker
                                                    speaker={person}
                                                    onOpenCharacter={
                                                        openCharacter
                                                    }
                                                >
                                                    <ReaderPortrait
                                                        speaker={person}
                                                    />
                                                    {person}
                                                </ReaderSpeaker>
                                            </li>
                                        ))}
                                    </ul>
                                </details>
                            )}
                            <div className="reader-tool-actions">
                                <button
                                    type="button"
                                    aria-haspopup="dialog"
                                    aria-controls={memorySheetId}
                                    onClick={(event) =>
                                        memorySheet.current?.openPlayer(
                                            event.currentTarget,
                                        )
                                    }
                                >
                                    Player sheet
                                </button>
                                <button
                                    type="button"
                                    aria-haspopup="dialog"
                                    aria-controls={memorySheetId}
                                    onClick={(event) =>
                                        memorySheet.current?.openCharacters(
                                            event.currentTarget,
                                        )
                                    }
                                >
                                    Characters
                                </button>
                                {onOpenTimeline && (
                                    <button
                                        type="button"
                                        onClick={onOpenTimeline}
                                    >
                                        Timelines
                                    </button>
                                )}
                            </div>
                        </>
                    }
                />
            }
        >
            <section className="reader-opening" aria-label="Opening scene">
                <div className="reader-cover">
                    <img
                        src="media/quay.webp"
                        alt="Lantern Quay at dusk, seen from across the harbor"
                    />
                </div>
                <ReaderScene
                    text={LANTERN_QUAY_OPENING}
                    onOpenCharacter={openCharacter}
                />
            </section>
            {!latest && sceneContext}
            <ReaderTranscript
                controller={c}
                fork={fork}
                play={play}
                disabled={disabled}
                authoredNarration={authoredNarration}
                currentScene={currentScene}
                privateReply={privateReply}
                sourceId={sourceFocus?.id}
                onOpenCharacter={openCharacter}
            />
            {!activeGoal && ending && (
                <section className="reader-ending">
                    {followup ? (
                        <details className="reader-options">
                            <summary>Ferry rescue ending</summary>
                            <h2>{ending.title}</h2>
                            <ReaderScene
                                text={ending.text}
                                onOpenCharacter={openCharacter}
                            />
                        </details>
                    ) : (
                        <>
                            <h2>{ending.title}</h2>
                            <ReaderScene
                                text={ending.text}
                                onOpenCharacter={openCharacter}
                            />
                        </>
                    )}
                    <button
                        type="button"
                        disabled={disabled}
                        onClick={onNewStory ?? (() => void c.createAdventure())}
                    >
                        {onNewStory ? "Playthroughs" : "Start another story"}
                    </button>
                </section>
            )}
        </StoryReader>
    );
}

export function LanternAdventurePanel(props: AdventurePanelProps) {
    const { play } = props;
    const { base, authoredNarration } = useMemo(() => {
        const authoredNarration = new Map<number, string>();
        const base = projectLanternAdventure(
            play,
            play.receipts,
            undefined,
            (sequence, text) => {
                authoredNarration.set(sequence, text);
            },
        );
        return { base, authoredNarration };
    }, [play]);
    if (!base)
        return (
            <section
                id="composer"
                className="lantern-adventure reader-shell"
                tabIndex={-1}
            >
                <h1>Lantern Quay</h1>
                <p role="alert">This saved scene could not be opened.</p>
            </section>
        );
    return (
        <ReaderCampaign
            key={readerScope(play)}
            {...props}
            base={base}
            authoredNarration={authoredNarration}
        />
    );
}
