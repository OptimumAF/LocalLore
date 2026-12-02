import type { Intent } from "./host.generated";
import type { PlayView } from "./model";
import { lastItemGift } from "./adventure-inventory";
import { resolveFieldAmbition } from "./field-places";
import { frontierAmbitions } from "./frontier-input";
import {
    resolveSkillAmbition,
    type SkillAnswers,
    type SkillQuestion,
} from "./skill-input";

type GoalDraft = Extract<
    Extract<Intent, { kind: "goal" }>["value"],
    { text: string }
>;

export type GoalResolution =
    | { kind: "resolved"; intent: Intent }
    | {
          kind: "clarification";
          message: string;
          options?: { target: string; label: string }[];
          answerLabel?: string;
          fieldwork?: true;
          skillQuestion?: SkillQuestion;
      };

const people = ["mira", "sable", "oren"] as const;
export type QuayPerson = (typeof people)[number];
type InquiryPerson = QuayPerson | "nell";

export const personLabel: Record<QuayPerson, string> = {
    mira: "Mira",
    sable: "Sable",
    oren: "Oren",
};

export { lastItemGift } from "./adventure-inventory";

export function ferryLineAtOren(play: PlayView): boolean {
    const evidence = play.goal_evidence ?? {};
    const arrived =
        evidence["secure-pier-passage"] ||
        evidence["secure-tower-passage"] ||
        evidence["passage-rescue"];
    if (
        !arrived ||
        evidence["secure-tower-with-ferry-line"] ||
        play.inventory["ferry-line"]
    )
        return false;
    const loan = evidence["borrow-ferry-line"];
    const gift = lastItemGift(play, "ferry-line");
    const purchase = evidence["frontier-redeem-line"];
    if (purchase)
        return (
            gift?.recipient === "oren" &&
            gift.sequence > Math.max(loan ?? 0, purchase)
        );
    return !loan || (gift?.recipient === "oren" && gift.sequence > loan);
}

export function normalizeGoalWords(text: string): string {
    return text
        .normalize("NFKC")
        .toLowerCase()
        .replace(/[\u2018\u2019\u0060]/g, "'")
        .replace(/[.,!?;:]+/g, " ")
        .trim()
        .replace(/\s+/g, " ")
        .replace(
            /^(?:please )?(?:(?:i (?:want|need|hope|would like) to|let's|let me) )?/,
            "",
        )
        .replace(/ please$/, "");
}

export function resolvePlayerGoal(
    words: string,
    play: PlayView,
    mode: "start" | "revise" = "start",
    answer?: string,
    skillAnswers?: SkillAnswers,
): GoalResolution {
    const text = words.trim();
    const phrase = normalizeGoalWords(text);
    const clarify = (
        message: string,
        targets?: readonly (InquiryPerson | "keepers" | "people")[],
    ): GoalResolution => ({
        kind: "clarification",
        message,
        options: targets?.map((target) => ({
            target,
            label:
                target === "keepers"
                    ? "The next watch"
                    : target === "people"
                      ? "The people waiting to cross"
                      : target === "nell"
                        ? "Nell"
                        : personLabel[target],
        })),
    });
    const goal = (
        family: GoalDraft["family"],
        target: string,
        original = text,
    ): GoalResolution => ({
        kind: "resolved",
        intent: {
            kind: "goal",
            value: {
                op: mode,
                text: original,
                family,
                target,
                rules: "lantern_v3",
            },
        },
    });
    if (!phrase)
        return clarify("Write what you want to accomplish at Lantern Quay.");
    if (new TextEncoder().encode(words).length > 2048) {
        return clarify("Try one goal in a shorter sentence.");
    }

    const knowsNell = Boolean(play.goal_evidence?.["frontier-sail"]);
    const asksNell =
        /^(?:i )?(?:ask nell(?:$| (?!to\b|and\b|or\b))|(?:talk|speak) (?:to|with) nell\b|consult nell\b|check in with nell\b)/.test(
            phrase,
        );
    if (asksNell) {
        return knowsNell
            ? goal("inquiry", "nell", words)
            : clarify(
                  "You haven't met Nell yet. Ask Mira about getting to Bellwake.",
              );
    }

    const skill = resolveSkillAmbition(phrase, play, skillAnswers);
    if (skill) {
        if ("family" in skill) return goal(skill.family, skill.target, words);
        return {
            kind: "clarification",
            message: skill.question.message,
            options: skill.question.options,
            skillQuestion: skill.question,
        };
    }

    const fieldwork = resolveFieldAmbition(words, play, answer);
    if (fieldwork) {
        return "target" in fieldwork
            ? goal("fieldwork", fieldwork.target, words)
            : { ...fieldwork, fieldwork: true };
    }

    const ambitions = frontierAmbitions(phrase, play);
    const ambition =
        ambitions.find(({ target }) => target === answer) ??
        (ambitions.length === 1 ? ambitions[0] : undefined);
    if (ambition) return goal(ambition.family, ambition.target, words);
    if (ambitions.length > 1) {
        return {
            kind: "clarification",
            message: "Which goal will you pursue first?",
            options: ambitions.map(({ target, label }) => ({ target, label })),
        };
    }

    const named = people.filter((person) =>
        new RegExp(`\\b${person}\\b`).test(phrase),
    );
    const teaching =
        /\b(?:teach|train|coach|pass on|demonstrate|rehearse)\b|\bshow (?:mira|sable|oren|(?:the )?(?:keepers?|next watch))\b/.test(
            phrase,
        );
    if (teaching) {
        const keepers = /\b(?:keepers?|next watch)\b/.test(phrase);
        if (/\b(?:swim|fight|combat|sword|fish|cook)\b/.test(phrase)) {
            return clarify(
                "Which harbor skill will you teach, the beacon technique or the shore signal?",
            );
        }
        const skill = requestedSignal(phrase);
        const students: (QuayPerson | "keepers")[] = [...named];
        if (keepers) students.push("keepers");
        const eligible = students.length
            ? students
            : ([...people, "keepers"] as const).filter(
                  (student) =>
                      (student !== "sable" || skill !== "shore-signal") &&
                      (student !== "oren" || skill !== "beacon"),
              );
        const target =
            eligible.find((student) => student === answer) ??
            (students.length === 1 ? students[0] : undefined);
        if (!target)
            return clarify(
                students.length > 1
                    ? "Who should learn from you first?"
                    : "Who should learn from you?",
                eligible,
            );
        if (
            (target === "sable" && skill === "shore-signal") ||
            (target === "oren" && skill === "beacon")
        ) {
            return clarify(
                "Sable works the tower beacon. Oren works the shore signal. Who should learn which signal?",
            );
        }
        const signals = skill
            ? [skill]
            : target === "sable"
              ? ["beacon"]
              : target === "oren"
                ? ["shore-signal"]
                : ["beacon", "shore-signal"];
        if (
            signals.every(
                (signal) => play.goal_evidence?.[`teach-${signal}:${target}`],
            )
        ) {
            return clarify(
                `${target === "keepers" ? "The next watch" : personLabel[target]} already rehearsed that signal with you. Choose another pupil or skill.`,
            );
        }
        return goal("teach", target);
    }

    if (
        /\b(?:find|recover|look for|retrieve|locate|collect|fetch|get|bring|return|give|take|search|dig)\b/.test(
            phrase,
        )
    ) {
        if (/\b(?:brass key|oren's key|key back to oren)\b/.test(phrase)) {
            if (lastItemGift(play, "brass-key")?.recipient === "oren") {
                return clarify(
                    "Oren already has his brass key. What would you like to do with him at the pier?",
                );
            }
            return goal("recover", "brass-key");
        }
        if (
            /\b(?:tideglass|tide glass|(?:well|third stone) relic|relic(?: (?:under|in|at) the (?:dry )?well)?)\b/.test(
                phrase,
            ) ||
            /\b(?:from|in|under|inside) the (?:dry )?well\b/.test(phrase)
        ) {
            if (play.goal_evidence?.["recover-tideglass"]) {
                return clarify(
                    "You've already recovered the tideglass. What would you like to use it for?",
                );
            }
            return goal("recover", "tideglass");
        }
    }

    const crossing =
        /\b(?:across|passage|crossing|evacuat\w*|ferry (?:in|out|home|route)|inner channel|(?:off|out of) the (?:quay|pier|harbou?r)|(?:far|other) (?:side|landing)|(?:help|rescue) (?:the )?(?:ferry )?passengers)\b/.test(
            phrase,
        );
    if (
        crossing &&
        /\b(?:across|passage|crossing|evacuat\w*|bring|guide|route|find|lead|help|ask|escort|take|get)\b/.test(
            phrase,
        )
    ) {
        const passengers = named.filter(
            (person) =>
                new RegExp(
                    `\\b(?:get|carry|bring|lead|escort|take|ferry|evacuate|for) ${person}\\b(?!(?: to)? (?:get|help|take|carry|lead|bring)\\b)`,
                ).test(phrase) ||
                new RegExp(
                    `\\b${person} (?:safely )?(?:across|off the quay|on (?:the )?ferry)\\b`,
                ).test(phrase),
        );
        const group =
            /\b(?:people|everyone|passengers|families|crew|group|folks|all of us)\b/.test(
                phrase,
            );
        if (passengers.length > 1 && !group) {
            const selected = [...passengers, "people" as const].find(
                (person) => person === answer,
            );
            if (selected) return goal("passage", selected);
            return clarify("Who needs passage first?", [
                ...passengers,
                "people",
            ]);
        }
        return goal("passage", group ? "people" : (passengers[0] ?? "people"));
    }

    const relight =
        /\b(?:re-?light|light|ignite) (?:up )?(?:the )?(?:tower|beacon|lantern)\b|\b(?:restore|repair|fix|mend) (?:the )?(?:beacon|lens|(?:tower|lantern) light)\b/.test(
            phrase,
        );
    if (relight) {
        if (play.goal_evidence?.["lit-beacon"]) {
            return clarify(
                "The beacon is already lit. What else do you want to do at the tower?",
            );
        }
        return goal("tower", "beacon");
    }
    if (
        /\b(?:tower|beacon|lantern|lens|braces?|stair|watch post)\b/.test(
            phrase,
        ) &&
        /\b(?:repair|fix|restore|secure|make .* safe|reinforce|stabilize|re-?light|light|ignite|rebuild|mend|brace|prepare|keep .* safe|ready|open|clear|shore up)\b/.test(
            phrase,
        )
    ) {
        if (
            play.goal_evidence?.["secure-tower"] ||
            play.goal_evidence?.["secure-tower-with-ferry-line"]
        ) {
            return clarify(
                "The tower braces are secure. You could use the tower to guide a crossing or show a keeper the technique you learned.",
            );
        }
        return goal("tower", "tower");
    }

    if (
        /\b(?:ask|speak|talk|check|find out|learn|hear|consult)\b/.test(phrase)
    ) {
        const inquiryPeople: readonly InquiryPerson[] = knowsNell
            ? [...people, "nell"]
            : people;
        const namedContacts = inquiryPeople.filter((person) =>
            new RegExp(`\\b${person}\\b`).test(phrase),
        );
        const contacts = namedContacts.length ? namedContacts : inquiryPeople;
        const selected =
            contacts.find((person) => person === answer) ??
            (namedContacts.length === 1 ? namedContacts[0] : undefined);
        if (selected)
            return goal(
                "inquiry",
                selected,
                selected === "nell" ? words : text,
            );
        if (
            /^(?:ask|speak|talk|consult)\b/.test(phrase) ||
            namedContacts.length > 1
        ) {
            return clarify("Who would you like to speak to?", contacts);
        }
    }

    return clarify(
        "What do you want to change at Lantern Quay? Name the person, crossing, tower, tideglass, brass key, or signal you have in mind.",
    );
}

export function requestedSignal(
    phrase: string,
): "beacon" | "shore-signal" | undefined {
    if (/\b(?:beacon|tower signal|lens technique)\b/.test(phrase))
        return "beacon";
    if (
        /\b(?:shore signal|ferry signal|lamp code|two flashes|shutter signal)\b/.test(
            phrase,
        )
    )
        return "shore-signal";
    return undefined;
}
