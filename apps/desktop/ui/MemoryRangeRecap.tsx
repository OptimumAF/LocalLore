import type {
    MemoryEntryPage,
    MemoryEntryValue,
    MemoryPacketDescriptor,
    MemorySourceRef,
} from "./memory-inspection-model";
import { memorySourceIdentity } from "./memory-inspection-model";

// An event is evidence of the accepted effect, never of a later world state.
function describe(value: MemoryEntryValue): string {
    if (value.class === "observed_time_span")
        return `Observed time advanced from ${value.from} to ${value.to}.`;
    const e = value.event.outcome;
    switch (e.effect) {
        case "said":
            return `${e.speaker} said: “${e.text}”`;
        case "believed":
            return `${e.believer} held a belief (${e.confidence}): “${e.proposition}”`;
        case "given":
            return `${e.from} gave ${e.to} ${e.quantity} × ${e.item}.`;
        case "consumed":
            return `${e.actor} used ${e.item}.`;
        case "ability_used":
            return `${e.actor} used ability ${e.ability}.`;
        case "learned":
            return `${e.actor} learned ${e.ability} at rank ${e.rank}.`;
        case "moved":
            return `${e.actor} moved from ${e.from} to ${e.to}.`;
        case "discovered":
            return `${e.actor} discovered ${e.fact}.`;
        case "promised": {
            const { from, to, terms } = e.commitment;
            return `${from} promised ${to}: “${terms}”`;
        }
        case "promise_completed":
            return `Promise ${e.id} was fulfilled.`;
        case "time_advanced":
            return `Time advanced from ${e.from} to ${e.to}.`;
        case "creator_dialogue":
            return "Recorded dialogue.";
    }
}

export function MemoryRangeRecap({
    pages,
    packet,
    enabled,
    read,
}: {
    pages: readonly MemoryEntryPage[];
    packet: MemoryPacketDescriptor;
    enabled: boolean;
    read: (page: MemoryEntryPage, ref: MemorySourceRef) => void;
}) {
    if (!pages.length || packet.entry_count === 0) return null;
    const groups = new Map<
        string,
        {
            label: string;
            lines: {
                page: MemoryEntryPage;
                index: number;
                value: MemoryEntryValue;
            }[];
        }
    >();
    let seen = 0;
    for (const page of pages) {
        for (const row of page.rows) {
            const v = row.value;
            const turn = v.class === "observation" ? v.event : null;
            const key = turn
                ? JSON.stringify([
                      turn.scope.story,
                      turn.scope.branch,
                      turn.turn,
                  ])
                : row.index.toString();
            const group = groups.get(key) ?? {
                label: turn
                    ? `Turn ${turn.turn} · ${turn.scope.branch}`
                    : "Observed time",
                lines: [],
            };
            group.lines.push({ page, index: row.index, value: v });
            groups.set(key, group);
            seen++;
        }
    }
    const last = pages.at(-1)!;
    return (
        <details className="memory-range" style={{ overflowWrap: "anywhere" }}>
            <summary>
                Revision recap · {packet.from_exclusive + 1}–
                {packet.through_revision} ·{" "}
                {last.next_cursor ? "Partial" : "All packet entries"}
            </summary>
            <p>
                Player-visible entries for {last.observer} on {last.scope.story}{" "}
                / {last.scope.branch}. Read {seen} of {packet.entry_count}{" "}
                entries from {packet.receipt_count} accepted turns.
                {last.next_cursor &&
                    " Read the next entry page to extend this recap. A turn may continue there."}
                {packet.through_revision < last.head &&
                    ` Later revisions through ${last.head} are outside this packet.`}
            </p>
            <p>
                Statements and beliefs record what someone said or thought at
                the time.
            </p>
            {[...groups].map(([id, group]) => (
                <section key={id}>
                    <h4>{group.label}</h4>
                    <ul>
                        {group.lines.map(({ page, index, value }) => (
                            <li key={index}>
                                <bdi style={{ whiteSpace: "pre-wrap" }}>
                                    {describe(value)}
                                </bdi>{" "}
                                {(value.class === "observation"
                                    ? [value.source]
                                    : value.source_events
                                ).map((ref) => (
                                    <button
                                        key={memorySourceIdentity(ref)}
                                        disabled={!enabled}
                                        onClick={() => read(page, ref)}
                                    >
                                        View {ref.scope.story} /{" "}
                                        {ref.scope.branch} · event{" "}
                                        {ref.sequence}
                                    </button>
                                ))}
                            </li>
                        ))}
                    </ul>
                </section>
            ))}
        </details>
    );
}
