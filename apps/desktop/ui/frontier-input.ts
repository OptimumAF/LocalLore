import type { AdventureChoice } from "./lantern-adventure";
import type { Intent, PlayView } from "./model";
import { recognizeFrontierExchange } from "./frontier-exchange";
import { actionRefusal, turnPhrase } from "./natural-turn";

type Kind = "action" | "dialogue";
type Scene = { people: readonly string[]; choices: readonly AdventureChoice[] };
type FrontierTurn =
    | { intent: Intent; confirmation?: AdventureChoice[] }
    | { message: string; choices?: AdventureChoice[] };

const people = {
    mira: ["Mira", "Lantern Quay"],
    oren: ["Oren", "the ferry pier"],
    sable: ["Sable", "the lantern tower"],
    nell: ["Nell", "Bellwake Isle"],
} as const;

type Person = keyof typeof people;

const island =
    /\b(?:bellwake(?: isle| island)?|(?:un(?:charted|mapped|surveyed)|outlying|outer|offshore|unknown|new) island|(?:the|an?) (?:island|isle))\b/;
const chart = /\b(?:charts?|maps?|survey (?:notes|findings|records?))\b/;
const channel =
    /\b(?:channels?|inlet|approach|shoals?|route|passage|crossing|shallows)\b/;
const landing =
    /\b(?:landing|shore|shoreline|beach|headland|tide ?line|bearings?|landmarks?|coast(?:line)?|rocks?)\b/;
const belfry =
    /\b(?:belfry|bell ?tower|bell frame|island (?:beacon|tower|bell)|keeper(?:'s)? (?:watch|station))\b/;
const storehouse =
    /\b(?:storehouse|supply (?:shed|depot|store)|market|warehouse|trade post|stores)\b/;
const soundings =
    /\b(?:sound(?:ing)?s?|depths?|how deep|bottom|weighted (?:cord|line|rope|twine)|plumb(?:-?line)?|lead line|marked (?:line|rope|cord)|line goes slack)\b/;
const soundMethod =
    /\b(?:tie|fasten|lash|knot|attach|weight)\b.*\b(?:stone|rock|weight|lead)\b.*\b(?:line|rope|cord|string|twine)\b|\b(?:lower|drop|let out|pay out|cast)\b.*\b(?:line|rope|cord|string|twine|weighted stone|weighted rock)\b/;
const inspect =
    /^(?:inspect|examine|check|study|survey|scout|look(?: around| at| over| for)?|read|measure|find out|see (?:what|if)|walk|pace|take|record|note|mark)\b/;
const offer =
    /^(?:offer|propose|negotiate|accept|agree|make (?:a |the )?deal|bargain|volunteer|promise|commit|ask)\b/;
const show =
    /^(?:show|share|give|hand|take|bring|present|deliver|turn in|submit|offer|keep|copy|make (?:a |the )?copy)\b/;
const ask =
    /^(?:ask|talk (?:to|with)|speak (?:to|with)|(?:and |so )?(?:who|what|where|when|why|how|which|is|are|can|could|would|does|do)|["\u201c]?(?:mira|oren|sable|nell)\s*[,!?:\u2014])/;
const pilotWords =
    /\b(?:pilots?|pilot(?:ing|age)|trial crossing|channels?|safe (?:passage|route)|ferry|warrant)\b/;
const restoreWords =
    /\b(?:belfry|bell ?tower|braces?|restor(?:e|ing|ation)|keeper(?:'s)? watch|watch station)\b/;
const tradeWords =
    /\b(?:trad(?:e|ing)|barter|exchange|supply|supplies|mercantile|cargo|oil|storehouse|market|crate)\b/;

type Ambition =
    | { family: "survey"; target: "bellwake-isle"; label: string }
    | {
          family: "commission";
          target: "pilot" | "restore" | "trade";
          label: string;
      };

export function frontierAmbitions(phrase: string, play: PlayView): Ambition[] {
    const result: Ambition[] = [];
    const offshore =
        island.test(phrase) ||
        /\b(?:out past the shoal|beyond the quay|off lantern quay)\b/.test(
            phrase,
        );
    const knownIsland = !!play.goal_evidence?.["frontier-lead"];
    const mapping =
        /\b(?:map(?:s|ping|maker|making)?|chart(?:s|ing)?|cartograph(?:er|y)|survey(?:or|s|ing)?)\b/;
    if (
        mapping.test(phrase) &&
        (offshore ||
            /\b(?:uncharted|unmapped|unsurveyed|nobody (?:has )?(?:charted|surveyed|mapped))\b/.test(
                phrase,
            ) ||
            /\b(?:be(?:come)?|work as|train as|earn .*name as) (?:an? )?(?:mapmaker|cartographer|surveyor)\b/.test(
                phrase,
            ))
    ) {
        result.push({
            family: "survey",
            target: "bellwake-isle",
            label: knownIsland
                ? "Survey Bellwake Isle"
                : "Survey an uncharted island",
        });
    }
    if (
        /\b(?:pilot(?:ing|age)?|pilot's warrant|lead a trial crossing|(?:pilot|crossing) commission)\b/.test(
            phrase,
        ) ||
        (offshore &&
            /\b(?:guide|lead|navigate|run|open|mark|establish)\b/.test(
                phrase,
            ) &&
            /\b(?:boats?|ferry|crossing|route|channel)\b/.test(phrase) &&
            !mapping.test(phrase))
    ) {
        result.push({
            family: "commission",
            target: "pilot",
            label: "Pilot a trial crossing",
        });
    }
    if (
        (belfry.test(phrase) ||
            (offshore && /\b(?:beacon|bell|tower|watch)\b/.test(phrase))) &&
        /\b(?:repair|restore|rebuild|fix|mend|shore up|strengthen|brace|reopen|revive|restor(?:ing|ation)|repairing|take (?:up |on )?(?:the )?commission)\b/.test(
            phrase,
        )
    ) {
        result.push({
            family: "commission",
            target: "restore",
            label: "Restore the island belfry",
        });
    }
    const trading =
        /\b(?:trad(?:e|ing|er)|barter|merchant|supply exchange|trade route|commerce|stock (?:the )?(?:storehouse|market)|set up (?:a |an )?(?:market|exchange)|keep (?:the )?storehouse stocked)\b/;
    if (
        (offshore ||
            storehouse.test(phrase) ||
            /\b(?:nell|shore market|supply exchange|trade post|trade route|become (?:a |an )?(?:merchant|trader))\b/.test(
                phrase,
            )) &&
        trading.test(phrase)
    ) {
        result.push({
            family: "commission",
            target: "trade",
            label: "Establish a supply exchange",
        });
    }
    if (
        !result.length &&
        /^(?:earn|seek|take on|get|find|win|accept|undertake) (?:a |an |the )?(?:bellwake |island )?commission\b/.test(
            phrase,
        )
    ) {
        return [
            {
                family: "commission",
                target: "pilot",
                label: "Pilot a trial crossing",
            },
            {
                family: "commission",
                target: "restore",
                label: "Restore the island belfry",
            },
            {
                family: "commission",
                target: "trade",
                label: "Establish a supply exchange",
            },
        ];
    }
    return result;
}

function nominalPerson(phrase: string): Person | undefined {
    const match =
        /^(?:(?:ask|tell|say to|talk (?:to|with)|speak (?:to|with)) (mira|oren|sable|nell)\b|["\u201c]?(mira|oren|sable|nell)(?=\s*[,!?:\u2014]|\s+(?:who|what|where|when|why|how|can|could|will)\b))/.exec(
            phrase,
        );
    return (match?.[1] ?? match?.[2]) as Person | undefined;
}

function peopleIn(phrase: string): Person[] {
    return (Object.keys(people) as Person[]).filter((person) =>
        new RegExp(`\\b${person}\\b`).test(phrase),
    );
}

function writtenChoice(choice: AdventureChoice, text: string): AdventureChoice {
    if (choice.intent.kind !== "actions") return choice;
    return {
        ...choice,
        intent: {
            kind: "actions",
            value: choice.intent.value.map((command) =>
                command.op === "goal_interaction"
                    ? { ...command, text }
                    : command,
            ),
        },
    };
}

function frontierStep(id: string): boolean {
    return /^(?:frontier|survey|commission)-/.test(id);
}

function atFrontier(play: PlayView): boolean {
    const goal = play.goal;
    return (
        (goal?.status === "active" &&
            (goal.family === "survey" || goal.family === "commission")) ||
        Boolean(play.goal_evidence?.["frontier-lead"])
    );
}

function held(play: PlayView, item: string): boolean {
    const value = play.inventory[item];
    return (
        !!value &&
        typeof value === "object" &&
        !Array.isArray(value) &&
        value.owner === play.player.observer &&
        typeof value.quantity === "number" &&
        value.quantity > 0
    );
}

function expectedPlace(id: string): string {
    if (id === "frontier-lead") return "quay";
    if (
        id === "frontier-sail" ||
        ["frontier-practice", "frontier-outfit", "frontier-barter"].includes(id)
    )
        return "pier";
    if (id === "frontier-return") return "bellwake-isle";
    if (
        /^survey-(?:show|share)-oren$/.test(id) ||
        id === "commission-collect-oil" ||
        /^commission-(?:show|negotiate|close)-pilot\b/.test(id)
    )
        return "pier";
    if (
        /^survey-(?:show|share)-sable$/.test(id) ||
        /^commission-(?:show|negotiate|close)-restore\b/.test(id)
    )
        return "tower";
    return "bellwake-isle";
}

function refusal(id: string, play: PlayView): string {
    const here = play.player.self_state.location;
    const evidence = play.goal_evidence ?? {};
    const known = Boolean(evidence["frontier-lead"]);
    const where = expectedPlace(id);

    if (id === "frontier-sail") {
        if (here === "bellwake-isle") return "You're already on Bellwake Isle.";
        if (!known)
            return "Mira may know an island that the quay has yet to chart. Ask her before looking for passage.";
        if (here !== "pier")
            return "Oren sets out from the ferry pier. Go there to arrange passage.";
        return "Oren can take you once you've learned to take soundings or traded for a survey kit.";
    }
    if (id === "frontier-return" && here !== "bellwake-isle")
        return here === "pier"
            ? "You're already back at the ferry pier."
            : "The return boat leaves from the Bellwake landing.";
    if (id === "frontier-lead" && known)
        return "Mira has already put Bellwake Isle on your course. Oren can talk you through the crossing at the pier.";
    if (evidence[id] || play.goal?.progress.some((step) => step.id === id))
        return "You've already done that. Your journal records what came of it.";
    if (!known && id !== "frontier-lead")
        return "Start by asking Mira about the island you want to reach.";
    if (where !== here) {
        const label =
            where === "pier"
                ? "the ferry pier"
                : where === "tower"
                  ? "the lantern tower"
                  : where === "quay"
                    ? "Lantern Quay"
                    : "Bellwake Isle";
        return `You'll need to reach ${label} first.`;
    }
    if (id === "frontier-barter" && !held(play, "potion"))
        return "Oren takes a potion for the survey kit. You aren't carrying one.";
    if (id === "frontier-outfit")
        return "Practice reading the line with Oren or show him you already know the shore signal.";
    if (id === "survey-sound-inlet")
        return "To sound the inlet you need Oren's technique or a survey kit. Oren can help you get either at the ferry pier.";
    if (id === "survey-draft-chart")
        return "Take bearings from the landing and sound the inlet before drawing the chart.";
    if (/^survey-(?:show|share)-/.test(id)) {
        if (evidence["survey-share-oren"])
            return "Oren has the original chart at the ferry pier. Crews can use its outer landing marks in daylight.";
        if (evidence["survey-share-sable"])
            return "Sable keeps the original chart in the tower watch book.";
        return "You need a chart made from the landing notes and the inlet soundings before you can present it.";
    }
    if (
        id.startsWith("commission-show-") ||
        id.startsWith("commission-negotiate-")
    ) {
        if (id.includes("restore"))
            return 'Sable rests a hand on the watch book. "Find which brace twists when you pull the bell rope on Bellwake. Bring me what you see and we can agree on a repair."';
        if (id.includes("pilot"))
            return 'Oren points past the shoal. "Take two bearings on the outer channel from Bellwake. Show me where the current sets across it before I put a crew in your hands."';
        return 'Nell nods toward the storehouse. "Check the oil jars and the dry rack, then show me what needs replacing. I can place an order once we know what to bring."';
    }
    if (id.startsWith("commission-close-"))
        return "Complete the agreed work on Bellwake Isle before asking for sign-off.";
    if (id === "commission-stock-storehouse")
        return "Agree on the supply exchange with Nell and collect the lamp oil at the pier first.";
    if (id === "commission-collect-oil")
        return "Agree on the supply exchange with Nell before collecting Oren's crate.";
    if (id.startsWith("commission-"))
        return "Look at the commission in your journal and check which preparation is still outstanding.";
    return "That step isn't available here yet.";
}

function course(phrase: string, here: string): string | undefined {
    if (
        /^(?:sail|cross|take (?:the )?(?:boat|ferry)|get (?:on|aboard)|(?:go|head|travel|make my way|return|visit|row)(?: (?:back|out|over))?)\b/.test(
            phrase,
        ) &&
        island.test(phrase)
    ) {
        return "frontier-sail";
    }
    if (
        here === "bellwake-isle" &&
        /^(?:sail|cross|take (?:the )?(?:boat|ferry)|head|go|move|travel|make my way|return|visit|row|leave)\b/.test(
            phrase,
        ) &&
        /\b(?:back|pier|quay|mainland|oren|harbou?r|leave)\b/.test(phrase)
    ) {
        return "frontier-return";
    }
}

function dialogueTurn(
    text: string,
    phrase: string,
    scene: Scene,
    play: PlayView,
    useModel: boolean,
): FrontierTurn | undefined {
    const there = scene.people.map((person) => person.toLowerCase());
    const named = nominalPerson(phrase);
    const chartTopic =
        chart.test(phrase) ||
        /\b(?:who|whom)\b.*\b(?:help|benefit|need|use|for)\b/.test(phrase);
    const isInquiry = ask.test(phrase);
    const lead =
        isInquiry &&
        (island.test(phrase) ||
            /\b(?:uncharted|unmapped|unsurveyed|nobody (?:has )?(?:charted|mapped|surveyed)|somewhere to (?:survey|map|chart)|where (?:to|can i) (?:survey|map|chart))\b/.test(
                phrase,
            ) ||
            (chartTopic &&
                /\b(?:island|offshore|where to start|first)\b/.test(phrase))) &&
        !play.goal_evidence?.["frontier-lead"];
    const goal = play.goal;
    const workingFrontier =
        goal?.status === "active" &&
        (goal.family === "survey" || goal.family === "commission");
    const frontierTopic =
        chartTopic ||
        island.test(phrase) ||
        belfry.test(phrase) ||
        /\b(?:soundings?|survey kit|storehouse|lamp oil)\b/.test(phrase);
    if (
        !workingFrontier &&
        !lead &&
        !(atFrontier(play) && frontierTopic) &&
        named !== "nell" &&
        !there.includes("nell")
    )
        return undefined;
    if (named && !there.includes(named)) {
        const [name, where] = people[named];
        return {
            message: `${name} is at ${where}. You'll need to speak to ${name} there.`,
        };
    }
    const listener = named ?? (there.length === 1 ? there[0] : undefined);
    if (!listener)
        return {
            message: there.length
                ? "Who are you speaking to? Start with their name."
                : "Your words go unanswered. You're alone here.",
        };

    if (lead && listener === "mira") {
        const question = scene.choices.find(({ id }) => id === "frontier-lead");
        if (question) {
            const choice = writtenChoice(question, text);
            if (!useModel) return { intent: choice.intent };
            return {
                message:
                    "Mira can tell you about a place to survey. Ask her to hear the lead.",
                choices: [choice],
            };
        }
    }
    if (lead && listener !== "mira")
        return {
            message:
                "Mira keeps track of the places the quay hasn't charted. Ask her at Lantern Quay.",
        };

    const intent: Intent = {
        kind: "dialogue",
        value: { audience: [listener], text },
    };
    const chartShowing =
        /^(?:show\b|(?:oren|sable|nell)\s*[,!:]\s*(?:here is|take a look at)\b)/.test(
            phrase,
        ) && chart.test(phrase);
    const report = chartShowing
        ? `survey-show-${listener}`
        : witnessedReport(phrase, listener, play);
    const brief = scene.choices.find(({ id }) => id === report);
    if (brief) {
        return {
            message: chartShowing
                ? "You can show the chart while keeping it with you."
                : "This conversation can advance your commission. Confirm the step or just speak.",
            choices: [
                writtenChoice(brief, text),
                { id: "frontier-speak", label: "Just speak", intent },
            ],
        };
    }
    if (useModel) {
        return {
            intent: { kind: "free_text", value: { kind: "dialogue", text } },
            confirmation: [
                {
                    id: "frontier-speak",
                    label: `Speak to ${scene.people[there.indexOf(listener)]}`,
                    intent,
                },
            ],
        };
    }
    return { intent };
}

function chartActions(phrase: string, scene: Scene, holdingChart: boolean) {
    if (
        !/^(?:show|present|share|give|hand|deliver|bring|keep|offer|copy|use|let .* use|make (?:a |the )?copy)\b/.test(
            phrase,
        ) ||
        !(
            chart.test(phrase) ||
            (holdingChart && /\b(?:it|that)\b/.test(phrase))
        )
    )
        return [];

    const named = peopleIn(phrase);
    if (/^(?:show|present)\b/.test(phrase)) {
        const recipients = named.length
            ? named
            : scene.people.map((person) => person.toLowerCase());
        return recipients
            .filter((person) => person !== "mira")
            .map((person) => `survey-show-${person}`);
    }

    if (named.length)
        return named
            .filter((person) => person === "oren" || person === "sable")
            .map((person) => `survey-share-${person}`);

    const ferry =
        /\b(?:ferry|pilot|mariners?|boat crews?|market|public|traders?)\b/.test(
            phrase,
        );
    const watch =
        /\b(?:keepers?|watch|private|restricted|confidential|hide|withhold|safe ?guard)\b/.test(
            phrase,
        );
    if (ferry === watch) return ["survey-share-oren", "survey-share-sable"];
    return [ferry ? "survey-share-oren" : "survey-share-sable"];
}

function surveyActions(phrase: string, here: string, play: PlayView): string[] {
    const found: string[] = [];
    if (
        /\b(?:draft|draw|make|write|compile|finish|sketch|plot|prepare|put .*on|put .*together)\b/.test(
            phrase,
        ) &&
        chart.test(phrase)
    )
        found.push("survey-draft-chart");
    const sound =
        /^(?:sound|take|measure|map|check|find|test|gauge|read|use|try|verify|estimate|record|work out|see how|probe)\b/.test(
            phrase,
        );
    if (
        soundMethod.test(phrase) ||
        (sound && soundings.test(phrase)) ||
        (/^sound\b/.test(phrase) && channel.test(phrase))
    )
        found.push("survey-sound-inlet");
    if (
        inspect.test(phrase) &&
        landing.test(phrase) &&
        (!found.includes("survey-sound-inlet") ||
            /\b(?:bearings?|landmarks?)\b/.test(phrase)) &&
        (!soundMethod.test(phrase) ||
            /\b(?:landing|shoreline|bearings?|landmarks?)\b/.test(phrase)) &&
        (here === "bellwake-isle" ||
            island.test(phrase) ||
            /\b(?:bearings?|shoreline)\b/.test(phrase) ||
            play.goal?.family === "survey")
    )
        found.push("survey-inspect-landing");
    return found;
}

function commissionActions(phrase: string, play: PlayView): string[] {
    const target = play.goal?.target;
    const close =
        /^(?:close|report|finish|complete|claim|sign|have .* sign|ask .* to sign|request|collect|receive|get|check in|turn in)\b/;
    const seeing =
        /\b(?:evidence|findings|proof|notes?|plan|observations?|measurements?|readings?|chart|bearings?|sketch|the twist|dry rack|empty (?:oil )?jars?)\b/;
    const terms =
        /\b(?:terms|deal|commission|proposal|i can|i'll|i will|in exchange|in return|if (?:you|i|we)|with (?:you|nell) (?:watching|as a witness))\b/;
    if (target === "pilot") {
        if (
            close.test(phrase) &&
            /\b(?:sign(?:-?off)?|warrant|finished|trial|crossing|report|commission)\b/.test(
                phrase,
            ) &&
            !seeing.test(phrase)
        )
            return ["commission-close-pilot"];
        if (show.test(phrase) && seeing.test(phrase) && !offer.test(phrase))
            return ["commission-show-pilot-evidence"];
        if (
            offer.test(phrase) &&
            (pilotWords.test(phrase) ||
                terms.test(phrase) ||
                peopleIn(phrase).includes("oren"))
        )
            return ["commission-negotiate-pilot"];
        if (
            /^(?:set|place|lay|mark|put|install|stake|line up|light|hang)\b/.test(
                phrase,
            ) &&
            /\b(?:marks?|markers?|posts?|buoys?|flags?|channel)\b/.test(phrase)
        )
            return ["commission-set-channel-marks"];
        if (
            /^(?:run|trial|test|pilot|guide|navigate|take|bring|make|steer|lead)\b/.test(
                phrase,
            ) &&
            /\b(?:crossing|trial|ferry|boats?|skiff|through)\b/.test(phrase)
        )
            return ["commission-run-pilot-crossing"];
        if (inspect.test(phrase) && channel.test(phrase))
            return ["commission-check-pilot-channel"];
    }
    if (target === "restore") {
        if (
            close.test(phrase) &&
            /\b(?:sign(?:-?off)?|finished|commission|repairs?|report|restoration|bell test)\b/.test(
                phrase,
            ) &&
            !seeing.test(phrase)
        )
            return ["commission-close-restore"];
        if (show.test(phrase) && seeing.test(phrase) && !offer.test(phrase))
            return ["commission-show-restore-evidence"];
        if (
            offer.test(phrase) &&
            (restoreWords.test(phrase) ||
                terms.test(phrase) ||
                peopleIn(phrase).includes("sable"))
        )
            return ["commission-negotiate-restore"];
        if (
            /^(?:brace|repair|shore up|strengthen|lash|secure|mend|fix|restore|stabilize)\b/.test(
                phrase,
            ) &&
            restoreWords.test(phrase)
        )
            return ["commission-brace-belfry"];
        if (inspect.test(phrase) && restoreWords.test(phrase))
            return ["commission-inspect-belfry"];
    }
    if (target === "trade") {
        if (
            /^(?:collect|fetch|pick up|get|load|take|carry)\b/.test(phrase) &&
            /\b(?:lamp oil|oil|crate)\b/.test(phrase) &&
            !/\b(?:nell|storehouse)\b/.test(phrase)
        )
            return ["commission-collect-oil"];
        if (
            /^(?:deliver|bring|give|hand|carry|stock|fill|put|unload|supply)\b/.test(
                phrase,
            ) &&
            tradeWords.test(phrase)
        )
            return ["commission-stock-storehouse"];
        if (show.test(phrase) && seeing.test(phrase) && !offer.test(phrase))
            return ["commission-show-trade-evidence"];
        if (
            offer.test(phrase) &&
            (tradeWords.test(phrase) ||
                terms.test(phrase) ||
                peopleIn(phrase).includes("nell"))
        )
            return ["commission-negotiate-trade"];
        if (inspect.test(phrase) && tradeWords.test(phrase))
            return ["commission-check-storehouse"];
    }
    return [];
}

function witnessedReport(
    phrase: string,
    listener: string,
    play: PlayView,
): string | undefined {
    if (play.goal?.family !== "commission" || play.goal.status !== "active")
        return;
    const target = play.goal.target;
    const contact =
        target === "pilot" ? "oren" : target === "restore" ? "sable" : "nell";
    if (listener !== contact) return;
    if (
        target !== "trade" &&
        /^ask\b.*\b(?:sign|sign off|approve)\b/.test(phrase)
    )
        return `commission-close-${target}`;

    const delivered =
        /^(?:tell|report|show|present|give)\b/.test(phrase) ||
        /^(?:mira|oren|sable|nell)\s*[,!:]\s*(?:here (?:is|are)|i (?:found|checked|measured|watched|ran|tested|finished))\b/.test(
            phrase,
        );
    if (!delivered) return;

    if (
        target === "pilot" &&
        /\b(?:nell (?:saw|witnessed)|(?:ran|finished|witnessed|completed) (?:the )?(?:trial|crossing)|trial crossing)\b/.test(
            phrase,
        )
    )
        return "commission-close-pilot";
    if (
        target === "restore" &&
        /\b(?:bell test|tested (?:the )?(?:bell|brace)|brace held|frame held)\b/.test(
            phrase,
        )
    )
        return "commission-close-restore";
    if (
        target === "pilot" &&
        /\b(?:bearings?|current|outer (?:posts?|channel)|depths?|readings?|evidence)\b/.test(
            phrase,
        )
    )
        return "commission-show-pilot-evidence";
    if (
        target === "restore" &&
        /\b(?:twist|socket|upright|loose|evidence|findings?)\b/.test(phrase)
    )
        return "commission-show-restore-evidence";
    if (
        target === "trade" &&
        /\b(?:empty|damp|dry rack|shelf|oil jars?|evidence|findings?)\b/.test(
            phrase,
        )
    )
        return "commission-show-trade-evidence";
}

function frontierActions(
    phrase: string,
    here: string,
    play: PlayView,
): string[] {
    const route = course(phrase, here);
    if (route) return [route];
    if (
        /^(?:barter|trade|buy|exchange|pay|offer)\b/.test(phrase) &&
        /\b(?:potion|survey (?:kit|gear)|sounding (?:kit|gear))\b/.test(
            phrase,
        ) &&
        (here === "pier" || peopleIn(phrase).includes("oren"))
    )
        return ["frontier-barter"];
    if (
        /^(?:learn|borrow|get|take|train|study|have .*teach)\b/.test(phrase) &&
        (soundings.test(phrase) ||
            /\b(?:sounding|survey) (?:kit|gear|lesson)\b/.test(phrase))
    )
        return ["frontier-outfit"];
    if (
        /^(?:practice|practise|rehearse|try|train)\b/.test(phrase) &&
        (soundings.test(phrase) ||
            /\b(?:line|knots|technique)\b/.test(phrase)) &&
        here === "pier"
    )
        return ["frontier-practice"];
    if (play.goal?.status === "active" && play.goal.family === "commission")
        return commissionActions(phrase, play);
    if (play.goal?.family === "survey")
        return surveyActions(phrase, here, play);
    return [];
}

export function resolveFrontierTurn(
    text: string,
    phrase: string,
    kind: Kind,
    scene: Scene,
    play: PlayView,
    useModel = false,
): FrontierTurn | undefined {
    const exchange = recognizeFrontierExchange(
        text,
        phrase,
        kind,
        scene.choices,
        play,
    );
    if (exchange) return exchange;
    if (kind === "dialogue")
        return dialogueTurn(text, phrase, scene, play, useModel);

    const here = play.player.self_state.location;
    const available = scene.choices.filter(({ id }) => frontierStep(id));
    if (!atFrontier(play) && !available.length && !island.test(phrase))
        return undefined;

    if (
        /^(?:don't|do not|won't|will not|decide not to|hold off|stop|avoid|refuse|imagine|pretend|suppose|wonder (?:if|whether))\b/.test(
            phrase,
        )
    )
        return {
            message: "Tell me which action you want to take when you're ready.",
        };
    if (/^(?:swim|teleport|fly|conjure)\b/.test(phrase) && island.test(phrase))
        return {
            message:
                "The shoal makes that approach unsafe. Arrange a boat with Oren at the ferry pier.",
        };
    if (
        /^(?:eat|drink|consume|burn|discard|dump|drop|throw (?:out|away)|toss|sell|destroy|tear up|shred|scrap|smash)\b/.test(
            phrase,
        )
    ) {
        if (
            chart.test(phrase) ||
            /\b(?:field ?notes|soundings?|survey papers?)\b/.test(phrase)
        )
            return {
                message:
                    "Those records are needed for the survey. Keep the notes for your chart, or give the finished chart to Oren or Sable.",
            };
        if (/\b(?:lamp oil|oil|crate)\b/.test(phrase))
            return {
                message:
                    "The lamp oil belongs on Nell's dry shelf. Bring the sealed crate to her at the storehouse.",
            };
    }

    const exact = available.filter(({ label }) => phrase === turnPhrase(label));
    const holdingChart = held(play, "bellwake-survey-chart");
    if (
        holdingChart &&
        /^keep\b.*\b(?:to myself|in my (?:pack|bag)|for myself)\b/.test(
            phrase,
        ) &&
        chart.test(phrase)
    ) {
        return {
            message:
                "The chart stays in your pack. You can take it out when someone asks to see it.",
        };
    }
    let ids = chartActions(phrase, scene, holdingChart);
    if (!ids.length) ids = frontierActions(phrase, here, play);
    if (
        !ids.length &&
        !exact.length &&
        /^(?:inspect|examine|check|look(?: around)?|investigate)(?: (?:it|that|here))?$/.test(
            phrase,
        )
    ) {
        ids = available
            .map(({ id }) => id)
            .filter((id) => /-(?:inspect|check)-/.test(id));
    }
    if (
        !ids.length &&
        !exact.length &&
        holdingChart &&
        /^(?:give|hand|deliver|offer)\b/.test(phrase) &&
        chart.test(phrase)
    ) {
        return {
            message:
                "Oren maintains the ferry charts and Sable keeps the watch records. Choose one of them to receive the original.",
        };
    }
    if (!ids.length && !exact.length) {
        const impossible = actionRefusal(phrase, play, scene.people);
        return impossible ? { message: impossible } : undefined;
    }
    if (
        ids.includes("survey-sound-inlet") &&
        /\b(?:sonar|laser|radar|magic|telekinesis|div(?:e|ing)|swim(?:ming)?)\b/.test(
            phrase,
        )
    ) {
        return {
            message:
                "The reading has to come from gear you can handle at the inlet. Use Oren's technique or a survey kit.",
        };
    }
    const legal = exact.length
        ? exact
        : available.filter(({ id }) => ids.includes(id));
    if (
        !exact.length &&
        ids.length === 2 &&
        ids.every((id) => id.startsWith("survey-share-")) &&
        holdingChart
    ) {
        const destinations = [
            {
                step: "survey-share-oren",
                travel:
                    here === "bellwake-isle" ? "frontier-return" : "go-pier",
                label: "Find Oren at the ferry pier",
            },
            {
                step: "survey-share-sable",
                travel: "go-tower",
                label: "Find Sable at the lantern tower",
            },
        ];
        const choices = destinations.flatMap(({ step, travel, label }) => {
            const share = legal.find(({ id }) => id === step);
            if (share) return [writtenChoice(share, text)];
            const route = scene.choices.find(({ id }) => id === travel);
            return route ? [{ ...route, label }] : [];
        });
        return {
            message:
                "Who should use your chart? Oren can share the landing with ferry crews. Sable can keep the inlet soundings for the tower watch.",
            choices: choices.length ? choices : undefined,
        };
    }
    if (!legal.length) return { message: refusal(ids[0], play) };
    const choices = legal.map((choice) => writtenChoice(choice, text));
    if (choices.length > 1)
        return { message: "Which step do you want to take first?", choices };
    const [choice] = choices;
    const consequential =
        /^(?:frontier-barter$|survey-share-|commission-(?:negotiate-|collect-oil$|stock-storehouse$))/.test(
            choice.id,
        );
    const compound =
        /;|\b(?:and then|after that|as well as|before i|or else|and (?:sell|give|trade|discard|accept|sign|return|sail|repair|stock|claim))\b/.test(
            phrase,
        );
    if (!useModel && !consequential && !compound)
        return { intent: choice.intent };
    if (
        choice.id.startsWith("survey-share-") &&
        /^(?:share|use|let .* use|give .* a copy|copy)\b/.test(phrase)
    ) {
        const listener = choice.id === "survey-share-oren" ? "oren" : "sable";
        const showing = available.find(
            ({ id }) => id === `survey-show-${listener}`,
        );
        if (showing) {
            return {
                message:
                    "Do you want to show the chart privately or give them the original?",
                choices: [writtenChoice(showing, text), choice],
            };
        }
    }
    return {
        message: choice.id.startsWith("commission-negotiate-")
            ? "Review the terms they can agree to before you accept."
            : compound
              ? "Take one step at a time. Confirm the step to take first."
              : useModel
                ? "This step is available as a story action. Confirm to take it."
                : "Confirm the action you want to take.",
        choices,
    };
}
