import { creatorStarters } from "./creator-starters";
import { copyReference, ListingMetadata, titleWithEdition } from "./ListingMetadata";
import {
    castRoles,
    DuplicateStatNameError,
    emptyCreatorRules,
    type CreatorRole,
} from "./creator-rules";
import {
    useEffect,
    useId,
    useRef,
    useState,
    useSyncExternalStore,
    type FormEvent,
    type ReactNode,
    type Ref,
} from "react";
import {
    creatorLibrary,
    creatorDraftLocked,
    pendingCreatorPublications,
    creatorDraftDefaults as defaultsFor,
    currentCreatorDraft,
    discardCreatorDraft,
    maxCreatorSceneImageCharacters,
    maxCreatorSceneImages,
    maxCastDirectoryEntries,
    maxCastDirectoryArt,
    newCreatorDraft,
    studioPublicationDraft,
    maxTitleEdition,
    editionLimitMessage,
    normalizedDraft,
    previewCreatorDraft,
    publicCreatorIdError,
    publicStudioCreatorId,
    rehearseCreatorDraft,
    publishCreatorTitle,
    recoverCreatorTitles,
    retryPendingCreatorPublication,
    saveCreatorDraft,
    type CreatorDraft,
    type CreatorKind,
    type CreatorSupportingCharacter,
    type CreatorTitle,
    type ManualReview,
} from "./creator-library";
import {
    chooseCreatorPortrait,
    readCreatorPortrait,
    usesNativePortraitPicker,
} from "./creator-portrait";
import { CreatorPortraitPicker } from "./CreatorPortraitPicker";
import {
    CreatorRulesEditor,
    CreatorRulesPreview,
    invalidStatNameId,
} from "./CreatorRulesEditor";
import { EndingLinksEditor } from "./EndingLinks";
import { CastDirectory } from "./CastDirectory";
import { titleCover } from "./title-art";
import { OpeningPreview } from "./OpeningPreview";

type TitleAction = (title: CreatorTitle) => void;
type Preview = { draft: CreatorDraft; review: ManualReview; selectedOpening: string };
type EditStep = "opening" | "details";
type Step = EditStep | "preview";

export type StudioRehearsalReturn = { draftId: string; editStep: EditStep };
export const studioEditHeadingId = "studio-edit-heading";

const openingErrorId = "studio-opening-error";
const requiredOpeningFields = [
    { name: "title", label: "Story title" },
    { name: "characterName", label: "Character name" },
    { name: "opening", label: "Opening message" },
] as const;
type OpeningFieldName = (typeof requiredOpeningFields)[number]["name"] | "creatorId";
type OpeningError = { name: OpeningFieldName; message: string };
type FieldError =
    | { step: "opening"; issue: OpeningError }
    | { step: "details"; issue: DuplicateStatNameError };

function authorError(error: unknown) {
    const message = error instanceof Error ? error.message : "";
    const messages: Record<string, string> = {
        Busy: "Another review is in progress. Try again in a moment.",
        InvalidInput: "Check the title fields and their length limits.",
        InvalidProposal: "Check the place, character, and world information.",
        InvalidCreatorRules:
            "Check the play rules and their character, stat, and image references.",
        InvalidOrigin:
            "The title could not be reviewed. Check the title and character details.",
        Conflict:
            "The saved title has changed. Reopen My Titles and try again.",
        Unsupported: "The local story store is unavailable.",
        NotFound: "The preview has expired. Preview your draft again.",
        Stale: "The preview has changed. Preview your draft again.",
        EditionChanged: "An edition of this title has since been saved or reserved. Preview your draft again to review its new edition number.",
        DraftPublicationPending: "Retry the earlier publication before publishing different edits to this draft.",
        PendingPublicationCapacity: "Finish an earlier title creation before starting another. Your draft and earlier publication records are still saved.",
        SessionLimit: "Close another open title before publishing this one.",
        Transport: "The local story store could not be reached. Try again.",
        Wire: "The local story store returned an incomplete reply. Try again.",
    };
    return messages[message] ?? (message || "The title could not be saved.");
}

function Portrait({
    source,
    name,
    className,
    alt = "",
}: {
    source?: string;
    name: string;
    className: string;
    alt?: string;
}) {
    return (
        <div className={className + " creator-portrait"}>
            {source ? (
                <img src={source} alt={alt} />
            ) : (
                <span aria-hidden="true">
                    {name.trim().slice(0, 1).toUpperCase() || "L"}
                </span>
            )}
        </div>
    );
}

function StudioHeader({
    children,
    title,
}: {
    children?: ReactNode;
    title: string;
}) {
    return (
        <header className="creator-topline">
            <h1>{title}</h1>
            {children}
        </header>
    );
}

function PreviewCard({
    draft,
    headingRef,
    selectedOpening,
    onSelectOpening,
}: {
    draft: CreatorDraft;
    headingRef: Ref<HTMLHeadingElement>;
    selectedOpening: string;
    onSelectOpening: (id: string) => void;
}) {
    const openings = draft.creator_rules?.alternate_openings ?? [];
    const otherSpeakers = [
        ...(draft.supportingCharacter ? [draft.supportingCharacter] : []),
        ...(draft.ensemble ?? []),
    ];
    const speakerNames = [
        draft.characterName,
        ...otherSpeakers.map(({ name }) => name),
    ];
    const worldAudience = draft.sharedWorld
        ? ["you", ...speakerNames]
        : ["you", draft.characterName];
    return (
        <section className="creator-preview" aria-label="Title preview">
            <div className="creator-preview-heading">
                <div className="creator-preview-identity">
                    <Portrait
                        source={titleCover(draft)}
                        name={draft.characterName}
                        className="creator-avatar creator-frontispiece"
                    />
                    <div>
                        <span>
                            {draft.kind === "story"
                                ? "Story preview"
                                : "Character preview"}
                        </span>
                        <h2 ref={headingRef} tabIndex={-1}>
                            {titleWithEdition(draft)}
                        </h2>
                    </div>
                </div>
                <p>{draft.description}</p>
            </div>
            <div className="creator-preview-body">
                <div className="creator-preview-opening">
                    <h3>Opening</h3>
                    <small>{draft.place}</small>
                    <OpeningPreview
                        text={draft.opening}
                        alternatives={openings}
                        images={draft.sceneImages}
                        selected={selectedOpening}
                        onSelect={onSelectOpening}
                    />
                    {openings.length > 0 && <small>Playtest starts with the selected opening.</small>}
                </div>
                <details className="creator-preview-context">
                    <summary>Publishing and sharing</summary>
                    <ListingMetadata title={draft} />
                    <p>
                        Publish adds this title to My Titles on this device.
                        Open its title details and choose Export title file to
                        share the cast, openings, artwork, and rules. Each
                        reader starts their own story. Private character
                        knowledge is part of the title file. Include only
                        fictional information you want to share.
                    </p>
                </details>
                <details className="creator-preview-context">
                    <summary>Character and world</summary>
                    <dl>
                        <dt>{draft.characterName}</dt>
                        <dd>{draft.persona}</dd>
                        {draft.confidence && (
                            <>
                                <dt>
                                    Shared with you by {draft.characterName}
                                </dt>
                                <dd>{draft.confidence}</dd>
                            </>
                        )}
                        <dt>World information</dt>
                        <dd>
                            {draft.world}
                            {draft.supportingCharacter && (
                                <small className="creator-world-audience">
                                    Known to{" "}
                                    {new Intl.ListFormat("en").format(
                                        worldAudience,
                                    )}
                                    .
                                </small>
                            )}
                        </dd>
                    </dl>
                </details>
                {otherSpeakers.map((person) => (
                    <details
                        key={person.name}
                        className="creator-preview-context"
                    >
                        <summary>
                            {person.name} · {person.place}
                        </summary>
                        {person.portrait && (
                            <Portrait
                                source={person.portrait}
                                name={person.name}
                                className="creator-avatar"
                                alt={`Portrait of ${person.name}`}
                            />
                        )}
                        <dl>
                            <dt>Persona</dt>
                            <dd>{person.persona}</dd>
                            {person.confidence && (
                                <>
                                    <dt>Shared with you by {person.name}</dt>
                                    <dd>{person.confidence}</dd>
                                </>
                            )}
                            <dt>{person.place}</dt>
                            <dd>{person.opening}</dd>
                        </dl>
                    </details>
                ))}
                {!!draft.castDirectory?.length && (
                    <details className="creator-preview-context">
                        <summary>Cast directory</summary>
                        <CastDirectory title={draft} />
                    </details>
                )}
                {!!draft.sceneImages?.length && (
                    <details className="creator-preview-context">
                        <summary>Scene images</summary>
                        <ul className="creator-image-gallery">
                            {draft.sceneImages.map(({ id, src, label }) => (
                                <li key={id}>
                                    <img
                                        className="creator-scene-image"
                                        src={src}
                                        alt={label}
                                    />
                                    <span>{label}</span>
                                </li>
                            ))}
                        </ul>
                    </details>
                )}
            </div>
            {draft.creator_rules && (
                <CreatorRulesPreview
                    rules={draft.creator_rules}
                    sceneImages={draft.sceneImages}
                    speakerNames={speakerNames}
                />
            )}
        </section>
    );
}

function OpeningFields({
    draft,
    openingError,
    change,
    onCreatorId,
    headingRef,
    onPickPortrait,
}: {
    draft: CreatorDraft;
    openingError: OpeningError | null;
    change: (fields: Partial<CreatorDraft>) => void;
    onCreatorId: (creatorId?: string) => void;
    headingRef: Ref<HTMLHeadingElement>;
    onPickPortrait: (file?: File) => void;
}) {
    const [identityError, setIdentityError] = useState("");
    const identityRequest = useRef(0);
    function validationProps(name: OpeningFieldName) {
        return {
            name,
            "aria-invalid": openingError?.name === name || undefined,
            "aria-describedby": openingError?.name === name ? openingErrorId : undefined,
        };
    }
    return (
        <section className="creator-panel creator-fields">
            <h2 id={studioEditHeadingId} ref={headingRef} tabIndex={-1}>
                Create an opening
            </h2>
            <div className="creator-type">
                <span id="creator-kind-label">Title type</span>
                <div
                    className="creator-kind"
                    role="group"
                    aria-labelledby="creator-kind-label"
                >
                    {(["story", "character"] as CreatorKind[]).map((kind) => (
                        <button
                            type="button"
                            key={kind}
                            aria-pressed={draft.kind === kind}
                            onClick={() => change({ kind })}
                        >
                            {kind === "story" ? "Story" : "Character"}
                        </button>
                    ))}
                </div>
            </div>
            {draft.kind === "story" && (
                <label>
                    Story title
                    <input
                        {...validationProps("title")}
                        required
                        value={draft.title}
                        maxLength={80}
                        onChange={(event) =>
                            change({ title: event.target.value })
                        }
                    />
                </label>
            )}
            {draft.publication && <details className="creator-preview-context">
                <summary>Public listing and credits</summary>
                <p>An optional public creator ID lets readers match your titles across editions. It is a self-declared credit. Anyone with the file can copy it.</p>
                <label>Public creator ID
                    <input {...validationProps("creatorId")} value={draft.publication.creatorId ?? ""} maxLength={32}
                        onChange={(event) => {
                            identityRequest.current++;
                            setIdentityError("");
                            onCreatorId(event.target.value.trim() || undefined);
                        }} />
                </label>
                {openingError?.name === "creatorId" && (
                    <p id={openingErrorId} className="creator-message creator-error" role="alert">
                        {openingError.message}
                    </p>
                )}
                <button type="button" onClick={async (event) => {
                    const button = event.currentTarget;
                    const request = ++identityRequest.current;
                    const current = () => request === identityRequest.current &&
                        button.isConnected && !button.matches(":disabled");
                    setIdentityError("");
                    try {
                        const creatorId = await publicStudioCreatorId();
                        if (current()) onCreatorId(creatorId);
                    } catch {
                        if (current()) setIdentityError("The creator ID could not be saved. Try again or leave the field empty.");
                    }
                }}>Use my Studio creator ID</button>
                {identityError && <p role="alert">{identityError}</p>}
                {([
                    ["creator", "Public creator credit (optional)", 48],
                    ["language", "Story language", 48],
                    ["genre", "Story genre", 48],
                    ["advisories", "Content advisories", 160],
                    ["credits", "Asset and contributor credits", 240],
                ] as const).map(([key, label, maxLength]) => (
                    <label key={key}>{label}
                        <input value={draft.publication?.[key] ?? ""} maxLength={maxLength}
                            onChange={(event) => change({ publication: { ...draft.publication!, [key]: event.target.value } })} />
                    </label>
                ))}
            </details>}
            <label>
                Character name
                <input
                    {...validationProps("characterName")}
                    required
                    value={draft.characterName}
                    maxLength={40}
                    onChange={(event) =>
                        change({ characterName: event.target.value })
                    }
                />
            </label>
            <label>
                Opening message
                <textarea
                    {...validationProps("opening")}
                    required
                    rows={4}
                    value={draft.opening}
                    maxLength={400}
                    onChange={(event) =>
                        change({ opening: event.target.value })
                    }
                />
            </label>
            <details className="creator-opening-art">
                <summary>Lead portrait</summary>
                <DraftArtwork
                    draft={draft}
                    change={change}
                    onPickPortrait={onPickPortrait}
                />
            </details>
        </section>
    );
}

function DraftArtwork({
    draft,
    change,
    onPickPortrait,
}: {
    draft: CreatorDraft;
    change: (fields: Partial<CreatorDraft>) => void;
    onPickPortrait: (file?: File) => void;
}) {
    return (
        <div className="creator-media">
            <Portrait
                source={draft.portrait}
                name={draft.title.trim() || draft.characterName}
                className="creator-avatar creator-frontispiece"
                alt="Selected artwork"
            />
            <CreatorPortraitPicker
                portrait={draft.portrait}
                onPick={onPickPortrait}
                onChange={(portrait) => change({ portrait })}
            />
        </div>
    );
}

function VoiceExamples({
    name,
    lines,
    onChange,
}: {
    name: string;
    lines: string[];
    onChange: (lines: string[]) => void;
}) {
    return (
        <details className="creator-voice-examples">
            <summary>
                Example dialogue {lines.length > 0 && `(${lines.length})`}
            </summary>
            <p className="creator-field-help">
                Give {name || "this character"} up to three public lines to
                guide their speaking style.
            </p>
            {lines.map((example, index) => (
                <div key={index}>
                    <label>
                        Example {index + 1}
                        <input
                            value={example}
                            maxLength={120}
                            onChange={(event) =>
                                onChange(
                                    lines.map((old, i) =>
                                        i === index ? event.target.value : old,
                                    ),
                                )
                            }
                        />
                    </label>
                    <button
                        type="button"
                        className="creator-button"
                        aria-label={`Remove example ${index + 1}`}
                        onClick={() =>
                            onChange(lines.filter((_, i) => i !== index))
                        }
                    >
                        Remove
                    </button>
                </div>
            ))}
            {lines.length < 3 && (
                <button
                    type="button"
                    className="creator-button"
                    onClick={() => onChange([...lines, ""])}
                >
                    Add example line
                </button>
            )}
        </details>
    );
}

function ConfidenceField({
    name,
    value,
    onChange,
}: {
    name: string;
    value?: string;
    onChange: (confidence: string) => void;
}) {
    return (
        <label>
            {name || "Character"}'s confidence
            <textarea
                rows={2}
                value={value ?? ""}
                maxLength={240}
                onChange={(event) => onChange(event.target.value)}
            />
            <small className="creator-field-help">
                Optional. A fact this character has already shared privately
                with the player.
            </small>
        </label>
    );
}

function SupportingCharacterFields({
    firstPlace,
    additionalSpeakers,
    sectionId,
    value,
    onChange,
    onPickPortrait,
    examples,
}: {
    firstPlace: string;
    additionalSpeakers: number;
    examples: ReactNode;
    sectionId: string;
    value?: CreatorSupportingCharacter;
    onChange: (value?: CreatorSupportingCharacter) => void;
    onPickPortrait: (file?: File) => void;
}) {
    const [confirmRemoval, setConfirmRemoval] = useState(false);
    const removalHeadingId = useId();
    const toggleButton = useRef<HTMLButtonElement>(null);
    const keepCastButton = useRef<HTMLButtonElement>(null);
    const showRemoval = !!value && additionalSpeakers > 0 && confirmRemoval;

    useEffect(() => {
        if (showRemoval) keepCastButton.current?.focus();
    }, [showRemoval]);
    useEffect(() => {
        if (!value || !additionalSpeakers) setConfirmRemoval(false);
    }, [value, additionalSpeakers]);

    function toggle() {
        if (value && additionalSpeakers > 0) {
            setConfirmRemoval(true);
            return;
        }
        setConfirmRemoval(false);
        onChange(
            value
                ? undefined
                : { name: "", persona: "", place: firstPlace, opening: "" },
        );
    }
    return (
        <section
            className="creator-panel creator-fields"
            aria-labelledby={sectionId}
        >
            <h2 id={sectionId} tabIndex={-1}>
                Supporting character
            </h2>
            <p className="creator-field-help">
                Choose their starting place. Speakers who share a place can join
                the same conversation.
            </p>
            <button
                type="button"
                ref={toggleButton}
                className="creator-button creator-rule-add"
                aria-expanded={!!value}
                onClick={toggle}
            >
                {value
                    ? "Remove supporting character"
                    : "Add supporting character"}
            </button>
            {showRemoval && (
                <section
                    className="creator-panel"
                    aria-labelledby={removalHeadingId}
                >
                    <h3 id={removalHeadingId}>
                        Remove the supporting character and other speakers?
                    </h3>
                    <p>
                        This also removes {additionalSpeakers} additional{" "}
                        {additionalSpeakers === 1 ? "speaker" : "speakers"},
                        including their authored details and agendas. Review any
                        story rules that referred to them before previewing again.
                    </p>
                    <div className="creator-actions">
                        <button
                            ref={keepCastButton}
                            type="button"
                            className="creator-button"
                            onClick={() => {
                                setConfirmRemoval(false);
                                toggleButton.current?.focus();
                            }}
                        >
                            Keep cast
                        </button>
                        <button
                            type="button"
                            className="creator-button"
                            onClick={() => {
                                setConfirmRemoval(false);
                                onChange(undefined);
                                toggleButton.current?.focus();
                            }}
                        >
                            Remove supporting character and other speakers
                        </button>
                    </div>
                </section>
            )}
            {value && (
                <>
                    <label>
                        Supporting character name
                        <input
                            required
                            maxLength={40}
                            value={value.name}
                            onChange={(event) =>
                                onChange({ ...value, name: event.target.value })
                            }
                        />
                    </label>
                    <label>
                        Supporting character persona
                        <textarea
                            rows={2}
                            required
                            value={value.persona}
                            maxLength={280}
                            onChange={(event) =>
                                onChange({
                                    ...value,
                                    persona: event.target.value,
                                })
                            }
                        />
                    </label>
                    <div
                        className="creator-media"
                        role="group"
                        aria-label="Supporting character portrait"
                    >
                        <Portrait
                            source={value.portrait}
                            name={value.name}
                            className="creator-avatar"
                            alt=""
                        />
                        <CreatorPortraitPicker
                            portrait={value.portrait}
                            onPick={onPickPortrait}
                            onChange={(portrait) =>
                                onChange({ ...value, portrait })
                            }
                        />
                    </div>
                    {examples}
                    <ConfidenceField
                        name={value.name || "Supporting character"}
                        value={value.confidence}
                        onChange={(confidence) =>
                            onChange({ ...value, confidence })
                        }
                    />
                    <label>
                        Starting place for this character
                        <input
                            required
                            maxLength={48}
                            list={sectionId + "-places"}
                            value={value.place}
                            onChange={(event) =>
                                onChange({
                                    ...value,
                                    place: event.target.value,
                                })
                            }
                        />
                    </label>
                    <datalist id={sectionId + "-places"}>
                        <option value={firstPlace} />
                    </datalist>
                    {value.place.trim() === firstPlace.trim() ? (
                        <p>This character shares the opening scene.</p>
                    ) : (
                        <label>
                            Arrival message
                            <textarea
                                rows={3}
                                required
                                maxLength={400}
                                value={value.opening}
                                onChange={(event) =>
                                    onChange({
                                        ...value,
                                        opening: event.target.value,
                                    })
                                }
                            />
                        </label>
                    )}
                </>
            )}
        </section>
    );
}

function DetailFields({
    draft,
    statNameError,
    change,
    headingRef,
    onPickPortrait,
    onPickSupportingPortrait,
    onAddSceneImage,
    onPickDirectoryPortrait,
    onPickEnsemblePortrait,
}: {
    draft: CreatorDraft;
    statNameError?: DuplicateStatNameError;
    change: (fields: Partial<CreatorDraft>) => void;
    headingRef: Ref<HTMLHeadingElement>;
    onPickPortrait: (file?: File) => void;
    onPickSupportingPortrait: (file?: File) => void;
    onAddSceneImage: (file?: File) => void;
    onPickDirectoryPortrait: (index: number, file?: File) => void;
    onPickEnsemblePortrait: (index: number, file?: File) => void;
}) {
    const fallback = defaultsFor(draft);
    const images = draft.sceneImages ?? [];
    const worldHelp = useId();
    const sectionId = useId();
    const section = (name: string) => `${sectionId}-${name}`;
    function examplesFor(role: CreatorRole, name: string) {
        const rules = draft.creator_rules ?? emptyCreatorRules;
        const agenda = rules.speaker_agendas?.[role];
        return (
            <VoiceExamples
                name={name}
                lines={agenda?.voice_examples ?? []}
                onChange={(voice_examples) =>
                    change({
                        creator_rules: {
                            ...rules,
                            speaker_agendas: {
                                ...rules.speaker_agendas,
                                [role]: { ...agenda, voice_examples },
                            },
                        },
                    })
                }
            />
        );
    }
    function renameStartingPlace(place: string) {
        const nextPlace = defaultsFor({ ...draft, place }).place;
        const atOpening = (character: CreatorSupportingCharacter) =>
            character.place.trim() === fallback.place;
        const supportingCharacter = draft.supportingCharacter;
        change({
            place,
            supportingCharacter:
                supportingCharacter && atOpening(supportingCharacter)
                    ? { ...supportingCharacter, place: nextPlace }
                    : supportingCharacter,
            ensemble: draft.ensemble?.map((character) =>
                atOpening(character)
                    ? { ...character, place: nextPlace }
                    : character,
            ),
        });
    }
    function changeSupportingCharacter(
        supportingCharacter?: CreatorSupportingCharacter,
    ) {
        const rules = draft.creator_rules;
        change({
            supportingCharacter,
            ensemble: supportingCharacter ? draft.ensemble : undefined,
            sharedWorld:
                supportingCharacter &&
                (!draft.supportingCharacter || draft.sharedWorld)
                    ? true
                    : undefined,
            ...(!supportingCharacter &&
                rules && {
                    creator_rules: {
                        ...rules,
                        speaker_agendas: rules.speaker_agendas && {
                            lead: rules.speaker_agendas.lead,
                        },
                        keeper_loan:
                            rules.keeper_loan?.keeper === "supporting"
                                ? undefined
                                : rules.keeper_loan,
                    },
                }),
        });
    }
    function useCover(imageId: string) {
        const rules = draft.creator_rules;
        // Keep every opening and earned-scene reference attached to its image.
        const remap = (id?: string) =>
            id === imageId ? "cover" : id === "cover" ? imageId : id;
        change({
            sceneImages: images.map((image) => ({
                ...image,
                id: remap(image.id)!,
            })),
            creator_rules: rules && {
                ...rules,
                alternate_openings: rules.alternate_openings?.map(
                    (opening) => ({
                        ...opening,
                        image_id: remap(opening.image_id),
                    }),
                ),
                scenes: rules.scenes?.map((scene) => ({
                    ...scene,
                    image_id: remap(scene.image_id),
                })),
            },
        });
    }

    function removeImage(imageId: string) {
        const rules = draft.creator_rules;
        change({
            sceneImages: images.filter(({ id }) => id !== imageId),
            creator_rules: rules && {
                ...rules,
                alternate_openings: rules.alternate_openings?.map((opening) =>
                    opening.image_id === imageId
                        ? { ...opening, image_id: undefined }
                        : opening,
                ),
                scenes: rules.scenes?.map((scene) =>
                    scene.image_id === imageId
                        ? { ...scene, image_id: undefined }
                        : scene,
                ),
            },
        });
    }

    function goToField(name: string) {
        const target = document.getElementById(section(name));
        if (target instanceof HTMLDetailsElement) {
            target.open = true;
            target.querySelector("summary")?.focus();
        } else {
            target?.focus();
        }
        target?.scrollIntoView({ block: "start" });
    }
    return (
        <>
            <section className="creator-panel creator-fields">
                <h2 id={studioEditHeadingId} ref={headingRef} tabIndex={-1}>
                    Details and rules
                </h2>
                <nav className="creator-field-nav" aria-label="Detail sections">
                    {[
                        ...(draft.kind === "story"
                            ? [
                                  ["cast", "Supporting character"],
                                  ["directory", "Cast directory"],
                              ]
                            : []),
                        ["agendas", "Wants and stakes"],
                        ["openings", "Alternate openings"],
                        ["images", "Images"],
                        ["keywords", "Keyword book"],
                        ["stats", "Stats"],
                        ["scenes", "Stat-gated scenes"],
                        ["endings", "Endings"],
                    ].map(([name, label]) => (
                        <button
                            key={name}
                            type="button"
                            className="creator-button"
                            onClick={() => goToField(name)}
                        >
                            {label}
                        </button>
                    ))}
                </nav>
                <p className="creator-field-help">
                    Leave title details blank to use defaults.
                </p>
                <label>
                    Description
                    <textarea
                        rows={2}
                        value={draft.description}
                        maxLength={240}
                        placeholder={fallback.description}
                        onChange={(event) =>
                            change({ description: event.target.value })
                        }
                    />
                </label>
                <label>
                    Persona
                    <textarea
                        rows={2}
                        value={draft.persona}
                        maxLength={280}
                        placeholder={fallback.persona}
                        onChange={(event) =>
                            change({ persona: event.target.value })
                        }
                    />
                </label>
                {examplesFor("lead", draft.characterName)}
                <ConfidenceField
                    name={draft.characterName}
                    value={draft.confidence}
                    onChange={(confidence) => change({ confidence })}
                />
                <label>
                    Starting place
                    <input
                        value={draft.place}
                        maxLength={48}
                        placeholder={fallback.place}
                        onChange={(event) =>
                            renameStartingPlace(event.target.value)
                        }
                    />
                </label>
                <label>
                    World information
                    <textarea
                        aria-describedby={
                            draft.kind === "story" ? worldHelp : undefined
                        }
                        rows={2}
                        value={draft.world}
                        maxLength={400}
                        placeholder={fallback.world}
                        onChange={(event) =>
                            change({ world: event.target.value })
                        }
                    />
                </label>
                {draft.kind === "story" && (
                    <>
                        {draft.supportingCharacter && (
                            <label>
                                Who knows the world information?
                                <select
                                    value={draft.sharedWorld ? "both" : "lead"}
                                    onChange={(event) =>
                                        change({
                                            sharedWorld:
                                                event.currentTarget.value ===
                                                "both"
                                                    ? true
                                                    : undefined,
                                        })
                                    }
                                >
                                    <option value="lead">
                                        Player and{" "}
                                        {draft.characterName ||
                                            "lead character"}
                                    </option>
                                    <option value="both">
                                        Player and all speaking characters
                                    </option>
                                </select>
                            </label>
                        )}
                        <p id={worldHelp} className="creator-field-help">
                            Each character's persona, wants, and stakes are
                            known initially to that character and the player.
                        </p>
                    </>
                )}
            </section>
            {draft.kind === "story" && (
                <SupportingCharacterFields
                    firstPlace={draft.place.trim() || fallback.place}
                    additionalSpeakers={draft.ensemble?.length ?? 0}
                    examples={examplesFor(
                        "supporting",
                        draft.supportingCharacter?.name ?? "",
                    )}
                    sectionId={section("cast")}
                    value={draft.supportingCharacter}
                    onChange={changeSupportingCharacter}
                    onPickPortrait={onPickSupportingPortrait}
                />
            )}
            {draft.kind === "story" && draft.supportingCharacter && (
                <section className="creator-panel creator-fields">
                    <h2>Additional speakers</h2>
                    {(draft.ensemble ?? []).map((member, i, members) => {
                        const role = castRoles[i + 2];
                        const update = (
                            edits: Partial<CreatorSupportingCharacter>,
                        ) =>
                            change({
                                ensemble: members.map((person, index) =>
                                    index === i
                                        ? { ...person, ...edits }
                                        : person,
                                ),
                            });
                        const rules = draft.creator_rules ?? emptyCreatorRules;
                        const agenda = rules.speaker_agendas?.[role];
                        const changeAgenda = (values: {
                            want?: string;
                            stakes?: string;
                        }) =>
                            change({
                                creator_rules: {
                                    ...rules,
                                    speaker_agendas: {
                                        ...rules.speaker_agendas,
                                        [role]: { ...agenda, ...values },
                                    },
                                },
                            });
                        return (
                            <details key={role}>
                                <summary>
                                    {member.name || "New speaker"}
                                </summary>
                                <label>
                                    Name
                                    <input
                                        value={member.name}
                                        maxLength={40}
                                        onChange={(e) =>
                                            update({ name: e.target.value })
                                        }
                                    />
                                </label>
                                <label>
                                    Persona
                                    <textarea
                                        value={member.persona}
                                        maxLength={280}
                                        onChange={(e) =>
                                            update({ persona: e.target.value })
                                        }
                                    />
                                </label>
                                <CreatorPortraitPicker
                                    portrait={member.portrait}
                                    onPick={(file) =>
                                        onPickEnsemblePortrait(i, file)
                                    }
                                    onChange={(portrait) =>
                                        update({ portrait })
                                    }
                                />
                                <label>
                                    Starting confidence
                                    <textarea
                                        value={member.confidence ?? ""}
                                        maxLength={240}
                                        onChange={(e) =>
                                            update({
                                                confidence: e.target.value,
                                            })
                                        }
                                    />
                                </label>
                                <label>
                                    Starting place
                                    <input
                                        list={section("ensemble-places")}
                                        value={member.place}
                                        maxLength={48}
                                        onChange={(e) =>
                                            update({ place: e.target.value })
                                        }
                                    />
                                </label>
                                {[
                                    fallback.place,
                                    draft.supportingCharacter?.place ?? "",
                                    ...members
                                        .slice(0, i)
                                        .map((person) => person.place),
                                ].some(
                                    (place) =>
                                        place.trim() === member.place.trim(),
                                ) ? (
                                    <p>
                                        The scene uses the opening already
                                        written for {member.place}.
                                    </p>
                                ) : (
                                    <label>
                                        Opening at a new place
                                        <textarea
                                            value={member.opening}
                                            maxLength={400}
                                            onChange={(e) =>
                                                update({
                                                    opening: e.target.value,
                                                })
                                            }
                                        />
                                    </label>
                                )}
                                <label>
                                    What they want
                                    <input
                                        value={agenda?.want ?? ""}
                                        maxLength={160}
                                        onChange={(e) =>
                                            changeAgenda({
                                                want: e.target.value,
                                            })
                                        }
                                    />
                                </label>
                                <label>
                                    What they stand to lose
                                    <input
                                        value={agenda?.stakes ?? ""}
                                        maxLength={160}
                                        onChange={(e) =>
                                            changeAgenda({
                                                stakes: e.target.value,
                                            })
                                        }
                                    />
                                </label>
                                {examplesFor(role, member.name)}
                                {i === members.length - 1 && (
                                    <button
                                        type="button"
                                        onClick={() =>
                                            change({
                                                ensemble: members.slice(0, -1),
                                                creator_rules: {
                                                    ...rules,
                                                    speaker_agendas: {
                                                        ...rules.speaker_agendas,
                                                        [role]: undefined,
                                                    },
                                                },
                                            })
                                        }
                                    >
                                        Remove speaker
                                    </button>
                                )}
                            </details>
                        );
                    })}
                    <datalist id={section("ensemble-places")}>
                        {[
                            ...new Set([
                                fallback.place,
                                draft.supportingCharacter.place,
                                ...(draft.ensemble ?? []).map(
                                    (person) => person.place,
                                ),
                            ]),
                        ]
                            .filter(Boolean)
                            .map((place) => (
                                <option key={place} value={place} />
                            ))}
                    </datalist>
                    {(draft.ensemble?.length ?? 0) < 4 && (
                        <button
                            type="button"
                            onClick={() =>
                                change({
                                    ensemble: [
                                        ...(draft.ensemble ?? []),
                                        {
                                            name: "",
                                            persona: "",
                                            place: fallback.place,
                                            opening: "",
                                        },
                                    ],
                                })
                            }
                        >
                            Add a speaker
                        </button>
                    )}
                </section>
            )}
            {draft.kind === "story" && (
                <section className="creator-panel creator-fields creator-directory">
                    <h2 id={section("directory")} tabIndex={-1}>
                        Cast directory
                    </h2>
                    <small>
                        Introduce the rest of the cast. Players can look up
                        these public profiles during play.
                    </small>
                    {(draft.castDirectory ?? []).map(
                        (member, index, members) => {
                            const update = (fields: Partial<typeof member>) =>
                                change({
                                    castDirectory: members.map((item, i) =>
                                        i === index
                                            ? { ...item, ...fields }
                                            : item,
                                    ),
                                });
                            return (
                                <details key={index}>
                                    <summary>
                                        {member.name || "New cast member"}
                                    </summary>
                                    <label>
                                        Name
                                        <input
                                            maxLength={40}
                                            value={member.name}
                                            onChange={(e) =>
                                                update({ name: e.target.value })
                                            }
                                        />
                                    </label>
                                    <label>
                                        Public description
                                        <textarea
                                            maxLength={160}
                                            value={member.role}
                                            onChange={(e) =>
                                                update({ role: e.target.value })
                                            }
                                        />
                                    </label>
                                    {member.portrait && (
                                        <img
                                            src={member.portrait}
                                            className="creator-scene-image"
                                            alt={member.name}
                                        />
                                    )}
                                    <CreatorPortraitPicker
                                        portrait={member.portrait}
                                        onPick={(file) =>
                                            onPickDirectoryPortrait(index, file)
                                        }
                                        onChange={(portrait) =>
                                            update({ portrait })
                                        }
                                    />
                                    <button
                                        type="button"
                                        className="creator-button"
                                        onClick={() =>
                                            change({
                                                castDirectory: members.filter(
                                                    (_, i) => i !== index,
                                                ),
                                            })
                                        }
                                    >
                                        Remove cast entry
                                    </button>
                                </details>
                            );
                        },
                    )}
                    <button
                        type="button"
                        className="creator-button"
                        disabled={
                            (draft.castDirectory?.length ?? 0) >=
                            maxCastDirectoryEntries
                        }
                        onClick={() =>
                            change({
                                castDirectory: [
                                    ...(draft.castDirectory ?? []),
                                    { name: "", role: "" },
                                ],
                            })
                        }
                    >
                        Add cast entry
                    </button>
                </section>
            )}
            <section
                className="creator-panel creator-fields"
                aria-label="Images"
            >
                <h2 id={section("images")} tabIndex={-1}>
                    Images
                </h2>
                <DraftArtwork
                    draft={draft}
                    change={change}
                    onPickPortrait={onPickPortrait}
                />
                <div className="creator-scene-images">
                    <h3>Scene images</h3>
                    {images.map((image, index) => (
                        <div className="creator-image-editor" key={image.id}>
                            <img
                                className="creator-scene-image"
                                src={image.src}
                                alt=""
                            />
                            <label>
                                {"Image label " + (index + 1)}
                                <input
                                    maxLength={40}
                                    value={image.label}
                                    onChange={(event) =>
                                        change({
                                            sceneImages: images.map((item) =>
                                                item.id === image.id
                                                    ? {
                                                          ...item,
                                                          label: event.target
                                                              .value,
                                                      }
                                                    : item,
                                            ),
                                        })
                                    }
                                />
                            </label>
                            <button
                                type="button"
                                className="creator-button"
                                disabled={image.id === "cover"}
                                onClick={() => useCover(image.id)}
                            >
                                {image.id === "cover"
                                    ? "Title cover"
                                    : "Use as cover"}
                            </button>
                            <button
                                type="button"
                                className="creator-button"
                                aria-label={"Remove scene image " + (index + 1)}
                                onClick={() => removeImage(image.id)}
                            >
                                Remove
                            </button>
                        </div>
                    ))}
                    {images.length >= maxCreatorSceneImages ? (
                        <p className="creator-field-help">
                            All four scene image slots are in use.
                        </p>
                    ) : usesNativePortraitPicker() ? (
                        <button
                            type="button"
                            className="creator-button"
                            onClick={() => onAddSceneImage()}
                        >
                            Add scene image
                        </button>
                    ) : (
                        <label className="creator-image-upload">
                            Add scene image
                            <input
                                type="file"
                                accept=".jpg,.jpeg,.png,.webp,image/jpeg,image/png,image/webp"
                                onChange={(event) => {
                                    const file = event.currentTarget.files?.[0];
                                    event.currentTarget.value = "";
                                    if (file) onAddSceneImage(file);
                                }}
                            />
                        </label>
                    )}
                </div>
            </section>
            <CreatorRulesEditor
                ensembleNames={draft.ensemble?.map((person) => person.name)}
                value={draft.creator_rules}
                statNameError={statNameError}
                sceneImages={images}
                fieldId={section}
                goToImages={() => goToField("images")}
                goToStats={() => goToField("stats")}
                leadName={draft.characterName.trim() || "the lead character"}
                supportingName={
                    draft.kind === "story" && draft.supportingCharacter
                        ? draft.supportingCharacter.name.trim() ||
                          "the supporting character"
                        : undefined
                }
                onChange={(creator_rules) => change({ creator_rules })}
            />
            {draft.kind === "story" && <EndingLinksEditor draft={draft}
                onChange={(endingLinks) => change({ endingLinks })} />}
        </>
    );
}

export function CreatorStudio({
    rehearsalReturn,
    onPlay,
    onRehearse,
    onLibrary,
    onViewTitle,
}: {
    rehearsalReturn?: StudioRehearsalReturn;
    onPlay: TitleAction;
    onRehearse: (
        title: CreatorTitle,
        returnTo: StudioRehearsalReturn,
        openingId?: string,
    ) => void | Promise<void>;
    onLibrary: () => void;
    onViewTitle: TitleAction;
}) {
    const [draft, setDraft] = useState(
        () => currentCreatorDraft() ?? newCreatorDraft(),
    );
    const initialStep = draft.id === rehearsalReturn?.draftId
        ? rehearsalReturn.editStep
        : "opening";
    const [step, setStep] = useState<Step>(initialStep);
    const [editStep, setEditStep] = useState<EditStep>(initialStep);
    const [preview, setPreview] = useState<Preview | null>(null);
    const [published, setPublished] = useState<CreatorTitle | null>(null);
    const [busy, setBusy] = useState(false);
    const [notice, setNotice] = useState("");
    const [error, setError] = useState("");
    const [fieldError, setFieldError] = useState<FieldError | null>(null);
    const openingError = fieldError?.step === "opening" ? fieldError.issue : null;
    const [confirmDiscard, setConfirmDiscard] = useState(false);
    const discardHeadingId = useId();
    const discardTrigger = useRef<HTMLButtonElement>(null);
    const keepDraftButton = useRef<HTMLButtonElement>(null);
    const latestDraft = useRef(draft);
    const form = useRef<HTMLFormElement>(null);
    const stepHeading = useRef<HTMLHeadingElement>(null);
    const focusStep = useRef(false);
    const retryPreviewFocus = useRef<{
        button: HTMLButtonElement;
        draftId: string;
        step: Step;
    } | null>(null);
    const catalog = useSyncExternalStore(creatorLibrary.subscribe, creatorLibrary.get);
    const draftLocked = useSyncExternalStore(creatorLibrary.subscribe, () => creatorDraftLocked(draft.id));
    const pendingPublications = pendingCreatorPublications(catalog);
    const pendingPublication = pendingPublications.some(entry => entry.title.id === draft.id);
    const otherPublications = pendingPublications.filter(entry => entry.title.id !== draft.id);
    const retryCopies = otherPublications.map(entry => entry.title);
    const lockedPendingIds = useSyncExternalStore(creatorLibrary.subscribe, () =>
        pendingCreatorPublications(creatorLibrary.get()).filter(entry => creatorDraftLocked(entry.title.id))
            .map(entry => entry.title.id).join("\n"));

    // A different Studio mount may have been waiting for the earlier publication.
    // Reconcile its editor when the accepted title and draft appear in the catalog.
    useEffect(() => {
        if (busy || draftLocked || published) return;
        const accepted = catalog.titles.find(title => title.id === draft.id && !title.rehearsalFor);
        if (!accepted) return;
        const retained = currentCreatorDraft();
        if (retained && retained.id !== draft.id) {
            latestDraft.current = retained;
            setDraft(retained);
            setPreview(null);
            setStep("opening");
            setEditStep("opening");
            setNotice("The earlier title was published. Your edits remain in a separate draft.");
        } else if (!retained) {
            focusStep.current = true;
            setPublished(accepted);
            setNotice("Published to My Titles.");
        }
    }, [busy, draftLocked, published, catalog, draft.id]);

    useEffect(() => {
        void recoverCreatorTitles().catch(() => {
            if (form.current?.isConnected) setError("The earlier publication could not be checked. Your draft is still available.");
        });
    }, []);

    useEffect(() => {
        if (busy || draftLocked) return;
        const retry = retryPreviewFocus.current;
        retryPreviewFocus.current = null;
        if (step === fieldError?.step) {
            const input = fieldError.step === "opening"
                ? form.current?.elements.namedItem(fieldError.issue.name)
                : document.getElementById(invalidStatNameId);
            if (input instanceof HTMLElement) {
                const disclosure = input.closest("details");
                if (disclosure) disclosure.open = true;
                focusStep.current = false;
                input.focus();
                return;
            }
        }
        if (focusStep.current) {
            focusStep.current = false;
            stepHeading.current?.focus();
            return;
        }
        if (
            retry?.draftId === draft.id &&
            retry.step === step &&
            retry.button.isConnected &&
            !retry.button.matches(":disabled")
        ) {
            const document = retry.button.ownerDocument;
            const active = document.activeElement;
            // Disabling the fieldset during review can send focus to the body.
            // Leave a different focused control alone if the writer moved there.
            if (!active || active === document.body) retry.button.focus();
        }
    }, [step, published, fieldError, busy, draftLocked, draft.id]);

    useEffect(() => {
        if (confirmDiscard) keepDraftButton.current?.focus();
    }, [confirmDiscard]);

    function show(next: Step) {
        if (step !== next) {
            focusStep.current = true;
            setStep(next);
        }
    }

    function change(next: Partial<CreatorDraft>) {
        if (!form.current?.isConnected || creatorDraftLocked(latestDraft.current.id)) return;
        const edited = { ...latestDraft.current, ...next };
        latestDraft.current = edited;
        setDraft(edited);
        setConfirmDiscard(false);
        void saveCreatorDraft(edited).catch((failure) => {
            if (latestDraft.current === edited) setError(authorError(failure));
        });
        setPreview(null);
        setNotice("");
        setError("");
        setFieldError(null);
    }

    async function saveDraft() {
        if (busy || draftLocked) return;
        setBusy(true);
        setNotice("Saving draft.");
        setError("");
        setFieldError(null);
        try {
            await saveCreatorDraft(draft);
            setNotice("Draft saved on this device.");
        } catch (failure) {
            setNotice("");
            setError(authorError(failure));
        } finally {
            setBusy(false);
        }
    }

    async function pickImage(
        kind:
            "portrait" | "supporting" | "scene" | number | { ensemble: number },
        file?: File,
    ) {
        if (busy || draftLocked) return;
        setBusy(true);
        setError("");
        try {
            const maxEdge =
                typeof kind === "number" || typeof kind === "object"
                    ? 128
                    : 600;
            const source = await (file
                ? readCreatorPortrait(file, maxEdge)
                : chooseCreatorPortrait(maxEdge));
            // Image decoding can finish after navigation and a new Studio mount.
            // The abandoned form must not write its stale draft over that edit.
            if (source === undefined || !form.current?.isConnected) return;
            if (typeof kind === "object") {
                const people = latestDraft.current.ensemble ?? [];
                if (people[kind.ensemble])
                    change({
                        ensemble: people.map((person, i) =>
                            i === kind.ensemble
                                ? { ...person, portrait: source }
                                : person,
                        ),
                    });
            } else if (typeof kind === "number") {
                const members = latestDraft.current.castDirectory ?? [];
                if (!members[kind]) return;
                const castDirectory = members.map((member, index) =>
                    index === kind ? { ...member, portrait: source } : member,
                );
                if (
                    castDirectory.reduce(
                        (size, member) => size + (member.portrait?.length ?? 0),
                        0,
                    ) > maxCastDirectoryArt
                )
                    throw Error(
                        "Choose a smaller portrait to fit the cast directory.",
                    );
                change({ castDirectory });
            } else if (kind === "portrait") {
                change({ portrait: source });
            } else if (kind === "supporting") {
                if (draft.supportingCharacter)
                    change({
                        supportingCharacter: {
                            ...draft.supportingCharacter,
                            portrait: source,
                        },
                    });
            } else {
                const images = draft.sceneImages ?? [];
                if (images.length >= maxCreatorSceneImages) return;
                const total = images.reduce(
                    (length, image) => length + image.src.length,
                    source.length,
                );
                if (total > maxCreatorSceneImageCharacters) {
                    throw new Error(
                        "The scene images exceed the combined size limit. Choose a smaller image.",
                    );
                }
                let number = images.length + 1;
                while (
                    images.some(
                        ({ label }) => label === "Scene image " + number,
                    )
                )
                    number++;
                change({
                    sceneImages: [
                        ...images,
                        {
                            id: crypto.randomUUID().replaceAll("-", ""),
                            label: "Scene image " + number,
                            src: source,
                        },
                    ],
                });
            }
        } catch (failure) {
            const message = authorError(failure);
            setError(
                kind === "scene"
                    ? message.replace(/portrait(?: image)?/gi, "scene image")
                    : message,
            );
        } finally {
            setBusy(false);
        }
    }

    async function reviewDraft(event: FormEvent) {
        event.preventDefault();
        if (busy || draftLocked || step === "preview") return;
        setError("");
        setNotice("");
        const missing = requiredOpeningFields.find(({ name }) =>
            (name !== "title" || draft.kind === "story") && !draft[name].trim(),
        );
        const creatorIdError = publicCreatorIdError(draft.publication?.creatorId);
        const issue: OpeningError | undefined = missing
            ? { name: missing.name, message: "Fill in " + missing.label + " to preview the opening." }
            : creatorIdError ? { name: "creatorId", message: creatorIdError } : undefined;
        if (issue) {
            setFieldError({ step: "opening", issue });
            show("opening");
            return;
        }
        setFieldError(null);

        const submitter = (event.nativeEvent as SubmitEvent).submitter;
        const focusedSubmitter =
            submitter instanceof HTMLButtonElement &&
            submitter.ownerDocument.activeElement === submitter
                ? submitter
                : null;
        setBusy(true);
        setNotice("Preparing preview.");
        try {
            const ready = studioPublicationDraft(draft);
            if (ready.publication && ready.publication.edition > maxTitleEdition) {
                setNotice("");
                setError(editionLimitMessage);
                return;
            }
            const checked = normalizedDraft(ready);
            await saveCreatorDraft(draft);
            const review = await previewCreatorDraft(checked);
            setPreview({ draft: checked, review, selectedOpening: "" });
            setEditStep(step);
            setNotice("Preview ready. Review it before publishing.");
            show("preview");
        } catch (failure) {
            setNotice("");
            if (failure instanceof DuplicateStatNameError) {
                setFieldError({ step: "details", issue: failure });
                show("details");
            } else {
                setError(authorError(failure));
                retryPreviewFocus.current = focusedSubmitter
                    ? { button: focusedSubmitter, draftId: draft.id, step }
                    : null;
            }
        } finally {
            setBusy(false);
        }
    }

    async function rehearse() {
        if (!preview || busy || draftLocked) return;
        setBusy(true);
        setError("");
        try {
            const title = await rehearseCreatorDraft(preview.draft, preview.review);
            // A prepared rehearsal belongs to its draft, but only the active
            // Studio view can start playing it automatically.
            if (!form.current?.isConnected) return;
            await onRehearse(
                title,
                { draftId: preview.draft.id, editStep },
                preview.selectedOpening || undefined,
            );
        } catch (cause) {
            setError(authorError(cause));
        } finally {
            setBusy(false);
        }
    }

    async function publish() {
        if (!preview || busy || draftLocked) return;
        setBusy(true);
        setNotice("Publishing to My Titles.");
        setError("");
        try {
            const title = await publishCreatorTitle(
                preview.draft,
                preview.review,
                { source: "studio" },
            );
            if (currentCreatorDraft()) {
                setNotice("The earlier title was published. Your edits remain in a separate draft.");
                return;
            }
            focusStep.current = true;
            setPublished(title);
            setNotice("Published to My Titles.");
        } catch (failure) {
            setNotice("");
            setError(authorError(failure));
            if (
                failure instanceof Error &&
                ["Stale", "NotFound", "EditionChanged"].includes(failure.message)
            ) {
                setPreview(null);
                show(editStep);
            }
        } finally {
            setBusy(false);
        }
    }

    async function retryPublication(id = draft.id) {
        if (busy || draftLocked || creatorDraftLocked(id)) return;
        setBusy(true);
        setError("");
        setNotice("Checking the earlier publication.");
        try {
            await retryPendingCreatorPublication(id);
            setNotice("The earlier title creation was confirmed.");
        } catch (failure) {
            setNotice("");
            setError(authorError(failure));
        } finally {
            setBusy(false);
        }
    }

    const canStartFromExample = draft.kind === "story" && ![draft.title, draft.description,
        draft.characterName, draft.persona, draft.opening, draft.place, draft.world].some(Boolean)
        && !draft.creator_rules && !draft.supportingCharacter && !draft.portrait;

    function startDraft() {
        setConfirmDiscard(false);
        const blank = newCreatorDraft();
        latestDraft.current = blank;
        setDraft(blank);
        setPreview(null);
        focusStep.current = true;
        setPublished(null);
        setStep("opening");
        setNotice("");
        setError("");
        setFieldError(null);
    }

    async function discardDraft() {
        if (busy || draftLocked) return;
        setBusy(true);
        setError("");
        try {
            await discardCreatorDraft(draft);
            startDraft();
            setNotice("Draft discarded.");
        } catch (failure) {
            setError(failure instanceof Error && failure.message === "Conflict"
                ? "The active draft changed. Reopen Studio to review it."
                : "The draft could not be discarded. Try again.");
        } finally {
            setBusy(false);
        }
    }

    function navigate(next: Step) {
        setConfirmDiscard(false);
        setPreview(null);
        setNotice("");
        setError("");
        setFieldError(null);
        show(next);
    }

    const hasAlternateOpenings =
        !!published?.creator_rules?.alternate_openings?.length;
    return (
        <section className="creator-screen" aria-label="Creator Studio">
            <StudioHeader title="Creator Studio">
                <button
                    type="button"
                    className="creator-button"
                    disabled={busy}
                    onClick={onLibrary}
                >
                    My Titles
                </button>
            </StudioHeader>
            {!!otherPublications.length && (
                <section className="creator-panel" aria-label="Unconfirmed title creations">
                    <h2>Unconfirmed title creations</h2>
                    <p>These earlier title creations are still waiting for confirmation. You can keep working on this draft or retry an earlier request.</p>
                    {otherPublications.map(({ title, creationId }) => (
                        <div key={creationId} className="creator-actions">
                            <strong>{titleWithEdition(title)} · Copy {copyReference(title.id, retryCopies)}{title.rehearsalFor && " · Private playtest"}</strong>
                            <button type="button" className="creator-button"
                                aria-label={`${title.rehearsalFor ? "Retry private playtest" : "Retry earlier publication"} · ${titleWithEdition(title)} · Copy ${copyReference(title.id, retryCopies)}`}
                                disabled={busy || draftLocked || lockedPendingIds.split("\n").includes(title.id)}
                                onClick={() => void retryPublication(title.id)}>
                                {title.rehearsalFor ? "Retry private playtest" : "Retry earlier publication"}
                            </button>
                        </div>
                    ))}
                </section>
            )}
            {published ? (
                <div className="creator-published creator-panel">
                    <Portrait
                        source={titleCover(published)}
                        name={published.title}
                        className="creator-avatar creator-frontispiece"
                    />
                    <div>
                        <h2 ref={stepHeading} tabIndex={-1}>
                            {published.title}
                        </h2>
                        <p role="status">{notice}</p>
                    </div>
                    <button
                        type="button"
                        className="creator-primary"
                        onClick={() =>
                            hasAlternateOpenings
                                ? onViewTitle(published)
                                : onPlay(published)
                        }
                    >
                        {hasAlternateOpenings
                            ? "Choose an opening"
                            : published.kind === "story"
                              ? "Play story"
                              : "Start chat"}
                    </button>
                    {!hasAlternateOpenings && (
                        <button
                            type="button"
                            className="creator-button"
                            onClick={() => onViewTitle(published)}
                        >
                            View title
                        </button>
                    )}
                    <button
                        type="button"
                        className="creator-button"
                        onClick={startDraft}
                    >
                        Create another title
                    </button>
                </div>
            ) : (
                <form ref={form} className="creator-form" onSubmit={reviewDraft}>
                    <fieldset disabled={busy || draftLocked} aria-label="Title draft">
                        <div className="creator-feedback">
                            <p className="creator-message" role="status">
                                {draftLocked ? "Checking or publishing this draft. Changes are temporarily unavailable." : notice}
                            </p>
                            {pendingPublication && !draftLocked && (
                                <p className="creator-message" role="status">
                                    The earlier publication is unconfirmed. Retry it before publishing different edits to this draft.
                                </p>
                            )}
                            {openingError && openingError.name !== "creatorId" && (
                                <p id={openingErrorId} className="creator-message creator-error" role="alert">
                                    {openingError.message}
                                </p>
                            )}
                            {error && (
                                <p
                                    className="creator-message creator-error"
                                    role="alert"
                                >
                                    {error}
                                </p>
                            )}
                        </div>
                        <div className="creator-actions">
                            {pendingPublication && !draftLocked && (
                                <button type="button" className="creator-button" onClick={() => void retryPublication()}>
                                    Retry earlier publication
                                </button>
                            )}
                            {error === editionLimitMessage && draft.publication && (
                                <button
                                    type="button"
                                    className="creator-button"
                                    disabled={busy}
                                    onClick={() => change({
                                        publication: {
                                            ...draft.publication,
                                            ...newCreatorDraft().publication!,
                                            creator: undefined,
                                            creatorId: undefined,
                                        },
                                    })}
                                >
                                    Keep edits as a new title
                                </button>
                            )}
                            {step === "preview" ? (
                                <>
                                    <button type="button" className="creator-button" disabled={busy}
                                        onClick={() => void rehearse()}>
                                        Playtest from the opening
                                    </button>
                                    <button
                                        type="button"
                                        className="creator-button"
                                        onClick={() => navigate(editStep)}
                                    >
                                        Edit draft
                                    </button>
                                    <button
                                        type="button"
                                        className="creator-primary"
                                        onClick={() => void publish()}
                                    >
                                        Publish
                                    </button>
                                </>
                            ) : (
                                <>
                                    <button
                                        type="button"
                                        className="creator-button"
                                        onClick={saveDraft}
                                    >
                                        Save draft
                                    </button>
                                    {step === "opening" && (
                                        <button
                                            type="button"
                                            className="creator-button"
                                            onClick={() => navigate("details")}
                                        >
                                            Add details and rules
                                        </button>
                                    )}
                                    <button
                                        type="submit"
                                        className="creator-primary"
                                    >
                                        Preview
                                    </button>
                                </>
                            )}
                            {currentCreatorDraft()?.id === draft.id && (
                                <button
                                    ref={discardTrigger}
                                    type="button"
                                    className="creator-button"
                                    aria-expanded={confirmDiscard}
                                    onClick={() => setConfirmDiscard(true)}
                                >
                                    Discard draft
                                </button>
                            )}
                        </div>
                        {confirmDiscard && (
                            <section className="creator-panel" aria-labelledby={discardHeadingId}>
                                <h3 id={discardHeadingId}>Discard this draft?</h3>
                                <p>Your draft edits will be lost. Published titles and played stories will stay in Library.</p>
                                <div className="creator-actions">
                                    <button
                                        ref={keepDraftButton}
                                        type="button"
                                        className="creator-button"
                                        onClick={() => {
                                            setConfirmDiscard(false);
                                            discardTrigger.current?.focus();
                                        }}
                                    >
                                        Keep draft
                                    </button>
                                    <button type="button" className="creator-button" onClick={() => void discardDraft()}>
                                        Discard this draft
                                    </button>
                                </div>
                            </section>
                        )}
                        {step === "opening" && canStartFromExample && (
                            <details>
                                <summary>Start with an example</summary>
                                <p>Choose an editable situation. The cast and rules are authored here. The local model voices the people you meet.</p>
                                {(Object.keys(creatorStarters) as (keyof typeof creatorStarters)[]).map((kind) =>
                                    <button key={kind} type="button" className="creator-button"
                                        onClick={() => change({ ...creatorStarters[kind], sharedWorld: true })}>{kind} example</button>)}
                            </details>
                        )}
                        {step === "details" && (
                            <button
                                type="button"
                                className="creator-button creator-back"
                                onClick={() => navigate("opening")}
                            >
                                Back to opening
                            </button>
                        )}
                        {step === "opening" && (
                            <OpeningFields
                                draft={draft}
                                openingError={openingError}
                                change={change}
                                onCreatorId={(creatorId) => {
                                    // A queued preference save can finish after other listing edits.
                                    const latest = latestDraft.current;
                                    if (latest.id !== draft.id || !latest.publication) return;
                                    change({ publication: { ...latest.publication, creatorId } });
                                }}
                                headingRef={stepHeading}
                                onPickPortrait={(file) =>
                                    void pickImage("portrait", file)
                                }
                            />
                        )}
                        {step === "details" && (
                            <DetailFields
                                draft={draft}
                                statNameError={fieldError?.step === "details" ? fieldError.issue : undefined}
                                change={change}
                                headingRef={stepHeading}
                                onPickPortrait={(file) =>
                                    void pickImage("portrait", file)
                                }
                                onPickSupportingPortrait={(file) =>
                                    void pickImage("supporting", file)
                                }
                                onPickEnsemblePortrait={(ensemble, file) =>
                                    void pickImage({ ensemble }, file)
                                }
                                onPickDirectoryPortrait={(index, file) =>
                                    void pickImage(index, file)
                                }
                                onAddSceneImage={(file) =>
                                    void pickImage("scene", file)
                                }
                            />
                        )}
                        {step === "preview" && preview && (
                            <PreviewCard
                                draft={preview.draft}
                                headingRef={stepHeading}
                                selectedOpening={preview.selectedOpening}
                                onSelectOpening={(selectedOpening) => setPreview({ ...preview, selectedOpening })}
                            />
                        )}
                    </fieldset>
                </form>
            )}
        </section>
    );
}

export function CreatorTitles({
    onPlay,
    onCreate,
}: {
    onPlay: TitleAction;
    onCreate: () => void;
}) {
    const { titles, draft } = useSyncExternalStore(
        creatorLibrary.subscribe,
        creatorLibrary.get,
    );
    const ownTitles = titles.filter((title) => !title.id.startsWith("cast-"));
    useEffect(() => {
        void recoverCreatorTitles().catch(() => {});
    }, []);
    return (
        <section className="creator-screen" aria-label="My Titles">
            <StudioHeader title="My Titles">
                <button
                    type="button"
                    className="creator-primary"
                    onClick={onCreate}
                >
                    {draft ? "Edit saved draft" : "Create a title"}
                </button>
            </StudioHeader>
            {ownTitles.length === 0 ? (
                <div className="creator-panel creator-empty">
                    <p>Published stories and characters appear here.</p>
                </div>
            ) : (
                <div className="creator-title-grid">
                    {ownTitles.map((title) => (
                        <article
                            key={title.id}
                            className="creator-title creator-panel"
                        >
                            <Portrait
                                name={title.title}
                                source={title.portrait}
                                className="creator-card-cover"
                            />
                            <div>
                                <small>
                                    {title.kind === "story"
                                        ? "Story"
                                        : title.kind === "character"
                                          ? "Character"
                                          : "Published title"}
                                </small>
                                <h2>{title.title}</h2>
                                <p>{title.description}</p>
                            </div>
                            <button
                                className="creator-primary"
                                type="button"
                                onClick={() => onPlay(title)}
                            >
                                {title.revision
                                    ? "Continue"
                                    : title.kind === "story"
                                      ? "Play story"
                                      : title.kind === "character"
                                        ? "Start chat"
                                        : "Play title"}
                            </button>
                        </article>
                    ))}
                </div>
            )}
        </section>
    );
}

export { CreatorPlay, CreatorSessionList } from "./CreatorPlay";
