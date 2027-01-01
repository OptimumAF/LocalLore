import { useEffect, useId, useRef, useState, type ReactNode, type RefObject } from "react";
import { TitleReport } from "./TitleReport";
import { editionLabel, ListingMetadata, sharesListingName, storyFocus, titleCopyLabel, titleWithCopy } from "./ListingMetadata";
import { creatorCast } from "./creator-play";
import { creatorOpenings, creatorSessionOpening } from "./authored-sessions";
import { workshopItemsFor, type CreatorDraft, type CreatorTitle } from "./creator-library";
import { isAdventureStory } from "./model";
import { CastDirectory, sceneCast } from "./CastDirectory";
import { titleCover } from "./title-art";
import { featuredStory, includedTitle, officialListing, shelfTitles } from "./featured-story";
import { EpisodePersonaPicker, type Persona } from "./AuthoredPersona";
import { OpeningPreview } from "./OpeningPreview";
import { EarlierCampaignOpening } from "./EndingLinks";
import {
    authoredSessionLabel,
    cast,
    castConversation,
    lantern,
    lanternPlaces,
    nativeSessionIdentity,
    sessionIdentity,
    type CastMember,
    type LibraryItem,
} from "./shell-catalog";

export type CatalogFilter = "all" | "stories" | "characters";
type CatalogSource = "all" | "included" | "local";
type LibraryFilter = "all" | "stories" | "conversations";

export type DiscoverOptions = {
    playStyle: string;
    genre: string;
    language: string;
    source: CatalogSource;
    alphabetical: boolean;
};

export type LibraryOptions = {
    genre: string;
    language: string;
    titleOrder: "library" | "alphabetical";
};

function FilterTabs<T extends string>({
    name,
    choices,
    current,
    onChange,
}: {
    name: string;
    choices: readonly (readonly [T, string])[];
    current: T;
    onChange: (value: T) => void;
}) {
    return (
        <div className="shell-filters" aria-label={name} role="group">
            {choices.map(([value, label]) => (
                <button
                    key={value}
                    type="button"
                    aria-pressed={current === value}
                    onClick={() => onChange(value)}
                >
                    {label}
                </button>
            ))}
        </div>
    );
}

function CatalogSearch({
    label,
    query,
    onSearch,
    inputRef,
}: {
    label: string;
    query: string;
    onSearch: (value: string) => void;
    inputRef?: RefObject<HTMLInputElement | null>;
}) {
    const ownInput = useRef<HTMLInputElement>(null);
    const input = inputRef ?? ownInput;
    const clear = () => {
        onSearch("");
        input.current?.focus();
    };
    return (
        <div className="shell-search">
            <span className="shell-search-mark" aria-hidden="true" />
            <input
                ref={input}
                type="search"
                aria-label={label}
                placeholder={label}
                value={query}
                onChange={(event) => onSearch(event.target.value)}
                onKeyDown={(event) => {
                    if (
                        event.key === "Escape" &&
                        !event.nativeEvent.isComposing &&
                        query
                    ) {
                        event.preventDefault();
                        clear();
                    }
                }}
            />
            {query && (
                <button
                    type="button"
                    className="shell-search-clear"
                    aria-label="Clear search"
                    onClick={clear}
                >
                    <span aria-hidden="true">×</span>
                </button>
            )}
        </div>
    );
}

function CatalogEmptyResults({
    section,
    message,
    onClearSearch,
    onClearFilters,
}: {
    section: "Discover" | "library";
    message: string;
    onClearSearch?: () => void;
    onClearFilters?: () => void;
}) {
    return (
        <div className="shell-empty">
            <p role="status">{message}</p>
            <div className="shell-actions">
                {onClearSearch && (
                    <button type="button" className="shell-secondary" onClick={onClearSearch}>
                        Clear {section} search
                    </button>
                )}
                {onClearFilters && (
                    <button type="button" className="shell-secondary" onClick={onClearFilters}>
                        Clear {section} filters
                    </button>
                )}
            </div>
        </div>
    );
}

function catalogSearchText(value: string) {
    // Fold Latin accents for search. Marks in other scripts can be letters or vowels.
    return value.normalize("NFD")
        .replace(/(\p{Script=Latin})\p{M}+/gu, "$1")
        .normalize("NFC").toLowerCase()
        .replace(/[\p{P}\p{Z}\s]+/gu, " ").trim();
}

function searchWords(query: string) {
    // A pasted TitleReport field is an exact lookup. Preserve punctuation
    // in local keys and keep the label separate from searchable prose.
    const field = /^(package title id|public edition|local title reference):\s*(\S+)$/i.exec(query.trim());
    if (field) return [field[1].toLowerCase() + ":", field[2]];
    const text = catalogSearchText(query);
    // Keep displayed edition and copy labels together so they match identity.
    return text.match(/(?<!\S)(?:edition [0-9]+|copy [0-9a-f]{8,32})(?!\S)|\S+/g) ?? [];
}

function matchesSearch(
    words: string[],
    { edition, copy, title, source }: {
        edition?: number;
        copy?: string;
        title?: string;
        source?: PublishedTitle | "lantern";
    },
    ...parts: (string | undefined)[]
) {
    if (!words.length) return true;
    if (words[0].endsWith(":")) {
        if (!source || source === "lantern") return false;
        switch (words[0]) {
            case "package title id:":
                return source.publication?.titleId === words[1].toLowerCase();
            case "local title reference:":
                return source.id === words[1];
            case "public edition:":
                return edition !== undefined && String(edition) === words[1];
        }
        return false;
    }
    // Match the badge itself against catalog identity. Longer queries can
    // still find "official" in an ordinary title, credit or saved exchange.
    if (words[0] === "official" &&
        (words.length === 1 || (words.length === 2 && words[1] === "free"))) {
        return source === "lantern" || Boolean(source && officialListing(source));
    }
    // An explicit item lookup must come from the installed source.
    // A different author's prose can mention the very same number.
    if (/^(?:workshop )?item [0-9]+$/.test(words.join(" "))) return false;
    const text = catalogSearchText(parts.join(" "));
    // An authored title can itself contain label-shaped words (e.g. "Edition 2").
    // When the complete title starts the query, treat those words as literal.
    // An identity-only name needs a following edition label to disambiguate it.
    // Any appended edition or copy label still selects its exact identity.
    const titleWords = title ? searchWords(title) : [];
    const identityWord = (word: string) => word.startsWith("edition ") || word.startsWith("copy ");
    const terms = titleWords.some(identityWord)
        && (titleWords.some(word => !identityWord(word))
            || words.slice(titleWords.length).some(word => word.startsWith("edition ")))
        && titleWords.every((word, index) => words[index] === word)
        ? words.slice(titleWords.length)
        : words;
    return terms.every((word) => {
        if (word.startsWith("edition "))
            return edition !== undefined && word === catalogSearchText(editionLabel(edition));
        if (word.startsWith("copy "))
            return copy !== undefined && word === catalogSearchText(copy);
        return text.includes(word);
    });
}

function titleMetadataSearch(title: CreatorTitle | CreatorDraft) {
    const publication = title.publication;
    const listing = officialListing(title) ?? publication;
    return [
        publication && editionLabel(publication.edition),
        listing?.genre, listing?.creator, publication?.creatorId,
        listing?.language, listing?.advisories, publication?.credits,
        ...storyFocus(title),
    ];
}

// Item numbers belong to installed copies. Keep them out of the substring
// index so neighboring IDs do not match and numeric titles still work.
function matchesWorkshopItem(words: string[], title?: CreatorTitle | CreatorDraft) {
    if (!title || !("scope" in title) || title.rehearsalFor) return false;
    const item = /^(?:workshop item |item )?([1-9][0-9]{0,19})$/.exec(words.join(" "))?.[1];
    return item !== undefined && workshopItemsFor(title.id).includes(item);
}

function matchesTitle(words: string[], title: CreatorTitle | CreatorDraft, copyLabel?: string) {
    if (matchesWorkshopItem(words, title)) return true;
    return matchesSearch(
        words, { edition: title.publication?.edition, copy: copyLabel, title: title.title, source: title },
        title.title, title.description, title.opening, title.id, title.kind,
        title.kind === "character" ? "Character chat" : "Interactive story",
        ...titleMetadataSearch(title),
        copyLabel,
        ...sceneCast(title).map((person) => person.name + " " + person.place),
        ...(title.castDirectory ?? []).map((person) => person.name + " " + person.role),
        ...(title.creator_rules?.alternate_openings ?? []).map((opening) => opening.title),
    );
}

type PublishedTitle = CreatorDraft | CreatorTitle;
type PublicationFilters = Pick<DiscoverOptions, "genre" | "language">;

// Filters group spelling variants without changing the creator's label.
// Unlike free text search, punctuation and accents still distinguish labels.
function publicationKey(value: string) {
    return value.trim().replace(/\s+/g, " ").normalize("NFC").toLowerCase();
}

function matchesPublication(title: PublishedTitle | undefined, { genre, language }: PublicationFilters) {
    if (!genre && !language) return true;
    const listing = title && (officialListing(title) ?? title.publication);
    return (!genre || publicationKey(listing?.genre ?? "") === publicationKey(genre)) &&
        (!language || publicationKey(listing?.language ?? "") === publicationKey(language));
}

function PublicationPickers({ titles, options, onChange }: {
    titles: readonly PublishedTitle[];
    options: PublicationFilters;
    onChange: (change: Partial<PublicationFilters>) => void;
}) {
    return <>
        {(["genre", "language"] as const).map((field) => {
            const choices = new Map<string, string>();
            for (const title of titles) {
                const value = (officialListing(title) ?? title.publication)?.[field];
                if (!value) continue;
                const key = publicationKey(value);
                if (key && !choices.has(key)) choices.set(key, value);
            }
            const selected = options[field];
            if (!selected && !choices.size) return null;
            const current = choices.get(publicationKey(selected));
            const label = field === "genre" ? "Genre" : "Language";
            return (
                <label key={field} className="shell-genre-picker">
                    {label}{" "}
                    <select value={current ?? selected} onChange={(event) => onChange({ [field]: event.target.value })}>
                        <option value="">{field === "genre" ? "All genres" : "All languages"}</option>
                        {selected && !current && (
                            <option value={selected}>{selected} (unavailable)</option>
                        )}
                        {[...choices.values()].sort().map((value) => <option key={value} value={value}>{value}</option>)}
                    </select>
                </label>
            );
        })}
    </>;
}

function Gallery({
    heading,
    children,
    covers = false,
}: {
    heading: string;
    children: ReactNode;
    covers?: boolean;
}) {
    return (
        <section
            className={
                covers ? "shell-gallery shell-cover-shelf" : "shell-gallery"
            }
        >
            <h2>{heading}</h2>
            <div className="shell-card-grid">{children}</div>
        </section>
    );
}

function Cover({ image, title }: { image?: string; title: string }) {
    if (image)
        return (
            <img
                src={image}
                alt=""
                onLoad={({ currentTarget: cover }) => {
                    cover.classList.toggle(
                        "portrait-cover",
                        cover.naturalHeight > cover.naturalWidth,
                    );
                }}
            />
        );
    let tone = 0;
    for (const character of title)
        tone = (tone * 31 + character.codePointAt(0)!) % 4;
    return (
        <span
            className={`shell-card-art shell-cover-tone-${tone}`}
            aria-hidden="true"
        >
            <span className="shell-cover-title">{title}</span>
            <span className="shell-cover-initial">
                {Array.from(title.trim())[0]}
            </span>
        </span>
    );
}

function CatalogCard({
    id,
    title,
    category,
    status,
    description,
    image,
    onClick,
}: {
    id?: string;
    title: string;
    category: string;
    status?: string;
    description?: string;
    image?: string;
    onClick: () => void;
}) {
    const statusId = useId();
    return (
        <button
            id={id}
            className="shell-card"
            type="button"
            onClick={onClick}
            aria-describedby={status ? statusId : undefined}
        >
            <Cover image={image} title={title} />
            <span className="shell-card-copy">
                <strong>{title}</strong>
                <small>
                    {category}
                    {status && <span aria-hidden="true"> · <span id={statusId}>{status}</span></span>}
                </small>
                {description && (
                    <span className="shell-card-description">
                        {description}
                    </span>
                )}
            </span>
        </button>
    );
}

type CatalogName = Pick<CreatorDraft, "title" | "publication">;

// An update can arrive before or after an older copy. Both catalogs should
// show the newest edition first, keeping equal editions in their original order.
function compareCatalogTitles(left: CatalogName, right: CatalogName) {
    return left.title.localeCompare(right.title) ||
        (right.publication?.edition ?? 0) - (left.publication?.edition ?? 0);
}

function titleCategory(title: CreatorTitle) {
    if (title.kind === "story") return "Interactive story";
    if (title.kind === "character") return "Character conversation";
    return "Published title";
}

function bundledStatus(title: PublishedTitle, added: boolean) {
    const source = officialListing(title) ? "Official · Free" : "Included";
    return source + (added ? " · Added to My Titles" : " · Ready to open");
}

function installedTitleStatus(title: CreatorTitle) {
    const bundled = includedTitle(title);
    return bundled ? bundledStatus(bundled, true) : "Added locally · Store status unknown";
}

function titleSource(title: CreatorTitle) {
    const bundled = includedTitle(title);
    if (bundled === featuredStory) return "Featured in this edition";
    if (bundled) return "Included in this edition";
    return "Local creator title";
}

function TitleCard({
    title,
    savedEdition = false,
    catalog,
    onClick,
}: {
    savedEdition?: boolean;
    catalog: readonly CreatorTitle[];
    title: CreatorTitle;
    onClick: (returnFocusId: string) => void;
}) {
    const returnFocusId = `catalog-title-${title.id}`;
    const category = savedEdition
        ? "Your edition · " + titleCategory(title)
        : titleCategory(title);
    const distinguishEdition = catalog.some((other) => sharesListingName(title, other));
    const copyLabel = titleCopyLabel(title, catalog);
    const openingCount = creatorOpenings(title).length + 1;
    const metadata = [category, titleSource(title)];
    if (openingCount > 1) metadata.push(`${openingCount} openings`);
    if (title.publication) {
        metadata.push(editionLabel(title.publication.edition));
        if (title.publication.creator) metadata.push(title.publication.creator);
        if (distinguishEdition && !copyLabel) metadata.push(title.id.slice(-8));
    }
    if (copyLabel) metadata.push(copyLabel);
    return (
        <CatalogCard
            id={returnFocusId}
            title={title.title}
            category={metadata.join(" · ")}
            status={installedTitleStatus(title)}
            image={titleCover(title)}
            description={
                distinguishEdition && title.opening ? title.opening : title.description
            }
            onClick={() => onClick(returnFocusId)}
        />
    );
}

type Resume = (item: LibraryItem) => void;

function sessionDetails(item: LibraryItem, catalog: readonly CreatorTitle[] = []) {
    if (item.save) {
        const save = item.save;
        return {
            title: save.title,
            displayTitle: save.title,
            image: isAdventureStory(save.scope) ? lantern.image : undefined,
            ...nativeSessionIdentity(save),
        };
    }
    const opening = creatorSessionOpening(item.title, item.branch);
    const preview = item.preview;
    // Keep any added conditions or context, even if the goal is a
    // substring. Invitations can differ only by their final punctuation.
    const subject = (text?: string | null) =>
        text?.trim().replace(/[.?!]+$/u, "").toLocaleLowerCase();
    const repeatsGoal = !!item.recap?.goal &&
        subject(preview?.exchange) === subject(item.recap.goal);
    const atPlace =
        item.recap &&
        creatorCast(item.title).find(
            (person) => person.placeId === item.recap?.location,
        )?.place;
    return {
        title: item.title.title,
        displayTitle: titleWithCopy(item.title, catalog),
        image: titleCover(item.title),
        ...sessionIdentity({
            ...item,
            place: atPlace ?? item.title.place,
            preview: atPlace
                ? {
                      ...preview,
                      revision: item.revision,
                      place: atPlace,
                      exchange: repeatsGoal ? undefined : preview?.exchange,
                  }
                : preview,
            fallback: opening
                ? `${authoredSessionLabel(item.title, item.branch)} · ${opening.title}`
                : authoredSessionLabel(item.title, item.branch),
        }),
    };
}

function resumeLabel({
    displayTitle,
    heading,
    context,
    fallback,
}: ReturnType<typeof sessionDetails>) {
    return `Resume ${[displayTitle, heading, context || (fallback !== heading && fallback)].filter(Boolean).join(", ")}`;
}

function EpisodeReturn({
    item,
    compact = false,
}: {
    item: LibraryItem;
    compact?: boolean;
}) {
    const recap = item.title && item.recap;
    if (!recap) return null;
    const business = recap.other_business ?? [];
    // Collapse only a verbatim repeat attributed to the same person.
    // A different speaker or an additional effect needs its own row.
    const repeatedLine = recap.lead_speaker && recap.lead &&
        recap.last_change === `${recap.lead_speaker} said “${recap.lead}”`;
    return (
        <div
            className={
                compact
                    ? "episode-return-container compact"
                    : "episode-return-container"
            }
        >
            <dl className="episode-return">
                {recap.goal && (
                    <div>
                        <dt>
                            {recap.completed ? "Goal completed" : "Your goal"}
                        </dt>
                        <dd>{recap.goal}</dd>
                    </div>
                )}
                {recap.last_change && !repeatedLine && (
                    <div>
                        <dt>Last change</dt>
                        <dd>{recap.last_change}</dd>
                    </div>
                )}
                {recap.waiting && (
                    <div>
                        <dt>Unfinished business</dt>
                        <dd>{recap.waiting}</dd>
                    </div>
                )}
                {recap.lead && (
                    <div className="episode-next">
                        <dt>
                            {repeatedLine && "Last change · "}
                            {recap.lead_speaker ?? "From this episode"}
                        </dt>
                        <dd>
                            {recap.lead_speaker
                                ? `“${recap.lead}”`
                                : recap.lead}
                        </dd>
                    </div>
                )}
            </dl>
            {business.length > 0 && (
                <details className="episode-obligations">
                    <summary>
                        {business.length} other{" "}
                        {business.length === 1 ? "open thread" : "open threads"}
                    </summary>
                    <ul>
                        {business.map((text, index) => (
                            <li key={index}>{text}</li>
                        ))}
                    </ul>
                </details>
            )}
            {recap.speaker && recap.speaker !== recap.lead_speaker && (
                <p className="episode-contact">
                    Last spoke with {recap.speaker}
                </p>
            )}
        </div>
    );
}

function SaveList({
    items,
    catalog,
    onResume,
    onDetails,
    showTitle = true,
    opening,
}: {
    items: readonly LibraryItem[];
    catalog?: readonly CreatorTitle[];
    onResume: Resume;
    onDetails?: (item: LibraryItem, returnFocusId: string) => void;
    showTitle?: boolean;
    opening?: boolean;
}) {
    return (
        <ul className="shell-saves">
            {items.map((item) => {
                const details = sessionDetails(item, catalog);
                const { title, displayTitle, image, heading, context, fallback } = details;
                return (
                    <li key={item.recentKey}>
                        <Cover image={image} title={title} />
                        <div className="shell-session-copy">
                            {showTitle &&
                                (onDetails &&
                                (item.title ||
                                    isAdventureStory(item.save.scope)) ? (
                                    <button
                                        type="button"
                                        className="shell-session-title"
                                        id={`catalog-save-${item.recentKey}`}
                                        onClick={(event) => onDetails(item, event.currentTarget.id)}
                                        aria-label={`View details for ${displayTitle}`}
                                    >
                                        {displayTitle}
                                    </button>
                                ) : (
                                    <small>{displayTitle}</small>
                                ))}
                            <strong>{heading}</strong>
                            {context && <p>{context}</p>}
                            <EpisodeReturn item={item} compact />
                            {fallback !== heading && <small>{fallback}</small>}
                        </div>
                        <button
                            className="shell-secondary shell-session-resume"
                            type="button"
                            disabled={opening}
                            onClick={() => onResume(item)}
                            aria-label={resumeLabel(details)}
                        >
                            Resume
                        </button>
                    </li>
                );
            })}
        </ul>
    );
}

function ResumeCard({
    item,
    catalog,
    onResume,
    onDetails,
    onNew,
    opening,
}: {
    item: LibraryItem;
    catalog?: readonly CreatorTitle[];
    onResume: Resume;
    onDetails?: (item: LibraryItem, returnFocusId: string) => void;
    onNew?: (returnFocusId: string) => void;
    opening?: boolean;
}) {
    const details = sessionDetails(item, catalog);
    const { title, displayTitle, image, heading, context } = details;
    return (
        <section
            className="shell-resume"
            aria-labelledby="shell-resume-heading"
        >
            <Cover image={image} title={title} />
            <div className="episode-intro">
                <h2 id="shell-resume-heading">
                    {item.title?.kind === "character"
                        ? "Continue your conversation"
                        : "Continue your story"}
                </h2>
                {onDetails &&
                (item.title || isAdventureStory(item.save.scope)) ? (
                    <button
                        type="button"
                        className="shell-session-title"
                        id={`catalog-save-${item.recentKey}`}
                        onClick={(event) => onDetails(item, event.currentTarget.id)}
                        aria-label={`View details for ${displayTitle}`}
                    >
                        {displayTitle}
                    </button>
                ) : (
                    <strong>{displayTitle}</strong>
                )}
                <p>{heading}</p>
                {context && <p>{context}</p>}
            </div>
            <EpisodeReturn item={item} />
            <div className="episode-resume-actions">
                <button
                    className="shell-primary"
                    type="button"
                    disabled={opening}
                    onClick={() => onResume(item)}
                    aria-label={`Continue ${displayTitle} from ${heading}`}
                >
                    Continue
                </button>
                {onNew && (
                    <button
                        type="button"
                        className="shell-secondary"
                        disabled={opening}
                        id={`catalog-new-${item.recentKey}`}
                        onClick={(event) => onNew(event.currentTarget.id)}
                    >
                        New episode
                    </button>
                )}
            </div>
        </section>
    );
}

export function Discover({
    options,
    onOptionsChange,
    filter,
    onFilter,
    query,
    onSearch,
    titles,
    latest,
    onLantern,
    onFeaturedStory,
    modelSetup,
    onModelSettings,
    onResume,
    onCast,
    onTitle,
    opening,
}: {
    options: DiscoverOptions;
    onOptionsChange: (change: Partial<DiscoverOptions>) => void;
    filter: CatalogFilter;
    onFilter: (value: CatalogFilter) => void;
    query: string;
    onSearch: (value: string) => void;
    titles: readonly CreatorTitle[];
    latest?: LibraryItem;
    onLantern: () => void;
    onFeaturedStory: (draft: CreatorDraft | undefined, returnFocusId: string) => void;
    modelSetup?: string;
    onModelSettings: () => void;
    onResume: Resume;
    onCast: (member: CastMember) => void;
    onTitle: (title: CreatorTitle, returnFocusId: string) => void;
    opening: boolean;
}) {
    const { playStyle, genre, language, source, alphabetical } = options;
    const [expanded, setExpanded] = useState(false);
    const searchInput = useRef<HTMLInputElement>(null);
    const filterTitles = [
        ...[featuredStory, ...shelfTitles].filter(entry => !titles.some(title => title.id === entry.id)),
        ...titles.filter((title) => !title.id.startsWith("cast-")),
    ];
    const includeBundled = source !== "local";
    const includeLocal = source !== "included";
    const activeStyle = filter === "characters" ? "" : playStyle;
    const filtering = filter !== "all" || Boolean(activeStyle || genre || language) || source !== "all";
    const words = searchWords(query);
    const searching = words.length > 0;
    const browsingResults =
        searching || !!activeStyle || !!genre || !!language || source !== "all" || alphabetical;
    const optionCount = [activeStyle, genre, language, source !== "all", alphabetical]
        .filter(Boolean).length;
    const clearedFilters = {
        genre: "", language: "", playStyle: "", source: "all",
    } as const;
    const sourceLabel =
        source === "included"
            ? "Included with LocalLore"
            : source === "local"
              ? "Added to My Titles"
              : "Titles A–Z";
    const matches = (...parts: string[]) => matchesSearch(words, {}, ...parts);
    const matchesStyle = (title: CreatorTitle | CreatorDraft) =>
        !activeStyle || storyFocus(title).includes(activeStyle);
    const showFeatured =
        includeBundled &&
        !genre && !language &&
        filter !== "characters" &&
        (!activeStyle || activeStyle === "Narrative") &&
        matchesSearch(
            words, { source: "lantern" },
            lantern.title,
            lantern.description,
            "interactive story fantasy harbor",
        );
    const members =
        includeBundled && filter !== "stories" && !activeStyle && !genre && !language
            ? cast.filter(({ name, role, description }) =>
                  matches(name, role, description, "Lantern Quay cast"),
              )
            : [];
    const authored = titles.filter((entry) =>
        includeLocal &&
        entry.id !== featuredStory.id &&
        !entry.id.startsWith("cast-") &&
        !shelfTitles.some((bundled) => bundled.id === entry.id) &&
        (filter === "all" ||
            (filter === "stories" && entry.kind !== "character") ||
            (filter === "characters" && entry.kind === "character")) &&
        matchesStyle(entry) &&
        matchesPublication(entry, options) &&
        matchesTitle(words, entry, titleCopyLabel(entry, titles))
    );
    const installedFeature = titles.find(({ id }) => id === featuredStory.id);
    const feature = installedFeature ?? featuredStory;
    const featureStatus = installedFeature
        ? installedTitleStatus(installedFeature) : bundledStatus(featuredStory, false);
    // Match Library's identity even when one of two same-name editions
    // is represented by a bundled card rather than a local TitleCard.
    const bundledCategory = (category: string, entry: CreatorDraft | CreatorTitle) =>
        [category, entry.publication && editionLabel(entry.publication.edition),
            titleCopyLabel(entry, titles)].filter(Boolean).join(" · ");
    const featuredFocusId = "catalog-featured-title";
    const openFeature = () =>
        installedFeature
            ? onTitle(installedFeature, featuredFocusId)
            : onFeaturedStory(undefined, featuredFocusId);
    // An included story also belongs to My Titles after it has been added.
    // Keep a single official card and open its matching local campaign.
    const showStory =
        (includeBundled || Boolean(installedFeature)) &&
        (includeLocal || !!includedTitle(feature)) &&
        filter !== "characters" &&
        !shelfTitles.some(({ id }) => id === feature.id) &&
        matchesStyle(feature) &&
        matchesPublication(feature, options) &&
        matchesTitle(words, feature, titleCopyLabel(feature, titles));
    const lanternCard = (
        <CatalogCard
            key="lantern-quay"
            title={lantern.title}
            category="Interactive story"
            status="Official · Free"
            description={lantern.description}
            image={lantern.image}
            onClick={onLantern}
        />
    );
    const sampleCard = (
        <CatalogCard
            key={feature.id}
            id={featuredFocusId}
            title={feature.title}
            category={bundledCategory(installedFeature ? titleSource(installedFeature) : "Featured in this edition", feature)}
            status={featureStatus}
            description={feature.description}
            image={titleCover(feature)}
            onClick={openFeature}
        />
    );
    const shelfCards = shelfTitles
        .map((bundled) => {
            const installed = titles.find(title => title.id === bundled.id);
            return { bundled, installed, entry: installed ?? bundled };
        })
        .filter(
            ({ entry, installed }) =>
                (includeBundled || !!installed) &&
                (includeLocal || !!includedTitle(entry)) &&
                (filter === "all" ||
                    (filter === "characters") === (entry.kind === "character")) &&
                matchesStyle(entry) &&
                matchesPublication(entry, options) &&
                matchesTitle(words, entry, titleCopyLabel(entry, titles)),
        )
        .map(({ entry, installed, bundled }) => {
            const returnFocusId = `catalog-title-${entry.id}`;
            return {
                entry,
                card: (
                    <CatalogCard
                        key={entry.id}
                        id={returnFocusId}
                        title={entry.title}
                        description={entry.description}
                        image={titleCover(entry)}
                        status={installed ? installedTitleStatus(installed) : bundledStatus(entry, false)}
                        category={bundledCategory(
                            !includedTitle(entry) ? "Local creator title" :
                                entry.kind === "character" ? "Included character chat" : "Included story",
                            entry,
                        )}
                        onClick={() =>
                            installed
                                ? onTitle(installed, returnFocusId)
                                : onFeaturedStory(bundled, returnFocusId)
                        }
                    />
                ),
            };
        });
    const titleCards = authored.map((title) => ({
        entry: title,
        card: (
            <TitleCard
                key={title.id}
                title={title}
                catalog={titles}
                savedEdition={[featuredStory, ...shelfTitles].some(
                    (bundled) =>
                        bundled.id !== title.id &&
                        bundled.title === title.title,
                )}
                onClick={(returnFocusId) => onTitle(title, returnFocusId)}
            />
        ),
    }));
    const castCards = members.map((member) => ({
        entry: { title: member.name },
        card: (
            <CatalogCard
                key={member.id}
                title={member.name}
                category={
                    castConversation(member, titles)
                        ? `${member.role} · Conversation saved`
                        : member.role
                }
                image={member.portrait}
                description={member.description}
                onClick={() => onCast(member)}
            />
        ),
    }));
    const results = [
        ...(showFeatured ? [{ entry: lantern, card: lanternCard }] : []),
        ...(showStory ? [{ entry: feature, card: sampleCard }] : []),
        ...shelfCards,
        ...titleCards,
        ...castCards,
    ];
    if (alphabetical)
        results.sort((left, right) => compareCatalogTitles(left.entry, right.entry));
    const resultCount = results.length;
    return (
        <div className="shell-page shell-discover">
            <header className="shell-page-header">
                <h1>Discover</h1>
                {modelSetup && (
                    <button type="button" className="shell-text-button" onClick={onModelSettings}>
                        {modelSetup}
                    </button>
                )}
                <CatalogSearch
                    label="Search stories and characters"
                    query={query}
                    onSearch={onSearch}
                    inputRef={searchInput}
                />
            </header>
            <div className="shell-library-browse discover-browse">
                <FilterTabs<CatalogFilter>
                    name="Discover categories"
                    choices={[
                        ["all", "All"],
                        ["stories", "Stories"],
                        ["characters", "Characters"],
                    ]}
                    current={filter}
                    onChange={onFilter}
                />
                <button
                    type="button"
                    className="discover-filter-toggle"
                    aria-controls="discover-options"
                    aria-expanded={expanded}
                    onClick={() => setExpanded(!expanded)}
                >
                    Filters{optionCount > 0 && ` (${optionCount})`}
                </button>
                <div id="discover-options" className="discover-options">
                    {filter !== "characters" && (
                        <label>
                            Play style{" "}
                            <select
                                value={playStyle}
                                onChange={(event) => onOptionsChange({ playStyle: event.target.value })}
                            >
                                <option value="">All play styles</option>
                                <option>Narrative</option>
                                <option>Progression</option>
                                <option>Relationships</option>
                            </select>
                        </label>
                    )}
                    <PublicationPickers titles={filterTitles} options={options} onChange={onOptionsChange} />
                    <label>
                        Title source{" "}
                        <select
                            value={source}
                            onChange={(event) =>
                                onOptionsChange({ source: event.target.value as CatalogSource })
                            }
                        >
                            <option value="all">All sources</option>
                            <option value="included">Included with LocalLore</option>
                            <option value="local">Added to My Titles</option>
                        </select>
                    </label>
                    <label>
                        Title order{" "}
                        <select
                            value={alphabetical ? "alphabetical" : "default"}
                            onChange={(event) =>
                                onOptionsChange({ alphabetical: event.target.value === "alphabetical" })
                            }
                        >
                            <option value="default">Default order</option>
                            <option value="alphabetical">Title A–Z</option>
                        </select>
                    </label>
                    {optionCount > 0 && (
                        <button type="button" className="shell-secondary" onClick={() => {
                            onOptionsChange({ ...clearedFilters, alphabetical: false });
                            searchInput.current?.focus();
                        }}>
                            Reset filters and order
                        </button>
                    )}
                </div>
            </div>
            <div className="sr-only" role="status">
                {browsingResults && resultCount > 0 &&
                    `${resultCount} ${resultCount === 1 ? "result" : "results"}`}
            </div>
            {latest && !browsingResults && filter === "all" && (
                <ResumeCard
                    item={latest}
                    catalog={titles}
                    onResume={onResume}
                    opening={opening}
                />
            )}
            {filter !== "characters" && !browsingResults && (
                <section
                    className="shell-feature"
                    aria-labelledby="shell-feature-title"
                >
                    <Cover image={titleCover(feature)} title={feature.title} />
                    <div className="shell-feature-copy">
                        <small>{!includedTitle(feature) ? "Your local version" :
                            latest ? "Featured story" : "Recommended first story"}</small>
                        <h2 id="shell-feature-title">{feature.title}</h2>
                        <small>{featureStatus}</small>
                        <p>{feature.description}</p>
                        {!latest && <div className="discover-start-hint">Describe what you do or say in your own words.</div>}
                        <div className="shell-actions">
                            <button
                                className="shell-primary"
                                type="button"
                                id={featuredFocusId}
                                onClick={openFeature}
                                disabled={opening}
                            >
                                Story details
                            </button>
                        </div>
                    </div>
                </section>
            )}
            {browsingResults && resultCount > 0 && (
                <Gallery
                    heading={
                        searching ? "Search results" : genre || language || activeStyle || sourceLabel
                    }
                    covers
                >
                    {results.map(({ card }) => card)}
                </Gallery>
            )}
            {!browsingResults && (showFeatured || shelfCards.length > 0) && (
                <Gallery
                    covers
                    heading={
                        filter === "characters"
                            ? "Character chats"
                            : "Explore more"
                    }
                >
                    {shelfCards.map(({ card }) => card)}
                    {showFeatured && lanternCard}
                </Gallery>
            )}
            {!browsingResults && titleCards.length > 0 && (
                <Gallery heading="From your library" covers>
                    {titleCards.map(({ card }) => card)}
                </Gallery>
            )}
            {!browsingResults && castCards.length > 0 && (
                <Gallery heading="The people of Lantern Quay">
                    {castCards.map(({ card }) => card)}
                </Gallery>
            )}
            {resultCount === 0 && (
                <CatalogEmptyResults
                    section="Discover"
                    message={filtering
                        ? "No stories or characters match these filters."
                        : "No stories or characters match your search."}
                    onClearSearch={searching ? () => {
                        onSearch("");
                        searchInput.current?.focus();
                    } : undefined}
                    onClearFilters={filtering ? () => {
                        onFilter("all");
                        onOptionsChange(clearedFilters);
                        searchInput.current?.focus();
                    } : undefined}
                />
            )}
        </div>
    );
}

function SaveHistoryNote() {
    const [status, setStatus] = useState<"copied" | "separate" | "unavailable">();
    useEffect(() => {
        let open = true;
        const core = window.__TAURI__?.core;
        if (!core) return;
        void core.invoke("save_generation_status").then((raw) => {
            if (!open || !raw || typeof raw !== "object") return;
            if ("legacyUnavailable" in raw && raw.legacyUnavailable === true) setStatus("unavailable");
            else if ("legacyChanged" in raw && raw.legacyChanged === true) setStatus("separate");
            else if ("migrated" in raw && raw.migrated === true) setStatus("copied");
        }).catch(() => {
            // Reading version history is optional. The Library remains usable.
        });
        return () => { open = false; };
    }, []);
    if (!status) return null;
    return (
        <details className="library-save-history">
            <summary>{status === "unavailable" ? "Couldn’t check the earlier library" : status === "separate"
                ? "Your earlier library changed"
                : "Your earlier saves are preserved"}</summary>
            <p>
                {status === "unavailable"
                    ? "You can keep playing here. Leave the original files in place and check their permissions."
                    : status === "separate"
                    ? "The original files changed. This library won’t import those changes."
                    : "We copied your original library into Library-v2."}
                {" "}Versions that use Library-v2 share the same saves in this profile. Older versions may be unable to read them. Back up the entire save folder after quitting the game.
            </p>
        </details>
    );
}

export function PersonalLibrary({
    options,
    onOptionsChange,
    query,
    onSearch,
    filter,
    onFilter,
    items,
    latest,
    titles,
    onResume,
    onDetails,
    onTitle,
    onDiscover,
    onCreate,
    hasDraft,
    opening,
    transfer,
}: {
    query: string;
    onSearch: (value: string) => void;
    options: LibraryOptions;
    onOptionsChange: (change: Partial<LibraryOptions>) => void;
    filter: LibraryFilter;
    onFilter: (value: LibraryFilter) => void;
    items: readonly LibraryItem[];
    latest?: LibraryItem;
    titles: readonly CreatorTitle[];
    onResume: Resume;
    onDetails: (item: LibraryItem, returnFocusId: string) => void;
    onTitle: (title: CreatorTitle, options: { returnFocusId: string; setup?: boolean }) => void;
    onDiscover: () => void;
    onCreate: () => void;
    hasDraft: boolean;
    opening: boolean;
    transfer?: ReactNode;
}) {
    const { genre, language, titleOrder } = options;
    const searchInput = useRef<HTMLInputElement>(null);
    const heading = useRef<HTMLHeadingElement>(null);
    const hasEntries = items.length > 0 || titles.some((title) => !title.id.startsWith("cast-"));
    const filtering = filter !== "all" || Boolean(genre || language);
    const isConversation = (item: LibraryItem) =>
        item.title?.kind === "character";
    const words = searchWords(query);
    const searching = words.length > 0;
    const showLatest = filter === "all" && !searching && !genre && !language && latest;
    const listed = items.filter((item) => {
        if (!matchesPublication(item.title, options)) return false;
        if (showLatest && item.recentKey === latest.recentKey) return false;
        if (!searching) return true;
        if (matchesWorkshopItem(words, item.title)) return true;
        const { displayTitle, heading, context, fallback } = sessionDetails(item, titles);
        return matchesSearch(
            words,
            {
                edition: item.title?.publication?.edition,
                copy: item.title ? titleCopyLabel(item.title, titles) : undefined,
                title: item.title?.title ?? item.save?.title,
                // Imported save IDs and names do not prove a catalog source.
                source: item.title,
            },
            displayTitle,
            heading,
            context,
            fallback,
            // Use the edition attached to this episode, not another
            // listing with the same public title ID.
            ...(item.title ? titleMetadataSearch(item.title) : []),
            item.title ? (item.recap?.goal ?? "") : "",
            item.title ? (item.recap?.waiting ?? "") : "",
            item.title ? (item.recap?.lead ?? "") : "",
            item.title ? (item.recap?.last_change ?? "") : "",
            ...(item.title ? (item.recap?.other_business ?? []) : []),
            item.title ? (item.recap?.speaker ?? undefined) : undefined,
            item.title ? item.recap?.lead_speaker : undefined,
        );
    });
    const stories = listed.filter((item) => !isConversation(item));
    const conversations = listed.filter(isConversation);
    const published = titles.filter((entry) =>
        !entry.id.startsWith("cast-") &&
        matchesPublication(entry, options) &&
        matchesTitle(words, entry, titleCopyLabel(entry, titles)) &&
        (filter === "all" ||
            (filter === "conversations" && entry.kind === "character") ||
            (filter === "stories" && entry.kind !== "character"))
    );
    if (titleOrder === "alphabetical") {
        published.sort(compareCatalogTitles);
    }
    const showStories = filter !== "conversations" && stories.length > 0;
    const showConversations = filter !== "stories" && conversations.length > 0;
    return (
        <div className="shell-page shell-library">
            <header className="shell-page-header">
                <h1 ref={heading} tabIndex={-1}>Your library</h1>
                <div className="shell-actions">
                    {transfer}
                    <button
                        className="shell-secondary"
                        type="button"
                        onClick={onCreate}
                    >
                        {hasDraft ? "Continue editing" : "Create a title"}
                    </button>
                </div>
            </header>
            <SaveHistoryNote />
            <div className="shell-library-browse">
                {titles.filter((title) => !title.id.startsWith("cast-")).length > 1 && (
                    <label>Title order
                        <select value={titleOrder} onChange={(event) => onOptionsChange({
                            titleOrder: event.target.value === "alphabetical" ? "alphabetical" : "library",
                        })}>
                            <option value="library">Library order</option>
                            <option value="alphabetical">Title A–Z</option>
                        </select>
                    </label>
                )}
                <PublicationPickers titles={titles} options={options} onChange={onOptionsChange} />
                <FilterTabs<LibraryFilter>
                    name="Library categories"
                    choices={[
                        ["all", "All"],
                        ["stories", "Stories"],
                        ["conversations", "Conversations"],
                    ]}
                    current={filter}
                    onChange={onFilter}
                />
                {(hasEntries || searching) && (
                    <CatalogSearch
                        label="Search your library"
                        query={query}
                        onSearch={onSearch}
                        inputRef={searchInput}
                    />
                )}
            </div>
            {showLatest && (
                <ResumeCard
                    item={latest}
                    catalog={titles}
                    onNew={
                        latest.title && !latest.title.id.startsWith("cast-")
                            ? (returnFocusId) => onTitle(latest.title!, { returnFocusId, setup: true })
                            : undefined
                    }
                    onResume={onResume}
                    onDetails={onDetails}
                    opening={opening}
                />
            )}
            {showStories && (
                <section className="shell-gallery">
                    <h2>Saved stories</h2>
                    <SaveList
                        items={stories}
                        catalog={titles}
                        onResume={onResume}
                        onDetails={onDetails}
                        opening={opening}
                    />
                </section>
            )}
            {showConversations && (
                <section className="shell-gallery">
                    <h2>Saved conversations</h2>
                    <SaveList
                        items={conversations}
                        catalog={titles}
                        onResume={onResume}
                        onDetails={onDetails}
                        opening={opening}
                    />
                </section>
            )}
            {!showStories &&
                !showConversations &&
                !showLatest &&
                !published.length &&
                (searching || (hasEntries && filtering) ? (
                    <CatalogEmptyResults
                        section="library"
                        message={filtering
                            ? "No titles or saved sessions match these filters."
                            : "No matching titles or saved sessions."}
                        onClearSearch={searching ? () => {
                            onSearch("");
                            (hasEntries ? searchInput.current : heading.current)?.focus();
                        } : undefined}
                        onClearFilters={hasEntries && filtering ? () => {
                            onFilter("all");
                            onOptionsChange({ genre: "", language: "" });
                            searchInput.current?.focus();
                        } : undefined}
                    />
                ) : (
                    <div className="shell-empty shell-empty-library">
                        <img src={lantern.image} alt="" />
                        <div>
                            <h2>
                                {filter === "conversations"
                                    ? "No saved conversations"
                                    : "No saved stories"}
                            </h2>
                            <p>
                                {filter === "conversations"
                                    ? "Meet the characters in Discover to start a conversation."
                                    : "Choose a story in Discover. You can pick up here after you start playing."}
                            </p>
                            <button
                                className="shell-secondary"
                                type="button"
                                onClick={onDiscover}
                            >
                                Browse Discover
                            </button>
                        </div>
                    </div>
                ))}
            {published.length > 0 && (
                <Gallery heading="My titles">
                    {published.map((title) => (
                        <TitleCard
                            key={title.id}
                            title={title}
                            catalog={titles}
                            onClick={(returnFocusId) => onTitle(title, { returnFocusId })}
                        />
                    ))}
                </Gallery>
            )}
        </div>
    );
}

function DetailSessions({
    resume,
    catalog,
    onResume,
    onNew,
    newLabel,
    disabled,
    opening,
    limit,
    openingPicker,
    showSetup = false,
}: {
    resume?: LibraryItem;
    catalog?: readonly CreatorTitle[];
    onResume: Resume;
    onNew: () => void;
    newLabel: string;
    disabled: boolean;
    opening: boolean;
    limit?: boolean;
    openingPicker?: ReactNode;
    showSetup?: boolean;
}) {
    const [settingUp, setSettingUp] = useState(showSetup);
    const primary = resume ? sessionDetails(resume, catalog) : undefined;
    const newButton = (
        <button
            className={
                resume && !settingUp ? "shell-secondary" : "shell-primary"
            }
            type="button"
            onClick={onNew}
            disabled={disabled}
        >
            {newLabel}
        </button>
    );
    return (
        <div className="shell-detail-play" aria-label="Play">
            {primary && (
                <div className="shell-detail-current">
                    <strong>{primary.heading}</strong>
                    {primary.context && <p>{primary.context}</p>}
                    {resume && <EpisodeReturn item={resume} />}
                    {openingPicker && primary.fallback !== primary.heading && (
                        <small>{primary.fallback}</small>
                    )}
                </div>
            )}
            {(resume || !openingPicker) && (
                <div className="shell-actions">
                    {resume && (
                        <button
                            type="button"
                            className={
                                settingUp ? "shell-secondary" : "shell-primary"
                            }
                            disabled={opening}
                            onClick={() => onResume(resume)}
                            aria-label={primary && resumeLabel(primary)}
                        >
                            {resume.title?.kind === "character"
                                ? "Resume conversation"
                                : "Resume story"}
                        </button>
                    )}
                    {resume && openingPicker && (
                        <button
                            className="shell-secondary"
                            type="button"
                            disabled={opening}
                            aria-expanded={settingUp}
                            onClick={() => setSettingUp(!settingUp)}
                        >
                            {settingUp
                                ? "Close new episode setup"
                                : "New episode"}
                        </button>
                    )}
                    {!openingPicker && newButton}
                </div>
            )}
            {openingPicker && (!resume || settingUp) && (
                <div className="shell-detail-new-opening">
                    {openingPicker}
                    <div className="shell-actions">{newButton}</div>
                </div>
            )}
            {limit && (
                <p>
                    Close an open story in Settings to start a new playthrough.
                </p>
            )}
        </div>
    );
}

function OtherSessions({
    items,
    catalog,
    primary,
    onResume,
    opening,
}: {
    items: readonly LibraryItem[];
    catalog?: readonly CreatorTitle[];
    primary?: LibraryItem;
    onResume: Resume;
    opening: boolean;
}) {
    const alternatives = items.filter(
        (item) => item.recentKey !== primary?.recentKey,
    );
    if (!alternatives.length) return null;
    return (
        <section
            className="shell-detail-sessions"
            aria-labelledby="shell-details-sessions"
        >
            <h2 id="shell-details-sessions">Other saved sessions</h2>
            <SaveList
                items={alternatives}
                catalog={catalog}
                onResume={onResume}
                showTitle={false}
                opening={opening}
            />
        </section>
    );
}

export function LanternDetails({
    items,
    onBack,
    onResume,
    onNew,
    onCast,
    canStart,
    opening,
    limit,
}: {
    items: readonly LibraryItem[];
    onBack: () => void;
    onResume: Resume;
    onNew: () => void;
    onCast: (member: CastMember) => void;
    canStart: boolean;
    opening: boolean;
    limit: boolean;
}) {
    const resume = items[0];
    return (
        <div className="shell-page shell-details">
            <BackButton onClick={onBack} />
            <section
                className="shell-detail-panel shell-lantern-details"
                aria-labelledby="shell-story-title"
            >
                <div className="shell-detail-art">
                    <Cover image="media/tower.webp" title={lantern.title} />
                </div>
                <div className="shell-detail-intro">
                    <small>Interactive story · Official · Free</small>
                    <h1 id="shell-story-title">{lantern.title}</h1>
                    <p>
                        You arrive at the harbor with a wounded hand and one
                        potion. Mira is hurt, the beacon is out, and the evening
                        ferry is already on its way.
                    </p>
                    <DetailSessions
                        resume={resume}
                        onResume={onResume}
                        onNew={onNew}
                        newLabel={
                            resume ? "Start new playthrough" : "Start story"
                        }
                        disabled={!canStart}
                        opening={opening}
                        limit={limit && !canStart}
                    />
                </div>
            </section>
            <OtherSessions
                items={items}
                primary={resume}
                onResume={onResume}
                opening={opening}
            />
            <section className="shell-gallery shell-detail-facts">
                <h2>About the story</h2>
                <dl>
                    <div>
                        <dt>Your role</dt>
                        <dd>A traveler on the quay.</dd>
                    </div>
                    <div>
                        <dt>The first decision</dt>
                        <dd>Use your only potion on yourself, or help Mira.</dd>
                    </div>
                    <div>
                        <dt>What carries forward</dt>
                        <dd>
                            What you learn, who trusts you, and whether you keep
                            your promises.
                        </dd>
                    </div>
                </dl>
            </section>
            <Gallery heading="Cast">
                {cast
                    .filter(({ id }) => id !== "rowan")
                    .map((member) => (
                        <CatalogCard
                            key={member.id}
                            title={member.name}
                            category={member.role}
                            image={member.portrait}
                            onClick={() => onCast(member)}
                        />
                    ))}
            </Gallery>
            <section className="shell-gallery">
                <h2>Places in the story</h2>
                <div className="shell-places">
                    {lanternPlaces.map(({ title, image }) => (
                        <figure key={title}>
                            <Cover image={image} title={title} />
                            <figcaption>{title}</figcaption>
                        </figure>
                    ))}
                </div>
            </section>
        </div>
    );
}

export function AuthoredDetails({
    title,
    catalog,
    items,
    onBack,
    onResume,
    onFirst,
    onNew,
    opening,
    transfer,
    afterOpening,
    setup = false,
}: {
    title: CreatorTitle;
    catalog: readonly CreatorTitle[];
    items: readonly LibraryItem[];
    onBack: () => void;
    onResume: Resume;
    onFirst: (persona: Persona) => void;
    onNew: (openingId: string | undefined, persona: Persona) => void;
    setup?: boolean;
    opening: boolean;
    transfer?: ReactNode;
    afterOpening?: ReactNode;
}) {
    const resume = items[0];
    const [persona, setPersona] = useState<Persona>({});
    const [selectedOpening, setSelectedOpening] = useState("");
    const alternatives = creatorOpenings(title);
    const stats = title.creator_rules?.stats ?? [];
    const official = officialListing(title);
    const workshopItems = workshopItemsFor(title.id);
    const byline = [
        titleSource(title),
        title.publication && `Edition ${title.publication.edition}`,
        official?.creator ?? title.publication?.creator,
        titleCopyLabel(title, catalog),
    ]
        .filter(Boolean)
        .join(" · ");
    const defaultStarted = items.some(
        (item) => item.title && item.branch === title.scope.branch,
    );
    return (
        <div className="shell-page shell-details">
            <BackButton onClick={onBack} />
            <section
                className="shell-detail-panel"
                aria-labelledby="shell-title-heading"
            >
                <div className="shell-detail-art">
                    <Cover image={titleCover(title)} title={title.title} />
                </div>
                <div className="shell-detail-intro">
                    <small>{titleCategory(title)}</small>
                    <h1 id="shell-title-heading">{title.title}</h1>
                    <p>{title.description}</p>
                    <p>{byline} · {installedTitleStatus(title)}</p>
                    <ListingMetadata title={title} fieldsFromCatalog={official} />
                    <DetailSessions
                        resume={resume}
                        catalog={catalog}
                        onResume={onResume}
                        onNew={() => {
                            if (selectedOpening || defaultStarted)
                                onNew(selectedOpening || undefined, persona);
                            else onFirst(persona);
                        }}
                        newLabel={
                            title.kind === "character"
                                ? resume
                                    ? "Start new conversation"
                                    : `Chat with ${title.characterName}`
                                : resume
                                  ? "Start new playthrough"
                                  : "Start story"
                        }
                        disabled={opening}
                        opening={opening}
                        showSetup={setup}
                        openingPicker={
                            <>
                                <EpisodePersonaPicker
                                    value={persona}
                                    onChange={setPersona}
                                    disabled={opening}
                                />
                                <OpeningPreview
                                    text={title.opening}
                                    alternatives={alternatives}
                                    images={title.sceneImages}
                                    selected={selectedOpening}
                                    onSelect={setSelectedOpening}
                                    disabled={opening}
                                />
                                <EarlierCampaignOpening
                                    title={title}
                                    disabled={opening}
                                    onApply={setSelectedOpening}
                                />
                            </>
                        }
                    />
                    <dl>
                        <div>
                            <dt>Featuring</dt>
                            <dd>
                                {new Intl.ListFormat("en", {
                                    style: "long",
                                    type: "conjunction",
                                }).format(
                                    sceneCast(title).map(
                                        (member) => member.name,
                                    ),
                                )}
                            </dd>
                        </div>
                        <div>
                            <dt>Starting place</dt>
                            <dd>{title.place}</dd>
                        </div>
                    </dl>
                    {transfer}
                    {workshopItems.length > 0 && (
                        <p>Workshop items recorded for this copy on this device: {workshopItems.join(", ")}.</p>
                    )}
                    {(workshopItems.length ? workshopItems : [undefined]).map(item => (
                        <TitleReport
                            key={`${title.id}:${item ?? "local"}`}
                            title={title.title}
                            packageTitleId={title.publication?.titleId}
                            publicEdition={title.publication?.edition}
                            localReference={title.id}
                            item={item}
                        />
                    ))}
                </div>
            </section>
            <OtherSessions
                items={items}
                catalog={catalog}
                primary={resume}
                onResume={onResume}
                opening={opening}
            />
            {resume && title.opening && !alternatives.length && (
                <section className="shell-gallery shell-opening">
                    <h2>The opening</h2>
                    <p>{title.opening}</p>
                </section>
            )}
            {title.kind === "story" && (
                <section className="shell-gallery">
                    <h2>Cast</h2>
                    <CastDirectory title={title} />
                </section>
            )}
            {stats.length > 0 && (
                <section className="shell-gallery shell-detail-facts">
                    <h2>Starting stats</h2>
                    <dl>
                        {stats.map(({ id, name, initial, min, max, unit }) => (
                            <div key={id}>
                                <dt>{name}</dt>
                                <dd>
                                    {[initial, unit]
                                        .filter((part) => part !== "")
                                        .join(" ")}
                                </dd>
                                <dd>
                                    Range {min} to {max}
                                </dd>
                            </div>
                        ))}
                    </dl>
                </section>
            )}
            {afterOpening}
        </div>
    );
}

export function AuthoredDetailsSessions({
    items,
    onResume,
    opening,
}: {
    items: readonly LibraryItem[];
    onResume: Resume;
    opening: boolean;
}) {
    return (
        <OtherSessions
            items={items}
            primary={items[0]}
            onResume={onResume}
            opening={opening}
        />
    );
}

export function ProfileDetails({
    title,
    image,
    category,
    description,
    session,
    firstMeeting,
    action,
    disabled,
    onPlay,
    onBack,
    onStory,
    onNew,
    children,
}: {
    title: string;
    image?: string;
    category: string;
    description: string;
    session?: LibraryItem;
    firstMeeting: string;
    action: string;
    disabled?: boolean;
    onPlay: () => void;
    onBack: () => void;
    onStory?: () => void;
    onNew?: () => void;
    children?: ReactNode;
}) {
    const recent = session && sessionDetails(session);
    return (
        <div className="shell-page shell-details">
            <BackButton onClick={onBack} />
            <section
                className="shell-detail-panel shell-cast-profile"
                aria-labelledby="shell-profile-title"
            >
                <div className="shell-detail-art">
                    <Cover image={image} title={title} />
                </div>
                <div className="shell-detail-intro">
                    <small>{category}</small>
                    <h1 id="shell-profile-title">{title}</h1>
                    <p>{description}</p>
                    <div className="shell-profile-excerpt">
                        <h2>
                            {recent ? "Your conversation" : "First meeting"}
                        </h2>
                        <p>
                            {recent
                                ? [recent.heading, recent.context]
                                      .filter(Boolean)
                                      .join(" · ")
                                : firstMeeting}
                        </p>
                    </div>
                    <div className="shell-actions">
                        <button
                            className="shell-primary"
                            type="button"
                            onClick={onPlay}
                            disabled={disabled}
                        >
                            {action}
                        </button>
                        {onNew && (
                            <button
                                className="shell-secondary"
                                type="button"
                                onClick={onNew}
                                disabled={disabled}
                            >
                                Start new conversation
                            </button>
                        )}
                        {onStory && (
                            <button
                                className="shell-secondary"
                                type="button"
                                onClick={onStory}
                            >
                                View Lantern Quay
                            </button>
                        )}
                    </div>
                </div>
            </section>
            {children}
        </div>
    );
}

export function BackButton({
    onClick,
    disabled,
    label = "Back",
}: {
    onClick: () => void;
    disabled?: boolean;
    label?: string;
}) {
    return (
        <button
            className="shell-back"
            type="button"
            disabled={disabled}
            onClick={onClick}
        >
            <span aria-hidden="true" />
            {label}
        </button>
    );
}
