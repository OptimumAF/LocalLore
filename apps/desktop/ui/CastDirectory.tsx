import { useId, useLayoutEffect, useRef, useState } from "react";
import type {
    CastDirectoryEntry,
    CreatorDraft,
    CreatorSupportingCharacter,
} from "./creator-library";

type Cast = Pick<
    CreatorDraft,
    | "characterName"
    | "persona"
    | "place"
    | "portrait"
    | "supportingCharacter"
    | "castDirectory"
> & {
    ensemble?: CreatorSupportingCharacter[];
};

export function sceneCast(title: Cast) {
    const lead = {
        name: title.characterName,
        portrait: title.portrait,
        place: title.place,
        persona: title.persona,
    };
    return [
        lead,
        ...(title.supportingCharacter ? [title.supportingCharacter] : []),
        ...(title.ensemble ?? []),
    ];
}

export function CastDirectory({ title, currentPlace, speakers }: {
    title: Cast;
    currentPlace?: string;
    speakers?: readonly {name: string; portrait?: string; place: string}[];
}) {
    const [query, setQuery] = useState("");
    const [profile, setProfile] = useState<
        (CastDirectoryEntry & { place?: string }) | null
    >(null);
    const dialog = useRef<HTMLDialogElement>(null);
    const opener = useRef<HTMLButtonElement | null>(null);
    const heading = useId();
    useLayoutEffect(() => {
        if (profile) dialog.current?.showModal();
    }, [profile]);
    const words = query.trim().toLocaleLowerCase().split(/\s+/u);
    const profiles = sceneCast(title);
    const present = speakers?.map(person => ({
        ...person,
        persona: profiles.find(profile => profile.name === person.name)?.persona ?? "",
    })) ?? profiles;
    const scenes = new Map<string, CastDirectoryEntry[]>();
    for (const member of present) {
        const group = scenes.get(member.place) ?? [];
        group.push({
            name: member.name,
            portrait: member.portrait,
            role: member.place,
        });
        scenes.set(member.place, group);
    }
    const groups = [
        ...Array.from(scenes, ([label, members]) => ({
            label,
            members,
            scene: true,
        })),
        {
            label: "Profiles only",
            members: title.castDirectory ?? [],
            scene: false,
        },
    ]
        .map((group) => ({
            ...group,
            members: group.members.filter(({ name, role }) =>
                words.every((word) =>
                    (name + " " + role).toLocaleLowerCase().includes(word),
                ),
            ),
        }))
        .filter((group) => group.members.length > 0);
    return (
        <div className="cast-directory">
            {present.length + (title.castDirectory?.length ?? 0) > 6 && (
                <label>
                    Find in cast
                    <input
                        type="search"
                        value={query}
                        onChange={(event) =>
                            setQuery(event.currentTarget.value)
                        }
                        placeholder="Name, place or role"
                    />
                </label>
            )}
            {groups.length ? (
                groups.map(({ label, members, scene }) => (
                    <div className="cast-directory-group" key={label + scene}>
                        <h3>{label}</h3>
                        <p className="cast-availability">
                            {scene
                                ? currentPlace === label
                                    ? "Here now · choose a speaker and listeners in the reader."
                                    : `Visit ${label} to speak with these people.`
                                : "Illustrated cast members outside the speaking cast. Open a portrait to read their profile."}
                        </p>
                        <ul>
                            {members.map(({ name, role, portrait }) => (
                                <li key={name}>
                                    <button
                                        type="button"
                                        className="cast-profile-button"
                                        aria-label={`Open ${name} profile`}
                                        aria-haspopup="dialog"
                                        onClick={(event) => {
                                            opener.current =
                                                event.currentTarget;
                                            const speaker =
                                                scene &&
                                                present.find(
                                                    (member) =>
                                                        member.name === name,
                                                );
                                            setProfile({
                                                name,
                                                portrait,
                                                role: speaker
                                                    ? speaker.persona
                                                    : role,
                                                place: speaker
                                                    ? speaker.place
                                                    : undefined,
                                            });
                                        }}
                                    >
                                        {portrait ? (
                                            <img
                                                src={portrait}
                                                alt=""
                                                loading="lazy"
                                            />
                                        ) : (
                                            <span
                                                className="cast-monogram"
                                                aria-hidden="true"
                                            >
                                                {Array.from(name)[0]}
                                            </span>
                                        )}
                                        <div>
                                            <strong>{name}</strong>
                                            {!scene && <p>{role}</p>}
                                        </div>
                                    </button>
                                </li>
                            ))}
                        </ul>
                    </div>
                ))
            ) : (
                <p>No cast members match your search.</p>
            )}
            {profile && (
                <dialog
                    ref={dialog}
                    className="cast-public-profile"
                    aria-labelledby={heading}
                    closedby="any"
                    onClose={() => {
                        setProfile(null);
                        opener.current?.focus({ preventScroll: true });
                    }}
                >
                    {profile.portrait && <img src={profile.portrait} alt="" />}
                    <div>
                        <small>
                            {profile.place
                                ? profile.place === currentPlace
                                    ? "Here now · can speak or listen"
                                    : `Speaks at ${profile.place}`
                                : "Profile only · cannot speak or hear turns"}
                        </small>
                        <h2 id={heading}>{profile.name}</h2>
                        <p>{profile.role}</p>
                        <button
                            type="button"
                            className="shell-secondary"
                            onClick={() => dialog.current?.close()}
                        >
                            Back to cast
                        </button>
                    </div>
                </dialog>
            )}
        </div>
    );
}
