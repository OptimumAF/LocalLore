import { lastItemGift } from "./adventure-inventory";
import type { Command } from "./host.generated";
import type { AdventureChoice, LanternAdventure } from "./lantern-adventure";
import { sameScope, type Json, type PlayView, type Receipt } from "./model";

export const skillPeople = {
    mira: { name: "Mira", location: "quay" },
    sable: { name: "Sable", location: "tower" },
    oren: { name: "Oren", location: "pier" },
    nell: { name: "Nell", location: "bellwake-isle" },
} as const;

export const skillAbilities = {
    steady: "Steady",
    beacon: "the beacon technique",
    "shore-signal": "the shore signal",
    soundings: "soundings",
    cartography: "chart reading",
} as const;

const actions = {
    ask: true,
    agree: true,
    demonstrate: true,
    practice: true,
    teach: true,
    attempt: true,
    apply: true,
} as const;

export type SkillPerson = keyof typeof skillPeople;
export type SkillAbility = keyof typeof skillAbilities;
export type SkillAction = keyof typeof actions;

const learnerReasons = {
    mira: "Mira wants to take her next watch without making someone else cover it.",
    sable: "Sable wants to take the high catwalk watch herself. The painted rail stops just where the boards begin to roll underfoot.",
    oren: "Oren wants to share more of the night work with the shore crew so a late boat can put in safely even when he's out on the water.",
    nell: "Nell keeps the Bellwake landing. She wants one more way to help a crew find its footing on the wet steps.",
} satisfies Record<SkillPerson, string>;

const initialAbilities: Record<SkillPerson, readonly SkillAbility[]> = {
    mira: ["steady", "beacon"],
    sable: [],
    oren: ["shore-signal"],
    nell: [],
};

const places = {
    quay: "Lantern Quay",
    tower: "the lantern tower",
    pier: "the ferry pier",
    "bellwake-isle": "Bellwake Isle",
};

type SkillWork = {
    location: keyof typeof places;
    label: string;
    objective: string;
    memory: string;
    note: string;
    inspectLead: string;
};

const work: Record<SkillAbility, SkillWork | undefined> = {
    steady: {
        location: "tower",
        label: "secure the guide rope on the tower catwalk",
        objective:
            "Secure the tower catwalk with a guide rope for the next watch.",
        memory: "A new guide rope runs along the high catwalk. The next watch has a handhold beyond the painted rail.",
        note: "Sable used Steady to run a guide rope and secure the tower brace for the next watch.",
        inspectLead:
            "Inspect the tower lens and the boards around it before Sable goes out.",
    },
    beacon: {
        location: "tower",
        label: "relight the tower beacon",
        objective: "Relight the tower beacon to give boats a fixed bearing.",
        memory: "The lit beacon cuts through the mist over the shoal. Boats can pick out the tower again.",
        note: "Sable worked the lens independently and relit the tower beacon for passing boats.",
        inspectLead:
            "Inspect the tower lens and check where its collar catches before Sable works on it.",
    },
    "shore-signal": {
        location: "pier",
        label: "guide the ferry through the inner channel",
        objective:
            "Show the ferry the inner channel with two low flashes from the pier.",
        memory: "The inner-channel lamp is ready at the rail. The shore crew can guide a boat in with two low flashes.",
        note: "Oren used the shore signal to guide an arriving ferry through the inner channel.",
        inspectLead:
            "Check the lamp code at the pier before Oren uses it on the ferry.",
    },
    soundings: {
        location: "bellwake-isle",
        label: "check Bellwake's mooring with her sounding line",
        objective:
            "Check the depth at Bellwake's mooring so crews know where they can tie up.",
        memory: "The new depth mark is cut beside Bellwake's mooring ring. An arriving crew can see which berth has enough water.",
        note: "Nell took soundings on her own, checked Bellwake's mooring and marked the berth with safe depth.",
        inspectLead:
            "Check the footing at Bellwake's landing so Nell can find the safe place to lower the line.",
    },
    cartography: undefined,
};

export const skillWorkLocation = (ability: SkillAbility) =>
    work[ability]?.location;

const hasFact = (play: PlayView, fact: string) =>
    Object.hasOwn(play.player.facts, fact);

const usedSkill = (play: PlayView, ability: SkillAbility) =>
    Boolean(play.goal_evidence?.[`skill-work:${ability}`]);

function workDone(play: PlayView, ability: SkillAbility) {
    const evidence = play.goal_evidence;
    if (usedSkill(play, ability)) return true;
    switch (ability) {
        case "steady":
            return Boolean(
                evidence?.["secure-tower"] ||
                evidence?.["secure-tower-with-ferry-line"],
            );
        case "beacon":
            return Boolean(evidence?.["lit-beacon"]);
        case "shore-signal":
            return Boolean(
                evidence?.["secure-pier-passage"] ||
                evidence?.["signaled-ferry"],
            );
        case "soundings":
            return Boolean(evidence?.["bellwake-mooring-cleared"]);
        case "cartography":
            return false;
    }
}

export const playerKnows = (play: PlayView, ability: SkillAbility) =>
    Boolean(
        (play.player.self_state as { abilities?: Record<string, number> })
            .abilities?.[ability],
    );

function skillId(action: SkillAction, npc: SkillPerson, ability: SkillAbility) {
    return `skill-${action}:${npc}:${ability}`;
}

export function npcKnows(
    play: PlayView,
    npc: SkillPerson,
    ability: SkillAbility,
) {
    const evidence = play.goal_evidence;
    return (
        initialAbilities[npc].includes(ability) ||
        (npc === "oren" &&
            ability === "soundings" &&
            Boolean(evidence?.["frontier-outfit"])) ||
        Boolean(evidence?.[skillId("attempt", npc, ability)]) ||
        Boolean(evidence?.[`teach-${ability}:${npc}`])
    );
}

function hasProof(play: PlayView, npc: SkillPerson, ability: SkillAbility) {
    switch (ability) {
        case "steady":
        case "soundings":
        case "cartography":
            return true;
        case "beacon":
            return (
                hasFact(play, "beacon-mark") ||
                lastItemGift(play, "potion")?.recipient === npc
            );
        case "shore-signal":
            return (
                hasFact(play, "shore-signals") ||
                lastItemGift(play, "brass-key")?.recipient === npc
            );
    }
}

function actionChoice(
    id: string,
    label: string,
    value: Command[],
    detail?: string,
): AdventureChoice {
    return { id, label, detail, intent: { kind: "actions", value } };
}

export function skillChoice(
    action: SkillAction,
    npc: SkillPerson,
    ability: SkillAbility,
): AdventureChoice {
    const { name } = skillPeople[npc];
    const skill = skillAbilities[ability];
    const labels = {
        ask:
            npc === "mira" && ability === "steady"
                ? "Ask Mira who might want to learn Steady"
                : `Ask ${name} about ${skill}`,
        agree: `Arrange a lesson in ${skill} with ${name}`,
        demonstrate: `Ask ${name} to demonstrate ${skill}`,
        practice: `Try ${skill} with ${name} watching`,
        teach: `Demonstrate ${skill} for ${name}`,
        attempt: `Let ${name} try ${skill} unaided`,
        apply: `Ask ${name} to ${work[ability]?.label ?? `put ${skill} to work`}`,
    };
    const id = skillId(action, npc, ability);
    return actionChoice(id, labels[action], [{ op: "goal_interaction", id }]);
}

export type SkillMoment = {
    action: SkillAction | "assist" | "defer";
    npc: SkillPerson;
    ability: SkillAbility;
    reason?: string;
};

export function skillMoment(id: string): SkillMoment | undefined {
    const [kind, person, skill, reason] = id.split(":");
    if (
        !kind.startsWith("skill-") ||
        !Object.hasOwn(skillPeople, person) ||
        !Object.hasOwn(skillAbilities, skill)
    )
        return undefined;
    const action = kind.slice("skill-".length);
    if (action === "assist" && (person !== "sable" || skill !== "steady"))
        return undefined;
    if (
        action !== "assist" &&
        action !== "defer" &&
        !Object.hasOwn(actions, action)
    )
        return undefined;
    return {
        action: action as SkillMoment["action"],
        npc: person as SkillPerson,
        ability: skill as SkillAbility,
        reason,
    };
}

export function isSkillDialogueChoice(id: string): boolean {
    const action = skillMoment(id)?.action;
    return (
        action === "ask" ||
        action === "agree" ||
        action === "demonstrate" ||
        action === "apply"
    );
}

export function completedSkillGoal(id: string) {
    const moment = skillMoment(id);
    if (!moment) return undefined;
    const family =
        moment.action === "practice"
            ? "learn"
            : moment.action === "attempt"
              ? "teach"
              : moment.action === "apply"
                ? "work"
                : undefined;
    return family
        ? { family, target: `${moment.npc}:${moment.ability}` }
        : undefined;
}

function acceptedMoment(outcome: Json): SkillMoment | undefined {
    return outcome &&
        typeof outcome === "object" &&
        !Array.isArray(outcome) &&
        outcome.effect === "goal_interacted" &&
        typeof outcome.id === "string"
        ? skillMoment(outcome.id)
        : undefined;
}

function noteFor({ action, npc, ability, reason }: SkillMoment): string {
    const { name } = skillPeople[npc];
    const skill = skillAbilities[ability];
    if (action === "defer") return reactionToSetback(npc, ability, reason).note;
    switch (action) {
        case "ask":
            return npc === "mira" && ability === "steady"
                ? "Mira pointed you toward Sable at the tower. Sable needs steady footing on the high catwalk."
                : `Spoke with ${name} about ${skill} and why it matters to their work.`;
        case "agree":
            return `${name} agreed to teach you ${skill}.`;
        case "demonstrate":
            return `Watched ${name} demonstrate ${skill}.`;
        case "practice":
            return `Practiced ${skill} with ${name} until you could do it yourself.`;
        case "teach":
            return `Demonstrated ${skill} for ${name} and gave them a way to try it alone.`;
        case "assist":
            return "Held the loose board while Sable practiced shifting her weight.";
        case "attempt":
            return `${name} tried ${skill} without your help and learned it.`;
        case "apply":
            return (
                work[ability]?.note ??
                `Asked ${name} about putting ${skill} to work.`
            );
    }
}

export function skillJournal(play: PlayView): LanternAdventure["journal"] {
    const journal: LanternAdventure["journal"] = [];
    for (const { request, events } of play.receipts) {
        if (request.scope.story !== play.scope.story) continue;
        for (const { sequence, scope, outcome } of events) {
            if (sequence > play.revision || !sameScope(scope, request.scope))
                continue;
            const moment = acceptedMoment(outcome);
            if (moment) journal.push({ sequence, text: noteFor(moment) });
        }
    }
    return journal;
}

function reactionToSetback(
    npc: SkillPerson,
    ability: SkillAbility,
    reason: string | undefined,
) {
    const { name } = skillPeople[npc];
    const skill = skillAbilities[ability];
    const job = work[ability];
    const next: Record<string, string> = {
        proof:
            ability === "beacon"
                ? "Find the three keeper's marks at the dry well, or give me a hand with this ankle so I can set up the practice lantern."
                : "I need the brass key back to open the lamp box. If you've already seen the two cuts on the tin, show me those instead.",
        teacher: `Ask someone who's used ${skill} to show you their method.`,
        agreement: "Decide with me what we're going to try first.",
        demonstration: "Watch me go through it once before you take a turn.",
        assent: "Tell me what you want to show me first. Let's see where I could use it.",
        qualification:
            ability === "beacon"
                ? "The collar kicks under load. Learn Steady so you can hold it when you get to the catch."
                : `Get the movement clear before you try ${skill} here.`,
        "learner-qualification":
            "I can follow the notches, but my grip lets go under load. Start with Steady so I can hold the collar.",
        "player-skill": `Show me when you can do ${skill} yourself. I'll have something I can see and repeat.`,
        "player-knows": `I've already seen that you can do ${skill}. Let's find a way to put it to work.`,
        prepared:
            "Walk me through the movement first. Then let me try it without your hand there.",
        "practice-first":
            "I can follow you while you do it. Let me try it once on my own before I help with the real work.",
        worksite: job
            ? `That work is at ${places[job.location]}. Find someone who can do ${skill} there.`
            : `I don't have a job here that needs ${skill}. We can still go over it together.`,
        inspect:
            job?.inspectLead ??
            "Look over the place before we try the real work.",
        "work-done":
            "That job is done. We can look for somewhere else to help.",
        "already-known": `I've worked with ${skill} before. See what we can do with it here, or pass it on to somebody who needs it.`,
    };
    const reply =
        (reason ? next[reason] : undefined) ??
        "Let's look at what we have here and choose a step we can actually take.";
    return {
        scene: `${name} says, "${reply}"`,
        note: `You paused while working on ${skill} with ${name}. ${reply}`,
    };
}

const technique = {
    steady: {
        demonstration:
            "One heel goes across the seam first. Only after the board takes the weight does the other foot leave the rail.",
        practice:
            "The board gives a little beneath your heel. You wait, shift your weight, and keep your hand open. On the return you make the turn without reaching for help.",
        attempt:
            "The first board rolls. Sable stills it with her heel, waits, and brings her weight over one foot at a time. On the return she leaves her hand clear of the railing. She knows how to hold her balance now.",
    },
    beacon: {
        demonstration:
            "The collar turns short, long, short. At the last catch, the hands hold steady while a single pulse passes through the lens.",
        practice:
            "You feel the final catch with your own thumb and put a pulse through the practice glass. You reset the collar and coax the light out again by yourself.",
        attempt:
            "Sable resets the collar herself. Her thumb stops on the third notch. The light in the practice glass comes up on her pulse, with your hands clear.",
    },
    "shore-signal": {
        demonstration:
            "The shutter stays low so the light can skim the water. There are two flashes with a deliberate gap between them.",
        practice:
            "Your first flash catches the rail. You lower the shutter until both flashes carry over the water and repeat the timing without a cue.",
        attempt:
            "The two flashes land on the water with enough space between them to count. This time the rhythm comes without a cue from you.",
    },
    soundings: {
        demonstration:
            "Lower the weighted line until it stops, then pinch it at the waterline. Read the depth from the knots and measure again beyond the next ring.",
        practice:
            "You lower the weight until the pull drops away, pinch the line, and count the knots. At the next ring the line reads one knot deeper. You check both readings without a prompt.",
        attempt:
            "At the first ring Nell lowers the weight until the pull drops away. She pinches the line at the surface, reads the knots and tries again beyond the next step. She writes both depths onto a piece of slate without a word from you.",
    },
    cartography: {
        demonstration:
            "A headland and a few depth marks go down in chalk. Turn the sketch until the headland points toward the real one, then trace a route past the shallow figures.",
        practice:
            "You line up the headland on the page with the shore and trace a route that keeps clear of the shallow marks. You explain where a boat can turn before it reaches the steps.",
    },
} as const;

const independentWork: Partial<Record<SkillAbility, string>> = {
    steady: "Sable takes a spare lamp and a length of rope. You stay by the landing as she tests each board and works her way past the painted rail. She loops the rope through the far ring and seats the loose brace. The next watch can cross the catwalk with a handhold.",
    beacon: "Sable takes the tower lens on her own. She seats the worn collar and waits for the catch before sending her pulse through. The beam crosses the shoal. A boat out in the mist answers with its bell.",
    "shore-signal":
        "Oren leans out at the low rail with the shore lamp. Two flashes go across the water, and one comes back from the ferry. It turns inside the shoal and comes in under its own sail.",
    soundings:
        "Nell takes the line down to Bellwake's mooring while you stay back on the steps. She checks beside each ring and finds the deeper berth herself. She marks the stone at that ring so the next crew can tell where to tie up.",
};

function learnerReason(npc: SkillPerson, ability: SkillAbility): string {
    const { name } = skillPeople[npc];
    if (ability === "soundings")
        return npc === "nell"
            ? "Nell knows which landing stone will hold a boot. She wants to tell which ring a crew can reach without grounding its boat."
            : `${name} wants to read a sounding line and judge how much water a boat has under it.`;
    if (ability === "cartography")
        return `${name} wants to read the marks that distinguish a deep approach from a shallow one on a chart.`;
    return learnerReasons[npc];
}

function sceneFor(moment: SkillMoment): string {
    const { action, npc, ability, reason } = moment;
    const { name } = skillPeople[npc];
    const skill = skillAbilities[ability];
    const method = technique[ability];
    switch (action) {
        case "ask":
            if (npc === "mira" && ability === "steady")
                return 'Mira looks up at the painted rail below the tower lantern. "Ask Sable about her catwalk shift. The planks past the rail roll underfoot. She wants to get a guide rope out there, and your Steady footing could help her learn to cross it."';
            if (npc === "sable" && ability === "steady")
                return 'Sable points to a bare ring at the end of the catwalk. "I can keep a lamp burning at this window. Beyond the rail I brace against the boards, and the lamp leans with me. I want to carry a spare out there and put up a guide rope before the next watch. Will you show me where to put my weight?"';
            if (npc === "sable" && ability === "beacon")
                return 'Sable rests her spare lamp on the sill. "I can tend this one. I lose the catch on the main lens once the wind gets up. A boat beyond the shoal needs a light that can hold through the gusts. Can we work the catch here first?"';
            if (npc === "mira" && ability === "beacon")
                return 'Mira pulls the practice lantern across the bench. "I can show you where the last notch catches. Bring me the keeper’s marks from the dry well, or help with this ankle so I can sit close enough to work the collar."';
            if (npc === "oren" && ability === "shore-signal")
                return 'Oren watches the ferry disappear behind the shoal. "This lamp is the call she can still see. Bring me the brass key or show me the code on the tin so we can go over it together. Once we check the code, I can signal her in myself if you need me on the rail."';
            if (npc === "oren" && ability === "soundings")
                return 'Oren runs a knot between his fingers. "The line tells you where a hull can go. Once you can read the knots here, you can show a landing keeper how to check the water by their mooring."';
            return `${learnerReason(npc, ability)} ${name} clears a space where you can talk through it.`;
        case "agree":
            return `${name} clears a place beside you. "I'll show you the part that matters. Then you can try ${skill} with me here to watch."`;
        case "demonstrate":
            return `${name} takes the first turn and lets you watch from close by. ${method.demonstration}`;
        case "practice":
            return `${method.practice} ${name} nods. "That one was yours."`;
        case "teach":
            return `${learnerReason(npc, ability)} You take the first turn while ${name} watches. ${method.demonstration} Then you give ${name} room to try it alone.`;
        case "assist":
            return 'You press the loose board still as Sable tries the step again. She takes her weight over the seam and returns to the rail. She looks down at your hand. "Let me try it with the board loose this time."';
        case "attempt":
            if (ability === "cartography")
                return `${name} lines up the headland on the sketch with the real one and traces a route outside the shallow figures. You keep your finger off the page as ${name} talks through where the boat will turn.`;
            if (
                (npc === "sable" &&
                    (ability === "steady" || ability === "beacon")) ||
                (npc === "nell" && ability === "soundings") ||
                ability === "shore-signal"
            )
                return technique[ability].attempt;
            return `${name} tries ${skill} while you keep your hands clear. ${method.demonstration} ${name} resets and does it correctly a second time.`;
        case "apply":
            return (
                independentWork[ability] ??
                `${name} considers where ${skill} could help.`
            );
        case "defer":
            return reactionToSetback(npc, ability, reason).scene;
    }
}

function receiptSkillMoment(
    play: PlayView,
    receipt = play.receipts.at(-1),
): SkillMoment | undefined {
    if (!receipt || receipt.request.scope.story !== play.scope.story)
        return undefined;
    for (const { sequence, scope, outcome } of [...receipt.events].reverse()) {
        if (
            sequence > play.revision ||
            !sameScope(scope, receipt.request.scope)
        )
            continue;
        if (
            outcome &&
            typeof outcome === "object" &&
            !Array.isArray(outcome) &&
            outcome.effect === "moved" &&
            outcome.actor === play.player.observer
        )
            return undefined;
        const moment = acceptedMoment(outcome);
        if (moment) return moment;
    }
    return undefined;
}

export function projectSkillScene(play: PlayView, receipt: Receipt) {
    const moment = receiptSkillMoment(play, receipt);
    if (!moment) return undefined;
    return { text: sceneFor(moment), speaker: skillPeople[moment.npc].name };
}

type SkillGoal = {
    family: "learn" | "teach" | "work";
    npc: SkillPerson;
    ability: SkillAbility;
};

function skillGoal(play: PlayView): SkillGoal | undefined {
    const family: string | undefined = play.goal?.family;
    if (family !== "learn" && family !== "teach" && family !== "work")
        return undefined;
    const [npc, ability] = play.goal?.target.split(":") ?? [];
    if (
        !Object.hasOwn(skillPeople, npc) ||
        !Object.hasOwn(skillAbilities, ability)
    )
        return undefined;
    return {
        family,
        npc: npc as SkillPerson,
        ability: ability as SkillAbility,
    };
}

export interface SkillWorld {
    scene?: string;
    setting?: string;
    memory?: string;
    objective?: string;
    openObjective?: string;
    lead?: string;
    goalLead?: string;
    choices: AdventureChoice[];
}

function workInspected(play: PlayView, ability: SkillAbility): boolean {
    if (ability === "soundings")
        return Boolean(
            play.goal_evidence?.["inspect-bellwake-landing"] ||
            play.goal_evidence?.["survey-inspect-landing"],
        );
    return hasFact(
        play,
        ability === "shore-signal" ? "shore-signals" : "tower-lens",
    );
}

function inspectChoice(ability: SkillAbility): AdventureChoice {
    if (ability === "soundings")
        return actionChoice(
            "inspect-bellwake-landing",
            "Check the footing at Bellwake's mooring",
            [{ op: "goal_interaction", id: "inspect-bellwake-landing" }],
        );
    const shore = ability === "shore-signal";
    return actionChoice(
        shore ? "inspect-signals" : "inspect-lens",
        shore ? "Read the shore lamp code" : "Examine the tower lens",
        [{ op: "discover", fact: shore ? "shore-signals" : "tower-lens" }],
    );
}

function proofChoice(play: PlayView, npc: SkillPerson, ability: SkillAbility) {
    const item = ability === "beacon" ? "potion" : "brass-key";
    const held = play.inventory[item];
    if (
        held &&
        typeof held === "object" &&
        !Array.isArray(held) &&
        held.owner === play.player.observer &&
        typeof held.quantity === "number" &&
        held.quantity > 0
    ) {
        return actionChoice(
            ability === "beacon" ? "give-potion" : "return-key",
            ability === "beacon"
                ? "Give Mira the last potion"
                : "Return Oren's brass key",
            [{ op: "give", item, quantity: 1, to: npc }],
        );
    }
    return undefined;
}

function nextLead(play: PlayView, goal: SkillGoal, local: boolean): string {
    const { npc, ability, family } = goal;
    const { name, location } = skillPeople[npc];
    const skill = skillAbilities[ability];
    const job = work[ability];
    const hasStep = (action: SkillAction) =>
        Boolean(play.goal_evidence?.[skillId(action, npc, ability)]);
    if (play.goal?.status === "completed") {
        if (family === "learn" && ability === "shore-signal")
            return workDone(play, "shore-signal")
                ? "Take the sounding line with Oren to prepare for Bellwake, or find someone who wants to learn the shutter timing."
                : "Inspect the lamp code and ask Oren to use the signal on an arriving ferry, or take the sounding line with him to prepare for Bellwake.";
        if (family === "learn" && ability === "soundings")
            return "At Bellwake, ask Nell how she checks the water beside the mooring rings.";
        if (ability === "cartography")
            return "Ask a landing keeper or watchkeeper where they would use what you read from the chart.";
        if (
            family === "learn" &&
            ability === "beacon" &&
            !npcKnows(play, "sable", "beacon")
        )
            return npcKnows(play, "sable", "steady")
                ? "Sable has steady footing now. Ask her at the tower whether she wants to practice with the beacon collar."
                : "Sable wants steady footing and a way to work the beacon at the tower. Ask her what she needs for the next watch.";
        if (family === "teach" && job && !workDone(play, ability))
            return location === job.location
                ? `${name} can ${job.label}. ${workInspected(play, ability) ? `Leave the next turn to ${name}.` : job.inspectLead}`
                : `You can look for a job that uses ${skill} where ${name} works. Mira also has a lead about Bellwake Isle.`;
        if (family === "work" && ability === "soundings")
            return "The safe berth makes it easier for Nell to receive supplies. Ask her about arranging a supply run.";
        return "Ask Mira about Bellwake Isle at Lantern Quay, or decide what you want to tackle here.";
    }
    if (
        family === "learn" &&
        ability === "beacon" &&
        play.player.self_state.location === "dry-well" &&
        !hasFact(play, "beacon-mark")
    )
        return "Look along the well lining for the three marks Mira can use to set up the lesson.";
    if (!local)
        return `Find ${name} at ${places[location]} to work on ${skill}.`;
    if (family === "learn") {
        if (!hasStep("agree")) {
            if (!hasStep("ask") && !hasProof(play, npc, ability))
                return `Ask ${name} how ${skill} is used here.`;
            if (!hasProof(play, npc, ability))
                return ability === "beacon"
                    ? "Read the keeper's marks at the dry well, or help Mira with her ankle before asking for the lesson."
                    : "Return Oren's brass key or read the shore lamp code, then arrange the lesson.";
            return `Arrange a lesson with ${name}.`;
        }
        if (!hasStep("demonstrate"))
            return `Watch ${name} do a full demonstration.`;
        return `Try ${skill} while ${name} watches.`;
    }
    if (!npcKnows(play, npc, ability)) {
        if (
            !hasStep("ask") &&
            (playerKnows(play, ability) || location === job?.location)
        )
            return `Ask ${name} what ${skill} would let them do here.`;
        if (!playerKnows(play, ability)) {
            if (ability === "beacon")
                return "Learn the beacon technique from Mira at Lantern Quay before showing it to someone else.";
            if (ability === "shore-signal")
                return "Learn the shore signal from Oren at the ferry pier before showing it to someone else.";
            if (ability === "soundings")
                return "Take a sounding with Oren at the ferry pier before you show anyone how to read the line.";
            if (ability === "cartography")
                return "Survey Bellwake and turn your landing notes and soundings into a chart. Then you can show someone how to read it.";
            return "Ask Mira at Lantern Quay to show you Steady.";
        }
        if (ability === "beacon" && !npcKnows(play, npc, "steady"))
            return `Show ${name} Steady first, then let them try it unaided. The beacon collar takes a steady grip.`;
        if (!hasStep("teach"))
            return `Give ${name} a demonstration of ${skill} they can repeat.`;
        return `Let ${name} try ${skill} without your help.`;
    }
    if (!job)
        return `${name} can use what you practiced when they have a chart to read.`;
    if (location !== job.location)
        return `The work is at ${places[job.location]}. Look for someone who can use ${skill} there.`;
    if (ability === "beacon" && !npcKnows(play, npc, "steady"))
        return `${name} knows the beacon technique. Teach them Steady so they can hold the collar under load.`;
    return workInspected(play, ability)
        ? `Ask ${name} to ${job.label}.`
        : job.inspectLead;
}

function objectiveFor(goal: SkillGoal): string {
    const name = skillPeople[goal.npc].name;
    const skill = skillAbilities[goal.ability];
    if (goal.family === "learn")
        return `Learn ${skill} from ${name}, then do it yourself under their eye.`;
    if (goal.family === "teach")
        return `Demonstrate ${goal.ability === "steady" ? "steady footing" : skill} for ${name}, then give ${goal.npc === "oren" ? "him" : "her"} room to try it.`;
    return (
        work[goal.ability]?.objective ?? `Find a use for ${skill} with ${name}.`
    );
}

export function projectSkillWorld(play: PlayView): SkillWorld {
    const evidence = play.goal_evidence;
    if (!evidence) return { choices: [] };
    const at = play.player.self_state.location;
    const goal = skillGoal(play);
    const latest = receiptSkillMoment(play);
    const choices: AdventureChoice[] = [];
    if (
        at === "dry-well" &&
        goal?.ability === "beacon" &&
        !hasFact(play, "beacon-mark")
    )
        choices.push(
            actionChoice("inspect-mark", "Inspect the keeper's repair mark", [
                { op: "discover", fact: "beacon-mark" },
            ]),
        );
    const npc = (Object.keys(skillPeople) as SkillPerson[]).find(
        (person) => skillPeople[person].location === at,
    );
    const localGoal = goal?.npc === npc ? goal : undefined;
    const goalsOpen = play.goal?.status !== "active";
    const offer = (
        action: SkillAction,
        person: SkillPerson,
        ability: SkillAbility,
    ) => choices.push(skillChoice(action, person, ability));
    if (npc) {
        for (const ability of Object.keys(skillAbilities) as SkillAbility[]) {
            const known = npcKnows(play, npc, ability);
            const qualified =
                ability !== "beacon" || npcKnows(play, npc, "steady");
            const picked = localGoal?.ability === ability;
            const hasStep = (action: SkillAction) =>
                Boolean(evidence[skillId(action, npc, ability)]);
            const canLearn = known && qualified && !playerKnows(play, ability);
            const canTeach = !known && playerKnows(play, ability);
            const atWorksite = at === work[ability]?.location;
            const canWork = atWorksite && !workDone(play, ability);
            const referral = npc === "mira" && ability === "steady";
            if (
                !hasStep("ask") &&
                ((picked && atWorksite) ||
                    canLearn ||
                    canTeach ||
                    referral ||
                    (known && canWork))
            )
                offer("ask", npc, ability);

            if (canLearn) {
                if (hasStep("demonstrate")) offer("practice", npc, ability);
                else if (hasStep("agree")) offer("demonstrate", npc, ability);
                else if (hasProof(play, npc, ability) || hasStep("ask"))
                    offer("agree", npc, ability);
                if (!hasProof(play, npc, ability)) {
                    const proof = proofChoice(play, npc, ability);
                    if (proof) choices.push(proof);
                }
            }

            if (canTeach && hasStep("ask")) {
                if (hasStep("teach")) offer("attempt", npc, ability);
                else if (qualified) offer("teach", npc, ability);
            }

            if (canWork && (known || hasStep("teach") || picked)) {
                const inspected = workInspected(play, ability);
                const surveyChecksLanding =
                    ability === "soundings" &&
                    play.goal?.family === "survey" &&
                    play.goal.status === "active";
                if (!inspected && !surveyChecksLanding)
                    choices.push(inspectChoice(ability));
                else if (inspected && known && qualified)
                    offer("apply", npc, ability);
            }
        }
    }

    const miraReferral = Boolean(evidence[skillId("ask", "mira", "steady")]);
    const sableSteady = npcKnows(play, "sable", "steady");
    const pairedGoal = goal && play.goal?.status !== "abandoned";
    const lead = goalsOpen
        ? usedSkill(play, "steady")
            ? "The catwalk is safe. Ask Mira about Bellwake Isle if you want to find new work beyond the tower."
            : sableSteady && !workDone(play, "steady")
              ? "Sable can cross the catwalk now. Inspect the lens at the tower and ask her to secure the guide rope for the next watch."
              : miraReferral && !sableSteady
                ? "Find Sable at the lantern tower. She wants to cross the high catwalk with steady footing so she can carry a guide rope out to the far ring."
                : undefined
        : undefined;
    const memory = (Object.keys(work) as SkillAbility[])
        .filter(
            (ability) =>
                work[ability]?.location === at && usedSkill(play, ability),
        )
        .filter(
            (ability) =>
                latest?.action !== "apply" || latest.ability !== ability,
        )
        .map((ability) => work[ability]?.memory)
        .join("\n\n");
    const lit = usedSkill(play, "beacon");
    const guided = usedSkill(play, "shore-signal");
    const setting =
        at === "quay" && lit
            ? "Mira watches the tower beam cut through the fog over the breakwater."
            : at === "quay" && guided
              ? "Mira has moved her bench to make room for people coming up from the ferry."
              : at === "tower" && (lit || usedSkill(play, "steady"))
                ? "Sable stands by the seaward opening. The tower stair has gone quiet between gusts."
                : at === "pier" && guided
                  ? "Oren coils a dry line as the last passengers make their way off the ferry."
                  : undefined;
    return {
        scene: latest && sceneFor(latest),
        setting,
        memory: memory || undefined,
        objective: pairedGoal ? objectiveFor(goal) : undefined,
        openObjective: guided
            ? "Choose what else you want to do around Lantern Quay."
            : undefined,
        lead,
        goalLead: pairedGoal
            ? nextLead(play, goal, Boolean(localGoal))
            : undefined,
        choices,
    };
}
