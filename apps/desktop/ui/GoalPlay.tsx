import { useState } from "react";
import type { Controller } from "./controller";
import { GoalJournal } from "./GoalJournal";
import { inputTooLong } from "./goal-turn-input";
import { resolvePlayerGoal, type GoalWorld } from "./goal-world";
import type { AdventureChoice } from "./lantern-adventure";
import type { Intent, PlayView } from "./model";
import {
    readSkillAnswer,
    type SkillAnswers,
    type SkillQuestion,
} from "./skill-input";
import { SkillTurnAnswer } from "./SkillTurnAnswer";
import { submitReaderTurn, useReaderDrafts } from "./reader-session";

interface GoalProps {
    controller: Controller;
    play: PlayView;
    disabled: boolean;
    onAccepted?: () => void;
}

const personalTargets = [
    {
        label: "People",
        options: [
            ["mira", "Mira"],
            ["sable", "Sable"],
            ["oren", "Oren"],
        ],
    },
    {
        label: "Places",
        options: [
            ["quay", "Lantern Quay"],
            ["pier", "The ferry pier"],
            ["tower", "The lantern tower"],
            ["dry-well", "The dry well"],
        ],
    },
] as const;

function answerWords(words: string): string {
    return words
        .trim()
        .toLowerCase()
        .replace(/[.!?]+$/, "")
        .replaceAll("-", " ");
}

export function GoalEntry({
    controller,
    play,
    disabled,
    original,
    another = false,
    onCancel,
    onAccepted,
}: GoalProps & {
    original?: string;
    another?: boolean;
    onCancel?: () => void;
}) {
    const { text: drafts, setText } = useReaderDrafts(controller, play);
    const draft = drafts.goal ?? original ?? "";
    const [clarification, setClarification] = useState<{
        revision: number;
        message: string;
        options?: readonly { label: string; target: string }[];
        answerLabel?: string;
        fieldwork?: true;
        skillQuestion?: SkillQuestion;
        skillAnswers?: SkillAnswers;
    } | null>(null);
    const [answer, setAnswer] = useState("");
    const [personalTarget, setPersonalTarget] = useState("");
    const revising = original !== undefined;
    const text = draft.trim();
    const tooLong = inputTooLong(draft);
    const preservesWhitespace =
        play.goal?.family === "survey" ||
        play.goal?.family === "commission" ||
        play.goal?.family === "fieldwork" ||
        play.goal?.family === "learn" ||
        play.goal?.family === "work" ||
        (play.goal?.family === "teach" && play.goal.target.includes(":"));
    const cannotSubmit =
        disabled ||
        !text ||
        tooLong ||
        (revising && (preservesWhitespace ? draft : text) === original);
    const question =
        clarification?.revision === play.revision ? clarification : null;
    const option = question?.options?.find(({ label, target }) =>
        [label, target].some(
            (value) => answerWords(value) === answerWords(answer),
        ),
    );
    const clarificationAnswer = question?.skillQuestion
        ? readSkillAnswer(question.skillQuestion, answer)
        : (option?.target ?? (question?.answerLabel ? answer.trim() : ""));
    const problem = tooLong
        ? "Shorten your goal before continuing."
        : question?.message;
    const mode = revising ? "revise" : "start";

    const accept = async (intent: Intent) => {
        if (
            await submitReaderTurn(controller, play, intent, {
                kind: "goal",
                text: draft,
            })
        ) {
            onCancel?.();
            onAccepted?.();
        }
    };

    const submit = (target?: string) => {
        if (cannotSubmit) return;
        const skillAnswers =
            question?.skillQuestion && target
                ? {
                      ...question.skillAnswers,
                      [question.skillQuestion.slot]: target,
                  }
                : question?.skillAnswers;
        const resolved = resolvePlayerGoal(
            draft,
            play,
            mode,
            target,
            skillAnswers,
        );
        if (resolved.kind === "clarification") {
            setClarification({
                revision: play.revision,
                ...resolved,
                skillAnswers,
            });
            setAnswer("");
            return;
        }
        void accept(resolved.intent);
    };

    const personalPicker = question && (
        <div className="lantern-input-review">
            <p role="status">Your goal stays as you wrote it.</p>
            <fieldset className="lantern-input-mode" disabled={disabled}>
                <legend>Where or with whom will you start?</legend>
                {personalTargets.map(({ label, options }) => (
                    <div
                        className="lantern-input-actions"
                        role="group"
                        aria-label={label}
                        key={label}
                    >
                        {options.map(([target, name]) => (
                            <label key={target}>
                                <input
                                    type="radio"
                                    name="lantern-personal-target"
                                    value={target}
                                    checked={personalTarget === target}
                                    onChange={() => setPersonalTarget(target)}
                                />
                                {name}
                            </label>
                        ))}
                    </div>
                ))}
            </fieldset>
            <div className="lantern-input-actions">
                <button
                    type="button"
                    disabled={cannotSubmit || !personalTarget}
                    onClick={() =>
                        void accept({
                            kind: "goal",
                            value: {
                                op: mode,
                                family: "personal",
                                target: personalTarget,
                                text,
                                rules: "lantern_v3",
                            },
                        })
                    }
                >
                    {revising ? "Save as personal goal" : "Set personal goal"}
                </button>
            </div>
        </div>
    );

    const form = (
        <form
            className="lantern-goal-entry"
            onSubmit={(event) => {
                event.preventDefault();
                submit();
            }}
        >
            <h2>
                <label htmlFor="lantern-goal">
                    {revising
                        ? "How do you want to revise your goal?"
                        : "What do you want to accomplish?"}
                </label>
            </h2>
            <textarea
                id="lantern-goal"
                aria-describedby={problem ? "lantern-goal-feedback" : undefined}
                rows={2}
                readOnly={disabled}
                value={draft}
                placeholder="Find a safe crossing or clear a spring called Saltfern Well"
                onChange={(event) => {
                    setText("goal", event.target.value);
                    setClarification(null);
                    setAnswer("");
                    setPersonalTarget("");
                }}
            />
            {problem && (
                <p id="lantern-goal-feedback" role="status">
                    {problem}
                </p>
            )}
            {question &&
                (Boolean(question.options?.length) || question.answerLabel) && (
                    <div className="lantern-input-actions">
                        <label htmlFor="lantern-goal-answer">
                            {question.answerLabel ?? "Your answer"}
                        </label>
                        <input
                            id="lantern-goal-answer"
                            list={
                                question.options?.length
                                    ? "lantern-goal-answers"
                                    : undefined
                            }
                            aria-describedby="lantern-goal-feedback"
                            value={answer}
                            disabled={disabled}
                            onChange={(event) => setAnswer(event.target.value)}
                            onKeyDown={(event) => {
                                if (
                                    event.key === "Enter" &&
                                    !event.nativeEvent.isComposing
                                ) {
                                    event.preventDefault();
                                    if (clarificationAnswer)
                                        submit(clarificationAnswer);
                                }
                            }}
                        />
                        <datalist id="lantern-goal-answers">
                            {question.options?.map(({ label, target }) => (
                                <option key={target} value={label} />
                            ))}
                        </datalist>
                        <button
                            type="button"
                            disabled={cannotSubmit || !clarificationAnswer}
                            onClick={() => submit(clarificationAnswer)}
                        >
                            Continue with answer
                        </button>
                    </div>
                )}
            <div className="lantern-input-actions">
                <button
                    type="submit"
                    className="primary"
                    disabled={cannotSubmit || Boolean(question)}
                >
                    {revising
                        ? "Save revised goal"
                        : another
                          ? "Set another goal"
                          : "Set goal"}
                </button>
                {onCancel && (
                    <button
                        type="button"
                        disabled={disabled}
                        onClick={onCancel}
                    >
                        Cancel revision
                    </button>
                )}
            </div>
            {!question?.fieldwork &&
                !question?.skillQuestion &&
                (question?.options?.length ? (
                    <details className="lantern-journal-archive">
                        <summary>Make this a personal goal</summary>
                        {personalPicker}
                    </details>
                ) : (
                    personalPicker
                ))}
        </form>
    );
    return revising ? (
        form
    ) : (
        <>
            {form}
            <GoalJournal play={play} />
        </>
    );
}

export function SceneChoices({
    choices,
    disabled,
    onChoice,
}: {
    choices: readonly AdventureChoice[];
    disabled: boolean;
    onChoice: (choice: AdventureChoice) => void;
}) {
    return (
        <ul className="lantern-choices">
            {choices.map((choice) => (
                <li key={choice.id}>
                    <button
                        type="button"
                        disabled={disabled}
                        onClick={() => onChoice(choice)}
                    >
                        <span>{choice.label}</span>
                        {choice.detail && <small>{choice.detail}</small>}
                    </button>
                </li>
            ))}
        </ul>
    );
}

export function GoalTools({
    controller,
    play,
    world,
    disabled,
    onAccepted,
}: GoalProps & { world: GoalWorld }) {
    const { text: drafts, setText } = useReaderDrafts(controller, play);
    const [revising, setRevising] = useState(false);
    const showRevision = revising || drafts.goal !== undefined;
    const readyToFinish =
        world.goal.family === "personal" &&
        world.goal.progress.at(-1)?.id === "personal-report";
    const updateGoal = async (op: "confirm" | "abandon") => {
        if (
            await submitReaderTurn(controller, play, {
                kind: "goal",
                value: { op },
            })
        )
            onAccepted?.();
    };

    return (
        <details className="reader-options" open={showRevision || undefined}>
            <summary>Goal</summary>
            {showRevision ? (
                <GoalEntry
                    key={world.goal.text}
                    controller={controller}
                    play={play}
                    disabled={disabled}
                    original={world.goal.text}
                    onCancel={() => {
                        setText("goal", undefined);
                        setRevising(false);
                    }}
                    onAccepted={onAccepted}
                />
            ) : (
                <div className="lantern-input-actions lantern-goal-controls">
                    {readyToFinish && (
                        <button
                            type="button"
                            className="primary"
                            disabled={disabled}
                            onClick={() => void updateGoal("confirm")}
                        >
                            Finish goal
                        </button>
                    )}
                    <button
                        type="button"
                        disabled={disabled}
                        onClick={() => setRevising(true)}
                    >
                        Revise goal
                    </button>
                    <button
                        type="button"
                        disabled={disabled}
                        onClick={() => void updateGoal("abandon")}
                    >
                        Abandon goal
                    </button>
                </div>
            )}
            <GoalJournal play={play} />
        </details>
    );
}
