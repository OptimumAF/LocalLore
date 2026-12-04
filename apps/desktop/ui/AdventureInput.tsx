import { useState, type ReactNode, type RefObject } from "react";
import { privateDialogueFor } from "./adventure-input";
import type { Controller } from "./controller";
import { inputTooLong, resolveGoalTurn } from "./goal-turn-input";
import { SceneChoices } from "./GoalPlay";
import type { GoalWorld } from "./goal-world";
import type { AdventureChoice, LanternAdventure } from "./lantern-adventure";
import { sameScope, type Intent, type PlayView } from "./model";
import {
    submitReaderTurn,
    useReaderDrafts,
    useReaderDraftSelection,
} from "./reader-session";
import type { SkillAnswers, SkillQuestion } from "./skill-input";
import { SkillTurnAnswer } from "./SkillTurnAnswer";
import { StoryComposer } from "./StoryReader";

interface AdventureInputProps {
    adventure: LanternAdventure;
    activeGoal: GoalWorld | null;
    play: PlayView;
    controller: Controller;
    disabled: boolean;
    modelLoaded: boolean;
    waitingForModel: boolean;
    tools: ReactNode;
    toolsOpen: boolean;
    setToolsOpen: (open: boolean) => void;
    draftInput: RefObject<HTMLTextAreaElement | null>;
    status?: ReactNode;
}

const quoteStyle = {
    whiteSpace: "pre-wrap",
    overflowWrap: "anywhere",
} as const;
const privateVoice: Record<
    string,
    Record<"first" | "returning" | "recall" | "unknown", string>
> = {
    Mira: {
        first: "Come a little closer. I hear you. That stays by this crate with me.",
        returning:
            "You've trusted me with your words before. I'll keep these close too.",
        recall: "I remember what you told me when it was just the two of us.",
        unknown:
            "I don't remember you telling me anything in confidence. You can tell me now if you like.",
    },
    Sable: {
        first: "I've heard you now, in your own words. I'll keep them here in the tower.",
        returning:
            "I remember our other talk. I'm listening just as closely now.",
        recall: "I remember. You told me yourself.",
        unknown:
            "I can tell you what I saw from the tower. If there's something else I should hear, tell me yourself.",
    },
    Oren: {
        first: "Mind the wind. I heard you, and I'll keep it to myself.",
        returning: "I kept your words last time. I'll do the same with these.",
        recall: "Aye, I remember what you said down here by the rail.",
        unknown:
            "I've heard the wind and the tide. If you've something private to tell me, I'm here.",
    },
    Nell: {
        first: "I hear you. That stays here at the landing with me.",
        returning:
            "I remember you trusted me to keep your words before. I’m listening.",
        recall: "I remember what you said here at the landing.",
        unknown: "Tell me yourself if there’s something you want me to know.",
    },
};

export function latestPrivateReply(play: PlayView, people: readonly string[]) {
    const [person] = people;
    if (people.length !== 1 || !Object.hasOwn(privateVoice, person))
        return null;
    const conversation = privateDialogueFor(play, person.toLowerCase());
    if (!conversation.justHeard) return null;
    const voice = privateVoice[person];
    return {
        speaker: person,
        text: conversation.returningConfidence ? voice.returning : voice.first,
    };
}

type TurnReview = {
    revision: number;
    draft: string;
    message: string;
    choices?: AdventureChoice[];
    skillQuestion?: SkillQuestion;
    skillAnswers?: SkillAnswers;
};

export function AdventureInput({
    adventure,
    activeGoal,
    controller,
    play,
    disabled,
    modelLoaded,
    waitingForModel,
    tools,
    toolsOpen,
    setToolsOpen,
    draftInput,
    status,
}: AdventureInputProps) {
    const {
        mode,
        text: drafts,
        setMode,
        setText,
    } = useReaderDrafts(controller, play);
    const draft = drafts[mode] ?? "";
    const recordDraftSelection = useReaderDraftSelection(
        controller,
        play,
        mode,
        draftInput,
    );
    const [feedback, setFeedback] = useState<TurnReview | null>(null);
    const world = activeGoal ?? adventure;
    const [person] = world.people;
    const recipient = world.people.length === 1 ? person : undefined;
    const tooLong = inputTooLong(draft);
    const review =
        feedback?.revision === play.revision && feedback.draft === draft
            ? feedback
            : null;

    const setDraft = (value: string) => {
        setText(mode, value);
        setFeedback(null);
    };
    const submit = async (intent: Intent, confirmation?: AdventureChoice[]) => {
        if (waitingForModel) return;
        const accepted = await submitReaderTurn(controller, play, intent, {
            kind: mode,
            text: draft,
        });
        if (accepted) {
            setFeedback(null);
            draftInput.current?.focus({ preventScroll: true });
            return;
        }
        const current = controller.get();
        if (
            confirmation?.length &&
            (current.visibleError === "ClarificationRequired" ||
                current.visibleError === "ModelUnavailable") &&
            current.play?.revision === play.revision &&
            sameScope(current.play.scope, play.scope)
        ) {
            setFeedback({
                revision: play.revision,
                draft,
                message:
                    "You can send your question using the story's built-in dialogue.",
                choices: confirmation,
            });
        }
    };
    const send = (answer?: string) => {
        if (disabled || waitingForModel || !draft.trim() || tooLong) return;
        const skillAnswers =
            review?.skillQuestion && answer
                ? {
                      ...review.skillAnswers,
                      [review.skillQuestion.slot]: answer,
                  }
                : undefined;
        const turn = resolveGoalTurn(
            review?.draft ?? draft,
            mode,
            world,
            play,
            modelLoaded,
            skillAnswers,
        );
        if ("intent" in turn) {
            setFeedback(null);
            void submit(turn.intent, turn.confirmation);
        } else {
            setFeedback({
                revision: play.revision,
                draft,
                ...turn,
                skillAnswers,
            });
        }
    };
    const submitTool = async (intent: Intent) => {
        if (await submitReaderTurn(controller, play, intent)) {
            setToolsOpen(false);
            draftInput.current?.focus({ preventScroll: true });
        }
    };

    return (
        <StoryComposer
            id="lantern-input"
            draftRef={draftInput}
            draft={draft}
            label={mode === "dialogue" ? "What do you say?" : "Your turn"}
            context={
                recipient
                    ? `With ${recipient}`
                    : world.people.length > 1
                      ? `With ${world.people.join(" and ")}`
                      : undefined
            }
            placeholder={
                mode === "dialogue"
                    ? recipient
                        ? `What do you say to ${recipient}?`
                        : "Who are you speaking to?"
                    : world.people.length
                      ? "What do you do or say?"
                      : "What do you do here?"
            }
            onDraftChange={setDraft}
            onDraftSelection={recordDraftSelection}
            onSend={() => send()}
            disabled={disabled}
            sendDisabled={waitingForModel}
            invalid={tooLong}
            status={status}
            toolsOpen={toolsOpen}
            onToolsOpenChange={setToolsOpen}
            clarification={
                <>
                    {tooLong && (
                        <p className="reader-status" role="status">
                            Shorten your turn before sending it.
                        </p>
                    )}
                    {review && (
                        <div className="lantern-input-review reader-clarification">
                            <p role="status">{review.message}</p>
                            {review.skillQuestion && (
                                <SkillTurnAnswer
                                    key={review.skillQuestion.slot}
                                    question={review.skillQuestion}
                                    disabled={disabled || waitingForModel}
                                    onAnswer={send}
                                />
                            )}
                            {review.choices && (
                                <SceneChoices
                                    choices={review.choices}
                                    disabled={disabled || waitingForModel}
                                    onChoice={(choice) =>
                                        void submit(choice.intent)
                                    }
                                />
                            )}
                        </div>
                    )}
                </>
            }
            tools={
                <>
                    {world.choices.length > 0 && (
                        <details className="reader-options reader-suggestions">
                            <summary>Suggested actions</summary>
                            <SceneChoices
                                choices={world.choices}
                                disabled={disabled}
                                onChoice={(choice) =>
                                    void submitTool(choice.intent)
                                }
                            />
                        </details>
                    )}
                    {tools}
                    {recipient && (
                        <ConversationTools
                            key={recipient}
                            recipient={recipient}
                            play={play}
                            disabled={disabled}
                            onShare={(intent) => void submitTool(intent)}
                        />
                    )}
                    <details className="reader-options">
                        <summary>How to send this turn</summary>
                        <fieldset
                            className="lantern-input-mode reader-composer-modes"
                            disabled={disabled}
                        >
                            <legend className="sr-only">Turn type</legend>
                            <label>
                                <input
                                    type="radio"
                                    name="lantern-input-mode"
                                    checked={mode === "action"}
                                    onChange={() => {
                                        setMode("action");
                                        setFeedback(null);
                                        setToolsOpen(false);
                                        draftInput.current?.focus({
                                            preventScroll: true,
                                        });
                                    }}
                                />
                                Automatic
                            </label>
                            <label>
                                <input
                                    type="radio"
                                    name="lantern-input-mode"
                                    checked={mode === "dialogue"}
                                    onChange={() => {
                                        setMode("dialogue");
                                        setFeedback(null);
                                        setToolsOpen(false);
                                        draftInput.current?.focus({
                                            preventScroll: true,
                                        });
                                    }}
                                />
                                Dialogue
                            </label>
                        </fieldset>
                    </details>
                </>
            }
        />
    );
}

function ConversationTools({
    recipient,
    play,
    disabled,
    onShare,
}: {
    recipient: string;
    play: PlayView;
    disabled: boolean;
    onShare: (intent: Intent) => void;
}) {
    const [recallRevision, setRecallRevision] = useState<number | null>(null);
    const [shareReview, setShareReview] = useState<{
        revision: number;
        selected: number | null;
    } | null>(null);
    const audience = recipient.toLowerCase();
    const voice = privateVoice[recipient];
    const conversation = privateDialogueFor(play, audience);
    const words = conversation.heard;
    const recalling = recallRevision === play.revision;
    const shareable = conversation.shareable;
    const canShare =
        shareable.length > 0 && (recalling || conversation.heardOpener);
    const sharing =
        shareReview?.revision === play.revision ? shareReview : null;
    const selectedLine = shareable.find(
        (word) => word.sequence === sharing?.selected,
    );

    return (
        <details className="reader-options">
            <summary>Conversations with {recipient}</summary>
            <button
                type="button"
                disabled={disabled}
                aria-controls="lantern-recalled-words"
                aria-expanded={recalling}
                onClick={() =>
                    setRecallRevision(recalling ? null : play.revision)
                }
            >
                {recalling
                    ? "Hide recalled words"
                    : `Ask ${recipient} to recall your words`}
            </button>
            <div
                id="lantern-recalled-words"
                className={recalling ? "lantern-input-dialogue" : undefined}
                aria-live="polite"
            >
                {recalling ? (
                    <>
                        {voice && (
                            <p>
                                <strong>{recipient}</strong>{" "}
                                <q>
                                    {conversation.heardConfidence
                                        ? voice.recall
                                        : voice.unknown}
                                </q>
                            </p>
                        )}
                        {words.length > 0 && (
                            <ul
                                aria-label={`Words ${recipient} heard from you`}
                            >
                                {words
                                    .slice()
                                    .sort(
                                        (a, b) =>
                                            Number(a.text.endsWith("?")) -
                                            Number(b.text.endsWith("?")),
                                    )
                                    .map((word) => (
                                        <li key={word.sequence}>
                                            <q style={quoteStyle}>
                                                {word.text}
                                            </q>
                                        </li>
                                    ))}
                            </ul>
                        )}
                    </>
                ) : null}
            </div>
            {(canShare || sharing) && (
                <section
                    className="lantern-input-review"
                    aria-label="Share your own words"
                >
                    {sharing ? (
                        <>
                            <fieldset disabled={disabled}>
                                <legend>
                                    Choose words from an earlier conversation
                                </legend>
                                <ul>
                                    {shareable.map((word) => (
                                        <li key={word.sequence}>
                                            <label>
                                                <input
                                                    type="radio"
                                                    name="lantern-input-share-line"
                                                    value={word.sequence}
                                                    checked={
                                                        sharing.selected ===
                                                        word.sequence
                                                    }
                                                    onChange={() =>
                                                        setShareReview({
                                                            ...sharing,
                                                            selected:
                                                                word.sequence,
                                                        })
                                                    }
                                                />{" "}
                                                <q style={quoteStyle}>
                                                    {word.text}
                                                </q>
                                            </label>
                                        </li>
                                    ))}
                                </ul>
                            </fieldset>
                            <p>
                                {recipient} hears the selected words when you
                                confirm.
                            </p>
                            <div className="lantern-input-actions">
                                <button
                                    type="button"
                                    disabled={disabled || !selectedLine}
                                    onClick={() => {
                                        if (selectedLine) {
                                            onShare({
                                                kind: "dialogue",
                                                value: {
                                                    audience: [audience],
                                                    text: selectedLine.text,
                                                },
                                            });
                                        }
                                    }}
                                >
                                    Confirm sharing with {recipient}
                                </button>
                                <button
                                    type="button"
                                    onClick={() => setShareReview(null)}
                                >
                                    Cancel sharing
                                </button>
                            </div>
                        </>
                    ) : (
                        <button
                            type="button"
                            disabled={disabled}
                            onClick={() =>
                                setShareReview({
                                    revision: play.revision,
                                    selected:
                                        shareable.length === 1
                                            ? shareable[0].sequence
                                            : null,
                                })
                            }
                        >
                            Review a line to confide to {recipient}
                        </button>
                    )}
                </section>
            )}
        </details>
    );
}
