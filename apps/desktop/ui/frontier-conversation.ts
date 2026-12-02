import { normalizeGoalWords } from "./goal-world-intent";
import { scriptedAdventureDialogue } from "./lantern-adventure";
import { sameScope, type PlayView, type Receipt } from "./model";

const listenerAt: Readonly<Partial<Record<string, string>>> = {
    quay: "mira",
    pier: "oren",
    tower: "sable",
    "bellwake-isle": "nell",
};

const address =
    /^(?:(?:i )?(?:ask|tell|say to|talk to|speak (?:to|with)) (?:mira|oren|sable|nell)\b|["“]?(?:mira|oren|sable|nell)(?:\s*[,!?:—]|\s+(?=(?:who|where|why|how|what|when|can|could|did|do|are|is)\b)))/i;
const questionStart =
    /^(?:(?:and|but|so) )?(?:who|whom|where|what|how|why|when|which|can|could|would|will|do|did|does|have|has|is|are|may)\b/;
const recallQuestion =
    /\b(?:what (?:did i (?:tell|say to|share with) you|i (?:told|said to|shared with) you)|(?:did i|do you remember if i) (?:tell|say to|share with) you (?:anything|something) (?:in private|privately)|remember (?:my secret|the secret))\b/;

function spokenWords(text: string): string {
    return normalizeGoalWords(
        text
            .trim()
            .replace(address, "")
            .replace(/^[\s,"“:]+/, ""),
    );
}

function isQuestion(text: string, words = spokenWords(text)): boolean {
    return text.includes("?") || questionStart.test(words);
}

function acceptedSpeech(
    play: PlayView,
    receipt: Receipt,
    event: Receipt["events"][number],
) {
    const { sequence, scope, outcome } = event;
    if (
        sequence > play.revision ||
        receipt.request.scope.story !== play.scope.story ||
        !sameScope(scope, receipt.request.scope) ||
        !outcome ||
        typeof outcome !== "object" ||
        Array.isArray(outcome) ||
        outcome.effect !== "said" ||
        outcome.speaker !== play.player.observer ||
        !Array.isArray(outcome.audience) ||
        typeof outcome.text !== "string"
    )
        return undefined;
    return { sequence, audience: outcome.audience, text: outcome.text };
}

function priorPrivateStatement(
    play: PlayView,
    listener: string,
    before: number,
): string | undefined {
    for (let turn = play.receipts.length - 1; turn >= 0; turn--) {
        const receipt = play.receipts[turn];
        for (let index = receipt.events.length - 1; index >= 0; index--) {
            const speech = acceptedSpeech(play, receipt, receipt.events[index]);
            if (
                !speech ||
                speech.sequence >= before ||
                speech.audience.length !== 1 ||
                speech.audience[0] !== listener
            )
                continue;
            const { text } = speech;
            if (
                !spokenWords(text) ||
                isQuestion(text) ||
                scriptedAdventureDialogue(text)
            )
                continue;

            const matches = (line: { audience: string[]; text: string }) =>
                line.audience.length === 1 &&
                line.audience[0] === listener &&
                line.text === text;
            const { intent } = receipt.request;
            if (
                (intent.kind === "dialogue" && matches(intent.value)) ||
                (intent.kind === "actions" &&
                    intent.value.some(
                        (line) => line.op === "say" && matches(line),
                    )) ||
                (intent.kind === "free_text" &&
                    intent.value.text.trim() === text.trim())
            )
                return text;
        }
    }
}

export function frontierConversation(play: PlayView): string | undefined {
    const listener = listenerAt[play.player.self_state.location];
    const latest = play.receipts.at(-1);
    if (!listener || latest?.events.at(-1)?.sequence !== play.revision)
        return undefined;
    const speech = latest.events
        .slice()
        .reverse()
        .map((event) => acceptedSpeech(play, latest, event))
        .find((line) => line !== undefined);
    if (
        !speech ||
        speech.audience.length !== 1 ||
        speech.audience[0] !== listener
    )
        return undefined;

    const words = spokenWords(speech.text);
    const question = isQuestion(speech.text, words);
    const knew = (id: string) => {
        const sequence = play.goal_evidence?.[id];
        return sequence !== undefined && sequence < speech.sequence;
    };
    if (!knew("frontier-lead")) return undefined;

    const aboutIsland = /\b(?:bellwake|(?:the|this) island)\b/.test(words);
    const frontierGoal = ["survey", "commission"].includes(
        play.goal?.family ?? "",
    );
    if (
        question &&
        recallQuestion.test(words) &&
        (listener === "nell" ||
            frontierGoal ||
            aboutIsland ||
            (knew("frontier-sail") && play.goal?.status !== "active"))
    ) {
        const remembered = priorPrivateStatement(
            play,
            listener,
            speech.sequence,
        );
        const name = listener[0].toUpperCase() + listener.slice(1);
        return remembered
            ? `${name} keeps their voice low. "I remember you saying, ‘${remembered}’"`
            : `${name} keeps their voice low. "I don't remember you telling me anything in private."`;
    }

    const seekingPerson =
        /\b(?:who (?:is|was)|who's|do you know|tell me (?:who|about)|introduce me to)\b/.test(
            words,
        ) ||
        (question &&
            /\b(?:where|when|how)\b/.test(words) &&
            /\b(?:is|find|meet|reach|visit|speak to|talk to)\b/.test(words));
    const asksAboutNell =
        (/\bnell\b/.test(words) && seekingPerson) ||
        (listener === "nell" &&
            /^(?:who are you|where (?:can|do) i (?:find|meet) you)\b/.test(
                words,
            ));
    const asksIslandLead =
        aboutIsland &&
        question &&
        (/\bwho\b.*\b(?:ask|knows?|learn|meet|speak|talk|tell)\b/.test(words) ||
            /\b(?:where|how)\b.*\b(?:ask|find|reach|visit|speak|talk|get to|cross|sail)\b/.test(
                words,
            ) ||
            /\bwhere is (?:bellwake|the island)\b/.test(words));
    if (!asksAboutNell && !asksIslandLead) return undefined;

    switch (listener) {
        case "mira":
            return 'Mira points seaward. "Nell keeps the landing on Bellwake Isle. Ask Oren at the ferry pier about getting a boat out to her."';
        case "oren":
            if (
                asksAboutNell &&
                (knew("frontier-sail") || knew("frontier-return"))
            )
                return 'Oren nods toward Bellwake. "Nell keeps the outer landing. Look for her by the stone steps where the boat ties up."';
            if (asksAboutNell)
                return 'Oren glances up the quay. "Mira can tell you who keeps the landing. Come back to this pier when you’re ready for the crossing."';
            return 'Oren points beyond the tide posts. "Bellwake lies past the shoal. I can show you the sounding line here before you take the boat out."';
        case "sable":
            return asksAboutNell
                ? 'Sable shakes her head. "I haven’t met Nell. Ask Mira at the quay, or speak to Oren at the ferry pier about the crossing."'
                : 'Sable looks out from the tower. "Oren knows the water beyond the shoal. Ask him at the ferry pier."';
        case "nell":
            return asksAboutNell
                ? 'Nell rests a hand on the mooring ring. "That’s me. I keep the landing here on Bellwake. You’ll find me by these steps when a boat comes in."'
                : 'Nell nods toward the steps. "Ask me about the landing. We can check which steps will hold your weight before you carry anything ashore."';
    }
}
