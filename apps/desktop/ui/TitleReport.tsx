import { useRef, useState } from "react";

type ReportTarget = {
    title: string;
    localReference: string;
    packageTitleId?: string;
    publicEdition?: number | null;
    item?: string;
    problem?: never;
} | {
    item?: string;
    problem: string;
    title?: never;
    localReference?: never;
    packageTitleId?: never;
    publicEdition?: never;
};

const defaultReason = "Broken or incompatible title";

export function TitleReport(current: ReportTarget) {
    const reason = useRef<HTMLSelectElement>(null);
    const [draft, setDraft] = useState<{
        target: ReportTarget;
        category: string;
        description: string;
    }>();
    const [limited, setLimited] = useState(false);
    const target = draft?.target ?? current;
    const { title, localReference, packageTitleId, publicEdition, item, problem } = target;
    const category = draft?.category ?? defaultReason;
    const description = draft?.description ?? "";
    const changed = item !== current.item || localReference !== current.localReference ||
        problem !== current.problem || title !== current.title ||
        packageTitleId !== current.packageTitleId || publicEdition !== current.publicEdition;

    function edit(category: string, description: string) {
        // Clearing text while rewriting a report does not release its target.
        setDraft({ target, category, description });
    }

    return (
        <details className="shell-title-report">
            <summary>
                {item ? `Prepare a report for item ${item}` : problem ? "Prepare an import report" : "Prepare a title report"}
            </summary>
            <p>
                {problem ? "Prepare details about the failed import for support." : "Prepare this edition’s details for support."}
                {" "}You decide whether to share the preview.
            </p>
            {changed && (
                <div>
                    <p role="status">
                        The report target changed. This report still describes the earlier title or import.
                        Starting a new report clears your notes.
                    </p>
                    <button
                        className="shell-secondary"
                        type="button"
                        onClick={() => {
                            setDraft(undefined);
                            reason.current?.focus();
                        }}
                    >
                        Start a new report
                    </button>
                </div>
            )}
            <label>
                Reason
                <select ref={reason} value={category} onChange={event => edit(event.target.value, description)}>
                    <option>Broken or incompatible title</option>
                    <option>Incorrect listing or advisory</option>
                    <option>Content or rights concern</option>
                </select>
            </label>
            {!limited && (
                <label>
                    What happened?
                    <textarea value={description} maxLength={800} spellCheck={false}
                        onChange={event => edit(category, event.target.value)}
                        placeholder="Describe the issue without including private dialogue." />
                </label>
            )}
            <label className="shell-report-limit">
                <input
                    type="checkbox"
                    checked={limited}
                    onChange={event => {
                        edit(category, description);
                        setLimited(event.currentTarget.checked);
                    }}
                />
                Use limited preview
            </label>
            {limited && (
                <p role="status">
                    Included: reason{packageTitleId && ", package title ID"}
                    {publicEdition != null && ", public edition"}{item && ", Workshop item"}.
                    {" "}Your draft notes are hidden. Clear the checkbox to show them again.
                </p>
            )}
            <label>
                Report preview
                <textarea readOnly rows={5} value={[
                    !limited && title && `Title: ${title}`,
                    packageTitleId && `Package title ID: ${packageTitleId}`,
                    publicEdition != null && `Public edition: ${publicEdition}`,
                    !limited && localReference && `Local title reference: ${localReference}`,
                    item && `Workshop item: ${item}`,
                    !limited && problem && `Import message: ${problem}`,
                    `Reason: ${category}`,
                    !limited && description,
                ].filter(Boolean).join("\n")} />
            </label>
            <p>This preview stays on your device. Share it privately with the creator or the contact in your invitation, if available.</p>
            {item ? <p>For Workshop item {item}, open its Steam item page and use Report or the flag beneath the item.</p>
                : <p>If you obtained the title from Workshop, use Report on its Steam item page.</p>}
            {category === "Content or rights concern" ? <p>
                See Reporting, review, removal and appeal on GitHub (OptimumAF/LocalLore, docs/community) for rights reporting routes.
            </p> : <p>
                For a broken listing you can reproduce publicly, visit OptimumAF/LocalLore on GitHub and choose Issues → New issue → Broken story listing.
                GitHub reports are public. Use public title details or a fictional example. Keep this preview and private campaign details out of public issues.
            </p>}
        </details>
    );
}
