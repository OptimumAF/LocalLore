use super::{
    discovered, frontier_jobs, frontier_travel::record_fact, PlayerGoal, PlayerGoalFamily,
};
use crate::contracts::{Ability, Actor, Effect, Error, Projection, Relationship, Seed};
use crate::engine::valid_id;
use std::borrow::Cow;

#[derive(Clone, Copy)]
enum WorkEvidence {
    Discovery(&'static str),
    Observation {
        location: &'static str,
        fact: &'static str,
    },
}

#[derive(Clone, Copy)]
struct Work {
    evidence: WorkEvidence,
    result: &'static str,
    fact: &'static str,
    proposition: &'static str,
    instruction: &'static str,
}

fn work(ability: &str) -> Option<Work> {
    Some(match ability {
        "steady" => Work {
            evidence: WorkEvidence::Discovery("tower-lens"),
            result: "secure-tower",
            fact: "tower-guide-rope",
            proposition: "A guide rope and a braced walkway now give the tower watch safe footing.",
            instruction: "secure the guide rope across the tower walk",
        },
        "beacon" => Work {
            evidence: WorkEvidence::Discovery("tower-lens"),
            result: "lit-beacon",
            fact: "tower-beacon-relit",
            proposition: "The tower beacon has been relit and is visible from the water.",
            instruction: "set the tower lens and relight the beacon",
        },
        "shore-signal" => Work {
            evidence: WorkEvidence::Discovery("shore-signals"),
            result: "secure-pier-passage",
            fact: "inner-channel-guided",
            proposition:
                "The ferry followed the shore signal through the inner channel to the pier.",
            instruction: "guide the ferry through the inner channel",
        },
        "soundings" => Work {
            evidence: WorkEvidence::Observation {
                location: frontier_jobs::ISLE,
                fact: frontier_jobs::LANDING.0,
            },
            result: "bellwake-mooring-cleared",
            fact: frontier_jobs::SAFE_MOORING,
            proposition: "The Bellwake landing has a sound mooring at the third stair, marked for the supply lighter.",
            instruction: "sound the landing and mark a safe mooring",
        },
        _ => return None,
    })
}

fn pair(target: &str) -> Option<(&str, &str)> {
    let (npc, ability) = target.split_once(':')?;
    (valid_id(npc) && valid_id(ability)).then_some((npc, ability))
}

fn holds(actor: &Actor, skill: &str) -> bool {
    actor.abilities.get(skill).is_some_and(|&rank| rank > 0)
}

struct Exchange<'a, 'target> {
    npc: &'target str,
    ability: &'target str,
    contact: &'a Actor,
    player: &'a Actor,
    definition: &'a Ability,
    work: Option<Work>,
    seed: &'a Seed,
    state: &'a Projection,
}

impl<'a, 'target> Exchange<'a, 'target> {
    fn new(seed: &'a Seed, state: &'a Projection, target: &'target str) -> Option<Self> {
        let (npc, ability) = pair(target)?;
        let contact = state.actors.get(npc).filter(|actor| actor.alive)?;
        if npc == seed.player {
            return None;
        }
        Some(Self {
            npc,
            ability,
            contact,
            player: state.actors.get(&seed.player).filter(|actor| actor.alive)?,
            definition: seed
                .abilities
                .get(ability)
                .or_else(|| state.world_abilities.get(ability))?,
            work: work(ability),
            seed,
            state,
        })
    }

    fn id(&self, step: &str) -> String {
        format!("skill-{step}:{}:{}", self.npc, self.ability)
    }

    fn source(&self, step: &str) -> Option<u64> {
        self.state.goal_evidence.get(&self.id(step)).copied()
    }

    fn work_id(&self) -> String {
        format!("skill-work:{}", self.ability)
    }

    fn at_worksite(&self) -> bool {
        let Some(work) = self.work else {
            return false;
        };
        let location = match work.evidence {
            WorkEvidence::Discovery(fact) => self
                .seed
                .facts
                .get(fact)
                .and_then(|fact| fact.discoverable_at.as_deref()),
            WorkEvidence::Observation { location, .. } => Some(location),
        };
        location == Some(self.contact.location.as_str())
    }

    fn ready_evidence(&self) -> bool {
        self.work.is_some_and(|work| match work.evidence {
            WorkEvidence::Discovery(fact) => discovered(self.state, &self.seed.player, fact),
            WorkEvidence::Observation { fact, .. } => self
                .state
                .world_facts
                .get(fact)
                .is_some_and(|fact| fact.known_by.contains(&self.seed.player)),
        })
    }

    fn work_done(&self) -> bool {
        self.state.goal_evidence.contains_key(&self.work_id())
            || self
                .work
                .is_some_and(|work| self.state.goal_evidence.contains_key(work.result))
            || match self.ability {
                "steady" => self.state.goal_evidence.contains_key(super::LASHED_TOWER),
                "beacon" => self.state.legacy_beacon_evidence.is_some(),
                "shore-signal" => self
                    .state
                    .legacy_rescue_evidence
                    .is_some_and(|(id, _)| id == "signaled-ferry"),
                _ => false,
            }
    }

    fn qualified(&self, actor: &Actor) -> bool {
        self.definition
            .prerequisite
            .as_ref()
            .is_none_or(|skill| holds(actor, skill))
    }

    fn can_show(&self) -> bool {
        holds(self.contact, self.ability) && self.qualified(self.contact)
    }

    fn established_skill(&self) -> bool {
        self.seed
            .actors
            .get(self.npc)
            .is_some_and(|actor| holds(actor, self.ability))
    }

    fn eligible_learner(&self) -> bool {
        !holds(self.contact, self.ability)
    }

    fn practiced_before(&self, after: u64) -> bool {
        let legacy = format!("teach-{}:{}", self.ability, self.npc);
        self.source("attempt")
            .or_else(|| self.state.goal_evidence.get(&legacy).copied())
            .or_else(|| {
                self.state.world_abilities.get(self.ability).and_then(|_| {
                    self.state
                        .progression_sources
                        .get(&format!("ability:{}:{}", self.npc, self.ability))
                        .copied()
                })
            })
            .is_some_and(|source| source <= after)
    }

    fn proof(&self) -> bool {
        let (fact, item) = match self.ability {
            "beacon" => ("beacon-mark", "potion"),
            "shore-signal" => ("shore-signals", "brass-key"),
            _ => return true,
        };
        discovered(self.state, &self.seed.player, fact)
            || self.state.item_transfers.get(item).is_some_and(|transfer| {
                transfer.from == self.seed.player && transfer.to == self.npc
            })
            || self.source("attempt").is_some()
    }

    fn refusal(&self, action: &str, after: u64) -> Option<&'static str> {
        Some(match action {
            "ask"
                if !self.can_show() && !holds(self.player, self.ability) && !self.at_worksite() =>
            {
                "teacher"
            }
            "agree" | "demonstrate" | "practice" if !self.can_show() => "teacher",
            "agree" | "practice" if !self.qualified(self.player) => "qualification",
            "agree" if holds(self.player, self.ability) => "player-knows",
            "agree" if !self.proof() => "proof",
            "demonstrate" if self.source("agree").is_none() => "agreement",
            "practice" if self.source("demonstrate").is_none() => "demonstration",
            "teach" | "attempt" if !holds(self.player, self.ability) => "player-skill",
            "teach" | "attempt" if !self.eligible_learner() => "already-known",
            "teach" if self.source("ask").is_none_or(|source| source > after) => "assent",
            "teach" | "attempt" if !self.qualified(self.contact) => "learner-qualification",
            "attempt" if self.source("teach").is_none_or(|source| source > after) => "prepared",
            "apply" if self.work.is_none() => "no-job",
            "apply" if !self.at_worksite() => "worksite",
            "apply" if self.work_done() => "work-done",
            "apply" if !self.ready_evidence() => "inspect",
            "apply"
                if !self.can_show()
                    || (!self.established_skill() && !self.practiced_before(after)) =>
            {
                "practice-first"
            }
            _ => return None,
        })
    }
}

pub(super) fn valid_target(
    seed: &Seed,
    state: &Projection,
    family: PlayerGoalFamily,
    target: &str,
) -> bool {
    let Some(exchange) = Exchange::new(seed, state, target) else {
        return false;
    };
    match family {
        PlayerGoalFamily::Learn => {
            exchange.can_show()
                && (!holds(exchange.player, exchange.ability)
                    || exchange.source("practice").is_some())
        }
        PlayerGoalFamily::Teach => {
            exchange.eligible_learner() || exchange.source("attempt").is_some()
        }
        PlayerGoalFamily::Work => {
            exchange.at_worksite() && (!exchange.work_done() || exchange.source("apply").is_some())
        }
        _ => false,
    }
}

pub(super) fn update_goal(state: &Projection, goal: &mut PlayerGoal, sequence: u64) {
    let Some(_) = pair(&goal.target) else {
        return;
    };
    let (steps, terminal): (&[&str], _) = match goal.family {
        PlayerGoalFamily::Learn => (&["ask", "agree", "demonstrate", "practice"], "practice"),
        PlayerGoalFamily::Teach => (&["ask", "teach", "attempt"], "attempt"),
        PlayerGoalFamily::Work => (&["ask", "teach", "attempt", "apply"], "apply"),
        _ => return,
    };
    let mut new_steps = Vec::new();
    for step in steps {
        let id = format!("skill-{step}:{}", goal.target);
        if let Some(&source) = state.goal_evidence.get(&id).filter(|_| !goal.has(&id)) {
            new_steps.push((source, id, *step == terminal));
        }
    }
    new_steps.sort_unstable();
    for (source, id, complete) in new_steps {
        goal.record(&id, source, sequence, complete);
    }
}

pub(super) fn interaction(
    seed: &Seed,
    state: &mut Projection,
    id: &str,
    sequence: u64,
    after: u64,
) -> Option<Result<(Effect, Option<String>), Error>> {
    let (action, target) = id.strip_prefix("skill-")?.split_once(':')?;
    Some((|| {
        if !matches!(
            action,
            "ask" | "agree" | "demonstrate" | "practice" | "teach" | "attempt" | "assist" | "apply"
        ) {
            return Err(Error::UnknownReference);
        }
        let exchange = Exchange::new(seed, state, target).ok_or(Error::UnknownReference)?;
        if exchange.player.location != exchange.contact.location {
            return Err(Error::Location);
        }
        if action == "assist" {
            if target != "sable:steady" {
                return Err(Error::UnknownReference);
            }
            if exchange.contact.location != "tower" {
                return Err(Error::Location);
            }
            if !state.claims.last().is_some_and(|claim| {
                claim.source > after
                    && claim.source.checked_add(1) == Some(sequence)
                    && claim.speaker == seed.player
                    && claim.audience.len() == 1
                    && claim.audience.contains(exchange.npc)
            }) {
                return Err(Error::Agency);
            }
        } else if exchange.source(action).is_some() {
            return Err(Error::Rule);
        }
        let npc = exchange.npc;
        let ability = exchange.ability;
        let work = exchange.work;
        let work_id = exchange.work_id();
        let phase = if action == "assist" {
            "attempt"
        } else {
            action
        };
        let refusal = exchange.refusal(phase, after);
        let outcome = if let Some(reason) = refusal {
            let prefix = exchange.id("defer");
            let outcome = format!("{prefix}:{reason}");
            state.goal_evidence.insert(prefix, sequence);
            outcome
        } else {
            match action {
                "practice" => record_skill(state, &seed.player, ability, sequence),
                "attempt" => {
                    record_skill(state, npc, ability, sequence);
                    credit_instruction(state, npc, &seed.player, sequence);
                }
                "apply" => {
                    let work = work.ok_or(Error::UnknownReference)?;
                    state.goal_evidence.insert(work_id, sequence);
                    state.goal_evidence.insert(work.result.into(), sequence);
                    record_fact(
                        state,
                        work.fact,
                        work.proposition,
                        [seed.player.as_str(), npc],
                        sequence,
                    );
                    if ability == "shore-signal" {
                        super::supply_ferry_line(state, sequence);
                    }
                }
                _ => {}
            }
            id.into()
        };
        if action == "assist" && refusal.is_none() {
            state
                .goal_evidence
                .entry(outcome.clone())
                .or_insert(sequence);
        } else {
            state.goal_evidence.insert(outcome.clone(), sequence);
        }
        if refusal.is_none() {
            if let Some(mut goal) = super::active(state).cloned() {
                update_goal(state, &mut goal, sequence);
                state.goal = Some(goal);
            }
        }
        Ok((Effect::GoalInteracted { id: outcome }, Some(npc.into())))
    })())
}

fn record_skill(state: &mut Projection, actor: &str, skill: &str, sequence: u64) {
    if let Some(actor_state) = state.actors.get_mut(actor) {
        if !holds(actor_state, skill) {
            actor_state.abilities.insert(skill.into(), 1);
            state
                .progression_sources
                .insert(format!("ability:{actor}:{skill}"), sequence);
        }
    }
}

fn credit_instruction(state: &mut Projection, learner: &str, teacher: &str, sequence: u64) {
    if let Some(edge) = state
        .relationships
        .iter_mut()
        .find(|edge| edge.from == learner && edge.to == teacher)
    {
        if edge.respect == 100 {
            return;
        }
        edge.respect = edge.respect.saturating_add(1).min(100);
    } else {
        state.relationships.push(Relationship {
            from: learner.into(),
            to: teacher.into(),
            respect: 1,
            trust: 0,
            obligation: 0,
        });
    }
    state.progression_sources.insert(
        format!("relationship:{learner}:{teacher}:respect"),
        sequence,
    );
}

fn skill_name(skill: &str) -> Cow<'_, str> {
    match skill {
        "beacon" => "the beacon technique".into(),
        "shore-signal" => "the shore signal".into(),
        "steady" => "steady footing".into(),
        _ if skill.contains(['-', '_']) => skill.replace(['-', '_'], " ").into(),
        _ => skill.into(),
    }
}

pub(super) fn choices(seed: &Seed, state: &Projection) -> Vec<(String, String)> {
    if !super::supports(seed) {
        return Vec::new();
    }
    let mut choices = Vec::new();
    let skills = seed.abilities.keys().chain(
        state
            .world_abilities
            .keys()
            .filter(|skill| !seed.abilities.contains_key(*skill)),
    );
    for npc in state.actors.keys() {
        for skill in skills.clone() {
            let target = format!("{npc}:{skill}");
            let Some(contact) = Exchange::new(seed, state, &target) else {
                continue;
            };
            if contact.player.location != contact.contact.location {
                continue;
            }
            let name = &contact.contact.name;
            let skill_name = skill_name(skill);
            let knows = holds(contact.player, skill);
            let can_teach = contact.eligible_learner();
            let interested = super::active(state).is_some_and(|goal| goal.target == target);
            let studying = contact.can_show() && !knows;
            let teaching = knows && can_teach;
            let agreed = contact.source("agree").is_some();
            let demonstrated = contact.source("demonstrate").is_some();
            let prepared = contact.source("teach").is_some();
            let add = |choices: &mut Vec<_>, step, label| {
                if contact.source(step).is_none() {
                    choices.push((contact.id(step), label));
                }
            };
            if contact.can_show() || teaching || contact.at_worksite() {
                add(
                    &mut choices,
                    "ask",
                    format!("Ask {name} about {skill_name}"),
                );
            }
            if studying {
                add(
                    &mut choices,
                    "agree",
                    format!("Ask {name} to arrange a lesson in {skill_name}"),
                );
            }
            if agreed {
                add(
                    &mut choices,
                    "demonstrate",
                    format!("Ask {name} to demonstrate {skill_name}"),
                );
            }
            if demonstrated {
                add(
                    &mut choices,
                    "practice",
                    format!("Practice {skill_name} with {name}"),
                );
            }
            if teaching && contact.source("ask").is_some() {
                add(
                    &mut choices,
                    "teach",
                    format!("Show {name} how to use {skill_name}"),
                );
            }
            if can_teach && prepared {
                add(
                    &mut choices,
                    "attempt",
                    format!("Invite {name} to try {skill_name}"),
                );
            }
            if let Some(work) = contact.work {
                if contact.at_worksite()
                    && !contact.work_done()
                    && (contact.can_show() || prepared || interested)
                {
                    add(
                        &mut choices,
                        "apply",
                        format!("Ask {name} to {}", work.instruction),
                    );
                }
            }
        }
    }
    choices
}

pub(super) fn narration(id: &str) -> Option<String> {
    let (action, target) = id.strip_prefix("skill-")?.split_once(':')?;
    let (target, reason) = if action == "defer" {
        let (target, reason) = target.rsplit_once(':')?;
        (target, Some(reason))
    } else {
        (target, None)
    };
    let (npc, ability) = pair(target)?;
    let name = match npc {
        "mira" => "Mira",
        "oren" => "Oren",
        "sable" => "Sable",
        "nell" => "Nell",
        _ => npc,
    };
    let skill = skill_name(ability);
    Some(match (action, reason) {
        ("ask", _) if target == "mira:steady" => {
            "Mira says steady footing could help secure the tower's loose walk. She sends you to Sable at the tower.".into()
        }
        ("ask", _) if target == "sable:steady" => {
            "Sable says the loose walk makes carrying a lamp across the tower difficult. They ask you to show them how to keep their footing.".into()
        }
        ("ask", _) if target == "nell:soundings" => {
            "Nell points to the loose stones below the Bellwake steps. She asks you to show her how to read a sounding line before the supply lighter comes in.".into()
        }
        ("ask", _) if ability == "shore-signal" => format!(
            "{name} describes the two low flashes that turn the ferry toward the inner channel."
        ),
        ("ask", _) if ability == "beacon" => format!(
            "{name} talks through the keeper's marks and the jammed tower lens."
        ),
        ("ask", _) => format!("{name} talks with you about where {skill} could help and offers to work through it with you."),
        ("agree", _) => format!("{name} agrees to teach you {skill}."),
        ("demonstrate", _) if ability == "beacon" => format!(
            "{name} shows you how the repair marks line up with the three lens notches."
        ),
        ("demonstrate", _) if ability == "shore-signal" => format!(
            "{name} demonstrates the two low flashes, leaving a clear pause between them."
        ),
        ("demonstrate", _) if ability == "steady" => format!("{name} shows you how to plant your feet before shifting your weight."),
        ("demonstrate", _) if ability == "soundings" => format!("{name} lowers the sounding line and shows you how to read the depth from its wet marks."),
        ("demonstrate", _) if ability == "cartography" => format!("{name} shows you how to plot a shoreline using bearings and depth marks."),
        ("demonstrate", _) => format!("{name} walks you through the steps of {skill}."),
        ("practice", _) => format!("You practice {skill} with {name} and can now use it yourself."),
        ("teach", _) => format!("You demonstrate {skill} to {name} and set up a guided attempt."),
        ("assist", _) if target == "sable:steady" => {
            "You press the loose board still as Sable tries the step again. She takes her weight over the seam and returns to the rail. She looks down at your hand. ‘Let me try it with the board loose this time.’".into()
        }
        ("attempt", _) if ability == "steady" => format!(
            "{name} plants both feet, shifts weight slowly, and holds steady under your guidance."
        ),
        ("attempt", _) => format!("{name} tries {skill} under your guidance and gets it right."),
        ("apply", _) if ability == "steady" => format!(
            "{name} carries the spare lamp across the loose tower walk and secures a guide rope. The next watch can cross safely."
        ),
        ("apply", _) if ability == "beacon" => format!(
            "{name} sets the lens and relights the tower beacon. Its beam reaches the water again."
        ),
        ("apply", _) if ability == "soundings" => format!(
            "{name} checks the depths off the landing and marks a safe mooring at the third stair. The incoming supply lighter can tie up clear of the loose stones."
        ),
        ("apply", _) if ability == "shore-signal" => format!(
            "{name} gives two low flashes from the pier. The ferry takes the inner channel and reaches the landing safely."
        ),
        ("defer", Some("proof")) if ability == "beacon" => format!(
            "{name} asks you to bring the dry well's repair mark or help with the potion before setting up a beacon lesson."
        ),
        ("defer", Some("proof")) => format!(
            "{name} asks you to check the shore signals on the pier or return the brass key before setting up a lesson."
        ),
        ("defer", Some("teacher")) => format!("{name} says they cannot demonstrate {skill}. Find someone who can use it."),
        ("defer", Some("player-knows")) => format!("You already know {skill}. Ask {name} where it could help."),
        ("defer", Some("assent")) => format!("Ask {name} where {skill} would help before offering to teach it."),
        ("defer", Some("agreement")) => format!("Ask {name} to agree to a lesson first."),
        ("defer", Some("demonstration")) => format!("Ask {name} to show you {skill} before you practice."),
        ("defer", Some("qualification")) if ability == "beacon" => "Practice steady footing first so you can handle the beacon technique.".into(),
        ("defer", Some("qualification")) => format!("Learn the prerequisite skill before trying {skill}."),
        ("defer", Some("learner-qualification")) if ability == "beacon" => format!("{name} needs to learn steady footing before working the beacon."),
        ("defer", Some("learner-qualification")) => format!("{name} needs the prerequisite skill before trying {skill}."),
        ("defer", Some("player-skill")) => format!("Learn {skill} before trying to teach it to {name}."),
        ("defer", Some("prepared")) => format!("Show {name} {skill} before inviting them to make their own attempt on a later turn."),
        ("defer", Some("practice-first")) => format!("{name} needs a successful rehearsal before taking on this work independently."),
        ("defer", Some("no-job")) => format!("There is no independent job here for {skill}. You can still practice it in a lesson."),
        ("defer", Some("worksite")) => format!("{name} needs to be at the worksite to {}.", work(ability)?.instruction),
        ("defer", Some("inspect")) if ability == "soundings" => "Inspect the Bellwake landing so you can point out the loose stones and brief the person sounding the mooring.".into(),
        ("defer", Some("inspect")) if ability == "shore-signal" => "Inspect the shore signals at the pier so you can brief the person helping with the ferry.".into(),
        ("defer", Some("inspect")) => "Inspect the tower lens first to establish what the tower needs.".into(),
        ("defer", Some("work-done")) => "That work is already complete.".into(),
        ("defer", Some("already-known")) if work(ability).is_some() => format!("{name} already knows {skill}. You could ask them to put it to use."),
        ("defer", Some("already-known")) => format!("{name} already knows {skill}."),
        _ => return None,
    })
}
