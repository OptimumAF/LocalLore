import type { Command } from "./host.generated";
import { projectFieldPlaces } from "./field-places";
import { frontierBeat, isFrontierBeat } from "./frontier-beats";
import {
    bellwakeLocation,
    hasFrontierLead,
    isFrontierGoal,
    projectFrontierWorld,
} from "./frontier-world";
import { projectGoalConversation } from "./goal-conversation";
import {
    isLanternQuayLocation,
    type AdventureChoice,
    type LanternAdventure,
    type LanternQuayLocation,
} from "./lantern-adventure";
import type { PlayView, PlayerGoal } from "./model";
import {
    ferryLineAtOren,
    lastItemGift,
    normalizeGoalWords,
    personLabel,
    requestedSignal,
    type QuayPerson,
} from "./goal-world-intent";
import { goalBeats, sceneForBeat, type GoalBeatId } from "./goal-world-scenes";
import { nellInquiryIntent, projectSkillMemory } from "./skill-memory";
import {
    isSkillDialogueChoice,
    projectSkillWorld,
    skillJournal,
} from "./skill-world";

export { resolvePlayerGoal, type GoalResolution } from "./goal-world-intent";

type Location = LanternQuayLocation;
type Signal = "beacon" | "shore-signal";

export interface GoalWorld {
    goal: PlayerGoal;
    location: string;
    people: string[];
    scene: string;
    objective: string;
    lead: string;
    choices: AdventureChoice[];
    journal: LanternAdventure["journal"];
}

const locations = {
    quay: {
        label: "Return to Lantern Quay",
        neighbors: ["pier", "tower", "dry-well"],
        aliases:
            /^(?:(?:go|walk|move|head|return|travel) (?:back )?to (?:the )?(?:lantern )?quay|(?:lantern )?quay)$/,
        scene: "Mira has pulled a bench clear of the wind. From here you can see the tower stair, the pier and the path to the dry well.",
    },
    pier: {
        label: "Go to the ferry pier",
        neighbors: ["quay", "tower"],
        aliases:
            /^(?:(?:go|walk|move|head|return|travel) (?:down )?to (?:the )?(?:ferry )?(?:pier|docks?)|(?:visit|approach) oren|(?:ferry )?pier)$/,
        scene: "Oren leans across the rail to test the lines. The lower steps are slick with spray. Along the inside of the shoal, the water has a narrower run.",
    },
    tower: {
        label: "Climb to the lantern tower",
        neighbors: ["quay", "pier"],
        aliases:
            /^(?:(?:go|walk|move|head|return|travel|climb) (?:up )?(?:to )?(?:the )?(?:lantern )?tower|(?:visit|approach) sable|(?:lantern )?tower)$/,
        scene: "The tower stair creaks in the wind. Sable keeps the seaward shutter partway open and watches the two tide posts beyond the shoal.",
    },
    "dry-well": {
        label: "Visit the dry well",
        neighbors: ["quay"],
        aliases:
            /^(?:(?:go|walk|move|head|return|travel|visit) (?:to )?(?:the )?(?:dry )?well|(?:dry )?well)$/,
        scene: "Behind the net sheds the wind falls away. A slack rope brushes the well lining where the old keepers scored the stone.",
    },
} satisfies Record<
    Location,
    { label: string; neighbors: Location[]; aliases: RegExp; scene: string }
>;

const personLocation: Record<QuayPerson | "keepers", Location> = {
    mira: "quay",
    sable: "tower",
    oren: "pier",
    keepers: "quay",
};

const personalSites = {
    quay: { label: "Lantern Quay", step: "personal-check-watch-list" },
    pier: { label: "the ferry pier", step: "personal-check-waterline" },
    tower: { label: "the lantern tower", step: "personal-check-brace" },
    "dry-well": { label: "the dry well", step: "personal-check-well-lining" },
} satisfies Record<Location, { label: string; step: GoalBeatId }>;

export const personalNotes: Readonly<Record<string, string>> = {
    "personal-conversation": "Spoke privately with a witness.",
    "personal-inspection":
        "Made a finding you could account for at your chosen place.",
    "personal-help": "Offered someone practical help and followed through.",
    "personal-item-use": "Used a resource to take a practical step.",
    "personal-ability": "Put a learned ability to work.",
    "personal-learning": "Learned a technique you could demonstrate again.",
};

function action(
    id: string,
    label: string,
    value: Command[],
    detail?: string,
): AdventureChoice {
    return { id, label, detail, intent: { kind: "actions", value } };
}

function beat(id: GoalBeatId): AdventureChoice {
    const step = goalBeats[id];
    return action(
        id,
        step.label,
        [{ op: "goal_interaction", id }],
        "detail" in step ? step.detail : undefined,
    );
}

function isBeat(id: string): id is GoalBeatId {
    return Object.hasOwn(goalBeats, id);
}

function supportingChoice(
    id: string,
    choices: readonly AdventureChoice[],
    fallback: AdventureChoice,
) {
    return choices.find((choice) => choice.id === id) ?? fallback;
}

function hasItem(play: PlayView, item: string): boolean {
    const held = play.inventory[item];
    return Boolean(
        held &&
        typeof held === "object" &&
        !Array.isArray(held) &&
        held.owner === play.player.observer &&
        typeof held.quantity === "number" &&
        held.quantity > 0,
    );
}

function goalTarget(goal: PlayerGoal): string {
    if (goal.target === "keepers") return "the next watch";
    if (Object.hasOwn(personLabel, goal.target))
        return personLabel[goal.target as QuayPerson];
    return "the people waiting to cross";
}

function presenceScene(
    location: Location,
    rescue: LanternAdventure["ending"],
): string {
    if (location === "tower" && rescue?.id === "ferry") {
        return "The tower glass holds a reflection of the pier. No light is turning in it. Sable watches the ferry hold inside the shoal.";
    }
    if (location === "tower" && rescue?.id === "beacon") {
        return "The beacon turns past the seaward window. Sable keeps a hand on the timber and listens whenever the stair takes a gust.";
    }
    return locations[location].scene;
}

const supportingScenes: Record<string, string> = {
    "beacon-mark":
        "Inside the well you trace three cuts, short, long, short. The third lining stone has been worked free on one side. The same spacing might fit a keeper’s collar.",
    "tower-lens":
        "Three notches are worn into the lens collar. You can feel where the ring jumps out of its groove.",
    "shore-signals":
        'Oren turns the lamp over so you can read the quick cuts in the tin. "Two low flashes for the inner channel. One comes back when they see it."',
    "brass-key":
        'Oren turns the key in the rail box and lifts out the shore lamp. "I can get at the gear again. Thanks for bringing it back."',
    "mira-potion":
        'Mira cradles the bottle with both hands. "Come sit. I can show you the catch on the practice lantern while the dose takes hold."',
    "player-potion":
        "The potion is bitter. You work your hand open and closed until the pain is gone. You can take the ferry line again, and the bottle is empty.",
    beacon: "Mira guides your hand over the practice collar. On the last notch she shows you where to put a pulse of energy so the lens catches.",
    "shore-signal":
        "You match Oren’s taps on the shutter. Two flashes, low enough to carry over the water. On the last try both come cleanly.",
};

function currentScene(
    play: PlayView,
    goal: PlayerGoal,
    adventure: LanternAdventure,
    keyReturned: boolean,
    sceneSetting?: string,
): string {
    const at = adventure.locationId;
    const setting =
        sceneSetting ??
        (isLanternQuayLocation(at)
            ? presenceScene(at, adventure.ending)
            : adventure.scene);
    const latest = play.receipts.at(-1);
    if (!latest || latest.request.expected_revision < goal.started_at)
        return setting;
    const request = latest.request.intent;
    if (
        goal.family === "personal" &&
        goal.status === "completed" &&
        request.kind === "goal" &&
        request.value.op === "confirm"
    ) {
        return "You mark the step complete for yourself. There is work in the journal that you can point to when you think of this day at the quay.";
    }
    const conversation = projectGoalConversation(play, adventure);
    if (conversation) return conversation;
    for (const event of [...latest.events].reverse()) {
        const effect = event.outcome;
        if (!effect || typeof effect !== "object" || Array.isArray(effect))
            continue;
        if (
            effect.effect === "goal_interacted" &&
            typeof effect.id === "string" &&
            isBeat(effect.id)
        ) {
            if (
                effect.id === "personal-check-brace" &&
                (play.goal_evidence?.["secure-tower"] ||
                    play.goal_evidence?.["secure-tower-with-ferry-line"])
            ) {
                return 'You keep your hand on the brace through two gusts. It holds. Sable marks the seam with chalk. "The next watch can check that mark if it starts to give again."';
            }
            const scene = sceneForBeat(effect.id, goal);
            if (effect.id === "ask-oren-passage" && keyReturned) {
                return `${scene} He taps the lock. "Since you returned my key, I can open the box and get the gear out whenever we’re ready."`;
            }
            return scene;
        }
        if (effect.effect === "given" && effect.from === play.player.observer) {
            if (effect.item === "brass-key" && effect.to === "oren")
                return supportingScenes["brass-key"];
            if (effect.item === "potion" && effect.to === "mira")
                return supportingScenes["mira-potion"];
        }
        if (effect.actor !== play.player.observer) continue;
        const detail =
            effect.effect === "discovered"
                ? effect.fact
                : effect.effect === "learned"
                  ? effect.ability
                  : effect.effect === "consumed" && effect.healed === "cut-hand"
                    ? "player-potion"
                    : undefined;
        if (
            typeof detail === "string" &&
            Object.hasOwn(supportingScenes, detail)
        )
            return supportingScenes[detail];
        if (
            effect.effect === "ability_used" &&
            effect.ability === "beacon" &&
            play.goal_evidence?.["lit-beacon"] === event.sequence
        ) {
            return "You keep the collar straight as you work the three notches. The pulse reaches the final catch and fans through the lens. Sable steps back from the glass as the beam turns over the shoal.";
        }
        if (
            effect.effect === "ability_used" &&
            effect.ability === "shore-signal" &&
            play.goal_evidence?.["signaled-ferry"] === event.sequence
        ) {
            return "You give two flashes across the low water. A single flash comes back from the ferry, and Oren takes in the slack on the line.";
        }
    }
    return setting;
}

function movementFrom(at: string): AdventureChoice[] {
    if (!isLanternQuayLocation(at)) return [];
    return (locations[at].neighbors as readonly Location[]).map((to) =>
        action(`go-${to}`, locations[to].label, [{ op: "move", to }]),
    );
}

function combinedChoices(
    ...groups: readonly AdventureChoice[][]
): AdventureChoice[] {
    return [
        ...new Map(groups.flat().map((choice) => [choice.id, choice])).values(),
    ];
}

function choicesAfterSkillWork(
    play: PlayView,
    choices: readonly AdventureChoice[],
): AdventureChoice[] {
    return choices.filter(
        ({ id }) =>
            !(
                id === "light-beacon" &&
                play.goal_evidence?.["skill-work:beacon"]
            ) &&
            !(
                id === "signal-ferry" &&
                play.goal_evidence?.["skill-work:shore-signal"]
            ),
    );
}

function frontierJournal(play: PlayView): LanternAdventure["journal"] {
    const journal: LanternAdventure["journal"] = [];
    for (const receipt of play.receipts) {
        for (const { sequence, outcome } of receipt.events) {
            if (
                outcome &&
                typeof outcome === "object" &&
                !Array.isArray(outcome) &&
                outcome.effect === "goal_interacted" &&
                typeof outcome.id === "string" &&
                isFrontierBeat(outcome.id)
            ) {
                journal.push({ sequence, text: frontierBeat(outcome.id).note });
            }
        }
    }
    return journal;
}

function nellInquiryChoice(goal: PlayerGoal): AdventureChoice {
    const draft = goal.text.trim().replace(/[.!?]+$/, "");
    const subject = draft
        .replace(
            /^(?:(?:i (?:want|would like|need) to|i'd like to|my goal is to|can i|could i)\s+)?(?:ask|talk (?:to|with)|speak (?:to|with)|consult) nell\b[\s,:-]*/i,
            "",
        )
        .replace(/^nell[\s,:-]+/i, "")
        .trim();
    const text = /^about\s+/i.test(subject)
        ? `Nell, ${/\b(?:lesson|rehearsal|training|practice)\b/i.test(subject) ? "what do you remember" : "what can you tell me"} ${subject}?`
        : /^(?:who|whom|what|where|when|why|how|which|can|could|do|did|is|are)\b/i.test(
                subject,
            )
          ? `Nell, ${subject}?`
          : subject && subject !== draft
            ? `Nell, what can you tell me about ${subject}?`
            : "Nell, could we talk for a moment?";
    return {
        id: "ask-nell",
        label: "Ask Nell your question",
        detail: text,
        intent: nellInquiryIntent(text),
    };
}

// Use the same accepted state in the scene after setting, completing, or leaving a goal.
export function projectAdventureWorld(
    play: PlayView,
    adventure: LanternAdventure,
    frontier = projectFrontierWorld(play),
    field = projectFieldPlaces(play),
): LanternAdventure {
    const at = adventure.locationId;
    const skill = projectSkillWorld(play);
    const skillChoices = skill.choices.map((choice) =>
        supportingChoice(choice.id, adventure.choices, choice),
    );
    const mainland = isLanternQuayLocation(at);
    const frontierOpen = hasFrontierLead(play);
    const setting =
        frontierOpen && mainland && adventure.followup
            ? presenceScene(at, adventure.ending)
            : adventure.scene;
    const scene = [
        skill.scene ??
            projectSkillMemory(play) ??
            field.scene ??
            frontier.scene ??
            skill.setting ??
            setting,
        frontier.memory,
        skill.memory,
    ]
        .filter(Boolean)
        .join("\n\n");
    return {
        ...adventure,
        location: field.current?.name ?? adventure.location,
        scene,
        objective:
            field.objective ??
            frontier.objective ??
            skill.openObjective ??
            adventure.objective,
        lead: field.current
            ? field.lead
            : (frontier.lead ?? skill.lead ?? field.lead),
        choices: field.current
            ? field.choices
            : combinedChoices(
                  choicesAfterSkillWork(play, adventure.choices),
                  frontierOpen ? movementFrom(at) : [],
                  frontier.choices,
                  field.choices,
                  skillChoices,
              ),
        journal: [
            ...adventure.journal,
            ...frontierJournal(play),
            ...field.journal,
            ...skillJournal(play),
        ].sort((a, b) => b.sequence - a.sequence),
    };
}

export function projectGoalWorld(
    play: PlayView,
    adventure: LanternAdventure,
    frontier = projectFrontierWorld(play),
    field = projectFieldPlaces(play),
): GoalWorld | null {
    const goal = play.goal;
    if (!goal) return null;

    const at = adventure.locationId;
    const skill = projectSkillWorld(play);
    const skillChoices = skill.choices.map((choice) =>
        supportingChoice(choice.id, adventure.choices, choice),
    );
    const skillScene = skill.scene ?? projectSkillMemory(play);
    const nellInquiry = goal.family === "inquiry" && goal.target === "nell";
    const speakingToNell =
        nellInquiry &&
        at === bellwakeLocation &&
        adventure.people.includes("Nell");
    const inquiryActive = nellInquiry && goal.status === "active";
    const inquiryLead = inquiryActive
        ? speakingToNell
            ? "Nell has a moment by the mooring rings. Ask her your question here."
            : field.current
              ? "Follow the trail back to Bellwake's landing to find Nell."
              : at === "pier"
                ? "Take the boat from the ferry pier to Bellwake. Nell keeps the landing."
                : "Go to the ferry pier and take the boat to Bellwake to find Nell."
        : undefined;
    const inquiryAnswered =
        speakingToNell &&
        goal.status === "completed" &&
        goal.updated_at === play.revision &&
        goal.progress.at(-1)?.id === "ask-nell"
            ? goalBeats["ask-nell"].scene
            : undefined;
    if (
        !isLanternQuayLocation(at) ||
        isFrontierGoal(goal.family) ||
        skill.goalLead ||
        nellInquiry
    ) {
        const workingOnSite =
            goal.family === "fieldwork" && goal.status === "active";
        const setting = isLanternQuayLocation(at)
            ? skill.goalLead
                ? currentScene(
                      play,
                      goal,
                      adventure,
                      lastItemGift(play, "brass-key")?.recipient === "oren",
                      skill.setting,
                  )
                : (skill.setting ?? presenceScene(at, adventure.ending))
            : adventure.scene;
        return {
            goal,
            location: field.current?.name ?? adventure.location,
            people: adventure.people,
            scene: [
                skillScene ??
                    field.scene ??
                    frontier.scene ??
                    inquiryAnswered ??
                    setting,
                frontier.memory,
                skill.memory,
            ]
                .filter(Boolean)
                .join("\n\n"),
            objective:
                (inquiryActive
                    ? "Ask Nell your question at Bellwake's landing."
                    : undefined) ??
                skill.objective ??
                field.objective ??
                frontier.objective ??
                goal.text,
            lead:
                inquiryLead ??
                skill.goalLead ??
                (field.current || workingOnSite
                    ? (field.lead ?? frontier.lead)
                    : (frontier.lead ?? field.lead)) ??
                "",
            choices: field.current
                ? field.choices
                : combinedChoices(
                      inquiryActive && speakingToNell
                          ? [nellInquiryChoice(goal)]
                          : [],
                      ...(skill.goalLead ? [skillChoices] : []),
                      workingOnSite
                          ? frontier.choices.filter(({ id }) =>
                                id.startsWith("frontier-"),
                            )
                          : frontier.choices,
                      field.choices,
                      movementFrom(at),
                      ...(skill.goalLead ? [] : [skillChoices]),
                  ),
            journal: [],
        };
    }
    const player = play.player
        .self_state as PlayView["player"]["self_state"] & {
        abilities?: Record<string, number>;
        injuries?: string[];
    };
    const choices: AdventureChoice[] = [];
    const recommend = (id: GoalBeatId) => choices.push(beat(id));
    const already = (id: GoalBeatId) =>
        goal.progress.some((entry) => entry.id === id);
    const established = (id: string) => Boolean(play.goal_evidence?.[id]);
    const knows = (signal: Signal) => (player.abilities?.[signal] ?? 0) > 0;
    const discovered = (fact: string) => Object.hasOwn(play.player.facts, fact);
    const potion = hasItem(play, "potion");
    const helpedMira = lastItemGift(play, "potion")?.recipient === "mira";
    const keyHeld = hasItem(play, "brass-key");
    const keyReturned = lastItemGift(play, "brass-key")?.recipient === "oren";
    const handHealed =
        player.injuries !== undefined && !player.injuries.includes("cut-hand");
    const towerReady =
        established("secure-tower") ||
        established("secure-tower-with-ferry-line");
    const beaconLit =
        established("lit-beacon") || adventure.ending?.id === "beacon";
    const hasLine = hasItem(play, "ferry-line");
    const lineAtOren = ferryLineAtOren(play);
    const markRead = discovered("beacon-mark");
    const lensSeen = discovered("tower-lens");
    let lead = "";
    let objective = goal.text;

    function searchMark() {
        choices.push(
            action("inspect-mark", "Inspect the keeper’s repair mark", [
                { op: "discover", fact: "beacon-mark" },
            ]),
        );
    }

    function handOverKey() {
        choices.push(
            supportingChoice(
                "return-key",
                adventure.choices,
                action(
                    "return-key",
                    "Return Oren's brass key",
                    [
                        {
                            op: "give",
                            item: "brass-key",
                            quantity: 1,
                            to: "oren",
                        },
                    ],
                    "Oren needs it to open the rail box.",
                ),
            ),
        );
    }

    function prepareSignal(signal: Signal) {
        if (knows(signal)) return;
        if (signal === "beacon") {
            if (at !== "quay") return;
            if (potion) {
                choices.push(
                    action(
                        "give-potion",
                        "Give Mira the last potion",
                        [
                            {
                                op: "give",
                                item: "potion",
                                quantity: 1,
                                to: "mira",
                            },
                        ],
                        "With her ankle tended, she can teach you the technique.",
                    ),
                );
            } else if (helpedMira && Boolean(player.abilities?.steady)) {
                choices.push(
                    action("learn-beacon", "Learn Mira's beacon technique", [
                        { op: "learn", ability: "beacon" },
                    ]),
                );
            }
        } else {
            if (potion && !handHealed) {
                choices.push(
                    action(
                        "drink-potion",
                        "Drink the last potion",
                        [{ op: "consume", item: "potion" }],
                        "Heal your hand so you can hold the ferry line.",
                    ),
                );
            }
            if (at !== "pier") return;
            if (keyHeld) handOverKey();
            if (keyReturned && !discovered("shore-signals")) {
                choices.push(
                    action("inspect-signals", "Read the shore lamp code", [
                        { op: "discover", fact: "shore-signals" },
                    ]),
                );
            } else if (keyReturned && handHealed) {
                choices.push(
                    action(
                        "learn-shore-signal",
                        "Practice the shore signal with Oren",
                        [{ op: "learn", ability: "shore-signal" }],
                    ),
                );
            }
        }
    }

    function relightBeacon() {
        prepareSignal("beacon");
        if (at === "dry-well" && !markRead) searchMark();
        if (at !== "tower") return;
        if (!lensSeen)
            choices.push(
                action("inspect-lens", "Examine the tower lens", [
                    { op: "discover", fact: "tower-lens" },
                ]),
            );
        if (
            knows("beacon") &&
            helpedMira &&
            markRead &&
            lensSeen &&
            player.energy >= 1
        ) {
            choices.push(
                action(
                    "light-beacon",
                    "Light the beacon",
                    [{ op: "use_ability", ability: "beacon" }],
                    "Use the keeper’s repair mark and spend one pulse to light the lantern.",
                ),
            );
        }
    }

    if (goal.status === "active") {
        switch (goal.family) {
            case "passage": {
                objective = `Find a route across for ${goalTarget(goal)}.`;
                const dockAsked = already("ask-oren-passage");
                const towerAsked = already("ask-sable-passage");
                const inspected = already("inspect-inner-channel");
                const shoreReady =
                    knows("shore-signal") || handHealed || towerReady;
                if (at === "pier") {
                    if (!dockAsked) {
                        recommend("ask-oren-passage");
                        lead =
                            "Oren can tell you who is waiting and where the ferry could land.";
                    } else if (!keyReturned && !knows("shore-signal")) {
                        lead = keyHeld
                            ? "Oren needs his brass key to get at the gear and check the inner channel with you."
                            : "Oren needs his brass key to open the rail box, or someone who already knows the shore signal.";
                    } else if (!inspected) {
                        recommend("inspect-inner-channel");
                        lead =
                            "Check the water and the lower landing before you ask Oren to take anyone across.";
                    } else if (shoreReady) {
                        recommend("secure-pier-passage");
                        lead = towerReady
                            ? "Sable’s watch light can back up Oren’s passage through the inner channel."
                            : knows("shore-signal")
                              ? "You know the two low flashes Oren will need."
                              : "Your hand is healed. You can take the ferry line where the current catches it.";
                    } else {
                        lead = potion
                            ? "Oren needs someone who can grip the line. Your last potion can heal the cut."
                            : "Oren needs someone on the line or a light from the tower. Check Sable’s approach, or secure the tower first.";
                    }
                    if (keyHeld) handOverKey();
                } else if (at === "tower") {
                    if (!towerAsked) recommend("ask-sable-passage");
                    else if (beaconLit || towerReady)
                        recommend("secure-tower-passage");
                    lead = !towerAsked
                        ? "Sable can see a second approach between the tide posts."
                        : beaconLit || towerReady
                          ? "There’s enough light at the tower to hold the high channel for Oren."
                          : "The tower can’t guide the ferry yet. You can relight it or use Oren’s low approach at the pier.";
                } else {
                    lead =
                        "Oren can scout an inner passage from the pier. Sable has a longer view from the tower, but needs a steady light to guide the crossing.";
                }
                prepareSignal("shore-signal");
                if (!beaconLit && !towerReady) relightBeacon();
                if (
                    at === "pier" &&
                    knows("shore-signal") &&
                    keyReturned &&
                    handHealed &&
                    discovered("shore-signals") &&
                    player.energy >= 1 &&
                    !adventure.ending
                ) {
                    choices.push(
                        action(
                            "signal-ferry",
                            "Signal the ferry from the pier",
                            [{ op: "use_ability", ability: "shore-signal" }],
                            "Spend one pulse to flash the shore lamp and bring the ferry in.",
                        ),
                    );
                }
                break;
            }
            case "tower": {
                objective = "Make the lantern tower safe for the watch.";
                if (goal.target === "beacon") {
                    objective = "Relight the lantern tower’s beacon.";
                    relightBeacon();
                    if (!knows("beacon"))
                        lead =
                            potion || helpedMira
                                ? "Mira can teach you how to pulse the lens when it catches."
                                : "The last potion was spent elsewhere and you didn’t learn Mira’s technique. You can still secure the tower for a watch lamp.";
                    else if (!markRead)
                        lead = "Find the keeper’s repair mark at the dry well.";
                    else if (!lensSeen)
                        lead =
                            "Check the lens collar at the tower before using the pattern.";
                    else
                        lead =
                            player.energy >= 1
                                ? "Use the repair mark and Mira’s technique on the tower lens."
                                : "There’s no pulse left to light the beacon. The tower can still be secured for a watch lamp.";
                    break;
                }
                const inspected = already("inspect-tower-braces");
                const consulted = already("ask-sable-tower");
                const canSetBrace =
                    knows("beacon") ||
                    established("recover-tideglass") ||
                    (markRead && consulted);
                if (at === "tower") {
                    if (!consulted) recommend("ask-sable-tower");
                    if (!inspected) recommend("inspect-tower-braces");
                    if (inspected && hasLine)
                        recommend("secure-tower-with-ferry-line");
                    if (inspected && canSetBrace) recommend("secure-tower");
                    lead = !inspected
                        ? "Sable can show you what shakes when the wind hits the tower."
                        : hasLine
                          ? "Your coil of dry line will hold the loose brace in place."
                          : lineAtOren
                            ? "The ferry brought back a dry line after the crossing you arranged. Ask Oren for it at the pier."
                            : canSetBrace
                              ? "You can set the collar while Sable takes the weight of the frame."
                              : "Ask Sable for help and check the keeper’s mark at the dry well. The old collar has the same spacing.";
                } else if (at === "pier" && lineAtOren) {
                    recommend("borrow-ferry-line");
                    lead =
                        "The people you guided across sent back a coil of dry line. Oren has it here at the pier.";
                } else if (at === "dry-well" && !markRead) {
                    searchMark();
                    lead =
                        "The old keeper left a repair mark cut into the stones here.";
                } else {
                    lead = hasLine
                        ? "Take the ferry line up to Sable and see how it fits the tower brace."
                        : lineAtOren
                          ? "Sable is at the tower. Oren also has a line from the crossing you helped arrange."
                          : "Find Sable at the tower and check what the frame needs.";
                }
                break;
            }
            case "recover": {
                if (goal.target === "brass-key") {
                    objective = "Get Oren’s brass key back to him.";
                    lead = keyHeld
                        ? "The brass key is in your pocket. Oren will be at the rail box on the ferry pier."
                        : "Check who has the key before looking for it elsewhere.";
                    if (at === "pier" && keyHeld) handOverKey();
                } else {
                    objective = "Find and recover the tideglass.";
                    lead =
                        at !== "dry-well"
                            ? "Start at the dry well behind the net sheds."
                            : markRead
                              ? "The mark points to the third stone. See what is tucked behind it."
                              : "Look for the keeper’s repair mark inside the well.";
                    if (at === "dry-well") {
                        if (markRead) recommend("recover-tideglass");
                        else searchMark();
                    }
                }
                break;
            }
            case "teach": {
                const target = goal.target as QuayPerson | "keepers";
                const requested = requestedSignal(
                    normalizeGoalWords(goal.text),
                );
                const signals: Signal[] = requested
                    ? [requested]
                    : target === "sable"
                      ? ["beacon"]
                      : target === "oren"
                        ? ["shore-signal"]
                        : ["beacon", "shore-signal"];
                const available = signals.filter(
                    (signal) => !established(`teach-${signal}:${target}`),
                );
                objective = `Pass on a harbor skill to ${goalTarget(goal)}.`;
                if (at === personLocation[target]) {
                    if (available.includes("beacon") && knows("beacon"))
                        recommend("teach-beacon");
                    if (
                        available.includes("shore-signal") &&
                        knows("shore-signal")
                    )
                        recommend("teach-shore-signal");
                }
                for (const signal of available) prepareSignal(signal);
                if (available.some(knows)) {
                    lead =
                        at === personLocation[target]
                            ? "You can show the motions with the practice gear here."
                            : `Bring your technique to ${goalTarget(goal)}. You can rehearse it without spending a pulse.`;
                } else if (
                    available.includes("beacon") &&
                    (potion || helpedMira)
                ) {
                    lead =
                        "Learn the beacon technique from Mira before you try to pass it on.";
                } else if (
                    available.includes("shore-signal") &&
                    (potion || handHealed)
                ) {
                    lead =
                        "Practice the shore signal with Oren first. You’ll need his lamp and a hand that can work the shutter.";
                } else {
                    lead =
                        "The potion is already spent, and you haven’t learned that signal. Choose a skill you know and a keeper who can use it.";
                }
                break;
            }
            case "inquiry": {
                const target = goal.target as QuayPerson;
                objective = `Ask ${goalTarget(goal)} about your question.`;
                lead =
                    at === personLocation[target]
                        ? `${goalTarget(goal)} has time to talk here.`
                        : `Find ${goalTarget(goal)} ${target === "mira" ? "at the quay" : target === "sable" ? "at the tower" : "at the ferry pier"}.`;
                if (at === personLocation[target]) recommend(`ask-${target}`);
                break;
            }
            case "personal": {
                const contact = Object.hasOwn(personLabel, goal.target)
                    ? (goal.target as QuayPerson)
                    : undefined;
                const destination = contact
                    ? personLocation[contact]
                    : (goal.target as Location);
                const destinationName = contact
                    ? personLabel[contact]
                    : personalSites[destination].label;
                const onSite = at === destination;
                const latest = goal.progress.at(-1);
                const canReport = Boolean(
                    latest && latest.id !== "personal-report",
                );
                const reportReady = latest?.id === "personal-report";
                const localStep = personalSites[at].step;

                objective = contact
                    ? `Take a step toward what you wrote, then report to ${destinationName}.`
                    : `Take a step toward what you wrote, then return to ${destinationName} to reflect.`;
                if (onSite && canReport) recommend("personal-report");
                if (!already(localStep)) recommend(localStep);
                if (
                    contact &&
                    onSite &&
                    !goal.progress.some(
                        ({ id }) => id === "personal-conversation",
                    )
                ) {
                    choices.push({
                        id: "share-personal-purpose",
                        label: `Ask ${destinationName} where to start`,
                        detail: "Start a private conversation about taking a step toward your purpose.",
                        intent: {
                            kind: "dialogue",
                            value: {
                                audience: [contact],
                                text: "Can we talk about something I'm trying to do for myself?",
                            },
                        },
                    });
                }
                if (at === "dry-well" && !markRead) searchMark();
                if (at === "pier" && keyHeld) handOverKey();
                if (at === "pier") prepareSignal("shore-signal");
                if (at === "tower" && !beaconLit) relightBeacon();
                if (at === "quay") prepareSignal("beacon");

                if (reportReady) {
                    lead =
                        "You’ve accounted for a step you took. Decide whether it answers the purpose you wrote down, or keep working on it.";
                } else if (canReport) {
                    lead = onSite
                        ? "You have a specific thing to account for now. Report back when you’re ready."
                        : `Bring what you found back to ${destinationName}, or try another approach before you report.`;
                } else {
                    lead =
                        contact && onSite
                            ? `Start with something you can check here, or tell ${destinationName} what you’re trying to do.`
                            : "Choose a practical step you can see through. You can also speak privately with one of the harbor crew about where to begin.";
                }
                break;
            }
        }
    } else if (goal.status === "completed") {
        if (goal.family === "passage" && lineAtOren && !towerReady)
            lead =
                "The people you guided across sent dry ferry line back with Oren. He can lend it if you help secure the tower.";
        if (goal.family === "tower")
            lead = towerReady
                ? "Sable can guide a crossing from the secured tower and back up Oren’s inner-channel route."
                : "Sable can guide the high channel from the working beacon.";
        if (
            goal.family === "recover" &&
            goal.target === "tideglass" &&
            !towerReady
        )
            lead =
                "The tideglass fits a keeper’s collar. Bring it to Sable if you decide to secure the tower.";
        if (goal.family === "recover" && goal.target === "brass-key")
            lead =
                "Oren can open his rail box now. The shore lamp gives him another way to guide a crossing.";
    }

    const visible = choicesAfterSkillWork(
        play,
        goal.status === "active" ? choices : adventure.choices,
    );
    const notes = new Map<number, string>();
    for (const [id, sequence] of Object.entries(play.goal_evidence ?? {})) {
        if (isBeat(id)) notes.set(sequence, goalBeats[id].note);
    }
    if (goal.family === "personal") {
        for (const { id, sequence } of goal.progress) {
            if (isBeat(id)) notes.set(sequence, goalBeats[id].note);
            else if (Object.hasOwn(personalNotes, id))
                notes.set(sequence, personalNotes[id]);
        }
    }
    const journal = [...notes]
        .map(([sequence, text]) => ({ sequence, text }))
        .sort((a, b) => b.sequence - a.sequence);
    return {
        goal,
        location: adventure.location,
        people: adventure.people,
        scene: [
            skillScene ??
                field.scene ??
                frontier.scene ??
                currentScene(play, goal, adventure, keyReturned, skill.setting),
            frontier.memory,
            skill.memory,
        ]
            .filter(Boolean)
            .join("\n\n"),
        objective,
        lead,
        choices: combinedChoices(
            visible,
            movementFrom(at),
            frontier.choices,
            field.choices,
            skillChoices,
        ),
        journal,
    };
}

export function isGoalDialogueChoice(choice: AdventureChoice): boolean {
    if (choice.id === "site-lead") return true;
    if (isSkillDialogueChoice(choice.id)) return true;
    if (isFrontierBeat(choice.id))
        return Boolean(frontierBeat(choice.id).dialogue);
    return (
        isBeat(choice.id) &&
        (choice.id.startsWith("ask-") ||
            choice.id === "borrow-ferry-line" ||
            choice.id === "personal-report")
    );
}

export function matchingGoalChoices(
    text: string,
    choices: readonly AdventureChoice[],
): AdventureChoice[] {
    const phrase = normalizeGoalWords(text);
    if (!phrase) return [];
    return choices.filter(({ id, label, intent }) => {
        if (phrase === normalizeGoalWords(label)) return true;
        if (isBeat(id)) {
            if (goalBeats[id].aliases.test(phrase)) return true;
            if (/^(?:talk|ask|speak|talk to them)$/.test(phrase))
                return id.startsWith("ask-");
            if (/^(?:look|look around|inspect|investigate)$/.test(phrase))
                return (
                    id.startsWith("inspect-") ||
                    id.startsWith("personal-check-")
                );
        }
        if (intent.kind !== "actions") return false;
        const [command] = intent.value;
        if (command?.op === "move" && Object.hasOwn(locations, command.to)) {
            const aliases = locations[command.to as Location].aliases;
            return (
                aliases.test(phrase) ||
                /^(?:go|move|walk|travel|leave)$/.test(phrase)
            );
        }
        return (
            command?.op === "discover" &&
            /^(?:look|look around|inspect|investigate)$/.test(phrase)
        );
    });
}
