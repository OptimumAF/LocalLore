// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Read-only admission for a completed player observation prefix.

use super::*;
use crate::{author_correction::ActorEventV2, engine::AcceptedHistoryBasis};

pub const ACTOR_METHOD: &str = "deterministic-actor-observation-extractive-v3";

#[derive(Serialize)]
struct Envelope<'a> {
    version: u16,
    method: &'static str,
    scope: &'a Scope,
    observer: &'a str,
    from_exclusive: u64,
    through_revision: u64,
    record_count: usize,
    prefix_sha256: &'a str,
    observations: &'a [ActorEventV2],
}

/// Shared canonical encoding for the existing actor job format. Encoding
/// itself conveys no observation authority.
pub fn encode_actor_observation_packet(
    scope: &Scope,
    observer: &str,
    range: (u64, u64),
    record_count: usize,
    prefix_sha256: &str,
    observations: &[ActorEventV2],
) -> Result<Vec<u8>> {
    encode_memory_packet(&Envelope {
        version: ACTOR_OBSERVATION_SUMMARY_VERSION,
        method: ACTOR_METHOD,
        scope,
        observer,
        from_exclusive: range.0,
        through_revision: range.1,
        record_count,
        prefix_sha256,
        observations,
    })
}

#[derive(Deserialize)]
struct Header {
    from_exclusive: u64,
    through_revision: u64,
}

pub(crate) struct ActorObservationPacket {
    pub(crate) range: (u64, u64),
    pub(crate) observations: Vec<ActorEventV2>,
}

/// A native, non-serializable result rebuilt against the same selected
/// player and complete canonical records before it can inform a prompt.
pub struct VerifiedActorCoverage {
    observer: String,
    basis: AcceptedHistoryBasis,
    pub(crate) packets: Vec<ActorObservationPacket>,
    pub(crate) through: u64,
}

impl VerifiedActorCoverage {
    pub(crate) fn matches(&self, engine: &Engine, request: &CoverageRequest) -> Result<bool> {
        if engine.scope() != &request.scope
            || engine.revision() != request.expected_head
            || request.observer != engine.seed().player
            || self.observer != request.observer
        {
            return Ok(false);
        }
        Ok(engine
            .accepted_history_basis()
            .map_err(|_| CoverageError::Source)?
            == self.basis)
    }
}

fn boundary(engine: &Engine, revision: u64) -> Option<usize> {
    if revision == 0 {
        return Some(0);
    }
    engine
        .canonical_records()
        .binary_search_by_key(&revision, |record| record.last_revision())
        .ok()
        .map(|index| index + 1)
}

/// Verify an exact, gap-free completed prefix. Newer events remain raw.
/// Rebuild observations instead of deserializing a caller's accepted events.
pub fn verify_player_actor_coverage(
    engine: &Engine,
    request: &CoverageRequest,
    through: u64,
    bytes: &[Vec<u8>],
    cancel: &dyn Fn() -> bool,
) -> Result<CoverageRead> {
    check(cancel)?;
    use FallbackReason as F;
    if engine.domain_version() != 2 {
        return Ok(CoverageRead::RawFallback(F::Unsupported));
    }
    if engine.scope() != &request.scope
        || engine.revision() != request.expected_head
        || request.observer != engine.seed().player
        || through > engine.revision()
    {
        return Ok(CoverageRead::RawFallback(F::Binding));
    }
    if through == 0 || bytes.is_empty() {
        return Ok(CoverageRead::RawFallback(F::Missing));
    }
    if bytes.len() > MAX_PACKETS {
        return Ok(CoverageRead::RawFallback(F::Budget));
    }
    let mut packets = Vec::with_capacity(bytes.len());
    let mut cursor = 0;
    let mut records_before = 0;
    for encoded in bytes {
        check(cancel)?;
        if encoded.len() > MAX_PACKET_BYTES {
            return Ok(CoverageRead::RawFallback(F::Budget));
        }
        let Ok(header) = serde_json::from_slice::<Header>(encoded) else {
            return Ok(CoverageRead::RawFallback(F::Malformed));
        };
        if header.from_exclusive != cursor || header.through_revision <= cursor {
            return Ok(CoverageRead::RawFallback(F::Gap));
        }
        let end = header.through_revision;
        if end > through {
            return Ok(CoverageRead::RawFallback(F::Binding));
        }
        let Some(records_after) = boundary(engine, end) else {
            return Ok(CoverageRead::RawFallback(F::UnprovableClosure));
        };
        let count = records_after - records_before;
        if count > MAX_RECEIPTS {
            return Ok(CoverageRead::RawFallback(F::Budget));
        }
        let mut observations = Vec::new();
        let mut source_bytes = 0;
        let mut over_budget = false;
        engine
            .visit_actor_observations_v2(
                &request.observer,
                &request.scope,
                request.expected_head,
                cursor,
                end,
                &|| check(cancel).is_err(),
                &mut |observation| {
                    source_bytes += serde_json::to_vec(observation)
                        .map_or(MAX_SOURCE_BYTES + 1, |encoded| encoded.len());
                    if source_bytes > MAX_SOURCE_BYTES || observations.len() == MAX_EVENTS {
                        over_budget = true;
                        return false;
                    }
                    observations.push(observation.clone());
                    true
                },
            )
            .map_err(|error| match error {
                Error::Cancelled => CoverageError::Cancelled,
                _ => CoverageError::Source,
            })?;
        if over_budget {
            return Ok(CoverageRead::RawFallback(F::Budget));
        }
        let prefix = engine
            .accepted_history_basis_at(end)
            .map_err(|_| CoverageError::Source)?;
        let candidate = encode_actor_observation_packet(
            &request.scope,
            &request.observer,
            (cursor, end),
            count,
            &prefix.domain2_memory_packet_binding(),
            &observations,
        );
        if !candidate.is_ok_and(|rebuilt| rebuilt == *encoded) {
            return Ok(CoverageRead::RawFallback(F::SourceMismatch));
        }
        packets.push(ActorObservationPacket {
            range: (cursor, end),
            observations,
        });
        records_before = records_after;
        cursor = end;
    }
    if cursor != through {
        return Ok(CoverageRead::RawFallback(F::Gap));
    }
    let basis = engine
        .accepted_history_basis()
        .map_err(|_| CoverageError::Source)?;
    check(cancel)?;
    Ok(CoverageRead::VerifiedActor(VerifiedActorCoverage {
        observer: request.observer.clone(),
        basis,
        packets,
        through,
    }))
}
