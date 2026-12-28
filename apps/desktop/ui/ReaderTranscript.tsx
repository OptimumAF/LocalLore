import type { ReactNode } from "react";
import type { Controller } from "./controller";
import type { ForkController } from "./fork-controller";
import { frontierBeat, isFrontierBeat } from "./frontier-beats";
import { scopedReplyKind } from "./goal-conversation";
import { goalBeats, type GoalBeatId } from "./goal-world-scenes";
import type { Command } from "./host.generated";
import { sameScope, type PlayView, type Receipt } from "./model";
import { characterIds, type CharacterId } from "./reader-memory";
import { mixedTurnText } from "./reader-timeline";
import { projectSkillMemory } from "./skill-memory";
import {
    skillAbilities,
    skillChoice,
    skillMoment,
    skillPeople,
    projectSkillScene,
} from "./skill-world";
import { TurnTools } from "./TurnTools";

const portraits: Record<string, string> = {
    Mira: "/media/mira.webp",
    Sable: "/media/sable.webp",
    Oren: "/media/oren.webp",
    Nell: "/media/nell.webp",
    Rowan: "/media/rowan.webp",
};

const locations: Record<string, string> = {
    quay: "Lantern Quay",
    "dry-well": "the dry well",
    tower: "the lantern tower",
    pier: "the ferry pier",
};

const objects: Record<string, string> = {
    potion: "healing potion",
    "brass-key": "Oren's brass key",
    "beacon-mark": "the repair mark",
    "tower-lens": "the tower lens",
    "shore-signals": "the shore lamp code",
    beacon: "the beacon technique",
    "shore-signal": "the shore signal",
};

const otherInteractionLabels: Record<string, string> = {
    "site-lead": "Ask Nell about places to explore",
    "site-return": "Return to the Bellwake landing",
    "frontier-redeem-line": "Trade a supply token for dry ferry line",
    "frontier-redeem-draught": "Trade a supply token for a healing draught",
    "frontier-request-wicks": "Ask Nell for a resupply order",
    "frontier-collect-wicks": "Collect Nell's lamp wicks from Oren",
    "frontier-deliver-wicks": "Deliver the lamp wicks to Nell",
};

const fieldActions: Record<string, string> = {
    found: "Explore",
    visit: "Revisit",
    inspect: "Survey",
    mark: "Mark",
    use: "Rest and drink at",
};

function interactionLabel(id: string): string {
    const skill = skillMoment(id);
    if (skill) {
        const { action, npc, ability } = skill;
        if (action === "assist")
            return `Hold the board while ${skillPeople[npc].name} tries again`;
        return action === "defer"
            ? `Try to continue the lesson in ${skillAbilities[ability]} with ${skillPeople[npc].name}`
            : skillChoice(action, npc, ability).label;
    }
    if (Object.hasOwn(goalBeats, id)) return goalBeats[id as GoalBeatId].label;
    if (isFrontierBeat(id)) return frontierBeat(id).label;
    if (Object.hasOwn(otherInteractionLabels, id))
        return otherInteractionLabels[id];
    const field =
        /^site-(found|visit|inspect|mark|use):(?:reef|spring|headland):(.+)$/.exec(
            id,
        );
    return field ? `${fieldActions[field[1]]} ${field[2]}` : "Take action";
}

function words(id: string): string {
    return id.replaceAll(/[:-]/g, " ");
}

function name(id: string): string {
    return id.charAt(0).toUpperCase() + words(id.slice(1));
}

const castNames = characterIds.map(name);
export type OpenCharacter = (
    id: CharacterId,
    opener: HTMLButtonElement,
) => void;

export function ReaderSpeaker({
    speaker,
    onOpenCharacter,
    onOpenProfile,
    children,
    portraitOnly = false,
}: {
    speaker: string;
    onOpenCharacter?: OpenCharacter;
    onOpenProfile?: (opener: HTMLButtonElement) => void;
    children: ReactNode;
    portraitOnly?: boolean;
}) {
    const id = characterIds.find((id) => name(id) === speaker);
    const open =
        onOpenProfile ??
        (id && onOpenCharacter
            ? (opener: HTMLButtonElement) => onOpenCharacter(id, opener)
            : undefined);
    if (!open) return children;
    return (
        <button
            type="button"
            className={
                "reader-speaker-link" +
                (portraitOnly ? " reader-speaker-portrait" : "")
            }
            aria-haspopup="dialog"
            aria-label={
                portraitOnly
                    ? "Open profile from " + speaker + "'s portrait"
                    : "Open " + speaker + "'s character profile"
            }
            tabIndex={portraitOnly ? -1 : undefined}
            onClick={(event) => open(event.currentTarget)}
        >
            {children}
        </button>
    );
}

function actionLine(command: Command): string {
    switch (command.op) {
        case "move_alone":
            return "Go alone to " + (locations[command.to] ?? name(command.to));
        case "move":
            return "Go to " + (locations[command.to] ?? name(command.to));
        case "give":
            return (
                "Give " +
                (objects[command.item] ?? words(command.item)) +
                " to " +
                name(command.to)
            );
        case "consume":
            return "Use " + (objects[command.item] ?? words(command.item));
        case "learn":
            return (
                "Learn " + (objects[command.ability] ?? words(command.ability))
            );
        case "use_ability":
            return command.ability === "beacon"
                ? "Light the beacon"
                : "Use " + (objects[command.ability] ?? words(command.ability));
        case "discover":
            return "Examine " + (objects[command.fact] ?? words(command.fact));
        case "goal_interaction":
            return interactionLabel(command.id);
        case "promise":
            return command.terms;
        case "complete_promise":
            return "Keep the promise to " + words(command.id);
        case "wait":
            return "Wait";
        case "believe":
            return "Consider the statement";
        case "say":
            return command.text;
    }
}

export function readerTurnId(receipt: Receipt): string {
    return "reader-turn-" + receipt.events.at(-1)?.sequence;
}

export function ReaderPortrait({
    speaker,
    narrator = false,
    portraitSrc,
}: {
    speaker: string;
    narrator?: boolean;
    portraitSrc?: string | null;
}) {
    const src =
        portraitSrc === undefined && Object.hasOwn(portraits, speaker)
            ? portraits[speaker]
            : portraitSrc;
    return (
        <span
            aria-hidden="true"
            className={
                "reader-portrait" +
                (narrator ? " reader-portrait-narrator" : "")
            }
        >
            {src ? (
                <img src={src} alt="" loading="lazy" />
            ) : narrator ? null : (
                speaker.slice(0, 1)
            )}
        </span>
    );
}

export function ReaderVoice({
    speaker,
    text,
    player = false,
    speech = false,
    audience,
    onOpenCharacter,
    onOpenProfile,
    portraitSrc,
    compact = false,
    additionalSpeech,
}: {
    speaker: string;
    text: string;
    player?: boolean;
    speech?: boolean;
    audience?: string[];
    onOpenCharacter?: OpenCharacter;
    onOpenProfile?: (opener: HTMLButtonElement) => void;
    portraitSrc?: string | null;
    compact?: boolean;
    additionalSpeech?: string;
}) {
    const narrator = !player && speaker === "Narrator" && !onOpenProfile;
    const portrait = (
        <ReaderPortrait
            speaker={speaker}
            narrator={narrator}
            portraitSrc={portraitSrc}
        />
    );
    return (
        <div
            className={
                "reader-voice" +
                (player ? " reader-voice-player" : "") +
                (narrator ? " reader-voice-narrator" : "") +
                (compact ? " reader-voice-compact" : "")
            }
        >
            {player ? (
                portrait
            ) : (
                <ReaderSpeaker
                    speaker={speaker}
                    onOpenCharacter={onOpenCharacter}
                    onOpenProfile={onOpenProfile}
                    portraitOnly
                >
                    {portrait}
                </ReaderSpeaker>
            )}
            <div className="reader-voice-body">
                <p className="reader-voice-name">
                    {player ? (
                        <strong>{speaker}</strong>
                    ) : (
                        <ReaderSpeaker
                            speaker={speaker}
                            onOpenCharacter={onOpenCharacter}
                            onOpenProfile={onOpenProfile}
                        >
                            <strong>{speaker}</strong>
                        </ReaderSpeaker>
                    )}
                    {!!audience?.length && (
                        <small>
                            To{" "}
                            {audience.map((listener, index) => (
                                <span key={listener}>
                                    {index > 0 && ", "}
                                    <ReaderSpeaker
                                        speaker={listener}
                                        onOpenCharacter={onOpenCharacter}
                                    >
                                        {listener}
                                    </ReaderSpeaker>
                                </span>
                            ))}
                        </small>
                    )}
                </p>
                {speech ? (
                    <>
                        <p className="reader-voice-copy">
                            <q>{text}</q>
                        </p>
                        {additionalSpeech && (
                            <p className="reader-voice-copy">
                                <q>{additionalSpeech}</q>
                            </p>
                        )}
                    </>
                ) : (
                    text
                        .split(/\r?\n\s*\r?\n/)
                        .filter(Boolean)
                        .map((paragraph, index) => (
                            <p className="reader-voice-copy" key={index}>
                                {paragraph}
                            </p>
                        ))
                )}
            </div>
        </div>
    );
}

export function ReaderScene({
    text,
    people = castNames,
    speakerHint,
    onOpenCharacter,
    onOpenProfile,
    portraitSrc,
}: {
    text: string;
    people?: readonly string[];
    speakerHint?: string;
    onOpenCharacter?: OpenCharacter;
    onOpenProfile?: (opener: HTMLButtonElement) => void;
    portraitSrc?: string | null;
}) {
    return text
        .split("\n\n")
        .filter(Boolean)
        .map((paragraph, index) => {
            const quotes = [...paragraph.matchAll(/["“]([^"”\n]+)["”]/g)];
            const firstQuote = quotes[0];
            const speaker =
                firstQuote &&
                (speakerHint ??
                    people.find(
                        (person) =>
                            paragraph.startsWith(person + " ") ||
                            paragraph
                                .slice(firstQuote.index + firstQuote[0].length)
                                .trimStart()
                                .startsWith(person + " says"),
                    ));
            if (!speaker) {
                return (
                    <ReaderVoice
                        key={index}
                        speaker="Narrator"
                        text={paragraph}
                        onOpenCharacter={onOpenCharacter}
                    />
                );
            }
            const entries = [];
            let cursor = 0;
            for (const match of quotes) {
                const lead = paragraph.slice(cursor, match.index).trim();
                if (lead && lead !== speaker + " says,")
                    entries.push(
                        <ReaderVoice
                            key={cursor}
                            speaker="Narrator"
                            text={lead}
                            onOpenCharacter={onOpenCharacter}
                        />,
                    );
                entries.push(
                    <ReaderVoice
                        key={match.index + "-speech"}
                        speaker={speaker}
                        text={match[1]}
                        onOpenCharacter={onOpenCharacter}
                        onOpenProfile={onOpenProfile}
                        portraitSrc={portraitSrc}
                        speech
                    />,
                );
                cursor = match.index + match[0].length;
            }
            const rest = paragraph.slice(cursor).trim();
            if (rest)
                entries.push(
                    <ReaderVoice
                        key="tail"
                        speaker="Narrator"
                        text={rest}
                        onOpenCharacter={onOpenCharacter}
                    />,
                );
            return (
                <div className="reader-scene-exchange" key={index}>
                    {entries}
                </div>
            );
        });
}

type PlayerLine = { text: string; speech?: true; audience?: string[] };

function playerLines(receipt: Receipt, observer: string): PlayerLine[] {
    const intent = receipt.request.intent;
    if (intent.kind === "free_text")
        return [
            {
                text: intent.value.text,
                ...(intent.value.kind === "dialogue" && { speech: true }),
            },
        ];
    if (intent.kind === "dialogue" || intent.kind === "group_dialogue") {
        return [
            {
                text: intent.value.text,
                speech: true,
                audience: intent.value.audience.map(name),
            },
        ];
    }
    if (intent.kind === "goal") {
        const goal = intent.value;
        switch (goal.op) {
            case "start":
                return [{ text: "Set goal · " + goal.text }];
            case "revise":
                return [{ text: "Revise goal · " + goal.text }];
            case "abandon":
                return [{ text: "Set goal aside" }];
            case "confirm":
                return [{ text: "Finish goal" }];
        }
    }
    if (intent.kind === "actions") {
        const mixed = mixedTurnText(intent.value);
        if (mixed) return [{ text: mixed }];
        return intent.value.flatMap((command, index): PlayerLine[] => {
            if (command.op === "say")
                return [
                    {
                        text: command.text,
                        speech: true,
                        audience: command.audience.map(name),
                    },
                ];
            if (command.op === "goal_interaction" && command.text) {
                for (const { outcome } of receipt.events) {
                    if (
                        !outcome ||
                        typeof outcome !== "object" ||
                        Array.isArray(outcome) ||
                        outcome.effect !== "said" ||
                        outcome.speaker !== observer ||
                        outcome.text !== command.text ||
                        !Array.isArray(outcome.audience)
                    )
                        continue;
                    return [
                        {
                            text: command.text,
                            speech: true,
                            audience: outcome.audience
                                .filter(
                                    (value): value is string =>
                                        typeof value === "string",
                                )
                                .map(name),
                        },
                    ];
                }
                return [{ text: command.text }];
            }
            const preceding = intent.value[index - 1];
            if (
                command.op === "goal_interaction" &&
                command.id === "ask-nell" &&
                preceding?.op === "say" &&
                preceding.audience.length === 1 &&
                preceding.audience[0] === "nell"
            )
                return [];
            return [{ text: actionLine(command) }];
        });
    }
    return [{ text: intent.value }];
}

function source(receipt: Receipt): string | undefined {
    if (receipt.play?.policy === "private-action-question-v1")
        return "Local model dialogue · Asked about your intention";
    if (receipt.play?.policy === "returning-lead-question-v1")
        return "Local model dialogue · Earlier exchange";
    if (scopedReplyKind(receipt))
        return receipt.play?.fallback
            ? "Engine fallback · Authored reply"
            : "Local model selected the reply · Authored dialogue";
    if (receipt.play?.interpretation === "model_selected")
        return "Local model selected the action · Authored narration";
    if (receipt.play?.interpretation === "grounded_fallback")
        return "Engine selected the action · Authored narration";
    if (receipt.play?.fallback) return "Engine fallback narration";
    if (receipt.play) return "Validated local model narration";
}

type TurnScene = { text: string; speaker?: string };

function recordedScenes(
    play: PlayView,
    receipt: Receipt,
    base: ReadonlyMap<number, string>,
): TurnScene[] {
    const skill = projectSkillScene(play, receipt);
    if (skill) return [skill];
    const memory = projectSkillMemory(play, receipt);
    if (memory) return [{ text: memory }];
    return receipt.events.flatMap(({ sequence, scope, outcome }) => {
        if (
            sequence > play.revision ||
            scope.story !== play.scope.story ||
            !sameScope(scope, receipt.request.scope)
        )
            return [];
        const original = base.get(sequence);
        if (original) return [{ text: original }];
        if (
            !outcome ||
            typeof outcome !== "object" ||
            Array.isArray(outcome) ||
            outcome.effect !== "goal_interacted" ||
            typeof outcome.id !== "string"
        )
            return [];
        const { id } = outcome;
        if (isFrontierBeat(id)) return [{ text: frontierBeat(id).scene }];
        return Object.hasOwn(goalBeats, id)
            ? [{ text: goalBeats[id as GoalBeatId].scene }]
            : [];
    });
}

const heardWords = "Your words are heard by the chosen listeners.";

export function ReaderTranscript({
    controller,
    fork,
    play,
    disabled,
    authoredNarration,
    currentScene,
    privateReply,
    sourceId,
    onOpenCharacter,
}: {
    controller: Controller;
    fork?: ForkController;
    play: PlayView;
    disabled: boolean;
    authoredNarration: ReadonlyMap<number, string>;
    currentScene: string;
    privateReply: { speaker: string; text: string } | null;
    sourceId?: string;
    onOpenCharacter: OpenCharacter;
}) {
    const receipts = play.receipts;
    if (!receipts.length) return null;
    const observer = play.player.observer;
    return (
        <ol className="reader-transcript" aria-label="Accepted turns">
            {receipts.map((receipt, index) => {
                const provenance = source(receipt);
                const replyKind = scopedReplyKind(receipt);
                const scopedSpeaker = replyKind
                    ? receipt.play?.narration?.speaker
                    : undefined;
                const replyAfterAction = replyKind === "after-action";
                const latest = index === receipts.length - 1;
                const authored = recordedScenes(
                    play,
                    receipt,
                    authoredNarration,
                );
                const recoveredScene = authored[0];
                let scenes = authored;
                if (
                    latest &&
                    currentScene &&
                    (!scopedSpeaker || replyAfterAction)
                ) {
                    if (
                        recoveredScene?.speaker &&
                        currentScene.startsWith(recoveredScene.text)
                    ) {
                        const rest = currentScene
                            .slice(recoveredScene.text.length)
                            .trim();
                        scenes = rest
                            ? [recoveredScene, { text: rest }]
                            : [recoveredScene];
                    } else {
                        scenes = [{ text: currentScene }];
                    }
                }
                const speech = receipt.events.flatMap(
                    ({ outcome, sequence, scope }) => {
                        if (
                            !sameScope(scope, receipt.request.scope) ||
                            !outcome ||
                            typeof outcome !== "object" ||
                            Array.isArray(outcome) ||
                            outcome.effect !== "said" ||
                            typeof outcome.speaker !== "string" ||
                            outcome.speaker === observer ||
                            typeof outcome.text !== "string" ||
                            !Array.isArray(outcome.audience) ||
                            !outcome.audience.includes(observer)
                        )
                            return [];
                        return [
                            {
                                speaker: name(outcome.speaker),
                                text: outcome.text,
                                sequence,
                            },
                        ];
                    },
                );
                const turnId = readerTurnId(receipt);
                const isLiveNarration = Boolean(
                    receipt.play &&
                    !receipt.play.fallback &&
                    !receipt.play.interpretation,
                );
                const savedNarration = receipt.narration.trim();
                const duplicate = scenes.some(
                    ({ text }) => text.trim() === savedNarration,
                );
                const hasReply =
                    speech.length > 0 || (latest && privateReply !== null);
                const primaryNarration =
                    scopedSpeaker ||
                    duplicate ||
                    (!isLiveNarration && authored.length > 0)
                        ? ""
                        : hasReply && savedNarration.startsWith(heardWords)
                          ? savedNarration.slice(heardWords.length).trimStart()
                          : savedNarration;
                const record =
                    (savedNarration !== primaryNarration && !duplicate) ||
                    provenance
                        ? {
                              text:
                                  savedNarration !== primaryNarration &&
                                  !duplicate &&
                                  !scopedSpeaker
                                      ? savedNarration
                                      : undefined,
                              source: provenance,
                          }
                        : undefined;
                const scopedReply = scopedSpeaker && (
                    <ReaderVoice
                        speaker={name(scopedSpeaker)}
                        text={savedNarration}
                        speech
                        onOpenCharacter={onOpenCharacter}
                    />
                );
                return (
                    <li
                        key={turnId}
                        id={turnId}
                        tabIndex={-1}
                        aria-label={"Turn " + (index + 1)}
                        aria-current={latest ? "step" : undefined}
                        data-source-focused={sourceId === turnId || undefined}
                    >
                        {playerLines(receipt, observer).map(
                            (line, lineIndex) => (
                                <ReaderVoice
                                    key={lineIndex}
                                    speaker={play.player.self_state.name}
                                    player
                                    onOpenCharacter={onOpenCharacter}
                                    {...line}
                                />
                            ),
                        )}
                        <TurnTools
                            controller={controller}
                            fork={fork}
                            play={play}
                            receipt={receipt}
                            record={record}
                            disabled={disabled}
                        >
                            {speech.map(({ sequence, ...line }) => (
                                <ReaderVoice
                                    key={sequence}
                                    {...line}
                                    speech
                                    onOpenCharacter={onOpenCharacter}
                                />
                            ))}
                            {!replyAfterAction && scopedReply}
                            {primaryNarration && (
                                <ReaderScene
                                    text={primaryNarration}
                                    onOpenCharacter={onOpenCharacter}
                                />
                            )}
                            {scenes.map(({ text, speaker }, index) => (
                                <ReaderScene
                                    key={index}
                                    text={text}
                                    speakerHint={speaker}
                                    onOpenCharacter={onOpenCharacter}
                                />
                            ))}
                            {replyAfterAction && scopedReply}
                            {latest && privateReply && !scopedSpeaker && (
                                <ReaderVoice
                                    {...privateReply}
                                    speech
                                    onOpenCharacter={onOpenCharacter}
                                />
                            )}
                        </TurnTools>
                    </li>
                );
            })}
        </ol>
    );
}
