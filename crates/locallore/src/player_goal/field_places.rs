//! Field sites emerge from witnessed play. Their identity is the founding
//! event, while their display name and terrain are chosen by the player.

use crate::contracts::{Effect, Error, Projection, Seed};

use super::{PlayerGoal, PlayerGoalFamily, PlayerGoalStatus};

const LANDING: &str = "bellwake-isle";
const GUIDE: &str = "nell";
const LEAD: &str = "site-lead";
const RETURN: &str = "site-return";
const FOUND: &str = "site-found:";
const MAX_SITES: usize = 8;
const MAX_NAME_BYTES: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Terrain {
    Reef,
    Spring,
    Headland,
}

struct Site<'a> {
    key: &'a str,
    name: &'a str,
    terrain: Terrain,
}

impl<'a> Site<'a> {
    fn parse(key: &'a str) -> Option<Self> {
        let (terrain, name) = key.split_once(':')?;
        let terrain = match terrain {
            "reef" => Terrain::Reef,
            "spring" => Terrain::Spring,
            "headland" => Terrain::Headland,
            _ => return None,
        };
        let name_bytes = name.as_bytes();
        if name.len() > MAX_NAME_BYTES
            || !name_bytes.first().is_some_and(u8::is_ascii_alphanumeric)
            || !name_bytes.last().is_some_and(u8::is_ascii_alphanumeric)
            || !name_bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || b" -'".contains(byte))
            || name.contains("  ")
        {
            return None;
        }
        Some(Self { key, name, terrain })
    }

    fn location(&self, state: &Projection) -> Result<String, Error> {
        let sequence = state
            .goal_evidence
            .get(&format!("{FOUND}{}", self.key))
            .ok_or(Error::UnknownReference)?;
        let id = location_id(*sequence);
        if !state.world_locations.contains_key(&id) {
            return Err(Error::UnknownReference);
        }
        Ok(id)
    }

    fn checked(&self, state: &Projection, action: &str) -> bool {
        state.goal_evidence.contains_key(&self.evidence_id(action))
    }

    fn evidence_id(&self, action: &str) -> String {
        format!("{action}:{}", self.key)
    }
}

pub(super) fn valid_goal_target(target: &str) -> bool {
    Site::parse(target).is_some()
}

pub(super) fn update_goal(seed: &Seed, state: &Projection, goal: &mut PlayerGoal, sequence: u64) {
    let Some(site) = Site::parse(&goal.target) else {
        return;
    };
    let Ok(location) = site.location(state) else {
        return;
    };
    let progress =
        ["site-found", "site-inspect", "site-mark"].map(|action| site.evidence_id(action));
    for id in progress {
        let Some(&source) = state.goal_evidence.get(&id) else {
            return;
        };
        if !goal.has(&id) {
            goal.record(&id, source, sequence, false);
        }
    }
    // Prior work carries forward even when the player needs to return to the site.
    if state.actors[&seed.player].location == location {
        goal.status = PlayerGoalStatus::Completed;
        goal.updated_at = sequence;
    }
}

#[derive(Clone, Copy)]
enum SiteAction {
    Found,
    Visit,
    Inspect,
    Mark,
    Use,
}

impl SiteAction {
    fn parse(id: &str) -> Option<(Self, &str)> {
        let (action, key) = id.split_once(':')?;
        let action = match action {
            "site-found" => Self::Found,
            "site-visit" => Self::Visit,
            "site-inspect" => Self::Inspect,
            "site-mark" => Self::Mark,
            "site-use" => Self::Use,
            _ => return None,
        };
        Some((action, key))
    }
}

fn location_id(sequence: u64) -> String {
    format!("field-site-{sequence}")
}

fn move_player(state: &mut Projection, player: &str, to: String, sequence: u64) {
    state
        .actors
        .get_mut(player)
        .expect("validated player")
        .location = to;
    state
        .progression_sources
        .insert(format!("location:{player}"), sequence);
}

fn require_location(actual: &str, expected: &str) -> Result<(), Error> {
    if actual != expected {
        return Err(Error::Location);
    }
    Ok(())
}

fn found_site(
    seed: &Seed,
    state: &mut Projection,
    site: &Site<'_>,
    sequence: u64,
) -> Result<(), Error> {
    if !state.goal_evidence.contains_key(LEAD) {
        return Err(Error::Rule);
    }
    let mut count = 0;
    for key in state.goal_evidence.keys() {
        if let Some(other) = key.strip_prefix(FOUND).and_then(Site::parse) {
            if other.name.eq_ignore_ascii_case(site.name) {
                return Err(Error::Rule);
            }
            count += 1;
        }
    }
    if count >= MAX_SITES {
        return Err(Error::Resource);
    }
    let location = location_id(sequence);
    if seed.locations.contains(&location) || state.world_locations.contains_key(&location) {
        return Err(Error::Rule);
    }
    state
        .world_locations
        .insert(location.clone(), site.name.into());
    state
        .progression_sources
        .insert(format!("place:{location}"), sequence);
    move_player(state, &seed.player, location, sequence);
    Ok(())
}

fn apply_site(
    seed: &Seed,
    state: &mut Projection,
    action: SiteAction,
    site: &Site<'_>,
    sequence: u64,
) -> Result<(), Error> {
    let player = &state.actors[&seed.player];
    match action {
        SiteAction::Found => {
            require_location(&player.location, LANDING)?;
            return found_site(seed, state, site, sequence);
        }
        SiteAction::Visit => {
            require_location(&player.location, LANDING)?;
            let to = site.location(state)?;
            move_player(state, &seed.player, to, sequence);
            return Ok(());
        }
        _ => require_location(&player.location, &site.location(state)?)?,
    }
    let inspected = site.checked(state, "site-inspect");
    let marked = site.checked(state, "site-mark");
    match action {
        SiteAction::Inspect if !inspected => Ok(()),
        SiteAction::Mark if inspected && !marked => Ok(()),
        SiteAction::Use
            if site.terrain == Terrain::Spring && marked && !site.checked(state, "site-use") =>
        {
            let limit = seed.actors[&seed.player].energy;
            if player.energy < limit {
                state
                    .actors
                    .get_mut(&seed.player)
                    .expect("validated player")
                    .energy += 1;
                state
                    .progression_sources
                    .insert(format!("energy:{}", seed.player), sequence);
            }
            Ok(())
        }
        _ => Err(Error::Rule),
    }
}

pub(crate) fn interaction(
    seed: &Seed,
    state: &mut Projection,
    id: &str,
    sequence: u64,
) -> Option<Result<(Effect, Option<String>), Error>> {
    let named_action = SiteAction::parse(id);
    if named_action.is_none() && !matches!(id, LEAD | RETURN) {
        return None;
    }
    Some((|| {
        let mut witness = None;
        let location = &state.actors[&seed.player].location;
        match id {
            LEAD => {
                require_location(location, LANDING)?;
                if !state.goal_evidence.contains_key("frontier-sail")
                    || state.goal_evidence.contains_key(LEAD)
                    || !state
                        .actors
                        .get(GUIDE)
                        .is_some_and(|guide| guide.alive && guide.location == LANDING)
                {
                    return Err(Error::Rule);
                }
                witness = Some(GUIDE.into());
            }
            RETURN => {
                if !location.starts_with("field-site-")
                    || !state.world_locations.contains_key(location)
                {
                    return Err(Error::Location);
                }
                move_player(state, &seed.player, LANDING.into(), sequence);
            }
            _ => {
                let (action, key) = named_action.ok_or(Error::UnknownReference)?;
                let site = Site::parse(key).ok_or(Error::Rule)?;
                apply_site(seed, state, action, &site, sequence)?;
            }
        }
        state.goal_evidence.insert(id.into(), sequence);
        if let Some((_, key)) = named_action {
            if let Some(mut goal) = super::active(state)
                .filter(|goal| goal.family == PlayerGoalFamily::Fieldwork && goal.target == key)
                .cloned()
            {
                update_goal(seed, state, &mut goal, sequence);
                state.goal = Some(goal);
            }
        }
        Ok((Effect::GoalInteracted { id: id.into() }, witness))
    })())
}

pub(crate) fn narration(id: &str) -> Option<String> {
    match id {
        LEAD => {
            return Some(
                "Nell shows you the trails to the reef, the springs, and the headlands.".into(),
            )
        }
        RETURN => return Some("You follow the shore path back to the Bellwake landing.".into()),
        _ => {}
    }
    let (action, key) = SiteAction::parse(id)?;
    let site = Site::parse(key)?;
    let name = site.name;
    Some(match action {
        SiteAction::Found => {
            format!("You follow Nell's directions and record the place as {name}.")
        }
        SiteAction::Visit => format!("You follow your notes back to {name}."),
        SiteAction::Inspect => match site.terrain {
            Terrain::Reef => format!(
                "At {name}, you find a shelf of safe footing above the reef's outer stones."
            ),
            Terrain::Spring => {
                format!("At {name}, you find fresh water seeping into a basin above the tideline.")
            }
            Terrain::Headland => format!(
                "At {name}, you find a sheltered ledge with a clear bearing back to the landing."
            ),
        },
        SiteAction::Mark => match site.terrain {
            Terrain::Reef => format!("You set small cairns along the safe footing at {name}."),
            Terrain::Spring => format!(
                "You mark the path at {name} and clear fallen leaves from the spring's basin."
            ),
            Terrain::Headland => {
                format!("You set an unlit white stone marker on the sheltered ledge at {name}.")
            }
        },
        SiteAction::Use => format!("You pause at {name} and drink from the cleared spring basin."),
    })
}
