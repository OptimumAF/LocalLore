import { memorySourceIdentity } from "./memory-inspection-model";
import type {
    MemoryEntryPage,
    MemorySourceRef,
} from "./memory-inspection-model";

type Citation = {
    source: MemorySourceRef;
    text: string;
};

// Use only accepted effects already visible to this player. A witness or a
// participant isn't necessarily the person who spoke, acted or held a belief.
function actorsInPage(page: MemoryEntryPage) {
    const actors = new Map<string, Citation[]>();
    for (const { value } of page.rows) {
        if (value.class !== "observation") continue;
        const { event, source } = value;
        if (!event.witnesses.includes(page.observer)) continue;
        const add = (actor: string, text: string) => {
            const lines = actors.get(actor) ?? [];
            lines.push({ source, text });
            actors.set(actor, lines);
        };
        const outcome = event.outcome;
        switch (outcome.effect) {
            case "said":
                add(outcome.speaker, `Statement: “${outcome.text}”`);
                break;
            case "believed":
                add(
                    outcome.believer,
                    `Belief (${outcome.confidence}): “${outcome.proposition}”`,
                );
                break;
            case "given": {
                const what = `${outcome.quantity} × ${outcome.item}`;
                add(outcome.from, `Gave ${what} to ${outcome.to}.`);
                if (outcome.from !== outcome.to)
                    add(outcome.to, `Received ${what} from ${outcome.from}.`);
                break;
            }
            case "moved":
                add(
                    outcome.actor,
                    `Moved from ${outcome.from} to ${outcome.to}.`,
                );
                break;
            case "consumed":
                add(outcome.actor, `Used ${outcome.item}.`);
                break;
            case "ability_used":
                add(outcome.actor, `Used ability ${outcome.ability}.`);
                break;
            case "learned":
                add(
                    outcome.actor,
                    `Learned ${outcome.ability} at rank ${outcome.rank}.`,
                );
                break;
            case "discovered":
                add(outcome.actor, `Discovered ${outcome.fact}.`);
                break;
            case "promised": {
                const { from, to, terms } = outcome.commitment;
                add(from, `Promised ${to}: “${terms}”`);
                if (from !== to)
                    add(to, `Received a promise from ${from}: “${terms}”`);
                break;
            }
        }
    }
    return actors;
}

export function MemoryActorRecap({
    page,
    through,
    enabled,
    read,
}: {
    page: MemoryEntryPage;
    through: number;
    enabled: boolean;
    read: (source: MemorySourceRef) => void;
}) {
    const actors = actorsInPage(page);
    if (!actors.size) return null;
    return (
        <details className="actor-recap" style={{ overflowWrap: "anywhere" }}>
            <summary>Actor recap for this page</summary>
            <p>
                Player-visible history for {page.observer}. This packet ends at
                revision {through} of {page.head}. This page shows{" "}
                {page.rows.length} of {page.total} packet entries. Statements
                and beliefs describe what someone said or thought at the time.
                Only events with an identified actor appear here.
            </p>
            {[...actors].map(([id, lines]) => (
                <section key={id} aria-label={`Recorded activity for ${id}`}>
                    <h4>
                        {id} · {lines.length}{" "}
                        {lines.length === 1 ? "event" : "events"}
                    </h4>
                    <ol>
                        {lines.map(({ source, text }) => (
                            <li key={memorySourceIdentity(source)}>
                                <bdi style={{ whiteSpace: "pre-wrap" }}>
                                    {text}
                                </bdi>{" "}
                                <button
                                    disabled={!enabled}
                                    onClick={() => read(source)}
                                >
                                    View {source.scope.story} /{" "}
                                    {source.scope.branch} · event{" "}
                                    {source.sequence}
                                </button>
                            </li>
                        ))}
                    </ol>
                </section>
            ))}
        </details>
    );
}
