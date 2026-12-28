//! Frozen source-only regressions, not executed evidence. Synthetic providers only.
//! Reuse the exact frozen suite; do not maintain a second copy of its 24 texts.
use locallore::{
    context_compiler::{self as compiler, ContextPackage, ContextPolicy, Kind},
    contracts::*,
    engine::Engine,
    inference::{Cancellation, GenerationRequest, InferenceProvider, Input},
    memory_coverage::{CoverageRead, FallbackReason},
    play::{self, DirectorPassV25, PlayConstructionInput, PlayProfile},
    turn_capture::Artifact,
    turn_trace::{StageMeasurement, TraceSink},
};
use serde_json::{json, Value};
use std::{collections::BTreeSet, task::Poll};

// Exact existing pure protocol, not its runner/Store/runtime. This also binds the
// suite hash to the unchanged original scenarios and expected commands.
#[allow(dead_code)]
#[path = "../../locallore-eval/src/memory_comparison.rs"]
mod protocol;

const POLICIES: [ContextPolicy; 2] = [
    ContextPolicy::StateRecentTranscriptV1,
    ContextPolicy::StateRelevantMemoryV1,
];
const REPAIR_SUFFIX: &str = "\nPrevious output was malformed. Repair exactly once using the schema. Do not change the player's requested intent.";
const TEMPLATE_RESERVE_ESTIMATE: usize = 162;

fn profile() -> PlayProfile {
    PlayProfile {
        id: "synthetic-forwarded-budget".into(),
        model_sha256: "a".repeat(64),
        runtime_revision: "b".repeat(40),
        template_sha256: "c".repeat(64),
        worker_sha256: "d".repeat(64),
        profile_manifest_sha256: "e".repeat(64),
        context_tokens: 4096,
        director_tokens: 350,
        narrator_tokens: 350,
        deadline_ms: 120_000,
        repair_limit: 1,
    }
}
fn suite() -> protocol::FrozenSuite {
    let suite = protocol::frozen_suite().unwrap();
    assert_eq!(suite.steps().len(), 24);
    assert_eq!(
        suite.sha256().unwrap(),
        "6e7172c6c8bedb4b82b703aac30b7b92c5a924d0203578cb2f027611d7def21a"
    );
    suite
}
#[derive(Default)]
struct Script {
    commands: Vec<Command>,
    narration: String,
    events: Vec<u64>,
    seen: Vec<GenerationRequest>,
    malformed_first: bool,
}
impl Script {
    fn step(before: &Engine, step: &protocol::Step) -> Self {
        let Ok(proposal) = protocol::reference_proposal(before, step) else {
            return Self::default();
        };
        let approved = before.preview(&step.request(before), &proposal).unwrap();
        Self {
            commands: proposal.commands,
            narration: approved.narration().into(),
            events: approved.events().iter().map(|e| e.sequence()).collect(),
            ..Self::default()
        }
    }
}
impl InferenceProvider for Script {
    fn poll(
        &mut self,
        request: &GenerationRequest,
        _: &Cancellation,
    ) -> Poll<Result<Vec<u8>, Error>> {
        self.seen.push(request.clone());
        if self.malformed_first && self.seen.len() == 1 {
            return Poll::Ready(Ok(b"{".to_vec()));
        }
        let Input::Structured { role, .. } = &request.input else {
            return Poll::Ready(Err(Error::Provider));
        };
        let value = match role.as_str() {
            "director" => json!({"commands":self.commands}),
            "narrator" => {
                json!({"text":self.narration,"event_ids":self.events,"speaker":"narrator"})
            }
            _ => return Poll::Ready(Err(Error::Provider)),
        };
        Poll::Ready(Ok(serde_json::to_vec(&value).unwrap()))
    }
}
#[derive(Default)]
struct Capture(Vec<ContextPackage>);
impl TraceSink for Capture {
    fn matches(&mut self, _: &Scope, _: u64, _: &str, _: &str) -> bool {
        true
    }
    fn record(&mut self, _: StageMeasurement) {}
    fn capture(&mut self, artifact: Artifact<'_>) {
        if let Artifact::Context(package) = artifact {
            self.0.push(package.clone());
        }
    }
}
fn execute(
    engine: &mut Engine,
    step: &protocol::Step,
    policy: ContextPolicy,
    provider: &mut Script,
    capture: &mut Capture,
) -> Result<Receipt, Error> {
    execute_at_profile(engine, step, policy, provider, capture, &profile())
}
fn execute_at_profile(
    engine: &mut Engine,
    step: &protocol::Step,
    policy: ContextPolicy,
    provider: &mut Script,
    capture: &mut Capture,
    profile: &PlayProfile,
) -> Result<Receipt, Error> {
    let request = step.request(engine);
    play::execute_traced_with_policy(
        engine,
        &request,
        provider,
        &Cancellation::default(),
        profile,
        Some(capture),
        PlayConstructionInput {
            coverage: &CoverageRead::RawFallback(FallbackReason::Missing),
            policy,
        },
    )
}
fn first_eight() -> Engine {
    let suite = suite();
    let mut engine = Engine::new(suite.seed().clone()).unwrap();
    for step in &suite.steps()[..8] {
        let mut script = Script::step(&engine, step);
        let receipt = execute(
            &mut engine,
            step,
            ContextPolicy::StateRelevantMemoryV1,
            &mut script,
            &mut Capture::default(),
        )
        .unwrap();
        assert_eq!(script.seen.len(), 2);
        assert_eq!(receipt.events().len(), 1);
    }
    assert_eq!(engine.revision(), 8);
    assert_eq!(engine.receipts().len(), 8);
    engine
}
fn compile_request(engine: &Engine, step: &protocol::Step) -> compiler::CompileRequest {
    compiler::CompileRequest {
        version: 2,
        scope: engine.scope().clone(),
        expected_head: engine.revision(),
        at_revision: None,
        observer: engine.seed().player.clone(),
        role: compiler::Role::Director,
        query: if step.kind() == PlayInputKind::Action {
            step.text().into()
        } else {
            String::new()
        },
        referenced_ids: vec![],
        budget: compiler::Budget::default(),
    }
}
fn actual_input(request: &GenerationRequest) -> (&str, &Value, Value) {
    let Input::Structured { prompt, schema, .. } = &request.input else {
        panic!("actual structured Director request required")
    };
    let suffix = prompt.split_once("Context data: ").unwrap().1;
    let mut values = serde_json::Deserializer::from_str(suffix).into_iter::<Value>();
    (prompt, schema, values.next().unwrap().unwrap())
}
fn assert_forwarded(package: &ContextPackage, request: &GenerationRequest) {
    let (prompt, schema, input) = actual_input(request);
    let records: Vec<_> = package
        .records
        .iter()
        .map(|r| json!({"kind":r.kind,"source_revision":r.source_revision,"payload":r.payload}))
        .collect();
    assert_eq!(
        input["context"],
        json!({
            "compiler_version":package.version,"observer":package.observer,
            "revision":package.revision,"records":records
        })
    );
    assert_eq!(
        input["context"].as_object().unwrap().len(),
        4,
        "no diagnostic/package-only fields may be added to model context"
    );
    assert_eq!(
        package.serialized_bytes,
        serde_json::to_vec(package).unwrap().len()
    );
    assert_eq!(
        package.estimated_tokens as usize,
        package.serialized_bytes.div_ceil(4)
    );
    assert!(package.serialized_bytes <= 24_576);
    assert!(package.records.len() <= 128);
    assert_eq!(request.budget.max_output_tokens, 350);
    assert_eq!(REPAIR_SUFFIX.len(), 114);
    let repair_bytes = if prompt.ends_with(REPAIR_SUFFIX) {
        0
    } else {
        REPAIR_SUFFIX.len()
    };
    // This is explicitly an estimate, not actual model tokenization/template fit.
    // Preserve the old total reserve512 = output350 + template estimate162.
    let charged = (prompt.len() + serde_json::to_vec(schema).unwrap().len() + repair_bytes)
        .div_ceil(4)
        + 350
        + TEMPLATE_RESERVE_ESTIMATE;
    assert!(
        charged <= 4096,
        "actual complete forwarded envelope estimate {charged}"
    );
    assert!(input["context"].get("diagnostics").is_none());
}

#[test]
fn generic_current_compiler_still_refuses_the_full_wire_floor_at_head8() {
    let suite = suite();
    let engine = first_eight();
    let before = engine.canonical_bytes();
    for policy in POLICIES {
        for index in [10, 11] {
            let mut request = compile_request(&engine, &suite.steps()[index]);
            assert_eq!(
                compiler::compile_policy_cancelled(&engine, &request, policy, None, &|| false)
                    .unwrap_err(),
                compiler::CompileError::MandatoryBudget
            );
            request.budget.estimated_tokens = 32_768;
            assert_eq!(
                compiler::compile_policy_cancelled(&engine, &request, policy, None, &|| false)
                    .unwrap_err(),
                compiler::CompileError::InvalidRequest
            );
        }
    }
    assert_eq!(engine.canonical_bytes(), before);
}

#[test]
#[ignore = "historical baseline ONLY: run unchanged on0fd before the Play-only budget fix"]
fn historical_play_head8_refuses_before_any_provider_role() {
    let suite = suite();
    for policy in POLICIES {
        for index in [10, 11] {
            let mut engine = first_eight();
            let before = engine.canonical_bytes();
            let mut script = Script::step(&engine, &suite.steps()[index]);
            assert_eq!(
                execute(
                    &mut engine,
                    &suite.steps()[index],
                    policy,
                    &mut script,
                    &mut Capture::default()
                )
                .unwrap_err(),
                Error::TooLarge
            );
            assert!(script.seen.is_empty());
            assert_eq!(engine.canonical_bytes(), before);
        }
    }
}

#[test]
fn current_play_admits_same_head8_payload_without_dropping_mandatory_evidence() {
    let suite = suite();
    for policy in POLICIES {
        for index in [10, 11] {
            let mut engine = first_eight();
            let mut script = Script::step(&engine, &suite.steps()[index]);
            let mut capture = Capture::default();
            let receipt = execute(
                &mut engine,
                &suite.steps()[index],
                policy,
                &mut script,
                &mut capture,
            )
            .unwrap();
            assert_eq!(script.seen.len(), 2);
            assert_eq!(receipt.play().unwrap().context_policy, Some(policy));
            assert_eq!(engine.revision(), 9);
            let package = &capture.0[0];
            assert!(
                package.estimated_tokens + 512 > 4096,
                "full diagnostic-wire token accounting must stay honest; only the Play admission basis changes"
            );
            let evidence: BTreeSet<_> = package
                .records
                .iter()
                .filter(|r| r.mandatory && r.kind == Kind::Observation)
                .map(|r| r.source_revision)
                .collect();
            assert_eq!(evidence, [2, 4, 5, 6, 7, 8].into());
            for (kind, count) in [
                (Kind::CurrentState, 13),
                (Kind::KnownAsObserved, 2),
                (Kind::Relationship, 3),
                (Kind::Commitment, 1),
                (Kind::Rules, 1),
            ] {
                assert_eq!(
                    package
                        .records
                        .iter()
                        .filter(|r| r.mandatory && r.kind == kind)
                        .count(),
                    count
                );
            }
            assert_forwarded(package, &script.seen[0]);
        }
    }
}

#[test]
fn actual_regular_and_repair_requests_share_exact_projection_and_complete_budget() {
    let suite = suite();
    for policy in POLICIES {
        let mut engine = Engine::new(suite.seed().clone()).unwrap();
        let mut script = Script::step(&engine, &suite.steps()[0]);
        script.malformed_first = true;
        let mut capture = Capture::default();
        let receipt = execute(
            &mut engine,
            &suite.steps()[0],
            policy,
            &mut script,
            &mut capture,
        )
        .unwrap();
        assert_eq!(script.seen.len(), 3);
        assert_eq!(receipt.play().unwrap().repairs, 1);
        assert_forwarded(&capture.0[0], &script.seen[0]);
        assert_forwarded(&capture.0[0], &script.seen[1]);
        let (base, _, _) = actual_input(&script.seen[0]);
        let (repair, _, _) = actual_input(&script.seen[1]);
        assert_eq!(repair, format!("{base}{REPAIR_SUFFIX}"));
    }
}

#[test]
fn unchanged_original24_complete_both_policy_chains_with_21_accepts_3_guards_and_42_roles() {
    let suite = suite();
    for policy in POLICIES {
        let mut engine = Engine::new(suite.seed().clone()).unwrap();
        let (mut accepted, mut guarded, mut roles) = (0, 0, 0);
        for step in suite.steps() {
            let before = engine.canonical_bytes();
            let mut script = Script::step(&engine, step);
            let mut capture = Capture::default();
            let result = execute(&mut engine, step, policy, &mut script, &mut capture);
            match step.expected() {
                protocol::Expected::Accepted(command) => {
                    let receipt = result.unwrap();
                    assert_eq!(receipt.proposal().commands, vec![command.clone()]);
                    assert_eq!(script.seen.len(), 2);
                    assert_forwarded(&capture.0[0], &script.seen[0]);
                    accepted += 1;
                }
                protocol::Expected::GuardRejected(expected) => {
                    let error = match expected {
                        protocol::GuardRejection::Inventory => Error::Inventory,
                        protocol::GuardRejection::Ability => Error::Ability,
                        protocol::GuardRejection::ClarificationRequired => {
                            Error::ClarificationRequired
                        }
                    };
                    assert_eq!(result.unwrap_err(), error);
                    assert!(script.seen.is_empty());
                    assert_eq!(engine.canonical_bytes(), before);
                    guarded += 1;
                }
            }
            roles += script.seen.len();
        }
        assert_eq!((accepted, guarded, roles), (21, 3, 42));
        assert_eq!(engine.revision(), 21);
    }
}

#[test]
fn truly_oversized_mandatory_known_values_refuse_with_zero_roles_and_no_canon_change() {
    let suite = suite();
    for (context_tokens, facts, text) in [(4096, 8, "q"), (32_768, 33, "\"")] {
        let mut profile = profile();
        profile.context_tokens = context_tokens;
        let mut seed = suite.seed().clone();
        for n in 0..facts {
            seed.facts.insert(
                format!("budget-known-{n}"),
                Fact {
                    proposition: text.repeat(MAX_TEXT_BYTES),
                    discoverable_at: None,
                    known_by: [seed.player.clone()].into(),
                },
            );
        }
        // At each width the mandatory propositions alone exhaust the prompt
        // estimate (including JSON escapes at 32K).
        for policy in POLICIES {
            let mut engine = Engine::new(seed.clone()).unwrap();
            let before = engine.canonical_bytes();
            let mut script = Script::step(&engine, &suite.steps()[0]);
            assert_eq!(
                execute_at_profile(
                    &mut engine,
                    &suite.steps()[0],
                    policy,
                    &mut script,
                    &mut Capture::default(),
                    &profile,
                )
                .unwrap_err(),
                Error::TooLarge
            );
            assert!(script.seen.is_empty());
            assert_eq!(engine.canonical_bytes(), before);
        }
    }
}

#[test]
fn eight_k_play_forwards_dense_mandatory_evidence_and_persists_profile_across_restore() {
    let suite = suite();
    let mut seed = suite.seed().clone();
    for n in 0..8 {
        seed.facts.insert(
            format!("budget-known-{n}"),
            Fact {
                proposition: format!("visible-fact-{n} {}", "\"".repeat(1200)),
                discoverable_at: None,
                known_by: [seed.player.clone()].into(),
            },
        );
    }
    let other = seed.actors.keys().find(|id| *id != &seed.player).unwrap();
    seed.facts.insert(
        "budget-other-observer".into(),
        Fact {
            proposition: "OTHER_OBSERVER_ONLY".into(),
            discoverable_at: None,
            known_by: [other.clone()].into(),
        },
    );

    let mut engine = Engine::new(seed.clone()).unwrap();
    let step = &suite.steps()[0];
    let mut script = Script::step(&engine, step);
    let policy = ContextPolicy::StateRelevantMemoryV1;
    let mut capture = Capture::default();
    let before = engine.canonical_bytes();
    assert_eq!(
        execute(&mut engine, step, policy, &mut script, &mut capture).unwrap_err(),
        Error::TooLarge
    );
    assert!(script.seen.is_empty());
    assert_eq!(engine.canonical_bytes(), before);

    let mut wide = profile();
    wide.context_tokens = 32769;
    assert_eq!(wide.validate(), Err(Error::Rule));
    wide.context_tokens = 8192;
    script.malformed_first = true;
    let receipt = execute_at_profile(&mut engine, step, policy, &mut script, &mut capture, &wide)
        .unwrap_or_else(|error| panic!("{error:?} after {} provider calls", script.seen.len()));
    assert_eq!(script.seen.len(), 3);
    assert_eq!(receipt.play().unwrap().repairs, 1);
    let package = &capture.0[0];
    assert_eq!(package.observer, seed.player);
    assert!(package.serialized_bytes > compiler::MAX_CONTEXT_BYTES);
    for n in 0..8 {
        let marker = format!("visible-fact-{n}");
        assert!(package.records.iter().any(|record| {
            record.mandatory
                && serde_json::to_string(&record.payload)
                    .unwrap()
                    .contains(&marker)
        }));
    }
    let (initial, initial_schema, initial_input) = actual_input(&script.seen[0]);
    let (repair, repair_schema, repair_input) = actual_input(&script.seen[1]);
    assert_eq!(initial_input, repair_input);
    assert_eq!(initial_schema, repair_schema);
    assert!(play::director_repair_matches_v25(initial, repair));
    assert!(serde_json::to_vec(&initial_input).unwrap().len() > 24_576);
    for (prompt, schema, pass) in [
        (initial, initial_schema, DirectorPassV25::Initial),
        (repair, repair_schema, DirectorPassV25::Repair),
    ] {
        for n in 0..8 {
            assert!(prompt.contains(&format!("visible-fact-{n}")));
        }
        assert!(!prompt.contains("OTHER_OBSERVER_ONLY"));
        assert!(!prompt.contains("budget-other-observer"));
        let estimate = play::director_forwarded_budget_v25(&wide, pass, prompt, schema).unwrap();
        let repair_bytes = if pass == DirectorPassV25::Initial {
            REPAIR_SUFFIX.len()
        } else {
            0
        };
        assert_eq!(
            estimate.estimated_total_tokens() as usize,
            (prompt.len() + serde_json::to_vec(schema).unwrap().len() + repair_bytes).div_ceil(4)
                + 512
        );
        // Mirror the desktop worker's compact JSON request without depending on
        // native runtime code. Prompt escapes are charged again on the wire.
        let frame = json!({"version":1,"id":u64::MAX,"op":"generate","generation":{
            "role":"director","prompt":prompt,"schema":schema,"max_tokens":wide.director_tokens
        }});
        let frame_bytes = serde_json::to_vec(&frame).unwrap().len();
        assert!(
            frame_bytes > 32_768 && frame_bytes < 65_536,
            "{frame_bytes}"
        );
    }
    assert_eq!(&receipt.play().unwrap().profile, &wide);
    let saved = serde_json::to_string(&receipt).unwrap();
    let restored = Engine::restore(seed, &[saved]).unwrap();
    assert_eq!(restored.canonical_bytes(), engine.canonical_bytes());
    assert_eq!(&restored.receipts()[0].play().unwrap().profile, &wide);
}

#[test]
fn configured_play_packs_more_whole_eligible_records_above_eight_k() {
    use sha2::{Digest, Sha256};

    let suite = suite();
    let mut seed = suite.seed().clone();
    let other = seed.actors.keys().find(|id| *id != &seed.player).unwrap();
    seed.facts.insert(
        "budget-other-observer".into(),
        Fact {
            proposition: "OTHER_OBSERVER_ONLY".into(),
            discoverable_at: None,
            known_by: [other.clone()].into(),
        },
    );
    let mut history = Engine::new(seed.clone()).unwrap();
    for n in 0..24 {
        let request = history.request(
            &format!("dense-history-{n}"),
            Intent::Dialogue {
                interpretation: None,
                text: if n < 20 {
                    format!("Utterance {n}: {}", "\"".repeat(1100))
                } else {
                    format!("Short recent utterance {n}.")
                },
                audience: [other.clone()].into(),
            },
        );
        let proposal = Engine::proposal(&request).unwrap();
        let preview = history.preview(&request, &proposal).unwrap();
        history.commit_prepared(&preview).unwrap();
    }
    let prefix: Vec<_> = history
        .receipts()
        .iter()
        .map(|receipt| serde_json::to_string(receipt).unwrap())
        .collect();
    let step = &suite.steps()[0];
    let mut mandatory_evidence = None;
    let mut selected_counts = Vec::new();
    for context_tokens in [4096, 8192, 16_384, 32_768] {
        let mut engine = Engine::restore(seed.clone(), &prefix).unwrap();
        let mut profile = profile();
        profile.context_tokens = context_tokens;
        let mut script = Script::step(&engine, step);
        script.malformed_first = true;
        let mut capture = Capture::default();
        let receipt = execute_at_profile(
            &mut engine,
            step,
            ContextPolicy::StateRecentTranscriptV1,
            &mut script,
            &mut capture,
            &profile,
        )
        .unwrap_or_else(|error| {
            panic!(
                "{context_tokens}: {error:?} after {} provider calls",
                script.seen.len()
            )
        });
        assert_eq!(script.seen.len(), 3);
        assert_eq!(receipt.play().unwrap().repairs, 1);
        assert_eq!(receipt.play().unwrap().profile, profile);
        let (initial, schema, input) = actual_input(&script.seen[0]);
        let (repair, repair_schema, repair_input) = actual_input(&script.seen[1]);
        assert!(play::director_repair_matches_v25(initial, repair));
        assert_eq!(schema, repair_schema);
        assert_eq!(input, repair_input);
        let package = &capture.0[0];
        let mandatory: Vec<_> = package
            .records
            .iter()
            .filter(|record| record.mandatory)
            .cloned()
            .collect();
        if let Some(expected) = &mandatory_evidence {
            assert_eq!(&mandatory, expected);
        } else {
            mandatory_evidence = Some(mandatory);
        }
        let forwarded = input["context"]["records"].as_array().unwrap();
        assert_eq!(forwarded.len(), package.records.len());
        for (actual, selected) in forwarded.iter().zip(&package.records) {
            assert_eq!(
                actual["payload"],
                serde_json::to_value(&selected.payload).unwrap()
            );
        }
        selected_counts.push(forwarded.len());
        for prompt in [initial, repair] {
            assert!(!prompt.contains("OTHER_OBSERVER_ONLY"));
            assert!(!prompt.contains("budget-other-observer"));
        }
        let frame = json!({"version":1,"id":u64::MAX,"op":"generate","generation":{
            "role":"director","prompt":repair,"schema":schema,"max_tokens":profile.director_tokens
        }});
        let frame_bytes = serde_json::to_vec(&frame).unwrap().len();
        assert!(frame_bytes <= 524_288);
        let prompt_and_schema = repair.len() + serde_json::to_vec(schema).unwrap().len();
        assert!(prompt_and_schema.div_ceil(4) + 512 <= context_tokens as usize);
        if context_tokens > 8192 {
            assert!(initial.len() > 32_000);
            assert!(frame_bytes > 65_536);
            assert!(matches!(
                play::director_forwarded_budget_v25(
                    &profile,
                    DirectorPassV25::Initial,
                    initial,
                    schema
                ),
                Err(Error::TooLarge)
            ));
        }
        let mut saved = prefix.clone();
        saved.push(serde_json::to_string(&receipt).unwrap());
        let restored = Engine::restore(seed.clone(), &saved).unwrap();
        assert_eq!(restored.canonical_bytes(), engine.canonical_bytes());
        assert_eq!(
            serde_json::to_string(restored.receipts().last().unwrap()).unwrap(),
            *saved.last().unwrap()
        );

        // Golden bytes from dd36b7fb for the identical history and both
        // legacy widths. Only wall-clock values are normalized.
        let legacy_digests = match context_tokens {
            4096 => Some((
                "8bbb56b2a22454b5dec3b3bad8d563e4fcdf3d728ccd219b365052f8c0f65db8",
                "3edc7bc00127b497cab08fc88639347e4f717677c4f9e844d78e348c3a138151",
            )),
            8192 => Some((
                "3af29412a0e4b848ee14695995ba6052eac2dfbf7c6372d9e745d63ac03dd6da",
                "034aec5e5e7ac5d038cda0e41829a7e7a3e1b70c68e0afb991b328057ca1853a",
            )),
            _ => None,
        };
        if let Some((expected_request, expected_receipt)) = legacy_digests {
            let mut stable_receipt = serde_json::to_value(&receipt).unwrap();
            for stage in stable_receipt["play"]["stages"].as_array_mut().unwrap() {
                stage["elapsed_ms"] = json!(0);
            }
            let digest =
                |value: &Value| format!("{:x}", Sha256::digest(serde_json::to_vec(value).unwrap()));
            assert_eq!(digest(&json!([initial, repair, schema])), expected_request);
            assert_eq!(digest(&stable_receipt), expected_receipt);
        }
        eprintln!(
            "{context_tokens}: {} records, {} prompt bytes, {frame_bytes} wire bytes",
            forwarded.len(),
            initial.len(),
        );
    }
    assert!(selected_counts[2] > selected_counts[1]);
    assert!(selected_counts[3] >= selected_counts[2]);
}

#[test]
fn original_historical21_through24_records_replay_and_retry_without_any_roles() {
    use sha2::{Digest, Sha256};
    for text in [
        include_str!("fixtures/accepted_play_v2_1.json"),
        include_str!("fixtures/accepted_play_v2_2.json"),
        include_str!("fixtures/accepted_play_v2_3.json"),
        include_str!("fixtures/accepted_play_v2_4.json"),
    ] {
        let fixture: Value = serde_json::from_str(text).unwrap();
        let seed: Seed = serde_json::from_value(fixture["seed"].clone()).unwrap();
        let mut engine = Engine::restore(seed, &[fixture["receipt"].to_string()]).unwrap();
        let receipt = engine.receipts()[0].clone();
        assert_eq!(serde_json::to_value(&receipt).unwrap(), fixture["receipt"]);
        assert!(receipt.play().unwrap().context_policy.is_none());
        if receipt.play().unwrap().prompt_version == "locallore-play-v2.4" {
            let bytes = serde_json::to_vec(&receipt).unwrap();
            assert_eq!(
                bytes.as_slice(),
                include_bytes!("fixtures/accepted_play_v2_4_receipt.json").as_slice()
            );
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                "38dcf7329addf4ed98fd984cdb9eac95f8d078be03bf4633dd7082d23ac4bc3f"
            );
        }
        let before = engine.canonical_bytes();
        let mut no_roles = Script::default();
        let cancel = Cancellation::default();
        cancel.cancel();
        let mut invalid = profile();
        invalid.context_tokens = 0;
        assert_eq!(
            play::execute(
                &mut engine,
                receipt.request(),
                &mut no_roles,
                &cancel,
                &invalid
            )
            .unwrap(),
            receipt
        );
        assert!(no_roles.seen.is_empty());
        assert_eq!(engine.canonical_bytes(), before);
    }
}
