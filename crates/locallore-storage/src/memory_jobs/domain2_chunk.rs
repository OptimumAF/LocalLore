// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Deterministic, native-only planning for one complete Domain2 packet.
use super::{
    check, domain2_source::boundary, Domain2MemoryPacket, MemoryError, MemoryJobRequest, Result,
};
use crate::Store;
use locallore::{
    author_correction::CanonicalRecord,
    engine::Engine,
    memory_coverage::{MAX_PACKET_BYTES, MAX_RECEIPTS},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain2MemoryClosure {
    Head,
    RecordLimit { next_through: u64 },
    Budget { next_through: u64 },
}

#[derive(Clone, Copy)]
pub struct Domain2MemoryChunkClaim<'a> {
    pub bytes: &'a [u8],
    pub closure: Domain2MemoryClosure,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Domain2MemoryChunk {
    packet: Domain2MemoryPacket,
    closure: Domain2MemoryClosure,
}

impl Domain2MemoryChunk {
    pub fn packet(&self) -> &Domain2MemoryPacket {
        &self.packet
    }

    pub(super) fn verify_claim(self, claim: &Domain2MemoryChunkClaim<'_>) -> Result<Self> {
        if self.closure != claim.closure || self.packet.bytes() != claim.bytes {
            return Err(MemoryError::Integrity);
        }
        Ok(self)
    }

    pub fn claim(&self) -> Domain2MemoryChunkClaim<'_> {
        Domain2MemoryChunkClaim {
            bytes: self.packet.bytes(),
            closure: self.closure,
        }
    }
}

impl Store {
    /// Plan the largest complete range starting after this cursor. Only the
    /// actual currently selected head can establish where this chunk closes.
    pub fn plan_next_domain2_memory_packet(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        after: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Option<Domain2MemoryChunk>> {
        let engine = self.selected_domain2_memory_engine(request, selected, cancel)?;
        plan(&engine, request, after, engine.canonical_records(), cancel)
    }

    /// Verify both the claimed bytes and lookahead against the selected head.
    /// The claim supplies no authority or selectors for the source query.
    pub fn verify_next_domain2_memory_packet(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        after: u64,
        claim: Domain2MemoryChunkClaim<'_>,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Domain2MemoryChunk> {
        check(cancel)?;
        if claim.bytes.len() > MAX_PACKET_BYTES {
            return Err(MemoryError::TooLarge);
        }
        self.plan_next_domain2_memory_packet(request, selected, after, cancel)?
            .ok_or(MemoryError::Integrity)?
            .verify_claim(&claim)
    }
}

pub(super) fn plan(
    engine: &Engine,
    request: &MemoryJobRequest,
    after: u64,
    records: &[CanonicalRecord],
    cancel: &dyn Fn() -> bool,
) -> Result<Option<Domain2MemoryChunk>> {
    let start = boundary(records, after)?;
    check(cancel)?;
    if start == records.len() {
        return Ok(None);
    }
    let limit = records.len().min(start + MAX_RECEIPTS);
    let mut low = start;
    let mut high = limit;
    let mut fitting = None;

    // At a fixed source head these limits are monotonic: a subsequent
    // complete record adds observations and never shortens the envelope.
    while low < high {
        let end = low + (high - low).div_ceil(2);
        let through = records[end - 1].last_revision();
        match Domain2MemoryPacket::from_engine(engine, request, after, through, cancel) {
            Ok(packet) => {
                low = end;
                fitting = Some(packet);
            }
            Err(MemoryError::TooLarge) => high = end - 1,
            Err(error) => return Err(error),
        }
    }

    let packet = fitting.ok_or(MemoryError::TooLarge)?;
    let closure = match records.get(low).map(CanonicalRecord::last_revision) {
        None => Domain2MemoryClosure::Head,
        Some(next_through) if low == limit => Domain2MemoryClosure::RecordLimit { next_through },
        Some(next_through) => Domain2MemoryClosure::Budget { next_through },
    };
    check(cancel)?;
    Ok(Some(Domain2MemoryChunk { packet, closure }))
}
