import type { CreatorDraft, CreatorTitle } from "./creator-library";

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

type Listing = Pick<NonNullable<CreatorDraft["publication"]>, "creator" | "language" | "genre" | "advisories">;
declare const __LOCAL_OFFICIAL_LISTINGS__: Record<string, Listing>;
const listings = typeof __LOCAL_OFFICIAL_LISTINGS__ === "undefined" ? {} : __LOCAL_OFFICIAL_LISTINGS__;

function definition(title: CreatorTitle | CreatorDraft) {
    // Keep every authored field including art and rules. Only save bindings
    // and earned progress differ when a bundled title is added to Library.
    const { scope, revision, speaker, placeId, supportingSpeaker, supportingPlaceId,
        ensembleCast, earnedEndingIds, ...content } = title as CreatorTitle;
    return JSON.stringify(content, (_key, value) =>
        value && typeof value === "object" && !Array.isArray(value)
            ? Object.fromEntries(Object.keys(value).sort().map(key => [key, value[key]]))
            : value);
}

export function includedTitle(title: CreatorTitle | CreatorDraft) {
    const bundled = [featuredStory, ...shelfTitles].find(entry => entry.id === title.id);
    if (!bundled || bundled === title) return bundled;
    if ("scope" in title && title.scope.story !== `original-${title.id}`) return undefined;
    return definition(title) === definition(bundled) ? bundled : undefined;
}

export function officialListing(title: CreatorTitle | CreatorDraft): Listing | undefined {
    return Object.hasOwn(listings, title.id) && includedTitle(title) ? listings[title.id] : undefined;
}
