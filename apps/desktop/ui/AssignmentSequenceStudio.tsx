import { useEffect, useRef, useState } from "react";
import {
    appendCreatorAssignment,
    syncCreatorAssignment,
    type CreatorTitle,
} from "./creator-library";
import {
    castRoles,
    type CreatorRole,
    type LaterAssignmentRule,
} from "./creator-rules";

export function AssignmentError({ message }: { message: string }) {
    const alert = useRef<HTMLParagraphElement>(null);
    useEffect(() => {
        if (document.activeElement === document.body) {
            alert.current?.focus({ preventScroll: true });
        }
        alert.current?.scrollIntoView({ block: "nearest" });
    }, [message]);
    return (
        <p ref={alert} role="alert" tabIndex={-1}>
            {message}
        </p>
    );
}

const facts = [
    ["problem", "Problem", "What needs a decision here?"],
    [
        "evidence",
        "Available evidence",
        "What can the people here actually establish?",
    ],
    [
        "limit",
        "Uncertainty",
        "Which important question does this evidence leave open?",
    ],
    [
        "released_consequence",
        "If the previous crew released it",
        "What reaches this crew, or what can they do, after release?",
    ],
    [
        "held_consequence",
        "If the previous crew held it",
        "How do this crew’s resources, terms, or options change after a hold?",
    ],
] as const;

export function AssignmentSequenceStudio({
    title,
    onBack,
}: {
    title: CreatorTitle;
    onBack: () => void;
}) {
    const [current, setCurrent] = useState(title);
    const [busy, setBusy] = useState(true);
    const [error, setError] = useState("");
    const [draft, setDraft] = useState<LaterAssignmentRule | null>(null);
    const [published, setPublished] = useState("");
    const people = [
        { name: current.characterName, place: current.place },
        ...(current.supportingCharacter ? [current.supportingCharacter] : []),
        ...(current.ensemble ?? []),
    ].map((person, index) => ({
        name: person.name,
        place: person.place,
        role: castRoles[index],
    }));
    const places = [...new Set(people.map((person) => person.place))];
    const series = current.creator_rules?.later_assignments ?? [];
    const first = current.creator_rules!.follow_on!;
    const nameFor = (role: CreatorRole) =>
        people.find((person) => person.role === role)?.name ?? role;

    useEffect(() => {
        let active = true;
        void syncCreatorAssignment(title)
            .then((saved) => {
                if (active) setCurrent(saved);
            })
            .catch(() => {
                if (active)
                    setError(
                        "Could not read the published assignments. Reopen this title to try again.",
                    );
            })
            .finally(() => {
                if (active) setBusy(false);
            });
        return () => {
            active = false;
        };
    }, [title]);

    function begin() {
        const person = people[0];
        setPublished("");
        setError("");
        setDraft({
            name: "",
            place: person.place,
            crew: [person.role],
            authority: person.role,
            problem: "",
            evidence: "",
            limit: "",
            released_consequence: "",
            held_consequence: "",
            xp: 5,
        });
    }

    async function publish() {
        if (!draft) return;
        setBusy(true);
        setError("");
        try {
            await appendCreatorAssignment(current, draft);
            const updated = await syncCreatorAssignment(current);
            setCurrent(updated);
            setPublished(draft.name);
            setDraft(null);
        } catch (cause) {
            const message =
                cause instanceof Error ? cause.message : String(cause);
            setError(
                message === "BackupRequired"
                    ? "The private backup could not be verified. Check free space and write access in your save folder, then retry. Your current campaign is unchanged."
                    : message === "DuplicateStory"
                    ? "The sequence changed in another editor. Reopen the title to see the published assignments."
                    : message === "Integrity"
                      ? "A saved branch could not be replayed with this assignment."
                      : message === "InvalidSeed"
                        ? "Check that the crew and authority are at the assignment location and shorten the text if needed."
                        : message,
            );
        } finally {
            setBusy(false);
        }
    }

    return (
        <section
            className="shell-page shell-creator-page creator-screen"
            aria-label="Creator Studio"
        >
            <button
                type="button"
                className="shell-secondary"
                disabled={busy}
                onClick={onBack}
            >
                Back to title details
            </button>
            <p>Publishing adds this assignment to existing timelines. LocalLore first saves a private copy under <strong>Assignment backups</strong> in your save folder. You can import it into another library.</p>
            <h1>Assignments</h1>
            <p>{current.title}</p>
            <div className="creator-panel creator-fields">
                <details>
                    <summary>{first.name}</summary>
                    <p>{first.problem}</p>
                    <p>
                        {nameFor(first.keeper)} · {first.place} · {first.object}
                    </p>
                    <p>
                        {first.evidence} {first.limit}
                    </p>
                    <p>{first.independent_result}</p>
                    <p>{first.supervised_result}</p>
                </details>
                {series.map((job) => (
                    <details key={job.name}>
                        <summary>{job.name}</summary>
                        <p>{job.problem}</p>
                        <p>
                            {job.place} · {job.crew.map(nameFor).join(", ")}
                        </p>
                        <p>Decision belongs to {nameFor(job.authority)}.</p>
                        <p>
                            {job.evidence} {job.limit}
                        </p>
                        <p>After release · {job.released_consequence}</p>
                        <p>After a hold · {job.held_consequence}</p>
                        <p>{job.xp} XP</p>
                    </details>
                ))}
            </div>
            {published && (
                <p role="status">
                    {published} is published in this title’s existing and new
                    episodes.
                </p>
            )}
            {!draft && series.length < 8 && (
                <button
                    className="creator-primary"
                    disabled={busy}
                    onClick={begin}
                >
                    Add next assignment
                </button>
            )}
            {draft && (
                <form
                    className="creator-form"
                    onSubmit={(e) => {
                        e.preventDefault();
                        void publish();
                    }}
                >
                    <fieldset className="creator-fields" disabled={busy}>
                        <legend>
                            After {series.at(-1)?.name ?? first.name}
                        </legend>
                        <label>
                            Assignment name
                            <input
                                required
                                maxLength={60}
                                value={draft.name}
                                onChange={(e) =>
                                    setDraft({ ...draft, name: e.target.value })
                                }
                            />
                        </label>
                        <label>
                            Assignment location
                            <select
                                value={draft.place}
                                onChange={(e) => {
                                    const place = e.target.value;
                                    const authority = people.find(
                                        (person) => person.place === place,
                                    )!.role;
                                    setDraft({
                                        ...draft,
                                        place,
                                        authority,
                                        crew: [authority],
                                    });
                                }}
                            >
                                {places.map((place) => (
                                    <option key={place}>{place}</option>
                                ))}
                            </select>
                        </label>
                        <label>
                            Deciding authority
                            <select
                                value={draft.authority}
                                onChange={(e) => {
                                    const authority = e.target
                                        .value as CreatorRole;
                                    setDraft({
                                        ...draft,
                                        authority,
                                        crew: [
                                            ...new Set([
                                                ...draft.crew,
                                                authority,
                                            ]),
                                        ],
                                    });
                                }}
                            >
                                {people
                                    .filter(
                                        (person) =>
                                            person.place === draft.place,
                                    )
                                    .map((person) => (
                                        <option
                                            key={person.role}
                                            value={person.role}
                                        >
                                            {person.name}
                                        </option>
                                    ))}
                            </select>
                        </label>
                        <fieldset>
                            <legend>Crew at {draft.place}</legend>
                            {people
                                .filter(
                                    (person) => person.place === draft.place,
                                )
                                .map((person) => (
                                    <label
                                        key={person.role}
                                        className="assignment-crew-choice"
                                    >
                                        <input
                                            type="checkbox"
                                            checked={draft.crew.includes(
                                                person.role,
                                            )}
                                            disabled={
                                                person.role === draft.authority
                                            }
                                            onChange={(e) =>
                                                setDraft({
                                                    ...draft,
                                                    crew: e.target.checked
                                                        ? [
                                                              ...draft.crew,
                                                              person.role,
                                                          ]
                                                        : draft.crew.filter(
                                                              (role) =>
                                                                  role !==
                                                                  person.role,
                                                          ),
                                                })
                                            }
                                        />
                                        {person.name}
                                    </label>
                                ))}
                        </fieldset>
                        {facts.map(([key, label, hint]) => (
                            <label key={key}>
                                {label}
                                <textarea
                                    required
                                    rows={2}
                                    maxLength={200}
                                    value={draft[key]}
                                    placeholder={hint}
                                    onChange={(e) =>
                                        setDraft({
                                            ...draft,
                                            [key]: e.target.value,
                                        })
                                    }
                                />
                            </label>
                        ))}
                        <label>
                            XP award
                            <input
                                type="number"
                                required
                                min={1}
                                max={1000}
                                value={draft.xp || ""}
                                onChange={(e) =>
                                    setDraft({
                                        ...draft,
                                        xp: Number(e.target.value),
                                    })
                                }
                            />
                        </label>
                    </fieldset>
                    <button
                        type="submit"
                        className="creator-primary"
                        disabled={busy}
                    >
                        Back up and publish assignment
                    </button>
                    <button
                        type="button"
                        className="shell-secondary"
                        disabled={busy}
                        onClick={() => setDraft(null)}
                    >
                        Cancel
                    </button>
                </form>
            )}
            {error && <AssignmentError message={error} />}
        </section>
    );
}
