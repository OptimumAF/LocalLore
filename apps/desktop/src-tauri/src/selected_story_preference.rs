use crate::{player_preferences, WorkspaceState};
use locallore::{contracts::Scope, host::HOST_VERSION};
use rusqlite::{params, Connection, OpenFlags, TransactionBehavior};
use serde::Deserialize;
use serde_json::json;
use std::{path::Path, time::Duration};

pub(crate) const FILE_NAME: &str = "player-preferences-v1.sqlite";
pub(crate) const BUSY_TIMEOUT: Duration = Duration::from_millis(250);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    session: String,
    scope: Scope,
    generation: Option<u32>,
}

fn valid(scope: &Scope) -> bool {
    [&scope.story, &scope.branch].into_iter().all(|id| {
        (1..=64).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

fn read(path: &Path) -> Option<Scope> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    connection.busy_timeout(BUSY_TIMEOUT).ok()?;
    connection
        .query_row(
            "SELECT story, branch FROM selected_story WHERE singleton = 1
             AND length(CAST(story AS BLOB)) BETWEEN 1 AND 64
             AND length(CAST(branch AS BLOB)) BETWEEN 1 AND 64",
            [],
            |row| {
                Ok(Scope {
                    story: row.get(0)?,
                    branch: row.get(1)?,
                })
            },
        )
        .ok()
        .filter(valid)
}

fn write(path: &Path, scope: &Scope, generation: Option<u32>) -> Result<(), &'static str> {
    let mut connection = Connection::open(path).map_err(|_| "Io")?;
    connection.busy_timeout(BUSY_TIMEOUT).map_err(|_| "Io")?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "Io")?;
    player_preferences::require_write_generation(&transaction, generation)?;
    transaction
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS selected_story (
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            story TEXT NOT NULL,
            branch TEXT NOT NULL
        )",
        )
        .map_err(|_| "Io")?;
    transaction
        .execute(
            "INSERT INTO selected_story (singleton, story, branch) VALUES (1, ?1, ?2)
         ON CONFLICT(singleton) DO UPDATE SET story = excluded.story, branch = excluded.branch",
            params![scope.story, scope.branch],
        )
        .map_err(|_| "Io")?;
    transaction.commit().map_err(|_| "Io")
}

#[tauri::command]
pub(crate) async fn selected_story_preference(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    selection: Option<Selection>,
) -> Result<Option<Scope>, String> {
    selected_story_preference_for_player(window.label(), workspace.inner(), selection).await
}

pub(crate) async fn selected_story_preference_for_player(
    label: &str,
    workspace: &WorkspaceState,
    selection: Option<Selection>,
) -> Result<Option<Scope>, String> {
    #[cfg(feature = "dev-harness")]
    if crate::harness::active() {
        return Ok(None);
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let lease = workspace.lease.clone();
    let path = workspace.path.with_file_name(FILE_NAME);
    let host = workspace.ready().ok_or("StorageUnavailable")?;
    tauri::async_runtime::spawn_blocking(move || {
        lease.dispatch(epoch, || {
            let Some(Selection {
                session,
                scope,
                generation,
            }) = selection
            else {
                return Ok(read(&path));
            };
            if !valid(&scope) || session.is_empty() || session.len() > 128 {
                return Err("InvalidInput".into());
            }
            let input = json!({
                "version": HOST_VERSION,
                "command": { "op": "open", "session": session, "scope": scope }
            });
            if host.call(input.to_string().as_bytes())["status"] != "ok" {
                return Err("NotFound".into());
            }
            write(&path, &scope, generation)?;
            Ok(Some(scope))
        })
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_survives_reopen_and_replaces_full_scope() {
        let path = std::env::temp_dir().join(format!(
            "locallore-selected-story-{}.sqlite",
            crate::exports::identifier().unwrap()
        ));
        let mut scope = Scope {
            story: "lantern-test".into(),
            branch: "main".into(),
        };
        assert_eq!(read(&path), None);
        write(&path, &scope, None).unwrap();
        assert_eq!(read(&path), Some(scope.clone()));
        scope.branch = "potion-replay-test".into();
        write(&path, &scope, Some(0)).unwrap();
        assert_eq!(read(&path), Some(scope));
        std::fs::write(&path, b"malformed preferences").unwrap();
        assert_eq!(read(&path), None);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn selected_scope_rejects_old_generation_and_preserves_the_current_pointer() {
        let path = std::env::temp_dir().join(format!(
            "locallore-selected-generation-{}.sqlite",
            crate::exports::identifier().unwrap()
        ));
        let old = Scope {
            story: "old-story".into(),
            branch: "main".into(),
        };
        let renewed = Scope {
            story: "new-story".into(),
            branch: "main".into(),
        };
        write(&path, &old, None).unwrap();
        Connection::open(&path).unwrap().execute_batch(
            "CREATE TABLE player_preferences (preference_key TEXT PRIMARY KEY, value TEXT);
             INSERT INTO player_preferences VALUES ('locallore.native-template-write-generation.v1', '1');",
        ).unwrap();
        write(&path, &renewed, Some(1)).unwrap();
        assert_eq!(write(&path, &old, None), Err("StaleWriteGeneration"));
        assert_eq!(write(&path, &old, Some(0)), Err("StaleWriteGeneration"));
        assert_eq!(read(&path), Some(renewed));
        std::fs::remove_file(path).unwrap();
    }
}
