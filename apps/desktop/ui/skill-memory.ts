import { normalizeGoalWords } from "./goal-world-intent";
import type { Intent, PlayView, Receipt } from "./model";
import { skillAbilities, skillMoment, type SkillAbility } from "./skill-world";

const names = ["mira", "oren", "sable", "nell"] as const;
type Person = (typeof names)[number];
const personPattern = names.join("|");
const address = new RegExp(
    "^(?:(ask|tell|say to|(?:talk|speak) (?:to|with)) (" +
        personPattern +
        ')\\b|["\u201c]?(' +
        personPattern +
        ")(?=\\s*[,!?:\u2014]|\\s+(?:who|what|did|do|have|were|remember)\\b))",
);
const namedPartner = new RegExp(
    "\\b(?:with|from|by|taught|showed) (" +
        personPattern +
        ")\\b|\\b(" +
        personPattern +
        ")(?:'s| (?:showed|taught|practiced|practised|rehearsed))\\b",
);

const subjects: Record<SkillAbility, RegExp> = {
    steady: /\b(?:steady|steadiness|bracing technique)\b/,
    beacon: /\b(?:beacon|practice lantern|lantern (?:lesson|technique|catch|collar)|lens (?:catch|collar|technique|alignment)|tower (?:lamp|light|signal))\b/,
    "shore-signal":
        /\b(?:shore[ -]signals?|ferry signals?|shutter|two (?:low )?flashes|lamp codes?)\b/,
    soundings:
        /\b(?:soundings?|sound(?:ing)? the bottom|water depth|lead[ -]line|plumb[ -]line|depth (?:lesson|practice|technique))\b/,
    cartography:
        /\b(?:cartography|chart[ -]?(?:making|reading|drawing)|map[ -]?(?:making|reading)|chart (?:lesson|practice|technique)|read(?:ing)? (?:the |an? )?charts?)\b/,
};
type Direction = "learn" | "teach";
type Lesson = {
    ability: SkillAbility;
    partner: Person;
    sequence: number;
    direction: Direction;
    practiced: boolean;
};
type LessonWords = {
    purpose: "report" | "recall" | "witness";
    addressed?: Person;
    subjects: SkillAbility[];
    partner?: Person;
    direction?: Direction;
    practiced: boolean;
};
type Event = Receipt["events"][number];

const lessonWords = /\b(?:lessons?|rehearsals?|training|practice session)\b/;
const genericLesson =
    /\b(?:(?:the|my|our|your|that|this|last|mira's|oren's|sable's|nell's) (?:(?:private|earlier|recent|first|last|only) )*(?:lessons?|rehearsals?|training|practice session)|lesson (?:with|from))\b/;
const pastPractice =
    /\b(?:practiced|practised|rehearsed|learned|learnt|taught|showed|went over)\b/;
const personalPractice =
    /^(?:(?:i|we) (?:practiced|practised|rehearsed|learned|learnt|taught|showed|went over)|(?:mira|oren|sable|nell) (?:showed|taught) me)\b/;
const explicitRecall =
    /\b(?:hear(?:d)? (?:about|of)|what i (?:told|said|shared)|(?:i|rowan) (?:tell|told|say|said|share|shared) (?:it to )?(?:you|him|her)|remember (?:me telling|hearing))\b/;
const seePractice =
    /\b(?:see|saw|watch|watched|witness|witnessed) (?:me|us|rowan) (?:try|practice|practise|rehearse)\b/;
const seeLesson =
    /\b(?:see|saw|watch|watched|witness|witnessed) (?:me|us|rowan) (?:learn|teach|show)\b/;
const askedPractice =
    /\b(?:did|do) (?:you|we|he|she|they) (?:practice|practise|rehearse)\b/;
const witnessQuestion =
    /\b(?:see|saw|watch|watched|witness|witnessed|remember|recall|were (?:you|we|there)|practice with me|practise with me|take part|took part)\b/;
const prospective =
    /^(?:(?:if )?(?:i|we|you|he|she|they) (?:can|could|will|would)|(?:can|could|will|would|may) (?:i|we|you|he|she|they)|to)\b/;
const reportAbout =
    /^about (?:the|my|our|that|this|last|mira's|oren's|sable's|nell's)\b/;
const reportActivity =
    /^about (?:practicing|practising|rehearsing|learning|teaching)\b/;

function person(value: unknown): Person | undefined {
    return names.find((name) => name === value);
}

function nameOf(id: Person): string {
    return id[0].toUpperCase() + id.slice(1);
}

function lessonRequest(text: string): LessonWords | undefined {
    const phrase = normalizeGoalWords(text).replace(
        /^i (?=(?:ask|tell|say to) )/,
        "",
    );
    const matched = address.exec(phrase);
    const addressed = person(matched?.[2] ?? matched?.[3]);
    const tell = matched?.[1] === "tell" || matched?.[1] === "say to";
    let words = phrase
        .slice(matched?.[0].length ?? 0)
        .replace(/^[\s"\u201c\u2014]+/, "");
    if (tell) words = words.replace(/^that /, "");
    const skill = (Object.keys(subjects) as SkillAbility[]).filter((ability) =>
        subjects[ability].test(words),
    );
    const partnerMatch = namedPartner.exec(words);
    const partner = person(partnerMatch?.[1] ?? partnerMatch?.[2]);
    const namedLesson = lessonWords.test(words);
    if (!skill.length && !genericLesson.test(words)) return undefined;

    const studied = seePractice.test(words) || askedPractice.test(words);
    const aboutLesson = namedLesson && reportAbout.test(words);
    const question =
        matched?.[1] === "ask" ||
        /\?\s*["\u201d]?$/.test(text.trim()) ||
        /^(?:and |so )?(?:did|do|does|what|when|who|have|were|was|remember)\b/.test(
            words,
        );
    const aboutPractice =
        namedLesson ||
        studied ||
        pastPractice.test(words) ||
        seeLesson.test(words);
    const heard = question && aboutPractice && explicitRecall.test(words);
    const witnessed =
        question &&
        aboutPractice &&
        (!prospective.test(words) || /\b(?:remember|recall)\b/.test(words)) &&
        (studied || witnessQuestion.test(words) || aboutLesson);
    const report =
        !question &&
        ((tell && (aboutLesson || reportActivity.test(words))) ||
            personalPractice.test(words));
    if (!heard && !witnessed && !report) return undefined;
    const direction =
        /\b(?:i (?:taught|showed)|me (?:teach|show)|teaching)\b/.test(words)
            ? "teach"
            : /\b(?:learned|learnt|learning|me learn|taught me|showed me)\b/.test(
                    words,
                )
              ? "learn"
              : undefined;
    return {
        purpose: heard ? "recall" : witnessed ? "witness" : "report",
        addressed,
        subjects: skill,
        partner,
        direction,
        practiced:
            studied ||
            /\b(?:practiced|practised|rehearsed|practicing|practising|rehearsing)\b/.test(
                words,
            ),
    };
}

function knownAbility(value: unknown): SkillAbility | undefined {
    return typeof value === "string" && Object.hasOwn(skillAbilities, value)
        ? (value as SkillAbility)
        : undefined;
}

function actualWitnesses(event: Event): unknown[] {
    return "witnesses" in event && Array.isArray(event.witnesses)
        ? event.witnesses
        : [];
}

function witnessedLessons(play: PlayView): Lesson[] {
    const player = play.player.observer;
    const lessons: Lesson[] = [];
    for (const { events } of play.receipts) {
        for (const event of events) {
            const { outcome, sequence } = event;
            const witnesses = actualWitnesses(event);
            if (
                !witnesses.includes(player) ||
                !outcome ||
                typeof outcome !== "object" ||
                Array.isArray(outcome)
            )
                continue;
            if (
                outcome.effect === "goal_interacted" &&
                typeof outcome.id === "string"
            ) {
                const moment = skillMoment(outcome.id);
                if (
                    moment &&
                    witnesses.includes(moment.npc) &&
                    (moment.action === "demonstrate" ||
                        moment.action === "practice" ||
                        moment.action === "teach" ||
                        moment.action === "attempt")
                ) {
                    const { action, ability, npc } = moment;
                    lessons.push({
                        ability,
                        partner: npc,
                        sequence,
                        direction:
                            action === "demonstrate" || action === "practice"
                                ? "learn"
                                : "teach",
                        practiced:
                            action === "practice" || action === "attempt",
                    });
                    continue;
                }
            }

            // Accepted teaching and learning from before the staged lessons.
            const legacyTeach =
                outcome.effect === "goal_interacted" &&
                typeof outcome.id === "string" &&
                /^teach-(?:beacon|shore-signal)$/.test(outcome.id)
                    ? knownAbility(outcome.id.slice("teach-".length))
                    : undefined;
            const legacyLearn =
                outcome.effect === "learned" && outcome.actor === player
                    ? knownAbility(outcome.ability)
                    : undefined;
            const partner = names.find(
                (id) => id !== player && witnesses.includes(id),
            );
            const ability = legacyTeach ?? legacyLearn;
            if (ability && partner)
                lessons.push({
                    ability,
                    partner,
                    sequence,
                    direction: legacyTeach ? "teach" : "learn",
                    practiced: true,
                });
        }
    }
    return lessons.reverse();
}

function matchesLesson(lesson: Lesson, words: LessonWords): boolean {
    return (
        (!words.subjects.length || words.subjects.includes(lesson.ability)) &&
        (!words.partner || words.partner === lesson.partner) &&
        (!words.direction || words.direction === lesson.direction) &&
        (!words.practiced || lesson.practiced)
    );
}

function sameLesson(a: Lesson, b: Lesson): boolean {
    return (
        a.ability === b.ability &&
        a.partner === b.partner &&
        a.direction === b.direction
    );
}

function reportCandidates(
    lessons: readonly Lesson[],
    words: LessonWords,
    before: number,
): Lesson[] {
    if (words.subjects.length > 1 || (!words.subjects.length && !words.partner))
        return [];
    const candidates: Lesson[] = [];
    for (const lesson of lessons) {
        if (
            lesson.sequence < before &&
            matchesLesson(lesson, words) &&
            !candidates.some((other) => sameLesson(other, lesson))
        )
            candidates.push(lesson);
    }
    return candidates;
}

export function resolveSkillMemory(
    text: string,
    play: PlayView,
    people: readonly string[],
    kind: "action" | "dialogue",
): { intent: Intent } | { message: string } | undefined {
    const memory = lessonRequest(text);
    if (
        !memory ||
        (kind === "action" && memory.purpose === "report" && !memory.addressed)
    )
        return undefined;
    const present = people
        .map((name) => person(name.toLowerCase()))
        .filter((id) => id !== undefined);
    const listener =
        memory.addressed ?? (present.length === 1 ? present[0] : undefined);
    if (!listener || !present.includes(listener)) {
        if (!present.length)
            return {
                message: "You're alone here. Who would you like to find?",
            };
        return {
            message: listener
                ? nameOf(listener) +
                  " is elsewhere. " +
                  people.join(" and ") +
                  " can hear you here."
                : "Who are you speaking to? Start with their name.",
        };
    }
    if (
        memory.subjects.length > 1 ||
        (memory.purpose === "report" &&
            !memory.subjects.length &&
            !memory.partner)
    )
        return {
            message:
                "Which lesson do you mean? Name one technique or who was there.",
        };
    if (memory.purpose === "report") {
        const candidates = reportCandidates(
            witnessedLessons(play),
            memory,
            play.revision + 1,
        );
        if (!candidates.length)
            return {
                message:
                    "There’s no lesson you took part in that matches that account.",
            };
        if (candidates.length > 1)
            return {
                message:
                    "Which lesson do you mean? Name one technique and who was there.",
            };
    }
    return {
        intent: {
            kind: "dialogue",
            value: { audience: [listener], text: text.trim() },
        },
    };
}

export function nellInquiryIntent(text: string): Intent {
    return {
        kind: "actions",
        value: [
            { op: "say", audience: ["nell"], text },
            { op: "goal_interaction", id: "ask-nell" },
        ],
    };
}

function acceptedConversation(play: PlayView, receipt: Receipt, event: Event) {
    const { outcome, sequence } = event;
    const intent = receipt.request.intent;
    const [line, inquiry] = intent.kind === "actions" ? intent.value : [];
    const speech =
        intent.kind === "dialogue"
            ? intent.value
            : intent.kind === "actions" &&
                intent.value.length === 2 &&
                line?.op === "say" &&
                line.audience[0] === "nell" &&
                inquiry?.op === "goal_interaction" &&
                inquiry.id === "ask-nell"
              ? line
              : undefined;
    if (
        !speech ||
        speech.audience.length !== 1 ||
        !outcome ||
        typeof outcome !== "object" ||
        Array.isArray(outcome) ||
        outcome.effect !== "said" ||
        outcome.speaker !== play.player.observer ||
        outcome.text !== speech.text ||
        !Array.isArray(outcome.audience) ||
        outcome.audience.length !== 1 ||
        outcome.audience[0] !== speech.audience[0]
    )
        return undefined;
    const listener = person(outcome.audience[0]);
    const memory = lessonRequest(speech.text);
    if (
        listener &&
        memory &&
        (!memory.addressed || memory.addressed === listener)
    )
        return { listener, memory, sequence };
}

function heardReport(
    play: PlayView,
    lessons: readonly Lesson[],
    listener: Person,
    words: LessonWords,
    before: number,
): Lesson | undefined {
    for (let index = play.receipts.length - 1; index >= 0; index--) {
        const receipt = play.receipts[index];
        for (const event of receipt.events) {
            if (event.sequence >= before) continue;
            const speech = acceptedConversation(play, receipt, event);
            if (
                speech?.listener !== listener ||
                speech.memory.purpose !== "report"
            )
                continue;
            // Resolve against the history at the time Rowan spoke.
            const candidates = reportCandidates(
                lessons,
                speech.memory,
                speech.sequence,
            );
            const lesson = candidates[0];
            if (
                candidates.length === 1 &&
                lesson.partner !== listener &&
                matchesLesson(lesson, words)
            )
                return lesson;
        }
    }
}

function lessonDescription(lesson: Lesson): string {
    return (
        "your lesson on " +
        skillAbilities[lesson.ability] +
        " with " +
        nameOf(lesson.partner)
    );
}

function firsthand(lesson: Lesson): string {
    const subject = skillAbilities[lesson.ability];
    return lesson.practiced
        ? "“I remember. We practiced " + subject + " together.”"
        : "“I was there when we went through " + subject + " together.”";
}

export function projectSkillMemory(
    play: PlayView,
    receipt?: Receipt,
): string | undefined {
    const source = receipt ?? play.receipts.at(-1);
    const last = source?.events.at(-1);
    if (
        !source ||
        !last ||
        last.sequence > play.revision ||
        (!receipt && last.sequence !== play.revision)
    )
        return undefined;
    const speech = source.events
        .map((event) => acceptedConversation(play, source, event))
        .find((conversation) => conversation !== undefined);
    if (!speech || speech.memory.subjects.length > 1) return undefined;

    const { listener, memory, sequence } = speech;
    const lessons = witnessedLessons(play);
    const prefix = nameOf(listener) + " says, ";
    if (memory.purpose === "report") {
        const candidates = reportCandidates(lessons, memory, sequence);
        if (candidates.length !== 1) return undefined;
        const lesson = candidates[0];
        return (
            prefix +
            (lesson.partner === listener
                ? firsthand(lesson)
                : "“I hear you. I’ll remember what you told me about " +
                  lessonDescription(lesson) +
                  ".”")
        );
    }
    const witnessed = lessons.find(
        (lesson) =>
            lesson.sequence < sequence &&
            lesson.partner === listener &&
            matchesLesson(lesson, memory),
    );
    const heard = heardReport(play, lessons, listener, memory, sequence);
    if (memory.purpose === "recall") {
        return (
            prefix +
            (heard
                ? "“You told me about " +
                  lessonDescription(heard) +
                  " yourself.”"
                : "“I don’t remember you telling me about that lesson.”")
        );
    }
    if (witnessed) return prefix + firsthand(witnessed);
    return (
        prefix +
        (heard
            ? "“I didn’t see it. I heard about " +
              lessonDescription(heard) +
              " from you.”"
            : "“I didn’t see that lesson.”")
    );
}
