import { sameScope, type Json, type PlayView, type Receipt } from "./model";
import { responsePrefix, writePlayerPreference } from "./desktop-preferences";
import type { Command } from "./host.generated";
import { mixedPhysicalActionIds } from "./natural-turn";
import { timelineNumber } from "./timeline-model";

export const responseDirections = {
    balanced: "Retell the turn",
    action: "Lead with the action",
    dialogue: "Lead with the dialogue",
    consequences: "Lead with the consequences",
} as const;

export type ResponseDirection = keyof typeof responseDirections;
export type ResponseVariant = {
    direction: ResponseDirection;
    wording: 0 | 1;
};
export type ResponseHistory = {
    variants: ResponseVariant[];
    selected: number;
};

export const originalResponse: ResponseHistory = { variants: [], selected: -1 };

export function acceptedTurnRange(play: PlayView, receipt: Receipt) {
    const before = receipt.request.expected_revision;
    const after = receipt.events.at(-1)?.sequence;
    if (
        !timelineNumber(before) ||
        !timelineNumber(after) ||
        before >= after ||
        after > play.revision ||
        receipt.request.scope.story !== play.scope.story ||
        receipt.events.some(
            (event, index) =>
                event.sequence !== before + index + 1 ||
                event.turn !== receipt.request.turn ||
                !sameScope(event.scope, receipt.request.scope),
        )
    )
        return null;
    return { before, after };
}

export function responseKey(play: PlayView, receipt: Receipt, after: number) {
    return (
        responsePrefix +
        JSON.stringify([
            play.scope.story,
            play.scope.branch,
            play.player.observer,
            receipt.request.scope.branch,
            receipt.request.turn,
            receipt.request.expected_revision,
            after,
        ])
    );
}

export function readResponses(saved: string | null): ResponseHistory {
    try {
        if (!saved || saved.length > 1024) return originalResponse;
        const value = JSON.parse(saved) as ResponseHistory;
        if (
            !Array.isArray(value?.variants) ||
            value.variants.length >
                Object.keys(responseDirections).length * 2 ||
            !Number.isInteger(value.selected) ||
            value.selected < -1 ||
            value.selected >= value.variants.length ||
            value.variants.some(
                (variant) =>
                    !variant ||
                    typeof variant.direction !== "string" ||
                    !Object.hasOwn(responseDirections, variant.direction) ||
                    (variant.wording !== 0 && variant.wording !== 1),
            )
        )
            return originalResponse;
        return value;
    } catch {
        return originalResponse;
    }
}

export function writeResponses(key: string, history: ResponseHistory) {
    return writePlayerPreference(key, JSON.stringify(history));
}

export function nextResponse(
    history: ResponseHistory,
    direction: ResponseDirection,
): ResponseHistory {
    const sameDirection = history.variants.flatMap((variant, index) =>
        variant.direction === direction ? [index] : [],
    );
    if (sameDirection.length >= 2)
        return {
            ...history,
            selected:
                history.selected === sameDirection[0]
                    ? sameDirection[1]
                    : sameDirection[0],
        };
    return {
        variants: [
            ...history.variants,
            { direction, wording: sameDirection.length === 0 ? 0 : 1 },
        ],
        selected: history.variants.length,
    };
}

function record(value: Json | undefined) {
    return value && typeof value === "object" && !Array.isArray(value)
        ? value
        : null;
}

const displayNames: Record<string, string> = {
    mira: "Mira",
    sable: "Sable",
    oren: "Oren",
    nell: "Nell",
    quay: "Lantern Quay",
    pier: "the ferry pier",
    tower: "the lantern tower",
    "dry-well": "the dry well",
    potion: "healing potion",
    "brass-key": "brass key",
    "cut-hand": "the cut on your hand",
    "shore-signal": "the shore signal",
    beacon: "the beacon technique",
    "bellwake-isle": "Bellwake Landing",
};

function display(value: Json | undefined, fallback: string): string {
    if (typeof value !== "string" || !value) return fallback;
    return Object.hasOwn(displayNames, value)
        ? displayNames[value]
        : value.replaceAll("-", " ").replaceAll("_", " ");
}

function text(value: Json | undefined): string | undefined {
    return typeof value === "string" && value.trim() ? value : undefined;
}

function humanList(values: string[]): string {
    return new Intl.ListFormat("en", {
        style: "long",
        type: "conjunction",
    }).format(values);
}

type EffectLine = {
    focus: Exclude<ResponseDirection, "balanced">;
    prose: string;
    direct: string;
};

function acceptedLine(
    event: Receipt["events"][number],
    player: string,
): EffectLine | null {
    // These are already player-facing receipts. Honor witness metadata when it
    // is supplied by the native host so an alternate never expands that view.
    const witnesses = (event as typeof event & { witnesses?: unknown })
        .witnesses;
    if (Array.isArray(witnesses) && !witnesses.includes(player)) return null;
    const effect = record(event.outcome);
    if (!effect) return null;
    switch (effect.effect) {
        case "moved": {
            const place = display(effect.to, "the next location");
            return {
                focus: "action",
                prose: "Your route takes you to " + place + ".",
                direct: "You go to " + place + ".",
            };
        }
        case "given": {
            const item = display(effect.item, "item");
            const quantity =
                typeof effect.quantity === "number" ? effect.quantity : 1;
            const recipient = display(effect.to, "the recipient");
            return {
                focus: "consequences",
                prose:
                    quantity === 1
                        ? "You hand the " + item + " to " + recipient + "."
                        : recipient +
                          " takes " +
                          quantity +
                          " from your supply of " +
                          item +
                          ".",
                direct:
                    "You give " +
                    quantity +
                    " " +
                    item +
                    " to " +
                    recipient +
                    ".",
            };
        }
        case "consumed": {
            const item = display(effect.item, "item");
            const healed =
                effect.healed === "cut-hand"
                    ? " The cut on your hand heals."
                    : typeof effect.healed === "string"
                      ? " Your injury heals."
                      : "";
            return {
                focus: "consequences",
                prose: "You use up the " + item + "." + healed,
                direct: "You consume the " + item + "." + healed,
            };
        }
        case "ability_used": {
            const ability = display(effect.ability, "your ability");
            const cost = typeof effect.cost === "number" ? effect.cost : 0;
            return {
                focus: "action",
                prose: "Using " + ability + " takes " + cost + " energy.",
                direct:
                    "You use " + ability + " and spend " + cost + " energy.",
            };
        }
        case "learned": {
            const ability = display(effect.ability, "the skill");
            const rank =
                typeof effect.rank === "number"
                    ? " at rank " + effect.rank
                    : "";
            return {
                focus: "consequences",
                prose:
                    ability[0].toUpperCase() +
                    ability.slice(1) +
                    " is now among your skills" +
                    rank +
                    ".",
                direct: "You learn " + ability + rank + ".",
            };
        }
        case "said": {
            const words = text(effect.text);
            if (!words) return null;
            const audience = Array.isArray(effect.audience)
                ? effect.audience.map((listener) =>
                      display(listener, "a listener"),
                  )
                : [];
            const you = effect.speaker === player;
            const name = display(effect.speaker, "the speaker");
            const speaker = you ? "You" : name[0].toUpperCase() + name.slice(1);
            const listeners = audience.length
                ? " to " + humanList(audience)
                : "";
            const attribution = (you ? "say" : "says") + listeners;
            return {
                focus: "dialogue",
                prose:
                    speaker + " " + attribution + ", \u201c" + words + "\u201d",
                direct:
                    speaker +
                    (you ? " speak" : " speaks") +
                    listeners +
                    ". \u201c" +
                    words +
                    "\u201d",
            };
        }
        case "believed":
            return {
                focus: "consequences",
                prose: "You weigh the statement.",
                direct: "You form an impression of what was said.",
            };
        case "discovered": {
            const fact = display(effect.fact, "what you found");
            return {
                focus: "consequences",
                prose: "You find evidence concerning " + fact + ".",
                direct: "You discover evidence about " + fact + ".",
            };
        }
        case "promised": {
            const promise = record(effect.commitment);
            const to = display(promise?.to, "the other person");
            const terms = text(promise?.terms);
            return {
                focus: "dialogue",
                prose:
                    to +
                    " has your promise." +
                    (terms ? " \u201c" + terms + "\u201d" : ""),
                direct: "You make a promise to " + to + ".",
            };
        }
        case "promise_completed":
            return {
                focus: "consequences",
                prose: "The return fulfills your promise.",
                direct: "You keep your promise.",
            };
        case "time_advanced": {
            const elapsed =
                typeof effect.to === "number" && typeof effect.from === "number"
                    ? effect.to - effect.from
                    : 0;
            return {
                focus: "consequences",
                prose: elapsed === 1 ? "A moment passes." : "Time passes.",
                direct: "You let some time pass.",
            };
        }
        case "goal_changed": {
            const goal = text(record(effect.goal)?.text);
            const closing =
                effect.change === "completed" || effect.change === "abandoned";
            const action =
                effect.change === "completed"
                    ? "complete"
                    : effect.change === "abandoned"
                      ? "set aside"
                      : effect.change === "revised"
                        ? "revise"
                        : "set";
            return {
                focus: "consequences",
                prose:
                    goal && !closing
                        ? "Your aim is now \u201c" + goal + "\u201d."
                        : "You " + action + " your goal.",
                direct:
                    "You " +
                    action +
                    " your goal" +
                    (goal ? " \u201c" + goal + "\u201d." : "."),
            };
        }
        case "goal_interacted": {
            if (effect.id === "frontier-sail")
                return {
                    focus: "action",
                    prose: "You make the crossing to Bellwake Landing.",
                    direct: "You sail to Bellwake Landing.",
                };
            if (effect.id === "frontier-return")
                return {
                    focus: "action",
                    prose: "The return crossing brings you to the ferry pier.",
                    direct: "You return to the ferry pier.",
                };
            return {
                focus: "action",
                prose: "You take a step toward your goal.",
                direct: "You act on your goal.",
            };
        }
        default:
            return null;
    }
}

export function responseParagraphs(
    play: PlayView,
    receipt: Receipt,
    variant: ResponseVariant,
): string[] {
    const lines = receipt.events
        .map((event) => acceptedLine(event, play.player.observer))
        .filter((line) => line !== null);
    const wording = variant.wording === 0 ? "prose" : "direct";
    const paragraph = (group: EffectLine[]) =>
        [...new Set(group.map((line) => line[wording]))].join(" ");
    if (variant.direction === "balanced")
        return lines.length ? [paragraph(lines)] : [];
    const first = lines.filter((line) => line.focus === variant.direction);
    const rest = lines.filter((line) => line.focus !== variant.direction);
    return [paragraph(first), paragraph(rest)].filter(Boolean);
}

export function availableResponseDirections(
    play: PlayView,
    receipt: Receipt,
): ResponseDirection[] {
    const focuses = receipt.events.flatMap((event) => {
        const line = acceptedLine(event, play.player.observer);
        return line ? [line.focus] : [];
    });
    return focuses.length > 0 ? ["balanced", ...new Set(focuses)] : [];
}

export interface EditableInput {
    kind: "action" | "dialogue" | "goal";
    text: string;
    reconstructed?: boolean;
}

export function mixedTurnText(
    commands: readonly Command[],
): string | undefined {
    if (commands.length !== 2) return undefined;
    const [first, second] = commands;
    const [speech, action] =
        first.op === "say" ? [first, second] : [second, first];
    return speech.op === "say" &&
        speech.audience.length === 1 &&
        speech.text.trim() &&
        action.op === "goal_interaction" &&
        mixedPhysicalActionIds.has(action.id) &&
        action.text?.trim()
        ? action.text
        : undefined;
}

export function editableInput(receipt: Receipt, input?: string): EditableInput {
    const { intent } = receipt.request;
    switch (intent.kind) {
        case "goal":
            if ("text" in intent.value)
                return { kind: "goal", text: input ?? intent.value.text };
            break;
        case "free_text":
            return {
                kind: intent.value.kind,
                text: input ?? intent.value.text,
            };
        case "dialogue":
            return { kind: "dialogue", text: input ?? intent.value.text };
        case "actions": {
            const [command] = intent.value;
            if (intent.value.length !== 1) {
                const mixed = mixedTurnText(intent.value);
                if (mixed) return { kind: "action", text: input ?? mixed };
                if (input && intent.value.every((part) => part.op === "say"))
                    return { kind: "dialogue", text: input };
                break;
            }
            if (command.op === "say")
                return { kind: "dialogue", text: input ?? command.text };
            if (command.op === "goal_interaction") {
                const original = text(command.text ?? null);
                if (original) {
                    const spoken = receipt.events.some(({ outcome }) => {
                        const effect = record(outcome);
                        return (
                            effect?.effect === "said" &&
                            effect.text === original
                        );
                    });
                    return {
                        kind: spoken ? "dialogue" : "action",
                        text: input ?? original,
                    };
                }
            }
            if (input) return { kind: "action", text: input };
            let words = "";
            switch (command.op) {
                case "move":
                    words = "Go to " + display(command.to, "the next location");
                    break;
                case "give":
                    words =
                        "Give the " +
                        display(command.item, "item") +
                        " to " +
                        display(command.to, "the recipient");
                    break;
                case "consume":
                    words = "Use the " + display(command.item, "item");
                    break;
                case "use_ability":
                    words = "Use " + display(command.ability, "your ability");
                    break;
                case "learn":
                    words = "Learn " + display(command.ability, "the skill");
                    break;
                case "discover":
                    words = "Examine " + display(command.fact, "the evidence");
                    break;
                case "wait":
                    words = "Wait";
                    break;
            }
            if (words)
                return { kind: "action", text: words, reconstructed: true };
            break;
        }
    }
    return { kind: "action", text: input ?? "", reconstructed: !input };
}
