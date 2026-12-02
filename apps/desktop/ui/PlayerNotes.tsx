import { useSyncExternalStore } from "react";
import {
    subscribePlayerPreferences,
    titleNotePrefix,
} from "./desktop-preferences";
import { noteKey, noteLimit, readNote, saveNote } from "./reader-memory";

function Note({
    id,
    label,
    scope,
    storageKey,
}: {
    id: string;
    label: string;
    scope: string;
    storageKey: string;
}) {
    const note = useSyncExternalStore(subscribePlayerPreferences, () =>
        readNote(storageKey),
    );
    const text = note.value ?? "";
    return (
        <div className="sheet-note">
            <label htmlFor={id}>{label}</label>
            <p id={`${id}-scope`} className="sheet-dim">
                {scope}
            </p>
            <textarea
                id={id}
                aria-describedby={`${id}-scope ${id}-count`}
                maxLength={noteLimit}
                rows={5}
                value={text}
                onChange={(event) => {
                    void saveNote(storageKey, event.currentTarget.value).catch(
                        () => {},
                    );
                }}
            />
            <div className="sheet-note-footer">
                <span id={`${id}-count`} className="sheet-dim">
                    {text.length.toLocaleString()} /{" "}
                    {noteLimit.toLocaleString()}
                </span>
                <span
                    role="status"
                    className={
                        note.status === "error" ? "sheet-error" : "sheet-dim"
                    }
                >
                    {note.status === "saved"
                        ? "Saved on this device"
                        : note.status === "saving"
                          ? "Saving on this device…"
                          : "Unable to save on this device"}
                </span>
            </div>
        </div>
    );
}

export function PlayerNotes({
    storyId,
    sharedTitle,
}: {
    storyId: string;
    sharedTitle?: { id: string; name: string };
}) {
    return (
        <section className="sheet-section sheet-notes">
            <h3>Personal notes</h3>
            {sharedTitle && (
                <Note
                    id={`title-notes-${storyId}`}
                    label="Title notes"
                    scope={`Shared across all playthroughs of ${sharedTitle.name} on this device.`}
                    storageKey={titleNotePrefix + sharedTitle.id}
                />
            )}
            <Note
                key={storyId}
                id={`story-notes-${storyId}`}
                label={sharedTitle ? "Playthrough notes" : "Title notes"}
                scope={
                    sharedTitle
                        ? "Shared across alternate timelines of this playthrough."
                        : "Shared across saved sessions of this title on this device."
                }
                storageKey={noteKey(storyId)}
            />
            <Note
                id={`global-notes-${storyId}`}
                label="Global notes"
                scope="Available across all stories on this device."
                storageKey={noteKey()}
            />
        </section>
    );
}
