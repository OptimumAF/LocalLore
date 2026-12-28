import type { EffectV2 } from "./v2-view-model";

type Evidence = Extract<EffectV2, { effect: "believed" }>["source"];
const evidenceLabel = (source: Evidence) =>
    source.kind === "event" ? `Event #${source.value}` : `Seed ${source.value}`;
const reference = (value: number | null) =>
    value === null ? "None recorded" : `#${value}`;
type Description = { title: string; fields: [string, string | number][] };

// Describe only the typed, already observer-scoped event. These fields are
// historical effects, not a new reconstruction of today's story state.
function describe(effect: EffectV2): Description {
    switch (effect.effect) {
        case "given":
            return {
                title: "Item given",
                fields: [
                    ["Item", effect.item],
                    ["Quantity", effect.quantity],
                    ["From", effect.from],
                    ["To", effect.to],
                ],
            };
        case "consumed":
            return {
                title: "Item consumed",
                fields: [
                    ["Item", effect.item],
                    ["Actor", effect.actor],
                    ["Injury healed", effect.healed ?? "None recorded"],
                ],
            };
        case "ability_used":
            return {
                title: "Ability used",
                fields: [
                    ["Actor", effect.actor],
                    ["Ability", effect.ability],
                    ["Recorded cost", effect.cost],
                ],
            };
        case "learned":
            return {
                title: "Ability learned",
                fields: [
                    ["Actor", effect.actor],
                    ["Ability", effect.ability],
                    ["Rank", effect.rank],
                ],
            };
        case "moved":
            return {
                title: "Movement recorded",
                fields: [
                    ["Actor", effect.actor],
                    ["From", effect.from],
                    ["To", effect.to],
                ],
            };
        case "said":
            return {
                title: "Recorded statement",
                fields: [
                    ["Speaker", effect.speaker],
                    ["Audience", effect.audience.join(", ") || "None recorded"],
                    ["Statement", effect.text],
                    ["Statement source", `Event #${effect.source}`],
                ],
            };
        case "believed":
            return {
                title: "Recorded belief",
                fields: [
                    ["Believer", effect.believer],
                    ["Belief", effect.proposition],
                    ["Confidence", effect.confidence],
                    ["Source claim", reference(effect.source_claim)],
                    ["Recorded evidence", evidenceLabel(effect.source)],
                ],
            };
        case "discovered":
            return {
                title: "Discovery recorded",
                fields: [
                    ["Actor", effect.actor],
                    ["Fact reference", effect.fact],
                ],
            };
        case "promised": {
            const c = effect.commitment;
            return {
                title: "Promise recorded",
                fields: [
                    ["Commitment", effect.id],
                    ["From", c.from],
                    ["To", c.to],
                    ["Terms", c.terms],
                    ["Story time deadline", c.deadline],
                    ["Return item", c.return_item ?? "None recorded"],
                    ["Recorded evidence", evidenceLabel(c.source)],
                    ["Completion in this record", reference(c.completed_by)],
                ],
            };
        }
        case "promise_completed":
            return {
                title: "Commitment completed",
                fields: [
                    ["Commitment", effect.id],
                    ["Return event", `#${effect.return_event}`],
                ],
            };
        case "time_advanced":
            return {
                title: "Story time advanced",
                fields: [
                    ["From", effect.from],
                    ["To", effect.to],
                ],
            };
        case "creator_dialogue":
            return {
                title: "Recorded exchange",
                fields: [
                    [
                        "Recorded outcome titles",
                        effect.titles.join("\n") || "None recorded",
                    ],
                ],
            };
    }
}

export function V2EventEvidence({ effect }: { effect: EffectV2 }) {
    const { title, fields } = describe(effect);
    return (
        <div role="group" aria-label="Recorded consequence">
            <strong>{title}</strong>
            <dl className="trace-provenance event-evidence-fields">
                {fields.map(([label, value]) => (
                    <div key={label}>
                        <dt>{label}</dt>
                        <dd className="record-value">{value}</dd>
                    </div>
                ))}
            </dl>
            <details>
                <summary>Exact shared consequence record</summary>
                <pre tabIndex={0}>{JSON.stringify(effect, null, 2)}</pre>
            </details>
        </div>
    );
}
