import { useLayoutEffect, useRef, useSyncExternalStore } from "react";
import type { MemoryInspectionController } from "./memory-inspection-controller";
import {
    memorySourceIdentity,
    type MemoryInspectionContext,
    type MemorySourceRef,
} from "./memory-inspection-model";
import type { RowV2 } from "./v2-view-model";

import { MemoryActorRecap } from "./MemoryActorRecap";
import { MemoryRangeRecap } from "./MemoryRangeRecap";

const words = (value: string) => value.replaceAll("_", " ");
const inert = {
    whiteSpace: "pre-wrap" as const,
    overflowWrap: "anywhere" as const,
    maxWidth: "100%",
};

function HistoryRow({ row }: { row: RowV2 }) {
    return (
        <pre
            tabIndex={0}
            style={{ ...inert, maxHeight: "20rem", overflow: "auto" }}
        >
            {JSON.stringify(row, null, 2)}
        </pre>
    );
}

export function MemoryInspectionPanel({
    inspection: c,
    context,
}: {
    inspection: MemoryInspectionController;
    context: MemoryInspectionContext | null;
}) {
    const state = useSyncExternalStore(c.subscribe, c.get, c.get);
    const current = !!context && c.matchesContext(context);
    const sourceHeading = useRef<HTMLHeadingElement>(null);
    const pendingCitation = useRef<{
        identity: string;
        context: MemoryInspectionContext | null;
    } | null>(null);
    const reply = state.source;
    const citation = reply && memorySourceIdentity(reply.source);
    // Reading disables the originating button. Transfer focus only for the
    // requested citation, and yield if the reader moved while IPC was pending.
    useLayoutEffect(() => {
        const wanted = pendingCitation.current;
        if (!wanted) return;
        const cancel = () => { pendingCitation.current = null; };
        if (!current || wanted.context !== state.context || c.get() !== state) {
            cancel();
            return;
        }
        if (state.busy && state.action === "source") {
            const events = new AbortController();
            const options = { capture: true, signal: events.signal };
            document.addEventListener("focusin", cancel, options);
            document.addEventListener("pointerdown", cancel, options);
            document.addEventListener("keydown", cancel, options);
            window.addEventListener("blur", cancel, { signal: events.signal });
            return () => events.abort();
        }
        cancel();
        if (wanted.identity === citation) sourceHeading.current?.focus();
    }, [c, current, state, citation]);
    if (!context || !current) return null;
    function follow(ref: MemorySourceRef) {
        if (!c.canRead() || !c.matchesContext(context)) return;
        pendingCitation.current = {
            identity: memorySourceIdentity(ref),
            context: state.context,
        };
        void c.source(ref);
    }
    const coverage = state.packets?.coverage,
        selected = state.selected;
    // Search can also return sequence hits in other scopes or nested data.
    // The checked reply guarantees at least one event with the full identity.
    const cited = reply?.page.rows.find(
        (row) =>
            row.kind === "event" &&
            memorySourceIdentity(row.event) === citation,
    );
    const related = reply?.page.rows.filter((row) => row !== cited) ?? [];
    return (
        <section
            aria-labelledby="memory-inspection-title"
            style={{ minWidth: 0, overflowWrap: "anywhere" }}
        >
            <h2 id="memory-inspection-title">Verified memory packets</h2>
            <p>
                Read extractive observations derived from accepted history. This
                does not change events, what characters know, or a memory job.
            </p>
            <dl>
                <dt>Selected story / timeline</dt>
                <dd>
                    <code>
                        {context.scope.story} / {context.scope.branch}
                    </code>
                </dd>
                <dt>Accepted head</dt>
                <dd>{context.expected_head}</dd>
                <dt>Native player / current observer</dt>
                <dd>
                    {context.player} / {context.observer}
                </dd>
                <dt>Read</dt>
                <dd>
                    {state.busy
                        ? "Waiting for acknowledgement"
                        : state.packets
                          ? "Snapshot read"
                          : "Not read"}
                </dd>
            </dl>
            {!state.allowed && (
                <p role="status">
                    {context.domainVersion === 2
                        ? "Domain 2 memory packet inspection is unavailable."
                        : "Open a saved Domain 1 story in Story Lab with the player lens to read these packets."}
                </p>
            )}
            <button disabled={!c.canRead()} onClick={() => void c.refresh()}>
                Read packets / refresh
            </button>
            {state.notice && <p role="status">{state.notice}</p>}
            {state.error && (
                <p role="alert">
                    Memory read: {state.error}. Read packets again for a fresh
                    snapshot.
                </p>
            )}
            {coverage?.status === "raw_fallback" && (
                <p role="status">
                    No verified packets available: {words(coverage.fallback!)}.
                    No rejected cache content is shown; this read did not
                    prepare or repair it.
                </p>
            )}
            {coverage?.status === "verified" && (
                <>
                    <p>
                        Verified against accepted head {coverage.verified_head}.
                        Packet coverage through revision{" "}
                        {coverage.covered_through}.
                    </p>
                    {coverage.covered_through! < context.expected_head && (
                        <p role="status">
                            Verified prefix only. Exact raw observations after{" "}
                            {coverage.raw_delta_after} through{" "}
                            {context.expected_head} are not included in these
                            packets.
                        </p>
                    )}
                    <ol aria-label="Verified packet descriptors">
                        {state.packets!.rows.map((packet) => (
                            <li key={packet.index}>
                                <h3>Packet {packet.index + 1}</h3>
                                <p>
                                    Version {packet.version} · {packet.method} ·
                                    revisions ({packet.from_exclusive},{" "}
                                    {packet.through_revision}] ·{" "}
                                    {packet.receipt_count} receipts ·{" "}
                                    {packet.entry_count} entries ·{" "}
                                    {packet.source_event_count} source events
                                </p>
                                <p>
                                    Closure: {words(packet.closure.kind)}
                                    {"next_turn_end" in packet.closure
                                        ? ` · next complete turn ${packet.closure.next_turn_end}`
                                        : ""}
                                </p>
                                <button
                                    disabled={!c.canRead()}
                                    onClick={() =>
                                        void c.selectPacket(packet.index)
                                    }
                                >
                                    Read packet {packet.index + 1} entries
                                </button>
                            </li>
                        ))}
                    </ol>
                    <button
                        disabled={!c.canRead() || !state.packets?.next_cursor}
                        onClick={() =>
                            state.packets?.next_cursor &&
                            void c.packetPage(state.packets.next_cursor)
                        }
                    >
                        Next packet page
                    </button>
                </>
            )}
            {selected && (
                <p>
                    Selected packet {selected.index + 1} · revisions (
                    {selected.from_exclusive}, {selected.through_revision}].
                    Selection remains bound to this snapshot.
                </p>
            )}
            {state.entries && (
                <div aria-label="Extractive packet entries">
                    <h3>Packet entries</h3>
                    {selected && (
                        <MemoryRangeRecap
                            pages={state.entryPages}
                            packet={selected}
                            enabled={c.canRead()}
                            read={(page, ref) => {
                                if (!c.matchesContext(context)) return;
                                c.reviewEntryPage(page);
                                if (c.get().entries === page)
                                    follow(ref);
                            }}
                        />
                    )}
                    {selected && (
                        <MemoryActorRecap
                            page={state.entries}
                            through={selected.through_revision}
                            enabled={c.canRead()}
                            read={(ref) => {
                                if (c.get().entries === state.entries) follow(ref);
                            }}
                        />
                    )}
                    {state.entries.total === 0 && (
                        <p>No eligible entries in this packet.</p>
                    )}
                    {state.entryPages.length > 1 && (
                        <nav aria-label="Entry pages already read">
                            {state.entryPages.map((page, index) => (
                                <button
                                    key={index}
                                    aria-current={
                                        state.entries === page
                                            ? "page"
                                            : undefined
                                    }
                                    disabled={
                                        !c.canRead() || state.entries === page
                                    }
                                    onClick={() => c.reviewEntryPage(page)}
                                >
                                    Page {index + 1}
                                </button>
                            ))}
                        </nav>
                    )}
                    <ol>
                        {state.entries.rows.map((row) => {
                            const value = row.value,
                                refs =
                                    value.class === "observation"
                                        ? [value.source]
                                        : value.source_events;
                            return (
                                <li key={`${row.packet_index}-${row.index}`}>
                                    <h4>
                                        {value.class === "observation"
                                            ? words(value.origin)
                                            : "Observed time span"}
                                    </h4>
                                    <details>
                                        <summary>Recorded entry JSON</summary>
                                        <pre
                                            tabIndex={0}
                                            style={{
                                                ...inert,
                                                maxHeight: "20rem",
                                                overflow: "auto",
                                            }}
                                        >
                                            {JSON.stringify(value, null, 2)}
                                        </pre>
                                    </details>
                                    <ul>
                                        {refs.map((ref) => (
                                            <li
                                                key={`${ref.scope.story}/${ref.scope.branch}/${ref.sequence}`}
                                            >
                                                <button
                                                    disabled={!c.canRead()}
                                                    onClick={() =>
                                                        follow(ref)
                                                    }
                                                >
                                                    Read source{" "}
                                                    {ref.scope.story} /{" "}
                                                    {ref.scope.branch} · event{" "}
                                                    {ref.sequence}
                                                </button>
                                            </li>
                                        ))}
                                    </ul>
                                </li>
                            );
                        })}
                    </ol>
                    <button
                        disabled={!c.canRead() || !state.entries.next_cursor}
                        onClick={() =>
                            state.entries?.next_cursor &&
                            void c.entryPage(state.entries.next_cursor)
                        }
                    >
                        Next entry page
                    </button>
                </div>
            )}
            {reply && cited?.kind === "event" && (
                <section
                    key={citation}
                    aria-label="Actual shared history source"
                >
                    <h3 ref={sourceHeading} tabIndex={-1}>Original scope and event</h3>
                    <p>
                        {reply.source.scope.story} / {reply.source.scope.branch}{" "}
                        · event {reply.source.sequence}. Exact scope and
                        sequence matched an actual returned event.
                    </p>
                    <p>
                        Selected story {context.scope.story} /{" "}
                        {context.scope.branch}. Selected head {reply.head};
                        inspected completed revision {reply.page.revision}.
                        Observer: Player ({reply.observer}).
                    </p>
                    {cited.event.consequence.effect === "said" && (
                        <p>
                            Recorded statement by{" "}
                            <bdi>{cited.event.consequence.speaker}</bdi>:{" "}
                            <q style={inert}>{cited.event.consequence.text}</q>
                        </p>
                    )}
                    <HistoryRow row={cited} />
                    {related.length > 0 && (
                        <details>
                            <summary>
                                Other history search results ({related.length})
                            </summary>
                            <p>
                                These rows also matched the search. Only the
                                event above supports this citation.
                            </p>
                            <ol>
                                {related.map((row, index) => (
                                    <li key={index}>
                                        <HistoryRow row={row} />
                                    </li>
                                ))}
                            </ol>
                        </details>
                    )}
                    {reply.page.next_cursor && (
                        <p>
                            More eligible matching rows exist. This source read
                            shows the first bounded page.
                        </p>
                    )}
                </section>
            )}
            <p>
                Job status is separate and is not inferred from these packets.
                No automatic reads, generated summaries or retries.
            </p>
        </section>
    );
}
