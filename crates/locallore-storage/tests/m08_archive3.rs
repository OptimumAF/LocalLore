// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Frozen before Archive3 implementation. All new cases UNCOMPILED/UNRUN at freeze.
//! Real public Store/Core histories; no provider, forged receipt or SQL writer.
use locallore::{
    author_correction::{AuthorCorrectionInputV1, AuthorCorrectionOperationV1, CanonicalRecord},
    contracts::*,
    engine::Engine,
    memory_coverage::{MAX_PACKETS, MAX_PACKET_BYTES, MAX_RECEIPTS},
};
use locallore_storage::{
    derived_memory::MemoryError,
    memory_jobs::{
        ChapterMoment, Domain2MemoryChunkClaim, Domain2MemoryClosure, Domain2MemoryPrefixClaim,
        MemoryJobRequest, MemoryJobStatus,
    },
    validate_archive, ArchiveError, ForkRequest, StorageError, Store, TurnError,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "locallore-m08-archive3-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn open(&self, name: &str) -> Store {
        Store::open(&self.0.join(name), None).unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            if !std::thread::panicking() {
                panic!("synthetic Archive3 cleanup failed: {error}");
            }
        }
    }
}
fn seed(story: &str) -> Seed {
    let mut seed: Seed =
        serde_json::from_str(include_str!("../../../fixtures/lantern_quay.json")).unwrap();
    seed.scope.story = story.into();
    let fact = seed.facts.get_mut("relic-location").unwrap();
    fact.proposition = "OBSERVED_A".into();
    fact.discoverable_at = Some("quay".into());
    fact.known_by.insert("mira".into());
    seed
}
fn create(store: &mut Store, story: &str) -> Scope {
    let seed = seed(story);
    let scope = seed.scope.clone();
    store
        .create_story("Synthetic mixed canonical history", seed)
        .unwrap();
    scope
}
fn apply(store: &mut Store, scope: &Scope, key: &str, commands: Vec<Command>) -> Receipt {
    let engine = store.resume(scope).unwrap().engine;
    let request = engine.request(key, Intent::Actions(commands));
    let proposal = Engine::proposal(&request).unwrap();
    let receipt = engine.preview(&request, &proposal).unwrap();
    store.begin_turn(&request).unwrap();
    store.commit_prepared(&receipt).unwrap()
}
fn wait(store: &mut Store, scope: &Scope, key: &str) {
    apply(store, scope, key, vec![Command::Wait { ticks: 1 }]);
}
fn fork(store: &mut Store, parent: &Scope, name: &str, at: u64) -> Scope {
    let expected_parent_revision = store.resume(parent).unwrap().engine.revision();
    store
        .fork_branch(
            &ForkRequest {
                parent: parent.clone(),
                child_branch: name.into(),
                expected_parent_revision,
                at_revision: at,
            },
            &|| false,
        )
        .unwrap()
        .scope
}
fn author(
    store: &mut Store,
    parent: &Scope,
    name: &str,
    old: &str,
    new: &str,
) -> (Scope, AuthorCorrectionInputV1) {
    let head = store.resume(parent).unwrap().engine.revision();
    let input = AuthorCorrectionInputV1 {
        version: 1,
        parent: parent.clone(),
        expected_parent_revision: head,
        fork_revision: head,
        child_branch: name.into(),
        operation: AuthorCorrectionOperationV1::ReplaceFactProposition {
            fact: "relic-location".into(),
            expected_proposition: old.into(),
            replacement: new.into(),
        },
        reason: format!("PRIVATE_AUTHOR_REASON_{name}"),
    };
    let prepared = store.prepare_author_correction(&input, &|| false).unwrap();
    let result = store.apply_author_correction(&prepared, &|| false).unwrap();
    assert!(result.created);
    (result.scope, input)
}
fn retire(store: &mut Store, scope: &Scope) -> Option<u64> {
    let head = store.resume(scope).unwrap().engine.revision();
    let plan = store
        .prepare_branch_deletion(scope, head, &|| false)
        .unwrap();
    store
        .delete_branch(plan, &|| false)
        .unwrap()
        .retained_through_revision
}
fn absent(store: &mut Store, scope: &Scope) {
    assert!(matches!(
        store.resume(scope),
        Err(TurnError::Storage(StorageError::NotFound))
    ))
}
fn equal_engine(actual: &Engine, expected: &Engine) {
    assert_eq!(actual.scope(), expected.scope());
    assert_eq!(actual.seed(), expected.seed());
    assert_eq!(actual.revision(), expected.revision());
    assert_eq!(actual.domain_version(), expected.domain_version());
    assert_eq!(actual.canonical_records(), expected.canonical_records());
    assert_eq!(actual.canonical_bytes(), expected.canonical_bytes());
    assert_eq!(
        actual.accepted_history_basis().unwrap(),
        expected.accepted_history_basis().unwrap()
    );
    for actor in ["player", "mira", "sable"] {
        assert_eq!(
            actual
                .character_context_v2(actor, actual.scope(), actual.revision())
                .unwrap(),
            expected
                .character_context_v2(actor, expected.scope(), expected.revision())
                .unwrap()
        );
    }
}
fn foreign(store: &mut Store) -> (Scope, Engine) {
    let scope = create(store, "unrelated-foreign");
    wait(store, &scope, "keep");
    let engine = store.resume(&scope).unwrap().engine;
    (scope, engine)
}
fn no_import(store: &mut Store, control: &Scope, before: &Engine) {
    equal_engine(&store.resume(control).unwrap().engine, before);
    assert_eq!(store.stories().unwrap().len(), 1);
    assert!(matches!(
        store.resume(&Scope {
            story: "quay".into(),
            branch: "main".into()
        }),
        Err(TurnError::Storage(StorageError::NotFound))
    ));
}

#[test]
fn full_mixed_roundtrip_preserves_sources_a_b_a_native_bases_and_original_turn_recovery() {
    let temp = Temp::new();
    let mut source = temp.open("source.sqlite");
    let root = create(&mut source, "quay");
    wait(&mut source, &root, "prefix");
    let sibling = fork(&mut source, &root, "sibling", 1);
    apply(
        &mut source,
        &sibling,
        "private-sibling",
        vec![Command::Say {
            text: "SIBLING_PRIVATE_CANARY".into(),
            audience: ["mira".into()].into(),
        }],
    );
    let (b, input_b) = author(&mut source, &root, "author-b", "OBSERVED_A", "PRIVATE_B");
    let discovery_b = apply(
        &mut source,
        &b,
        "twice",
        vec![
            Command::Discover {
                fact: "relic-location".into(),
            },
            Command::Discover {
                fact: "relic-location".into(),
            },
        ],
    );
    let (a, input_a) = author(&mut source, &b, "again-a", "PRIVATE_B", "OBSERVED_A");
    let before_rediscovery = source.resume(&a).unwrap().engine;
    assert_eq!(
        before_rediscovery.observed_facts("player", &a, 5).unwrap()["relic-location"].proposition,
        "PRIVATE_B"
    );
    let discovery_a = apply(
        &mut source,
        &a,
        "rediscover-a",
        vec![Command::Discover {
            fact: "relic-location".into(),
        }],
    );
    wait(&mut source, &root, "later-parent");
    let scopes = [&root, &sibling, &b, &a];
    let originals: Vec<_> = scopes
        .iter()
        .map(|scope| source.resume(scope).unwrap().engine)
        .collect();
    let selected = originals.last().unwrap();
    let request = MemoryJobRequest {
        scope: a.clone(),
        observer: "player".into(),
        expected_head: selected.revision(),
    };
    let window = source
        .rebuild_domain2_memory_source(&request, selected, 1, 6, &|| false)
        .unwrap();
    assert_eq!(window.observer(), "player");
    assert_eq!(window.range(), (1, 6));
    assert_eq!(window.record_count(), 4);
    assert_eq!(window.basis(), &selected.accepted_history_basis().unwrap());
    assert_eq!(
        window
            .observations()
            .iter()
            .filter_map(|entry| entry.discovery.as_ref())
            .map(|discovery| discovery.proposition.as_str())
            .collect::<Vec<_>>(),
        ["PRIVATE_B", "PRIVATE_B", "OBSERVED_A"]
    );
    let chapter = source
        .rebuild_domain2_chapter(&request, selected, 1, 6, &|| false)
        .unwrap();
    assert_eq!(chapter.scope(), &a);
    assert_eq!(chapter.observer(), "player");
    assert_eq!(chapter.selected_head(), 6);
    assert_eq!(chapter.range(), (1, 6));
    assert_eq!(chapter.basis(), window.basis());
    let discoveries = chapter
        .entries()
        .iter()
        .filter_map(|entry| match &entry.moment {
            ChapterMoment::Discovery {
                actor,
                proposition: Some(text),
            } => Some((actor.as_str(), text.as_str(), &entry.sources)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(discoveries.len(), 2);
    assert_eq!(discoveries[0].0, "player");
    assert_eq!(discoveries[0].1, "PRIVATE_B");
    assert_eq!(discoveries[0].2.len(), 2);
    assert_eq!(discoveries[0].2[0].original_scope, b);
    assert_eq!(discoveries[0].2[0].sequence, 3);
    assert_eq!(discoveries[0].2[1].sequence, 4);
    assert_eq!(discoveries[1].1, "OBSERVED_A");
    assert_eq!(discoveries[1].2[0].original_scope, a);
    assert_eq!(discoveries[1].2[0].sequence, 6);
    let earlier = source
        .rebuild_domain2_chapter(&request, selected, 1, 4, &|| false)
        .unwrap();
    assert_eq!(
        earlier.basis(),
        &selected.accepted_history_basis_at(4).unwrap()
    );
    assert_eq!(earlier.entries(), &chapter.entries()[..1]);
    let text = serde_json::to_string(chapter.entries()).unwrap();
    for excluded in [
        "PRIVATE_AUTHOR_REASON",
        "SIBLING_PRIVATE_CANARY",
        "witnesses",
        "seed",
        "participants",
    ] {
        assert!(!text.contains(excluded));
    }
    let packet = source
        .rebuild_domain2_memory_packet(&request, selected, 1, 6, &|| false)
        .unwrap();
    assert_eq!(packet.source(), &window);
    let planned = source
        .plan_next_domain2_memory_packet(&request, selected, 1, &|| false)
        .unwrap()
        .unwrap();
    assert_eq!(planned.packet(), &packet);
    assert_eq!(planned.claim().closure, Domain2MemoryClosure::Head);
    let whole = source
        .plan_next_domain2_memory_packet(&request, selected, 0, &|| false)
        .unwrap()
        .unwrap();
    assert_eq!(
        source.plan_next_domain2_memory_packet(&request, selected, 6, &|| false),
        Ok(None)
    );
    assert_eq!(
        source.plan_next_domain2_memory_packet(&request, selected, 3, &|| false),
        Err(MemoryError::InvalidInput)
    );
    let envelope: Value = serde_json::from_slice(packet.bytes()).unwrap();
    assert_eq!(envelope["version"], 3);
    assert_eq!(
        envelope["method"],
        "deterministic-actor-observation-extractive-v3"
    );
    assert_eq!(envelope["scope"], serde_json::to_value(&a).unwrap());
    assert_eq!(envelope["observer"], "player");
    assert_eq!(envelope["from_exclusive"], 1);
    assert_eq!(envelope["through_revision"], 6);
    assert_eq!(envelope["record_count"], 4);
    assert_eq!(
        envelope["observations"],
        serde_json::to_value(window.observations()).unwrap()
    );
    assert!(envelope["prefix_sha256"].as_str().is_some_and(|value| {
        value.len() == 64
            && value
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    }));
    let packet_text = std::str::from_utf8(packet.bytes()).unwrap();
    assert!(!packet_text.contains("PRIVATE_AUTHOR_REASON"));
    assert!(!packet_text.contains("SIBLING_PRIVATE_CANARY"));
    let tampered = packet_text.replacen("PRIVATE_B", "FABRICATED_WITNESS", 1);
    assert_eq!(
        source
            .verify_domain2_memory_packet(&request, selected, 1, 6, tampered.as_bytes(), &|| false),
        Err(MemoryError::Integrity)
    );
    let old = packet_text.replacen("\"version\":3", "\"version\":2", 1);
    assert_eq!(
        source.verify_domain2_memory_packet(&request, selected, 1, 6, old.as_bytes(), &|| false),
        Err(MemoryError::Integrity)
    );
    let author_only = source
        .rebuild_domain2_memory_source(&request, selected, 1, 2, &|| false)
        .unwrap();
    assert_eq!(author_only.range(), (1, 2));
    assert_eq!(author_only.record_count(), 1);
    assert_eq!(
        author_only.basis(),
        &selected.accepted_history_basis_at(2).unwrap()
    );
    assert!(author_only.observations().is_empty());
    assert!(source
        .rebuild_domain2_chapter(&request, selected, 1, 2, &|| false)
        .unwrap()
        .entries()
        .is_empty());
    assert_eq!(
        source.rebuild_domain2_chapter(&request, selected, 1, 3, &|| false),
        Err(MemoryError::InvalidInput)
    );
    assert_eq!(
        source.rebuild_domain2_chapter(&request, selected, 1, 6, &|| true),
        Err(MemoryError::Cancelled)
    );
    assert_eq!(
        source.rebuild_domain2_memory_source(&request, selected, 1, 3, &|| false),
        Err(MemoryError::InvalidInput)
    );
    assert_eq!(
        source.rebuild_domain2_memory_source(&request, selected, 1, 6, &|| true),
        Err(MemoryError::Cancelled)
    );
    let mira_request = MemoryJobRequest {
        observer: "mira".into(),
        ..request.clone()
    };
    let mira = source
        .rebuild_domain2_memory_source(&mira_request, selected, 1, 6, &|| false)
        .unwrap();
    assert_eq!(
        source
            .verify_domain2_memory_packet(&mira_request, selected, 1, 6, packet.bytes(), &|| false),
        Err(MemoryError::Integrity)
    );
    assert_eq!(
        source.verify_domain2_memory_packet(&request, selected, 1, 5, packet.bytes(), &|| false),
        Err(MemoryError::Integrity)
    );
    assert_eq!(
        source.verify_domain2_memory_packet(&request, selected, 1, 6, packet.bytes(), &|| true),
        Err(MemoryError::Cancelled)
    );
    let mira_text = serde_json::to_string(mira.observations()).unwrap();
    let other = source
        .rebuild_domain2_chapter(&mira_request, selected, 1, 6, &|| false)
        .unwrap();
    assert_eq!(other.observer(), "mira");
    assert!(!serde_json::to_string(other.entries())
        .unwrap()
        .contains("PRIVATE_B"));
    assert!(!mira_text.contains("PRIVATE_B"));
    assert!(!mira_text.contains("PRIVATE_AUTHOR_REASON"));
    assert!(!mira_text.contains("SIBLING_PRIVATE_CANARY"));
    assert!(matches!(
        source
            .context_snapshot(&request, &|| false)
            .unwrap()
            .coverage,
        locallore::memory_coverage::CoverageRead::RawFallback(
            locallore::memory_coverage::FallbackReason::Unsupported
        )
    ));
    let archive = source.export_archive(&root.story, &|| false).unwrap();
    assert_eq!(archive.preview().version, 3);
    assert_eq!(archive.preview().committed_turns, 7);
    assert!(!archive.preview().noncommitted_workflow_transferred);
    let preview = serde_json::to_value(archive.preview()).unwrap();
    assert!(preview.get("retired_branch_ids").is_none());
    let raw: Value = serde_json::from_slice(archive.bytes()).unwrap();
    assert_eq!(raw["payload"]["domain_version"], 2);
    assert_eq!(raw["payload"]["source_database_schema_version"], 6);
    assert_eq!(
        raw["payload"]["transcript"],
        "accepted_canonical_records_v2"
    );
    assert_eq!(raw["payload"]["retired_branch_ids"], json!([]));
    let bytes = archive.bytes().to_vec();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(
        text.contains("PRIVATE_AUTHOR_REASON_author-b") && text.contains("SIBLING_PRIVATE_CANARY")
    );
    assert!(
        raw["payload"]["branches"]
            .as_array()
            .unwrap()
            .iter()
            .all(|branch| branch.get("local_receipts").is_none()
                && branch["local_records"].is_array())
    );
    let mut target = temp.open("target.sqlite");
    let (control, kept) = foreign(&mut target);
    let imported = target
        .import_archive(validate_archive(&bytes, &|| false).unwrap(), &|| false)
        .unwrap();
    assert_eq!(imported.root, root);
    assert_eq!(imported.branches, 4);
    assert_eq!(imported.committed_turns, 7);
    equal_engine(&target.resume(&control).unwrap().engine, &kept);
    for (scope, original) in scopes.iter().zip(&originals) {
        equal_engine(&target.resume(scope).unwrap().engine, original);
    }
    for input in [&input_b, &input_a] {
        assert!(
            !target
                .lookup_author_correction(input, &|| false)
                .unwrap()
                .unwrap()
                .created
        );
    }
    for (scope, receipt) in [(&b, &discovery_b), (&a, &discovery_a)] {
        assert_eq!(
            target
                .lookup_turn(scope, &receipt.request().turn)
                .unwrap()
                .receipt
                .as_ref(),
            Some(receipt)
        );
        assert_eq!(
            target
                .begin_turn(receipt.request())
                .unwrap()
                .receipt
                .as_ref(),
            Some(receipt)
        );
        assert_eq!(target.commit_prepared(receipt).unwrap(), *receipt);
    }
    let e = target.resume(&a).unwrap().engine;
    let context = e.character_context_v2("player", &a, e.revision()).unwrap();
    let observed: Vec<_> = context
        .observations
        .iter()
        .filter_map(|row| row.discovery.as_ref())
        .collect();
    assert_eq!(
        observed
            .iter()
            .map(|v| v.proposition.as_str())
            .collect::<Vec<_>>(),
        ["PRIVATE_B", "PRIVATE_B", "OBSERVED_A"]
    );
    assert_ne!(observed[0].observation, observed[1].observation);
    let actor_text =
        serde_json::to_string(&e.character_context_v2("mira", &a, e.revision()).unwrap()).unwrap();
    assert!(
        !actor_text.contains("PRIVATE_B")
            && !actor_text.contains("PRIVATE_AUTHOR_REASON")
            && !actor_text.contains("SIBLING_PRIVATE_CANARY")
    );
    assert_eq!(e.canonical_records().len(), 5);
    assert_eq!(e.receipts().len(), 3);
    assert!(matches!(
        e.canonical_records()[1],
        CanonicalRecord::AuthorV1(_)
    ));
    assert_eq!(
        target
            .export_archive(&root.story, &|| false)
            .unwrap()
            .bytes(),
        bytes
    );
    drop(target);
    let mut reopened = temp.open("target.sqlite");
    for (scope, original) in scopes.iter().zip(&originals) {
        equal_engine(&reopened.resume(scope).unwrap().engine, original);
    }
    assert_eq!(
        reopened
            .export_archive(&root.story, &|| false)
            .unwrap()
            .bytes(),
        bytes
    );
    assert_eq!(
        reopened
            .rebuild_domain2_chapter(&request, selected, 1, 6, &|| false)
            .unwrap(),
        chapter
    );
    assert_eq!(
        reopened
            .rebuild_domain2_memory_source(&request, selected, 1, 6, &|| false)
            .unwrap(),
        window
    );
    assert_eq!(
        reopened
            .verify_domain2_memory_packet(&request, selected, 1, 6, packet.bytes(), &|| false)
            .unwrap(),
        packet
    );
    assert_eq!(
        reopened
            .verify_next_domain2_memory_packet(&request, selected, 1, planned.claim(), &|| false)
            .unwrap(),
        planned
    );
    let prefix = reopened
        .verify_domain2_memory_prefix(
            &request,
            selected,
            Domain2MemoryPrefixClaim {
                through_revision: 6,
                chunks: &[whole.claim()],
            },
            &|| false,
        )
        .unwrap();
    assert_eq!(prefix.chunks(), &[whole]);
    assert_eq!(prefix.covered_through(), prefix.selected_head());
    let db = rusqlite::Connection::open_with_flags(
        temp.0.join("target.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let derived: (i64, i64) = db
        .query_row(
            "SELECT (SELECT count(*) FROM memory_jobs), (SELECT count(*) FROM memory_job_packets)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(derived, (0, 0));
    drop(db);
    wait(&mut reopened, &a, "continue-once");
    let appended = reopened.resume(&a).unwrap().engine;
    assert_eq!(appended.revision(), 7);
    assert_eq!(
        reopened.verify_domain2_memory_packet(&request, selected, 1, 6, packet.bytes(), &|| false),
        Err(MemoryError::Stale)
    );
    let current = MemoryJobRequest {
        expected_head: appended.revision(),
        ..request.clone()
    };
    assert_eq!(
        reopened
            .verify_domain2_memory_packet(&current, &appended, 1, 6, packet.bytes(), &|| false)
            .unwrap(),
        packet
    );
    assert_eq!(
        reopened.verify_next_domain2_memory_packet(
            &current,
            &appended,
            1,
            planned.claim(),
            &|| false
        ),
        Err(MemoryError::Integrity)
    );
    assert_eq!(
        reopened.rebuild_domain2_chapter(&request, selected, 1, 6, &|| false),
        Err(MemoryError::Stale)
    );
    assert_eq!(
        reopened
            .rebuild_domain2_chapter(&current, &appended, 1, 6, &|| false)
            .unwrap()
            .entries(),
        chapter.entries()
    );
    assert_eq!(
        reopened.rebuild_domain2_memory_source(&request, selected, 1, 6, &|| false),
        Err(MemoryError::Stale)
    );
    equal_engine(&reopened.resume(&control).unwrap().engine, &kept);
}

#[test]
fn corrected_actor_job_reopens_without_crossing_observers_or_touching_legacy_work() {
    let temp = Temp::new();
    let mut store = temp.open("jobs.sqlite");
    let root = create(&mut store, "quay-jobs");
    wait(&mut store, &root, "before-correction");
    let legacy = MemoryJobRequest {
        scope: root.clone(),
        observer: "player".into(),
        expected_head: 1,
    };
    let legacy_job = store.ensure_memory_job(&legacy, &|| false).unwrap();
    let legacy_step = store
        .prepare_memory_job_step(&legacy_job.handle, &|| false)
        .unwrap();
    let legacy_job = store
        .publish_memory_job_step(legacy_step, &|| false)
        .unwrap();
    assert_eq!(legacy_job.status, MemoryJobStatus::Complete);

    let (child, _) = author(
        &mut store,
        &root,
        "amended",
        "OBSERVED_A",
        "CORRECTED_PRIVATE_FACT",
    );
    let before = store.resume(&child).unwrap().engine;
    let mut use_player = MemoryJobRequest {
        scope: child.clone(),
        observer: "player".into(),
        expected_head: before.revision(),
    };
    let job = store
        .ensure_selected_domain2_memory_job(&use_player, &before, &|| false)
        .unwrap();
    let stale_step = store
        .prepare_memory_job_step(&job.handle, &|| false)
        .unwrap();
    apply(
        &mut store,
        &child,
        "discover-correction",
        vec![Command::Discover {
            fact: "relic-location".into(),
        }],
    );
    assert_eq!(
        store.publish_memory_job_step(stale_step, &|| false),
        Err(MemoryError::Stale)
    );

    let selected = store.resume(&child).unwrap().engine;
    use_player.expected_head = selected.revision();
    let retargeted = store
        .ensure_selected_domain2_memory_job(&use_player, &selected, &|| false)
        .unwrap();
    assert_eq!(retargeted.handle.id(), job.handle.id());
    assert_eq!(retargeted.next_from, 0);
    assert!(retargeted.generation > job.generation);
    let use_sable = MemoryJobRequest {
        observer: "sable".into(),
        ..use_player.clone()
    };
    let sable_job = store
        .ensure_selected_domain2_memory_job(&use_sable, &selected, &|| false)
        .unwrap();
    assert_ne!(sable_job.handle.id(), job.handle.id());
    for handle in [&retargeted.handle, &sable_job.handle] {
        let step = store.prepare_memory_job_step(handle, &|| false).unwrap();
        let completed = store.publish_memory_job_step(step, &|| false).unwrap();
        assert_eq!(completed.status, MemoryJobStatus::Complete);
        assert_eq!(completed.next_from, selected.revision());
    }
    let use_mira = MemoryJobRequest {
        observer: "mira".into(),
        ..use_player.clone()
    };
    let mira_job = store
        .ensure_selected_domain2_memory_job(&use_mira, &selected, &|| false)
        .unwrap();
    let cancelled_step = store
        .prepare_memory_job_step(&mira_job.handle, &|| false)
        .unwrap();
    assert_eq!(
        store
            .cancel_memory_job(&mira_job.handle, &|| false)
            .unwrap()
            .status,
        MemoryJobStatus::Cancelled
    );
    assert_eq!(
        store.publish_memory_job_step(cancelled_step, &|| false),
        Err(MemoryError::Stale)
    );
    assert_eq!(
        store
            .memory_job_status(&legacy_job.handle, &|| false)
            .unwrap(),
        legacy_job
    );
    equal_engine(&store.resume(&child).unwrap().engine, &selected);
    drop(store);

    let mut reopened = temp.open("jobs.sqlite");
    equal_engine(&reopened.resume(&child).unwrap().engine, &selected);
    assert_eq!(
        reopened
            .lookup_domain2_memory_job(&use_mira, &selected, &|| false)
            .unwrap()
            .unwrap()
            .status,
        MemoryJobStatus::Cancelled
    );
    assert_eq!(
        reopened.memory_job_status(&job.handle, &|| false),
        Err(MemoryError::NotFound)
    );
    let audit = rusqlite::Connection::open_with_flags(
        temp.0.join("jobs.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    for (request, handle, observes) in [
        (&use_player, &retargeted.handle, true),
        (&use_sable, &sable_job.handle, false),
    ] {
        let looked_up = reopened
            .lookup_domain2_memory_job(request, &selected, &|| false)
            .unwrap()
            .unwrap();
        assert_eq!(looked_up.handle.id(), handle.id());
        assert_eq!(looked_up.status, MemoryJobStatus::Complete);
        let planned = reopened
            .plan_next_domain2_memory_packet(request, &selected, 0, &|| false)
            .unwrap()
            .unwrap();
        let (method, version, packet): (String, u16, String) = audit.query_row(
            "SELECT j.method,j.summary_version,p.packet_json FROM memory_jobs j INNER JOIN memory_job_packets p ON j.job_id=p.job_id WHERE j.job_id=?1",
            [i64::try_from(handle.id()).unwrap()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).unwrap();
        assert_eq!(method, "deterministic-actor-observation-extractive-v3");
        assert_eq!(version, 3);
        assert_eq!(packet.as_bytes(), planned.packet().bytes());
        assert_eq!(packet.contains("CORRECTED_PRIVATE_FACT"), observes);
        assert!(!packet.contains("PRIVATE_AUTHOR_REASON"));
    }
}

#[test]
fn equal_projection_and_head_cannot_erase_different_private_author_sources() {
    let temp = Temp::new();
    let mut left = temp.open("left.sqlite");
    let mut right = temp.open("right.sqlite");
    let root_left = create(&mut left, "quay");
    let root_right = create(&mut right, "quay");
    let (a, _) = author(
        &mut left,
        &root_left,
        "same-child",
        "OBSERVED_A",
        "PRIVATE_B",
    );
    let (b, _) = author(
        &mut right,
        &root_right,
        "same-child",
        "OBSERVED_A",
        "PRIVATE_C",
    );
    let left_engine = left.resume(&a).unwrap().engine;
    let right_engine = right.resume(&b).unwrap().engine;
    assert_eq!(a, b);
    assert_eq!(left_engine.revision(), right_engine.revision());
    assert_eq!(
        left_engine.canonical_bytes(),
        right_engine.canonical_bytes()
    );
    assert_ne!(
        left_engine.canonical_records(),
        right_engine.canonical_records()
    );
    assert_ne!(
        left_engine.accepted_history_basis().unwrap(),
        right_engine.accepted_history_basis().unwrap()
    );
    let left_archive = left.export_archive(&a.story, &|| false).unwrap();
    let right_archive = right.export_archive(&b.story, &|| false).unwrap();
    assert_ne!(
        left_archive.preview().payload_sha256,
        right_archive.preview().payload_sha256
    );
    let mut x = temp.open("x.sqlite");
    let mut y = temp.open("y.sqlite");
    x.import_archive(
        validate_archive(left_archive.bytes(), &|| false).unwrap(),
        &|| false,
    )
    .unwrap();
    y.import_archive(
        validate_archive(right_archive.bytes(), &|| false).unwrap(),
        &|| false,
    )
    .unwrap();
    equal_engine(&x.resume(&a).unwrap().engine, &left_engine);
    equal_engine(&y.resume(&b).unwrap().engine, &right_engine);
    let request = MemoryJobRequest {
        scope: a,
        observer: "player".into(),
        expected_head: left_engine.revision(),
    };
    assert_eq!(
        y.rebuild_domain2_chapter(&request, &left_engine, 0, 1, &|| false),
        Err(MemoryError::Stale)
    );
    assert_eq!(
        y.rebuild_domain2_memory_source(&request, &left_engine, 0, 1, &|| false),
        Err(MemoryError::Stale)
    );
    let left_packet = x
        .rebuild_domain2_memory_packet(&request, &left_engine, 0, 1, &|| false)
        .unwrap();
    let right_packet = y
        .rebuild_domain2_memory_packet(&request, &right_engine, 0, 1, &|| false)
        .unwrap();
    let mut l: Value = serde_json::from_slice(left_packet.bytes()).unwrap();
    let mut r: Value = serde_json::from_slice(right_packet.bytes()).unwrap();
    assert_eq!(l["observations"], json!([]));
    assert_ne!(
        l.as_object_mut().unwrap().remove("prefix_sha256"),
        r.as_object_mut().unwrap().remove("prefix_sha256")
    );
    assert_eq!(l, r);
    assert_eq!(
        y.verify_domain2_memory_packet(&request, &right_engine, 0, 1, left_packet.bytes(), &|| {
            false
        }),
        Err(MemoryError::Integrity)
    );
}

#[test]
fn exact_actor_packet_refuses_a_larger_real_window_without_writing_rows() {
    let temp = Temp::new();
    let mut store = temp.open("packet-size.sqlite");
    let root = create(&mut store, "quay");
    let (scope, _) = author(&mut store, &root, "review", "OBSERVED_A", "PRIVATE_B");
    for turn in 0..8 {
        apply(
            &mut store,
            &scope,
            &format!("speech-{turn}"),
            vec![
                Command::Say {
                    text: "q".repeat(MAX_TEXT_BYTES),
                    audience: ["mira".into()].into(),
                };
                4
            ],
        );
    }
    let engine = store.resume(&scope).unwrap().engine;
    let request = MemoryJobRequest {
        scope,
        observer: "mira".into(),
        expected_head: engine.revision(),
    };
    let source = store
        .rebuild_domain2_memory_source(&request, &engine, 1, request.expected_head, &|| false)
        .unwrap();
    assert_eq!(source.observations().len(), 32);
    let chapter = store
        .rebuild_domain2_chapter(&request, &engine, 1, request.expected_head, &|| false)
        .unwrap();
    assert_eq!(chapter.entries().len(), 1);
    assert_eq!(chapter.entries()[0].sources.len(), 32);
    let first = store
        .rebuild_domain2_memory_packet(&request, &engine, 1, 5, &|| false)
        .unwrap();
    assert!(first.bytes().len() < MAX_PACKET_BYTES);
    assert_eq!(
        store.rebuild_domain2_memory_packet(&request, &engine, 1, request.expected_head, &|| false),
        Err(MemoryError::TooLarge)
    );
    let chunk = store
        .plan_next_domain2_memory_packet(&request, &engine, 1, &|| false)
        .unwrap()
        .unwrap();
    let (_, through) = chunk.packet().source().range();
    assert_eq!((through - 1) % 4, 0);
    assert_eq!(
        chunk.claim().closure,
        Domain2MemoryClosure::Budget {
            next_through: through + 4
        }
    );
    assert_eq!(
        store.rebuild_domain2_memory_packet(&request, &engine, 1, through + 4, &|| false),
        Err(MemoryError::TooLarge)
    );
    assert_eq!(
        store
            .verify_next_domain2_memory_packet(&request, &engine, 1, chunk.claim(), &|| false)
            .unwrap(),
        chunk
    );
    let shortened = Domain2MemoryChunkClaim {
        bytes: first.bytes(),
        closure: Domain2MemoryClosure::Budget { next_through: 9 },
    };
    assert_eq!(
        store.verify_next_domain2_memory_packet(&request, &engine, 1, shortened, &|| false),
        Err(MemoryError::Integrity)
    );
    let remainder = store
        .plan_next_domain2_memory_packet(&request, &engine, through, &|| false)
        .unwrap()
        .unwrap();
    assert_eq!(remainder.claim().closure, Domain2MemoryClosure::Head);
    assert_eq!(
        remainder.packet().source().range(),
        (through, request.expected_head)
    );
    let oversized = vec![0; MAX_PACKET_BYTES + 1];
    assert_eq!(
        store.verify_domain2_memory_packet(&request, &engine, 1, 5, &oversized, &|| false),
        Err(MemoryError::TooLarge)
    );
    let db = rusqlite::Connection::open_with_flags(
        temp.0.join("packet-size.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let stored: i64 = db
        .query_row("SELECT count(*) FROM memory_job_packets", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(stored, 0);
}

#[test]
fn next_actor_packet_counts_hidden_canonical_records_at_the_contract_limit() {
    let temp = Temp::new();
    let mut store = temp.open("packet-count.sqlite");
    let root = create(&mut store, "quay");
    for turn in 0..MAX_RECEIPTS {
        wait(&mut store, &root, &format!("wait-{turn}"));
    }
    let (scope, _) = author(&mut store, &root, "review", "OBSERVED_A", "PRIVATE_B");
    let engine = store.resume(&scope).unwrap().engine;
    let request = MemoryJobRequest {
        scope,
        observer: "player".into(),
        expected_head: engine.revision(),
    };
    let first = store
        .plan_next_domain2_memory_packet(&request, &engine, 0, &|| false)
        .unwrap()
        .unwrap();
    let end = MAX_RECEIPTS as u64;
    assert_eq!(first.packet().source().range(), (0, end));
    assert_eq!(first.packet().source().record_count(), MAX_RECEIPTS);
    assert_eq!(
        first.claim().closure,
        Domain2MemoryClosure::RecordLimit {
            next_through: end + 1
        }
    );
    let tail = store
        .plan_next_domain2_memory_packet(&request, &engine, end, &|| false)
        .unwrap()
        .unwrap();
    assert_eq!(tail.packet().source().record_count(), 1);
    assert!(tail.packet().source().observations().is_empty());
    assert_eq!(tail.packet().source().range(), (end, end + 1));
    assert_eq!(tail.claim().closure, Domain2MemoryClosure::Head);
    let ordered = [first.claim(), tail.claim()];
    let historical_head = end + 1;
    let verified = store
        .verify_domain2_memory_prefix(
            &request,
            &engine,
            Domain2MemoryPrefixClaim {
                through_revision: historical_head,
                chunks: &ordered,
            },
            &|| false,
        )
        .unwrap();
    assert_eq!(verified.chunks().len(), 2);
    assert_eq!(verified.chunks()[0], first);
    assert_eq!(verified.chunks()[1], tail);
    assert_eq!(verified.covered_through(), historical_head);
    assert_eq!(verified.selected_head(), historical_head);
    for forged in [
        vec![ordered[1]],
        vec![ordered[1], ordered[0]],
        vec![ordered[0], ordered[0], ordered[1]],
        vec![
            Domain2MemoryChunkClaim {
                closure: Domain2MemoryClosure::Head,
                ..ordered[0]
            },
            ordered[1],
        ],
    ] {
        assert_eq!(
            store.verify_domain2_memory_prefix(
                &request,
                &engine,
                Domain2MemoryPrefixClaim {
                    through_revision: historical_head,
                    chunks: &forged
                },
                &|| false,
            ),
            Err(MemoryError::Integrity)
        );
    }
    let too_many = vec![ordered[0]; MAX_PACKETS + 1];
    assert_eq!(
        store.verify_domain2_memory_prefix(
            &request,
            &engine,
            Domain2MemoryPrefixClaim {
                through_revision: historical_head,
                chunks: &too_many
            },
            &|| false,
        ),
        Err(MemoryError::TooLarge)
    );
    wait(&mut store, &request.scope, "append-after-verified-prefix");
    let appended = store.resume(&request.scope).unwrap().engine;
    let current = MemoryJobRequest {
        expected_head: appended.revision(),
        ..request
    };
    let retained = store
        .verify_domain2_memory_prefix(
            &current,
            &appended,
            Domain2MemoryPrefixClaim {
                through_revision: historical_head,
                chunks: &ordered,
            },
            &|| false,
        )
        .unwrap();
    assert_eq!(retained.chunks(), verified.chunks());
    assert_eq!(retained.covered_through(), historical_head);
    assert_eq!(retained.selected_head(), historical_head + 1);
    assert_eq!(
        store.verify_domain2_memory_prefix(
            &current,
            &appended,
            Domain2MemoryPrefixClaim {
                through_revision: historical_head + 1,
                chunks: &ordered
            },
            &|| false,
        ),
        Err(MemoryError::Integrity)
    );
}

#[test]
fn actual_retirement_preserves_author_prefix_prebirth_rewind_and_collected_identity() {
    let temp = Temp::new();
    let mut source = temp.open("retained.sqlite");
    let root = create(&mut source, "quay");
    for n in 0..4 {
        wait(&mut source, &root, &format!("prefix-{n}"));
    }
    let (born, _) = author(
        &mut source,
        &root,
        "born-at-four",
        "OBSERVED_A",
        "REMOVED_B",
    );
    let child = fork(&mut source, &born, "rewound-to-one", 1);
    wait(&mut source, &child, "child-local");
    let (kept_author, _) = author(&mut source, &root, "kept-author", "OBSERVED_A", "KEPT_C");
    let descendant = fork(&mut source, &kept_author, "inherits-author", 5);
    wait(&mut source, &descendant, "after-author");
    let (gone, _) = author(&mut source, &root, "collected", "OBSERVED_A", "REMOVED_D");
    assert_eq!(retire(&mut source, &born), Some(4));
    assert_eq!(retire(&mut source, &kept_author), Some(5));
    assert_eq!(retire(&mut source, &gone), None);
    let originals = [
        source.resume(&root).unwrap().engine,
        source.resume(&child).unwrap().engine,
        source.resume(&descendant).unwrap().engine,
    ];
    let archive = source.export_archive(&root.story, &|| false).unwrap();
    assert_eq!(archive.preview().version, 3);
    assert_eq!(
        archive.preview().retired_branch_ids,
        ["born-at-four", "collected", "kept-author"]
    );
    assert_eq!(archive.preview().branch_heads.get("born-at-four"), Some(&4));
    assert_eq!(archive.preview().branch_heads.get("kept-author"), Some(&5));
    assert!(!archive.preview().branch_heads.contains_key("collected"));
    let raw: Value = serde_json::from_slice(archive.bytes()).unwrap();
    assert_eq!(
        raw["payload"]["retired_branch_ids"],
        json!(["born-at-four", "collected", "kept-author"])
    );
    assert!(!std::str::from_utf8(archive.bytes())
        .unwrap()
        .contains("REMOVED_B"));
    assert!(!std::str::from_utf8(archive.bytes())
        .unwrap()
        .contains("REMOVED_D"));
    let mut target = temp.open("retained-target.sqlite");
    target
        .import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| false,
        )
        .unwrap();
    for (scope, original) in [&root, &child, &descendant].into_iter().zip(&originals) {
        equal_engine(&target.resume(scope).unwrap().engine, original);
    }
    for retired in [&born, &kept_author, &gone] {
        absent(&mut target, retired);
    }
    assert_eq!(
        target
            .export_archive(&root.story, &|| false)
            .unwrap()
            .bytes(),
        archive.bytes()
    );
    drop(target);
    let mut target = temp.open("retained-target.sqlite");
    equal_engine(&target.resume(&descendant).unwrap().engine, &originals[2]);
    for retired in [&born, &kept_author, &gone] {
        absent(&mut target, retired);
    }
}

#[test]
fn cancellation_panic_and_progressive_import_polls_leave_foreign_canon_unchanged() {
    let temp = Temp::new();
    let mut source = temp.open("cancel-source.sqlite");
    let root = create(&mut source, "quay");
    let (child, _) = author(&mut source, &root, "child", "OBSERVED_A", "PRIVATE_B");
    wait(&mut source, &child, "after");
    let archive = source.export_archive(&root.story, &|| false).unwrap();
    assert!(matches!(
        validate_archive(archive.bytes(), &|| true),
        Err(ArchiveError::Cancelled)
    ));
    assert!(matches!(
        validate_archive(archive.bytes(), &|| panic!(
            "synthetic cancellation callback"
        )),
        Err(ArchiveError::Cancelled)
    ));
    let mut successful = temp.open("poll-count.sqlite");
    foreign(&mut successful);
    let polls = Cell::new(0usize);
    successful
        .import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| {
                polls.set(polls.get() + 1);
                false
            },
        )
        .unwrap();
    let total = polls.get();
    assert!(total > 4, "must exercise intermediate import checks");
    let mut stops = vec![1, 2, total / 2, total - 1, total];
    stops.sort_unstable();
    stops.dedup();
    for (n, stop) in stops.into_iter().enumerate() {
        let mut target = temp.open(&format!("cancel-{n}.sqlite"));
        let (control, before) = foreign(&mut target);
        let seen = Cell::new(0usize);
        let result = target.import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| {
                seen.set(seen.get() + 1);
                seen.get() >= stop
            },
        );
        assert_eq!(result, Err(ArchiveError::Cancelled), "stop {stop}/{total}");
        assert_eq!(seen.get(), stop);
        no_import(&mut target, &control, &before);
    }
    let mut target = temp.open("panic-import.sqlite");
    let (control, before) = foreign(&mut target);
    let seen = Cell::new(0usize);
    assert_eq!(
        target.import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| {
                seen.set(seen.get() + 1);
                if seen.get() == total / 2 {
                    panic!("synthetic mid-import panic");
                }
                false
            }
        ),
        Err(ArchiveError::Cancelled)
    );
    no_import(&mut target, &control, &before);
}

#[test]
fn winning_import_reopen_and_identical_or_divergent_identity_retry_never_overwrite() {
    let temp = Temp::new();
    let mut source = temp.open("conflict-source.sqlite");
    let root = create(&mut source, "quay");
    let (child, _) = author(&mut source, &root, "child", "OBSERVED_A", "PRIVATE_B");
    let archive = source.export_archive(&root.story, &|| false).unwrap();
    let mut target = temp.open("conflict-target.sqlite");
    let (control, kept) = foreign(&mut target);
    target
        .import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| false,
        )
        .unwrap();
    let winning = target.resume(&child).unwrap().engine;
    drop(target);
    let mut target = temp.open("conflict-target.sqlite");
    assert_eq!(
        target.import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| false
        ),
        Err(ArchiveError::Conflict)
    );
    wait(&mut source, &child, "source-continued");
    let divergent = source.export_archive(&root.story, &|| false).unwrap();
    assert_eq!(
        target.import_archive(
            validate_archive(divergent.bytes(), &|| false).unwrap(),
            &|| false
        ),
        Err(ArchiveError::Conflict)
    );
    equal_engine(&target.resume(&child).unwrap().engine, &winning);
    equal_engine(&target.resume(&control).unwrap().engine, &kept);
    assert_eq!(target.stories().unwrap().len(), 2);
}

#[test]
fn immutable_archive1_assets_and_actual_retirement_keep_domain1_version1_and2_selection() {
    let assets: [(&[u8], &str, u16); 3] = [
        (include_bytes!("../../../apps/android/app/src/androidTest/assets/platform-roundtrip-v1/windows-origin.json"), "ac77f1144db9de68c0d01241949f85f21660da6526b241cb9e947277b3c27fbb", 1),
        (include_bytes!("../../../apps/android/app/src/androidTest/assets/platform-roundtrip-v1/windows-continued.json"), "31f7bdb6904d8759186f0586b80c79b0346d9e9d03f04c015c409a1f1670ec6a", 1),
        (include_bytes!("../../../apps/android/app/src/androidTest/assets/parent-retention-v1.json"), "5cc8eea595258669c1ebb04a15c0a8d642e43be0e534a35cd776920883d62dc7", 1),
    ];
    let temp = Temp::new();
    for (n, (bytes, expected_hash, version)) in assets.into_iter().enumerate() {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), expected_hash);
        let validated = validate_archive(bytes, &|| false).unwrap();
        assert_eq!(validated.preview().version, version);
        let expected = validated.preview().clone();
        let mut target = temp.open(&format!("old-{n}.sqlite"));
        target.import_archive(validated, &|| false).unwrap();
        let exported = target
            .export_archive(&expected.story_id, &|| false)
            .unwrap();
        assert_eq!(exported.preview().version, version);
        // Current export reports actual DB6. Do not rewrite the historical asset
        // or falsely require old source-schema metadata from the current Store.
        let raw: Value = serde_json::from_slice(exported.bytes()).unwrap();
        assert_eq!(raw["payload"]["domain_version"], 1);
        assert_eq!(raw["payload"]["source_database_schema_version"], 6);
        assert!(raw["payload"]["branches"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b.get("local_records").is_none() && b["local_receipts"].is_array()));
        let historical: Value = serde_json::from_slice(bytes).unwrap();
        let mut normalized = raw;
        // Exactly the truthful source-schema field and its dependent payload
        // digest differ. Every receipt, lineage, projection digest and other
        // historical field must remain equal; original asset bytes stay pinned.
        normalized["payload"]["source_database_schema_version"] =
            historical["payload"]["source_database_schema_version"].clone();
        normalized["integrity"]["payload_sha256"] =
            historical["integrity"]["payload_sha256"].clone();
        assert_eq!(normalized, historical);
        for (branch, head) in &expected.branch_heads {
            let scope = Scope {
                story: expected.story_id.clone(),
                branch: branch.clone(),
            };
            if expected.retired_branch_ids.contains(branch) {
                absent(&mut target, &scope);
            } else {
                let engine = target.resume(&scope).unwrap().engine;
                assert_eq!(engine.revision(), *head);
                assert_eq!(engine.domain_version(), 1);
            }
        }
    }
    // This is actual Domain1 retirement through the public Store, not a
    // relabeled historical asset. It independently requires version2 selection.
    let mut source = temp.open("ordinary-retirement.sqlite");
    let root = create(&mut source, "ordinary-retirement");
    wait(&mut source, &root, "root-prefix");
    let parent = fork(&mut source, &root, "retired-parent", 1);
    wait(&mut source, &parent, "parent-prefix");
    let child = fork(&mut source, &parent, "live-child", 2);
    wait(&mut source, &child, "child-local");
    let original = source.resume(&child).unwrap().engine;
    assert_eq!(original.domain_version(), 1);
    assert_eq!(retire(&mut source, &parent), Some(2));
    let archive = source.export_archive(&root.story, &|| false).unwrap();
    assert_eq!(archive.preview().version, 2);
    assert_eq!(archive.preview().retired_branch_ids, ["retired-parent"]);
    assert_eq!(archive.preview().committed_turns, 3);
    let raw: Value = serde_json::from_slice(archive.bytes()).unwrap();
    assert_eq!(raw["version"], 2);
    assert_eq!(raw["payload"]["domain_version"], 1);
    assert_eq!(
        raw["payload"]["retired_branch_ids"],
        json!(["retired-parent"])
    );
    assert!(
        raw["payload"]["branches"]
            .as_array()
            .unwrap()
            .iter()
            .all(|branch| branch.get("local_records").is_none()
                && branch["local_receipts"].is_array())
    );
    let mut target = temp.open("ordinary-retirement-target.sqlite");
    target
        .import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| false,
        )
        .unwrap();
    equal_engine(&target.resume(&child).unwrap().engine, &original);
    absent(&mut target, &parent);
    assert_eq!(
        target
            .export_archive(&root.story, &|| false)
            .unwrap()
            .bytes(),
        archive.bytes()
    );
}

#[test]
fn archive_envelopes_admit_only_their_qualified_source_database_schemas() {
    let temp = Temp::new();
    let mut source = temp.open("schema-matrix.sqlite");
    let root = create(&mut source, "schema-matrix");
    wait(&mut source, &root, "root-turn");
    let v1 = source.export_archive(&root.story, &|| false).unwrap();

    let parent = fork(&mut source, &root, "retired-parent", 1);
    wait(&mut source, &parent, "parent-turn");
    let child = fork(&mut source, &parent, "live-child", 2);
    assert_eq!(retire(&mut source, &parent), Some(2));
    let v2 = source.export_archive(&root.story, &|| false).unwrap();

    author(&mut source, &child, "corrected", "OBSERVED_A", "PRIVATE_B");
    let v3 = source.export_archive(&root.story, &|| false).unwrap();

    for (version, archive, too_old) in [(1, v1, 0), (2, v2, 2), (3, v3, 4)] {
        assert_eq!(archive.preview().version, version);
        let original: Value = serde_json::from_slice(archive.bytes()).unwrap();
        assert_eq!(original["payload"]["source_database_schema_version"], 6);
        assert!(validate_archive(archive.bytes(), &|| false).is_ok());
        for unqualified in [too_old, 7] {
            let mut changed = original.clone();
            changed["payload"]["source_database_schema_version"] = json!(unqualified);
            // This tuple must be refused before its dependent checksum is read.
            let altered = serde_json::to_vec(&changed).unwrap();
            assert!(matches!(
                validate_archive(&altered, &|| false),
                Err(ArchiveError::Unsupported)
            ));
        }
    }
}

#[test]
fn maximal_escaped_author_fields_roundtrip_full_wrapper_and_private_reason() {
    let temp = Temp::new();
    let mut source = temp.open("escaped.sqlite");
    let root = create(&mut source, "quay");
    let input = AuthorCorrectionInputV1 {
        version: 1,
        parent: root.clone(),
        expected_parent_revision: 0,
        fork_revision: 0,
        child_branch: "escaped".into(),
        operation: AuthorCorrectionOperationV1::ReplaceFactProposition {
            fact: "relic-location".into(),
            expected_proposition: "OBSERVED_A".into(),
            replacement: "\u{0000}".repeat(2048),
        },
        reason: "\u{0001}".repeat(2048),
    };
    let plan = source.prepare_author_correction(&input, &|| false).unwrap();
    let child = source
        .apply_author_correction(&plan, &|| false)
        .unwrap()
        .scope;
    let original = source.resume(&child).unwrap().engine;
    let encoded = serde_json::to_vec(original.canonical_records().last().unwrap()).unwrap();
    assert!(encoded.len() > 24576 && encoded.len() <= MAX_RECEIPT_BYTES);
    let archive = source.export_archive(&root.story, &|| false).unwrap();
    let mut target = temp.open("escaped-target.sqlite");
    target
        .import_archive(
            validate_archive(archive.bytes(), &|| false).unwrap(),
            &|| false,
        )
        .unwrap();
    equal_engine(&target.resume(&child).unwrap().engine, &original);
    assert!(
        !target
            .lookup_author_correction(&input, &|| false)
            .unwrap()
            .unwrap()
            .created
    );
}

#[test]
#[ignore = "requires the independently produced genuine schema-5 archive roster"]
fn schema6_imports_and_reexports_exact_schema5_archive_roster() {
    let input = PathBuf::from(std::env::var_os("LOCALLORE_SCHEMA5_ARCHIVE_DIR").unwrap());
    let temp = Temp::new();
    for version in [1, 2, 3] {
        let path = input.join(format!("native-v5-archive{version}.json"));
        let input_bytes = std::fs::read(&path).unwrap();
        let historical: Value = serde_json::from_slice(&input_bytes).unwrap();
        assert_eq!(historical["payload"]["source_database_schema_version"], 5);
        let old = validate_archive(&input_bytes, &|| false).unwrap();
        assert_eq!(old.preview().version, version);
        let story = old.preview().story_id.clone();

        let mut target = temp.open(&format!("v6-from-v5-archive{version}.sqlite"));
        assert_eq!(target.info().unwrap().schema_version, 6);
        target.import_archive(old, &|| false).unwrap();
        let current = target.export_archive(&story, &|| false).unwrap();
        assert_eq!(current.preview().version, version);
        let mut comparable: Value = serde_json::from_slice(current.bytes()).unwrap();
        assert_eq!(comparable["payload"]["source_database_schema_version"], 6);
        comparable["payload"]["source_database_schema_version"] =
            historical["payload"]["source_database_schema_version"].clone();
        comparable["integrity"]["payload_sha256"] =
            historical["integrity"]["payload_sha256"].clone();
        assert_eq!(comparable, historical);

        let mut recipient = temp.open(&format!("v6-from-v6-archive{version}.sqlite"));
        recipient
            .import_archive(
                validate_archive(current.bytes(), &|| false).unwrap(),
                &|| false,
            )
            .unwrap();
        assert_eq!(
            recipient.export_archive(&story, &|| false).unwrap().bytes(),
            current.bytes()
        );
        assert_eq!(std::fs::read(&path).unwrap(), input_bytes);
    }
}

/// Manual D08.06 native handoff. Run only this ignored case on A, B, A and
/// repeat with hosts reversed. Set LOCALLORE_EXCHANGE_DIR to a fresh directory
/// for each leg. Copy only the last output into the next directory, keeping
/// its name. The receiver reconstructs the expected synthetic archive locally.
#[test]
#[ignore = "requires an explicit two-host synthetic archive exchange"]
fn physical_archive3_exchange() {
    use std::io::{Read, Write};

    let dir =
        PathBuf::from(std::env::var_os("LOCALLORE_EXCHANGE_DIR").expect("exchange directory"));
    assert!(dir.is_absolute() && dir.is_dir());
    let temp = Temp::new();
    let mut reference = temp.open("reference.sqlite");
    let root = create(&mut reference, "quay");
    wait(&mut reference, &root, "prefix");
    let sibling = fork(&mut reference, &root, "sibling", 1);
    apply(
        &mut reference,
        &sibling,
        "whisper",
        vec![Command::Say {
            text: "PRIVATE_SIBLING".into(),
            audience: ["mira".into()].into(),
        }],
    );
    let (child, _) = author(&mut reference, &root, "edited", "OBSERVED_A", "PRIVATE_B");
    let first = reference.export_archive("quay", &|| false).unwrap();
    let give = |store: &mut Store| {
        apply(
            store,
            &child,
            "one-potion",
            vec![Command::Give {
                item: "potion".into(),
                to: "mira".into(),
                quantity: 1,
            }],
        )
    };
    let receipt = give(&mut reference);
    let next = reference.export_archive("quay", &|| false).unwrap();
    let (output, outbound) = match std::env::var("LOCALLORE_EXCHANGE_LEG").as_deref() {
        Ok("start") => ("original.json", first),
        Ok(leg @ ("continue" | "return")) => {
            let (input, prior) = if leg == "continue" {
                ("original.json", &first)
            } else {
                ("continued.json", &next)
            };
            let mut bytes = Vec::new();
            std::fs::File::open(dir.join(input))
                .unwrap()
                .take(prior.bytes().len() as u64 + 1)
                .read_to_end(&mut bytes)
                .unwrap();
            assert!(bytes == prior.bytes(), "unexpected synthetic archive");
            let archive = validate_archive(&bytes, &|| false).unwrap();
            let mut store = temp.open("recipient.sqlite");
            store.import_archive(archive, &|| false).unwrap();
            if leg == "continue" {
                assert_eq!(give(&mut store), receipt);
            }
            drop(store);
            let mut reopened = temp.open("recipient.sqlite");
            assert_eq!(reopened.commit_prepared(&receipt).unwrap(), receipt);
            for scope in [&root, &child, &sibling] {
                let actual = reopened.resume(scope).unwrap().engine;
                equal_engine(&actual, &reference.resume(scope).unwrap().engine);
                let potion = &actual.state().items["potion"];
                assert_eq!(potion.quantity, 1);
                assert_eq!(
                    potion.owner,
                    if scope == &child { "mira" } else { "player" }
                );
                for actor in ["mira", "sable"] {
                    let view = actual
                        .character_context_v2(actor, scope, actual.revision())
                        .unwrap();
                    assert_eq!(
                        serde_json::to_string(&view)
                            .unwrap()
                            .contains("PRIVATE_SIBLING"),
                        scope == &sibling && actor == "mira"
                    );
                }
            }
            let checked = reopened.export_archive("quay", &|| false).unwrap();
            assert_eq!(checked.bytes(), next.bytes());
            (
                if leg == "continue" {
                    "continued.json"
                } else {
                    "returned.json"
                },
                checked,
            )
        }
        _ => panic!("set LOCALLORE_EXCHANGE_LEG to start, continue or return"),
    };
    let mut out = std::fs::File::create_new(dir.join(output)).unwrap();
    out.write_all(outbound.bytes()).unwrap();
    out.sync_all().unwrap();
    println!("{output} {:x}", Sha256::digest(outbound.bytes()));
}
