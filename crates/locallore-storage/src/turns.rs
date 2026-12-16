// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Atomic scoped turns and validated branch-history replay. No inference, file selector or SQL escapes this owner.
use crate::{StorageError, Store};
use locallore::author_correction::{CanonicalRecord, CanonicalRecordKind};
use locallore::{
    contracts::{
        Error, Proposal, Receipt, Request, Scope, Seed, MAX_HISTORY_BYTES, MAX_HISTORY_RECEIPTS,
        MAX_RECEIPT_BYTES,
    },
    engine::Engine,
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

#[cfg(test)]
#[path = "turns/storage_pressure.rs"]
mod storage_pressure;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnError {
    Storage(StorageError),
    Engine(Error),
    Integrity,
    TooLarge,
    UnknownTurn,
    RetryMismatch,
    Stale,
    Terminal,
    Full,
}
impl std::fmt::Display for TurnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for TurnError {}
impl From<StorageError> for TurnError {
    fn from(e: StorageError) -> Self {
        Self::Storage(e)
    }
}
impl From<rusqlite::Error> for TurnError {
    fn from(e: rusqlite::Error) -> Self {
        if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) {
            Self::Full
        } else {
            Self::Storage(e.into())
        }
    }
}
type Result<T> = std::result::Result<T, TurnError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnPhase {
    Draft,
    Cancelled,
    Failed,
    Stale,
    Committed,
}
#[derive(Debug, Clone)]
pub struct TurnRecord {
    pub request: Request,
    pub phase: TurnPhase,
    pub receipt: Option<Receipt>,
}
#[derive(Debug)]
pub struct ResumedStory {
    pub engine: Engine,
    /// A mismatched/missing derived cache was ignored. Canonical history passed validation.
    pub projection_needs_rebuild: bool,
}
fn sql_revision(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| TurnError::TooLarge)
}

// Reuse one strict loader for root and child histories. Ancestor rows are read
// only as far as required to validate each fork; sibling rows never enter replay.
pub(crate) fn read_engine(connection: &Connection, scope: &Scope) -> Result<ResumedStory> {
    read_engine_budget(connection, scope).map(|(story, _, _)| story)
}
pub(crate) fn read_engine_retained(connection: &Connection, scope: &Scope) -> Result<ResumedStory> {
    read_retained_budget(connection, scope).map(|(story, _, _)| story)
}
fn read_engine_budget(
    connection: &Connection,
    scope: &Scope,
) -> Result<(ResumedStory, usize, usize)> {
    crate::retention_state::admit(connection, scope)?;
    read_retained_budget(connection, scope)
}
fn read_retained_budget(
    connection: &Connection,
    scope: &Scope,
) -> Result<(ResumedStory, usize, usize)> {
    let path = crate::branches::lineage(connection, scope)?;
    let seed_json: String = connection.query_row(
        "SELECT seed_json FROM stories WHERE story_id=?1",
        [&scope.story],
        |r| r.get(0),
    )?;
    let seed: Seed = serde_json::from_str(&seed_json).map_err(|_| TurnError::Integrity)?;
    if seed.scope != path[0].scope {
        return Err(TurnError::Integrity);
    }
    let mut engine = None::<Engine>;
    let mut used_count = 0usize;
    let mut used_bytes = 0usize;
    for (index, branch) in path.iter().enumerate() {
        let complete = index + 1 == path.len();
        // A nested fork may rewind before its parent's own birth. Retain enough
        // temporary prefix to validate that parent's original creation, then
        // Engine::fork discards observations beyond the next child's fork.
        let cap = if complete {
            branch.head
        } else {
            branch
                .fork
                .unwrap_or(0)
                .max(path[index + 1].fork.ok_or(TurnError::Integrity)?)
        };
        let (history, requests, count, bytes) =
            read_history(connection, &branch.scope, cap, complete)?;
        used_count = used_count.checked_add(count).ok_or(TurnError::TooLarge)?;
        used_bytes = used_bytes.checked_add(bytes).ok_or(TurnError::TooLarge)?;
        if used_count > MAX_HISTORY_RECEIPTS || used_bytes > MAX_HISTORY_BYTES {
            return Err(TurnError::TooLarge);
        }
        let rebuilt = if let Some(parent) = engine {
            parent
                .fork(
                    &branch.scope.branch,
                    branch.fork.ok_or(TurnError::Integrity)?,
                )
                .and_then(|fork| fork.restore_continuation(&history))
        } else {
            Engine::restore(seed.clone(), &history)
        }
        .map_err(|_| TurnError::Integrity)?;
        let local: Vec<_> = rebuilt
            .canonical_records()
            .iter()
            .filter(|r| r.original_scope() == &branch.scope)
            .collect();
        if rebuilt.revision() != cap
            || local.len() != requests.len()
            || local.iter().zip(&requests).any(|(r, q)| !q.matches(r))
        {
            return Err(TurnError::Integrity);
        }
        verify_ledger(connection, &branch.scope, cap, complete, &local)?;
        engine = Some(rebuilt);
    }
    let engine = engine.ok_or(TurnError::Integrity)?;
    let head = sql_revision(engine.revision())?;
    let cache:Option<(i64,u16,String)>=connection.query_row(
        "SELECT revision,projection_version,projection_json FROM branch_projections WHERE story_id=?1 AND branch_id=?2",
        (&scope.story,&scope.branch),|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
    let canonical = engine.canonical_bytes();
    let valid_cache = cache.is_some_and(|(revision, version, json)| {
        revision == head && version == engine.domain_version() && json.as_bytes() == canonical
    });
    Ok((
        ResumedStory {
            engine,
            projection_needs_rebuild: !valid_cache,
        },
        used_count,
        used_bytes,
    ))
}

struct HistoryRow {
    turn: String,
    revision: i64,
    input: String,
    response: String,
    kind: String,
}
pub(crate) fn canonical_kind(record: &CanonicalRecord) -> &'static str {
    match record.kind() {
        CanonicalRecordKind::LegacyPlay => "legacy_play",
        CanonicalRecordKind::PlayV2 => "play_v2",
        CanonicalRecordKind::AuthorCorrection => "author_v1",
    }
}
impl HistoryRow {
    fn matches(&self, record: &CanonicalRecord) -> bool {
        if self.turn != record.turn_key() || self.kind != canonical_kind(record) {
            return false;
        }
        match record {
            CanonicalRecord::AuthorV1(author) => {
                self.revision == i64::try_from(author.input().fork_revision).unwrap_or(-1)
                    && locallore::engine::parse_unique_json(self.input.as_bytes(), 24576).is_ok_and(
                        |value| {
                            crate::author_correction::request_index(record)
                                .is_ok_and(|expected| value == expected)
                        },
                    )
                    && serde_json::to_string(record).is_ok_and(|value| value == self.response)
            }
            _ => {
                let Some(receipt) = record.receipt() else {
                    return false;
                };
                self.revision == i64::try_from(receipt.request().expected_revision).unwrap_or(-1)
                    && serde_json::from_str::<Request>(&self.input)
                        .is_ok_and(|q| &q == receipt.request())
                    && (self.kind == "legacy_play"
                        || serde_json::to_string(record).is_ok_and(|v| v == self.response))
            }
        }
    }
}
fn read_history(
    connection: &Connection,
    scope: &Scope,
    cap: u64,
    complete: bool,
) -> Result<(Vec<String>, Vec<HistoryRow>, usize, usize)> {
    let cap = sql_revision(cap)?;
    // Keep the established root/current-branch admission accounting (including
    // terminal drafts); ancestor drafts and later outcomes are not inherited.
    let (count,bytes):(i64,i64)=connection.query_row(
        "SELECT count(*),coalesce(sum(length(CAST(request_json AS BLOB))+coalesce(length(CAST(response_json AS BLOB)),0)),0) FROM turns WHERE story_id=?1 AND branch_id=?2 AND (?4 OR (status='committed' AND expected_revision<?3))",
        (&scope.story,&scope.branch,cap,complete),|r|Ok((r.get(0)?,r.get(1)?)))?;
    if count < 0
        || bytes < 0
        || count > MAX_HISTORY_RECEIPTS as i64
        || bytes > MAX_HISTORY_BYTES as i64
    {
        return Err(TurnError::TooLarge);
    }
    let version: u32 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let sql = if version >= 5 {
        "SELECT turn_id,expected_revision,request_json,response_json,canonical_kind FROM turns WHERE story_id=?1 AND branch_id=?2 AND status='committed' AND (?4 OR expected_revision<?3) ORDER BY expected_revision,turn_id"
    } else {
        "SELECT turn_id,expected_revision,request_json,response_json,'legacy_play' FROM turns WHERE story_id=?1 AND branch_id=?2 AND status='committed' AND (?4 OR expected_revision<?3) ORDER BY expected_revision,turn_id"
    };
    let mut query = connection.prepare(sql)?;
    let mut rows = query.query((&scope.story, &scope.branch, cap, complete))?;
    let mut history = Vec::with_capacity(count as usize);
    let mut requests = Vec::with_capacity(count as usize);
    while let Some(row) = rows.next()? {
        let turn: String = row.get(0)?;
        let revision: i64 = row.get(1)?;
        let input: String = row.get(2)?;
        let response: String = row.get(3)?;
        let kind: String = row.get(4)?;
        if response.len() > MAX_RECEIPT_BYTES
            || revision < 0
            || !["legacy_play", "play_v2", "author_v1"].contains(&kind.as_str())
        {
            return Err(TurnError::Integrity);
        }
        history.push(response.clone());
        requests.push(HistoryRow {
            turn,
            revision,
            input,
            response,
            kind,
        });
    }
    Ok((history, requests, count as usize, bytes as usize))
}

fn verify_ledger(
    connection: &Connection,
    scope: &Scope,
    cap: u64,
    complete: bool,
    records: &[&CanonicalRecord],
) -> Result<()> {
    // The normalized source ledger must agree with original scoped receipts;
    // ancestor envelopes are never copied under a child's branch key.
    let version: u32 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let sql = if version >= 5 {
        "SELECT sequence,turn_id,event_version,envelope_json,record_kind FROM accepted_events WHERE story_id=?1 AND branch_id=?2 AND (?4 OR sequence<=?3) ORDER BY sequence"
    } else {
        "SELECT sequence,turn_id,event_version,envelope_json,'play' FROM accepted_events WHERE story_id=?1 AND branch_id=?2 AND (?4 OR sequence<=?3) ORDER BY sequence"
    };
    let mut events = connection.prepare(sql)?;
    let mut event_rows =
        events.query((&scope.story, &scope.branch, sql_revision(cap)?, complete))?;
    for record in records {
        if let CanonicalRecord::AuthorV1(author) = record {
            let row = event_rows.next()?.ok_or(TurnError::Integrity)?;
            if row.get::<_, i64>(0)? != sql_revision(author.sequence())?
                || row.get::<_, String>(1)? != record.turn_key()
                || row.get::<_, u16>(2)? != 1
                || row.get::<_, String>(3)?
                    != serde_json::to_string(author).map_err(|_| TurnError::Integrity)?
                || row.get::<_, String>(4)? != "author_correction"
            {
                return Err(TurnError::Integrity);
            }
            let witnesses:i64 = connection.query_row("SELECT count(*) FROM event_witnesses WHERE story_id=?1 AND branch_id=?2 AND sequence=?3",(&scope.story,&scope.branch,sql_revision(author.sequence())?),|r|r.get(0))?;
            if witnesses != 0 {
                return Err(TurnError::Integrity);
            }
            continue;
        }
        let receipt = record.receipt().ok_or(TurnError::Integrity)?;
        for event in receipt.events() {
            let row = event_rows.next()?.ok_or(TurnError::Integrity)?;
            let stored: String = row.get(3)?;
            if row.get::<_, i64>(0)? != sql_revision(event.sequence())?
                || row.get::<_, String>(1)? != receipt.request().turn
                || row.get::<_, u16>(2)? != 1
                || row.get::<_, String>(4)? != "play"
                || stored != serde_json::to_string(event).map_err(|_| TurnError::Integrity)?
            {
                return Err(TurnError::Integrity);
            }
            let mut witnesses=connection.prepare("SELECT observer_id FROM event_witnesses WHERE story_id=?1 AND branch_id=?2 AND sequence=?3 ORDER BY observer_id")?;
            let mut observer_rows =
                witnesses.query((&scope.story, &scope.branch, sql_revision(event.sequence())?))?;
            for observer in event.witnesses() {
                if observer_rows
                    .next()?
                    .ok_or(TurnError::Integrity)?
                    .get::<_, String>(0)?
                    != *observer
                {
                    return Err(TurnError::Integrity);
                }
            }
            if observer_rows.next()?.is_some() {
                return Err(TurnError::Integrity);
            }
        }
    }
    if event_rows.next()?.is_some() {
        return Err(TurnError::Integrity);
    }
    let count:i64=connection.query_row("SELECT count(*) FROM event_witnesses WHERE story_id=?1 AND branch_id=?2 AND (?4 OR sequence<=?3)",
        (&scope.story,&scope.branch,sql_revision(cap)?,complete),|r|r.get(0))?;
    let expected: usize = records
        .iter()
        .filter_map(|r| r.receipt())
        .flat_map(|r| r.events())
        .map(|e| e.witnesses().len())
        .sum();
    if count != expected as i64 {
        return Err(TurnError::Integrity);
    }
    Ok(())
}

fn recorded(
    connection: &Connection,
    request: &Request,
    engine: &Engine,
) -> Result<Option<TurnRecord>> {
    let version: u32 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let sql = if version >= 5 {
        "SELECT expected_revision,status,request_json,canonical_kind FROM turns WHERE story_id=?1 AND branch_id=?2 AND turn_id=?3"
    } else {
        "SELECT expected_revision,status,request_json,'legacy_play' FROM turns WHERE story_id=?1 AND branch_id=?2 AND turn_id=?3"
    };
    let row: Option<(i64, String, String, String)> = connection
        .query_row(
            sql,
            (&request.scope.story, &request.scope.branch, &request.turn),
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((revision, status, input, kind)) = row else {
        return Ok(None);
    };
    if kind == "author_v1" {
        return Err(TurnError::RetryMismatch);
    }
    let original: Request = serde_json::from_str(&input).map_err(|_| TurnError::Integrity)?;
    if original.scope != request.scope
        || original.turn != request.turn
        || sql_revision(original.expected_revision)? != revision
    {
        return Err(TurnError::Integrity);
    }
    if original != *request {
        return Err(TurnError::RetryMismatch);
    }
    let phase = match status.as_str() {
        "draft" => TurnPhase::Draft,
        "cancelled" => TurnPhase::Cancelled,
        "failed" => TurnPhase::Failed,
        "stale" => TurnPhase::Stale,
        "committed" => TurnPhase::Committed,
        _ => return Err(TurnError::Integrity),
    };
    let receipt = engine.recorded(request).map_err(|_| TurnError::Integrity)?;
    if (phase == TurnPhase::Committed) != receipt.is_some() {
        return Err(TurnError::Integrity);
    }
    Ok(Some(TurnRecord {
        request: original,
        phase,
        receipt,
    }))
}
pub(crate) fn write_projection(connection: &Connection, engine: &Engine) -> Result<()> {
    let bytes = engine.canonical_bytes();
    if bytes.len() > 262144 {
        return Err(TurnError::TooLarge);
    }
    connection.execute("INSERT INTO branch_projections(story_id,branch_id,revision,projection_version,projection_json) VALUES (?1,?2,?3,?5,?4) ON CONFLICT(story_id,branch_id) DO UPDATE SET revision=excluded.revision,projection_version=excluded.projection_version,projection_json=excluded.projection_json",
        (&engine.scope().story,&engine.scope().branch,sql_revision(engine.revision())?,String::from_utf8(bytes).map_err(|_|TurnError::Integrity)?,engine.domain_version()))?;
    Ok(())
}

pub(crate) fn world_actor_ids(engine: &Engine) -> impl Iterator<Item = &str> {
    engine
        .state()
        .actors
        .keys()
        .filter(|id| !engine.seed().actors.contains_key(*id))
        .map(String::as_str)
}

/// Index engine-established observers in the same transaction as their events.
pub(crate) fn register_world_actors<'a>(
    connection: &Connection,
    scope: &Scope,
    actors: impl IntoIterator<Item = &'a str>,
) -> Result<()> {
    for actor in actors {
        connection.execute(
            "INSERT INTO entities(story_id,kind,entity_id) VALUES(?1,'actor',?2)
             ON CONFLICT(story_id,kind,entity_id) DO NOTHING",
            (&scope.story, actor),
        )?;
        connection.execute(
            "INSERT INTO branch_entities(story_id,branch_id,kind,entity_id) VALUES(?1,?2,'actor',?3)
             ON CONFLICT(story_id,branch_id,kind,entity_id) DO NOTHING",
            (&scope.story, &scope.branch, actor),
        )?;
    }
    Ok(())
}

/// Normalize actual play events within the caller's transaction. Callback
/// positions preserve ordinary commit fault checkpoints and archive cancellation.
pub(crate) fn insert_play_events(
    connection: &Connection,
    receipt: &Receipt,
    before_event: &dyn Fn() -> Result<()>,
    after_event: &dyn Fn() -> Result<()>,
) -> Result<()> {
    let request = receipt.request();
    for event in receipt.events() {
        before_event()?;
        connection.execute(
            "INSERT INTO accepted_events(story_id,branch_id,sequence,turn_id,event_version,envelope_json) VALUES (?1,?2,?3,?4,1,?5)",
            (
                &request.scope.story,
                &request.scope.branch,
                sql_revision(event.sequence())?,
                &request.turn,
                serde_json::to_string(event).map_err(|_| TurnError::Integrity)?,
            ),
        )?;
        after_event()?;
        for observer in event.witnesses() {
            connection.execute("INSERT INTO event_witnesses(story_id,branch_id,sequence,observer_id) VALUES (?1,?2,?3,?4)",
                (&request.scope.story,&request.scope.branch,sql_revision(event.sequence())?,observer))?;
        }
    }
    Ok(())
}

impl Store {
    /// A coherent read transaction; ignores the derived projection and returns validated replay.
    pub fn resume(&mut self, scope: &Scope) -> Result<ResumedStory> {
        let tx = self.connection.transaction()?;
        let result = read_engine(&tx, scope)?;
        tx.commit()?;
        Ok(result)
    }
    /// Repair only the replaceable cache, after full scoped history validation under the writer lock.
    pub fn rebuild_projection(&mut self, scope: &Scope) -> Result<ResumedStory> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = read_engine(&tx, scope)?;
        write_projection(&tx, &result.engine)?;
        tx.commit()?;
        Ok(ResumedStory {
            engine: result.engine,
            projection_needs_rebuild: false,
        })
    }
    /// Persist intent, then release the transaction BEFORE calling any inference/provider.
    /// An exact retry returns the recorded phase/receipt even after the head advances.
    pub fn begin_turn(&mut self, request: &Request) -> Result<TurnRecord> {
        self.begin_turn_inner(request, None)
    }
    pub fn begin_bound(
        &mut self,
        request: &Request,
        basis: &locallore::engine::AcceptedHistoryBasis,
    ) -> Result<TurnRecord> {
        self.begin_turn_inner(request, Some(basis))
    }
    fn begin_turn_inner(
        &mut self,
        request: &Request,
        basis: Option<&locallore::engine::AcceptedHistoryBasis>,
    ) -> Result<TurnRecord> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (resumed, history_count, history_bytes) = read_engine_budget(&tx, &request.scope)?;
        if let Some(basis) = basis {
            if !basis.matches_request(request)
                || !resumed
                    .engine
                    .matches_accepted_history(basis)
                    .map_err(TurnError::Engine)?
            {
                return Err(TurnError::Stale);
            }
        }
        if let Some(existing) = recorded(&tx, request, &resumed.engine)? {
            return Ok(existing);
        }
        resumed
            .engine
            .preflight(request)
            .map_err(TurnError::Engine)?;
        if history_count >= MAX_HISTORY_RECEIPTS {
            return Err(TurnError::TooLarge);
        }
        let input = serde_json::to_string(request).map_err(|_| TurnError::Integrity)?;
        if history_bytes.saturating_add(input.len()) > MAX_HISTORY_BYTES {
            return Err(TurnError::TooLarge);
        }
        tx.execute(
            "INSERT INTO turns(story_id,branch_id,turn_id,expected_revision,status,request_json,response_json) VALUES (?1,?2,?3,?4,'draft',?5,NULL)",
            (
                &request.scope.story,
                &request.scope.branch,
                &request.turn,
                sql_revision(request.expected_revision)?,
                input,
            ),
        )?;
        tx.commit()?;
        Ok(TurnRecord {
            request: request.clone(),
            phase: TurnPhase::Draft,
            receipt: None,
        })
    }
    pub fn turn_status(&mut self, request: &Request) -> Result<TurnRecord> {
        self.turn_status_inner(request, None)
    }
    pub fn turn_status_bound(
        &mut self,
        request: &Request,
        basis: &locallore::engine::AcceptedHistoryBasis,
    ) -> Result<TurnRecord> {
        self.turn_status_inner(request, Some(basis))
    }
    fn turn_status_inner(
        &mut self,
        request: &Request,
        basis: Option<&locallore::engine::AcceptedHistoryBasis>,
    ) -> Result<TurnRecord> {
        let tx = self.connection.transaction()?;
        let resumed = read_engine(&tx, &request.scope)?;
        if let Some(basis) = basis {
            if !basis.covers_request(request)
                || !resumed
                    .engine
                    .matches_accepted_history(basis)
                    .map_err(TurnError::Engine)?
            {
                return Err(TurnError::Stale);
            }
        }
        let result = recorded(&tx, request, &resumed.engine)?.ok_or(TurnError::UnknownTurn)?;
        tx.commit()?;
        Ok(result)
    }
    /// Interrupted intents remain drafts, never automatic canonical actions on restart.
    pub fn drafts(&mut self, scope: &Scope) -> Result<Vec<TurnRecord>> {
        let tx = self.connection.transaction()?;
        let resumed = read_engine(&tx, scope)?;
        let mut result = Vec::new();
        {
            let mut query = tx.prepare("SELECT turn_id,expected_revision,request_json FROM turns WHERE story_id=?1 AND branch_id=?2 AND status='draft' ORDER BY turn_id")?;
            let mut rows = query.query((&scope.story, &scope.branch))?;
            while let Some(row) = rows.next()? {
                let request: Request = serde_json::from_str(&row.get::<_, String>(2)?)
                    .map_err(|_| TurnError::Integrity)?;
                if request.scope != *scope
                    || request.turn != row.get::<_, String>(0)?
                    || sql_revision(request.expected_revision)? != row.get::<_, i64>(1)?
                {
                    return Err(TurnError::Integrity);
                }
                result.push(recorded(&tx, &request, &resumed.engine)?.ok_or(TurnError::Integrity)?);
            }
        }
        tx.commit()?;
        Ok(result)
    }
    pub fn cancel_turn(&mut self, request: &Request) -> Result<TurnRecord> {
        self.finish_draft(request, "cancelled", TurnPhase::Cancelled)
    }
    pub fn fail_turn(&mut self, request: &Request) -> Result<TurnRecord> {
        self.finish_draft(request, "failed", TurnPhase::Failed)
    }
    pub fn stale_turn(&mut self, request: &Request) -> Result<TurnRecord> {
        self.finish_draft(request, "stale", TurnPhase::Stale)
    }
    /// Recover a persisted idempotency key without requiring an untrusted caller to supply its
    /// original request. Scope/key and complete canonical history are still validated together.
    pub fn lookup_turn(&mut self, scope: &Scope, turn: &str) -> Result<TurnRecord> {
        if turn.is_empty() || turn.len() > 64 {
            return Err(TurnError::UnknownTurn);
        }
        let tx = self.connection.transaction()?;
        let resumed = read_engine(&tx, scope)?;
        let version: u32 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let sql = if version >= 5 {
            "SELECT request_json,canonical_kind FROM turns WHERE story_id=?1 AND branch_id=?2 AND turn_id=?3"
        } else {
            "SELECT request_json,'legacy_play' FROM turns WHERE story_id=?1 AND branch_id=?2 AND turn_id=?3"
        };
        let input: Option<(String, String)> = tx
            .query_row(sql, (&scope.story, &scope.branch, turn), |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let (input, kind) = input.ok_or(TurnError::UnknownTurn)?;
        if kind == "author_v1" {
            return Err(TurnError::RetryMismatch);
        }
        let request: Request = serde_json::from_str(&input).map_err(|_| TurnError::Integrity)?;
        if request.scope != *scope || request.turn != turn {
            return Err(TurnError::Integrity);
        }
        let saved = recorded(&tx, &request, &resumed.engine)?.ok_or(TurnError::Integrity)?;
        tx.commit()?;
        Ok(saved)
    }
    fn finish_draft(
        &mut self,
        request: &Request,
        status: &str,
        phase: TurnPhase,
    ) -> Result<TurnRecord> {
        self.finish_draft_bound(request, status, phase, None)
    }
    /// Native worker cleanup must not terminalize a replacement owner's draft.
    pub fn finish_bound(
        &mut self,
        request: &Request,
        basis: &locallore::engine::AcceptedHistoryBasis,
        phase: TurnPhase,
    ) -> Result<TurnRecord> {
        let status = match phase {
            TurnPhase::Cancelled => "cancelled",
            TurnPhase::Failed => "failed",
            TurnPhase::Stale => "stale",
            _ => return Err(TurnError::Integrity),
        };
        self.finish_draft_bound(request, status, phase, Some(basis))
    }
    fn finish_draft_bound(
        &mut self,
        request: &Request,
        status: &str,
        phase: TurnPhase,
        basis: Option<&locallore::engine::AcceptedHistoryBasis>,
    ) -> Result<TurnRecord> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let resumed = read_engine(&tx, &request.scope)?;
        if let Some(basis) = basis {
            if !basis.covers_request(request)
                || !resumed
                    .engine
                    .matches_accepted_history(basis)
                    .map_err(TurnError::Engine)?
            {
                return Err(TurnError::Stale);
            }
        }
        let mut result = recorded(&tx, request, &resumed.engine)?.ok_or(TurnError::UnknownTurn)?;
        if result.phase == TurnPhase::Draft {
            tx.execute("UPDATE turns SET status=?4 WHERE story_id=?1 AND branch_id=?2 AND turn_id=?3 AND status='draft'",
                (&request.scope.story,&request.scope.branch,&request.turn,status))?;
            result.phase = phase;
        }
        tx.commit()?;
        Ok(result)
    }
    /// Accepts a typed proposal/narration, never caller-authored accepted events or projection.
    /// Revalidates with the shared engine and atomically writes the entire completed turn.
    pub fn commit_turn(
        &mut self,
        request: &Request,
        proposal: &Proposal,
        narration: &str,
    ) -> Result<Receipt> {
        self.commit_output(request, proposal, narration, None, None)
    }
    pub fn commit_prepared(&mut self, receipt: &Receipt) -> Result<Receipt> {
        self.commit_output(
            receipt.request(),
            receipt.proposal(),
            receipt.narration(),
            Some(receipt),
            None,
        )
    }
    /// Compare the opaque generation source inside the same write transaction as
    /// canonical acceptance. A failed comparison performs no draft mutation.
    pub fn commit_prepared_bound(
        &mut self,
        receipt: &Receipt,
        basis: &locallore::engine::AcceptedHistoryBasis,
    ) -> Result<Receipt> {
        self.commit_output(
            receipt.request(),
            receipt.proposal(),
            receipt.narration(),
            Some(receipt),
            Some(basis),
        )
    }
    fn commit_output(
        &mut self,
        request: &Request,
        proposal: &Proposal,
        narration: &str,
        prepared: Option<&Receipt>,
        basis: Option<&locallore::engine::AcceptedHistoryBasis>,
    ) -> Result<Receipt> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (mut resumed, _, history_bytes) = read_engine_budget(&tx, &request.scope)?;
        if let Some(basis) = basis {
            if !basis.matches_request(request)
                || !resumed
                    .engine
                    .matches_accepted_history(basis)
                    .map_err(TurnError::Engine)?
            {
                return Err(TurnError::Stale);
            }
        }
        let turn = recorded(&tx, request, &resumed.engine)?.ok_or(TurnError::UnknownTurn)?;
        if let Some(receipt) = turn.receipt {
            return Ok(receipt);
        }
        if turn.phase != TurnPhase::Draft {
            return Err(TurnError::Terminal);
        }
        // A committed exact request is resolved above before considering a new output.
        // Unknown/provisional output cannot replace or hide a winning recorded result.
        if narration.len() > MAX_RECEIPT_BYTES {
            return Err(TurnError::TooLarge);
        }
        if request.expected_revision != resumed.engine.revision() {
            tx.execute(
                "UPDATE turns SET status='stale' WHERE story_id=?1 AND branch_id=?2 AND turn_id=?3",
                (&request.scope.story, &request.scope.branch, &request.turn),
            )?;
            tx.commit()?;
            return Err(TurnError::Stale);
        }
        let receipt = if let Some(prepared) = prepared {
            if prepared
                .play()
                .is_some_and(|play| play.narration.text != narration)
            {
                return Err(TurnError::Integrity);
            }
            resumed.engine.commit_prepared(prepared)
        } else {
            resumed.engine.commit(request, proposal, narration)
        }
        .map_err(TurnError::Engine)?;
        let canonical = resumed
            .engine
            .canonical_records()
            .last()
            .ok_or(TurnError::Integrity)?;
        let response = serde_json::to_string(canonical).map_err(|_| TurnError::Integrity)?;
        if response.len() > MAX_RECEIPT_BYTES
            || history_bytes.saturating_add(response.len()) > MAX_HISTORY_BYTES
        {
            return Err(TurnError::TooLarge);
        }
        checkpoint(0)?;
        register_world_actors(&tx, &request.scope, world_actor_ids(&resumed.engine))?;
        insert_play_events(&tx, &receipt, &|| Ok(()), &|| checkpoint(1))?;
        checkpoint(2)?;
        write_projection(&tx, &resumed.engine)?;
        checkpoint(3)?;
        tx.execute("UPDATE turns SET status='committed',response_json=?4,canonical_kind=?5 WHERE story_id=?1 AND branch_id=?2 AND turn_id=?3 AND status='draft'",
            (&request.scope.story,&request.scope.branch,&request.turn,response,canonical_kind(canonical)))?;
        checkpoint(4)?;
        if tx.execute("UPDATE branches SET head_revision=?4 WHERE story_id=?1 AND branch_id=?2 AND head_revision=?3",
            (&request.scope.story,&request.scope.branch,sql_revision(request.expected_revision)?,sql_revision(resumed.engine.revision())?))? != 1 { return Err(TurnError::Stale); }
        checkpoint(5)?;
        tx.commit()?;
        checkpoint(6)?;
        Ok(receipt)
    }
}

// Fault hooks are private unit-test code; no environment/control API exists in normal builds.
#[cfg(not(test))]
#[inline(always)]
fn checkpoint(_: u8) -> Result<()> {
    Ok(())
}
#[cfg(test)]
thread_local! {
    static FAULT: std::cell::Cell<Option<(u8,bool)>> = const {std::cell::Cell::new(None)};
    // Observe existing boundaries without injecting a failure or changing production code.
    static LAST_CHECKPOINT: std::cell::Cell<Option<u8>> = const {std::cell::Cell::new(None)};
}
#[cfg(test)]
fn checkpoint(stage: u8) -> Result<()> {
    LAST_CHECKPOINT.set(Some(stage));
    if let Some((at, abrupt)) = FAULT.get() {
        if at == stage {
            if abrupt {
                std::process::exit(77);
            }
            return Err(TurnError::Storage(StorageError::Database));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use locallore::contracts::{Command, Intent};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static TEMP_SEQUENCE: AtomicUsize = AtomicUsize::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "locallore-atomic-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> PathBuf {
            self.0.join("story.sqlite")
        }
        fn open(&self) -> Store {
            Store::open(&self.path(), None).unwrap()
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            if std::thread::panicking() {
                eprintln!(
                    "preserving failed atomic-turn fixture at {}",
                    self.0.display()
                );
                return;
            }
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn seed() -> Seed {
        serde_json::from_str(include_str!("../../../fixtures/lantern_quay.json")).unwrap()
    }
    fn plan() -> (Request, Proposal, String) {
        let engine = Engine::new(seed()).unwrap();
        let request = engine.request(
            "atomic",
            Intent::Actions(vec![
                Command::Give {
                    item: "potion".into(),
                    to: "mira".into(),
                    quantity: 1,
                },
                Command::Wait { ticks: 1 },
            ]),
        );
        let proposal = Engine::proposal(&request).unwrap();
        let text = engine
            .preview(&request, &proposal)
            .unwrap()
            .narration()
            .to_owned();
        (request, proposal, text)
    }
    #[test]
    fn failures_at_every_commit_boundary_leave_old_or_complete_new_state() {
        for stage in 0..=6 {
            let dir = Temp::new();
            let mut store = dir.open();
            store.create_story("Fixture", seed()).unwrap();
            let (r, p, n) = plan();
            store.begin_turn(&r).unwrap();
            FAULT.set(Some((stage, false)));
            let result = store.commit_turn(&r, &p, &n);
            FAULT.set(None);
            assert!(result.is_err());
            drop(store);
            let mut store = dir.open();
            let resumed = store.resume(&r.scope).unwrap();
            assert_eq!(resumed.engine.revision(), if stage == 6 { 2 } else { 0 });
            assert_eq!(
                resumed.engine.state().items["potion"].owner,
                if stage == 6 { "mira" } else { "player" }
            );
            assert_eq!(
                resumed.engine.state().story_time,
                if stage == 6 { 101 } else { 100 }
            );
            assert_eq!(
                store.turn_status(&r).unwrap().phase,
                if stage == 6 {
                    TurnPhase::Committed
                } else {
                    TurnPhase::Draft
                }
            );
            assert!(!resumed.projection_needs_rebuild);
            assert_eq!(store.commit_turn(&r, &p, &n).unwrap().events().len(), 2);
            assert_eq!(store.resume(&r.scope).unwrap().engine.revision(), 2);
        }
    }
    #[test]
    fn crash_child() {
        let Some(path) = std::env::var_os("LOCALLORE_ATOMIC_TEST_DB") else {
            return;
        };
        let stage = std::env::var("LOCALLORE_ATOMIC_TEST_STAGE")
            .unwrap()
            .parse()
            .unwrap();
        let mut store = Store::open(std::path::Path::new(&path), None).unwrap();
        let (r, p, n) = plan();
        FAULT.set(Some((stage, true)));
        let _ = store.commit_turn(&r, &p, &n);
        panic!("fault boundary did not exit");
    }
    #[test]
    fn process_exit_without_destructors_recovers_before_and_after_commit() {
        for stage in 0..=6 {
            let dir = Temp::new();
            let mut store = dir.open();
            store.create_story("Fixture", seed()).unwrap();
            let (r, p, n) = plan();
            store.begin_turn(&r).unwrap();
            drop(store);
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "turns::tests::crash_child", "--nocapture"])
                .env("LOCALLORE_ATOMIC_TEST_DB", dir.path())
                .env("LOCALLORE_ATOMIC_TEST_STAGE", stage.to_string())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let start = std::time::Instant::now();
            let status = loop {
                if let Some(status) = child.try_wait().unwrap() {
                    break status;
                }
                if start.elapsed() > std::time::Duration::from_secs(10) {
                    child.kill().unwrap();
                    let _ = child.wait();
                    panic!("child timeout");
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            };
            assert_eq!(status.code(), Some(77));
            let mut store = dir.open();
            let engine = store.resume(&r.scope).unwrap().engine;
            assert_eq!(engine.revision(), if stage == 6 { 2 } else { 0 });
            assert_eq!(
                engine.state().items["potion"].owner,
                if stage == 6 { "mira" } else { "player" }
            );
            assert_eq!(store.commit_turn(&r, &p, &n).unwrap().events().len(), 2);
            assert_eq!(store.resume(&r.scope).unwrap().engine.revision(), 2);
        }
    }
    #[test]
    fn sqlite_full_rolls_back_events_projection_response_status_and_head() {
        let dir = Temp::new();
        let mut store = dir.open();
        let s = seed();
        let scope = s.scope.clone();
        store.create_story("Fixture", s.clone()).unwrap();
        let engine = Engine::new(s).unwrap();
        let old = engine.canonical_bytes();
        let request = engine.request(
            "full",
            Intent::Actions(
                (0..7)
                    .map(|_| Command::Say {
                        text: "x".repeat(1800),
                        audience: ["mira".into()].into(),
                    })
                    .collect(),
            ),
        );
        let proposal = Engine::proposal(&request).unwrap();
        let text = engine
            .preview(&request, &proposal)
            .unwrap()
            .narration()
            .to_owned();
        store.begin_turn(&request).unwrap();
        let pages: i64 = store
            .connection
            .pragma_query_value(None, "page_count", |r| r.get(0))
            .unwrap();
        store
            .connection
            .pragma_update(None, "max_page_count", pages)
            .unwrap();
        assert_eq!(
            store.commit_turn(&request, &proposal, &text),
            Err(TurnError::Full)
        );
        assert_eq!(store.resume(&scope).unwrap().engine.canonical_bytes(), old);
        assert_eq!(store.turn_status(&request).unwrap().phase, TurnPhase::Draft);
        drop(store);
        let mut store = dir.open();
        assert_eq!(store.resume(&scope).unwrap().engine.revision(), 0);
    }
    #[test]
    fn projection_is_replaceable_but_canonical_rows_fail_closed() {
        let dir = Temp::new();
        let mut store = dir.open();
        store.create_story("Fixture", seed()).unwrap();
        let (r, p, n) = plan();
        store.begin_turn(&r).unwrap();
        store.commit_turn(&r, &p, &n).unwrap();
        let old = store.resume(&r.scope).unwrap().engine.canonical_bytes();
        store
            .connection
            .execute(
                "UPDATE branch_projections SET revision=0,projection_json='{}'",
                [],
            )
            .unwrap();
        let result = store.resume(&r.scope).unwrap();
        assert!(result.projection_needs_rebuild);
        assert_eq!(result.engine.canonical_bytes(), old);
        store.rebuild_projection(&r.scope).unwrap();
        assert!(!store.resume(&r.scope).unwrap().projection_needs_rebuild);
        store
            .connection
            .execute("DELETE FROM branch_projections", [])
            .unwrap();
        assert!(store.resume(&r.scope).unwrap().projection_needs_rebuild);
        store.rebuild_projection(&r.scope).unwrap();
        store
            .connection
            .execute("DELETE FROM event_witnesses WHERE observer_id='mira'", [])
            .unwrap();
        assert!(matches!(store.resume(&r.scope), Err(TurnError::Integrity)));
    }
    #[test]
    fn omitted_receipt_suffix_cannot_hide_a_persisted_head() {
        let dir = Temp::new();
        let mut store = dir.open();
        store.create_story("Fixture", seed()).unwrap();
        let (r, p, n) = plan();
        store.begin_turn(&r).unwrap();
        store.commit_turn(&r, &p, &n).unwrap();
        store
            .connection
            .execute("DELETE FROM event_witnesses", [])
            .unwrap();
        store
            .connection
            .execute("DELETE FROM accepted_events", [])
            .unwrap();
        store
            .connection
            .execute("UPDATE turns SET status='draft',response_json=NULL", [])
            .unwrap();
        assert!(matches!(store.resume(&r.scope), Err(TurnError::Integrity)));
    }
    #[test]
    fn writer_contention_is_bounded_and_draft_phase_releases_the_writer() {
        let dir = Temp::new();
        let mut first = dir.open();
        first.create_story("Fixture", seed()).unwrap();
        let mut second = dir.open();
        let (r, _, _) = plan();
        first.begin_turn(&r).unwrap();
        assert_eq!(second.turn_status(&r).unwrap().phase, TurnPhase::Draft);
        let tx = first
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        assert!(matches!(
            second.cancel_turn(&r),
            Err(TurnError::Storage(StorageError::Busy))
        ));
        drop(tx);
        assert_eq!(second.cancel_turn(&r).unwrap().phase, TurnPhase::Cancelled);
    }
    #[test]
    fn reader_held_commit_rolls_back_and_exact_retry_commits_once() {
        let dir = Temp::new();
        let mut store = dir.open();
        store.create_story("Fixture", seed()).unwrap();
        let (request, proposal, narration) = plan();
        store.begin_turn(&request).unwrap();
        let before = store.resume(&request.scope).unwrap().engine;

        // A real SELECT, not BEGIN alone, holds the rollback-journal read lock.
        // A reader permits BEGIN IMMEDIATE and the writes, but blocks COMMIT.
        let mut reader =
            Connection::open_with_flags(dir.path(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        let journal: String = reader
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        assert_eq!(journal, "delete");
        let read_tx = reader
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .unwrap();
        let held_head: i64 = read_tx
            .query_row(
                "SELECT head_revision FROM branches WHERE story_id=?1 AND branch_id=?2",
                (&request.scope.story, &request.scope.branch),
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(held_head, 0);

        assert_eq!(FAULT.get(), None);
        LAST_CHECKPOINT.set(None);
        assert_eq!(
            store.commit_turn(&request, &proposal, &narration),
            Err(TurnError::Storage(StorageError::Busy))
        );
        // All writes succeeded; COMMIT failed before the post-commit checkpoint.
        // This distinguishes reader contention from a failed BEGIN or cache spill.
        assert_eq!(LAST_CHECKPOINT.get(), Some(5));
        read_tx.commit().unwrap();
        drop(reader);

        let rolled_back = store.resume(&request.scope).unwrap();
        assert!(!rolled_back.projection_needs_rebuild);
        assert_eq!(
            rolled_back.engine.canonical_bytes(),
            before.canonical_bytes()
        );
        assert_eq!(rolled_back.engine.revision(), 0);
        assert_eq!(rolled_back.engine.state().items["potion"].owner, "player");
        assert_eq!(rolled_back.engine.state().story_time, 100);
        let draft = store.turn_status(&request).unwrap();
        assert_eq!(draft.phase, TurnPhase::Draft);
        assert!(draft.receipt.is_none());
        assert_eq!(store.drafts(&request.scope).unwrap().len(), 1);

        let receipt = store.commit_turn(&request, &proposal, &narration).unwrap();
        assert_eq!(receipt.events().len(), 2);
        assert_eq!(LAST_CHECKPOINT.get(), Some(6));
        let committed = store.resume(&request.scope).unwrap();
        assert!(!committed.projection_needs_rebuild);
        assert_eq!(committed.engine.revision(), 2);
        assert_eq!(committed.engine.state().items["potion"].owner, "mira");
        assert_eq!(committed.engine.state().story_time, 101);
        assert_eq!(
            store.commit_turn(&request, &proposal, &narration).unwrap(),
            receipt
        );
        drop(store);

        let mut reopened = dir.open();
        let restored = reopened.resume(&request.scope).unwrap();
        assert!(!restored.projection_needs_rebuild);
        assert_eq!(
            restored.engine.canonical_bytes(),
            committed.engine.canonical_bytes()
        );
        assert_eq!(restored.engine.receipts(), committed.engine.receipts());
        assert_eq!(
            reopened.turn_status(&request).unwrap().receipt,
            Some(receipt.clone())
        );
        assert!(reopened.drafts(&request.scope).unwrap().is_empty());
        assert_eq!(
            reopened
                .commit_turn(&request, &proposal, &narration)
                .unwrap(),
            receipt
        );
        assert_eq!(
            reopened
                .resume(&request.scope)
                .unwrap()
                .engine
                .canonical_bytes(),
            committed.engine.canonical_bytes()
        );
    }
    #[test]
    fn actual_threads_cancel_against_commit_have_one_durable_winner() {
        for _ in 0..8 {
            let dir = Temp::new();
            let mut store = dir.open();
            store.create_story("Fixture", seed()).unwrap();
            let (r, p, n) = plan();
            store.begin_turn(&r).unwrap();
            let mut other = dir.open();
            let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
            let peer = barrier.clone();
            let rq = r.clone();
            let commit = std::thread::spawn(move || {
                peer.wait();
                store.commit_turn(&rq, &p, &n)
            });
            barrier.wait();
            let cancelled = other.cancel_turn(&r).unwrap();
            let committed = commit.join().unwrap();
            let engine = other.resume(&r.scope).unwrap().engine;
            if committed.is_ok() {
                assert_eq!(cancelled.phase, TurnPhase::Committed);
                assert_eq!(engine.revision(), 2);
            } else {
                assert_eq!(committed, Err(TurnError::Terminal));
                assert_eq!(cancelled.phase, TurnPhase::Cancelled);
                assert_eq!(engine.revision(), 0);
            }
        }
    }
}
