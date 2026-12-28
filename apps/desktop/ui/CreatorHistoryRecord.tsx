import { useEffect, useRef, useState, type ReactNode } from "react";
import { CreatorTurnComparison } from "./CreatorTurnComparison";
import { CreatorEventSearch } from "./CreatorEventSearch";
import type { CreatorTitle } from "./creator-library";
import {
    playerWords,
    readCreatorRecordPage,
    type CreatorSession,
} from "./creator-play";

type Context = { session: CreatorSession; playerId: string; title: CreatorTitle; onContinue?: (boundary: number) => void };
type Cursor = { cursor: string | null; offset: number };
type RecordPage = Awaited<ReturnType<typeof readCreatorRecordPage>>;
type RecordRow = RecordPage["rows"][number];
type IndexedRow = { row: RecordRow; number: number; text: string };
const first: Cursor = { cursor: null, offset: 0 };
const pagesPerSearch = 4;
const unavailableQuotation = "No original quotation is available for this turn.";

function records(page: RecordPage, offset: number): IndexedRow[] {
    return page.rows.map((row, index) => ({
        row,
        number: offset + index + 1,
        text: row.message_kind === "original_input" ? playerWords({ input: row.text }, "") : row.text,
    }));
}

function RecordRows({ entries, session, playerId, title, onContinue }: Context & { entries: IndexedRow[] }) {
    const [selected, setSelected] = useState<string>();
    const [fork, setFork] = useState<string>();
    const branchTrigger = useRef<HTMLButtonElement>(null);
    function committedBoundary(row: RecordRow) {
        if (row.message_kind !== "narration" || row.original_scope.story !== session.scope.story
            || !row.event_ids.length || !row.event_ids.every((id, index, ids) =>
                Number.isSafeInteger(id) && id > 0 && id <= session.revision
                && (index === 0 || id === ids[index - 1] + 1))) return undefined;
        return row.event_ids[row.event_ids.length - 1];
    }
    return (
        <ol className="sheet-records" start={entries[0]?.number}>
            {entries.map(({ row, number, text }) => {
                const revision = committedBoundary(row);
                const open = selected === row.key;
                return (
                    <li key={row.key} value={number} style={{ overflowWrap: "anywhere" }}>
                        <strong>{row.message_kind === "original_input" ? "Your recorded input" : "Recorded narration"}</strong>
                        <p>{row.message_kind === "original_input" && !text ? unavailableQuotation : text}</p>
                        <small className="sheet-dim">
                            Events {row.event_ids.map(id => `#${id}`).join(", ")}
                            {row.original_scope.branch !== session.scope.branch && " · Inherited from an earlier branch"}
                        </small>
                        <details>
                            <summary>Recorded turn reference</summary>
                            <p>{row.turn}</p>
                        </details>
                        {revision !== undefined && <>
                            <button type="button" aria-expanded={open} onClick={() => setSelected(open ? undefined : row.key)}>
                                {open ? "Hide turn comparison" : "Compare this recorded turn"}
                            </button>
                            {onContinue && <button type="button" aria-expanded={fork === row.key}
                                onClick={event => {
                                    branchTrigger.current = event.currentTarget;
                                    setFork(fork === row.key ? undefined : row.key);
                                }}>
                                Branch after event #{revision}
                            </button>}
                            {onContinue && fork === row.key && <div className="sheet-card">
                                <p>Keep this turn and everything before it. Later choices and your draft stay in the current session.</p>
                                <button type="button" onClick={() => onContinue(revision)}>Start a new session here</button>
                                <button type="button" onClick={() => {
                                    setFork(undefined);
                                    branchTrigger.current?.focus();
                                }}>Stay in this session</button>
                            </div>}
                            {open && <CreatorTurnComparison key={row.key} session={session} playerId={playerId}
                                title={title} revision={revision} turn={row} />}
                        </>}
                    </li>
                );
            })}
        </ol>
    );
}

// Keep paging controls in the tab order while a request is pending, with
// a visible disabled state and an activation guard.
function PageButton({ inactive, onClick, children }: {
    inactive: boolean;
    onClick: () => void;
    children: ReactNode;
}) {
    return (
        <button type="button" aria-disabled={inactive}
            style={inactive ? { opacity: 0.55, cursor: "not-allowed" } : undefined}
            onClick={() => { if (!inactive) onClick(); }}>
            {children}
        </button>
    );
}

function HistoryPages({ session, playerId, title, onContinue }: Context) {
    const [positions, setPositions] = useState<Cursor[]>([first]);
    const [retry, setRetry] = useState(0);
    const [result, setResult] = useState<{ position: Cursor; page: RecordPage }>();
    const [failed, setFailed] = useState(false);
    const position = positions[positions.length - 1];
    const page = result?.position === position ? result.page : undefined;

    useEffect(() => {
        let current = true;
        setResult(undefined);
        setFailed(false);
        void readCreatorRecordPage(session, playerId, position.cursor).then(
            (page) => {
                if (current) setResult({ position, page });
            },
            () => {
                if (current) setFailed(true);
            },
        );
        return () => { current = false; };
    }, [session, playerId, position, retry]);

    return <>
        {failed ? <>
            <p role="alert">The story record could not be read at the current revision.</p>
            <button type="button" onClick={() => {
                setFailed(false);
                setRetry(value => value + 1);
            }}>Retry story record</button>
        </> : !page ? (
            <p role="status">Reading the story record…</p>
        ) : <>
            <p role="status" className="sheet-dim">
                {page.rows.length
                    ? `Messages ${position.offset + 1}–${position.offset + page.rows.length} of ${page.total}`
                    : "No recorded messages."}
            </p>
            <RecordRows entries={records(page, position.offset)} session={session} playerId={playerId} title={title} onContinue={onContinue} />
        </>}
        <div className="sheet-actions">
            <PageButton inactive={positions.length === 1 || (!page && !failed)}
                onClick={() => setPositions(value => value.at(-1) === position ? value.slice(0, -1) : value)}>
                Previous records
            </PageButton>
            <PageButton inactive={!page?.next} onClick={() => {
                if (page?.next) setPositions(value => value.at(-1) === position ? [...value, {
                    cursor: page.next,
                    offset: position.offset + page.rows.length,
                }] : value);
            }}>Next records</PageButton>
        </div>
    </>;
}

type SearchCursor = Cursor & { found: boolean };
type SearchProgress = {
    position: SearchCursor;
    entries: IndexedRow[];
    scanned: number;
    total: number;
    next: string | null;
    found: boolean;
    complete: boolean;
};

function MessageSearch({ session, playerId, title, onContinue, query }: Context & { query: string }) {
    const [position, setPosition] = useState<SearchCursor>({ ...first, found: false });
    const [progress, setProgress] = useState<SearchProgress>();
    const [failed, setFailed] = useState(false);
    const [retry, setRetry] = useState(0);
    const result = progress?.position === position ? progress : undefined;

    useEffect(() => {
        let current = true;
        setFailed(false);
        setProgress(undefined);
        const needle = query.toLowerCase();
        async function scan() {
            let { cursor, offset, found } = position;
            for (let pageIndex = 0; pageIndex < pagesPerSearch; pageIndex++) {
                // Keep the fixed native message-only filter. User text is
                // matched against visible quotations and narration only.
                const page = await readCreatorRecordPage(session, playerId, cursor);
                if (!current) return;
                if (page.next && (page.next === cursor || page.rows.length === 0))
                    throw new Error("The story record did not advance.");
                const entries = records(page, offset).filter(({ text }) => text.toLowerCase().includes(needle));
                offset += page.rows.length;
                found ||= entries.length > 0;
                const complete = entries.length > 0 || !page.next || pageIndex === pagesPerSearch - 1;
                setProgress({ position, entries, scanned: offset, total: page.total,
                    next: page.next, found, complete });
                if (complete) return;
                cursor = page.next;
            }
        }
        void scan().catch(() => { if (current) setFailed(true); });
        return () => { current = false; };
    }, [session, playerId, query, position, retry]);

    return <>
        <p className="sheet-dim">Search results for “{query}”</p>
        <p role="status" className="sheet-dim">
            {result ? `Searched ${result.scanned} of ${result.total} messages.` : "Reading recorded messages…"}
            {result?.complete && result.next && (result.entries.length ? " More messages remain." : " Continue searching to check the remaining messages.")}
            {result?.complete && !result.next && (result.entries.length ? " End of story record." : result.found ? " No further matching messages." : " No matching messages.")}
        </p>
        {failed && <>
            <p role="alert">The search could not continue at the current revision.</p>
            <button type="button" onClick={() => {
                setFailed(false);
                setRetry(value => value + 1);
            }}>Retry message search</button>
        </>}
        {!failed && !!result?.entries.length && <RecordRows entries={result.entries} session={session} playerId={playerId} title={title} onContinue={onContinue} />}
        <div className="sheet-actions">
            <PageButton inactive={failed || !result?.complete || !result.next} onClick={() => {
                if (result?.next) setPosition({ cursor: result.next, offset: result.scanned, found: result.found });
            }}>Continue search</PageButton>
        </div>
    </>;
}

function HistoryRecord({ session, playerId, title, onContinue }: Context) {
    const [draft, setDraft] = useState("");
    const [search, setSearch] = useState<{ query: string; attempt: number }>();
    const input = useRef<HTMLInputElement>(null);
    return <>
        <p className="sheet-dim">
            Read-only recorded messages in story order, starting with the oldest.
            Recorded narration can differ from the saved character reply.
        </p>
        <form onSubmit={event => {
            event.preventDefault();
            const query = draft.trim();
            if (query) setSearch(previous => ({ query, attempt: (previous?.attempt ?? 0) + 1 }));
        }}>
            <label className="timeline-find">
                Search recorded messages
                <input ref={input} type="search" value={draft} maxLength={120}
                    placeholder="Words from the story record"
                    onChange={event => setDraft(event.currentTarget.value)} />
            </label>
            <div className="sheet-actions">
                <button type="submit" disabled={!draft.trim()}>Search story record</button>
                {search && <button type="button" onClick={() => {
                    setSearch(undefined);
                    setDraft("");
                    input.current?.focus();
                }}>Return to record page</button>}
            </div>
        </form>
        <div hidden={!!search}>
            <HistoryPages session={session} playerId={playerId} title={title} onContinue={onContinue} />
        </div>
        {search && <MessageSearch key={search.attempt} session={session} playerId={playerId} title={title} onContinue={onContinue} query={search.query} />}
        <CreatorEventSearch key={`${session.scope.story}:${session.scope.branch}:${session.revision}:${playerId}`} session={session} playerId={playerId} title={title} />
    </>;
}

export function CreatorHistoryRecord({ session, playerId, title, onContinue }: Context) {
    const [open, setOpen] = useState(false);
    return (
        <section className="sheet-section" aria-label="Full story record">
            <button type="button" aria-expanded={open} onClick={() => setOpen(value => !value)}>
                {open ? "Hide full story record" : "Browse full story record"}
            </button>
            {open && <HistoryRecord session={session} playerId={playerId} title={title} onContinue={onContinue} />}
        </section>
    );
}
