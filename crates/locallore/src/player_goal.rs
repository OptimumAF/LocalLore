//! Player-confirmed goals for the Lantern Quay adventure. The step rules read
//! validated world actions and write evidence only as part of accepted turns.

use crate::contracts::{
    Claim, Command, Effect, Error, Item, Projection, Seed, TransferEvidence, MAX_TEXT_BYTES,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod field_places;
mod frontier_jobs;
mod frontier_travel;
mod skill_exchange;

const FERRY_LINE: &str = "ferry-line";
const LASHED_TOWER: &str = "secure-tower-with-ferry-line";
const ASK_OREN_PASSAGE: &str = "ask-oren-passage";
pub(crate) const PERSONAL_REPORT: &str = "personal-report";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum PlayerGoalFamily {
    Passage,
    Tower,
    Recover,
    Teach,
    Inquiry,
    Personal,
    Survey,
    Commission,
    Fieldwork,
    Learn,
    Work,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum PlayerGoalRules {
    LanternV2,
    LanternV3,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum PlayerGoalAction {
    Start {
        text: String,
        family: PlayerGoalFamily,
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rules: Option<PlayerGoalRules>,
    },
    Revise {
        text: String,
        family: PlayerGoalFamily,
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rules: Option<PlayerGoalRules>,
    },
    Abandon {},
    Confirm {},
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerGoalStatus {
    Active,
    Completed,
    Abandoned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerGoalChange {
    Started,
    Revised,
    Abandoned,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerGoalProgress {
    pub id: String,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerGoal {
    pub text: String,
    pub family: PlayerGoalFamily,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<PlayerGoalRules>,
    pub status: PlayerGoalStatus,
    pub started_at: u64,
    pub updated_at: u64,
    pub progress: Vec<PlayerGoalProgress>,
}

impl PlayerGoal {
    fn has(&self, id: &str) -> bool {
        self.progress.iter().any(|step| step.id == id)
    }

    fn record(&mut self, id: &str, source: u64, updated_at: u64, complete: bool) {
        self.progress.push(PlayerGoalProgress {
            id: id.into(),
            sequence: source,
        });
        self.updated_at = updated_at;
        if complete {
            self.status = PlayerGoalStatus::Completed;
        }
    }
}

pub(crate) fn supports(seed: &Seed) -> bool {
    seed.id == crate::lantern_adventure::SEED_ID
}

pub(crate) fn evidence(state: &Projection) -> BTreeMap<String, u64> {
    let mut evidence = state.goal_evidence.clone();
    if let Some((id, sequence)) = state.legacy_rescue_evidence {
        evidence.insert(id.into(), sequence);
    }
    if let Some(sequence) = state.legacy_beacon_evidence {
        evidence.insert("lit-beacon".into(), sequence);
    }
    evidence
}

fn passage_secured(state: &Projection) -> bool {
    [
        "secure-pier-passage",
        "secure-tower-passage",
        "passage-rescue",
    ]
    .into_iter()
    .any(|id| state.goal_evidence.contains_key(id))
}

fn supply_ferry_line(state: &mut Projection, source: u64) {
    if state.goal_evidence.contains_key(LASHED_TOWER) || state.items.contains_key(FERRY_LINE) {
        return;
    }
    state.items.insert(
        FERRY_LINE.into(),
        Item {
            owner: "oren".into(),
            quantity: 1,
            return_to: None,
            healing: false,
        },
    );
    state
        .progression_sources
        .insert(format!("item:{FERRY_LINE}"), source);
}

fn active(state: &Projection) -> Option<&PlayerGoal> {
    state
        .goal
        .as_ref()
        .filter(|goal| goal.status == PlayerGoalStatus::Active)
}

fn discovered(state: &Projection, actor: &str, fact: &str) -> bool {
    state
        .discoveries
        .get(fact)
        .is_some_and(|knowers| knowers.contains(actor))
}

fn personal_endpoint<'a>(
    state: &'a Projection,
    target: &str,
) -> Option<(&'a str, Option<&'static str>)> {
    let contact = match target {
        "mira" => "mira",
        "sable" => "sable",
        "oren" => "oren",
        "quay" => return Some(("quay", None)),
        "pier" => return Some(("pier", None)),
        "tower" => return Some(("tower", None)),
        "dry-well" => return Some(("dry-well", None)),
        _ => return None,
    };
    state
        .actors
        .get(contact)
        .filter(|actor| actor.alive)
        .map(|actor| (actor.location.as_str(), Some(contact)))
}

pub(crate) fn personal_inspection(
    id: &str,
) -> Option<(&'static str, Option<&'static str>, &'static str)> {
    match id {
        "personal-check-watch-list" => Some((
            "quay",
            Some("mira"),
            "You check the watch list at the quay.",
        )),
        "personal-check-waterline" => Some((
            "pier",
            Some("oren"),
            "You check the waterline against the pier posts.",
        )),
        "personal-check-brace" => Some((
            "tower",
            Some("sable"),
            "You examine the joints in the tower braces.",
        )),
        "personal-check-well-lining" => Some((
            "dry-well",
            None,
            "You examine the stone lining of the dry well.",
        )),
        _ => None,
    }
}

fn validate_selection(
    seed: &Seed,
    state: &Projection,
    family: PlayerGoalFamily,
    target: &str,
    text: &str,
) -> Result<(), Error> {
    use PlayerGoalFamily::*;
    let valid_target = match (family, target) {
        (Passage, "people" | "mira" | "sable" | "oren")
        | (Tower, "tower" | "beacon")
        | (Recover, "tideglass" | "brass-key")
        | (Teach, "mira" | "sable" | "oren" | "keepers")
        | (Inquiry, "mira" | "sable" | "oren") => true,
        (Inquiry, "nell") => state
            .world_facts
            .get("bellwake-keeper")
            .is_some_and(|fact| fact.known_by.contains(&seed.player)),
        (Teach | Learn | Work, _) => skill_exchange::valid_target(seed, state, family, target),
        (Personal, _) => personal_endpoint(state, target).is_some(),
        (Survey | Commission, _) => frontier_jobs::valid_target(family, target),
        (Fieldwork, _) => field_places::valid_goal_target(target),
        _ => false,
    };
    if !valid_target {
        return Err(Error::UnknownReference);
    }
    if text.len() > MAX_TEXT_BYTES {
        return Err(Error::TooLarge);
    }
    if text.trim().is_empty()
        || text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(Error::Rule);
    }
    Ok(())
}

pub(crate) fn change(
    seed: &Seed,
    state: &mut Projection,
    action: &PlayerGoalAction,
    sequence: u64,
) -> Result<Effect, Error> {
    if !supports(seed) {
        return Err(Error::Rule);
    }
    let previous = active(state);
    let (change, mut goal) = match action {
        PlayerGoalAction::Abandon {} => {
            let mut goal = previous.ok_or(Error::Rule)?.clone();
            goal.status = PlayerGoalStatus::Abandoned;
            (PlayerGoalChange::Abandoned, goal)
        }
        PlayerGoalAction::Confirm {} => {
            let mut goal = previous
                .filter(|goal| {
                    goal.family == PlayerGoalFamily::Personal && goal.has(PERSONAL_REPORT)
                })
                .ok_or(Error::Rule)?
                .clone();
            goal.status = PlayerGoalStatus::Completed;
            (PlayerGoalChange::Completed, goal)
        }
        PlayerGoalAction::Start {
            text,
            family,
            target,
            rules,
        }
        | PlayerGoalAction::Revise {
            text,
            family,
            target,
            rules,
        } => {
            validate_selection(seed, state, *family, target, text)?;
            let revising = matches!(action, PlayerGoalAction::Revise { .. });
            if previous.is_some() != revising {
                return Err(Error::Rule);
            }
            let rules = rules.or_else(|| previous.and_then(|goal| goal.rules));
            let same_approach = previous
                .filter(|previous| previous.family == *family && previous.target == *target);
            if same_approach.is_some_and(|previous| previous.text == *text) {
                return Err(Error::Rule);
            }
            let goal = if let Some(previous) =
                same_approach.filter(|_| *family != PlayerGoalFamily::Personal)
            {
                PlayerGoal {
                    text: text.clone(),
                    rules,
                    ..previous.clone()
                }
            } else {
                PlayerGoal {
                    text: text.clone(),
                    family: *family,
                    target: target.clone(),
                    rules,
                    status: PlayerGoalStatus::Active,
                    started_at: sequence,
                    updated_at: sequence,
                    progress: Vec::new(),
                }
            };
            let change = if revising {
                PlayerGoalChange::Revised
            } else {
                PlayerGoalChange::Started
            };
            (change, goal)
        }
    };
    goal.updated_at = sequence;
    if goal.status == PlayerGoalStatus::Active {
        if goal.family == PlayerGoalFamily::Fieldwork {
            field_places::update_goal(seed, state, &mut goal, sequence);
        } else if let Some((id, source)) = prior_completion(seed, state, &goal) {
            goal.record(id, source, sequence, true);
        } else {
            skill_exchange::update_goal(state, &mut goal, sequence);
        }
    }
    state.goal = Some(goal.clone());
    Ok(Effect::GoalChanged { change, goal })
}

fn prior_completion(
    seed: &Seed,
    state: &Projection,
    goal: &PlayerGoal,
) -> Option<(&'static str, u64)> {
    use PlayerGoalFamily::*;
    let id = match (goal.family, goal.target.as_str()) {
        (Survey | Commission, _) => return frontier_jobs::prior_completion(state, goal),
        (Recover, "brass-key") => {
            let transfer = state.item_transfers.get("brass-key")?;
            return (transfer.from == seed.player && transfer.to == "oren")
                .then_some(("returned-brass-key", transfer.sequence));
        }
        (Recover, "tideglass") => "recover-tideglass",
        (Tower, "beacon") if state.goal_evidence.contains_key("lit-beacon") => "lit-beacon",
        (Tower, "beacon") if goal.rules.is_some() => {
            return state
                .legacy_beacon_evidence
                .map(|source| ("lit-beacon", source))
        }
        (Tower, "tower") if state.goal_evidence.contains_key("secure-tower") => "secure-tower",
        (Tower, "tower") => LASHED_TOWER,
        _ => return None,
    };
    state.goal_evidence.get(id).map(|source| (id, *source))
}

fn personal_interaction(
    seed: &Seed,
    state: &mut Projection,
    mut goal: PlayerGoal,
    id: &str,
    sequence: u64,
) -> Result<(Effect, Option<String>), Error> {
    let (location, contact) = if id == PERSONAL_REPORT {
        if !goal
            .progress
            .iter()
            .any(|step| step.sequence > goal.started_at)
        {
            return Err(Error::Rule);
        }
        personal_endpoint(state, &goal.target).ok_or(Error::UnknownReference)?
    } else {
        let (location, contact, _) = personal_inspection(id).ok_or(Error::UnknownReference)?;
        let witness = contact.filter(|actor| {
            state
                .actors
                .get(*actor)
                .is_some_and(|other| other.alive && other.location == location)
        });
        (location, witness)
    };
    if state.actors[&seed.player].location != location {
        return Err(Error::Location);
    }
    if id != PERSONAL_REPORT {
        goal.progress.retain(|step| step.id != PERSONAL_REPORT);
        state.goal_evidence.insert(id.into(), sequence);
    }
    goal.record(id, sequence, sequence, false);
    state.goal = Some(goal);
    Ok((
        Effect::GoalInteracted { id: id.into() },
        contact.map(str::to_owned),
    ))
}

pub(crate) fn interaction(
    seed: &Seed,
    state: &mut Projection,
    id: &str,
    sequence: u64,
    after: u64,
) -> Result<(Effect, Option<String>), Error> {
    use PlayerGoalFamily::*;
    if !supports(seed) {
        return Err(Error::Rule);
    }
    if let Some(result) = skill_exchange::interaction(seed, state, id, sequence, after) {
        return result;
    }
    if let Some(result) = frontier_travel::interaction(seed, state, id, sequence) {
        return result;
    }
    if let Some(result) = field_places::interaction(seed, state, id, sequence) {
        return result;
    }
    if let Some(result) = frontier_jobs::inspect_landing(seed, state, id, sequence) {
        return result;
    }
    if let Some(result) = frontier_jobs::show_chart(seed, state, id, sequence) {
        return result;
    }
    let mut goal = active(state).ok_or(Error::Rule)?.clone();
    if goal.has(id) && id != "borrow-ferry-line" {
        return Err(Error::Rule);
    }
    if goal.family == Personal {
        return personal_interaction(seed, state, goal, id, sequence);
    }
    if matches!(goal.family, Survey | Commission) {
        return frontier_jobs::interaction(seed, state, goal, id, sequence);
    }
    let player = &state.actors[&seed.player];
    let known = |ability: &str| player.abilities.contains_key(ability);
    let knows_fact = |fact: &str| discovered(state, &seed.player, fact);
    let established = |id: &str| state.goal_evidence.contains_key(id);
    let tower_secured = established("secure-tower") || established(LASHED_TOWER);
    let has_line = |owner: &str| {
        state
            .items
            .get(FERRY_LINE)
            .is_some_and(|item| item.owner == owner && item.quantity == 1)
    };
    let lesson = (goal.family == Teach).then(|| format!("{id}:{}", goal.target));
    if lesson.as_deref().is_some_and(established) {
        return Err(Error::Rule);
    }
    let (location, contact, ready, complete) = match (goal.family, id) {
        (Passage, ASK_OREN_PASSAGE) => ("pier", Some("oren"), true, false),
        (Passage, "inspect-inner-channel") => (
            "pier",
            None,
            goal.has(ASK_OREN_PASSAGE)
                && (known("shore-signal")
                    || state
                        .items
                        .get("brass-key")
                        .is_some_and(|key| key.owner == "oren")),
            false,
        ),
        (Passage, "secure-pier-passage") => (
            "pier",
            Some("oren"),
            goal.has("inspect-inner-channel")
                && (known("shore-signal")
                    || !player.injuries.contains("cut-hand")
                    || tower_secured),
            true,
        ),
        (Passage, "ask-sable-passage") => ("tower", Some("sable"), true, false),
        (Passage, "secure-tower-passage") => (
            "tower",
            Some("sable"),
            goal.has("ask-sable-passage")
                && (state.legacy_beacon_evidence.is_some()
                    || established("lit-beacon")
                    || tower_secured),
            true,
        ),
        (Tower, "ask-sable-tower") if goal.target == "tower" => {
            ("tower", Some("sable"), true, false)
        }
        (Tower, "inspect-tower-braces") if goal.target == "tower" => ("tower", None, true, false),
        (Tower, "secure-tower") if goal.target == "tower" => (
            "tower",
            Some("sable"),
            goal.has("inspect-tower-braces")
                && (known("beacon")
                    || established("recover-tideglass")
                    || (knows_fact("beacon-mark") && goal.has("ask-sable-tower"))),
            true,
        ),
        (Tower, "borrow-ferry-line") if goal.target == "tower" => (
            "pier",
            Some("oren"),
            passage_secured(state) && has_line("oren"),
            false,
        ),
        (Tower, LASHED_TOWER) if goal.target == "tower" => (
            "tower",
            Some("sable"),
            goal.has("inspect-tower-braces") && has_line(&seed.player),
            true,
        ),
        (Recover, "recover-tideglass") if goal.target == "tideglass" => {
            ("dry-well", None, knows_fact("beacon-mark"), true)
        }
        (Teach, "teach-beacon") if goal.target == "sable" => {
            ("tower", Some("sable"), known("beacon"), true)
        }
        (Teach, "teach-shore-signal") if goal.target == "oren" => {
            ("pier", Some("oren"), known("shore-signal"), true)
        }
        (Teach, "teach-beacon" | "teach-shore-signal")
            if matches!(goal.target.as_str(), "mira" | "keepers") =>
        {
            let ability = id.strip_prefix("teach-").ok_or(Error::Rule)?;
            ("quay", Some("mira"), known(ability), true)
        }
        (Inquiry, "ask-mira") if goal.target == "mira" => ("quay", Some("mira"), true, true),
        (Inquiry, "ask-sable") if goal.target == "sable" => ("tower", Some("sable"), true, true),
        (Inquiry, "ask-oren") if goal.target == "oren" => ("pier", Some("oren"), true, true),
        (Inquiry, "ask-nell") if goal.target == "nell" => {
            (frontier_jobs::ISLE, Some("nell"), true, true)
        }
        _ => return Err(Error::UnknownReference),
    };
    if player.location != location
        || contact.is_some_and(|actor| {
            !state
                .actors
                .get(actor)
                .is_some_and(|other| other.alive && other.location == player.location)
        })
    {
        return Err(Error::Location);
    }
    if !ready {
        return Err(Error::Rule);
    }
    if id == "recover-tideglass" {
        state.items.insert(
            "tideglass".into(),
            Item {
                owner: seed.player.clone(),
                quantity: 1,
                return_to: None,
                healing: false,
            },
        );
        state
            .progression_sources
            .insert("item:tideglass".into(), sequence);
    }
    match id {
        "secure-pier-passage" | "secure-tower-passage" => supply_ferry_line(state, sequence),
        "borrow-ferry-line" => {
            let item = state.items.get_mut(FERRY_LINE).ok_or(Error::Inventory)?;
            item.owner.clone_from(&seed.player);
            item.return_to = Some("oren".into());
            state
                .progression_sources
                .insert(format!("item:{FERRY_LINE}"), sequence);
            state.item_transfers.insert(
                FERRY_LINE.into(),
                TransferEvidence {
                    from: "oren".into(),
                    to: seed.player.clone(),
                    sequence,
                    story_time: state.story_time,
                },
            );
            goal.progress.retain(|step| step.id != id);
        }
        LASHED_TOWER => {
            state.items.remove(FERRY_LINE);
            state
                .progression_sources
                .insert(format!("item:{FERRY_LINE}"), sequence);
        }
        _ => {}
    }
    if let (Teach, Some(actor), Some(ability)) = (goal.family, contact, id.strip_prefix("teach-")) {
        if !state.actors[actor].abilities.contains_key(ability) {
            state
                .actors
                .get_mut(actor)
                .ok_or(Error::UnknownReference)?
                .abilities
                .insert(ability.into(), 1);
            state
                .progression_sources
                .insert(format!("ability:{actor}:{ability}"), sequence);
        }
    }
    if let Some(lesson) = lesson {
        state.goal_evidence.insert(lesson, sequence);
    }
    state.goal_evidence.insert(id.into(), sequence);
    goal.record(id, sequence, sequence, complete);
    state.goal = Some(goal);
    Ok((
        Effect::GoalInteracted { id: id.into() },
        contact.map(str::to_owned),
    ))
}

/// Index the accepted physical results. Generated turns use the same validated
/// effects and cannot supply a goal action or an authored check-in themselves.
pub(crate) fn observe_world(
    seed: &Seed,
    state: &mut Projection,
    effect: &Effect,
    sequence: u64,
    commands: &[Command],
) {
    if !supports(seed) {
        return;
    }
    observe_personal_action(seed, state, effect, sequence);
    if let Effect::Said(claim) = effect {
        observe_passage_speech(seed, state, claim, commands);
    }
    // Later uses can be practice and cannot award another rescue.
    let Effect::AbilityUsed { actor, ability, .. } = effect else {
        return;
    };
    let player = &state.actors[actor];
    let knows_fact = |fact: &str| discovered(state, actor, fact);
    let transferred = |item: &str, recipient: &str| {
        state
            .item_transfers
            .get(item)
            .is_some_and(|evidence| evidence.from == *actor && evidence.to == recipient)
    };
    let id = match (ability.as_str(), player.location.as_str()) {
        ("beacon", "tower")
            if knows_fact("beacon-mark")
                && knows_fact("tower-lens")
                && transferred("potion", "mira") =>
        {
            "lit-beacon"
        }
        ("shore-signal", "pier")
            if knows_fact("shore-signals")
                && transferred("brass-key", "oren")
                && !player.injuries.contains("cut-hand") =>
        {
            "signaled-ferry"
        }
        _ => return,
    };
    if id == "lit-beacon" {
        state.legacy_beacon_evidence.get_or_insert(sequence);
    }
    if !passage_secured(state) {
        state.legacy_rescue_evidence.get_or_insert((id, sequence));
    }
}

fn observe_personal_action(seed: &Seed, state: &mut Projection, effect: &Effect, sequence: u64) {
    let Some(goal) = state.goal.as_mut().filter(|goal| {
        goal.family == PlayerGoalFamily::Personal
            && goal.status == PlayerGoalStatus::Active
            && sequence > goal.started_at
    }) else {
        return;
    };
    let id = match effect {
        Effect::Said(claim)
            if claim.audience.len() == 1
                && !claim.audience.contains(&seed.player)
                && claim.text.chars().any(char::is_alphanumeric)
                && !state
                    .claims
                    .iter()
                    .rev()
                    .take_while(|prior| prior.source > goal.started_at)
                    .any(|prior| {
                        prior.source < sequence
                            && prior.speaker == claim.speaker
                            && prior.audience == claim.audience
                            && prior.text.trim() == claim.text.trim()
                    }) =>
        {
            "personal-conversation"
        }
        Effect::Discovered { .. } => "personal-inspection",
        Effect::Given { .. } => "personal-help",
        Effect::Consumed { .. } => "personal-item-use",
        Effect::AbilityUsed { .. } => "personal-ability",
        Effect::Learned { .. } => "personal-learning",
        _ => return,
    };
    goal.progress
        .retain(|step| step.id != id && step.id != PERSONAL_REPORT);
    goal.record(id, sequence, sequence, false);
}

/// Credit only an accepted question with a concrete, independent passage topic.
/// Narrator prose and ambiguous follow-ups cannot open the lead.
fn observe_passage_speech(
    seed: &Seed,
    state: &mut Projection,
    claim: &Claim,
    commands: &[Command],
) {
    let Some(goal) = state.goal.as_mut().filter(|goal| {
        goal.family == PlayerGoalFamily::Passage
            && goal.rules == Some(PlayerGoalRules::LanternV3)
            && goal.status == PlayerGoalStatus::Active
            && !goal.has(ASK_OREN_PASSAGE)
    }) else {
        return;
    };
    if claim.speaker != seed.player
        || claim.audience.len() != 1
        || !claim.audience.contains("oren")
        || state.actors[&seed.player].location != "pier"
        || !state
            .actors
            .get("oren")
            .is_some_and(|oren| oren.alive && oren.location == "pier")
        || commands.iter().any(
            |command| matches!(command, Command::GoalInteraction { id, .. } if id == ASK_OREN_PASSAGE),
        )
        || !asks_about_waiting_passengers(&claim.text)
    {
        return;
    }
    goal.record(ASK_OREN_PASSAGE, claim.source, claim.source, false);
    state
        .goal_evidence
        .insert(ASK_OREN_PASSAGE.into(), claim.source);
}

pub(crate) fn frontier_custody_item(id: &str) -> bool {
    frontier_jobs::custody_item(id)
}

pub(crate) fn frontier_travel_witness(state: &Projection, id: &str) -> Option<&'static str> {
    frontier_travel::arrival_witness(state, id)
}

pub(crate) fn frontier_outcome_line(id: &str) -> Option<&'static str> {
    frontier_travel::outcome_line(id).or_else(|| frontier_jobs::narration(id))
}

pub(crate) fn skill_choices(seed: &Seed, state: &Projection) -> Vec<(String, String)> {
    skill_exchange::choices(seed, state)
}

pub(crate) fn skill_outcome_line(id: &str) -> Option<String> {
    skill_exchange::narration(id)
}

fn asks_about_waiting_passengers(text: &str) -> bool {
    let clause = text
        .trim()
        .trim_matches(['"', '“', '”'])
        .trim_end()
        .trim_end_matches('?');
    if clause.contains(['?', '!', '.', ';', '\n', '\r']) {
        return false;
    }
    let normalized = clause.to_ascii_lowercase().replace('’', "'");
    let words: Vec<_> = normalized
        .split(|ch: char| !ch.is_ascii_alphabetic() && ch != '\'')
        .filter(|word| !word.is_empty())
        .collect();
    let words = words.strip_prefix(&["oren"]).unwrap_or(&words);
    let asks = matches!(
        words,
        ["who" | "who's" | "where" | "where's" | "which", ..]
            | ["are", "there", ..]
            | ["is", "anyone" | "anybody" | "someone" | "somebody", ..]
            | [
                "can" | "could",
                "you",
                "tell",
                "me" | "us",
                "who" | "where" | "which",
                ..
            ]
            | ["tell", "me" | "us", "who" | "where" | "which", ..]
    );
    let crossing = words.windows(2).any(|pair| {
        matches!(
            pair,
            ["to", "cross"]
                | ["need" | "needs", "passage"]
                | ["way", "across"]
                | ["left", "behind"]
        )
    });
    let people_waiting = words
        .iter()
        .any(|word| matches!(*word, "stranded" | "marooned" | "passengers"))
        && words.iter().any(|word| {
            matches!(
                *word,
                "is" | "are" | "still" | "waiting" | "who's" | "where's"
            )
        });
    let far_side = words.contains(&"waiting")
        && words.windows(2).any(|pair| {
            matches!(
                pair,
                ["far" | "other" | "east", "bank" | "landing" | "steps"]
            )
        });
    asks && (crossing || people_waiting || far_side)
}

pub(crate) fn complete_from_world(
    seed: &Seed,
    state: &mut Projection,
    after: u64,
    recorded_sequence: Option<u64>,
) -> Option<Effect> {
    use PlayerGoalFamily::*;
    let mut goal = active(state)?.clone();
    let (id, source) = match (goal.family, goal.target.as_str()) {
        (Recover, "brass-key") => prior_completion(seed, state, &goal)?,
        // Unversioned goals were accepted before discovery-backed lighting could
        // complete a goal. Keep their accepted event sequences exact on replay.
        (Tower, "beacon") if state.goal_evidence.contains_key("lit-beacon") => {
            prior_completion(seed, state, &goal)?
        }
        (Tower, "beacon") if goal.rules.is_some() => ("lit-beacon", state.legacy_beacon_evidence?),
        (Tower, "tower") if state.goal_evidence.contains_key("skill-work:steady") => {
            prior_completion(seed, state, &goal)?
        }
        (Passage, "people") if goal.rules.is_some() => state.legacy_rescue_evidence?,
        _ => return None,
    };
    if source <= after {
        return None;
    }
    if goal.family == Passage {
        state.goal_evidence.insert("passage-rescue".into(), source);
        supply_ferry_line(state, source);
    }
    goal.record(id, source, recorded_sequence.unwrap_or(source), true);
    state.goal = Some(goal.clone());
    Some(Effect::GoalChanged {
        change: PlayerGoalChange::Completed,
        goal,
    })
}
