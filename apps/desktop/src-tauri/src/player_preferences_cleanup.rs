//! A closed preference guard for the future native-template cleanup receipt.
//! Only trusted native retirement can install a receipt. The existing player
//! exchange cannot write it, and whole-story retirement has no Desktop route.
use super::{Changes, Snapshot};
use rusqlite::{params, Connection};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) const RECEIPT_PREFIX: &str = "locallore.native-template-cleanup.v1:";
const RETIRED_LANTERN: &str = "retired:lantern-quay-adventure-v1";
const RECENT: &str = "locallore.recent-sessions.v1";
const PREVIEWS: &str = "locallore.session-previews.v1";

fn id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn tuple(value: &str) -> Option<Vec<Value>> {
    serde_json::from_str(value).ok()
}

fn ids(values: &[Value]) -> bool {
    values.iter().all(|v| v.as_str().is_some_and(id))
}

fn scope_owner(scope: &str) -> Option<String> {
    let pair = tuple(scope)?;
    (pair.len() == 2 && ids(&pair)).then(|| pair[0].as_str().unwrap().to_owned())
}

fn response_owner(suffix: &str) -> Option<String> {
    let parts = tuple(suffix)?;
    if parts.len() == 3 && parts[0] == "reply-length" && ids(&parts[1..]) {
        return Some(parts[1].as_str()?.to_owned());
    }
    if parts.len() != 7
        || !parts[4]
            .as_str()
            .is_some_and(|turn| !turn.is_empty() && turn.len() <= 128 && !turn.contains('\0'))
        || !matches!((parts[5].as_u64(), parts[6].as_u64()), (Some(before), Some(after)) if before <= after)
    {
        return None;
    }
    if matches!(
        parts[0].as_str()?,
        "authored" | "authored-model-v2" | "authored-interpretation-v1"
    ) {
        return ids(&parts[1..4]).then(|| parts[1].as_str().unwrap().to_owned());
    }
    ids(&parts[..4]).then(|| parts[0].as_str().unwrap().to_owned())
}

fn direct_owner(key: &str) -> Option<String> {
    for prefix in [
        "locallore.reader-notes.v1.story:",
        "locallore.imported-episode.v1:",
    ] {
        if let Some(story) = key.strip_prefix(prefix) {
            return id(story).then(|| story.to_owned());
        }
    }
    for prefix in [
        "locallore.timeline-name.v1:",
        "locallore.reader.persona.v1:",
    ] {
        if let Some(scope) = key.strip_prefix(prefix) {
            return scope_owner(scope);
        }
    }
    for prefix in [
        "locallore.reader.draft.v1:",
        "locallore.reader.bookmark.v1:",
    ] {
        if let Some(scope) = key.strip_prefix(prefix) {
            let parts = tuple(scope)?;
            return (parts.len() == 3 && ids(&parts))
                .then(|| parts[0].as_str().unwrap().to_owned());
        }
    }
    response_owner(key.strip_prefix("locallore.reader.response.v1.")?)
}

fn aggregate_owner(key: &str, row: &Value) -> Option<String> {
    if key == RECENT {
        let underlying = row.as_str()?;
        return scope_owner(
            underlying
                .strip_prefix("native:")
                .or_else(|| underlying.strip_prefix("authored:"))?,
        );
    }
    let pair = row.as_array()?;
    if pair.len() != 2 {
        return None;
    }
    scope_owner(pair[0].as_str()?)
}

fn scrub_aggregate(
    key: &str,
    value: &str,
    retired: &BTreeSet<String>,
) -> Result<Option<String>, &'static str> {
    if key != RECENT && key != PREVIEWS {
        return Ok(None);
    }
    let mut rows: Vec<Value> = serde_json::from_str(value).map_err(|_| "InvalidInput")?;
    let before = rows.len();
    rows.retain(|row| !aggregate_owner(key, row).is_some_and(|story| retired.contains(&story)));
    if before == rows.len() {
        Ok(None)
    } else {
        serde_json::to_string(&rows)
            .map(Some)
            .map_err(|_| "InvalidInput")
    }
}

fn retired_stories(connection: &Connection) -> rusqlite::Result<BTreeSet<String>> {
    // The next ASCII delimiter closes this exact indexed prefix range.
    let mut query = connection.prepare(
        "SELECT preference_key FROM player_preferences
             WHERE preference_key >= ?1 AND preference_key < ?2 AND value = ?3",
    )?;
    let rows = query.query_map(
        params![
            RECEIPT_PREFIX,
            "locallore.native-template-cleanup.v1;",
            RETIRED_LANTERN
        ],
        |row| row.get::<_, String>(0),
    )?;
    let mut retired = BTreeSet::new();
    for row in rows {
        let key = row?;
        if let Some(story) = key.strip_prefix(RECEIPT_PREFIX).filter(|story| id(story)) {
            retired.insert(story.to_owned());
        }
    }
    Ok(retired)
}

pub(super) fn protect_exchange(
    connection: &Connection,
    seed: &mut Snapshot,
    changes: &mut Changes,
) -> Result<(), &'static str> {
    let retired = retired_stories(connection).map_err(|_| "Io")?;
    if retired.is_empty() {
        return Ok(());
    }
    seed.retain(|key, _| !direct_owner(key).is_some_and(|story| retired.contains(&story)));
    for (key, value) in seed {
        if let Some(filtered) = scrub_aggregate(key, value, &retired)? {
            *value = filtered;
        }
    }
    for (key, value) in changes {
        let Some(value) = value else { continue };
        if direct_owner(key).is_some_and(|story| retired.contains(&story)) {
            return Err("RetiredScope");
        }
        if let Some(filtered) = scrub_aggregate(key, value, &retired)? {
            *value = filtered;
        }
    }
    Ok(())
}

#[cfg(test)]
mod native_cleanup_oracle {
    use super::*;
    use crate::player_preferences::{archive_snapshot, exchange, read};
    use locallore::{contracts::Scope, host::HOST_VERSION, lantern_adventure};
    use locallore_storage::Store;
    use rusqlite::{OpenFlags, TransactionBehavior};
    use serde_json::json;
    use std::{collections::BTreeMap, path::Path};

    // This test-only activation models the final preference transaction after
    // a known template's canonical removal. No app command installs receipts.
    fn finalize_fixture(canon: &Path, prefs: &Path, target: &Scope) -> Result<(), &'static str> {
        let database = Connection::open_with_flags(canon, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Io")?;
        let exists: bool = database
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM stories WHERE story_id = ?1)",
                [&target.story],
                |row| row.get(0),
            )
            .map_err(|_| "Io")?;
        if exists {
            return Err("StoryStillSaved");
        }
        let mut preferences = Connection::open(prefs).map_err(|_| "Io")?;
        let tx = preferences
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| "Io")?;
        let target_only = BTreeSet::from([target.story.clone()]);
        for (key, value) in read(&tx).map_err(|_| "Io")? {
            if direct_owner(&key).as_ref() == Some(&target.story) {
                tx.execute(
                    "UPDATE player_preferences SET value = NULL WHERE preference_key = ?1",
                    [&key],
                )
                .map_err(|_| "Io")?;
            } else if let Some(filtered) = scrub_aggregate(&key, &value, &target_only)? {
                tx.execute(
                    "UPDATE player_preferences SET value = ?2 WHERE preference_key = ?1",
                    params![key, filtered],
                )
                .map_err(|_| "Io")?;
            }
        }
        tx.execute(
            "DELETE FROM selected_story WHERE story = ?1",
            [&target.story],
        )
        .map_err(|_| "Io")?;
        tx.execute(
            "INSERT INTO player_preferences (preference_key, value) VALUES (?1, ?2)
             ON CONFLICT(preference_key) DO UPDATE SET value = excluded.value",
            params![format!("{RECEIPT_PREFIX}{}", target.story), RETIRED_LANTERN],
        )
        .map_err(|_| "Io")?;
        tx.commit().map_err(|_| "Io")
    }

    fn create_adventure(host: &locallore::host::Host) -> Scope {
        let request = json!({"version":HOST_VERSION,"command":{
            "op":"create","seed":lantern_adventure::SEED_ID
        }});
        let reply = host.call(request.to_string().as_bytes());
        assert_eq!(reply["status"], "ok", "{reply}");
        serde_json::from_value(reply["data"]["scope"].clone()).unwrap()
    }

    fn owned_keys(story: &str) -> Vec<String> {
        let mut keys = vec![
            format!("locallore.reader-notes.v1.story:{story}"),
            format!("locallore.imported-episode.v1:{story}"),
            format!(
                "locallore.reader.draft.v1:{}",
                json!([story, "main", "player"])
            ),
            format!(
                "locallore.reader.bookmark.v1:{}",
                json!([story, "main", "player"])
            ),
            format!("locallore.reader.persona.v1:{}", json!([story, "main"])),
            format!("locallore.timeline-name.v1:{}", json!([story, "main"])),
        ];
        for suffix in [
            json!(["reply-length", story, "main"]),
            json!([story, "main", "player", "main", "turn-1", 0, 1]),
            json!(["authored", story, "main", "player", "turn-1", 0, 1]),
            json!(["authored-model-v2", story, "main", "player", "turn-1", 0, 1]),
            json!([
                "authored-interpretation-v1",
                story,
                "main",
                "player",
                "turn-1",
                0,
                1
            ]),
        ] {
            keys.push(format!("locallore.reader.response.v1.{suffix}"));
        }
        keys
    }

    #[test]
    fn native_template_cleanup_preserves_neighbor_and_prevents_reseeding_or_late_writes() {
        let directory = std::env::temp_dir().join(format!(
            "locallore-native-template-cleanup-{}",
            crate::exports::identifier().unwrap()
        ));
        std::fs::create_dir(&directory).unwrap();
        let canon = directory.join("stories-v1.sqlite");
        let prefs = directory.join(crate::selected_story_preference::FILE_NAME);
        let host = locallore_workspace::open(&canon, true).unwrap();
        let target = create_adventure(&host);
        let other = create_adventure(&host);
        drop(host);

        let direct = owned_keys(&target.story);
        let other_note = format!("locallore.reader-notes.v1.story:{}", other.story);
        let prefix_neighbor = format!("locallore.reader-notes.v1.story:{}-neighbor", target.story);
        let title_note = format!("locallore.reader-notes.v1.title:{}", target.story);
        let cast = format!("locallore.creator.cast-art.v1:{}", target.story);
        let global = "locallore.reader-notes.v1.global";
        let unrelated = [
            other_note.as_str(),
            prefix_neighbor.as_str(),
            title_note.as_str(),
            cast.as_str(),
            global,
            "locallore.creator.v1",
        ];
        let target_scope = json!([target.story, target.branch]);
        let other_scope = json!([other.story, other.branch]);
        let target_recent = format!("native:{target_scope}");
        let other_recent = format!("native:{other_scope}");
        let recents = json!([target_recent, other_recent, "title:stable"]);
        let previews = json!([
            [target_scope.to_string(), {"revision":0,"place":"synthetic target"}],
            [other_scope.to_string(), {"revision":0,"place":"synthetic other"}],
        ]);
        let mut stored: Snapshot = direct
            .iter()
            .cloned()
            .map(|key| (key, "target private".to_owned()))
            .collect();
        for key in unrelated {
            stored.insert(key.into(), "retained value".into());
        }
        stored.insert(RECENT.into(), recents.to_string());
        stored.insert(PREVIEWS.into(), previews.to_string());
        exchange(&prefs, stored.clone(), Changes::new()).unwrap();
        let side = Connection::open(&prefs).unwrap();
        side.execute_batch(
            "CREATE TABLE selected_story (singleton INTEGER PRIMARY KEY, story TEXT NOT NULL, branch TEXT NOT NULL)",
        )
        .unwrap();
        side.execute(
            "INSERT INTO selected_story VALUES (1, ?1, ?2)",
            params![target.story, target.branch],
        )
        .unwrap();
        assert_eq!(
            finalize_fixture(&canon, &prefs, &target),
            Err("StoryStillSaved")
        );
        assert_eq!(archive_snapshot(&prefs).unwrap(), stored);

        let mut store = Store::open(&canon, None).unwrap();
        let plan = store.prepare_story_deletion(&target, 0, &|| false).unwrap();
        assert_eq!(
            store.delete_story(plan, &|| false).unwrap().story_id,
            target.story
        );
        finalize_fixture(&canon, &prefs, &target).unwrap();
        let gone: usize = side
            .query_row("SELECT count(*) FROM selected_story", [], |r| r.get(0))
            .unwrap();
        assert_eq!(gone, 0);
        for key in &direct {
            let tombstone: Option<String> = side
                .query_row(
                    "SELECT value FROM player_preferences WHERE preference_key = ?1",
                    [key],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(tombstone, None);
        }
        let new_target_key = format!(
            "locallore.reader.draft.v1:{}",
            json!([target.story, "unseen", "player"])
        );
        let mut legacy = stored.clone();
        legacy.insert(new_target_key.clone(), "unseen legacy draft".into());
        let reopened = exchange(&prefs, legacy, Changes::new()).unwrap();
        for key in direct.iter().chain([&new_target_key]) {
            assert!(!reopened.contains_key(key));
        }
        assert!(!reopened.keys().any(|key| key.starts_with(RECEIPT_PREFIX)));
        for key in unrelated {
            assert_eq!(reopened.get(key), stored.get(key));
        }
        assert_eq!(
            reopened[RECENT],
            json!([other_recent, "title:stable"]).to_string()
        );
        assert_eq!(
            serde_json::from_str::<Value>(&reopened[PREVIEWS]).unwrap(),
            json!([previews[1]])
        );
        assert_eq!(
            exchange(
                &prefs,
                Snapshot::new(),
                BTreeMap::from([(new_target_key.clone(), Some("late composer save".into()))])
            ),
            Err("RetiredScope")
        );
        assert_eq!(
            exchange(
                &prefs,
                Snapshot::new(),
                BTreeMap::from([(format!("{RECEIPT_PREFIX}{}", target.story), None)])
            ),
            Err("InvalidInput")
        );

        let changed = exchange(
            &prefs,
            Snapshot::new(),
            BTreeMap::from([
                (RECENT.into(), Some(recents.to_string())),
                (PREVIEWS.into(), Some(previews.to_string())),
                (
                    other_note.clone(),
                    Some("other story remains editable".into()),
                ),
            ]),
        )
        .unwrap();
        assert_eq!(changed[RECENT], reopened[RECENT]);
        assert_eq!(changed[PREVIEWS], reopened[PREVIEWS]);
        assert_eq!(changed[&other_note], "other story remains editable");
        assert!(!archive_snapshot(&prefs)
            .unwrap()
            .contains_key(&new_target_key));

        let canonical_other: bool =
            Connection::open_with_flags(&canon, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM stories WHERE story_id = ?1)",
                    [&other.story],
                    |r| r.get(0),
                )
                .unwrap();
        assert!(canonical_other);
    }
}
