import type { CreatorDraft } from "./creator-library";

declare const __LOCAL_FEATURED_STORY__: CreatorDraft | null;
declare const __LOCAL_SHELF_TITLES__: CreatorDraft[];
export const shelfTitles =
    typeof __LOCAL_SHELF_TITLES__ === "undefined" ? [] : __LOCAL_SHELF_TITLES__;

export const defaultFeaturedStory: CreatorDraft = {
    id: "featured-negative-room",
    kind: "story",
    title: "The Negative Room",
    description:
        "A leaking photography studio holds a town's last glass negatives. The archivist and the printer disagree over who should have them tonight.",
    characterName: "Ada",
    portrait: "media/ada.webp",
    persona:
        "Ada is the town archivist. Ada keeps the leather strap for the tilting screen. Ada wants to repair the blind.",
    opening:
        "Ada catches a drip in a developing tray. The glass negatives are the only portraits the town has left. The school printer is waiting downstairs.",
    place: "Darkroom",
    world: "The glass case rests on the copy desk. The stairs lead to the dry loft. The blind is torn. A pine wedge lies on the table. The tilting screen leans across the doorway.",
    sharedWorld: true,
    supportingCharacter: {
        name: "Finn",
        portrait: "media/finn.webp",
        persona:
            "Finn prints portraits for families and needs to keep the glass negatives within reach.",
        place: "Print Shop",
        opening:
            "Finn clips a blank sheet to the line. Three families are still waiting for their prints.",
    },
    creator_rules: {
        keyword_book: [],
        stats: [],
        endings: [],
        speaker_agendas: {
            lead: {
                want: "I want to move the glass case to the dry loft.",
                stakes: "Water will strip the faces off the plates.",
            },
            supporting: {
                want: "I want to keep the glass case on the copy desk.",
                stakes: "The families have waited all week to see their prints.",
            },
        },
    },
};

export const featuredStory =
    (typeof __LOCAL_FEATURED_STORY__ !== "undefined" &&
        __LOCAL_FEATURED_STORY__) ||
    defaultFeaturedStory;
