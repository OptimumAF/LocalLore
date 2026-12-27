//! A closed preference guard for the future native-template cleanup receipt.
//! Only trusted native retirement can install a receipt. The existing player
//! exchange cannot write it, and whole-story retirement has no Desktop route.
use super::{read, Changes, Snapshot};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde_json::Value;
use std::{collections::BTreeSet, path::Path};

pub(super) use locallore_storage::playable_archive::{
    NATIVE_TEMPLATE_CLEANUP_PREFIX as RECEIPT_PREFIX,
    NATIVE_TEMPLATE_PENDING_PREFIX as PENDING_PREFIX,
    NATIVE_TEMPLATE_RESTORED_PREFIX as RESTORED_PREFIX,
    NATIVE_TEMPLATE_WRITE_GENERATION as WRITE_GENERATION,
};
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

pub(super) fn private_key(key: &str) -> bool {
    key == WRITE_GENERATION
        || key.starts_with(RECEIPT_PREFIX)
        || key.starts_with(PENDING_PREFIX)
        || key.starts_with(RESTORED_PREFIX)
}

fn decode_generation(value: &str) -> Result<u32, &'static str> {
    let generation = value.parse::<u32>().map_err(|_| "InvalidWriteGeneration")?;
    if generation == 0 || value != generation.to_string() {
        return Err("InvalidWriteGeneration");
    }
    Ok(generation)
}

pub(super) fn write_generation(connection: &Connection) -> Result<u32, &'static str> {
    if !table_exists(connection, "player_preferences")? {
        return Ok(0);
    }
    let value = connection
        .query_row(
            "SELECT value FROM player_preferences WHERE preference_key = ?1",
            [WRITE_GENERATION],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .map_err(|_| "Io")?;
    match value {
        None => Ok(0),
        Some(Some(value)) => decode_generation(&value),
        Some(None) => Err("InvalidWriteGeneration"),
    }
}

pub(super) fn require_generation(
    connection: &Connection,
    expected: Option<u32>,
) -> Result<u32, &'static str> {
    let actual = write_generation(connection)?;
    if expected.unwrap_or(0) != actual {
        return Err("StaleWriteGeneration");
    }
    Ok(actual)
}

fn restored_stories(
    connection: &Connection,
    generation: u32,
) -> Result<BTreeSet<String>, &'static str> {
    let mut statement = connection
        .prepare(
            "SELECT preference_key, value FROM player_preferences
             WHERE preference_key >= ?1 AND preference_key < ?2",
        )
        .map_err(|_| "Io")?;
    let rows = statement
        .query_map(
            params![RESTORED_PREFIX, "locallore.native-template-restored.v1;"],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
        )
        .map_err(|_| "Io")?;
    let mut restored = BTreeSet::new();
    for row in rows {
        let (key, value) = row.map_err(|_| "Io")?;
        let story = key
            .strip_prefix(RESTORED_PREFIX)
            .filter(|story| id(story))
            .ok_or("InvalidWriteGeneration")?;
        if restored.len() >= super::MAX_ENTRIES {
            return Err("TooLarge");
        }
        if decode_generation(value.as_deref().ok_or("InvalidWriteGeneration")?)? > generation {
            return Err("InvalidWriteGeneration");
        }
        restored.insert(story.to_owned());
    }
    Ok(restored)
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
    if let Some(scope) = key.strip_prefix("locallore.reader.persona.v1:") {
        // The reader still falls back to the original story-wide persona.
        if id(scope) {
            return Some(scope.to_owned());
        }
        return scope_owner(scope);
    }
    if let Some(scope) = key.strip_prefix("locallore.timeline-name.v1:") {
        return scope_owner(scope);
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

pub(super) fn preview_resources(
    path: &Path,
    story: &str,
) -> Result<serde_json::Value, &'static str> {
    #[derive(Default, serde::Serialize)]
    struct Counts {
        direct: usize,
        recent_entries: usize,
        preview_entries: usize,
        selected: i64,
    }
    let mut count = Counts::default();
    if path.try_exists().map_err(|_| "Io")? {
        let mut connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Io")?;
        connection
            .busy_timeout(crate::selected_story_preference::BUSY_TIMEOUT)
            .map_err(|_| "Io")?;
        let tx = connection.transaction().map_err(|_| "Io")?;
        if table_exists(&tx, "player_preferences")? {
            let (archived_title, reserved): (bool, bool) = tx
                .query_row(
                    "SELECT
                    EXISTS (SELECT 1 FROM player_preferences WHERE preference_key = ?1),
                    EXISTS (SELECT 1 FROM player_preferences WHERE preference_key IN (?2, ?3))",
                    params![
                        format!("locallore.creator.archived-title.v1:{story}"),
                        format!("{PENDING_PREFIX}{story}"),
                        format!("{RECEIPT_PREFIX}{story}"),
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(|_| "Io")?;
            if archived_title {
                return Err("UnsupportedStoryKind");
            }
            if reserved {
                return Err("StoryCleanupPending");
            }
            for (key, value) in read(&tx).map_err(|_| "Io")? {
                if direct_owner(&key).as_deref() == Some(story) {
                    count.direct += 1;
                } else if matches!(key.as_str(), RECENT | PREVIEWS) {
                    let rows: Vec<Value> =
                        serde_json::from_str(&value).map_err(|_| "InvalidInput")?;
                    let owned = rows
                        .iter()
                        .filter(|row| aggregate_owner(&key, row).as_deref() == Some(story))
                        .count();
                    if key == RECENT {
                        count.recent_entries = owned;
                    } else {
                        count.preview_entries = owned;
                    }
                }
            }
        }
        if table_exists(&tx, "selected_story")? {
            count.selected = tx
                .query_row(
                    "SELECT count(*) FROM selected_story WHERE story = ?1",
                    [story],
                    |row| row.get(0),
                )
                .map_err(|_| "Io")?;
        }
        tx.commit().map_err(|_| "Io")?;
    }
    serde_json::to_value(count).map_err(|_| "Internal")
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

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum PendingPhase {
    Reviewed,
    StoreMayHaveCommitted,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct PendingReceipt {
    version: u16,
    nonce: String,
    story: String,
    root: String,
    revision: u64,
    database: [u64; 2],
    phase: PendingPhase,
}

fn decode_pending(key: &str, value: &str) -> Result<PendingReceipt, &'static str> {
    if value.len() > 1024 {
        return Err("InvalidCleanupReceipt");
    }
    let pending: PendingReceipt =
        serde_json::from_str(value).map_err(|_| "InvalidCleanupReceipt")?;
    if pending.version != 1
        || !id(&pending.nonce)
        || !id(&pending.story)
        || !id(&pending.root)
        || pending.revision > i64::MAX as u64
        || pending.database[1] == 0
        || key.strip_prefix(PENDING_PREFIX) != Some(pending.story.as_str())
    {
        return Err("InvalidCleanupReceipt");
    }
    Ok(pending)
}

fn pending_receipts(connection: &Connection) -> Result<Vec<PendingReceipt>, &'static str> {
    let mut query = connection
        .prepare(
            "SELECT preference_key, value FROM player_preferences
             WHERE preference_key >= ?1 AND preference_key < ?2 AND value IS NOT NULL",
        )
        .map_err(|_| "Io")?;
    let rows = query
        .query_map(
            params![PENDING_PREFIX, "locallore.native-template-pending.v1;"],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(|_| "Io")?;
    let mut pending = Vec::new();
    for row in rows {
        let (key, value) = row.map_err(|_| "Io")?;
        if pending.len() >= super::MAX_ENTRIES {
            return Err("TooLarge");
        }
        pending.push(decode_pending(&key, &value)?);
    }
    Ok(pending)
}

pub(super) fn protect_exchange(
    connection: &Connection,
    generation: u32,
    seed: &mut Snapshot,
    changes: &mut Changes,
) -> Result<(), &'static str> {
    let retired = retired_stories(connection).map_err(|_| "Io")?;
    let armed: BTreeSet<_> = pending_receipts(connection)?
        .into_iter()
        .filter(|pending| pending.phase == PendingPhase::StoreMayHaveCommitted)
        .map(|pending| pending.story)
        .collect();
    if !seed.is_empty() {
        let mut blocked = restored_stories(connection, generation)?;
        blocked.extend(retired.iter().chain(&armed).cloned());
        if !blocked.is_empty() {
            seed.retain(|key, _| !direct_owner(key).is_some_and(|story| blocked.contains(&story)));
            for (key, value) in seed {
                if let Some(filtered) = scrub_aggregate(key, value, &blocked)? {
                    *value = filtered;
                }
            }
        }
    }
    if retired.is_empty() && armed.is_empty() {
        return Ok(());
    }
    for (key, value) in changes {
        if let Some(story) = direct_owner(key) {
            if armed.contains(&story) {
                return Err("StoryCleanupPending");
            }
            if value.is_some() && retired.contains(&story) {
                return Err("RetiredScope");
            }
        }
        // Keep any already saved rows for an ambiguous pending owner. Shared
        // maps can otherwise erase them just by sending a replacement list.
        if !armed.is_empty() && matches!(key.as_str(), RECENT | PREVIEWS) {
            let previous: Option<String> = connection
                .query_row(
                    "SELECT value FROM player_preferences
                     WHERE preference_key = ?1 AND value IS NOT NULL",
                    [&key],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|_| "Io")?;
            for candidate in previous.iter().chain(value.iter()) {
                if scrub_aggregate(key, candidate, &armed)?.is_some() {
                    return Err("StoryCleanupPending");
                }
            }
        }
        if let Some(value) = value {
            if let Some(filtered) = scrub_aggregate(key, value, &retired)? {
                *value = filtered;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Eq, PartialEq)]
enum Disposition {
    ReviewedIntact,
    CleanupOwed,
    Held,
}

pub(super) fn catalog_identity(path: &Path) -> Result<[u64; 2], &'static str> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| "CatalogIdentity")?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("CatalogIdentity");
    }
    #[cfg(windows)]
    {
        use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
        };
        if metadata.file_attributes() & 0x400 != 0 {
            return Err("CatalogIdentity");
        }
        let file = std::fs::File::open(path).map_err(|_| "CatalogIdentity")?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // The readable file handle and result buffer outlive this metadata call.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }
            .map_err(|_| "CatalogIdentity")?;
        let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        if index == 0 || info.dwFileAttributes & 0x400 != 0 {
            return Err("CatalogIdentity");
        }
        return Ok([u64::from(info.dwVolumeSerialNumber), index]);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok([metadata.dev(), metadata.ino()])
    }
    #[cfg(not(any(unix, windows)))]
    Err("CatalogIdentity")
}

fn lookup_pending(
    connection: &Connection,
    story: &str,
) -> Result<Option<PendingReceipt>, &'static str> {
    let key = format!("{PENDING_PREFIX}{story}");
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM player_preferences WHERE preference_key = ?1",
            [&key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| "Io")?;
    value.map(|value| decode_pending(&key, &value)).transpose()
}

fn readback(canon: &Path, pending: &PendingReceipt) -> Result<Disposition, &'static str> {
    if catalog_identity(canon)? != pending.database {
        return Ok(Disposition::Held);
    }
    let database =
        Connection::open_with_flags(canon, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| "Io")?;
    // A missing root-branch row must not look like an absent story.
    let current: Option<(String, Option<i64>)> = database
        .query_row(
            "SELECT stories.root_branch, branches.head_revision
             FROM stories LEFT JOIN branches ON stories.story_id = branches.story_id
              AND stories.root_branch = branches.branch_id
             WHERE stories.story_id = ?1",
            [&pending.story],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|_| "Io")?;
    if catalog_identity(canon)? != pending.database {
        return Ok(Disposition::Held);
    }
    Ok(match (pending.phase, current) {
        (PendingPhase::Reviewed, Some((root, Some(head))))
            if root == pending.root && u64::try_from(head).ok() == Some(pending.revision) =>
        {
            Disposition::ReviewedIntact
        }
        (PendingPhase::StoreMayHaveCommitted, None) => Disposition::CleanupOwed,
        _ => Disposition::Held,
    })
}

fn table_exists(connection: &Connection, table: &str) -> Result<bool, &'static str> {
    connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )
        .map_err(|_| "Io")
}

// This entry is shared by packaged Desktop and owned stdio before their first
// preference exchange. It can finish an existing receipt but cannot issue one.
pub(super) fn recover_before_startup(canon: &Path, prefs: &Path) -> Result<(), &'static str> {
    if !prefs.try_exists().map_err(|_| "Io")? {
        return Ok(());
    }
    let connection =
        Connection::open_with_flags(prefs, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| "Io")?;
    connection
        .busy_timeout(crate::selected_story_preference::BUSY_TIMEOUT)
        .map_err(|_| "Io")?;
    if !table_exists(&connection, "player_preferences")? {
        return Ok(());
    }
    let pending = pending_receipts(&connection)?;
    drop(connection);
    for receipt in pending {
        if receipt.phase == PendingPhase::StoreMayHaveCommitted
            && readback(canon, &receipt) == Ok(Disposition::CleanupOwed)
        {
            finalize_cleanup(canon, prefs, &receipt)?;
        }
    }
    Ok(())
}

// Complete the preference-side change only for the exact armed receipt and
// after verifying the absence in its original canonical database.
fn finalize_cleanup(
    canon: &Path,
    prefs: &Path,
    expected: &PendingReceipt,
) -> Result<(), &'static str> {
    let mut preferences =
        Connection::open_with_flags(prefs, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(|_| "Io")?;
    preferences
        .busy_timeout(crate::selected_story_preference::BUSY_TIMEOUT)
        .map_err(|_| "Io")?;
    let tx = preferences
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| "Io")?;
    if lookup_pending(&tx, &expected.story)?.as_ref() != Some(expected)
        || readback(canon, expected)? != Disposition::CleanupOwed
    {
        return Err("CleanupHeld");
    }
    let target_only = BTreeSet::from([expected.story.clone()]);
    for (key, value) in read(&tx).map_err(|_| "Io")? {
        if direct_owner(&key).as_ref() == Some(&expected.story) {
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
    if table_exists(&tx, "selected_story")? {
        tx.execute(
            "DELETE FROM selected_story WHERE story = ?1",
            [&expected.story],
        )
        .map_err(|_| "Io")?;
    }
    tx.execute(
        "INSERT INTO player_preferences (preference_key, value) VALUES (?1, ?2)
         ON CONFLICT(preference_key) DO UPDATE SET value = excluded.value",
        params![
            format!("{RECEIPT_PREFIX}{}", expected.story),
            RETIRED_LANTERN
        ],
    )
    .map_err(|_| "Io")?;
    // Keep the existing reservation value readable by earlier Desktop builds.
    // The completed native provenance never passes through player preferences.
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS native_template_removal_provenance (
             story TEXT PRIMARY KEY NOT NULL,
             receipt TEXT NOT NULL
         )",
    )
    .map_err(|_| "Io")?;
    let provenance = serde_json::json!({
        "version": 1,
        "template": locallore::lantern_adventure::SEED_ID,
        "nonce": expected.nonce,
        "story": expected.story,
        "root": expected.root,
        "removed_revision": expected.revision,
        "database": expected.database,
    });
    tx.execute(
        "INSERT INTO native_template_removal_provenance (story, receipt) VALUES (?1, ?2)
         ON CONFLICT(story) DO UPDATE SET receipt = excluded.receipt",
        params![expected.story, provenance.to_string()],
    )
    .map_err(|_| "Io")?;
    tx.execute(
        "DELETE FROM player_preferences WHERE preference_key = ?1",
        [format!("{PENDING_PREFIX}{}", expected.story)],
    )
    .map_err(|_| "Io")?;
    tx.commit().map_err(|_| "Io")
}

#[cfg(test)]
mod native_cleanup_oracle {
    use super::*;
    use crate::player_preferences::{archive_snapshot, exchange, exchange_with_generation};
    use locallore::{contracts::Scope, host::HOST_VERSION, lantern_adventure};
    use locallore_storage::Store;
    use serde_json::json;
    use std::collections::BTreeMap;

    // Test-only intent issuer. A future product caller must hold the workspace's
    // mutation admission across the consent and Store boundaries.
    fn save_pending(connection: &Connection, pending: &PendingReceipt) -> Result<(), &'static str> {
        let key = format!("{PENDING_PREFIX}{}", pending.story);
        let value = serde_json::to_string(pending).map_err(|_| "InvalidCleanupReceipt")?;
        decode_pending(&key, &value)?;
        connection
            .execute(
                "INSERT INTO player_preferences (preference_key, value) VALUES (?1, ?2)
             ON CONFLICT(preference_key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|_| "Io")?;
        Ok(())
    }

    fn stage_review(
        canon: &Path,
        prefs: &Path,
        target: &Scope,
    ) -> Result<PendingReceipt, &'static str> {
        let identity = catalog_identity(canon)?;
        let mut store = Store::open_read_only(canon).map_err(|_| "Io")?;
        let resumed = store.resume(target).map_err(|_| "Scope")?;
        if resumed.engine.seed().id != lantern_adventure::SEED_ID {
            return Err("Scope");
        }
        let revision = resumed.engine.revision();
        let verified = store
            .prepare_story_deletion(target, revision, &|| false)
            .map_err(|_| "Scope")?;
        if verified.preview().root_branch != target.branch || catalog_identity(canon)? != identity {
            return Err("Scope");
        }
        let pending = PendingReceipt {
            version: 1,
            nonce: crate::exports::identifier().map_err(|_| "Io")?,
            story: target.story.clone(),
            root: target.branch.clone(),
            revision,
            database: identity,
            phase: PendingPhase::Reviewed,
        };
        let mut connection = Connection::open(prefs).map_err(|_| "Io")?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| "Io")?;
        if lookup_pending(&tx, &target.story)?.is_some() {
            return Err("StoryCleanupPending");
        }
        save_pending(&tx, &pending)?;
        tx.commit().map_err(|_| "Io")?;
        Ok(pending)
    }

    fn change_review(
        canon: &Path,
        prefs: &Path,
        reviewed: &PendingReceipt,
        start_store: bool,
    ) -> Result<Option<PendingReceipt>, &'static str> {
        let mut connection = Connection::open(prefs).map_err(|_| "Io")?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| "Io")?;
        if lookup_pending(&tx, &reviewed.story)?.as_ref() != Some(reviewed)
            || reviewed.phase != PendingPhase::Reviewed
            || readback(canon, reviewed)? != Disposition::ReviewedIntact
        {
            return Err("InvalidCleanupReceipt");
        }
        let next = if start_store {
            let pending = PendingReceipt {
                phase: PendingPhase::StoreMayHaveCommitted,
                ..reviewed.clone()
            };
            save_pending(&tx, &pending)?;
            Some(pending)
        } else {
            tx.execute(
                "DELETE FROM player_preferences WHERE preference_key = ?1",
                [format!("{PENDING_PREFIX}{}", reviewed.story)],
            )
            .map_err(|_| "Io")?;
            None
        };
        tx.commit().map_err(|_| "Io")?;
        Ok(next)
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
            format!("locallore.reader.persona.v1:{story}"),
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
        let other_persona = format!("locallore.reader.persona.v1:{}-neighbor", target.story);
        let title_note = format!("locallore.reader-notes.v1.title:{}", target.story);
        let cast = format!("locallore.creator.cast-art.v1:{}", target.story);
        let global = "locallore.reader-notes.v1.global";
        let unrelated = [
            other_note.as_str(),
            prefix_neighbor.as_str(),
            other_persona.as_str(),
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
        let reviewed = stage_review(&canon, &prefs, &target).unwrap();
        let armed = change_review(&canon, &prefs, &reviewed, true)
            .unwrap()
            .unwrap();
        assert_eq!(finalize_cleanup(&canon, &prefs, &armed), Err("CleanupHeld"));
        assert_eq!(archive_snapshot(&prefs).unwrap(), stored);

        let mut store = Store::open(&canon, None).unwrap();
        let plan = store.prepare_story_deletion(&target, 0, &|| false).unwrap();
        assert_eq!(
            store.delete_story(plan, &|| false).unwrap().story_id,
            target.story
        );
        finalize_cleanup(&canon, &prefs, &armed).unwrap();
        let gone: i64 = side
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
        let retired_persona = format!("locallore.reader.persona.v1:{}", target.story);
        assert_eq!(
            exchange(
                &prefs,
                Snapshot::new(),
                Changes::from([(retired_persona, Some("late persona save".into()))])
            ),
            Err("RetiredScope")
        );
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

    struct RecoveryFixture {
        directory: std::path::PathBuf,
        canon: std::path::PathBuf,
        prefs: std::path::PathBuf,
        target: Scope,
        other: Scope,
        note: String,
        baseline: Snapshot,
    }

    impl RecoveryFixture {
        fn new(with_selected_pointer: bool) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "locallore-pending-template-{}",
                crate::exports::identifier().unwrap()
            ));
            std::fs::create_dir(&directory).unwrap();
            let canon = directory.join("stories-v1.sqlite");
            let prefs = directory.join(crate::selected_story_preference::FILE_NAME);
            let host = locallore_workspace::open(&canon, true).unwrap();
            let target = create_adventure(&host);
            let other = create_adventure(&host);
            drop(host);
            let note = format!("locallore.reader-notes.v1.story:{}", target.story);
            let other_note = format!("locallore.reader-notes.v1.story:{}", other.story);
            let recent = json!([
                format!("native:{}", json!([target.story, target.branch])),
                format!("native:{}", json!([other.story, other.branch])),
            ]);
            let baseline = BTreeMap::from([
                (note.clone(), "synthetic story note".into()),
                (other_note, "other saved note".into()),
                (RECENT.into(), recent.to_string()),
            ]);
            exchange(&prefs, baseline.clone(), Changes::new()).unwrap();
            if with_selected_pointer {
                let preferences = Connection::open(&prefs).unwrap();
                preferences.execute_batch(
                    "CREATE TABLE selected_story (singleton INTEGER PRIMARY KEY, story TEXT NOT NULL, branch TEXT NOT NULL)",
                ).unwrap();
                preferences
                    .execute(
                        "INSERT INTO selected_story VALUES (1, ?1, ?2)",
                        params![target.story, target.branch],
                    )
                    .unwrap();
            }
            Self {
                directory,
                canon,
                prefs,
                target,
                other,
                note,
                baseline,
            }
        }

        fn arm(&self) -> PendingReceipt {
            let reviewed = stage_review(&self.canon, &self.prefs, &self.target).unwrap();
            change_review(&self.canon, &self.prefs, &reviewed, true)
                .unwrap()
                .unwrap()
        }
    }

    #[test]
    #[ignore = "manual synthetic profile for the Windows restore picker"]
    fn prepare_native_restore_picker_fixture() {
        let fixture = RecoveryFixture::new(true);
        let armed = fixture.arm();
        let mut store = Store::open(&fixture.canon, None).unwrap();
        let archive = store
            .export_archive(&fixture.target.story, &|| false)
            .unwrap();
        let plan = store
            .prepare_story_deletion(&fixture.target, armed.revision, &|| false)
            .unwrap();
        store.delete_story(plan, &|| false).unwrap();
        finalize_cleanup(&fixture.canon, &fixture.prefs, &armed).unwrap();
        std::fs::write(fixture.directory.join("removed.json"), archive.bytes()).unwrap();
        println!("Synthetic fixture: {}", fixture.directory.display());
    }

    #[test]
    fn reactivated_scope_refuses_stale_writes_and_new_legacy_seed_values() {
        let fixture = RecoveryFixture::new(true);
        let (before, captured) =
            exchange_with_generation(&fixture.prefs, Snapshot::new(), Changes::new(), None)
                .unwrap();
        assert_eq!(captured, 0);
        assert_eq!(before, fixture.baseline);
        let old_save = Changes::from([
            (fixture.note.clone(), Some("queued old note".into())),
            (RECENT.into(), Some(before[RECENT].clone())),
        ]);
        let armed = fixture.arm();
        let mut store = Store::open(&fixture.canon, None).unwrap();
        let archive = store
            .export_archive(&fixture.target.story, &|| false)
            .unwrap();
        let plan = store
            .prepare_story_deletion(&fixture.target, armed.revision, &|| false)
            .unwrap();
        store.delete_story(plan, &|| false).unwrap();
        finalize_cleanup(&fixture.canon, &fixture.prefs, &armed).unwrap();
        use locallore_storage::ArchiveError;
        let identity = catalog_identity(&fixture.canon).unwrap();
        let prepare = |store: &Store| {
            store
                .prepare_native_template_restore(archive.bytes(), identity, &|| false)
                .unwrap()
        };
        let exact_digest = prepare(&store).archive_sha256().to_owned();
        assert!(matches!(
            store.prepare_native_template_restore(archive.bytes(), [identity[0], 0], &|| false),
            Err(ArchiveError::NativeTemplateRetirement)
        ));
        let plan = prepare(&store);
        assert_eq!(
            store.commit_native_template_restore(plan, "different-archive", identity, &|| false),
            Err(ArchiveError::NativeTemplateRetirement)
        );
        let plan = prepare(&store);
        assert_eq!(
            store.commit_native_template_restore(plan, &exact_digest, identity, &|| true),
            Err(ArchiveError::Cancelled)
        );

        // A journal change after the preview must also be refused under the
        // commit locks. Only the fixture changes its own journal mode.
        let journal_plan = prepare(&store);
        let sidecar = Connection::open(&fixture.prefs).unwrap();
        let mode = |sql| {
            sidecar
                .query_row(sql, [], |row| row.get::<_, String>(0))
                .unwrap()
        };
        assert_eq!(mode("PRAGMA journal_mode=WAL"), "wal");
        assert_eq!(
            store.commit_native_template_restore(journal_plan, &exact_digest, identity, &|| false),
            Err(ArchiveError::NativeTemplateRetirement)
        );
        assert_eq!(mode("PRAGMA journal_mode"), "wal");
        assert_eq!(mode("PRAGMA journal_mode=DELETE"), "delete");

        // The preference failure happens after the ordinary canonical inserts.
        // Reading the other connection after the rollback must see neither update.
        let blocked = prepare(&store);
        sidecar
            .execute_batch(&format!(
                "CREATE TRIGGER blocked_generation BEFORE INSERT ON player_preferences
             WHEN NEW.preference_key = '{WRITE_GENERATION}'
             BEGIN SELECT RAISE(ABORT,'fixture generation write failed'); END;"
            ))
            .unwrap();
        assert!(store
            .commit_native_template_restore(blocked, &exact_digest, identity, &|| false)
            .is_err());
        assert!(store.resume(&fixture.target).is_err());
        assert_eq!(write_generation(&sidecar), Ok(0));
        let reserved: bool = sidecar
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM player_preferences WHERE preference_key = ?1)",
                [format!("{RECEIPT_PREFIX}{}", fixture.target.story)],
                |row| row.get(0),
            )
            .unwrap();
        assert!(reserved);
        sidecar
            .execute_batch("DROP TRIGGER blocked_generation")
            .unwrap();
        drop(sidecar);

        drop(store);
        #[cfg(windows)]
        {
            use crate::{archive, lease::WindowLease};
            let selected = fixture.directory.join("chosen-backup.json");
            std::fs::write(&selected, archive.bytes()).unwrap();
            let host =
                std::sync::Arc::new(locallore_workspace::open(&fixture.canon, true).unwrap());
            let broker = std::sync::Arc::new(archive::ArchiveBroker::default());
            let lease = std::sync::Arc::new(WindowLease::default());
            let epoch = lease.begin().unwrap();
            let done = |initial: Value| {
                let id = initial["operation_id"].as_u64().unwrap();
                let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
                loop {
                    let state = broker.status(&lease, epoch, id).unwrap();
                    if state["running"] == false {
                        break state;
                    }
                    assert!(std::time::Instant::now() < end);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            let preview = || {
                let host = host.clone();
                let catalog = fixture.canon.clone();
                let file = selected.clone();
                done(
                    broker
                        .start(lease.clone(), epoch, move |w| {
                            archive::preview_restore_input(w, Some(file), &catalog, &host)
                        })
                        .unwrap(),
                )
            };
            let reviewed = preview();
            assert!(reviewed["error"].is_null(), "{reviewed}");
            assert_eq!(reviewed["result"]["restore_file_sha256"], exact_digest);
            let token = reviewed["result"]["token"].as_str().unwrap().to_owned();
            let catalog = fixture.canon.clone();
            let ordinary = done(
                broker
                    .start(lease.clone(), epoch, move |w| {
                        archive::import(w, &token, &catalog)
                    })
                    .unwrap(),
            );
            assert_eq!(ordinary["error"], "InvalidArchiveInput");

            let reviewed = preview();
            assert!(reviewed["error"].is_null(), "{reviewed}");
            let token = reviewed["result"]["token"].as_str().unwrap().to_owned();
            let catalog = fixture.canon.clone();
            let hash = exact_digest.clone();
            let restored = done(
                broker
                    .start(lease.clone(), epoch, move |w| {
                        archive::restore(w, &token, &hash, &catalog, &host)
                    })
                    .unwrap(),
            );
            assert!(restored["error"].is_null(), "{restored}");
            assert_eq!(restored["result"]["status"], "restored");
            assert_eq!(
                restored["result"]["root"],
                serde_json::to_value(&fixture.target).unwrap()
            );
            assert_eq!(restored["result"]["restore_file_sha256"], exact_digest);
            broker.drain(epoch);
        }
        #[cfg(not(windows))]
        {
            let mut store = Store::open(&fixture.canon, None).unwrap();
            let choice = prepare(&store);
            let restored = store
                .commit_native_template_restore(choice, &exact_digest, identity, &|| false)
                .unwrap();
            assert_eq!(restored.root, fixture.target);
        }
        let store = Store::open(&fixture.canon, None).unwrap();
        assert!(matches!(
            store.prepare_native_template_restore(archive.bytes(), identity, &|| false),
            Err(ArchiveError::Conflict)
        ));
        drop(store);
        let mut cold = Store::open_read_only(&fixture.canon).unwrap();
        let exported = cold
            .export_archive(&fixture.target.story, &|| false)
            .unwrap();
        assert_eq!(
            archive.preview().payload_sha256,
            exported.preview().payload_sha256
        );
        assert!(cold.resume(&fixture.other).is_ok());
        drop(cold);
        for generation in [None, Some(captured)] {
            assert_eq!(
                exchange_with_generation(
                    &fixture.prefs,
                    Snapshot::new(),
                    old_save.clone(),
                    generation
                ),
                Err("StaleWriteGeneration")
            );
        }
        let unseen_draft = format!(
            "locallore.reader.draft.v1:{}",
            json!([fixture.target.story, fixture.target.branch, "invite"])
        );
        let legacy_persona = format!("locallore.reader.persona.v1:{}", fixture.target.story);
        let legacy = Snapshot::from([
            (fixture.note.clone(), "legacy note".into()),
            (legacy_persona.clone(), "legacy persona".into()),
            (
                unseen_draft.clone(),
                "legacy draft with no tombstone".into(),
            ),
            (RECENT.into(), before[RECENT].clone()),
        ]);
        let (_, current) =
            exchange_with_generation(&fixture.prefs, Snapshot::new(), Changes::new(), None)
                .unwrap();
        assert_eq!(current, 1);
        let (after, _) =
            exchange_with_generation(&fixture.prefs, legacy, Changes::new(), Some(current))
                .unwrap();
        assert!(!after.contains_key(&fixture.note));
        assert!(!after.contains_key(&unseen_draft));
        assert!(!after.contains_key(&legacy_persona));
        assert_eq!(
            after[RECENT],
            json!([format!(
                "native:{}",
                json!([fixture.other.story, fixture.other.branch])
            )])
            .to_string()
        );
        assert!(after.keys().all(|key| !private_key(key)));
        let (new, _) = exchange_with_generation(
            &fixture.prefs,
            Snapshot::new(),
            Changes::from([
                (fixture.note.clone(), Some("fresh explicit note".into())),
                (unseen_draft.clone(), Some("fresh explicit draft".into())),
            ]),
            Some(current),
        )
        .unwrap();
        assert_eq!(new[&fixture.note], "fresh explicit note");
        assert_eq!(new[&unseen_draft], "fresh explicit draft");
        let reopened = archive_snapshot(&fixture.prefs).unwrap();
        assert_eq!(reopened[&fixture.note], new[&fixture.note]);
        assert_eq!(reopened[&unseen_draft], new[&unseen_draft]);
    }

    #[test]
    fn reviewed_cancellation_and_same_id_restore_keep_saved_preferences_intact() {
        let fixture = RecoveryFixture::new(true);
        let reviewed = stage_review(&fixture.canon, &fixture.prefs, &fixture.target).unwrap();
        assert_eq!(
            readback(&fixture.canon, &reviewed),
            Ok(Disposition::ReviewedIntact)
        );
        drop(crate::WorkspaceState::new(fixture.canon.clone()).unwrap());
        assert!(stage_review(&fixture.canon, &fixture.prefs, &fixture.target).is_err());
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), fixture.baseline);
        let wrong = PendingReceipt {
            nonce: "other-test-operation".into(),
            ..reviewed.clone()
        };
        assert_eq!(
            change_review(&fixture.canon, &fixture.prefs, &wrong, false),
            Err("InvalidCleanupReceipt")
        );
        assert_eq!(
            change_review(&fixture.canon, &fixture.prefs, &reviewed, false),
            Ok(None)
        );
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), fixture.baseline);

        let armed = fixture.arm();
        assert_eq!(readback(&fixture.canon, &armed), Ok(Disposition::Held));
        let mut store = Store::open(&fixture.canon, None).unwrap();
        let archive = store
            .export_archive(&fixture.target.story, &|| false)
            .unwrap();
        let plan = store
            .prepare_story_deletion(&fixture.target, armed.revision, &|| false)
            .unwrap();
        store.delete_story(plan, &|| false).unwrap();
        assert_eq!(
            readback(&fixture.canon, &armed),
            Ok(Disposition::CleanupOwed)
        );
        // Deliberately bypass the future Desktop admission fence, using the real
        // Store import of identical bytes to verify that recovery holds this case.
        let restored = store
            .import_archive(
                locallore_storage::validate_archive(archive.bytes(), &|| false).unwrap(),
                &|| false,
            )
            .unwrap();
        assert_eq!(restored.root, fixture.target);
        drop(store);
        drop(crate::WorkspaceState::new(fixture.canon.clone()).unwrap());
        assert_eq!(readback(&fixture.canon, &armed), Ok(Disposition::Held));
        assert_eq!(
            finalize_cleanup(&fixture.canon, &fixture.prefs, &armed),
            Err("CleanupHeld")
        );
        let protected = Changes::from([(fixture.note.clone(), None)]);
        assert_eq!(
            exchange(&fixture.prefs, Snapshot::new(), protected),
            Err("StoryCleanupPending")
        );
        let replacing_recents = Changes::from([(
            RECENT.into(),
            Some(
                json!([format!(
                    "native:{}",
                    json!([fixture.other.story, fixture.other.branch])
                )])
                .to_string(),
            ),
        )]);
        assert_eq!(
            exchange(&fixture.prefs, Snapshot::new(), replacing_recents),
            Err("StoryCleanupPending")
        );
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), fixture.baseline);

        let preferences = Connection::open(&fixture.prefs).unwrap();
        let key = format!("{PENDING_PREFIX}{}", fixture.target.story);
        preferences
            .execute(
                "UPDATE player_preferences SET value = 'invalid receipt' WHERE preference_key = ?1",
                [&key],
            )
            .unwrap();
        drop(crate::WorkspaceState::new(fixture.canon.clone()).unwrap());
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), fixture.baseline);
        assert_eq!(
            preferences
                .query_row(
                    "SELECT value FROM player_preferences WHERE preference_key = ?1",
                    [&key],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "invalid receipt"
        );
        assert!(Store::open_read_only(&fixture.canon)
            .unwrap()
            .resume(&fixture.target)
            .is_ok());
    }

    #[test]
    #[ignore = "run only by the owned pending-cleanup crash fixture"]
    fn owned_child_observes_pending_cleanup_lifecycle() {
        let directory =
            std::path::PathBuf::from(std::env::var_os("LOCALLORE_PENDING_ORACLE_ROOT").unwrap());
        let canonical = std::fs::canonicalize(&directory).unwrap();
        let temporary = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        assert_eq!(canonical.parent(), Some(temporary.as_path()));
        assert!(canonical
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap()
            .starts_with("locallore-pending-template-"));
        let story = std::env::var("LOCALLORE_PENDING_ORACLE_STORY").unwrap();
        let nonce = std::env::var("LOCALLORE_PENDING_ORACLE_NONCE").unwrap();
        assert!(id(&story) && id(&nonce));
        let canon = canonical.join("stories-v1.sqlite");
        let prefs = canonical.join(crate::selected_story_preference::FILE_NAME);
        let connection =
            Connection::open_with_flags(&prefs, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let armed = lookup_pending(&connection, &story).unwrap().unwrap();
        assert_eq!(armed.nonce, nonce);
        assert_eq!(armed.phase, PendingPhase::StoreMayHaveCommitted);
        assert_eq!(catalog_identity(&canon).unwrap(), armed.database);
        drop(connection);
        if std::env::var("LOCALLORE_PENDING_ORACLE_STARTUP").as_deref() == Ok("1") {
            let note = format!("locallore.reader-notes.v1.story:{story}");
            assert!(archive_snapshot(&prefs).unwrap().contains_key(&note));
            drop(crate::WorkspaceState::new(canon).unwrap());
            let after_seed = exchange(
                &prefs,
                Snapshot::from([(note.clone(), "old WebView note".into())]),
                Changes::new(),
            )
            .unwrap();
            assert!(!after_seed.contains_key(&note));
            std::process::exit(0);
        }
        let scope = Scope {
            story,
            branch: armed.root,
        };
        let mut store = Store::open(&canon, None).unwrap();
        let plan = store
            .prepare_story_deletion(&scope, armed.revision, &|| false)
            .unwrap();
        assert_eq!(
            store.delete_story(plan, &|| false).unwrap().story_id,
            scope.story
        );
        // Stop at the split between successful SQLite commit and preference
        // finalization, without unwinding or retaining an in-process observer.
        std::process::exit(0);
    }

    #[test]
    fn committed_cleanup_recovers_after_actual_process_exit_and_refuses_a_replacement_database() {
        let fixture = RecoveryFixture::new(false);
        let armed = fixture.arm();
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--ignored", "--exact", "player_preferences::cleanup::native_cleanup_oracle::owned_child_observes_pending_cleanup_lifecycle"])
            .env("LOCALLORE_PENDING_ORACLE_ROOT", &fixture.directory)
            .env("LOCALLORE_PENDING_ORACLE_STORY", &fixture.target.story)
            .env("LOCALLORE_PENDING_ORACLE_NONCE", &armed.nonce)
            .stdin(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let child = command.output().unwrap();
        assert!(
            child.status.success(),
            "{}{}",
            String::from_utf8_lossy(&child.stdout),
            String::from_utf8_lossy(&child.stderr)
        );
        let sqlite =
            Connection::open_with_flags(&fixture.prefs, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let recovered = lookup_pending(&sqlite, &fixture.target.story)
            .unwrap()
            .unwrap();
        assert_eq!(recovered, armed);
        assert!(!table_exists(&sqlite, "native_template_removal_provenance").unwrap());
        drop(sqlite);
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), fixture.baseline);
        assert_eq!(
            readback(&fixture.canon, &recovered),
            Ok(Disposition::CleanupOwed)
        );
        let replacement = fixture.directory.join("different-catalog.sqlite");
        drop(Store::open(&replacement, None).unwrap());
        assert_eq!(readback(&replacement, &recovered), Ok(Disposition::Held));
        drop(crate::WorkspaceState::new(replacement.clone()).unwrap());
        assert_eq!(
            finalize_cleanup(&replacement, &fixture.prefs, &recovered),
            Err("CleanupHeld")
        );
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), fixture.baseline);

        let sqlite =
            Connection::open_with_flags(&fixture.prefs, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        assert!(!table_exists(&sqlite, "native_template_removal_provenance").unwrap());
        drop(sqlite);

        let blocked = Connection::open(&fixture.prefs).unwrap();
        blocked
            .execute_batch("CREATE TABLE native_template_removal_provenance (unusable TEXT)")
            .unwrap();
        assert_eq!(
            finalize_cleanup(&fixture.canon, &fixture.prefs, &recovered),
            Err("Io")
        );
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), fixture.baseline);
        assert_eq!(
            lookup_pending(&blocked, &fixture.target.story).unwrap(),
            Some(recovered.clone())
        );
        blocked
            .execute_batch("DROP TABLE native_template_removal_provenance")
            .unwrap();
        drop(blocked);

        let startup = command
            .env("LOCALLORE_PENDING_ORACLE_STARTUP", "1")
            .output()
            .unwrap();
        assert!(
            startup.status.success(),
            "{}{}",
            String::from_utf8_lossy(&startup.stdout),
            String::from_utf8_lossy(&startup.stderr)
        );
        let after = archive_snapshot(&fixture.prefs).unwrap();
        assert!(!after.contains_key(&fixture.note));
        assert_eq!(
            after[&format!("locallore.reader-notes.v1.story:{}", fixture.other.story)],
            "other saved note"
        );
        assert_eq!(
            finalize_cleanup(&fixture.canon, &fixture.prefs, &recovered),
            Err("CleanupHeld")
        );
        drop(crate::WorkspaceState::new(fixture.canon.clone()).unwrap());
        assert_eq!(archive_snapshot(&fixture.prefs).unwrap(), after);
        assert_eq!(
            exchange(&fixture.prefs, Snapshot::new(), Changes::new()).unwrap(),
            after
        );
        let reopened =
            Connection::open_with_flags(&fixture.prefs, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        assert!(lookup_pending(&reopened, &fixture.target.story)
            .unwrap()
            .is_none());
        let reservation: String = reopened
            .query_row(
                "SELECT value FROM player_preferences WHERE preference_key = ?1",
                [format!("{RECEIPT_PREFIX}{}", fixture.target.story)],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(reservation, RETIRED_LANTERN);
        let (story, receipt): (String, String) = reopened
            .query_row(
                "SELECT story, receipt FROM native_template_removal_provenance",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(story, fixture.target.story);
        assert_eq!(
            serde_json::from_str::<Value>(&receipt).unwrap(),
            json!({
                "version": 1,
                "template": lantern_adventure::SEED_ID,
                "nonce": recovered.nonce,
                "story": recovered.story,
                "root": recovered.root,
                "removed_revision": recovered.revision,
                "database": recovered.database,
            })
        );
        assert_eq!(
            reopened
                .query_row(
                    "SELECT COUNT(*) FROM native_template_removal_provenance",
                    [],
                    |row| { row.get::<_, i64>(0) }
                )
                .unwrap(),
            1
        );
    }
}
