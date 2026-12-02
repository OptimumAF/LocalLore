import {
    frontierBeat,
    isFrontierBeat,
    type FrontierBeatId,
} from "./frontier-beats";
import { frontierConversation } from "./frontier-conversation";
import { projectFrontierExchange } from "./frontier-exchange";
import { lastItemGift } from "./goal-world-intent";
import type { AdventureChoice } from "./lantern-adventure";
import type { PlayView } from "./model";

export const bellwakeLocation = "bellwake-isle";
export const bellwakeSetting =
    "The stone steps climb from Bellwake's landing toward the belfry. Past the steps the shore rounds into a narrow inlet. Nell keeps the landing within sight.";

const listenerAt: Partial<Record<string, string>> = {
    pier: "oren",
    tower: "sable",
    quay: "mira",
    [bellwakeLocation]: "nell",
};

export function isFrontierGoal(family: string | undefined): boolean {
    return (
        family === "survey" || family === "commission" || family === "fieldwork"
    );
}

export function hasFrontierLead(play: PlayView): boolean {
    return Boolean(play.goal_evidence?.["frontier-lead"]);
}

function choice(id: FrontierBeatId): AdventureChoice {
    const { label, detail } = frontierBeat(id);
    return {
        id,
        label,
        detail,
        intent: { kind: "actions", value: [{ op: "goal_interaction", id }] },
    };
}

function holding(play: PlayView, id: string): boolean {
    const item = play.inventory[id];
    return Boolean(
        item &&
        typeof item === "object" &&
        !Array.isArray(item) &&
        item.owner === play.player.observer &&
        typeof item.quantity === "number" &&
        item.quantity > 0,
    );
}

const surveyObjective =
    "Survey Bellwake Isle and bring the chart back to the harbor.";
const commissionObjectives = {
    pilot: "Prepare and license a safe pilot route to Bellwake Isle.",
    restore: "Repair Bellwake's belfry and put it on the watch rota.",
    trade: "Arrange a supply run and stock Bellwake's storehouse with lamp oil.",
};

function startGoal(
    family: "survey" | "commission",
    target: string,
    label: string,
    text: string,
): AdventureChoice {
    return {
        id: `start-${family}-${target}`,
        label,
        intent: {
            kind: "goal",
            value: { op: "start", family, target, text, rules: "lantern_v3" },
        },
    };
}

export function chartBeneficiaryQuestion(text: string): boolean {
    return (
        /\b(?:who(?:m)?\b.*\b(?:helps?|benefits?|uses?|go(?:es)? to|for|receives?|gets?|has|have)|(?:who|which)\b.*\b(?:crew|watch|keeper|boats?))\b/i.test(
            text,
        ) &&
        /\b(?:chart|map|survey|it|this|crew|watch|keeper|boats?)\b/i.test(text)
    );
}

export function frontierDialogueScene(play: PlayView): string | undefined {
    const conversation = frontierConversation(play);
    if (conversation) return conversation;
    const at = play.player.self_state.location;
    const evidence = play.goal_evidence ?? {};
    if (!hasFrontierLead(play)) return undefined;
    const listener = listenerAt[at];
    if (!listener) return undefined;
    const said = play.receipts.at(-1)?.events.find(({ outcome }) => {
        if (!outcome || typeof outcome !== "object" || Array.isArray(outcome))
            return false;
        return (
            outcome.effect === "said" &&
            outcome.speaker === play.player.observer &&
            Array.isArray(outcome.audience) &&
            outcome.audience.length === 1 &&
            outcome.audience[0] === listener &&
            typeof outcome.text === "string" &&
            chartBeneficiaryQuestion(outcome.text)
        );
    });
    if (!said) return undefined;
    const knew = (id: string) =>
        Boolean(evidence[id] && evidence[id] < said.sequence);
    if (at === "pier") {
        return knew("survey-share-oren")
            ? 'Oren points to the chart he keeps at the ferry. "Passengers can use that outer landing in daylight now. The crew knows which step will hold."'
            : knew("survey-show-oren")
              ? 'Oren looks toward the shoal. "I remember the outer landing you showed me. That chart could help the ferry run a daylight landing if you leave it with us."'
              : 'Oren leans over the rail. "If you bring me a chart, I can open the outer landing to ferry passengers in daylight. Crews could check where to tie up before they leave this pier."';
    }
    if (at === "tower") {
        return knew("survey-share-sable")
            ? 'Sable opens the watch book to your chart. "The sheltered inlet is in here for the keepers who take this watch. It stays off the passenger route."'
            : knew("survey-show-sable")
              ? 'Sable taps the watch book. "I remember the inlet soundings you showed me. If you leave the chart with the keepers, they’ll have the exact marks when the fog comes."'
              : 'Sable looks through the seaward window. "The tower watch could use soundings for the sheltered inlet. I’d keep those marks in the watch book and leave the inlet off the passenger route."';
    }
    if (at === "quay")
        return 'Mira sets her cup down. "Ask Oren what a boat crew would use, or Sable what would help her watch. They look after different parts of the crossing."';
    return knew("survey-show-nell")
        ? 'Nell looks down the stone steps. "Your chart shows footing for crews at the landing, and depth for keepers who need the inlet."'
        : 'Nell looks down the stone steps. "A crew coming to the landing needs to know where to put a foot. A keeper in fog needs to know where there’s water under the keel."';
}

function latestFrontierBeat(
    play: PlayView,
): { id: FrontierBeatId; sequence: number } | undefined {
    for (const { outcome, sequence } of [
        ...(play.receipts.at(-1)?.events ?? []),
    ].reverse()) {
        if (!outcome || typeof outcome !== "object" || Array.isArray(outcome))
            continue;
        if (
            outcome.effect === "moved" &&
            outcome.actor === play.player.observer
        )
            return undefined;
        if (
            outcome.effect === "goal_interacted" &&
            typeof outcome.id === "string" &&
            isFrontierBeat(outcome.id)
        )
            return { id: outcome.id, sequence };
    }
    return undefined;
}

function locationMemory(play: PlayView, arrived: boolean): string | undefined {
    const evidence = play.goal_evidence ?? {};
    switch (play.player.self_state.location) {
        case "quay":
            if (hasFrontierLead(play))
                return 'Mira looks out past the tide posts. "Oren’s the one to ask for a crossing to Bellwake. You can pick out the belfry beyond the shoal when the sky clears."';
            break;
        case "pier":
            if (evidence["commission-close-pilot"])
                return 'Oren opens the pilot book to the entry for your trial. "Your warrant covers the marked approach in daylight."';
            if (evidence["survey-share-oren"])
                return 'Oren keeps your chart at the ferry. "Passengers can use the outer landing at Bellwake in daylight now."';
            if (evidence["survey-show-oren"])
                return 'Oren clears a patch of rail where you showed him the chart. "I remember the line you marked to the outer landing."';
            if (evidence["commission-collect-oil"])
                return 'A spare sling hangs from the rail where Oren passed you the lamp oil. "Keep a crate like that upright crossing the shoal," he says.';
            if (evidence["frontier-barter"])
                return 'Oren glances toward the shoal. "The kit I traded you has everything you need to read the water on the way to Bellwake."';
            if (evidence["frontier-outfit"])
                return 'Oren runs the line through one hand. "You know how to take a sounding now. We can cross whenever you’re ready."';
            break;
        case "tower":
            if (evidence["commission-close-restore"])
                return 'Sable keeps the Bellwake bell on the watch rota beside the seaward window. "If it sounds from out there, the keeper here will answer it."';
            if (evidence["survey-share-sable"])
                return "The tower watch book lies open beside Sable. Your chart marks the inlet she can guide a boat into when the main landing disappears in fog.";
            if (evidence["survey-show-sable"])
                return 'Sable looks through the seaward window. "I remember the west edge you marked when you showed me the chart."';
            if (evidence["commission-negotiate-restore"])
                return 'Sable keeps her repair sketch near the watch book. "I’ve still got room on the rota once we know the belfry will hold the bell."';
            break;
        case bellwakeLocation:
            return [
                evidence["commission-stock-storehouse"]
                    ? "The crate of lamp oil sits on the dry rack beside Nell's ledger."
                    : evidence["commission-brace-belfry"]
                      ? "The two braces are still lashed tight in their sockets."
                      : evidence["commission-set-channel-marks"]
                        ? "The two marks you set still line up from the outer channel."
                        : undefined,
                evidence["survey-show-nell"]
                    ? 'Nell looks out over the inlet. "I remember where you marked the west edge on the chart."'
                    : evidence["survey-inspect-landing"]
                      ? 'Nell nods toward the outer landing. "The third stair we checked is still solid. Use it if you’re coming up with your hands full."'
                      : arrived
                        ? 'Nell takes a turn of rope around the iron ring. "There’s room to tie up here when you come back."'
                        : undefined,
            ]
                .filter(Boolean)
                .join("\n\n");
    }
    return undefined;
}

export interface FrontierWorld {
    scene?: string;
    memory?: string;
    objective?: string;
    lead?: string;
    choices: AdventureChoice[];
}

export function projectFrontierWorld(play: PlayView): FrontierWorld {
    const goal = play.goal;
    const at = play.player.self_state.location;
    const island = at === bellwakeLocation;
    const atPier = at === "pier";
    const atTower = at === "tower";
    const evidence = play.goal_evidence ?? {};
    const knows = (id: string) => Boolean(evidence[id]);
    const abilities =
        (play.player.self_state as { abilities?: Record<string, number> })
            .abilities ?? {};
    const prepared =
        Boolean(abilities.soundings) || holding(play, "survey-kit");
    const readyToLearn =
        knows("frontier-practice") || Boolean(abilities["shore-signal"]);
    const canBarter = !knows("frontier-barter") && holding(play, "potion");
    const arrived = knows("frontier-sail");
    const surveyed = knows("survey-share-oren") || knows("survey-share-sable");
    const leadFound = hasFrontierLead(play);
    const survey = goal?.status === "active" && goal.family === "survey";
    const commission =
        goal?.status === "active" && goal.family === "commission"
            ? goal.target
            : undefined;
    const choices: AdventureChoice[] = [];
    const offer = (id: FrontierBeatId) => choices.push(choice(id));
    const latest = latestFrontierBeat(play);
    const lastBeat = latest?.id;
    const revisiting =
        latest?.id === "frontier-sail" &&
        arrived &&
        latest.sequence > evidence["frontier-sail"];
    let scene = lastBeat
        ? frontierBeat(lastBeat).scene
        : frontierDialogueScene(play);
    if (revisiting)
        scene =
            "The boat follows the shoal back to Bellwake. The stone steps come into view before the belfry does.";
    let memory =
        !lastBeat || revisiting || lastBeat === "frontier-return"
            ? locationMemory(play, arrived)
            : undefined;
    let objective: string | undefined;
    let lead: string | undefined;

    if (island && !scene) scene = bellwakeSetting;
    if (at === "quay" && !leadFound) offer("frontier-lead");
    if (atPier && leadFound) {
        if (!abilities.soundings) {
            if (readyToLearn) offer("frontier-outfit");
            else offer("frontier-practice");
        }
        if (canBarter) offer("frontier-barter");
        if (prepared) offer("frontier-sail");
    }
    if (island) offer("frontier-return");
    const chartHeld = holding(play, "bellwake-survey-chart");
    if (chartHeld) {
        if (atPier && !knows("survey-show-oren")) offer("survey-show-oren");
        if (atTower && !knows("survey-show-sable")) offer("survey-show-sable");
        if (island && !knows("survey-show-nell")) offer("survey-show-nell");
    }

    const travelLead = !leadFound
        ? "Find Mira at Lantern Quay and ask about an island the harbor has yet to survey."
        : prepared
          ? "Take the boat from the ferry pier to Bellwake Isle."
          : readyToLearn
            ? "Take a sounding for Oren at the ferry pier to finish learning the technique."
            : canBarter
              ? "At the ferry pier, practice the sounding line with Oren or trade one potion for a survey kit."
              : "At the ferry pier, practice the sounding line with Oren to prepare for the crossing.";
    const routeHome = island
        ? "Take the boat back to the ferry pier."
        : undefined;
    if (survey) {
        objective = leadFound
            ? surveyObjective
            : "Find an unsurveyed island and chart its shore.";
        if (chartHeld) {
            if (atPier) offer("survey-share-oren");
            if (atTower) offer("survey-share-sable");
            lead = `${routeHome ? `${routeHome} ` : ""}Give the chart to Oren at the pier to open the outer landing to ferry passengers in daylight, or give it to Sable at the tower to reserve the inlet for the keepers.`;
        } else if (island) {
            const landing = knows("survey-inspect-landing");
            const inlet = knows("survey-sound-inlet");
            if (!landing) offer("survey-inspect-landing");
            if (!inlet) offer("survey-sound-inlet");
            if (landing && inlet && holding(play, "bellwake-survey-notes")) {
                offer("survey-draft-chart");
                lead =
                    "The landing and inlet are recorded. Use those notes to make a chart you can take home.";
            } else {
                lead = landing
                    ? "Measure the inlet and add the depths to your notes."
                    : inlet
                      ? "Check the landing with Nell and add the footing to your notes."
                      : "There are two things to verify here. Check the landing with Nell and take soundings in the inlet.";
            }
        } else lead = travelLead;
    } else if (commission === "pilot") {
        objective = commissionObjectives.pilot;
        const terms = knows("commission-negotiate-pilot");
        const proof = knows("commission-check-pilot-channel");
        const trusted =
            knows("commission-show-pilot-evidence") ||
            knows("survey-share-oren") ||
            knows("survey-show-oren") ||
            knows("secure-pier-passage") ||
            lastItemGift(play, "brass-key")?.recipient === "oren";
        if (!terms) {
            if (island && !proof && !trusted)
                offer("commission-check-pilot-channel");
            if (
                atPier &&
                proof &&
                !knows("commission-show-pilot-evidence") &&
                !trusted
            )
                offer("commission-show-pilot-evidence");
            if (atPier && trusted) offer("commission-negotiate-pilot");
            lead = trusted
                ? "Agree on a trial crossing with Oren at the ferry pier."
                : proof
                  ? "Show Oren the outer bearings you checked."
                  : island
                    ? "Check where the outer current takes a boat off line. You can show Oren those bearings."
                    : travelLead;
        } else if (!knows("commission-set-channel-marks")) {
            if (island) offer("commission-set-channel-marks");
            lead = island
                ? "Set the pair of marks you agreed on with Oren."
                : "Sail to Bellwake to put Oren's channel marks in place.";
        } else if (!knows("commission-run-pilot-crossing")) {
            if (island) offer("commission-run-pilot-crossing");
            lead =
                "Take the empty boat out and back along the marks in daylight with Nell watching.";
        } else {
            if (atPier) offer("commission-close-pilot");
            lead =
                "Report the crossing Nell witnessed to Oren at the pier so he can license the route.";
        }
    } else if (commission === "restore") {
        objective = commissionObjectives.restore;
        const inspected = knows("commission-inspect-belfry");
        const terms = knows("commission-negotiate-restore");
        const trusted =
            knows("commission-show-restore-evidence") ||
            knows("survey-share-sable") ||
            knows("survey-show-sable") ||
            knows("secure-tower") ||
            knows("secure-tower-with-ferry-line") ||
            knows("secure-tower-passage");
        if (island && !inspected) offer("commission-inspect-belfry");
        if (!terms) {
            if (atTower && inspected && !trusted)
                offer("commission-show-restore-evidence");
            if (atTower && trusted) offer("commission-negotiate-restore");
            lead = trusted
                ? "Agree on how to repair the belfry with Sable at the tower."
                : inspected
                  ? "Show Sable where the two belfry braces have worked loose."
                  : island
                    ? "Check the belfry frame to see why it can’t take a watch shift."
                    : travelLead;
        } else if (!knows("commission-brace-belfry")) {
            if (island && inspected) offer("commission-brace-belfry");
            lead = inspected
                ? "Wedge and lash the two braces into their sockets at Bellwake."
                : "Inspect Bellwake's belfry before you shore up the braces.";
        } else {
            if (atTower) offer("commission-close-restore");
            lead =
                "Report the repairs to Sable so she can put Bellwake on the keepers’ watch rota.";
        }
    } else if (commission === "trade") {
        objective = commissionObjectives.trade;
        const checked = knows("commission-check-storehouse");
        const terms = knows("commission-negotiate-trade");
        const trusted =
            knows("commission-show-trade-evidence") ||
            knows("survey-inspect-landing") ||
            knows("bellwake-mooring-cleared");
        if (!terms) {
            if (island && !checked && !trusted)
                offer("commission-check-storehouse");
            if (island && checked && !trusted)
                offer("commission-show-trade-evidence");
            if (island && trusted) offer("commission-negotiate-trade");
            lead = island
                ? trusted
                    ? "Agree on a supply run with Nell."
                    : checked
                      ? "Show Nell the empty oil jars and the shelf you checked."
                      : "See what the storehouse on Bellwake is short of."
                : travelLead;
        } else if (!knows("commission-collect-oil")) {
            if (atPier) offer("commission-collect-oil");
            lead = "Collect the crate of lamp oil from Oren at the ferry pier.";
        } else {
            if (island && holding(play, "bellwake-oil-crate"))
                offer("commission-stock-storehouse");
            lead =
                "Bring the crate of lamp oil to Bellwake and put it on the dry rack with Nell.";
        }
    } else if (goal?.status === "active" && goal.family === "fieldwork") {
        lead = island ? undefined : travelLead;
    } else if (leadFound && goal?.status !== "active") {
        objective = island
            ? "Choose your next work on Bellwake or return to the ferry pier."
            : "Prepare a crossing or follow up on the work you did on Bellwake Isle.";
        lead = !surveyed
            ? chartHeld
                ? "The chart is ready. Resume the survey to give it to Oren at the pier or Sable at the tower."
                : island
                  ? "Set a goal to survey the landing and inlet with Nell, or take a boat back to the pier."
                  : travelLead
            : "Choose a commission to pilot the outer channel, restore the belfry, or supply the storehouse.";
        if (!surveyed) {
            choices.push(
                startGoal(
                    "survey",
                    bellwakeLocation,
                    "Set a goal to survey Bellwake Isle",
                    "I want to become a mapmaker and chart an island nobody at Lantern Quay has surveyed.",
                ),
            );
            if (
                island &&
                knows("bellwake-mooring-cleared") &&
                !knows("commission-stock-storehouse")
            ) {
                choices.push(
                    startGoal(
                        "commission",
                        "trade",
                        "Take the Bellwake supply commission",
                        "I want to establish a supply exchange with Nell.",
                    ),
                );
                lead =
                    "Nell marked a safe berth. Ask her about using it for a supply run to Bellwake's storehouse.";
            }
        } else {
            if (!knows("commission-close-pilot"))
                choices.push(
                    startGoal(
                        "commission",
                        "pilot",
                        "Take the Bellwake pilot commission",
                        "I want to pilot a trial crossing to Bellwake Isle.",
                    ),
                );
            if (!knows("commission-close-restore"))
                choices.push(
                    startGoal(
                        "commission",
                        "restore",
                        "Take the Bellwake belfry commission",
                        "I want to restore the belfry on Bellwake Isle.",
                    ),
                );
            if (!knows("commission-stock-storehouse"))
                choices.push(
                    startGoal(
                        "commission",
                        "trade",
                        "Take the Bellwake supply commission",
                        "I want to establish a supply exchange with Nell.",
                    ),
                );
            if (
                knows("commission-close-pilot") &&
                knows("commission-close-restore") &&
                knows("commission-stock-storehouse")
            )
                lead =
                    "The daylight pilot approach, the keepers’ belfry, and Nell’s supply exchange are all in use.";
        }
        if (
            goal?.status === "completed" &&
            goal.family === "survey" &&
            !lastBeat
        ) {
            memory = [
                memory,
                knows("survey-share-oren")
                    ? atPier
                        ? undefined
                        : "Oren kept your chart at the ferry for daylight access to the outer landing."
                    : atTower
                      ? undefined
                      : "Sable filed your chart in the tower watch book and kept the sheltered inlet off the passenger route.",
            ]
                .filter(Boolean)
                .join("\n\n");
        }
    }

    const exchange = projectFrontierExchange(play);
    return {
        scene: exchange.scene ?? scene,
        memory: exchange.scene ? undefined : memory,
        objective,
        lead:
            goal?.status === "active"
                ? (lead ?? exchange.lead)
                : (exchange.lead ?? lead),
        choices: [...choices, ...exchange.choices],
    };
}
