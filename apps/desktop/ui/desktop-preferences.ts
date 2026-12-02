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
let store: Invoke | undefined;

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

export async function initializePlayerPreferences(invoke: Invoke) {
    const legacy = legacyPreferences();
    const hasLegacy = Object.keys(legacy).length > 0;
    let values: Record<string, string>;
    try {
        values = snapshot(
            await invoke("player_preferences", {
                changes: null,
                seed: hasLegacy ? legacy : null,
            }),
        );
        store = invoke;
    } catch {
        // Keep readable legacy data visible after a native failure. Do not write
        // a catalog assembled from a fallback snapshot over the native catalog.
        values = legacy;
    }
    for (const [key, value] of Object.entries(values)) {
        saved.set(key, value);
        edits.set(key, { value, status: store ? "saved" : "error" });
    }
}

export async function refreshImportedResponses(story: string) {
    if (!store) return;
    const values = snapshot(
        await store("player_preferences", { changes: null, seed: null }),
    );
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

export function getPlayerPreference(key: string) {
    return saved.get(key);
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
    const update = async () => {
        if (!store) throw Error("Player preferences could not be saved.");
        const reply = snapshot(
            await store("player_preferences", {
                changes: { [key]: value },
                seed: null,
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
