// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! An explicit chapter is one bounded interval of complete records, not a
//! durable marker. Rebuild it for the selected head before using it again.
use super::{check, MemoryError, MemoryJobRequest, Result};
use crate::Store;
use locallore::{
    author_correction::{ActorEventV2, EventRef},
    contracts::{Effect, Scope},
    engine::{AcceptedHistoryBasis, Engine},
    memory_coverage::{encode_memory_packet, CoverageError},
};
use serde::Serialize;

/// Only selected details of an eligible event. In particular a report or a
/// belief is not a discovery, and hearing about discovery grants no fact text.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChapterMoment {
    Transfer {
        quantity: u16,
        item: String,
        from: String,
        to: String,
    },
    Consumption {
        actor: String,
        item: String,
    },
    AbilityUse {
        cost: u16,
        actor: String,
        ability: String,
    },
    Learning {
        rank: u16,
        actor: String,
        ability: String,
    },
    Arrival {
        actor: String,
        to: String,
    },
    Statement {
        speaker: String,
        text: String,
    },
    Dialogue,
    Belief {
        believer: String,
        proposition: String,
    },
    Discovery {
        actor: String,
        proposition: Option<String>,
    },
    Promise {
        id: String,
        deadline: u64,
        return_item: Option<String>,
        from: String,
        to: String,
        terms: String,
    },
    Fulfillment {
        id: String,
    },
    TimePassed,
    GoalChange {
        text: String,
    },
    GoalInteraction {
        id: String,
    },
}

impl ChapterMoment {
    fn extract(observation: &ActorEventV2) -> Self {
        match observation.event.outcome() {
            Effect::Given {
                item,
                from,
                to,
                quantity,
            } => Self::Transfer {
                quantity: *quantity,
                item: item.clone(),
                from: from.clone(),
                to: to.clone(),
            },
            Effect::Consumed { actor, item, .. } => Self::Consumption {
                actor: actor.clone(),
                item: item.clone(),
            },
            Effect::AbilityUsed {
                actor,
                ability,
                cost,
            } => Self::AbilityUse {
                cost: *cost,
                actor: actor.clone(),
                ability: ability.clone(),
            },
            Effect::Learned {
                actor,
                ability,
                rank,
            } => Self::Learning {
                rank: *rank,
                actor: actor.clone(),
                ability: ability.clone(),
            },
            Effect::Moved { actor, to, .. } => Self::Arrival {
                actor: actor.clone(),
                to: to.clone(),
            },
            Effect::Said(claim) => Self::Statement {
                speaker: claim.speaker.clone(),
                text: claim.text.clone(),
            },
            Effect::CreatorDialogue(_) => Self::Dialogue,
            Effect::Believed(belief) => Self::Belief {
                believer: belief.believer.clone(),
                proposition: belief.proposition.clone(),
            },
            Effect::Discovered { actor, .. } => Self::Discovery {
                actor: actor.clone(),
                proposition: observation
                    .discovery
                    .as_ref()
                    .map(|d| d.proposition.clone()),
            },
            Effect::Promised { commitment, id } => Self::Promise {
                id: id.clone(),
                deadline: commitment.deadline,
                return_item: commitment.return_item.clone(),
                from: commitment.from.clone(),
                to: commitment.to.clone(),
                terms: commitment.terms.clone(),
            },
            Effect::PromiseCompleted { id, .. } => Self::Fulfillment { id: id.clone() },
            Effect::TimeAdvanced { .. } => Self::TimePassed,
            Effect::GoalChanged { goal, .. } => Self::GoalChange {
                text: goal.text.clone(),
            },
            Effect::GoalInteracted { id } => Self::GoalInteraction { id: id.clone() },
        }
    }
}

/// Consecutive identical highlights share one entry, retaining every citation.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ChapterEntry {
    pub moment: ChapterMoment,
    pub sources: Vec<EventRef>,
}

/// Native read result only. The opaque history basis is never summary content.
#[derive(Debug, PartialEq, Eq)]
pub struct Domain2Chapter {
    scope: Scope,
    observer: String,
    selected_head: u64,
    range: (u64, u64),
    basis: AcceptedHistoryBasis,
    entries: Vec<ChapterEntry>,
}

impl Domain2Chapter {
    pub const METHOD: &'static str = "deterministic-actor-chapter-extractive-v1";

    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    pub fn observer(&self) -> &str {
        &self.observer
    }

    pub fn selected_head(&self) -> u64 {
        self.selected_head
    }

    pub fn range(&self) -> (u64, u64) {
        self.range
    }

    pub fn basis(&self) -> &AcceptedHistoryBasis {
        &self.basis
    }

    pub fn entries(&self) -> &[ChapterEntry] {
        &self.entries
    }
}

impl Store {
    /// Read (after, through] directly from actor-visible accepted events. Never
    /// truncate a range or treat an empty observation list as missing history.
    pub fn rebuild_domain2_chapter(
        &mut self,
        request: &MemoryJobRequest,
        selected: &Engine,
        after: u64,
        through: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Domain2Chapter> {
        let source =
            self.rebuild_domain2_memory_source(request, selected, after, through, cancel)?;
        let mut entries: Vec<ChapterEntry> = Vec::new();
        for observation in source.observations() {
            check(cancel)?;
            let moment = ChapterMoment::extract(observation);
            let citation = EventRef {
                original_scope: observation.event.scope().clone(),
                sequence: observation.event.sequence(),
            };
            if let Some(last) = entries.last_mut().filter(|last| last.moment == moment) {
                last.sources.push(citation);
            } else {
                entries.push(ChapterEntry {
                    moment,
                    sources: vec![citation],
                });
            }
        }
        encode_memory_packet(&entries).map_err(|error| match error {
            CoverageError::Budget => MemoryError::TooLarge,
            _ => MemoryError::Integrity,
        })?;
        check(cancel)?;
        Ok(Domain2Chapter {
            scope: request.scope.clone(),
            observer: source.observer().into(),
            selected_head: request.expected_head,
            range: source.range(),
            basis: source.basis().clone(),
            entries,
        })
    }
}
