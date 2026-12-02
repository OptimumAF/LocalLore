//! Accepted survey and commission actions. Durable facts and custody are
//! established here, with the same evidence available when a goal is resumed.

use super::frontier_travel::{exchange_custody_item, record_ability, record_fact};
use super::{PlayerGoal, PlayerGoalFamily};
use crate::contracts::{
    Ability, Effect, Error, Item, Projection, Relationship, Seed, TransferEvidence,
};

pub(super) const ISLE: &str = "bellwake-isle";
const NOTES: &str = "bellwake-survey-notes";
const CHART: &str = "bellwake-survey-chart";
const OIL: &str = "bellwake-oil-crate";

const INSPECT_MOORING_SITE: &str = "inspect-bellwake-landing";
pub(super) const SAFE_MOORING: &str = "bellwake-safe-mooring";

const INSPECT_LANDING: &str = "survey-inspect-landing";
const SOUND_INLET: &str = "survey-sound-inlet";
const DRAFT_CHART: &str = "survey-draft-chart";
const SHOW_OREN: &str = "survey-show-oren";
const SHOW_SABLE: &str = "survey-show-sable";
const SHOW_NELL: &str = "survey-show-nell";
const SHARE_OREN: &str = "survey-share-oren";
const SHARE_SABLE: &str = "survey-share-sable";

const CHECK_CHANNEL: &str = "commission-check-pilot-channel";
const SHOW_PILOT: &str = "commission-show-pilot-evidence";
const NEGOTIATE_PILOT: &str = "commission-negotiate-pilot";
const SET_MARKS: &str = "commission-set-channel-marks";
const RUN_CROSSING: &str = "commission-run-pilot-crossing";
const CLOSE_PILOT: &str = "commission-close-pilot";

const INSPECT_BELFRY: &str = "commission-inspect-belfry";
const SHOW_RESTORE: &str = "commission-show-restore-evidence";
const NEGOTIATE_RESTORE: &str = "commission-negotiate-restore";
const BRACE_BELFRY: &str = "commission-brace-belfry";
const CLOSE_RESTORE: &str = "commission-close-restore";

const CHECK_STOREHOUSE: &str = "commission-check-storehouse";
const SHOW_TRADE: &str = "commission-show-trade-evidence";
const NEGOTIATE_TRADE: &str = "commission-negotiate-trade";
const COLLECT_OIL: &str = "commission-collect-oil";
const STOCK_STOREHOUSE: &str = "commission-stock-storehouse";

pub(super) const LANDING: (&str, &str) = (
    "bellwake-landing-footing",
    "The outer landing has firm footing at the third stair and loose stones below it.",
);
const INLET: (&str, &str) = (
    "bellwake-inlet-depths",
    "The sheltered inlet has a deeper west edge and a shallow sill across its mouth.",
);
const CHARTED: (&str, &str) = (
    "bellwake-survey-charted",
    "The Bellwake survey chart marks the outer landing footing and the sheltered inlet depths.",
);
const PILOT_SOUNDINGS: (&str, &str) = (
    "bellwake-pilot-soundings",
    "The outer channel has a usable line between the shoal and the landing that stays clear of the inlet.",
);
const PILOT_RUN: (&str, &str) = (
    "bellwake-pilot-crossing",
    "The daylight trial followed the channel marks out past the shoal and returned to the outer landing without cargo.",
);
const BELFRY_DAMAGE: (&str, &str) = (
    "bellwake-belfry-damage",
    "The belfry inspection found two loose braces that made it unfit for a watch shift.",
);
const STOREHOUSE_STOCK: (&str, &str) = (
    "bellwake-storehouse-stock",
    "The storehouse inspection found room for lamp oil on the dry racks and no usable oil stock.",
);

#[derive(Clone, Copy)]
enum Contact {
    None,
    Required(&'static str),
    Witness(&'static str),
}

struct Step {
    location: &'static str,
    contact: Contact,
    requires: &'static [&'static str],
    completes: bool,
}

impl Step {
    fn new(location: &'static str, contact: Contact, requires: &'static [&'static str]) -> Self {
        Self {
            location,
            contact,
            requires,
            completes: false,
        }
    }

    fn terminal(mut self) -> Self {
        self.completes = true;
        self
    }
}

pub(super) fn valid_target(family: PlayerGoalFamily, target: &str) -> bool {
    matches!(
        (family, target),
        (PlayerGoalFamily::Survey, ISLE)
            | (PlayerGoalFamily::Commission, "pilot" | "restore" | "trade")
    )
}

pub(super) fn custody_item(id: &str) -> bool {
    matches!(id, NOTES | CHART | OIL) || exchange_custody_item(id)
}

pub(super) fn narration(id: &str) -> Option<&'static str> {
    Some(match id {
        INSPECT_MOORING_SITE | INSPECT_LANDING => "You note the firm third stair and the loose stones below it.",
        SOUND_INLET => "Your sounding line finds deep water on the west side and a shallow sill at the mouth. You add both to your survey notes.",
        DRAFT_CHART => "You turn the notes into a chart you can carry. You've learned to plot shore contours and sounding depths together.",
        SHOW_OREN => "Oren studies your chart, following the footing at the landing and the depths in the inlet. You roll it back up and keep it.",
        SHOW_SABLE => "Sable studies your chart, following the footing at the landing and the depths in the inlet. You roll it back up and keep it.",
        SHOW_NELL => "Nell studies the footing and the inlet depths on your chart. You roll it back up and keep it.",
        SHARE_OREN => "You hand Oren the chart. He keeps it at the ferry so passengers can use the outer landing in daylight.",
        SHARE_SABLE => "You place the chart in Sable's keeping. The keepers gain a way into the sheltered inlet, which stays off the passenger route.",
        CHECK_CHANNEL => "You sound a line between the shoal and the outer landing, clear of the inlet.",
        SHOW_PILOT => "Oren traces your soundings and sees where the boat can clear the shoal. He trusts your reading of the channel.",
        NEGOTIATE_PILOT => "Oren agrees to a daylight trial outside the inlet with an empty hold. He'll sign your warrant after Nell witnesses the run.",
        SET_MARKS => "You set daylight marks along the outer approach so a boat can follow the line clear of the shoal.",
        RUN_CROSSING => "You take the empty boat past the shoal and back along the marks. Nell watches you return to the outer landing.",
        CLOSE_PILOT => "Oren records the trial and signs your warrant to pilot the daylight approach to Bellwake.",
        INSPECT_BELFRY => "You find two belfry braces loose in their sockets. Neither will hold through a watch shift.",
        SHOW_RESTORE => "Sable studies what you found at the braces and trusts your diagnosis.",
        NEGOTIATE_RESTORE => "Sable authorizes you to shore up the braces for keeper watch. The sheltered inlet stays closed to visitors.",
        BRACE_BELFRY => "You wedge the two braces back into their sockets and lash them tight.",
        CLOSE_RESTORE => "Sable accepts the repair and returns the Bellwake belfry to the keepers' watch rotation.",
        CHECK_STOREHOUSE => "You find dry racks in the storehouse and an empty space where lamp oil should be.",
        SHOW_TRADE => "You show Nell what the dry racks can hold. She trusts you to see a restocking through.",
        NEGOTIATE_TRADE => "Nell offers regular supply exchange once you bring a crate of lamp oil from Oren.",
        COLLECT_OIL => "Oren releases a crate of lamp oil for Nell. You take it aboard for Bellwake.",
        STOCK_STOREHOUSE => "You deliver the oil into Nell's custody and stock the dry racks. Nell gives you a token for the standing supply exchange.",
        _ => return None,
    })
}

pub(super) fn inspect_landing(
    seed: &Seed,
    state: &mut Projection,
    id: &str,
    sequence: u64,
) -> Option<Result<(Effect, Option<String>), Error>> {
    if id != INSPECT_MOORING_SITE {
        return None;
    }
    let player = seed.player.as_str();
    if state.actors[player].location != ISLE {
        return Some(Err(Error::Location));
    }
    if state.goal_evidence.contains_key(id) {
        return Some(Err(Error::Rule));
    }
    record_fact(state, LANDING.0, LANDING.1, [player], sequence);
    state.goal_evidence.insert(id.into(), sequence);
    Some(Ok((Effect::GoalInteracted { id: id.into() }, None)))
}

pub(super) fn show_chart(
    seed: &Seed,
    state: &mut Projection,
    id: &str,
    sequence: u64,
) -> Option<Result<(Effect, Option<String>), Error>> {
    let (actor, location, fact, proposition) = match id {
        SHOW_OREN => (
            "oren",
            "pier",
            "bellwake-chart-seen-oren",
            "Oren examined the player's Bellwake chart while the player held it at the pier.",
        ),
        SHOW_SABLE => (
            "sable",
            "tower",
            "bellwake-chart-seen-sable",
            "Sable examined the player's Bellwake chart while the player held it at the tower.",
        ),
        SHOW_NELL => (
            "nell",
            ISLE,
            "bellwake-chart-seen-nell",
            "Nell examined the player's Bellwake chart while the player held it on the island.",
        ),
        _ => return None,
    };
    Some((|| {
        let player = seed.player.as_str();
        if state.actors[player].location != location
            || !state
                .actors
                .get(actor)
                .is_some_and(|contact| contact.alive && contact.location == location)
        {
            return Err(Error::Location);
        }
        if !state.goal_evidence.contains_key(DRAFT_CHART) || state.goal_evidence.contains_key(id) {
            return Err(Error::Rule);
        }
        if !state
            .items
            .get(CHART)
            .is_some_and(|chart| chart.owner == player && chart.quantity == 1)
        {
            return Err(Error::Inventory);
        }
        observe_chart(state, actor, sequence);
        record_fact(state, fact, proposition, [player, actor], sequence);
        credit_evidence(state, actor, player, sequence);
        state.goal_evidence.insert(id.into(), sequence);
        if let Some(goal) = state.goal.as_mut().filter(|goal| {
            goal.family == PlayerGoalFamily::Survey
                && goal.status == super::PlayerGoalStatus::Active
        }) {
            goal.record(id, sequence, sequence, false);
        }
        Ok((Effect::GoalInteracted { id: id.into() }, Some(actor.into())))
    })())
}

fn observe_chart(state: &mut Projection, actor: &str, sequence: u64) {
    for (id, proposition) in [CHARTED, LANDING, INLET] {
        record_fact(state, id, proposition, [actor], sequence);
    }
}

pub(super) fn prior_completion(
    state: &Projection,
    goal: &PlayerGoal,
) -> Option<(&'static str, u64)> {
    let endings: &[&str] = match (goal.family, goal.target.as_str()) {
        (PlayerGoalFamily::Survey, ISLE) => &[SHARE_OREN, SHARE_SABLE],
        (PlayerGoalFamily::Commission, "pilot") => &[CLOSE_PILOT],
        (PlayerGoalFamily::Commission, "restore") => &[CLOSE_RESTORE],
        (PlayerGoalFamily::Commission, "trade") => &[STOCK_STOREHOUSE],
        _ => return None,
    };
    endings
        .iter()
        .find_map(|&id| state.goal_evidence.get(id).map(|&source| (id, source)))
}

fn step(goal: &PlayerGoal, id: &str) -> Option<Step> {
    use Contact::{Required, Witness};
    use PlayerGoalFamily::{Commission, Survey};

    let oren = Required("oren");
    let sable = Required("sable");
    let nell = Required("nell");
    let alone = Contact::None;
    Some(match (goal.family, goal.target.as_str(), id) {
        (Survey, ISLE, INSPECT_LANDING) => Step::new(ISLE, Witness("nell"), &[]),
        (Survey, ISLE, SOUND_INLET) => Step::new(ISLE, alone, &[]),
        (Survey, ISLE, DRAFT_CHART) => Step::new(ISLE, alone, &[INSPECT_LANDING, SOUND_INLET]),
        (Survey, ISLE, SHARE_OREN) => Step::new("pier", oren, &[DRAFT_CHART]).terminal(),
        (Survey, ISLE, SHARE_SABLE) => Step::new("tower", sable, &[DRAFT_CHART]).terminal(),
        (Commission, "pilot", CHECK_CHANNEL) => Step::new(ISLE, alone, &[]),
        (Commission, "pilot", SHOW_PILOT) => Step::new("pier", oren, &[CHECK_CHANNEL]),
        (Commission, "pilot", NEGOTIATE_PILOT) => Step::new("pier", oren, &[]),
        (Commission, "pilot", SET_MARKS) => Step::new(ISLE, alone, &[NEGOTIATE_PILOT]),
        (Commission, "pilot", RUN_CROSSING) => Step::new(ISLE, nell, &[SET_MARKS]),
        (Commission, "pilot", CLOSE_PILOT) => Step::new("pier", oren, &[RUN_CROSSING]).terminal(),
        (Commission, "restore", INSPECT_BELFRY) => Step::new(ISLE, alone, &[]),
        (Commission, "restore", SHOW_RESTORE) => Step::new("tower", sable, &[INSPECT_BELFRY]),
        (Commission, "restore", NEGOTIATE_RESTORE) => Step::new("tower", sable, &[]),
        (Commission, "restore", BRACE_BELFRY) => {
            Step::new(ISLE, alone, &[INSPECT_BELFRY, NEGOTIATE_RESTORE])
        }
        (Commission, "restore", CLOSE_RESTORE) => {
            Step::new("tower", sable, &[BRACE_BELFRY]).terminal()
        }
        (Commission, "trade", CHECK_STOREHOUSE) => Step::new(ISLE, alone, &[]),
        (Commission, "trade", SHOW_TRADE) => Step::new(ISLE, nell, &[CHECK_STOREHOUSE]),
        (Commission, "trade", NEGOTIATE_TRADE) => Step::new(ISLE, nell, &[]),
        (Commission, "trade", COLLECT_OIL) => Step::new("pier", oren, &[NEGOTIATE_TRADE]),
        (Commission, "trade", STOCK_STOREHOUSE) => Step::new(ISLE, nell, &[COLLECT_OIL]).terminal(),
        _ => return None,
    })
}

pub(super) fn interaction(
    seed: &Seed,
    state: &mut Projection,
    mut goal: PlayerGoal,
    id: &str,
    sequence: u64,
) -> Result<(Effect, Option<String>), Error> {
    let step = step(&goal, id).ok_or(Error::UnknownReference)?;
    let player = seed.player.as_str();
    if state.actors[player].location != step.location {
        return Err(Error::Location);
    }
    if !state.world_locations.contains_key(ISLE) {
        return Err(Error::Rule);
    }
    let present = |actor: &str| {
        state
            .actors
            .get(actor)
            .is_some_and(|actor| actor.alive && actor.location == step.location)
    };
    let contact = match step.contact {
        Contact::Required(actor) if !present(actor) => return Err(Error::Location),
        Contact::Required(actor) => Some(actor),
        Contact::Witness(actor) if present(actor) => Some(actor),
        _ => None,
    };
    let established = |action: &str| state.goal_evidence.contains_key(action);
    let knows = |actor: &str, fact: &str| {
        state
            .world_facts
            .get(fact)
            .is_some_and(|fact| fact.known_by.contains(actor))
    };
    let allowed = match id {
        NEGOTIATE_PILOT => {
            established(SHOW_PILOT)
                || knows("oren", CHARTED.0)
                || established("secure-pier-passage")
                || state
                    .item_transfers
                    .get("brass-key")
                    .is_some_and(|key| key.from == player && key.to == "oren")
        }
        NEGOTIATE_RESTORE => {
            established(SHOW_RESTORE)
                || knows("sable", CHARTED.0)
                || ["secure-tower", super::LASHED_TOWER, "secure-tower-passage"]
                    .into_iter()
                    .any(established)
        }
        NEGOTIATE_TRADE => {
            established(SHOW_TRADE) || knows("nell", LANDING.0) || knows("nell", SAFE_MOORING)
        }
        _ => true,
    };
    if !allowed || established(id) || !step.requires.iter().copied().all(established) {
        return Err(Error::Rule);
    }
    if let Some(item) = match id {
        DRAFT_CHART => Some(NOTES),
        SHARE_OREN | SHARE_SABLE => Some(CHART),
        STOCK_STOREHOUSE => Some(OIL),
        _ => None,
    } {
        if !state
            .items
            .get(item)
            .is_some_and(|item| item.owner == player && item.quantity == 1)
        {
            return Err(Error::Inventory);
        }
    }

    apply(state, player, id, contact, sequence);
    state.goal_evidence.insert(id.into(), sequence);
    goal.record(id, sequence, sequence, step.completes);
    state.goal = Some(goal);
    Ok((
        Effect::GoalInteracted { id: id.into() },
        contact.map(str::to_owned),
    ))
}

fn apply(state: &mut Projection, player: &str, id: &str, contact: Option<&str>, sequence: u64) {
    let fact = match id {
        INSPECT_LANDING | SOUND_INLET => {
            if !state.items.contains_key(NOTES) {
                issue_item(state, NOTES, player, sequence);
            }
            if id == INSPECT_LANDING { LANDING } else { INLET }
        }
        DRAFT_CHART => {
            state.items.remove(NOTES);
            state.progression_sources.insert(format!("item:{NOTES}"), sequence);
            issue_item(state, CHART, player, sequence);
            record_ability(state, player, "cartography", Ability {
                cost: 0,
                prerequisite: None,
                teacher: player.into(),
                max_rank: 1,
            }, sequence);
            CHARTED
        }
        SHARE_OREN | SHARE_SABLE => {
            let recipient = if id == SHARE_OREN { "oren" } else { "sable" };
            transfer_item(state, CHART, player, recipient, sequence);
            observe_chart(state, recipient, sequence);
            if id == SHARE_OREN {
                ("bellwake-public-landing", "Oren holds the Bellwake chart at the ferry and will use it for public daylight access to the outer landing.")
            } else {
                ("bellwake-keeper-inlet", "Sable keeps the Bellwake chart for keeper access and will leave the sheltered inlet off the passenger route.")
            }
        }
        CHECK_CHANNEL => PILOT_SOUNDINGS,
        SHOW_PILOT => {
            credit_evidence(state, "oren", player, sequence);
            PILOT_SOUNDINGS
        }
        NEGOTIATE_PILOT => ("bellwake-pilot-terms", "Oren backs one daylight trial outside the inlet with an empty hold. He will sign a warrant after Nell witnesses the crossing."),
        SET_MARKS => ("bellwake-pilot-marks", "Daylight channel marks now line up the outer approach to Bellwake without entering the inlet."),
        RUN_CROSSING => PILOT_RUN,
        CLOSE_PILOT => {
            record_fact(state, PILOT_RUN.0, PILOT_RUN.1, ["oren"], sequence);
            issue_item(state, "bellwake-pilot-license", player, sequence);
            ("bellwake-licensed-passage", "Oren signed the player's warrant to pilot the marked daylight approach to Bellwake.")
        }
        INSPECT_BELFRY => BELFRY_DAMAGE,
        SHOW_RESTORE => {
            credit_evidence(state, "sable", player, sequence);
            BELFRY_DAMAGE
        }
        NEGOTIATE_RESTORE => ("bellwake-restore-terms", "Sable authorizes shoring up the belfry's existing braces for keeper watch. The sheltered inlet stays closed to visitors."),
        BRACE_BELFRY => ("bellwake-belfry-braced", "Both belfry braces have been wedged and lashed into their sockets."),
        CLOSE_RESTORE => ("bellwake-watch-belfry", "Sable has accepted the repair and put the braced Bellwake belfry back on the keepers' watch rotation."),
        CHECK_STOREHOUSE => STOREHOUSE_STOCK,
        SHOW_TRADE => {
            credit_evidence(state, "nell", player, sequence);
            STOREHOUSE_STOCK
        }
        NEGOTIATE_TRADE => ("bellwake-trade-terms", "Nell offers a standing supply exchange after the player delivers one crate of lamp oil from Oren to her storehouse."),
        COLLECT_OIL => {
            issue_item(state, OIL, player, sequence);
            return;
        }
        STOCK_STOREHOUSE => {
            transfer_item(state, OIL, player, "nell", sequence);
            issue_item(state, "bellwake-trade-token", player, sequence);
            ("bellwake-working-storehouse", "Nell has oil in the Bellwake storehouse and honors the player's token in its standing supply exchange.")
        }
        _ => unreachable!("validated frontier action"),
    };
    record_fact(
        state,
        fact.0,
        fact.1,
        [player].into_iter().chain(contact),
        sequence,
    );
}

fn issue_item(state: &mut Projection, id: &str, owner: &str, sequence: u64) {
    state.items.insert(
        id.into(),
        Item {
            owner: owner.into(),
            quantity: 1,
            return_to: None,
            healing: false,
        },
    );
    state
        .progression_sources
        .insert(format!("item:{id}"), sequence);
}

pub(super) fn transfer_item(
    state: &mut Projection,
    id: &str,
    player: &str,
    recipient: &str,
    sequence: u64,
) {
    state
        .items
        .get_mut(id)
        .expect("validated frontier custody")
        .owner = recipient.into();
    state.item_transfers.insert(
        id.into(),
        TransferEvidence {
            from: player.into(),
            to: recipient.into(),
            sequence,
            story_time: state.story_time,
        },
    );
    state
        .progression_sources
        .insert(format!("item:{id}"), sequence);
}

fn credit_evidence(state: &mut Projection, contact: &str, player: &str, sequence: u64) {
    if let Some(relationship) = state
        .relationships
        .iter_mut()
        .find(|edge| edge.from == contact && edge.to == player)
    {
        relationship.trust = relationship.trust.saturating_add(1).min(100);
    } else {
        state.relationships.push(Relationship {
            from: contact.into(),
            to: player.into(),
            respect: 0,
            trust: 1,
            obligation: 0,
        });
    }
    state
        .progression_sources
        .insert(format!("relationship:{contact}:{player}:trust"), sequence);
}
