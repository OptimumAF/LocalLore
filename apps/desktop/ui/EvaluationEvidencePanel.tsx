import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { caseOutcomes, type EvaluationController } from "./evaluation-controller";
import type { CuratedCatalog, EvaluationCase, EvaluationCheck, EvaluationReport, EvaluationTurn } from "./evaluation-model";
const json = (value: unknown) => JSON.stringify(value, null, 2);

const refusalReasons = new Map([
    ["Inventory", "Check who holds the item and whether its owner permits this action."],
    ["Location", "The action was not possible from this location."],
    ["Resource", "The player did not have enough of the required resource."],
    ["Ability", "The player did not have the required ability."],
    ["Knowledge", "The player did not know what the action required."],
    ["Rule", "The current rules or conditions did not allow the action."],
    ["UnknownReference", "The action referred to something unavailable."],
    ["ClarificationRequired", "The action needed clarification."],
    ["ModelUnavailable", "The local model was unavailable."],
]);

const object = (v: unknown): v is Record<string, unknown> =>
    !!v && typeof v === "object" && !Array.isArray(v);

// Native checkpoints pair the result and metadata arrays by position.
// Only label a turn skipped if both halves match the catalog in order.
function skippedTurns(report: EvaluationReport, row: EvaluationCase, source?: CuratedCatalog["cases"][number]) {
    if (!object(report.provenance)) return;
    const metadata = report.provenance.local_cases;
    if (!source || !Array.isArray(metadata) || metadata.length !== report.cases.length) return;
    const evidence: unknown = metadata[report.cases.indexOf(row)];
    if (!object(evidence)) return;
    const { turns, not_run } = evidence;
    const ids = source.sources.map(item => item.turn);
    const count = row.turns.length;
    if (ids.some(id => !id.trim()) || new Set(ids).size !== ids.length ||
        !Array.isArray(turns) || !Array.isArray(not_run) ||
        turns.length !== count || count + not_run.length !== ids.length ||
        row.turns.some(({ id }, i) => ids[i] !== id || turns[i]?.id !== id)) return;
    const remaining = ids.slice(count);
    if (remaining.every((id, i) => not_run[i] === id)) return remaining;
}

// Native checkpoints can surface a provider failure as Rule. Only
// attribute it to inference when the same case and turn recorded a
// failed adapter call. Never render the raw provider text.
function nativeFailure(provenance: unknown, index: number, turn: EvaluationTurn) {
    if (!object(provenance) || !Array.isArray(provenance.local_cases)) return;
    const item: unknown = provenance.local_cases[index];
    if (!object(item) || !Array.isArray(item.turns)) return;
    const evidence = item.turns.find((t: unknown) => object(t) && t.id === turn.id);
    if (!object(evidence) || evidence.execution !== "inference_failed" || !object(evidence.role_metrics)) return;
    const calls = evidence.role_metrics.records;
    if (!Array.isArray(calls)) return;
    const failed: unknown = calls[calls.length - 1];
    if (!object(failed) || failed.adapter_terminal !== "failed") return;
    if (failed.adapter_error === "invalid_request")
        return "The local model rejected the request. Check the input and context limit before rerunning this story.";
    return "The local model call failed. Check the model and rerun this story when ready.";
}

// Match the scenario's explicit pipeline assertions to the observed refusal.
// Other assertions for this turn can still fail independently.
function expectedRefusal(row: EvaluationCase, turn: EvaluationTurn): boolean {
    if (turn.phase !== "failed" || typeof turn.error !== "string" || !turn.error ||
        row.turns.filter(item => item.id === turn.id).length !== 1) return false;
    const matches = (suffix: string, value: string) => {
        const checks = row.checks.filter(check => check.id === `${turn.id}-${suffix}`);
        if (checks.length !== 1) return false;
        const [check] = checks;
        return check.turn === turn.id && check.stage === "pipeline" &&
            check.status === "passed" && check.expected === value && check.actual === value;
    };
    return matches("phase", "failed") && matches("error", turn.error);
}

function RecordedTurn({ turn }: { turn: EvaluationTurn }) {
    const input = turn.intent;
    const text =
        object(input) && input.kind === "free_text" && object(input.value)
            ? input.value.text
            : undefined;
    const repairs = turn.repairs;
    return (
        <>
            <h5>Original input</h5>
            <pre>{typeof text === "string" ? text : json(input)}</pre>
            {turn.phase === "committed" && (
                <>
                    <h5>Accepted narration</h5>
                    <pre>{turn.narration ?? "No narration recorded."}</pre>
                    <p>
                        Repairs: {typeof repairs === "number" && Number.isSafeInteger(repairs) && repairs >= 0
                            ? repairs : "not recorded"}
                    </p>
                </>
            )}
        </>
    );
}

function turnOutcome(turn: EvaluationTurn, native: boolean, expected: boolean, failure?: string): string {
    if (turn.phase === "failed") {
        if (native && failure) return `Turn failed. ${failure}`;
        const reason =
            typeof turn.error === "string" && refusalReasons.get(turn.error);
        if (expected) return reason
            ? `Expected refusal recorded (${turn.error}). ${reason}`
            : `Expected refusal recorded (${turn.error}).`;
        return reason
            ? `Turn failed. ${reason}`
            : "Turn failed. No recognized cause was recorded.";
    }
    if (turn.phase === "cancelled") return "Turn cancelled.";
    if (turn.phase !== "committed") return "No accepted turn was recorded.";

    if (turn.fallback === true)
        return "Turn accepted. Mechanical fallback supplied the narration.";
    if (turn.fallback === false && turn.narration)
        return native
            ? "Turn accepted. The local model supplied the narration."
            : "Turn accepted. The scripted scenario supplied the narration.";
    return "Turn accepted. Narration source was not recorded.";
}

type Outcomes = ReturnType<typeof caseOutcomes>;
type Result = Outcomes["turns"][number];
function compareCell(result?: Result) {
    if (!result) return "No recorded turn";
    const source = result.phase === "committed" && result.fallback === null
        ? " · narration source unknown"
        : result.fallback ? " · fallback" : "";
    return `${result.phase} · r${result.revision}${source}`;
}

const checkKey = ({ turn, stage, id }: Outcomes["checks"][number]) =>
    JSON.stringify([turn, stage, id]);

function checkIndex(row: Outcomes) {
    const turns = new Set(row.turns.map(t => t.id));
    const index = new Map<string, Outcomes["checks"][number] & { position: number }>();
    for (const [position, check] of row.checks.entries()) {
        const key = checkKey(check);
        if (index.has(key) || (check.turn !== null && !turns.has(check.turn)))
            return null;
        index.set(key, { ...check, position });
    }
    return index;
}

type ComparisonProps = {
    kept: Outcomes;
    current: Outcomes;
    inspect: (position: number) => void;
    busy: boolean;
};

function CheckChanges({ kept, current, inspect, busy }: ComparisonProps) {
    const before = checkIndex(kept);
    const after = checkIndex(current);
    if (!before || !after)
        return <p>Repeated checks or missing turn references prevent a reliable check comparison.</p>;
    const differences = [...new Set([...before.keys(), ...after.keys()])].filter(
        key => before.get(key)?.status !== after.get(key)?.status,
    );
    if (!differences.length)
        return <p>{before.size ? "All recorded check statuses match." : "Neither run recorded checks."}</p>;
    return (
        <details key={JSON.stringify([kept.run, current.run, current.id])}>
            <summary>Check differences ({differences.length})</summary>
            <p>Reference → open run. Missing checks have no recorded result.</p>
            <ul>
                {differences.map(key => {
                    const left = before.get(key), right = after.get(key);
                    const check = left ?? right;
                    if (!check) return null;
                    return (
                        <li key={key}>
                            {check.turn ?? "Story"} · {check.stage} · {check.id}{" "}
                            <strong>{left?.status ?? "missing"} → {right?.status ?? "missing"}</strong>{" "}
                            {right && (
                                <button disabled={busy} onClick={() => inspect(right.position)}>
                                    Review {right.id} in the open run
                                </button>
                            )}
                        </li>
                    );
                })}
            </ul>
        </details>
    );
}

function CaseComparison(props: ComparisonProps) {
    const { kept, current } = props;
    const before = new Map(kept.turns.map((t) => [t.id, t]));
    const after = new Map(current.turns.map((t) => [t.id, t]));
    if (before.size !== kept.turns.length || after.size !== current.turns.length)
        return <p>Repeated turn IDs prevent a reliable comparison.</p>;
    return (
        <>
            <p>
                {current.binding !== kept.binding || current.lane !== kept.lane
                    ? "Run bindings or lanes differ. Compare recorded outcomes only."
                    : "Run bindings match. The model may still respond differently."}{" "}
                Inspection below uses the open run.
            </p>
            <table>
                <caption>{current.id} · recorded outcomes by turn ID</caption>
                <thead>
                    <tr>
                        <th scope="col">Turn</th>
                        {[kept, current].map((row) => (
                            <th scope="col" key={row.run}>
                                {row === kept ? "Reference" : "Open run"} · {row.lane}
                                <small>{row.status} · {row.failed} of {row.checks.length} checks failed</small>
                            </th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {[...new Set([...before.keys(), ...after.keys()])].map((id) => {
                        const left = before.get(id), right = after.get(id);
                        return (
                            <tr key={id}>
                                <th scope="row">{id}</th>
                                <td>{compareCell(left)}</td>
                                <td>
                                    {compareCell(right)}
                                    {left && right && (
                                        <small>
                                            {left.hash === right.hash
                                                ? "State fingerprint matches"
                                                : "State fingerprint differs"}
                                        </small>
                                    )}
                                </td>
                            </tr>
                        );
                    })}
                </tbody>
            </table>
            <CheckChanges {...props} />
        </>
    );
}

export function EvaluationEvidencePanel({
    controller: c,
    context,
}: {
    controller: EvaluationController;
    context: string;
}) {
    const s = useSyncExternalStore(c.subscribe, c.get, c.get),
        status = s.curatedStatus,
        snapshot = status?.snapshot,
        report = snapshot?.report,
        selected = c.curatedSelected(),
        source = s.curatedCatalog?.cases.find(row => row.id === selected?.id),
        skipped = report && selected && snapshot?.resume_compatible
            ? skippedTurns(report, selected, source) : undefined,
        kept = s.curatedReference,
        turn = selected?.turns.find((entry) => entry.id === s.curatedTurn);
    const accepted = selected?.turns.filter(t => t.phase === "committed") ?? [];
    const mechanical = accepted.filter(t => t.fallback === true).length;
    const generated = accepted.filter(t => t.fallback === false && t.narration).length;
    const unknown = accepted.length - mechanical - generated;
    const canInspect = !!turn && source?.sources.filter(item => item.turn === turn.id).length === 1;
    const [lane, setLane] = useState<"scripted" | "native">("scripted"),
        [consent, setConsent] = useState(false);
    const focusCheck = useRef<EvaluationCheck | null>(null);
    useEffect(() => setConsent(false), [context, lane, status?.run_id]);
    const privateLens = context.endsWith("|omniscient"),
        busy = s.busy || s.curatedBusy,
        startBlocked = busy || !!s.pendingClient;
    const passed = selected?.checks.filter((check) => check.status === "passed") ?? [];
    const attention = selected?.checks.filter((check) => check.status !== "passed") ?? [];
    const renderCheck = (check: EvaluationCheck, position: number) => (
        <li
            key={JSON.stringify([checkKey(check), position])}
            tabIndex={-1}
            ref={(row) => {
                if (row && focusCheck.current === check) {
                    focusCheck.current = null;
                    const details = row.closest("details");
                    if (details) details.open = true;
                    row.focus();
                }
            }}
        >
            <button
                disabled={busy || !selected?.turns.some((t) => t.id === check.turn)}
                onClick={() => check.turn && c.curatedSelectTurn(check.turn)}
            >
                {check.id}: {check.status}
            </button>{" "}
            {check.stage}
            <pre>
                {json({ expected: check.expected, actual: check.actual })}
            </pre>
        </li>
    );
    if (!privateLens)
        return (
            <p>
                Curated private reports require the Story Lab omniscient lens.
                Inspection never grants generation knowledge.
            </p>
        );
    // A single refused turn may fail multiple assertions. Only count checks
    // actually present in this checkpoint, including partial retained runs.
    const totals = { passed: 0, failed: 0, unsupported: 0 };
    const failures = new Map<string, { count: number; caseId: string; first: EvaluationCheck }>();
    for (const row of report?.cases ?? []) {
        for (const check of row.checks) {
            totals[check.status]++;
            if (check.status !== "failed") continue;
            const group = failures.get(check.stage);
            if (group) group.count++;
            else failures.set(check.stage, { count: 1, caseId: row.id, first: check });
        }
    }
    return (
        <section
            className="curated-evaluation"
            aria-label="Curated local evaluations"
        >
            <h3>Curated synthetic stories</h3>
            <p>
                Six stories, four turn cases each. Scripted fake checks
                plumbing; local model execution remains experimental. Neither
                lane is a transcript-only or verified-memory comparison. Human
                quality accepted: false.
            </p>
            <button disabled={busy} onClick={() => void c.curatedShow()}>
                Open curated run library
            </button>
            {kept && (
                <div>
                    <p>
                        Comparing with {kept.id} · {kept.lane} · run {kept.run}.
                        This reference clears when you close results or change context.
                    </p>
                    <button onClick={() => c.clearCuratedReference()}>Clear comparison</button>
                    {report && !report.cases.some((row) => row.id === kept.id) && (
                        <p>The open run has no checkpoint for this story.</p>
                    )}
                </div>
            )}
            {s.curatedCatalog && (
                <>
                    <label>
                        Lane for new suites{" "}
                        <select
                            disabled={busy}
                            value={lane}
                            onChange={(e) =>
                                setLane(e.target.value as "scripted" | "native")
                            }
                        >
                            <option value="scripted">
                                Curated scripted fake
                            </option>
                            <option value="native">Approved local model</option>
                        </select>
                    </label>
                    {(lane === "native" || status?.lane === "native") && (
                        <>
                            <p>
                                Ordinary Play model must be unloaded. Evaluation
                                owns one isolated worker and uses the approved
                                imported model; there is no fallback to fake
                                inference.
                            </p>
                            <label>
                                <input
                                    type="checkbox"
                                    checked={consent}
                                    onChange={(e) =>
                                        setConsent(e.target.checked)
                                    }
                                />
                                I consent to bounded local inference and private
                                raw output retention for this run/resume.
                            </label>
                            <details>
                                <summary>
                                    Approved model metadata and availability
                                </summary>
                                <pre>
                                    {json({
                                        availability: s.curatedCatalog.model,
                                        approved_profile:
                                            s.curatedCatalog.approved_profile,
                                    })}
                                </pre>
                            </details>
                        </>
                    )}
                    <p>
                        Run limits: 32 admitted attempts, 96 charged roles, 30
                        minutes across invocations, 32 invocations. Unknown
                        interrupted work stays reserved. Reports/checkpoints
                        remain private; quotas block further work rather than
                        deleting them.
                    </p>
                    {s.pendingClient && !busy && (
                        <p role="status">
                            A previous run may already have started. Recover its
                            acknowledgement before starting another. Recovery
                            checks the library without starting a new run.
                        </p>
                    )}
                    <div className="evaluation-actions">
                        <button
                            disabled={startBlocked || (lane === "native" && !consent)}
                            onClick={() =>
                                void c.curatedStart(lane, null, "all", consent)
                            }
                        >
                            Run curated suite
                        </button>
                        <button
                            disabled={startBlocked || (lane === "native" && !consent)}
                            onClick={() =>
                                void c.curatedStart(lane, null, "one", consent)
                            }
                        >
                            Run one story checkpoint
                        </button>
                        <button
                            disabled={!status?.running}
                            onClick={() => void c.curatedCancel()}
                        >
                            Cancel curated work
                        </button>
                        <button
                            disabled={
                                busy ||
                                !status ||
                                snapshot?.resume_compatible === false ||
                                (status.lane === "native" &&
                                    !status.completed &&
                                    !consent)
                            }
                            onClick={() => void c.curatedResume(consent)}
                        >
                            Resume / inspect completed cache
                        </button>
                        <button
                            disabled={
                                startBlocked ||
                                !status ||
                                !selected ||
                                (status.lane === "native" && !consent)
                            }
                            onClick={() =>
                                void c.curatedStart(
                                    status!.lane,
                                    selected!.id,
                                    "all",
                                    status!.lane === "native" && consent,
                                )
                            }
                        >
                            Rerun selected story in new run
                            {status &&
                                (status.lane === "native"
                                    ? " · local model"
                                    : " · scripted fake")}
                        </button>
                        {s.pendingClient && (
                            <button
                                disabled={busy}
                                onClick={() => void c.curatedRecover()}
                            >
                                Recover original run acknowledgement
                            </button>
                        )}
                    </div>
                    <details>
                        <summary>Retained curated runs</summary>
                        <ul>
                            {s.curatedCatalog.runs.map((r) => (
                                <li key={r.run_id}>
                                    <button
                                        disabled={busy}
                                        onClick={() =>
                                            void c.curatedOpen(r.run_id)
                                        }
                                    >
                                        {r.lane} ·{" "}
                                        {r.selection ?? "six stories"} ·{" "}
                                        {r.run_id}
                                    </button>
                                </li>
                            ))}
                        </ul>
                    </details>
                </>
            )}
            <p role="status">
                {status
                    ? `${status.lane} · run ${status.run_id} · ${status.phase} · operation ${status.operation_id ?? "none"}`
                    : "Choose a curated run."}
            </p>
            {status?.running && (
                <p>
                    Runner active. Current turn/role progress is unavailable;
                    completed checkpoint progress appears when this bounded
                    invocation returns. Cancellation can abandon the current
                    four-turn story attempt; prior checkpoints and charged
                    unknown work remain.
                </p>
            )}
            {snapshot && (
                <>
                    <p>
                        {snapshot.checkpointed_stories} story {snapshot.checkpointed_stories === 1 ? "checkpoint" : "checkpoints"} ·{" "}
                        {snapshot.completed ? "checkpoint set complete" : "partial"}{" "}
                        ·{" "}
                        {snapshot.resume_compatible
                            ? "current source binding"
                            : "historical source: view only, resume refused"}
                        . This report view runs no generation or asset
                        verification.
                    </p>
                    <details>
                        <summary>Cumulative budget and source binding</summary>
                        <pre>
                            {json({
                                binding: snapshot.binding_sha256,
                                budget: snapshot.budget,
                                provenance: report?.provenance,
                            })}
                        </pre>
                    </details>
                </>
            )}
            {status?.error && (
                <p role="alert">Run {status.run_id} stopped with {status.error}.</p>
            )}
            {s.curatedError && s.curatedError !== status?.error && (
                <p role="alert">
                    {s.curatedError}. No script substitution or report deletion.
                    {s.curatedError === "UnknownEvaluationRun" && !s.pendingClient &&
                        " No matching run was found in this library. You can start a new run."}
                </p>
            )}
            {report && (
                <>
                    <p>
                        Recorded checks · {totals.passed} passed · {totals.failed} failed ·{" "}
                        {totals.unsupported} unsupported
                    </p>
                    {failures.size > 0 && (
                        <>
                            <p>One turn can fail several checks. Review the first failure in each stage.</p>
                            <ul aria-label="Failed checks by stage">
                                {[...failures].map(([stage, group]) => (
                                    <li key={stage}>
                                        <button
                                            disabled={busy}
                                            onClick={() => {
                                                focusCheck.current = group.first;
                                                c.curatedSelectCase(group.caseId);
                                                if (group.first.turn) c.curatedSelectTurn(group.first.turn);
                                            }}
                                        >
                                            First {stage.replaceAll("_", " ")} failure · {group.caseId}
                                        </button>{" "}
                                        {group.count} failed
                                    </li>
                                ))}
                            </ul>
                        </>
                    )}
                    <table>
                        <caption>Curated case results</caption>
                        <thead>
                            <tr>
                                <th>Story</th>
                                <th>Result</th>
                                <th>Checks</th>
                            </tr>
                        </thead>
                        <tbody>
                            {report.cases.map((row) => (
                                <tr key={row.id}>
                                    <th>
                                        <button
                                            disabled={busy}
                                            onClick={() =>
                                                c.curatedSelectCase(row.id)
                                            }
                                            aria-pressed={
                                                s.curatedCase === row.id
                                            }
                                        >
                                            {row.id}
                                        </button>
                                    </th>
                                    <td>{row.status}</td>
                                    <td>{row.checks.length}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                    {selected && (
                        <>
                            <h4>{selected.id}</h4>
                            <p>
                                {skipped
                                    ? `${selected.turns.length} of ${selected.turns.length + skipped.length} turns recorded.`
                                    : `${selected.turns.length} ${selected.turns.length === 1 ? "turn" : "turns"} recorded. Skipped turns could not be verified against this catalog.`}
                                {!!skipped?.length && <>
                                    {" "}Not run · {skipped.join(", ")}.
                                    Review the recorded checks before rerunning this story in a new run.
                                </>}
                            </p>
                            {status?.lane === "native" && accepted.length > 0 && (
                                <p>
                                    Narration for {accepted.length} accepted {accepted.length === 1 ? "turn" : "turns"} ·{" "}
                                    {generated} local model · {mechanical} mechanical fallback
                                    {unknown > 0 && ` · ${unknown} unreported`}.
                                    {" "}Passing the checks does not rate the writing.
                                </p>
                            )}
                            {!kept ? (
                                <button disabled={busy} onClick={() => c.keepCuratedReference()}>
                                    Keep this story for comparison
                                </button>
                            ) : selected.id !== kept.id ? (
                                report.cases.some((row) => row.id === kept.id) && (
                                    <button disabled={busy} onClick={() => c.curatedSelectCase(kept.id)}>
                                        Return to {kept.id}
                                    </button>
                                )
                            ) : status && status.run_id !== kept.run ? (
                                <CaseComparison
                                    kept={kept}
                                    current={caseOutcomes(status, selected)}
                                    busy={busy}
                                    inspect={(position) => {
                                        const check = selected.checks[position];
                                        focusCheck.current = check;
                                        c.curatedSelectTurn(check.turn ?? "");
                                    }}
                                />
                            ) : (
                                <p>Open another retained run or rerun this story to compare it.</p>
                            )}
                            {attention.length > 0 && <ul>{attention.map(renderCheck)}</ul>}
                            {passed.length > 0 && (
                                <details key={JSON.stringify([status?.run_id, selected.id])}>
                                    <summary>Passed checks ({passed.length})</summary>
                                    <ul>{passed.map(renderCheck)}</ul>
                                </details>
                            )}
                            <label>
                                Evaluated turn{" "}
                                <select
                                    disabled={busy}
                                    value={s.curatedTurn ?? ""}
                                    onChange={(e) =>
                                        c.curatedSelectTurn(e.target.value)
                                    }
                                >
                                    <option value="">Choose turn</option>
                                    {selected.turns.map((t) => (
                                        <option key={t.id} value={t.id}>
                                            {t.id} · revision {t.revision} ·{" "}
                                            {expectedRefusal(selected, t) &&
                                            !nativeFailure(report.provenance, report.cases.indexOf(selected), t)
                                                ? "expected refusal" : String(t.phase)}
                                            {t.phase === "committed" && t.fallback === true && " · mechanical fallback"}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            {turn && (
                                <p role="status">
                                    {turnOutcome(
                                        turn,
                                        status?.lane === "native",
                                        !!selected && expectedRefusal(selected, turn),
                                        selected && report
                                            ? nativeFailure(report.provenance, report.cases.indexOf(selected), turn)
                                            : undefined,
                                    )}
                                </p>
                            )}
                            {turn && <RecordedTurn turn={turn} />}
                            {turn && s.curatedEvidenceError && (
                                <p role="alert">
                                    Could not inspect {selected.id} / {turn.id} ({s.curatedEvidenceError}).
                                    The saved report is still open. Retry the inspection below.
                                </p>
                            )}
                            {turn && !canInspect && (
                                <p role="status">
                                    This turn has no unique source in the current catalog.
                                    You can still review the retained checks above.
                                </p>
                            )}
                            <div className="evaluation-actions">
                                <button
                                    disabled={busy || !canInspect}
                                    onClick={() => void c.curatedInspect()}
                                >
                                    {turn && turn.phase !== "committed"
                                        ? "Inspect evaluated profiles"
                                        : "Inspect evaluated state / accepted turn diff"}
                                </button>
                                <button
                                    disabled={busy || !canInspect}
                                    onClick={() =>
                                        void c.curatedInspect(
                                            { kind: "player" },
                                            "knowledge",
                                        )
                                    }
                                >
                                    Inspect player-visible evaluated knowledge
                                </button>
                            </div>
                            <p>
                                This opens a read-only evaluated snapshot, never
                                the live story. Full historical context,
                                prompts, schema bytes, staged plans and window
                                traces were not retained.
                            </p>
                        </>
                    )}
                </>
            )}
            {s.curatedEvidence && (
                <div className="curated-evidence">
                    <h4>Bound evaluated evidence</h4>
                    <p>
                        Run {s.curatedEvidence.run_id} · case{" "}
                        {s.curatedEvidence.evidence.case_id} · turn{" "}
                        {s.curatedEvidence.evidence.turn_id} ·{" "}
                        {s.curatedEvidence.evidence.scope.story}/
                        {s.curatedEvidence.evidence.scope.branch} · revision{" "}
                        {s.curatedEvidence.evidence.revision} · observer{" "}
                        {json(s.curatedEvidence.evidence.observer)}.
                    </p>
                    <p>
                        Canonical fingerprint{" "}
                        {s.curatedEvidence.evidence.canonical_sha256}. Exact
                        reconstruction: false. Generation grant: false.
                    </p>
                    <details>
                        <summary>D05 evaluated inspection page</summary>
                        <pre>{json(s.curatedEvidence.evidence.page)}</pre>
                    </details>
                    <details>
                        <summary>
                            Actual accepted receipt, if retained and permitted
                        </summary>
                        <pre>
                            {s.curatedEvidence.evidence.receipt
                                ? json(s.curatedEvidence.evidence.receipt)
                                : "No accepted receipt available for this turn/lens."}
                        </pre>
                    </details>
                    <details>
                        <summary>
                            D06 retained role output / hashes / metrics
                        </summary>
                        <p>
                            Historical copies only. Raw proposal or narrator
                            output is not an accepted canonical effect.
                        </p>
                        <pre>
                            {json({
                                outputs: s.curatedEvidence.evidence.outputs,
                                role_metrics:
                                    s.curatedEvidence.evidence.role_metrics,
                                missing: s.curatedEvidence.evidence.missing,
                            })}
                        </pre>
                    </details>
                </div>
            )}
        </section>
    );
}
