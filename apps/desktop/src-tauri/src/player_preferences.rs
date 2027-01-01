use crate::{selected_story_preference, WorkspaceState};
use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};
use std::{collections::BTreeMap, path::Path};

#[path = "player_preferences_cleanup.rs"]
mod cleanup;

const MAX_KEY_BYTES: usize = 512;
const MAX_STORE_BYTES: usize = 16 * 1024 * 1024;
const MAX_ENTRIES: usize = 32_768;
const ACCELERATION_KEY: &str = "locallore.native.hardware-acceleration.v1";
const BUNDLED_MODEL_KEY: &str = "locallore.native.prefer-bundled-model.v1";
const DIALOGUE_SETUP_KEY: &str = "locallore.native.dialogue-setup.v1";

type Snapshot = BTreeMap<String, String>;
type Changes = BTreeMap<String, Option<String>>;

fn allowed_key(key: &str) -> bool {
    key.len() <= MAX_KEY_BYTES
        && (matches!(
            key,
            ACCELERATION_KEY | BUNDLED_MODEL_KEY | DIALOGUE_SETUP_KEY
        ) || matches!(
            key,
            "locallore.creator.v1"
                | "locallore.model-on-launch.v1"
                | "locallore.reading-size.v1"
                | "locallore.recent-sessions.v1"
                | "locallore.session-previews.v1"
                | "locallore.reader-notes.v1.global"
        ) || [
            "locallore.creator.cast-art.v1:",
            "locallore.reader-notes.v1.story:",
            "locallore.reader-notes.v1.title:",
            "locallore.timeline-name.v1:",
            "locallore.imported-episode.v1:",
            "locallore.reader.response.v1.",
            "locallore.reader.persona.v1:",
            "locallore.reader.draft.v1:",
            "locallore.reader.bookmark.v1:",
        ]
        .iter()
        .any(|prefix| {
            key.strip_prefix(prefix)
                .is_some_and(|suffix| !suffix.is_empty())
        }))
}

fn validate<'a>(
    entries: impl Iterator<Item = (&'a String, Option<&'a String>)>,
) -> Result<(), &'static str> {
    let mut bytes = 0;
    for (index, (key, value)) in entries.enumerate() {
        if !allowed_key(key) {
            return Err("InvalidInput");
        }
        bytes += key.len() + value.map_or(0, String::len);
        if index >= MAX_ENTRIES || bytes > MAX_STORE_BYTES {
            return Err("TooLarge");
        }
    }
    Ok(())
}

fn read(connection: &Connection) -> rusqlite::Result<Snapshot> {
    let stored: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master
         WHERE type = 'table' AND name = 'player_preferences')",
        [],
        |row| row.get(0),
    )?;
    if !stored {
        return Ok(Snapshot::new());
    }
    let mut statement = connection
        .prepare("SELECT preference_key, value FROM player_preferences WHERE value IS NOT NULL")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut snapshot = Snapshot::new();
    for row in rows {
        let (key, value): (String, String) = row?;
        if !cleanup::private_key(&key) {
            snapshot.insert(key, value);
        }
    }
    Ok(snapshot)
}

pub(crate) fn recover_cold_story_cleanup(canon: &Path) -> Result<(), &'static str> {
    cleanup::recover_before_startup(
        canon,
        &canon.with_file_name(selected_story_preference::FILE_NAME),
    )
}

pub(crate) fn native_archive_file_identity(path: &Path) -> Result<[u64; 2], String> {
    cleanup::catalog_identity(path).map_err(str::to_owned)
}

pub(crate) fn native_template_resources(
    canon: &Path,
    story: &str,
) -> Result<serde_json::Value, String> {
    cleanup::preview_resources(
        &canon.with_file_name(selected_story_preference::FILE_NAME),
        story,
    )
    .map_err(str::to_owned)
}

/// The archive subsequently matches each candidate against a verified accepted turn.
pub(crate) fn archive_snapshot(path: &Path) -> Result<Snapshot, String> {
    exchange(path, Snapshot::new(), Changes::new()).map_err(str::to_owned)
}

pub(crate) fn local_model_preferences(path: &Path) -> (bool, bool) {
    let snapshot = archive_snapshot(path).unwrap_or_default();
    (
        snapshot
            .get(ACCELERATION_KEY)
            .is_some_and(|mode| mode == "cpu_only"),
        snapshot
            .get(BUNDLED_MODEL_KEY)
            .is_some_and(|value| value == "true"),
    )
}

pub(crate) fn set_hardware_acceleration(path: &Path, cpu_only: bool) -> Result<(), String> {
    let mode = if cpu_only { "cpu_only" } else { "auto" };
    set_local_model_preference(path, ACCELERATION_KEY, mode)
}

pub(crate) fn prefer_bundled_model(path: &Path) -> Result<(), String> {
    set_local_model_preference(path, BUNDLED_MODEL_KEY, "true")
}

pub(crate) fn dialogue_setup(path: &Path) -> Option<String> {
    archive_snapshot(path).ok()?.remove(DIALOGUE_SETUP_KEY)
}

pub(crate) fn set_dialogue_setup(path: &Path, setup: &str, cpu_only: bool) -> Result<(), String> {
    let mode = if cpu_only { "cpu_only" } else { "auto" };
    write_native_model_preferences(
        path,
        Changes::from([
            (DIALOGUE_SETUP_KEY.into(), Some(setup.into())),
            (ACCELERATION_KEY.into(), Some(mode.into())),
        ]),
    )
    .map(|_| ())
    .map_err(str::to_owned)
}

fn set_local_model_preference(path: &Path, key: &str, value: &str) -> Result<(), String> {
    write_native_model_preferences(path, Changes::from([(key.into(), Some(value.into()))]))
        .map(|_| ())
        .map_err(str::to_owned)
}

pub(crate) fn require_write_generation(
    connection: &Connection,
    expected: Option<u32>,
) -> Result<(), &'static str> {
    cleanup::require_generation(connection, expected).map(|_| ())
}

fn exchange(path: &Path, seed: Snapshot, changes: Changes) -> Result<Snapshot, &'static str> {
    exchange_with_generation(path, seed, changes, None).map(|(values, _)| values)
}

fn exchange_with_generation(
    path: &Path,
    seed: Snapshot,
    changes: Changes,
    expected_generation: Option<u32>,
) -> Result<(Snapshot, u32), &'static str> {
    exchange_owned(
        path,
        seed,
        changes,
        GenerationAdmission::Expected(expected_generation),
    )
}

enum GenerationAdmission {
    Expected(Option<u32>),
    NativeModelSettings,
}

fn is_native_model_key(key: &str) -> bool {
    matches!(
        key,
        ACCELERATION_KEY | BUNDLED_MODEL_KEY | DIALOGUE_SETUP_KEY
    )
}

fn write_native_model_preferences(
    path: &Path,
    changes: Changes,
) -> Result<(Snapshot, u32), &'static str> {
    // Only dedicated native commands write these device-local settings.
    // Their writes are independent of a retired or restored campaign.
    if changes.keys().any(|key| !is_native_model_key(key)) {
        return Err("InvalidInput");
    }
    exchange_owned(
        path,
        Snapshot::new(),
        changes,
        GenerationAdmission::NativeModelSettings,
    )
}

fn exchange_owned(
    path: &Path,
    mut seed: Snapshot,
    mut changes: Changes,
    admission: GenerationAdmission,
) -> Result<(Snapshot, u32), &'static str> {
    validate(
        seed.iter()
            .map(|(key, value)| (key, Some(value)))
            .chain(changes.iter().map(|(key, value)| (key, value.as_ref()))),
    )?;
    if seed.is_empty() && changes.is_empty() {
        if !path.try_exists().map_err(|_| "Io")? {
            return Ok((Snapshot::new(), 0));
        }
        let mut connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Io")?;
        connection
            .busy_timeout(selected_story_preference::BUSY_TIMEOUT)
            .map_err(|_| "Io")?;
        let transaction = connection.transaction().map_err(|_| "Io")?;
        let generation = cleanup::write_generation(&transaction)?;
        let values = read(&transaction).map_err(|_| "Io")?;
        return Ok((values, generation));
    }

    let parent = path.parent().ok_or("InvalidInput")?;
    std::fs::create_dir_all(parent).map_err(|_| "Io")?;
    let mut connection = Connection::open(path).map_err(|_| "Io")?;
    connection
        .busy_timeout(selected_story_preference::BUSY_TIMEOUT)
        .map_err(|_| "Io")?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "Io")?;
    let generation = match admission {
        GenerationAdmission::Expected(expected) => {
            cleanup::require_generation(&transaction, expected)?
        }
        GenerationAdmission::NativeModelSettings => cleanup::write_generation(&transaction)?,
    };
    transaction
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS player_preferences (
                preference_key TEXT PRIMARY KEY NOT NULL,
                value TEXT
            )",
        )
        .map_err(|_| "Io")?;
    let seeded = !seed.is_empty();
    cleanup::protect_exchange(&transaction, generation, &mut seed, &mut changes)?;
    // An existing row, including a deletion, owns the key after migration.
    {
        let mut insert = transaction
            .prepare(
                "INSERT INTO player_preferences (preference_key, value) VALUES (?1, ?2)
                 ON CONFLICT(preference_key) DO NOTHING",
            )
            .map_err(|_| "Io")?;
        for (key, value) in seed {
            insert.execute(params![key, value]).map_err(|_| "Io")?;
        }
    }
    {
        let mut upsert = transaction
            .prepare(
                "INSERT INTO player_preferences (preference_key, value) VALUES (?1, ?2)
                 ON CONFLICT(preference_key) DO UPDATE SET value = excluded.value",
            )
            .map_err(|_| "Io")?;
        for (key, value) in &changes {
            upsert.execute(params![key, value]).map_err(|_| "Io")?;
        }
    }
    let too_large: bool = transaction
        .query_row(
            "SELECT count(*) > ?1 OR
                    coalesce(sum(length(CAST(preference_key AS BLOB)) +
                                 coalesce(length(CAST(value AS BLOB)), 0)), 0) > ?2
             FROM player_preferences",
            params![MAX_ENTRIES as i64, MAX_STORE_BYTES as i64],
            |row| row.get(0),
        )
        .map_err(|_| "Io")?;
    if too_large {
        return Err("TooLarge");
    }
    let updated = if seeded {
        read(&transaction).map_err(|_| "Io")?
    } else {
        changes
            .into_iter()
            .filter_map(|(key, value)| value.map(|value| (key, value)))
            .collect()
    };
    transaction.commit().map_err(|_| "Io")?;
    Ok((updated, generation))
}

#[derive(serde::Serialize)]
#[serde(untagged)]
pub(crate) enum PreferenceReply {
    Snapshot(Snapshot),
    Versioned { values: Snapshot, generation: u32 },
}

#[tauri::command]
pub(crate) async fn player_preferences(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    changes: Option<Changes>,
    seed: Option<Snapshot>,
    generation: Option<u32>,
    versioned: Option<bool>,
) -> Result<PreferenceReply, String> {
    player_preferences_for_player(
        window.label(),
        workspace.inner(),
        changes,
        seed,
        generation,
        versioned,
    )
    .await
}

pub(crate) async fn player_preferences_for_player(
    label: &str,
    workspace: &WorkspaceState,
    changes: Option<Changes>,
    seed: Option<Snapshot>,
    generation: Option<u32>,
    versioned: Option<bool>,
) -> Result<PreferenceReply, String> {
    if changes
        .as_ref()
        .is_some_and(|m| m.keys().any(|key| is_native_model_key(key)))
        || seed
            .as_ref()
            .is_some_and(|m| m.keys().any(|key| is_native_model_key(key)))
    {
        return Err("InvalidInput".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let lease = workspace.lease.clone();
    let path = workspace
        .path
        .with_file_name(selected_story_preference::FILE_NAME);
    tauri::async_runtime::spawn_blocking(move || {
        lease.dispatch(epoch, || {
            let (mut values, generation) = exchange_with_generation(
                &path,
                seed.unwrap_or_default(),
                changes.unwrap_or_default(),
                generation,
            )
            .map_err(str::to_owned)?;
            values.retain(|key, _| !is_native_model_key(key));
            if versioned == Some(true) {
                Ok(PreferenceReply::Versioned { values, generation })
            } else {
                Ok(PreferenceReply::Snapshot(values))
            }
        })
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_model_settings_use_current_generation_without_admitting_stale_reader_writes() {
        let path = std::env::temp_dir().join(format!(
            "locallore-native-model-generation-{}.sqlite",
            crate::exports::identifier().unwrap()
        ));
        let note = "locallore.reader-notes.v1.story:synthetic";
        Connection::open(&path).unwrap().execute_batch(
            "CREATE TABLE player_preferences (preference_key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO player_preferences VALUES ('locallore.native-template-write-generation.v1', '1');",
        ).unwrap();
        set_dialogue_setup(&path, "synthetic setup", true).unwrap();
        prefer_bundled_model(&path).unwrap();
        assert_eq!(local_model_preferences(&path), (true, true));
        assert_eq!(dialogue_setup(&path).as_deref(), Some("synthetic setup"));
        assert_eq!(
            write_native_model_preferences(
                &path,
                Changes::from([(note.into(), Some("blocked".into()))])
            ),
            Err("InvalidInput")
        );
        assert_eq!(
            exchange(
                &path,
                Snapshot::new(),
                Changes::from([(note.into(), Some("stale".into()))])
            ),
            Err("StaleWriteGeneration")
        );
        let (values, generation) = exchange_with_generation(
            &path,
            Snapshot::new(),
            Changes::from([(note.into(), Some("new".into()))]),
            Some(1),
        )
        .unwrap();
        assert_eq!(generation, 1);
        assert_eq!(values[note], "new");
        assert_eq!(local_model_preferences(&path), (true, true));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn reader_draft_and_bookmark_have_independent_scoped_rows() {
        let draft = r#"locallore.reader.draft.v1:["story","main","player"]"#;
        let branch_draft = r#"locallore.reader.draft.v1:["story","fork","player"]"#;
        let bookmark = r#"locallore.reader.bookmark.v1:["story","main","player"]"#;
        let path = std::env::temp_dir().join(format!(
            "locallore-reader-preferences-{}.sqlite",
            crate::exports::identifier().unwrap()
        ));
        exchange(
            &path,
            Snapshot::new(),
            Changes::from([
                (draft.into(), Some("main draft".into())),
                (branch_draft.into(), Some("fork draft".into())),
                (bookmark.into(), Some("bookmark".into())),
            ]),
        )
        .unwrap();
        exchange(
            &path,
            Snapshot::new(),
            Changes::from([(draft.into(), None)]),
        )
        .unwrap();
        assert_eq!(
            exchange(&path, Snapshot::new(), Changes::new()).unwrap(),
            Snapshot::from([
                (branch_draft.into(), "fork draft".into()),
                (bookmark.into(), "bookmark".into()),
            ])
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn legacy_values_seed_once_and_deletions_survive_reopen() {
        const NOTE: &str = "locallore.reader-notes.v1.story:lantern-test";
        const DRAFT: &str = "locallore.creator.v1";
        let path = std::env::temp_dir().join(format!(
            "locallore-player-preferences-{}.sqlite",
            crate::exports::identifier().unwrap()
        ));
        // Simulate the existing selected-story store before a preference upgrade.
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                "CREATE TABLE selected_story (branch TEXT);
                 INSERT INTO selected_story VALUES ('main')",
            )
            .unwrap();
        assert!(exchange(&path, Snapshot::new(), Changes::new())
            .unwrap()
            .is_empty());
        let legacy = Snapshot::from([
            (NOTE.into(), "old note".into()),
            (DRAFT.into(), "old draft".into()),
        ]);
        let changes = Changes::from([(DRAFT.into(), Some("new draft".into()))]);
        assert_eq!(
            exchange(&path, legacy.clone(), changes).unwrap(),
            Snapshot::from([
                (NOTE.into(), "old note".into()),
                (DRAFT.into(), "new draft".into())
            ])
        );
        assert!(
            exchange(&path, Snapshot::new(), Changes::from([(NOTE.into(), None)]))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            exchange(&path, legacy, Changes::new()).unwrap(),
            Snapshot::from([(DRAFT.into(), "new draft".into())])
        );
        assert_eq!(
            exchange(
                &path,
                Snapshot::new(),
                Changes::from([("unknown".into(), Some("blocked".into()))])
            ),
            Err("InvalidInput")
        );
        assert_eq!(
            exchange(
                &path,
                Snapshot::new(),
                Changes::from([(DRAFT.into(), Some("x".repeat(MAX_STORE_BYTES)))])
            ),
            Err("TooLarge")
        );
        assert_eq!(
            exchange(&path, Snapshot::new(), Changes::new()).unwrap(),
            Snapshot::from([(DRAFT.into(), "new draft".into())])
        );
        let branch: String = Connection::open(&path)
            .unwrap()
            .query_row("SELECT branch FROM selected_story", [], |row| row.get(0))
            .unwrap();
        assert_eq!(branch, "main");
        let title_note = "locallore.reader-notes.v1.title:lantern-quay";
        exchange(
            &path,
            Snapshot::new(),
            Changes::from([
                (title_note.into(), Some("Shared title note".into())),
                (NOTE.into(), Some("Playthrough note".into())),
            ]),
        )
        .unwrap();
        let notes = exchange(&path, Snapshot::new(), Changes::new()).unwrap();
        assert_eq!(notes[title_note], "Shared title note");
        assert_eq!(notes[NOTE], "Playthrough note");
        std::fs::remove_file(path).unwrap();
    }
}
