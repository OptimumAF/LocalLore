import { useEffect, useState } from "react";
import { creatorHost, type CreatorTitle } from "./creator-library";
import { creatorCast, creatorParticipantLabels, playerWords, type CreatorSession } from "./creator-play";
import { CreatorTurnComparison } from "./CreatorTurnComparison";
import { checkedPageV2, type EffectV2, type InspectionQueryV2, type RowV2 } from "./v2-view-model";

type Context = { session: CreatorSession; playerId: string; title: CreatorTitle };
type Event = Extract<RowV2, { kind: "event" }>["event"];
type Entry = { event: Event; fields: [string, string][] };
type Position = { cursor: string | null; scanned: number };
const first: Position = { cursor: null, scanned: 0 };

function visibleText(text: string) {
    return /Open scene:\s*[\[{]|^[\s"“'‘]*[\[{]/i.test(text) ? "Text unavailable" : text;
}

function consequence(effect: EffectV2, actor: (id: string) => string, place: (id: string) => string): string {
    switch (effect.effect) {
        case "creator_dialogue": return effect.titles.map(visibleText).join(" · ") || "Recorded exchange";
        case "given": return `${actor(effect.from)} gave ${effect.quantity} × ${effect.item} to ${actor(effect.to)}`;
        case "consumed": return `${actor(effect.actor)} consumed ${effect.item}${effect.healed ? ` · healed ${visibleText(effect.healed)}` : ""}`;
        case "ability_used": return `${actor(effect.actor)} used ${effect.ability} · cost ${effect.cost}`;
        case "learned": return `${actor(effect.actor)} learned ${effect.ability} · rank ${effect.rank}`;
        case "moved": return `${actor(effect.actor)} moved from ${place(effect.from)} to ${place(effect.to)}`;
        case "said": return `Recorded statement by ${actor(effect.speaker)} · ${visibleText(effect.text)}`;
        case "believed": return `Recorded belief of ${actor(effect.believer)} (${effect.confidence}) · ${visibleText(effect.proposition)}`;
        case "discovered": return `${actor(effect.actor)} discovered ${visibleText(effect.fact)}`;
        case "promised": return `${actor(effect.commitment.from)} promised ${actor(effect.commitment.to)} · ${visibleText(effect.commitment.terms)}`;
        case "promise_completed": return `Commitment completed · return event #${effect.return_event}`;
        case "time_advanced": return `Story time advanced from ${effect.from} to ${effect.to}`;
    }
}

function entry(event: Event, { session, playerId, title }: Context): Entry {
    const cast = creatorCast(title);
    const labels = creatorParticipantLabels(cast.map(({ id, name, place }) => ({ id, name, home: place })));
    const actor = (id: string) => id === playerId ? "You" : labels.get(id) ?? "Unidentified person";
    const place = (id: string) => cast.find(person => person.placeId === id)?.place ?? "Unidentified location";
    return { event, fields: [
        ["Event", `#${event.sequence}`],
        ["Turn", event.turn],
        ["Story time", String(event.story_time)],
        ["Participants", event.participants.map(actor).join(", ") || "None recorded"],
        ["Witnesses", event.witnesses.map(actor).join(", ") || "None recorded"],
        ["Consequence", consequence(event.consequence, actor, place)],
        ["Branch", event.scope.branch === session.scope.branch ? "Current branch" : "Inherited from an earlier branch"],
    ] };
}

type Message = Extract<RowV2, { kind: "scoped_message" }>;
type Exchange = { narration: Message; input?: Message };

function EventExchange({ session, playerId, title, event }: Context & { event: Event }) {
    const [exchange, setExchange] = useState<Exchange>();
    const [failed, setFailed] = useState(false);
    const [attempt, setAttempt] = useState(0);
    useEffect(() => {
        let current = true;
        async function load() {
            // Use the exact source turn, never the nearest message. Native
            // search folds case and can match other fields or inherited ids.
            const query: InspectionQueryV2 = {
                version: 2, scope: session.scope, expected_head: session.revision,
                at_revision: null, observer: { kind: "player" }, view: "history",
                cursor: null, limit: 12, search: '"turn":' + JSON.stringify(event.turn),
            };
            const raw = await creatorHost.call({ op: "inspection_query", session: session.session, query });
            const page = checkedPageV2(raw, query, playerId, "player-event-summaries");
            if (page.next_cursor) throw Error("Ambiguous source.");
            const matched = page.rows.filter((r): r is Message =>
                r.kind === "scoped_message" && r.turn === event.turn
                && r.original_scope.story === session.scope.story && r.original_scope.branch === event.scope.branch
                && r.event_ids.includes(event.sequence));
            const narration = matched.find(row => row.message_kind === "narration");
            const input = matched.find(row => row.message_kind === "original_input");
            if (!narration || matched.length !== (input ? 2 : 1)
                || (input && input.event_ids.join() !== narration.event_ids.join())
                || !narration.event_ids.every((id, i, ids) => !i || id === ids[i - 1] + 1))
                throw Error("No matching exchange.");
            if (current) setExchange({ narration, input });
        }
        void load().catch(() => { if (current) setFailed(true); });
        return () => { current = false; };
    }, [session, playerId, event, attempt]);

    if (failed) return <>
        <p role="alert">The complete exchange is unavailable to this reader. You can still browse the story record.</p>
        <button type="button" onClick={() => { setFailed(false); setAttempt(value => value + 1); }}>Retry exchange</button>
    </>;
    if (!exchange) return <p role="status">Finding the recorded exchange…</p>;
    const { input, narration } = exchange;
    return <>
        <strong>Your recorded input</strong>
        <p>{(input && playerWords({ input: input.text }, "")) || "No original quotation is available for this turn."}</p>
        <strong>Recorded narration</strong>
        <p>{visibleText(narration.text) || "No recorded narration is available for this turn."}</p>
        <p className="sheet-dim">The saved narration can differ from the accepted character speech or model reply shown during play.</p>
        <CreatorTurnComparison session={session} title={title} playerId={playerId}
            turn={narration} revision={narration.event_ids[narration.event_ids.length - 1]} />
    </>;
}

function EventResults({ session, playerId, title, query: words }: Context & { query: string }) {
    const [selected, setSelected] = useState<number>();
    const [position, setPosition] = useState(first);
    const [retry, setRetry] = useState(0);
    const [failed, setFailed] = useState(false);
    const [result, setResult] = useState<{ position: Position; entries: Entry[]; scanned: number; total: number; next: string | null }>();
    const page = result?.position === position ? result : undefined;

    useEffect(() => {
        let current = true;
        setResult(undefined);
        setFailed(false);
        async function read() {
            // Only an exact number becomes a native key. Other search words
            // stay in the player-visible projection.
            const number = /^#(\d{1,20})$/.exec(words)?.[1];
            const eventKey = number && JSON.stringify(["history", number.padStart(20, "0"), "event"]);
            const query: InspectionQueryV2 = {
                version: 2, scope: session.scope, expected_head: session.revision,
                at_revision: null, observer: { kind: "player" }, view: "history",
                cursor: position.cursor, limit: 12, search: eventKey ? '"key":' + JSON.stringify(eventKey) : '"kind":"event"',
            };
            const raw = await creatorHost.call({ op: "inspection_query", session: session.session, query });
            const checked = checkedPageV2(raw, query, playerId, "player-event-summaries");
            if (checked.next_cursor && (checked.next_cursor === position.cursor || !checked.rows.length))
                throw new Error("Event page did not advance.");
            if (eventKey && (checked.total > 1 || checked.rows.some(row => row.kind !== "event" || row.key !== eventKey)))
                throw new Error("Mismatched event.");
            const entries = checked.rows.map(row => {
                if (row.kind !== "event" || !row.event.witnesses.includes(playerId)) throw new Error("Unexpected event row.");
                return entry(row.event, { session, playerId, title });
            }).filter(({ event, fields }) => /^#\d+$/.test(words) ? event.sequence === Number(words.slice(1))
                : fields.some(([, value]) => value.toLowerCase().includes(words.toLowerCase())));
            if (current) setResult({ position, entries, scanned: position.scanned + checked.rows.length,
                total: checked.total, next: checked.next_cursor });
        }
        void read().catch(() => { if (current) setFailed(true); });
        return () => { current = false; };
    }, [session, playerId, title, position, retry, words]);

    return <>
        {failed ? <>
            <p role="alert">The accepted event page could not be read at the current revision.</p>
            <button type="button" onClick={() => setRetry(value => value + 1)}>Retry event search</button>
        </> : !page ? <p role="status">Reading accepted events…</p> : <>
            <p role="status" className="sheet-dim" style={{ overflowWrap: "anywhere" }}>
                {/^#\d+$/.test(words)
                    ? page.entries.length ? "Event found." : "No visible event with that number."
                    : <>Searching for “{words}”. Checked {page.scanned} of {page.total} events.
                        {" Matches in this batch: "}{page.entries.length}.
                        {page.next ? " More events remain." : " End of accepted event record."}</>}
            </p>
            {!!page.entries.length && <ol className="sheet-records">
                {page.entries.map(({ event, fields }) => <li key={event.sequence} style={{ overflowWrap: "anywhere" }}>
                    <strong>Accepted event #{event.sequence}</strong>
                    <button type="button" aria-expanded={selected === event.sequence}
                        onClick={() => setSelected(selected === event.sequence ? undefined : event.sequence)}>
                        {selected === event.sequence ? "Hide exchange" : "Read exchange"} for event #{event.sequence}
                    </button>
                    {selected === event.sequence && <EventExchange event={event} session={session} playerId={playerId} title={title} />}
                    <dl>{fields.slice(1).map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>
                </li>)}
            </ol>}
        </>}
        {!/^#\d+$/.test(words) && <button type="button" aria-disabled={failed || !page?.next}
            style={failed || !page?.next ? { opacity: 0.55 } : undefined}
            onClick={() => { if (!failed && page?.next) setPosition({ cursor: page.next, scanned: page.scanned }); }}>
            Continue event search
        </button>}
    </>;
}

export function CreatorEventSearch(context: Context) {
    const [draft, setDraft] = useState("");
    const [search, setSearch] = useState<{ words: string; attempt: number }>();
    return <section className="sheet-section" aria-label="Accepted event search">
        <h3>Accepted events</h3>
        <p className="sheet-dim">Search the recorded events visible to you. Statements and beliefs describe what was said or believed. Before-and-after comparisons are separately derived from state.</p>
        <form onSubmit={event => {
            event.preventDefault();
            if (draft.trim()) setSearch(previous => ({ words: draft.trim(), attempt: (previous?.attempt ?? 0) + 1 }));
        }}>
            <label className="timeline-find">Search accepted events
                <input type="search" maxLength={120} value={draft} placeholder="#12, character or consequence"
                    onChange={event => setDraft(event.currentTarget.value)} />
            </label>
            <button type="submit" disabled={!draft.trim()}>Search accepted events</button>
        </form>
        {search && <EventResults key={search.attempt} {...context} query={search.words} />}
    </section>;
}
