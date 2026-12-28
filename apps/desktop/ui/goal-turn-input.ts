import { matchingAdventureChoices } from "./adventure-input";
import type { Controller } from "./controller";
import { mentionsFieldSite, recognizeFieldPlace } from "./field-places";
import { resolveFrontierTurn } from "./frontier-input";
import {
    resolveDiscussionQuestion,
    resolveGoalConversation,
} from "./goal-conversation";
import {
    isGoalDialogueChoice,
    matchingGoalChoices,
    type GoalWorld,
} from "./goal-world";
import type { AdventureChoice } from "./lantern-adventure";
import type { Command } from "./host.generated";
import { sameScope, structural, type Intent, type PlayView } from "./model";
import {
    actionRefusal,
    investigation,
    investigationRefusal,
    mixedInspectionIds,
    movementChoices,
    movementRefusal,
    speechClause,
    spokenTurn,
    travelDestination,
    turnClausePairs,
    turnPhrase,
} from "./natural-turn";
import {
    resolveMixedLanternTurn,
    resolveSkillTurn,
    type SkillAnswers,
    type SkillQuestion,
} from "./skill-input";
import { nellInquiryIntent, resolveSkillMemory } from "./skill-memory";

export type TurnKind = "action" | "dialogue";

type TurnResolution =
    | { intent: Intent; confirmation?: AdventureChoice[] }
    | {
          message: string;
          choices?: AdventureChoice[];
          skillQuestion?: SkillQuestion;
      };

const maxTextBytes = 2048;
const characterAddress =
    /^(?:[\u201c"]?(mira|sable|oren|nell)\s*[,!:?\u2014]|(?:ask|tell|say to|(?:talk|speak) (?:to|with)) (mira|sable|oren|nell)\b)/i;

export function inputTooLong(text: string): boolean {
    return new TextEncoder().encode(text).length > maxTextBytes;
}

function matchingChoices(
    phrase: string,
    eligible: readonly AdventureChoice[],
    kind: TurnKind,
): AdventureChoice[] {
    const destination =
        kind === "action" ? travelDestination(phrase) : undefined;
    if (destination) return movementChoices(eligible, destination);
    const examine = kind === "action" ? investigation(phrase) : undefined;
    return Array.from(
        new Map(
            [
                ...matchingGoalChoices(phrase, eligible),
                ...matchingAdventureChoices(phrase, eligible),
                ...eligible.filter(({ id }) =>
                    examine?.ids.some((option) => option === id),
                ),
            ].map((choice) => [choice.id, choice]),
        ).values(),
    );
}

function writtenPhysicalAction(
    command: Command,
    text: string,
): Command | undefined {
    let id: string | undefined;
    switch (command.op) {
        case "give":
            if (command.quantity !== 1) break;
            if (command.item === "potion" && command.to === "mira")
                id = "written-give-potion";
            if (command.item === "brass-key" && command.to === "oren")
                id = "written-return-key";
            break;
        case "consume":
            if (command.item === "potion") id = "written-drink-potion";
            break;
        case "discover":
            if (
                ["beacon-mark", "tower-lens", "shore-signals"].includes(
                    command.fact,
                )
            )
                id = `written-inspect:${command.fact}`;
            break;
        case "goal_interaction":
            if (mixedInspectionIds.has(command.id)) id = command.id;
            break;
    }
    return id ? { op: "goal_interaction", id, text } : undefined;
}

const physicalOpening =
    /^(?:go|walk|head|move|travel|return|climb|cross|visit|approach|fly|teleport|give|hand|offer|pass|drink|take|consume|swallow|use|inspect|examine|investigate|check|read|study|search|look|wait|pick up|lift|open|close|hold|steady|brace)\b/;
const listenerAliases: Record<string, string> = {
    "tower keeper": "sable",
    "lighthouse keeper": "sable",
    "quay keeper": "mira",
    "ferry keeper": "oren",
    "island keeper": "nell",
};

function resolveActionAndSpeech(
    original: string,
    world: Pick<GoalWorld, "people" | "choices">,
    play: PlayView,
): TurnResolution | undefined {
    for (const [first, second] of turnClausePairs(original)) {
        for (const [action, utterance, actionFirst] of [
            [first, second, true],
            [second, first, false],
        ] as const) {
            const speech = speechClause(utterance);
            if (!speech) continue;
            const phrase = turnPhrase(action);
            if (spokenTurn(action, phrase)) continue;
            const choices = matchingChoices(phrase, world.choices, "action");
            if (!choices.length && !physicalOpening.test(phrase)) continue;
            if (choices.length > 1)
                return {
                    message:
                        "Which action do you want to take while you speak? Name the object or the action you mean.",
                };

            const [choice] = choices;
            const commands =
                choice?.intent.kind === "actions" ? choice.intent.value : [];
            if (
                commands.some(({ op }) => op === "move") ||
                travelDestination(phrase)
            )
                return {
                    message:
                        "Where do you want to say that? Speak here first or travel to the person you want to reach.",
                };
            const actionCommand =
                commands.length === 1 &&
                writtenPhysicalAction(commands[0], original);
            if (!actionCommand) {
                const refusal = actionRefusal(phrase, play, world.people);
                return {
                    message:
                        refusal ??
                        "What action do you want to take here while you speak? Name an object you can reach.",
                };
            }

            const listener = speech.listener?.replace(/^the /, "");
            const implied =
                !listener ||
                /^(?:her|him|them|you|(?:my )?apprentice)$/.test(listener);
            const people = world.people.map((name) => name.toLowerCase());
            const audience = implied
                ? people.length === 1
                    ? people[0]
                    : undefined
                : (listenerAliases[listener] ?? listener);
            if (speech.conflict || !audience || !people.includes(audience)) {
                return {
                    message: people.length
                        ? `Who can hear you here? Name ${world.people.join(" or ")} if you want to speak while you act.`
                        : "Who do you want to hear you? You're alone here.",
                };
            }
            if (
                !speech.text ||
                (!speech.quoted && /^about\b/i.test(speech.text))
            )
                return {
                    message: `What do you say to ${world.people[people.indexOf(audience)]}?`,
                };

            const said: Command = {
                op: "say",
                audience: [audience],
                text: speech.text,
            };
            return {
                intent: {
                    kind: "actions",
                    value: actionFirst
                        ? [actionCommand, said]
                        : [said, actionCommand],
                },
            };
        }
    }
    return undefined;
}

export function resolveGoalTurn(
    original: string,
    selectedKind: TurnKind,
    world: Pick<GoalWorld, "people" | "choices"> &
        Partial<Pick<GoalWorld, "goal">>,
    play: PlayView,
    modelLoaded: boolean,
    skillAnswers?: SkillAnswers,
): TurnResolution {
    const text = original.trim();
    const discussion = resolveDiscussionQuestion(text, play, world.people);
    if (discussion) return discussion;
    const mixed =
        resolveMixedLanternTurn(original, play, world.people) ??
        resolveActionAndSpeech(original, world, play);
    if (mixed) return mixed;
    const last = play.receipts.at(-1);
    const asked = last?.play?.narration?.speaker;
    const previous = last?.request.intent;
    if (
        modelLoaded &&
        asked &&
        last?.play?.policy === "returning-lead-question-v1" &&
        previous?.kind === "dialogue" &&
        last.events.at(-1)?.sequence === play.revision &&
        world.people.length === 1 &&
        world.people[0].toLowerCase() === asked &&
        /^i (?:draw|sketch|trace|illustrate) /i.test(previous.value.text) &&
        /^(?:the|that|it|this) [^?!;."“\n]+\.?$/i.test(text) &&
        !/\b(?:and|then|now) (?:i|we)\b/i.test(text)
    ) {
        return {
            intent: { kind: "dialogue", value: { text, audience: [asked] } },
        };
    }
    // A sketch needn't be an answer to an NPC prompt. Only offer it
    // to the sole listener here. The host separates an ambiguous draw
    // from an illustration and scopes recall to this pair's receipts.
    if (modelLoaded && world.people.length === 1) {
        const witness = world.people[0].toLowerCase();
        const picture =
            /^i (?:draw|sketch|trace|illustrate) [^?!;."“\n]+\.?$/i.test(
                text,
            ) &&
            !/\b(?:and|then|while|unless|if|not|never)\b/i.test(text) &&
            (!/^i trace /i.test(text) ||
                /\b(?:on|onto|in) /i.test(text) ||
                asked === witness) &&
            Array.from(text.matchAll(/\bfor (\w+)/gi)).every(
                (match) => match[1].toLowerCase() === witness,
            );
        const recall =
            /^(?:\w+, )?what did i (?:show|draw|sketch|trace|illustrate)(?: (?:you|here|earlier|before|again))*\?$/i.test(
                text,
            ) &&
            (!text.includes(",") ||
                text.split(",")[0].toLowerCase() === witness);
        // Keep sightlines about this spot with the sole listener. A question
        // about a specific object or destination still uses normal resolution.
        const view =
            /^(?:([\w-]+),\s*)?what (?:(?:can|do) you (?:see|notice)|is visible)(?: here| around you| (?:at|from) (?:the )?([\w -]+))?\?$/i.exec(
                text,
            );
        const place = view?.[2]?.toLowerCase().replaceAll(" ", "-");
        const localView =
            view &&
            (!view[1] || view[1].toLowerCase() === witness) &&
            (!place ||
                place === "here" ||
                place === play.player.self_state.location);
        if (picture || recall || localView)
            return {
                intent: {
                    kind: "dialogue",
                    value: { text, audience: [witness] },
                },
            };
    }
    if (
        last?.play?.policy === "returning-lead-question-v1" &&
        asked &&
        last.events.at(-1)?.sequence === play.revision &&
        world.people.length === 1 &&
        world.people[0].toLowerCase() === asked &&
        /^i (?:saw|found|counted|noticed|heard|read|felt|checked)\b/i.test(
            text,
        ) &&
        !/[?;]|\b(?:then i|and i|but i|while i|now i)\b/i.test(text) &&
        !/[.]\s+(?:i|we|you|[a-z]+,? (?:i|please))\b/i.test(text)
    )
        return {
            intent: { kind: "dialogue", value: { text, audience: [asked] } },
        };
    const phrase = turnPhrase(text);
    const kind =
        selectedKind === "dialogue" || spokenTurn(text, phrase)
            ? "dialogue"
            : "action";
    const address = kind === "dialogue" ? characterAddress.exec(phrase) : null;
    const listener = address?.[1] ?? address?.[2];
    const nellInquiry =
        world.goal?.status === "active" &&
        world.goal.family === "inquiry" &&
        world.goal.target === "nell" &&
        world.people.includes("Nell");
    const isQuestion =
        /\?\s*["\u201d]?$/.test(text) ||
        /^ask\b/.test(phrase) ||
        /^(?:who|what|where|when|why|how|which|is|are|do|does|did|can|could|would|will|have|were|remember)\b/.test(
            phrase.slice(address?.[0].length ?? 0).trim(),
        );
    const memory = resolveSkillMemory(original, play, world.people, kind);
    if (memory) {
        if (
            nellInquiry &&
            isQuestion &&
            "intent" in memory &&
            memory.intent.kind === "dialogue" &&
            memory.intent.value.audience.length === 1 &&
            memory.intent.value.audience[0] === "nell"
        ) {
            return { intent: nellInquiryIntent(memory.intent.value.text) };
        }
        return memory;
    }
    if (
        nellInquiry &&
        isQuestion &&
        kind === "dialogue" &&
        (listener === "nell" || (!listener && world.people.length === 1))
    ) {
        return { intent: nellInquiryIntent(text) };
    }
    const skill = resolveSkillTurn(
        original,
        phrase,
        play,
        world.people,
        false,
        skillAnswers,
    );
    if (skill) return skill;
    const field = recognizeFieldPlace(original, play, kind);
    if (field) return field;
    if (kind === "dialogue" && mentionsFieldSite(play, original)) {
        const speaker = listener;
        const inquiry = world.choices.find(({ id }) =>
            id === "frontier-lead"
                ? !speaker || speaker === "mira"
                : (id === "frontier-practice" || id === "frontier-outfit") &&
                  (!speaker || speaker === "oren"),
        );
        if (inquiry) return { intent: inquiry.intent };
    }
    const frontier = resolveFrontierTurn(original, phrase, kind, world, play);
    if (frontier) return frontier;

    const people = world.people;
    const audience = listener
        ? people.find(
              (person) => person.toLowerCase() === listener.toLowerCase(),
          )
        : people.length === 1
          ? people[0]
          : undefined;

    if (kind === "dialogue" && people.length === 0) {
        return { message: "Your words go unanswered. You're alone here." };
    }
    if (listener && !audience) {
        return {
            message: `You look for ${listener[0].toUpperCase()}${listener.slice(1).toLowerCase()}, but only ${people.join(" and ")} can hear you here.`,
        };
    }

    const eligible =
        kind === "dialogue"
            ? world.choices.filter(
                  (choice) =>
                      choice.intent.kind === "dialogue" ||
                      (choice.intent.kind === "actions" &&
                          choice.intent.value.every(
                              (command) => command.op === "say",
                          )) ||
                      isGoalDialogueChoice(choice),
              )
            : world.choices;

    const destination =
        kind === "action" ? travelDestination(phrase) : undefined;
    const examine = kind === "action" ? investigation(phrase) : undefined;
    const matches = matchingChoices(phrase, eligible, kind);
    if (examine && text.includes("?"))
        return { message: "Are you ready to examine it, or just asking?" };
    if (matches.length > 1) {
        return { message: "Which of these did you mean?", choices: matches };
    }

    const conversation =
        kind === "dialogue"
            ? resolveGoalConversation(text, play, people, kind)
            : null;
    if (conversation && "message" in conversation) return conversation;
    const grounded = conversation?.intent ?? matches[0]?.intent;
    const freeText = {
        kind: "free_text",
        value: { kind, text: original },
    } as const;
    if (grounded) {
        if (modelLoaded && conversation?.modelEligible && !matches.length)
            return {
                intent: freeText,
                confirmation: [
                    {
                        id: "confirm-question",
                        label: audience
                            ? `Ask ${audience} using built-in dialogue`
                            : "Use built-in dialogue",
                        intent: grounded,
                    },
                ],
            };
        if (
            examine &&
            grounded.kind === "actions" &&
            grounded.value.length === 1 &&
            matches[0] &&
            examine.ids.some((id) => id === matches[0].id)
        ) {
            const written = writtenPhysicalAction(grounded.value[0], original);
            if (written)
                return { intent: { kind: "actions", value: [written] } };
        }
        return { intent: grounded };
    }
    if (destination) {
        return movementRefusal(
            destination,
            play.player.self_state.location,
            eligible,
        );
    }
    if (kind === "action") {
        const refusal = actionRefusal(phrase, play, people);
        if (refusal) return { message: refusal };
        if (examine)
            return {
                message: investigationRefusal(examine, play),
            };
    }
    if (modelLoaded) return { intent: freeText };
    if (kind === "dialogue") {
        return audience
            ? {
                  intent: {
                      kind: "dialogue",
                      value: { audience: [audience.toLowerCase()], text },
                  },
              }
            : {
                  message:
                      "Who here are you speaking to? Start with their name.",
              };
    }
    return {
        message: people.length
            ? `${people.join(" and ")} watch${people.length === 1 ? "es" : ""} you pause. What do you want to try here? Name a place, person, or object you can reach.`
            : "You pause and look around. What do you want to examine or where do you want to go?",
    };
}

export async function submitGoalTurn(
    controller: Controller,
    play: PlayView,
    intent: Intent,
): Promise<boolean> {
    const before = controller.get();
    if (
        before.pending ||
        !before.play ||
        !sameScope(before.play.scope, play.scope) ||
        before.play.revision !== play.revision
    )
        return false;

    await controller.submitAdventure(intent, play);
    const after = controller.get().play;
    const accepted = after?.receipts[play.receipts.length];
    return (
        !!after &&
        sameScope(after.scope, play.scope) &&
        accepted?.request.expected_revision === play.revision &&
        sameScope(accepted.request.scope, play.scope) &&
        structural(accepted.request.intent) === structural(intent)
    );
}
