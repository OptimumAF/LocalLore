type FrontierBeat = {
    label: string;
    detail?: string;
    scene: string;
    note: string;
    dialogue?: true;
    completes?: { family: "survey" | "commission"; target: string };
};

export const frontierBeats = {
    "frontier-lead": {
        label: "Ask Mira about the unsurveyed island",
        dialogue: true,
        scene: 'Mira sets her cup on the bench. "Bellwake. The shoal never made it onto our harbor chart. Nell keeps the landing there. Ask Oren what you’ll need to take a boat out to her."',
        note: "Mira pointed out Bellwake Isle, named its keeper Nell, and sent you to Oren for passage.",
    },
    "frontier-practice": {
        label: "Practice with Oren's sounding line",
        detail: "Handle the line at the pier before you try it from the boat.",
        scene: 'Oren pays the knotted line into your palm and drops the lead from the pier. "Feel the slack when it touches. Read the nearest knot at the surface before you pull it up." You try it again where the bottom falls away.',
        note: "Practiced lowering the sounding lead and reading the knots with Oren.",
    },
    "frontier-outfit": {
        label: "Learn soundings from Oren",
        detail: "Learn to judge depth for yourself and keep the potion.",
        scene: 'Oren waits for you to call the depth. He checks your reading, then nods. "You can find the bottom before the keel does. That’ll get you to Bellwake."',
        note: "Learned Soundings from Oren and earned passage to Bellwake Isle.",
    },
    "frontier-barter": {
        label: "Trade the potion for a survey kit",
        detail: "Give Oren one healing potion for gear you can keep.",
        scene: 'Oren takes the bottle and passes you a canvas roll. Inside are a sounding line and a slate for keeping track of depth. "Take it in the boat. If the marks get hard to read, come back inside the shoal."',
        note: "Traded a healing potion to Oren for a survey kit.",
    },
    "frontier-sail": {
        label: "Sail to Bellwake Isle",
        scene: 'The keel clears the shoal, then the sea breaks on stone to either side. Nell catches the bow line from the steps. "Welcome to Bellwake. Let me have the line before you step off."',
        note: "Crossed from the ferry pier and landed at Bellwake Isle, where Nell met the boat.",
    },
    "frontier-return": {
        label: "Return to the ferry pier",
        scene: "Bellwake's steps sink from view behind the shoal. The boat slips between the tide posts and comes alongside the ferry pier, close enough to step onto the boards.",
        note: "Crossed from Bellwake Isle back to the ferry pier.",
    },
    "survey-inspect-landing": {
        label: "Inspect the landing with Nell",
        detail: "Check the stone steps and where a boat can tie up.",
        scene: 'Nell puts her heel on the loose stones. You test the steps and find that the third one holds. "Bring people off there once the boat is tied," she says. You write down the footing while she holds the slate level.',
        note: "Checked the outer landing with Nell and recorded the firm third stair and the loose stones below it.",
    },
    "inspect-bellwake-landing": {
        label: "Check the footing at Bellwake's mooring",
        scene: "You test the steps down to the mooring and find a firm stone by the second ring. From there a person can lower a weighted line without leaning over the loose edge.",
        note: "Checked the footing at Bellwake's mooring and found a firm place to take soundings.",
    },
    "survey-sound-inlet": {
        label: "Sound the inlet",
        detail: "Measure the depth and record where the bottom shelves up.",
        scene: "The lead drops deep along the west edge. At the mouth of the inlet it strikes the sill sooner than you expect. You take the readings again and add both to your notes.",
        note: "Measured the sheltered inlet and recorded deeper water along the west edge and the shallow sill across the mouth.",
    },
    "survey-draft-chart": {
        label: "Draft the Bellwake survey chart",
        detail: "Put the landing and sounding notes onto a chart you can carry home.",
        scene: "On the back of the slate you lay out the two sets of marks together. You copy the shoreline onto paper and mark the soundings in the inlet and the firm stair at the landing. The notes have become a chart another person can follow.",
        note: "Used the landing and inlet notes to make a physical Bellwake survey chart and learned Cartography.",
    },
    "survey-show-oren": {
        label: "Show Oren the chart privately",
        detail: "Let Oren see the survey and keep the original chart in your inventory.",
        dialogue: true,
        scene: 'You hold the chart flat on the rail while Oren looks over the soundings. "I see how you checked the outer landing," he says. He hands the chart back to you.',
        note: "Showed Oren the chart privately. He saw your findings, and you kept the original chart.",
    },
    "survey-show-sable": {
        label: "Show Sable the chart privately",
        detail: "Let Sable see the survey and keep the original chart in your inventory.",
        dialogue: true,
        scene: 'Sable sets a finger on the deeper west edge, then follows the sill across the mouth. "I see where your lead came up short." She lifts her hand and you fold the chart away.',
        note: "Showed Sable the chart privately. She saw your findings, and you kept the original chart.",
    },
    "survey-show-nell": {
        label: "Show Nell the chart privately",
        detail: "Let Nell see the survey and keep the original chart in your inventory.",
        dialogue: true,
        scene: 'Nell follows the line from the third stair to the sill at the inlet mouth. "Now I can see how those two places fit together on paper." She hands the chart back to you.',
        note: "Showed Nell the chart privately. She saw your findings, and you kept the original chart.",
    },
    "survey-share-oren": {
        label: "Give the chart to Oren",
        detail: "Open the outer landing to ferry passengers in daylight.",
        scene: 'Oren holds the chart against the rail until it lies flat. His finger stops on the third stair. "I’ll keep the chart here at the ferry. We can take passengers to the outer landing in daylight now."',
        note: "Gave Oren the Bellwake chart. The ferry can use the outer landing for public daylight access.",
        completes: { family: "survey", target: "bellwake-isle" },
    },
    "survey-share-sable": {
        label: "Give the chart to Sable",
        detail: "Reserve the sheltered inlet for the keepers and keep it off the passenger route.",
        scene: 'Sable carries the chart to the seaward window. "The west edge gives the keepers a way into the inlet. We’ll keep it off the passenger route." She slips the chart into the watch book.',
        note: "Gave Sable the Bellwake chart. Sable kept the inlet marks in the tower watch book.",
        completes: { family: "survey", target: "bellwake-isle" },
    },
    "commission-check-pilot-channel": {
        label: "Check the outer pilot channel",
        scene: "You sound the water between the shoal and the outer landing. The lead comes back clear along one line outside the inlet. You take two bearings so Oren can check the route.",
        note: "Sounded a line between the shoal and the outer landing, clear of the inlet.",
    },
    "commission-show-pilot-evidence": {
        label: "Show Oren your outer channel bearings",
        dialogue: true,
        scene: 'Oren puts a fingertip on each of your marks. "Those are the posts I’d use. And that set across the entrance would fool someone watching the bow alone." He copies the bearings into the pilot book.',
        note: "Showed Oren your own bearings for the outer pilot channel.",
    },
    "commission-negotiate-pilot": {
        label: "Agree on a pilot crossing with Oren",
        detail: "Make one daylight trial outside the inlet with an empty hold and Nell as witness.",
        scene: 'Oren opens the pilot book. "One trial in daylight, outside the inlet and with the hold empty. Set the marks, then run out and back with Nell watching. If she sees you hold the line, I’ll sign the warrant."',
        note: "Agreed with Oren on one daylight trial outside the inlet with an empty hold and Nell as witness.",
    },
    "commission-set-channel-marks": {
        label: "Set the channel marks",
        scene: "You fix the lower mark to a post by the landing and set the second farther up the island. From out on the water they line up as the boat clears the shoal.",
        note: "Set a pair of marks for boats piloting the outer channel.",
    },
    "commission-run-pilot-crossing": {
        label: "Run a trial crossing with Nell watching",
        scene: 'In daylight you take the empty boat out past the shoal and line up the marks to come back. Nell watches from the steps. When you tie up at the outer landing, she calls down, "I saw you hold the line. Tell Oren I’ll stand by it."',
        note: "Ran the empty boat past the shoal and back to the outer landing in daylight with Nell watching.",
    },
    "commission-close-pilot": {
        label: "Report the trial crossing to Oren",
        dialogue: true,
        scene: 'Oren compares your report with the pilot book. "Marks set. Trial witnessed. That’s enough for a warrant." He signs the paper that lets you pilot the marked approach to Bellwake in daylight.',
        note: "Reported the witnessed trial to Oren and received a warrant to pilot the marked daylight approach.",
        completes: { family: "commission", target: "pilot" },
    },
    "commission-inspect-belfry": {
        label: "Inspect Bellwake's belfry braces",
        scene: "You lean into the belfry frame. Two of the braces knock in their sockets before you even touch the rope. You mark where each brace has worked loose.",
        note: "Found two loose braces that make Bellwake's belfry unfit for a watch shift.",
    },
    "commission-show-restore-evidence": {
        label: "Show Sable where the belfry braces loosened",
        dialogue: true,
        scene: 'You show Sable both loose sockets. She turns her practice frame to match your sketch. "Put the weight back into those sockets and lash the braces there. The frame can take the pull if both hold."',
        note: "Showed Sable evidence of the damaged belfry brace on Bellwake.",
    },
    "commission-negotiate-restore": {
        label: "Agree on the belfry repair with Sable",
        detail: "Shore up the existing braces for keeper watch. The sheltered inlet stays closed to visitors.",
        scene: 'Sable taps a repair sketch against the tower bench. "Shore up the existing braces for the keepers. The sheltered inlet stays closed to visitors. Tell me when the frame can take a watch shift again."',
        note: "Sable authorized the repair of the existing belfry braces for keeper watch and kept the sheltered inlet closed to visitors.",
    },
    "commission-brace-belfry": {
        label: "Wedge and lash both belfry braces",
        scene: "You drive a wedge beside each old brace and lash it tightly in its socket. When you lean into the frame again, both braces hold without knocking.",
        note: "Wedged and lashed both belfry braces into their existing sockets.",
    },
    "commission-close-restore": {
        label: "Report the belfry repairs to Sable",
        dialogue: true,
        scene: 'Sable waits while you describe the two sockets. "Both wedged and lashed. Good." She enters Bellwake’s repaired belfry in the keepers’ watch rota.',
        note: "Reported the repairs to Sable. Bellwake's repaired belfry is back on the keepers' watch rotation.",
        completes: { family: "commission", target: "restore" },
    },
    "commission-check-storehouse": {
        label: "Check what the island storehouse needs",
        scene: "You check the shelf above the damp line in the storehouse. There are two clean lamps, but the oil jars come up empty. The upper rack is still dry enough to hold a fresh supply.",
        note: "Checked the storehouse and found lamp oil was missing from a usable dry rack.",
    },
    "commission-show-trade-evidence": {
        label: "Show Nell the empty oil jars",
        dialogue: true,
        scene: 'Nell turns the nearest jar upside down. A single drop falls into the lid. "That won’t last a watch. The upper rack is sound, though. We can put fresh oil there."',
        note: "Showed Nell the empty oil jars and checked the dry rack with her.",
    },
    "commission-negotiate-trade": {
        label: "Agree on a supply run with Nell",
        detail: "Bring one crate of Oren's lamp oil to open a standing supply exchange.",
        scene: 'Nell checks the space on the dry rack. "Bring me a crate of Oren’s lamp oil and we’ll set up a standing exchange. I’ll give you a token when the crate’s on the rack."',
        note: "Nell offered a standing supply exchange after delivery of one crate of Oren's lamp oil.",
    },
    "commission-collect-oil": {
        label: "Collect the crate of lamp oil from Oren",
        scene: 'Oren checks the lid and knots a sling around the crate. "Keep it upright in the boat. Nell can put it straight on her dry rack when you get there." He passes the crate over the rail.',
        note: "Collected a crate of lamp oil from Oren to carry to Bellwake.",
    },
    "commission-stock-storehouse": {
        label: "Stock the storehouse with Nell",
        scene: 'You lift the crate to the dry rack while Nell steadies it with both hands. She marks the date beside it and gives you a small island token. "Bring this when you come back. I’ll honor it in the exchange."',
        note: "Delivered the crate to Nell, stocked the dry racks, and received a token for the standing supply exchange.",
        completes: { family: "commission", target: "trade" },
    },
} satisfies Record<string, FrontierBeat>;

export type FrontierBeatId = keyof typeof frontierBeats;

export function isFrontierBeat(id: string): id is FrontierBeatId {
    return Object.hasOwn(frontierBeats, id);
}

export function frontierBeat(id: FrontierBeatId): FrontierBeat {
    return frontierBeats[id];
}
