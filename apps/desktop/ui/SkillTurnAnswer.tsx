import { useState } from "react";
import { readSkillAnswer, type SkillQuestion } from "./skill-input";

export function SkillTurnAnswer({
    question,
    disabled,
    onAnswer,
}: {
    question: SkillQuestion;
    disabled: boolean;
    onAnswer: (answer: string) => void;
}) {
    const listId = `lantern-skill-turn-${question.slot}-options`;
    const [draft, setDraft] = useState("");
    const answer = readSkillAnswer(question, draft);
    return (
        <form
            className="lantern-input-actions"
            onSubmit={(event) => {
                event.preventDefault();
                if (answer && !disabled) onAnswer(answer);
            }}
        >
            <label>
                Your answer
                <input
                    list={listId}
                    value={draft}
                    disabled={disabled}
                    onChange={(event) => setDraft(event.target.value)}
                />
            </label>
            <datalist id={listId}>
                {question.options.map(({ label, target }) => (
                    <option key={target} value={label} />
                ))}
            </datalist>
            <button type="submit" disabled={disabled || !answer}>
                Continue with answer
            </button>
        </form>
    );
}
