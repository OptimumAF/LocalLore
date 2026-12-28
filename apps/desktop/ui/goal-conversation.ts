import type { Intent } from "./host.generated";
import {
    ferryLineAtOren,
    lastItemGift,
    normalizeGoalWords,
    personLabel,
    type QuayPerson,
} from "./goal-world-intent";
import {
    scriptedAdventureDialogue,
    type LanternAdventure,
} from "./lantern-adventure";
import type { PlayView, Receipt } from "./model";

type Topic =
    | "passengers"
    | "channel"
    | "key"
    | "line"
    | "signal"
    | "beacon"
    | "braces"
    | "well"
    | "watch"
    | "promise"
    | "confidence"
    | "offer";
type Question = "who" | "where" | "why" | "how" | "other";
type Speech = {
    listener: QuayPerson;
    text: string;
    sequence: number;
    original: boolean;
};
type ConversationTurn =
    { intent: Intent; modelEligible?: boolean } | { message: string };

const name =
    /^(?:(?:i )?(?:ask|tell|say to|talk to|speak (?:to|with)) (mira|sable|oren)\b|["\u201c]?(mira|sable|oren)(?:\s*[,!?:\u2014]|\s+(?=(?:who|where|why|how|what|can|could)\b)))/i;
const openingQuestion =
    /^(?:(?:and|but|so) )?(?:(?:who|whom|where|why|how|what|which|when)\b|(?:can|could|would|is|are|did|do|does|have|will) (?:i|we|you|he|she|they|it|there|the|anyone|someone)\b)/;

function words(text: string): string {
    return normalizeGoalWords(
        text
            .trim()
            .replace(name, "")
            .replace(/^[\s,:]+/, ""),
    );
}

// A condition or future activity can frame a question without performing it.
function asksContextualQuestion(text: string): boolean {
    const utterance = text
        .trim()
        .replace(name, "")
        .replace(/^[\s,:“"]+/, "");
    const parts = /^(if|before)\b[^,.;!?]+,\s*([^.!?;]+)\?\s*["\u201d]?$/i.exec(
        utterance,
    );
    if (!parts) return false;
    // "Before ..., can you teach me?" may still be a real request.
    const [, setup, question] = parts;
    return (
        /^(?:who|whom|where|why|how|what|which|when)\b/i.test(question) ||
        (/^if$/i.test(setup) &&
            /^(?:can|could|would|is|are|did|do|does|have|will)\b/i.test(
                question,
            ))
    );
}

function addressedQuestionAfterPlan(text: string): string | undefined {
    const parts =
        /^(?:i(?:['’]ll| will| intend to| plan to))\s+([^,.;!?\r\n]+)(?:\.\s+|\r?\n\s*)([^.!?;\r\n]+\?["\u201d]?)$/i.exec(
            text.trim(),
        );
    if (!parts) return undefined;
    const [, plan, question] = parts;
    // Leave present-time cues, explicit promises and additional action clauses
    // to the usual resolvers. Keep the whole utterance when this is a plan.
    if (
        !name.test(question) ||
        /\b(?:now|immediately|right away|promise|pledge|swear)\b|\b(?:and|but|as|while|then)\s+i\b/i.test(
            plan,
        )
    )
        return undefined;
    return question;
}

export function resolveDiscussionQuestion(
    text: string,
    play: PlayView,
    people: readonly string[],
): ConversationTurn | null {
    const question =
        addressedQuestionAfterPlan(text) ??
        (asksContextualQuestion(text) ? text : undefined);
    return question
        ? resolveGoalConversation(text, play, people, "dialogue", question)
        : null;
}

function asksQuestion(text: string): boolean {
    return (
        /\?\s*["\u201d]?$/.test(text.trim()) ||
        openingQuestion.test(words(text))
    );
}

function asksForOwnAccount(text: string, question: string): boolean {
    const utterance = text.trim().replace(name, "").trim();
    return (
        /^[^.!?;\r\n"“”]+\?$/.test(utterance) &&
        /^(?:(?:what|where|when|how|which)\b.*? )?(?:did i (?:tell you|say)|have i told you)\b.*\b(?:about|saw|found|counted|noticed|heard|read|felt|checked)\b/.test(
            question,
        )
    );
}

function spokenTopic(text: string): Topic | undefined {
    const phrase = words(text);
    if (
        /\b(?:brass key|your key|rail box|lockbox|lost key|return\w*.{0,15}key)\b/.test(
            phrase,
        )
    )
        return "key";
    if (
        /\b(?:ferry line|dry line|rope|mooring|coil|haul|hold the line)\b/.test(
            phrase,
        )
    )
        return "line";
    if (
        /\b(?:stranded|marooned|left behind|waiting (?:to cross|on the (?:far|other) bank)|people (?:on|at) the (?:far|other|east)|passengers|(?:far|other|east) (?:bank|landing|steps))\b/.test(
            phrase,
        )
    )
        return "passengers";
    if (
        /\b(?:inner|high|outer) channel\b|\b(?:route|passage|crossing|shoal|tide posts?|way across|ferry in|waterline|lower rail|loose boards?|chalk mark|last post|(?:which|what) post)\b/.test(
            phrase,
        )
    )
        return "channel";
    if (
        /\b(?:shore signal|shore lamp|shutter|two flashes|lamp code|ferry signal)\b/.test(
            phrase,
        )
    )
        return "signal";
    if (
        /\b(?:braces?|lashings?|tower frame|timber|shakes|loose collar|tower safe)\b/.test(
            phrase,
        )
    )
        return "braces";
    if (
        /\b(?:beacon|tower light|dark tower|tower (?:still )?(?:dark|lit)|lens|lantern)\b/.test(
            phrase,
        )
    )
        return "beacon";
    if (
        /\b(?:tideglass|tide glass|dry well|third stone|repair mark|keeper's mark)\b/.test(
            phrase,
        )
    )
        return "well";
    if (/\b(?:watch|dawn|first light|appointment)\b/.test(phrase))
        return "watch";
    if (
        /\b(?:promise|pledge|gave my word|let you down|did i come back|keep my word|kept my word)\b/.test(
            phrase,
        )
    )
        return "promise";
    if (
        /\b(?:confidence|trust|scared|afraid|courage|ashamed|regret|i'm sorry|i am sorry|my goal|prove to myself|i care|i worry|i'm worried|i want to be|i need to know i can)\b/.test(
            phrase,
        )
    )
        return "confidence";
    if (
        /\b(?:(?:i can|i will|i'll|let me|could i|can i|how can i) help|i can do that|i'll do it|count on me|i'm ready|i am ready)\b/.test(
            phrase,
        )
    )
        return "offer";
    return undefined;
}

function questionKind(text: string): Question {
    const match = /^(?:(?:and|but|so) )?(who|where|why|how)\b/.exec(
        words(text),
    );
    return (match?.[1] as Question | undefined) ?? "other";
}

function priorSpeech(
    play: PlayView,
    listener: QuayPerson,
    before: number,
): Speech[] {
    const heard: Speech[] = [];
    for (const receipt of play.receipts) {
        for (const { outcome, sequence } of receipt.events) {
            if (
                sequence >= before ||
                !outcome ||
                typeof outcome !== "object" ||
                Array.isArray(outcome)
            )
                continue;
            if (
                outcome.effect === "said" &&
                outcome.speaker === play.player.observer &&
                Array.isArray(outcome.audience) &&
                outcome.audience.length === 1 &&
                outcome.audience[0] === listener &&
                typeof outcome.text === "string"
            ) {
                const intent = receipt.request.intent;
                const matchingWords = (speech: {
                    audience: string[];
                    text: string;
                }) =>
                    speech.audience.length === 1 &&
                    speech.audience[0] === listener &&
                    speech.text === outcome.text;
                const original =
                    intent?.kind === "dialogue"
                        ? matchingWords(intent.value)
                        : intent?.kind === "actions" &&
                          intent.value.some(
                              (command) =>
                                  command.op === "say" &&
                                  matchingWords(command),
                          );
                heard.push({
                    listener,
                    text: outcome.text,
                    sequence,
                    original,
                });
            }
        }
    }
    return heard;
}

function contextualTopic(
    text: string,
    heard: readonly Speech[],
    goal: PlayView["goal"],
): Topic | undefined {
    const explicit = spokenTopic(text);
    if (explicit) return explicit;
    const phrase = words(text);
    if (
        /\b(?:they|them|there|that|those|it|you mean|you said)\b/.test(
            phrase,
        ) ||
        /^(?:where|why|how|which|when)(?: (?:exactly|then))?$/.test(phrase)
    ) {
        for (let index = heard.length - 1; index >= 0; index--) {
            const topic = spokenTopic(heard[index].text);
            if (topic && topic !== "offer") return topic;
        }
    }
    if (questionKind(text) === "who" && goal?.family === "passage")
        return "passengers";
    if (questionKind(text) === "how" && goal?.family === "passage")
        return "channel";
    return undefined;
}

export function scopedReplyKind(
    receipt: Pick<Receipt, "play">,
): "dialogue" | "after-action" | undefined {
    switch (receipt.play?.policy) {
        case "private-action-question-v1":
        case "returning-lead-question-v1":
        case "scoped-authored-dialogue-v1":
        case "scoped-reported-account-v1":
            return "dialogue";
        case "scoped-authored-action-reply-v1":
            return "after-action";
    }
}

// The native scoped answer already attaches its words to a private listener.
// Keep a follow-up with an explicit reference to that answer on this route.
function followsScopedReply(
    play: PlayView,
    listener: QuayPerson,
    question: string,
): boolean {
    // A visitor can leave, look for a lead, then come back to its source.
    const report =
        /\b(?:the|this|that|these|those) (?:[a-z-]+ )*?([a-z-]{3,}) i (?:saw|found|counted|noticed|heard|read|felt|checked)\b/.exec(
            question,
        );
    if (
        report &&
        play.receipts.some(
            (turn) =>
                turn.play?.policy === "scoped-authored-dialogue-v1" &&
                turn.play.narration?.speaker === listener &&
                words(turn.narration).split(" ").includes(report[1]),
        )
    )
        return true;
    const last = play.receipts.at(-1);
    if (
        !last ||
        !scopedReplyKind(last) ||
        last.play?.narration?.speaker !== listener ||
        last.events.at(-1)?.sequence !== play.revision ||
        !/\b(?:there|where|look|check)\b/.test(question)
    ) {
        return false;
    }

    // A bare request for a place to look has no noun to match. Stay on
    // the private thread only if the question introduces no new subject.
    if (
        /^where (?:should|could|can|do|would) (?:i|we) (?:look|check)(?: first| next)?$/.test(
            question,
        )
    )
        return true;
    const earlier = new Set(words(last.narration).split(" "));
    return Array.from(
        question.matchAll(/\b(?:the|that|this) ([a-z][a-z-]{2,})\b/g),
        ([, subject]) => subject,
    ).some((subject) => earlier.has(subject));
}

export function resolveGoalConversation(
    text: string,
    play: PlayView,
    people: readonly string[],
    kind: "action" | "dialogue",
    discussionQuestion?: string,
): ConversationTurn | null {
    const utterance = discussionQuestion ?? text;
    const addressed = name.exec(utterance.trim());
    const named = (addressed?.[1] ?? addressed?.[2])?.toLowerCase() as
        QuayPerson | undefined;
    const direct = words(utterance);
    const question = asksQuestion(utterance);
    const saysSomething = addressed && direct && !/^about\b/.test(direct);
    if (addressed && !direct) return null;
    if (kind === "action" && !question && !saysSomething) return null;
    if (
        kind === "dialogue" &&
        addressed &&
        /^about\b/.test(direct) &&
        !question
    )
        return null;
    if (
        play.goal?.family === "personal" &&
        addressed &&
        /^what (?:i|we) (?:found|did|saw|learned)$/.test(direct)
    )
        return null;

    const present = people
        .map((person) => person.toLowerCase())
        .filter((id): id is QuayPerson => Object.hasOwn(personLabel, id));
    const listener = named ?? (present.length === 1 ? present[0] : undefined);
    if (!listener || !present.includes(listener)) {
        if (!present.length)
            return {
                message: "You're alone here. Who would you like to find?",
            };
        if (listener)
            return {
                message: `${personLabel[listener]} is elsewhere. ${people.join(" and ")} can hear you here.`,
            };
        return { message: "Who are you speaking to? Start with their name." };
    }

    const value = { audience: [listener], text };
    if (
        discussionQuestion ||
        (question && asksForOwnAccount(utterance, direct)) ||
        (question &&
            /^what did i (?:show|draw|trace|sketch|illustrate)\b/.test(direct))
    )
        return { intent: { kind: "dialogue", value } };
    const goal = play.goal;
    const topic =
        question || goal?.status === "active"
            ? contextualTopic(
                  text,
                  priorSpeech(play, listener, play.revision + 1),
                  goal,
              )
            : undefined;
    if (goal?.status === "active") {
        let step: string | undefined;
        if (
            goal.family === "passage" &&
            (topic === "passengers" || topic === "channel" || topic === "offer")
        ) {
            if (listener === "oren") step = "ask-oren-passage";
            if (listener === "sable") step = "ask-sable-passage";
        }
        if (goal.family === "tower" && goal.target === "tower") {
            if (
                listener === "sable" &&
                (topic === "braces" || topic === "beacon")
            )
                step = "ask-sable-tower";
            if (
                listener === "oren" &&
                topic === "line" &&
                /\b(?:borrow|lend|give me|could i take|can i have)\b/.test(
                    direct,
                ) &&
                ferryLineAtOren(play)
            )
                step = "borrow-ferry-line";
        }
        if (goal.family === "inquiry" && goal.target === listener && question)
            step = `ask-${listener}`;
        if (
            step &&
            (step === "borrow-ferry-line" ||
                !goal.progress.some((entry) => entry.id === step))
        ) {
            return {
                intent: {
                    kind: "actions",
                    value: [
                        { op: "say", ...value },
                        { op: "goal_interaction", id: step },
                    ],
                },
            };
        }
    }
    return {
        intent: { kind: "dialogue", value },
        modelEligible:
            question &&
            present.length === 1 &&
            goal?.status !== "active" &&
            !topic &&
            !followsScopedReply(play, listener, direct) &&
            !scriptedAdventureDialogue(text),
    };
}

function saidAtHead(play: PlayView): Speech | undefined {
    const latest = play.receipts.at(-1);
    if (latest?.events.at(-1)?.sequence !== play.revision) return;
    if (scopedReplyKind(latest)) return;
    if (
        latest.request.intent.kind === "free_text" &&
        latest.play &&
        !latest.play.fallback
    )
        return;
    for (const { sequence, outcome } of latest.events) {
        if (!outcome || typeof outcome !== "object" || Array.isArray(outcome))
            continue;
        if (
            outcome.effect !== "said" ||
            outcome.speaker !== play.player.observer ||
            !Array.isArray(outcome.audience) ||
            outcome.audience.length !== 1 ||
            typeof outcome.text !== "string"
        )
            continue;
        const [listener] = outcome.audience;
        if (
            typeof listener === "string" &&
            Object.hasOwn(personLabel, listener) &&
            !scriptedAdventureDialogue(outcome.text)
        ) {
            return {
                listener: listener as QuayPerson,
                text: outcome.text,
                sequence,
                original: false,
            };
        }
    }
}

export function projectGoalConversation(
    play: PlayView,
    adventure?: LanternAdventure,
): string | null {
    const speech = saidAtHead(play);
    if (!speech) return null;
    const { listener, text, sequence } = speech;
    const heard = priorSpeech(play, listener, sequence);
    const direct = words(text);
    if (
        /\b(?:what did i (?:tell|say to) you|what i (?:told|said to) you|remember (?:my secret|the secret|what i (?:said|told you))|(?:tell|told|say to|said to) you in private)\b/.test(
            direct,
        )
    ) {
        const remembered = [...heard]
            .reverse()
            .find(
                (line) =>
                    line.original &&
                    !asksQuestion(line.text) &&
                    !scriptedAdventureDialogue(line.text) &&
                    words(line.text).length > 2 &&
                    spokenTopic(line.text) !== "offer",
            );
        if (remembered) {
            return `${personLabel[listener]} lowers ${listener === "oren" ? "his" : "her"} voice. “I remember. You told me, ‘${remembered.text}’”`;
        }
        return `${personLabel[listener]} lowers ${listener === "oren" ? "his" : "her"} voice. “I don’t remember you telling me anything like that in private.”`;
    }
    if (
        /\b(?:abandon\w*|gave up|set aside|changed my mind|let go of)\b/.test(
            direct,
        )
    ) {
        const abandoned = play.receipts
            .flatMap(({ events }) => events)
            .reverse()
            .find(
                ({ outcome, sequence: eventSequence }) =>
                    eventSequence < sequence &&
                    outcome &&
                    typeof outcome === "object" &&
                    !Array.isArray(outcome) &&
                    outcome.effect === "goal_changed" &&
                    outcome.change === "abandoned",
            );
        const outcome = abandoned?.outcome;
        const aim =
            outcome && typeof outcome === "object" && !Array.isArray(outcome)
                ? outcome.goal
                : undefined;
        const began =
            aim && typeof aim === "object" && !Array.isArray(aim)
                ? aim.started_at
                : undefined;
        if (
            abandoned &&
            typeof began === "number" &&
            heard.some(
                (line) =>
                    line.original &&
                    line.sequence >= began &&
                    line.sequence < abandoned.sequence,
            )
        ) {
            return `${personLabel[listener]} gives you room to finish. “I remember we talked before you changed course. Tell me what you want to try now, if you’re ready.”`;
        }
    }
    const topic = contextualTopic(text, heard, play.goal);
    const question = questionKind(text);
    const evidence = play.goal_evidence ?? {};
    const keyReturned = lastItemGift(play, "brass-key")?.recipient === "oren";
    const repaired = Boolean(
        evidence["secure-tower"] || evidence["secure-tower-with-ferry-line"],
    );
    const lit = Boolean(
        evidence["lit-beacon"] || adventure?.ending?.id === "beacon",
    );
    const inspected = play.goal?.progress.some(
        ({ id }) => id === "inspect-inner-channel",
    );
    const goalProgress = play.goal?.progress.some(
        ({ id }) => id !== "personal-conversation" && id !== "personal-report",
    );

    if (topic === "passengers") {
        if (listener === "oren") {
            if (
                evidence["secure-pier-passage"] ||
                evidence["secure-tower-passage"]
            ) {
                return 'Oren nods toward the east steps. "The people we took across made it ashore. If you mean another crossing, I can still check the water from here."';
            }
            if (question === "where")
                return 'Oren points low past the tide post. "Under the square roof by the east steps. The lower boards are the ones they can reach from shelter. You can see the current from here."';
            if (question === "how")
                return 'Oren lays the ferry line along the rail. "Read the current at the low post with me. Once we know the water won’t push us past the steps, I can take the boat in close."';
            if (question === "why")
                return 'Oren points at the foam beside the outer post. "The wind has set against the tide. The landing they can reach is on the inside, and I need someone to watch the low boards if we try it."';
            return `Oren looks past the second tide post. "Two net menders and a family are sheltering under the square roof at the east steps. They’re waiting for a way over. The outer channel is running too hard."${keyReturned ? ' He taps the rail box. "You brought the key back. I can get the shore gear out now."' : ""}`;
        }
        if (listener === "sable")
            return 'Sable moves you to the open shutter. "I can make out people waiting near the square roof. The fog down there is too thick to say who. Oren can count them from the pier."';
        return 'Mira looks down the steps from her bench. "I can see the roof, but I couldn’t tell you who’s under it. Oren can see the landing. Ask him at the pier."';
    }

    if (topic === "channel" || topic === "offer") {
        if (listener === "oren") {
            if (
                evidence["personal-check-waterline"] &&
                /\b(?:rail|post|waterline|chalk|loose board)\b/.test(direct)
            ) {
                return 'Oren touches the chalk mark on the last post. "You found the one that shifts. I took the rope off it and put it on the middle post. Use that one whenever you need to put weight on the line."';
            }
            if (!keyReturned)
                return 'Oren draws a finger along the rail toward the low post. "Inside the shoal is gentler. I need the brass key back before I can open the rail box and get at the landing gear."';
            return inspected
                ? 'Oren wraps the near end of the line over the cleat. "We’ve checked the current. Give me a signal or take the line when I call. We can bring them in from the low landing."'
                : 'Oren holds a palm level with the lower rail. "Start where the water meets that low post. The outer channel is rough, but we can read the inside current together."';
        }
        if (listener === "sable") {
            return lit || repaired
                ? 'Sable points through the window toward the paired tide posts. "Keep them lined up and the boat stays outside the shoal. I can hold a light that far now."'
                : 'Sable points through the window. "The high channel follows those two posts. Without a light I can’t hold the ferry there. Oren has a lower approach, or we can see what it would take to brace this frame."';
        }
        return 'Mira leans toward the harbor. "Start with Oren if you’re helping someone cross. I can see the tower and the near water, but he’s the one who puts the boat against the steps."';
    }

    if (topic === "key" || topic === "promise" || topic === "watch") {
        if (listener === "oren" && topic !== "watch") {
            const kept = play.receipts.some(({ events }) =>
                events.some(
                    ({ outcome }) =>
                        outcome &&
                        typeof outcome === "object" &&
                        !Array.isArray(outcome) &&
                        outcome.effect === "promise_completed" &&
                        outcome.id === "return-key",
                ),
            );
            if (kept)
                return 'Oren taps his coat pocket. "You said you’d bring the brass key back, and you did. I can get at the shore gear now. I remember who makes good on their word out here."';
            if (keyReturned)
                return 'Oren rolls the brass key between his fingers. "The box opens now. It came back after I needed it, but bringing it back still counts for something."';
            return 'Oren rests a hand on the locked rail box. "The brass key I lent you opens this. I still need it back before I can haul out the lamp."';
        }
        if (listener === "mira") {
            if (adventure?.followup?.status === "kept")
                return 'Mira moves the watch cup to your side of the bench. "You said you’d meet me at first light. You came back and walked the rail. That’s one thing I can say for certain."';
            if (adventure?.followup?.status === "appointed")
                return 'Mira draws her coat across the bench. "I’ll keep my end of our watch. Find me when the dawn bell has gone."';
            return 'Mira keeps her hand on the bench beside her. "I can talk about the watch we stand here. If you’re thinking of another promise, tell me who heard you give it."';
        }
        const stationed = listener === "sable" ? "tower" : "pier";
        return `${personLabel[listener]} nods toward the ${stationed}. "I can speak for the work I’ve watched here. If someone else was counting on you, go back and ask them."`;
    }

    if (topic === "line" && listener === "oren") {
        const handedOver = play.receipts
            .at(-1)
            ?.events.some(
                ({ outcome }) =>
                    outcome &&
                    typeof outcome === "object" &&
                    !Array.isArray(outcome) &&
                    outcome.effect === "goal_interacted" &&
                    outcome.id === "borrow-ferry-line",
            );
        if (handedOver)
            return 'Oren lifts the dry coil out from under the tarp and hands it to you. "Take it up to Sable. Loop it through the old cleat twice before you put any weight on it."';
        if (evidence["secure-tower-with-ferry-line"])
            return 'Oren looks up to the seaward shutter. "Sable’s brace has stopped walking. That dry coil went where it was needed."';
        if (play.inventory["ferry-line"])
            return 'Oren runs two fingers around the cleat. "You have the dry coil. Pass it around the old cleat up at the tower twice and let Sable take in the slack."';
        if (ferryLineAtOren(play))
            return 'Oren lifts a corner of the tarp. "The people we helped sent back a coil of dry line. Sable can use it on the tower brace if you want to take it up."';
        return 'Oren lifts the wet rope off the lower boards. "This one has to stay with the ferry. A spare would help Sable, but I haven’t got one to lend you yet."';
    }

    if (topic === "signal" && listener === "oren") {
        return keyReturned
            ? 'Oren sets the tin lamp on the rail. "Two low flashes. Leave enough space to count both. The cuts in the bottom are there if the fog takes your bearings."'
            : 'Oren taps the rail box. "I can show you the shore lamp once I have the key back. It works from low over the water, where the fog thins."';
    }

    if (
        (topic === "braces" || topic === "beacon" || topic === "line") &&
        listener === "sable"
    ) {
        if (lit && topic === "beacon")
            return 'Sable watches the beam turn across the shoal. "The lens is catching cleanly now. The sound you hear in the wind is the brace under the stair."';
        if (repaired)
            return 'Sable crosses the drafty landing without the frame shifting. "The watch lamp will hold on that sill now. The lens itself needs a different repair if you want the full beam."';
        if (evidence["personal-check-brace"])
            return 'Sable traces the chalk line across the seam. "That’s where you felt it move. The next watch can check the mark. For a lasting fix, the collar still needs setting or the brace needs a sound lashing."';
        return 'Sable puts a shoulder against the frame and lets you hear it shift. "The seaward brace is walking out of its collar. Look where the old lashing meets the cleat. We can set the collar or tie it down with a spare line."';
    }

    if (
        (topic === "beacon" || topic === "well" || topic === "braces") &&
        listener === "mira"
    ) {
        const told = heard.some(
            ({ text }) => scriptedAdventureDialogue(text) === "disclosure",
        );
        if (topic === "well" && told)
            return 'Mira lowers her voice. "You told me where to look and how the cuts go. Short, long, short. Next time you reach the lens, try that rhythm before you force the collar."';
        return 'Mira traces three short strokes in the dust on the bench. "The old keepers left a mark inside the dry well. I’d start there if the collar has jammed. Sable can show you where it’s slipping."';
    }

    if (topic === "confidence" || play.goal?.family === "personal") {
        const contact = personLabel[listener];
        if (goalProgress)
            return `${contact} lets you finish. "Tell me which part you tried and what changed. I can listen to what you found. What you make of it is yours."`;
        if (listener === "oren")
            return 'Oren moves out of the way of the lower board. "We can start with something you can put a hand on. Test the rail down here or help with the gear. Then come tell me what you noticed."';
        if (listener === "sable")
            return 'Sable waits through a gust before answering. "I have a brace that needs checking. Put a hand on the frame and see what moves. That’s something we can judge together."';
        return 'Mira makes room on the bench. "Pick one thing you can check for yourself. There’s a watch roster by the bench, and I’ll be here if you want to tell me what you found."';
    }

    if (listener === "oren")
        return 'Oren stays by the rail. "I can tell you what I’ve seen from the pier. If it’s about the crossing, ask me about the people waiting or the water by the low post."';
    if (listener === "sable")
        return 'Sable turns from the window. "From here I can speak for the tower and what’s in sight of the tide posts. What part are you trying to work out?"';
    return 'Mira turns her cup in both hands. "I know the quay and the watch we keep here. Tell me what you’re trying to find out and I’ll answer what I can."';
}
