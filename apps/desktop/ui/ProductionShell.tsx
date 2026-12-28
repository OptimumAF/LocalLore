import { AssignmentStudio } from "./AssignmentStudio";
import {
    useEffect,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
    useSyncExternalStore,
    type ReactNode,
} from "react";
import { featuredStory } from "./featured-story";
import { CreatorEndingCollection } from "./CreatorEndingCollection";
import { CreatorPlay, CreatorStudio, studioEditHeadingId, type StudioRehearsalReturn } from "./CreatorStudio";
import { closeCreator, resumeCreator } from "./creator-play";
import { ArchivePanel } from "./ArchivePanel";
import { archiveContextKey } from "./archive-model";
import { LanternAdventurePanel } from "./LanternAdventurePanel";
import { PlayerModelSettings } from "./PlayerModelSettings";
import {
    PortableTitleExport,
    PortableTitleImport,
    editionCopyDifferences,
} from "./PortableTitleTransfer";
import { editionLabel, titleCopyLabel, titleWithCopy } from "./ListingMetadata";
import { PlayerTimelines } from "./PlayerTimelines";
import {
    AuthoredDetails,
    AuthoredDetailsSessions,
    BackButton,
    Discover,
    LanternDetails,
    PersonalLibrary,
    ProfileDetails,
    type CatalogFilter,
    type DiscoverOptions,
    type LibraryOptions,
} from "./ShellCatalog";
import { saveEpisodePersona, type Persona } from "./AuthoredPersona";
import { readEpisodeRecaps, useEpisodeRecaps } from "./episode-recaps";
import type { ArchiveController } from "./archive-controller";
import type { Controller } from "./controller";
import {
    creatorSessionError,
    forkCreatorSession,
    readCreatorSessions,
    type CreatorForkPoint,
} from "./authored-sessions";
import {
    creatorLibrary,
    openCastChat,
    previewCreatorDraft,
    publishCreatorTitle,
    recoverCreatorTitles,
    recoverMissingCreatorTitles,
    type CreatorTitle,
    type CreatorDraft,
} from "./creator-library";
import {
    getPlayerPreferenceEdit,
    getPlayerPreference,
    importedEpisodePrefix,
    playerPreferenceEntries,
    readingSizeKey,
    recentStorageKey,
    sessionPreviewsKey,
    subscribePlayerPreferences,
    writePlayerPreference,
} from "./desktop-preferences";
import type { ForkController } from "./fork-controller";
import { projectGoalWorld } from "./goal-world";
import {
    LANTERN_ADVENTURE_SEED,
    projectLanternAdventure,
} from "./lantern-adventure";
import { isAdventureStory, sameScope, type Scope, type State } from "./model";
import {
    authoredRecentBranch,
    authoredSessionLabel,
    authoredSessionRecentKey,
    cast,
    castConversation,
    defaultTimelineName,
    lantern,
    librarySessions,
    nativeSaves,
    nativeSessionRecentKey,
    readSessionCatalog,
    readSessionPreviews,
    recentScope,
    rememberSessionPreview,
    readTimelineNames,
    scopeKey,
    timelineNameLimit,
    writeTimelineName,
    type CastMember,
    type LibraryItem,
} from "./shell-catalog";
import {
    timelineContext,
    type TimelineController,
} from "./timeline-controller";
import type { TimelineCatalog } from "./timeline-model";

type Destination = "discover" | "library" | "create";
type BrowseRoute =
    | { page: "assignment-studio"; id: string }
    | { page: Exclude<Destination, "create">; focusId?: string }
    | { page: "create"; rehearsalReturn?: StudioRehearsalReturn }
    | { page: "lantern"; back: BrowseRoute }
    | { page: "cast"; member: CastMember; back: BrowseRoute }
    | {
          page: "title";
          id: string;
          back: "discover" | "library";
          returnFocusId?: string;
          setup?: boolean;
      };
type Route =
    | BrowseRoute
    | { page: "reader"; back: BrowseRoute }
    | {
          page: "creator-reader";
          id: string;
          branch: string;
          draft?: string;
          audience?: { speaker: string; listeners: string[] };
          back: BrowseRoute;
      };
type ArchiveEpisode = { title: CreatorTitle; branch: string };
type Overlay = "settings" | "timelines" | "save-archives";

const destinations = [
    { id: "discover", label: "Discover" },
    { id: "library", label: "Library" },
    { id: "create", label: "Create" },
] as const;

function destinationFor(route: BrowseRoute): Destination {
    if (route.page === "assignment-studio") return "create";
    if (route.page === "title") return route.back;
    if (route.page === "lantern" || route.page === "cast")
        return destinationFor(route.back);
    return route.page;
}

function backLabel(route: BrowseRoute) {
    switch (route.page) {
        case "lantern":
            return "Back to Lantern Quay";
        case "cast":
            return `Back to ${route.member.name}`;
        case "title":
            return "Back to title details";
        default:
            return `Back to ${destinations.find(({ id }) => id === route.page)?.label}`;
    }
}

function readRecent(value: string | null): string[] {
    try {
        const saved: unknown = JSON.parse(value ?? "[]");
        return Array.isArray(saved)
            ? saved
                  .filter((key): key is string => typeof key === "string")
                  .slice(0, 20)
            : [];
    } catch {
        return [];
    }
}

function ShellDialog({
    title,
    onClose,
    closeDisabled = false,
    children,
}: {
    title: string;
    onClose: () => void;
    closeDisabled?: boolean;
    children: ReactNode;
}) {
    const dialog = useRef<HTMLDialogElement>(null);
    useLayoutEffect(() => {
        const el = dialog.current;
        el?.showModal();
        // Close while the dialog is still mounted so the browser restores its opener.
        return () => el?.close();
    }, []);
    return (
        <dialog
            ref={dialog}
            className="shell-dialog"
            aria-labelledby="shell-dialog-title"
            onCancel={(event) => {
                event.preventDefault();
                onClose();
            }}
        >
            <header>
                <h2 id="shell-dialog-title">{title}</h2>
                <button
                    type="button"
                    className="shell-secondary"
                    onClick={onClose}
                    disabled={closeDisabled}
                    autoFocus
                >
                    Close
                </button>
            </header>
            <div className="shell-dialog-content">{children}</div>
        </dialog>
    );
}

function Settings({
    controller: c,
    state: s,
    onArchive,
    onCloseSession,
    hasSession,
    save,
    onRename,
}: {
    controller: Controller;
    state: State;
    onArchive?: () => void;
    onCloseSession: () => void;
    hasSession: boolean;
    save?: { scope: Scope; name?: string; placeholder: string };
    onRename: (scope: Scope, value: string) => Promise<string>;
}) {
    const readingSize = useSyncExternalStore(
        subscribePlayerPreferences,
        () => getPlayerPreferenceEdit(readingSizeKey),
    );
    return (
        <>
            <section className="shell-settings-section shell-reading-settings">
                <h3>Reading</h3>
                <label>
                    Text size{" "}
                    <select
                        aria-label="Text size"
                        value={s.textScale}
                        onChange={(event) => {
                            const size = event.currentTarget.value;
                            c.layout(s.sidebarSize, s.inspectorSize, Number(size));
                            void writePlayerPreference(readingSizeKey, size).catch(() => {});
                        }}
                    >
                        {[100, 125, 150, 200].map((size) => (
                            <option value={size} key={size}>
                                {size}%
                            </option>
                        ))}
                    </select>
                </label>
                {readingSize.value !== null && readingSize.status === "error" && (
                    <p role="status">Text size changed for this session. It could not be saved.</p>
                )}
            </section>
            {save && (
                <TimelineNameForm
                    key={scopeKey(save.scope)}
                    save={save}
                    onRename={onRename}
                />
            )}
            <PlayerModelSettings controller={c} state={s} />
            <section className="shell-settings-section player-save-settings">
                <h3>Local saves</h3>
                <p>
                    {s.workspace
                        ? "Your story progress is saved on this device."
                        : s.starting
                          ? "Opening your local library…"
                          : "Your local library is unavailable."}
                </p>
                <div className="shell-actions">
                    {onArchive && (
                        <button
                            type="button"
                            className="shell-secondary"
                            disabled={!s.workspace || s.disposed}
                            onClick={onArchive}
                        >
                            Save archives
                        </button>
                    )}
                    {hasSession && (
                        <button
                            type="button"
                            className="shell-secondary"
                            disabled={s.starting || s.pending !== null}
                            onClick={onCloseSession}
                        >
                            {s.ephemeral
                                ? "Close unsaved session"
                                : "Close session and keep save"}
                        </button>
                    )}
                </div>
            </section>
        </>
    );
}

function TimelineNameForm({
    save,
    onRename,
}: {
    save: { scope: Scope; name?: string; placeholder: string };
    onRename: (scope: Scope, value: string) => Promise<string>;
}) {
    const [name, setName] = useState(save.name ?? "");
    const [feedback, setFeedback] = useState("");
    const [error, setError] = useState(false);
    const [saving, setSaving] = useState(false);
    return (
        <section className="shell-settings-section">
            <h3>Current timeline</h3>
            <form
                className="shell-timeline-name"
                onSubmit={async (event) => {
                    event.preventDefault();
                    if (saving) return;
                    setSaving(true);
                    setError(false);
                    setFeedback("Saving timeline name…");
                    try {
                        const saved = await onRename(save.scope, name);
                        setName(saved);
                        setFeedback(
                            saved
                                ? "Timeline name saved."
                                : "Default name restored.",
                        );
                    } catch {
                        setFeedback(
                            "Couldn’t save the timeline name. Try again.",
                        );
                        setError(true);
                    } finally {
                        setSaving(false);
                    }
                }}
            >
                <label>
                    Timeline name
                    <input
                        value={name}
                        disabled={saving}
                        maxLength={timelineNameLimit}
                        placeholder={save.placeholder}
                        onChange={(event) => {
                            setName(event.target.value);
                            setFeedback("");
                        }}
                    />
                </label>
                <button
                    type="submit"
                    className="shell-secondary"
                    disabled={saving}
                >
                    Save name
                </button>
            </form>
            <small>Leave the name blank to use the default.</small>
            {feedback && <p role={error ? "alert" : "status"}>{feedback}</p>}
        </section>
    );
}

function SaveArchiveDialog({
    archive,
    onClose,
    children,
}: {
    archive: ArchiveController;
    onClose: () => void;
    children: ReactNode;
}) {
    const awaitingImport = useSyncExternalStore(archive.subscribe, archive.awaitingImport);
    return (
        <ShellDialog title="Save archives" onClose={onClose} closeDisabled={awaitingImport}>
            {children}
        </ShellDialog>
    );
}

function SaveArchiveExport({
    archive,
    hasSave,
    disabled,
    onExport,
}: {
    archive: ArchiveController;
    hasSave: boolean;
    disabled: boolean;
    onExport: () => void;
}) {
    const { busy } = useSyncExternalStore(archive.subscribe, archive.get);
    return (
        <section className="player-save-export">
            <h3>Export a story</h3>
            {hasSave ? (
                <>
                    <p>
                        A playable archive includes your whole story, all its
                        timelines, and spoilers. Review and export it in Story
                        Lab.
                    </p>
                    <button
                        type="button"
                        className="shell-secondary"
                        disabled={disabled || busy}
                        onClick={onExport}
                    >
                        Continue to Story Lab
                    </button>
                </>
            ) : (
                <p>Open a saved story to export it from Story Lab.</p>
            )}
        </section>
    );
}

function AdventureExportChoice({ items, disabled, onExport }: {
    items: Extract<LibraryItem, { title: CreatorTitle }>[];
    disabled: boolean;
    onExport: (branch: string) => void;
}) {
    const [choice, setChoice] = useState("");
    const episode = items.find(item => item.branch === choice) ?? items[0];
    if (!episode) return null;
    return (
        <section className="player-save-export">
            {items.length > 1 && (
                <label>
                    Open this episode on import
                    <select value={episode.branch} onChange={e => setChoice(e.target.value)}>
                        {items.map(item => (
                            <option key={item.branch} value={item.branch}>
                                {item.name || item.preview?.exchange || (item.branch === "main" ? "Original playthrough" : item.branch)}
                            </option>
                        ))}
                    </select>
                </label>
            )}
            <button type="button" className="shell-secondary" disabled={disabled}
                onClick={() => onExport(episode.branch)}>
                Export saved adventure
            </button>
        </section>
    );
}

function AuthoredArchiveExport({
    title,
    branch,
    archive,
    controller,
    context,
}: {
    title: CreatorTitle;
    branch: string;
    archive: ArchiveController;
    controller: Controller;
    context: string;
}) {
    const live = useRef(false);
    const inFlight = useRef(false);
    const [preparing, setPreparing] = useState(false);
    const [error, setError] = useState("");
    const [editionStory, setEditionStory] = useState("");
    const [capturedEditionLabel, setCapturedEditionLabel] = useState<string>();
    const archiveState = useSyncExternalStore(archive.subscribe, archive.get, archive.get);
    const { titles } = useSyncExternalStore(creatorLibrary.subscribe, creatorLibrary.get, creatorLibrary.get);
    const editions = title.publication ? titles.filter(candidate =>
        !candidate.rehearsalFor && !candidate.id.startsWith("cast-") &&
        candidate.scope.story !== title.scope.story &&
        candidate.publication &&
        candidate.publication.titleId === title.publication!.titleId &&
        candidate.publication.edition > title.publication!.edition,
    ).map(candidate => ({ candidate, differences: editionCopyDifferences(candidate, title) })) : [];
    const edition = editions.find(({ candidate }) => candidate.scope.story === editionStory);
    const editionCopyLabel = edition && titleWithCopy(edition.candidate, titles);
    const optionName = (item: CreatorTitle) =>
        [editionLabel(item.publication!.edition), titleCopyLabel(item, titles)].filter(Boolean).join(" · ");
    const editionLocked = preparing || archiveState.busy || !!archiveState.preview;
    useEffect(() => {
        live.current = true;
        archive.show();
        return () => {
            live.current = false;
            archive.hide();
        };
    }, [archive, context]);

    async function capture() {
        if (
            inFlight.current ||
            archive.get().busy ||
            controller.get().view !== "lab" ||
            !archive.matchesContext(context)
        )
            return;
        if (editionStory && (!edition || edition.differences.length)) {
            setError("Choose an available edition with matching story fields and creator identity.");
            return;
        }
        inFlight.current = true;
        setPreparing(true);
        setError("");
        setCapturedEditionLabel(editionCopyLabel);
        try {
            const session = await resumeCreator(title, branch);
            try {
                if (
                    live.current &&
                    controller.get().view === "lab" &&
                    archive.matchesContext(context)
                )
                    await archive.previewExport(
                        session.session,
                        session.scope,
                        session.revision,
                        editionStory || undefined,
                    );
            } finally {
                // Resume can return an already attached session owned by the workspace.
                if (
                    !controller
                        .get()
                        .sessions.some((item) => item.id === session.session)
                )
                    await closeCreator(session);
            }
        } catch {
            if (live.current)
                setError(
                    "Could not capture this saved adventure. Close an unused session in Settings and try again.",
                );
        } finally {
            inFlight.current = false;
            if (live.current) setPreparing(false);
        }
    }
    return (
        <section className="shell-page">
            <h1>Export saved adventure</h1>
            {error && <p role="alert">{error}</p>}
            {(editions.length > 0 || editionStory) && (
                <section aria-label="Adventure edition">
                    <label>
                        Edition for the private archive
                        <select
                            value={editionStory}
                            disabled={editionLocked}
                            onChange={event => {
                                setEditionStory(event.target.value);
                                setError("");
                            }}
                        >
                            <option value="">{optionName(title)} · Current</option>
                            {editionStory && !edition && <option value={editionStory} disabled>Selected edition is unavailable</option>}
                            {editions.map(({ candidate, differences }) => (
                                <option key={candidate.id} value={candidate.scope.story} disabled={differences.length > 0}>
                                    {optionName(candidate)}{differences.length ? " · Incompatible" : " · Updated copy"}
                                </option>
                            ))}
                        </select>
                    </label>
                    {!archiveState.preview && <>
                        <p>Choose a version for another Library. Your game here stays on {editionLabel(title.publication!.edition)}.</p>
                        {editions.map(({ candidate, differences }) => differences.length > 0 && (
                            <p key={candidate.id}>{optionName(candidate)} needs a new game because these fields changed: {differences.join(", ")}.</p>
                        ))}
                    </>}
                    {!preparing && !archiveState.busy && archiveState.preview && (
                        <button type="button" className="shell-secondary" onClick={() => archive.discardPreview()}>
                            Discard preview to change edition
                        </button>
                    )}
                </section>
            )}
            <ArchivePanel
                archive={archive}
                controller={controller}
                context={context}
                allowed={controller.get().view === "lab"}
                exportStory={{ title: title.title, editionCopyLabel: editionLocked ? capturedEditionLabel : editionCopyLabel, capture, preparing }}
            />
        </section>
    );
}

export function ProductionShell({
    controller: c,
    timeline,
    fork,
    archive,
    nativeNotice,
    labNotice,
    cleanup,
    workspace,
}: {
    controller: Controller;
    timeline?: TimelineController;
    fork?: ForkController;
    archive?: ArchiveController;
    nativeNotice?: ReactNode;
    labNotice?: ReactNode;
    cleanup?: ReactNode;
    workspace: ReactNode;
}) {
    const s = useSyncExternalStore(c.subscribe, c.get);
    const creators = useSyncExternalStore(
        creatorLibrary.subscribe,
        creatorLibrary.get,
    );
    const [route, setRoute] = useState<Route>({ page: "discover" });
    const [overlay, setOverlay] = useState<Overlay | null>(null);
    const [filter, setFilter] = useState<CatalogFilter>("all");
    const [libraryFilter, setLibraryFilter] = useState<
        "all" | "stories" | "conversations"
    >("all");
    const [query, setQuery] = useState("");
    const [libraryQuery, setLibraryQuery] = useState("");
    const [discoverOptions, setDiscoverOptions] = useState<DiscoverOptions>({
        playStyle: "", genre: "", language: "", source: "all", alphabetical: false,
    });
    const [libraryOptions, setLibraryOptions] = useState<LibraryOptions>({
        genre: "", language: "", titleOrder: "library",
    });
    const { value: recentPreference } = useSyncExternalStore(
        subscribePlayerPreferences,
        () => getPlayerPreferenceEdit(recentStorageKey),
    );
    const recent = useMemo(
        () => readRecent(recentPreference),
        [recentPreference],
    );
    const { value: previewPreference } = useSyncExternalStore(
        subscribePlayerPreferences,
        () => getPlayerPreferenceEdit(sessionPreviewsKey),
    );
    const previews = useMemo(
        () => readSessionPreviews(previewPreference),
        [previewPreference],
    );
    const importedEpisodePreference = useSyncExternalStore(
        subscribePlayerPreferences,
        () => JSON.stringify(
            [...playerPreferenceEntries()].flatMap(([key, branch]) =>
                key.startsWith(importedEpisodePrefix) && branch
                    ? [[key.slice(importedEpisodePrefix.length), branch]]
                    : [],
            ),
        ),
    );
    const importedEpisodes = useMemo(
        () => new Map<string, string>(JSON.parse(importedEpisodePreference)),
        [importedEpisodePreference],
    );
    const [timelineNames, setTimelineNames] = useState(readTimelineNames);
    const [catalogs, setCatalogs] = useState<
        ReadonlyMap<string, TimelineCatalog>
    >(new Map());
    const [opening, setOpening] = useState(false);
    const [creatorSending, setCreatorSending] = useState(false);
    const [failure, setFailure] = useState<string | null>(null);
    const busy = useRef(false);
    const archiveIntent = useRef<boolean | ArchiveEpisode>(false);
    const [exportTitle, setExportTitle] = useState<ArchiveEpisode | null>(null);
    const content = useRef<HTMLDivElement>(null);
    const oldRoute = useRef(route);
    const lab = s.view === "lab";
    const selected = c.selected();
    const continuation = c.continuation();
    const rehearsalScopes = new Set(creators.titles.filter((entry) => entry.rehearsalFor).map((entry) => entry.scope.story));
    const publishedTitles = creators.titles.filter((entry) => !entry.rehearsalFor);
    const saves = nativeSaves(
        s,
        continuation,
        creators.titles,
        timelineNames,
        catalogs,
        previews,
        recent,
    ).filter((item) => !rehearsalScopes.has(item.scope.story));
    const selectedSave =
        s.workspace && selected && route.page !== "creator-reader"
            ? saves.find(({ scope }) => sameScope(scope, selected.scope))
            : undefined;
    const library = librarySessions(saves, publishedTitles, {
        catalogs,
        previews,
        names: timelineNames,
        recent,
        continuation,
        importedEpisodes,
    });
    const items = useEpisodeRecaps(
        library.items,
        catalogs,
        ["discover", "library", "title", "cast"].includes(route.page),
    );
    const latest = items.find(({ recentKey }) =>
        recentKey === library.latest?.recentKey,
    );
    const lanternItems = items.filter(
        (item) => item.save && isAdventureStory(item.save.scope),
    );
    const startAvailable =
        !opening && !s.starting && !!s.workspace && s.sessions.length < 4;
    const unopenedScope = lanternItems.length
        ? undefined
        : saves.find(({ scope }) => isAdventureStory(scope))?.scope;
    const canOpenLantern =
        startAvailable ||
        (!opening &&
            !s.starting &&
            !!unopenedScope &&
            s.sessions.some(({ scope }) => sameScope(scope, unopenedScope)));
    const reader = route.page === "reader" || route.page === "creator-reader";
    const currentTitle =
        "id" in route
            ? creators.titles.find(({ id }) => id === route.id)
            : undefined;
    const adventure =
        selected &&
        s.play?.player.seed_source === LANTERN_ADVENTURE_SEED &&
        s.play.player.observer === "player" &&
        sameScope(selected.scope, s.play.scope)
            ? s.play
            : null;
    const legacyReader =
        route.page === "reader" &&
        selected &&
        !isAdventureStory(selected.scope);
    const activeDestination =
        lab || route.page === "reader" || route.page === "creator-reader"
            ? ""
            : destinationFor(route);

    const castTitle =
        route.page === "cast"
            ? castConversation(route.member, creators.titles)
            : undefined;
    const authoredScope =
        route.page === "creator-reader" && currentTitle
            ? { story: currentTitle.scope.story, branch: route.branch }
            : undefined;
    const naming =
        authoredScope && currentTitle
            ? {
                  scope: authoredScope,
                  name: timelineNames.get(scopeKey(authoredScope)),
                  placeholder: authoredSessionLabel(
                      currentTitle,
                      authoredScope.branch,
                  ),
              }
            : reader && selectedSave
              ? {
                    ...selectedSave,
                    placeholder: defaultTimelineName(selectedSave),
                }
              : undefined;

    // The native catalog returns branch metadata without opening a play session.
    // On Discover only the remembered destinations are needed immediately.
    const browseRoots = useMemo(() => {
        const roots = new Map(
            s.workspace?.stories.map(({ scope }) => [scope.story, scope]),
        );
        for (const { scope } of creators.titles) roots.set(scope.story, scope);
        return [...roots.values()].filter((scope) => {
            switch (route.page) {
                case "library":
                    return true;
                case "lantern":
                    return isAdventureStory(scope);
                case "title":
                    return currentTitle?.scope.story === scope.story;
                case "cast":
                    return castTitle?.scope.story === scope.story;
                case "discover":
                    return importedEpisodes.has(scope.story) ||
                        recent.some((key) => recentScope(key)?.story === scope.story);
                default:
                    return false;
            }
        });
    }, [s.workspace, creators.titles, route, currentTitle, castTitle, recent, importedEpisodes]);
    const browseRootKey = JSON.stringify(browseRoots);
    useEffect(() => {
        let active = true;
        const roots = JSON.parse(browseRootKey) as Scope[];
        void (async () => {
            for (const root of roots) {
                const catalog = await readSessionCatalog(root).catch(
                    () => null,
                );
                if (!active) return;
                if (catalog)
                    setCatalogs((current) =>
                        new Map(current).set(root.story, catalog),
                    );
            }
        })();
        return () => {
            active = false;
        };
    }, [route, browseRootKey]);

    // Corrected timelines have no legacy receipt array. Remember only
    // current player resources, never an inspector row, draft or Lab view.
    useEffect(() => {
        const play = s.playV2;
        if (!play || s.play || !s.workspace || s.view !== "play" ||
            s.observer !== "player" || play.player.observer !== "player" ||
            !selected || selected.revision !== play.revision ||
            !sameScope(selected.scope, play.scope) || play.domain_version !== 2) return;
        const label = (value: string) => value.replace(/[-_]+/g, " ");
        const name = (id: string) => label(id).replace(/^./u, first => first.toUpperCase());
        const { location, goals } = play.player.self_state;
        const loans = Object.entries(play.inventory).filter(([, item]) =>
            item.owner === play.player.observer && item.quantity > 0 && item.return_to);
        const first = loans[0];
        const task = first && first[1].return_to
            ? `Return ${label(first[0])} to ${name(first[1].return_to)}` +
                (loans.length > 1 ? ` (+${loans.length - 1} more)` : "")
            : undefined;
        const goal = goals[0] ? `Goal · ${label(goals[0])}` : undefined;
        rememberSessionPreview(play.scope, {
            revision: play.revision,
            place: name(location),
            playerState: [goal, task].filter(Boolean).join(" · "),
        });
    }, [s.workspace, s.view, s.observer, s.play, s.playV2, selected]);

    useEffect(() => {
        if (
            !s.workspace ||
            s.view !== "play" ||
            !selected ||
            !s.play ||
            !sameScope(selected.scope, s.play.scope) ||
            s.play.player.observer !== "player"
        )
            return;
        const play = s.play;
        const intent = play.receipts.at(-1)?.request.intent;
        const project = projectLanternAdventure(play, play.receipts);
        const place = project?.location;
        const exchange =
            intent?.kind === "dialogue" || intent?.kind === "free_text"
                ? intent.value.text
                : (project?.journal.at(-1)?.text ??
                  play.receipts.at(-1)?.narration);
        rememberSessionPreview(play.scope, {
            revision: play.revision,
            place,
            exchange,
            // Keep the player's direction on the card even after an aside.
            // Read the lead from the same player-scoped projection as Tools.
            playerState: project && play.goal?.status === "active"
                ? [
                      `Goal · ${play.goal.text}`,
                      projectGoalWorld(play, project)?.lead?.split(/(?<=[.!?])\s+/u, 1)[0],
                  ].filter(Boolean).join(" · ")
                : undefined,
        });
    }, [s.workspace, s.view, s.play, selected]);

    function remember(key: string, title?: CreatorTitle, branch?: string) {
        const { value, status } = getPlayerPreferenceEdit(recentStorageKey);
        const current = readRecent(value);
        const next = [
            key,
            ...current.filter(
                (previous) =>
                    previous !== key &&
                    !(
                        title &&
                        authoredRecentBranch(previous, title) === branch
                    ),
            ),
        ].slice(0, 20);
        if (
            status !== "error" &&
            current.length === next.length &&
            current.every((item, index) => item === next[index])
        )
            return;
        return writePlayerPreference(
            recentStorageKey,
            JSON.stringify(next),
        ).catch(() => {});
    }

    useEffect(() => {
        if (oldRoute.current === route) return;
        oldRoute.current = route;
        const focusId = route.page === "create" && route.rehearsalReturn
            ? studioEditHeadingId
            : "focusId" in route ? route.focusId : undefined;
        if (focusId) {
            const target = document.getElementById(focusId);
            if (target && content.current?.contains(target)) {
                target.focus();
                if (document.activeElement === target) return;
            }
        }
        content.current?.scrollTo(0, 0);
        content.current?.focus({ preventScroll: true });
    }, [route]);

    const titleRecovery = useRef<Promise<void> | undefined>(undefined);
    useEffect(() => {
        if (!s.workspace) return;
        const pending = Promise.all([
            recoverCreatorTitles(),
            recoverMissingCreatorTitles(s.workspace.stories),
        ]).then(() => {}, () => {});
        titleRecovery.current = pending;
        return () => {
            titleRecovery.current = undefined;
        };
    }, [s.workspace?.stories]);

    useEffect(() => {
        content.current?.scrollTo(0, 0);
    }, [lab]);

    useEffect(() => {
        if (!lab) setExportTitle(null);
        if (lab && archiveIntent.current) {
            const requested = archiveIntent.current;
            archiveIntent.current = false;
            if (requested !== true) {
                setExportTitle(requested);
                return;
            }
            archive?.show();
            const frame = requestAnimationFrame(() =>
                content.current
                    ?.querySelector(".archive-panel")
                    ?.scrollIntoView({ block: "start" }),
            );
            return () => cancelAnimationFrame(frame);
        } else if (!s.labPending) {
            archiveIntent.current = false;
        }
    }, [lab, s.labPending, archive]);

    const priorSelection = useRef(selected?.id);
    useEffect(() => {
        if (priorSelection.current === selected?.id) return;
        priorSelection.current = selected?.id;
        if (route.page === "reader" && selected)
            remember(nativeSessionRecentKey(selected.scope));
        if (overlay === "timelines") setOverlay(null);
    }, [selected, route, overlay]);

    function navigate(next: Route) {
        if (busy.current || creatorSending) return;
        if (lab) c.setView("play");
        setOverlay(null);
        setFailure(null);
        setRoute(next);
    }

    function startOpen() {
        if (busy.current) return false;
        busy.current = true;
        setOpening(true);
        setFailure(null);
        return true;
    }

    function finishOpen() {
        busy.current = false;
        setOpening(false);
    }

    function needsReopen(story: string) {
        if (!archive?.needsReopen(story)) return false;
        setFailure("This adventure is saved. Restart LocalLore to load its saved dialogue before continuing.");
        return true;
    }

    async function playNative(back: BrowseRoute, scope?: Scope) {
        if (scope && needsReopen(scope.story)) return;
        if (!startOpen()) return;
        try {
            if (
                c.get().pending &&
                (!scope || !selected || !sameScope(selected.scope, scope))
            ) {
                setFailure(
                    "Finish or cancel the current turn before opening another story.",
                );
                return;
            }
            if (lab) c.setView("play");
            const current = c.selected();
            const currentPlay = c.get().play ?? c.get().playV2;
            if (!scope) await c.createAdventure();
            else if (
                !current ||
                !currentPlay ||
                !sameScope(current.scope, scope) ||
                !sameScope(currentPlay.scope, scope)
            )
                await c.resume(scope);
            const next = c.selected();
            if (
                !next ||
                (scope
                    ? !sameScope(next.scope, scope)
                    : next.id === current?.id)
            ) {
                setFailure(
                    c.get().visibleError === "SessionLimit"
                        ? "Close an open session in Settings to open another one."
                        : "Could not open this story. Try again or choose another saved session.",
                );
                return;
            }
            remember(nativeSessionRecentKey(next.scope));
            setRoute({ page: "reader", back });
        } finally {
            finishOpen();
        }
    }

    function playTitle(
        title: CreatorTitle,
        back: BrowseRoute,
        branch = title.scope.branch,
    ) {
        if (busy.current || creatorSending || needsReopen(title.scope.story)) return;
        void remember(authoredSessionRecentKey(title, branch), title, branch);
        navigate({ page: "creator-reader", id: title.id, branch, back });
    }

    async function resumeTitle(
        title: CreatorTitle,
        back: BrowseRoute,
        branch: string,
        revision: number,
    ) {
        if (branch === title.scope.branch) {
            playTitle(title, back, branch);
            return;
        }
        if (!startOpen()) return;
        try {
            const scope = { story: title.scope.story, branch };
            const exact =
                revision > 0 &&
                (await readEpisodeRecaps([{ scope, revision }]).catch(() => []))
                    .length > 0;
            if (
                !exact &&
                !(await readCreatorSessions(title)).some(
                    (session) => session.scope.branch === branch,
                )
            ) {
                setFailure(
                    "This session is no longer available. Choose a saved session.",
                );
                return;
            }
            await remember(
                authoredSessionRecentKey(title, branch),
                title,
                branch,
            );
            setRoute({ page: "creator-reader", id: title.id, branch, back });
        } catch {
            setFailure("Couldn't open this saved session. Try again.");
        } finally {
            finishOpen();
        }
    }

    async function firstEpisode(
        title: CreatorTitle,
        back: BrowseRoute,
        persona: Persona,
    ) {
        if (creatorSending || needsReopen(title.scope.story) || !startOpen()) return;
        try {
            await saveEpisodePersona(title.scope, persona);
            await remember(
                authoredSessionRecentKey(title, title.scope.branch),
                title,
                title.scope.branch,
            );
            setRoute({
                page: "creator-reader",
                id: title.id,
                branch: title.scope.branch,
                back,
            });
        } catch {
            setFailure(
                "Couldn’t start this episode with the chosen profile. Try again.",
            );
        } finally {
            finishOpen();
        }
    }

    async function newTitleSession(
        title: CreatorTitle,
        back: BrowseRoute,
        point?: CreatorForkPoint,
        draft?: string,
        persona?: Persona,
    ) {
        if (creatorSending || needsReopen(title.scope.story) || !startOpen()) return;
        try {
            const branch = await forkCreatorSession(title, point);
            if (persona) {
                try {
                    await saveEpisodePersona(
                        { story: title.scope.story, branch },
                        persona,
                    );
                } catch {
                    setFailure(
                        "The new episode opened. Set your player profile in the reader to finish saving it.",
                    );
                }
            }
            setCatalogs((current) => {
                const next = new Map(current);
                next.delete(title.scope.story);
                return next;
            });
            await remember(
                authoredSessionRecentKey(title, branch),
                title,
                branch,
            );
            setRoute({
                page: "creator-reader",
                id: title.id,
                branch,
                draft,
                audience: point?.kind === "reply" ? point.audience : undefined,
                back,
            });
        } catch (error) {
            setFailure(creatorSessionError(error));
        } finally {
            finishOpen();
        }
    }

    async function openFeaturedStory(draft: CreatorDraft = featuredStory, returnFocusId?: string) {
        if (!startOpen()) return;
        try {
            const review = await previewCreatorDraft(draft);
            const title = await publishCreatorTitle(draft, review);
            setRoute({ page: "title", id: title.id, back: "discover", returnFocusId });
        } catch {
            setFailure(
                "Could not open this story. Try opening it again from Discover.",
            );
        } finally {
            finishOpen();
        }
    }

    async function playCast(member: CastMember, back: BrowseRoute) {
        const existing = castConversation(member, creators.titles);
        if (existing) {
            playTitle(existing, back);
            return;
        }
        if (!startOpen()) return;
        try {
            const title = await openCastChat(member);
            await remember(
                authoredSessionRecentKey(title, title.scope.branch),
                title,
                title.scope.branch,
            );
            setRoute({
                page: "creator-reader",
                id: title.id,
                branch: title.scope.branch,
                back,
            });
        } catch {
            setFailure(
                `Could not open a conversation with ${member.name}. Try again.`,
            );
        } finally {
            finishOpen();
        }
    }

    function openSettings() {
        setOverlay("settings");
    }

    function openTimelines() {
        setOverlay("timelines");
        const context = timelineContext(c);
        if (timeline?.matchesContext(context) && !timeline.get().shown)
            void timeline.show();
    }

    async function renameTimeline(scope: Scope, value: string) {
        const current = authoredScope ?? c.selected()?.scope;
        if (!current || !sameScope(current, scope)) throw Error("Scope");
        const name = await writeTimelineName(scope, value);
        setTimelineNames(readTimelineNames());
        return name;
    }

    function closeOverlay() {
        if (overlay === "timelines") timeline?.hide();
        if (overlay === "save-archives" && archive?.hide() === false) return;
        setOverlay(null);
    }

    async function closeSession() {
        const before = c.selected();
        if (!before || !startOpen()) return;
        try {
            await c.closeSession();
            if (c.get().sessions.some((session) => session.id === before.id)) {
                setFailure("Could not close this session. Try again.");
                return;
            }
            setOverlay(null);
            if (route.page === "reader") setRoute({ page: "library" });
        } finally {
            finishOpen();
        }
    }

    // Library can render the workspace before the authored catalog finishes
    // recovering. Resolve the story from the root, but resume the selected
    // branch and revision. Opening a native session here lands in Story Lab.
    async function resolveLibraryItem(
        item: LibraryItem,
        open: (resolved: LibraryItem) => void,
    ) {
        if (needsReopen((item.save ?? item.title).scope.story)) return;
        if (!item.save || !/^original-[0-9a-f]{32}$/.test(item.save.scope.story)) {
            open(item);
            return;
        }
        if (creatorSending || !startOpen()) return;
        const { scope, revision } = item.save;
        let title: CreatorTitle | undefined;
        try {
            await titleRecovery.current;
            await recoverMissingCreatorTitles([
                { scope: { story: scope.story, branch: "main" } },
            ]);
            title = creatorLibrary.get().titles.find(
                (entry) => entry.scope.story === scope.story,
            );
        } catch {
            title = undefined;
        } finally {
            finishOpen();
        }
        if (!title) {
            setFailure("Couldn’t load this campaign’s title. Try Continue again or restore the original adventure file.");
            return;
        }
        open({ title, branch: scope.branch, revision, recentKey: item.recentKey });
    }

    function resume(item: LibraryItem, back: BrowseRoute) {
        void resolveLibraryItem(item, (resolved) => {
            if (resolved.save) void playNative(back, resolved.save.scope);
            else void resumeTitle(resolved.title, back, resolved.branch, resolved.revision);
        });
    }

    const shortcutTarget = useRef((window as Window & { __LOCALLORE_CONTINUE__?: string }).__LOCALLORE_CONTINUE__);
    useEffect(() => {
        if (!shortcutTarget.current) return;
        if (route.page !== "discover") {
            shortcutTarget.current = undefined;
            return;
        }
        if (!s.workspace || opening) return;
        const target = items.find((item) => {
            const scope = item.save ? item.save.scope : { story: item.title.scope.story, branch: item.branch };
            return (item.save || item.revision > 0) && `${scope.story}/${scope.branch}` === shortcutTarget.current;
        });
        if (target) {
            shortcutTarget.current = undefined;
            resume(target, { page: "library" });
        }
    }, [items, s.workspace, opening, route.page]);

    function browse() {
        switch (route.page) {
            case "discover":
                return (
                    <Discover
                        options={discoverOptions}
                        onOptionsChange={(change) =>
                            setDiscoverOptions((current) => ({ ...current, ...change }))
                        }
                        filter={filter}
                        onFilter={setFilter}
                        query={query}
                        onSearch={setQuery}
                        titles={publishedTitles}
                        latest={latest}
                        modelSetup={s.model && !s.model.loaded && !s.modelBusy
                            ? s.model.imported ? "Load your local model" : "Set up local dialogue"
                            : undefined}
                        onModelSettings={openSettings}
                        onFeaturedStory={(draft, returnFocusId) =>
                            void openFeaturedStory(draft, returnFocusId)
                        }
                        onLantern={() =>
                            navigate({ page: "lantern", back: route })
                        }
                        onResume={(item) => resume(item, route)}
                        onCast={(member) =>
                            navigate({ page: "cast", member, back: route })
                        }
                        onTitle={(title, returnFocusId) =>
                            navigate({
                                page: "title",
                                id: title.id,
                                back: "discover",
                                returnFocusId,
                            })
                        }
                        opening={opening}
                    />
                );
            case "library":
                return (
                    <PersonalLibrary
                        options={libraryOptions}
                        onOptionsChange={(change) =>
                            setLibraryOptions((current) => ({ ...current, ...change }))
                        }
                        query={libraryQuery}
                        onSearch={setLibraryQuery}
                        filter={libraryFilter}
                        onFilter={setLibraryFilter}
                        items={items}
                        latest={latest}
                        titles={publishedTitles}
                        onResume={(item) => resume(item, route)}
                        onDetails={(selectedItem, returnFocusId) => {
                            void resolveLibraryItem(selectedItem, (item) => {
                                const back = { ...route, focusId: returnFocusId };
                                if (item.save) {
                                    navigate({ page: "lantern", back });
                                    return;
                                }
                                const member = cast.find(
                                    ({ id }) => item.title.id === `cast-${id}`,
                                );
                                navigate(
                                    member
                                        ? { page: "cast", member, back }
                                        : {
                                              page: "title",
                                              id: item.title.id,
                                              back: "library",
                                              returnFocusId,
                                          },
                                );
                            });
                        }}
                        onTitle={(title, options) =>
                            navigate({
                                page: "title",
                                id: title.id,
                                back: "library",
                                ...options,
                            })
                        }
                        onDiscover={() => navigate({ page: "discover" })}
                        onCreate={() => navigate({ page: "create" })}
                        hasDraft={!!creators.draft}
                        transfer={
                            <PortableTitleImport
                                onImported={() => {
                                    setLibraryFilter("all");
                                    setLibraryQuery("");
                                    setLibraryOptions((current) => ({ ...current, genre: "", language: "" }));
                                }}
                                onOpenTitle={(title) =>
                                    navigate({
                                        page: "title",
                                        id: title.id,
                                        back: "library",
                                    })
                                }
                            />
                        }
                        opening={opening}
                    />
                );
            case "assignment-studio":
                return currentTitle && <AssignmentStudio key={currentTitle.id} title={currentTitle}
                    onBack={() => navigate({ page: "title", id: currentTitle.id, back: "library" })} />;
            case "create":
                return (
                    <div className="shell-page shell-creator-page">
                        <CreatorStudio
                            rehearsalReturn={route.rehearsalReturn}
                            onPlay={(title) => playTitle(title, { page: "create" })}
                            onRehearse={(title, rehearsalReturn, openingId) =>
                                newTitleSession(
                                    title,
                                    { page: "create", rehearsalReturn },
                                    openingId
                                        ? { boundary: 0, kind: "session", opening: openingId }
                                        : undefined,
                                )
                            }
                            onViewTitle={(title) =>
                                navigate({
                                    page: "title",
                                    id: title.id,
                                    back: "library",
                                })
                            }
                            onLibrary={() => navigate({ page: "library" })}
                        />
                    </div>
                );
            case "lantern":
                return (
                    <LanternDetails
                        items={lanternItems}
                        onBack={() => navigate(route.back)}
                        onResume={(item) => resume(item, route)}
                        onNew={() => void playNative(route, unopenedScope)}
                        onCast={(member) =>
                            navigate(
                                route.back.page === "cast" &&
                                    route.back.member.id === member.id
                                    ? route.back
                                    : { page: "cast", member, back: route },
                            )
                        }
                        canStart={canOpenLantern}
                        limit={s.sessions.length >= 4}
                        opening={opening}
                    />
                );
            case "cast": {
                const { member } = route;
                const sessions = items.filter(
                    (item) => item.title?.id === castTitle?.id && item.title,
                );
                const lastChat = sessions[0];
                return (
                    <ProfileDetails
                        title={member.name}
                        image={member.portrait}
                        category={`${member.role} · Lantern Quay`}
                        description={member.description}
                        firstMeeting={member.opening}
                        session={lastChat}
                        action={
                            lastChat
                                ? "Resume conversation"
                                : `Chat with ${member.name}`
                        }
                        disabled={opening}
                        onPlay={() =>
                            lastChat
                                ? resume(lastChat, route)
                                : void playCast(member, route)
                        }
                        onBack={() => navigate(route.back)}
                        onStory={() =>
                            navigate(
                                route.back.page === "lantern"
                                    ? route.back
                                    : { page: "lantern", back: route },
                            )
                        }
                        onNew={
                            lastChat && castTitle
                                ? () => void newTitleSession(castTitle, route)
                                : undefined
                        }
                    >
                        {castTitle && (
                            <AuthoredDetailsSessions
                                items={sessions}
                                onResume={(item) => resume(item, route)}
                                opening={opening}
                            />
                        )}
                    </ProfileDetails>
                );
            }
            case "title":
                return currentTitle ? (
                    <AuthoredDetails
                        key={currentTitle.id}
                        afterOpening={
                            <CreatorEndingCollection title={currentTitle} />
                        }
                        title={currentTitle}
                        catalog={publishedTitles}
                        setup={route.setup}
                        items={items.filter(
                            (item) => item.title?.id === currentTitle.id,
                        )}
                        onBack={() => navigate({ page: route.back, focusId: route.returnFocusId })}
                        onResume={(item) => resume(item, route)}
                        onFirst={(persona) =>
                            void firstEpisode(currentTitle, route, persona)
                        }
                        onNew={(openingId, persona) =>
                            void newTitleSession(
                                currentTitle,
                                route,
                                openingId
                                    ? {
                                          boundary: 0,
                                          kind: "session",
                                          opening: openingId,
                                      }
                                    : undefined,
                                undefined,
                                persona,
                            )
                        }
                        opening={opening}
                        transfer={
                            <>
                                {currentTitle.creator_rules?.advancement && (
                                    <button type="button" className="shell-secondary"
                                        onClick={() => navigate({page: "assignment-studio", id: currentTitle.id})}>
                                        Extend this title in Studio
                                    </button>
                                )}
                                <PortableTitleExport
                                    title={currentTitle}
                                    onOpenStudio={() =>
                                        navigate({ page: "create" })
                                    }
                                />
                                {archive && (
                                    <AdventureExportChoice key={currentTitle.id}
                                        items={items.filter((item): item is Extract<LibraryItem, {title: CreatorTitle}> =>
                                            item.title?.id === currentTitle.id)}
                                        disabled={!canUseLab || !!s.pending}
                                        onExport={branch => requestLab(currentTitle, branch)}
                                    />
                                )}
                            </>
                        }
                    />
                ) : (
                    <div className="shell-page">
                        <BackButton
                            onClick={() => navigate({ page: route.back })}
                        />
                        <p role="status">This title is no longer available.</p>
                    </div>
                );
            case "creator-reader":
                return currentTitle ? (
                    <CreatorPlay
                        key={JSON.stringify([currentTitle.id, route.branch])}
                        title={currentTitle}
                        branch={route.branch}
                        initialDraft={route.draft}
                        editAudience={route.audience}
                        opening={opening}
                        onOpenSession={(branch) =>
                            playTitle(currentTitle, route.back, branch)
                        }
                        onFork={(point, draft) =>
                            void newTitleSession(
                                currentTitle,
                                route.back,
                                point,
                                draft,
                            )
                        }
                        onSending={setCreatorSending}
                        onModelSettings={openSettings}
                        sessionNaming={
                            naming && (
                                <TimelineNameForm
                                    key={scopeKey(naming.scope)}
                                    save={naming}
                                    onRename={renameTimeline}
                                />
                            )
                        }
                        onLoadModel={() => void c.startReaderModel()}
                        onRefreshModel={() => c.refreshModel()}
                        onCancelModel={() => void c.cancelModel()}
                        modelCancelReady={s.modelCancelReady}
                        model={s.model}
                        modelBusy={s.modelBusy}
                    />
                ) : (
                    <div className="shell-page">
                        <p role="status">
                            This conversation is no longer available.
                        </p>
                    </div>
                );
            case "reader":
                if (adventure && selected)
                    return (
                        <LanternAdventurePanel
                            key={selected.id}
                            controller={c}
                            play={adventure}
                            onOpenTimeline={openTimelines}
                            onModelSettings={openSettings}
                            onNewStory={() => {
                                const back = route.back;
                                navigate(
                                    back.page === "lantern"
                                        ? back
                                        : { page: "lantern", back },
                                );
                            }}
                            fork={fork}
                        />
                    );
                return (
                    <div className="shell-page">
                        <h1>{lantern.title}</h1>
                        {s.visibleError ? (
                            <>
                                <p role="alert">Could not open this story.</p>
                                {selected && (
                                    <button
                                        type="button"
                                        onClick={() => void c.refresh()}
                                    >
                                        Retry opening story
                                    </button>
                                )}
                            </>
                        ) : (
                            <p role="status">
                                {selected
                                    ? "Opening story…"
                                    : "Choose a story in your library to continue."}
                            </p>
                        )}
                    </div>
                );
        }
    }

    const canUseLab = !opening && !creatorSending && !s.disposed;
    const requestLab = (fromArchive: boolean | CreatorTitle = false, exportBranch?: string) => {
        closeOverlay();
        if (lab) {
            if (fromArchive) {
                archive?.show();
                requestAnimationFrame(() =>
                    content.current
                        ?.querySelector(".archive-panel")
                        ?.scrollIntoView({ block: "start" }),
                );
            }
            return;
        }
        archiveIntent.current =
            typeof fromArchive === "object"
                ? {
                      title: fromArchive,
                      branch: exportBranch ?? (
                          route.page === "creator-reader" &&
                          route.id === fromArchive.id
                              ? route.branch
                              : fromArchive.scope.branch),
                  }
                : fromArchive;
        c.requestLab();
    };
    const archiveContext = archiveContextKey(selected, s.view, s.observer);

    async function openImportedSave(scope: Scope) {
        closeOverlay();
        if (needsReopen(scope.story)) return;
        if (!scope.story.startsWith("original-")) {
            await playNative({ page: "library" }, scope);
            return;
        }
        if (!startOpen()) return;
        try {
            await recoverMissingCreatorTitles([{ scope }]);
            const imported = creatorLibrary
                .get()
                .titles.find((title) => title.scope.story === scope.story);
            if (!imported) throw Error("TitleUnavailable");
            const branches = await readCreatorSessions(imported);
            setTimelineNames(readTimelineNames());
            const preferred = getPlayerPreference(
                importedEpisodePrefix + scope.story,
            );
            const resumeBranch = branches.find(
                ({ scope }) => scope.branch === preferred,
            )?.scope.branch;
            if (!resumeBranch && branches.length > 1) {
                setRoute({ page: "title", id: imported.id, back: "library" });
                return;
            }
            const branch = resumeBranch ?? scope.branch;
            await remember(
                authoredSessionRecentKey(imported, branch),
                imported,
                branch,
            );
            setRoute({
                page: "creator-reader",
                id: imported.id,
                branch,
                back: { page: "library" },
            });
        } catch {
            setRoute({ page: "library" });
            setFailure(
                "The save was imported. Open it from Library to continue.",
            );
        } finally {
            finishOpen();
        }
    }

    function openSaveArchives() {
        if (!archive?.matchesContext(archiveContext)) return;
        if (lab) requestLab(true);
        else {
            archive.show();
            setOverlay("save-archives");
        }
    }

    return (
        <div
            className={`shell app text-${s.textScale}${reader && !lab && !legacyReader ? " shell-reading" : ""}`}
        >
            {!(lab || legacyReader) && nativeNotice}
            {!(lab || legacyReader) && labNotice}
            <a className="skip" href="#shell-content">
                Skip to content
            </a>
            <aside className="shell-rail" aria-label="App navigation">
                <button
                    className="shell-brand"
                    type="button"
                    onClick={() => navigate({ page: "discover" })}
                >
                    <span aria-hidden="true">L</span>LocalLore
                </button>
                <nav className="shell-destinations" aria-label="Main">
                    {destinations.map(({ id, label }) => (
                        <button
                            key={id}
                            type="button"
                            onClick={() => navigate({ page: id })}
                            aria-current={
                                activeDestination === id ? "page" : undefined
                            }
                        >
                            <span
                                className={`shell-nav-mark shell-nav-${id}`}
                                aria-hidden="true"
                            />
                            {label}
                        </button>
                    ))}
                </nav>
                <div className="shell-rail-tools">
                    <button type="button" onClick={openSettings}>
                        <span
                            className="shell-nav-mark shell-nav-settings"
                            aria-hidden="true"
                        />
                        Settings
                    </button>
                    <button
                        type="button"
                        disabled={!canUseLab}
                        aria-current={lab ? "page" : undefined}
                        onClick={() => requestLab()}
                    >
                        <span
                            className="shell-nav-mark shell-nav-lab"
                            aria-hidden="true"
                        />
                        Story Lab
                    </button>
                </div>
            </aside>
            <div className="shell-main">
                <header
                    className={
                        reader && !lab
                            ? "shell-header shell-reader-header"
                            : "shell-header"
                    }
                >
                    {reader && !lab && "back" in route ? (
                        <BackButton
                            onClick={() => navigate(route.back)}
                            disabled={opening || creatorSending}
                            label={backLabel(route.back)}
                        />
                    ) : (
                        <button
                            className="shell-brand shell-mobile-brand"
                            type="button"
                            onClick={() => navigate({ page: "discover" })}
                        >
                            <span aria-hidden="true">L</span>LocalLore
                        </button>
                    )}
                    <div className="shell-header-tools">
                        {lab && (
                            <button
                                className="shell-text-button"
                                type="button"
                                onClick={() => c.setView("play")}
                            >
                                Return to play
                            </button>
                        )}
                        <button
                            className="shell-text-button shell-mobile-settings"
                            type="button"
                            onClick={openSettings}
                        >
                            Settings
                        </button>
                    </div>
                </header>
                <div
                    className="shell-content"
                    id="shell-content"
                    tabIndex={-1}
                    ref={content}
                >
                    {failure && (
                        <p className="shell-feedback" role="alert">
                            {failure}
                        </p>
                    )}
                    {opening && (
                        <p className="shell-feedback" role="status">
                            Opening…
                        </p>
                    )}
                    {s.starting && !opening && route.page === "discover" && (
                        <p className="shell-feedback" role="status">
                            Opening local library…
                        </p>
                    )}
                    {!s.starting &&
                        !s.workspace &&
                        !s.ephemeral &&
                        !reader &&
                        !lab && (
                            <div className="shell-feedback" role="alert">
                                The local library is unavailable.{" "}
                                <button
                                    type="button"
                                    onClick={() =>
                                        void c.start({ adventure: true })
                                    }
                                >
                                    Retry
                                </button>
                            </div>
                        )}
                    {lab && exportTitle && archive ? (
                        <AuthoredArchiveExport
                            key={JSON.stringify([exportTitle.title.id, exportTitle.branch])}
                            title={exportTitle.title}
                            branch={exportTitle.branch}
                            archive={archive}
                            controller={c}
                            context={archiveContext}
                        />
                    ) : lab || legacyReader ? (
                        workspace
                    ) : (
                        <>
                            {cleanup}
                            {browse()}
                        </>
                    )}
                </div>
            </div>
            {overlay === "settings" && (
                <ShellDialog title="Settings" onClose={closeOverlay}>
                    {failure && <p role="alert">{failure}</p>}
                    <Settings
                        controller={c}
                        state={s}
                        hasSession={
                            !!selected &&
                            route.page !== "creator-reader" &&
                            (reader ||
                                s.sessions.length >= 4 ||
                                items.some(
                                    ({ save }) =>
                                        save &&
                                        sameScope(save.scope, selected.scope),
                                ))
                        }
                        onCloseSession={() => void closeSession()}
                        onArchive={archive ? openSaveArchives : undefined}
                        save={naming}
                        onRename={renameTimeline}
                    />
                    <button
                        className="shell-text-button shell-mobile-brand"
                        type="button"
                        disabled={!canUseLab}
                        onClick={() => requestLab()}
                    >
                        Open Story Lab
                    </button>
                </ShellDialog>
            )}
            {overlay === "save-archives" && archive && !lab && (
                <SaveArchiveDialog archive={archive} onClose={closeOverlay}>
                    <ArchivePanel
                        archive={archive}
                        controller={c}
                        context={archiveContext}
                        allowed={!!s.workspace && !s.disposed}
                        onOpenImportedStory={(scope) =>
                            void openImportedSave(scope)
                        }
                        onOpenExistingStory={(story) => {
                            if (busy.current || creatorSending) return;
                            // Use local Continue ordering. The snapshot may
                            // designate a different branch or an older revision.
                            const item = library.items.find(({ title, save }) =>
                                (title ?? save).scope.story === story,
                            );
                            closeOverlay();
                            if (item) resume(item, { page: "library" });
                            else navigate({ page: "library" });
                        }}
                    />
                    <SaveArchiveExport
                        archive={archive}
                        hasSave={!!selectedSave || !!currentTitle}
                        disabled={!canUseLab || !!s.pending}
                        onExport={() => requestLab(currentTitle ?? true)}
                    />
                </SaveArchiveDialog>
            )}
            {overlay === "timelines" && (
                <ShellDialog title="Timelines" onClose={closeOverlay}>
                    {timeline && (
                        <PlayerTimelines
                            timeline={timeline}
                            context={timelineContext(c)}
                            names={timelineNames}
                        />
                    )}
                    {!timeline && <p>Saved timelines are unavailable.</p>}
                </ShellDialog>
            )}
        </div>
    );
}
