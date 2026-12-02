import { useMemo, useState } from "react";
import { fieldworkFinishedBy } from "./field-places";
import { frontierBeat, isFrontierBeat } from "./frontier-beats";
import { frontierDialogueScene } from "./frontier-world";
import { projectGoalConversation } from "./goal-conversation";
import {
    personalNotes,
    projectAdventureWorld,
    projectGoalWorld,
} from "./goal-world";
import { goalBeats, type GoalBeatId } from "./goal-world-scenes";
import { projectLanternAdventure } from "./lantern-adventure";
import { sameScope, type Json, type PlayView } from "./model";
import { projectSkillMemory } from "./skill-memory";
import { completedSkillGoal } from "./skill-world";

const changes: Record<string, string> = {
    started: "Goal started",
    revised: "Goal revised",
    completed: "Goal completed",
    abandoned: "Goal abandoned",
};
// These authored interactions finish the active goal in the engine while emitting only GoalInteracted.
const terminalBeats: Partial<
    Record<GoalBeatId, { family: string; target?: string }>
> = {
    "secure-pier-passage": { family: "passage" },
    "secure-tower-passage": { family: "passage" },
    "secure-tower": { family: "tower", target: "tower" },
    "secure-tower-with-ferry-line": { family: "tower", target: "tower" },
    "recover-tideglass": { family: "recover", target: "tideglass" },
    "teach-beacon": { family: "teach" },
    "teach-shore-signal": { family: "teach" },
    "ask-mira": { family: "inquiry", target: "mira" },
    "ask-sable": { family: "inquiry", target: "sable" },
    "ask-oren": { family: "inquiry", target: "oren" },
    "ask-nell": { family: "inquiry", target: "nell" },
};
const listeners: Record<string, string> = {
    mira: "Mira",
    sable: "Sable",
    oren: "Oren",
    nell: "Nell",
};
const pageSize = 8;

interface Entry {
    sequence: number;
    title: string;
    text: string;
    goal?: string;
}

interface JournalGoal {
    started_at: number;
    text: string;
    family: string;
    target: string;
}

function record(value: Json | undefined) {
    return value && typeof value === "object" && !Array.isArray(value)
        ? value
        : null;
}

function recordedGoal(
    value: Json | undefined,
): (JournalGoal & { status: Json; progress?: Json }) | null {
    const goal = record(value);
    if (
        !goal ||
        typeof goal.started_at !== "number" ||
        typeof goal.text !== "string" ||
        typeof goal.family !== "string" ||
        typeof goal.target !== "string"
    )
        return null;
    const { started_at, text, family, target, status, progress } = goal;
    return { started_at, text, family, target, status, progress };
}

function playerSpeech(outcome: Json, observer: string) {
    const line = record(outcome);
    if (
        line?.effect !== "said" ||
        line.speaker !== observer ||
        !Array.isArray(line.audience) ||
        line.audience.length !== 1 ||
        typeof line.audience[0] !== "string" ||
        !Object.hasOwn(listeners, line.audience[0]) ||
        typeof line.text !== "string"
    )
        return null;
    return { listener: listeners[line.audience[0]], text: line.text };
}

function collectEntries(play: PlayView): Entry[] {
    const base = projectLanternAdventure(play, play.receipts);
    const adventure = base && projectAdventureWorld(play, base);
    const world = base && projectGoalWorld(play, base);
    const notes = new Map(
        (adventure?.journal ?? []).map(({ sequence, text }) => [
            sequence,
            text,
        ]),
    );
    for (const { sequence, text } of world?.journal ?? [])
        notes.set(sequence, text);
    const latest = play.receipts.at(-1);
    const sceneResponse =
        projectSkillMemory(play) ??
        frontierDialogueScene(play) ??
        (world &&
            (world.goal.status === "active" ||
                (world.goal.status === "completed" &&
                    world.goal.updated_at === play.revision)) &&
            projectGoalConversation(play, adventure ?? undefined));
    const shown =
        world?.goal.status === "active" ||
        (world?.goal.status === "completed" &&
            world.goal.updated_at === play.revision)
            ? world
            : adventure;
    const shownResponse =
        sceneResponse && shown?.scene.startsWith(sceneResponse)
            ? sceneResponse
            : null;
    const speechAtHead =
        latest?.events.filter(({ outcome }) =>
            playerSpeech(outcome, play.player.observer),
        ) ?? [];
    const replySequence =
        speechAtHead.length === 1 ? speechAtHead[0].sequence : undefined;
    const entries: Entry[] = [];
    const completed = new Set<number>();
    let activeGoal: JournalGoal | undefined;
    const markCompleted = (goal: JournalGoal, sequence: number) => {
        if (!completed.has(goal.started_at)) {
            entries.push({
                sequence,
                title: changes.completed,
                text: goal.text,
            });
            completed.add(goal.started_at);
        }
        if (activeGoal?.started_at === goal.started_at) activeGoal = undefined;
    };

    for (const receipt of play.receipts) {
        if (receipt.request.scope.story !== play.scope.story) continue;
        for (const { sequence, scope, outcome: value } of receipt.events) {
            const outcome = record(value);
            if (
                sequence > play.revision ||
                !sameScope(scope, receipt.request.scope) ||
                !outcome
            )
                continue;
            const { effect } = outcome;
            if (
                effect === "goal_changed" &&
                typeof outcome.change === "string" &&
                Object.hasOwn(changes, outcome.change)
            ) {
                const goal = recordedGoal(outcome.goal);
                if (goal) {
                    if (outcome.change !== "completed") {
                        entries.push({
                            sequence,
                            title: changes[outcome.change],
                            text: goal.text,
                        });
                    }
                    activeGoal = goal.status === "active" ? goal : undefined;
                    if (goal.status === "completed")
                        markCompleted(goal, sequence);
                    if (
                        goal.family === "personal" &&
                        Array.isArray(goal.progress)
                    ) {
                        for (const value of goal.progress) {
                            const step = record(value);
                            if (
                                typeof step?.sequence !== "number" ||
                                step.sequence > sequence ||
                                notes.has(step.sequence) ||
                                typeof step.id !== "string" ||
                                !Object.hasOwn(personalNotes, step.id)
                            )
                                continue;
                            const note = personalNotes[step.id];
                            notes.set(step.sequence, note);
                            entries.push({
                                sequence: step.sequence,
                                title: "What happened",
                                text: note,
                                goal: goal.text,
                            });
                        }
                    }
                }
            }

            const id =
                effect === "goal_interacted" && typeof outcome.id === "string"
                    ? outcome.id
                    : undefined;
            const beatId =
                id && Object.hasOwn(goalBeats, id)
                    ? (id as GoalBeatId)
                    : undefined;
            const frontier =
                id && isFrontierBeat(id) ? frontierBeat(id) : undefined;
            const note =
                notes.get(sequence) ??
                frontier?.note ??
                (beatId && goalBeats[beatId].note);
            if (note)
                entries.push({
                    sequence,
                    title: "What happened",
                    text: note,
                    goal: activeGoal?.text,
                });

            const terminal =
                (id ? completedSkillGoal(id) : undefined) ??
                frontier?.completes ??
                (beatId && terminalBeats[beatId]);
            if (
                activeGoal &&
                ((terminal &&
                    terminal.family === activeGoal.family &&
                    (terminal.target === undefined ||
                        terminal.target === activeGoal.target)) ||
                    (activeGoal.family === "fieldwork" &&
                        id &&
                        fieldworkFinishedBy(
                            activeGoal.target,
                            id,
                            sequence,
                            play.goal_evidence,
                        )))
            ) {
                markCompleted(activeGoal, sequence);
            }

            const speech = playerSpeech(value, play.player.observer);
            if (!speech) continue;

            const { listener, text } = speech;
            entries.push({
                sequence,
                title: `You said to ${listener}`,
                text,
                goal: activeGoal?.text,
            });
            const response =
                sequence === replySequence
                    ? shownResponse
                    : receipt !== latest
                      ? projectSkillMemory(play, receipt)
                      : undefined;
            if (response)
                entries.push({
                    sequence,
                    title: `${listener}'s response`,
                    text: response,
                    goal: activeGoal?.text,
                });
            const intent = receipt.request.intent;
            if (
                intent.kind === "free_text" &&
                intent.value.kind === "dialogue" &&
                receipt.play &&
                receipt.narration
            ) {
                entries.push({
                    sequence,
                    title: `Recorded narration after speaking to ${listener}`,
                    text: receipt.narration,
                    goal: activeGoal?.text,
                });
            }
        }
    }

    return entries.sort((a, b) => b.sequence - a.sequence);
}

function searchText(text: string): string {
    return text
        .normalize("NFKC")
        .toLowerCase()
        .replace(/[\u2018\u2019]/g, "'")
        .trim();
}

export function GoalJournal({ play }: { play: PlayView }) {
    const [open, setOpen] = useState(false);
    const [query, setQuery] = useState("");
    const [shown, setShown] = useState(pageSize);
    const entries = useMemo(
        () => (open ? collectEntries(play) : []),
        [open, play],
    );
    const terms = searchText(query).split(/\s+/).filter(Boolean);
    const matches = terms.length
        ? entries.filter((entry) => {
              const text = searchText(
                  [entry.title, entry.text, entry.goal]
                      .filter(Boolean)
                      .join(" "),
              );
              return terms.every((term) => text.includes(term));
          })
        : entries;

    if (play.receipts.length === 0) return null;
    return (
        <details
            className="lantern-journal-archive"
            onToggle={(event) => setOpen(event.currentTarget.open)}
        >
            <summary>Search goal journal</summary>
            <div className="lantern-input-review">
                <label>
                    Search goals and conversations{" "}
                    <input
                        type="search"
                        value={query}
                        onChange={(event) => {
                            setQuery(event.target.value);
                            setShown(pageSize);
                        }}
                    />
                </label>
                {open &&
                    (matches.length > 0 ? (
                        <>
                            <p role="status">
                                {matches.length}{" "}
                                {matches.length === 1 ? "entry" : "entries"}
                            </p>
                            <ul>
                                {matches
                                    .slice(0, shown)
                                    .map(({ sequence, title, text }) => (
                                        <li key={`${sequence}-${title}`}>
                                            <strong>{title}</strong>
                                            <p>{text}</p>
                                        </li>
                                    ))}
                            </ul>
                            {matches.length > shown && (
                                <button
                                    type="button"
                                    onClick={() => setShown(shown + pageSize)}
                                >
                                    Show more entries
                                </button>
                            )}
                        </>
                    ) : (
                        <p role="status">
                            {terms.length
                                ? "No journal entries match."
                                : "No goals or conversations have been recorded yet."}
                        </p>
                    ))}
            </div>
        </details>
    );
}
