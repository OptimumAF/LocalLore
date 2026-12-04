// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Exact native encoding of one bounded, verified Domain2 actor range.
use super::{check, Domain2MemorySource, MemoryError, MemoryJobRequest, Result};
use crate::Store;
use locallore::{
    engine::Engine,
    memory_coverage::{encode_actor_observation_packet, CoverageError, MAX_PACKET_BYTES},
};

pub(super) const VERSION: u16 =
    locallore::memory_coverage::ACTOR_OBSERVATION_SUMMARY_VERSION;
pub(super) const METHOD: &str = locallore::memory_coverage::ACTOR_METHOD;

/// One bounded packet rebuilt from the accepted SQLite history. Bytes and their
/// native prefix binding are for maintenance. Only the actor-scoped observations
/// may become consumer input under a separately validated consumer contract.
#[derive(Debug, PartialEq, Eq)]
pub struct Domain2MemoryPacket {
    source: Domain2MemorySource,
    bytes: Vec<u8>,
}

impl Domain2MemoryPacket {
    pub fn source(&self) -> &Domain2MemorySource {
        &self.source
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(super) fn from_engine(
        engine: &Engine,
        request: &MemoryJobRequest,
        after: u64,
        through: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        let source = Domain2MemorySource::from_engine(engine, request, after, through, cancel)?;
        let bytes = encode_actor_observation_packet(
            &request.scope,
            source.observer(),
            (after, through),
            source.record_count(),
            &source.basis().domain2_memory_packet_binding(),
            source.observations(),
        )
        .map_err(|error| match error {
            CoverageError::Budget => MemoryError::TooLarge,
            _ => MemoryError::Integrity,
        })?;
        check(cancel)?;
        Ok(Self { source, bytes })
    }
}

impl Store {
    /// Build one exact range. A range carries no claim of gap-free coverage
    /// across multiple packets or whether the next record also fits.
    pub fn rebuild_domain2_memory_packet(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        after: u64,
        through: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Domain2MemoryPacket> {
        let engine = self.selected_domain2_memory_engine(request, selected, cancel)?;
        Domain2MemoryPacket::from_engine(&engine, request, after, through, cancel)
    }

    /// Rebuild with selectors from the caller's native scope, then compare the
    /// entire bounded encoding. Input bytes carry no trusted selectors or facts.
    pub fn verify_domain2_memory_packet(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        after: u64,
        through: u64,
        bytes: &[u8],
        cancel: &dyn Fn() -> bool,
    ) -> Result<Domain2MemoryPacket> {
        check(cancel)?;
        if bytes.len() > MAX_PACKET_BYTES {
            return Err(MemoryError::TooLarge);
        }
        let rebuilt =
            self.rebuild_domain2_memory_packet(request, selected, after, through, cancel)?;
        check(cancel)?;
        if bytes != rebuilt.bytes() {
            return Err(MemoryError::Integrity);
        }
        Ok(rebuilt)
    }
}
