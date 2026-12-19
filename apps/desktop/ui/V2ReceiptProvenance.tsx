import type { V2Receipt } from "./v2-play-controller";
import type { PlaySnapshotV2 } from "./v2-view-model";

// A private utterance is not an answer from the lender. Read only the
// player's inventory at this exact turn, never a later snapshot as history.
export function ReceiptLoans({
    receipt,
    snapshot,
}: {
    receipt: V2Receipt;
    snapshot: PlaySnapshotV2;
}) {
    const [event] = receipt.events;
    const { intent } = receipt.request;
    if (
        receipt.events.length !== 1 ||
        event.sequence !== snapshot.revision ||
        intent.kind !== "free_text" ||
        intent.value.kind !== "dialogue"
    )
        return null;
    const { outcome, witnesses } = event;
    const player = snapshot.player.observer;
    if (
        outcome.effect !== "said" ||
        outcome.speaker !== player ||
        outcome.source !== event.sequence ||
        outcome.text !== intent.value.text ||
        !Array.isArray(outcome.audience) ||
        outcome.audience.length !== 1
    )
        return null;
    const [listener] = outcome.audience;
    if (
        typeof listener !== "string" ||
        listener === player ||
        witnesses.length !== 2 ||
        !witnesses.includes(player) ||
        !witnesses.includes(listener)
    )
        return null;
    const loans = Object.entries(snapshot.inventory).filter(
        ([, item]) => item.owner === player && item.return_to === listener && item.quantity > 0,
    );
    if (!loans.length) return null;
    return (
        <aside aria-label="Open loans with this listener">
            <h4>Open loans with this listener · r{snapshot.revision}</h4>
            <ul>
                {loans.map(([id, item]) => (
                    <li key={id}>
                        {id} · quantity {item.quantity} · return to {listener}
                    </li>
                ))}
            </ul>
            <p>Still in your inventory. This turn records no return or lender decision.</p>
        </aside>
    );
}

export function listenerAttribution(receipt: V2Receipt) {
    const play = receipt.play;
    const [event] = receipt.events;
    if (
        !play ||
        play.fallback !== false ||
        !record(play.narration) ||
        typeof play.narration.speaker !== "string" ||
        play.narration.text !== receipt.narration ||
        receipt.events.length !== 1 ||
        !event.witnesses.includes(play.narration.speaker)
    ) return null;
    if (play.prompt_version === "locallore-recipient-reply-v1") {
        if (event.outcome.effect !== "given" || event.outcome.to !== play.narration.speaker ||
            event.outcome.quantity !== 1 || event.outcome.from === event.outcome.to ||
            receipt.request.intent.kind !== "free_text" || receipt.request.intent.value.kind !== "action" ||
            typeof event.outcome.item !== "string" || typeof event.outcome.from !== "string" ||
            !event.witnesses.includes(event.outcome.from)) return null;
        return { speaker: play.narration.speaker, quote: false, received: event.outcome.item };
    } else if (play.prompt_version !== "locallore-direct-listener-v1" ||
        event.outcome.effect !== "said" ||
        !Array.isArray(event.outcome.audience) ||
        event.outcome.audience.length !== 1 ||
        event.outcome.audience[0] !== play.narration.speaker
    ) return null;
    return {
        speaker: play.narration.speaker,
        received: null,
        quote: receipt.narration.startsWith("“") && receipt.narration.endsWith("”"),
    };
}

export function V2ReceiptProvenance({ receipt }: { receipt: V2Receipt }) {
    const play = receipt.play;
    if (!play) return <p>Play provenance was not recorded for this receipt.</p>;

    const interpretation = play.interpretation;
    const boundedSelection =
        interpretation === "model_selected" ||
        interpretation === "grounded_fallback";
    const profile = play.profile;
    const profileId =
        profile &&
        typeof profile === "object" &&
        "id" in profile &&
        typeof profile.id === "string"
            ? profile.id
            : "Not recorded";
    const listener = listenerAttribution(receipt);
    const narration = listener
        ? listener.quote ? "Model selected your exact earlier words" : "Local model reply"
        : boundedSelection
        ? play.fallback === true
            ? "Authored reply fallback"
            : "Authored wording"
        : play.fallback === true
          ? "Mechanical fallback narration"
          : play.fallback === false
            ? "No mechanical narration fallback recorded"
            : "Not recorded";
    const selection =
        interpretation === "model_selected"
            ? "Model selected the accepted action or reply"
            : interpretation === "grounded_fallback"
              ? "Grounded fallback selected the accepted action or reply"
              : "No bounded selection recorded";

    return (
        <dl className="trace-provenance">
            <div>
                <dt>Narration source</dt>
                <dd>{narration}</dd>
            </div>
            <div>
                <dt>Bounded interpretation</dt>
                <dd>{selection}</dd>
            </div>
            <div>
                <dt>Recorded repairs</dt>
                <dd>
                    {typeof play.repairs === "number" ? play.repairs : "Not recorded"}
                </dd>
            </div>
            <div>
                <dt>Recorded inference profile</dt>
                <dd>{profileId}</dd>
            </div>
        </dl>
    );
}

const label = (value: string) => value.replaceAll("_", " ");
const record = (value: unknown): value is Record<string, unknown> =>
    !!value && typeof value === "object" && !Array.isArray(value);
const count = (value: unknown): value is number =>
    typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
const fallbackReasons = [
    "missing",
    "budget",
    "malformed",
    "unsupported",
    "binding",
    "gap",
    "overlap",
    "open_tail_before_end",
    "unprovable_closure",
    "source_mismatch",
];
const recordedReason = (value: unknown) =>
    value === null ||
    (typeof value === "string" && fallbackReasons.includes(value));
export function RecordedContext({
    receipt,
    observer,
    domain,
    title = "Recorded context coverage",
}: {
    receipt: V2Receipt;
    observer: string;
    domain: 1 | 2;
    title?: string;
}) {
    const context = receipt.play?.context;
    const policy = receipt.play?.context_policy;
    const unavailable = <p>Recorded context coverage is unavailable for this receipt.</p>;
    if (
        !record(context) ||
        !record(context.scope) ||
        !record(context.coverage) ||
        !((context.version === 1 && context.compiler_version === 1) ||
            ((context.version === 2 || context.version === 3) && context.compiler_version === 2)) ||
        context.scope.story !== receipt.request.scope.story ||
        context.scope.branch !== receipt.request.scope.branch ||
        context.head !== receipt.request.expected_revision ||
        context.observer !== observer ||
        !recordedReason(context.source_fallback_reason) ||
        (policy !== undefined && policy !== "state_relevant_memory_v1" && policy !== "state_recent_transcript_v1")
    )
        return unavailable;
    const coverage = context.coverage;
    const { mode, set_fallback_reason, covered_through, raw_delta_after } = coverage;
    if (
        (mode !== "raw" && mode !== "verified") ||
        !recordedReason(set_fallback_reason) ||
        !count(covered_through) ||
        covered_through > receipt.request.expected_revision ||
        raw_delta_after !== covered_through ||
        (mode === "raw" && (set_fallback_reason === null || covered_through !== 0)) ||
        (mode === "verified" && (set_fallback_reason !== null || context.source_fallback_reason !== null))
    )
        return unavailable;
    const {
        packets_used,
        packets_fell_back,
        timespan_fallback_packets,
        mandatory_fallback_packets,
    } = coverage;
    // The V2 gateway preserves optional historical metadata as bounded data.
    // Never convert contradictory counts into a claim of actor memory use.
    if (
        !count(packets_used) ||
        !count(packets_fell_back) ||
        !count(timespan_fallback_packets) ||
        !count(mandatory_fallback_packets) ||
        !count(coverage.cached_event_candidates) ||
        !count(coverage.raw_event_candidates) ||
        packets_used > coverage.cached_event_candidates ||
        (packets_used === 0 && coverage.cached_event_candidates !== 0) ||
        timespan_fallback_packets + mandatory_fallback_packets > packets_fell_back ||
        (mode === "raw" && (
            packets_used !== 0 || timespan_fallback_packets !== 0 ||
            mandatory_fallback_packets !== 0
        )) ||
        (context.version === 3 && (
            domain !== 2 || policy !== "state_relevant_memory_v1" ||
            mode !== "verified" || covered_through === 0 || timespan_fallback_packets !== 0
        )) ||
        (context.version === 2 && mode === "verified" &&
            (domain !== 1 || policy === "state_recent_transcript_v1"))
    )
        return unavailable;
    const counters = [
        ["Packets used", coverage.packets_used],
        ["Packets falling back to raw data", coverage.packets_fell_back],
        ["Time-span fallback packets", coverage.timespan_fallback_packets],
        ["Mandatory fallback packets", coverage.mandatory_fallback_packets],
        ["Cached event candidates", coverage.cached_event_candidates],
        ["Raw event candidates", coverage.raw_event_candidates],
    ] as const;
    const reason = (value: unknown) =>
        typeof value === "string" ? label(value) : "None recorded";
    const fields = [
        ["Historical context basis", `r${receipt.request.expected_revision} · ${observer}`],
        ["Record / compiler version", `${context.version} / ${context.compiler_version}`],
        ["Context policy", typeof policy === "string" ? label(policy) : "Not recorded"],
        ["Coverage mode", mode === "verified" ? "Verified proof accepted" : "Raw history"],
        ["Source rejection", reason(context.source_fallback_reason)],
        ["Compiler fallback", reason(set_fallback_reason)],
        ["Covered through revision", covered_through],
        ["Raw delta after revision", covered_through],
        ...counters,
    ] as const;
    return (
        <details>
            <summary>{title}</summary>
            <p>
                {mode === "raw"
                    ? "The compiler used raw history."
                    : context.version === 3
                      ? `Player memory proof accepted through r${covered_through}.`
                      : `Memory proof accepted through r${covered_through}.`}{" "}
                {packets_used === 0
                    ? "No cached packets were used."
                    : `Cached packets used by the compiler: ${packets_used}.`}
            </p>
            <dl className="trace-provenance">
                {fields.map(([name, value]) => (
                    <div key={name}>
                        <dt>{name}</dt>
                        <dd>{String(value)}</dd>
                    </div>
                ))}
            </dl>
            <p>
                These recorded counts describe the original compiler call.
                Verified coverage can still fall back for individual packets.
                Selected source IDs and reasons are unavailable in this receipt.
                Candidate counts do not establish which records reached the model.
            </p>
        </details>
    );
}
