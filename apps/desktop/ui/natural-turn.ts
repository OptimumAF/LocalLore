import type { AdventureChoice } from "./lantern-adventure";
import type { Json, PlayView } from "./model";

const people = { mira: "Mira", oren: "Oren", sable: "Sable" } as const;
const places = {
    quay: {
        label: "Lantern Quay",
        words: /^(?:(?:lantern )?quay|(?:see )?mira|bench)$/,
    },
    pier: {
        label: "the ferry pier",
        words: /^(?:(?:(?:ferry|shore) )?pier|docks?|(?:see )?oren|landing)$/,
    },
    tower: {
        label: "the lantern tower",
        words: /^(?:lantern tower|tower|beacon tower|(?:see )?sable|tower stairs?)$/,
    },
    "dry-well": { label: "the dry well", words: /^(?:(?:dry|old) well|well)$/ },
} as const;

type Place = keyof typeof places;
type Person = keyof typeof people;

export function turnPhrase(text: string): string {
    return text
        .normalize("NFKC")
        .toLowerCase()
        .replace(/[\u2018\u2019]/g, "'")
        .trim()
        .replace(/[.!?]+$/, "")
        .replace(/\s+/g, " ")
        .replace(
            /^(?:please )?(?:let me |let's |i(?:'d like to| would like to| want to| need to| try to| am going to|'m going to| will|'ll)? )?/,
            "",
        )
        .replace(/,? please$/, "");
}

export function spokenTurn(text: string, phrase: string): boolean {
    return (
        /^(?:ask|tell|say to|(?:speak|talk) (?:to|with))\b|^["\u201c]?(?:mira|sable|oren|nell)(?:\s*[,!:?\u2014]|\s+(?=(?:who|what|where|when|why|how|can|could|will)\b))/.test(
            phrase,
        ) ||
        /^(?:(?:and|but|so) )?(?:who|whom|what|where|when|why|how|which)\b/.test(
            phrase,
        ) ||
        (/^(?:(?:and|but|so) )?(?:is|are|do|does|did|can|could|would|will)\b/.test(
            phrase,
        ) &&
            /\?\s*[\u201d"]?$/.test(text))
    );
}

export function* turnClausePairs(text: string): Generator<[string, string]> {
    const clauses = text.trim().replace(/^(?:while|as)\s+/i, "");
    const quotes = [
        ...clauses.matchAll(
            /"[^"]*"|“[^”]*”|(?<!\w)'[\s\S]*?'(?!\w)|‘[\s\S]*?’(?!\w)/g,
        ),
    ];
    for (const part of clauses.matchAll(
        /(?:,?\s+(?:and(?: then)?|then|while|as|before)\s+|[,.;]\s+)/gi,
    )) {
        if (
            quotes.some(
                ({ index, 0: quote }) =>
                    part.index > index && part.index < index + quote.length,
            )
        )
            continue;
        yield [
            clauses.slice(0, part.index).replace(/,$/, "").trim(),
            clauses.slice(part.index + part[0].length).trim(),
        ];
    }
}

export const mixedInspectionIds: ReadonlySet<string> = new Set([
    "inspect-bellwake-landing",
    "inspect-inner-channel",
    "inspect-tower-braces",
    "personal-check-brace",
    "personal-check-watch-list",
    "personal-check-waterline",
    "personal-check-well-lining",
]);

export const mixedPhysicalActionIds: ReadonlySet<string> = new Set([
    ...mixedInspectionIds,
    "skill-assist:sable:steady",
    "written-drink-potion",
    "written-give-potion",
    "written-return-key",
    "written-inspect:beacon-mark",
    "written-inspect:tower-lens",
    "written-inspect:shore-signals",
]);

const cast = "(?:mira|sable|oren|nell)";
const addressWord = `(?:${cast}|(?:the )?(?:tower|lighthouse|quay|ferry|island) keeper|(?:my|the) apprentice|her|him|them|you)`;
const directedSpeech = new RegExp(
    `^(?:tell|ask|encourage|urge|prompt|invite|say to|whisper to)\\s+(?<target>${addressWord}(?: (?:or|and) ${addressWord})?)(?:\\s+(?<negated>not\\s+)?to\\s+|\\s+if (?:she|he|they) (?:can|could|would)\\s+|\\s*[,!:]\\s*|\\s+)(?<words>\\S.*)$`,
    "i",
);
const saidAloud =
    /^(?:say|whisper|call out)(?:\s*[,!:]\s*|\s+)(?!to\s)(?<words>\S.*)$/i;
const vocative = /^(?<target>mira|sable|oren|nell)\s*[,!:]\s*(?<words>\S.*)$/i;
const speechOpening =
    /^(?:tell|ask|encourage|urge|prompt|invite|say|whisper|call out)\b/i;

export function speechClause(raw: string) {
    const phrase = raw
        .trim()
        .replace(/^(?:i(?:['’]ll| want to| will)? |let me )/i, "");
    const speech =
        directedSpeech.exec(phrase)?.groups ??
        saidAloud.exec(phrase)?.groups ??
        vocative.exec(phrase)?.groups;
    if (!speech)
        return speechOpening.test(phrase) ? { conflict: true } : undefined;
    const { target, negated, words } = speech;
    const quotation =
        /^(?:"([\s\S]+)"|“([\s\S]+)”|'([\s\S]+)'|‘([\s\S]+)’)[.!?]*$/.exec(
            words,
        );
    const quote = quotation?.slice(1).find(Boolean);
    const namedInQuote = quote && vocative.exec(quote)?.groups;
    const listener = (
        target ??
        (namedInQuote && namedInQuote.target)
    )?.toLowerCase();
    if (
        (namedInQuote &&
            target &&
            namedInQuote.target.toLowerCase() !== listener) ||
        (target && /^(?:and|or)\b/i.test(words))
    )
        return { listener, conflict: true };
    if (negated || (!quote && /^["“'‘]/.test(words))) return { listener };
    const unquoted = words.replace(/^that\s+/i, "");
    const text = quote ?? unquoted[0].toUpperCase() + unquoted.slice(1);
    return { listener, text, quoted: quote !== undefined };
}

export function travelDestination(phrase: string): Place | undefined {
    const motion =
        /^(?:go|walk|head|move|travel|return|climb|cross|make my way)\s+(?:back\s+)?(?:(?:straight|down|up|over|out|along)\s+)?(?:the (?:steps|stairs|path)\s+)?(?:(?:to|towards?)\s+)?(.*)$/.exec(
            phrase,
        );
    const visit = /^(?:visit|approach)\s+(.+)$/.exec(phrase);
    const target = (motion?.[1] ?? visit?.[1])?.replace(/^the\s+/, "");
    if (!target) return undefined;
    return (Object.keys(places) as Place[]).find((place) =>
        places[place].words.test(target),
    );
}

export function movementChoices(
    choices: readonly AdventureChoice[],
    to?: Place,
): AdventureChoice[] {
    return choices.filter(
        ({ intent }) =>
            intent.kind === "actions" &&
            intent.value.length === 1 &&
            intent.value[0].op === "move" &&
            (!to || intent.value[0].to === to),
    );
}

export function movementRefusal(
    destination: Place,
    here: string,
    choices: readonly AdventureChoice[],
) {
    const place = places[destination].label;
    if (destination === here) return { message: `You're already at ${place}.` };
    const routes = movementChoices(choices);
    return {
        message: `There’s no direct path to ${place} from here. Where do you go first?`,
        choices: routes.length ? routes : undefined,
    };
}

const objects = [
    {
        words: /\b(?:far|lower|east) (?:landing|steps|bank)\b|\b(?:inner )?channel\b|\b(?:crosscurrent|current|tide posts)\b/,
        ids: ["inspect-inner-channel"],
        place: "pier",
        unknown: "Ask Oren which part of the channel matters for the crossing.",
    },
    {
        words: /\b(?:braces?|lashings|loose frame|tower supports?)\b/,
        ids: ["inspect-tower-braces", "personal-check-brace"],
        place: "tower",
        unknown: "Ask Sable which part of the tower is taking the weight.",
    },
    {
        words: /\b(?:lens(?: collar)?|beacon collar|notches)\b/,
        ids: ["inspect-lens"],
        place: "tower",
        unknown: "Sable can tell you what you need to check on the lens.",
    },
    {
        words: /\b(?:marks?|cuts|third stone)\b/,
        ids: ["inspect-mark"],
        place: "dry-well",
        unknown:
            "The well is here, and the keeper's cuts may help you decide which stone to lift.",
    },
    {
        words: /\b(?:shore lamp|shutter|lamp code|ferry code|rail box)\b/,
        ids: ["inspect-signals"],
        place: "pier",
        unknown: "Ask Oren to open the rail box so you can see the lamp.",
    },
    {
        words: /\b(?:waterline|water line|lower planks|pier boards)\b/,
        ids: ["personal-check-waterline"],
        place: "pier",
        unknown: "Oren can tell you what changed along the lower boards.",
    },
    {
        words: /\b(?:well lining|well wall)\b/,
        ids: ["personal-check-well-lining"],
        place: "dry-well",
        unknown: "The keeper's cuts are still visible in the lining.",
    },
    {
        words: /\b(?:watch list|roster|watch roster)\b/,
        ids: ["personal-check-watch-list"],
        place: "quay",
        unknown: "Ask Mira about the names on the watch list.",
    },
] as const;

// A path over a surface can be an inspection in its own right. Only bind
// the object of the motion, never an object in another clause or a question.
function tactileTarget(phrase: string): string | undefined {
    if (
        /[!?.,;:]|\b(?:if|not|unless|and|then|instead|or|before|after|without|while|would|could|might)\b|n't\b/.test(
            phrase,
        )
    )
        return;
    const instrument = String.raw`(?:(?:one|a|my|the) )?(?:index )?(?:finger(?:tip)?s?|thumb|hand)`;
    const motion = new RegExp(
        `^(?:run|draw|slide|move|pass|drag) ${instrument} (?:along|over|across|around|down) (.+)$`,
    );
    return (
        motion.exec(phrase)?.[1] ??
        /^(?:trace|feel|follow(?= .* with (?:a|my|one) (?:finger|hand|thumb))) (?!like\b|as\b|for\b)(.+)$/.exec(
            phrase,
        )?.[1]
    );
}

export function investigation(phrase: string) {
    const match =
        /^(?:inspect|examine|investigate|check(?: out)?|read|study|survey|search|look (?:at|for|inside|around|closer at|over)|(?:take|have) a (?:closer )?look(?: at| around)?|see (?:what|if))\s+(.+)$/.exec(
            phrase,
        );
    const target = match?.[1] ?? tactileTarget(phrase);
    if (!target) return undefined;
    const objectsNamed = objects.filter(({ words }) => words.test(target));
    return objectsNamed.length === 1 ? objectsNamed[0] : undefined;
}

const discoveredBy = new Map([
    ["inspect-mark", "beacon-mark"],
    ["inspect-lens", "tower-lens"],
    ["inspect-signals", "shore-signals"],
]);

export function investigationRefusal(
    target: (typeof objects)[number],
    play: PlayView,
): string {
    if (target.place !== play.player.self_state.location)
        return `You’ll need to reach ${places[target.place].label} to examine that.`;
    if (
        play.receipts.some(({ events }) =>
            events.some(({ outcome }) => {
                if (
                    !outcome ||
                    typeof outcome !== "object" ||
                    Array.isArray(outcome) ||
                    outcome.effect !== "discovered" ||
                    outcome.actor !== play.player.observer
                )
                    return false;
                return (
                    typeof outcome.fact === "string" &&
                    target.ids.some(
                        (id) => discoveredBy.get(id) === outcome.fact,
                    )
                );
            }),
        ) ||
        target.ids.some(
            (id) =>
                play.goal_evidence?.[id] ||
                play.goal?.progress.some((step) => step.id === id),
        )
    )
        return "You've already examined that. What would you like to check next?";
    return target.unknown;
}

function hasItem(
    play: PlayView,
    id: string,
    owner = play.player.observer,
): boolean {
    const item: Json = play.inventory[id];
    return Boolean(
        item &&
        typeof item === "object" &&
        !Array.isArray(item) &&
        item.owner === owner &&
        typeof item.quantity === "number" &&
        item.quantity > 0,
    );
}

export function actionRefusal(
    phrase: string,
    play: PlayView,
    present: readonly string[],
): string | undefined {
    if (/^(?:don't|do not|won't|will not|decide not to)\b/.test(phrase))
        return "You leave things as they are. What do you want to try?";
    if (/^(?:teleport|conjure|fly (?:over|across|to))\b/.test(phrase))
        return "You don't know an ability that can do that. You'll have to use what you can reach from here.";

    const interaction =
        /^(?:give|hand|return|bring|show|teach)(?:\s+back)?\s+(?:(mira|sable|oren)\b|.*\bto (mira|sable|oren)\b)/.exec(
            phrase,
        );
    const recipient = (interaction?.[1] ?? interaction?.[2]) as
        Person | undefined;
    if (recipient && !present.includes(people[recipient])) {
        return `${people[recipient]} is at ${places[recipient === "mira" ? "quay" : recipient === "oren" ? "pier" : "tower"].label}. You'll need to go there first.`;
    }

    if (
        /^(?:give|hand|use|drink|take|swallow|consume|offer|sip|heal|treat)\b/.test(
            phrase,
        ) &&
        /\b(?:potion|my (?:cut |injured )?hand)\b/.test(phrase) &&
        !hasItem(play, "potion")
    ) {
        if (hasItem(play, "potion", "mira"))
            return "You gave the last healing potion to Mira.";
        const drank = play.receipts.some((receipt) =>
            receipt.events.some(
                ({ outcome }) =>
                    outcome &&
                    typeof outcome === "object" &&
                    !Array.isArray(outcome) &&
                    outcome.effect === "consumed" &&
                    outcome.item === "potion" &&
                    outcome.actor === play.player.observer,
            ),
        );
        return drank
            ? "You've already used the last healing potion."
            : "You aren't carrying a healing potion.";
    }
    if (
        /^(?:return|give|hand|use|bring|take|fetch|find)\b/.test(phrase) &&
        /\b(?:brass key|oren's key)\b/.test(phrase) &&
        !hasItem(play, "brass-key")
    ) {
        return hasItem(play, "brass-key", "oren")
            ? "Oren already has his brass key."
            : "You don't have Oren's brass key.";
    }
    if (
        /^(?:lash|tie|use|fix|repair|secure|brace)\b/.test(phrase) &&
        /\b(?:ferry line|dry line|rope)\b/.test(phrase)
    ) {
        if (play.goal_evidence?.["secure-tower-with-ferry-line"]) {
            return "The dry ferry line is already holding the tower brace in place.";
        }
        if (!play.goal_evidence?.["borrow-ferry-line"]) {
            return "You don't have the dry ferry line. Oren can tell you whether any was brought back.";
        }
    }
    if (/^(?:give|hand|pass|return)\b/.test(phrase)) {
        if (
            /\b(?:tideglass|tide glass)\b/.test(phrase) &&
            !hasItem(play, "tideglass")
        )
            return "You aren’t carrying the tideglass, so there’s nothing to hand over.";
        if (
            /\b(?:ferry line|dry line)\b/.test(phrase) &&
            !hasItem(play, "ferry-line")
        )
            return "You aren’t carrying the dry ferry line, so there’s nothing to hand over.";
    }
    if (
        /^(?:find|take|recover|retrieve|lift|search)\b/.test(phrase) &&
        /\b(?:tideglass|tide glass|third stone)\b/.test(phrase)
    ) {
        if (play.goal_evidence?.["recover-tideglass"])
            return "You've already recovered the tideglass from under the third stone.";
        if (play.player.self_state.location !== "dry-well")
            return "You don't know where to look for the tideglass from here. A keeper might know where to start.";
        if (!Object.hasOwn(play.player.facts, "beacon-mark"))
            return "You don't know which stone to move yet. Look at the keeper's mark inside the well.";
    }
    return undefined;
}
