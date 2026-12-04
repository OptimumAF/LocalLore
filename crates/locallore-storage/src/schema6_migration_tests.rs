// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
//! Focused migration checks for this isolated, undeployable schema-6 candidate.

use super::*;
use locallore::contracts::{Command, Intent};
use memory_jobs::{MemoryJobRequest, MemoryJobStatus};
use rusqlite::types::Value;

const MIGRATION: &str = include_str!("../migrations/006_actor_packet_jobs.sql");
const V2_METHOD: &str = "deterministic-event-extractive-v2";
const V3_METHOD: &str = "deterministic-actor-observation-extractive-v3";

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
    // Create the exact predecessor layout using the same bounded version dispatcher
    // and write all canonical data and Packet 2 through the normal Store APIs.
    let connection = Connection::open(path).unwrap();
    configure(&connection).unwrap();
    connection.execute_batch(SCHEMA).unwrap();
    apply_schema_steps(&connection, 1, 5).unwrap();
    connection
        .pragma_update(None, "application_id", APPLICATION_ID)
        .unwrap();
    connection.pragma_update(None, "user_version", 5).unwrap();
    verify_version(&connection, 5).unwrap();
    let mut store = Store::from_connection(connection);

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

fn snapshot_rows(connection: &Connection) -> Vec<(&'static str, Vec<Vec<Value>>)> {
    [
        "stories",
        "branches",
        "branch_entities",
        "turns",
        "accepted_events",
        "branch_projections",
        "memory_jobs",
        "memory_job_packets",
        "sqlite_sequence",
    ]
    .into_iter()
    .map(|table| {
        let mut stmt = connection
            .prepare(&format!("SELECT * FROM {table}"))
            .unwrap();
        let columns = stmt.column_count();
        let rows = stmt
            .query_map([], |row| (0..columns).map(|index| row.get(index)).collect())
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        (table, rows)
    })
    .collect()
}

fn put_pair(connection: &Connection, method: &str, version: u32) -> rusqlite::Result<usize> {
    connection.execute(
        "INSERT INTO memory_jobs (
            story_id,branch_id,observer_kind,observer_id,method,summary_version,basis_revision,
            seed_sha256,lineage_sha256,source_sha256,next_from,generation,status,last_error
        )
        SELECT story_id,branch_id,observer_kind,observer_id,?1,?2,basis_revision,
               seed_sha256,lineage_sha256,source_sha256,next_from,generation,status,last_error
        FROM memory_jobs WHERE method=?3",
        rusqlite::params![method, version, V2_METHOD],
    )
}

#[test]
fn real_schema5_backup_and_migration_keep_canon_packet_bytes_and_pruned_high_water() {
    let directory = proof_directory("preservation");
    let live = directory.join("copied-v5.sqlite");
    let backup = directory.join("before-v6.sqlite");
    let (engine, request, old_job, old_high_water) = legacy_fixture(&live);
    let original = Store::open_read_only(&live).unwrap();
    let before_rows = snapshot_rows(&original.connection);
    let before_schema = schema_rows(&original.connection).unwrap();
    let packet: String = original
        .connection
        .query_row(
            "SELECT packet_json FROM memory_job_packets WHERE job_id=?1",
            [i64::try_from(old_job).unwrap()],
            |row| row.get(0),
        )
        .unwrap();
    let packet_header: serde_json::Value = serde_json::from_str(&packet).unwrap();
    assert_eq!(packet_header["method"], V2_METHOD);
    assert_eq!(packet_header["version"], 2);
    drop(original);

    let original_bytes = std::fs::read(&live).unwrap();
    assert!(matches!(
        Store::open(&live, None),
        Err(StorageError::BackupRequired)
    ));
    assert_eq!(std::fs::read(&live).unwrap(), original_bytes);

    let mut upgraded = Store::open(&live, Some(&backup)).unwrap();
    assert_eq!(upgraded.info().unwrap().schema_version, 6);
    assert_eq!(snapshot_rows(&upgraded.connection), before_rows);
    let new_schema = schema_rows(&upgraded.connection).unwrap();
    let canonical = |schema: &[(String, String, String, String)]| {
        schema
            .iter()
            .filter(|(_, name, table, _)| {
                !["schema_migrations", "memory_jobs", "memory_job_packets"]
                    .contains(&table.as_str())
                    && !["schema_migrations", "memory_jobs", "memory_job_packets"]
                        .contains(&name.as_str())
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(canonical(&new_schema), canonical(&before_schema));
    let restored = upgraded.resume(&request.scope).unwrap().engine;
    assert_eq!(restored.canonical_bytes(), engine.canonical_bytes());
    assert_eq!(restored.receipts(), engine.receipts());
    let reused = upgraded.ensure_memory_job(&request, &|| false).unwrap();
    assert_eq!(reused.handle.id(), old_job);
    assert_eq!(reused.next_from, engine.revision());
    assert_eq!(reused.status, MemoryJobStatus::Complete);

    // The second method can own its own ID for the same actor, but crossed or
    // unknown method/version pairs fail before admission. This probes SQL only.
    let tx = upgraded.connection.transaction().unwrap();
    for (method, version) in [(V2_METHOD, 3), (V3_METHOD, 2), ("future-method", 3)] {
        assert!(
            matches!(put_pair(&tx, method, version), Err(rusqlite::Error::SqliteFailure(error, _))
            if error.code == rusqlite::ErrorCode::ConstraintViolation)
        );
    }
    assert_eq!(put_pair(&tx, V3_METHOD, 3).unwrap(), 1);
    assert_eq!(
        u64::try_from(tx.last_insert_rowid()).unwrap(),
        old_high_water + 1
    );
    assert!(
        matches!(put_pair(&tx, V3_METHOD, 3), Err(rusqlite::Error::SqliteFailure(error, _))
        if error.code == rusqlite::ErrorCode::ConstraintViolation)
    );
    tx.rollback().unwrap();
    drop(upgraded);

    let reopened = Store::open_read_only(&live).unwrap();
    assert_eq!(reopened.info().unwrap().schema_version, 6);
    assert_eq!(snapshot_rows(&reopened.connection), before_rows);
    let mut old = Store::open_read_only(&backup).unwrap();
    assert_eq!(old.info().unwrap().schema_version, 5);
    assert_eq!(schema_rows(&old.connection).unwrap(), before_schema);
    assert_eq!(snapshot_rows(&old.connection), before_rows);
    assert_eq!(
        old.resume(&request.scope).unwrap().engine.canonical_bytes(),
        engine.canonical_bytes()
    );
}

#[test]
fn actual_sqlite_full_migration_rolls_back_and_keeps_v5_backup() {
    let directory = proof_directory("rollback");
    let live = directory.join("copied-v5.sqlite");
    let failed_backup = directory.join("before-full-v6.sqlite");
    let retry_backup = directory.join("before-retry-v6.sqlite");
    let (engine, request, _, _) = legacy_fixture(&live);
    let mut connection = connect(&live, false).unwrap();
    connection.execute_batch("VACUUM;").unwrap();
    let before_rows = snapshot_rows(&connection);
    let before_schema = schema_rows(&connection).unwrap();
    let pages: u32 = connection
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .unwrap();
    let free: u32 = connection
        .pragma_query_value(None, "freelist_count", |row| row.get(0))
        .unwrap();
    assert_eq!(free, 0);
    connection
        .pragma_update(None, "max_page_count", pages)
        .unwrap();
    let clamped: u32 = connection
        .pragma_query_value(None, "max_page_count", |row| row.get(0))
        .unwrap();
    assert_eq!(clamped, pages);

    // Establish the SQLite cause against the exact DDL, then exercise the actual
    // Store path, which verifies v5, writes its backup, and rolls back on failure.
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    assert!(
        matches!(tx.execute_batch(MIGRATION), Err(rusqlite::Error::SqliteFailure(error, _))
        if error.code == rusqlite::ErrorCode::DiskFull)
    );
    drop(tx);
    verify_version(&connection, 5).unwrap();
    assert!(matches!(
        Store::open_connection(&live, Some(&failed_backup), false, connection),
        Err(StorageError::Database)
    ));
    for path in [&live, &failed_backup] {
        let mut old = Store::open_read_only(path).unwrap();
        assert_eq!(old.info().unwrap().schema_version, 5);
        assert_eq!(schema_rows(&old.connection).unwrap(), before_schema);
        assert_eq!(snapshot_rows(&old.connection), before_rows);
        assert_eq!(
            old.resume(&request.scope).unwrap().engine.canonical_bytes(),
            engine.canonical_bytes()
        );
    }

    let upgraded = Store::open(&live, Some(&retry_backup)).unwrap();
    assert_eq!(upgraded.info().unwrap().schema_version, 6);
    assert_eq!(snapshot_rows(&upgraded.connection), before_rows);
}
