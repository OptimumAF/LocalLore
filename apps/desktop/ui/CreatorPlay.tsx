import { correctionSpeakerProblem, handoffAddress, privateAddress, useNamedAudience } from "./useNamedAudience";
import {
    ReaderInventory,
    ReaderRelationships,
    ReaderTimeline,
} from "./ReaderConnections";
import { CastDirectory } from "./CastDirectory";
import { CreatorHistoryRecord } from "./CreatorHistoryRecord";
import { CharacterStatus } from "./CharacterStatus";
import {
    useEffect,
    useId,
    useLayoutEffect,
    useRef,
    useState,
    useSyncExternalStore,
    type ReactNode,
} from "react";
import { AuthoredPersonaEditor, useAuthoredPersona } from "./AuthoredPersona";
import {
    AuthoredEnding,
    AuthoredResponse,
    AuthoredTurnControls,
} from "./AuthoredResponse";
import {
    HandoffReplies,
    LatestExchangeLink,
    AuthoredSceneArt,
    AuthoredStoryRecord,
    EarlierExchangeContext,
    AuthoredTurnReceipt,
    CreatorSource,
} from "./AuthoredStoryRecord";
import {
    creatorOpenings,
    creatorSessionName,
    creatorSessionOpening,
    readCreatorSessions,
    type CreatorForkPoint,
} from "./authored-sessions";
import type { CreatorTitle } from "./creator-library";
import type { CreatorEndingValue } from "./creator-play-effects";
import {
    acceptCreatorExchange,
    closeCreator,
    creatorActorHere,
    creatorCast,
    creatorDepartureAfterLine,
    creatorPlayError,
    creatorRequest,
    creatorTravelRequest,
    creatorTravelHandoff,
    creatorTurnInterpretationKey,
    creatorTurnVoiceKey,
    creatorWrittenDestination,
    playerWords,
    parseConfirmedCreatorInterpretation,
    parseCreatorDraftClarification,
    parseSavedCreatorTurnVoice,
    localReplyFailed,
    readCreatorHistory,
    readCreatorInterpretation,
    readCreatorKnowledge,
    readCreatorTurnVoice,
    resumeCreator,
    type ConfirmedCreatorInterpretation,
    type CreatorActor,
    type CreatorCandidate,
    type CreatorDraftClarification,
    type CreatorExchange,
    type CreatorHistory,
    type CreatorKnowledge,
    type CreatorSession,
} from "./creator-play";
import {
    getPlayerPreference,
    getPlayerPreferenceEdit,
    replyLengthKey,
    subscribePlayerPreferences,
    timelineNamePrefix,
    writePlayerPreference,
} from "./desktop-preferences";
import { type ModelState, type Request, type Scope } from "./model";
import { modelStatus } from "./player-model-status";
import { PlayerNotes } from "./PlayerNotes";
import {
    captureReadingPlace,
    readReaderBookmark,
    readerBookmarkKey,
    rememberReaderBookmark,
    restoreReaderBookmark,
    revealNewReaderReply,
    type ReaderBookmark,
} from "./reader-bookmark";
import {
    readerDraftKey,
    readLocalDraft,
    writeLocalDraft,
    type DraftSlot,
    type DraftSelection,
} from "./reader-drafts";
import { ReaderPortrait, ReaderVoice } from "./ReaderTranscript";
import {
    readTimelineNames,
    scopeKey,
    timelineNameLimit,
} from "./shell-catalog";
import { StoryComposer, StoryReader } from "./StoryReader";
import type { TimelineBranch } from "./timeline-model";

export function CreatorSessionList({
    title,
    current,
    includeOriginal = true,
    opening,
    onOpen,
    onNew,
    allowOpeningChoice = false,
}: {
    title: CreatorTitle;
    current?: string;
    includeOriginal?: boolean;
    opening: boolean;
    onOpen: (branch: string) => void;
    onNew: (openingId?: string) => void;
    allowOpeningChoice?: boolean;
}) {
    const [rows, setRows] = useState<readonly TimelineBranch[]>();
    const [unavailable, setUnavailable] = useState(false);
    const [attempt, setAttempt] = useState(0);
    const [openingId, setOpeningId] = useState("");
    const descriptionPrefix = useId();
    const openings = allowOpeningChoice ? creatorOpenings(title) : [];
    useEffect(() => {
        let active = true;
        setRows(undefined);
        setUnavailable(false);
        void readCreatorSessions(title).then(
            (sessions) => {
                if (active) setRows(sessions);
            },
            () => {
                if (active) setUnavailable(true);
            },
        );
        return () => {
            active = false;
        };
    }, [title.scope.story, title.scope.branch, attempt]);

    const names = readTimelineNames();
    const visible = rows?.filter(
        ({ scope }) => includeOriginal || scope.branch !== title.scope.branch,
    );
    // Reserve actual names before numbering repeated ones. A player may
    // already have called another branch "Rehearsal 2".
    const labels = new Map(
        visible?.map(({ scope }) => [
            scope.branch,
            names.get(scopeKey(scope)) ??
                creatorSessionName(title, scope.branch),
        ]),
    );
    const reserved = new Set(labels.values());
    const counts = new Map<string, number>();
    for (const [branch, label] of labels) {
        let count = (counts.get(label) ?? 0) + 1;
        if (count > 1) {
            while (reserved.has(`${label} ${count}`)) count++;
            labels.set(branch, `${label} ${count}`);
        }
        counts.set(label, count);
    }
    return (
        <section className="creator-sessions" aria-label="Saved sessions">
            {!!openings.length && (
                <label className="authored-opening-choice">
                    Opening for new session
                    <select
                        value={openingId}
                        disabled={opening}
                        onChange={(event) =>
                            setOpeningId(event.currentTarget.value)
                        }
                    >
                        <option value="">Original opening</option>
                        {openings.map(({ id, title }) => (
                            <option key={id} value={id}>
                                {title}
                            </option>
                        ))}
                    </select>
                </label>
            )}
            <button
                type="button"
                className="shell-secondary"
                disabled={opening || !rows}
                onClick={() => onNew(openingId || undefined)}
            >
                {opening ? "Opening session" : "New session"}
            </button>
            {unavailable ? (
                <p role="alert">
                    Couldn't load saved sessions.{" "}
                    <button
                        type="button"
                        className="shell-secondary"
                        onClick={() => setAttempt((previous) => previous + 1)}
                    >
                        Retry
                    </button>
                </p>
            ) : !visible ? (
                <p role="status">Loading saved sessions.</p>
            ) : visible.length > 0 ? (
                <ul className="shell-timeline-list">
                    {visible.map((row, index) => {
                        const { scope, parent_branch, fork_revision } = row;
                        const name = labels.get(scope.branch);
                        const description = `${descriptionPrefix}-source-${index}`;
                        const parent = parent_branch
                            ? labels.get(parent_branch) ?? "an earlier session"
                            : null;
                        return (
                            <li key={scope.branch}>
                                <div>
                                    <strong>{name}</strong>
                                    <small id={description}>
                                        {!parent
                                            ? "Original"
                                            : fork_revision === 0
                                              ? `Opening · From ${parent} at step 0`
                                              : `From ${parent} at step ${fork_revision}`}
                                        {" · Saved step "}
                                        {row.revision}
                                    </small>
                                </div>
                                {scope.branch === current ? (
                                    <span aria-current="true">Current</span>
                                ) : (
                                    <button
                                        type="button"
                                        aria-label={`Open ${name}`}
                                        aria-describedby={description}
                                        className="shell-secondary"
                                        disabled={opening}
                                        onClick={() => onOpen(scope.branch)}
                                    >
                                        Open
                                    </button>
                                )}
                            </li>
                        );
                    })}
                </ul>
            ) : null}
        </section>
    );
}
type CreatorPlayProps = {
    sessionNaming?: ReactNode;
    title: CreatorTitle;
    branch: string;
    initialDraft?: string;
    editAudience?: { speaker: string; listeners: string[] };
    opening: boolean;
    onOpenSession: (branch: string) => void;
    onFork: (point?: CreatorForkPoint, draft?: string) => void;
    onSending: (sending: boolean) => void;
    onModelSettings: () => void;
    onLoadModel: () => void;
    onRefreshModel: () => Promise<void>;
    onCancelModel: () => void;
    modelCancelReady: boolean;
    model: ModelState | null;
    modelBusy: boolean;
};

type SheetKind =
    | "cast"
    | "gallery"
    | "character"
    | "player"
    | "world"
    | "notes"
    | "sessions"
    | "record"
    | "inventory"
    | "timeline"
    | "relationships"
    | "openings"
    | "abilities";

// The archive carries the exchange, but local drafts and audience preferences
// stay on the original device. Only infer a reply to one present visitor.
function arrivalSpeaker(history: CreatorHistory) {
    const last = history.exchanges.at(-1);
    if (!last?.arrival || last.earlierArrivalVoices?.length) return;
    const visitor = last.arrivalVoice?.actor;
    if (visitor && history.creator?.direction?.partners[visitor.id]?.role === "visiting" &&
        creatorActorHere(visitor, history.actor.placeId, history.scheduledActorPresence)) {
        return visitor;
    }
}

// If the player quit after committing a decision but before hearing it,
// recover the voice on that receipt. Never resubmit the signed action.
function decisionReply(exchange: CreatorExchange | undefined) {
    const outcome = exchange?.creator;
    if (outcome?.ending) {
        // Keep a private instructor's terms out of a group conversation.
        if (exchange?.listenerIds?.length === 1 && outcome.gameplay?.length === 1
            && outcome.gameplay[0].title === "Invitation answered") return true;
        if (!outcome.gameplay?.length && !outcome.stats.length && !outcome.notes.length
            && !outcome.scenes?.length && outcome.ending.epilogue?.trim()) return true;
    }
    return exchange?.creator?.gameplay?.some(effect => [
        "Invitation record", "Assignment completed", "Completed assignment",
        "Witness offers a handoff", "Witness signs the handoff",
        "Witness keeps the account private",
    ].includes(effect.title)) === true;
}

type PendingExchange = { request: Request; committed: boolean; expectVoice?: boolean; arrivalDraft?: string };
type ReaderDraft = {
    text: string;
    pending: PendingExchange | null;
    original?: string;
    confirmed?: ConfirmedCreatorInterpretation;
    clarification?: CreatorDraftClarification;
};

function draftSlots(
    title: CreatorTitle,
    actor: CreatorActor,
): Record<"reply" | "original" | "confirmed" | "clarification", DraftSlot> {
    const base: { reply: DraftSlot; original: DraftSlot } =
        actor.id === title.speaker
            ? { reply: "reply", original: "dialogue:authored-original" }
            : {
                  reply: `dialogue:${actor.id}`,
                  original: `dialogue:original-${actor.id}`,
              };
    return {
        ...base,
        confirmed: `dialogue:interpretation-${actor.id}`,
        clarification: `dialogue:clarification-${actor.id}`,
    };
}

async function saveAcceptedInterpretation(
    scope: Scope,
    playerId: string,
    exchange: CreatorExchange | undefined,
    confirmed: ConfirmedCreatorInterpretation | undefined,
) {
    if (
        !exchange ||
        exchange.arrival ||
        exchange.interpretation ||
        !confirmed ||
        exchange.input !== confirmed.accepted ||
        confirmed.original.trim() === exchange.input
    )
        return;
    const key = creatorTurnInterpretationKey(scope, playerId, exchange);
    await writePlayerPreference(key, JSON.stringify(confirmed)).catch(() => {});
}
type ReadingPosition = {
    mark: ReaderBookmark;
    opener: HTMLElement | null;
    draft?: {
        audience: string;
        text: string;
        start: number;
        end: number;
        direction: HTMLTextAreaElement["selectionDirection"];
        scroll: number;
    };
};

const utf8 = new TextEncoder();
const characterLimit = 1600;
const byteLimit = 2048;
const uncertainFailures = new Set([
    "Transport",
    "TransportUnknown",
    "Wire",
    "Busy",
    "Internal",
]);

export function CreatorPlay(props: CreatorPlayProps) {
    const key = JSON.stringify([props.title.scope.story, props.branch]);
    return <CreatorConversation key={key} {...props} />;
}

function CreatorSheet({
    heading,
    quickView,
    onClose,
    children,
}: {
    heading: string;
    quickView: boolean;
    onClose: () => void;
    children: ReactNode;
}) {
    const id = useId();
    const dialog = useRef<HTMLDialogElement>(null);
    const closeButton = useRef<HTMLButtonElement>(null);
    useLayoutEffect(() => {
        dialog.current?.showModal();
        closeButton.current?.focus({ preventScroll: true });
    }, []);

    return (
        <dialog
            ref={dialog}
            className="memory-sheet authored-sheet"
            closedby={quickView ? "any" : "closerequest"}
            aria-labelledby={id}
            onClose={event => {
                if (event.target === event.currentTarget) onClose();
            }}
        >
            <header className="sheet-header">
                <h2 id={id}>{heading}</h2>
                <button
                    ref={closeButton}
                    type="button"
                    onClick={() => dialog.current?.close()}
                >
                    Close
                </button>
            </header>
            <div className="sheet-body sheet-content">{children}</div>
        </dialog>
    );
}

function AuthoredTurn({
    exchange,
    playerName,
    playerPortrait,
    playerId,
    scope,
    title,
    session,
    ending,
    termComplete,
    disabled,
    onOpenProfile,
    onAnswerArrival,
    onFork,
}: {
    exchange: CreatorExchange;
    playerName: string;
    playerPortrait?: string;
    playerId: string;
    scope: Scope;
    title: CreatorTitle;
    session: CreatorSession | null;
    ending?: CreatorEndingValue;
    termComplete: boolean;
    disabled: boolean;
    onOpenProfile: (opener: HTMLButtonElement, person?: CreatorActor) => void;
    onAnswerArrival?: () => void;
    onFork: CreatorPlayProps["onFork"];
}) {
    const { actor } = exchange;
    const interpretationKey = creatorTurnInterpretationKey(
        scope,
        playerId,
        exchange,
    );
    const interpretation = useSyncExternalStore(
        subscribePlayerPreferences,
        () => getPlayerPreferenceEdit(interpretationKey),
    );
    const confirmed = parseConfirmedCreatorInterpretation(interpretation.value);
    const original =
        exchange.interpretation?.original ??
        (confirmed?.accepted === exchange.input
            ? confirmed.original
            : undefined);
    const continueButton = session && exchange.canForkAfter !== false && (
        <button
            type="button"
            disabled={disabled}
            onClick={() =>
                onFork({
                    session,
                    boundary: exchange.after,
                    kind: "continue",
                    subject:
                        title.kind === "character" ? actor.name : actor.place,
                })
            }
        >
            Continue in a new session
        </button>
    );
    if (exchange.arrival)
        return (
            <li id={`reader-turn-${exchange.after}`} tabIndex={-1}>
                <div className="reader-turn-tools">
                    <div className="reader-turn-response">
                        <ReaderVoice
                            speaker="Narrator"
                            text={exchange.response}
                        />
                        {exchange.earlierArrivalVoices?.map((voice, i) => (
                            <ReaderVoice key={i} speaker={voice.actor.name} text={voice.text}
                                portraitSrc={voice.actor.portrait ?? null}
                                onOpenProfile={button => onOpenProfile(button, voice.actor)} />
                        ))}
                        {exchange.arrivalVoice && (
                            <ReaderVoice
                                speaker={exchange.arrivalVoice.actor.name}
                                text={exchange.arrivalVoice.text}
                                portraitSrc={exchange.arrivalVoice.actor.portrait ?? null}
                                onOpenProfile={(button) => onOpenProfile(button, exchange.arrivalVoice?.actor)}
                            />
                        )}
                        {onAnswerArrival && exchange.arrivalVoice && (
                            <button type="button" className="sheet-source" onClick={onAnswerArrival}>
                                Reply to {exchange.arrivalVoice.actor.name}
                            </button>
                        )}
                        {exchange.firstMeeting && !exchange.arrivalVoice && (
                            <ReaderVoice
                                speaker={actor.name}
                                text={actor.opening}
                                portraitSrc={actor.portrait ?? null}
                                onOpenProfile={onOpenProfile}
                            />
                        )}
                    </div>
                    <AuthoredTurnControls
                        receipt={<AuthoredTurnReceipt exchange={exchange} />}
                        receiptLabel="Travel record"
                        childrenLabel="Session options"
                    >
                        {continueButton}
                    </AuthoredTurnControls>
                </div>
            </li>
        );
    const spoken =
        !exchange.creator?.input_kind ||
        exchange.creator.input_kind === "dialogue";
    return (
        <li id={`reader-turn-${exchange.after}`} tabIndex={-1}>
            <ReaderVoice
                speaker={playerName}
                text={original ?? playerWords(exchange)}
                portraitSrc={playerPortrait ?? null}
                player
                speech={spoken}
            />
            {!!exchange.witnesses?.length && (
                <small>Also heard by {exchange.witnesses.join(", ")}</small>
            )}
            <AuthoredResponse
                session={session}
                exchange={exchange}
                scope={scope}
                playerId={playerId}
                speaker={actor.name}
                portrait={actor.portrait}
                title={title}
                interpreted={
                    exchange.interpretation !== undefined ||
                    (original !== undefined && original !== exchange.input)
                }
                ending={ending}
                termComplete={termComplete}
                replaceReply={Boolean(
                    ending &&
                    exchange.reply &&
                    exchange.creator?.continuation_prompt,
                )}
                disabled={disabled || !session}
                onOpenProfile={onOpenProfile}
            >
                {session && (
                    <div className="reader-turn-option-group">
                        <div className="reader-turn-option-actions">
                            <button
                                type="button"
                                disabled={disabled}
                                onClick={() =>
                                    onFork(
                                        {
                                            session,
                                            boundary: exchange.before,
                                            kind: "reply",
                                            audience: {
                                                speaker: actor.id,
                                                listeners: creatorCast(title).filter(person =>
                                                    person.id !== actor.id && exchange.listenerIds?.includes(person.id)
                                                ).map(person => person.id),
                                            },
                                            subject:
                                                title.kind === "character"
                                                    ? actor.name
                                                    : actor.place,
                                        },
                                        original ?? playerWords(exchange),
                                    )
                                }
                            >
                                Edit your turn in a new session
                            </button>
                            {continueButton}
                        </div>
                    </div>
                )}
            </AuthoredResponse>
            {exchange.timedArrival && (
                <p className="reader-scene">
                    {exchange.timedArrival.actor.name} arrives.
                </p>
            )}
            {exchange.creator?.gameplay?.flatMap(effect => {
                const report = effect.testimony;
                if (!report) return [];
                return report.listeners.slice(0, 1).flatMap(id => {
                    const who = creatorCast(title).find(person => person.id === id);
                    return who ? [<ReaderVoice key={effect.source + id} speaker={who.name} text={report.reaction}
                        portraitSrc={who.portrait ?? null} onOpenProfile={button => onOpenProfile(button, who)} />] : [];
                });
            })}
        </li>
    );
}

function CharacterDetails({
    onEarlier,
    actor,
    history,
    knowledge,
    onOpenExchange,
}: {
    actor: CreatorActor;
    history: CreatorHistory | null;
    knowledge: CreatorKnowledge | null;
    onOpenExchange: (boundary: number) => void;
    onEarlier?: () => void;
}) {
    const older = history?.earlier ?? 0;
    const exchanges =
        history?.exchanges
            .filter(
                (exchange) =>
                    (exchange.actor.id === actor.id ||
                        exchange.listenerIds?.includes(actor.id)) &&
                    !exchange.arrival,
            )
            .reverse() ?? [];
    const confidence = knowledge?.facts.find(
        ({ text }) => text === actor.confidence,
    );
    const dialogue = exchanges.filter(
        (exchange) =>
            exchange.listenerIds?.includes(actor.id) &&
            exchange.creator?.input_kind !== "action",
    );
    // Receiving an account does not make the listener its original observer.
    const nameOf = (id: string) =>
        history?.participants?.find((person) => person.id === id)?.name;
    const accountLabel = (report: { observer: string; listeners: string[] }) => {
        if (report.observer !== actor.id)
            return "Heard from " + (nameOf(report.observer) ?? "another witness");
        const people = report.listeners.map(nameOf).filter(Boolean);
        return people.length ? "Shared with " + people.join(", ") : "Firsthand account";
    };
    // A repeated private recollection of one demonstration needs a
    // single entry here. Every exchange is still available in Timeline.
    const recalled = new Set<string>();
    const records = (history?.exchanges ?? []).slice().reverse().filter(
        (exchange) => !exchange.arrival,
    ).flatMap(({ id, originalScope, creator, actor: addressed, listenerIds }) =>
        (creator?.gameplay ?? [])
            .filter(
                ({ kind, testimony }) =>
                    !!testimony ||
                    kind === "performed" ||
                    kind === "entrusted" ||
                    kind === "returned" ||
                    kind === "applied" ||
                    kind === "shared",
            )
            // An exchange may include a wider audience than the account itself.
            // Explicit testimony supersedes the exchange's participant list.
            .filter(({ testimony, event_witness_ids, heard_question_by }) => {
                if (testimony)
                    return testimony.observer === actor.id || testimony.listeners.includes(actor.id);
                if (heard_question_by === actor.id) return true;
                if (event_witness_ids) return event_witness_ids.includes(actor.id);
                return addressed.id === actor.id || listenerIds?.includes(actor.id);
            })
            .filter(({ kind, testimony, agreement }) => {
                if (kind !== "lead" || !testimony || agreement == null) return true;
                const key = JSON.stringify([originalScope, agreement, testimony.observer,
                    testimony.listeners, testimony.evidence]);
                if (recalled.has(key)) return false;
                recalled.add(key);
                return true;
            })
            .map(({ kind, title, detail, source, testimony, division, heard_question_by }, index) => ({
                key: `${id}-${source}-${index}`,
                // A private recollection is recorded as a lead. A refusal
                // to demonstrate can include testimony too. Neither made
                // the people hearing the report witnesses of the original.
                shared: !!testimony || kind === "shared" || heard_question_by === actor.id,
                account: testimony ? accountLabel(testimony)
                    : heard_question_by === actor.id ? "Asked by " + addressed.name : undefined,
                text: !testimony && division && heard_question_by === actor.id
                    ? `“${division.answer}”`
                    : testimony && (testimony.observer !== actor.id || kind === "lead")
                    ? `“${testimony.evidence}”`
                    : detail || title,
                source,
                originalScope,
            })),
    );
    return (
        <>
            <div className="sheet-person">
                <ReaderPortrait
                    speaker={actor.name}
                    portraitSrc={actor.portrait ?? null}
                />
                {knowledge?.persona && (
                    <div>
                        <p>{knowledge.persona.text}</p>
                        {knowledge.persona.fromSeed && (
                            <small className="sheet-dim">Starting character profile</small>
                        )}
                        <CreatorSource
                            history={history}
                            source={knowledge.persona.source?.sequence}
                            originalScope={
                                knowledge.persona.source?.original_scope
                            }
                            context={`Character profile. ${knowledge.persona.text}`}
                            onOpen={onOpenExchange}
                        />
                    </div>
                )}
            </div>
            {confidence && (
                <section className="sheet-section">
                    <h3>Shared privately with you</h3>
                    <p>{confidence.text}</p>
                    {confidence.fromSeed && (
                        <small className="sheet-dim">Starting private information</small>
                    )}
                    <CreatorSource
                        history={history}
                        source={confidence.source?.sequence}
                        originalScope={confidence.source?.original_scope}
                        context={`Shared privately. ${confidence.text}`}
                        onOpen={onOpenExchange}
                    />
                </section>
            )}
            {older > 0 && (
                <section className="sheet-section">
                    <h3>Recent exchanges</h3>
                    <p className="sheet-dim">
                        This profile shows recent interactions only. Your story record
                        includes {older === 1 ? "one earlier turn" : `${older} earlier turns`},
                        including conversations this character may have missed.
                    </p>
                    {onEarlier && (
                        <button type="button" onClick={onEarlier}>
                            See earlier turns in Timeline
                        </button>
                    )}
                </section>
            )}
            {[false, true].map((shared) => {
                const items = records.filter((record) => record.shared === shared);
                return items.length > 0 && <section key={String(shared)} className="sheet-section">
                    <h3>{shared ? "What was shared" : "Witnessed actions"}</h3>
                    <ul className="sheet-records">
                        {items.map(({ key, text, source, originalScope, account }) => (
                            <li key={key}>
                                <span>
                                    {account && <><strong>{account}</strong><br /></>}
                                    {text}
                                </span>
                                <CreatorSource
                                    history={history}
                                    source={source}
                                    originalScope={originalScope}
                                    context={`${account ?? (shared ? "Shared account" : "Witnessed action")}. ${text}`}
                                    onOpen={onOpenExchange}
                                />
                            </li>
                        ))}
                    </ul>
                </section>;
            })}
            <section className="sheet-section">
                <h3>Witnessed player dialogue</h3>
                {dialogue.length ? (
                    <ul className="sheet-records">
                        {dialogue.map((exchange) => {
                            const text = playerWords(exchange);
                            const participation = exchange.actor.id === actor.id
                                ? `You addressed ${actor.name}`
                                : `Heard your exchange with ${exchange.actor.name}`;
                            return (
                                <li key={exchange.id}>
                                    <span><strong>{participation}</strong><br />{text}</span>
                                    <CreatorSource
                                        history={history}
                                        source={exchange.after}
                                        originalScope={exchange.originalScope}
                                        context={`${participation}. ${text}`}
                                        onOpen={onOpenExchange}
                                    />
                                </li>
                            );
                        })}
                    </ul>
                ) : (
                    <p className="sheet-dim">{older ? "No dialogue witnessed in recent turns." : "No direct exchange with you yet."}</p>
                )}
            </section>
        </>
    );
}

function WorldDetails({
    actor,
    cast,
    history,
    knowledge,
    onOpenExchange,
}: {
    actor: CreatorActor;
    cast: CreatorActor[];
    history: CreatorHistory | null;
    knowledge: CreatorKnowledge | null;
    onOpenExchange: (boundary: number) => void;
}) {
    // Compare only facts the player has actually observed. A confidence
    // is shared with the player, not necessarily with the rest of the cast.
    function origin(text: string) {
        const sources = cast
            .filter((member) => member.confidence === text)
            .map((member) => member.name);
        return sources.length
            ? `Private at the start · ${sources.join(", ")}`
            : "Starting story information";
    }
    const notes = history?.creator?.notes;
    const stats = history?.creator?.stats;
    return (
        <>
            <section className="sheet-section">
                <h3>{actor.place}</h3>
                {knowledge?.facts.length ? (
                    <ul className="sheet-records">
                        {knowledge.facts.map(({ id, text, source, fromSeed }) => (
                            <li key={id}>
                                <span>{text}</span>
                                {fromSeed && (
                                    <small className="sheet-dim">{origin(text)}</small>
                                )}
                                <CreatorSource
                                    history={history}
                                    source={source?.sequence}
                                    originalScope={source?.original_scope}
                                    context={`Observed world information. ${text}`}
                                    onOpen={onOpenExchange}
                                />
                            </li>
                        ))}
                    </ul>
                ) : (
                    knowledge && (
                        <p className="sheet-dim">
                            No observed world information yet.
                        </p>
                    )
                )}
            </section>
            {!!stats?.length && (
                <section className="sheet-section">
                    <h3>Story stats</h3>
                    <dl className="sheet-vitals">
                        {stats.map(({ id, name, value, max, unit, source }) => (
                            <div key={id}>
                                <dt>{name}</dt>
                                <dd>
                                    {value} / {max}
                                    {unit && ` ${unit}`}
                                    <CreatorSource
                                        history={history}
                                        source={source}
                                        context={`Story stat: ${name}`}
                                        onOpen={onOpenExchange}
                                    />
                                </dd>
                            </div>
                        ))}
                    </dl>
                </section>
            )}
            {!!notes?.length && (
                <section className="sheet-section">
                    <h3>Discovered notes</h3>
                    <ul className="sheet-records">
                        {notes.map(({ id, title, note, source }) => (
                            <li key={id}>
                                <span>
                                    <strong>{title}</strong>
                                    <br />
                                    {note}
                                </span>
                                <CreatorSource
                                    history={history}
                                    source={source}
                                    context={`Discovered note: ${title}`}
                                    onOpen={onOpenExchange}
                                />
                            </li>
                        ))}
                    </ul>
                </section>
            )}
        </>
    );
}

function Abilities({
    history,
    onOpenExchange,
}: {
    history: CreatorHistory | null;
    onOpenExchange: (boundary: number) => void;
}) {
    const practice = history?.creator?.practice;
    if (!practice?.length)
        return (
            <p className="sheet-dim">
                Techniques you learn from characters appear here.
            </p>
        );
    const link = (source: number, context: string) => (
        <CreatorSource
            history={history}
            source={source}
            context={context}
            onOpen={onOpenExchange}
        />
    );
    return practice.map(({ name, teacher, source, purpose, activities }) => (
        <section className="sheet-section" key={source}>
            <h3>{name}</h3>
            <p>
                Learned from {teacher}. {link(source, `${name} · Learned from ${teacher}`)}
            </p>
            {purpose && <p>{purpose}</p>}
            {!!activities.length && (
                <ul className="sheet-records">
                    {activities.map(
                        ({ kind, actor, purpose, source: event }) => (
                            <li key={event}>
                                <span>
                                    <strong>
                                        {kind === "applied"
                                            ? "Applied"
                                            : kind === "shared"
                                              ? `Shared with ${actor}`
                                              : `${actor} used this technique`}
                                    </strong>
                                    <br />
                                    {purpose}
                                </span>
                                {link(event, `${name} · ${kind} · ${actor} · ${purpose}`)}
                            </li>
                        ),
                    )}
                </ul>
            )}
        </section>
    ));
}

function CreatorConversation({
    title,
    branch,
    initialDraft = "",
    editAudience,
    opening,
    onOpenSession,
    onFork,
    onSending,
    onModelSettings,
    onLoadModel,
    onRefreshModel,
    onCancelModel,
    modelCancelReady,
    sessionNaming,
    model,
    modelBusy,
}: CreatorPlayProps) {
    const [session, setSession] = useState<CreatorSession | null>(null);
    const [history, setHistory] = useState<CreatorHistory | null>(null);
    const [readerDraft, setReaderDraft] = useState<ReaderDraft>({
        text: initialDraft,
        pending: null,
    });
    const draftKey = useRef<string>(undefined);
    const incomingDraft = useRef(initialDraft);
    const resumeSelection = useRef<DraftSelection>(undefined);
    const [busy, setBusy] = useState(false);
    const [replying, setReplying] = useState(false);
    const [error, setError] = useState("");
    const [reopen, setReopen] = useState(0);
    const [sheet, setSheet] = useState<SheetKind | null>(null);
    const [characterId, setCharacterId] = useState<string>();
    const [knowledge, setKnowledge] = useState<CreatorKnowledge | null>(null);
    const [knowledgeError, setKnowledgeError] = useState(false);
    const [knowledgeAttempt, setKnowledgeAttempt] = useState(0);
    const [toolsOpen, setToolsOpen] = useState(false);
    const [nearLatest, setNearLatest] = useState(true);
    const [sourceReturn, setSourceReturn] = useState<(ReadingPosition & { cited?: number }) | null>(
        null,
    );
    const sourceMove = useRef<
        { target: number } | { restore: ReadingPosition } | null
    >(null);
    const composer = useRef<HTMLTextAreaElement>(null);
    const editWordingButton = useRef<HTMLButtonElement>(null);
    const focusInterpretation = useRef(false);
    const interpretationPrompt = useId();
    const focusDraft = useRef(Boolean(initialDraft));
    const feed = useRef<HTMLDivElement>(null);
    const follow = useRef(true);
    const displayedHistory = useRef<CreatorHistory | null>(null);
    const resumeBookmark = useRef<ReaderBookmark | null>(null);
    const opener = useRef<HTMLElement>(null);
    const sheetPlace = useRef<ReadingPosition | null>(null);
    const sending = useRef(false);
    const { text: draft, pending, original, clarification } = readerDraft;
    const interpreting = Boolean(clarification && !pending && !busy);
    const persona = useAuthoredPersona({ story: title.scope.story, branch });
    const playerName = persona.name || history?.playerName || "You";
    const invalid = utf8.encode(draft).length > byteLimit;
    const course = history?.creator?.advancement;
    const completedAt = course?.invitation_source && course.performance_source
        ? Math.max(course.invitation_source, course.performance_source)
        : undefined;
    const ending = history?.creator?.ending;
    const endingExchange =
        ending &&
        history?.exchanges.find(
            (exchange) =>
                exchange.eventIds.includes(ending.source) &&
                exchange.creator?.ending?.id === ending.id,
        );
    const locked = busy || opening || Boolean(pending);
    const composerLocked = locked || !session;
    const [rulesOnly, setRulesOnly] = useState(false);
    useEffect(() => { setRulesOnly(false); }, [title.scope.story, branch, model?.loaded]);
    const waitingForModel = modelBusy || (!model?.loaded && !rulesOnly);
    const canRestartModel = model?.resident && model.error === "Runtime";
    const voiceStatus = modelBusy
        ? `${modelStatus(model, false, true)} · You can write while you wait`
        : model?.loaded ? "Local dialogue ready"
        : rulesOnly ? "Story rules only"
        : model?.phase === "cancelled" ? "Local dialogue startup cancelled · Your draft stays here"
        : model?.error || model?.resident ? "Local dialogue needs attention · Your draft stays here"
        : model?.imported ? "Local dialogue is off · Your draft stays here"
        : model?.bundled ? "Included model unavailable · Your draft stays here"
        : "Local dialogue unavailable · Your draft stays here";
    const direct = title.kind === "character";
    const [invited, setInvited] = useState<string[]>([]);
    const [draftSource, setDraftSource] = useState<{ speaker: string; session: string; revision: number }>();
    const cast = creatorCast(title, history?.creator?.direction, history?.timedVisitor);
    const actor = history?.actor ?? cast[0];
    const character = cast.find(({ id }) => id === characterId) ?? actor;
    const knowledgeActor = sheet === "character" ? character : actor;
    const present = cast.filter((person) =>
        creatorActorHere(person, actor.placeId, history?.scheduledActorPresence),
    );
    const otherDraft = draftSource && !composerLocked && !interpreting &&
        draftSource.session === session?.session && draftSource.revision === session.revision
        ? present.find(person => person.id === draftSource.speaker)
        : undefined;
    const listeners = present
        .filter(
            (person) => person.id !== actor.id && invited.includes(person.id),
        )
        .map((person) => person.id);
    const heardBy = present
        .filter((person) => listeners.includes(person.id))
        .map((person) => person.name)
        .join(", ");
    // Only the player and the helper heard a private instruction. The helper's
    // subsequent spoken question can have its own, explicitly named recipient.
    const lastDivision = history?.exchanges.flatMap(exchange =>
        (exchange.creator?.gameplay ?? []).flatMap(effect => effect.division ? [effect.division] : [])
    ).at(-1);
    const outwardRecipient = lastDivision?.step === "accept" && lastDivision.helper === actor.name
        ? present.find(person => person.name === lastDivision.recipient && !listeners.includes(person.id))
        : undefined;
    const returnPlace = lastDivision?.relay?.place_offer;
    const canAddressLine = returnPlace?.holder === actor.name && returnPlace.agreed && !returnPlace.volunteer;
    const reachable = cast.filter(
        (person) =>
            person.placeId !== actor.placeId &&
            (actor.placeId === title.placeId ||
                person.placeId === title.placeId),
    );
    // The studio connects every secondary place to the authored opening.
    // A place is still reachable when its usual resident is working elsewhere.
    const emptyPlaces = creatorCast(title).filter(home =>
        home.placeId !== actor.placeId && (actor.placeId === title.placeId || home.placeId === title.placeId)
        && !cast.some(person => person.placeId === home.placeId)
    );
    const destinations = [...reachable, ...emptyPlaces];
    const aloneHere = !!history && !present.length;
    const writtenDestinations = destinations.map(person =>
        reachable.includes(person) ? person : { ...person, name: person.place }
    );
    const otherPlaces = destinations.filter(
        (person, i) =>
            destinations.findIndex(
                (member) => member.placeId === person.placeId,
            ) === i,
    );
    function invite(person: CreatorActor, checked: boolean) {
        const next = checked
            ? [...new Set([...listeners, person.id])]
            : listeners.filter((id) => id !== person.id);
        setInvited(next);
        void saveDraft(readerDraft, draftKey.current, actor, false, next);
    }
    function address(person: CreatorActor) {
        if (!history || !session || composerLocked || !draftKey.current || person.id === actor.id) return;
        setDraftSource(draft.trim()
            ? { speaker: actor.id, session: session.session, revision: session.revision }
            : undefined);
        setInvited([]);
        setHistory({ ...history, actor: person });
        void saveDraft(
            savedDraftFor(
                person,
                readLocalDraft(draftKey.current),
                "",
                session?.revision,
            ),
            draftKey.current,
            person,
            false,
            [],
        );
    }

    function useOtherDraft() {
        const key = draftKey.current;
        if (!otherDraft || !key || composerLocked) return;
        if (draft) {
            focusDraft.current = true;
            address(otherDraft);
            return;
        }
        const text = readLocalDraft(key).text[draftSlots(title, otherDraft).reply];
        if (!text) return;
        setDraftSource(undefined);
        focusDraft.current = true;
        void saveDraft({ text, pending: null });
    }

    const readDestination = (text: string) => creatorWrittenDestination(
        text, writtenDestinations, present, history?.creator?.direction?.partners ?? {},
        history && !listeners.length ? { speaker: actor, exchanges: history.exchanges } : undefined,
    );
    const writtenDestination = readDestination(draft);
    const deferredHandoff = writtenDestination ? undefined : creatorTravelHandoff(draft, readDestination);
    const departure = !direct && !writtenDestination && !deferredHandoff && !readerDraft.confirmed
        ? creatorDepartureAfterLine(draft, readDestination) : undefined;
    const splitLabel = "Send the first part";
    const beforeLeaving = departure && clarification?.candidates.find(option =>
        option.label === splitLabel && option.text === departure.line);
    const firstPart = beforeLeaving ?? clarification?.candidates.find(option =>
        option.label === "Send the cue first" && draft.trimStart().startsWith(option.text));
    const remaining = beforeLeaving && departure
        ? departure.departure
        : firstPart
          ? draft.trimStart().slice(firstPart.text.length).replace(/^;?\s*/u, "")
          : "";
    const aside = !direct && !pending ? privateAddress(draft, cast, present, actor) : undefined;
    const handoff = !direct && !pending && !aside && !deferredHandoff
        ? handoffAddress(draft, cast, present) : undefined;
    const handoffListeners = listeners.length
        ? [actor.id, ...listeners].filter(id => id !== handoff?.target?.id) : [];
    const handoffNames = present.filter(person => handoffListeners.includes(person.id)).map(person => person.name);
    const handoffLabel = handoff?.target
        ? `To ${handoff.target.name}${handoffNames.length ? " · heard by " + handoffNames.join(", ") : " · private"}`
        : handoff?.problem ? "Check the recipient" : undefined;
    const asideLabel = aside?.target ? `To ${aside.target.name} · private`
        : aside?.problem ? "Private · check the listener" : undefined;
    const visiting = !pending && !direct && !aside && !clarification &&
        history?.creator?.direction?.partners[actor.id]?.role === "visiting";
    const namedAudience = useNamedAudience(session, actor, present, listeners, departure?.line ?? draft,
        !aside && !handoff && !aloneHere && !writtenDestination && !deferredHandoff && !waitingForModel && !invalid && !pending && !readerDraft.confirmed && (!clarification || !!beforeLeaving),
        !pending && (!session || waitingForModel), visiting, cast);
    const pendingIntent = pending?.request.intent;
    const savedTurn = pending?.committed
        ? history?.exchanges.find(({ id }) => id === pending.request.turn)
        : undefined;
    const pendingSpeaker = pendingIntent?.kind === "group_dialogue" ? pendingIntent.value.speaker
        : pendingIntent?.kind === "dialogue" ? pendingIntent.value.audience[0] : undefined;
    const addressed = savedTurn?.actor ?? cast.find(({ id }) => id === pendingSpeaker);
    const pendingListeners = savedTurn?.witnesses ?? (pendingIntent?.kind === "group_dialogue"
        ? cast.filter(({ id }) => id !== pendingSpeaker && pendingIntent.value.audience.includes(id)).map(({ name }) => name)
        : []);
    const savedAudience = addressed ? `To ${addressed.name}${pendingListeners.length ? " · heard by " + pendingListeners.join(", ") : " · private"}` : undefined;
    // The toolbar selects defaults. A named recipient or private aside
    // can change this turn alone. Don't label that draft with the defaults.
    const defaultAudience = `To ${actor.name}${heardBy ? " · heard by " + heardBy : " · private"}`;
    const effectiveAudience = savedAudience ?? asideLabel ?? handoffLabel ?? namedAudience.label ?? defaultAudience;
    const retryAudience = namedAudience.retry;
    const showTurnAudience = !direct && !aloneHere &&
        (effectiveAudience !== defaultAudience || namedAudience.checked === true);
    const selectedOpening = creatorSessionOpening(title, branch);
    const openingArt = title.sceneImages?.find(
        ({ id }) => id === (selectedOpening?.image_id ?? "cover"),
    );
    const earnedImages = new Set(
        history?.creator?.scenes?.map((scene) => scene.image_id),
    );
    earnedImages.add(openingArt?.id);
    const gallery =
        title.sceneImages?.filter(
            (image) => earnedImages.has(image.id) || image.id === "cover",
        ) ?? [];
    const possibleImages = new Set([
        ...(title.creator_rules?.scenes ?? []).map((scene) => scene.image_id),
        ...(title.creator_rules?.alternate_openings ?? []).map(
            (opening) => opening.image_id,
        ),
        "cover",
    ]);
    const galleryTotal =
        title.sceneImages?.filter((image) => possibleImages.has(image.id))
            .length ?? 0;
    const lengthKey = replyLengthKey({ story: title.scope.story, branch });
    const lengthEdit = useSyncExternalStore(subscribePlayerPreferences, () =>
        getPlayerPreferenceEdit(lengthKey),
    );
    const sessionNameKey =
        timelineNamePrefix + scopeKey({ story: title.scope.story, branch });
    const customName = useSyncExternalStore(subscribePlayerPreferences, () =>
        getPlayerPreference(sessionNameKey),
    );
    const sessionLabel =
        customName && customName.length <= timelineNameLimit
            ? customName
            : creatorSessionName(title, branch);
    const hasOtherOpenings = creatorOpenings(title).length > 0;
    const goal = history?.creator?.goal;
    const needsNewGoal =
        ending &&
        (!goal || goal.status === "completed" || goal.source <= ending.source);

    function savedDraftFor(
        actor: CreatorActor,
        record: ReturnType<typeof readLocalDraft>,
        fallback = "",
        revision?: number,
    ): ReaderDraft {
        const slots = draftSlots(title, actor);
        const text = record.text[slots.reply] ?? fallback;
        const confirmation = parseConfirmedCreatorInterpretation(
            record.text[slots.confirmed],
        );
        return {
            text,
            original: record.text[slots.original],
            confirmed:
                confirmation?.accepted === text.trim()
                    ? confirmation
                    : undefined,
            clarification:
                revision === undefined
                    ? undefined
                    : parseCreatorDraftClarification(
                          record.text[slots.clarification],
                          text,
                          revision,
                      ),
            pending: null,
        };
    }

    function saveDraft(
        value: ReaderDraft,
        key = draftKey.current,
        owner = actor,
        required = false,
        audience = owner.id === actor.id ? listeners : [],
    ) {
        setReaderDraft(value);
        if (!key) return Promise.resolve();
        const request = value.pending?.request;
        const movement =
            request?.intent.kind === "actions"
                ? request.intent.value[0]
                : undefined;
        const destination = movement?.op === "move" || movement?.op === "move_alone" ? movement.to : undefined;
        const dialogue =
            (request?.intent.kind === "dialogue" ||
                request?.intent.kind === "group_dialogue") &&
            request.intent.value;
        const slots = draftSlots(title, owner);
        const previous = readLocalDraft(key);
        const saved = writeLocalDraft(key, {
            selection:
                previous.text[slots.reply] === value.text &&
                previous.selection?.slot === slots.reply
                    ? previous.selection
                    : undefined,
            text: {
                ...previous.text,
                "dialogue:address": owner.id,
                "dialogue:first-local-reply": value.pending?.expectVoice ? request?.turn : undefined,
                "dialogue:arrival-draft": value.pending?.arrivalDraft,
                "dialogue:private-target": request?.intent.kind === "dialogue"
                    ? request.intent.value.audience[0] : undefined,
                "dialogue:solo-travel": movement?.op === "move_alone" ? "yes" : undefined,
                // A turn may add a listener or address someone other than the
                // toolbar speaker. Retrying it must not change the next draft.
                "dialogue:listeners": audience.join(",") || undefined,
                "dialogue:group-targets": request?.intent.kind === "group_dialogue"
                    ? JSON.stringify(request.intent.value.audience) : undefined,
                [slots.reply]: value.text,
                [slots.original]: value.original,
                [slots.confirmed]: value.confirmed
                    ? JSON.stringify(value.confirmed)
                    : undefined,
                [slots.clarification]: value.clarification
                    ? JSON.stringify(value.clarification)
                    : undefined,
                action: destination,
            },
            attempt: request
                ? {
                      slot: destination ? "action" : slots.reply,
                      revision: request.expected_revision,
                      basis: request.turn,
                      resolved: dialogue
                          ? JSON.stringify({
                                accepted: dialogue.text,
                                original: dialogue.text,
                                ...dialogue.interpretation,
                            })
                          : undefined,
                  }
                : undefined,
        });
        return required ? saved : saved.catch(() => {});
    }

    useEffect(() => {
        let active = true;
        let attached: CreatorSession | null = null;
        setError("");
        setSession(null);
        setHistory(null);
        setReplying(false);
        void (async () => {
            try {
                const opened = await resumeCreator(title, branch);
                if (!active) {
                    await closeCreator(opened).catch(() => {});
                    return;
                }
                attached = opened;
                const accepted = await readCreatorHistory(title, opened);
                if (!active) return;
                const bookmark = readReaderBookmark(
                    readerBookmarkKey(opened.scope, accepted.playerId),
                    opened.revision,
                );
                resumeBookmark.current = bookmark;
                follow.current = !bookmark;
                setNearLatest(!bookmark);
                const key = readerDraftKey(opened.scope, accepted.playerId);
                draftKey.current = key;
                const restored = readLocalDraft(key);
                const edited = incomingDraft.current && !restored.text["dialogue:address"] ? editAudience : undefined;
                const address = edited?.speaker ?? restored.text["dialogue:address"];
                const groupTargets = restored.text["dialogue:group-targets"];
                const previousListeners = restored.text["dialogue:listeners"]?.split(",") ?? [];
                // Older pending group requests saved their actual recipients in
                // the listener slot. Use those for replay only. With no record
                // of the prior room, resume the next conversation privately.
                const legacyGroup = restored.attempt && restored.attempt.slot !== "action" &&
                    !restored.text["dialogue:private-target"] && !groupTargets && previousListeners.length > 0;
                const invited = edited?.listeners ?? (legacyGroup ? [] : previousListeners);
                const restoredCast = creatorCast(title, accepted.creator?.direction, accepted.timedVisitor);
                const restoredActor = restoredCast.find(
                    (person) =>
                        person.id === address &&
                        creatorActorHere(person, accepted.actor.placeId, accepted.scheduledActorPresence),
                );
                if (restoredActor) accepted.actor = restoredActor;
                else if (!address && !invited.length && !incomingDraft.current &&
                    !restored.attempt && !Object.keys(restored.text).length) {
                    accepted.actor = arrivalSpeaker(accepted) ?? accepted.actor;
                }
                const savedListeners = restoredCast
                    .filter(
                        (person) =>
                            creatorActorHere(person, accepted.actor.placeId, accepted.scheduledActorPresence) &&
                            person.id !== accepted.actor.id &&
                            invited.includes(person.id),
                    )
                    .map((person) => person.id);
                setInvited(savedListeners);
                const loaded = savedDraftFor(
                    accepted.actor,
                    restored,
                    incomingDraft.current,
                    opened.revision,
                );
                const slots = draftSlots(title, accepted.actor);
                const savedSelection = loaded.text && restored.selection?.slot === slots.reply
                    ? restored.selection
                    : undefined;
                if (!restored.attempt && savedSelection) {
                    resumeSelection.current = savedSelection;
                    focusDraft.current = true;
                }
                incomingDraft.current = "";
                const attempt = restored.attempt;
                const destination =
                    attempt?.slot === "action" && restored.text.action;
                const pendingMove =
                    destination &&
                    creatorCast(title).some(({ placeId }) => placeId === destination);
                if (
                    attempt &&
                    (pendingMove || attempt.slot === slots.reply) &&
                    /^creator-[0-9a-f-]{36}$/.test(attempt.basis)
                ) {
                    const exchange = accepted.exchanges.find(
                        ({ id, before }) =>
                            id === attempt.basis && before === attempt.revision,
                    );
                    const privateId = !pendingMove && restored.text["dialogue:private-target"];
                    const recipient = privateId && restoredCast.find(person => person.id === privateId);
                    if (privateId && !recipient) throw Error("Stale");
                    const expectVoice = restored.text["dialogue:first-local-reply"] === attempt.basis || decisionReply(exchange);
                    const storedVoice = exchange && parseSavedCreatorTurnVoice(
                        getPlayerPreference(creatorTurnVoiceKey(opened.scope, accepted.playerId, exchange)) ?? null,
                    );
                    const needsVoice = !!exchange && expectVoice && !pendingMove && (!exchange.creator?.ending || decisionReply(exchange))
                        && exchange.after === opened.revision && (!storedVoice || localReplyFailed(storedVoice));
                    if (exchange && !needsVoice) {
                        if (!pendingMove) {
                            await saveAcceptedInterpretation(
                                opened.scope,
                                accepted.playerId,
                                exchange,
                                loaded.confirmed,
                            );
                            if (!active) return;
                        }
                        void saveDraft(
                            pendingMove ? { ...loaded, text: loaded.text || restored.text["dialogue:arrival-draft"] || "" }
                                : { text: restored.text["dialogue:arrival-draft"] ?? "", pending: null },
                            key,
                            accepted.actor,
                            false,
                            savedListeners,
                        );
                    } else {
                        resumeSelection.current = savedSelection;
                        const resolved = parseConfirmedCreatorInterpretation(
                            attempt.resolved,
                        );
                        let replaySpeaker = recipient || accepted.actor;
                        let replayListeners = privateId ? [] : savedListeners;
                        if (!pendingMove && !privateId && (groupTargets || legacyGroup)) {
                            const targets: unknown = groupTargets
                                ? JSON.parse(groupTargets) : [address, ...previousListeners];
                            if (!Array.isArray(targets) || targets.length < 2 ||
                                new Set(targets).size !== targets.length ||
                                !targets.every(id => restoredCast.some(person => person.id === id &&
                                    creatorActorHere(person, accepted.actor.placeId, accepted.scheduledActorPresence))))
                                throw Error("Stale");
                            replaySpeaker = restoredCast.find(person => person.id === targets[0])!;
                            replayListeners = targets.slice(1);
                        }
                        const request = pendingMove
                            ? creatorTravelRequest(opened, destination, restored.text["dialogue:solo-travel"] === "yes")
                            : creatorRequest(
                                  replaySpeaker,
                                  opened,
                                  resolved?.accepted ?? loaded.text.trim(),
                                  resolved?.label
                                      ? {
                                            original: resolved.original,
                                            label: resolved.label,
                                            model_profile:
                                                resolved.model_profile,
                                        }
                                      : undefined,
                                  replayListeners,
                              );
                        setReaderDraft({
                            ...loaded,
                            pending: {
                                request: {
                                    ...request,
                                    turn: attempt.basis,
                                    expected_revision: attempt.revision,
                                },
                                committed: !!exchange,
                                expectVoice,
                                arrivalDraft: restored.text["dialogue:arrival-draft"],
                            },
                        });
                    }
                } else if (
                    restored.text[slots.reply] !== undefined ||
                    loaded.original !== undefined
                ) {
                    setReaderDraft(loaded);
                } else if (loaded.text) {
                    void saveDraft(
                        loaded,
                        key,
                        accepted.actor,
                        false,
                        savedListeners,
                    );
                } else {
                    setReaderDraft({ text: "", pending: null });
                }
                setSession(opened);
                setHistory(accepted);
            } catch (failure) {
                if (active) setError(creatorPlayError(failure));
            }
        })();
        return () => {
            active = false;
            if (attached) void closeCreator(attached).catch(() => {});
        };
    }, [title.id, branch, reopen]);

    useEffect(() => {
        if (sheet !== "character" && sheet !== "world") return;
        setKnowledge(null);
        setKnowledgeError(false);
        if (!session || !history) return;
        let active = true;
        void readCreatorKnowledge(
            knowledgeActor,
            session,
            history.playerId,
        ).then(
            (known) => {
                if (active) setKnowledge(known);
            },
            () => {
                if (active) setKnowledgeError(true);
            },
        );
        return () => {
            active = false;
        };
    }, [sheet, session, history, knowledgeAttempt, knowledgeActor.id]);

    useLayoutEffect(() => {
        const pane = feed.current;
        const previous = displayedHistory.current;
        displayedHistory.current = history;
        if (!pane || !history) return;
        if (resumeBookmark.current) {
            restoreReaderBookmark(pane, resumeBookmark.current);
            resumeBookmark.current = null;
        } else if (follow.current) {
            if (!history.exchanges.length) pane.scrollTop = 0;
            else if (
                previous &&
                previous.exchanges.at(-1)?.id !== history.exchanges.at(-1)?.id
            )
                revealNewReaderReply(pane);
            else pane.scrollTop = pane.scrollHeight;
        }
    }, [history]);
    useLayoutEffect(() => {
        const pane = feed.current;
        if (!pane || typeof ResizeObserver === "undefined") return;
        let width = pane.clientWidth;
        let height = pane.clientHeight;
        const resize = new ResizeObserver(() => {
            if (pane.clientWidth === width && pane.clientHeight === height)
                return;
            width = pane.clientWidth;
            height = pane.clientHeight;
            if (
                height &&
                follow.current &&
                !sourceReturn &&
                !sheetPlace.current &&
                displayedHistory.current?.exchanges.length
            )
                pane.scrollTop = pane.scrollHeight;
        });
        resize.observe(pane);
        return () => resize.disconnect();
    }, [sourceReturn]);
    useLayoutEffect(() => {
        if (session && !opening && composer.current && (focusDraft.current || resumeSelection.current)) {
            if (focusDraft.current) composer.current.focus({ preventScroll: true });
            focusDraft.current = false;
            const edit = resumeSelection.current;
            resumeSelection.current = undefined;
            if (edit) {
                composer.current.setSelectionRange(
                    edit.start,
                    edit.end,
                    edit.direction,
                );
                composer.current.scrollTop = edit.scroll;
            }
        }
    }, [session, opening, actor.id, draft]);
    useLayoutEffect(() => {
        if (!interpreting || !focusInterpretation.current) return;
        focusInterpretation.current = false;
        editWordingButton.current?.focus();
    }, [interpreting]);
    useLayoutEffect(() => {
        if (sheet) return;
        const pane = feed.current;
        const move = sourceMove.current;
        sourceMove.current = null;
        if (pane && move && "target" in move) {
            const row = document.getElementById(`reader-turn-${move.target}`);
            if (row && pane.contains(row)) {
                pane.scrollTop +=
                    row.getBoundingClientRect().top -
                    pane.getBoundingClientRect().top -
                    12;
                row.focus({ preventScroll: true });
                rememberScroll(pane);
                opener.current = null;
                return;
            }
            setSourceReturn(null);
        }
        const visit =
            move && "restore" in move ? move.restore : sheetPlace.current;
        sheetPlace.current = null;
        const origin = visit?.opener ?? opener.current;
        opener.current = null;
        if (origin?.isConnected) origin.focus({ preventScroll: true });
        if (pane && visit && session?.revision === visit.mark.revision) {
            const field = composer.current;
            const edit = visit.draft;
            if (
                field &&
                !field.disabled &&
                edit &&
                edit.audience === JSON.stringify([actor.id, ...listeners]) &&
                field.value === edit.text
            ) {
                field.focus({ preventScroll: true });
                field.setSelectionRange(edit.start, edit.end, edit.direction);
                field.scrollTop = edit.scroll;
                rememberSelection(field);
            }
            restoreReaderBookmark(pane, visit.mark);
            rememberScroll(pane);
        }
    }, [sheet, sourceReturn]);

    function rememberScroll(pane: HTMLDivElement) {
        if (!pane.clientHeight) return;
        const remaining = pane.scrollHeight - pane.clientHeight - pane.scrollTop;
        follow.current = remaining < 80;
        setNearLatest(follow.current);
        if (session && history && !sourceReturn)
            rememberReaderBookmark(
                readerBookmarkKey(session.scope, history.playerId),
                session.revision,
                pane,
                remaining <= 1,
            );
    }

    function readingPosition(
        origin: HTMLElement | null,
    ): ReadingPosition | null {
        if (!feed.current || !session) return null;
        const field = composer.current;
        return {
            mark: captureReadingPlace(feed.current, session.revision),
            opener: origin,
            draft: field?.value
                ? {
                      audience: JSON.stringify([actor.id, ...listeners]),
                      text: field.value,
                      start: field.selectionStart,
                      end: field.selectionEnd,
                      direction: field.selectionDirection,
                      scroll: field.scrollTop,
                  }
                : undefined,
        };
    }

    function openSheet(kind: SheetKind, button: HTMLButtonElement) {
        const field = composer.current;
        const tray = button.closest(".reader-tools-panel");
        opener.current = tray
            ? field && !field.disabled
                ? field
                : (tray
                      .closest(".reader-compose")
                      ?.querySelector<HTMLButtonElement>(
                          ".reader-tools-toggle",
                      ) ?? null)
            : button;
        sheetPlace.current = readingPosition(opener.current);
        setToolsOpen(false);
        setSheet(kind);
    }

    function closeSheet() {
        setSheet(null);
    }

    function openExchange(boundary: number, origin?: HTMLButtonElement) {
        const pane = feed.current;
        const earlier = history?.citedExchanges?.find(turn => turn.after === boundary);
        if (!pane || (!earlier && !history?.exchanges.some(turn => turn.after === boundary))) return;
        const place =
            sourceReturn ??
            sheetPlace.current ??
            readingPosition(origin ?? null);
        if (!place) return;
        // Following a second citation should still return to the original draft.
        setSourceReturn({ ...place, cited: earlier?.after });
        sheetPlace.current = null;
        sourceMove.current = { target: boundary };
        setToolsOpen(false);
        closeSheet();
    }

    function restoreReadingPosition() {
        if (!sourceReturn) return;
        sourceMove.current = { restore: sourceReturn };
        setToolsOpen(false);
        setSourceReturn(null);
    }

    function openCharacter(button: HTMLButtonElement, selected = actor) {
        setCharacterId(selected.id);
        openSheet("character", button);
    }

    function rememberSelection(field: HTMLTextAreaElement) {
        const key = draftKey.current;
        if (!key || !field.value || composerLocked) return;
        const slot = draftSlots(title, actor).reply;
        const record = readLocalDraft(key);
        if (record.text[slot] !== field.value || record.attempt) return;
        const selection: DraftSelection = {
            slot,
            start: field.selectionStart,
            end: field.selectionEnd,
            direction: field.selectionDirection,
            scroll: Math.round(field.scrollTop),
        };
        const old = record.selection;
        if (
            old?.slot === slot &&
            old.start === selection.start &&
            old.end === selection.end &&
            old.direction === selection.direction &&
            old.scroll === selection.scroll
        )
            return;
        void writeLocalDraft(key, { ...record, selection }).catch(() => {});
    }

    function editDraft(text: string) {
        if (composerLocked) return;
        void saveDraft({ text, pending: null, original });
        setError("");
    }

    function editWording() {
        void saveDraft({ ...readerDraft, clarification: undefined });
        composer.current?.focus({ preventScroll: true });
    }

    function useSuggestion(text: string) {
        if (composerLocked) return;
        editDraft(draft.trim() ? `${draft.trimEnd()}\n\n${text}` : text);
        setToolsOpen(false);
        composer.current?.focus({ preventScroll: true });
    }

    function setAnotherGoal() {
        if (composerLocked) return;
        void saveDraft({
            text: "My goal is to ",
            pending: null,
            original: original ?? (draft.trim() ? draft : undefined),
        });
        setToolsOpen(false);
        composer.current?.focus({ preventScroll: true });
    }

    const possibleRecipients = visiting && !listeners.length && !readerDraft.confirmed
        ? present.filter(person => person.id !== actor.id)
        : [];
    const [choosingFor, setChoosingFor] = useState<string>();
    const visitKey = JSON.stringify([session?.session, session?.revision, actor.id, draft]);
    const choosingRecipient = possibleRecipients.length > 0 && choosingFor === visitKey;
    const choiceButton = useRef<HTMLButtonElement>(null);
    useEffect(() => {
        if (choosingRecipient) choiceButton.current?.focus({ preventScroll: true });
    }, [choosingRecipient]);

    async function send(
        destination?: string,
        selected?: CreatorCandidate,
        asWritten = false,
        acceptStoryReply = false,
        recipient?: string,
    ) {
        const typedMove =
            !pending &&
            !selected &&
            !asWritten &&
            !invalid &&
            writtenDestination;
        if (!destination && typedMove) destination = typedMove.placeId;
        if (!pending && !destination && !asWritten && !selected) {
            const address = /^\s*([^,!?\n]{1,75}),/u.exec(draft)?.[1].trim().toLocaleLowerCase();
            const named = address && cast.filter(person =>
                [person.name, person.name.split(/\s+/u)[0]].some(name => name.toLocaleLowerCase() === address));
            if (named && named.length === 1 && !present.some(person => person.id === named[0].id)) {
                setError(`${named[0].name} is at ${named[0].place}. Visit them there to ask in person, or edit who you're addressing.`);
                composer.current?.focus({ preventScroll: true });
                return;
            }
        }
        const travelFirst = deferredHandoff && selected?.label === "Travel before the handoff" &&
            selected.text === deferredHandoff.departure
            ? { ...deferredHandoff.destination, purpose: deferredHandoff.handoff }
            : undefined;
        const selectedMove = selected?.label === "Travel to this location"
            ? readDestination(selected.text)
            : travelFirst;
        const needsConsent = (typedMove || selectedMove)?.needsConsent;
        if (needsConsent) {
            setError(`Ask ${needsConsent} to come along first, or edit your departure to go on your own.`);
            composer.current?.focus({ preventScroll: true });
            return;
        }
        if (selectedMove) destination = selectedMove.placeId;
        const problem = aside?.problem ?? handoff?.problem;
        if (!destination && problem) {
            setError(problem);
            composer.current?.focus({ preventScroll: true });
            return;
        }
        if (aloneHere && !pending && !destination && !deferredHandoff) {
            setError("Nobody is here to hear that. Choose a place to visit or edit your draft.");
            composer.current?.focus({ preventScroll: true });
            return;
        }
        if (
            !session ||
            busy ||
            sending.current ||
            opening ||
            (!pending && !destination && waitingForModel) ||
            (!pending &&
                (destination
                    ? !otherPlaces.some(
                          ({ placeId }) => placeId === destination,
                      )
                    : !draft.trim() || invalid))
        )
            return;
        if (
            !pending &&
            !destination &&
            clarification &&
            !selected &&
            !asWritten
        ) {
            editWordingButton.current?.focus();
            return;
        }
        if (recipient && !possibleRecipients.some(person => person.id === recipient)) return;
        setChoosingFor(undefined);
        const splitting = remaining && selected === firstPart ? firstPart : undefined;
        if (selected?.label === splitLabel && !splitting) {
            setError("The route has changed. Edit your draft before leaving.");
            return;
        }
        let part = splitting?.text ?? draft;
        const sendingDraft: ReaderDraft = asWritten
            ? { text: draft, pending: null }
            : readerDraft;
        let work = pending;
        const traveling =
            !!destination || work?.request.intent.kind === "actions";
        if (feed.current) rememberScroll(feed.current);
        sending.current = true;
        if (traveling) setToolsOpen(false);
        // Recovery buttons unmount while sending. Like Send, move focus
        // to the draft now so later navigation wins when the reply arrives.
        if (pending) composer.current?.focus();
        setBusy(true);
        onSending(true);
        setError("");
        try {
            const firstStep = deferredHandoff
                ? { label: "Travel before the handoff", text: deferredHandoff.departure }
                : departure && { label: splitLabel, text: departure.line };
            if (!work && !destination && !asWritten && !selected && firstStep) {
                focusInterpretation.current = true;
                await saveDraft({
                    ...readerDraft,
                    clarification: {
                        kind: "clarification",
                        candidates: [firstStep],
                        original: draft,
                        revision: session.revision,
                    },
                });
                setToolsOpen(false);
                return;
            }
            if (!work && destination) {
                work = {
                    request: creatorTravelRequest(session, destination, (typedMove || selectedMove)?.alone),
                    committed: false,
                    arrivalDraft: (typedMove || selectedMove)?.purpose,
                };
            }
            if (!work) {
                let accepted = sendingDraft.confirmed;
                let addressed = aside?.target ?? handoff?.target ?? actor;
                let audience = recipient ? [recipient] : aside ? [] : handoff ? handoffListeners : listeners;
                if (!recipient && !aside && !handoff && (!asWritten || beforeLeaving) && !accepted) {
                    const named = await namedAudience.resolve();
                    if (named?.label === correctionSpeakerProblem) {
                        setError(correctionSpeakerProblem);
                        focusDraft.current = true;
                        return;
                    }
                    if (possibleRecipients.length && named?.label === "Select a listener for this question") {
                        setChoosingFor(visitKey);
                        choiceButton.current?.focus();
                        return;
                    }
                    const target = named && present.find(person => person.id === named.speaker);
                    if (named && target && named.listeners.every(id => present.some(person => person.id === id && id !== target.id))) {
                        addressed = target;
                        audience = named.listeners;
                        if (named.label === "Pass along the correction") {
                            // The address selects a voice. The engine still needs
                            // to interpret and check the request in that voice.
                            part = named.accepted;
                        } else if (!asWritten && named.accepted !== part) {
                            accepted = {original: part, accepted: named.accepted, label: named.label,
                                model_profile: named.profile || undefined};
                        }
                    }
                }
                if (selected && clarification && !splitting) {
                    accepted = {
                        original: draft,
                        accepted: selected.text,
                        label: selected.label,
                        model_profile: clarification.modelProfile,
                    };
                } else if (!asWritten && !accepted) {
                    const interpretation = await readCreatorInterpretation(
                        addressed,
                        session,
                        part,
                        audience,
                    );
                    if (splitting && interpretation.kind !== "local_model" && interpretation.kind !== "checked") {
                        setError(beforeLeaving
                            ? "I couldn’t tell what to do first. Say the first part as dialogue or edit the draft."
                            : "The cue is still unclear. Both parts are in your draft.");
                        return;
                    }
                    if (interpretation.kind === "clarification") {
                        focusInterpretation.current = true;
                        await saveDraft({
                            ...readerDraft,
                            clarification: {
                                ...interpretation,
                                original: draft,
                                revision: session.revision,
                            },
                        });
                        setToolsOpen(false);
                        return;
                    }
                    if (interpretation.kind === "local_model" || interpretation.kind === "checked") {
                        accepted = {
                            original: part,
                            accepted: interpretation.candidate.text,
                            label: interpretation.candidate.label,
                            model_profile: interpretation.kind === "local_model" ? interpretation.modelProfile : undefined,
                        };
                    } else {
                        if (interpretation.reason === "stale")
                            throw Error("Stale");
                        if (interpretation.reason === "busy")
                            throw Error("InterpretationBusy");
                    }
                }
                work = {
                    request: creatorRequest(
                        addressed,
                        session,
                        accepted?.accepted ?? part,
                        accepted && {
                            original: accepted.original,
                            label: accepted.label ?? "Confirmed wording",
                            model_profile: accepted.model_profile,
                        },
                        audience,
                    ),
                    committed: false,
                    arrivalDraft: splitting ? remaining : undefined,
                    expectVoice: !!model?.loaded && history?.exchanges.length === 0,
                };
            }
            await saveDraft(
                (typedMove || selectedMove) && destination
                    ? { text: "", pending: work }
                    : { ...sendingDraft, pending: work },
                draftKey.current,
                actor,
                true,
            );
            const { request } = work;
            if (!work.committed) {
                await acceptCreatorExchange(session, request, Boolean(pending));
                work.committed = true;
            }
            const latest = await resumeCreator(title, branch);
            const accepted = await readCreatorHistory(title, latest);
            if (!traveling && sendingDraft.confirmed) {
                const exchange = accepted.exchanges.find(
                    ({ id, before }) =>
                        id === request.turn &&
                        before === request.expected_revision,
                );
                await saveAcceptedInterpretation(
                    latest.scope,
                    accepted.playerId,
                    exchange,
                    sendingDraft.confirmed,
                );
            }
            const newest = accepted.exchanges.at(-1);
            if (
                !traveling &&
                newest?.id === request.turn &&
                newest.after === latest.revision &&
                (!newest.creator?.ending || decisionReply(newest))
            ) {
                if (decisionReply(newest) && model?.loaded) work.expectVoice = true;
                const voiceKey = creatorTurnVoiceKey(latest.scope, accepted.playerId, newest);
                let voice = parseSavedCreatorTurnVoice(getPlayerPreference(voiceKey) ?? null);
                if (!voice || (work.expectVoice && localReplyFailed(voice) && !acceptStoryReply)) {
                    if (acceptStoryReply) {
                        voice = { provenance: "authored_fallback", reason: "generation_failed" };
                    } else {
                        setReplying(true);
                        voice = await readCreatorTurnVoice(latest, newest.id);
                    }
                    await writePlayerPreference(voiceKey, JSON.stringify(voice));
                }
                if (work.expectVoice && localReplyFailed(voice) && !acceptStoryReply) {
                    setReaderDraft({ ...sendingDraft, pending: { ...work, committed: true } });
                    await onRefreshModel();
                    return;
                }
            }
            if (traveling) setInvited([]);
            setSourceReturn(null);
            // A name normally changes only one turn. When a companion
            // handed over the floor and we privately asked the recipient
            // for a decision, keep that conversation open for follow-ups.
            const answered = !traveling && !listeners.length && newest?.id === request.turn &&
                newest.listenerIds?.length === 1 && newest.actor.id !== actor.id &&
                newest.listenerIds[0] === newest.actor.id &&
                creatorActorHere(newest.actor, accepted.actor.placeId, accepted.scheduledActorPresence) &&
                newest.creator?.gameplay?.some(({ division }) =>
                    division?.step === "choose" && division.helper === actor.name &&
                    division.speaker === newest.actor.name && division.recipient === newest.actor.name)
                ? newest.actor : undefined;
            // An arriving companion just spoke to the player. Reply privately
            // to that person, unless a prepared handoff belongs at the destination.
            // A companion who agreed to put a question to someone here
            // remains the private addressee of the next line. Delivery is
            // a separate Send. Explicit addresses still override the default.
            const pendingQuestion = lastDivision?.step === "accept" && lastDivision.helper === actor.name &&
                lastDivision.recipient && creatorCast(title, accepted.creator?.direction, accepted.timedVisitor)
                    .some(person => person.name === lastDivision.recipient &&
                        creatorActorHere(person, accepted.actor.placeId, accepted.scheduledActorPresence));
            const arrival = traveling && (!work.arrivalDraft || pendingQuestion) && newest?.id === request.turn
                ? arrivalSpeaker(accepted) : undefined;
            const replyTo = arrival?.id === actor.id ? arrival : accepted.actor;
            const nextSpeaker = traveling ? replyTo : answered ?? actor;
            setHistory({...accepted, actor: nextSpeaker});
            setSession(latest);
            const nextDraft =
                (traveling || answered) && draftKey.current
                    ? savedDraftFor(
                          nextSpeaker,
                          readLocalDraft(draftKey.current),
                          "",
                          latest.revision,
                      )
                    : {
                          text: newest?.creator?.gameplay?.some(
                              (effect) => effect.title === "Signal needs clarification",
                          ) ? sendingDraft.text : "",
                          pending: null,
                      };
            if (work.arrivalDraft && nextDraft.text !== work.arrivalDraft && (traveling || !nextDraft.text))
                nextDraft.text = [nextDraft.text, work.arrivalDraft].filter(Boolean).join("\n\n");
            void saveDraft(nextDraft, draftKey.current, nextSpeaker, false, traveling ? [] : listeners);
        } catch (failure) {
            const reason = failure instanceof Error ? failure.message : "";
            if (!work?.committed && reason === "Stale") {
                void saveDraft({
                    ...readerDraft,
                    pending: null,
                    clarification: undefined,
                });
                try {
                    const latest = await resumeCreator(title, branch);
                    const accepted = await readCreatorHistory(title, latest);
                    if (accepted.actor.id !== actor.id && draftKey.current)
                        setReaderDraft(
                            savedDraftFor(
                                accepted.actor,
                                readLocalDraft(draftKey.current),
                                "",
                                latest.revision,
                            ),
                        );
                    setHistory(accepted);
                    setSession(latest);
                } catch {
                    setSession(null);
                }
            } else if (!work?.committed && !uncertainFailures.has(reason)) {
                void saveDraft({ ...sendingDraft, pending: null });
            }
            setError(
                reason === "Busy" && work && !work.committed
                    ? "Your draft is still here. Select Check last turn to try saving again."
                    : reason === "Rule" && ending && !traveling
                    ? "Set a new goal to continue writing this session."
                    : creatorPlayError(failure),
            );
        } finally {
            sending.current = false;
            setReplying(false);
            setBusy(false);
            onSending(false);
        }
    }

    const status = (
        <>
            {busy && (
                <div className="reader-status">
                    <span role="status">
                        {replying
                            ? `${actor.name} is replying…`
                            : "Sending your turn."}
                    </span>
                </div>
            )}
            {choosingRecipient && (
                <div className="reader-status authored-interpretation">
                    <p role="status">Who should hear this with {actor.name}? They'll hear your whole message.</p>
                    <div className="button-row">
                        {possibleRecipients.map(person => (
                            <button key={person.id} type="button"
                                disabled={composerLocked || waitingForModel}
                                onClick={() => void send(undefined, undefined, false, false, person.id)}>
                                Send with {person.name} listening
                            </button>
                        ))}
                        <button type="button" disabled={composerLocked || waitingForModel}
                            onClick={() => void send(undefined, undefined, true)}>
                            Say it privately as written
                        </button>
                        <button type="button" ref={choiceButton} onClick={() => {
                            setChoosingFor(undefined);
                            composer.current?.focus();
                        }}>Keep editing</button>
                    </div>
                </div>
            )}
            {interpreting && clarification && (
                <div className="reader-status authored-interpretation">
                    <p id={interpretationPrompt} role="status">
                        {beforeLeaving && departure
                            ? <>Send “{departure.line}” here first? “{remaining}” will stay in your draft. You decide when to leave for {departure.place}.</>
                            : remaining
                            ? <>Send the cue to {actor.name} first? Keep “{remaining}” in your draft for the next turn.</>
                            : deferredHandoff
                            ? `Travel to ${deferredHandoff.destination.place} first and keep the handoff as a draft, or edit who holds the item before you go?`
                            : clarification.candidates.length
                            ? "Which meaning should count for this turn?"
                            : outwardRecipient && listeners.length === 0
                            ? <>Only {actor.name} is listening. The open question is for {outwardRecipient.name}. Send your words privately to {actor.name}, or keep editing?</>
                            : "I couldn’t identify a specific action. Send your words or revise them."}
                    </p>
                    <div
                        className="authored-tool-actions"
                        role="group"
                        aria-label="Clarify your turn"
                    >
                        {clarification.candidates
                            .filter((c) => c.text !== draft)
                            .map((candidate) => (
                                <button
                                    key={candidate.text}
                                    type="button"
                                    disabled={composerLocked || waitingForModel}
                                    onClick={() =>
                                        void send(undefined, candidate)
                                    }
                                >
                                    {candidate.label}
                                </button>
                            ))}
                        {beforeLeaving && (
                            <button
                                type="button"
                                disabled={composerLocked || waitingForModel}
                                onClick={() => void send(undefined, beforeLeaving, true)}
                            >
                                Say the first part
                            </button>
                        )}
                        <button
                            type="button"
                            disabled={composerLocked || waitingForModel}
                            onClick={() =>
                                void send(undefined, undefined, true)
                            }
                        >
                            Say it as written
                        </button>
                        <button
                            type="button"
                            ref={editWordingButton}
                            aria-describedby={interpretationPrompt}
                            aria-keyshortcuts="Escape"
                            onClick={editWording}
                        >
                            Edit wording
                        </button>
                    </div>
                </div>
            )}
            {(error || invalid) && (
                <div className="reader-status">
                    <span role="alert">
                        {error || "Shorten this turn before sending."}
                    </span>
                    {error && !session && (
                        <button
                            type="button"
                            onClick={() => setReopen((value) => value + 1)}
                        >
                            Reopen title
                        </button>
                    )}
                </div>
            )}
            {pending && !busy && session && (
                <div className="reader-status authored-turn-recovery">
                    {pending.committed && pending.expectVoice && (
                        <span role="status">
                            {pending.arrivalDraft && pending.request.intent.kind !== "actions"
                                ? <>Your first part is saved. {pending.arrivalDraft === departure?.departure
                                    ? `Travel to ${departure.place} is still a draft.`
                                    : "The rest is still a draft."}</>
                                : "Your turn is saved."}{" "}
                            The local reply hasn’t finished.
                        </span>
                    )}
                    <button type="button" disabled={opening || (pending.expectVoice && waitingForModel)}
                        onClick={() => void send()}>
                        {pending.committed && pending.expectVoice ? "Retry local reply"
                            : pending.committed ? "Reload conversation" : "Check last turn"}
                    </button>
                    {pending.committed && pending.expectVoice && (
                        <button type="button" disabled={opening} onClick={() => void send(undefined, undefined, false, true)}>
                            Use the story’s response
                        </button>
                    )}
                </div>
            )}
            {original !== undefined && !pending && (
                <div className="reader-status">
                    <button
                        type="button"
                        disabled={composerLocked}
                        onClick={() => {
                            void saveDraft({ text: original, pending: null });
                            composer.current?.focus({ preventScroll: true });
                        }}
                    >
                        Restore your original draft
                    </button>
                </div>
            )}
            {!!history?.exchanges.length && (
                <div className="reader-navigation authored-reader-navigation">
                    {!nearLatest && (
                        <button
                            type="button"
                            className="reader-jump"
                            onClick={() => {
                                const pane = feed.current;
                                if (!pane) return;
                                pane.focus({ preventScroll: true });
                                pane.scrollTop = pane.scrollHeight;
                                setSourceReturn(null);
                                rememberScroll(pane);
                            }}
                        >
                            Jump to latest
                        </button>
                    )}
                    {sourceReturn && (
                        <button
                            type="button"
                            className="reader-jump"
                            onClick={restoreReadingPosition}
                        >
                            Return to reading position
                        </button>
                    )}
                    {session && nearLatest && !sourceReturn && !composerLocked && !interpreting &&
                        !waitingForModel && !retryAudience && !needsNewGoal && !sheet && (
                        <HandoffReplies revision={session.revision} listeners={listeners} draft={draft}
                            present={present} cast={cast}
                            onChoose={text => {
                                if (!sending.current && composer.current?.value === "") useSuggestion(text);
                            }} />
                    )}
                    <LatestExchangeLink feed={feed} hidden={locked || Boolean(sourceReturn)} />
                </div>
            )}
        </>
    );

    const heading = {
        character: character.name,
        cast: "Cast",
        gallery: "Gallery",
        player: history?.creator?.advancement
            ? "Character sheet"
            : "Player profile",
        world: "World information",
        notes: "Notes",
        sessions: "Sessions",
        record: "Story record",
        inventory: "Inventory",
        timeline: "Timeline",
        relationships: "Relationships",
        openings: "Choose an opening",
        abilities: "Abilities",
    };

    const lastExchange = history?.exchanges.at(-1);
    const lastEffects =
        lastExchange?.actor.id === actor.id
            ? (lastExchange.creator?.gameplay ?? [])
            : [];
    const resisted = lastEffects.some(
        ({ kind }) => kind === "declined" || kind === "setback",
    );
    const agreed = lastEffects.some(
        ({ kind }) => kind === "agreed" || kind === "proposed",
    );
    const knownSkill = history?.creator?.practice?.at(-1);
    const suggestions: string[] = [];
    if (!needsNewGoal) {
        if (resisted) suggestions.push("What would convince you?");
        else if (agreed) suggestions.push("What should I do first?");
        else if (goal?.status === "active")
            suggestions.push(
                `What would you need from me to help with this goal: ${goal.title}?`,
            );
        else
            suggestions.push(
                direct
                    ? "What's on your mind?"
                    : "What would you like to change here?",
            );
        if (
            knownSkill &&
            knownSkill.teacher_id !== actor.id &&
            !knownSkill.activities.some(
                (activity) =>
                    activity.kind === "shared" &&
                    activity.actor_id === actor.id,
            )
        )
            suggestions.push(`I show you how to use ${knownSkill.name}.`);
        if (otherPlaces[0]?.placeId && (agreed || resisted))
            suggestions.push(`Go to ${otherPlaces[0].place}`);
        suggestions.push(
            goal?.status === "active" ? "Change my goal to " : "My goal is to ",
        );
    }
    const suggestionsForDraft = suggestions.map((text) => ({
        text,
        disabled:
            composerLocked ||
            draft.trimEnd().length + text.length + (draft.trim() ? 2 : 0) >
                characterLimit ||
            utf8.encode(draft.trim() ? `${draft.trimEnd()}\n\n${text}` : text)
                .length > byteLimit,
    }));
    const latestScene = history?.creator?.scenes
        ?.filter((scene) => scene.image_id)
        .at(-1);
    const sceneArt =
        latestScene &&
        title.sceneImages?.find((image) => image.id === latestScene.image_id);
    const headerArt =
        (direct ? actor.portrait : (sceneArt?.src ?? openingArt?.src)) ??
        actor.portrait ??
        (!direct && !title.sceneImages?.length
            ? "media/bookplate.webp"
            : undefined);

    return (
        <EarlierExchangeContext.Provider
            value={{ history, open: openExchange }}
        >
            <StoryReader
                className={
                    direct
                        ? "authored-reader reader-direct-chat"
                        : "authored-reader"
                }
                historyRef={feed}
                historyLabel="Accepted conversation"
                onHistoryScroll={(event) => rememberScroll(event.currentTarget)}
                onHistoryKeyDown={(event) => {
                    if (
                        !sourceReturn ||
                        event.key !== "Escape" ||
                        event.defaultPrevented ||
                        event.nativeEvent.isComposing ||
                        !(event.target instanceof HTMLElement) ||
                        !event.target.matches(".reader-transcript > li")
                    )
                        return;
                    event.preventDefault();
                    restoreReadingPosition();
                }}
                headerArt={
                    headerArt
                        ? {
                              src: headerArt,
                              position:
                                  sceneArt && !direct ? "center" : "center 18%",
                          }
                        : undefined
                }
                header={
                    <>
                        <div className="reader-location authored-location">
                            {!aloneHere && <button
                                className="reader-speaker-link reader-speaker-portrait"
                                type="button"
                                aria-haspopup="dialog"
                                aria-label={`Open ${actor.name} profile`}
                                onClick={(event) =>
                                    openCharacter(event.currentTarget)
                                }
                            >
                                <ReaderPortrait
                                    speaker={actor.name}
                                    portraitSrc={actor.portrait ?? null}
                                />
                            </button>}
                            <div>
                                <h1>{title.title}</h1>
                                <p>
                                    {actor.place} · {sessionLabel}
                                </p>
                                {(cast.length > 1 || Boolean(title.castDirectory?.length)) && (
                                    <div className="authored-cast-links">
                                        <span>{aloneHere ? "You are here alone" : `With ${actor.name}`}</span>
                                        {(title.castDirectory?.length || reachable.length) ? (
                                            <button type="button" aria-haspopup="dialog"
                                                onClick={event => openSheet("cast", event.currentTarget)}>
                                                Who is here?
                                            </button>
                                        ) : null}
                                        {present.length > 1 && (
                                            <details className="creator-conversation-audience">
                                                <summary>
                                                    {showTurnAudience ? "Audience settings" :
                                                        `Speak with ${actor.name}${heardBy ? " · also heard by " + heardBy : " privately"}`}
                                                </summary>
                                                <label>
                                                    Reply from someone here{" "}
                                                    <select
                                                        disabled={
                                                            composerLocked
                                                        }
                                                        value={actor.id}
                                                        onChange={(event) => {
                                                            const person =
                                                                present.find(
                                                                    (member) =>
                                                                        member.id ===
                                                                        event
                                                                            .target
                                                                            .value,
                                                                );
                                                            if (person)
                                                                address(person);
                                                        }}
                                                    >
                                                        {present.map(
                                                            (person) => (
                                                                <option
                                                                    key={
                                                                        person.id
                                                                    }
                                                                    value={
                                                                        person.id
                                                                    }
                                                                >
                                                                    {
                                                                        person.name
                                                                    }
                                                                </option>
                                                            ),
                                                        )}
                                                    </select>
                                                </label>
                                                <fieldset
                                                    disabled={composerLocked}
                                                >
                                                    <legend>
                                                        Also hear this turn
                                                    </legend>
                                                    {present
                                                        .filter(
                                                            (person) =>
                                                                person.id !==
                                                                actor.id,
                                                        )
                                                        .map((person) => (
                                                            <label
                                                                key={person.id}
                                                            >
                                                                <input
                                                                    type="checkbox"
                                                                    checked={listeners.includes(
                                                                        person.id,
                                                                    )}
                                                                    onChange={(
                                                                        event,
                                                                    ) => {
                                                                        const checked =
                                                                            event
                                                                                .target
                                                                                .checked;
                                                                        invite(
                                                                            person,
                                                                            checked,
                                                                        );
                                                                    }}
                                                                />
                                                                {person.name}
                                                            </label>
                                                        ))}
                                                </fieldset>
                                            </details>
                                        )}
                                        {otherPlaces.map(
                                            ({ name, place, placeId }) => (
                                                <button
                                                    key={placeId}
                                                    type="button"
                                                    title={`Travel to ${place}`}
                                                    disabled={composerLocked}
                                                    onClick={() =>
                                                        void send(placeId)
                                                    }
                                                >
                                                    {reachable.some(p => p.placeId === placeId) ? `Visit ${name}` : `Return to ${place}`}
                                                </button>
                                            ),
                                        )}
                                    </div>
                                )}
                            </div>
                        </div>
                        {(history?.creator?.advancement ||
                            hasOtherOpenings) && (
                            <div className="authored-header-actions">
                                {history?.creator?.advancement && (
                                    <button
                                        type="button"
                                        aria-haspopup="dialog"
                                        onClick={(event) =>
                                            openSheet(
                                                "player",
                                                event.currentTarget,
                                            )
                                        }
                                    >
                                        Character sheet
                                    </button>
                                )}
                                {hasOtherOpenings && (
                                    <button
                                        type="button"
                                        className="authored-openings-button"
                                        aria-haspopup="dialog"
                                        disabled={locked}
                                        onClick={(event) =>
                                            openSheet(
                                                "openings",
                                                event.currentTarget,
                                            )
                                        }
                                    >
                                        Openings
                                    </button>
                                )}
                            </div>
                        )}
                    </>
                }
                composer={
                    <StoryComposer
                        id="creator-message"
                        draft={draft}
                        draftRef={composer}
                        onDraftChange={editDraft}
                        onDraftSelection={rememberSelection}
                        onSend={() => void send()}
                        onEscape={interpreting ? editWording : undefined}
                        invalid={invalid}
                        disabled={composerLocked}
                        sendDisabled={(waitingForModel && !pending) || !!retryAudience}
                        maxLength={characterLimit}
                        placeholder={
                            direct
                                ? `Message ${actor.name}`
                                : "What do you do or say?"
                        }
                        context={showTurnAudience ? effectiveAudience : undefined}
                        label={
                            savedAudience ?? (direct
                                ? `Message ${actor.name}`
                                : aloneHere ? "No one here to hear you · Choose a place to visit"
                                : cast.length > 1
                                  ? effectiveAudience
                                  : "Your turn")
                        }
                        status={
                            <>
                                {retryAudience && (
                                    <button type="button" onClick={() => {
                                        retryAudience();
                                        composer.current?.focus({preventScroll:true});
                                    }}>Check audience again</button>
                                )}
                                {outwardRecipient && <small className="reader-status">
                                    {outwardRecipient.name} will hear {actor.name}’s question if you give the go-ahead.
                                </small>}
                                {canAddressLine && <small className="reader-status">
                                    You can keep talking to {actor.name} or offer the place to one person or the whole line.
                                </small>}
                                <div className="reader-model-line">
                                    <span role="status">{voiceStatus}</span>
                                    {model?.error && model.imported && !model.resident && !modelBusy && (
                                        <button type="button" className="shell-text-button" onClick={onModelSettings}>
                                            Model setup
                                        </button>
                                    )}
                                    {modelBusy && (
                                        <button type="button" className="shell-text-button" disabled={!modelCancelReady} onClick={onCancelModel}>
                                            Cancel model operation
                                        </button>
                                    )}
                                    {!modelBusy && !model?.loaded && (
                                        model?.imported && (!model.resident || canRestartModel) ? (
                                            <button type="button" className="shell-text-button" onClick={() => { setRulesOnly(false); onLoadModel(); }}>
                                                {canRestartModel ? "Restart local dialogue"
                                                    : model.error ? "Retry local dialogue" : "Start local dialogue"}
                                            </button>
                                        ) : (
                                            <button type="button" className="shell-text-button" onClick={onModelSettings}>
                                                {model?.error || model?.bundled ? "Recover local dialogue" : "Set up local dialogue"}
                                            </button>
                                        )
                                    )}
                                </div>
                                {status}
                                {otherDraft && (
                                    <div className="reader-navigation authored-reader-navigation">
                                        <button type="button" className="reader-jump" onClick={useOtherDraft}>
                                            {draft ? "Return to" : "Copy"} my draft for {otherDraft.name}
                                        </button>
                                    </div>
                                )}
                                {needsNewGoal &&
                                    !/^\s*my (?:new )?goal is to(?:\s|$)/i.test(
                                        draft,
                                    ) && (
                                        <p className="reader-status">
                                            This session has reached an ending.
                                            You can set a new goal to continue.
                                            <button
                                                type="button"
                                                disabled={composerLocked}
                                                onClick={setAnotherGoal}
                                            >
                                                Set another goal
                                            </button>
                                        </p>
                                    )}
                            </>
                        }
                        toolsOpen={toolsOpen}
                        floatingTools
                        onToolsOpenChange={setToolsOpen}
                        suggestions={
                            suggestionsForDraft.length
                                ? {
                                      choices: suggestionsForDraft,
                                      onUse: useSuggestion,
                                  }
                                : undefined
                        }
                        tools={
                            <div className="authored-composer-tools">
                                <div className="authored-tool-actions">
                                    {(
                                        [
                                            ...(title.kind === "story"
                                                ? (["cast"] as const)
                                                : []),
                                            "player",
                                            "inventory",
                                            "abilities",
                                            "relationships",
                                            ...(galleryTotal
                                                ? (["gallery"] as const)
                                                : []),
                                            "world",
                                            "record",
                                            "timeline",
                                            "sessions",
                                            "notes",
                                        ] as const
                                    ).map((kind) => (
                                        <button
                                            key={kind}
                                            type="button"
                                            aria-haspopup="dialog"
                                            disabled={
                                                kind === "sessions" && locked
                                            }
                                            onClick={(event) =>
                                                openSheet(
                                                    kind,
                                                    event.currentTarget,
                                                )
                                            }
                                        >
                                            {kind === "world"
                                                ? "World"
                                                : heading[kind]}
                                        </button>
                                    ))}
                                </div>
                                <div className="authored-tool-actions">
                                    <label className="authored-reply-length">
                                        Reply length
                                        <select
                                            value={
                                                lengthEdit.value === "brief"
                                                    ? "brief"
                                                    : "standard"
                                            }
                                            onChange={(event) => {
                                                void writePlayerPreference(
                                                    lengthKey,
                                                    event.currentTarget.value,
                                                ).catch(() => {});
                                            }}
                                        >
                                            <option value="brief">Brief</option>
                                            <option value="standard">
                                                Standard
                                            </option>
                                        </select>
                                    </label>
                                    <button
                                        type="button"
                                        onClick={onModelSettings}
                                    >
                                        {model?.loaded
                                            ? "Voice model settings"
                                            : "Set up local voice"}
                                    </button>
                                    {!modelBusy && !model?.loaded && !rulesOnly && (
                                        <button type="button" className="shell-text-button" onClick={() => {
                                            setRulesOnly(true);
                                            setToolsOpen(false);
                                            composer.current?.focus({ preventScroll: true });
                                        }}>
                                            Play with story rules only
                                        </button>
                                    )}
                                </div>
                                {lengthEdit.status === "error" &&
                                    lengthEdit.value !== null && (
                                        <p role="status">
                                            Reply length applies for this visit.
                                            It could not be saved.
                                        </p>
                                    )}
                                {!!otherPlaces.length && (
                                    <div
                                        className="authored-tool-actions"
                                        role="group"
                                        aria-label="Travel"
                                    >
                                        {otherPlaces.map(
                                            ({ placeId, place }) => (
                                                <button
                                                    key={placeId}
                                                    type="button"
                                                    disabled={composerLocked}
                                                    onClick={() =>
                                                        void send(placeId)
                                                    }
                                                >
                                                    Travel to {place}
                                                </button>
                                            ),
                                        )}
                                    </div>
                                )}
                            </div>
                        }
                    />
                }
            >
                {history ? (
                    <>
                        {history.earlier > 0 ? (
                            <p className="reader-status">
                                Showing the most recent turns. {history.earlier}{" "}
                                earlier in the story record.
                            </p>
                        ) : (
                            <div className="reader-opening">
                                {selectedOpening && (
                                    <h2>{selectedOpening.title}</h2>
                                )}
                                <ReaderVoice
                                    speaker={title.characterName}
                                    text={
                                        selectedOpening?.opening ??
                                        title.opening
                                    }
                                    portraitSrc={title.portrait ?? null}
                                    onOpenProfile={(button) =>
                                        openCharacter(button, cast[0])
                                    }
                                />
                                <AuthoredSceneArt
                                    title={title}
                                    image={selectedOpening?.image_id}
                                />
                            </div>
                        )}
                        <ol className="reader-transcript" aria-live="polite">
                            {[
                                ...(history.citedExchanges ?? []).filter(turn => turn.after === sourceReturn?.cited),
                                ...history.exchanges,
                            ].filter((exchange) => !pending?.expectVoice || exchange.id !== pending.request.turn)
                            .map((exchange) => (
                                <AuthoredTurn
                                    key={exchange.id}
                                    exchange={exchange}
                                    playerName={playerName}
                                    playerPortrait={persona.portrait}
                                    playerId={history.playerId}
                                    scope={{ story: title.scope.story, branch }}
                                    title={title}
                                    session={session}
                                    termComplete={completedAt !== undefined && exchange.eventIds.includes(completedAt)}
                                    ending={
                                        exchange === endingExchange
                                            ? ending
                                            : undefined
                                    }
                                    disabled={locked}
                                    onAnswerArrival={
                                        !locked && exchange === history.exchanges.at(-1) &&
                                        exchange.arrivalVoice && exchange.arrivalVoice.actor.id !== actor.id
                                            ? () => address(exchange.arrivalVoice!.actor)
                                            : undefined
                                    }
                                    onOpenProfile={(button, person) =>
                                        openCharacter(button, person ?? exchange.actor)
                                    }
                                    onFork={onFork}
                                />
                            ))}
                        </ol>
                        {ending &&
                            !endingExchange &&
                            !history.exchanges.length && (
                                <AuthoredEnding ending={ending} />
                            )}
                    </>
                ) : (
                    !error && <p role="status">Opening the local story.</p>
                )}
            </StoryReader>
            {sheet && (
                <CreatorSheet
                    key={sheet}
                    heading={heading[sheet]}
                    quickView={
                        sheet === "character" ||
                        sheet === "world" ||
                        sheet === "record"
                    }
                    onClose={closeSheet}
                >
                    {(sheet === "character" || sheet === "world") &&
                        (knowledgeError || (!session && error) ? (
                            <p className="sheet-dim" role="status">
                                Story information could not be loaded.{" "}
                                {session && (
                                    <button
                                        type="button"
                                        onClick={() =>
                                            setKnowledgeAttempt(
                                                (value) => value + 1,
                                            )
                                        }
                                    >
                                        Retry
                                    </button>
                                )}
                            </p>
                        ) : (
                            !knowledge && (
                                <p className="sheet-dim" role="status">
                                    Loading story information.
                                </p>
                            )
                        ))}
                    {sheet === "character" && (
                        <CharacterDetails
                            onEarlier={session && session.revision > 0 && !composerLocked
                                ? () => setSheet("timeline") : undefined}
                            actor={character}
                            history={history}
                            knowledge={knowledge}
                            onOpenExchange={openExchange}
                        />
                    )}
                    {sheet === "player" && (
                        <>
                            {history?.creator?.advancement && (
                                <CharacterStatus
                                    history={history}
                                    advancement={history.creator.advancement}
                                    onOpenExchange={openExchange}
                                />
                            )}
                            <AuthoredPersonaEditor
                                scope={{ story: title.scope.story, branch }}
                                acceptedName={history?.playerName ?? "You"}
                                persona={persona}
                            />
                            <PlayerNotes storyId={title.scope.story} />
                        </>
                    )}
                    {sheet === "world" && (
                        <WorldDetails
                            actor={actor}
                            cast={cast}
                            history={history}
                            knowledge={knowledge}
                            onOpenExchange={openExchange}
                        />
                    )}
                    {sheet === "gallery" && (
                        <section className="sheet-section">
                            <h3>
                                {gallery.length} of {galleryTotal} images
                            </h3>
                            {gallery.length === 0 && (
                                <p>Images appear as you reach their scenes.</p>
                            )}
                            {gallery.map((image) => (
                                <AuthoredSceneArt
                                    key={image.id}
                                    title={title}
                                    image={image.id}
                                />
                            ))}
                        </section>
                    )}
                    {sheet === "cast" && <CastDirectory title={title} currentPlace={actor.place} speakers={cast} />}
                    {sheet === "abilities" && (
                        <Abilities
                            history={history}
                            onOpenExchange={openExchange}
                        />
                    )}
                    {sheet === "relationships" && (
                        <ReaderRelationships
                            onEarlier={session && session.revision > 0 && !composerLocked
                                ? () => setSheet("timeline") : undefined}
                            cast={cast}
                            history={history}
                            onOpen={openExchange}
                        />
                    )}
                    {sheet === "timeline" && (
                        <>
                            {history && session && session.revision > 0 && !composerLocked && (
                                <CreatorHistoryRecord
                                    key={JSON.stringify([session.session, session.scope, session.revision, history.playerId])}
                                    session={session}
                                    playerId={history.playerId}
                                    title={title}
                                    onContinue={boundary => {
                                        closeSheet();
                                        onFork({ session, boundary, kind: "continue", subject: `event #${boundary}` });
                                    }}
                                />
                            )}
                            <ReaderTimeline
                                scope={{ story: title.scope.story, branch }}
                                history={history}
                                onOpen={openExchange}
                            />
                        </>
                    )}
                    {sheet === "inventory" && (
                        <ReaderInventory
                            history={history}
                            onOpen={openExchange}
                        />
                    )}
                    {sheet === "notes" && (
                        <PlayerNotes storyId={title.scope.story} />
                    )}
                    {sheet === "record" && (
                        <AuthoredStoryRecord
                            scope={{ story: title.scope.story, branch }}
                            title={title}
                            history={history}
                            onOpenExchange={openExchange}
                        />
                    )}
                    {sheet === "sessions" && sessionNaming}
                    {(sheet === "sessions" || sheet === "openings") && (
                        <CreatorSessionList
                            title={title}
                            current={branch}
                            opening={opening}
                            allowOpeningChoice
                            onOpen={(choice) => {
                                closeSheet();
                                onOpenSession(choice);
                            }}
                            onNew={(openingId) => {
                                closeSheet();
                                onFork({
                                    session:
                                        session?.scope.branch ===
                                        title.scope.branch
                                            ? session
                                            : undefined,
                                    boundary: 0,
                                    kind: "session",
                                    opening: openingId,
                                });
                            }}
                        />
                    )}
                </CreatorSheet>
            )}
        </EarlierExchangeContext.Provider>
    );
}
