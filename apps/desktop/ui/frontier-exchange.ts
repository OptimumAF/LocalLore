import { ferryLineAtOren, lastItemGift } from "./goal-world-intent";
import type { AdventureChoice } from "./lantern-adventure";
import type { PlayView } from "./model";
import { turnPhrase } from "./natural-turn";

const token = "bellwake-trade-token";
const draught = "bellwake-healing-draught";
const stocked = "commission-stock-storehouse";
const lineTrade = "frontier-redeem-line";
const draughtTrade = "frontier-redeem-draught";
const requestWicks = "frontier-request-wicks";
const collectWicks = "frontier-collect-wicks";
const deliverWicks = "frontier-deliver-wicks";
const drinkDraught = "drink-bellwake-draught";

const actions = {
    [lineTrade]: {
        label: "Trade 1 supply token for dry ferry line",
        detail: "Take a spare coil from Nell's store. Sable can use dry line to lash the loose tower brace.",
        scene: "Nell takes your supply token and lifts a spare coil of dry ferry line off the storehouse shelf.",
    },
    [draughtTrade]: {
        label: "Trade 1 supply token for a healing draught",
        detail: "Carry a dose you can drink to heal an injury.",
        scene: "Nell takes your supply token and gives you a stoppered healing draught from the storehouse.",
    },
    [requestWicks]: {
        label: "Ask Nell for a resupply order",
        detail: "Find out what the storehouse needs from the ferry pier.",
        scene: 'Nell checks the shelf beside the full oil jars. "The lamps need new wicks. Ask Oren for one bundle and I can pay you a token when it gets here."',
    },
    [collectWicks]: {
        label: "Collect Nell's lamp wicks from Oren",
        detail: "Take one bundle across to Bellwake.",
        scene: 'Oren checks Nell\'s order and hands over a waxed bundle. "Keep the wicks under your coat on the crossing."',
    },
    [deliverWicks]: {
        label: "Deliver the lamp wicks to Nell",
        detail: "Hand over the wick bundle and earn 1 supply token.",
        scene: "Nell shelves the wicks beside the oil and puts one supply token in your hand.",
    },
    [drinkDraught]: {
        label: "Drink the Bellwake healing draught",
        detail: "Use one dose to heal an injury.",
        scene: "You uncork the Bellwake draught and swallow it. Your wound eases.",
    },
};
type ExchangeAction = keyof typeof actions;

function choice(id: ExchangeAction): AdventureChoice {
    const { label, detail } = actions[id];
    return {
        id,
        label,
        detail,
        intent: {
            kind: "actions",
            value: [
                id === drinkDraught
                    ? { op: "consume", item: draught }
                    : { op: "goal_interaction", id },
            ],
        },
    };
}

function exchangeScene(play: PlayView): string | undefined {
    const outcome = play.receipts.at(-1)?.events.at(-1)?.outcome;
    if (!outcome || typeof outcome !== "object" || Array.isArray(outcome))
        return undefined;
    if (
        outcome.effect === "consumed" &&
        outcome.actor === play.player.observer &&
        outcome.item === draught
    )
        return actions[drinkDraught].scene;
    if (
        outcome.effect === "goal_interacted" &&
        typeof outcome.id === "string" &&
        Object.hasOwn(actions, outcome.id)
    )
        return actions[outcome.id as ExchangeAction].scene;
    return undefined;
}

export function projectFrontierExchange(play: PlayView): {
    choices: AdventureChoice[];
    lead?: string;
    scene?: string;
} {
    const evidence = play.goal_evidence ?? {};
    const choices: AdventureChoice[] = [];
    if (!evidence[stocked]) return { choices };

    const at = play.player.self_state.location;
    const island = at === "bellwake-isle";
    const injuries = (play.player.self_state as { injuries?: string[] })
        .injuries;
    const hasDraught = Boolean(play.inventory[draught]);
    if (hasDraught && injuries?.length) choices.push(choice(drinkDraught));

    let lead: string | undefined;
    if (play.inventory[token]) {
        if (island) {
            if (
                !play.inventory["ferry-line"] &&
                !ferryLineAtOren(play) &&
                !evidence[lineTrade] &&
                !evidence["secure-tower"] &&
                !evidence["secure-tower-with-ferry-line"]
            )
                choices.push(choice(lineTrade));
            if (!hasDraught && !lastItemGift(play, draught))
                choices.push(choice(draughtTrade));
        }
        lead = island
            ? choices.some(({ id }) => id === lineTrade || id === draughtTrade)
                ? "Nell accepts your supply token at the storehouse."
                : "You can keep your supply token."
            : "Bring your supply token to Nell at the Bellwake storehouse to trade for supplies.";
    } else if (evidence[deliverWicks]) {
        if (island)
            lead =
                "Nell has oil and wicks on the dry rack. Her orders are filled.";
    } else if (play.inventory["bellwake-wick-bundle"]) {
        if (island) choices.push(choice(deliverWicks));
        lead = island
            ? "Give the wick bundle to Nell at the storehouse."
            : "Take the wick bundle across to Nell on Bellwake Isle.";
    } else if (evidence[requestWicks]) {
        if (at === "pier" && !evidence[collectWicks])
            choices.push(choice(collectWicks));
        lead = "Pick up Nell's lamp wicks from Oren at the ferry pier.";
    } else if (
        evidence[lineTrade] ||
        evidence[draughtTrade] ||
        lastItemGift(play, token)?.recipient === "nell"
    ) {
        if (island) choices.push(choice(requestWicks));
        lead = island
            ? "Ask Nell what the storehouse needs next. You can earn another token by bringing it in."
            : "Ask Nell on Bellwake Isle what the storehouse needs next.";
    }

    return { choices, lead, scene: exchangeScene(play) };
}

export function recognizeFrontierExchange(
    text: string,
    phrase: string,
    kind: "action" | "dialogue",
    choices: readonly AdventureChoice[],
    play: PlayView,
) {
    if (!play.goal_evidence?.[stocked]) return undefined;

    const ids = (Object.keys(actions) as ExchangeAction[]).filter(
        (id) => turnPhrase(actions[id].label) === phrase,
    );
    if (!ids.length) {
        const wick = /\b(?:lamp )?wicks?\b/.test(phrase);
        const tokenWords = /\b(?:supply )?tokens?\b/.test(phrase);
        const line = /\b(?:ferry line|dry line|lashing line|rope)\b/.test(
            phrase,
        );
        const medicine = /\b(?:draught|potion|medicine)\b/.test(phrase);
        if (
            kind === "action" &&
            ((tokenWords &&
                /^(?:trade|spend|exchange|redeem|use)\b/.test(phrase)) ||
                ((line || medicine) && /^buy\b/.test(phrase)))
        ) {
            if (line) ids.push(lineTrade);
            if (medicine) ids.push(draughtTrade);
            if (!ids.length) ids.push(lineTrade, draughtTrade);
        } else if (
            kind === "dialogue" &&
            tokenWords &&
            /\b(?:buy|trade|exchange|spend|get|redeem|good for)\b/.test(phrase)
        ) {
            ids.push(lineTrade, draughtTrade);
        } else if (
            /^(?:ask nell|request)\b/.test(phrase) &&
            (wick ||
                /\b(?:resupply|resupplying|restock(?:ing)?|supply order|storehouse needs)\b/.test(
                    phrase,
                ))
        ) {
            ids.push(requestWicks);
        } else if (wick && /^ask oren for\b/.test(phrase)) {
            ids.push(collectWicks);
        } else if (kind === "action" && wick) {
            if (/^(?:collect|pick up|fetch|get|take .* from)\b/.test(phrase))
                ids.push(collectWicks);
            else if (/^(?:deliver|give|hand|bring|unload|stock)\b/.test(phrase))
                ids.push(deliverWicks);
        } else if (
            kind === "action" &&
            /^(?:drink|take|consume|swallow|use)\b.*\bdraught\b/.test(phrase)
        ) {
            ids.push(drinkDraught);
        }
    }
    if (!ids.length) return undefined;

    const legal = choices
        .filter(({ id }) => ids.some((candidate) => candidate === id))
        .map((option): AdventureChoice => {
            if (option.intent.kind !== "actions") return option;
            return {
                ...option,
                intent: {
                    kind: "actions",
                    value: option.intent.value.map((command) =>
                        command.op === "goal_interaction"
                            ? { ...command, text }
                            : command,
                    ),
                },
            };
        });
    if (!legal.length) {
        const lead = projectFrontierExchange(play).lead;
        return {
            message: ids.includes(drinkDraught)
                ? "You need a Bellwake draught and an injury to treat."
                : (lead ?? "Check with Nell at the Bellwake storehouse."),
        };
    }
    if (ids.includes(lineTrade) || ids.includes(draughtTrade))
        return {
            message: "Choose what to spend your supply token on.",
            choices: legal,
        };
    return { intent: legal[0].intent };
}
