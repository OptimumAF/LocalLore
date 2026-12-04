// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Read-only actor observation input for future Domain2 memory packets.
use super::{check, validate_selection, MemoryError, MemoryJobRequest, Result};
use crate::Store;
use locallore::{
    author_correction::{ActorEventV2, CanonicalRecord},
    engine::{AcceptedHistoryBasis, Engine},
    memory_coverage::{MAX_EVENTS, MAX_RECEIPTS, MAX_SOURCE_BYTES},
};

/// A bounded native source window rebuilt from an actual accepted history.
/// The opaque prefix basis is for verification, not for model input or export.
#[derive(Debug, PartialEq, Eq)]
pub struct Domain2MemorySource {
    observer: String,
    after: u64,
    through: u64,
    record_count: usize,
    basis: AcceptedHistoryBasis,
    observations: Vec<ActorEventV2>,
}

impl Domain2MemorySource {
    pub fn observer(&self) -> &str {
        &self.observer
    }

    /// Completed-record boundaries, with an exclusive start and inclusive end.
    pub fn range(&self) -> (u64, u64) {
        (self.after, self.through)
    }

    pub fn record_count(&self) -> usize {
        self.record_count
    }

    pub fn basis(&self) -> &AcceptedHistoryBasis {
        &self.basis
    }

    pub fn observations(&self) -> &[ActorEventV2] {
        &self.observations
    }
}

pub(super) fn boundary(records: &[CanonicalRecord], revision: u64) -> Result<usize> {
    if revision == 0 {
        return Ok(0);
    }
    records
        .binary_search_by_key(&revision, CanonicalRecord::last_revision)
        .map(|index| index + 1)
        .map_err(|_| MemoryError::InvalidInput)
}

impl Store {
    /// Capture the current scoped history once, then rebuild outside its read
    /// transaction. A later writer would still have to revalidate the basis.
    pub fn rebuild_domain2_memory_source(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        after: u64,
        through: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Domain2MemorySource> {
        let engine = self.selected_domain2_memory_engine(request, selected, cancel)?;
        Domain2MemorySource::from_engine(&engine, request, after, through, cancel)
    }

    pub(super) fn selected_domain2_memory_engine(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Engine> {
        check(cancel)?;
        let tx = self.connection.transaction()?;
        let engine = Self::memory_engine(&tx, &request.scope, cancel)?;
        validate_selection(&engine, request, cancel)?;
        if engine.domain_version() != 2 {
            return Err(MemoryError::Unsupported);
        }
        if selected.revision() != request.expected_head
            || !engine.extends_accepted_history(selected)?
        {
            return Err(MemoryError::Stale);
        }
        check(cancel)?;
        tx.commit()?;
        Ok(engine)
    }
}

impl Domain2MemorySource {
    pub(super) fn from_engine(
        engine: &Engine,
        request: &MemoryJobRequest,
        after: u64,
        through: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        if after >= through || through > request.expected_head {
            return Err(MemoryError::InvalidInput);
        }
        let records = engine.canonical_records();
        let record_count = boundary(records, through)? - boundary(records, after)?;
        if record_count > MAX_RECEIPTS {
            return Err(MemoryError::TooLarge);
        }

        let mut observations = Vec::new();
        let mut source_bytes = 0;
        let mut stop = Ok(());
        engine.visit_actor_observations_v2(
            &request.observer,
            &request.scope,
            request.expected_head,
            after,
            through,
            cancel,
            &mut |observation| {
                if observations.len() >= MAX_EVENTS {
                    stop = Err(MemoryError::TooLarge);
                    return false;
                }
                let Ok(bytes) = serde_json::to_vec(observation) else {
                    stop = Err(MemoryError::Integrity);
                    return false;
                };
                source_bytes += bytes.len();
                if source_bytes > MAX_SOURCE_BYTES {
                    stop = Err(MemoryError::TooLarge);
                    return false;
                }
                observations.push(observation.clone());
                true
            },
        )?;
        stop?;
        check(cancel)?;
        let basis = engine.accepted_history_basis_at(through)?;
        check(cancel)?;
        Ok(Self {
            observer: request.observer.clone(),
            after,
            through,
            record_count,
            basis,
            observations,
        })
    }
}
