import {
    scriptedAdventureDialogue,
    type AdventureChoice,
} from "./lantern-adventure";
import { sameScope, type PlayView } from "./model";

const aliases: Partial<Record<string, RegExp>> = {
    "go-quay":
        /^(?:(?:(?:go|head|walk|travel) back to|(?:go|head|walk|travel|return) to|visit) )?(?:the )?(?:lantern )?quay$/,
    "go-well":
        /^(?:(?:(?:go|head|walk|travel|return) to|visit) )?(?:the )?(?:dry )?well$/,
    "go-tower":
        /^(?:(?:(?:go|head|walk|travel|return|climb) to|climb|visit) )?(?:the )?(?:lantern )?tower$/,
    "go-pier":
        /^(?:(?:(?:go|head|walk|travel|return) (?:down )?to|visit) )?(?:the )?(?:ferry )?pier$/,
    "ask-mira":
        /^(?:talk to mira|ask mira(?: about (?:the )?(?:beacon|tower light))?)$/,
    "ask-mira-again": /^ask mira (?:again|about (?:my|the) (?:private )?clue)$/,
    "ask-sable":
        /^(?:talk to sable|ask sable(?: what (?:she knows|she saw)| about (?:the )?(?:beacon|ferry|lens))?)$/,
    "ask-oren": /^(?:talk to oren|ask oren(?: about (?:the )?ferry)?)$/,
    "tell-mira":
        /^(?:tell mira about (?:the )?(?:dry )?well|tell mira (?:the |about my )?(?:clue|secret)|share (?:the |my )?(?:clue|secret) with mira)$/,
    "tell-sable":
        /^(?:tell sable about (?:the )?(?:dry )?well|tell sable (?:the |about my )?(?:clue|secret)|share (?:the |my )?(?:clue|secret) with sable)$/,
    "give-potion":
        /^(?:(?:give|hand|offer|pass) mira (?:my |the |a )?(?:last )?(?:healing )?potion|(?:give|hand|offer|pass) (?:my |the |a )?(?:last )?(?:healing )?potion to mira)$/,
    "drink-potion":
        /^(?:(?:drink|take|swallow|consume) (?:my |the )?(?:last )?(?:healing )?potion|heal (?:myself|my (?:cut |injured )?hand)|treat my (?:wound|(?:cut )?hand)|use (?:my |the )?(?:last )?(?:healing )?potion on myself)$/,
    "inspect-mark":
        /^(?:(?:inspect|examine|check|look at|read) (?:the )?(?:repair |keeper's )?(?:mark|cuts)|(?:inspect|examine|check|look at) (?:the )?(?:dry )?well)$/,
    "inspect-lens":
        /^(?:inspect|examine|check|look at) (?:the )?(?:lamp |tower )?lens$/,
    "learn-beacon":
        /^(?:learn|practice) (?:the |mira's )?beacon technique(?: from mira| with mira)?$/,
    "light-beacon": /^(?:(?:re)?light|repair|use) (?:the )?(?:tower )?beacon$/,
    "return-key":
        /^(?:(?:return|give|hand) (?:the |oren's |his )?(?:brass )?key(?: back)?(?: to oren)?|give oren (?:back )?(?:the |his )?(?:brass )?key)$/,
    "inspect-signals":
        /^(?:read|inspect|examine|check|look at) (?:the )?(?:shore lamp|ferry code|(?:shore lamp |signal )?code)$/,
    "learn-shore-signal":
        /^(?:learn|practice) (?:the )?(?:shore |ferry )?signal(?: with oren| from oren)?$/,
    "signal-ferry":
        /^(?:signal (?:the )?ferry|flash (?:the )?(?:shore )?lamp|use (?:the )?shore signal)$/,
    "open-dawn-watch": /^ask about (?:the )?(?:next|dawn|morning) watch$/,
    "rehearse-signal":
        /^(?:rehearse|practice) (?:the )?(?:shore |ferry )?signal$/,
    "pledge-dawn-watch":
        /^(?:(?:take|arrange|plan|schedule) (?:a |the )?(?:dawn |morning )?watch with mira|promise to (?:meet mira|take (?:the )?watch) at dawn)$/,
    "wait-for-dawn": /^wait (?:for|until|till) (?:dawn|first light|morning)$/,
    "report-to-mira":
        /^(?:tell mira (?:i'm here|i've arrived|i arrived)|check in with mira)$/,
};

function normalize(text: string): string {
    return text
        .normalize("NFKC")
        .toLowerCase()
        .replace(/[‘’]/g, "'")
        .trim()
        .replace(/\s+/g, " ")
        .replace(/[.!?]+$/, "")
        .replace(/^(?:please )?(?:i (?:want|would like) to |let me )?/, "")
        .replace(/,? please$/, "");
}

export function matchingAdventureChoices(
    text: string,
    choices: readonly AdventureChoice[],
): AdventureChoice[] {
    const phrase = normalize(text);
    if (!phrase) return [];
    return choices.filter((choice) => {
        const label = normalize(choice.label);
        if (
            phrase === label ||
            aliases[choice.id]?.test(phrase) ||
            (choice.id === "rehearse-signal" &&
                phrase === label.replace(/^rehearse /, "practice "))
        )
            return true;
        if (/^(?:go|move|travel|leave)$/.test(phrase)) {
            return (
                choice.intent.kind === "actions" &&
                choice.intent.value.some((command) => command.op === "move")
            );
        }
        return (
            /^(?:(?:use|take care of) )?(?:my |the )?(?:last |healing )?potion$/.test(
                phrase,
            ) &&
            (choice.id === "give-potion" || choice.id === "drink-potion")
        );
    });
}

export function privateDialogueFor(play: PlayView, listener: string) {
    const words: {
        sequence: number;
        listener: string;
        text: string;
        atHead: boolean;
        original: boolean;
        script: ReturnType<typeof scriptedAdventureDialogue>;
    }[] = [];
    const latest = play.receipts.at(-1);
    for (const receipt of play.receipts) {
        if (receipt.request.scope.story !== play.scope.story) continue;
        const { intent } = receipt.request;
        for (const event of receipt.events) {
            const effect = event.outcome;
            if (
                event.sequence <= play.revision &&
                sameScope(event.scope, receipt.request.scope) &&
                effect &&
                typeof effect === "object" &&
                !Array.isArray(effect) &&
                effect.effect === "said" &&
                effect.speaker === play.player.observer &&
                Array.isArray(effect.audience) &&
                effect.audience.length === 1 &&
                typeof effect.audience[0] === "string" &&
                typeof effect.text === "string"
            ) {
                const script = scriptedAdventureDialogue(effect.text);
                const original =
                    script === null &&
                    intent.kind === "dialogue" &&
                    intent.value.audience.length === 1 &&
                    intent.value.audience[0] === effect.audience[0] &&
                    intent.value.text === effect.text;
                words.push({
                    sequence: event.sequence,
                    listener: effect.audience[0],
                    text: effect.text,
                    atHead:
                        receipt === latest &&
                        receipt.events.at(-1)?.sequence === play.revision,
                    original,
                    script,
                });
            }
        }
    }

    words.reverse();
    const heard = words.filter((word) => word.listener === listener);
    const justHeard = heard.find((word) => word.original && word.atHead);
    const returningConfidence =
        justHeard !== undefined &&
        heard.some(
            (word) => word.original && word.sequence < justHeard.sequence,
        );
    const alreadyHeard = new Set(heard.map((word) => word.text));
    const shareable = words.filter((word) => {
        if (!word.original || alreadyHeard.has(word.text)) return false;
        alreadyHeard.add(word.text);
        return true;
    });

    return {
        heard,
        justHeard,
        returningConfidence,
        shareable,
        heardOpener: heard.some(
            (word) =>
                word.script === "opening" &&
                word.text.toLowerCase().startsWith(`${listener},`),
        ),
        heardConfidence: heard.some(
            (word) => word.original || word.script === "disclosure",
        ),
    };
}
