import type { EpisodeRecap } from "./episode-recaps";
import { creatorHost, type CreatorTitle } from "./creator-library";
import {
    getPlayerPreferenceEdit,
    playerPreferenceEntries,
    sessionPreviewsKey,
    timelineNamePrefix,
    writePlayerPreference,
} from "./desktop-preferences";
import {
    isAdventureStory,
    type SavedStory,
    type Scope,
    type State,
} from "./model";
import {
    decodeBranchCatalog,
    timelineId,
    type TimelineCatalog,
} from "./timeline-model";

export const lantern = {
    title: "Lantern Quay",
    image: "media/quay.webp",
    description:
        "The harbor beacon has gone dark. With the evening ferry due and fog closing in, the quay is counting on a light to guide it home.",
};

const world =
    "Lantern Quay is a working harbor framed by a lantern tower, a ferry pier, and Bellwake Isle. People here live by the tide, the watch, and the strength of their word.";

export const cast = [
    {
        id: "mira",
        name: "Mira",
        role: "Quayside contact",
        description:
            "Mira keeps track of who boards the evening ferry and who is still ashore.",
        persona:
            "Mira is practical, frank, and attentive to the cost of a favor. If the tide comes over the harbor wall, Mira wants to save the passenger ledger first. It tells her who boarded the evening ferry and who is still ashore.",
        opening:
            "Mira keeps a palm on the leather ledger as the water slaps against the steps. “If the tide comes over the wall, this goes up to the dry loft. I need to know who made it onto the ferry. What brings you down to the quay?”",
        world:
            world +
            " The ferry's passenger ledger lies on a bench at the harbor steps, and the stairs lead up to a dry loft above the quay.",
        portrait: "media/mira.webp",
    },
    {
        id: "sable",
        name: "Sable",
        role: "Tower keeper",
        description: "Sable stands the tower watch and tends the beacon.",
        persona:
            "Sable is a precise and patient beacon keeper. She takes the safety of the harbor and the keepers’ watch seriously.",
        opening:
            "Sable lowers the lamp by the tower door. ‘Come in out of the wind. What do you need?’",
        world,
        portrait: "media/sable.webp",
    },
    {
        id: "oren",
        name: "Oren",
        role: "Ferryman",
        description:
            "Oren knows where the ferry can run and what the water can hide.",
        persona:
            "Oren is a plain-spoken ferryman with practical knowledge of currents, safe landings, and the harbor’s light signals.",
        opening:
            "Oren sets a coil of rope beside the pier steps. ‘Have you come about a crossing?’",
        world,
        portrait: "media/oren.webp",
    },
    {
        id: "nell",
        name: "Nell",
        role: "Bellwake keeper",
        description:
            "Nell keeps watch over Bellwake Isle and its uncertain landing.",
        persona:
            "Nell keeps watch over Bellwake Isle. She explains practical things in terms of what a person can observe, and values care and steady practice.",
        opening:
            "Nell stops on the stone steps above the landing. ‘How was the water on the way in?’",
        world,
        portrait: "media/nell.webp",
    },
    {
        id: "rowan",
        name: "Rowan",
        role: "Traveler",
        description:
            "Rowan is the traveler whose choices shape the Lantern Quay story.",
        persona:
            "Rowan is a traveler new to Lantern Quay. Rowan asks questions and pays attention to how people keep their word.",
        opening:
            "Rowan makes room on the low stone wall by the water. ‘Have you been here long?’",
        world,
        portrait: "media/rowan.webp",
    },
];

export type CastMember = (typeof cast)[number];

export const lanternPlaces = [
    { title: "Lantern Quay", image: "media/quay.webp" },
    { title: "Ferry pier", image: "media/pier.webp" },
    { title: "Lantern tower", image: "media/tower.webp" },
    { title: "Bellwake Isle", image: "media/island.webp" },
];

export function scopeKey(scope: Scope) {
    return JSON.stringify([scope.story, scope.branch]);
}

export function authoredSessionRecentKey(title: CreatorTitle, branch: string) {
    return `authored:${scopeKey({ story: title.scope.story, branch })}`;
}

export function nativeSessionRecentKey(scope: Scope) {
    return `native:${scopeKey(scope)}`;
}

export function recentScope(key: string): Scope | undefined {
    const prefix = key.startsWith("authored:")
        ? "authored:"
        : key.startsWith("native:")
          ? "native:"
          : undefined;
    if (!prefix) return;
    try {
        const pair: unknown = JSON.parse(key.slice(prefix.length));
        if (
            Array.isArray(pair) &&
            pair.length === 2 &&
            timelineId(pair[0]) &&
            timelineId(pair[1])
        )
            return { story: pair[0], branch: pair[1] };
    } catch {
        // Ignore a malformed preference.
    }
}

export function authoredRecentBranch(key: string, title: CreatorTitle) {
    if (key === `title:${title.id}`) return title.scope.branch;
    const scope = recentScope(key);
    return scope?.story === title.scope.story ? scope.branch : undefined;
}

export type SessionPreview = {
    revision: number;
    playerState?: string;
    place?: string;
    exchange?: string;
};

function excerpt(value: unknown, length: number): string | undefined {
    if (typeof value !== "string") return;
    const words = value.replace(/\s+/g, " ").trim();
    if (!words) return;
    const characters = Array.from(words);
    return characters.length > length
        ? `${characters
              .slice(0, length - 1)
              .join("")
              .trimEnd()}…`
        : words;
}

export function readSessionPreviews(value: string | null) {
    const previews = new Map<string, SessionPreview>();
    try {
        const rows: unknown = JSON.parse(value ?? "[]");
        if (!Array.isArray(rows)) return previews;
        for (const row of rows.slice(0, 32)) {
            if (!Array.isArray(row) || row.length !== 2) continue;
            const [key, preview] = row;
            if (
                typeof key !== "string" ||
                !recentScope(`native:${key}`) ||
                !preview ||
                !Number.isSafeInteger(preview.revision) ||
                preview.revision < 0
            )
                continue;
            previews.set(key, {
                revision: preview.revision,
                place: excerpt(preview.place, 80),
                exchange: excerpt(preview.exchange, 112),
                playerState: excerpt(preview.playerState, 160),
            });
        }
    } catch {
        // The optional preview cache can always be rebuilt from play.
    }
    return previews;
}

export function rememberSessionPreview(scope: Scope, preview: SessionPreview) {
    const { value, status } = getPlayerPreferenceEdit(sessionPreviewsKey);
    const previews = readSessionPreviews(value);
    const key = scopeKey(scope);
    const previous = previews.get(key);
    const next = {
        revision: preview.revision,
        place: excerpt(preview.place, 80),
        exchange: excerpt(preview.exchange, 112),
        playerState: excerpt(preview.playerState, 160),
    };
    if (
        previous &&
        (previous.revision > next.revision ||
            (status !== "error" &&
                previous.revision === next.revision &&
                previous.place === next.place &&
                previous.exchange === next.exchange &&
                previous.playerState === next.playerState))
    )
        return;
    previews.delete(key);
    void writePlayerPreference(
        sessionPreviewsKey,
        JSON.stringify([[key, next], ...previews].slice(0, 32)),
    ).catch(() => {});
}

export async function readSessionCatalog(scope: Scope) {
    const catalog = decodeBranchCatalog(
        await creatorHost.call({ op: "branches", story: scope.story }),
        scope.story,
    );
    if (catalog.root_branch !== scope.branch) throw Error("Scope");
    return catalog;
}

export const timelineNameLimit = 64;

export function readTimelineNames(): ReadonlyMap<string, string> {
    const names = new Map<string, string>();
    for (const [key, name] of playerPreferenceEntries()) {
        if (
            key.startsWith(timelineNamePrefix) &&
            name &&
            name.length <= timelineNameLimit
        )
            names.set(key.slice(timelineNamePrefix.length), name);
    }
    return names;
}

export async function writeTimelineName(scope: Scope, value: string) {
    const name = value.trim().slice(0, timelineNameLimit);
    const key = timelineNamePrefix + scopeKey(scope);
    await writePlayerPreference(key, name || null);
    return name;
}

export function castConversation(
    member: CastMember,
    titles: readonly CreatorTitle[],
) {
    return titles.find((title) => title.id === `cast-${member.id}`);
}

type SavedScope = Pick<SavedStory, "scope" | "title" | "revision">;

export function nativeSaves(
    state: State,
    continuation: SavedScope | null,
    titles: readonly CreatorTitle[],
    names: ReadonlyMap<string, string>,
    catalogs: ReadonlyMap<string, TimelineCatalog>,
    previews: ReadonlyMap<string, SessionPreview>,
    recent: readonly string[],
) {
    const roots = state.workspace?.stories ?? [];
    const saved = new Map<string, SavedScope>();
    const authoredStories = new Set(titles.map(({ scope }) => scope.story));
    const remember = (story: SavedScope) => {
        if (authoredStories.has(story.scope.story)) return;
        const key = scopeKey(story.scope);
        if ((saved.get(key)?.revision ?? -1) <= story.revision)
            saved.set(key, story);
    };
    for (const root of roots) {
        const catalog = catalogs.get(root.scope.story);
        if (catalog) {
            for (const branch of catalog.branches) {
                if (!branch.retired)
                    remember({
                        scope: branch.scope,
                        title: root.title,
                        revision: branch.revision,
                    });
            }
        } else {
            remember(root);
        }
    }
    for (const key of recent) {
        if (!key.startsWith("native:")) continue;
        const scope = recentScope(key);
        if (!scope || catalogs.has(scope.story)) continue;
        const root = roots.find((entry) => entry.scope.story === scope.story);
        if (root && root.scope.branch !== scope.branch)
            remember({
                scope,
                title: root.title,
                revision: previews.get(scopeKey(scope))?.revision ?? 0,
            });
    }
    if (continuation) remember(continuation);
    for (const session of state.sessions) {
        const root = roots.find(
            ({ scope }) => scope.story === session.scope.story,
        );
        remember({
            scope: session.scope,
            title: root?.title ?? session.name,
            revision: session.revision,
        });
    }
    return [...saved.values()].map((story) => ({
        ...story,
        name: names.get(scopeKey(story.scope)),
        preview: previews.get(scopeKey(story.scope)),
        alternate: roots.some(
            ({ scope }) =>
                scope.story === story.scope.story &&
                scope.branch !== story.scope.branch,
        ),
    }));
}

export type NativeSave = ReturnType<typeof nativeSaves>[number];

export type LibraryItem =
    | { save: NativeSave; title?: never; recentKey: string }
    | {
          title: CreatorTitle;
          save?: never;
          recap?: EpisodeRecap;
          branch: string;
          recentKey: string;
          name?: string;
          preview?: SessionPreview;
          revision: number;
      };

function itemKeys(item: LibraryItem) {
    if (!item.title) return [item.recentKey];
    const { scope } = item.title;
    const keys = [
        item.recentKey,
        nativeSessionRecentKey({ story: scope.story, branch: item.branch }),
    ];
    if (item.branch === scope.branch) keys.push(`title:${item.title.id}`);
    return keys;
}

export function librarySessions(
    saves: readonly NativeSave[],
    titles: readonly CreatorTitle[],
    {
        catalogs,
        previews,
        names,
        recent,
        continuation,
        importedEpisodes = new Map<string, string>(),
    }: {
        catalogs: ReadonlyMap<string, TimelineCatalog>;
        previews: ReadonlyMap<string, SessionPreview>;
        names: ReadonlyMap<string, string>;
        recent: readonly string[];
        continuation: SavedScope | null;
        importedEpisodes?: ReadonlyMap<string, string>;
    },
) {
    const order = new Map(recent.map((key, index) => [key, index]));
    const position = (item: LibraryItem) =>
        Math.min(
            ...itemKeys(item).map((key) => order.get(key) ?? recent.length),
        );
    const continuationKey = continuation
        ? nativeSessionRecentKey(continuation.scope)
        : "";
    const items: LibraryItem[] = saves
        .map((save) => ({
            save,
            recentKey: nativeSessionRecentKey(save.scope),
        }))
        .filter(
            (item) =>
                !isAdventureStory(item.save.scope) ||
                item.save.revision > 0 ||
                item.save.name ||
                item.save.alternate ||
                position(item) < recent.length,
        );
    const preferred = new Map<string, string>();
    const pendingHints = new Set(importedEpisodes.keys());
    for (const title of titles) {
        const remembered = recent.flatMap(
            (key) => authoredRecentBranch(key, title) ?? [],
        );
        const catalog = catalogs.get(title.scope.story);
        const branches = catalog
            ? catalog.branches
                  .filter(({ retired }) => !retired)
                  .map(({ scope, revision }) => ({ scope, revision }))
            : [...new Set([title.scope.branch, ...remembered])].map(
                  (branch) => ({
                      scope: { story: title.scope.story, branch },
                      revision: 0,
                  }),
              );
        // The imported marker is a fallback for this adventure only. The
        // catalog must confirm a live branch, and later actual play wins.
        const hint = importedEpisodes.get(title.scope.story);
        if (catalog) {
            pendingHints.delete(title.scope.story);
            if (
                hint &&
                branches.some(({ scope }) => scope.branch === hint) &&
                !branches.some(({ scope }) => remembered.includes(scope.branch))
            ) {
                preferred.set(title.scope.story, hint);
            }
        }
        for (const row of branches) {
            const { scope } = row;
            const key = scopeKey(scope);
            const preview = previews.get(key);
            const name = names.get(key);
            const original = scope.branch === title.scope.branch;
            const revision = catalog
                ? row.revision
                : Math.max(
                      row.revision,
                      preview?.revision ?? 0,
                      original ? title.revision : 0,
                  );
            if (
                original &&
                !revision &&
                !name &&
                !remembered.includes(scope.branch) &&
                preferred.get(title.scope.story) !== scope.branch &&
                !title.id.startsWith("cast-")
            )
                continue;
            items.push({
                title,
                branch: scope.branch,
                name,
                preview,
                revision,
                recentKey: authoredSessionRecentKey(title, scope.branch),
            });
        }
    }
    items.sort(
        (left, right) =>
            position(left) - position(right) ||
            Number(right.recentKey === continuationKey) -
                Number(left.recentKey === continuationKey),
    );
    // Keep the story in its existing Library position and move only the
    // validated imported episode ahead of its own siblings.
    for (const [story, branch] of preferred) {
        const first = items.findIndex(
            (item) => item.title?.scope.story === story,
        );
        const selected = items.findIndex((item) =>
            item.title && item.title.scope.story === story && item.branch === branch,
        );
        if (first >= 0 && selected > first) {
            [items[first], items[selected]] = [items[selected], items[first]];
        }
    }
    // Before catalog/title recovery, keep named episodes available but avoid
    // offering an unverified original branch as the imported Continue target.
    const latest = items.find((item) =>
        position(item) < recent.length ||
        !pendingHints.has(item.title ? item.title.scope.story : item.save.scope.story),
    );
    return { items, latest };
}

export function defaultTimelineName({
    alternate,
}: {
    scope?: Scope;
    alternate: boolean;
}) {
    return alternate ? "Alternate timeline" : "Playthrough";
}

export function authoredSessionLabel(title: CreatorTitle, branch: string) {
    if (branch === title.scope.branch)
        return title.kind === "character"
            ? "Original conversation"
            : "Original playthrough";
    if (branch.startsWith("reply-")) return "Edited reply";
    if (branch.startsWith("continue-")) return "Continuation";
    return title.kind === "character" ? "Conversation" : "Playthrough";
}

export function sessionIdentity({
    name,
    preview,
    place,
    revision,
    fallback,
}: {
    name?: string;
    preview?: SessionPreview;
    place?: string;
    revision: number;
    fallback: string;
}) {
    const where = (preview?.revision === revision && preview.place) || place;
    const heading =
        name || where || (revision === 0 ? "At the opening" : fallback);
    const exchange =
        preview?.revision === revision ? preview.exchange : undefined;
    const context = [name && where, exchange ? `“${exchange}”` : undefined]
        .filter(Boolean)
        .join(" · ");
    return { heading, context, fallback };
}

export function nativeSessionIdentity(save: NativeSave) {
    const identity = sessionIdentity({
        ...save,
        place:
            save.revision === 0 && isAdventureStory(save.scope)
                ? "Harbor steps"
                : undefined,
        fallback: defaultTimelineName(save),
    });
    const state = save.preview?.revision === save.revision && save.preview.playerState;
    if (!state) return identity;
    const timeline = save.name || (save.alternate ? identity.fallback : undefined);
    const location = save.preview?.place;
    return {
        ...identity,
        heading: timeline && location ? `${timeline} · ${location}` : identity.heading,
        context: state,
    };
}
