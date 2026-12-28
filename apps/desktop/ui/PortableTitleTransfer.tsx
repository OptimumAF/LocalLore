import { TitleReport } from "./TitleReport";
import { editionLabel, ListingMetadata, titleWithCopy } from "./ListingMetadata";
import { useId, useLayoutEffect, useRef, useState, type Ref } from "react";
import {
    creatorLibrary,
    CreatorCatalogWriteError,
    currentCreatorDraft,
    newCreatorDraft,
    nextLocalTitleEdition,
    maxTitleEdition,
    editionLimitMessage,
    saveCreatorDraft,
    normalizedDraft,
    previewCreatorDraft,
    publishCreatorTitle,
    recoverCreatorTitlesForCreation,
    rememberWorkshopSource,
    requiresTitleImportCopyConfirmation,
    syncCreatorAssignment,
    workshopItemsFor,
    type CreatorDraft,
    type CreatorTitle,
} from "./creator-library";
import { titleCover } from "./title-art";
import { OpeningPreview } from "./OpeningPreview";
import { readCreatorPortrait } from "./creator-portrait";
import { emptyCreatorRules, normalizeCreatorRules } from "./creator-rules";

type Definition = Omit<CreatorDraft, "id">;
type SelectedTitle = { definition: Definition; key: string };
type TitleImportReview = SelectedTitle & {
    separateCopy: boolean;
    workshopItem?: string;
    installed?: CreatorTitle;
};
type CachedItem = { id: string; title?: string; edition?: string; editionNumber?: number | null; error?: string };
type CachePage = { items: CachedItem[]; more: boolean };

const portraitPrefix = "data:image/webp;base64,";
const bundledPortrait = /^\/?media\/[a-z0-9_-]+\.webp$/;

function presentFailure(failure: unknown, action: "import" | "export") {
    if (failure instanceof CreatorCatalogWriteError && action === "import") {
        return "LocalLore couldn't save changes to My Titles. Check available disk space and retry. If it still fails, restart LocalLore.";
    }
    const code = failure instanceof Error ? failure.message : failure;
    if (typeof code === "string" && code.startsWith("TitleField: ")) {
        return code.slice("TitleField: ".length);
    }
    const messages: Record<string, string> = {
        PickerUnavailable:
            "The file picker couldn't be opened. Close any other file picker and try again.",
        InvalidTitleFile: "Choose a valid LocalLore .locallore-title file.",
        UnsupportedTitleVersion:
            "This title file uses a newer format. Open it with a version of LocalLore that supports it.",
        TitleFileTooLarge: "This title file exceeds the 512 KB limit.",
        InvalidTitleDefinition:
            "The title definition is incomplete or invalid.",
        InvalidTitlePortrait: "The portrait in this title couldn't be opened.",
        InvalidTitleSceneImage:
            "A scene image in this title is missing or couldn't be opened.",
        InvalidTitleRules: "The title's story rules are invalid.",
        TitleReadFailed:
            "The selected file couldn't be read. Try opening a local copy.",
        WorkshopReadFailed: "The downloaded Workshop folder could not be read.",
        WorkshopUnavailable: "There is no Workshop download folder for this installation.",
        WorkshopEditionChanged: "This Workshop title changed. Check downloads to review the current edition.",
        WorkshopDownloadUnavailable: "This Workshop title file is unavailable. Check its status in Steam, then check downloads again.",
        InvalidTitleExtension:
            "Use the .locallore-title extension for the saved file.",
        TitleWriteFailed:
            "The title file couldn't be saved. Try another folder or check available space.",
        TitleCleanupFailed:
            "The title file couldn't be saved. Check the folder for an incomplete .partial file before retrying.",
        ExportExists:
            "A file already uses that name. Choose a new name to save the title.",
        Io: "The title file couldn't be saved. Try another folder.",
        Busy: "Another title is being prepared. Try again in a moment.",
        PendingPublicationCapacity: "Finish an earlier title creation in Studio before adding another. Existing titles and pending records are still saved.",
        DraftPublicationPending: "An earlier creation for this title is still unconfirmed. Retry it in Studio before adding a different definition.",
        InvalidInput: "This title's opening or story rules are invalid.",
        InvalidProposal: "This title's opening couldn't be reviewed.",
        InvalidOrigin: "This title's opening couldn't be reviewed.",
        Conflict:
            "A local title already uses this identity. Check My Titles before retrying.",
        SessionLimit: "Close an open story session in Settings and try again.",
        Transport:
            "The local story store couldn't confirm the import. Retry to recover the title.",
        Closed: "The app window closed before the transfer finished.",
        Unsupported: "Title file transfer is available in the Windows app.",
    };
    return typeof code === "string" && Object.hasOwn(messages, code)
        ? messages[code]
        : action === "import"
          ? "The title couldn't be imported. Check My Titles before you retry."
          : "The title couldn't be exported. Try again.";
}

// A replacement can fail validation before the host compares edition keys.
// Keep transient picker and library failures retryable on the same preview.
function invalidatesWorkshopPreview(code: string) {
    return (
        code === "WorkshopEditionChanged" ||
        code === "WorkshopDownloadUnavailable" ||
        code === "InvalidTitleFile" ||
        code === "TitleFileTooLarge" ||
        code === "UnsupportedTitleVersion" ||
        code === "InvalidTitleDefinition" ||
        code === "InvalidTitlePortrait" ||
        code === "InvalidTitleSceneImage" ||
        code === "InvalidTitleRules" ||
        code.startsWith("TitleField: ")
    );
}

function reportImportFailure(failure: unknown) {
    const code = failure instanceof Error ? failure.message : failure;
    // Field diagnostics can quote an unknown key supplied by the file.
    return typeof code === "string" && code.startsWith("TitleField: ")
        ? "The selected title file failed field validation."
        : presentFailure(failure, "import");
}

async function checkImage(
    src: string,
    errorCode: string,
    forSceneExport = false,
): Promise<string> {
    try {
        if (!src.startsWith(portraitPrefix) || src.length > 240_000)
            throw new Error();
        const encoded = src.slice(portraitPrefix.length);
        const bytes = Uint8Array.from(atob(encoded), (char) =>
            char.charCodeAt(0),
        );
        const file = new Blob([bytes], { type: "image/webp" });
        const bitmap = await createImageBitmap(file);
        try {
            if (!bitmap.width || !bitmap.height) throw new Error();
            if (bitmap.width <= 600 && bitmap.height <= 600) return src;
            if (!forSceneExport) throw new Error();
        } finally {
            bitmap.close();
        }
        // Studio's encoder bounds both dimensions and the encoded length.
        // Only the outgoing copy changes. Keep already-portable bytes exact
        // so re-export and linked-ending checks keep the same edition key.
        return await readCreatorPortrait(file);
    } catch {
        throw new Error(errorCode);
    }
}

async function checkDefinitionImages(definition: Definition, outgoing = false) {
    for (const portrait of [
        definition.portrait,
        definition.supportingCharacter?.portrait,
        ...(definition.ensemble ?? []).map((member) => member.portrait),
        ...(definition.castDirectory ?? []).map((member) => member.portrait),
    ]) {
        if (portrait && !bundledPortrait.test(portrait))
            await checkImage(portrait, "InvalidTitlePortrait");
    }
    for (const image of definition.sceneImages ?? []) {
        const src = await checkImage(image.src, "InvalidTitleSceneImage", outgoing);
        if (outgoing) image.src = src;
    }
}

async function portablePortrait(portrait?: string) {
    if (portrait && bundledPortrait.test(portrait)) {
        const image = await fetch(portrait);
        if (!image.ok) throw new Error("InvalidTitlePortrait");
        return readCreatorPortrait(await image.blob());
    }
    return portrait;
}

async function makeDefinition(entry: CreatorTitle, persist = true): Promise<Definition> {
    const title = await syncCreatorAssignment(entry, persist);
    const supporting = title.supportingCharacter;
    const definition: Definition = {
        publication: title.publication,
        endingLinks: title.endingLinks,
        kind: title.kind ?? "story",
        title: title.title,
        description: title.description,
        characterName: title.characterName,
        persona: title.persona,
        confidence: title.confidence,
        opening: title.opening,
        place: title.place,
        world: title.world,
        sharedWorld: title.sharedWorld,
        portrait: await portablePortrait(title.portrait),
        castDirectory:
            title.castDirectory &&
            (await Promise.all(
                title.castDirectory.map(async (member) => ({
                    name: member.name,
                    role: member.role,
                    portrait: await portablePortrait(member.portrait),
                })),
            )),
        sceneImages: title.sceneImages?.map(({ id, label, src }) => ({
            id,
            label,
            src,
        })),
        ensemble:
            title.ensemble &&
            (await Promise.all(
                title.ensemble.map(async (person) => ({
                    ...person,
                    portrait: await portablePortrait(person.portrait),
                })),
            )),
        supportingCharacter: supporting && {
            name: supporting.name,
            portrait: await portablePortrait(supporting.portrait),
            persona: supporting.persona,
            confidence: supporting.confidence,
            place: supporting.place,
            opening: supporting.opening,
        },
        creator_rules: normalizeCreatorRules(title.creator_rules),
    };
    await checkDefinitionImages(definition, true);
    return definition;
}

export async function portableEditionKey(title: CreatorTitle): Promise<string> {
    const definition = await makeDefinition(title, false);
    const key = await window.__TAURI__.core.invoke("portable_title_edition_key", { definition });
    if (typeof key !== "string" || !/^[0-9a-f]{32}$/.test(key)) throw Error("InvalidTitleFile");
    return key;
}

function ImportPreview({ definition, titleLabel, heading, editionNotice }: {
    definition: Definition;
    titleLabel: string;
    heading: Ref<HTMLHeadingElement>;
    editionNotice?: string;
}) {
    const [selected, setSelected] = useState("");
    return (
        <article
            className="portable-title-preview"
            aria-label="Title file preview"
        >
            <header>
                {titleCover(definition) && (
                    <img src={titleCover(definition)} alt="" />
                )}
                <div>
                    <small>
                        {definition.kind === "story" ? "Story" : "Character"} ·{" "}
                        {definition.place}
                    </small>
                    <h3 ref={heading} tabIndex={-1} aria-describedby={editionNotice}>{titleLabel}</h3>
                    {definition.publication?.creator && <p>{definition.publication.creator}</p>}
                    <p>{definition.description}</p>
                {!!definition.endingLinks?.length && (
                    <p>Offers alternate openings from an earlier local campaign if you choose one.</p>
                )}
                    <ListingMetadata title={definition} />
                </div>
            </header>
            <p className="portable-title-cast">
                With{" "}
                {[
                    definition.characterName,
                    definition.supportingCharacter?.name,
                    ...(definition.ensemble ?? []).map((person) => person.name),
                ]
                    .filter(Boolean)
                    .join(" and ")}
            </p>
            <OpeningPreview
                text={definition.opening}
                alternatives={
                    definition.creator_rules?.alternate_openings ?? []
                }
                images={definition.sceneImages}
                selected={selected}
                onSelect={setSelected}
            />
        </article>
    );
}

async function existingTitle(selection: SelectedTitle) {
    const { key, definition } = selection;
    const installed = creatorLibrary.get().titles.find((title) => !title.rehearsalFor && title.id === key);
    if (installed) return installed;

    // A Studio publication keeps its local draft ID. Compare the same
    // exportable definition used for the file, excluding campaigns and
    // rehearsal state. A matching public ID alone never implies identity.
    for (const title of relatedTitles(selection)) {
        if (title.publication?.edition !== definition.publication?.edition) continue;
        const storedKey = await portableEditionKey(title).catch(() => undefined);
        if (storedKey === key && creatorLibrary.get().titles.includes(title)) return title;
    }
    return undefined;
}

function relatedTitles({ definition, key }: SelectedTitle) {
    const titleId = definition.publication?.titleId;
    if (!titleId) return [];
    return creatorLibrary.get().titles.filter(({ id, rehearsalFor, publication }) =>
        id !== key && !rehearsalFor && publication?.titleId === titleId
    );
}

function installedEditions(selection: SelectedTitle) {
    return relatedTitles(selection).map(title => title.publication!.edition);
}

function workshopNotice({ workshopItem, definition, installed }: TitleImportReview) {
    if (!workshopItem) return;
    const titleId = definition.publication?.titleId;
    const otherItems = new Set<string>();
    let changedIdentity = false;
    let previousLegacyTitle: string | undefined;
    for (const title of creatorLibrary.get().titles) {
        if (title.rehearsalFor) continue;
        for (const item of workshopItemsFor(title.id)) {
            if (item === workshopItem) {
                if (title.publication?.titleId !== titleId) changedIdentity = true;
                else if (!titleId && title.id !== installed?.id) previousLegacyTitle ??= title.title;
            } else if (titleId && title.publication?.titleId === titleId) {
                otherItems.add(item);
            }
        }
    }
    return [
        `Workshop item ${workshopItem}.`,
        changedIdentity && "This item previously supplied a different title ID in My Titles.",
        previousLegacyTitle && `This item previously supplied “${previousLegacyTitle}”. Neither file declares a public title ID, so LocalLore cannot verify whether these files are editions of the same title. Your installed copy and its saves stay in My Titles.`,
        otherItems.size && `Other Workshop items use this title ID: ${[...otherItems].join(", ")}. Check the source and credits.`,
        installed && "This exact title is already installed. You can remember this item for reporting on this device without adding a second copy.",
    ].filter(Boolean).join(" ");
}

// Compare title definitions only, independently of the campaign history.
function sameTitleFields(left: unknown, right: unknown) {
    const canonical = (value: unknown) => JSON.stringify(value, (_, field) =>
        field && typeof field === "object" && !Array.isArray(field)
            ? Object.fromEntries(Object.keys(field).sort().map(key => [key, field[key]]))
            : field,
    );
    return canonical(left) === canonical(right);
}

function EditionComparison({ selection, latest }: {
    selection: TitleImportReview;
    latest: number;
}) {
    const [comparedId, setComparedId] = useState<string>();
    const incoming = selection.definition;
    const edition = incoming.publication?.edition;
    if (!edition || !latest) return null;
    const installed = relatedTitles(selection).sort((a,b) => b.publication!.edition - a.publication!.edition);
    const preferred = selection.separateCopy ? edition : latest;
    const candidates = installed.filter(t => t.publication?.edition === preferred);
    // A pending publication can reserve this edition without an installed
    // copy. Compare the sole installed title or let the player choose among them.
    const existing = installed.find(t => t.id === comparedId) ?? (
        candidates.length === 1 ? candidates[0] :
        installed.length === 1 ? installed[0] : undefined
    );
    const catalog = creatorLibrary.get().titles;
    return (
        <section className="edition-comparison" aria-label="Edition comparison">
            {installed.length > 1 && (
                <label>
                    Compare with installed copy
                    <select value={existing?.id ?? ""} onChange={event => setComparedId(event.target.value)}>
                        {!existing && <option value="" disabled>Choose the copy in your Library</option>}
                        {installed.map(title =>
                            <option key={title.id} value={title.id}>{titleWithCopy(title, catalog)}</option>
                        )}
                    </select>
                </label>
            )}
            {existing
                ? <EditionDifferences key={existing.id} incoming={incoming} existing={existing} />
                : <p>{candidates.length > 1 && "Several copies share an edition number. "}Select your copy to check the changes before adding this file.</p>}
        </section>
    );
}

// Studio stores a copy of the shared opening on each person at the starting
// location. Report that text once. Keep openings at other locations in the comparison.
function castForComparison({ supportingCharacter, ensemble = [], place }: Pick<Definition, "supportingCharacter" | "ensemble" | "place">) {
    return [supportingCharacter, ...ensemble].map(person =>
        person && person.place.trim() === place.trim() ? { ...person, opening: undefined } : person
    );
}

type ComparableTitle = Omit<Definition, "kind"> & { kind?: CreatorDraft["kind"] };

function storyDifferences(incoming: ComparableTitle, existing: CreatorTitle, ignoreArtwork = false) {
    const storyChanges: string[] = [];
    const cast = (title: ComparableTitle) => castForComparison(title).map(person =>
        ignoreArtwork && person ? { ...person, portrait: undefined } : person,
    );
    const directory = (title: ComparableTitle) => (title.castDirectory ?? []).map(person =>
        ignoreArtwork ? { ...person, portrait: undefined } : person,
    );
    if ((incoming.kind ?? "story") !== (existing.kind ?? "story")) storyChanges.push("title type");
    if (incoming.title !== existing.title) storyChanges.push("title name");
    if (incoming.description !== existing.description) storyChanges.push("premise");
    if (incoming.opening !== existing.opening) storyChanges.push("opening");
    if (incoming.place !== existing.place) storyChanges.push("location");
    if (incoming.world !== existing.world || !!incoming.sharedWorld !== !!existing.sharedWorld) storyChanges.push("world");
    if (incoming.characterName !== existing.characterName || incoming.persona !== existing.persona ||
        incoming.confidence !== existing.confidence ||
        !sameTitleFields(cast(incoming), cast(existing)) ||
        !sameTitleFields(directory(incoming), directory(existing))) storyChanges.push("cast details");
    // Removing the last alternate opening drops an otherwise empty rule set.
    const { alternate_openings: nextOpenings = [], ...nextRules } = incoming.creator_rules ?? emptyCreatorRules;
    const { alternate_openings: oldOpenings = [], ...oldRules } = existing.creator_rules ?? emptyCreatorRules;
    if (!sameTitleFields(nextOpenings, oldOpenings)) storyChanges.push("alternate openings");
    if (!sameTitleFields(incoming.endingLinks ?? [], existing.endingLinks ?? [])) storyChanges.push("ending links");
    if (!sameTitleFields(nextRules, oldRules)) storyChanges.push("story rules");
    if (!ignoreArtwork && (incoming.portrait !== existing.portrait ||
        !sameTitleFields(incoming.sceneImages ?? [], existing.sceneImages ?? []))) storyChanges.push("artwork");
    return storyChanges;
}

// This local comparison is advisory. Native export validates the proposed
// edition's definition against the actual accepted seed before issuing a preview.
export function editionCopyDifferences(incoming: ComparableTitle, existing: CreatorTitle) {
    const storyChanges = storyDifferences(incoming, existing, true);
    if (incoming.publication?.creator !== existing.publication?.creator ||
        incoming.publication?.creatorId !== existing.publication?.creatorId) storyChanges.push("creator identity");
    return storyChanges;
}

function EditionDifferences({ incoming, existing }: { incoming: Definition; existing: CreatorTitle }) {
    const [installedOpening, setInstalledOpening] = useState("");
    const basis = existing.publication!.edition;
    const edition = incoming.publication!.edition;
    const storyChanges = storyDifferences(incoming, existing);
    const copyDifferences = editionCopyDifferences(incoming, existing);
    const listingChanges: string[] = [];
    if (copyDifferences.includes("creator identity")) listingChanges.push("creator identity");
    if (incoming.publication?.credits !== existing.publication?.credits) listingChanges.push("credits");
    if (incoming.publication?.language !== existing.publication?.language) listingChanges.push("language");
    if (incoming.publication?.genre !== existing.publication?.genre) listingChanges.push("genre");
    if (incoming.publication?.advisories !== existing.publication?.advisories) listingChanges.push("content advisories");
    const relation = edition < basis ? "Earlier edition" : edition > basis ? "Newer edition" : "Same edition number";
    return (
        <>
            <div role="status" aria-atomic="true">
                <strong>{relation} · {editionLabel(edition)}</strong>
                {storyChanges.length > 0 && <p>Story or presentation differences from {editionLabel(basis)} include {storyChanges.join(", ")}.</p>}
                {listingChanges.length > 0 && <p>Listing differences from {editionLabel(basis)} include {listingChanges.join(", ")}.</p>}
                {!storyChanges.length && !listingChanges.length && <p>No differences were found in the compared title fields of {editionLabel(basis)}.</p>}
                <p>{copyDifferences.length
                    ? `Keep playing on ${editionLabel(basis)} to preserve your history. These differences prevent selecting this edition for an updated copy: ${copyDifferences.join(", ")}.`
                    : "The compared campaign fields and declared creator identity match. LocalLore still needs to verify your actual saved campaign and the selected edition. Confirm you have permission to use it."} Importing the title leaves all your saves alone.</p>
                {edition > basis && !copyDifferences.length && (
                    <p>After adding this edition, open the older title and choose Export saved adventure to check whether an updated copy can travel to another Library.</p>
                )}
            </div>
            {(storyChanges.includes("opening") || storyChanges.includes("alternate openings")) && (
                <details>
                    <summary>Read the installed opening · {editionLabel(basis)}</summary>
                    <OpeningPreview
                        text={existing.opening}
                        alternatives={existing.creator_rules?.alternate_openings ?? []}
                        images={existing.sceneImages}
                        selected={installedOpening}
                        onSelect={setInstalledOpening}
                    />
                </details>
            )}
        </>
    );
}

function hasInstalledEdition(selection: SelectedTitle) {
    const edition = selection.definition.publication?.edition;
    return edition !== undefined && installedEditions(selection).includes(edition);
}

export function PortableTitleImport({
    onImported,
    onOpenTitle,
}: {
    onImported?: (title: CreatorTitle) => void;
    onOpenTitle: (title: CreatorTitle) => void;
}) {
    const [selection, setSelection] = useState<TitleImportReview>();
    const editionNoticeId = useId();
    const [ready, setReady] = useState<{ title: CreatorTitle; label: string }>();
    const [pending, setPending] = useState(false);
    const [notice, setNotice] = useState("");
    const [failure, setFailure] = useState<{ message: string; reportMessage?: string }>();
    const [downloads, setDownloads] = useState<CachePage & { stale?: boolean }>();
    const [downloadFailure, setDownloadFailure] = useState("");
    const panel = useRef<HTMLDivElement>(null);
    const importFile = useRef<HTMLButtonElement>(null);
    const checkDownloads = useRef<HTMLButtonElement>(null);
    const reviewHeading = useRef<HTMLHeadingElement>(null);
    const confirmImport = useRef<HTMLButtonElement>(null);
    const openImported = useRef<HTMLButtonElement>(null);
    const actionTrigger = useRef<HTMLButtonElement | null>(null);
    const nextFocus = useRef<"trigger" | "scan" | "review" | "confirm" | "open" | null>(null);

    useLayoutEffect(() => {
        if (pending || !nextFocus.current || !panel.current) return;
        const active = panel.current.ownerDocument.activeElement;
        const trigger = actionTrigger.current;
        const targets = {
            trigger: trigger?.isConnected ? trigger : importFile.current,
            scan: trigger?.isConnected ? trigger : checkDownloads.current,
            review: reviewHeading.current,
            confirm: confirmImport.current,
            open: openImported.current,
        };
        const destination = nextFocus.current;
        nextFocus.current = null;
        if (active === panel.current.ownerDocument.body ||
            (destination !== "scan" && panel.current.contains(active))) {
            targets[destination]?.focus();
        }
    }, [pending, ready, selection]);

    async function scanDownloads(trigger: HTMLButtonElement, after?: string) {
        if (trigger.ownerDocument.activeElement === trigger) {
            actionTrigger.current = trigger;
            nextFocus.current = "scan";
        }
        setPending(true);
        setDownloadFailure("");
        try {
            const page = await window.__TAURI__.core.invoke("portable_workshop_list", { after }) as CachePage;
            setDownloads(prev => ({ items: after ? [...(prev?.items ?? []), ...page.items] : page.items, more: page.more }));
        } catch (error) {
            // Keep report drafts mounted, but don't offer the old results as
            // ready. A failed next page doesn't invalidate the earlier pages.
            if (!after) setDownloads(page => page && { ...page, stale: true });
            setDownloadFailure(presentFailure(error, "import"));
        } finally { setPending(false); }
    }

    async function select(
        trigger: HTMLButtonElement,
        workshop?: { id: string; editionKey: string },
    ) {
        actionTrigger.current = trigger;
        nextFocus.current = "trigger";
        setSelection(undefined);
        setReady(undefined);
        if (workshop) setDownloadFailure("");
        else setFailure(undefined);
        setNotice("");
        setPending(true);
        try {
            const picked = (await window.__TAURI__.core.invoke(
                "portable_title_select",
                { workshopItemId: workshop?.id, workshopEditionKey: workshop?.editionKey },
            )) as SelectedTitle | null;
            if (!picked) return;
            if (!/^[0-9a-f]{32}$/.test(picked.key))
                throw new Error("InvalidTitleFile");
            await checkDefinitionImages(picked.definition);
            await recoverCreatorTitlesForCreation(picked.key);
            setFailure(undefined);
            const existing = await existingTitle(picked);
            if (existing && (!workshop || workshopItemsFor(existing.id).includes(workshop.id))) {
                const label = titleWithCopy(existing, creatorLibrary.get().titles);
                setNotice((workshop ? `Workshop item ${workshop.id} · ` : "") + label + " is already in My Titles.");
                nextFocus.current = "open";
                setReady({ title: existing, label });
                return;
            }
            nextFocus.current = "review";
            setSelection({
                ...picked,
                workshopItem: workshop?.id,
                installed: existing,
                separateCopy: !existing && requiresTitleImportCopyConfirmation({ ...picked.definition, id: picked.key }),
            });
        } catch (error) {
            const message = presentFailure(error, "import");
            if (workshop) {
                const code = error instanceof Error ? error.message : error;
                if (typeof code === "string" && invalidatesWorkshopPreview(code)) {
                    // The selected download is no longer valid. Keep other downloads
                    // and the item's reporting route, but require a fresh scan.
                    setDownloads(page => page && ({
                        ...page,
                        items: page.items.map(item =>
                            item.id === workshop.id && item.edition === workshop.editionKey
                                ? { id: item.id, error: code }
                                : item),
                    }));
                    setDownloadFailure(`Item ${workshop.id} · ${message}`);
                    nextFocus.current = "scan";
                    return;
                }
                setDownloadFailure(message);
                return;
            }
            setFailure({ message, reportMessage: reportImportFailure(error) });
        } finally {
            setPending(false);
        }
    }

    async function importSelected() {
        if (!selection) return;
        const { definition, key } = selection;
        nextFocus.current = "confirm";
        setPending(true);
        setFailure(undefined);
        try {
            await recoverCreatorTitlesForCreation(key);
            let title = await existingTitle(selection);
            if (selection.installed && title?.id !== selection.installed.id) throw Error("Conflict");
            const separateCopy = !title && requiresTitleImportCopyConfirmation({ ...definition, id: key });
            if (separateCopy && !selection.separateCopy) {
                // If the edition appeared after the preview, ask again before installing.
                setSelection({ ...selection, separateCopy: true });
                nextFocus.current = "review";
                return;
            }
            if (title && selection.workshopItem) {
                await rememberWorkshopSource(title, selection.workshopItem);
            }
            if (!title) {
                const draft = normalizedDraft({ ...definition, id: key });
                const review = await previewCreatorDraft(draft);
                title = await publishCreatorTitle(draft, review, {
                    source: "import",
                    separateCopyConfirmed: selection.separateCopy,
                    workshopItem: selection.workshopItem,
                });
            }
            const label = titleWithCopy(title, creatorLibrary.get().titles);
            setSelection(undefined);
            setNotice(selection.installed
                ? `Remembered Workshop item ${selection.workshopItem} for ${label}.`
                : separateCopy
                ? `Added ${label} as a separate copy. Existing campaigns keep their own copy.`
                : `${label} is ready to play in My Titles.`);
            nextFocus.current = "open";
            setReady({ title, label });
            if (!selection.installed) onImported?.(title);
        } catch (error) {
            if (error instanceof Error && error.message === "EditionCopyConfirmationRequired") {
                setSelection({ ...selection, separateCopy: true });
                nextFocus.current = "review";
                return;
            }
            setFailure({ message: presentFailure(error, "import") });
        } finally {
            setPending(false);
        }
    }

    const latestEdition = selection && !selection.installed ? Math.max(0, ...installedEditions(selection)) : 0;
    const sourceNotice = selection && workshopNotice(selection);
    const editionNotice = selection?.separateCopy
        ? hasInstalledEdition(selection)
            ? "An installed title uses the same title ID and edition. Add this file as a separate copy to keep both. Existing campaigns stay with their original copy. Open the added copy in My Titles to start its own campaign."
            : "An earlier unconfirmed title uses the same title ID and edition. Add this file as a separate copy to keep both. Existing campaigns stay with their original copy. Open the added copy in My Titles to start its own campaign."
        : latestEdition
          ? `Already in My Titles: ${editionLabel(latestEdition)}. Existing adventures keep their original edition when you add this file. Open the added edition in My Titles to start its own campaign.`
          : undefined;

    return (
        <div className="portable-title-transfer" ref={panel}>
            {selection ? (
                <>
                    <ImportPreview
                        definition={selection.definition}
                        titleLabel={titleWithCopy(selection.installed ?? { ...selection.definition, id: selection.key }, creatorLibrary.get().titles)}
                        heading={reviewHeading}
                        editionNotice={sourceNotice || editionNotice ? editionNoticeId : undefined}
                    />
                    {(sourceNotice || editionNotice) && (
                        <div id={editionNoticeId}>
                            {sourceNotice && <p>{sourceNotice}</p>}
                            {editionNotice && <p>{editionNotice}</p>}
                        </div>
                    )}
                    <EditionComparison key={selection.key} selection={selection} latest={latestEdition} />
                    <div className="portable-title-actions">
                        <button
                            type="button"
                            className="shell-secondary"
                            ref={confirmImport}
                            aria-describedby={sourceNotice || editionNotice ? editionNoticeId : undefined}
                            onClick={() => void importSelected()}
                            disabled={pending}
                        >
                            {selection.installed
                                ? pending ? "Saving source" : "Remember Workshop item"
                                : pending ? "Importing title" : selection.separateCopy ? "Add as separate copy" : "Add to My Titles"}
                        </button>
                        <button
                            type="button"
                            className="shell-secondary"
                            onClick={() => {
                                nextFocus.current = "trigger";
                                setSelection(undefined);
                                setFailure(undefined);
                            }}
                            disabled={pending}
                        >
                            Cancel
                        </button>
                    </div>
                </>
            ) : (
                <button
                    type="button"
                    className="shell-secondary"
                    ref={importFile}
                    onClick={(event) => void select(event.currentTarget)}
                    disabled={pending}
                >
                    Import title file
                </button>
            )}
            {notice && <p role="status">{notice}</p>}
            <details hidden={Boolean(selection)}>
                <summary>Downloaded Workshop titles</summary>
                <p>Find title files already on this computer. Preview an edition before adding it to your library. Existing episodes keep their own copy.</p>
                <button type="button" className="shell-secondary" ref={checkDownloads} disabled={pending}
                    onClick={(event) => void scanDownloads(event.currentTarget)}>Check downloads</button>
                {downloadFailure && <p role="alert">{downloadFailure}</p>}
                {downloads?.stale && <p>Check downloads again to refresh the list before previewing a title.</p>}
                {!downloadFailure && downloads && !downloads.stale && !downloads.items.length && <p role="status">No downloaded LocalLore Workshop title files were found.</p>}
                {!!downloads?.items.length && <ul>{downloads.items.map(({ id, title, edition, editionNumber, error }) =>
                    <li key={id}>{title && edition ? <>
                        <button type="button" className="shell-secondary" disabled={pending || downloads.stale} onClick={(event) => void select(event.currentTarget, { id, editionKey: edition })}>
                            {downloads.stale ? "Last seen" : "Preview"} {title}{editionNumber != null ? ` · Edition ${editionNumber}` : ""} · Item {id}
                        </button>
                        <TitleReport
                            item={id}
                            title={title}
                            publicEdition={editionNumber}
                            localReference={edition}
                        />
                    </> : <>
                        <span>Item {id} · {presentFailure(error, "import")}</span>
                        <TitleReport item={id} problem={reportImportFailure(error)} />
                    </>}</li>
                )}</ul>}
                {downloads?.more && !downloads.stale && <button type="button" disabled={pending}
                    onClick={(event) => void scanDownloads(event.currentTarget, downloads.items.at(-1)?.id)}>Show more downloads</button>}
            </details>
            {ready && (
                <button
                    type="button"
                    className="shell-secondary"
                    ref={openImported}
                    onClick={() => onOpenTitle(ready.title)}
                >
                    Open {ready.label}
                </button>
            )}
            {failure && <p role="alert">{failure.message}</p>}
            {failure?.reportMessage && <TitleReport problem={failure.reportMessage} />}
        </div>
    );
}

export function PortableTitleExport({
    title,
    onOpenStudio,
}: {
    title: CreatorTitle;
    onOpenStudio: () => void;
}) {
    const [pending, setPending] = useState(false);
    const [notice, setNotice] = useState("");
    const [failure, setFailure] = useState("");

    const [draftInUse, setDraftInUse] = useState(false);
    const actionTrigger = useRef<HTMLButtonElement | null>(null);
    const resumeDraft = useRef<HTMLButtonElement>(null);

    function begin(trigger: HTMLButtonElement) {
        actionTrigger.current = trigger.ownerDocument.activeElement === trigger ? trigger : null;
        setDraftInUse(false);
        setPending(true);
        setFailure("");
        setNotice("");
    }

    useLayoutEffect(() => {
        if (pending) return;
        const trigger = actionTrigger.current;
        actionTrigger.current = null;
        if (!trigger?.isConnected) return;
        // Disabling an action during the file dialog can drop keyboard focus
        // to the page. Respect any other control the player moved to.
        const { activeElement, body } = trigger.ownerDocument;
        if (activeElement === body || activeElement === trigger)
            (resumeDraft.current ?? trigger).focus();
    }, [pending, draftInUse]);

    const editionLimit = !!title.publication &&
        nextLocalTitleEdition(title.publication.titleId, title.publication.edition) > maxTitleEdition;

    async function editCopy(trigger: HTMLButtonElement, revise = false) {
        begin(trigger);
        try {
            const definition = await makeDefinition(title);
            const existing = currentCreatorDraft();
            if (existing) {
                setDraftInUse(true);
                setNotice(
                    `Resume or discard “${existing.title || existing.characterName || "Untitled"}” in Studio before starting another draft.`,
                );
                return;
            }
            const fresh = newCreatorDraft();
            const previous = definition.publication;
            const titleId = previous?.titleId ?? (/^[0-9a-f]{32}$/.test(title.id) ? title.id : fresh.id);
            const publication = revise
                ? { ...previous, titleId, edition: nextLocalTitleEdition(titleId, previous?.edition ?? 1) }
                : { ...previous, ...fresh.publication!, creator: undefined, creatorId: undefined };
            if (publication.edition > maxTitleEdition) {
                setFailure(editionLimitMessage);
                return;
            }
            await saveCreatorDraft({ ...definition, id: fresh.id, publication });
            // The requested draft is saved even if the author has left this title.
            // Only the originating title view may open Studio automatically.
            if (trigger.isConnected) onOpenStudio();
        } catch {
            setFailure("The editable copy could not be saved. Try again.");
        } finally {
            setPending(false);
        }
    }

    async function save(trigger: HTMLButtonElement) {
        begin(trigger);
        try {
            const definition = await makeDefinition(title);
            const saved = await window.__TAURI__.core.invoke(
                "portable_title_export",
                { definition },
            );
            if (saved === true) setNotice("Title file saved.");
            else if (saved !== false) throw new Error("TitleWriteFailed");
        } catch (error) {
            setFailure(presentFailure(error, "export"));
        } finally {
            setPending(false);
        }
    }

    return (
        <div className="portable-title-transfer">
            <div className="portable-title-actions">
                <button
                    type="button"
                    className="shell-secondary"
                    onClick={(event) => void save(event.currentTarget)}
                    disabled={pending}
                >
                    Export title file
                </button>
                <button type="button" className="shell-secondary"
                    onClick={(event) => void editCopy(event.currentTarget, true)} disabled={pending || editionLimit}>
                    Revise this title in Studio
                </button>
                <button
                    type="button"
                    className="shell-secondary"
                    onClick={(event) => void editCopy(event.currentTarget)}
                    disabled={pending}
                >
                    Edit a copy in Studio
                </button>
                {draftInUse && (
                    <button
                        type="button"
                        ref={resumeDraft}
                        className="shell-secondary"
                        onClick={onOpenStudio}
                        disabled={pending}
                    >
                        Resume Studio draft
                    </button>
                )}
            </div>
            {editionLimit && <p>{editionLimitMessage}</p>}
            <p>Shares the title's cast, places, openings, rules, and images.</p>
            {notice && <p role="status">{notice}</p>}
            {failure && <p role="alert">{failure}</p>}
        </div>
    );
}
