import {
    getPlayerPreferenceEdit,
    readerBookmarkPrefix,
    writePlayerPreference,
} from "./desktop-preferences";
import type { Scope } from "./model";

export type ReaderBookmark = {
    revision: number;
    top: number;
    anchor?: { id: string; offset: number };
};

export function readerBookmarkKey(scope: Scope, observer: string) {
    return (
        readerBookmarkPrefix +
        JSON.stringify([scope.story, scope.branch, observer])
    );
}

function validOffset(value: unknown): value is number {
    return (
        typeof value === "number" &&
        Number.isSafeInteger(value) &&
        Math.abs(value) <= 10_000_000
    );
}

export function readReaderBookmark(
    key: string,
    revision: number,
): ReaderBookmark | null {
    // A quick return from Library can precede the next preference write.
    // An explicit null means the reader has already jumped to the latest turn.
    const queued = pending.get(key);
    const value = queued?.revision === revision && queued.next !== undefined
        ? queued.next
        : getPlayerPreferenceEdit(key).value;
    if (!value) return null;
    try {
        const mark = JSON.parse(value);
        if (
            mark?.revision !== revision ||
            !validOffset(mark.top) ||
            mark.top < 0
        )
            return null;
        const anchor = mark.anchor;
        return {
            revision,
            top: mark.top,
            anchor:
                anchor &&
                typeof anchor.id === "string" &&
                /^reader-turn-\d{1,16}$/.test(anchor.id) &&
                validOffset(anchor.offset)
                    ? { id: anchor.id, offset: anchor.offset }
                    : undefined,
        };
    } catch {
        return null;
    }
}

export function restoreReaderBookmark(
    area: HTMLDivElement,
    bookmark: ReaderBookmark,
) {
    const anchor = bookmark.anchor;
    const node = anchor && document.getElementById(anchor.id);
    area.scrollTop =
        anchor && node && area.contains(node)
            ? area.scrollTop +
              node.getBoundingClientRect().top -
              area.getBoundingClientRect().top +
              anchor.offset
            : bookmark.top;
}

// Keep a short turn in context and let a longer response be read from its first line.
export function revealNewReaderReply(area: HTMLDivElement) {
    const reply = area.querySelector(
        ".reader-transcript > li:last-child .reader-turn-response",
    );
    if (reply) {
        area.scrollTop +=
            reply.getBoundingClientRect().top -
            area.getBoundingClientRect().top -
            12;
    } else {
        area.scrollTop = area.scrollHeight;
    }
}

type BookmarkWrite = { revision: number; next?: string | null };
const pending = new Map<string, BookmarkWrite>();
const writeIntervalMs = 180;

export function captureReadingPlace(
    area: HTMLDivElement,
    revision: number,
    top = Math.round(area.scrollTop),
): ReaderBookmark {
    const bookmark: ReaderBookmark = { revision, top };
    if (
        !area.isConnected ||
        !area.clientHeight ||
        Math.abs(area.scrollTop - top) >= 2
    )
        return bookmark;
    const viewport = area.getBoundingClientRect();
    for (const node of area.querySelectorAll(".reader-transcript > li[id]")) {
        const { top: nodeTop, bottom } = node.getBoundingClientRect();
        if (bottom <= viewport.top) continue;
        if (nodeTop < viewport.bottom) {
            const offset = Math.round(viewport.top - nodeTop);
            if (validOffset(offset)) bookmark.anchor = { id: node.id, offset };
        }
        break;
    }
    return bookmark;
}

export function rememberReaderBookmark(
    key: string,
    revision: number,
    area: HTMLDivElement,
    nearLatest: boolean,
) {
    const top = Math.max(0, Math.round(area.scrollTop));
    if (!validOffset(top)) return;
    // Capture the visible turn before navigation detaches the pane or a
    // resize reflows its lines. Only the preference write is deferred.
    const value = nearLatest ? null : JSON.stringify(captureReadingPlace(area, revision, top));
    const write = (current: string | null) => {
        if (getPlayerPreferenceEdit(key).value !== current)
            void writePlayerPreference(key, current).catch(() => {});
    };
    const scheduled = pending.get(key);
    if (scheduled) {
        if (scheduled.revision <= revision) {
            scheduled.revision = revision;
            scheduled.next = value;
        }
        return;
    }
    const scheduledWrite: BookmarkWrite = { revision };
    pending.set(key, scheduledWrite);
    const flush = () => {
        const next = scheduledWrite.next;
        if (next === undefined) {
            pending.delete(key);
            return;
        }
        scheduledWrite.next = undefined;
        write(next);
        setTimeout(flush, writeIntervalMs);
    };
    write(value);
    setTimeout(flush, writeIntervalMs);
}
