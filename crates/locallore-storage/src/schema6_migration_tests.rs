// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
//! Produces the native version-5 proof fixture for an isolated migration check.

use super::*;
use locallore::contracts::{Command, Intent};
use memory_jobs::{MemoryJobRequest, MemoryJobStatus};

fn proof_directory(name: &str) -> PathBuf {
    let root = std::env::var_os("LOCALLORE_SCHEMA6_PROOF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = root.join(format!(
        "locallore-schema6-{name}-{}-{stamp}",
        std::process::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    directory
}

fn legacy_fixture(path: &Path) -> (Engine, MemoryJobRequest, u64, u64) {
    assert_eq!(SCHEMA_VERSION, 5);
    let mut store = Store::open_application(path).unwrap();
    let seed: Seed =
        serde_json::from_str(include_str!("../../../fixtures/lantern_quay.json")).unwrap();
    let mut engine = Engine::new(seed.clone()).unwrap();
    store
        .create_story("Synthetic schema-5 migration", seed)
        .unwrap();
    let accepted = engine.request(
        "legacy-observation",
        Intent::Actions(vec![Command::Say {
            text: "The slate shows when the ferry is due.".into(),
            audience: ["mira".into()].into(),
        }]),
    );
    let proposal = Engine::proposal(&accepted).unwrap();
    let preview = engine.preview(&accepted, &proposal).unwrap();
    store.begin_turn(&accepted).unwrap();
    let receipt = store
        .commit_turn(&accepted, &proposal, preview.narration())
        .unwrap();
    assert_eq!(engine.commit_prepared(&receipt).unwrap(), receipt);

    let job = MemoryJobRequest {
        scope: engine.scope().clone(),
        observer: "mira".into(),
        expected_head: engine.revision(),
    };
    let assigned = store.ensure_memory_job(&job, &|| false).unwrap();
    let packet = store
        .prepare_memory_job_step(&assigned.handle, &|| false)
        .unwrap();
    let retained = store.publish_memory_job_step(packet, &|| false).unwrap();
    assert_eq!(retained.status, MemoryJobStatus::Complete);

    let pruned = store
        .ensure_memory_job(
            &MemoryJobRequest {
                observer: engine.seed().player.clone(),
                ..job.clone()
            },
            &|| false,
        )
        .unwrap();
    store.cancel_memory_job(&pruned.handle, &|| false).unwrap();
    store.prune_memory_job(&pruned.handle, &|| false).unwrap();
    assert!(pruned.handle.id() > retained.handle.id());
    (engine, job, retained.handle.id(), pruned.handle.id())
}

#[test]
fn produce_original_schema5_database_with_a_native_packet_and_pruned_id() {
    let directory = proof_directory("source");
    let path = directory.join("source-v5.sqlite");
    let (engine, _, id, high_water) = legacy_fixture(&path);
    assert_eq!(id, 1);
    assert_eq!(high_water, 2);
    assert_eq!(engine.revision(), 1);
    let readback = Store::open_read_only(&path).unwrap();
    assert_eq!(readback.info().unwrap().schema_version, 5);
    println!("Fixture: {}", path.display());
}
