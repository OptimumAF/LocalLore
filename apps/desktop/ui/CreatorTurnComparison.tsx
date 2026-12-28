import { useEffect, useState } from "react";
import { creatorHost, type CreatorTitle } from "./creator-library";
import { creatorCast, creatorParticipantLabels, type CreatorSession } from "./creator-play";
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

type RecordedTurn = Pick<Extract<RowV2, { kind: "scoped_message" }>, "turn" | "original_scope" | "event_ids">;
type RecordedEvent = Extract<RowV2, { kind: "event" }>["event"];
type Said = Extract<RecordedEvent["consequence"], { effect: "said" }>;
type Speech = { event: RecordedEvent; said: Said };
const speechBatch = 8;

function RecordedSpeech({ session, playerId, title, revision, turn }: {
    session: CreatorSession;
    playerId: string;
    title: CreatorTitle;
    revision: number;
    turn: RecordedTurn;
}) {
    const cast = creatorCast(title);
    const labels = creatorParticipantLabels(cast.map(({ id, name, place }) => ({ id, name, home: place })));
    const name = (id: string) => id === playerId ? "You" : labels.get(id) ?? "Another character";
    const [offset, setOffset] = useState(0);
    const [result, setResult] = useState<{ offset: number; lines: Speech[]; unavailable: boolean }>();
    const page = result?.offset === offset ? result : undefined;
    const end = Math.min(offset + speechBatch, turn.event_ids.length);

    useEffect(() => {
        let current = true;
        setResult(undefined);
        async function read() {
            const lines: Speech[] = [];
            let unavailable = false;
            for (const sequence of turn.event_ids.slice(offset, end)) {
                if (!current) return;
                // Query the native event key, never a user-entered search term.
                const key = JSON.stringify(["history", String(sequence).padStart(20, "0"), "event"]);
                const query: InspectionQueryV2 = {
                    version: 2, scope: session.scope, expected_head: session.revision,
                    at_revision: revision, observer: { kind: "player" }, view: "history",
                    cursor: null, limit: 1, search: '"key":' + JSON.stringify(key),
                };
                try {
                    const raw = await creatorHost.call({ op: "inspection_query", session: session.session, query });
                    // A turn can include a validated gameplay event between
                    // its input and spoken line. Inspect its public summary
                    // with the same player-only boundary as event search.
                    const checked = checkedPageV2(raw, query, playerId, "player-event-summaries");
                    if (checked.total !== 1 || checked.rows.length !== 1 || checked.next_cursor !== null) {
                        unavailable = true;
                        continue;
                    }
                    const row = checked.rows[0];
                    if (row.kind !== "event" || row.event.sequence !== sequence || row.event.turn !== turn.turn
                        || row.event.scope.story !== turn.original_scope.story || row.event.scope.branch !== turn.original_scope.branch
                        || !row.event.witnesses.includes(playerId)) {
                        unavailable = true;
                        continue;
                    }
                    const said = row.event.consequence;
                    if (said.effect !== "said" || said.speaker === playerId) continue;
                    if (said.source !== sequence || !row.event.witnesses.includes(said.speaker)) {
                        unavailable = true;
                        continue;
                    }
                    // Accepted player commands and structured proposal strings
                    // are not character speech, even if a legacy event carries one.
                    const text = said.text.trimStart();
                    if (/Open scene:\s*[\[{]/i.test(text) || /^[\s"“'‘]*[\[{]/.test(text)) continue;
                    lines.push({ event: row.event, said });
                } catch {
                    // Newer native event kinds can be unsupported by the strict
                    // Query2 renderer. Never substitute an unchecked payload.
                    unavailable = true;
                }
            }
            if (current) setResult({ offset, lines, unavailable });
        }
        void read();
        return () => { current = false; };
    }, [session, playerId, revision, turn, offset, end]);

    return <section className="sheet-section" aria-label="Recorded character speech">
        <h3>Recorded character speech</h3>
        {!page ? <p role="status">Reading character speech from the turn’s source events…</p> : <>
            {page.lines.length ? <ul className="sheet-records">
                {page.lines.map(({ event, said }) => <li key={event.sequence}>
                    <strong>{name(said.speaker)}</strong>
                    <p>{said.text}</p>
                    <small className="sheet-dim">Event #{event.sequence}
                        {event.scope.branch !== session.scope.branch && " · Inherited from an earlier branch"}
                        {" · Witnesses: "}{event.witnesses.map(name).join(", ")}
                    </small>
                </li>)}
            </ul> : <p role="status">No displayable character speech in these source events.</p>}
            <p className="sheet-dim">The accepted spoken event may differ from the narration or saved model reply.
                {page.unavailable && " Some source events are unavailable in this view."}
            </p>
        </>}
        {turn.event_ids.length > speechBatch && <>
            <p role="status" className="sheet-dim">Source events {offset + 1}–{end} of {turn.event_ids.length}</p>
            <div className="sheet-actions">
                <button type="button" aria-disabled={!page || offset === 0}
                    style={!page || offset === 0 ? { opacity: 0.55 } : undefined}
                    onClick={() => { if (page && offset > 0) setOffset(value => Math.max(0, value - speechBatch)); }}>
                    Previous speech sources
                </button>
                <button type="button" aria-disabled={!page || end === turn.event_ids.length}
                    style={!page || end === turn.event_ids.length ? { opacity: 0.55 } : undefined}
                    onClick={() => { if (page && end < turn.event_ids.length) setOffset(end); }}>
                    Next speech sources
                </button>
            </div>
        </>}
    </section>;
}
export function CreatorTurnComparison({ session, playerId, title, revision, turn }: {
    session: CreatorSession;
    playerId: string;
    title: CreatorTitle;
    revision: number;
    turn: RecordedTurn;
}) {
    const cast = creatorCast(title);
    const labels = creatorParticipantLabels(cast.map(({ id, name, place }) => ({ id, name, home: place })));
    const names: Labels = {
        actor: id => id === playerId ? "You" : labels.get(id) ?? id,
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
            <RecordedSpeech session={session} playerId={playerId} title={title} revision={revision} turn={turn} />
        </section>
    );
}
