import type { Scope } from "./model";

type Invoke = (
    command: string,
    args: Record<string, unknown>,
) => Promise<unknown>;
type PreferenceEdit = {
    value: string | null;
    status: "saving" | "saved" | "error";
};

export const archivedTitlePrefix = "locallore.creator.archived-title.v1:";
export const castArtworkPrefix = "locallore.creator.cast-art.v1:";
export const creatorStorageKey = "locallore.creator.v1";
export const modelOnLaunchKey = "locallore.model-on-launch.v1";
export const readingSizeKey = "locallore.reading-size.v1";
export const recentStorageKey = "locallore.recent-sessions.v1";
export const sessionPreviewsKey = "locallore.session-previews.v1";
export const globalNoteKey = "locallore.reader-notes.v1.global";
export const storyNotePrefix = "locallore.reader-notes.v1.story:";
export const titleNotePrefix = "locallore.reader-notes.v1.title:";
export const importedEpisodePrefix = "locallore.imported-episode.v1:";
export const timelineNamePrefix = "locallore.timeline-name.v1:";
export const responsePrefix = "locallore.reader.response.v1.";
export const authoredPersonaPrefix = "locallore.reader.persona.v1:";
export const readerDraftPrefix = "locallore.reader.draft.v1:";
export const readerBookmarkPrefix = "locallore.reader.bookmark.v1:";

export function replyLengthKey(scope: Scope) {
    return (
        responsePrefix +
        JSON.stringify(["reply-length", scope.story, scope.branch])
    );
}

export function personaKey(scope: Scope) {
    return authoredPersonaPrefix + JSON.stringify([scope.story, scope.branch]);
}

function playerKey(key: string) {
    return (
        key === creatorStorageKey ||
        key === modelOnLaunchKey ||
        key === readingSizeKey ||
        key === recentStorageKey ||
        key === sessionPreviewsKey ||
        key === globalNoteKey ||
        [
            castArtworkPrefix,
            storyNotePrefix,
            titleNotePrefix,
            timelineNamePrefix,
            importedEpisodePrefix,
            responsePrefix,
            authoredPersonaPrefix,
            readerDraftPrefix,
            readerBookmarkPrefix,
        ].some((prefix) => key.startsWith(prefix) && key.length > prefix.length)
    );
}

const saved = new Map<string, string>();
const edits = new Map<string, PreferenceEdit>();
const writes = new Map<string, Promise<void>>();
const listeners = new Set<() => void>();
const emptySaved: PreferenceEdit = { value: null, status: "saved" };
const emptyError: PreferenceEdit = { value: null, status: "error" };
let store: { invoke: Invoke; generation: number } | undefined;

function legacyPreferences(): Record<string, string> {
    const entries: [string, string][] = [];
    const utf8 = new TextEncoder();
    try {
        for (let index = 0; index < localStorage.length; index++) {
            const key = localStorage.key(index);
            if (!key || !playerKey(key) || utf8.encode(key).length > 512)
                continue;
            const value = localStorage.getItem(key);
            if (value !== null) entries.push([key, value]);
        }
    } catch {
        // Some WebView profiles no longer expose the old values.
    }
    return Object.fromEntries(entries);
}

function snapshot(value: unknown): Record<string, string> {
    if (!value || typeof value !== "object" || Array.isArray(value))
        throw Error("Player preferences could not be read.");
    const entries = Object.entries(value);
    if (entries.some(([, value]) => typeof value !== "string"))
        throw Error("Player preferences could not be read.");
    return Object.fromEntries(entries);
}

function versionedSnapshot(value: unknown) {
    const reply = value as { generation?: unknown; values?: unknown } | null;
    if (
        typeof reply?.generation !== "number" ||
        !Number.isInteger(reply.generation) ||
        reply.generation < 0 ||
        reply.generation > 0xffffffff
    )
        throw Error("Player preferences could not be read.");
    return { generation: reply.generation, values: snapshot(reply.values) };
}

export async function initializePlayerPreferences(invoke: Invoke) {
    const legacy = legacyPreferences();
    const hasLegacy = Object.keys(legacy).length > 0;
    let values = legacy;
    try {
        const current = versionedSnapshot(
            await invoke("player_preferences", {
                changes: null,
                seed: null,
                versioned: true,
            }),
        );
        values = current.values;
        if (hasLegacy) {
            const seeded = versionedSnapshot(
                await invoke("player_preferences", {
                    changes: null,
                    seed: legacy,
                    generation: current.generation,
                    versioned: true,
                }),
            );
            if (seeded.generation !== current.generation)
                throw Error("Player preferences changed during startup.");
            values = seeded.values;
        }
        store = { invoke, generation: current.generation };
    } catch {
        // A failed seed keeps the last native snapshot read-only. A missing
        // native snapshot keeps the existing read-only legacy fallback.
    }
    for (const [key, value] of Object.entries(values)) {
        saved.set(key, value);
        edits.set(key, { value, status: store ? "saved" : "error" });
    }
}

export async function refreshImportedResponses(story: string) {
    const previous = store;
    if (!previous) throw Error("Reopen LocalLore to load the imported story.");
    const { generation, values } = versionedSnapshot(
        await previous.invoke("player_preferences", {
            changes: null,
            seed: null,
            versioned: true,
        }),
    );
    if (store !== previous || generation !== previous.generation)
        throw Error("Reopen LocalLore to refresh the restored profile.");
    const prefixes = ["authored", "authored-model-v2"].map(
        (kind) =>
            responsePrefix + JSON.stringify([kind, story]).slice(0, -1) + ",",
    );
    const scoped = JSON.stringify([story]).slice(0, -1) + ",";
    prefixes.push(authoredPersonaPrefix + scoped, timelineNamePrefix + scoped);
    for (const [key, value] of Object.entries(values)) {
        if (
            !writes.has(key) &&
            (key === archivedTitlePrefix + story ||
                key === importedEpisodePrefix + story ||
                prefixes.some((prefix) => key.startsWith(prefix)))
        ) {
            saved.set(key, value);
            edits.set(key, { value, status: "saved" });
        }
    }
    for (const listener of listeners) listener();
}

// Match the native retirement guard's closed ownership formats. Never infer
// ownership from a story name appearing in another preference key or value.
function validId(value: unknown): value is string {
    return typeof value === "string" && value.length > 0 && value.length <= 64 &&
        !/[^a-zA-Z0-9_-]/.test(value);
}

function arrayValue(value: string): unknown[] | undefined {
    try {
        const parsed: unknown = JSON.parse(value);
        return Array.isArray(parsed) ? parsed : undefined;
    } catch {
        return undefined;
    }
}

function scopeOwner(scope: string, count = 2): string | undefined {
    const parts = arrayValue(scope);
    return parts?.length === count && parts.every(validId) ? parts[0] : undefined;
}

function directOwner(key: string): string | undefined {
    for (const prefix of [storyNotePrefix, importedEpisodePrefix]) {
        if (key.startsWith(prefix)) {
            const owner = key.slice(prefix.length);
            return validId(owner) ? owner : undefined;
        }
    }
    if (key.startsWith(authoredPersonaPrefix)) {
        const owner = key.slice(authoredPersonaPrefix.length);
        return validId(owner) ? owner : scopeOwner(owner);
    }
    if (key.startsWith(timelineNamePrefix)) return scopeOwner(key.slice(timelineNamePrefix.length));
    for (const prefix of [readerDraftPrefix, readerBookmarkPrefix]) {
        if (key.startsWith(prefix)) return scopeOwner(key.slice(prefix.length), 3);
    }
    if (!key.startsWith(responsePrefix)) return undefined;
    const parts = arrayValue(key.slice(responsePrefix.length));
    if (!parts) return undefined;
    if (parts.length === 3 && parts[0] === "reply-length" && parts.slice(1).every(validId)) {
        return parts[1] as string;
    }
    if (parts.length !== 7) return undefined;
    const [kind, , , , turn, before, after] = parts;
    if (
        typeof turn !== "string" ||
        !turn ||
        turn.includes("\0") ||
        new TextEncoder().encode(turn).length > 128 ||
        typeof before !== "number" ||
        typeof after !== "number" ||
        !Number.isSafeInteger(before) ||
        !Number.isSafeInteger(after) ||
        before < 0 ||
        before > after
    ) return undefined;
    if (typeof kind !== "string") return undefined;
    if (["authored", "authored-model-v2", "authored-interpretation-v1"].includes(kind)) {
        return parts.slice(1, 4).every(validId) ? parts[1] as string : undefined;
    }
    return parts.slice(0, 4).every(validId) ? parts[0] as string : undefined;
}

function aggregateOwner(key: string, row: unknown): string | undefined {
    if (key === recentStorageKey) {
        if (typeof row !== "string") return undefined;
        const prefix = ["native:", "authored:"].find((candidate) => row.startsWith(candidate));
        return prefix ? scopeOwner(row.slice(prefix.length)) : undefined;
    }
    return Array.isArray(row) && row.length === 2 && typeof row[0] === "string"
        ? scopeOwner(row[0])
        : undefined;
}

function recoverFailedEdit(
    key: string,
    edit: PreferenceEdit,
    story: string,
    authoritative?: string,
): PreferenceEdit | undefined {
    if (directOwner(key) === story) return undefined;
    if (key !== recentStorageKey && key !== sessionPreviewsKey) return edit;

    const attempted = edit.value === null ? [] : arrayValue(edit.value);
    const current = authoritative === undefined ? [] : arrayValue(authoritative);
    // Invalid whole-map values cannot be split into safe independent edits.
    if (!attempted || !current) return undefined;
    const other = (rows: unknown[]) => rows.filter((row) => aggregateOwner(key, row) !== story);
    const unrelated = other(attempted);
    const restoredRows = current.filter((row) => aggregateOwner(key, row) === story);
    if (unrelated.length === attempted.length && !restoredRows.length) return edit;
    if (JSON.stringify(unrelated) === JSON.stringify(other(current))) return undefined;
    // Keep the failed unrelated work, but never retry the removed story's
    // stale rows. Only the authoritative snapshot can supply its restored rows.
    return { value: JSON.stringify([...restoredRows, ...unrelated]), status: "error" };
}

export async function refreshRestoredReaderPreferences(story: string) {
    const previous = store;
    if (!previous) throw Error("Reopen LocalLore to load the restored story.");
    await Promise.allSettled([...writes.values()]);
    const current = versionedSnapshot(
        await previous.invoke("player_preferences", {
            changes: null,
            seed: null,
            versioned: true,
        }),
    );
    if (
        store !== previous ||
        writes.size ||
        current.generation !== previous.generation + 1
    )
        throw Error("Reopen LocalLore to load the restored story.");
    store = { invoke: previous.invoke, generation: current.generation };
    saved.clear();
    for (const [key, edit] of edits) {
        const retained = edit.status === "error"
            ? recoverFailedEdit(key, edit, story, current.values[key])
            : undefined;
        if (retained) edits.set(key, retained);
        else edits.delete(key);
    }
    for (const [key, value] of Object.entries(current.values)) {
        saved.set(key, value);
        if (!edits.has(key)) edits.set(key, { value, status: "saved" });
    }
    for (const listener of listeners) listener();
}

export function getPlayerPreference(key: string) {
    return saved.get(key);
}

export function getPlayerPreferenceGeneration() {
    return store?.generation ?? null;
}

export function playerPreferenceEntries() {
    return saved.entries();
}

export function getPlayerPreferenceEdit(key: string): PreferenceEdit {
    return edits.get(key) ?? (store ? emptySaved : emptyError);
}

export function subscribePlayerPreferences(listener: () => void) {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
}

function showEdit(key: string, edit: PreferenceEdit) {
    edits.set(key, edit);
    for (const listener of listeners) listener();
}

export function writePlayerPreference(key: string, value: string | null) {
    const edit: PreferenceEdit = { value, status: "saving" };
    // A delayed save retains the generation in which its edit was made.
    const owner = store;
    const update = async () => {
        if (!owner) throw Error("Player preferences could not be saved.");
        const reply = snapshot(
            await owner.invoke("player_preferences", {
                changes: { [key]: value },
                seed: null,
                generation: owner.generation,
            }),
        );
        if (value === null ? Object.hasOwn(reply, key) : reply[key] !== value)
            throw Error("Player preferences could not be saved.");
        if (value === null) saved.delete(key);
        else saved.set(key, value);
    };
    const before = writes.get(key);
    const result = before ? before.then(update, update) : update();
    writes.set(key, result);
    showEdit(key, edit);
    const finish = (status: "saved" | "error") => {
        if (writes.get(key) === result) {
            writes.delete(key);
            showEdit(key, { value, status });
        }
    };
    void result.then(
        () => finish("saved"),
        () => finish("error"),
    );
    return result;
}
