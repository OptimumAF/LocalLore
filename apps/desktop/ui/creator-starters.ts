import type { CreatorDraft } from "./creator-library";

type Starter = Pick<
    CreatorDraft,
    | "title"
    | "description"
    | "characterName"
    | "persona"
    | "place"
    | "world"
    | "opening"
    | "supportingCharacter"
    | "creator_rules"
>;

export const creatorStarters: Record<
    "Narrative" | "Progression" | "Relationship",
    Starter
> = {
    Narrative: {
        title: "The Extra Lantern",
        description:
            "Two crews see three lights at the locks. Decide which account the harbor should hear.",
        characterName: "Len",
        persona:
            "Len repairs the lock lamps. He will vouch for their wicks, never for a distant boat.",
        place: "Lock house",
        world: "Two lamps reflect in the lock window. One unlit hook faces the stairs. People on the far bank can hear the lock bell.",
        opening:
            "I lit two lamps. The far bank counted three. What should we check before we signal?",
        supportingCharacter: {
            name: "Noor",
            persona:
                "Noor records a watch by listening at the stairs. She refuses to record a guessed name.",
            place: "Lock house",
            opening: "",
        },
        creator_rules: {
            keyword_book: [],
            stats: [],
            practical_objects: [
                {
                    name: "Lantern shade",
                    place: "Lock house",
                    keeper: "lead",
                    affordances: ["Shield a lamp", "Compare reflections"],
                },
            ],
            endings: [
                {
                    id: "on-record",
                    title: "A signed observation",
                    phrase: "",
                    decision: "witness_signs",
                    min_turns: 2,
                    hint: "Give a witness something checkable and decide whether their observation goes on record.",
                    epilogue:
                        "The watch book records what the witness saw. The far bank leaves the unknown boat unnamed.",
                },
            ],
        },
    },
    Progression: {
        title: "A Measure of Rain",
        description:
            "A trainee records a flood mark before the next crew takes the gauge.",
        characterName: "Neri",
        persona:
            "Neri teaches the relief crew to separate a measured rise from a guess. She will accept one careful reading.",
        place: "Gauge shelter",
        world: "A dry slate hangs next to the water gauge. Today's waterline is visible. No one here has seen the upper valley.",
        opening:
            "The slate is dry. Read the gauge here and the next crew can use your reading.",
        supportingCharacter: {
            name: "Van",
            persona:
                "Van needs an honest reading before tying off the crossing.",
            place: "Gauge shelter",
            opening: "",
        },
        creator_rules: {
            keyword_book: [],
            stats: [
                {
                    id: "mark",
                    name: "Measured marks",
                    min: 0,
                    max: 1,
                    initial: 0,
                    unit: "",
                    changes: [
                        {
                            id: "take-mark",
                            phrase: "read the gauge",
                            delta: 1,
                            action: {
                                success:
                                    "Neri records the measured line on the slate. Van lays a dry rope across the lower steps.",
                                refusal:
                                    "Neri needs a reading here at the gauge.",
                            },
                        },
                    ],
                },
            ],
            endings: [
                {
                    id: "relief",
                    title: "The next shift",
                    phrase: "",
                    min_turns: 1,
                    condition: { stat: "mark", operator: "at_least", value: 1 },
                    epilogue:
                        "The relief crew copies the mark. Nobody promises that the upper valley is safe.",
                },
            ],
        },
    },
    Relationship: {
        title: "The Last Carbon Copy",
        description:
            "A night editor has one carbon copy and a source who wants to stay unnamed.",
        characterName: "Sal",
        persona:
            "Sal gives attribution only with consent. She keeps the night desk open for a correction.",
        place: "Copy room",
        world: "A blank copy and a signed original lie on different trays. The original never leaves the copy room. The public may read a corrected heading.",
        opening:
            "You can file the copy with me. First tell me what you think a reader actually needs to know.",
        supportingCharacter: {
            name: "Remi",
            persona:
                "Remi knows how the heading was printed and will stand by a correction without exposing a source.",
            place: "Copy room",
            opening: "",
        },
        creator_rules: {
            keyword_book: [],
            stats: [
                {
                    id: "filed",
                    name: "Copy filed",
                    min: 0,
                    max: 1,
                    initial: 0,
                    unit: "",
                    changes: [
                        {
                            id: "file-copy",
                            phrase: "file the copy",
                            delta: 1,
                            action: {
                                speaker: "lead",
                                promise:
                                    "I will file the copy and leave the source unnamed.",
                                success:
                                    "Sal puts the corrected heading in the public tray. The signature stays in the drawer.",
                                refusal:
                                    "Sal keeps both sheets until the terms are clear.",
                            },
                        },
                    ],
                },
            ],
            endings: [
                {
                    id: "copy",
                    title: "A heading without a name",
                    phrase: "",
                    min_turns: 2,
                    condition: {
                        stat: "filed",
                        operator: "at_least",
                        value: 1,
                    },
                    epilogue:
                        "The morning reader sees the corrected heading. Only the night desk knows who supplied it.",
                },
            ],
        },
    },
};
