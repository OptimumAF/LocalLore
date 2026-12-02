import {
    getPlayerPreferenceEdit,
    readerDraftPrefix,
    writePlayerPreference,
} from "./desktop-preferences";
import type { Scope } from "./model";

export type DraftSlot = "action" | "goal" | "reply" | `dialogue:${string}`;
export type DraftMode = "action" | "dialogue";
export type DraftText = Partial<Record<DraftSlot, string>>;
export type DraftAttempt = {
    slot: DraftSlot;
    revision: number;
    basis: string;
    resolved?: string;
};
export type DraftSelection = {
    slot: DraftSlot;
    start: number;
    end: number;
    direction: HTMLTextAreaElement["selectionDirection"];
    scroll: number;
};

type DraftRecord = {
    selection?: DraftSelection;
    text: DraftText;
    mode?: DraftMode;
    attempt?: DraftAttempt;
};

export function readerDraftKey(scope: Scope, observer: string): string {
    return (
        readerDraftPrefix +
        JSON.stringify([scope.story, scope.branch, observer])
    );
}

function isSlot(slot: unknown): slot is DraftSlot {
    return (
        typeof slot === "string" &&
        (slot === "action" ||
            slot === "goal" ||
            slot === "reply" ||
            (slot.startsWith("dialogue:") && slot.length > "dialogue:".length))
    );
}

export function readLocalDraft(key: string): DraftRecord {
    const fallback = { text: {} };
    const value = getPlayerPreferenceEdit(key).value;
    if (!value) return fallback;
    try {
        const record = JSON.parse(value);
        if (
            !record?.text ||
            typeof record.text !== "object" ||
            Array.isArray(record.text)
        )
            return fallback;
        const text = Object.fromEntries(
            Object.entries(record.text).filter(
                ([slot, draft]) =>
                    isSlot(slot) &&
                    typeof draft === "string" &&
                    draft.length > 0,
            ),
        ) as DraftText;
        const mode =
            record.mode === "dialogue" || record.mode === "action"
                ? record.mode
                : undefined;
        const pending = record.attempt;
        const attempt =
            pending &&
            isSlot(pending.slot) &&
            text[pending.slot] &&
            Number.isSafeInteger(pending.revision) &&
            pending.revision >= 0 &&
            typeof pending.basis === "string" &&
            pending.basis.length > 0
                ? {
                      slot: pending.slot,
                      revision: pending.revision,
                      basis: pending.basis,
                      resolved:
                          typeof pending.resolved === "string"
                              ? pending.resolved
                              : undefined,
                  }
                : undefined;
        const edit = record.selection;
        const selection: DraftSelection | undefined =
            edit &&
            isSlot(edit.slot) &&
            text[edit.slot] &&
            Number.isSafeInteger(edit.start) &&
            Number.isSafeInteger(edit.end) &&
            edit.start >= 0 &&
            edit.end >= edit.start &&
            edit.end <= text[edit.slot]!.length &&
            ["none", "forward", "backward"].includes(edit.direction) &&
            Number.isSafeInteger(edit.scroll) &&
            edit.scroll >= 0
                ? edit
                : undefined;
        return { text, mode, attempt, selection };
    } catch {
        return fallback;
    }
}

export function writeLocalDraft(
    key: string,
    record: DraftRecord,
): Promise<void> {
    const text = Object.fromEntries(
        Object.entries(record.text).filter(([, value]) => Boolean(value)),
    );
    const value =
        Object.keys(text).length || record.mode === "dialogue" || record.attempt
            ? JSON.stringify({ ...record, text })
            : null;
    return writePlayerPreference(key, value);
}
