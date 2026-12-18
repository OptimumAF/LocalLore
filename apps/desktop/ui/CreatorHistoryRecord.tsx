import { useEffect, useState } from "react";
import {
    playerWords,
    readCreatorRecordPage,
    type CreatorSession,
} from "./creator-play";

type Cursor = { cursor: string | null; offset: number };
type RecordPage = Awaited<ReturnType<typeof readCreatorRecordPage>>;
const first: Cursor = { cursor: null, offset: 0 };

function HistoryPages({ session, playerId }: {
    session: CreatorSession;
    playerId: string;
}) {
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
        <p className="sheet-dim">
            Read-only recorded messages in story order, starting with the oldest.
            Recorded narration can differ from the saved character reply.
        </p>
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
            <ol className="sheet-records" start={position.offset + 1}>
                {page.rows.map(row => (
                    <li key={row.key} style={{ overflowWrap: "anywhere" }}>
                        <strong>{row.message_kind === "original_input" ? "Your recorded input" : "Recorded narration"}</strong>
                        <p>{row.message_kind === "original_input"
                            ? playerWords({ input: row.text }, "No original quotation is available for this turn.")
                            : row.text}</p>
                        <small className="sheet-dim">
                            Events {row.event_ids.map(id => `#${id}`).join(", ")}
                            {row.original_scope.branch !== session.scope.branch && " · Inherited from an earlier branch"}
                        </small>
                        <details>
                            <summary>Recorded turn reference</summary>
                            <p>{row.turn}</p>
                        </details>
                    </li>
                ))}
            </ol>
        </>}
        <div className="sheet-actions">
            <button type="button" aria-disabled={positions.length === 1 || (!page && !failed)}
                onClick={() => {
                    if (positions.length > 1 && (page || failed))
                        setPositions(value => value.at(-1) === position ? value.slice(0, -1) : value);
                }}>
                Previous records
            </button>
            <button type="button" aria-disabled={!page?.next} onClick={() => {
                if (page?.next) setPositions(value => value.at(-1) === position ? [...value, {
                    cursor: page.next,
                    offset: position.offset + page.rows.length,
                }] : value);
            }}>Next records</button>
        </div>
    </>;
}

export function CreatorHistoryRecord({ session, playerId }: {
    session: CreatorSession;
    playerId: string;
}) {
    const [open, setOpen] = useState(false);
    return (
        <section className="sheet-section" aria-label="Full story record">
            <button type="button" aria-expanded={open} onClick={() => setOpen(value => !value)}>
                {open ? "Hide full story record" : "Browse full story record"}
            </button>
            {open && <HistoryPages session={session} playerId={playerId} />}
        </section>
    );
}
