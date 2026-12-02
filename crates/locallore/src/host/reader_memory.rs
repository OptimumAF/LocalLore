// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Reader display evidence from canonical progression and shared observations.

use crate::engine::{CharacterContext, Engine};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub(super) struct ReaderMemory<'a> {
    actors: BTreeMap<&'a str, ActorMemory<'a>>,
    inventory: BTreeMap<&'a str, u64>,
    relationships: Vec<RelationshipChange<'a>>,
}

#[derive(Serialize)]
struct ActorMemory<'a> {
    facts: Vec<FactEvidence<'a>>,
    skills: BTreeMap<&'a str, SkillEvidence>,
}

#[derive(Serialize)]
struct FactEvidence<'a> {
    id: &'a str,
    text: &'a str,
    sequence: u64,
}

#[derive(Serialize)]
struct SkillEvidence {
    rank: u16,
    sequence: u64,
}

#[derive(Serialize)]
struct RelationshipChange<'a> {
    from: &'a str,
    to: &'a str,
    dimension: &'static str,
    value: i16,
    sequence: u64,
}

pub(super) fn project<'a>(engine: &'a Engine, player: &CharacterContext) -> ReaderMemory<'a> {
    let state = engine.state();
    let observer = player.observer.as_str();
    // CharacterContext already enforces the selected story, branch ancestry,
    // revision, and player observer. The source must also name the other witness.
    let visible: BTreeMap<_, _> = player
        .observations
        .iter()
        .map(|event| (event.sequence(), event.witnesses()))
        .collect();
    let source = |field: String, witness: &str| {
        let sequence = *state.progression_sources.get(&field)?;
        visible
            .get(&sequence)?
            .contains(witness)
            .then_some(sequence)
    };

    let actors = state
        .actors
        .iter()
        .filter_map(|(id, actor)| {
            let facts = state
                .world_facts
                .iter()
                .filter(|(fact, record)| {
                    id != observer
                        && record.known_by.contains(id)
                        && player.facts.get(*fact) == Some(&record.proposition)
                })
                .filter_map(|(fact, record)| {
                    let sequence = source(format!("fact:{fact}:{id}"), id)?;
                    Some(FactEvidence {
                        id: fact,
                        text: &record.proposition,
                        sequence,
                    })
                })
                .collect();
            let skills = actor
                .abilities
                .iter()
                .filter_map(|(ability, &rank)| {
                    let sequence = source(format!("ability:{id}:{ability}"), id)?;
                    Some((ability.as_str(), SkillEvidence { rank, sequence }))
                })
                .collect();
            let memory = ActorMemory { facts, skills };
            (!memory.facts.is_empty() || !memory.skills.is_empty()).then_some((id.as_str(), memory))
        })
        .collect();

    let inventory = state
        .items
        .iter()
        .filter(|(_, item)| item.owner == observer)
        .filter_map(|(id, _)| Some((id.as_str(), source(format!("item:{id}"), observer)?)))
        .collect();

    let mut relationships = Vec::new();
    for edge in &state.relationships {
        let other = if edge.from == observer {
            &edge.to
        } else if edge.to == observer {
            &edge.from
        } else {
            continue;
        };
        for (dimension, value) in [
            ("respect", edge.respect),
            ("trust", edge.trust),
            ("obligation", edge.obligation),
        ] {
            if let Some(sequence) = source(
                format!("relationship:{}:{}:{dimension}", edge.from, edge.to),
                other,
            ) {
                relationships.push(RelationshipChange {
                    from: &edge.from,
                    to: &edge.to,
                    dimension,
                    value,
                    sequence,
                });
            }
        }
    }

    ReaderMemory {
        actors,
        inventory,
        relationships,
    }
}
