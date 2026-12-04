// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Bounded, ordered proof of a verified native Domain2 prefix.
use super::{
    check, domain2_chunk::plan, domain2_source::boundary, Domain2MemoryChunk,
    Domain2MemoryChunkClaim, Domain2MemoryClosure, MemoryError, MemoryJobRequest, Result,
};
use crate::Store;
use locallore::{
    engine::Engine,
    memory_coverage::{MAX_PACKETS, MAX_PACKET_BYTES},
};

pub struct Domain2MemoryPrefixClaim<'a> {
    pub through_revision: u64,
    pub chunks: &'a [Domain2MemoryChunkClaim<'a>],
}

/// A rebuilt gap-free range starting at revision zero. It covers only
/// `covered_through`. This is deliberately separate from legacy Play coverage.
#[derive(Debug, PartialEq, Eq)]
pub struct VerifiedDomain2MemoryPrefix {
    chunks: Vec<Domain2MemoryChunk>,
    covered_through: u64,
    selected_head: u64,
}

impl VerifiedDomain2MemoryPrefix {
    pub fn chunks(&self) -> &[Domain2MemoryChunk] {
        &self.chunks
    }

    pub fn covered_through(&self) -> u64 {
        self.covered_through
    }

    pub fn selected_head(&self) -> u64 {
        self.selected_head
    }
}

impl Store {
    /// Verify a nonempty ordered prefix from actual accepted SQLite history.
    /// An older terminal Head can cover its exact past boundary. In that case
    /// newer revisions are outside the result and need an independent raw read.
    pub fn verify_domain2_memory_prefix(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        claim: Domain2MemoryPrefixClaim<'_>,
        cancel: &dyn Fn() -> bool,
    ) -> Result<VerifiedDomain2MemoryPrefix> {
        check(cancel)?;
        if claim.chunks.is_empty() || claim.through_revision == 0 {
            return Err(MemoryError::InvalidInput);
        }
        if claim.chunks.len() > MAX_PACKETS
            || claim
                .chunks
                .iter()
                .any(|chunk| chunk.bytes.len() > MAX_PACKET_BYTES)
        {
            return Err(MemoryError::TooLarge);
        }
        let engine = self.selected_domain2_memory_engine(request, selected, cancel)?;
        let records = engine.canonical_records();
        let end = boundary(records, claim.through_revision)?;
        let mut through = 0;
        let mut chunks = Vec::with_capacity(claim.chunks.len());

        for (index, chunk) in claim.chunks.iter().enumerate() {
            let terminal = chunk.closure == Domain2MemoryClosure::Head;
            if terminal && index + 1 != claim.chunks.len() {
                return Err(MemoryError::Integrity);
            }
            let planning_records = if terminal { &records[..end] } else { records };
            let actual = plan(&engine, request, through, planning_records, cancel)?
                .ok_or(MemoryError::Integrity)?
                .verify_claim(chunk)?;
            through = actual.packet().source().range().1;
            if through > claim.through_revision {
                return Err(MemoryError::Integrity);
            }
            chunks.push(actual);
        }

        check(cancel)?;
        if through != claim.through_revision {
            return Err(MemoryError::Integrity);
        }
        Ok(VerifiedDomain2MemoryPrefix {
            chunks,
            covered_through: through,
            selected_head: engine.revision(),
        })
    }
}
