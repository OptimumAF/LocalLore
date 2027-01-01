import {
    useId,
    useLayoutEffect,
    useRef,
    useState,
    useSyncExternalStore,
    type ReactNode,
} from "react";
import {
    AccountExchanges,
    AuthoredScene,
    AuthoredTurnReceipt,
    EarlierExchange,
} from "./AuthoredStoryRecord";
import type { CreatorTitle } from "./creator-library";
import {
    creatorTurnVoiceKey,
    parseSavedCreatorTurnVoice,
    voicesDecision,
    readCreatorTurnVoice,
    type CreatorSession,
    type CreatorTurnVoice,
    type CreatorExchange,
} from "./creator-play";
import type { CreatorEndingValue } from "./creator-play-effects";
import {
    getPlayerPreferenceEdit,
    responsePrefix,
    subscribePlayerPreferences,
} from "./desktop-preferences";
import type { Scope } from "./model";
import { ReaderScene, ReaderVoice } from "./ReaderTranscript";
import {
    writeResponses,
    type ResponseDirection,
    type ResponseVariant,
} from "./reader-timeline";

const authoredDirections: Record<ResponseDirection, string> = {
    balanced: "Balanced",
    action: "Action first",
    dialogue: "Dialogue first",
    consequences: "Emphasize the outcome",
};

type GeneratedVoice = Extract<CreatorTurnVoice, { provenance: "local_model" }>;
type AuthoredVariant = ResponseVariant & { voice?: GeneratedVoice };
type AuthoredHistory = { variants: AuthoredVariant[]; selected: number };
const noVariants: AuthoredHistory = { variants: [], selected: -1 };
const accountSourceLabel: Record<string, string> = {
    permit_relay: "Read the original account",
    decline_relay: "Read the original account",
    deliver_relay: "Read the permission",
    act_on_relay: "Read what they heard",
    begin_relay: "Read what they offered to check",
    inspect_relay: "Read what they agreed to inspect",
    decide_relay: "Read the inspection finding",
    reinspect_relay: "Read why they looked again",
    advice_place_relay: "Read what prompted the offer",
    offer_place_relay: "Read the earlier exchange",
    announce_place_relay: "Read the terms",
    assign_place_relay: "Read the visitor’s choice",
    signal_place_relay: "Read who is holding the place",
    arrive_place_relay: "Read the agreed signal",
    return_place_relay: "Read who agreed to help",
    recall_place_relay: "Read the exchange",
    "Refusal recalled": "Read why they declined",
    "Position recalled": "See where they put it",
    "Transfer recalled": "See who took the item",
    "Holder’s opinion": "See who took the item",
    "Item positioned": "See who took the item",
    "Placement declined": "See who took the item",
    "Work account": "Read earlier exchange",
    "Recalled own performance": "Read their original response",
    "Visual cue recalled": "Read the cue count",
    "Role carried out": "Read the agreement",
    "Player followed through": "Read their part",
    "Task called off": "Read the agreement",
    "Role declined": "Read the offer",
    "Recalls the player’s view": "Read the earlier account",
    "What the duty established": "Read the duty record",
    "Agreed inspection status": "Read the inspection agreement",
    "Views compared": "Read the first view",
    "Comparison recalled": "Read the comparison",
    "Advice about the account": "Read the original account",
    "Account needs checking": "Read the permission",
    "Attributed account": "Read the earlier exchange",
    "Invitation record": "Read the invitation decision",
    "Completed assignment": "Read when you completed the assignment",
};

// Earlier versions saved layout-only alternatives in this turn-scoped slot.
function authoredHistory(raw: string | null): AuthoredHistory {
    if (!raw) return noVariants;
    try {
        const value = JSON.parse(raw) as AuthoredHistory;
        if (
            !Array.isArray(value?.variants) ||
            value.variants.length > 16 ||
            !Number.isInteger(value.selected) ||
            value.selected < -1 ||
            value.selected >= value.variants.length
        )
            return noVariants;
        const variants: AuthoredVariant[] = [];
        for (const row of value.variants) {
            if (
                !row ||
                !Object.hasOwn(authoredDirections, row.direction) ||
                (row.wording !== 0 && row.wording !== 1)
            )
                return noVariants;
            const voice =
                row.voice &&
                parseSavedCreatorTurnVoice(JSON.stringify(row.voice));
            if (row.voice && voice?.provenance !== "local_model")
                return noVariants;
            variants.push({
                direction: row.direction,
                wording: row.wording,
                ...(voice?.provenance === "local_model" && { voice }),
            });
        }
        return { variants, selected: value.selected };
    } catch {
        return noVariants;
    }
}

function sameWords(left: string, right: string) {
    const words = (text: string) =>
        text
            .toLowerCase()
            .match(/[\p{L}\p{N}]+/gu)
            ?.join(" ");
    return words(left) === words(right);
}

function acceptedAction(exchange: CreatorExchange):
    | {
          prose: string;
          short: string;
          echo: boolean;
          dialogue?: string;
      }
    | undefined {
    const speaker = exchange.actor.name;
    const witness = `${speaker} witnessed you `;
    // A performed rule and a separately answered question share one receipt.
    // Show the rule's checked consequence as prose above the resident's words.
    if (exchange.creator?.gameplay?.some(effect => effect.title === "Answer to your follow-up" || effect.title === "Follow-up still open")) {
        const work = exchange.creator.gameplay.find(effect =>
            effect.kind === "performed" || effect.kind === "fulfilled" || effect.kind === "setback");
        if (work) return { prose: work.detail, short: work.detail, echo: false };
    }
    for (const effect of exchange.creator?.gameplay ?? []) {
        const { kind, title, detail } = effect;
        if (
            (kind === "applied" && detail.startsWith("Used ")) ||
            (kind === "shared" && detail.startsWith("Showed "))
        ) {
            const prose = `You ${detail[0].toLowerCase()}${detail.slice(1)}`;
            return {
                prose,
                short: prose,
                echo: sameWords(exchange.response, prose),
            };
        }
        if (kind !== "performed") continue;
        if (title === "Viewing space prepared") {
            const staging = /^I move (.+) from (.+) to (.+)\.$/.exec(detail);
            if (staging) {
                const [, object, from, to] = staging;
                const summary = `I've moved ${object} to ${to}. `;
                const echo = exchange.response.startsWith(summary);
                return {
                    prose: `${speaker} moves ${object} from ${from} to ${to}.`,
                    short: `${speaker} moves ${object} to ${to}.`,
                    echo,
                    dialogue: echo
                        ? exchange.response.slice(summary.length)
                        : undefined,
                };
            }
        }
        if (
            title === "Escorted access" &&
            detail.startsWith("I take you along ")
        ) {
            const sentence = detail.indexOf(". ");
            if (sentence > 0 && sameWords(exchange.response, detail)) {
                const prose = `${speaker} takes ${detail.slice(7, sentence + 1)}`;
                return {
                    prose,
                    short: prose,
                    echo: true,
                    dialogue: detail.slice(sentence + 2),
                };
            }
        }
        if (
            title === "Visitors escorted" &&
            sameWords(exchange.response, detail)
        ) {
            const visit =
                /^I take (.+)\. They stay with me and leave (.+)\. I bring them back once everyone has had a turn\.$/.exec(
                    detail,
                );
            if (visit) {
                const [, route, object] = visit;
                const short = `${speaker} takes ${route}.`;
                return {
                    prose: `${short} They stay with ${speaker} and leave ${object}. ${speaker} brings them back once everyone has had a turn.`,
                    short,
                    echo: true,
                };
            }
        }
        if (detail.startsWith(witness)) {
            const work = detail.slice(witness.length);
            return {
                prose: `With ${speaker} watching, you ${work}`,
                short: `You ${work}`,
                echo: sameWords(exchange.response, `I saw you ${work}`),
            };
        }
        if (detail.startsWith("You ")) {
            const route = /^You moved (.+) from (.+) to (.+)\.$/.exec(detail);
            return {
                prose: detail,
                short: route ? `You moved ${route[1]} to ${route[3]}.` : detail,
                echo: sameWords(exchange.response, detail),
            };
        }
    }
}

function consequence(exchange: CreatorExchange) {
    const effects = exchange.creator;
    if (
        effects?.gameplay?.some(
            ({ kind, title }) =>
                kind === "fulfilled" && title === "Visit completed",
        )
    )
        return "The visit has gone ahead under the agreed terms.";
    if (effects?.gameplay?.some(({ kind }) => kind === "fulfilled"))
        return "You’ve made good on your agreement.";
    const goal = effects?.gameplay?.find(
        ({ kind }) => kind === "goal_completed",
    );
    if (goal) return `You’ve reached your goal: ${goal.detail}.`;
    const note = effects?.notes[0];
    if (note) return `You discover “${note.title}”.`;
    const stat = effects?.stats.find(
        ({ previous, value }) => previous !== value,
    );
    if (stat)
        return `${stat.name} changes from ${stat.previous} to ${stat.value}.`;
}

export function AuthoredTurnControls({
    receipt,
    children,
    childrenLabel = "Response options",
    receiptLabel = "Changes",
}: {
    receipt: ReactNode;
    children?: ReactNode;
    childrenLabel?: string;
    receiptLabel?: string;
}) {
    const changesId = useId();
    const optionsId = useId();
    const changesButton = useRef<HTMLButtonElement>(null);
    const changesPanel = useRef<HTMLDivElement>(null);
    const optionsButton = useRef<HTMLButtonElement>(null);
    const [panel, setPanel] = useState<"changes" | "options">();
    useLayoutEffect(() => {
        if (panel !== "changes") return;
        const receipt = changesPanel.current;
        const button = changesButton.current;
        const history = receipt?.closest(".reader-history");
        if (!receipt || !button || !history) return;
        // Only reveal on opening. Keep the toggle visible even for a long
        // record, leaving focus and subsequent scrolling with the reader.
        const top = history.getBoundingClientRect().top + history.clientTop;
        const overflow =
            receipt.getBoundingClientRect().bottom - top - history.clientHeight;
        // Leave space for the focus outline and its offset.
        const room = button.getBoundingClientRect().top - top - 5;
        if (overflow > 0 && room > 0)
            history.scrollTop += Math.min(overflow, room);
    }, [panel]);
    return (
        <div
            className="authored-turn-controls"
            onKeyDown={(event) => {
                // The first Escape belongs to the input method while the
                // player is still composing a report or another turn edit.
                if (
                    event.key !== "Escape" ||
                    !panel ||
                    event.defaultPrevented ||
                    event.nativeEvent.isComposing ||
                    event.nativeEvent.keyCode === 229
                )
                    return;
                event.preventDefault();
                event.stopPropagation();
                setPanel(undefined);
                const button = (panel === "changes"
                    ? changesButton
                    : optionsButton
                ).current;
                button?.focus({ preventScroll: true });
                // A later turn can keep the transcript scrolled past the
                // collapsed receipt or report. Bring back its keyboard trigger.
                if (button) {
                    const history = button.closest(".reader-history");
                    if (!history) return;
                    const top = history.getBoundingClientRect().top + history.clientTop;
                    const hidden = top + 5 - button.getBoundingClientRect().top;
                    if (hidden > 0) history.scrollTop -= hidden;
                }
            }}
        >
            <div className="authored-turn-actions">
                <button
                    type="button"
                    ref={changesButton}
                    aria-expanded={panel === "changes"}
                    aria-controls={changesId}
                    onClick={() =>
                        setPanel(panel === "changes" ? undefined : "changes")
                    }
                >
                    {receiptLabel}
                </button>
                {children && (
                    <button
                        type="button"
                        ref={optionsButton}
                        aria-expanded={panel === "options"}
                        aria-controls={optionsId}
                        onClick={() =>
                            setPanel(
                                panel === "options" ? undefined : "options",
                            )
                        }
                    >
                        {childrenLabel}
                    </button>
                )}
            </div>
            <div
                id={changesId}
                ref={changesPanel}
                className="authored-turn-panel"
                hidden={panel !== "changes"}
            >
                {receipt}
            </div>
            {children && (
                <div
                    id={optionsId}
                    className="authored-turn-panel"
                    hidden={panel !== "options"}
                >
                    {children}
                </div>
            )}
        </div>
    );
}

export function AuthoredEnding({ ending, voiced = false }: { ending: CreatorEndingValue; voiced?: boolean }) {
    return (
        <section className="reader-ending">
            <h2>{ending.title}</h2>
            {voiced ? (
                <details>
                    <summary>Read the story epilogue</summary>
                    <p>{ending.epilogue}</p>
                </details>
            ) : <ReaderVoice speaker="Narrator" text={ending.epilogue} />}
        </section>
    );
}

export function AuthoredResponse({
    exchange,
    session,
    scope,
    playerId,
    speaker,
    portrait,
    title,
    interpreted,
    ending,
    termComplete,
    replaceReply,
    disabled,
    onOpenProfile,
    children,
}: {
    exchange: CreatorExchange;
    session: CreatorSession | null;
    scope: Scope;
    playerId: string;
    speaker: string;
    portrait?: string;
    title: CreatorTitle;
    interpreted: boolean;
    ending?: CreatorEndingValue;
    termComplete: boolean;
    replaceReply: boolean;
    disabled: boolean;
    onOpenProfile: (opener: HTMLButtonElement) => void;
    children?: ReactNode;
}) {
    const key =
        responsePrefix +
        JSON.stringify([
            "authored",
            scope.story,
            scope.branch,
            playerId,
            exchange.id,
            exchange.before,
            exchange.after,
        ]);
    const preference = useSyncExternalStore(subscribePlayerPreferences, () =>
        getPlayerPreferenceEdit(key),
    );
    const voiceKey = creatorTurnVoiceKey(scope, playerId, exchange);
    const voicePreference = useSyncExternalStore(
        subscribePlayerPreferences,
        () => getPlayerPreferenceEdit(voiceKey),
    );
    const originalVoice = parseSavedCreatorTurnVoice(voicePreference.value);
    const history = authoredHistory(preference.value);
    const selected = history.variants[history.selected];
    const [requestedDirection, setRequestedDirection] =
        useState<ResponseDirection>();
    const [generating, setGenerating] = useState(false);
    const [feedback, setFeedback] = useState("");
    const [reportProblem, setReportProblem] = useState("");
    const generationInFlight = useRef(false);
    const directionId = useId();
    const versionId = useId();
    const directions: ResponseDirection[] = ["balanced"];
    const action = acceptedAction(exchange);
    const outcome = consequence(exchange);
    const effects = exchange.creator;
    if (action) directions.push("action");
    if (exchange.reply && !replaceReply) directions.push("dialogue");
    if (outcome) directions.push("consequences");
    const variant =
        selected && directions.includes(selected.direction) ? selected : null;
    const localVoice = exchange.witnessedAnswer && !voicesDecision(originalVoice, exchange)
        ? undefined
        : (variant?.voice ?? originalVoice);
    const preferredDirection =
        requestedDirection ?? variant?.direction ?? "balanced";
    const activeDirection = directions.includes(preferredDirection)
        ? preferredDirection
        : "balanced";
    const visitor = exchange.creator?.gameplay?.find(g => g.division?.step === "choose")?.division?.speaker;
    const visitingSpeaker = visitor && visitor !== speaker ? visitor : undefined;
    function reply(text: string, compact = false, reaction?: string) {
        const member = effects?.gameplay?.some(g => g.division?.step === "announce_place_relay")
            ? /^Someone in the line: [“"](.+)[”"]$/u.exec(text) : null;
        const displayText = member?.[1] ?? text.replace(/^Location l-[a-z0-9-]+ is named (?=[^\n])/u, "");
        return exchange.reply ? (
            <ReaderVoice
                speaker={member ? "Someone in the line" : visitingSpeaker ?? speaker}
                text={displayText}
                portraitSrc={member || visitingSpeaker ? null : portrait ?? null}
                onOpenProfile={member || visitingSpeaker ? undefined : onOpenProfile}
                speech
                compact={compact}
                additionalSpeech={reaction}
            />
        ) : (
            <ReaderScene
                text={displayText}
                people={[speaker]}
                portraitSrc={visitingSpeaker ? null : portrait ?? null}
                onOpenProfile={visitingSpeaker ? undefined : onOpenProfile}
            />
        );
    }
    const original = reply(exchange.response);
    const voiceText =
        localVoice &&
        (!ending || localVoice.provenance === "local_model") &&
        "text" in localVoice &&
        typeof localVoice.text === "string" &&
        !sameWords(exchange.response, localVoice.text)
            ? localVoice.text
            : undefined;
    const reaction =
        localVoice &&
        "presentation" in localVoice &&
        localVoice.presentation === "reaction";
    const compact = variant !== null && variant.wording === 0;
    const responseParagraphs = exchange.response.split(/\n\s*\n/);
    const responseAfterAction =
        action && responseParagraphs.length > 1 && sameWords(action.prose, responseParagraphs[0])
            ? responseParagraphs.slice(1).join("\n\n")
            : exchange.response;
    const originalText =
        exchange.witnessedAnswer ??
        (action?.echo ? action.dialogue : responseAfterAction);
    const showOriginal =
        !replaceReply &&
        originalText &&
        (!voiceText || reaction || action?.dialogue);
    const spoken =
        !replaceReply &&
        (showOriginal
            ? reply(
                  originalText,
                  compact,
                  voiceText && !sameWords(originalText, voiceText)
                      ? voiceText
                      : undefined,
              )
            : voiceText && reply(voiceText, compact));
    const emphasize = variant?.direction === "consequences";
    const deed = action && (
        <p className="authored-prose">
            {variant?.wording === 1 ? action.short : action.prose}
        </p>
    );
    const trialMark = voiceText && !reaction && effects?.gameplay?.some(e => e.practical)
        ? effects.gameplay.find(e => e.kind === "fulfilled" && effects.stats.some(s => s.phrase === e.detail))
        : undefined;
    const lesson = voiceText && !reaction && effects?.gameplay?.some(e =>
        e.kind === "learned" && e.title === "Lesson completed" && e.detail.endsWith(title.creator_rules?.advancement?.invitation ?? "")
    ) ? title.creator_rules?.advancement : undefined;
    const invitation = voiceText && !reaction && effects?.gameplay?.find(e =>
        e.title === "Invitation answered" && (e.kind === "agreed" || e.kind === "declined")
    );
    const assignment = voiceText && !reaction && effects?.gameplay?.find(e =>
        e.title === "Assignment completed" || e.title === "Completed assignment"
    );
    const effort = lesson && title.creator_rules?.stats.find(s => s.id === lesson.effort_stat);
    const quietOutcome = emphasize && !trialMark && outcome && (
        <p className="authored-prose">{outcome}</p>
    );
    const replyFirst = variant?.direction === "dialogue";

    const canRegenerate =
        !!session &&
        session.revision === exchange.after &&
        exchange.reply &&
        !ending &&
        !replaceReply &&
        !exchange.witnessedAnswer &&
        (!exchange.originalScope ||
            exchange.originalScope.branch === scope.branch);

    async function regenerate() {
        if (
            !session ||
            !canRegenerate ||
            disabled ||
            generationInFlight.current
        )
            return;
        generationInFlight.current = true;
        setGenerating(true);
        setFeedback("");
        try {
            const voice = await readCreatorTurnVoice(
                session,
                exchange.id,
                activeDirection,
            );
            if (voice.provenance !== "local_model") {
                setFeedback(
                    voice.reason === "rule_response"
                        ? "This answer follows from the accepted turn."
                        : voice.reason === "witnessed_recall"
                          ? "This reply recalls the words shared on this timeline."
                          : voice.reason === "model_unavailable"
                            ? "Load a local model in Settings to generate another reply."
                            : voice.reason === "busy"
                              ? "The model is answering a turn. Try again when it finishes."
                              : voice.reason === "stale"
                                ? "The story has moved on. Edit this turn in a new session to try another reply."
                                : "The model could not produce another grounded reply.",
                );
                return;
            }
            const repeated = (line?: string) =>
                line && sameWords(line, voice.text);
            if (
                repeated(exchange.response) ||
                repeated(originalVoice?.text) ||
                history.variants.some((saved) => repeated(saved.voice?.text))
            ) {
                setFeedback(
                    "The model returned a reply already shown. Try another focus.",
                );
                return;
            }
            const variants = [
                ...history.variants,
                {
                    direction: activeDirection,
                    wording: 0 as const,
                    voice,
                },
            ];
            await writeResponses(key, {
                variants,
                selected: variants.length - 1,
            });
        } catch {
            setFeedback(
                "This response choice could only be kept for this session.",
            );
        } finally {
            generationInFlight.current = false;
            setGenerating(false);
        }
    }

    function select(next: AuthoredHistory) {
        if (!disabled) void writeResponses(key, next).catch(() => {});
    }

    return (
        <div className="reader-turn-tools">
            <div className="reader-turn-response" aria-live="polite">
                {effects?.gameplay?.filter(e => e.division?.step === "carry").map(e => (
                    <small key={e.source}>{e.division?.helper} asks {e.division?.recipient} aloud</small>
                ))}

                {emphasize && quietOutcome}
                {effects?.gameplay?.some(e => e.title === "Player words recalled") && (
                    <small>Quoting your earlier words</small>
                )}
                {voiceText && !reaction && responseParagraphs.length === 2 &&
                    effects?.gameplay?.some(e => e.kind === "performed" &&
                        e.title === "Witness demonstrates the movement" &&
                        e.agreement !== undefined && e.agreement === localVoice?.witnessed_event) && (
                        <p className="authored-prose">{responseParagraphs[1]}</p>
                    )}
                {replyFirst && spoken}
                {deed}
                {!replyFirst && spoken}
                {trialMark && <p className="reader-status">{trialMark.detail}</p>}
                {invitation && <p className="reader-status">Invitation {invitation.kind === "agreed" ? "accepted · one visit" : "declined"}</p>}
                {assignment && <p className="reader-status">
                    {assignment.kind === "applied"
                        ? [assignment.title, ...effects!.stats.map(change => change.phrase)].join(" · ")
                        : "Already completed · No additional cost"}
                </p>}
                {termComplete && (invitation || assignment) && <p className="reader-status">Term complete</p>}
                {lesson && effort && <>
                    <p className="reader-status">{lesson.ability} · Rank 1 · {lesson.assignment_place} · Costs 1 {effort.name} to use</p>
                    <p className="reader-status">Invitation from {speaker} · {lesson.invitation}</p>
                </>}
                {!emphasize && quietOutcome}
                {effects?.gameplay?.map((effect) =>
                    effect.kind === "proposed" && effect.title === "Terms still open" ? (
                        <p className="reader-status" key={effect.source}>
                            This job still needs someone to take it.
                            {effect.agreement !== undefined && (
                                <EarlierExchange event={effect.agreement} label="Read the offer" />
                            )}
                        </p>
                    ) : null,
                )}
                <AccountExchanges exchange={exchange} scope={scope} />
                {effects?.gameplay?.map(e => {
                    if (e.custody_source !== undefined && e.custody_source <= exchange.before) {
                        return <EarlierExchange key={e.source} event={e.custody_source} label="See who took the item" />;
                    }
                    const key = e.division?.relay ? e.division.step : e.title;
                    if (!Object.hasOwn(accountSourceLabel, key) || e.agreement === undefined || e.agreement > exchange.before ||
                        e.agreement === localVoice?.witnessed_event) return null;
                    return <EarlierExchange key={e.source} event={e.agreement}
                        label={accountSourceLabel[key]} showAudience={key === "Work account"} />;
                })}
                {localVoice?.witnessed_event !== undefined && localVoice.witnessed_event <= exchange.before && (
                    <EarlierExchange event={localVoice.witnessed_event} label="What they remember" />
                )}
                {effects?.gameplay
                    ?.filter((effect) => effect.conduct)
                    .map((effect) => (
                        <EarlierExchange
                            key={effect.kind + effect.source}
                            event={effect.conduct!.basis}
                            label={
                                effect.conduct!.kind.startsWith("account_")
                                    ? "Read the earlier account"
                                    : "What they remember"
                            }
                        />
                    ))}
                {effects?.gameplay?.map((effect) => {
                    const trust = effect.trust;
                    if (!trust?.kind.startsWith("review_") || trust.basis === undefined)
                        return null;
                    return (
                        <EarlierExchange
                            key={"review-" + effect.source}
                            event={trust.basis}
                            label="What they remember"
                        />
                    );
                })}
                {effects?.scenes?.map((scene) => (
                    <AuthoredScene key={scene.id} title={title} scene={scene} />
                ))}
                {ending && <AuthoredEnding ending={ending} voiced={!!voiceText && !reaction} />}
            </div>
            <AuthoredTurnControls
                receiptLabel={
                    effects &&
                    (effects.gameplay?.length ||
                        effects.notes.length ||
                        effects.stats.length ||
                        effects.scenes?.length ||
                        effects.ending)
                        ? "Changes"
                        : "Turn record"
                }
                receipt={
                    <AuthoredTurnReceipt
                        exchange={exchange}
                        voice={localVoice}
                        interpreted={interpreted}
                        replacedWording={Boolean(voiceText && !showOriginal && spoken)}
                        acceptedReply={
                            showOriginal &&
                            originalText === exchange.response &&
                            !voiceText
                                ? null
                                : original
                        }
                    />
                }
            >
                <div
                    className="reader-turn-option-group"
                    role="group"
                    aria-label="Response options"
                >
                    {canRegenerate && history.variants.length < 16 && (
                        <div className="reader-turn-option-actions">
                            <div className="reader-turn-option-field">
                                <label htmlFor={directionId}>Focus</label>
                                <select
                                    id={directionId}
                                    value={activeDirection}
                                    disabled={disabled || generating}
                                    onChange={(event) =>
                                        setRequestedDirection(
                                            event.currentTarget
                                                .value as ResponseDirection,
                                        )
                                    }
                                >
                                    {directions.map((option) => (
                                        <option key={option} value={option}>
                                            {authoredDirections[option]}
                                        </option>
                                    ))}
                                </select>
                            </div>
                            <button
                                type="button"
                                disabled={disabled || generating}
                                onClick={() => void regenerate()}
                            >
                                {generating
                                    ? "Writing another reply…"
                                    : "Regenerate response"}
                            </button>
                        </div>
                    )}
                    {feedback && <p role="status">{feedback}</p>}
                    {history.variants.length > 0 && (
                        <div className="reader-turn-option-field">
                            <label htmlFor={versionId}>Version</label>
                            <select
                                id={versionId}
                                value={variant ? history.selected : -1}
                                disabled={disabled || generating}
                                onChange={(event) =>
                                    select({
                                        ...history,
                                        selected: Number(
                                            event.currentTarget.value,
                                        ),
                                    })
                                }
                            >
                                <option value={-1}>
                                    {replaceReply
                                        ? "Ending presentation"
                                        : "Original response"}
                                </option>
                                {history.variants.map((option, index) =>
                                    directions.includes(option.direction) ? (
                                        <option key={index} value={index}>
                                            {option.voice
                                                ? `Reply ${index + 2}`
                                                : option.wording === 0
                                                  ? "Alternate"
                                                  : "Shorter alternate"}
                                            {" · "}
                                            {
                                                authoredDirections[
                                                    option.direction
                                                ]
                                            }
                                        </option>
                                    ) : null,
                                )}
                            </select>
                        </div>
                    )}
                    {preference.status === "saving" && (
                        <p role="status">Saving response choice.</p>
                    )}
                    <details className="shell-title-report">
                        <summary>Report a response</summary>
                        <p>Describe the problem with a fictional example. You decide whether to share the preview.</p>
                        <label>
                            What went wrong?
                            <textarea rows={2} maxLength={1200} value={reportProblem} spellCheck={false}
                                onChange={(event) => setReportProblem(event.currentTarget.value)} />
                        </label>
                        <label>
                            Response report preview
                            <textarea readOnly rows={3} spellCheck={false} value={[
                                "LocalLore Windows reader",
                                "Recorded voice: " + (localVoice?.provenance ?? "unavailable"),
                                "Problem observed: " + reportProblem,
                            ].join("\n")} />
                        </label>
                        <p>This preview stays on your device. For a gameplay bug, share a fictional example at github.com/OptimumAF/LocalLore/issues. You can omit your words and the character’s reply.</p>
                    </details>
                    {preference.value !== null &&
                        preference.status === "error" && (
                            <p role="status">
                                This response choice could only be kept for this
                                session.
                            </p>
                        )}
                </div>
                {children}
            </AuthoredTurnControls>
        </div>
    );
}
