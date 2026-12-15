import { useRef, useState } from "react";

type ReportTarget = {
    title: string;
    localReference: string;
    publicEdition?: number | null;
    item?: string;
    problem?: never;
} | {
    item?: string;
    problem: string;
    title?: never;
    localReference?: never;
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
    const target = draft?.target ?? current;
    const { title, localReference, publicEdition, item, problem } = target;
    const category = draft?.category ?? defaultReason;
    const description = draft?.description ?? "";
    const changed = item !== current.item || localReference !== current.localReference || problem !== current.problem;

    function edit(category: string, description: string) {
        setDraft(description || category !== defaultReason
            ? { target, category, description }
            : undefined);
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
                        The item changed. This report still describes the earlier copy.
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
            <label>
                What happened?
                <textarea value={description} maxLength={800}
                    onChange={event => edit(category, event.target.value)}
                    placeholder="Describe the issue without including private dialogue." />
            </label>
            <label>
                Report preview
                <textarea readOnly rows={5} value={[
                    title && `Title: ${title}`,
                    publicEdition != null && `Public edition: ${publicEdition}`,
                    localReference && `Local title reference: ${localReference}`,
                    item && `Workshop item: ${item}`,
                    problem && `Import message: ${problem}`,
                    `Reason: ${category}`,
                    description,
                ].filter(Boolean).join("\n")} />
            </label>
            <p>Select the preview to share it with the creator or support. If you obtained the title on Steam Workshop, open its item page and use Report or the flag beneath the item. Your campaign stays on this device.</p>
        </details>
    );
}
