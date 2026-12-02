import { isFieldPlaceLocation } from "./field-places";
import { bellwakeLocation, bellwakeSetting } from "./frontier-world";
import type { Command, Intent } from "./host.generated";
import type { Receipt, Scope } from "./model";

export const LANTERN_ADVENTURE_SEED = "lantern-quay-adventure-v1";
export const LANTERN_QUAY_OPENING =
    "The beacon over Lantern Quay has gone out. A ferry is due on the evening tide and the fog is already at the breakwater. Mira sits with her ankle propped on a crate. Your cut hand throbs, and there's one potion in your pocket.";

export type LanternQuayLocation = "quay" | "dry-well" | "tower" | "pier";
type Location = LanternQuayLocation;
type Listener = "mira" | "sable" | "oren";
type RescueEnding = { id: "beacon" | "ferry"; title: string; text: string };
type Followup = {
    title: string;
    status: "open" | "appointed" | "kept" | "rehearsed";
    text: string;
};

export interface AdventureChoice {
    id: string;
    label: string;
    detail?: string;
    intent: Intent;
}

export interface LanternAdventure {
    locationId: string;
    location: string;
    people: string[];
    scene: string;
    objective: string;
    lead?: string;
    choices: AdventureChoice[];
    journal: { sequence: number; text: string }[];
    ending: RescueEnding | null;
    followup: Followup | null;
}

interface AdventureSnapshot {
    scope: Scope;
    revision: number;
    rules?: string;
    player: {
        observer: string;
        seed_source?: string;
        self_state: {
            name: string;
            location: string;
            energy: number;
            alive?: boolean;
            abilities?: Readonly<Record<string, number>>;
            injuries?: readonly string[];
        };
    };
    inventory: Readonly<Record<string, unknown>>;
}

interface AdventureReceipt {
    request: Receipt["request"];
    events: readonly {
        sequence: number;
        scope: Scope;
        seed?: string;
        outcome: unknown;
    }[];
}

const locations: Record<Location, { label: string; people: string[] }> = {
    quay: { label: "Lantern Quay", people: ["Mira"] },
    "dry-well": { label: "The dry well", people: [] },
    tower: { label: "Lantern tower", people: ["Sable"] },
    pier: { label: "The ferry pier", people: ["Oren"] },
};

export function isLanternQuayLocation(value: unknown): value is Location {
    return typeof value === "string" && Object.hasOwn(locations, value);
}

const dialogue = {
    mira: "Mira, what happened to the beacon?",
    followup: "Mira, what should I do with what I found at the well?",
    sable: "Sable, what have you seen from the tower?",
    oren: "Oren, can we bring the ferry in without the tower light?",
    disclosure:
        "The tideglass is under the third stone of the dry well. The repair mark reads short, long, short.",
};

function actions(
    id: string,
    label: string,
    value: Command[],
    detail?: string,
): AdventureChoice {
    return { id, label, detail, intent: { kind: "actions", value } };
}

function say(
    id: string,
    label: string,
    listener: Listener,
    text: string,
    detail?: string,
): AdventureChoice {
    return {
        id,
        label,
        detail,
        intent: { kind: "dialogue", value: { audience: [listener], text } },
    };
}

function move(id: string, label: string, to: Location): AdventureChoice {
    return actions(id, label, [{ op: "move", to }]);
}

function asRecord(value: unknown): Readonly<Record<string, unknown>> | null {
    return value && typeof value === "object" && !Array.isArray(value)
        ? (value as Record<string, unknown>)
        : null;
}

export function projectLanternAdventure(
    snapshot: AdventureSnapshot,
    receipts: readonly AdventureReceipt[],
    seedId = snapshot.player.seed_source,
    onNarration?: (sequence: number, text: string) => void,
): LanternAdventure | null {
    const { observer, self_state: player } = snapshot.player;
    const locationId = player.location;
    if (
        seedId !== LANTERN_ADVENTURE_SEED ||
        (snapshot.player.seed_source !== undefined &&
            snapshot.player.seed_source !== seedId) ||
        observer !== "player" ||
        player.alive === false ||
        (snapshot.rules !== undefined && snapshot.rules !== "fantasy_v1") ||
        (!isLanternQuayLocation(locationId) &&
            locationId !== bellwakeLocation &&
            !isFieldPlaceLocation(locationId))
    )
        return null;

    // Replay the accepted prefix to know what each listener had heard at the
    // time. This projection owns no state and survives reopen and branch forks.
    const journal: LanternAdventure["journal"] = [];
    let ending: LanternAdventure["ending"] = null;
    let location: string = "quay";
    let sequence = 0;
    let rescueSequence = 0;
    let storyTime = 100;
    let prose = "";
    let askedMira = false;
    let toldMira = false;
    let followedUp = false;
    let askedSable = false;
    let toldSable = false;
    let askedOren = false;
    let readMark = false;
    let sawLens = false;
    let studiedLamps = false;
    let gavePotion = false;
    let healedHand = false;
    let returnedKey = false;
    let learnedBeacon = false;
    let learnedSignals = false;

    const remember = (text: string, note: string) => {
        prose = text;
        journal.push({ sequence, text: note });
        onNarration?.(sequence, text);
    };

    for (const receipt of receipts) {
        if (
            receipt.request.scope.story !== snapshot.scope.story ||
            receipt.request.expected_revision !== sequence ||
            receipt.events.length === 0
        )
            return null;
        for (const event of receipt.events) {
            sequence++;
            if (
                event.sequence !== sequence ||
                event.scope.story !== snapshot.scope.story ||
                (event.seed !== undefined && event.seed !== seedId)
            )
                return null;
            const effect = asRecord(event.outcome);
            if (!effect || ending) continue;

            switch (effect.effect) {
                case "goal_interacted":
                    if (
                        effect.id === "frontier-sail" ||
                        effect.id === "site-return"
                    )
                        location = bellwakeLocation;
                    else if (effect.id === "frontier-return") location = "pier";
                    else if (
                        typeof effect.id === "string" &&
                        /^(?:site-found|site-visit):/.test(effect.id)
                    )
                        location = "field-site";
                    break;

                case "time_advanced":
                    if (typeof effect.to === "number") storyTime = effect.to;
                    break;

                case "moved":
                    if (
                        effect.actor !== observer ||
                        !isLanternQuayLocation(effect.to)
                    )
                        break;
                    location = effect.to;
                    if (location === "dry-well") {
                        remember(
                            "You take the path behind the net sheds. The well rope ends in a frayed knot, a yard above the dust.",
                            "Went to the dry well.",
                        );
                    } else if (location === "tower") {
                        remember(
                            "The tower stair shudders under your boot. At the landing, Sable braces the lantern frame against the wind.",
                            "Climbed to the lantern tower.",
                        );
                    } else if (location === "pier") {
                        remember(
                            "The boards grow slick underfoot. Oren stands at the rail, watching for the ferry through the fog.",
                            "Went down to the ferry pier.",
                        );
                    } else {
                        remember(
                            "You come back to the quay. Mira has dragged a crate close enough to see both the river and the tower.",
                            "Returned to Mira at Lantern Quay.",
                        );
                    }
                    break;

                case "discovered":
                    if (effect.actor !== observer) break;
                    if (effect.fact === "beacon-mark") {
                        readMark = true;
                        remember(
                            "Three cuts score the well lining. You trace the pattern with one finger. Short, long, short. You know where the tideglass is tucked, under the third stone. The cuts give you something you can use at the tower.",
                            "Read the repair mark and connected it to the hidden tideglass.",
                        );
                    } else if (effect.fact === "tower-lens") {
                        sawLens = true;
                        remember(
                            readMark
                                ? "The lens collar is jammed. Three notches run around its rim, and they match the cuts in the well. You can work the old pattern here."
                                : "The lens collar is jammed. There are three notches around its rim, each worn from use. A keeper must have left a pattern somewhere.",
                            "Found the jammed lens and its three notches.",
                        );
                    } else if (effect.fact === "shore-signals") {
                        studiedLamps = true;
                        remember(
                            "Oren turns over the shore lamp. Someone carved the ferry code into the tin. Two low flashes mean the inner channel. Here at the waterline the ferryman can still see them.",
                            "Read the ferry code on Oren’s shore lamp.",
                        );
                    }
                    break;

                case "said": {
                    if (
                        effect.speaker !== observer ||
                        !Array.isArray(effect.audience) ||
                        effect.audience.length !== 1
                    )
                        break;
                    const [listener] = effect.audience;
                    if (listener === "mira" && effect.text === dialogue.mira) {
                        askedMira = true;
                        remember(
                            "Mira presses her boot against the crate to keep it still. “The lens caught when I tried to turn it. I can show you how to coax it round if I can sit still long enough. There’s a keeper’s mark at the well. Start there.”",
                            "Mira pointed you toward the keeper’s repair mark.",
                        );
                    } else if (
                        listener === "mira" &&
                        effect.text === dialogue.disclosure
                    ) {
                        toldMira = true;
                        remember(
                            "Mira leans in until her shoulder brushes yours. “Under the third stone? I’d have sworn the tideglass was at the ruins.” She taps out short, long, short on the crate. “I’ll keep that between us.”",
                            "Told Mira alone about the tideglass and the repair mark.",
                        );
                    } else if (
                        listener === "mira" &&
                        effect.text === dialogue.followup &&
                        toldMira
                    ) {
                        followedUp = true;
                        remember(
                            "“The third stone,” Mira says quietly. “And short, long, short. I remember what you told me.” She turns her finger on the rim of her cup. “Keep that rhythm when you work the lens. Let it settle between turns.”",
                            "Mira remembered your private words and explained how to use the pattern.",
                        );
                    } else if (
                        listener === "sable" &&
                        effect.text === dialogue.sable
                    ) {
                        askedSable = true;
                        remember(
                            toldSable
                                ? "“Short, long, short,” Sable says, testing the words you gave her against the three notches. “I can hold the frame while you turn.”"
                                : "Sable glances at the river. “I saw the ferry before the fog took it. The lens won’t turn. If an old keeper left a repair pattern, I haven’t seen it. Do you know where to look?”",
                            toldSable
                                ? "Sable remembered the pattern you shared with her."
                                : "Sable saw the ferry, and still needed the pattern for the lens.",
                        );
                    } else if (
                        listener === "sable" &&
                        effect.text === dialogue.disclosure
                    ) {
                        toldSable = true;
                        remember(
                            "Sable repeats “under the third stone” once, low enough that the wind takes it. Then he puts three fingers on the lens collar. “Short, long, short. These could be your cuts. I’ll brace the frame if you try it.”",
                            "Chose to tell Sable the dry well secret directly.",
                        );
                    } else if (
                        listener === "oren" &&
                        effect.text === dialogue.oren
                    ) {
                        askedOren = true;
                        remember(
                            returnedKey
                                ? "Oren rattles the key in the rail box. “The ferry can use the inner channel. I can mind the line, but I need you on the shore lamp. The code is on the bottom.”"
                                : "Oren pats the locked rail box. “There’s a shore lamp in here. I lent you its brass key. Bring it back and I can show you how we used to guide boats in before the tower went up.”",
                            returnedKey
                                ? "Oren offered a route through the inner channel."
                                : "Oren needed the borrowed brass key to reach the shore lamp.",
                        );
                    }
                    break;
                }

                case "given":
                    if (effect.from !== observer) break;
                    if (effect.item === "potion" && effect.to === "mira") {
                        gavePotion = true;
                        remember(
                            "Mira looks from the bottle to your cut hand. “I know what that costs you.” She tucks the dose safely into her coat, shifts to make room beside her and reaches for the little practice lantern under the crate.",
                            "Gave the last healing potion to Mira.",
                        );
                    } else if (
                        effect.item === "brass-key" &&
                        effect.to === "oren"
                    ) {
                        returnedKey = true;
                        if (
                            !receipt.events.some((entry) => {
                                const outcome = asRecord(entry.outcome);
                                return (
                                    outcome?.effect === "promise_completed" &&
                                    outcome.id === "return-key"
                                );
                            })
                        ) {
                            remember(
                                "Oren takes the brass key and tries the lock on the rail box. It opens. “The lamp still works,” he says. “Take a look at the shutter.”",
                                "Handed the brass key back to Oren.",
                            );
                        }
                    }
                    break;

                case "consumed":
                    if (
                        effect.actor === observer &&
                        effect.item === "potion" &&
                        effect.healed === "cut-hand"
                    ) {
                        healedHand = true;
                        remember(
                            "You swallow the potion in one bitter mouthful. The cut draws shut, and your palm closes without a flinch. You have the grip for a long night on the pier. The bottle is empty.",
                            "Drank the last potion and healed your cut hand.",
                        );
                    }
                    break;

                case "promise_completed":
                    if (effect.id === "return-key") {
                        remember(
                            "Oren turns the brass key in his palm. “You said you’d bring it back, and here it is.” He opens the rail box and lifts out a lamp with a shutter and a short tin handle.",
                            "Returned Oren’s brass key and kept your promise.",
                        );
                    }
                    break;

                case "learned":
                    if (effect.actor !== observer) break;
                    if (effect.ability === "beacon") {
                        learnedBeacon = true;
                        if (!gavePotion) break;
                        remember(
                            toldMira
                                ? "“Short, long, short,” says Mira. “Just like you told me at the crate.” On the practice lantern she shows you how to burn one pulse of energy through the lens when the final notch catches."
                                : "Mira wraps your palm in a clean strip of linen, then guides your hand around the practice lantern. “Use Steady to hold your grip. When the last notch catches, send a single pulse through the lens.”",
                            "Learned Mira’s beacon technique.",
                        );
                    } else if (effect.ability === "shore-signal") {
                        learnedSignals = true;
                        if (!returnedKey || !studiedLamps || !healedHand) break;
                        remember(
                            "Oren sets one hand over yours on the shutter. “Low, toward the water. Two flashes. If they show you one back, they’ve seen you.” You work the shutter until both flashes come cleanly.",
                            "Practiced the shore signal with Oren.",
                        );
                    }
                    break;

                case "ability_used":
                    if (effect.actor !== observer) break;
                    if (
                        effect.ability === "beacon" &&
                        location === "tower" &&
                        gavePotion &&
                        learnedBeacon &&
                        readMark &&
                        sawLens
                    ) {
                        ending = {
                            id: "beacon",
                            title: "A Light for Lantern Quay",
                            text: "The beam sweeps across the shoals. The ferry bell answers, and the boat finds the old channel under its own sail. By the time it ties up, Mira has coaxed the quay keepers out of the rain to watch. She asks if you'll teach the next watch her trick.",
                        };
                        rescueSequence = sequence;
                        remember(
                            toldSable
                                ? "Sable braces the frame while you work the pattern you shared with her. On the last notch, the lens catches and your pulse fans into light."
                                : "You hold the collar with your sore hand, turn it short, long, short, and send Mira’s pulse through the lens. Sable hears the catch release and draws back as the lantern comes alive.",
                            "Lit the tower beacon and brought the ferry home.",
                        );
                    } else if (
                        effect.ability === "shore-signal" &&
                        location === "pier" &&
                        returnedKey &&
                        studiedLamps &&
                        healedHand &&
                        learnedSignals
                    ) {
                        ending = {
                            id: "ferry",
                            title: "Two Flashes from Shore",
                            text: "The ferry comes in along the inner channel. You haul on the line with your healed hand while Oren takes the stern, and every passenger makes it onto the pier. The tower stays dark tonight. Oren leaves the lamp out for the next watch, and you set aside the first dry place aboard for Mira.",
                        };
                        rescueSequence = sequence;
                        remember(
                            "You put one knee on the lowest board and open the shutter twice. One flash answers low in the fog. Oren pulls the mooring line free and holds out the wet end to you.",
                            "Guided the ferry through the inner channel with Oren’s shore lamp.",
                        );
                    }
                    break;
            }
        }
    }
    if (sequence !== snapshot.revision) return null;

    if (!isLanternQuayLocation(locationId)) {
        const island = locationId === bellwakeLocation;
        return {
            locationId,
            location: island ? "Bellwake Isle" : "Bellwake field site",
            people: island ? ["Nell"] : [],
            scene: island
                ? bellwakeSetting
                : "The shore trail leads back to the Bellwake landing.",
            objective: "Find your next lead on Bellwake Isle.",
            choices: [],
            journal: journal.reverse(),
            ending,
            followup: null,
        };
    }

    if (ending) {
        return projectDawnWatch(
            snapshot,
            receipts,
            {
                ending,
                locationId,
                rescueSequence,
                rescueTime: storyTime,
                rescueProse: prose,
                toldMira,
                toldSable,
                journal,
            },
            onNarration,
        );
    }

    const canDrink =
        held("potion") &&
        !healedHand &&
        (player.injuries === undefined || player.injuries.includes("cut-hand"));
    const canGive = held("potion") && !gavePotion;
    const canBeacon =
        gavePotion &&
        learnedBeacon &&
        player.energy >= 1 &&
        (player.abilities === undefined || Boolean(player.abilities.beacon));
    const canSignal =
        healedHand &&
        returnedKey &&
        studiedLamps &&
        learnedSignals &&
        player.energy >= 1 &&
        (player.abilities === undefined ||
            Boolean(player.abilities["shore-signal"]));

    function held(item: string): boolean {
        const owned = asRecord(snapshot.inventory[item]);
        return owned?.owner === observer && owned.quantity === 1;
    }

    let setting: string;
    let objective = "Bring the ferry safely into Lantern Quay before dark.";
    const choices: AdventureChoice[] = [];

    switch (locationId) {
        case "quay":
            setting = LANTERN_QUAY_OPENING;
            if (snapshot.revision > 0) {
                setting =
                    "Mist rolls between the quay posts. From her crate, Mira watches the dark tower. Beyond it, the ferry still has to find a way in.";
            }
            if (!askedMira) {
                choices.push(
                    say(
                        "ask-mira",
                        "Ask Mira about the beacon",
                        "mira",
                        dialogue.mira,
                    ),
                );
            }
            if (readMark && !toldMira) {
                choices.push(
                    say(
                        "tell-mira",
                        "Tell Mira in private",
                        "mira",
                        dialogue.disclosure,
                        "Share what you found at the dry well with Mira alone.",
                    ),
                );
            }
            if (toldMira && !followedUp) {
                choices.push(
                    say(
                        "ask-mira-again",
                        "Ask Mira about your private clue",
                        "mira",
                        dialogue.followup,
                    ),
                );
            }
            if (canGive) {
                choices.push(
                    actions(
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
                        "Mira takes the only dose and can show you how to light the beacon.",
                    ),
                );
            }
            if (
                gavePotion &&
                !learnedBeacon &&
                (player.abilities === undefined ||
                    Boolean(player.abilities.steady))
            ) {
                choices.push(
                    actions("learn-beacon", "Learn Mira’s beacon technique", [
                        { op: "learn", ability: "beacon" },
                    ]),
                );
            }
            choices.push(
                move("go-well", "Visit the dry well", "dry-well"),
                move("go-tower", "Climb to the lantern tower", "tower"),
                move("go-pier", "Go to the ferry pier", "pier"),
            );
            break;
        case "dry-well":
            setting =
                "The dry well stands out of the wind. Scrapes around the coping catch what’s left of the daylight.";
            if (!readMark) {
                choices.push(
                    actions("inspect-mark", "Inspect the repair mark", [
                        { op: "discover", fact: "beacon-mark" },
                    ]),
                );
            }
            choices.push(move("go-quay", "Return to Lantern Quay", "quay"));
            break;
        case "tower":
            setting =
                "Through the tower glass, the estuary is the color of tin. Sable can see where the ferry ought to be.";
            if (!askedSable) {
                choices.push(
                    say(
                        "ask-sable",
                        "Ask Sable what she knows",
                        "sable",
                        dialogue.sable,
                    ),
                );
            }
            if (readMark && askedSable && !toldSable) {
                choices.push(
                    say(
                        "tell-sable",
                        "Tell Sable the dry well secret",
                        "sable",
                        dialogue.disclosure,
                        "Share the clue with Sable directly.",
                    ),
                );
            }
            if (!sawLens) {
                choices.push(
                    actions("inspect-lens", "Examine the tower lens", [
                        { op: "discover", fact: "tower-lens" },
                    ]),
                );
            }
            if (canBeacon && readMark && sawLens) {
                choices.push(
                    actions(
                        "light-beacon",
                        "Light the beacon",
                        [{ op: "use_ability", ability: "beacon" }],
                        "Use the repair pattern and spend 1 energy to bring the ferry in by tower light.",
                    ),
                );
            }
            choices.push(
                move("go-quay", "Return to Lantern Quay", "quay"),
                move("go-pier", "Take the stairs down to the pier", "pier"),
            );
            break;
        case "pier":
            setting =
                "The shore is still visible from the inner channel. Beneath the pier, the tide picks up loose ropes and lays them down again.";
            if (!askedOren) {
                choices.push(
                    say(
                        "ask-oren",
                        "Ask Oren about the ferry",
                        "oren",
                        dialogue.oren,
                    ),
                );
            }
            if (!returnedKey && held("brass-key")) {
                const commands: Command[] = [
                    { op: "give", item: "brass-key", to: "oren", quantity: 1 },
                ];
                const onTime = storyTime <= 120;
                if (onTime) {
                    commands.push({ op: "complete_promise", id: "return-key" });
                }
                choices.push(
                    actions(
                        "return-key",
                        "Return Oren’s brass key",
                        commands,
                        onTime
                            ? "Keep your promise so Oren can open the shore lamp box."
                            : "The promise is overdue. The key still opens the shore lamp box.",
                    ),
                );
            }
            if (returnedKey && !studiedLamps) {
                choices.push(
                    actions("inspect-signals", "Read the shore lamp code", [
                        { op: "discover", fact: "shore-signals" },
                    ]),
                );
            }
            if (returnedKey && studiedLamps && healedHand && !learnedSignals) {
                choices.push(
                    actions(
                        "learn-shore-signal",
                        "Practice the shore signal with Oren",
                        [{ op: "learn", ability: "shore-signal" }],
                    ),
                );
            }
            if (canSignal) {
                choices.push(
                    actions(
                        "signal-ferry",
                        "Signal the ferry from the pier",
                        [{ op: "use_ability", ability: "shore-signal" }],
                        "Spend 1 energy on two low flashes and haul the ferry in with Oren.",
                    ),
                );
            }
            choices.push(
                move("go-quay", "Return to Lantern Quay", "quay"),
                move("go-tower", "Climb to the lantern tower", "tower"),
            );
            break;
    }

    if (canDrink) {
        choices.push(
            actions(
                "drink-potion",
                "Drink the last potion",
                [{ op: "consume", item: "potion" }],
                "Heal your hand so you can handle the ferry’s mooring line at the pier.",
            ),
        );
    }
    if (player.energy < 1) {
        objective =
            "You’ve spent your last energy. Lighting a signal takes one more pulse.";
    } else if (gavePotion) {
        if (!learnedBeacon) {
            objective =
                locationId === "quay"
                    ? "Learn the beacon technique from Mira."
                    : "Return to Mira at the quay to learn the beacon technique.";
        } else if (!readMark) {
            objective =
                locationId === "dry-well"
                    ? "Read the repair mark cut into the well lining."
                    : "Go to the dry well to find the keeper's repair mark.";
        } else if (!sawLens) {
            objective =
                locationId === "tower"
                    ? "Examine the tower lens to see how the repair mark fits."
                    : "Climb to the tower and see how the mark fits the lens.";
        } else {
            objective =
                locationId === "tower"
                    ? "Use Mira's technique to relight the beacon."
                    : "Return to the tower to relight the beacon.";
        }
        if (locationId === "pier") {
            setting +=
                " Your hand still stings. Oren needs someone who can grip the ferry line, and the potion is with Mira.";
        }
    } else if (healedHand) {
        if (!returnedKey) {
            objective =
                locationId === "pier"
                    ? "Return Oren's brass key so he can open the shore lamp box."
                    : "Take Oren's brass key back to him at the ferry pier.";
        } else if (!studiedLamps) {
            objective =
                locationId === "pier"
                    ? "Read the ferry code on the shore lamp."
                    : "Go to the pier to read the ferry code.";
        } else if (!learnedSignals) {
            objective =
                locationId === "pier"
                    ? "Practice the shore signal with Oren."
                    : "Go to the pier to practice the signal with Oren.";
        } else {
            objective =
                locationId === "pier"
                    ? "Flash the shore lamp to guide the ferry in."
                    : "Return to the pier to signal the ferry.";
        }
        if (locationId === "tower") {
            setting +=
                " The beacon lens still needs Mira’s help. You have the grip for Oren’s ferry line now.";
        }
    } else if (!readMark && locationId === "dry-well") {
        objective = "Find out how the old keepers worked the beacon lens.";
    } else if (returnedKey && studiedLamps) {
        objective =
            "Choose who gets the last potion. Oren needs your grip for the ferry line, and Mira can teach you to light the tower beacon.";
    }

    return {
        locationId,
        location: locations[locationId].label,
        people: [...locations[locationId].people],
        scene: [prose, setting].filter(Boolean).join("\n\n"),
        objective,
        choices,
        journal: journal.reverse(),
        ending: null,
        followup: null,
    };
}

const watchTitle = "The Dawn Watch";
const watchDialogue = {
    open: "Who will cover the dawn watch if the fog holds?",
    pledge: "Mira, I'll take the dawn watch with you. I'll report to you at first light.",
    report: "Mira, I'm here for the dawn watch. What do you need me to do?",
    beaconCue:
        "Brace the lens collar and feel for the catch. I'll send one pulse so you can see when it clears.",
    ferryCue:
        "Watch the shutter from here. Two low flashes tell the ferry to take the inner channel.",
};

export function scriptedAdventureDialogue(
    text: string,
): "opening" | "disclosure" | "scene" | null {
    if (
        text === dialogue.mira ||
        text === dialogue.sable ||
        text === dialogue.oren
    )
        return "opening";
    if (text === dialogue.disclosure) return "disclosure";
    return Object.values(dialogue).includes(text) ||
        Object.values(watchDialogue).includes(text)
        ? "scene"
        : null;
}

function toward(
    from: Location,
    to: "tower" | "pier" | "quay",
): AdventureChoice {
    if (to === "quay" || from === "dry-well") {
        return move("go-quay", "Return to Lantern Quay", "quay");
    }
    return to === "tower"
        ? move("go-tower", "Climb to the lantern tower", "tower")
        : move("go-pier", "Go to the ferry pier", "pier");
}

function projectDawnWatch(
    snapshot: AdventureSnapshot,
    receipts: readonly AdventureReceipt[],
    basis: {
        ending: RescueEnding;
        locationId: Location;
        rescueSequence: number;
        rescueTime: number;
        rescueProse: string;
        toldMira: boolean;
        toldSable: boolean;
        journal: LanternAdventure["journal"];
    },
    onNarration?: (sequence: number, text: string) => void,
): LanternAdventure {
    const { ending, locationId, rescueSequence, journal } = basis;
    const { observer, self_state: player } = snapshot.player;
    const fromTower = ending.id === "beacon";
    const post = fromTower ? "tower" : "pier";
    const postLabel = fromTower ? "lantern tower" : "ferry pier";
    const keeper = fromTower ? "Sable" : "Oren";
    const listener = fromTower ? "sable" : "oren";
    const ability = fromTower ? "beacon" : "shore-signal";
    const cue = fromTower ? watchDialogue.beaconCue : watchDialogue.ferryCue;
    let storyTime = basis.rescueTime;
    let scene = basis.rescueProse;
    let position: Location = post;
    let toldMira = basis.toldMira;
    let toldSable = basis.toldSable;
    let followup: Followup | null = null;
    let dawnAt = 0;
    let wentToPost = false;
    let returnedAtDawn = false;
    const remember = (sequence: number, text: string, note: string) => {
        scene = text;
        journal.push({ sequence, text: note });
        onNarration?.(sequence, text);
    };

    // The night's rehearsal counts only if the keeper hears the cue and the
    // corresponding signal succeeds together in the accepted turn at the post.
    for (const receipt of receipts) {
        let cuedKeeper = false;
        for (const event of receipt.events) {
            if (event.sequence <= rescueSequence) continue;
            if (followup?.status === "kept" || followup?.status === "rehearsed")
                break;

            const effect = asRecord(event.outcome);
            if (!effect) continue;

            if (
                effect.effect === "time_advanced" &&
                typeof effect.to === "number"
            ) {
                if (
                    followup?.status === "appointed" &&
                    storyTime < dawnAt &&
                    effect.to >= dawnAt
                ) {
                    remember(
                        event.sequence,
                        "The east lightens and the tide bell sounds. The dawn watch has begun. Mira will be waiting at the quay.",
                        "Passed the time until the dawn watch.",
                    );
                }
                storyTime = effect.to;
            } else if (
                effect.effect === "moved" &&
                effect.actor === observer &&
                isLanternQuayLocation(effect.to)
            ) {
                position = effect.to;
                cuedKeeper = false;
                if (followup?.status === "appointed" && position === post) {
                    wentToPost = true;
                    remember(
                        event.sequence,
                        fromTower
                            ? "You climb back to the tower. The beacon turns above you while the watch makes its last round."
                            : "You walk out onto the pier. The lamp is shuttered now, and the water knocks softly against the ferry's hull.",
                        "Went back to the watch post to wait for first light.",
                    );
                } else if (
                    followup?.status === "appointed" &&
                    position === "quay" &&
                    wentToPost &&
                    storyTime >= dawnAt
                ) {
                    returnedAtDawn = true;
                    remember(
                        event.sequence,
                        "You find Mira where she said she'd be, still waiting on the bench. She looks up when she hears your steps.",
                        "Returned to Mira at the quay for the dawn watch.",
                    );
                } else if (
                    followup?.status === "appointed" &&
                    position === "quay"
                ) {
                    remember(
                        event.sequence,
                        "Mira is still on the bench with her coat pulled close. “The bell hasn't gone yet. I'll be here when it does.”",
                        "Checked on Mira before the change of watch.",
                    );
                } else if (position === "quay") {
                    remember(
                        event.sequence,
                        "Mira draws her coat over her knees. She's watching the ferry's reflection settle on the water.",
                        "Went back to Mira on the quay after the rescue.",
                    );
                } else if (position === post) {
                    remember(
                        event.sequence,
                        fromTower
                            ? "Sable tends the lantern at the top of the stair. Its beam passes over the moored ferry and out into the fog."
                            : "Oren stands at the end of the pier, testing the lashings. The shore lamp sits beside him on the boards.",
                        "Returned to the " + postLabel + " after the rescue.",
                    );
                }
            } else if (
                effect.effect === "said" &&
                effect.speaker === observer &&
                Array.isArray(effect.audience) &&
                effect.audience.length === 1
            ) {
                const [audience] = effect.audience;
                if (effect.text === dialogue.disclosure) {
                    if (audience === "mira") toldMira = true;
                    if (audience === "sable") toldSable = true;
                }
                if (
                    !followup &&
                    position === post &&
                    audience === listener &&
                    effect.text === watchDialogue.open
                ) {
                    followup = {
                        title: watchTitle,
                        status: "open",
                        text: "The next watch needs someone who can guide the ferry if the fog holds.",
                    };
                    remember(
                        event.sequence,
                        fromTower
                            ? toldSable
                                ? "Sable sets a hand across the three notches you talked her through. “I remember the pattern. Let me feel the catch once under a real pulse, or make sure somebody takes the next watch with Mira.”"
                                : "Sable tests the collar you just freed. “I can cover the next watch if you show me how the lens catches. Or you could stand it with Mira. She'll know what to watch for.”"
                            : "Oren puts the brass key you returned on the rail between you. “There'll be another crossing at dawn. Show me how you got the signal across from that low board, or ask Mira to take the watch with you.”",
                        "Found out the dawn watch still needs a plan.",
                    );
                } else if (
                    followup?.status === "open" &&
                    position === post &&
                    audience === listener &&
                    effect.text === cue
                ) {
                    cuedKeeper = true;
                } else if (
                    followup?.status === "open" &&
                    position === "quay" &&
                    audience === "mira" &&
                    effect.text === watchDialogue.pledge
                ) {
                    dawnAt = storyTime + 6;
                    followup = {
                        title: watchTitle,
                        status: "appointed",
                        text: "Mira is expecting you at the change of watch.",
                    };
                    remember(
                        event.sequence,
                        toldMira
                            ? "“Short, long, short,” Mira says softly, tapping the bench as she did when you told her about the well. “I'll wait right here. Come back after the dawn bell and we'll take the watch together.”"
                            : "Mira makes room on the bench. “I'll be here at first light. Head back to your post till the bell goes, then report here. We can keep an eye on the channel together.”",
                        "Told Mira you would report at first light and take the watch with her.",
                    );
                } else if (
                    followup?.status === "appointed" &&
                    position === "quay" &&
                    returnedAtDawn &&
                    audience === "mira" &&
                    effect.text === watchDialogue.report
                ) {
                    followup = {
                        title: "A Watch Kept",
                        status: "kept",
                        text: "You came back at first light and took the watch you agreed to stand. Mira calls the channel from the bench while you walk the rail. The first boat of the morning has someone watching for it.",
                    };
                    remember(
                        event.sequence,
                        "Mira straightens her coat and hands you the watch cup. “You made it. I'll call the channel from here. Walk the rail and tell me when you see a sail.”",
                        "Reported to Mira at dawn and kept your appointment.",
                    );
                }
            } else if (
                effect.effect === "ability_used" &&
                effect.actor === observer &&
                effect.ability === ability &&
                position === post &&
                cuedKeeper &&
                followup?.status === "open"
            ) {
                followup = {
                    title: "A Signal Passed On",
                    status: "rehearsed",
                    text: fromTower
                        ? "Sable felt the lens catch under a real pulse. She takes the tower watch herself and puts a fresh lamp beside the stair for the keeper who comes after her."
                        : "Oren practiced the shutter until his two flashes came cleanly. He takes the dawn watch at the pier and can guide the next ferry through the inner channel.",
                };
                remember(
                    event.sequence,
                    fromTower
                        ? "You send the pulse. Sable keeps her hand on the collar as the catch lifts, then runs it once again with the lantern dark. “There. I'll know it by feel next time.”"
                        : "You work the shutter twice and hand the lamp back. Oren repeats the flashes low over the water. This time his second flash is clear and short.",
                    "Spent one pulse to rehearse the signal with " +
                        keeper +
                        ".",
                );
            }
        }
    }

    let objective = "The ferry is safely in harbor.";
    const choices: AdventureChoice[] = [];
    switch (followup?.status) {
        case undefined:
            if (locationId === post) {
                choices.push(
                    say(
                        "open-dawn-watch",
                        "Ask about the dawn watch",
                        listener,
                        watchDialogue.open,
                    ),
                );
            } else {
                objective =
                    "Find " +
                    keeper +
                    " at the " +
                    postLabel +
                    " to ask about the dawn watch.";
                choices.push(toward(locationId, post));
            }
            break;
        case "open":
            objective = "Make sure someone can guide the ferry at dawn.";
            if (
                locationId === post &&
                player.energy >= 1 &&
                (player.abilities === undefined ||
                    Boolean(player.abilities[ability]))
            ) {
                choices.push(
                    actions(
                        "rehearse-signal",
                        "Rehearse the signal with " + keeper,
                        [
                            { op: "say", audience: [listener], text: cue },
                            { op: "use_ability", ability },
                        ],
                        "Spend 1 energy to show " +
                            keeper +
                            " how to handle the next watch.",
                    ),
                );
            } else if (locationId === "quay" && player.energy >= 1) {
                choices.push(toward(locationId, post));
            }
            if (locationId === "quay") {
                choices.push(
                    say(
                        "pledge-dawn-watch",
                        "Arrange a watch with Mira",
                        "mira",
                        watchDialogue.pledge,
                        "Keep your energy and come back to take the dawn watch with Mira.",
                    ),
                );
            } else {
                choices.push(toward(locationId, "quay"));
            }
            break;
        case "appointed":
            if (!wentToPost || storyTime < dawnAt) {
                if (locationId === post && storyTime < dawnAt) {
                    objective = "Wait at your post for the dawn bell.";
                    choices.push(
                        actions("wait-for-dawn", "Wait for first light", [
                            { op: "wait", ticks: dawnAt - storyTime },
                        ]),
                    );
                } else {
                    objective =
                        "Go back to your post and listen for the dawn bell.";
                    choices.push(toward(locationId, post));
                }
            } else if (locationId !== "quay" || !returnedAtDawn) {
                objective =
                    locationId === "quay"
                        ? "Check in at your post, then return and report to Mira."
                        : "The dawn bell has sounded. Return to Mira at the quay.";
                choices.push(
                    toward(locationId, locationId === "quay" ? post : "quay"),
                );
            } else {
                objective = "Mira is waiting. Report for the dawn watch.";
                choices.push(
                    say(
                        "report-to-mira",
                        "Report to Mira",
                        "mira",
                        watchDialogue.report,
                    ),
                );
            }
            break;
        case "kept":
        case "rehearsed":
            objective = "The dawn watch is covered.";
            break;
    }

    return {
        locationId,
        location: locations[locationId].label,
        people: [...locations[locationId].people],
        scene,
        objective,
        choices,
        journal: journal.reverse(),
        ending,
        followup,
    };
}
