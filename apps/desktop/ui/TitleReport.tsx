import { useState } from "react";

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

export function TitleReport({ title, localReference, publicEdition, item, problem }: ReportTarget) {
    const [category, setCategory] = useState("Broken or incompatible title");
    const [description, setDescription] = useState("");
    return (
        <details className="shell-title-report">
            <summary>
                {item ? `Prepare a report for item ${item}` : problem ? "Prepare an import report" : "Prepare a title report"}
            </summary>
            <p>
                {problem ? "Prepare details about the failed import for support." : "Prepare this edition’s details for support."}
                {" "}You decide whether to share the preview.
            </p>
            <label>
                Reason
                <select value={category} onChange={event => setCategory(event.target.value)}>
                    <option>Broken or incompatible title</option>
                    <option>Incorrect listing or advisory</option>
                    <option>Content or rights concern</option>
                </select>
            </label>
            <label>
                What happened?
                <textarea value={description} maxLength={800}
                    onChange={event => setDescription(event.target.value)}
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
