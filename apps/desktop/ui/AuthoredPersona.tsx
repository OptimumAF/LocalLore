import { useId, useState, useSyncExternalStore } from "react";
import { chooseCreatorPortrait, readCreatorPortrait } from "./creator-portrait";
import { CreatorPortraitPicker } from "./CreatorPortraitPicker";
import {
    authoredPersonaPrefix,
    personaKey,
    playerPreferenceEntries,
    getPlayerPreference,
    subscribePlayerPreferences,
    writePlayerPreference,
} from "./desktop-preferences";
import type { Scope } from "./model";
import { ReaderPortrait } from "./ReaderTranscript";

export type Persona = {
    name?: string;
    portrait?: string;
    appearance?: string;
};

const nameLimit = 40;
const appearanceLimit = 140;
const portraitSource =
    /^(?:data:image\/webp;base64,[a-zA-Z0-9+/]+=*|\/?media\/[a-z0-9_-]+\.webp)$/;

export function useAuthoredPersona(scope: Scope): Persona {
    const saved = useSyncExternalStore(
        subscribePlayerPreferences,
        () =>
            getPlayerPreference(personaKey(scope)) ??
            getPlayerPreference(authoredPersonaPrefix + scope.story),
    );
    return parsePersona(saved);
}

function parsePersona(saved?: string): Persona {
    if (saved) {
        try {
            const value = JSON.parse(saved) as Persona;
            return {
                name:
                    typeof value.name === "string" &&
                    value.name.length <= nameLimit
                        ? value.name
                        : undefined,
                appearance:
                    typeof value.appearance === "string" &&
                    value.appearance.length <= appearanceLimit
                        ? value.appearance
                        : undefined,
                portrait:
                    typeof value.portrait === "string" &&
                    value.portrait.length <= 240_000 &&
                    portraitSource.test(value.portrait)
                        ? value.portrait
                        : undefined,
            };
        } catch {
            // Preserve the accepted player identity when an appearance is unreadable.
        }
    }
    return {};
}

function recentPersonas() {
    const choices = new Map<string, Persona>();
    for (const [key, raw] of playerPreferenceEntries()) {
        if (!key.startsWith(authoredPersonaPrefix)) continue;
        const persona = parsePersona(raw);
        if (persona.name || persona.portrait || persona.appearance) {
            const identity = JSON.stringify(persona);
            choices.delete(identity);
            choices.set(identity, persona);
        }
    }
    return [...choices.values()].reverse();
}

export function EpisodePersonaPicker({
    value,
    onChange,
    disabled,
}: {
    value: Persona;
    onChange: (value: Persona) => void;
    disabled: boolean;
}) {
    const [expanded, setExpanded] = useState(false);
    const [choices] = useState(recentPersonas);
    const [error, setError] = useState("");
    const [choosing, setChoosing] = useState(false);
    const id = useId();
    async function pick(file?: File) {
        setChoosing(true);
        setError("");
        try {
            const image = file
                ? await readCreatorPortrait(file)
                : await chooseCreatorPortrait();
            if (image) onChange({ ...value, portrait: image });
        } catch {
            setError("This portrait could not be opened.");
        } finally {
            setChoosing(false);
        }
    }
    return (
        <div className="episode-persona">
            <button
                type="button"
                className="episode-persona-toggle"
                disabled={disabled}
                aria-expanded={expanded}
                aria-controls={id}
                onClick={() => setExpanded(!expanded)}
            >
                <ReaderPortrait
                    speaker={value.name || "You"}
                    portraitSrc={value.portrait ?? null}
                />
                <span>
                    <small>Play as</small>
                    <strong>{value.name || "You"}</strong>
                </span>
                <span aria-hidden="true">{expanded ? "−" : "⌄"}</span>
            </button>
            {expanded && (
                <fieldset
                    id={id}
                    className="episode-persona-editor"
                    disabled={disabled || choosing}
                >
                    <legend className="sr-only">
                        Player profile for the new episode
                    </legend>
                    {choices.length > 0 && (
                        <label>
                            Saved profiles
                            <select
                                value={choices.findIndex(
                                    (persona) =>
                                        JSON.stringify(persona) ===
                                        JSON.stringify(value),
                                )}
                                onChange={(event) =>
                                    onChange(
                                        choices[
                                            Number(event.currentTarget.value)
                                        ] ?? {},
                                    )
                                }
                            >
                                <option value={-1}>Custom profile</option>
                                {choices.map((persona, index) => (
                                    <option key={index} value={index}>
                                        {persona.name ||
                                            persona.appearance ||
                                            "Portrait only"}
                                    </option>
                                ))}
                            </select>
                        </label>
                    )}
                    <label>
                        Display name
                        <input
                            maxLength={nameLimit}
                            placeholder="You"
                            value={value.name ?? ""}
                            onChange={(event) =>
                                onChange({
                                    ...value,
                                    name: event.currentTarget.value,
                                })
                            }
                        />
                    </label>
                    <label>
                        Appearance
                        <input
                            maxLength={appearanceLimit}
                            placeholder="Copper curls, ink on my cuffs"
                            value={value.appearance ?? ""}
                            onChange={(event) =>
                                onChange({
                                    ...value,
                                    appearance: event.currentTarget.value,
                                })
                            }
                        />
                    </label>
                    <CreatorPortraitPicker
                        portrait={value.portrait}
                        onPick={(file) => void pick(file)}
                        onChange={(portrait) =>
                            onChange({ ...value, portrait })
                        }
                    />
                    {error && <p role="alert">{error}</p>}
                </fieldset>
            )}
        </div>
    );
}

export async function saveEpisodePersona(scope: Scope, persona: Persona) {
    await writePlayerPreference(
        personaKey(scope),
        JSON.stringify({
            name: persona.name?.trim() || undefined,
            appearance: persona.appearance?.trim() || undefined,
            portrait: persona.portrait,
        }),
    );
}

export function AuthoredPersonaEditor({
    scope,
    acceptedName,
    persona,
}: {
    scope: Scope;
    acceptedName: string;
    persona: Persona;
}) {
    const id = useId();
    const [name, setName] = useState(persona.name ?? "");
    const [appearance, setAppearance] = useState(persona.appearance ?? "");
    const [portrait, setPortrait] = useState(persona.portrait);
    const [saving, setSaving] = useState(false);
    const [choosing, setChoosing] = useState(false);
    const [message, setMessage] = useState("");
    const [error, setError] = useState("");
    const displayName = name.trim();
    const changed =
        displayName !== (persona.name ?? "") ||
        portrait !== persona.portrait ||
        appearance.trim() !== (persona.appearance ?? "");

    async function pick(file?: File) {
        setError("");
        setMessage("");
        setChoosing(true);
        try {
            const image = file
                ? await readCreatorPortrait(file)
                : await chooseCreatorPortrait();
            if (image) setPortrait(image);
        } catch (failure) {
            setError(
                failure instanceof Error
                    ? failure.message
                    : "The portrait could not be opened.",
            );
        } finally {
            setChoosing(false);
        }
    }

    async function save() {
        setSaving(true);
        setError("");
        try {
            await writePlayerPreference(
                personaKey(scope),
                JSON.stringify({
                    name: displayName || undefined,
                    portrait,
                    appearance: appearance.trim() || undefined,
                }),
            );
            setMessage("Profile saved.");
        } catch {
            setError("The player profile could not be saved on this device.");
        } finally {
            setSaving(false);
        }
    }

    return (
        <form
            className="authored-profile"
            onSubmit={(event) => {
                event.preventDefault();
                if (changed && !saving && !choosing) void save();
            }}
        >
            <div className="sheet-person">
                <ReaderPortrait
                    speaker={displayName || acceptedName}
                    portraitSrc={portrait ?? null}
                />
                <div className="authored-profile-name">
                    <label htmlFor={id}>Display name</label>
                    <input
                        id={id}
                        value={name}
                        placeholder={acceptedName}
                        maxLength={nameLimit}
                        onChange={(event) => {
                            setName(event.currentTarget.value);
                            setMessage("");
                        }}
                    />
                </div>
            </div>
            <div className="authored-profile-name">
                <label htmlFor={id + "-appearance"}>Appearance</label>
                <input
                    id={id + "-appearance"}
                    value={appearance}
                    maxLength={appearanceLimit}
                    aria-describedby={id + "-appearance-help"}
                    placeholder="Copper curls, ink on my cuffs"
                    onChange={(event) => {
                        setAppearance(event.currentTarget.value);
                        setMessage("");
                    }}
                />
                <small id={id + "-appearance-help"} className="sheet-dim">
                    Ask a character how you look to bring your description into
                    the conversation.
                </small>
            </div>
            <fieldset disabled={choosing}>
                <CreatorPortraitPicker
                    portrait={portrait}
                    onPick={(file) => void pick(file)}
                    onChange={(image) => {
                        setPortrait(image);
                        setMessage("");
                    }}
                />
            </fieldset>
            <div className="sheet-actions">
                <button type="submit" disabled={!changed || saving || choosing}>
                    Save profile
                </button>
                {message && <span role="status">{message}</span>}
            </div>
            {error && <p role="alert">{error}</p>}
        </form>
    );
}
