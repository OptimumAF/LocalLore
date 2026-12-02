use crate::contracts::{
    Ability, Actor, Effect, Error, Fact, Item, Projection, Seed, TransferEvidence,
};

#[path = "frontier_exchange.rs"]
mod frontier_exchange;

const ISLAND: &str = "bellwake-isle";
const KEEPER: &str = "nell";
const SOUNDINGS: &str = "soundings";
const KIT: &str = "survey-kit";
const LEAD: &str = "frontier-lead";
const PRACTICE: &str = "frontier-practice";
const OUTFIT: &str = "frontier-outfit";
const BARTER: &str = "frontier-barter";
const SAIL: &str = "frontier-sail";
const RETURN: &str = "frontier-return";

pub(super) fn interaction(
    seed: &Seed,
    state: &mut Projection,
    id: &str,
    sequence: u64,
) -> Option<Result<(Effect, Option<String>), Error>> {
    let (location, contact) = match id {
        LEAD => ("quay", Some("mira")),
        PRACTICE | OUTFIT | BARTER => ("pier", Some("oren")),
        SAIL => ("pier", None),
        RETURN => (ISLAND, None),
        _ => return frontier_exchange::interaction(seed, state, id, sequence),
    };
    Some((|| {
        let player = &seed.player;
        if state.actors[player].location != location
            || contact.is_some_and(|id| !present(state, id, location))
        {
            return Err(Error::Location);
        }
        if id != LEAD && !state.world_locations.contains_key(ISLAND) {
            return Err(Error::Rule);
        }
        if !matches!(id, SAIL | RETURN) && state.goal_evidence.contains_key(id) {
            return Err(Error::Rule);
        }
        let witness = match id {
            LEAD => {
                establish_island(seed, state, sequence)?;
                contact
            }
            PRACTICE => contact,
            OUTFIT => {
                if !state.goal_evidence.contains_key(PRACTICE)
                    && !state.actors[player].abilities.contains_key("shore-signal")
                {
                    return Err(Error::Rule);
                }
                let definition = Ability {
                    cost: 0,
                    prerequisite: None,
                    teacher: "oren".into(),
                    max_rank: 1,
                };
                record_ability(state, "oren", SOUNDINGS, definition.clone(), sequence);
                record_ability(state, player, SOUNDINGS, definition, sequence);
                contact
            }
            BARTER => {
                barter(state, player, sequence)?;
                contact
            }
            SAIL | RETURN => {
                if id == SAIL
                    && !state.actors[player].abilities.contains_key(SOUNDINGS)
                    && !state
                        .items
                        .get(KIT)
                        .is_some_and(|item| item.owner == *player)
                {
                    return Err(Error::Rule);
                }
                let (destination, departure_contact) = if id == SAIL {
                    (ISLAND, "oren")
                } else {
                    ("pier", KEEPER)
                };
                state
                    .actors
                    .get_mut(player)
                    .ok_or(Error::UnknownReference)?
                    .location = destination.into();
                state
                    .progression_sources
                    .insert(format!("location:{player}"), sequence);
                if id == SAIL && present(state, KEEPER, ISLAND) {
                    record_fact(
                        state,
                        "bellwake-keeper",
                        "Nell keeps the landing and the island's shore paths.",
                        [player.as_str(), KEEPER],
                        sequence,
                    );
                }
                present(state, departure_contact, location).then_some(departure_contact)
            }
            _ => unreachable!("only frontier travel actions enter this resolver"),
        };
        state.goal_evidence.entry(id.into()).or_insert(sequence);
        Ok((
            Effect::GoalInteracted { id: id.into() },
            witness.map(str::to_owned),
        ))
    })())
}

pub(super) fn arrival_witness(state: &Projection, id: &str) -> Option<&'static str> {
    let (location, actor) = match id {
        SAIL => (ISLAND, KEEPER),
        RETURN => ("pier", "oren"),
        _ => return None,
    };
    present(state, actor, location).then_some(actor)
}

fn present(state: &Projection, actor: &str, location: &str) -> bool {
    state
        .actors
        .get(actor)
        .is_some_and(|other| other.alive && other.location == location)
}

fn establish_island(seed: &Seed, state: &mut Projection, sequence: u64) -> Result<(), Error> {
    if seed.locations.contains(ISLAND)
        || state.world_locations.contains_key(ISLAND)
        || state.actors.contains_key(KEEPER)
    {
        return Err(Error::Rule);
    }
    state
        .world_locations
        .insert(ISLAND.into(), "Bellwake Isle".into());
    state.actors.insert(
        KEEPER.into(),
        Actor {
            name: "Nell".into(),
            location: ISLAND.into(),
            alive: true,
            energy: 0,
            abilities: Default::default(),
            attributes: Default::default(),
            injuries: Default::default(),
            affiliations: Default::default(),
            goals: Default::default(),
        },
    );
    for field in [
        format!("place:{ISLAND}"),
        format!("actor:{KEEPER}"),
        format!("location:{KEEPER}"),
    ] {
        state.progression_sources.insert(field, sequence);
    }
    record_fact(
        state,
        "bellwake-lead",
        "Mira points out Bellwake Isle beyond the quay. Nell keeps the landing, and Oren can help prepare a boat to cross.",
        [seed.player.as_str(), "mira"],
        sequence,
    );
    Ok(())
}

fn barter(state: &mut Projection, player: &str, sequence: u64) -> Result<(), Error> {
    if state.items.contains_key(KIT) {
        return Err(Error::Inventory);
    }
    let payment = state.items.get_mut("potion").ok_or(Error::Inventory)?;
    if payment.owner != player || payment.return_to.is_some() || payment.quantity != 1 {
        return Err(Error::Inventory);
    }
    payment.owner = "oren".into();
    state.items.insert(
        KIT.into(),
        Item {
            owner: player.into(),
            quantity: 1,
            return_to: None,
            healing: false,
        },
    );
    for (item, from, to) in [("potion", player, "oren"), (KIT, "oren", player)] {
        state
            .progression_sources
            .insert(format!("item:{item}"), sequence);
        state.item_transfers.insert(
            item.into(),
            TransferEvidence {
                from: from.into(),
                to: to.into(),
                sequence,
                story_time: state.story_time,
            },
        );
    }
    Ok(())
}

pub(super) fn record_ability(
    state: &mut Projection,
    actor: &str,
    id: &str,
    definition: Ability,
    sequence: u64,
) {
    state.world_abilities.entry(id.into()).or_insert(definition);
    state
        .actors
        .get_mut(actor)
        .expect("validated frontier actor")
        .abilities
        .insert(id.into(), 1);
    state
        .progression_sources
        .insert(format!("ability:{actor}:{id}"), sequence);
}

pub(super) fn record_fact<'a>(
    state: &mut Projection,
    id: &str,
    proposition: &str,
    knowers: impl IntoIterator<Item = &'a str>,
    sequence: u64,
) {
    let fact = state.world_facts.entry(id.into()).or_insert_with(|| Fact {
        proposition: proposition.into(),
        discoverable_at: None,
        known_by: Default::default(),
    });
    for actor in knowers {
        if fact.known_by.insert(actor.into()) {
            state
                .progression_sources
                .insert(format!("fact:{id}:{actor}"), sequence);
        }
    }
    state
        .progression_sources
        .entry(format!("fact:{id}"))
        .or_insert(sequence);
}

pub(super) fn outcome_line(id: &str) -> Option<&'static str> {
    Some(match id {
        LEAD => "Mira names Bellwake Isle and tells you Nell keeps its landing. She directs you to Oren at the pier.",
        PRACTICE => "You work the sounding line with Oren on the pier.",
        OUTFIT => "Oren shows you how to take soundings. You can now prepare your own crossing.",
        BARTER => "You trade your potion to Oren for a survey kit.",
        SAIL => "You cross from the pier to Bellwake Isle.",
        RETURN => "You cross back from Bellwake Isle to the pier.",
        _ => return frontier_exchange::outcome_line(id),
    })
}

pub(super) fn exchange_custody_item(id: &str) -> bool {
    id == frontier_exchange::WICKS
}
