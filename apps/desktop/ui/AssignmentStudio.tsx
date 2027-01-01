import { useEffect, useState } from "react";
import { AssignmentError, AssignmentSequenceStudio } from "./AssignmentSequenceStudio";
import {
    publishCreatorAssignment,
    syncCreatorAssignment,
    type CreatorTitle,
} from "./creator-library";
import { castRoles, type FollowOnRule } from "./creator-rules";

const fields = [
    ["problem", "Problem", "What has changed at the start of this assignment?"],
    ["evidence", "Evidence", "What can the keeper and player verify together?"],
    ["limit", "Limit", "What would their evidence still leave uncertain?"],
    [
        "independent_result",
        "Independent result",
        "What can the crew do if the player holds the object?",
    ],
    [
        "supervised_result",
        "Accompanied result",
        "What can the crew do if the keeper stays with the player?",
    ],
] as const;

export function AssignmentStudio({
    title,
    onBack,
}: {
    title: CreatorTitle;
    onBack: () => void;
}) {
    const people = [
        { name: title.characterName, place: title.place },
        ...(title.supportingCharacter ? [title.supportingCharacter] : []),
        ...(title.ensemble ?? []),
    ];
    const installed = title.creator_rules?.follow_on;
    const [rule, setRule] = useState<FollowOnRule>(
        installed ?? {
            name: "",
            keeper: "lead",
            place: title.place,
            object: "",
            problem: "",
            evidence: "",
            limit: "",
            independent_result: "",
            supervised_result: "",
            xp: 5,
        },
    );
    const [busy, setBusy] = useState(!installed);
    const [error, setError] = useState("");
    const [published, setPublished] = useState(!!installed);
    useEffect(() => {
        let active = true;
        if (installed) {
            setRule(installed);
            setPublished(true);
            setBusy(false);
        } else {
            void syncCreatorAssignment(title)
                .then((saved) => {
                    if (!active) return;
                    if (saved.creator_rules?.follow_on) {
                        setRule(saved.creator_rules.follow_on);
                        setPublished(true);
                    }
                })
                .catch(() => {
                    if (active)
                        setError(
                            "Could not read this title’s saved assignment.",
                        );
                })
                .finally(() => {
                    if (active) setBusy(false);
                });
        }
        return () => {
            active = false;
        };
    }, [title, installed]);
    const change = <K extends keyof FollowOnRule>(
        key: K,
        value: FollowOnRule[K],
    ) => setRule((previous) => ({ ...previous, [key]: value }));
    async function publish() {
        setError("");
        setBusy(true);
        try {
            await publishCreatorAssignment(title, rule);
            setPublished(true);
        } catch (cause) {
            const message =
                cause instanceof Error ? cause.message : String(cause);
            setError(
                message === "BackupRequired"
                    ? "The private backup could not be verified. Check free space and write access in your save folder, then retry. Your current campaign is unchanged."
                    : message === "DuplicateStory"
                    ? "Another assignment has already been published for this title."
                    : message === "Integrity"
                      ? "One of the saved timelines could not replay with this assignment. The original story is still available."
                      : message === "InvalidSeed"
                        ? "Check the keeper, location and assignment fields before publishing."
                        : message,
            );
        } finally {
            setBusy(false);
        }
    }
    if (published && installed) {
        return <AssignmentSequenceStudio title={title} onBack={onBack} />;
    }
    return (
        <section
            className="shell-page shell-creator-page creator-screen"
            aria-label="Creator Studio"
        >
            <button
                type="button"
                className="shell-secondary"
                onClick={onBack}
                disabled={busy}
            >
                Back to title details
            </button>
            <p>Publishing adds this assignment to existing timelines. LocalLore first saves a private copy under <strong>Assignment backups</strong> in your save folder. You can import it into another library.</p>
            <h1>Later assignment</h1>
            <p>{title.title}</p>
            <p>
                Opens after the first assignment is signed off. The player
                brings {title.creator_rules?.advancement?.ability} and their
                existing record.
            </p>
            <form
                className="creator-form"
                onSubmit={(event) => {
                    event.preventDefault();
                    void publish();
                }}
            >
                <fieldset
                    className="creator-fields"
                    disabled={busy || published}
                >
                    <legend>Assignment and custody</legend>
                    <label>
                        Assignment name
                        <input
                            required
                            maxLength={60}
                            value={rule.name}
                            onChange={(e) => change("name", e.target.value)}
                        />
                    </label>
                    <label>
                        Keeper
                        <select
                            value={rule.keeper}
                            onChange={(e) => {
                                const index = e.currentTarget.selectedIndex;
                                setRule((previous) => ({
                                    ...previous,
                                    keeper: castRoles[index],
                                    place: people[index].place,
                                }));
                            }}
                        >
                            {people.map((person, i) => (
                                <option key={castRoles[i]} value={castRoles[i]}>
                                    {person.name}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label>
                        Object
                        <input
                            required
                            maxLength={60}
                            value={rule.object}
                            onChange={(e) => change("object", e.target.value)}
                        />
                    </label>
                    <label>
                        Assignment location
                        <input readOnly value={rule.place} />
                    </label>
                    {fields.map(([key, label, hint]) => (
                        <label key={key}>
                            {label}
                            <textarea
                                required
                                maxLength={200}
                                rows={2}
                                placeholder={hint}
                                value={rule[key]}
                                onChange={(e) => change(key, e.target.value)}
                            />
                        </label>
                    ))}
                    <label>
                        XP award
                        <input
                            type="number"
                            min={1}
                            max={1000}
                            required
                            value={rule.xp || ""}
                            onChange={(e) =>
                                change("xp", Number(e.target.value))
                            }
                        />
                    </label>
                </fieldset>
                {!published && (
                    <button
                        type="submit"
                        className="creator-primary"
                        disabled={busy}
                    >
                        Back up and publish assignment
                    </button>
                )}
            </form>
            {published && (
                <p role="status">
                    Assignment published. It is available in this title’s
                    signed-off episodes.
                </p>
            )}
            {error && <AssignmentError message={error} />}
        </section>
    );
}
