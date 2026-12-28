// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! A Library card for the accepted head. Only whole player-visible receipts qualify as sources.
use crate::{
    contracts::{AcceptedEvent, Effect, Error, Scope},
    engine::{
        creator_timed_arrival::is_witnessed_arrival, CreatorAgreementStatus, CreatorGameplayEffect,
        CreatorGameplayKind, CreatorGoalStatus, CreatorInputKind, Engine, WorkDivisionView,
    },
    player_presentation_v2::player_visible_receipts,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct EpisodeRecap {
    pub scope: Scope,
    pub revision: u64,
    pub location: String,
    pub speaker: Option<String>,
    pub goal: Option<String>,
    pub completed: bool,
    pub waiting: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_change: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_business: Vec<String>,
    pub lead: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead_speaker: Option<String>,
    pub lead_source: Option<u64>,
}

/// The selected branch's earned ending, if its source is a complete player-visible turn.
pub fn earned_ending_id(engine: &Engine) -> Result<Option<&str>, Error> {
    let Some(ending) = engine
        .state()
        .creator
        .as_ref()
        .and_then(|creator| creator.ending.as_ref())
    else {
        return Ok(None);
    };
    let visible = player_visible_receipts(engine)?.into_iter().any(|receipt| {
        receipt.events().iter().any(|event| {
            event.sequence() == ending.source
                && matches!(event.outcome(), Effect::CreatorDialogue(effects)
                    if effects.ending.as_ref() == Some(ending))
        })
    });
    Ok(visible.then_some(ending.id.as_str()))
}

/// Unfinished work the player actually discussed, paired with the next step they heard.
struct OpenThread {
    waiting: String,
    next: String,
    source: u64,
}

impl OpenThread {
    fn heard(effect: &CreatorGameplayEffect, waiting: String) -> Self {
        Self {
            waiting,
            next: effect.detail.clone(),
            source: effect.source,
        }
    }
}

// A short agreed action with a demonstrative object can lose its referent
// when displayed alone. Quote the player's original proposal rather than
// resolving that reference into a new assignment.
struct OriginalWorkProposal<'a> {
    player_task: &'a str,
    helper_task: &'a str,
    recipient: Option<&'a str>,
    input: &'a str,
}

impl<'a> OriginalWorkProposal<'a> {
    fn from_origin(work: &'a WorkDivisionView, input: &'a str) -> Option<Self> {
        let task: Vec<_> = crate::story_authoring::words(&work.player_task).collect();
        let [_, reference] = task.as_slice() else {
            return None;
        };
        if !matches!(reference.as_str(), "it" | "this" | "that" | "these" | "those") {
            return None;
        }
        let input = input.trim();
        if input.is_empty()
            || input.chars().count() > 200
            || input.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return None;
        }
        let words: Vec<_> = crate::story_authoring::words(input).collect();
        if words.len() <= task.len()
            || !words.windows(task.len()).any(|span| span == task.as_slice())
        {
            return None;
        }
        Some(Self {
            player_task: &work.player_task,
            helper_task: &work.helper_task,
            recipient: work.recipient.as_deref(),
            input,
        })
    }

    fn still_matches(&self, work: &WorkDivisionView) -> bool {
        if work.relay.is_some()
            || work.shift.is_some()
            || work.recipient.as_deref() != self.recipient
        {
            return false;
        }
        if !work.player_task.is_empty() && work.player_task != self.player_task {
            return false;
        }
        match work.step.as_str() {
            "accept" => {
                work.player_task == self.player_task && work.helper_task == self.helper_task
            }
            // The outward question is allowed to replace the helper's private
            // task and omit the player's part. The recipient never gains that
            // private input; only this player's recap can cite its origin.
            "carry" | "choose" => true,
            "cover" | "reported" => work.helper_task == self.helper_task,
            _ => false,
        }
    }

    fn label(&self, origin: u64) -> String {
        format!("At event {origin} you proposed “{}”", self.input)
    }
}

// A helper's task is stored in the player's original voice. Library
// addresses the player, not the helper. Project only direct task phrases
// that can change perspective safely. Never rewrite quoted dialogue.
fn helper_task_for_reader(task: &str) -> Option<String> {
    Engine::reciprocal_task(task)?;
    Some(task.split_whitespace().map(|word| match word.to_ascii_lowercase().as_str() {
        "my" => "your",
        "me" => "you",
        "mine" => "yours",
        "your" => "their",
        "yours" => "theirs",
        _ => word,
    }).collect::<Vec<_>>().join(" "))
}

fn comparison_progress(
    open: &mut Option<EpisodeProgress>,
    speaker: &str,
    effect: &CreatorGameplayEffect,
) {
    use CreatorGameplayKind::*;
    let mark = (effect.kind, effect.title.as_str());
    let update = match mark {
        (Agreed, "Reference for the comparison") => Some((
            format!("You gave {speaker} a reference for the comparison."),
            false,
        )),
        (Lead, "Reference for the comparison" | "Bring the listeners in") => {
            Some((format!("{speaker} asked about your comparison."), false))
        }
        (Agreed, "Helper joins the comparison") => Some((
            format!("{speaker} agreed to help with the comparison."),
            false,
        )),
        (Performed, "Paired observation") => {
            Some((format!("{speaker} took part in the comparison."), true))
        }
        (Declined, "Comparison set aside") => Some((
            format!("You set the comparison aside with {speaker}."),
            true,
        )),
        _ => None,
    };
    if let Some((waiting, finished)) = update {
        *open = Some(EpisodeProgress::said(effect, speaker, waiting, finished));
        return;
    }
    let waiting = match mark {
        (Proposed, "Comparison proposed" | "Comparison method") => {
            if effect
                .detail
                .ends_with("What reference will you hold fixed?")
            {
                format!("{speaker} is waiting for your reference.")
            } else if effect
                .detail
                .ends_with("Take the first reading when you're ready.")
            {
                format!("{speaker} asked for the first reading.")
            } else {
                format!("You and {speaker} are planning a comparison.")
            }
        }
        (Performed, "First reading") => {
            format!("{speaker} witnessed your first reading and is waiting for the second.")
        }
        (Performed, "Second reading") => {
            *open = None;
            return;
        }
        _ => return,
    };
    *open = Some(EpisodeProgress {
        summary: OpenThread::heard(effect, waiting),
        quoted_by: None,
        finished: false,
    });
}

struct EpisodeProgress {
    quoted_by: Option<String>,
    summary: OpenThread,
    finished: bool,
}

impl EpisodeProgress {
    fn said(
        effect: &CreatorGameplayEffect,
        speaker: &str,
        waiting: String,
        finished: bool,
    ) -> Self {
        Self {
            quoted_by: Some(speaker.into()),
            summary: OpenThread::heard(effect, waiting),
            finished,
        }
    }
}

fn accord_progress(
    decisions: &mut BTreeMap<(String, String), EpisodeProgress>,
    effect: &CreatorGameplayEffect,
    observer: &str,
    speaker: &str,
    observed: &BTreeSet<u64>,
) {
    use crate::engine::SocialAccordStage::*;
    let Some(accord) = &effect.accord else { return };
    if accord.authority != observer || !observed.contains(&accord.basis) {
        return;
    }
    let issue = accord.issue.trim_end_matches('.');
    let (waiting, finished) = match accord.kind {
        Discussed => (format!("You and {speaker} discussed {issue}."), false),
        Offered => (format!("{speaker} proposed terms for {issue}."), false),
        Settled => (
            format!("You reached an agreement with {speaker} about {issue}."),
            true,
        ),
        Withdrawn => (format!("You left {issue} unresolved with {speaker}."), true),
        Returned => (
            format!("{speaker} offered you a part in the next decision."),
            false,
        ),
        Delegated => (
            format!("You took a role in {speaker}’s next decision."),
            true,
        ),
        Passed => (format!("{speaker} will handle the decision."), true),
        Reported | Recalled => return,
    };
    decisions.insert(
        (accord.authority.clone(), accord.issue.clone()),
        EpisodeProgress::said(effect, speaker, waiting, finished),
    );
}

fn practical_progress(
    engine: &Engine,
    observed: &BTreeSet<u64>,
    speaker: &str,
    effect: &CreatorGameplayEffect,
) -> Option<EpisodeProgress> {
    use CreatorGameplayKind::*;
    let (waiting, next, finished) = if let Some(conduct) = &effect.conduct {
        use crate::engine::ConductKind::*;
        if !observed.contains(&conduct.basis) {
            return None;
        }
        match conduct.kind {
            RoleOffered => (
                format!("{speaker} offered a second check."),
                effect.detail.clone(),
                false,
            ),
            RoleReserved => (
                format!("{speaker} is leaving the next check to you."),
                effect.detail.clone(),
                false,
            ),
            RoleTaken => (
                format!("{speaker} agreed to check the work with you."),
                effect.detail.clone(),
                false,
            ),
            RoleReleased | RolePerformed => (
                effect.detail.clone(),
                format!("You can ask {speaker} about the earlier check."),
                true,
            ),
            AccountCorrected | AccountRecalled => return None,
        }
    } else if let Some(report) = &effect.handoff {
        if ![report.work, report.signed, report.delivered]
            .iter()
            .all(|seq| observed.contains(seq))
        {
            return None;
        }
        let supplier = &engine.state().actors.get(&report.supplier)?.name;
        let recipient = &engine.state().actors.get(&report.recipient)?.name;
        match (effect.kind, effect.title.as_str()) {
            (Shared, "Report handed over") => (
                format!(
                    "{recipient} received {supplier}’s report for {}.",
                    report.job
                ),
                format!("Decide whether {recipient} should arrange a relay from {supplier}."),
                false,
            ),
            (Proposed | Setback, "Relay terms proposed") => (
                format!("{recipient} is waiting for a signal {supplier} can actually observe."),
                effect.detail.clone(),
                false,
            ),
            (Proposed, "Relay terms revised") => (
                format!("{recipient} is waiting for your decision about the limited relay."),
                effect.detail.clone(),
                false,
            ),
            (Declined, "Relay declined") => (
                format!(
                    "You asked {recipient} to handle {} without a relay.",
                    report.job
                ),
                effect.detail.clone(),
                true,
            ),
            (Agreed, "Relay arranged") => (
                format!(
                    "{recipient} requested a relay from {supplier} for {}.",
                    report.job
                ),
                effect.detail.clone(),
                false,
            ),
            (Applied, "Handoff used") => (
                format!("{recipient} used {supplier}’s report for {}.", report.job),
                effect.detail.clone(),
                true,
            ),
            _ => return None,
        }
    } else {
        match (effect.kind, effect.title.as_str()) {
            (Proposed, "Practical method proposed") => (
                format!("{speaker} discussed your proposed method."),
                effect.detail.clone(),
                false,
            ),
            (Agreed, "Witness ready") => (
                format!("{speaker} agreed to witness the work."),
                effect.detail.clone(),
                false,
            ),
            (Agreed, "Revised practical method") => (
                format!("You revised the method with {speaker}."),
                effect.detail.clone(),
                false,
            ),
            (Lead, "Player reports their view") => (
                format!("{speaker} heard your account."),
                "Decide whether to share the two observations or check again.".into(),
                true,
            ),
            (Performed, "Practical work") => {
                let mark = effect.practical.as_ref()?;
                if let Some(view) = mark
                    .observer
                    .as_ref()
                    .filter(|v| v.actor == engine.seed().player)
                {
                    return Some(EpisodeProgress {
                        quoted_by: None,
                        summary: OpenThread {
                            waiting: format!(
                                "{speaker} used the {} at the {}. You watched from the {}.",
                                mark.tool, mark.target, view.position
                            ),
                            next: format!("Decide what to tell {speaker} about your view."),
                            source: effect.source,
                        },
                        finished: true,
                    });
                }
                (
                    effect.detail.clone(),
                    format!(
                        "Ask {speaker} whether they can help with the next job on the {}.",
                        mark.target
                    ),
                    true,
                )
            }
            (Proposed, "Crew offers a hand") => (
                format!("{speaker} offered to help. “{}”", effect.detail),
                format!("Tell {speaker} whether you want their help."),
                false,
            ),
            (Fulfilled, "Crew follow-through") => (
                format!("{speaker} signed the handoff. “{}”", effect.detail),
                format!("Take {speaker}’s report to the person handling the next job."),
                true,
            ),
            _ => return None,
        }
    };
    Some(EpisodeProgress {
        quoted_by: (effect.conduct.is_some() && next == effect.detail).then(|| speaker.to_owned()),
        summary: OpenThread {
            waiting,
            next,
            source: effect.source,
        },
        finished,
    })
}

/// Follow the withdrawal back to the promise this speaker actually heard.
#[derive(Default)]
struct PromiseHistory {
    promised: BTreeMap<(String, u64), String>,
    withdrawn: BTreeMap<(String, u64), String>,
}

impl PromiseHistory {
    fn remember(&mut self, speaker: &str, name: &str, effect: &CreatorGameplayEffect) {
        if effect.kind == CreatorGameplayKind::Agreed && effect.title == "Your promise" {
            if let Some(id) = effect.agreement {
                if let Some(action) = effect
                    .detail
                    .strip_prefix(&format!("You promised {name} to "))
                {
                    self.promised.insert(
                        (speaker.to_owned(), id),
                        action.trim_end_matches('.').to_owned(),
                    );
                }
            }
        } else if effect.kind == CreatorGameplayKind::Declined
            && effect.title == "Promise withdrawn"
        {
            let basis = effect
                .trust
                .as_ref()
                .filter(|t| t.observer == speaker)
                .and_then(|t| t.basis);
            if let Some(action) = basis.and_then(|id| self.promised.get(&(speaker.to_owned(), id)))
            {
                self.withdrawn
                    .insert((speaker.to_owned(), effect.source), action.clone());
            }
        }
    }
}

struct WitnessRequest {
    issuer: Option<(String, String)>,
    thread: OpenThread,
}

fn witness_progress(
    requests: &mut BTreeMap<String, WitnessRequest>,
    engine: &Engine,
    witnesses: &BTreeSet<String>,
    history: &PromiseHistory,
    effect: &CreatorGameplayEffect,
) {
    use CreatorGameplayKind::*;
    let Some(trust) = effect
        .trust
        .as_ref()
        .filter(|t| witnesses.contains(&t.observer))
    else {
        return;
    };
    let Some(subject) = &trust.subject else {
        return;
    };
    let Some(actor) = engine.state().actors.get(&trust.observer) else {
        return;
    };
    let Some(rules) = engine
        .seed()
        .initial_world
        .as_ref()
        .and_then(|w| w.creator_rules.as_ref())
    else {
        return;
    };
    let mut choices = rules
        .stats
        .iter()
        .flat_map(|stat| &stat.changes)
        .filter(|change| {
            &change.id == subject
                && change
                    .action
                    .as_ref()
                    .is_some_and(|a| a.trust_witness.is_some())
        });
    let Some(change) = choices.next().filter(|_| choices.next().is_none()) else {
        return;
    };
    let who = &actor.name;
    let action = &change.phrase;
    let mut issuer = requests.get(subject).and_then(|r| r.issuer.clone());
    let (waiting, next) = match (effect.kind, effect.title.as_str()) {
        (Setback, "Work still open") => {
            let reason = trust
                .basis
                .and_then(|basis| history.withdrawn.get(&(trust.observer.clone(), basis)));
            let waiting = match reason {
                Some(task) => format!("You withdrew your promise to {task}. {who} now wants a witness for “{action}”."),
                None => format!("{who} wants a witness for “{action}”."),
            };
            issuer = Some((who.clone(), waiting.clone()));
            // The checked refusal ends with the concrete instruction the player heard.
            let instruction = if reason.is_some() {
                effect
                    .detail
                    .split_once(". ")
                    .map(|(_, instruction)| instruction)
                    .unwrap_or(&effect.detail)
            } else {
                &effect.detail
            };
            (waiting, instruction.to_owned())
        }
        (Agreed, "Witness agreed") => match &issuer {
            Some((issuer, explanation)) => (
                explanation.clone(),
                format!("{who} agreed to witness. Include them when you return to {issuer}."),
            ),
            _ => (
                format!("{who} agreed to witness “{action}”."),
                format!("Bring {who} into the conversation when you do it."),
            ),
        },
        (Declined, "Witness declined") => (
            format!("{who} declined to witness “{action}”."),
            effect.detail.clone(),
        ),
        (Performed, "Witness countersigned") | (Lead, "Personal clearance") => {
            requests.remove(subject);
            return;
        }
        _ => return,
    };
    requests.insert(
        subject.clone(),
        WitnessRequest {
            issuer,
            thread: OpenThread {
                waiting,
                next,
                source: effect.source,
            },
        },
    );
}

fn is_plain_speech(event: &AcceptedEvent) -> bool {
    match event.outcome() {
        Effect::Said(_) => true,
        Effect::CreatorDialogue(turn) => {
            matches!(turn.input_kind, None | Some(CreatorInputKind::Dialogue))
                && !turn.comparison
                && !turn.practical
                && turn.checked_action.is_none()
                && turn.notes.is_empty()
                && turn.stats.is_empty()
                && turn.scenes.is_empty()
                && turn.ending.is_none()
                && turn.gameplay.is_empty()
        }
        _ => false,
    }
}

pub fn project(engine: &Engine) -> Result<Option<EpisodeRecap>, Error> {
    project_with_suggestion(engine, |_| None)
}

/// Presentation text never establishes a new fact. Look up a suggested next
/// step only by the displayed, player-visible receipt at this branch's head.
pub fn project_with_suggestion(
    engine: &Engine,
    suggestion: impl FnOnce(&crate::host::creator_voice::WitnessedTurn) -> Option<String>,
) -> Result<Option<EpisodeRecap>, Error> {
    let state = engine.state();
    let Some(creator) = state.creator.as_ref() else {
        return Ok(None);
    };
    let player = &engine.seed().player;
    let location = &state
        .actors
        .get(player)
        .ok_or(Error::UnknownReference)?
        .location;
    let visible = player_visible_receipts(engine)?;
    let observed: BTreeSet<_> = visible
        .iter()
        .flat_map(|r| r.events().iter().map(|event| event.sequence()))
        .collect();
    let goal = creator
        .goal
        .as_ref()
        .filter(|g| observed.contains(&g.source));
    let last_speaker = visible
        .iter()
        .rev()
        .filter_map(|r| r.request().intent.addressed_dialogue())
        .filter_map(|(_, speaker, _)| state.actors.get(speaker))
        .find(|actor| actor.location == *location);
    let agreements: Vec<_> = creator
        .agreements
        .iter()
        .filter(|a| observed.contains(&a.source))
        .filter(|a| {
            matches!(
                a.status,
                CreatorAgreementStatus::Agreed | CreatorAgreementStatus::Proposed
            )
        })
        .collect();
    let open = agreements
        .iter()
        .copied()
        .max_by_key(|a| (a.status == CreatorAgreementStatus::Agreed, a.source));
    let agreement_text = |a: &crate::engine::CreatorAgreement| {
        if a.terms.contains(&a.partner) {
            a.terms.clone()
        } else {
            format!("{} · {}", a.partner, a.terms)
        }
    };
    let mut waiting = open.map(agreement_text);
    let mut history = PromiseHistory::default();
    let mut comparison = None;
    let mut practical: Option<EpisodeProgress> = None;
    let pending_trial = creator
        .pending_trial_origin()
        .filter(|(source, _)| observed.contains(source));
    let mut active_trial = None;
    let mut trial_summary = None;
    let mut trial_aim = None;
    let mut view_aim = None;
    let mut decisions = BTreeMap::new();
    let mut witness_requests = BTreeMap::new();
    let mut witness_decision = None;
    let mut witnessed_change = None;
    let mut audience_change = None;
    let mut withdrawn_goal = false;
    let mut latest_division = None;
    let mut player_parts = BTreeMap::new();
    let mut original_work_proposals: BTreeMap<u64, OriginalWorkProposal<'_>> = BTreeMap::new();
    let mut messengers = BTreeMap::new();
    let mut lead = None;
    let mut stated_aim = None;
    let mut demonstrated_idea = None;
    let mut plan_question = None;
    let mut prior_evidence: Option<(u64, String)> = None;
    let goal_words: BTreeSet<_> = goal
        .into_iter()
        .flat_map(|g| crate::story_authoring::words(&g.title))
        .filter(|w| {
            w.len() > 3
                && !matches!(
                    w.as_str(),
                    "that"
                        | "this"
                        | "what"
                        | "with"
                        | "from"
                        | "about"
                        | "find"
                        | "have"
                        | "should"
                        | "want"
                        | "they"
                        | "them"
                )
        })
        .collect();
    let assignment = creator
        .follow_on
        .as_ref()
        .filter(|job| observed.contains(&job.source));
    let watch = creator
        .watch
        .as_ref()
        .filter(|watch| observed.contains(&watch.source));
    let handoff_sources: BTreeMap<_, _> = creator
        .trial_handoff_sources()
        .filter(|(source, work)| observed.contains(source) && observed.contains(work))
        .collect();
    let mut handoffs = BTreeMap::new();
    let mut keeper_memory = None;
    for receipt in &visible {
        let address = receipt.request().intent.addressed_dialogue();
        // Keep the player's own reason even on dialogue-only turns. A
        // narrator failure must not erase it or create a new commitment.
        let player_input = receipt.request().intent.original_input().filter(|_| {
            address.is_some()
                && goal.is_some_and(|g| receipt.events().iter().any(|e| e.sequence() > g.source))
        });
        if let Some(aim) =
            player_input.and_then(crate::host::creator_voice::WayfindingScene::stated_outcome)
        {
            stated_aim = Some(aim);
        }
        for event in receipt.events() {
            let Effect::CreatorDialogue(turn) = event.outcome() else {
                continue;
            };
            // A question asked while demonstrating is secondary to an
            // explicitly stated purpose and only replaces a derived visit.
            if let Some(input) = player_input {
                // Touch and its intended meaning are separate turns. A visitor
                // can explain the purpose without repeating the gesture, and
                // then try a different way to accomplish that same purpose.
                if turn.gameplay.iter().any(|e| e.source == event.sequence() && e.title == "Shared observation")
                    && input.trim_end().ends_with('?')
                    && input.chars().count() <= 160
                    && input.split_once(['.', '!', ';', '\n']).is_some_and(|(act,_)| Engine::direct_touch(act).is_some())
                {
                    demonstrated_idea = Some(input.trim());
                }
                if turn.gameplay.iter().any(|e| e.source == event.sequence() && e.title == "Scene conversation")
                    && matches!(&receipt.request().intent,
                        crate::contracts::Intent::Dialogue { interpretation: Some(i), .. }
                        | crate::contracts::Intent::GroupDialogue { interpretation: Some(i), .. }
                        if i.label == "Consider the proposal" && i.model_profile.is_some())
                {
                    if let Some((idea, _)) = input.split_once(['.', '!', ';', '\n']) {
                        if idea.chars().count() <= 160 && !idea.contains('?')
                            && crate::story_authoring::words(idea).any(|w|matches!(w.as_str(),"mean"|"means"))
                        {
                            plan_question = Some(idea.trim());
                        } else if Engine::divided_offer(input).is_some() {
                            // Keep the reason for dividing the work, not just
                            // a possible assignment, and never infer consent.
                            let topic = input.trim().rsplit(['.', '!', ';', '\n']).next()
                                .map(str::trim).filter(|part| part.ends_with('?') && part.chars().count() <= 160);
                            if let Some(topic) = topic {
                                plan_question = Some(topic);
                            }
                        }
                    }
                }
                if turn.gameplay.iter().any(|e| e.demonstration.is_some()) {
                    if let Some(question) = input
                        .split_inclusive(['.', '!', '?', '\n'])
                        .map(|s| {
                            s.rsplit(['“', '"'])
                                .next()
                                .unwrap_or(s)
                                .trim()
                                .trim_start_matches('”')
                        })
                        .find(|s| {
                            s.ends_with('?')
                                && (6..=160).contains(&s.chars().count())
                                && s.split_whitespace().count() >= 5
                        })
                    {
                        demonstrated_idea = Some(question);
                    }
                }
            }
            for effect in &turn.gameplay {
                if effect.kind == CreatorGameplayKind::GoalAbandoned
                    && goal.is_some_and(|g| g.source == effect.source)
                {
                    withdrawn_goal = true;
                }
                if let Some(work) = effect.division.as_ref().filter(|work| {
                    observed.contains(&work.source) && observed.contains(&work.origin)
                }) {
                    if !work.player_task.is_empty() {
                        player_parts.insert(work.origin, work.player_task.as_str());
                    }
                    // This is a player-only display of their own original input.
                    // Use the whole visible originating receipt, never a later
                    // readback, another observer's proposal, or a current prompt.
                    if original_work_proposals.get(&work.origin)
                        .is_some_and(|proposal| !proposal.still_matches(work))
                    {
                        original_work_proposals.remove(&work.origin);
                    }
                    if work.source == work.origin
                        && work.origin == event.sequence()
                        && effect.source == work.origin
                        && work.step == "accept"
                        && effect.kind == CreatorGameplayKind::Agreed
                        && work.relay.is_none()
                        && work.shift.is_none()
                        && address.is_some()
                    {
                        if let Some(proposal) = receipt.request().intent.original_input()
                            .and_then(|input| OriginalWorkProposal::from_origin(work, input))
                        {
                            original_work_proposals.insert(work.origin, proposal);
                        }
                    }
                    if work.step == "accept" && work.recipient.is_some() {
                        messengers.insert(work.origin, work.helper.as_str());
                    }
                    latest_division = Some((work, effect.kind));
                }
                if matches!(
                    effect.title.as_str(),
                    "Witness demonstrates the movement"
                        | "Witness keeps the account verbal"
                        | "Witness considers the demonstration"
                ) && observed.contains(&effect.source)
                {
                    if let Some(actor) = address.and_then(|(_, id, _)| state.actors.get(id)) {
                        witness_decision = Some((effect, &actor.name));
                    }
                }
                if let Some(job) =
                    assignment.filter(|job| job.history_source == Some(effect.source))
                {
                    if matches!(
                        effect.title.as_str(),
                        "Watch kept" | "Watch released" | "Handoff missed"
                    ) {
                        keeper_memory = Some(format!("{} · “{}”", job.keeper, effect.detail));
                    }
                }
                let unsigned_delivery = matches!(
                    effect.title.as_str(),
                    "Unsigned account awaiting recipient"
                        | "Unsigned delivery awaits recipient"
                        | "Unsigned account delivered"
                );
                let unsigned_work = effect.agreement.filter(|source| {
                    unsigned_delivery
                        && observed.contains(&effect.source)
                        && observed.contains(source)
                });
                if let (Some(work), Some(speaker)) = (
                    unsigned_work,
                    address.and_then(|(_, id, _)| state.actors.get(id)),
                ) {
                    let recipient = effect
                        .testimony
                        .as_ref()
                        .and_then(|report| report.listeners.first())
                        .and_then(|id| state.actors.get(id));
                    let (waiting, next, finished) = if let Some(recipient) = recipient {
                        (
                            format!(
                                "{} heard {}’s unsigned account.",
                                recipient.name, speaker.name
                            ),
                            "Decide what to do with the unsigned account.".to_owned(),
                            true,
                        )
                    } else {
                        (
                            if effect.title == "Unsigned account awaiting recipient" {
                                format!("{} is waiting to hear who should receive the unsigned account.", speaker.name)
                            } else {
                                format!("{} still needs to speak with the recipient.", speaker.name)
                            },
                            effect.detail.clone(),
                            false,
                        )
                    };
                    handoffs.insert(
                        work,
                        EpisodeProgress {
                            quoted_by: None,
                            summary: OpenThread {
                                waiting,
                                next,
                                source: effect.source,
                            },
                            finished,
                        },
                    );
                    continue;
                }
                if let Some(work) = handoff_sources.get(&effect.source) {
                    if let Some(speaker) = address.and_then(|(_, id, _)| state.actors.get(id)) {
                        let finding = visible
                            .iter()
                            .flat_map(|r| r.events())
                            .find(|e| e.sequence() == *work)
                            .and_then(|e| match e.outcome() {
                                Effect::CreatorDialogue(t) => {
                                    t.gameplay.iter().find_map(|g| g.practical.as_ref())
                                }
                                _ => None,
                            });
                        if let Some(finding) = finding {
                            let name = &speaker.name;
                            let progress = match effect.title.as_str() {
                                "Crew offers a hand" | "Witness offers a handoff" | "Witness reopens the handoff" => Some((
                                    format!("{name} offered to help. “{}”", effect.detail),
                                    format!("Tell {name} whether you want their help."), false)),
                                "Witness signs the handoff" | "Crew follow-through" => Some((
                                    format!("{name} signed the account of the {} at the {}.", finding.tool, finding.target),
                                    format!("Decide who should see {name}’s account and what still needs checking."), true)),
                                "Witness keeps the account private" => Some((
                                    format!("{name} kept the account of the {} at the {} between you.", finding.tool, finding.target),
                                    format!("You can revisit the decision to share it with {name}."), true)),
                                _ => None,
                            };
                            if let Some((waiting, mut next, finished)) = progress {
                                if let Some(ending) = turn
                                    .ending
                                    .as_ref()
                                    .filter(|end| finished && observed.contains(&end.source))
                                {
                                    next = format!("You reached “{}”. Continue here or try another decision on a fork.", ending.title);
                                }
                                handoffs.insert(
                                    *work,
                                    EpisodeProgress {
                                        quoted_by: None,
                                        summary: OpenThread {
                                            waiting,
                                            next,
                                            source: effect.source,
                                        },
                                        finished,
                                    },
                                );
                                continue;
                            }
                        }
                    }
                }
                if effect.accord.is_some() {
                    if let Some((_, id, _)) = address {
                        if let Some(speaker) = state
                            .actors
                            .get(id)
                            .filter(|_| event.witnesses().contains(id))
                        {
                            accord_progress(&mut decisions, effect, id, &speaker.name, &observed);
                        }
                    }
                } else if turn.practical || effect.handoff.is_some() || effect.conduct.is_some() {
                    if let Some(speaker) = address.and_then(|(_, id, _)| state.actors.get(id)) {
                        if let Some(progress) =
                            practical_progress(engine, &observed, &speaker.name, effect)
                        {
                            practical = Some(progress);
                        }
                    }
                } else if practical
                    .as_ref()
                    .is_some_and(|p| p.finished && p.summary.source < effect.source)
                    && matches!(
                        effect.kind,
                        CreatorGameplayKind::GoalStarted
                            | CreatorGameplayKind::GoalAbandoned
                            | CreatorGameplayKind::GoalCompleted
                            | CreatorGameplayKind::Performed
                            | CreatorGameplayKind::Applied
                            | CreatorGameplayKind::Fulfilled
                            | CreatorGameplayKind::Entrusted
                            | CreatorGameplayKind::Returned
                    )
                {
                    practical = None;
                }
                if turn.comparison {
                    if let Some(speaker) = address.and_then(|(_, id, _)| state.actors.get(id)) {
                        comparison_progress(&mut comparison, &speaker.name, effect);
                    }
                }
                if let Some((_, id, listeners)) = address {
                    if let Some(actor) = state
                        .actors
                        .get(id)
                        .filter(|_| event.witnesses().contains(id))
                    {
                        // A tool menu can be the first answer to a mixed goal
                        // and method. Carry its purpose with this operator only.
                        if observed.contains(&effect.source) && event.witnesses().contains(player) {
                            match effect.title.as_str() {
                                "Available uses"
                                | "Use offered in place"
                                | "Supervised trial offered" => {
                                    trial_aim = receipt.request().intent.original_input()
                                        .and_then(crate::host::creator_voice::WayfindingScene::stated_outcome)
                                        .map(|aim| (id,aim));
                                }
                                "Practical work"
                                    if effect.practical.as_ref().is_some_and(|work| {
                                        work.observer
                                            .as_ref()
                                            .is_some_and(|view| view.actor == *player)
                                    }) =>
                                {
                                    view_aim = trial_aim
                                        .take()
                                        .filter(|(operator, _)| *operator == id)
                                        .map(|(_, aim)| (effect.source, id, aim));
                                }
                                "Player reports their view" => {
                                    if let Some((_, operator, aim)) =
                                        view_aim.filter(|(_, op, _)| *op == id)
                                    {
                                        view_aim = Some((effect.source, operator, aim));
                                    }
                                }
                                "Trial set aside" | "Trial abandoned" => trial_aim = None,
                                _ => {}
                            }
                        }
                        let stage = match (&effect.kind, effect.title.as_str()) {
                            (
                                CreatorGameplayKind::Proposed,
                                "Supervised trial offered" | "Contact alternative",
                            ) => Some("offered"),
                            (
                                CreatorGameplayKind::Agreed,
                                "Trial agreed"
                                | "Observers agree on positions"
                                | "Observers agree on a method"
                                | "Observer changes position",
                            ) => Some("agreed"),
                            (CreatorGameplayKind::Lead, "Contact alternative declined") => {
                                Some("open")
                            }
                            (CreatorGameplayKind::Lead, "Trial held") => Some("paused"),
                            _ => None,
                        };
                        if observed.contains(&effect.source)
                            && event.witnesses().contains(player)
                            && pending_trial.is_some_and(|(source, operator)| {
                                source <= effect.source && operator == id.as_str()
                            })
                        {
                            if let Some(stage) = stage {
                                active_trial =
                                    Some((effect.source, &actor.name, &effect.detail, stage));
                                // The receipt can predate a change of position. Use the
                                // live, witnessed setup rather than quoting an old line.
                                trial_summary = creator
                                    .trial_setup(effect, location, id, player, listeners)
                                    .map(|plan| {
                                        if let (Some(missing),Some(site),Some(view)) = (plan.unavailable,plan.site,plan.observer) {
                                            return format!("{} · {}. The {missing} isn’t in sight. Try the {site} instead? You listen from the {view}.",plan.tool,plan.operation.unwrap_or("check"));
                                        }
                                        let mut summary = format!(
                                            "{} · {}",
                                            plan.tool,
                                            plan.operation.unwrap_or("Method open")
                                        );
                                        if let Some(site) = plan.site {
                                            summary.push_str(&format!(
                                                ". {} at the {site}",
                                                actor.name
                                            ));
                                            if let Some(other) = plan.observer {
                                                summary.push_str(&format!(", you at the {other}"));
                                            }
                                            summary.push_str(if plan.operation.is_none() {
                                                ". Choose what to try."
                                            } else if stage == "paused" {
                                                ". Waiting for a fresh cue."
                                            } else {
                                                ". Waiting for your cue."
                                            });
                                        } else {
                                            summary.push_str(". Choose where to try it.");
                                        }
                                        summary
                                    });
                            }
                        }
                        history.remember(id, &actor.name, effect);
                        if observed.contains(&effect.source)
                            && event.witnesses().contains(player)
                            && matches!(effect.title.as_str(), "Audience choice" | "Played the next turn"
                                | "Expressive gesture" | "Answered the cue")
                        {
                            let detail = match effect.title.as_str() {
                                "Played the next turn" => turn.gameplay.iter()
                                    .find(|other| other.source == effect.source && other.title == "Expressive gesture")
                                    .map(|gesture| format!("{} {}", effect.detail, gesture.detail))
                                    .unwrap_or_else(|| effect.detail.clone()),
                                "Answered the cue" => {
                                    let answer = format!("{} answered: “{}”", actor.name, effect.detail);
                                    audience_change.as_ref().filter(|(source, _)| *source == effect.source)
                                        .map(|(_, earlier)| format!("{earlier} {answer}"))
                                        .unwrap_or(answer)
                                }
                                _ => effect.detail.clone(),
                            };
                            audience_change = Some((effect.source, detail));
                        }
                        if observed.contains(&effect.source)
                            && matches!(
                                effect.title.as_str(),
                                "Witness recalls demonstration"
                                    | "Listener recalls the account"
                                    | "Account unheard"
                                    | "Work account"
                            )
                        {
                            witnessed_change = Some((
                                effect.source,
                                format!("{} said “{}”", actor.name, effect.detail),
                            ));
                        } else if observed.contains(&effect.source)
                            && (effect
                                .division
                                .as_ref()
                                .is_some_and(|work| work.relay.is_some())
                                || matches!(
                                    effect.title.as_str(),
                                    "Advice about the account"
                                        | "Permission to report"
                                        | "Report kept private"
                                        | "Account delivered"
                                        | "Account needs checking"
                                        | "Attributed account"
                                        | "Acted on the account"
                                        | "Next task begun"
                                ))
                        {
                            witnessed_change = Some((effect.source, effect.detail.clone()));
                        }
                    }
                }
                witness_progress(
                    &mut witness_requests,
                    engine,
                    event.witnesses(),
                    &history,
                    effect,
                );
                match effect.kind {
                    CreatorGameplayKind::Returned
                        if effect.title == "Custody returned"
                            && observed.contains(&effect.source) =>
                    {
                        lead = Some((effect.source, effect.detail.clone()))
                    }
                    // Keep the holder's latest decision on the card. A refusal
                    // leaves the item with them. Neither outcome is a new task
                    // to ask the holder what the player just witnessed.
                    CreatorGameplayKind::Declined | CreatorGameplayKind::Performed
                        if matches!(effect.title.as_str(), "Placement declined" | "Item positioned")
                            && observed.contains(&effect.source)
                            && effect.agreement.is_some_and(|basis| observed.contains(&basis)) =>
                    {
                        lead = Some((effect.source, effect.detail.clone()))
                    }
                    CreatorGameplayKind::GoalStarted
                    | CreatorGameplayKind::GoalCompleted
                    | CreatorGameplayKind::GoalAbandoned => lead = None,
                    CreatorGameplayKind::Lead | CreatorGameplayKind::Setback
                        if effect.title != "Trial held" =>
                    {
                        lead = Some((effect.source, effect.detail.clone()))
                    }
                    CreatorGameplayKind::Performed
                    | CreatorGameplayKind::Fulfilled
                    | CreatorGameplayKind::Entrusted
                    | CreatorGameplayKind::Returned
                    | CreatorGameplayKind::Applied
                    | CreatorGameplayKind::Learned
                    | CreatorGameplayKind::Shared => {
                        let Some((_, speaker, audience)) = address else {
                            continue;
                        };
                        let Some(speaker_name) = state.actors.get(speaker).map(|a| &a.name) else {
                            continue;
                        };
                        let witnesses: Vec<_> = audience
                            .iter()
                            .filter(|id| *id != speaker && *id != player)
                            .filter_map(|id| state.actors.get(id).map(|a| a.name.as_str()))
                            .collect();
                        let text = if let Some(movement) = &effect.demonstration {
                            let observers: Vec<_> =
                                crate::player_presentation_v2::player_action_witnesses(
                                    player,
                                    speaker,
                                    audience,
                                    event.witnesses(),
                                )
                                .into_iter()
                                .filter(|id| *id != player)
                                .filter_map(|id| {
                                    state.actors.get(id).map(|actor| actor.name.as_str())
                                })
                                .collect();
                            let names = match observers.split_last() {
                                Some((last, [])) => (*last).to_owned(),
                                Some((last, others)) => format!("{} and {last}", others.join(", ")),
                                None => continue,
                            };
                            if effect.title == "Player followed through" {
                                format!("{names} saw {movement}.")
                            } else {
                                format!("{names} saw that {movement}.")
                            }
                        } else if let Some(account) = &effect.testimony {
                            let listeners: Vec<_> = account
                                .listeners
                                .iter()
                                .filter(|id| event.witnesses().contains(*id))
                                .filter_map(|id| {
                                    state.actors.get(id).map(|actor| actor.name.as_str())
                                })
                                .collect();
                            if listeners.is_empty() {
                                format!("{speaker_name} said “{}”", account.evidence)
                            } else {
                                format!(
                                    "{} heard {speaker_name} say “{}”",
                                    listeners.join(" and "),
                                    account.evidence
                                )
                            }
                        } else if witnesses.is_empty() {
                            format!("Ask {speaker_name} about this: {}", effect.detail)
                        } else {
                            format!(
                                "Ask {} what they heard from {speaker_name}: {}",
                                witnesses.join(", "),
                                effect.detail
                            )
                        };
                        if observed.contains(&effect.source)
                            && (effect.demonstration.is_some() || effect.testimony.is_some())
                        {
                            witnessed_change = Some((effect.source, text.clone()));
                        }
                        if crate::story_authoring::words(&text)
                            .any(|word| goal_words.contains(&word))
                        {
                            prior_evidence = Some((effect.source, text.clone()));
                        }
                        lead = Some((effect.source, text));
                    }
                    _ => {}
                }
            }
            for unlocked in &turn.notes {
                if let Some(note) = creator
                    .notes
                    .iter()
                    .find(|n| n.id == unlocked.id && n.source == event.sequence())
                {
                    lead = Some((note.source, note.note.clone()));
                }
            }
        }
    }
    let mut lead = lead.or(prior_evidence);
    if let Some(a) = open.filter(|a| lead.as_ref().is_none_or(|(source, _)| a.source >= *source)) {
        let pledge = format!("You promised {} to ", a.partner);
        let next = if a.promisor_id.as_deref() == Some(player.as_str()) {
            a.terms
                .strip_prefix(&pledge)
                .map(|action| format!("Follow through with {}: {}", a.partner, action))
        } else {
            None
        };
        lead = Some((
            a.source,
            next.unwrap_or_else(|| {
                format!(
                    "Check in with {} about the agreement: {}",
                    a.partner, a.terms
                )
            }),
        ));
    }
    let mut last_change = None;
    let mut lead_speaker = None;
    let threads = comparison
        .iter()
        .chain(practical.iter())
        .chain(handoffs.values())
        .chain(decisions.values());
    let next_thread = threads
        .clone()
        .filter(|p| !p.finished || goal.is_none_or(|g| g.source <= p.summary.source))
        .map(|p| (&p.summary, p.finished, p.quoted_by.as_ref()))
        .chain(witness_requests.values().map(|r| (&r.thread, false, None)))
        .max_by_key(|(thread, _, _)| thread.source)
        .filter(|(thread, _, _)| open.is_none_or(|agreement| thread.source >= agreement.source));
    if let Some((thread, finished, quoted_by)) = next_thread {
        if finished {
            last_change = Some(thread.waiting.clone());
            waiting = open
                .filter(|a| a.source == thread.source)
                .map(agreement_text);
        } else {
            waiting = Some(thread.waiting.clone());
        }
        lead = Some((thread.source, thread.next.clone()));
        lead_speaker = quoted_by.cloned();
    }
    // A subsequent or unrelated open thread can coexist with completed work.
    if last_change.is_none() {
        last_change = handoffs
            .values()
            .filter(|p| p.finished)
            .max_by_key(|p| p.summary.source)
            .map(|p| p.summary.waiting.clone());
    }
    let mut remaining: Vec<_> = agreements
        .iter()
        .map(|a| (a.source, agreement_text(a)))
        .filter(|(_, text)| Some(text) != waiting.as_ref())
        .collect();
    for thread in threads
        .filter(|p| !p.finished)
        .map(|p| &p.summary)
        .chain(witness_requests.values().map(|request| &request.thread))
        .filter(|thread| Some(&thread.waiting) != waiting.as_ref())
    {
        remaining.push((thread.source, format!("{} {}", thread.waiting, thread.next)));
    }
    if let Some(advancement) = &creator.advancement {
        if advancement
            .last_source
            .is_some_and(|source| observed.contains(&source))
        {
            last_change.clone_from(&advancement.last_change);
        }
        // The instructor offers the watch during the lesson. The invitation's
        // own source is recorded later, when the player answers it.
        if let Some(source) = advancement
            .training_source
            .filter(|source| advancement.invitation_answer.is_none() && observed.contains(source))
        {
            let invitation = format!("{} is waiting for your answer.", advancement.instructor);
            if let Some(prior) = waiting.replace(invitation) {
                if !remaining.iter().any(|(_, text)| text == &prior) {
                    remaining.push((lead.as_ref().map_or(0, |(id, _)| *id), prior));
                }
            }
            lead = Some((source, advancement.invitation.clone()));
            lead_speaker = Some(advancement.instructor.clone());
        }
    }
    if let Some(job) = assignment {
        if job.finding_source.is_none() {
            last_change = keeper_memory;
        }
        let custody = if job.holder == "You" {
            format!("You are holding the {}.", job.object)
        } else {
            format!("{} is holding the {}.", job.holder, job.object)
        };
        let terms = job
            .obligation
            .as_deref()
            .filter(|_| job.terms_source.is_some_and(|s| observed.contains(&s)));
        if let Some(prior) = waiting.take() {
            if !remaining.iter().any(|(_, text)| text == &prior)
                && !terms.is_some_and(|t| prior.contains(t))
            {
                remaining.push((lead.as_ref().map_or(0, |(id, _)| *id), prior));
            }
        }
        waiting = Some(match terms {
            Some(terms) => format!("{custody} {terms}"),
            None => custody,
        });
        lead_speaker = None;
        lead = Some((job.source, job.next.clone()));
    }
    if let Some(watch) = watch {
        let custody = assignment.map(|j| format!("{} holds the {}.", j.holder, j.object));
        let terms = watch
            .terms
            .as_ref()
            .filter(|_| {
                watch.outcome.is_none() && watch.terms_source.is_some_and(|s| observed.contains(&s))
            })
            .cloned();
        waiting = Some(
            [
                (!watch.waiting.is_empty()).then(|| format!("{} is waiting.", watch.waiting)),
                custody,
                terms,
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" "),
        );
        last_change = watch.outcome.clone().or_else(|| {
            Some(format!(
                "{} {}",
                watch.responsibility, watch.prior_condition
            ))
        });
        lead = Some((watch.source, watch.next.clone()));
        lead_speaker = None;
    }
    if waiting.is_none()
        && last_change.is_none()
        && !goal.is_some_and(|g| g.status == CreatorGoalStatus::Completed)
    {
        if let Some(receipt) = visible.last() {
            let req = receipt.request();
            if let Some((_, id, _)) = req.intent.addressed_dialogue() {
                if let Some(event) = receipt.events().last().filter(|e| e.sequence() == engine.revision()
                    && matches!(e.outcome(), Effect::Said(claim) if &claim.speaker == id && claim.audience.contains(player))) {
                    let turn = crate::host::creator_voice::WitnessedTurn {
                        original: req.scope.clone(), player: player.clone(), turn: req.turn.clone(),
                        before: req.expected_revision, after: event.sequence(),
                    };
                    if let Some(words) = suggestion(&turn) {
                        lead = Some((event.sequence(), words));
                        lead_speaker = state.actors.get(id).map(|a| a.name.clone());
                    }
                }
            }
        }
    }
    // A player's current purpose owns the return card. Keep older promises accessible
    // without treating them as an instruction to return to a previous assignment.
    let direction = creator
        .direction
        .as_ref()
        .filter(|d| d.source > 0 && observed.contains(&d.source));
    let last_open = creator
        .open_scenes
        .last()
        .filter(|beat| observed.contains(&beat.source));
    // Earlier versions store a withdrawn goal as terminal. The witnessed
    // withdrawal, not the terminal status alone, distinguishes it from success.
    let goal = goal.filter(|_| !withdrawn_goal);
    if withdrawn_goal {
        if let Some(direction) = direction {
            last_change = Some(direction.decision.clone());
            lead_speaker = None;
            lead = (!direction.next.is_empty()).then(|| (direction.source, direction.next.clone()));
        }
    }
    let closed = last_open.is_some_and(|beat| {
        goal.is_some_and(|g| g.source == beat.source && g.status == CreatorGoalStatus::Completed)
    });
    let player_focus = direction
        .zip(goal)
        .filter(|(_, g)| g.status == CreatorGoalStatus::Active || closed);
    if let Some((direction, focus)) = player_focus {
        if let Some(prior) = waiting.take() {
            if !remaining.iter().any(|(_, text)| text == &prior) {
                remaining.push((focus.source, prior));
            }
        }
        last_change = (!direction.decision.is_empty()).then(|| direction.decision.clone());
        lead_speaker = None;
        lead = if direction.next != focus.title && !direction.next.is_empty() {
            Some((direction.source, direction.next.clone()))
        } else {
            lead.filter(|(source, _)| *source > focus.source)
        };
        if let Some((source, change)) = witnessed_change
            .as_ref()
            .filter(|(source, _)| *source >= direction.source && *source >= focus.source)
        {
            last_change = Some(change.clone());
            if lead.as_ref().is_some_and(|(prior, _)| prior < source) {
                lead = None;
            }
        }
    }
    // A witness can answer or decline outside the open-scene narrator. When that
    // is the latest decision, retain the larger goal and surface the actual reply.
    if let Some((effect, name)) = witness_decision.filter(|(effect, name)| {
        player_focus.is_some_and(|(d, _)| effect.source > d.source)
            && witnessed_change
                .as_ref()
                .is_none_or(|(at, _)| *at <= effect.source)
            && lead
                .as_ref()
                .is_none_or(|(source, _)| effect.source >= *source)
            && last_speaker.is_some_and(|actor| &actor.name == *name)
    }) {
        last_change = Some(format!("{name} · {}", effect.detail));
        lead_speaker = Some(name.clone());
        let next = match effect.title.as_str() {
            "Witness keeps the account verbal" => {
                "Decide whether to explain what the movement meant to you.".to_owned()
            }
            "Witness considers the demonstration" => {
                format!("Decide whether to ask {name} to demonstrate.")
            }
            _ => format!("Decide what to do with {name}’s demonstration."),
        };
        lead = Some((effect.source, next));
    }
    let latest_division = latest_division
        .filter(|(work, _)| !engine.assessment_fulfills_practical_role(work, &observed));
    let original_proposal = latest_division.and_then(|(work, _)| {
        let proposal = original_work_proposals.get(&work.origin)?;
        (proposal.still_matches(work)
            && player_parts.get(&work.origin).copied() == Some(proposal.player_task))
            .then(|| proposal.label(work.origin))
    });
    // A new firsthand account can become the last change while an earlier
    // counteroffer or delivered question is still unanswered.
    if let Some((work, kind)) = latest_division {
        if goal.is_none() && watch.is_none() && assignment.is_none() {
            if let Some(d) = direction.filter(|d| d.source == work.source) {
                last_change = Some(d.decision.clone());
                lead = Some((d.source, d.next.clone()));
                lead_speaker = None;
            }
        }
        // The player can recall a witnessed start or a spoken report. A private
        // checkpoint cannot advance this card while the player is away.
        if matches!(work.step.as_str(), "cover" | "reported")
            && (player_focus.is_some() || watch.is_none() && assignment.is_none())
            && goal.is_none_or(|g| g.status == CreatorGoalStatus::Active && g.source <= work.source)
            && direction.is_none_or(|d| d.source <= work.source)
            && witnessed_change
                .as_ref()
                .is_none_or(|(at, _)| *at <= work.source)
            && lead.as_ref().is_none_or(|(at, _)| *at <= work.source)
        {
            let action = if work.step == "cover" {
                "took the post"
            } else {
                "reported back"
            };
            last_change = Some(format!("{} {action}. “{}”", work.speaker, work.answer));
            let next = player_parts.get(&work.origin).map_or_else(
                || format!("Decide what to do with {}’s account.", work.speaker),
                |part| {
                    original_proposal.clone().unwrap_or_else(|| format!("Your agreed part: {part}."))
                },
            );
            lead = Some((work.source, next));
            lead_speaker = None;
        }
        let part = player_parts
            .get(&work.origin)
            .map(|task| {
                original_proposal.clone().unwrap_or_else(|| format!("Your part is “{task}”."))
            });
        if (matches!(
            work.step.as_str(),
            "inspect_relay" | "decide_relay" | "reinspect_relay"
        ) || work.step.ends_with("_place_relay"))
            && direction.is_none_or(|d| d.source <= work.source)
            && lead.as_ref().is_none_or(|(at, _)| *at <= work.source)
        {
            if let Some((_, change)) = witnessed_change
                .as_ref()
                .filter(|(at, _)| *at == work.source)
            {
                last_change = Some(change.clone());
            }
        }
        let relay_decision = work.relay.as_ref().and_then(|relay| {
            let issuer = &relay.issuer;
            let recipient = &relay.recipient;
            let subject = &relay.subject;
            if let Some(place) = &relay.place_offer {
                let holder = &place.holder;
                if place.returned { return None; }
                return Some(if let Some(cue) = &place.return_signal {
                    if place.awaiting_signal {
                        format!("The person has come back. {holder} is holding their place and waiting for your signal, “{cue}”.")
                    } else {
                        format!("{holder} is holding a place. You agreed to say “{cue}” when you recognize the returning person.")
                    }
                } else if let Some(recognizer) = &place.assigned_to {
                    format!("{recognizer} will recognize the person on return. Their place is held by {holder}.")
                } else if place.volunteer.is_some() {
                    format!("One person left with a place held by {holder}. Who will recognize them when they return?")
                } else if place.public_source.is_some() {
                    format!("One person chose to stay. Decide whether to make {holder}’s offer to anyone else.")
                } else if place.agreed {
                    format!("{holder} agreed to hold one place. Decide whether to tell the people waiting.")
                } else if kind == CreatorGameplayKind::Declined {
                    format!("{holder} declined the proposed terms. Decide whether to offer different ones.")
                } else {
                    format!("{holder} has an idea for the people waiting. Decide whether to ask for terms.")
                });
            }
            Some(match work.step.as_str() {
                "permit_relay" => format!("{issuer} gave you permission to tell {recipient} about the {subject}. Decide whether to pass on the account."),
                "decline_relay" => format!("{issuer} wants to keep the account about the {subject} private."),
                "deliver_relay" => format!("{recipient} heard {issuer}’s account from you. You can ask what it changes for {recipient}."),
                "act_on_relay" if relay.next_task.is_some() =>
                    format!("{recipient} offered to check the {}. Decide whether to ask them to start.", relay.next_task.as_deref()?),
                "act_on_relay" if witnessed_change.as_ref().is_some_and(|(at, _)| *at == work.source) =>
                    format!("You can follow up with {recipient} about the {subject}."),
                "act_on_relay" => format!("After hearing {issuer}’s account from you, {recipient} said “{}”", work.answer),
                "begin_relay" => format!("{recipient} has started checking the {}. You can ask what they find.", relay.next_task.as_deref()?),
                "inspect_relay" => format!("Decide what to do with {recipient}’s finding about the {}.", relay.next_task.as_deref()?),
                "reinspect_relay" => format!("Decide what to do after {recipient}’s second look at the {}.", relay.next_task.as_deref()?),
                "decide_relay" if kind == CreatorGameplayKind::Declined =>
                    format!("Decide whether to suggest different terms to {recipient}."),
                "decide_relay" if work.choice.as_deref() == Some("better_view") =>
                    format!("{recipient} agreed to another look at the {}. Decide whether to go ahead.", relay.next_task.as_deref()?),
                "decide_relay" if work.choice.as_deref() == Some("second_opinion") =>
                    "Decide who else you would like to ask.".to_owned(),
                "decide_relay" => format!("Decide when to check back with {recipient}."),
                _ => return None,
            })
        });
        let helper_job = helper_task_for_reader(&work.helper_task);
        let player_job = Engine::reciprocal_task(&work.player_task);
        let open = match (work.step.as_str(), work.recipient.as_ref()) {
            ("accept", _) => {
                let terms = original_proposal.clone()
                    .unwrap_or_else(|| format!("Your part is “{}”.", work.player_task));
                Some(if let Some(job) = &helper_job {
                    format!("{} agreed to {job}. {terms}", work.helper)
                } else {
                    format!("{} agreed to “{}”. {terms}", work.helper, work.helper_task)
                })
            }
            ("counter", _) => Some(format!(
                "{} is waiting to hear whether their terms work for you.",
                work.helper
            )),
            ("carry", Some(recipient)) => Some(format!(
                "{recipient} heard {}’s question. Their decision is still open.",
                work.helper
            )),
            ("choose", Some(recipient)) if Engine::open_preference(work, recipient) =>
                Some(format!("{recipient} asked “{}”", work.answer)),
            ("choose", Some(recipient)) => Some(format!("{recipient} answered “{}”", work.answer)),
            ("cover" | "reported", _) => Some(format!(
                "{} took the post to {}.",
                work.helper, work.helper_task
            )),
            _ => None,
        };
        if work.step == "accept" && work.recipient.is_none()
            && !work.helper_task.ends_with(" for yourself")
            && (helper_job.is_some() || player_job.is_some())
        {
            if let Some((_, summary)) = lead.as_mut().filter(|(source, _)| *source == work.source) {
                let job = helper_job.as_deref().unwrap_or(&work.helper_task);
                *summary = format!("{} agreed to {job}.", work.helper);
                if original_proposal.is_none() && !work.player_task.is_empty() {
                    let part = player_job.as_deref().unwrap_or(&work.player_task);
                    summary.push_str(&format!(" Your part: {part}."));
                }
            }
        } else if work.step == "accept" && work.helper_task.ends_with(" for yourself") {
            if let Some((_, summary)) = lead.as_mut().filter(|(source, _)| *source == work.source) {
                let helper = work.helper_task.trim_end_matches(" for yourself");
                *summary = if original_proposal.is_some() {
                    format!("{} agreed to {helper}.", work.helper)
                } else {
                    format!("{} agreed to {helper}. Your part: {}.", work.helper, work.player_task)
                };
            }
        }
        let lead_covers_stage = lead
            .as_ref()
            .is_some_and(|(source, _)| *source == work.source);
        // Older archives recorded a clarification as a recipient answer.
        // Project the open question without rewriting that historical event
        // or obscuring a newer goal, lead, or witnessed change.
        if lead_covers_stage && Engine::open_preference(work, &work.speaker) {
            lead = Some((work.source, "The choice is still open. You can name the object or change the plan.".to_owned()));
            lead_speaker = None;
            if direction.is_none_or(|d| d.source <= work.source)
                && witnessed_change.as_ref().is_none_or(|(at, _)| *at <= work.source)
            {
                last_change = Some(format!("{} asked “{}”", work.speaker, work.answer));
            }
        }
        let open = if let Some(decision) = relay_decision {
            // The permission or decision still applies when a later conversation
            // becomes the last change. The words alone never finish a physical job.
            if lead_covers_stage {
                lead = None;
            }
            Some(decision)
        } else if matches!(
            work.step.as_str(),
            "carry" | "choose" | "cover" | "reported"
        ) {
            // The latest conversation can replace a lead without releasing the
            // player's part of an earlier agreement. Only reuse terms heard on this fork.
            let part = part.filter(|_| {
                !matches!(work.step.as_str(), "cover" | "reported") || !lead_covers_stage
            });
            match (lead_covers_stage, part, open) {
                (true, part, _) => part,
                (false, Some(part), Some(pending)) => Some(format!("{pending} {part}")),
                (_, _, open) => open,
            }
        } else if work.step == "accept" && lead_covers_stage && original_proposal.is_some() {
            // A same-turn helper reply still leaves the player's referenced
            // proposal useful. Keep it in its labelled, separate thread.
            original_proposal.clone()
        } else {
            open.filter(|_| !lead_covers_stage)
        };
        if let Some(thread) = open {
            if goal.is_none_or(|g| g.status == CreatorGoalStatus::Active && g.source <= work.source)
                && waiting.is_none()
            {
                waiting = Some(thread);
            } else {
                remaining.push((work.source, thread));
            }
        }
    }
    // A completed lesson is more recent than the proposed division of
    // work it fulfilled. Keep active objectives and other promises in
    // their own fields, and only use progress the player witnessed.
    if let Some(advancement) = creator
        .advancement
        .as_ref()
        .filter(|_| assignment.is_none() && watch.is_none())
    {
        let known_change = advancement.last_source.filter(|source| {
            observed.contains(source)
                && direction.is_none_or(|d| d.source <= *source)
                && latest_division.is_none_or(|(work, _)| work.source <= *source)
                && witnessed_change
                    .as_ref()
                    .is_none_or(|(at, _)| *at <= *source)
        });
        if known_change.is_some() {
            last_change.clone_from(&advancement.last_change);
        }
        if let Some(source) = advancement.training_source.filter(|source| {
            observed.contains(source)
                && advancement.performance_source.is_none()
                && direction.is_none_or(|d| d.source <= *source)
                && lead.as_ref().is_none_or(|(at, _)| *at <= *source)
        }) {
            lead = Some((
                source,
                format!(
                    "Use {} at {} when you are ready.",
                    advancement.ability, advancement.assignment_place
                ),
            ));
            lead_speaker = None;
        }
    }
    // A witnessed pause is the latest lead only while the same duty remains
    // open. The agreement's original words still belong in its source record.
    if let Some((work, _)) =
        latest_division.filter(|(work, _)| work.step == "accept" && work.recipient.is_none())
    {
        let hold = visible
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| observed.contains(&event.sequence()))
            .find_map(|event| {
                let Effect::CreatorDialogue(fx) = event.outcome() else {
                    return None;
                };
                fx.gameplay.iter().find(|effect| {
                    matches!(
                        effect.title.as_str(),
                        "Duty on hold"
                            | crate::engine::DUTY_EVENT
                            | crate::engine::DUTY_EVENT_RELEASED
                    ) && effect.agreement == Some(work.source)
                })
            })
            .filter(|effect| effect.title != crate::engine::DUTY_EVENT_RELEASED);
        if let Some(hold) = hold.filter(|effect| {
            direction.is_none_or(|direction| direction.source <= effect.source)
                && lead.as_ref().is_none_or(|(source, _)| *source <= effect.source ||
                    visible.iter().rev().flat_map(|receipt| receipt.events().iter()).any(|event| {
                        event.sequence() == *source && matches!(event.outcome(), Effect::CreatorDialogue(turn)
                            if turn.gameplay.iter().any(|step| step.agreement == Some(effect.source)
                                && matches!(step.title.as_str(), "Duty pause recalled" | "Duty timing discussed"
                                    | "Duty condition recalled" | "Pending sightline discussed")))
                    }))
                && witnessed_change.as_ref().is_none_or(|(source, _)| *source <= effect.source)
        }) {
            let task = Engine::work_action_for_helper(&work.helper_task, &work.helper);
            let job = helper_task_for_reader(task);
            let task = job.as_deref().unwrap_or(task);
            let next = match engine.duty_event_for_player(work.source, &work.helper) {
                Some((condition, false)) => {
                    last_change = Some(format!("{} agreed to wait until {condition}.", work.helper));
                    format!("{} will {task} after that happens and you give the cue.", work.helper)
                }
                Some((condition, true)) => {
                    last_change = Some(format!("The condition for {}’s check has happened: {condition}.", work.helper));
                    format!("Choose when to ask {} to {task}.", work.helper)
                }
                None => {
                    last_change = Some(format!("{} is waiting before doing their part.", work.helper));
                    format!("Choose when to ask {} to {task}.", work.helper)
                }
            };
            lead = Some((hold.source, next));
            lead_speaker = None;
        }
    }
    // A player may do their part while a partner is still waiting. Use
    // the question they actually heard, only at that turn's exact boundary.
    // An assent, another hold or a different conversation retires it.
    if let Some((work, _)) = latest_division.filter(|(work, _)| work.step == "accept") {
        let timing = visible.last().and_then(|receipt| {
            let (_, speaker, _) = receipt.request().intent.addressed_dialogue()?;
            let actor = state.actors.get(speaker)?;
            let Effect::Said(reply) = receipt.events().last()?.outcome() else {
                return None;
            };
            if actor.name != work.helper || &reply.speaker != speaker
                || !reply.audience.contains(player) || actor.location != *location
                || !Engine::checks_task_timing(
                    Engine::work_action_for_helper(&work.helper_task, &work.helper), &reply.text)
            {
                return None;
            }
            receipt.events().iter().find_map(|event| {
                let Effect::CreatorDialogue(turn) = event.outcome() else { return None; };
                let [step] = turn.gameplay.as_slice() else { return None; };
                if step.title != "Player followed through" || step.agreement != Some(work.source)
                    || step.source != event.sequence() || !event.witnesses().contains(player)
                    || !event.witnesses().contains(speaker) {
                    return None;
                }
                Some((step.source, step.demonstration.as_ref()?, &reply.text))
            })
        });
        if let Some((source, motion, question)) = timing {
            last_change = Some(motion.clone());
            lead = Some((source, format!("{} asked “{}”", work.helper, question)));
            lead_speaker = None;
        }
    }
    // The recipient's reply to a report is newer than the incident being
    // reported. Keep other outstanding agreements, but show the question
    // the player actually left with, from their own visible branch.
    if let Some(receipt) = visible.last() {
        if let Some((_, speaker, _)) = receipt.request().intent.addressed_dialogue() {
            let report = receipt.events().iter().find_map(|event| {
                let Effect::CreatorDialogue(fx) = event.outcome() else {
                    return None;
                };
                fx.gameplay.iter().find(|g| {
                    matches!(
                        g.title.as_str(),
                        "Heard the player's account"
                            | "Passed on the visitor's account"
                            | "Agreed to wait before sharing"
                            | "Source of the relayed account"
                            | "Views compared"
                            | "Comparison recalled"
                            | "Witness recalls trial"
                            | "Witness offers a handoff"
                            | "Handoff scope confirmed"
                            | "Witness signs the handoff"
                            | "Possible fixed reference"
                            | "Comparison awaiting observation"
                            | "Player reports comparison"
                            | "Player reports trial sighting"
                            | "Unsigned account awaiting recipient"
                            | "Unsigned delivery awaits recipient"
                            | "Unsigned account delivered"
                            | "Shared their own preference"
                            | "In their own words"
                            | "Answered a witnessed choice"
                            | "Source of the personal choice"
                            | "Kept the preference private"
                            | "View check discussed"
                            | "Observer move discussed"
                            | "Observer suggests another spot"
                            | "Observer alternative paused"
                            | "Observer check awaits witness"
                            | "View checked from position"
                            | "View check paused"
                            | "Account of the view check"
                    )
                })
            });
            let answer = receipt
                .events()
                .last()
                .and_then(|event| match event.outcome() {
                    Effect::Said(claim)
                        if &claim.speaker == speaker && claim.audience.contains(player) =>
                    {
                        Some(claim)
                    }
                    _ => None,
                });
            if let (Some(report), Some(answer), Some(person)) =
                (report, answer, state.actors.get(speaker))
            {
                // Use the witnessed reply itself. The gameplay summary can
                // already contain the speaker's name, and a settled preference
                // is not another task. Preserve any separate open obligation.
                if matches!(report.title.as_str(), "In their own words" | "Answered a witnessed choice")
                    && observed.contains(&report.source)
                    && lead.as_ref().is_some_and(|(source, _)| *source == report.source)
                    && answer.source == engine.revision()
                {
                    lead = Some((report.source, answer.text.clone()));
                    lead_speaker = Some(person.name.clone());
                }
                let attribution = format!("You told me, “{}.”", report.detail);
                let summary = match report.title.as_str() {
                    "Heard the player's account" => Some(format!("You told {}: “{}.”", person.name, report.detail)),
                    "Agreed to wait before sharing" => Some(format!("{} agreed to wait before passing on your report.", person.name)),
                    "Passed on the visitor's account" => answer.audience.iter().filter(|id| *id != player)
                        .find_map(|id| state.actors.get(id)).map(|recipient|
                            format!("{} heard your report from {}.", recipient.name, person.name)),
                    "Source of the relayed account" => Some(format!("{} explained where the account came from.",person.name)),
                    "Views compared" => Some(format!("{} watched both hand positions. What changed beyond the gesture is still unknown.", person.name)),
                    "Comparison recalled" => Some(format!("{} recalled both views and what they could establish.", person.name)),
                    "Witness recalls trial" => Some(format!("{} described what they witnessed in the test.", person.name)),
                    "Witness offers a handoff" => Some(format!("{} offered to put their name to the account. Decide whether to accept.", person.name)),
                    "Handoff scope confirmed" => Some(format!("{} can sign for the check they actually made. The decision is yours.", person.name)),
                    "Witness signs the handoff" => Some(format!("{} signed the account of the test.", person.name)),
                    "Possible fixed reference" => Some(format!("{} suggested a way to compare positions.", person.name)),
                    "Comparison awaiting observation" => Some(format!("{} carried out their part and is waiting for your observation.", person.name)),
                    "Player reports comparison" => Some(format!("You reported that {}.", report.detail)),
                    "Player reports trial sighting" => Some(format!("You told {}: “{}.”", person.name, report.detail)),
                    "Unsigned account awaiting recipient" => Some(format!("{} is waiting to hear who should get the unsigned account.", person.name)),
                    "Unsigned delivery awaits recipient" => Some(format!("{} still needs to speak with the recipient.", person.name)),
                    "Shared their own preference" => answer.audience.iter().filter(|id| *id != player)
                        .find_map(|id| state.actors.get(id)).map(|recipient|
                            format!("{} told {} what they’d prefer.", person.name, recipient.name)),
                    "Source of the personal choice" => Some(format!("{} explained who told them about the choice.", person.name)),
                    "Kept the preference private" => Some(format!("{} chose to keep their preference private.", person.name)),
                    "View check discussed" if report.kind == CreatorGameplayKind::Agreed =>
                        Some(format!("{} agreed to check {} from their position.", person.name, report.detail)),
                    "View check discussed" =>
                        Some(format!("{} asked to wait before checking {}.", person.name, report.detail)),
                    "Observer move discussed" if report.kind == CreatorGameplayKind::Agreed =>
                        Some(format!("{} agreed to move and check {}.", person.name, report.detail)),
                    "Observer move discussed" =>
                        Some(format!("{} preferred to stay put for the check.", person.name)),
                    "Observer suggests another spot" =>
                        Some(format!("{} suggested a different place to check.", person.name)),
                    "Observer alternative paused" =>
                        Some(format!("{} is waiting for you to choose a place for the check.", person.name)),
                    "Observer check awaits witness" =>
                        Some(format!("{} is waiting for {} before making the check.", person.name, report.detail)),
                    "View checked from position" =>
                        Some(format!("{} checked from their position. The view is still uncertain.", person.name)),
                    "View check paused" => Some(format!("{} is waiting before making the check.", person.name)),
                    "Account of the view check" => Some(format!("{} explained what the check could establish.", person.name)),
                    "Unsigned account delivered" => answer.audience.iter().filter(|id| *id != player)
                        .find_map(|id| state.actors.get(id)).map(|recipient|
                            format!("{} heard {}’s unsigned account.", recipient.name, person.name)),
                    _ => None,
                };
                if let Some(summary) = summary {
                    last_change = Some(summary);
                    let reaction = answer
                        .text
                        .strip_prefix(&attribution)
                        .unwrap_or(&answer.text)
                        .trim();
                    let next = if report.title == "Comparison awaiting observation" {
                        reaction
                            .rsplit_once(". ")
                            .map_or(reaction, |(_, question)| question)
                    } else {
                        reaction
                    };
                    lead = Some((report.source, next.to_owned()));
                    lead_speaker = Some(person.name.clone());
                }
            }
        }
    }
    // Comparing two reports closes the request for the earlier observation.
    // A new agreement, finding or goal can still take over the card.
    let readings = visible.iter().rev().find_map(|receipt| {
        let (_, speaker, _) = receipt.request().intent.addressed_dialogue()?;
        let person = state.actors.get(speaker)?;
        let compared = receipt.events().iter().find_map(|event| {
            let Effect::CreatorDialogue(turn) = event.outcome() else {
                return None;
            };
            if !observed.contains(&event.sequence())
                || !turn
                    .gameplay
                    .iter()
                    .any(|effect| effect.title == "Player’s earlier reading")
            {
                return None;
            }
            turn.gameplay
                .iter()
                .find(|effect| effect.title == "What the trial can show")
        })?;
        Some((compared.source, &person.name))
    });
    if let Some((source, person)) = readings.filter(|(source, _)| {
        lead.as_ref().is_none_or(|(next, _)| next <= source)
            && goal.is_none_or(|g| g.status == CreatorGoalStatus::Active && g.source <= *source)
            && direction.is_none_or(|d| d.source <= *source)
            && latest_division.is_none_or(|(work, _)| work.source <= *source)
            && witnessed_change
                .as_ref()
                .is_none_or(|(change, _)| change <= source)
    }) {
        last_change = Some(format!(
            "{person} compared your two readings. The cause is still uncertain."
        ));
        lead = Some((
            source,
            "Decide whether to share the readings or make another check.".into(),
        ));
        lead_speaker = None;
    }
    if let Some((position, source)) =
        engine.latest_scene_position(player, &BTreeSet::from([player.clone()]))
    {
        let posture = visible
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|event| event.sequence() > source)
            .filter(|event| observed.contains(&event.sequence()))
            .find_map(|event| {
                let Effect::CreatorDialogue(fx) = event.outcome() else {
                    return None;
                };
                fx.gameplay.iter().find(|effect| {
                    effect.title == "Posture witnessed" && effect.agreement == Some(source)
                })
            });
        let newest = posture.map_or(source, |effect| effect.source);
        if lead.as_ref().is_none_or(|(next, _)| *next <= newest) {
            let company = position
                .actors
                .iter()
                .find(|actor| *actor != player)
                .and_then(|actor| state.actors.get(actor));
            last_change = Some(company.map_or_else(
                || format!("You went to {}.", position.anchor),
                |person| format!("You and {} went to {}.", person.name, position.anchor),
            ));
            if let Some(posture) = posture {
                last_change = Some(posture.detail.clone());
            }
            lead = Some((
                newest,
                format!("Decide what to check from {}.", position.anchor),
            ));
            lead_speaker = None;
        }
    }
    if let Some((check, person)) = engine.open_view_check_for_player() {
        let timing = engine.observer_event_for_player(check.source, person);
        let answered_question = lead.as_ref().is_some_and(|(next, _)| {
            visible.iter().rev().flat_map(|receipt| receipt.events().iter().rev()).any(|event| {
                event.sequence() == *next && matches!(event.outcome(), Effect::CreatorDialogue(dialogue)
                    if dialogue.gameplay.iter().any(|effect| effect.source == *next
                        && (matches!(effect.title.as_str(),
                            "Current scene position" | "View from the current position" | "Witness recalls posture")
                            || effect.title == "Account of the view check" && effect.agreement == Some(check.source))))
            })
        });
        let plan_source = timing
            .as_ref()
            .map_or(check.source, |(_, source, _)| *source);
        if answered_question || lead.as_ref().is_none_or(|(next, _)| *next <= plan_source) {
            let (summary, next) = match check.title.as_str() {
                "Observer suggests another spot" => (
                    format!("{person} suggested checking {}.", check.detail),
                    "Decide whether to use the suggested spot.".into(),
                ),
                "Observer move discussed" => (
                    format!("{person} agreed to move and check {}.", check.detail),
                    format!("Decide when {person} should move."),
                ),
                _ => (
                    format!(
                        "{person} agreed to check {} from their position.",
                        check.detail
                    ),
                    format!("Decide when {person} should look."),
                ),
            };
            let waiting_for_cue = visible
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .any(|event| {
                    event.sequence() == check.source
                        && matches!(event.outcome(), Effect::CreatorDialogue(dialogue)
                    if dialogue.gameplay.iter().any(|effect| effect.title == "View check paused"
                        && effect.agreement == Some(check.source)))
                });
            last_change = Some(summary);
            let next = if let Some(witness) = engine.waits_for_observer_witness(check.source) {
                format!("Ask {witness} whether they’re ready for the check.")
            } else if let Some((condition, _, seen)) = timing {
                if seen {
                    format!("{person} is ready to check. Decide when to give the cue.")
                } else {
                    format!("{person} is waiting until {condition}.")
                }
            } else if waiting_for_cue {
                format!("{person} is waiting for your cue.")
            } else {
                next
            };
            lead = Some((plan_source, next));
            lead_speaker = Some(person.to_owned());
        }
    }
    // A reply can follow the arrival without superseding it. Scan past plain
    // exchanges, but another material event ends the arrival's priority.
    let arrival = visible
        .iter()
        .rev()
        .find(|receipt| !receipt.events().iter().all(is_plain_speech))
        .and_then(|receipt| {
            let events = receipt.events();
            events.windows(2).enumerate().find_map(|(index, pair)| {
                let event = &pair[1];
                if !is_witnessed_arrival(&pair[0], event)
                    || !events[index + 2..].iter().all(is_plain_speech)
                {
                    return None;
                }
                let Effect::Moved { actor, to, .. } = event.outcome() else {
                    return None;
                };
                let visitor = state.actors.get(actor)?;
                (to == location && visitor.alive && visitor.location == *location)
                    .then_some((event.sequence(), &visitor.name))
            })
        });
    if let Some((source, person)) = arrival {
        last_change = Some(format!("{person} arrived."));
        if !closed
            && waiting.is_none()
            && open.is_none()
            && lead.as_ref().is_none_or(|(prior, _)| *prior <= source)
        {
            lead = Some((source, format!("You can speak with {person} here.")));
            lead_speaker = None;
        }
    }
    // Another conversation can change the latest reply while a witnessed
    // trial is still waiting for the player's cue.
    if let Some((source, speaker, detail, stage)) = active_trial {
        let notice = trial_summary.map_or_else(
            || format!("Trial {stage} with {speaker}. “{detail}”"),
            |setup| format!("Trial {stage} with {speaker}. {setup}"),
        );
        if waiting.is_none() {
            waiting = Some(notice);
        } else {
            remaining.push((source, notice));
        }
        if lead
            .as_ref()
            .is_some_and(|(at, text)| *at < source || (*at == source && text == detail))
        {
            lead = None;
            lead_speaker = None;
        }
    }
    // An invitation can remain unanswered while the player tries out a
    // staging idea. Keep its terms separate from what just happened.
    if let Some((_, change)) = audience_change.filter(|(at, _)| {
        direction.is_some_and(|d| d.source == *at)
            && witnessed_change.as_ref().is_none_or(|(s, _)| s <= at)
            && creator
                .advancement
                .as_ref()
                .and_then(|a| a.last_source)
                .is_none_or(|s| s <= *at)
            && latest_division.is_none_or(|(work, _)| work.source <= *at)
    }) {
        last_change = Some(change);
    }
    // Keep the goal, newest earned change and invitation intact when a
    // factual interruption has become the most recent exchange.
    if let Some((source, question)) = engine.pending_rehearsal()
        .filter(|(source, _)| !closed && observed.contains(source))
    {
        if let Some(prior) = waiting.replace(question) {
            if !remaining.iter().any(|(_, text)| text == &prior) {
                remaining.push((source, prior));
            }
        }
    }
    remaining.sort_by_key(|(source, _)| std::cmp::Reverse(*source));
    // Only the invitation itself can have created this implicit goal.
    // Preserve any independently stated goal, even if the same person joined.
    let visiting = player_focus.and_then(|(direction, goal)| {
        let (id, partner) = direction
            .partners
            .iter()
            .find(|(_, partner)| partner.source == goal.source && partner.terms == goal.title)?;
        if goal.status == CreatorGoalStatus::Active {
            if let Some(aim) = stated_aim.or(plan_question).or(demonstrated_idea) {
                return Some(aim.to_owned());
            }
        }
        if &partner.location != location || !engine.visiting_companion(id) {
            return None;
        }
        let companion = &state.actors.get(id)?.name;
        // A one-visit invitation may only be the means of reaching the
        // person we agreed to ask. On arrival prefer the player's part
        // to the invitation's destination and incidental dialogue. Use the
        // helper's current view: the acceptance was at a different place.
        if let Some((work, _)) = latest_division.filter(|(work, _)| {
            work.step == "accept" && work.source < partner.source
                && work.helper == *companion && work.recipient.is_some()
                && engine.witnessed_division(id, &BTreeSet::from([id.clone()]))
                    .is_some_and(|current| current.source == work.source && current.recipient_here)
        }) {
            if let Some(part) = player_parts.get(&work.origin) {
                return Some(original_proposal.clone()
                    .unwrap_or_else(|| format!("Your part is to {part}")));
            }
        }
        // An invitation can be a means to an earlier joint plan. Once
        // the message reaches its recipient, keep the player's own part
        // visible instead of asking the player to make the same trip again.
        if let Some((work, _)) = latest_division.filter(|(work, _)| {
            work.source > partner.source && work.origin < partner.source
                && matches!(work.step.as_str(), "carry" | "choose" | "perform" | "player_part")
                && messengers.get(&work.origin).copied() == Some(companion.as_str())
        }) {
            if let Some(part) = player_parts.get(&work.origin) {
                return Some(if work.step == "player_part" {
                    format!("You played your part with {}", work.speaker)
                } else {
                    original_proposal.clone().unwrap_or_else(|| part.to_string())
                });
            }
        }
        let purpose = partner
            .terms
            .split_once(" to ")
            .map(|(_, purpose)| purpose.trim());
        let visit = match purpose.filter(|text| !text.is_empty()) {
            Some(purpose) => format!("Visit with {companion} to {purpose}"),
            None => format!("Visit with {companion}"),
        };
        // An ordinary shared task can still be open during the visit. Keep
        // the destination without implying the new audience knows the plan.
        if !closed {
            if let Some((work, _)) = latest_division.filter(|(work, _)| {
                work.step == "accept"
                    && work.source < partner.source
                    && work.helper == *companion
                    && work.recipient.is_none()
                    && !work.player_task.trim().is_empty()
                    && engine
                        .witnessed_division(id, &BTreeSet::from([id.clone()]))
                        .is_some_and(|current| current.source == work.source)
            }) {
                let terms = original_proposal.clone()
                    .unwrap_or_else(|| format!("Your part is “{}”", work.player_task));
                return Some(format!("{visit} · {terms}"));
            }
        }
        Some(visit)
    });
    Ok(Some(EpisodeRecap {
        scope: engine.scope().clone(),
        revision: engine.revision(),
        location: location.clone(),
        speaker: last_speaker.map(|a| a.name.clone()),
        goal: visiting
            .or_else(|| player_focus.map(|(_, g)| g.title.clone()))
            .or_else(|| watch.map(|w| w.name.clone()))
            .or_else(|| assignment.map(|j| j.name.clone()))
            .or_else(|| goal.map(|g| g.title.clone()))
            .or_else(|| {
                if let Some((source, _, aim)) = view_aim {
                    if practical
                        .as_ref()
                        .is_some_and(|p| p.summary.source == source)
                        && lead.as_ref().is_some_and(|(at, _)| *at == source)
                    {
                        return Some(aim.to_owned());
                    }
                }
                let (id, aim) = trial_aim?;
                let (_, speaker, _, _) = active_trial?;
                (state.actors.get(id)?.name == *speaker).then(|| aim.to_owned())
            }),
        completed: closed
            || player_focus.is_none()
                && watch.map_or_else(
                    || {
                        assignment.map_or_else(
                            || goal.is_some_and(|g| g.status == CreatorGoalStatus::Completed),
                            |j| j.completed,
                        )
                    },
                    |w| w.outcome.is_some(),
                ),
        waiting,
        last_change,
        other_business: remaining.into_iter().map(|(_, text)| text).collect(),
        lead_speaker,
        lead_source: lead.as_ref().map(|(source, _)| *source),
        lead: lead.map(|(_, text)| text),
    }))
}
