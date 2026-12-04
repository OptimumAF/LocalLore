// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Optional reader wording for a playable archive. The accepted archive remains independently verifiable.
use super::*;
use locallore::lantern_adventure;
use rusqlite::{Connection, OpenFlags, Transaction, MAIN_DB};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

const FORMAT: &str = "locallore-reader-adventure";
const PREFIX: &str = "locallore.reader.response.v1.";
/// Native-only Desktop cleanup markers shared by their writer and Archive admission.
pub const NATIVE_TEMPLATE_CLEANUP_PREFIX: &str = "locallore.native-template-cleanup.v1:";
pub const NATIVE_TEMPLATE_PENDING_PREFIX: &str = "locallore.native-template-pending.v1:";
pub const NATIVE_TEMPLATE_WRITE_GENERATION: &str = "locallore.native-template-write-generation.v1";
pub const NATIVE_TEMPLATE_RESTORED_PREFIX: &str = "locallore.native-template-restored.v1:";
const LANTERN_RESERVATION: &str = "retired:lantern-quay-adventure-v1";
const READER_PROFILE_FILE: &str = "player-preferences-v1.sqlite";
type Rows = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReaderEnvelope {
    format: String,
    version: u16,
    archive: Value,
    responses: Rows,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title_file: Option<String>,
    reader_sha256: String,
}

fn valid_text(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= 600
        && value.chars().count() <= 300
        && !value
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

fn fields(value: &Value, allowed: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|map| map.keys().all(|key| allowed.contains(&key.as_str())))
}

fn valid_witnessed_event(value: &Value) -> bool {
    value.get("witnessed_event").is_none_or(|event| {
        event
            .as_u64()
            .is_some_and(|n| n > 0 && n <= (1u64 << 53) - 1)
    })
}

fn generated(value: &Value) -> bool {
    fields(
        value,
        &[
            "provenance",
            "text",
            "model_profile",
            "presentation",
            "suggested_lead",
            "witnessed_event",
        ],
    ) && valid_witnessed_event(value)
        && value["provenance"] == "local_model"
        && value["text"].as_str().is_some_and(valid_text)
        && value
            .get("suggested_lead")
            .is_none_or(|v| v.as_str().is_some_and(valid_text))
        && value["model_profile"].as_str().is_some_and(|id| {
            !id.is_empty()
                && id.len() <= 64
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        && value
            .get("presentation")
            .is_none_or(|kind| kind == "reaction")
}

fn valid_response(raw: &str, variant: bool) -> bool {
    let Ok(value) = parse_unique_json(raw.as_bytes(), 20_480) else {
        return false;
    };
    if !variant {
        return generated(&value)
            || (fields(&value, &["provenance", "text", "reason", "witnessed_event"])
                && valid_witnessed_event(&value)
                && value["provenance"] == "authored_fallback"
                && matches!(
                    value["reason"].as_str(),
                    Some(
                        "rule_response"
                            | "witnessed_recall"
                            | "model_unavailable"
                            | "generation_failed"
                            | "unsupported_turn"
                            | "busy"
                            | "stale"
                            | "unavailable"
                    )
                )
                && value
                    .get("text")
                    .is_none_or(|text| text.as_str().is_some_and(valid_text)));
    }
    let Some(variants) = value["variants"].as_array() else {
        return false;
    };
    fields(&value, &["selected", "variants"])
        && variants.len() <= 16
        && value["selected"]
            .as_i64()
            .is_some_and(|i| i >= -1 && i < variants.len() as i64)
        && variants.iter().all(|v| {
            fields(v, &["direction", "wording", "voice"])
                && matches!(
                    v["direction"].as_str(),
                    Some("balanced" | "action" | "dialogue" | "consequences")
                )
                && matches!(v["wording"].as_u64(), Some(0 | 1))
                && v.get("voice").is_none_or(generated)
        })
}

fn valid_persona(raw: &str) -> bool {
    let Ok(value) = parse_unique_json(raw.as_bytes(), 242_000) else {
        return false;
    };
    let text = |key, limit| {
        value.get(key).is_none_or(|v| {
            v.as_str().is_some_and(|s| {
                s.encode_utf16().count() <= limit && !s.chars().any(char::is_control)
            })
        })
    };
    fields(&value, &["name", "appearance", "portrait"])
        && text("name", 40)
        && text("appearance", 140)
        && value.get("portrait").is_none_or(|v| {
            v.as_str().is_some_and(|src| {
                if let Some(data) = src.strip_prefix("data:image/webp;base64,") {
                    return src.len() <= 240_000
                        && !data.is_empty()
                        && data
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b));
                }
                matches!(
                    src.trim_start_matches('/'),
                    "media/ada.webp"
                        | "media/finn.webp"
                        | "media/mira.webp"
                        | "media/sable.webp"
                        | "media/nell.webp"
                        | "media/oren.webp"
                        | "media/rowan.webp"
                ) && !src.starts_with("//")
            })
        })
}

// Derive addresses from accepted native receipts, never from keys offered by the source profile.
fn bound_responses(archive: &ValidatedArchive, source: &Rows) -> Rows {
    let mut rows = Rows::new();
    let resume_key = format!("locallore.imported-episode.v1:{}", archive.story.id);
    if let Some(branch) = source.get(&resume_key).filter(|branch| {
        archive.story.id.starts_with("original-")
            && archive.preview.branch_heads.contains_key(branch.as_str())
            && !archive.retired_branch_ids.contains(branch)
    }) {
        rows.insert(resume_key, branch.clone());
    }
    for view in &archive.branches {
        let label_key = format!(
            "locallore.timeline-name.v1:{}",
            json!([archive.story.id, view.branch.id])
        );
        if let Some(label) = source.get(&label_key).filter(|name| {
            !name.trim().is_empty()
                && name.encode_utf16().count() <= 64
                && !name.chars().any(char::is_control)
        }) {
            rows.insert(label_key, label.clone());
        }
        let prefix = "locallore.reader.persona.v1:";
        let key = format!("{}{}", prefix, json!([archive.story.id, view.branch.id]));
        let legacy = format!("{}{}", prefix, archive.story.id);
        if let Some(persona) = source
            .get(&key)
            .or_else(|| source.get(&legacy))
            .filter(|p| valid_persona(p))
        {
            rows.insert(key, persona.clone());
        }
        let mut origin = view;
        let mut last = view.branch.head_revision;
        loop {
            for receipt in origin.records.iter().filter_map(CanonicalRecord::receipt) {
                let request = receipt.request();
                let Some(after) = receipt
                    .events()
                    .last()
                    .map(|e| e.sequence())
                    .filter(|end| *end <= last)
                else {
                    continue;
                };
                for (kind, variant) in [("authored-model-v2", false), ("authored", true)] {
                    if !variant && origin.branch.id != view.branch.id {
                        continue;
                    }
                    let key = format!(
                        "{}{}",
                        PREFIX,
                        json!([
                            kind,
                            archive.story.id,
                            view.branch.id,
                            archive.story.seed.player,
                            request.turn,
                            request.expected_revision,
                            after
                        ])
                    );
                    if let Some(value) = source.get(&key).filter(|v| valid_response(v, variant)) {
                        rows.insert(key, value.clone());
                    }
                }
            }
            let Some(parent) = origin.branch.parent.as_ref() else {
                break;
            };
            last = last.min(origin.branch.fork_revision.unwrap_or_default());
            let Some(next) = archive.branches.iter().find(|b| &b.branch.id == parent) else {
                break;
            };
            origin = next;
        }
    }
    rows
}

fn envelope_version(rows: &Rows, has_title: bool) -> u16 {
    if rows.keys().any(|key| {
        key.starts_with("locallore.imported-episode.v1:")
            || key.starts_with("locallore.timeline-name.v1:")
    }) {
        3
    } else if has_title {
        2
    } else {
        1
    }
}

pub(super) fn unpack(
    raw: Value,
    bytes: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<ValidatedArchive> {
    if raw["format"] != FORMAT {
        return validate_canonical(raw, bytes, cancel);
    }
    let envelope: ReaderEnvelope =
        serde_json::from_value(raw).map_err(|_| ArchiveError::Malformed)?;
    if envelope.version != envelope_version(&envelope.responses, envelope.title_file.is_some()) {
        return Err(ArchiveError::Unsupported);
    }
    let mut accepted = validate_canonical(envelope.archive, bytes, cancel)?;
    let checksum = if let Some(file) = &envelope.title_file {
        if file.len() > 512 * 1024 || !accepted.story.id.starts_with("original-") {
            return Err(ArchiveError::Malformed);
        }
        digest(&(&accepted.preview.payload_sha256, &envelope.responses, file))?
    } else {
        if envelope.responses.is_empty() {
            return Err(ArchiveError::Malformed);
        }
        digest(&(&accepted.preview.payload_sha256, &envelope.responses))?
    };
    if checksum != envelope.reader_sha256
        || bound_responses(&accepted, &envelope.responses) != envelope.responses
    {
        return Err(ArchiveError::Integrity);
    }
    accepted.responses = envelope.responses;
    accepted.title_file = envelope.title_file;
    Ok(accepted)
}

impl PlayableArchive {
    pub fn with_reader_responses(
        self,
        candidates: &Rows,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        self.with_reader_presentation(candidates, None, cancel)
    }

    pub fn with_reader_presentation(
        mut self,
        candidates: &Rows,
        title_file: Option<String>,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        if title_file
            .as_ref()
            .is_some_and(|file| file.len() > 512 * 1024)
        {
            return Err(ArchiveError::TooLarge);
        }
        if candidates.is_empty() && title_file.is_none() {
            return Ok(self);
        }
        let accepted = validate_archive(&self.bytes, cancel)?;
        let responses = bound_responses(&accepted, candidates);
        if responses.is_empty() && title_file.is_none() {
            return Ok(self);
        }
        let envelope = ReaderEnvelope {
            format: FORMAT.into(),
            version: envelope_version(&responses, title_file.is_some()),
            reader_sha256: match &title_file {
                Some(file) => digest(&(&accepted.preview.payload_sha256, &responses, file))?,
                None => digest(&(&accepted.preview.payload_sha256, &responses))?,
            },
            title_file,
            archive: serde_json::from_slice(&self.bytes).map_err(|_| ArchiveError::Malformed)?,
            responses,
        };
        self.bytes =
            canonical(&serde_json::to_value(envelope).map_err(|_| ArchiveError::Malformed)?)?;
        self.preview.bytes = self.bytes.len();
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemovalProvenance {
    version: u16,
    template: String,
    nonce: String,
    story: String,
    root: String,
    removed_revision: u64,
    database: [u64; 2],
}

pub(super) struct Reactivation {
    story: String,
    provenance: String,
    generation: u32,
}

/// A one-use, native-only proof bound to the exact selected archive and Store.
pub struct NativeTemplateRestorePlan {
    owner: Arc<()>,
    archive: ValidatedArchive,
    source_sha256: String,
    catalog_identity: [u64; 2],
    reactivation: Reactivation,
}

impl NativeTemplateRestorePlan {
    pub fn archive_sha256(&self) -> &str {
        &self.source_sha256
    }
}

fn same_profile_sidecar(connection: &Connection) -> Result<PathBuf> {
    let main = Path::new(
        connection
            .path()
            .ok_or(ArchiveError::NativeTemplateRetirement)?,
    );
    if !main.is_absolute()
        || main.file_name().and_then(|name| name.to_str()) != Some("stories-v1.sqlite")
    {
        return Err(ArchiveError::NativeTemplateRetirement);
    }
    let sidecar = main.with_file_name(READER_PROFILE_FILE);
    for file in [main, sidecar.as_path()] {
        let meta =
            std::fs::symlink_metadata(file).map_err(|_| ArchiveError::NativeTemplateRetirement)?;
        if !meta.is_file() || meta.file_type().is_symlink() {
            return Err(ArchiveError::NativeTemplateRetirement);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(ArchiveError::NativeTemplateRetirement);
            }
        }
    }
    let resolved_main = main
        .canonicalize()
        .map_err(|_| ArchiveError::NativeTemplateRetirement)?;
    let resolved_sidecar = sidecar
        .canonicalize()
        .map_err(|_| ArchiveError::NativeTemplateRetirement)?;
    if resolved_main.parent() != resolved_sidecar.parent() || resolved_main == resolved_sidecar {
        return Err(ArchiveError::NativeTemplateRetirement);
    }
    Ok(sidecar)
}

fn preference_state(connection: &Connection, schema: &str, story: &str) -> Result<(String, u32)> {
    let tables: i64 = connection.query_row(
        &format!(
            "SELECT count(*) FROM {schema}.sqlite_master WHERE type = 'table' AND
          name IN ('player_preferences','native_template_removal_provenance')"
        ),
        [],
        |row| row.get(0),
    )?;
    if tables != 2 {
        return Err(ArchiveError::NativeTemplateRetirement);
    }
    let (retired, pending): (Option<String>, bool) = connection.query_row(
        &format!(
            "SELECT (SELECT value FROM {schema}.player_preferences WHERE preference_key = ?1),
          EXISTS (SELECT 1 FROM {schema}.player_preferences WHERE preference_key = ?2)"
        ),
        params![
            format!("{NATIVE_TEMPLATE_CLEANUP_PREFIX}{story}"),
            format!("{NATIVE_TEMPLATE_PENDING_PREFIX}{story}")
        ],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if retired.as_deref() != Some(LANTERN_RESERVATION) || pending {
        return Err(ArchiveError::NativeTemplateRetirement);
    }
    let provenance: String = connection
        .query_row(
            &format!(
                "SELECT receipt FROM {schema}.native_template_removal_provenance WHERE story = ?1"
            ),
            [story],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(ArchiveError::NativeTemplateRetirement)?;
    let generation: Option<Option<String>> = connection
        .query_row(
            &format!("SELECT value FROM {schema}.player_preferences WHERE preference_key = ?1"),
            [NATIVE_TEMPLATE_WRITE_GENERATION],
            |row| row.get(0),
        )
        .optional()?;
    let generation = match generation {
        None => 0,
        Some(Some(text)) => text
            .parse::<u32>()
            .ok()
            .filter(|value| *value > 0 && *value < u32::MAX && value.to_string() == text)
            .ok_or(ArchiveError::NativeTemplateRetirement)?,
        Some(None) => return Err(ArchiveError::NativeTemplateRetirement),
    };
    Ok((provenance, generation))
}

fn require_rollback_journal(connection: &Connection, schema: &str) -> Result<()> {
    let mode: String =
        connection.query_row(&format!("PRAGMA {schema}.journal_mode"), [], |r| r.get(0))?;
    if mode != "delete" {
        return Err(ArchiveError::NativeTemplateRetirement);
    }
    Ok(())
}

pub(super) fn check_reactivation(tx: &Transaction<'_>, plan: &Reactivation) -> Result<()> {
    for schema in ["main", "reader_profile"] {
        require_rollback_journal(tx, schema)?;
        let synchronous: i64 =
            tx.query_row(&format!("PRAGMA {schema}.synchronous"), [], |r| r.get(0))?;
        if !matches!(synchronous, 2 | 3) {
            return Err(ArchiveError::NativeTemplateRetirement);
        }
    }
    let current = preference_state(tx, "reader_profile", &plan.story)?;
    if current.0 != plan.provenance || current.1 != plan.generation {
        return Err(ArchiveError::NativeTemplateRetirement);
    }
    Ok(())
}

pub(super) fn finalize_reactivation(tx: &Transaction<'_>, plan: &Reactivation) -> Result<()> {
    let restored = format!("{NATIVE_TEMPLATE_RESTORED_PREFIX}{}", plan.story);
    tx.execute(
        "INSERT INTO reader_profile.player_preferences(preference_key, value)
         VALUES (?1, ?3), (?2, ?3) ON CONFLICT(preference_key) DO UPDATE SET value = excluded.value",
        params![NATIVE_TEMPLATE_WRITE_GENERATION, restored, (plan.generation + 1).to_string()],
    )?;
    let cleared = tx.execute(
        "DELETE FROM reader_profile.player_preferences WHERE preference_key = ?1 AND value = ?2",
        params![
            format!("{NATIVE_TEMPLATE_CLEANUP_PREFIX}{}", plan.story),
            LANTERN_RESERVATION
        ],
    )?;
    if cleared != 1 {
        return Err(ArchiveError::NativeTemplateRetirement);
    }
    Ok(())
}

impl Store {
    /// Preview only an exact retired native template in the same owned catalog.
    /// A native caller supplies the file identity measured under its profile ownership.
    pub fn prepare_native_template_restore(
        &self,
        selected_archive: &[u8],
        catalog_identity: [u64; 2],
        cancel: &dyn Fn() -> bool,
    ) -> Result<NativeTemplateRestorePlan> {
        let archive = validate_archive(selected_archive, cancel)?;
        let story = &archive.story.id;
        let mut seed = lantern_adventure::seed();
        seed.scope.story = story.clone();
        let prefix = format!("{}-", lantern_adventure::STORY_ID_PREFIX);
        if archive.story.seed != seed
            || catalog_identity[1] == 0
            || !story.strip_prefix(&prefix).is_some_and(|suffix| {
                suffix.len() == 32
                    && suffix
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
            })
        {
            return Err(ArchiveError::NativeTemplateRetirement);
        }
        if self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM stories WHERE story_id = ?1)",
            [story],
            |row| row.get::<_, bool>(0),
        )? {
            return Err(ArchiveError::Conflict);
        }
        let sidecar = same_profile_sidecar(&self.connection)?;
        require_rollback_journal(&self.connection, "main")?;
        let connection = Connection::open_with_flags(sidecar, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        require_rollback_journal(&connection, "main")?;
        let (provenance, generation) = preference_state(&connection, "main", story)?;
        let value = parse_unique_json(provenance.as_bytes(), 1024)
            .map_err(|_| ArchiveError::NativeTemplateRetirement)?;
        let receipt: RemovalProvenance =
            serde_json::from_value(value).map_err(|_| ArchiveError::NativeTemplateRetirement)?;
        if receipt.version != 1
            || receipt.template != lantern_adventure::SEED_ID
            || !valid_id(&receipt.nonce)
            || receipt.story != *story
            || receipt.root != archive.preview.root_branch
            || archive.preview.branch_heads.get(&receipt.root) != Some(&receipt.removed_revision)
            || receipt.database != catalog_identity
        {
            return Err(ArchiveError::NativeTemplateRetirement);
        }
        let reactivation = Reactivation {
            story: story.clone(),
            provenance,
            generation,
        };
        Ok(NativeTemplateRestorePlan {
            owner: self.memory_job_owner.clone(),
            source_sha256: sha256(selected_archive),
            catalog_identity,
            archive,
            reactivation,
        })
    }

    /// Explicit native confirmation consumes the prepared choice.
    /// The caller rechecks the same owned catalog and holds the profile until completion.
    pub fn commit_native_template_restore(
        &mut self,
        prepared: NativeTemplateRestorePlan,
        confirmed_archive_sha256: &str,
        catalog_identity: [u64; 2],
        cancel: &dyn Fn() -> bool,
    ) -> Result<ImportOutcome> {
        check(cancel)?;
        if !Arc::ptr_eq(&prepared.owner, &self.memory_job_owner)
            || prepared.source_sha256 != confirmed_archive_sha256
            || prepared.catalog_identity != catalog_identity
            || self.connection.is_readonly(MAIN_DB)?
        {
            return Err(ArchiveError::NativeTemplateRetirement);
        }
        let sidecar = same_profile_sidecar(&self.connection)?;
        self.with_reader_profile(&sidecar, |store| {
            if store.connection.is_readonly(c"reader_profile")? {
                return Err(ArchiveError::NativeTemplateRetirement);
            }
            store
                .connection
                .pragma_update(Some("reader_profile"), "synchronous", "FULL")?;
            store.import_archive_inner(
                prepared.archive,
                cancel,
                ReaderProfile::Reactivate(&prepared.reactivation),
            )
        })
    }

    /// The supplied sibling path belongs to the trusted Desktop host. Check native-template
    /// retirement and restore optional reader wording inside the accepted-history transaction.
    pub fn import_archive_with_reader_preferences(
        &mut self,
        archive: ValidatedArchive,
        preference_path: &Path,
        cancel: &dyn Fn() -> bool,
    ) -> Result<ImportOutcome> {
        check(cancel)?;
        let reader_profile = if archive.responses.is_empty() && archive.title_file.is_none() {
            ReaderProfile::CheckAdmission
        } else {
            ReaderProfile::Restore
        };
        // The primary Store deliberately opens without SQLITE_OPEN_CREATE, which also
        // applies to ATTACH. Initialize the trusted sibling before attaching it.
        drop(Connection::open(preference_path)?);
        self.with_reader_profile(preference_path, |store| {
            store.import_archive_inner(archive, cancel, reader_profile)
        })
    }

    fn with_reader_profile<T>(
        &mut self,
        preference_path: &Path,
        run: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let path = preference_path.to_str().ok_or(ArchiveError::Malformed)?;
        self.connection
            .execute("ATTACH DATABASE ?1 AS reader_profile", [path])?;
        let outcome = run(self);
        self.connection
            .execute_batch("DETACH DATABASE reader_profile")?;
        outcome
    }
}

pub(super) fn check_admission(tx: &rusqlite::Transaction, story: &str) -> Result<()> {
    let table: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM reader_profile.sqlite_master
        WHERE type = 'table' AND name = 'player_preferences')",
        [],
        |row| row.get(0),
    )?;
    if table {
        let held: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM reader_profile.player_preferences
            WHERE preference_key IN (?1, ?2))",
            params![
                format!("{NATIVE_TEMPLATE_PENDING_PREFIX}{story}"),
                format!("{NATIVE_TEMPLATE_CLEANUP_PREFIX}{story}"),
            ],
            |row| row.get(0),
        )?;
        if held {
            return Err(ArchiveError::NativeTemplateRetirement);
        }
    }
    Ok(())
}

pub(super) fn restore(tx: &rusqlite::Transaction, archive: &ValidatedArchive) -> Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS reader_profile.player_preferences
        (preference_key TEXT PRIMARY KEY NOT NULL, value TEXT)",
    )?;
    let mut insert = tx.prepare(
        "INSERT INTO reader_profile.player_preferences(preference_key,value)
        VALUES(?1,?2) ON CONFLICT(preference_key) DO UPDATE SET value=excluded.value",
    )?;
    if let Some(file) = &archive.title_file {
        let key = format!("locallore.creator.archived-title.v1:{}", archive.story.id);
        insert.execute(params![key, file])?;
    }
    for (key, value) in &archive.responses {
        insert.execute(params![key, value])?;
    }
    let full: bool = tx.query_row("SELECT count(*) > 32768 OR
        coalesce(sum(length(CAST(preference_key AS BLOB)) + coalesce(length(CAST(value AS BLOB)),0)),0) > 16777216
        FROM reader_profile.player_preferences", [], |r| r.get(0))?;
    if full {
        return Err(ArchiveError::TooLarge);
    }
    Ok(())
}
