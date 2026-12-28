import {
    getPlayerPreferenceEdit,
    globalNoteKey,
    storyNotePrefix,
    writePlayerPreference,
} from "./desktop-preferences";
import { scopedReplyKind } from "./goal-conversation";
import type { PlayView } from "./model";
import { skillMoment, skillPeople } from "./skill-world";

export const characterIds = ["mira", "sable", "oren", "nell"] as const;
export type CharacterId = (typeof characterIds)[number];

export interface TurnSource {
    sequence: number;
    turn: number;
}

export interface MemoryEntry {
    id: string;
    text: string;
    source?: TurnSource;
}

export interface CharacterMemory {
    facts: MemoryEntry[];
    statements: MemoryEntry[];
    experiences: MemoryEntry[];
    skills: MemoryEntry[];
    relationships: MemoryEntry[];
}

const itemLabels: Record<string, string> = {
    potion: "Healing potion",
    "brass-key": "Oren's brass key",
    "survey-kit": "Survey kit",
    "bellwake-survey-notes": "Bellwake survey notes",
    "bellwake-survey-chart": "Bellwake survey chart",
    "bellwake-pilot-license": "Bellwake pilot warrant",
    "bellwake-oil-crate": "Crate of lamp oil",
    "bellwake-trade-token": "Bellwake supply token",
    "bellwake-healing-draught": "Bellwake healing draught",
    "bellwake-wick-bundle": "Lamp wick bundle",
    "ferry-line": "Dry ferry line",
};

const skillLabels: Record<string, string> = {
    steady: "Steady",
    beacon: "Beacon technique",
    "shore-signal": "Shore signal",
    soundings: "Soundings",
    cartography: "Cartography",
};

export function words(id: string): string {
    const text = id.replaceAll(/[-_]/g, " ");
    return text.charAt(0).toUpperCase() + text.slice(1);
}

export function characterName(id: string, play: PlayView): string {
    if (id === play.player.observer) return play.player.self_state.name;
    return skillPeople[id as CharacterId]?.name ?? words(id);
}

function record(value: unknown): Record<string, unknown> | undefined {
    if (value && typeof value === "object" && !Array.isArray(value))
        return value as Record<string, unknown>;
    return undefined;
}

function entries(value: unknown) {
    return Object.entries(record(value) ?? {});
}

function skillText(id: string, rank: number): string {
    return `${skillLabels[id] ?? words(id)} · Rank ${rank}`;
}

function experience(
    outcome: Record<string, unknown>,
    character: CharacterId,
    play: PlayView,
): string | undefined {
    const player = play.player.self_state.name;
    if (
        outcome.effect === "learned" &&
        outcome.actor === play.player.observer &&
        typeof outcome.ability === "string"
    ) {
        return `Watched ${player} learn ${skillLabels[outcome.ability] ?? words(outcome.ability)}.`;
    }
    if (
        outcome.effect === "given" &&
        outcome.to === character &&
        outcome.from === play.player.observer &&
        typeof outcome.item === "string"
    ) {
        return `Received ${itemLabels[outcome.item] ?? words(outcome.item)} from ${player}.`;
    }
    if (outcome.effect !== "goal_interacted" || typeof outcome.id !== "string")
        return undefined;
    const moment = skillMoment(outcome.id);
    if (moment?.npc !== character) return undefined;
    const skill = skillLabels[moment.ability];
    switch (moment.action) {
        case "demonstrate":
            return `Demonstrated ${skill} for ${player}.`;
        case "practice":
            return `Helped ${player} practice ${skill}.`;
        case "teach":
            return `Studied ${skill} with ${player}.`;
        case "attempt":
            return `Practiced ${skill} with ${player} and earned it.`;
        case "apply":
            return `Used ${skill} while ${player} watched.`;
        default:
            return undefined;
    }
}

export function projectReaderMemory(play: PlayView) {
    const observer = play.player.observer;
    const acceptedTurns = new Map<
        number,
        { story: string; branch: string; turn: number }
    >();
    play.receipts.forEach((receipt, index) => {
        for (const event of receipt.events) {
            acceptedTurns.set(event.sequence, {
                story: event.scope.story,
                branch: event.scope.branch,
                turn: index + 1,
            });
        }
    });
    // Player observations are already scoped by the engine. Check the real
    // source turn, then require a second explicit witness for NPC records.
    const observations = new Map<
        number,
        {
            witnesses: unknown[];
            outcome: Record<string, unknown>;
            source: TurnSource;
        }
    >();
    for (const entry of play.player.observations) {
        const event = record(entry);
        const scope = record(event?.scope);
        const outcome = record(event?.outcome);
        if (
            typeof event?.sequence !== "number" ||
            !Array.isArray(event.witnesses) ||
            !event.witnesses.includes(observer) ||
            !outcome
        )
            continue;
        const turn = acceptedTurns.get(event.sequence);
        if (
            !turn ||
            turn.story !== scope?.story ||
            turn.branch !== scope?.branch
        )
            continue;
        observations.set(event.sequence, {
            witnesses: event.witnesses,
            outcome,
            source: { sequence: event.sequence, turn: turn.turn },
        });
    }
    const sourceFor = (sequence: unknown, witness: string) => {
        const entry =
            typeof sequence === "number"
                ? observations.get(sequence)
                : undefined;
        return entry?.witnesses.includes(witness) ? entry.source : undefined;
    };
    // A listener's answer is dialogue, never independent confirmation
    // of its contents. Resolve both lists through the observed turn in
    // this playthrough, not through another branch's journal or NPC lens.
    const discoveries = new Map<string, MemoryEntry>();
    const replies: MemoryEntry[] = [];
    for (const { outcome, source, witnesses } of observations.values()) {
        if (
            outcome.effect === "discovered" &&
            outcome.actor === observer &&
            typeof outcome.fact === "string" &&
            Object.hasOwn(play.player.facts, outcome.fact)
        ) {
            const text = play.player.facts[outcome.fact];
            if (typeof text === "string" && text.trim())
                discoveries.set(outcome.fact, {
                    id: outcome.fact,
                    text,
                    source,
                });
        }
        const receipt = play.receipts[source.turn - 1];
        const kind = scopedReplyKind(receipt);
        const speaker = receipt.play?.narration?.speaker;
        if (
            !kind ||
            !speaker ||
            speaker === observer ||
            !witnesses.includes(speaker) ||
            !receipt.narration.trim()
        )
            continue;

        const addressed =
            kind === "dialogue"
                ? outcome.effect === "said" &&
                  outcome.speaker === observer &&
                  Array.isArray(outcome.audience) &&
                  outcome.audience.length === 1 &&
                  outcome.audience[0] === speaker
                : outcome.effect === "given" &&
                  outcome.from === observer &&
                  outcome.to === speaker;
        if (addressed)
            replies.push({
                id: `reply:${source.sequence}`,
                text: `${characterName(speaker, play)} · ${receipt.narration}`,
                source,
            });
    }

    const saved = record(
        (play as PlayView & { reader_memory?: unknown }).reader_memory,
    );
    const actorRecords = record(saved?.actors);
    const itemSources = record(saved?.inventory);
    const playerSkills = record(record(actorRecords?.[observer])?.skills);
    const self = record(play.player.self_state);

    const inventory = entries(play.inventory).flatMap(([id, value]) => {
        const item = record(value);
        if (
            item?.owner !== observer ||
            typeof item.quantity !== "number" ||
            item.quantity <= 0
        )
            return [];
        return [
            {
                id,
                text: `${itemLabels[id] ?? words(id)}${item.quantity > 1 ? ` × ${item.quantity}` : ""}`,
                source: sourceFor(itemSources?.[id], observer),
            },
        ];
    });
    const skills = entries(self?.abilities).flatMap(([id, rank]) =>
        typeof rank === "number" && rank > 0
            ? [
                  {
                      id,
                      text: skillText(id, rank),
                      source: sourceFor(
                          record(playerSkills?.[id])?.sequence,
                          observer,
                      ),
                  },
              ]
            : [],
    );
    const injuries = Array.isArray(self?.injuries)
        ? self.injuries
              .filter((id): id is string => typeof id === "string")
              .map(words)
        : [];
    const relationships = (
        Array.isArray(saved?.relationships) ? saved.relationships : []
    ).flatMap((value) => {
        const edge = record(value);
        if (
            typeof edge?.from !== "string" ||
            typeof edge.to !== "string" ||
            typeof edge.dimension !== "string" ||
            typeof edge.value !== "number" ||
            (edge.from !== observer && edge.to !== observer)
        )
            return [];
        const other = edge.from === observer ? edge.to : edge.from;
        const source = sourceFor(edge.sequence, other);
        if (!source) return [];
        return [
            {
                id: `${edge.from}:${edge.to}:${edge.dimension}`,
                text: `${characterName(edge.from, play)} toward ${characterName(edge.to, play)} · ${words(edge.dimension)} ${edge.value}`,
                source,
                other,
            },
        ];
    });

    const character = (id: CharacterId): CharacterMemory => {
        const state = record(actorRecords?.[id]);
        const facts: MemoryEntry[] = (
            Array.isArray(state?.facts) ? state.facts : []
        )
            .flatMap((value) => {
                const fact = record(value);
                const source = sourceFor(fact?.sequence, id);
                return source &&
                    typeof fact?.id === "string" &&
                    typeof fact.text === "string"
                    ? [{ id: fact.id, text: fact.text, source }]
                    : [];
            })
            .sort((a, b) => b.source.sequence - a.source.sequence);
        const skills = entries(state?.skills).flatMap(([ability, value]) => {
            const skill = record(value);
            const source = sourceFor(skill?.sequence, id);
            return source && typeof skill?.rank === "number" && skill.rank > 0
                ? [
                      {
                          id: ability,
                          text: skillText(ability, skill.rank),
                          source,
                      },
                  ]
                : [];
        });
        const statements: MemoryEntry[] = [];
        const experiences: MemoryEntry[] = [];
        for (const { outcome, witnesses, source } of observations.values()) {
            if (!witnesses.includes(id)) continue;
            if (
                outcome.effect === "said" &&
                typeof outcome.speaker === "string" &&
                typeof outcome.text === "string" &&
                Array.isArray(outcome.audience) &&
                outcome.audience.includes(id)
            ) {
                statements.push({
                    id: `said:${source.sequence}`,
                    text: `Heard ${characterName(outcome.speaker, play)} say “${outcome.text}”`,
                    source,
                });
            }
            const text = experience(outcome, id, play);
            if (text)
                experiences.push({
                    id: `saw:${source.sequence}`,
                    text,
                    source,
                });
        }
        return {
            facts,
            statements: statements.reverse(),
            experiences: experiences.reverse(),
            skills,
            relationships: relationships.filter((edge) => edge.other === id),
        };
    };

    // Link only to a receipt the player saw in this branch. A revision
    // that changes the approach can have a new start of its own.
    const goalSources: MemoryEntry[] = [];
    if (play.goal?.status === "active") {
        const { started_at, updated_at } = play.goal;
        for (const sequence of new Set([started_at, updated_at])) {
            const source = sourceFor(sequence, observer);
            if (!source) continue;
            goalSources.push({
                id: String(sequence),
                text: sequence === started_at ? "Started" : "Latest change",
                source,
            });
        }
    }
    return {
        character,
        injuries,
        inventory,
        relationships,
        skills,
        goalSources,
        discoveries: [...discoveries.values()].reverse(),
        replies: replies.reverse(),
    };
}

export const noteLimit = 12_000;

export function noteKey(story?: string): string {
    return story === undefined ? globalNoteKey : `${storyNotePrefix}${story}`;
}

export function readNote(key: string) {
    return getPlayerPreferenceEdit(key);
}

export function saveNote(key: string, text: string) {
    return writePlayerPreference(key, text || null);
}
