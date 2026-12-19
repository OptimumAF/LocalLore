import type { ReactNode } from "react";
import type { Controller } from "./controller";
import { sameScope, type State } from "./model";
import type { V2PlayState, V2Receipt } from "./v2-play-controller";
import { attemptKey, traceStages, type TraceAttempt } from "./trace-model";
import { V2ReceiptProvenance } from "./V2ReceiptProvenance";
import { fixtureActorLenses } from "./inspection-lenses";
const label = (value: string) => value.replaceAll("_", " ");
// A rejected stage can precede a successful repair or commit. Show the
// first issue in the permitted trace without inferring a final cause.
function AttemptOutcome({ attempt }: { attempt: TraceAttempt }) {
    const issue = attempt.stages.find(({ outcome }) =>
        ["rejected", "failed", "cancelled", "stale"].includes(outcome),
    );
    return (
        <>
            <div>
                {label(attempt.outcome)}
                {attempt.truncated ? " · truncated" : ""}
            </div>
            {issue && (
                <small>
                    First reported issue · {label(issue.stage)} {label(issue.outcome)}
                    {issue.error ? ` · ${label(issue.error)}` : ""}
                </small>
            )}
        </>
    );
}
const duration = (us: number) => `${(us / 1000).toFixed(2)} ms`;
const tokens = (value: { value: number; basis: string } | null) =>
    value ? `${value.value} (${value.basis})` : "Not reported";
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
function RecordedContext({
    receipt,
    observer,
}: {
    receipt: V2Receipt;
    observer: string;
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
    const counters = [
        ["Packets used", coverage.packets_used],
        ["Packets falling back to raw data", coverage.packets_fell_back],
        ["Time-span fallback packets", coverage.timespan_fallback_packets],
        ["Mandatory fallback packets", coverage.mandatory_fallback_packets],
        ["Cached event candidates", coverage.cached_event_candidates],
        ["Raw event candidates", coverage.raw_event_candidates],
    ] as const;
    if (!counters.every(([, value]) => count(value))) return unavailable;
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
            <summary>Recorded context coverage</summary>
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
const eligibilityReasons = {
    disposed: "This window is closing.",
    hidden: "Open the turn debugger first.",
    not_story_lab:
        "Open Story Lab and acknowledge spoilers to inspect this metadata.",
    not_omniscient:
        "Select the omniscient inspection lens. This does not change character knowledge.",
    source_unavailable: "A current native story snapshot is unavailable.",
    fence_unavailable:
        "The current gameplay context is not ready for a metadata read.",
    gameplay_unresolved:
        "Resolve the pending or uncertain gameplay operation first.",
    busy: "Wait for the current metadata or control operation, or cancel this pending read locally.",
    trace_unavailable:
        "Current retained trace metadata is unavailable or collection is disabled.",
    selection_unavailable:
        "Select a retained original player attempt. Missing attempts are not reconstructed.",
    context_changed:
        "The selected metadata context changed. Refresh metadata and select an attempt.",
} as const;
export function TurnDebugger({
    controller: c,
    state: s,
    memoryStatus,
    v2State,
}: {
    controller: Controller;
    state: State;
    memoryStatus?: ReactNode;
    v2State?: V2PlayState | null;
}) {
    if (!s.trace.shown) return null;
    const currentState = s === c.get();
    const t = s.trace,
        reply = c.traceReply(s),
        attempts = reply?.snapshot.attempts ?? [],
        selected = reply ? c.traceAttempt() : null,
        receipt = selected ? c.debugReceipt() : null,
        play = currentState ? (s.play ?? s.playV2) : null,
        session = currentState ? c.selected() : null,
        eligibility = c.traceNarrationValidationEligibility(),
        diagnostic = t.narrationValidation,
        privateLens =
            currentState && s.view === "lab" && s.observer === "omniscient",
        pendingQuery = privateLens && reply ? diagnostic.query : null,
        metadataStale = !!t.reply && !reply,
        diagnosticStale =
            !!pendingQuery &&
            (!play ||
                !session ||
                pendingQuery.session !== session.id ||
                pendingQuery.scope.story !== play.scope.story ||
                pendingQuery.scope.branch !== play.scope.branch ||
                pendingQuery.expected_head !== play.revision ||
                !selected ||
                pendingQuery.base_revision !== t.baseRevision ||
                selected.identity.observer !== play.player.observer ||
                selected.identity.scope.story !== pendingQuery.scope.story ||
                selected.identity.scope.branch !== pendingQuery.scope.branch ||
                pendingQuery.base_revision !==
                    selected.identity.base_revision ||
                pendingQuery.turn !== selected.identity.turn ||
                pendingQuery.attempt !== selected.identity.attempt),
        query = diagnosticStale ? null : pendingQuery,
        stale =
            metadataStale ||
            diagnosticStale ||
            t.error === "Stale" ||
            (privateLens && diagnostic.error === "Stale"),
        result = privateLens && !stale && query ? diagnostic.reply : null,
        validation = result?.status === "recorded" ? result.decision : null;
    // Compare only the native receipt already visible in this same player lens.
    // Candidate stages and replies from another session are not accepted history.
    const v2Context = v2State?.context,
        v2Candidate = v2State?.receipt,
        v2End = v2Candidate?.events.at(-1)?.sequence,
        v2Receipt =
            !stale &&
            currentState &&
            s.playV2 &&
            !s.play &&
            s.view === "play" &&
            s.observer === "player" &&
            session &&
            play &&
            reply?.observer.kind === "player" &&
            reply.head === play.revision &&
            reply.base_revision === t.baseRevision &&
            sameScope(reply.scope, play.scope) &&
            selected?.outcome === "committed" &&
            selected.identity.base_revision === t.baseRevision &&
            selected.identity.observer === play.player.observer &&
            sameScope(selected.identity.scope, play.scope) &&
            sameScope(session.scope, play.scope) &&
            v2Context?.view === "play" &&
            v2Context.observer.kind === "player" &&
            v2Context.session === session.id &&
            v2Context.player === play.player.observer &&
            v2Context.revision === play.revision &&
            sameScope(v2Context.scope, play.scope) &&
            v2State?.snapshot &&
            sameScope(v2State.snapshot.scope, play.scope) &&
            v2State.snapshot.revision === play.revision &&
            v2State.snapshot.player.observer === play.player.observer &&
            v2Candidate &&
            sameScope(v2Candidate.request.scope, play.scope) &&
            v2Candidate.request.turn === selected.identity.turn &&
            v2Candidate.request.expected_revision === selected.identity.base_revision &&
            v2End !== undefined &&
            v2End > selected.identity.base_revision &&
            v2End <= play.revision
                ? v2Candidate
                : null;
    const lens = !currentState
        ? "Unavailable"
        : s.view === "play"
          ? "Player"
          : s.observer === "omniscient"
            ? "Story Lab · omniscient"
            : `Story Lab · character ${s.observer}`;
    return (
        <section className="turn-debugger" aria-labelledby="debugger-title">
            <div className="topline">
                <h2 id="debugger-title">Turn debugger</h2>
                <button onClick={() => void c.showTrace(false)}>
                    Close debugger
                </button>
            </div>
            <p>
                Passive metadata · reads never generate, replay or change
                accepted history.
            </p>
            <p>
                <strong>{lens}</strong> · displayed head r
                {play?.revision ?? "unavailable"} · captured basis r
                {currentState ? t.baseRevision : "unavailable"}
            </p>
            {stale && (
                <p role="alert">
                    Metadata context is stale. Displayed head{" "}
                    {play ? `r${play.revision}` : "unavailable"}.
                    {query ? ` Requested head r${query.expected_head}.` : ""}{" "}
                    Reconcile gameplay, refresh metadata and select an attempt
                    before reading again.
                </p>
            )}
            <p className="muted">
                This window's Host · capture defaults off · private memory only
                · metadata is separate from explicit private capture/export.
            </p>
            <div className="trace-controls" id="trace-controls" tabIndex={-1}>
                <strong>
                    {t.enabled === null
                        ? "Capture status unknown"
                        : t.enabled
                          ? "Metadata capture enabled"
                          : "Metadata capture disabled"}
                </strong>
                <button
                    disabled={!play || t.controlBusy || t.enabled === true}
                    onClick={() => void c.controlTrace("enable")}
                >
                    Enable metadata
                </button>
                <button
                    disabled={!play || t.controlBusy || t.enabled === false}
                    onClick={() => void c.controlTrace("disable")}
                >
                    Disable & delete
                </button>
                <button
                    disabled={!play || t.controlBusy}
                    onClick={() => void c.controlTrace("clear")}
                >
                    Clear window traces
                </button>
                <button
                    disabled={!play || t.busy || t.controlBusy}
                    onClick={() => void c.readTrace()}
                >
                    Refresh metadata
                </button>
                <form
                    className="trace-controls"
                    key={JSON.stringify([
                        session?.id, play?.scope.story, play?.scope.branch,
                        play?.revision, s.view, s.observer, t.baseRevision,
                    ])}
                    onSubmit={(event) => {
                        event.preventDefault();
                        const input = event.currentTarget.elements.namedItem("revision");
                        if (play && !t.busy && !t.controlBusy && input instanceof HTMLInputElement) {
                            void c.traceBasis(input.valueAsNumber);
                        }
                    }}
                >
                    <label>
                        Captured base revision
                        <input
                            name="revision"
                            type="number"
                            min="0"
                            max={play?.revision}
                            step="1"
                            required
                            disabled={!play || t.controlBusy}
                            defaultValue={currentState ? t.baseRevision : ""}
                        />
                    </label>
                    <button type="submit" disabled={!play || t.busy || t.controlBusy}>
                        Inspect revision
                    </button>
                </form>
                {currentState && s.view === "lab" && (
                    <label>
                        Trace inspection lens
                        <select
                            value={s.observer}
                            onChange={(e) => c.setObserver(e.target.value)}
                        >
                            <option value="omniscient">
                                Omniscient · original player attempts
                            </option>
                            <option value="player">Player</option>
                            {fixtureActorLenses.map(({ id, label }) => (
                                <option key={id} value={id}>
                                    {label} · own attempts only
                                </option>
                            ))}
                        </select>
                    </label>
                )}
            </div>
            <p role="status">
                {t.error
                    ? `Metadata unavailable: ${t.error}. Refresh gameplay to reconcile a stale head, then retry.`
                    : t.controlBusy
                      ? "Updating this window's capture settings..."
                      : t.busy
                        ? "Reading scoped metadata..."
                        : reply?.snapshot.status === "disabled"
                          ? "Capture is off. Earlier work cannot be reconstructed as an exact trace."
                          : attempts.length
                            ? "Bounded metadata window; absent stages and evicted attempts are not reconstructed."
                            : "No retained attempts match this session, observer and base revision. This does not prove the turn did not run."}
            </p>
            <section
                className="trace-detail"
                aria-labelledby="narration-validation-title"
            >
                <h3 id="narration-validation-title">
                    Selected narration validation
                </h3>
                <div className="trace-controls">
                    <button
                        disabled={
                            !privateLens || !reply || !eligibility.allowed
                        }
                        onClick={() => void c.readTraceNarrationValidation()}
                    >
                        Read selected narration validation
                    </button>
                    <button
                        disabled={
                            !privateLens ||
                            !query ||
                            diagnostic.status !== "pending"
                        }
                        onClick={() => c.cancelTraceNarrationValidation()}
                    >
                        Cancel metadata read locally
                    </button>
                </div>
                {!query && session && play && (
                    <p className="scope">
                        Local selection · story {play.scope.story} · branch{" "}
                        {play.scope.branch} · session {session.id}
                        {" · "}displayed head r{play.revision} · selected basis
                        r{t.baseRevision} · turn{" "}
                        {selected?.identity.turn ?? "none"} · attempt{" "}
                        {selected?.identity.attempt ?? "none"} · {lens}
                    </p>
                )}
                {query && (
                    <p className="scope">
                        Story {query.scope.story} · branch {query.scope.branch}{" "}
                        · session {query.session}
                        {" · "}displayed head{" "}
                        {play ? `r${play.revision}` : "unavailable"}
                        {" · "}read head r{query.expected_head} · original basis
                        r{query.base_revision}
                        {" · "}turn {query.turn} · attempt {query.attempt}
                        {" · "}original player observer{" "}
                        {selected?.identity.observer ?? "unavailable"}
                        {" · "}generation grant false
                    </p>
                )}
                <p role="status">
                    {!privateLens
                        ? "Narration validation metadata is unavailable in this lens. Use acknowledged Story Lab omniscient inspection."
                        : diagnostic.status === "refused"
                          ? `Metadata read refused: ${diagnostic.error ?? "Transport"}. No decision is displayed.`
                          : stale
                            ? "Narration validation is unavailable for the changed context. No old decision is displayed."
                            : diagnostic.status === "pending"
                              ? "Metadata read pending. This does not report model execution or a completed validator."
                              : diagnostic.status === "cancelled"
                                ? "Metadata read cancelled locally. The native read may finish; no gameplay or native cancellation is claimed."
                                : diagnostic.status === "recorded" && validation
                                  ? "Recorded narration validation decision for this exact attempt."
                                  : diagnostic.status === "unavailable" &&
                                      result?.status === "unavailable"
                                    ? "The Host reports this exact attempt's optional narration validation metadata unavailable. No specific cause is known."
                                    : diagnostic.status === "unavailable"
                                      ? "Narration validation is unavailable in the current local context. No Host cause is inferred."
                                      : "No narration validation read has been requested for this selection."}
                </p>
                {!eligibility.allowed && eligibility.reason && (
                    <p className="muted">
                        {eligibilityReasons[eligibility.reason]}
                    </p>
                )}
                {validation && (
                    <dl className="trace-provenance">
                        <div>
                            <dt>Validation outcome</dt>
                            <dd>{validation.outcome}</dd>
                        </div>
                        <div>
                            <dt>Validation error</dt>
                            <dd>{validation.error ?? "None"}</dd>
                        </div>
                        <div>
                            <dt>Retained reason code</dt>
                            <dd>{validation.reason ?? "None"}</dd>
                        </div>
                    </dl>
                )}
                <p className="muted">
                    This decision is separate from final commit, canonical
                    effects and quality. A rejected narration may commit
                    mechanical fallback; an accepted validation may later
                    cancel. Absence is not reconstructed. Inspection grants no
                    character knowledge or generation access.
                </p>
                {s.playV2 && (
                    <p>
                        Receipt comparison is limited to a retained native receipt
                        in the original player view. Legacy inspection is
                        unavailable for this timeline.
                    </p>
                )}
            </section>
            {reply && attempts.length > 0 && (
                <>
                    <table className="query-table trace-attempts">
                        <caption>
                            Retained attempts · basis r{reply.base_revision} ·
                            metadata head r{reply.head}
                        </caption>
                        <thead>
                            <tr>
                                <th scope="col">Original turn / observer</th>
                                <th scope="col">Attempt</th>
                                <th scope="col">Outcome</th>
                                <th scope="col">Elapsed</th>
                            </tr>
                        </thead>
                        <tbody>
                            {attempts.map((a) => (
                                <tr key={attemptKey(a)}>
                                    <th scope="row">
                                        <button
                                            aria-pressed={
                                                attemptKey(a) === t.selected
                                            }
                                            onClick={() =>
                                                c.selectTrace(attemptKey(a))
                                            }
                                        >
                                            {a.identity.turn}
                                            <small>
                                                {a.identity.observer} ·{" "}
                                                {a.identity.scope.story} /{" "}
                                                {a.identity.scope.branch}
                                            </small>
                                        </button>
                                    </th>
                                    <td>{a.identity.attempt}</td>
                                    <td>
                                        <AttemptOutcome attempt={a} />
                                    </td>
                                    <td>{duration(a.elapsed_us)}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                    {selected && (
                        <div className="trace-detail">
                            <h3>Observed stages · {selected.identity.turn}</h3>
                            <p>
                                Attempt {selected.identity.attempt} · original
                                observer {selected.identity.observer} · basis r
                                {selected.identity.base_revision} ·{" "}
                                {label(selected.outcome)}
                                {selected.truncated
                                    ? " · capture truncated"
                                    : ""}
                            </p>
                            <table className="query-table">
                                <caption>
                                    Recorded intervals and counts; zero counts
                                    are displayed as reported
                                </caption>
                                <thead>
                                    <tr>
                                        <th scope="col">Stage</th>
                                        <th scope="col">Outcome / category</th>
                                        <th scope="col">Interval</th>
                                        <th scope="col">Counts</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {selected.stages.map((r, i) => (
                                        <tr key={i}>
                                            <th scope="row">
                                                {label(r.stage)}
                                            </th>
                                            <td>
                                                {label(r.outcome)}
                                                <small>
                                                    {r.error
                                                        ? `Category: ${label(r.error)}`
                                                        : "No recorded error category"}
                                                </small>
                                            </td>
                                            <td>
                                                Start {duration(r.started_us)}
                                                <small>
                                                    Duration{" "}
                                                    {duration(r.duration_us)}
                                                </small>
                                            </td>
                                            <td>
                                                {r.counts.eligible_records}{" "}
                                                eligible · {r.counts.operations}{" "}
                                                operations · {r.counts.repairs}{" "}
                                                repairs
                                                <small>
                                                    Input:{" "}
                                                    {tokens(
                                                        r.counts.input_tokens,
                                                    )}{" "}
                                                    · Output:{" "}
                                                    {tokens(
                                                        r.counts.output_tokens,
                                                    )}
                                                </small>
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                            <details>
                                <summary>
                                    Stages with no retained capture
                                </summary>
                                <p>
                                    {traceStages
                                        .filter(
                                            (stage) =>
                                                !selected.stages.some(
                                                    (r) => r.stage === stage,
                                                ),
                                        )
                                        .map(label)
                                        .join(", ") ||
                                        "All stage kinds have a retained record."}{" "}
                                    Missing records do not prove why work was
                                    skipped.
                                </p>
                            </details>
                            <details>
                                <summary>Runtime and prompt provenance</summary>
                                <dl className="trace-provenance">
                                    {Object.entries(selected.provenance).map(
                                        ([k, v]) => (
                                            <div key={k}>
                                                <dt>{label(k)}</dt>
                                                <dd>{v ?? "Not captured"}</dd>
                                            </div>
                                        ),
                                    )}
                                </dl>
                            </details>
                            {selected.outcome !== "committed" ? (
                                <p>
                                    This attempt has no confirmed commit. A retry
                                    can use the same turn ID. Select a committed
                                    attempt to check for a matching receipt.
                                </p>
                            ) : v2Receipt ? (
                                <div>
                                    <h3>Separate accepted evidence</h3>
                                    <p>
                                        Matching native receipt at r
                                        {v2Receipt.events.at(-1)?.sequence}.{" "}
                                        {v2Receipt.events.length} accepted event(s).
                                        Narration is display text, separate from
                                        canonical effects.
                                    </p>
                                    <p>{v2Receipt.narration}</p>
                                    <V2ReceiptProvenance receipt={v2Receipt} />
                                    <RecordedContext
                                        receipt={v2Receipt}
                                        observer={selected.identity.observer}
                                    />
                                    <details>
                                        <summary>Accepted proposal and events</summary>
                                        <pre>
                                            {JSON.stringify(
                                                {
                                                    proposal: v2Receipt.proposal,
                                                    events: v2Receipt.events,
                                                },
                                                null,
                                                2,
                                            )}
                                        </pre>
                                    </details>
                                    <p>
                                        Use Inspect accepted turn changes in the
                                        native receipt panel to view the permitted
                                        state diff.
                                    </p>
                                </div>
                            ) : receipt ? (
                                <div>
                                    <h3>Separate accepted evidence</h3>
                                    <p>
                                        Matching canonical receipt at r
                                        {receipt.events.at(-1)?.sequence}.{" "}
                                        {receipt.events.length} accepted
                                        event(s). Narration is display text,
                                        separate from canonical effects.
                                    </p>
                                    <p>{receipt.narration}</p>
                                    <button
                                        onClick={() =>
                                            void c.traceToInspection()
                                        }
                                    >
                                        Compare accepted turn & provenance
                                    </button>
                                </div>
                            ) : (
                                <p>
                                    No matching permitted canonical receipt is
                                    linked in this view. A ready candidate or
                                    trace is not proof of commit.
                                </p>
                            )}
                        </div>
                    )}
                </>
            )}
            {currentState && memoryStatus}
            <details className="trace-limits" open>
                <summary>Unavailable evidence & retention</summary>
                <p>
                    This metadata API contains no context text, raw proposals,
                    prompts or model output.{" "}
                    {s.playV2
                        ? "Private capture and legacy inspection are unavailable through this metadata surface."
                        : "Story Lab omniscient inspection can explicitly opt into separate future-attempt private capture."}{" "}
                    Model hidden reasoning is unavailable.
                </p>
                <p>
                    Private capture and exact export require separate consent.
                    Pause/step and generation rerun are unavailable. Accepted
                    history{" "}
                    {s.playV2
                        ? "is not reconstructed by this metadata debugger."
                        : "can be inspected through Memory & evidence without an LLM."}
                </p>
                <p>
                    At most 32 attempts / 24 stages per attempt / 64 KiB per
                    reply. Traces are session-owned in this window's Host;
                    close/restart, disable, clear or eviction can remove them.
                    No exact reconstruction. Character inspection never relabels
                    a player attempt.
                </p>
            </details>
        </section>
    );
}
