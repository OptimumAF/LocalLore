import type {
    InitialStoryInputV1,
    InitialWorldProposalV1,
} from "./host.generated";
import { defaultFeaturedStory, featuredStory } from "./featured-story";
import { ErrorBuffer, IpcGateway, sameScope, type Scope } from "./model";
import {
    archivedTitlePrefix,
    castArtworkPrefix,
    creatorStorageKey,
    getPlayerPreference,
    writePlayerPreference,
} from "./desktop-preferences";

import {
    castRoles,
    creatorRuleImageIds,
    isCreatorRulesShape,
    normalizeCreatorRules,
    rulesRequireSupportingCharacter,
    requiredCastSize,
    validateCreatorRules,
    type CreatorRules,
    type FollowOnRule,
    type LaterAssignmentRule,
} from "./creator-rules";

export type CreatorKind = "story" | "character";
export type CreatorSceneImage = { id: string; label: string; src: string };
export type CreatorSupportingCharacter = {
    portrait?: string;
    name: string;
    persona: string;
    confidence?: string;
    place: string;
    opening: string;
};
export type CastDirectoryEntry = {
    name: string;
    role: string;
    portrait?: string;
};
export const maxEndingLinks = 8;
export const maxTitleEdition = 1_000_000;
const titleIdPattern = /^[0-9a-f]{32}$/;
const authoredIdPattern = /^[A-Za-z0-9_-]{1,32}$/;

export type EndingLink = {
    sourceTitleId?: string;
    sourceEdition?: number;
    sourceEditionKey: string;
    sourceEndingId: string;
    openingId: string;
};

function validEndingLinks(value: unknown): value is EndingLink[] {
    if (!Array.isArray(value) || value.length > maxEndingLinks) return false;
    const keys = new Set<string>();
    return value.every((link) => {
        if (!link || typeof link !== "object"
            || Object.keys(link).some((key) => !["sourceTitleId", "sourceEdition",
                "sourceEditionKey", "sourceEndingId", "openingId"].includes(key))
            || typeof link.sourceEditionKey !== "string" || !titleIdPattern.test(link.sourceEditionKey)
            || typeof link.sourceEndingId !== "string" || !authoredIdPattern.test(link.sourceEndingId)
            || typeof link.openingId !== "string" || !authoredIdPattern.test(link.openingId)) return false;
        if ((link.sourceTitleId !== undefined || link.sourceEdition !== undefined)
            && (typeof link.sourceTitleId !== "string" || !titleIdPattern.test(link.sourceTitleId)
                || !Number.isSafeInteger(link.sourceEdition) || link.sourceEdition < 1 || link.sourceEdition > maxTitleEdition)) return false;
        const key = `${link.sourceEditionKey}:${link.sourceEndingId}`;
        if (keys.has(key)) return false;
        keys.add(key);
        return true;
    });
}

export type CreatorDraft = {
    endingLinks?: EndingLink[];
    publication?: { titleId: string; edition: number; creator?: string; creatorId?: string; language?: string; genre?: string; advisories?: string; credits?: string };
    ensemble?: CreatorSupportingCharacter[];
    castDirectory?: CastDirectoryEntry[];
    id: string;
    kind: CreatorKind;
    title: string;
    description: string;
    characterName: string;
    persona: string;
    confidence?: string;
    opening: string;
    place: string;
    world: string;
    sharedWorld?: true;
    portrait?: string;
    sceneImages?: CreatorSceneImage[];
    supportingCharacter?: CreatorSupportingCharacter;
    creator_rules?: CreatorRules;
};
export type CreatorTitle = Omit<CreatorDraft, "kind"> & {
    rehearsalFor?: string;
    kind?: CreatorKind;
    scope: Scope;
    speaker: string;
    placeId?: string;
    supportingSpeaker?: string;
    supportingPlaceId?: string;
    ensembleCast?: { id: string; placeId: string }[];
    revision: number;
    earnedEndingIds?: string[];
};
export type ManualReview = {
    job: string;
    review_sha256: string;
    cast: { id: string; name: string; location?: string }[];
};
type Publication = {
    title: CreatorTitle;
    review: ManualReview;
    creationId: string;
};
type CreatorCatalog = {
    version: 1;
    localPublicCreatorId?: string;
    // Local cache observations only. Never put an item ID in a portable
    // definition, an authored draft, or the campaign seed.
    workshopSources?: { localId: string; item: string }[];
    titles: CreatorTitle[];
    draft: CreatorDraft | null;
    pending: Publication | null;
    deferredPublications?: Publication[];
};

const empty: CreatorCatalog = {
    version: 1,
    titles: [],
    draft: null,
    pending: null,
};
const listeners = new Set<() => void>();
const maxPendingPublications = 8;
const maxPendingPublicationBytes = 4 * 1024 * 1024;
const safePortrait =
    /^(?:data:image\/webp;base64,[a-zA-Z0-9+/]+=*|\/?media\/[a-z0-9_-]+\.webp)$/;
const sceneImageId = /^[a-zA-Z0-9_-]{1,32}$/;
const sceneImageSource = /^data:image\/webp;base64,[a-zA-Z0-9+/]+={0,2}$/;
const creatorActorId = /^a-[0-9a-f]{20}-\d$/;
const creatorPlaceId = /^l-[0-9a-f]{20}-\d$/;
export const maxCreatorSceneImages = 4;
export const maxCreatorSceneImageCharacters = 240_000;

function isSceneImageShape(value: unknown): value is CreatorSceneImage[] {
    return (
        Array.isArray(value) &&
        value.every(
            (image) =>
                image &&
                typeof image.id === "string" &&
                typeof image.label === "string" &&
                typeof image.src === "string" &&
                image.src.length <= maxCreatorSceneImageCharacters &&
                sceneImageSource.test(image.src),
        )
    );
}

function isPortrait(value: unknown): value is string {
    return (
        typeof value === "string" &&
        value.length <= 240_000 &&
        safePortrait.test(value)
    );
}

export const maxCastDirectoryEntries = 32;
export const maxCastDirectoryArt = 200_000;

function validDirectoryShape(value: unknown): value is CastDirectoryEntry[] {
    return (
        Array.isArray(value) &&
        value.length <= maxCastDirectoryEntries &&
        value.every(
            (member) =>
                member &&
                typeof member.name === "string" &&
                typeof member.role === "string" &&
                (member.portrait === undefined || isPortrait(member.portrait)),
        )
    );
}

function normalizedDirectory(draft: CreatorDraft, names: string[]) {
    if (draft.kind !== "story" || !draft.castDirectory?.length)
        return undefined;
    if (!validDirectoryShape(draft.castDirectory))
        throw Error("Check the cast directory names and portraits.");
    if (
        draft.castDirectory.reduce(
            (size, member) => size + (member.portrait?.length ?? 0),
            0,
        ) > maxCastDirectoryArt
    )
        throw Error("Choose smaller cast directory portraits.");
    const taken = new Set(names.map((name) => name.toLowerCase()));
    return draft.castDirectory.map((member) => {
        const name = oneLine(member.name, "a cast name", 40, 160);
        if (taken.has(name.toLowerCase()))
            throw Error("Give each cast member a distinct name.");
        taken.add(name.toLowerCase());
        return {
            name,
            role: oneLine(member.role, "a public cast description", 160, 480),
            portrait: member.portrait,
        };
    });
}

function validCreatorFields(draft: Omit<CreatorDraft, "kind"> | null) {
    return (
        !!draft &&
        typeof draft.id === "string" &&
        [
            draft.title,
            draft.description,
            draft.characterName,
            draft.persona,
            draft.opening,
            draft.place,
            draft.world,
        ].every((value) => typeof value === "string") &&
        (draft.creator_rules === undefined ||
            isCreatorRulesShape(draft.creator_rules)) &&
        (draft.endingLinks === undefined || validEndingLinks(draft.endingLinks)) &&
        (draft.confidence === undefined ||
            typeof draft.confidence === "string") &&
        (draft.supportingCharacter?.confidence === undefined ||
            typeof draft.supportingCharacter.confidence === "string") &&
        (draft.ensemble === undefined ||
            (Array.isArray(draft.ensemble) &&
                draft.ensemble.length <= 4 &&
                draft.ensemble.every(
                    (actor) =>
                        actor &&
                        [
                            actor.name,
                            actor.persona,
                            actor.place,
                            actor.opening,
                        ].every((field) => typeof field === "string") &&
                        (actor.confidence === undefined ||
                            typeof actor.confidence === "string") &&
                        (actor.portrait === undefined ||
                            isPortrait(actor.portrait)),
                ))) &&
        (draft.sharedWorld === undefined || draft.sharedWorld === true) &&
        (draft.castDirectory === undefined ||
            validDirectoryShape(draft.castDirectory)) &&
        (draft.sceneImages === undefined ||
            isSceneImageShape(draft.sceneImages)) &&
        (draft.supportingCharacter === undefined ||
            (!!draft.supportingCharacter &&
                [
                    draft.supportingCharacter.name,
                    draft.supportingCharacter.persona,
                    draft.supportingCharacter.place,
                    draft.supportingCharacter.opening,
                ].every((value) => typeof value === "string"))) &&
        (draft.portrait === undefined || isPortrait(draft.portrait)) &&
        (draft.supportingCharacter?.portrait === undefined ||
            isPortrait(draft.supportingCharacter.portrait))
    );
}

function validDraft(draft: CreatorDraft | null): draft is CreatorDraft {
    return (
        !!draft &&
        validCreatorFields(draft) &&
        (draft.kind === "story" || draft.kind === "character")
    );
}

function validTitle(title: CreatorTitle): boolean {
    return (
        validCreatorFields(title) &&
        (title.kind === undefined ||
            title.kind === "story" ||
            title.kind === "character") &&
        (title.creator_rules === undefined ||
            validateCreatorRules(title.creator_rules)) &&
        (!rulesRequireSupportingCharacter(title.creator_rules) ||
            title.supportingCharacter !== undefined) &&
        (!title.sharedWorld || title.supportingCharacter !== undefined) &&
        (title.sceneImages === undefined ||
            validSceneImages(title.sceneImages, title.creator_rules)) &&
        title.scope?.branch === "main" &&
        /^original-[0-9a-f]{32}$/.test(title.scope.story) &&
        creatorActorId.test(title.speaker) &&
        (title.supportingCharacter === undefined ||
            (title.kind === "story" &&
                hasSupportingCast(
                    title.speaker,
                    title.placeId,
                    title.supportingSpeaker,
                    title.supportingPlaceId,
                ))) &&
        (title.ensemble?.length ?? 0) === (title.ensembleCast?.length ?? 0) &&
        (!title.ensemble?.length ||
            (!!title.supportingCharacter &&
                title.ensembleCast!.every(
                    ({ id, placeId }) =>
                        creatorActorId.test(id) && creatorPlaceId.test(placeId),
                ))) &&
        Number.isSafeInteger(title.revision) &&
        title.revision >= 0
    );
}

// Seeds contain gameplay only. Store published cast art individually so
// rebuilding a missing catalog entry can recover both portraits on this device.
function restoreCastArt(title: CreatorTitle): CreatorTitle {
    const archived = getPlayerPreference(
        archivedTitlePrefix + title.scope.story,
    );
    if (archived && title.scope.branch === "main") {
        try {
            const { definition } = JSON.parse(archived);
            // Native already verified every authored gameplay field against this
            // exact seed. Keep gameplay and actor identifiers from local recovery.
            if (
                definition.title === title.title &&
                definition.characterName === title.characterName
            ) {
                // A campaign seed pins the rules, not the public edition.
                // Keep its validated listing when recovering a portable copy.
                const listing = definition.publication;
                const publication = listing && typeof listing.titleId === "string" &&
                    titleIdPattern.test(listing.titleId) &&
                    Number.isSafeInteger(listing.edition) && listing.edition >= 1 &&
                    listing.edition <= maxTitleEdition &&
                    Object.entries(listing).every(([key, value]) => key === "edition" ||
                        (typeof value === "string" && value.length <= 480 &&
                            ["titleId", "creator", "creatorId", "credits", "language", "genre", "advisories"].includes(key)))
                    ? listing : undefined;
                const restored = {
                    ...title,
                    publication: title.publication ?? publication,
                    portrait: title.portrait ?? definition.portrait,
                    ensemble: title.ensemble?.map((actor, i) => ({
                        ...actor,
                        portrait:
                            actor.portrait ??
                            definition.ensemble?.[i]?.portrait,
                    })),
                    castDirectory:
                        title.castDirectory ?? definition.castDirectory,
                    sceneImages: title.sceneImages ?? definition.sceneImages,
                    supportingCharacter: title.supportingCharacter && {
                        ...title.supportingCharacter,
                        portrait:
                            title.supportingCharacter.portrait ??
                            definition.supportingCharacter?.portrait,
                    },
                };
                if (validTitle(restored)) title = restored;
            }
        } catch {
            // A damaged presentation entry can still resume from its accepted seed.
        }
    }
    const supporting = title.supportingCharacter;
    if (!supporting) return title;
    const bundled = [defaultFeaturedStory, featuredStory].find(
        ({ id }) => id === title.id,
    );
    if (bundled && (!title.portrait || !supporting.portrait)) {
        title = {
            ...title,
            sceneImages: title.sceneImages ?? bundled.sceneImages,
            castDirectory: title.castDirectory ?? bundled.castDirectory,
            portrait: title.portrait ?? bundled.portrait,
            supportingCharacter: {
                ...supporting,
                portrait:
                    supporting.portrait ??
                    bundled.supportingCharacter?.portrait,
            },
        };
    }
    const stored = getPlayerPreference(castArtworkPrefix + title.scope.story);
    if (!stored) return title;
    try {
        const art = JSON.parse(stored);
        if (
            !isPortrait(art.supporting) ||
            (art.lead !== undefined && !isPortrait(art.lead))
        )
            return title;
        return {
            ...title,
            portrait: art.lead ?? title.portrait,
            supportingCharacter: {
                ...supporting,
                portrait: art.supporting,
            },
        };
    } catch {
        return title;
    }
}

function catalogEntry(title: CreatorTitle): CreatorTitle {
    if (
        !title.supportingCharacter?.portrait ||
        !getPlayerPreference(castArtworkPrefix + title.scope.story)
    )
        return title;
    return {
        ...title,
        portrait: undefined,
        supportingCharacter: {
            ...title.supportingCharacter,
            portrait: undefined,
        },
    };
}

function validPublication(value: Publication | null | undefined): value is Publication {
    try {
        return !!value && !!value.title && validTitle(value.title)
            && /^[0-9a-f]{32}$/.test(value.creationId)
            && value.title.scope.story === `original-${value.creationId}`
            && typeof value.review?.job === "string"
            && /^[0-9a-f]{64}$/.test(value.review.review_sha256);
    } catch {
        return false;
    }
}

export function pendingCreatorPublications(current: CreatorCatalog) {
    return [current.pending, ...(current.deferredPublications ?? [])]
        .filter((entry): entry is Publication => !!entry);
}

function withPendingPublications(current: CreatorCatalog, records: Publication[]): CreatorCatalog {
    return {
        ...current,
        pending: records[0] ?? null,
        deferredPublications: records.length > 1 ? records.slice(1) : undefined,
    };
}

function stagePublication(current: CreatorCatalog, publication: Publication): CreatorCatalog {
    const existing = pendingCreatorPublications(current);
    if (existing.some(entry => entry.title.id === publication.title.id && entry.creationId !== publication.creationId))
        throw Error("Conflict");
    const records = [publication, ...existing.filter(entry => entry.creationId !== publication.creationId)];
    const bytes = new TextEncoder().encode(JSON.stringify(records)).length;
    if (records.length > maxPendingPublications || bytes > maxPendingPublicationBytes) {
        // Retain any valid older catalog records, but never grow an over-cap queue.
        // An exact retry that does not increase storage can still resolve it.
        const retry = existing.some(entry => entry.creationId === publication.creationId);
        if (!retry || bytes > new TextEncoder().encode(JSON.stringify(existing)).length)
            throw Error("PendingPublicationCapacity");
    }
    return withPendingPublications(current, records);
}

function removePublication(current: CreatorCatalog, creationId: string): CreatorCatalog {
    return withPendingPublications(current, pendingCreatorPublications(current)
        .filter(entry => entry.creationId !== creationId));
}

function validWorkshopItem(item: unknown): item is string {
    return typeof item === "string" && /^[1-9][0-9]{0,19}$/.test(item)
        && BigInt(item) <= 18446744073709551615n;
}

function load(): CreatorCatalog {
    try {
        const value = JSON.parse(
            getPlayerPreference(creatorStorageKey) ?? "null",
        ) as CreatorCatalog | null;
        if (value?.version === 1 && Array.isArray(value.titles)) {
            const pending = validPublication(value.pending) ? value.pending : null;
            const seen = new Set(pending ? [pending.creationId] : []);
            const deferredPublications = Array.isArray(value.deferredPublications)
                ? value.deferredPublications.filter(entry => {
                    if (!validPublication(entry) || seen.has(entry.creationId)) return false;
                    seen.add(entry.creationId);
                    return true;
                }) : [];
            return {
                version: 1,
                workshopSources: Array.isArray(value.workshopSources)
                    ? value.workshopSources.filter(source =>
                        typeof source?.localId === "string" && validWorkshopItem(source.item))
                    : undefined,
                localPublicCreatorId: /^[0-9a-f]{32}$/.test(value.localPublicCreatorId ?? "") ? value.localPublicCreatorId : undefined,
                titles: value.titles.filter(validTitle).map(restoreCastArt),
                draft: validDraft(value.draft) ? value.draft : null,
                pending,
                deferredPublications: deferredPublications.length ? deferredPublications : undefined,
            };
        }
    } catch {
        // The native library continues to own the accepted stories.
    }
    return empty;
}

let catalog = empty;
let catalogWrites = Promise.resolve();
let publishInFlight = false;
const studioDraftLocks = new Map<string, number>();

export function creatorDraftLocked(id: string) {
    return studioDraftLocks.has(id);
}

function lockCreatorDraft(id: string) {
    studioDraftLocks.set(id, (studioDraftLocks.get(id) ?? 0) + 1);
    listeners.forEach(listener => listener());
    return () => {
        const remaining = (studioDraftLocks.get(id) ?? 1) - 1;
        if (remaining) studioDraftLocks.set(id, remaining);
        else studioDraftLocks.delete(id);
        listeners.forEach(listener => listener());
    };
}

export function initializeCreatorLibrary() {
    catalog = load();
}

export class CreatorCatalogWriteError extends Error {
    constructor(cause: unknown) {
        super("The draft or portrait could not be saved on this device.", { cause });
    }
}

function save(change: (current: CreatorCatalog) => CreatorCatalog) {
    const operation = catalogWrites.then(async () => {
        const next = change(catalog);
        if (next === catalog) return;
        try {
            await writePlayerPreference(
                creatorStorageKey,
                JSON.stringify({
                    ...next,
                    titles: next.titles.map(catalogEntry),
                }),
            );
        } catch (error) {
            throw new CreatorCatalogWriteError(error);
        }
        catalog = next;
        listeners.forEach((listener) => listener());
    });
    catalogWrites = operation.catch(() => {});
    return operation;
}

export function workshopItemsFor(localId: string, current = catalog) {
    return (current.workshopSources ?? [])
        .filter(source => source.localId === localId)
        .map(source => source.item);
}

function withWorkshopSource(current: CreatorCatalog, localId: string, item: string) {
    if (!validWorkshopItem(item)) throw Error("InvalidWorkshopItem");
    if (workshopItemsFor(localId, current).includes(item)) return current;
    return {
        ...current,
        workshopSources: [...(current.workshopSources ?? []), { localId, item }],
    };
}

export function rememberWorkshopSource(title: CreatorTitle, item: string) {
    return save(current => {
        if (!current.titles.some(entry => !entry.rehearsalFor &&
            entry.id === title.id && sameScope(entry.scope, title.scope))) throw Error("Conflict");
        return withWorkshopSource(current, title.id, item);
    });
}

export const creatorLibrary = {
    get: () => catalog,
    subscribe(listener: () => void) {
        listeners.add(listener);
        return () => {
            listeners.delete(listener);
        };
    },
};


export const editionLimitMessage =
    "This title has reached its edition limit. You can still play or export it, or continue as a separate title.";

export function nextLocalTitleEdition(titleId: string, afterEdition: number) {
    return nextReservedTitleEdition(catalog, titleId, afterEdition);
}

function nextReservedTitleEdition(current: CreatorCatalog, titleId: string, afterEdition: number) {
    let latest = afterEdition;
    // Unconfirmed public titles can still be accepted later at their reviewed edition.
    const reserved = pendingCreatorPublications(current).map(entry => entry.title);
    for (const title of [...current.titles, ...reserved]) {
        const publication = title.publication;
        if (!title.rehearsalFor && publication?.titleId === titleId) {
            latest = Math.max(latest, publication.edition);
        }
    }
    return latest + 1;
}

export async function publicStudioCreatorId() {
    await save((current) => current.localPublicCreatorId ? current : {
        ...current, localPublicCreatorId: crypto.randomUUID().replaceAll("-", ""),
    });
    return catalog.localPublicCreatorId!;
}

export const creatorHost = new IpcGateway(
    (command, args) => window.__TAURI__.core.invoke(command, args),
    new ErrorBuffer(),
);

export function newCreatorDraft(kind: CreatorKind = "story"): CreatorDraft {
    const id = crypto.randomUUID().replaceAll("-", "");
    return {
        id,
        publication: { titleId: id, edition: 1 },
        kind,
        title: "",
        description: "",
        characterName: "",
        persona: "",
        opening: "",
        place: "",
        world: "",
    };
}

let pendingDraft: CreatorDraft | undefined;

export function currentCreatorDraft() {
    return pendingDraft ?? catalog.draft;
}

export async function saveCreatorDraft(draft: CreatorDraft) {
    if (creatorDraftLocked(draft.id)) throw Error("DraftPublicationPending");
    pendingDraft = draft;
    await save((current) =>
        pendingDraft === draft && current.draft !== draft
            ? { ...current, draft }
            : current,
    );
    if (pendingDraft === draft && catalog.draft === draft)
        pendingDraft = undefined;
}

export async function discardCreatorDraft(draft: CreatorDraft) {
    if (creatorDraftLocked(draft.id)) throw Error("DraftPublicationPending");
    // The same write queue orders outstanding autosaves before the discard.
    await save((current) => {
        if ((pendingDraft ?? current.draft) !== draft) throw Error("Conflict");
        return current.draft?.id === draft.id ? { ...current, draft: null } : current;
    });
    if (pendingDraft === draft) pendingDraft = undefined;
}

const shape = /^[^\p{Cc}\u2028\u2029\u202a-\u202e\u2066-\u2069]*$/u;
function oneLine(
    value: string,
    field: string,
    scalarLimit: number,
    byteLimit: number,
) {
    const text = value.replace(/\s+/gu, " ").trim();
    if (
        !text ||
        !shape.test(text) ||
        [...text].length > scalarLimit ||
        new TextEncoder().encode(text).length > byteLimit
    )
        throw new Error(
            `Enter ${field} with ${scalarLimit} characters or fewer.`,
        );
    return text;
}

function hasSupportingCast(
    speaker: string,
    placeId: string | undefined,
    supportingSpeaker: string | undefined,
    supportingPlaceId: string | undefined,
) {
    return (
        typeof placeId === "string" &&
        creatorPlaceId.test(placeId) &&
        typeof supportingPlaceId === "string" &&
        creatorPlaceId.test(supportingPlaceId) &&
        typeof supportingSpeaker === "string" &&
        creatorActorId.test(supportingSpeaker) &&
        speaker !== supportingSpeaker
    );
}

function normalizedSupportingCharacter(
    character: CreatorSupportingCharacter,
    characterName: string,
): CreatorSupportingCharacter {
    const name = oneLine(
        character.name,
        "a supporting character name",
        40,
        160,
    );
    const supportingPlace = oneLine(
        character.place,
        "a second place name",
        48,
        192,
    );
    if (name.toLowerCase() === characterName.toLowerCase())
        throw new Error("Give the supporting character a different name.");
    return {
        name,
        persona: oneLine(
            character.persona,
            "a supporting character persona",
            280,
            512,
        ),
        confidence: normalizedConfidence(character.confidence),
        portrait: character.portrait,
        place: supportingPlace,
        opening: oneLine(character.opening, "a second place opening", 400, 512),
    };
}

function normalizedConfidence(text?: string) {
    return text?.trim()
        ? oneLine(text, "a starting confidence", 240, 480)
        : undefined;
}

function normalizedSceneImages(
    sceneImages: CreatorSceneImage[] | undefined,
    rules: CreatorRules | undefined,
): CreatorSceneImage[] | undefined {
    const images = sceneImages ?? [];
    if (!isSceneImageShape(images) || images.length > maxCreatorSceneImages)
        throw new Error("Choose up to four local WebP scene images.");
    if (
        images.reduce((size, { src }) => size + src.length, 0) >
        maxCreatorSceneImageCharacters
    )
        throw new Error("Choose smaller scene images to fit this title.");
    const ids = new Set<string>();
    const checked = images.map(({ id, label, src }) => {
        if (!sceneImageId.test(id) || ids.has(id))
            throw new Error("Each scene image needs a unique ID.");
        ids.add(id);
        return { id, label: oneLine(label, "an image label", 40, 120), src };
    });
    if (creatorRuleImageIds(rules).some((id) => !ids.has(id)))
        throw new Error(
            "Choose a scene image from this title or clear the image reference.",
        );
    return checked.length ? checked : undefined;
}

function validSceneImages(
    images: CreatorSceneImage[],
    rules: CreatorRules | undefined,
) {
    try {
        normalizedSceneImages(images, rules);
        return true;
    } catch {
        return false;
    }
}

export function publicCreatorIdError(creatorId?: string): string | undefined {
    if (creatorId && !/^[0-9a-f]{32}$/.test(creatorId)) {
        return "The optional public creator ID must have 32 lowercase hexadecimal digits.";
    }
}

export function normalizedDraft(draft: CreatorDraft): CreatorDraft {
    const publication = draft.publication;
    const creatorIdError = publicCreatorIdError(publication?.creatorId);
    if (creatorIdError) throw Error(creatorIdError);
    const publicText = (value: string | undefined, label: string, chars: number, bytes: number) =>
        value?.trim() ? oneLine(value, label, chars, bytes) : undefined;
    if (publication && (!/^[0-9a-f]{32}$/.test(publication.titleId)
        || !Number.isSafeInteger(publication.edition) || publication.edition < 1 || publication.edition > maxTitleEdition)) {
        throw Error("Check the Studio title identifier and edition.");
    }
    const characterName = oneLine(
        draft.characterName,
        "a character name",
        40,
        160,
    );
    const place = oneLine(draft.place, "a place name", 48, 192);
    const creator_rules = normalizeCreatorRules(draft.creator_rules);
    const endingLinks = draft.kind === "story" && draft.endingLinks?.length
        ? draft.endingLinks : undefined;
    if (endingLinks && (!publication || !validEndingLinks(endingLinks)
        || endingLinks.some((link) => link.sourceTitleId === publication.titleId
            || !creator_rules?.alternate_openings?.some((opening) => opening.id === link.openingId)))) {
        throw Error("Each earlier-ending link must use a different story and an alternate opening in this title.");
    }
    const supportingCharacter =
        draft.kind === "story" && draft.supportingCharacter
            ? normalizedSupportingCharacter(
                  {
                      ...draft.supportingCharacter,
                      opening:
                          draft.supportingCharacter.place.trim() === place
                              ? draft.opening
                              : draft.supportingCharacter.opening,
                  },
                  characterName,
              )
            : undefined;
    const names = new Set([
        characterName.toLowerCase(),
        supportingCharacter?.name.toLowerCase(),
    ]);
    const places = new Map([
        [place, draft.opening],
        ...(supportingCharacter
            ? [
                  [
                      supportingCharacter.place,
                      supportingCharacter.opening,
                  ] as const,
              ]
            : []),
    ]);
    const ensemble = draft.ensemble?.map((actor) => {
        if (!supportingCharacter || names.has(actor.name.trim().toLowerCase()))
            throw Error(
                "Add a supporting character and give every speaker a distinct name.",
            );
        const shared = places.get(actor.place.trim());
        const checked = normalizedSupportingCharacter(
            { ...actor, opening: shared ?? actor.opening },
            characterName,
        );
        names.add(checked.name.toLowerCase());
        places.set(checked.place, checked.opening);
        return checked;
    });
    const assignment =
        creator_rules?.advancement?.assignment_place.toLowerCase();
    if (
        assignment &&
        !Array.from(places.keys()).some(
            (place) => place.toLowerCase() === assignment,
        )
    )
        throw Error(
            "Choose an assignment location that a cast member can reach in this title.",
        );
    if ((ensemble?.length ?? 0) > 4 || places.size > 4)
        throw Error("Use up to six speakers across four places.");
    if (
        requiredCastSize(creator_rules) >
        1 + Number(!!supportingCharacter) + (ensemble?.length ?? 0)
    )
        throw new Error(
            "Add the speaker selected in the play rules or change the assigned role.",
        );
    return {
        ...draft,
        endingLinks,
        publication: publication && {
            ...publication,
            creatorId: publication.creatorId || undefined,
            creator: publicText(publication.creator, "a public creator credit", 48, 128),
            language: publicText(publication.language, "story language", 48, 128),
            genre: publicText(publication.genre, "story genre", 48, 128),
            advisories: publicText(publication.advisories, "content advisories", 160, 320),
            credits: publicText(publication.credits, "asset and contributor credits", 240, 480),
        },
        characterName,
        title:
            draft.kind === "character"
                ? characterName
                : oneLine(draft.title, "a title", 80, 320),
        description: oneLine(draft.description, "a description", 240, 480),
        place,
        persona: oneLine(draft.persona, "a persona", 280, 512),
        confidence: normalizedConfidence(draft.confidence),
        castDirectory: normalizedDirectory(draft, [
            characterName,
            supportingCharacter?.name ?? "",
            ...(ensemble ?? []).map(({ name }) => name),
        ]),
        opening: oneLine(draft.opening, "an opening message", 400, 512),
        world: oneLine(draft.world, "some world information", 400, 512),
        sharedWorld: supportingCharacter ? draft.sharedWorld : undefined,
        sceneImages: normalizedSceneImages(draft.sceneImages, creator_rules),
        supportingCharacter,
        ensemble: ensemble?.length ? ensemble : undefined,
        creator_rules,
    };
}

export function creatorDraftDefaults(draft: CreatorDraft) {
    const character = draft.characterName.replace(/\s+/gu, " ").trim();
    const place = draft.place.trim() || (draft.kind === "story" ? "Starting scene" : "Meeting place");
    return {
        description: draft.kind === "story" ? `A story featuring ${character}.` : `A conversation with ${character}.`,
        persona: `${character} meets the player in the opening scene.`,
        place,
        world: `The opening takes place at ${place}.`,
    };
}

export function studioPublicationDraft(draft: CreatorDraft, edition?: number): CreatorDraft {
    const defaults = creatorDraftDefaults(draft);
    const publication = draft.publication;
    const pending = pendingCreatorPublications(catalog).find(({ title }) =>
        !title.rehearsalFor && title.id === draft.id && title.publication?.titleId === publication?.titleId);
    return {
        ...draft,
        publication: publication && {
            ...publication,
            edition: edition ?? pending?.title.publication?.edition
                ?? nextLocalTitleEdition(publication.titleId, publication.edition - 1),
        },
        description: draft.description.trim() || defaults.description,
        persona: draft.persona.trim() || defaults.persona,
        place: draft.place.trim() || defaults.place,
        world: draft.world.trim() || defaults.world,
    };
}

function publicationDefinition(title: CreatorTitle): CreatorDraft {
    const { scope, revision, speaker, placeId, supportingSpeaker, supportingPlaceId,
        ensembleCast, earnedEndingIds, rehearsalFor, ...definition } = title;
    return { ...definition, kind: definition.kind ?? "story" };
}

function equalPublicationDefinition(left: CreatorDraft, right: CreatorDraft) {
    const canonical = (value: CreatorDraft) => JSON.stringify(value, (_, field) =>
        field && typeof field === "object" && !Array.isArray(field)
            ? Object.fromEntries(Object.keys(field).sort().map(key => [key, field[key]]))
            : field);
    return canonical(left) === canonical(right);
}

function sameAcceptedPublication(existing: CreatorTitle, pending: CreatorTitle) {
    return sameScope(existing.scope, pending.scope)
        && equalPublicationDefinition(publicationDefinition(existing), publicationDefinition(pending));
}

function draftAfterPublication(draft: CreatorDraft | null, title: CreatorTitle): CreatorDraft | null {
    if (draft?.id !== title.id) return draft;
    try {
        const checked = normalizedDraft(studioPublicationDraft(draft, title.publication?.edition));
        if (equalPublicationDefinition(checked, publicationDefinition(title))) return null;
    } catch {
        // A draft that cannot currently be published is still the author's work.
    }
    // A recovered publication can predate edits from an older app version. Keep
    // that work under a new local draft identity so publishing cannot resolve to the old title.
    const id = crypto.randomUUID().replaceAll("-", "");
    const publication = draft.publication;
    if (!publication) return { ...draft, id };
    const edition = Math.min(maxTitleEdition, Math.max(
        nextLocalTitleEdition(publication.titleId, publication.edition - 1),
        title.publication?.titleId === publication.titleId ? title.publication.edition + 1 : 1,
    ));
    return { ...draft, id, publication: { ...publication, edition } };
}

export async function previewCreatorDraft(
    draft: CreatorDraft,
): Promise<ManualReview> {
    const checked = normalizedDraft(draft);
    const supporting = checked.supportingCharacter;
    const people = [
        {
            name: checked.characterName,
            persona: checked.persona,
            confidence: checked.confidence,
            place: checked.place,
            opening: checked.opening,
        },
        ...(supporting ? [supporting] : []),
        ...(checked.ensemble ?? []),
    ];
    const cast = people.map(({ name, persona }) => ({
        name,
        description: persona,
    }));
    const locations = Array.from(
        new Map(
            people.map((person) => [
                person.place,
                { name: person.place, description: person.opening },
            ]),
        ).values(),
    );
    const playerName =
        ["You", "The visitor"].find((name) =>
            cast.every(
                (person) => person.name.toLowerCase() !== name.toLowerCase(),
            ),
        ) ?? "The traveler";
    const input: InitialStoryInputV1 = {
        version: 1,
        premise: checked.description,
        player_name: playerName,
        player_description: "",
        cast,
        presentation: { version: 1, tone: "plain", excluded_phrases: [] },
        profile: "narrative_v1",
    };
    const proposal: InitialWorldProposalV1 = {
        version: 1,
        player_location: 0,
        locations,
        characters: people.map((person, i) => ({
            name: person.name,
            description: person.persona,
            location: locations.findIndex(({ name }) => name === person.place),
            known_by: [0, i + 1],
        })),
        routes: locations.flatMap((_, i) =>
            i
                ? [
                      { from: 0, to: i },
                      { from: i, to: 0 },
                  ]
                : [],
        ),
        facts: [
            {
                text: checked.world,
                known_by: checked.sharedWorld
                    ? [0, ...people.map((_, i) => i + 1)]
                    : [0, 1],
                discoverable_at: null,
            },
            ...people.flatMap((person, i) =>
                person.confidence
                    ? [
                          {
                              text: person.confidence,
                              known_by: [0, i + 1],
                              discoverable_at: null,
                          },
                      ]
                    : [],
            ),
        ],
        possessions: [],
        beliefs: [],
    };
    const timedArrival = checked.creator_rules?.timed_arrival_v2 ?? checked.creator_rules?.timed_arrival_v1;
    if (timedArrival) {
        const from = proposal.characters[castRoles.indexOf(timedArrival.actor)]?.location;
        const to = proposal.locations.findIndex(({ name }) =>
            name.toLowerCase() === timedArrival.destination.toLowerCase(),
        );
        if (!proposal.routes.some(route => route.from === from && route.to === to)) {
            throw new Error("Choose an arrival destination with a route from the selected character's starting place.");
        }
    }
    const review = (await creatorHost.call({
        op: "authoring_manual_review",
        input,
        proposal,
        title: checked.title,
        creator_kind: checked.kind,
        creator_rules: checked.creator_rules,
    })) as ManualReview;
    reviewedCast(checked, review);
    return review;
}

function reviewedCast(draft: CreatorDraft, review: ManualReview) {
    const supporting = draft.supportingCharacter;
    const main = review?.cast?.find(({ name }) => name === draft.characterName);
    const second =
        supporting &&
        review?.cast?.find(({ name }) => name === supporting.name);
    const ensembleCast = draft.ensemble?.map((person) => {
        const actor = review?.cast?.find(({ name }) => name === person.name);
        if (
            !actor?.location ||
            !creatorActorId.test(actor.id) ||
            !creatorPlaceId.test(actor.location)
        )
            throw Error("The title preview is missing a cast member.");
        return { id: actor.id, placeId: actor.location };
    });
    if (
        !review ||
        typeof review.job !== "string" ||
        !/^[0-9a-f]{64}$/.test(review.review_sha256) ||
        review.cast?.length !==
            (supporting ? 2 : 1) + (ensembleCast?.length ?? 0) ||
        !main ||
        !creatorActorId.test(main.id) ||
        (supporting &&
            !hasSupportingCast(
                main.id,
                main.location,
                second?.id,
                second?.location,
            ))
    )
        throw new Error("The title preview could not be verified.");
    return {
        speaker: main.id,
        ensembleCast,
        ...(second && {
            placeId: main.location,
            supportingSpeaker: second.id,
            supportingPlaceId: second.location,
        }),
    };
}

async function creationId(id: string): Promise<string> {
    if (/^[0-9a-f]{32}$/.test(id)) return id;
    const bytes = await crypto.subtle.digest(
        "SHA-256",
        new TextEncoder().encode(`locallore/creator/${id}`),
    );
    return Array.from(new Uint8Array(bytes).slice(0, 16), (byte) =>
        byte.toString(16).padStart(2, "0"),
    ).join("");
}

async function acceptPublication(title: CreatorTitle, recovered?: Publication) {
    if (recovered && (!pendingCreatorPublications(catalog).includes(recovered) || publishInFlight)) return;
    const existing = catalog.titles.find(entry => entry.id === title.id);
    if (!existing && title.supportingCharacter?.portrait) {
        await writePlayerPreference(
            castArtworkPrefix + title.scope.story,
            JSON.stringify({
                lead: title.portrait,
                supporting: title.supportingCharacter.portrait,
            }),
        );
    }
    return save((current) => {
        const records = pendingCreatorPublications(current);
        if (recovered && (!records.includes(recovered) || publishInFlight)) return current;
        const already = current.titles.find(entry => entry.id === title.id);
        if (already && !sameAcceptedPublication(already, recovered?.title ?? title))
            return current;
        const record = recovered ?? records.find(entry => entry.title.id === title.id);
        const next = record ? removePublication(current, record.creationId) : current;
        const accepted = already ?? title;
        return {
            ...next,
            titles: already ? current.titles : [title, ...current.titles],
            draft: draftAfterPublication(current.draft, accepted),
        };
    });
}

async function rememberAssignments(title: CreatorTitle, rules: CreatorRules) {
    await save((current) => ({
        ...current,
        titles: current.titles.map(entry => entry.id === title.id ? { ...entry, creator_rules: rules } : entry),
    }));
}

// Windows can close after the native commit and before the catalog view is saved.
// Recover the complete series from the canonical seed even when the first job was cached.
export async function syncCreatorAssignment(title: CreatorTitle, persist = true): Promise<CreatorTitle> {
    if (!title.creator_rules?.advancement) return title;
    const entries = await window.__TAURI__.core.invoke("recover_creator_titles", { storyIds: [title.scope.story] });
    if (!Array.isArray(entries)) throw Error("The saved title could not be read.");
    const saved = entries.find(entry => entry?.scope?.story === title.scope.story)?.creator_rules;
    if (!saved?.follow_on) return title;
    if (!validateCreatorRules(saved)) throw Error("The saved assignments could not be read.");
    if (title.creator_rules.follow_on &&
        (title.creator_rules.later_assignments?.length ?? 0) === (saved.later_assignments?.length ?? 0)) return title;
    if (persist) await rememberAssignments(title, saved);
    return { ...title, creator_rules: saved };
}

export async function publishCreatorAssignment(title: CreatorTitle, assignment: FollowOnRule) {
    const rules = normalizeCreatorRules({ ...title.creator_rules!, follow_on: assignment });
    if (!rules?.follow_on) throw Error("Choose an existing course for this assignment.");
    await window.__TAURI__.core.invoke("publish_creator_assignment", {
        scope: title.scope, assignment: rules.follow_on,
    });
    await rememberAssignments(title, rules);
}

export async function appendCreatorAssignment(title: CreatorTitle, assignment: LaterAssignmentRule) {
    const previous = title.creator_rules?.later_assignments ?? [];
    const rules = normalizeCreatorRules({ ...title.creator_rules!, later_assignments: [...previous, assignment] });
    const rule = rules?.later_assignments?.[previous.length];
    if (!rules || !rule) throw Error("Choose a published course for this assignment.");
    await window.__TAURI__.core.invoke("publish_creator_assignment", {
        scope: title.scope, assignment: { index: previous.length, rule },
    });
    await rememberAssignments(title, rules);
}

export async function recoverCreatorTitles() {
    if (publishInFlight) return;
    const pending = pendingCreatorPublications(catalog);
    if (!pending.length) {
        const draft = currentCreatorDraft();
        const accepted = catalog.titles.find(title => title.id === draft?.id && !title.rehearsalFor);
        if (accepted) {
            const release = lockCreatorDraft(accepted.id);
            try {
                await save(current => current.draft?.id === accepted.id
                    ? { ...current, draft: draftAfterPublication(current.draft, accepted) }
                    : current);
            } finally {
                release();
            }
        }
        return;
    }
    const releases = pending.map(entry => lockCreatorDraft(entry.title.id));
    try {
        // A catalog entry already accepted must win over a preserved older attempt.
        for (const entry of pending) {
            const existing = catalog.titles.find(title => title.id === entry.title.id);
            if (existing && sameAcceptedPublication(existing, entry.title))
                await acceptPublication(existing, entry);
        }
        const unresolved = pending.filter(entry => pendingCreatorPublications(catalog).includes(entry));
        if (!unresolved.length || publishInFlight) return;
        const workspace = (await creatorHost.call({ op: "workspace" })) as {
            stories?: { scope: Scope; title: string; revision: number }[];
        };
        for (const entry of unresolved) {
            if (publishInFlight) return;
            if (!pendingCreatorPublications(catalog).includes(entry)) continue;
            const saved = workspace.stories?.find(
                story => sameScope(story.scope, entry.title.scope) && story.title === entry.title.title,
            );
            if (saved && Number.isSafeInteger(saved.revision))
                await acceptPublication({ ...entry.title, revision: saved.revision }, entry);
        }
    } finally {
        releases.forEach(release => release());
    }
}

export async function recoverCreatorTitlesForCreation(id: string) {
    try {
        await recoverCreatorTitles();
    } catch (failure) {
        const records = pendingCreatorPublications(catalog);
        if (!records.length || records.some(entry => entry.title.id === id)) throw failure;
    }
}

export async function retryPendingCreatorPublication(draftId: string): Promise<CreatorTitle> {
    const pending = pendingCreatorPublications(catalog).find(entry => entry.title.id === draftId);
    if (!pending) throw Error("DraftPublicationPending");
    const release = lockCreatorDraft(draftId);
    try {
        await recoverCreatorTitles();
        const existing = catalog.titles.find(title => title.id === draftId);
        if (existing) {
            if (!sameAcceptedPublication(existing, pending.title))
                throw Error("Conflict");
            return existing;
        }
        if (!pendingCreatorPublications(catalog).includes(pending)) throw Error("DraftPublicationPending");
        // Retry the reviewed title, never a changed draft using its creation ID.
        const definition = publicationDefinition(pending.title);
        const review = await previewCreatorDraft(definition);
        if (!pendingCreatorPublications(catalog).includes(pending)) throw Error("DraftPublicationPending");
        const options = pending.title.rehearsalFor
            ? { source: "rehearsal" as const, draftId: pending.title.rehearsalFor }
            : { source: "studio" as const };
        return await publishCreatorTitle(definition, review, options);
    } finally {
        release();
    }
}

export async function recoverMissingCreatorTitles(
    stories: readonly { scope: Scope }[],
) {
    const known = new Set(catalog.titles.map(({ scope }) => scope.story));
    pendingCreatorPublications(catalog).forEach(entry => known.add(entry.title.scope.story));
    const missing = stories
        .map(({ scope }) => scope)
        .filter(
            ({ story, branch }) =>
                branch === "main" &&
                /^original-[0-9a-f]{32}$/.test(story) &&
                !known.has(story),
        );
    if (missing.length === 0) return;
    const storyIds = missing.map(({ story }) => story);
    const requested = new Set(storyIds);
    const recovered = await window.__TAURI__.core.invoke(
        "recover_creator_titles",
        { storyIds },
    );
    if (!Array.isArray(recovered) || recovered.length === 0) return;
    await save((current) => {
        const existing = new Set(
            current.titles.map(({ scope }) => scope.story),
        );
        pendingCreatorPublications(current).forEach(entry => existing.add(entry.title.scope.story));
        const titles = recovered.filter((title) => {
            if (
                !validTitle(title) ||
                !requested.has(title.scope.story) ||
                existing.has(title.scope.story)
            )
                return false;
            existing.add(title.scope.story);
            return true;
        });
        return titles.length
            ? {
                  ...current,
                  titles: [...current.titles, ...titles.map(restoreCastArt)],
              }
            : current;
    });
}

export function earnedCreatorEndings(title: CreatorTitle) {
    const ids = Array.isArray(title.earnedEndingIds)
        ? title.earnedEndingIds
        : [];
    return (
        title.creator_rules?.endings.filter(({ id }) => ids.includes(id)) ?? []
    );
}

export function rememberCreatorEnding(
    title: CreatorTitle,
    ending: { id: string },
) {
    // The player supplies this ID from the validated native projection. The
    // title rules already contain its immutable title and epilogue.
    return save((current) => {
        const saved = current.titles.find(
            ({ id, scope }) => id === title.id && sameScope(scope, title.scope),
        );
        if (!saved?.creator_rules?.endings.some(({ id }) => id === ending.id))
            return current;
        const earned = earnedCreatorEndings(saved).map(({ id }) => id);
        if (earned.includes(ending.id)) return current;
        return {
            ...current,
            titles: current.titles.map((existing) =>
                existing === saved
                    ? { ...saved, earnedEndingIds: [...earned, ending.id] }
                    : existing,
            ),
        };
    });
}

export function requiresTitleImportCopyConfirmation(draft: Pick<CreatorDraft, "id" | "publication">, current = catalog) {
    if (!draft.publication) return false;
    const pending = pendingCreatorPublications(current).map(entry => entry.title);
    // A pending import with this exact local key is a retry; publication verifies
    // its entire definition before allowing it to create anything.
    if (pending.some(title => title.id === draft.id && !title.rehearsalFor)) return false;
    return [...current.titles, ...pending].some(title =>
        title.id !== draft.id && !title.rehearsalFor &&
        title.publication?.titleId === draft.publication?.titleId &&
        title.publication?.edition === draft.publication?.edition);
}

type PublicationOptions = { source: "studio" } | { source: "rehearsal"; draftId: string }
    | { source: "import"; separateCopyConfirmed: boolean; workshopItem?: string };

export async function publishCreatorTitle(
    draft: CreatorDraft,
    review: ManualReview,
    options?: PublicationOptions,
): Promise<CreatorTitle> {
    const release = options?.source === "studio" ? lockCreatorDraft(draft.id) : undefined;
    try {
        return await publishCreatorTitleInternal(draft, review, options);
    } finally {
        release?.();
    }
}

async function publishCreatorTitleInternal(
    draft: CreatorDraft,
    review: ManualReview,
    options?: PublicationOptions,
): Promise<CreatorTitle> {
    if (publishInFlight) throw new Error("A title is already being published.");
    // Reconcile acknowledged creations when possible. An unrelated, still
    // unconfirmed record stays in the catalog even if its status cannot be read.
    await recoverCreatorTitlesForCreation(draft.id);
    const existing = catalog.titles.find((title) => title.id === draft.id);
    if (existing) {
        if (options?.source === "import" && existing.rehearsalFor) throw Error("Conflict");
        if (options?.source === "import" && options.workshopItem) {
            await rememberWorkshopSource(existing, options.workshopItem);
        }
        return existing;
    }
    if (publishInFlight) throw new Error("A title is already being published.");
    publishInFlight = true;
    try {
        const checked = normalizedDraft(draft);
        const publication = checked.publication;
        const pending = pendingCreatorPublications(catalog).find(entry => entry.title.id === checked.id);
        if (options?.source === "import" && pending?.title.rehearsalFor) throw Error("Conflict");
        const exactRetry = pending && equalPublicationDefinition(checked, publicationDefinition(pending.title));
        if (pending && !exactRetry) throw Error("DraftPublicationPending");
        if (options?.source === "studio" && publication && !exactRetry
            && nextLocalTitleEdition(publication.titleId, publication.edition - 1) !== publication.edition) {
            throw Error("EditionChanged");
        }
        const id = await creationId(draft.id);
        const title: CreatorTitle = {
            ...checked,
            rehearsalFor: options?.source === "rehearsal" ? options.draftId : undefined,
            scope: { story: `original-${id}`, branch: "main" },
            ...reviewedCast(checked, review),
            revision: 0,
        };
        await save(current => {
            if (options?.source === "studio" && publication && !exactRetry &&
                nextReservedTitleEdition(current, publication.titleId, publication.edition - 1) !== publication.edition) {
                throw Error("EditionChanged");
            }
            if (options?.source === "import" && !options.separateCopyConfirmed &&
                requiresTitleImportCopyConfirmation(checked, current)) {
                throw Error("EditionCopyConfirmationRequired");
            }
            // Keep the source through interrupted publication and recovery.
            const staged = stagePublication(current, { title, creationId: id, review });
            return options?.source === "import" && options.workshopItem
                ? withWorkshopSource(staged, title.id, options.workshopItem)
                : staged;
        });
        const created = (await creatorHost.call({
            op: "authoring_create",
            job: review.job,
            review_sha256: review.review_sha256,
            creation_id: id,
        })) as { session: string; scope: Scope; revision: number };
        if (
            typeof created?.session !== "string" ||
            !created.scope ||
            !sameScope(created.scope, title.scope) ||
            !Number.isSafeInteger(created.revision)
        )
            throw new Error("The publication could not be verified.");
        const published = { ...title, revision: created.revision };
        try {
            await acceptPublication(published);
        } finally {
            await creatorHost
                .call({
                    op: "close",
                    session: created.session,
                    scope: title.scope,
                })
                .catch(() => {});
        }
        return published;
    } finally {
        publishInFlight = false;
    }
}

export async function rehearseCreatorDraft(draft: CreatorDraft, review: ManualReview) {
    // One private seed per edited definition. Restarting a rehearsal forks its original opening.
    const id = await creationId("studio-rehearsal/" + JSON.stringify(draft));
    return publishCreatorTitle({ ...draft, id }, review, { source: "rehearsal", draftId: draft.id });
}

export function recordCreatorRevision(title: CreatorTitle, revision: number) {
    return save((current) => {
        const savedTitle = current.titles.find(
            (saved) => saved.id === title.id,
        );
        if (!savedTitle || savedTitle.revision >= revision) return current;
        return {
            ...current,
            titles: current.titles.map((saved) =>
                saved.id === title.id ? { ...saved, revision } : saved,
            ),
        };
    });
}

export async function openCastChat(character: {
    id: string;
    name: string;
    description: string;
    persona: string;
    opening: string;
    world: string;
    portrait?: string;
    place?: string;
}): Promise<CreatorTitle> {
    const id = `cast-${character.id}`;
    await recoverCreatorTitles();
    const saved = catalog.titles.find((title) => title.id === id);
    if (saved) return saved;
    const draft: CreatorDraft = {
        id,
        kind: "character",
        title: character.name,
        characterName: character.name,
        description: character.description,
        persona: character.persona,
        opening: character.opening,
        world: character.world,
        place: character.place ?? "Lantern Quay",
        portrait: character.portrait,
    };
    return publishCreatorTitle(draft, await previewCreatorDraft(draft));
}
