//! Native Host policy plumbing. Synthetic providers, no model or durability claim.
#![cfg(feature = "host")]

use locallore::{
    context_compiler::ContextPolicy,
    contracts::*,
    engine::{AcceptedHistoryBasis, Engine},
    host::{DraftDisposition, Host, Persistence, ProviderFactory, SavedTurn, WorkspaceSummary},
    inference::*,
    play::PlayProfile,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    task::Poll,
    time::Duration,
};

fn profile() -> PlayProfile {
    PlayProfile {
        id: "synthetic-host-policy".into(),
        model_sha256: "a".repeat(64),
        runtime_revision: "b".repeat(40),
        template_sha256: "c".repeat(64),
        worker_sha256: "d".repeat(64),
        profile_manifest_sha256: "e".repeat(64),
        context_tokens: 4096,
        director_tokens: 350,
        narrator_tokens: 350,
        deadline_ms: 5000,
        repair_limit: 1,
    }
}
fn call(host: &Host, command: Value) -> Value {
    host.call(&serde_json::to_vec(&json!({"version":1,"command":command})).unwrap())
}
fn session(host: &Host) -> (String, Scope) {
    let reply = call(host, json!({"op":"create","seed":"lantern-quay-v1"}));
    assert_eq!(reply["status"], "ok", "{reply}");
    (
        reply["data"]["session"].as_str().unwrap().into(),
        serde_json::from_value(reply["data"]["scope"].clone()).unwrap(),
    )
}
fn request(scope: &Scope, turn: &str, head: u64) -> Request {
    Request {
        version: 1,
        scope: scope.clone(),
        turn: turn.into(),
        expected_revision: head,
        intent: Intent::FreeText {
            kind: PlayInputKind::Action,
            text: "I wait for one tide tick.".into(),
        },
    }
}
fn submit(host: &Host, session: &str, request: &Request) -> Value {
    call(
        host,
        json!({"op":"submit","session":session,"request":request,"mode":"accepted"}),
    )
}
fn operation(host: &Host, session: &str, request: &Request, op: &str) -> Value {
    call(
        host,
        json!({"op":op,"session":session,"scope":request.scope,"turn":request.turn}),
    )
}

#[derive(Clone, Default)]
struct Seen(Arc<Mutex<Vec<GenerationRequest>>>);
impl Seen {
    fn requests(&self) -> Vec<GenerationRequest> {
        self.0.lock().unwrap().clone()
    }
    fn factory(&self) -> ProviderFactory {
        let seen = self.clone();
        Arc::new(move || Box::new(Script { seen: seen.clone() }))
    }
}
struct Script {
    seen: Seen,
}
impl InferenceProvider for Script {
    fn poll(&mut self, r: &GenerationRequest, _: &Cancellation) -> Poll<Result<Vec<u8>, Error>> {
        self.seen.0.lock().unwrap().push(r.clone());
        let Input::Structured { role, .. } = &r.input else {
            panic!("actual current structured role required")
        };
        Poll::Ready(Ok(serde_json::to_vec(&match role.as_str() {
            "director" => json!({"commands":[{"op":"wait","ticks":1}]}),
            "narrator" => json!({"text":"You pause as a tide tick passes.","event_ids":[r.revision + 1],"speaker":"narrator"}),
            other => panic!("unexpected role {other}"),
        }).unwrap()))
    }
}
fn prompts(seen: &Seen) -> (String, String) {
    let requests = seen.requests();
    assert_eq!(
        requests.len(),
        2,
        "one actual director and one actual narrator"
    );
    let prompt = |index: usize, expected: &str| match &requests[index].input {
        Input::Structured { role, prompt, .. } => {
            assert_eq!(role, expected);
            prompt.clone()
        }
        _ => panic!("structured role required"),
    };
    (prompt(0, "director"), prompt(1, "narrator"))
}
fn assert_record(reply: &Value, policy: ContextPolicy) {
    assert_eq!(reply["status"], "ok", "{reply}");
    assert_eq!(reply["data"]["phase"], "committed", "{reply}");
    let record = &reply["data"]["receipt"]["play"];
    assert_eq!(record["prompt_version"], "locallore-play-v2.5");
    assert_eq!(
        record["policy"],
        "grounded-prose-v2.5-whole-evidence-words-v1"
    );
    assert_eq!(
        record["context_policy"],
        serde_json::to_value(policy).unwrap()
    );
    assert_eq!(record["context"]["version"], 2);
    assert_eq!(record["context"]["compiler_version"], 2);
}
fn assert_prompt_policy(seen: &Seen, policy: ContextPolicy) {
    let (director, narrator) = prompts(seen);
    assert!(director.contains("\"compiler_version\":2"));
    assert_eq!(
        director.contains("transcript_unit"),
        policy == ContextPolicy::StateRecentTranscriptV1
    );
    for excluded in [
        "PUBLIC_OLD_HISTORY",
        "SECRET-TIDE-731",
        "optional_records",
        "transcript_unit",
        "player_text",
    ] {
        assert!(!narrator.contains(excluded), "narrator contains {excluded}");
    }
}

fn history_engine() -> Engine {
    let seed: Seed =
        serde_json::from_str(include_str!("../../../fixtures/lantern_quay.json")).unwrap();
    let mut engine = Engine::new(seed).unwrap();
    for index in 0..12 {
        let r = engine.request(
            &format!("history-{index}"),
            Intent::Actions(vec![Command::Say {
                text: format!("PUBLIC_OLD_HISTORY_{index}"),
                audience: ["mira".into()].into(),
            }]),
        );
        let proposal = Engine::proposal(&r).unwrap();
        let approved = engine.preview(&r, &proposal).unwrap();
        engine.commit_prepared(&approved).unwrap();
    }
    engine
}

// Test-only canonical fixture. The actual Engine creates and validates every
// accepted record. Preparation must leave it unchanged; an explicit bound commit
// uses Engine validation. No disk durability is claimed. The actual default
// Persistence::generation_snapshot must do the coherent read.
struct NativeSnapshotFixture {
    engine: Engine,
    drafts: BTreeMap<String, Request>,
    dispositions: BTreeMap<String, &'static str>,
}
impl NativeSnapshotFixture {
    fn verify(&self, basis: &AcceptedHistoryBasis) -> Result<(), String> {
        if self
            .engine
            .matches_accepted_history(basis)
            .map_err(|e| e.to_string())?
        {
            Ok(())
        } else {
            Err("Stale".into())
        }
    }
}
impl Persistence for NativeSnapshotFixture {
    fn location(&self) -> &str {
        "synthetic-read-only-fixture"
    }
    fn list(&mut self) -> Result<Vec<WorkspaceSummary>, String> {
        Ok(vec![])
    }
    fn create(&mut self) -> Result<Engine, String> {
        Ok(self.engine.clone())
    }
    fn resume(&mut self, scope: &Scope) -> Result<Engine, String> {
        if scope != self.engine.scope() {
            return Err("Scope".into());
        }
        Ok(self.engine.clone())
    }
    fn begin_bound(
        &mut self,
        r: &Request,
        basis: &AcceptedHistoryBasis,
    ) -> Result<SavedTurn, String> {
        self.verify(basis)?;
        self.engine.preflight(r).map_err(|e| e.to_string())?;
        if r.expected_revision != self.engine.revision() {
            return Err("Stale".into());
        }
        self.begin(r)
    }
    fn status_bound(
        &mut self,
        r: &Request,
        basis: &AcceptedHistoryBasis,
    ) -> Result<SavedTurn, String> {
        self.verify(basis)?;
        let saved = self.status(&r.scope, &r.turn)?;
        if saved.request != *r {
            return Err("RetryMismatch".into());
        }
        Ok(saved)
    }
    fn begin(&mut self, r: &Request) -> Result<SavedTurn, String> {
        if let Some(old) = self.drafts.get(&r.turn) {
            if old != r {
                return Err("RetryMismatch".into());
            }
        } else {
            self.drafts.insert(r.turn.clone(), r.clone());
        }
        self.status(&r.scope, &r.turn)
    }
    fn status(&mut self, scope: &Scope, turn: &str) -> Result<SavedTurn, String> {
        if scope != self.engine.scope() {
            return Err("Scope".into());
        }
        let request = self.drafts.get(turn).ok_or("UnknownTurn")?.clone();
        let receipt = self.engine.recorded(&request).map_err(|e| e.to_string())?;
        let phase = if receipt.is_some() {
            "committed"
        } else {
            self.dispositions.get(turn).copied().unwrap_or("draft")
        };
        Ok(SavedTurn {
            request,
            phase: phase.into(),
            receipt,
        })
    }
    fn commit(&mut self, _: &Request, _: &Proposal, _: &str) -> Result<Receipt, String> {
        Err("Unsupported".into())
    }
    fn commit_prepared_bound(
        &mut self,
        receipt: &Receipt,
        basis: &AcceptedHistoryBasis,
    ) -> Result<Receipt, String> {
        self.verify(basis)?;
        if self.drafts.get(&receipt.request().turn) != Some(receipt.request()) {
            return Err("RetryMismatch".into());
        }
        self.engine
            .commit_prepared(receipt)
            .map_err(|error| error.to_string())
    }
    fn cancel(&mut self, _: &Request) -> Result<SavedTurn, String> {
        Err("Unsupported".into())
    }
    fn finish_bound(
        &mut self,
        request: &Request,
        basis: &AcceptedHistoryBasis,
        phase: DraftDisposition,
    ) -> Result<SavedTurn, String> {
        let saved = self.status_bound(request, basis)?;
        if saved.phase == "draft" {
            self.dispositions.insert(
                request.turn.clone(),
                match phase {
                    DraftDisposition::Cancelled => "cancelled",
                    DraftDisposition::Failed => "failed",
                    DraftDisposition::Stale => "stale",
                },
            );
        }
        self.status(&request.scope, &request.turn)
    }
    fn fail(&mut self, _: &Request) -> Result<SavedTurn, String> {
        Err("Unsupported".into())
    }
    fn stale(&mut self, _: &Request) -> Result<SavedTurn, String> {
        Err("Unsupported".into())
    }
}

#[test]
fn both_policies_use_actual_host_default_native_snapshot_and_current_record() {
    for policy in [
        ContextPolicy::StateRecentTranscriptV1,
        ContextPolicy::StateRelevantMemoryV1,
    ] {
        let basis = history_engine();
        let before = basis.canonical_bytes();
        let host = Host::with_persistence(
            false,
            Box::new(NativeSnapshotFixture {
                engine: basis,
                drafts: BTreeMap::new(),
                dispositions: BTreeMap::new(),
            }),
        );
        let seen = Seen::default();
        host.configure_fixture_provider_with_policy(profile(), seen.factory(), policy)
            .unwrap();
        let (session, scope) = session(&host);
        let r = request(&scope, "policy", 12);
        assert_eq!(submit(&host, &session, &r)["data"]["phase"], "queued");
        let ready = operation(&host, &session, &r, "prepare");
        assert_eq!(ready["data"]["phase"], "ready", "{ready}");
        assert!(ready["data"]["receipt"].is_null());
        assert_prompt_policy(&seen, policy);
        // Default native port returns coherent actual history; prepare never writes it.
        let snapshot = host
            .generation_snapshot(&session, &scope, 12, &|| false)
            .unwrap();
        assert_eq!(snapshot.engine.canonical_bytes(), before);
        assert!(matches!(
            snapshot.coverage,
            locallore::memory_coverage::CoverageRead::RawFallback(
                locallore::memory_coverage::FallbackReason::Missing
            )
        ));
        assert_eq!(
            call(&host, json!({"op":"model_status"}))["data"]["real_model"],
            false
        );
        let committed = operation(&host, &session, &r, "commit");
        assert_record(&committed, policy);
    }
}

struct FailingNarrator {
    script: Script,
    failed: bool,
    accelerator: bool,
    dropped: Arc<AtomicBool>,
}

impl InferenceProvider for FailingNarrator {
    fn poll(
        &mut self,
        request: &GenerationRequest,
        cancel: &Cancellation,
    ) -> Poll<Result<Vec<u8>, Error>> {
        let response = self.script.poll(request, cancel);
        self.failed =
            matches!(&request.input, Input::Structured { role, .. } if role == "narrator");
        if self.failed {
            Poll::Ready(Err(Error::Provider))
        } else {
            response
        }
    }

    fn accelerator_failed(&self) -> bool {
        self.failed && self.accelerator
    }
}

impl Drop for FailingNarrator {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

fn failing_narrator(seen: &Seen, dropped: &Arc<AtomicBool>, accelerator: bool) -> ProviderFactory {
    let seen = seen.clone();
    let dropped = dropped.clone();
    Arc::new(move || {
        Box::new(FailingNarrator {
            script: Script { seen: seen.clone() },
            failed: false,
            accelerator,
            dropped: dropped.clone(),
        })
    })
}

fn recovery_host() -> Host {
    Host::with_persistence(
        false,
        Box::new(NativeSnapshotFixture {
            engine: history_engine(),
            drafts: BTreeMap::new(),
            dispositions: BTreeMap::new(),
        }),
    )
}

fn cpu_profile() -> PlayProfile {
    PlayProfile {
        id: "synthetic-cpu-recovery".into(),
        model_sha256: "f".repeat(64),
        worker_sha256: "0".repeat(64),
        profile_manifest_sha256: "1".repeat(64),
        ..profile()
    }
}

#[test]
fn cpu_recovery_replays_the_whole_pending_turn_and_commits_cpu_provenance_once() {
    let host = recovery_host();
    let gpu = Seen::default();
    let cpu = Seen::default();
    let gpu_dropped = Arc::new(AtomicBool::new(false));
    host.configure_local_provider_with_cpu_recovery(
        profile(),
        failing_narrator(&gpu, &gpu_dropped, true),
        Arc::new({
            let cpu = cpu.factory();
            move |cancel| {
                assert!(gpu_dropped.load(Ordering::SeqCst));
                assert!(!cancel.load(Ordering::SeqCst));
                Ok((cpu_profile(), cpu.clone()))
            }
        }),
    )
    .unwrap();
    let (session, scope) = session(&host);
    let first = request(&scope, "recovered", 12);
    let before = host
        .generation_snapshot(&session, &scope, 12, &|| false)
        .unwrap();
    assert_eq!(submit(&host, &session, &first)["data"]["phase"], "queued");
    let ready = operation(&host, &session, &first, "prepare");
    assert_eq!(ready["data"]["phase"], "ready", "{ready}");
    assert!(ready["data"]["receipt"].is_null());
    let after = host
        .generation_snapshot(&session, &scope, 12, &|| false)
        .unwrap();
    assert_eq!(
        after.engine.canonical_bytes(),
        before.engine.canonical_bytes()
    );

    // A GPU director already ran. The CPU must run its own director *and*
    // narrator at the exact same key, scope and base revision.
    assert_eq!(prompts(&gpu), prompts(&cpu));
    for generation in cpu.requests() {
        assert_eq!(generation.model_profile, cpu_profile().id);
        assert_eq!(generation.turn, first.turn);
        assert_eq!(generation.scope, scope);
        assert_eq!(generation.revision, first.expected_revision);
    }
    let committed = operation(&host, &session, &first, "commit");
    assert_record(&committed, ContextPolicy::StateRelevantMemoryV1);
    assert_eq!(operation(&host, &session, &first, "commit"), committed);
    assert_eq!(submit(&host, &session, &first), committed);
    let stored = host
        .generation_snapshot(&session, &scope, 13, &|| false)
        .unwrap();
    let receipt = stored.engine.recorded(&first).unwrap().unwrap();
    assert_eq!(receipt.events().len(), 1);
    assert_eq!(receipt.play().unwrap().profile, cpu_profile());
    assert_eq!(json!(receipt), committed["data"]["receipt"]);

    let next = request(&scope, "next-on-cpu", 13);
    assert_eq!(submit(&host, &session, &next)["data"]["phase"], "queued");
    assert_eq!(
        operation(&host, &session, &next, "prepare")["data"]["phase"],
        "ready"
    );
    assert_eq!(
        operation(&host, &session, &next, "commit")["data"]["receipt"]["play"]["profile"],
        json!(cpu_profile())
    );
    assert_eq!(gpu.requests().len(), 2);
    assert_eq!(cpu.requests().len(), 4);
}

#[test]
fn cancelling_while_cpu_load_runs_keeps_the_draft_cancelled_and_never_runs_cpu_inference() {
    let host = recovery_host();
    let gpu = Seen::default();
    let cpu = Seen::default();
    let (entered, loading) = mpsc::channel();
    let (proceed, released) = mpsc::channel();
    let released = Mutex::new(released);
    host.configure_local_provider_with_cpu_recovery(
        profile(),
        failing_narrator(&gpu, &Arc::new(AtomicBool::new(false)), true),
        Arc::new({
            let cpu = cpu.factory();
            move |cancel| {
                entered.send(()).unwrap();
                released
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
                assert!(cancel.load(Ordering::SeqCst));
                // The native load may complete just as cancellation arrives.
                Ok((cpu_profile(), cpu.clone()))
            }
        }),
    )
    .unwrap();
    let (session, scope) = session(&host);
    let first = request(&scope, "cancel-during-recovery", 12);
    assert_eq!(submit(&host, &session, &first)["data"]["phase"], "queued");
    std::thread::scope(|threads| {
        let worker = threads.spawn(|| operation(&host, &session, &first, "prepare"));
        loading.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            operation(&host, &session, &first, "prepare")["data"]["phase"],
            "running"
        );
        assert_eq!(
            operation(&host, &session, &first, "commit")["error"],
            "NotReady"
        );
        assert_eq!(
            operation(&host, &session, &first, "cancel")["data"]["phase"],
            "cancelled"
        );
        proceed.send(()).unwrap();
        assert_eq!(worker.join().unwrap()["data"]["phase"], "cancelled");
    });
    assert!(cpu.requests().is_empty());
    assert_eq!(gpu.requests().len(), 2);
    assert_eq!(
        operation(&host, &session, &first, "commit")["data"]["phase"],
        "cancelled"
    );
    let stored = host
        .generation_snapshot(&session, &scope, 12, &|| false)
        .unwrap();
    assert_eq!(stored.engine.recorded(&first).unwrap(), None);
}

#[test]
fn only_classified_accelerator_failures_retry_and_cpu_failures_never_retry_again() {
    for accelerator in [false, true] {
        let host = recovery_host();
        let gpu = Seen::default();
        let cpu = Seen::default();
        let loads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        host.configure_local_provider_with_cpu_recovery(
            profile(),
            failing_narrator(&gpu, &Arc::new(AtomicBool::new(false)), accelerator),
            Arc::new({
                let loads = loads.clone();
                let cpu = failing_narrator(&cpu, &Arc::new(AtomicBool::new(false)), true);
                move |_| {
                    loads.fetch_add(1, Ordering::SeqCst);
                    Ok((cpu_profile(), cpu.clone()))
                }
            }),
        )
        .unwrap();
        let (session, scope) = session(&host);
        let first = request(&scope, "never-commit", 12);
        assert_eq!(submit(&host, &session, &first)["data"]["phase"], "queued");
        assert_eq!(
            operation(&host, &session, &first, "prepare")["data"]["phase"],
            "failed"
        );
        assert_eq!(
            operation(&host, &session, &first, "commit")["data"]["phase"],
            "failed"
        );
        assert_eq!(loads.load(Ordering::SeqCst), usize::from(accelerator));
        assert_eq!(gpu.requests().len(), 2);
        assert_eq!(cpu.requests().len(), 2 * usize::from(accelerator));
    }
}

#[test]
fn legacy_native_configuration_defaults_to_relevant_and_preserves_provenance() {
    // The local-owner arm checks its established metadata only; this is STILL
    // the same synthetic provider, never evidence that a real model ran.
    for native_owner in [false, true] {
        let host = Host::new(false);
        let seen = Seen::default();
        if native_owner {
            host.configure_local_provider(profile(), seen.factory())
                .unwrap();
        } else {
            host.configure_fixture_provider(profile(), seen.factory())
                .unwrap();
        }
        let (session, scope) = session(&host);
        let r = request(&scope, "default-policy", 0);
        assert_eq!(submit(&host, &session, &r)["data"]["phase"], "queued");
        let ready = operation(&host, &session, &r, "prepare");
        assert_eq!(ready["data"]["phase"], "ready", "{ready}");
        assert!(ready["data"]["receipt"].is_null());
        let committed = operation(&host, &session, &r, "commit");
        assert_record(&committed, ContextPolicy::StateRelevantMemoryV1);
        assert_prompt_policy(&seen, ContextPolicy::StateRelevantMemoryV1);
        assert_eq!(
            call(&host, json!({"op":"model_status"}))["data"]["real_model"],
            native_owner
        );
    }
}

#[test]
fn exact_committed_retry_uses_zero_roles_after_policy_change_and_json_cannot_set_policy() {
    let host = Host::new(false);
    let seen = Seen::default();
    host.configure_fixture_provider_with_policy(
        profile(),
        seen.factory(),
        ContextPolicy::StateRecentTranscriptV1,
    )
    .unwrap();
    let (session, scope) = session(&host);
    let r = request(&scope, "retry", 0);
    assert_eq!(submit(&host, &session, &r)["data"]["phase"], "queued");
    assert_eq!(
        operation(&host, &session, &r, "prepare")["data"]["phase"],
        "ready"
    );
    let committed = operation(&host, &session, &r, "commit");
    assert_eq!(committed["data"]["phase"], "committed", "{committed}");
    assert_record(&committed, ContextPolicy::StateRecentTranscriptV1);
    let future = Seen::default();
    host.configure_fixture_provider_with_policy(
        profile(),
        future.factory(),
        ContextPolicy::StateRelevantMemoryV1,
    )
    .unwrap();
    assert_eq!(submit(&host, &session, &r), committed);
    assert_eq!(operation(&host, &session, &r, "prepare"), committed);
    assert_eq!(operation(&host, &session, &r, "commit"), committed);
    assert_eq!(seen.requests().len(), 2);
    assert!(future.requests().is_empty());
    assert_eq!(
        call(
            &host,
            json!({"op":"configure_fixture_provider_with_policy","policy":"state_recent_transcript_v1"})
        )["error"],
        "Malformed"
    );
    assert_eq!(
        call(
            &host,
            json!({"op":"submit","session":session,"request":r,"mode":"accepted","context_policy":"state_recent_transcript_v1"})
        )["error"],
        "Malformed"
    );
}

struct Held {
    script: Script,
    release: Arc<AtomicBool>,
    entered: Option<mpsc::Sender<()>>,
}
impl InferenceProvider for Held {
    fn poll(
        &mut self,
        r: &GenerationRequest,
        cancel: &Cancellation,
    ) -> Poll<Result<Vec<u8>, Error>> {
        if let Some(sender) = self.entered.take() {
            let _ = sender.send(());
        }
        if !self.release.load(Ordering::SeqCst) {
            return Poll::Pending;
        }
        self.script.poll(r, cancel)
    }
}
struct Release(Arc<AtomicBool>);
impl Drop for Release {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn reconfiguration_during_actual_held_work_does_not_relabel_its_policy_or_provider() {
    let host = Arc::new(Host::new(false));
    let seen = Seen::default();
    let release = Arc::new(AtomicBool::new(false));
    let cleanup = Release(release.clone());
    let (sender, receiver) = mpsc::channel();
    let factory: ProviderFactory = {
        let seen = seen.clone();
        let release = release.clone();
        Arc::new(move || {
            Box::new(Held {
                script: Script { seen: seen.clone() },
                release: release.clone(),
                entered: Some(sender.clone()),
            })
        })
    };
    host.configure_fixture_provider_with_policy(
        profile(),
        factory,
        ContextPolicy::StateRecentTranscriptV1,
    )
    .unwrap();
    let (session, scope) = session(&host);
    let first = request(&scope, "held", 0);
    assert_eq!(submit(&host, &session, &first)["data"]["phase"], "queued");
    let worker = {
        let host = host.clone();
        let session = session.clone();
        let first = first.clone();
        std::thread::spawn(move || operation(&host, &session, &first, "prepare"))
    };
    receiver
        .recv_timeout(Duration::from_secs(2))
        .expect("actual provider must be polled");
    let future = Seen::default();
    host.configure_fixture_provider_with_policy(
        profile(),
        future.factory(),
        ContextPolicy::StateRelevantMemoryV1,
    )
    .unwrap();
    assert!(seen.requests().is_empty());
    assert!(future.requests().is_empty());
    drop(cleanup);
    let ready = worker.join().unwrap();
    assert_eq!(ready["data"]["phase"], "ready", "{ready}");
    assert!(ready["data"]["receipt"].is_null());
    assert_eq!(seen.requests().len(), 2);
    assert!(future.requests().is_empty());
    let committed = operation(&host, &session, &first, "commit");
    assert_eq!(committed["data"]["phase"], "committed", "{committed}");
    assert_record(&committed, ContextPolicy::StateRecentTranscriptV1);
    let next = request(&scope, "future", 1);
    assert_eq!(submit(&host, &session, &next)["data"]["phase"], "queued");
    let next_ready = operation(&host, &session, &next, "prepare");
    assert_eq!(next_ready["data"]["phase"], "ready", "{next_ready}");
    assert!(next_ready["data"]["receipt"].is_null());
    let next_committed = operation(&host, &session, &next, "commit");
    assert_record(&next_committed, ContextPolicy::StateRelevantMemoryV1);
    assert_eq!(future.requests().len(), 2);
    assert_eq!(seen.requests().len(), 2);
}
