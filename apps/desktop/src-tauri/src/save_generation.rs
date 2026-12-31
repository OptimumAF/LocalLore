//! A player whose replay rules changed must never upgrade the previous
//! player's only save. The profile lock spans both generations. Snapshot
//! the closed SQLite files together, recover the copies, then publish the
//! directory with one rename. Never open a legacy database with SQLite here:
//! even a read-only open can change the WAL shared-memory index.
use crate::{
    profile_ownership::{is_link, ProfileOwnership},
    selected_story_preference::FILE_NAME as PREFS,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(crate) const DIR: &str = "Library-v2";
const STORIES: &str = "stories-v1.sqlite";
const ORIGIN: &str = "origin.json";
const CREATED: &str = ".Library-v2-created";

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    migrated: bool,
    legacy_changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    legacy_unavailable: Option<bool>,
}

#[tauri::command]
pub(crate) fn save_generation_status(status: tauri::State<'_, Status>) -> Status {
    *status.inner()
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Origin {
    // "" means the previous player had no stories database.
    legacy_sha256: String,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Incomplete or unsafe Library")
}

fn entry(path: &Path, directory: bool) -> io::Result<Option<u64>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        Ok(m) => {
            if is_link(&m)
                || (directory && !m.is_dir())
                || (!directory
                    && (!m.is_file()
                        || crate::player_stdio::shared_save(path).map_err(|_| invalid())?))
            {
                return Err(invalid());
            }
            Ok(Some(m.len()))
        }
    }
}

fn inspect(root: &Path, name: &str, copying: bool) -> io::Result<bool> {
    let main = entry(&root.join(name), false)?;
    if main.is_some_and(|len| len < 100) {
        return Err(invalid());
    }
    for suffix in ["-wal", "-shm", "-journal"] {
        if let Some(len) = entry(&root.join(format!("{name}{suffix}")), false)? {
            // A hot rollback journal needs recovery by its owning version.
            // Never discard it or mix it with a WAL from a different run.
            if main.is_none() || (copying && suffix == "-journal" && len != 0) {
                return Err(invalid());
            }
        }
    }
    Ok(main.is_some())
}

fn fingerprint(root: &Path, name: &str) -> io::Result<String> {
    if !inspect(root, name, false)? {
        return Ok(String::new());
    }
    let mut hash = Sha256::new();
    for suffix in ["", "-wal"] {
        let path = root.join(format!("{name}{suffix}"));
        let len = entry(&path, false)?.unwrap_or(0);
        hash.update(len.to_le_bytes());
        if len > 0 && io::copy(&mut File::open(path)?, &mut hash)? != len {
            return Err(invalid());
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn snapshot(root: &Path, stage: &Path, name: &str) -> io::Result<String> {
    let destination = stage.join(name);
    let existed = inspect(root, name, true)?;
    let mut wal_bytes = 0;
    if existed {
        for suffix in ["", "-wal"] {
            let leaf = format!("{name}{suffix}");
            let path = root.join(&leaf);
            if let Some(len) = entry(&path, false)? {
                let mut target = File::create_new(stage.join(&leaf))?;
                if io::copy(&mut File::open(path)?, &mut target)? != len {
                    return Err(invalid());
                }
                if suffix == "-wal" {
                    wal_bytes = len;
                }
            }
        }
    }
    // Hash the bytes actually copied before any recovery or schema upgrade.
    let source = fingerprint(stage, name)?;
    if !existed && name == STORIES {
        drop(locallore_storage::Store::open_application(&destination).map_err(|_| invalid())?);
    }
    {
        let db = Connection::open(&destination).map_err(|_| invalid())?;
        db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")
            .map_err(|_| invalid())?;
        if !existed && name == PREFS {
            db.execute_batch("VACUUM").map_err(|_| invalid())?;
        }
        // SQLite rebuilds the transient -shm from the copied WAL. A truncated
        // or unrecognized log must not silently turn into a main-file-only copy.
        if wal_bytes > 0 {
            let size: u32 = db
                .query_row("PRAGMA page_size", [], |r| r.get(0))
                .map_err(|_| invalid())?;
            let (busy, frames, done): (i64, i64, i64) = db
                .query_row("PRAGMA wal_checkpoint(FULL)", [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .map_err(|_| invalid())?;
            if busy != 0
                || frames < 0
                || done != frames
                || wal_bytes != 32 + (u64::from(size) + 24) * frames as u64
            {
                return Err(invalid());
            }
        }
        let check: String = db
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(|_| invalid())?;
        if check != "ok" {
            return Err(invalid());
        }
        db.close().map_err(|_| invalid())?;
    }
    if name == STORIES && existed {
        // Apply the normal schema checks and migration backup policy only
        // inside the unpublished copy. Replay still runs in the normal host.
        drop(locallore_storage::Store::open_application(&destination).map_err(|_| invalid())?);
    }
    if !inspect(stage, name, false)?
        || entry(&stage.join(format!("{name}-wal")), false)?.unwrap_or(0) != 0
    {
        return Err(invalid());
    }
    File::options().write(true).open(destination)?.sync_all()?;
    Ok(source)
}

// Only armed after create_dir succeeds, never for a pre-existing path. Do
// not scan sibling attempts or recursively delete unfamiliar contents.
struct PendingStage<'a> {
    path: &'a Path,
    published: bool,
}

impl Drop for PendingStage<'_> {
    fn drop(&mut self) {
        if !self.published && self.cleanup().is_err() {
            eprintln!("Could not clear an incomplete Library copy. Keep the profile intact.");
        }
    }
}

impl PendingStage<'_> {
    fn cleanup(&self) -> io::Result<()> {
        let pins = crate::archive::pin(self.path).map_err(|_| invalid())?;
        let mut files = Vec::new();
        for item in fs::read_dir(self.path)? {
            let path = item?.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(invalid)?;
            let database = [STORIES, PREFS].iter().any(|base| {
                matches!(
                    name.strip_prefix(*base),
                    Some("" | "-wal" | "-journal" | "-shm")
                )
            });
            // A schema upgrade may also have created a safety copy inside
            // this attempt. The actual previous database remains at root.
            let backup =
                name.starts_with("stories-v1.sqlite.before-v") && name.ends_with(".sqlite");
            if name != ORIGIN && !database && !backup {
                return Err(invalid());
            }
            entry(&path, false)?.ok_or_else(invalid)?;
            files.push(path);
        }
        for file in files {
            fs::remove_file(file)?;
        }
        drop(pins);
        fs::remove_dir(self.path)
    }
}

fn publish(root: &Path, target: &Path) -> io::Result<Origin> {
    // Unpublished directories never receive player writes. An interrupted
    // attempt is kept separate from retries and from both playable versions.
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| invalid())?
        .as_nanos();
    let stage = root.join(format!(".Library-v2-{}-{nonce}", std::process::id()));
    fs::create_dir(&stage)?;
    let mut pending = PendingStage {
        path: &stage,
        published: false,
    };
    let legacy_sha256 = snapshot(root, &stage, STORIES)?;
    let prefs = snapshot(root, &stage, PREFS)?;
    if legacy_sha256 != fingerprint(root, STORIES)? || prefs != fingerprint(root, PREFS)? {
        return Err(invalid());
    }
    let origin = Origin { legacy_sha256 };
    let mut file = File::create_new(stage.join(ORIGIN))?;
    file.write_all(&serde_json::to_vec(&origin)?)?;
    file.sync_all()?;
    drop(file);
    if entry(target, true)?.is_some() {
        return Err(invalid());
    }
    fs::rename(&stage, target)?;
    pending.published = true;
    Ok(origin)
}

pub(crate) fn open(root: &Path, _ownership: &ProfileOwnership) -> io::Result<(PathBuf, Status)> {
    entry(root, true)?.ok_or_else(invalid)?;
    let target = root.join(DIR);
    let marker = root.join(CREATED);
    let receipt = entry(&marker, false)?;
    if receipt.is_some_and(|len| len != 0) {
        return Err(invalid());
    }
    let (origin, changed, unavailable) = if entry(&target, true)?.is_some() {
        if !inspect(&target, STORIES, false)? || !inspect(&target, PREFS, false)? {
            return Err(invalid());
        }
        let path = target.join(ORIGIN);
        if entry(&path, false)?.ok_or_else(invalid)? > 256 {
            return Err(invalid());
        }
        let origin: Origin = serde_json::from_reader(File::open(path)?)?;
        let digest = &origin.legacy_sha256;
        if !digest.is_empty()
            && (digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(invalid());
        }
        // After publication the old Library is only a source of advisory
        // status. A failed read must never replace or strand current saves.
        match fingerprint(root, STORIES) {
            Ok(current) => {
                let changed = current != *digest;
                (origin, changed, None)
            }
            Err(_) => (origin, true, Some(true)),
        }
    } else {
        // If only the active directory was lost, re-importing an older save
        // here would silently roll back new progress.
        if receipt.is_some() {
            return Err(invalid());
        }
        (publish(root, &target)?, false, None)
    };
    // A crash after the directory rename is recoverable from its own origin.
    if receipt.is_none() {
        File::create_new(marker)?.sync_all()?;
    }
    Ok((
        target,
        Status {
            migrated: !origin.legacy_sha256.is_empty(),
            legacy_changed: changed,
            legacy_unavailable: unavailable,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "locallore-generation-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn launch(&self) -> io::Result<(PathBuf, Status)> {
            let lock = ProfileOwnership::acquire(&self.0)?;
            open(&self.0, &lock)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
    }

    fn command(root: &Path, request: Value) -> Value {
        let host = locallore_workspace::open(&root.join(STORIES), true).unwrap();
        let reply =
            host.call(&serde_json::to_vec(&json!({"version":1,"command":request})).unwrap());
        assert_eq!(reply["status"], "ok", "{reply}");
        reply["data"]["scope"].clone()
    }

    fn create(root: &Path) -> Value {
        command(
            root,
            json!({"op":"create","seed":locallore::lantern_adventure::SEED_ID}),
        )
    }

    fn resume(root: &Path, scope: &Value) {
        assert_eq!(&command(root, json!({"op":"resume","scope":scope})), scope);
    }

    fn preference(root: &Path) -> String {
        Connection::open(root.join(PREFS))
            .unwrap()
            .query_row(
                "SELECT value FROM player_preferences WHERE preference_key='theme'",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn rollback_and_return_keep_both_timelines_and_preferences() {
        let profile = Fixture::new();
        let old = &profile.0;
        let original = create(old);
        Connection::open(old.join(PREFS)).unwrap().execute_batch(
            "CREATE TABLE player_preferences(preference_key TEXT PRIMARY KEY NOT NULL,value TEXT);
            INSERT INTO player_preferences VALUES('theme','old');"
        ).unwrap();
        let previous = fingerprint(old, STORIES).unwrap();
        let (active, status) = profile.launch().unwrap();
        assert!(status.migrated && !status.legacy_changed);
        assert_eq!(preference(&active), "old");
        resume(&active, &original);
        let newer = create(&active);
        Connection::open(active.join(PREFS))
            .unwrap()
            .execute_batch("UPDATE player_preferences SET value='new';")
            .unwrap();
        assert_eq!(fingerprint(old, STORIES).unwrap(), previous);
        assert_eq!(preference(old), "old");
        assert!(!profile.launch().unwrap().1.legacy_changed);
        resume(old, &original);
        let rollback = create(old);
        let forward = fingerprint(&active, STORIES).unwrap();
        let (returned, status) = profile.launch().unwrap();
        assert!(status.migrated && status.legacy_changed);
        assert_eq!(fingerprint(&returned, STORIES).unwrap(), forward);
        assert_eq!(preference(&returned), "new");
        resume(&returned, &newer);
        resume(old, &rollback);
    }

    #[test]
    fn first_install_never_overwrites_new_progress_with_a_later_legacy_profile() {
        let profile = Fixture::new();
        let lock = ProfileOwnership::acquire(&profile.0).unwrap();
        assert!(profile.launch().is_err());
        assert!(!profile.0.join(DIR).exists());
        drop(lock);
        let (active, status) = profile.launch().unwrap();
        assert!(!status.migrated && !status.legacy_changed);
        assert!(!profile.0.join(STORIES).exists() && !profile.0.join(PREFS).exists());
        let scope = create(&active);
        create(&profile.0);
        let (returned, status) = profile.launch().unwrap();
        assert!(!status.migrated && status.legacy_changed);
        resume(&returned, &scope);
    }

    #[test]
    fn committed_wal_is_included_without_editing_the_previous_players_files() {
        let profile = Fixture::new();
        let db = Connection::open(profile.0.join(PREFS)).unwrap();
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
             CREATE TABLE player_preferences(preference_key TEXT PRIMARY KEY NOT NULL, value TEXT);
             INSERT INTO player_preferences VALUES('theme','wal');",
        )
        .unwrap();
        let files = || {
            ["", "-wal", "-shm"]
                .map(|suffix| fs::read(profile.0.join(format!("{PREFS}{suffix}"))).unwrap())
        };
        let before = files();
        let (active, _) = profile.launch().unwrap();
        assert_eq!(preference(&active), "wal");
        assert_eq!(before, files());
        drop(db);
    }

    #[test]
    fn incomplete_corrupt_or_linked_sources_do_not_publish() {
        for leaf in [
            PREFS,
            "stories-v1.sqlite-wal",
            "player-preferences-v1.sqlite-shm",
            "stories-v1.sqlite-journal",
        ] {
            let profile = Fixture::new();
            fs::write(profile.0.join(leaf), [7; 256]).unwrap();
            assert!(profile.launch().is_err());
            assert!(!profile.0.join(DIR).exists() && !profile.0.join(CREATED).exists());
            assert_eq!(fs::read(profile.0.join(leaf)).unwrap(), [7; 256]);
        }
        let profile = Fixture::new();
        create(&profile.0);
        fs::hard_link(profile.0.join(STORIES), profile.0.join("duplicate")).unwrap();
        assert!(profile.launch().is_err());
        assert!(!profile.0.join(DIR).exists());
    }

    #[test]
    fn failed_attempts_clean_only_their_own_private_copy() {
        let profile = Fixture::new();
        create(&profile.0);
        let original = fingerprint(&profile.0, STORIES).unwrap();
        let prior = profile.0.join(".Library-v2-previous-attempt");
        fs::create_dir(&prior).unwrap();
        fs::write(prior.join(STORIES), b"keep earlier evidence").unwrap();
        fs::write(profile.0.join(PREFS), [7; 256]).unwrap();
        for _ in 0..2 {
            assert!(profile.launch().is_err());
            let stages: Vec<_> = fs::read_dir(&profile.0)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|p| p.is_dir())
                .collect();
            assert_eq!(stages, vec![prior.clone()]);
            assert_eq!(
                fs::read(prior.join(STORIES)).unwrap(),
                b"keep earlier evidence"
            );
            assert_eq!(fingerprint(&profile.0, STORIES).unwrap(), original);
            assert_eq!(fs::read(profile.0.join(PREFS)).unwrap(), [7; 256]);
        }
    }

    #[test]
    fn broken_inactive_library_does_not_strand_current_saves() {
        let profile = Fixture::new();
        create(&profile.0);
        let (active, _) = profile.launch().unwrap();
        let scope = create(&active);
        fs::write(profile.0.join(STORIES), b"broken").unwrap();
        let (returned, status) = profile.launch().unwrap();
        assert!(status.legacy_changed && status.legacy_unavailable == Some(true));
        resume(&returned, &scope);
        assert_eq!(fs::read(profile.0.join(STORIES)).unwrap(), b"broken");
    }

    #[test]
    fn missing_published_files_and_linked_sidecars_never_trigger_a_reset() {
        let profile = Fixture::new();
        let (active, _) = profile.launch().unwrap();
        for leaf in [STORIES, PREFS, ORIGIN] {
            let file = active.join(leaf);
            let held = active.join("held");
            fs::rename(&file, &held).unwrap();
            assert!(profile.launch().is_err());
            assert!(!file.exists());
            fs::rename(&held, &file).unwrap();
        }
        fs::hard_link(active.join(ORIGIN), active.join(format!("{PREFS}-shm"))).unwrap();
        assert!(profile.launch().is_err());
        fs::rename(&active, profile.0.join("held")).unwrap();
        assert!(profile.launch().is_err());
        assert!(!active.exists());
    }
}
