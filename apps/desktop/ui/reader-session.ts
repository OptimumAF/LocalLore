import { useLayoutEffect, useSyncExternalStore, type RefObject } from "react";
import type { Controller } from "./controller";
import { submitGoalTurn } from "./goal-turn-input";
import { sameScope, structural, type Intent, type PlayView } from "./model";
import {
    readerBookmarkKey,
    readReaderBookmark,
    type ReaderBookmark,
} from "./reader-bookmark";
import {
    readerDraftKey,
    readLocalDraft,
    writeLocalDraft,
    type DraftAttempt,
    type DraftMode,
    type DraftSelection,
    type DraftSlot,
    type DraftText,
} from "./reader-drafts";

type DraftKind = DraftMode | "goal";
type Drafts = { mode: DraftMode; text: DraftText };
type Attempt = {
    intent: Intent;
    revision: number;
    draft?: { kind: DraftKind; text: string };
    marker?: DraftAttempt;
};
type ReaderSession = {
    scroll: { top: number; nearLatest: boolean } | null;
    bookmarkKey: string;
    bookmark: ReaderBookmark | null;
    sourceReturn: number | null;
    sourceId?: string;
    attempt: Attempt | null;
    submitting: boolean;
    draftKey: string;
    draftAttempt?: DraftAttempt;
    draftSelection?: DraftSelection;
    drafts: Drafts;
    listeners: Set<() => void>;
};

const sessions = new WeakMap<Controller, Map<string, ReaderSession>>();

function draftSlot(play: PlayView, kind: DraftKind): DraftSlot {
    return kind === "dialogue"
        ? `dialogue:${play.player.self_state.location}`
        : kind;
}

export function readerScope(play: PlayView): string {
    return JSON.stringify([
        play.scope.story,
        play.scope.branch,
        play.player.observer,
    ]);
}

export function readerSession(
    controller: Controller,
    play: PlayView,
): ReaderSession {
    let entries = sessions.get(controller);
    if (!entries) {
        entries = new Map();
        sessions.set(controller, entries);
    }
    const scope = readerScope(play);
    let session = entries.get(scope);
    if (!session) {
        const bookmarkKey = readerBookmarkKey(play.scope, play.player.observer);
        const bookmark = readReaderBookmark(bookmarkKey, play.revision);
        const draftKey = readerDraftKey(play.scope, play.player.observer);
        const { text, mode, attempt, selection } = readLocalDraft(draftKey);
        const accepted =
            attempt &&
            play.receipts.some(
                ({ request }) =>
                    request.expected_revision === attempt.revision &&
                    sameScope(request.scope, play.scope) &&
                    structural(request.intent) === attempt.basis,
            );
        if (accepted) delete text[attempt.slot];
        session = {
            scroll: bookmark ? { top: bookmark.top, nearLatest: false } : null,
            bookmarkKey,
            bookmark,
            sourceReturn: null,
            attempt: null,
            submitting: false,
            draftKey,
            draftAttempt: accepted ? undefined : attempt,
            draftSelection:
                selection && text[selection.slot] ? selection : undefined,
            drafts: { mode: mode ?? "action", text },
            listeners: new Set(),
        };
        entries.set(scope, session);
        if (accepted) void saveDrafts(session);
    }
    return session;
}

function saveDrafts(session: ReaderSession) {
    return writeLocalDraft(session.draftKey, {
        ...session.drafts,
        attempt: session.draftAttempt,
        selection: session.draftSelection,
    }).catch(() => {});
}

function updateDrafts(session: ReaderSession, drafts: Drafts) {
    const slot = session.draftAttempt?.slot;
    if (slot && drafts.text[slot] !== session.drafts.text[slot])
        session.draftAttempt = undefined;
    const selectionSlot = session.draftSelection?.slot;
    if (
        selectionSlot &&
        drafts.text[selectionSlot] !== session.drafts.text[selectionSlot]
    )
        session.draftSelection = undefined;
    session.drafts = drafts;
    void saveDrafts(session);
    for (const notify of session.listeners) notify();
}

export function useReaderDrafts(controller: Controller, play: PlayView) {
    const session = readerSession(controller, play);
    const get = () => session.drafts;
    const { mode, text } = useSyncExternalStore(
        (notify) => {
            session.listeners.add(notify);
            return () => session.listeners.delete(notify);
        },
        get,
        get,
    );
    return {
        mode,
        text: {
            action: text.action,
            dialogue: text[draftSlot(play, "dialogue")],
            goal: text.goal,
        },
        setMode: (mode: DraftMode) =>
            updateDrafts(session, { ...session.drafts, mode }),
        setText: (kind: DraftKind, value: string | undefined) =>
            updateDrafts(session, {
                ...session.drafts,
                text: {
                    ...session.drafts.text,
                    [draftSlot(play, kind)]: value,
                },
            }),
    };
}

export function useReaderDraftSelection(
    controller: Controller,
    play: PlayView,
    mode: DraftMode,
    input: RefObject<HTMLTextAreaElement | null>,
) {
    const session = readerSession(controller, play);
    const slot = draftSlot(play, mode);
    useLayoutEffect(() => {
        const field = input.current;
        const selection = session.draftSelection;
        if (
            !field ||
            selection?.slot !== slot ||
            field.value !== session.drafts.text[slot]
        )
            return;
        field.setSelectionRange(
            selection.start,
            selection.end,
            selection.direction,
        );
        field.scrollTop = selection.scroll;
    }, [input, session, slot]);

    return (field: HTMLTextAreaElement) => {
        const text = session.drafts.text[slot];
        if (!text || field.value !== text) return;
        const selection: DraftSelection = {
            slot,
            start: field.selectionStart,
            end: field.selectionEnd,
            direction: field.selectionDirection ?? "none",
            scroll: Math.max(0, Math.round(field.scrollTop)),
        };
        if (structural(session.draftSelection) === structural(selection))
            return;
        session.draftSelection = selection;
        void saveDrafts(session);
    };
}

export function setReaderDraft(
    controller: Controller,
    play: PlayView,
    kind: DraftKind,
    text: string,
) {
    const session = readerSession(controller, play);
    updateDrafts(session, {
        mode: kind === "goal" ? session.drafts.mode : kind,
        text: { ...session.drafts.text, [draftSlot(play, kind)]: text },
    });
}

function clearAcceptedDraft(
    session: ReaderSession,
    play: PlayView,
    attempt: Attempt,
) {
    const { draft } = attempt;
    const slot = draft && draftSlot(play, draft.kind);
    const clearMarker =
        attempt.marker && session.draftAttempt === attempt.marker;
    if (clearMarker) session.draftAttempt = undefined;
    if (draft && slot && session.drafts.text[slot] === draft.text) {
        updateDrafts(session, {
            ...session.drafts,
            text: { ...session.drafts.text, [slot]: undefined },
        });
    } else if (clearMarker) void saveDrafts(session);
    if (session.attempt === attempt) session.attempt = null;
}

export async function submitReaderTurn(
    controller: Controller,
    play: PlayView,
    intent: Intent,
    draft?: Attempt["draft"],
): Promise<boolean> {
    const current = controller.get();
    if (
        current.pending ||
        current.starting ||
        current.visibleError === "TransportUnknown" ||
        !current.play ||
        !sameScope(current.play.scope, play.scope) ||
        current.play.revision !== play.revision
    )
        return false;
    const session = readerSession(controller, play);
    if (session.submitting) return false;
    const slot = draft && draftSlot(play, draft.kind);
    const marker =
        draft && slot && session.drafts.text[slot] === draft.text
            ? { slot, revision: play.revision, basis: structural(intent) }
            : undefined;
    const attempt = { intent, revision: play.revision, draft, marker };
    session.submitting = true;
    session.attempt = attempt;
    try {
        if (marker) {
            session.draftAttempt = marker;
            await saveDrafts(session);
        }
        const accepted = await submitGoalTurn(controller, play, intent);
        if (accepted) clearAcceptedDraft(session, play, attempt);
        else if (
            marker &&
            session.draftAttempt === marker &&
            controller.get().visibleError !== "TransportUnknown"
        ) {
            session.draftAttempt = undefined;
            void saveDrafts(session);
        }
        return accepted;
    } finally {
        session.submitting = false;
    }
}

export async function recoverReaderTurn(
    controller: Controller,
    play: PlayView,
) {
    const session = readerSession(controller, play);
    const { attempt } = session;
    await controller.recoverAdventure();
    const recovered = controller.get().play;
    if (!attempt || !recovered || !sameScope(recovered.scope, play.scope))
        return;
    const accepted = recovered.receipts.find(
        ({ request }) =>
            request.expected_revision === attempt.revision &&
            sameScope(request.scope, play.scope),
    );
    if (
        accepted &&
        structural(accepted.request.intent) === structural(attempt.intent)
    )
        clearAcceptedDraft(session, play, attempt);
}

export function retryReaderTurn(controller: Controller, play: PlayView) {
    const { attempt, drafts } = readerSession(controller, play);
    if (
        attempt?.revision === play.revision &&
        (!attempt.draft ||
            drafts.text[draftSlot(play, attempt.draft.kind)] ===
                attempt.draft.text)
    )
        return submitReaderTurn(
            controller,
            play,
            attempt.intent,
            attempt.draft,
        );
}
