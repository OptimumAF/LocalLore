import type { AdventureChoice } from "./lantern-adventure";
import type { Intent, PlayView } from "./model";
import { speechClause, turnClausePairs, turnPhrase } from "./natural-turn";
import {
    npcKnows,
    playerKnows,
    skillAbilities,
    skillChoice,
    skillPeople,
    skillWorkLocation,
    type SkillAbility,
    type SkillAction,
    type SkillPerson,
} from "./skill-world";

type SkillRole = "learn" | "teach" | "work";
type SkillSlot = "person" | "ability" | "approach";
type SkillTarget = { person: SkillPerson; ability: SkillAbility };
export type SkillAnswers = Partial<Record<SkillSlot, string>>;
export type SkillQuestion = {
    slot: SkillSlot;
    message: string;
    options: { target: string; label: string }[];
};

const people = Object.keys(skillPeople) as SkillPerson[];
const abilities = Object.keys(skillAbilities) as SkillAbility[];
const personWords: Record<SkillPerson, RegExp> = {
    mira: /\b(?:mira|quay keeper)\b/,
    sable: /\b(?:sable|tower keeper|lighthouse keeper)\b/,
    oren: /\b(?:oren|ferryman|ferry keeper|ferry pilot|boatman)\b/,
    nell: /\b(?:nell|island keeper|bellwake keeper)\b/,
};
const abilityWords: Record<SkillAbility, RegExp> = {
    steady: /\b(?:steady|steadiness|balance|composure|bracing technique|(?:stand|plant (?:your|my|their) feet) firm|keep (?:your|my|their) footing)\b/,
    beacon: /\b(?:beacon|lighthouse|tower (?:lamp|light|signal)|lens technique|lens alignment|keeper'?s trick)\b/,
    "shore-signal":
        /\b(?:shore[ -]signals?|ferry signals?|lamp codes?|ferry codes?|shore[ -]lamps?|shutter signals?|two (?:low )?flashes|signal(?:ing|ling)? (?:for |to )?(?:the )?(?:ferry|ferryman))\b/,
    soundings:
        /\b(?:soundings?|sound(?:ing)? the bottom|water depth|depths?|lead[ -]line|plumb[ -]line|weighted (?:cord|line|rope)|how deep)\b/,
    cartography:
        /\b(?:cartograph(?:y|ic)|chart[ -]?(?:making|reading|drawing)|map[ -]?(?:making|reading)|(?:read(?:ing)?|mak(?:e|ing)|draw(?:ing)?|draft(?:ing)?|plot(?:ting)?) (?:an? |the )?(?:nautical |survey )?(?:charts?|maps?))\b/,
};
const workWords: Partial<Record<SkillAbility, RegExp>> = {
    steady: /\b(?:guide ropes?|braces?|lashings?)\b|\b(?:stabili[sz]\w*|secur\w*|reinforc\w*|shore up|brace|steady)\b.*\b(?:tower|stairs?|frame|walkway|catwalk|rail)\b|\b(?:tower|stairs?|walkway|catwalk|tower path)\b.*\bsafe\b|\bsafe (?:to |for )?\b.*\b(?:reach|climb|use)\b.*\b(?:tower|stairs?|walkway|catwalk)\b/,
    beacon: /\b(?:re-?light|light|ignite|restore|tend|keep)\b.*\b(?:beacon|lighthouse|tower (?:lamp|light)|lens|(?:lamp|light) (?:burning|going|on|lit))\b|\b(?:beacon|tower light|lighthouse)\b.*\b(?:working|going|lit)\b/,
    "shore-signal":
        /\b(?:crossing|harbou?r mouth|inner channel|people across|safely across|far landing|signal (?:the )?boats)\b|\b(?:run|guide|lead|pilot|signal|bring|send|get|operate) (?:\w+ ){0,4}ferr(?:y|ies)\b(?! pier\b)|\b(?:bring|guide|lead|get|send|take|help)\b.*\b(?:boats?|crew|people|families|fishermen|passengers)\b.*\b(?:home|across|to shore|off the pier|off the quay)\b/,
};
const mooring =
    /\b(?:moorings?|berths?|anchorages?|tie[ -]up (?:point|spot)|(?:boats?|ferr(?:y|ies)|crews?) (?:can |could |may )?(?:tie up|moor|anchor))\b/;
const soundingWork =
    /\b(?:check|test|measure|gauge|sound|verify|establish|inspect|choose|take soundings|see (?:if|how deep)|make .* safe|use|handle|clear)\b/;
const withNell = /\bwith nell\b/;
const frontierJob =
    /\b(?:bellwake|(?:offshore|outer|uncharted) (?:isle|island)|belfry)\b/;
const lessonExchange =
    /\b(?:lessons?|apprentices?(?:hip)?|pupils?|mentorship|teach|tutor|coach|train (?:\w+ in|\w+ how)|demonstrate|rehearse with|show .* how|give .* a try)\b/;
const explicitProfessionExchange =
    /\b(?:show|ask) (?:mira|sable|oren|nell) (?:about )?(?:soundings|cartography|chart[ -](?:making|reading))\b/;
const meetingPlaces = {
    quay: "Lantern Quay",
    tower: "the lantern tower",
    pier: "the ferry pier",
    "bellwake-isle": "Bellwake Isle",
};

const teacherWords =
    /\b(?:be(?:come)?|work as|train as)\s+(?:an?\s+)?(?:teacher|mentor|instructor|tutor)\b|\b(?:take (?:on )?|find|accept|mentor|look for|train|coach|guide)\s+(?:on )?(?:an?|my|the|someone as (?:an?|my))\s+(?:\w+\s+)?(?:apprentice|pupil|student|trainee)\b/;
const learnerWords =
    /\b(?:be(?:come)?|work as|train as|study as)\s+(?:\w+'s |an? |the )?(?:apprentice|pupil|student|trainee)\b|\b(?:apprentice (?:myself )?(?:to|under|with)|study under|take (?:a |some )?lessons? from|learn from|study with|train under)\b|\b(?:take|accept|train) me as (?:an?|your|their|his|her) apprentice\b/;
const passOnWords =
    /\b(?:pass (?:it |what i know |what i learned |my \w+ )?on|pass on|take (?:someone|them|her|him) under my wing|share (?:what i (?:know|learned)|my technique)|teach|tutor|coach|train|show (?:mira|sable|oren|nell|someone|an? apprentice) how)\b/;
const showSomeone = /\bshow (?:mira|sable|oren|nell|someone|an? apprentice)\b/;
const learnWords =
    /\b(?:learn|study under|study with|take (?:a |some )?lessons?|get (?:lessons?|training)|pick up|master|teach me|tutor me|train me|show me)\b/;
const helpWords =
    /\b(?:ask|get|have|enlist|recruit|bring in|find|hire|rely on|work with|work alongside|partner with|call on|let|see if|a hand from|help from|help of|leave (?:it|the work|the job) (?:with|to)|use|put .* to work|turn to)\b/;
const someone =
    /\b(?:someone|somebody|whoever|anyone|one of the keepers|a keeper|an? expert|an? experienced (?:keeper|pilot|ferryman|person)|the apprentice|my apprentice|the person who|the one who|the keeper who)\b/;
const expertise =
    /\b(?:skills?|skilled|experience[d]?|expertise|know-how|training|trained|who knows?|what (?:he|she|they|my apprentice) (?:knows?|learned)|what (?:i |we )?taught)\b/;
const workVerb =
    /\b(?:do|handle|finish|take over|take charge|put to work|use|apply|set up|rig|lash|tie|relight|re-light|light|run|guide|lead|navigate|signal|ferry|secure|repair|fix|mend|stabili[sz]e|brace|restore|tend|keep|operate|hold|bring|send|get|help|make|open|find .*crossing)\b/;
const referralWords =
    /\b(?:who|which person)\b.*\b(?:wants?|needs?|could|would)\b.*\b(?:learn|practice|be taught|take lessons|help with|guidance in)\b/;
const character = "(?:mira|sable|oren|nell)";
const roleTarget: Record<SkillRole, RegExp> = {
    learn: new RegExp(
        `\\b(?:from|under|with) (${character})\\b|\\b(${character})'s (?:apprentice|student|pupil|trainee)\\b`,
    ),
    teach: new RegExp(
        `\\b(?:teach|train|tutor|coach|show|mentor|demonstrate to|pass .+? to) (${character})\\b|\\b(${character}) as (?:my|an?) (?:first )?(?:apprentice|student|pupil|trainee)\\b`,
    ),
    work: new RegExp(
        `\\b(?:ask|have|let|enlist|recruit|bring in|work with|call on|rely on|turn to|get(?= ${character} to)) (${character})\\b|\\b(${character})'s (?:skill|experience|expertise|know-how|training)\\b`,
    ),
};
const askingAdvice = new RegExp(
    `\\b(?:ask|consult|talk to|speak with) ${character} (?:about|what|how|when|where|why|whether i|if i)\\b`,
);
const passenger = new RegExp(
    `\\b(?:get|bring|carry|lead|take|ferry|escort|evacuate|guide) ${character} (?:safely |over )?(?:across|home|to shore|off the (?:pier|quay))\\b`,
);

function hasEvidence(
    play: PlayView,
    action: SkillAction,
    person: SkillPerson,
    ability: SkillAbility,
): boolean {
    return Boolean(
        play.goal_evidence?.[`skill-${action}:${person}:${ability}`],
    );
}

function profession(
    ability: SkillAbility,
): ability is "soundings" | "cartography" {
    return ability === "soundings" || ability === "cartography";
}

function visibleAbility(play: PlayView, ability: SkillAbility) {
    return (
        !profession(ability) ||
        playerKnows(play, ability) ||
        people.some((person) => npcKnows(play, person, ability))
    );
}

function professionLead(ability: "soundings" | "cartography") {
    return ability === "soundings"
        ? "Take the sounding line with Oren at the ferry pier to learn Soundings."
        : "Survey Bellwake and draw a chart from your findings to learn Cartography.";
}

function peopleIn(phrase: string) {
    return people.filter((person) => personWords[person].test(phrase));
}

function personFor(phrase: string, role: SkillRole) {
    const match = roleTarget[role].exec(phrase);
    return (match?.[1] ?? match?.[2]) as SkillPerson | undefined;
}

function abilitiesIn(phrase: string) {
    return abilities.filter((ability) => abilityWords[ability].test(phrase));
}

function currentTarget(play: PlayView, role?: SkillRole): SkillTarget | null {
    const goal = play.goal;
    if (!goal || goal.status === "abandoned" || (role && goal.family !== role))
        return null;
    const [person, ability] = goal.target.split(":");
    return Object.hasOwn(skillPeople, person) &&
        Object.hasOwn(skillAbilities, ability)
        ? { person: person as SkillPerson, ability: ability as SkillAbility }
        : null;
}

function currentPeople(peopleHere: readonly string[]) {
    return people.filter((person) =>
        peopleHere.includes(skillPeople[person].name),
    );
}

function recentLesson(
    play: PlayView,
    here: SkillPerson[],
    role: "teach" | "learn",
): SkillTarget | undefined {
    const evidence = play.goal_evidence ?? {};
    return here
        .flatMap((person) =>
            abilities
                .filter(
                    (ability) =>
                        npcKnows(play, person, ability) === (role === "learn"),
                )
                .flatMap((ability) => {
                    const actions =
                        role === "learn"
                            ? ["ask", "agree", "demonstrate"]
                            : ["ask", "teach"];
                    const latest = Math.max(
                        ...actions.map(
                            (action) =>
                                evidence[
                                    `skill-${action}:${person}:${ability}`
                                ] ?? 0,
                        ),
                    );
                    return latest ? [{ person, ability, latest }] : [];
                }),
        )
        .sort((a, b) => b.latest - a.latest)[0];
}

function considerWork(
    phrase: string,
    named: SkillPerson[],
    lesson?: SkillTarget | null,
) {
    if (askingAdvice.test(phrase)) return false;
    const jobs = requestedWork(phrase);
    const hasJob = jobs.length > 0;
    const delegated =
        (jobs.includes("soundings") && withNell.test(phrase)) ||
        (helpWords.test(phrase) &&
            (named.length > 0 || someone.test(phrase)) &&
            (!passenger.test(phrase) || Boolean(personFor(phrase, "work"))));
    const addressed =
        /^(?:["\u201c])?(?:mira|oren|sable|nell)\s*[,!:?\u2014]|\b(?:mira|oren|sable|nell) (?:can|could|will|should|would|to)\b/.test(
            phrase,
        );
    return (
        ((delegated || addressed) && hasJob) ||
        ((delegated || addressed || Boolean(lesson)) &&
            expertise.test(phrase) &&
            (hasJob || workVerb.test(phrase)))
    );
}

function candidatesFor(play: PlayView, role: SkillRole): SkillTarget[] {
    const eligible = people.filter(
        (person) => person !== "nell" || play.goal_evidence?.["frontier-sail"],
    );
    return eligible.flatMap((person) => {
        return abilities
            .filter((ability) => visibleAbility(play, ability))
            .filter((ability) =>
                role === "work"
                    ? skillWorkLocation(ability) ===
                      skillPeople[person].location
                    : npcKnows(play, person, ability) === (role === "learn"),
            )
            .map((ability) => ({ person, ability }));
    });
}

function workAbilities(phrase: string) {
    const job = requestedWork(phrase);
    return job.length ? job : abilitiesIn(phrase);
}

function askFor(
    slot: "person" | "ability",
    role: SkillRole,
    targets: string[],
): SkillQuestion {
    if (slot === "person") {
        return {
            slot,
            message: {
                learn: "Who would you like to learn from?",
                teach: "Who would you like to teach?",
                work: "Whose help would you like with the work?",
            }[role],
            options: targets.map((target) => ({
                target,
                label: skillPeople[target as SkillPerson].name,
            })),
        };
    }
    return {
        slot,
        message: {
            learn: "Which skill would you like to learn?",
            teach: "Which skill would you like to pass on?",
            work: "Which skill should they put to work?",
        }[role],
        options: targets.map((target) => ({
            target,
            label: skillAbilities[target as SkillAbility],
        })),
    };
}

export function readSkillAnswer(question: SkillQuestion, answer: string) {
    const phrase = turnPhrase(answer).replace(/^(?:the|a|an) /, "");
    const direct = question.options.find(({ target, label }) =>
        [target, label].some((value) => value.toLowerCase() === phrase),
    );
    if (direct) return direct.target;
    if (question.slot === "approach") {
        if (/\b(?:myself|on my own|do it myself|i will|i'll)\b/.test(phrase))
            return "own";
        if (
            peopleIn(phrase).length ||
            /\b(?:help|someone|someone else|enlist|cooperate)\b/.test(phrase)
        )
            return "help";
        return undefined;
    }
    const aliases =
        question.slot === "person" ? peopleIn(phrase) : abilitiesIn(phrase);
    const matching = question.options.filter(({ target }) =>
        aliases.some((value) => value === target),
    );
    return matching.length === 1 ? matching[0].target : undefined;
}

function requestedWork(phrase: string): SkillAbility[] {
    if (askingAdvice.test(phrase)) return [];
    const [job] = phrase.split(
        /\s+(?:so(?: that)?|in order to|to make sure)\s+/,
        1,
    );
    if (mooring.test(job) && soundingWork.test(job)) return ["soundings"];
    const safeTowerRoute =
        /\b(?:safe|safer) (?:way|passage|footing|route|path|access)\b/.test(
            job,
        ) &&
        /\b(?:tower|catwalk)\b/.test(job) &&
        !workWords["shore-signal"]?.test(job);
    if (frontierJob.test(phrase) || (!safeTowerRoute && !workVerb.test(job)))
        return [];
    const requested: SkillAbility[] = [];
    for (const ability of abilities) {
        if (workWords[ability]?.test(job)) requested.push(ability);
    }
    if (safeTowerRoute && !requested.includes("steady"))
        requested.push("steady");
    if (
        /\b(?:beacon|tower light|lighthouse|lens)\b/.test(job) &&
        /\b(?:repair|fix|mend)\b/.test(job) &&
        !requested.includes("beacon")
    ) {
        requested.push("beacon");
    }
    if (
        /\b(?:tower|stairs?|walkway|catwalk)\b/.test(job) &&
        /\b(?:repair|fix|mend)\b/.test(job) &&
        !requested.includes("steady") &&
        !requested.includes("beacon")
    ) {
        requested.push("steady");
    }
    return requested;
}

function approachQuestion(play: PlayView, jobs: SkillAbility[]): SkillQuestion {
    const pupils = candidatesFor(play, "work").filter(
        ({ person, ability }) =>
            jobs.includes(ability) &&
            hasEvidence(play, "attempt", person, ability),
    );
    const [pupil] = pupils;
    const helper =
        pupils.length === 1
            ? skillPeople[pupil.person].name
            : "someone with the skill";
    const helpLabel =
        pupils.length === 1 ? `Ask ${helper} for help` : "Ask for skilled help";
    return {
        slot: "approach",
        message: `Will you take the job on yourself or ask ${helper}?`,
        options: [
            { target: "own", label: "Take the job on myself" },
            { target: "help", label: helpLabel },
        ],
    };
}

export function resolveSkillAmbition(
    phrase: string,
    play: PlayView,
    answers: SkillAnswers = {},
):
    | { family: SkillRole | "tower" | "passage"; target: string }
    | { question: SkillQuestion }
    | null {
    const named = peopleIn(phrase);
    const knownAbility = abilitiesIn(phrase);
    const jobs = requestedWork(phrase);
    const mooringJob = jobs.includes("soundings");
    const explicitProfession =
        lessonExchange.test(phrase) || explicitProfessionExchange.test(phrase);
    if (
        !mooringJob &&
        knownAbility.length &&
        knownAbility.every(profession) &&
        !explicitProfession &&
        !named.some((person) =>
            knownAbility.some((ability) => npcKnows(play, person, ability)),
        )
    )
        return null;
    const oldWatch = /\b(?:next watch|new watch|keepers as a group)\b/.test(
        phrase,
    );
    let role: SkillRole | undefined;
    if (
        learnerWords.test(phrase) ||
        (learnWords.test(phrase) &&
            (knownAbility.length ||
                /\b(?:a new skill|technique|lessons?|training)\b/.test(phrase)))
    ) {
        role = "learn";
    } else if (
        teacherWords.test(phrase) ||
        (!oldWatch &&
            (passOnWords.test(phrase) ||
                (knownAbility.length > 0 && showSomeone.test(phrase))) &&
            (knownAbility.length ||
                /\b(?:skills?|apprentice|pupil|student|someone i can teach|what i (?:know|learned))\b/.test(
                    phrase,
                )))
    ) {
        role = "teach";
    } else if (
        (mooringJob || !frontierJob.test(phrase)) &&
        considerWork(phrase, named)
    ) {
        role = "work";
    }
    if (
        !role &&
        jobs.length &&
        !mooringJob &&
        !/\b(?:myself|on my own|without (?:any )?help)\b/.test(phrase)
    ) {
        if (answers.approach === "help") role = "work";
        else if (answers.approach === "own") {
            const [job] = jobs;
            if (job === "shore-signal") {
                return {
                    family: "passage",
                    target:
                        passenger.test(phrase) && named.length === 1
                            ? named[0]
                            : "people",
                };
            }
            return {
                family: "tower",
                target: job === "steady" ? "tower" : "beacon",
            };
        } else {
            return { question: approachQuestion(play, jobs) };
        }
    }
    if (!role) return null;

    const unearned = (
        role === "work" && mooringJob ? ["soundings" as const] : knownAbility
    ).find((ability) => profession(ability) && !visibleAbility(play, ability));
    if (unearned && profession(unearned)) {
        return {
            question: {
                slot: "ability",
                message: professionLead(unearned),
                options: [],
            },
        };
    }

    if (
        role === "teach" &&
        teacherWords.test(phrase) &&
        !named.length &&
        !knownAbility.length &&
        !answers.person &&
        !answers.ability &&
        !/\b(?:who|which|about|in a particular)\b/.test(phrase)
    ) {
        if (!npcKnows(play, "sable", "steady"))
            return { family: "teach", target: "sable:steady" };
        const teachable = candidatesFor(play, "teach").filter(({ ability }) =>
            playerKnows(play, ability),
        );
        if (teachable.length === 1) {
            const [{ person, ability }] = teachable;
            return { family: "teach", target: `${person}:${ability}` };
        }
        if (teachable.length > 1)
            return {
                question: askFor("person", "teach", [
                    ...new Set(teachable.map(({ person }) => person)),
                ]),
            };
    }

    const intended =
        (answers.person as SkillPerson | undefined) ?? personFor(phrase, role);
    const namedPerson = intended
        ? [intended]
        : answers.approach === "help"
          ? []
          : named;
    const requested = answers.ability
        ? [answers.ability as SkillAbility]
        : role === "work"
          ? workAbilities(phrase)
          : knownAbility;
    const candidates = candidatesFor(play, role);
    const byPerson = namedPerson.length
        ? candidates.filter(({ person }) => namedPerson.includes(person))
        : candidates;
    const matches = requested.length
        ? byPerson.filter(({ ability }) => requested.includes(ability))
        : byPerson;
    if (matches.length === 1) {
        const { person, ability } = matches[0];
        return { family: role, target: `${person}:${ability}` };
    }
    if (!matches.length) {
        const possible = requested.length
            ? candidates.filter(({ ability }) => requested.includes(ability))
            : [];
        if (possible.length || !byPerson.length) {
            const peopleWithSkill = [
                ...new Set(
                    (possible.length ? possible : candidates).map(
                        ({ person }) => person,
                    ),
                ),
            ];
            return { question: askFor("person", role, peopleWithSkill) };
        }
        return {
            question: askFor("ability", role, [
                ...new Set(byPerson.map(({ ability }) => ability)),
            ]),
        };
    }
    const availablePeople = [...new Set(matches.map(({ person }) => person))];
    if (availablePeople.length > 1)
        return { question: askFor("person", role, availablePeople) };
    return {
        question: askFor("ability", role, [
            ...new Set(matches.map(({ ability }) => ability)),
        ]),
    };
}

function classifyTurn(
    phrase: string,
    play: PlayView,
    named: SkillPerson[],
    mentioned: SkillAbility[],
    recentLearning: SkillTarget | undefined,
    recentTeaching: SkillTarget | undefined,
): { action: SkillAction; role: SkillRole } | undefined {
    const learning = currentTarget(play, "learn");
    const teaching = currentTarget(play, "teach");
    const working = currentTarget(play, "work");
    const skillTopic =
        mentioned.length > 0 ||
        /\b(?:skill|lesson|apprentice|technique|practice|how you do it|show me how|teach me|what you (?:learned|know)|whatever i know)\b/.test(
            phrase,
        );
    const learningContext = learning || recentLearning || skillTopic;
    const teachingContext = teaching || recentTeaching || skillTopic;
    const personActs =
        /\b(?:ask|let|have|get|invite|watch|see if|encourage|challenge) (?:sable|oren|mira|nell|her|him|them|(?:my|the) apprentice)(?: (?:to|can|will|could|if (?:she|he|they) can))? (?:try|demonstrate|practice|practise|rehearse|show|do it|repeat|perform|take a turn)\b|\b(?:she|he|they|sable|oren|mira|nell|(?:my|the) apprentice) (?:tries|practices|practises|rehearses|does it|shows|repeats|demonstrates|takes a turn)\b|\b(?:sable|oren|mira|nell)\s*[,!]\s*(?:(?:can|could|would) you )?(?:try|practice|rehearse|demonstrate|repeat|take a turn)\b/.test(
            phrase,
        );
    const observing =
        /\b(?:watch|observe|look on|see how|let .* demonstrate|show me how|demonstrate (?:it|the technique|the skill|for me))\b/.test(
            phrase,
        );
    const observingTeacher =
        observing &&
        (learning ||
            recentLearning ||
            named.some((person) =>
                mentioned.some((ability) => npcKnows(play, person, ability)),
            ));

    if (referralWords.test(phrase)) {
        return { action: "ask", role: "teach" };
    }
    if (
        considerWork(phrase, named, working) ||
        (working &&
            requestedWork(phrase).includes(working.ability) &&
            !/\b(?:myself|on my own|without (?:any )?help)\b/.test(phrase)) ||
        ((working || teaching) &&
            /\b(?:put (?:it|them|the skill|her|him) to work|put (?:it|the skill) (?:into|to) use|let (?:him|her|them) handle it|ask (?:him|her|them) to (?:do|finish|handle|use) (?:it|the job|the work)|do the real work)\b/.test(
                phrase,
            ))
    ) {
        return { action: "apply", role: "work" };
    }
    if (
        learningContext &&
        /\b(?:agree|accept|commit to|arrange (?:a |the )?lesson|take the offer|take the deal|say yes|make a deal|take (?:up|them up on) (?:the|your|their|his|her) offer|we have a deal)\b/.test(
            phrase,
        )
    ) {
        return { action: "agree", role: "learn" };
    }
    if (
        observingTeacher &&
        !/\b(?:teach me|take me on|give me (?:a )?lesson)\b/.test(phrase)
    ) {
        return { action: "demonstrate", role: "learn" };
    }
    if (
        teachingContext &&
        personActs &&
        !/\b(?:teach|show|demonstrate).*\b(?:me|how you do it)\b/.test(
            phrase,
        ) &&
        (/\b(?:try|practice|practise|rehearse|do|repeat|take a turn)\b/.test(
            phrase,
        ) ||
            teaching)
    ) {
        return { action: "attempt", role: "teach" };
    }
    if (
        learningContext &&
        observing &&
        !/\b(?:teach me|take me on|give me (?:a )?lesson)\b/.test(phrase)
    ) {
        return { action: "demonstrate", role: "learn" };
    }
    if (
        learningContext &&
        (/\b(?:practice|practise|rehearse|try (?:it|the skill|the technique|myself)|my turn|copy|mimic|follow along|repeat what|try (?:it )?(?:under|on my own))\b/.test(
            phrase,
        ) ||
            (mentioned.length > 0 && /^(?:try|give .* a try)\b/.test(phrase)))
    ) {
        return { action: "practice", role: "learn" };
    }
    if (
        !personFor(phrase, "teach") &&
        (learnerWords.test(phrase) ||
            (learningContext &&
                learnWords.test(phrase) &&
                !/\b(?:teach|train|show) (?:mira|oren|sable|nell|someone|them|him|her)\b/.test(
                    phrase,
                )))
    ) {
        return { action: "ask", role: "learn" };
    }
    if (
        teacherWords.test(phrase) ||
        (teachingContext &&
            (passOnWords.test(phrase) ||
                (mentioned.length > 0 && showSomeone.test(phrase)) ||
                /\b(?:demonstrate|give .* (?:a )?lesson|show (?:him|her|them|my apprentice)|let .* watch me|walk .* through|offer to teach)\b/.test(
                    phrase,
                )))
    ) {
        return { action: "teach", role: "teach" };
    }
    if (
        skillTopic &&
        /\b(?:ask|talk|speak|discuss|bring up|offer|introduce|arrange)\b/.test(
            phrase,
        ) &&
        (learning ||
            teaching ||
            mentioned.includes("steady") ||
            explicitProfessionExchange.test(phrase) ||
            /\b(?:lessons?|apprentice|training|learning|teaching|technique)\b/.test(
                phrase,
            ))
    ) {
        return {
            action: "ask",
            role:
                teaching || recentTeaching || /\bmy apprentice\b/.test(phrase)
                    ? "teach"
                    : "learn",
        };
    }
    return undefined;
}

export type SkillTurnResolution =
    | { intent: Intent; confirmation?: AdventureChoice[] }
    | {
          message: string;
          skillQuestion?: SkillQuestion;
          choices?: AdventureChoice[];
      };

const board =
    "(?:(?:the|that|this|a) )?(?:(?:loose|wobbling|wobbly|practice|catwalk|tower|wooden) )*(?:board|floorboard|plank)";
const boardSupport = new RegExp(
    `^(?:(?:carefully|gently) )?(?:(?:steady|brace|support|stabili[sz]e|hold down) ${board}|(?:hold|keep|pin) ${board}(?: (?:still|steady|firm|level|in place|down|from (?:moving|rocking|wobbling)))?)(?: with (?:my |both |one )?(?:hands?|foot|feet|boot|weight))?$`,
);
const boardMention = /\b(?:board|floorboard|plank)\b/;
const supportVerb = /\b(?:steady|brace|hold|keep|pin|support|stabili[sz]e)\b/;
const retryWords =
    /^(?:please[ ,]+)?(?:(?:can|could|would|will) you )?(?:try(?: it| that| the step)? (?:again|once more|one more time)|(?:go|step) again|retry(?: the step)?|(?:give it|have|take) another (?:try|go|shot|turn|pass)|take another step|repeat (?:it|that|the step|your last step)|one more time|once more)(?:[, ]+please)?[.!?]*$/i;

export function resolveMixedLanternTurn(
    original: string,
    play: PlayView,
    peopleHere: readonly string[],
): SkillTurnResolution | null {
    if (!boardMention.test(turnPhrase(original))) return null;
    let unclearSupport = false;
    for (const [first, second] of turnClausePairs(original)) {
        for (const [action, speech] of [
            [first, second],
            [second, first],
        ]) {
            const phrase = turnPhrase(action);
            if (!boardMention.test(phrase) || !supportVerb.test(phrase))
                continue;
            const line = speechClause(speech);
            if (!line) continue;
            if (!boardSupport.test(phrase)) {
                unclearSupport = true;
                continue;
            }
            const listener = line.listener;
            const namesSable =
                listener &&
                /^(?:sable|(?:the )?(?:tower|lighthouse) keeper)$/.test(
                    listener,
                );
            const impliedSable =
                peopleHere.length <= 1 &&
                (!listener ||
                    /^(?:her|them|(?:my|the) apprentice)$/.test(listener));
            if (line.conflict || (!namesSable && !impliedSable)) {
                return {
                    message:
                        "Who are you asking to try the board again? Name Sable if you're helping with her footing.",
                };
            }
            const retry = line.text
                ?.replace(/^sable\s*[,!:]\s*/i, "")
                .split(/(?<=[.!?])\s+/)
                .some((sentence) => retryWords.test(sentence.trim()));
            if (!line.text || !retry) {
                return {
                    message:
                        "What do you say to invite Sable to take another turn while you hold the board?",
                };
            }
            if (
                play.player.self_state.location !== "tower" ||
                !peopleHere.includes("Sable")
            ) {
                return {
                    message:
                        "Sable and the practice board are at the lantern tower. Go there to try this with her.",
                };
            }
            return {
                intent: {
                    kind: "actions",
                    value: [
                        {
                            op: "say",
                            audience: ["sable"],
                            text:
                                line.quoted || /[.!?]$/.test(line.text)
                                    ? line.text
                                    : line.text + ".",
                        },
                        {
                            op: "goal_interaction",
                            id: "skill-assist:sable:steady",
                            text: original,
                        },
                    ],
                },
            };
        }
    }
    return unclearSupport
        ? {
              message:
                  "Which board are you holding, and how are you holding it?",
          }
        : null;
}

export function resolveSkillTurn(
    original: string,
    phrase: string,
    play: PlayView,
    peopleHere: readonly string[],
    useModel = false,
    answers: SkillAnswers = {},
): SkillTurnResolution | null {
    if (/^(?:don't|do not|won't|will not|decide not to)\b/.test(phrase))
        return null;
    if (
        play.player.self_state.location === "bellwake-isle" &&
        playerKnows(play, "soundings") &&
        !(play.goal?.family === "survey" && play.goal.status === "active") &&
        !withNell.test(phrase) &&
        /^(?:inspect|check|examine|look (?:at|over)|test)\b/.test(phrase) &&
        (mooring.test(phrase) ||
            /\b(?:landing footing|footing (?:at|on) (?:the )?landing)\b/.test(
                phrase,
            ))
    ) {
        return {
            intent: {
                kind: "actions",
                value: [
                    {
                        op: "goal_interaction",
                        id: "inspect-bellwake-landing",
                        text: original,
                    },
                ],
            },
        };
    }
    const named = peopleIn(phrase);
    const mentioned = abilitiesIn(phrase);
    const here = currentPeople(peopleHere);
    const recentLearning = recentLesson(play, here, "learn");
    const recentTeaching = recentLesson(play, here, "teach");
    const turn = classifyTurn(
        phrase,
        play,
        named,
        mentioned,
        recentLearning,
        recentTeaching,
    );
    if (!turn) return null;
    const { role } = turn;
    let { action } = turn;
    const goal =
        currentTarget(play, role) ??
        (role === "learn"
            ? recentLearning
            : role === "teach"
              ? recentTeaching
              : null) ??
        (role === "work" &&
        /\b(?:apprentice|them|her|him|what .* learned)\b/.test(phrase)
            ? currentTarget(play, "teach")
            : null);
    const mooringJob =
        role === "work" && requestedWork(phrase).includes("soundings");
    if (
        !mooringJob &&
        mentioned.length &&
        mentioned.every(profession) &&
        !lessonExchange.test(phrase) &&
        !explicitProfessionExchange.test(phrase) &&
        action !== "attempt" &&
        (!goal ||
            !mentioned.some((ability) => ability === goal.ability) ||
            !/\b(?:practice|practise|rehearse|demonstrate|watching|watch)\b/.test(
                phrase,
            ))
    )
        return null;
    const unearned = (mooringJob ? ["soundings" as const] : mentioned).find(
        (ability) => profession(ability) && !visibleAbility(play, ability),
    );
    if (unearned && profession(unearned)) {
        return mooringJob || role === "teach"
            ? { message: professionLead(unearned) }
            : null;
    }
    const referral = referralWords.test(phrase);
    const possible = candidatesFor(play, role);
    const skills = role === "work" ? workAbilities(phrase) : mentioned;
    const suggest = (slot: "person" | "ability", targets: string[]) => {
        const skillQuestion = askFor(slot, role, targets);
        return { message: skillQuestion.message, skillQuestion };
    };

    const person =
        (answers.person as SkillPerson | undefined) ??
        personFor(phrase, role) ??
        (named.length === 1 ? named[0] : undefined) ??
        (!named.length ? (referral ? here[0] : goal?.person) : undefined);
    const relevant = person
        ? possible.filter((target) => target.person === person)
        : possible;
    const skill =
        (answers.ability as SkillAbility | undefined) ??
        (skills.length === 1 ? skills[0] : undefined) ??
        (!skills.length && (!person || person === goal?.person)
            ? goal?.ability
            : undefined);
    const matches = skill
        ? relevant.filter(({ ability }) => ability === skill)
        : relevant;
    const local = matches.filter(({ person }) => here.includes(person));
    const likely = local.length ? local : matches;
    const inferredPerson = [...new Set(likely.map(({ person }) => person))];
    const selectedPerson =
        person ??
        (named.length < 2 && inferredPerson.length === 1
            ? inferredPerson[0]
            : undefined);
    if (!selectedPerson)
        return suggest(
            "person",
            named.length
                ? named
                : inferredPerson.length
                  ? inferredPerson
                  : people,
        );

    const inferredSkills = [
        ...new Set(
            likely
                .filter(({ person }) => person === selectedPerson)
                .map(({ ability }) => ability),
        ),
    ];
    const selectedSkill =
        skill ??
        (skills.length < 2 && inferredSkills.length === 1
            ? inferredSkills[0]
            : undefined);
    if (!selectedSkill)
        return suggest(
            "ability",
            skills.length
                ? skills
                : inferredSkills.length
                  ? inferredSkills
                  : abilities.filter((ability) =>
                        visibleAbility(play, ability),
                    ),
        );

    if (!here.includes(selectedPerson)) {
        const { name, location } = skillPeople[selectedPerson];
        return {
            message: `${name} is at ${meetingPlaces[location]}. Go there to continue.`,
        };
    }
    if (
        action === "demonstrate" &&
        /\bshow me how\b/.test(phrase) &&
        !hasEvidence(play, "agree", selectedPerson, selectedSkill)
    )
        action = "ask";

    const choice = skillChoice(action, selectedPerson, selectedSkill);
    const intent: Intent =
        choice.intent.kind === "actions"
            ? {
                  ...choice.intent,
                  value: choice.intent.value.map((command) =>
                      command.op === "goal_interaction"
                          ? { ...command, text: original }
                          : command,
                  ),
              }
            : choice.intent;

    if (useModel && !answers.person && !answers.ability) {
        return {
            intent: {
                kind: "free_text",
                value: { kind: "action", text: original },
            },
            confirmation: [{ ...choice, intent }],
        };
    }
    return { intent };
}
