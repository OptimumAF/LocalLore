import { useEffect, useState } from "react";
import { creatorHost, type CreatorTitle } from "./creator-library";
import { creatorCast, type CreatorSession } from "./creator-play";
import { checkedPageV2, type InspectionPageV2, type InspectionQueryV2, type RowV2, type SourceV2 } from "./v2-view-model";

type Change = Extract<RowV2, { kind: "change" }>;
type Labels = { actor: (id: string) => string; place: (id: string) => string };

function label(row: RowV2, names: Labels) {
    switch (row.kind) {
        case "clock": return "Story time";
        case "field": return `${names.actor(row.actor)} · ${row.field.replaceAll("_", " ").replaceAll("/", " · ")}`;
        case "relationship": return `${names.actor(row.from)} → ${names.actor(row.to)} · ${row.dimension}`;
        case "knowledge": return `Knowledge · ${row.origin.replaceAll("_", " ")}`;
        case "promise": return `Commitment · ${names.actor(row.from)} → ${names.actor(row.to)}`;
        default: return "Recorded state";
    }
}

function value(row: RowV2 | null, names: Labels) {
    if (!row) return "Not visible at this revision";
    switch (row.kind) {
        case "clock": return String(row.story_time);
        case "field": {
            const field = row.value;
            if (field.type === "texts") return field.value.join(", ") || "None";
            if (field.type === "item") return `Quantity ${field.value.quantity} · held by ${names.actor(field.value.owner)}`
                + (field.value.return_to ? ` · return to ${names.actor(field.value.return_to)}` : "");
            if (field.type === "bool") return field.value ? "Yes" : "No";
            if (field.type === "text" && row.field === "location") return names.place(field.value);
            return String(field.value);
        }
        case "relationship": return String(row.value);
        case "knowledge": return row.text + (row.confidence ? ` · ${row.confidence}` : "");
        case "promise": return `${row.terms} · ${row.status} · deadline ${row.deadline}`;
        default: return "State value unavailable";
    }
}

function sourceLabels(row: RowV2 | null, branch: string): string[] {
    if (!row) return [];
    let sources: SourceV2[] = [];
    if (row.kind === "clock" || row.kind === "field" || row.kind === "relationship") sources = [row.source];
    if (row.kind === "knowledge" || row.kind === "promise") sources = row.sources;
    return sources.map(source => {
        if (source.kind === "seed") return "Starting state";
        if (source.kind === "withheld") return "Source withheld";
        return `Event #${source.value.sequence}${source.value.original_scope.branch !== branch ? " (earlier branch)" : ""}`;
    });
}

export function CreatorTurnComparison({ session, playerId, title, revision }: {
    session: CreatorSession;
    playerId: string;
    title: CreatorTitle;
    revision: number;
}) {
    const cast = creatorCast(title);
    const names: Labels = {
        actor: id => id === playerId ? "You" : cast.find(person => person.id === id)?.name ?? id,
        place: id => cast.find(person => person.placeId === id)?.place ?? id,
    };
    const [positions, setPositions] = useState<{ cursor: string | null; offset: number }[]>([{ cursor: null, offset: 0 }]);
    const [result, setResult] = useState<{ position: typeof positions[number]; page: InspectionPageV2 }>();
    const [error, setError] = useState(false);
    const [retry, setRetry] = useState(0);
    const position = positions[positions.length - 1];
    const page = result?.position === position ? result.page : undefined;

    useEffect(() => {
        let current = true;
        setResult(undefined);
        setError(false);
        const query: InspectionQueryV2 = {
            version: 2, scope: session.scope, expected_head: session.revision,
            at_revision: revision, observer: { kind: "player" }, view: "turn_diff",
            cursor: position.cursor, limit: 12, search: "",
        };
        void creatorHost.call({ op: "inspection_query", session: session.session, query }).then(raw => {
            const checked = checkedPageV2(raw, query, playerId);
            if (checked.rows.some(row => row.kind !== "change")) throw new Error("Unexpected comparison row.");
            if (current) setResult({ position, page: checked });
        }).catch(() => { if (current) setError(true); });
        return () => { current = false; };
    }, [session, playerId, revision, position, retry]);

    const changes = page?.rows.filter((row): row is Change => row.kind === "change") ?? [];
    const previousDisabled = positions.length === 1 || (!page && !error);
    const nextDisabled = !page?.next_cursor;
    return (
        <section className="sheet-section" aria-label="Recorded turn comparison">
            <h3>Before and after this turn</h3>
            <p className="sheet-dim">
                Derived from the recorded state before and after revision {revision}.
                Covers player profile, story time, relationships, visible knowledge and commitments.
            </p>
            {error ? <>
                <p role="alert">The historical comparison is unavailable at this revision.</p>
                <button type="button" onClick={() => { setError(false); setRetry(value => value + 1); }}>Retry comparison</button>
            </> : !page ? <p role="status">Reconstructing the recorded state…</p> : <>
                <p role="status" className="sheet-dim">{changes.length
                    ? `Changes ${position.offset + 1}–${position.offset + changes.length} of ${page.total}`
                    : "No visible changes in these state views for this completed turn."}</p>
                {changes.map(change => (
                    <table key={change.key} className="query-table" style={{ width: "100%", tableLayout: "fixed", overflowWrap: "anywhere" }}>
                        <caption>{label((change.after ?? change.before)!, names)}</caption>
                        <thead><tr>
                            <th scope="col">Before · r{change.before_revision}</th>
                            <th scope="col">After · r{change.after_revision}</th>
                        </tr></thead>
                        <tbody><tr>{[change.before, change.after].map((side, index) => <td key={index}>
                            <p>{value(side, names)}</p>
                            <small className="sheet-dim">{sourceLabels(side, session.scope.branch).join(" · ")}</small>
                        </td>)}</tr></tbody>
                    </table>
                ))}
            </>}
            <div className="sheet-actions">
                <button type="button" aria-disabled={previousDisabled}
                    style={previousDisabled ? { opacity: 0.55, cursor: "not-allowed" } : undefined}
                    onClick={() => { if (!previousDisabled) setPositions(value => value.slice(0, -1)); }}>
                    Previous changes
                </button>
                <button type="button" aria-disabled={nextDisabled}
                    style={nextDisabled ? { opacity: 0.55, cursor: "not-allowed" } : undefined}
                    onClick={() => {
                        if (page?.next_cursor) setPositions(value => value.at(-1) === position
                            ? [...value, { cursor: page.next_cursor, offset: position.offset + changes.length }] : value);
                    }}>
                    Next changes
                </button>
            </div>
        </section>
    );
}
