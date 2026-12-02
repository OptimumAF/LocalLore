//! Initial world for new Lantern Quay adventures.
use crate::contracts::{Ability, Command, Evidence, Fact, Seed};

pub const SEED_ID: &str = "lantern-quay-adventure-v1";
pub const STORY_ID_PREFIX: &str = "lantern";
pub const TITLE: &str = "Lantern Quay";

pub(crate) fn written_action(id: &str) -> Option<Command> {
    Some(match id {
        "written-give-potion" => Command::Give {
            item: "potion".into(),
            to: "mira".into(),
            quantity: 1,
        },
        "written-return-key" => Command::Give {
            item: "brass-key".into(),
            to: "oren".into(),
            quantity: 1,
        },
        "written-drink-potion" => Command::Consume {
            item: "potion".into(),
        },
        _ => {
            let fact = id.strip_prefix("written-inspect:")?;
            if !matches!(fact, "beacon-mark" | "tower-lens" | "shore-signals") {
                return None;
            }
            Command::Discover { fact: fact.into() }
        }
    })
}

pub fn seed() -> Seed {
    let mut seed: Seed = serde_json::from_str(include_str!("../../../fixtures/lantern_quay.json"))
        .expect("bundled validated fixture");
    seed.id = SEED_ID.into();
    seed.scope.story = STORY_ID_PREFIX.into();
    seed.actors.get_mut("sable").unwrap().name = "Sable".into();
    for from in ["quay", "pier"] {
        seed.routes.insert((from.into(), "tower".into()));
        seed.routes.insert(("tower".into(), from.into()));
    }
    seed.abilities.insert(
        "shore-signal".into(),
        Ability {
            cost: 1,
            prerequisite: None,
            teacher: "oren".into(),
            max_rank: 1,
        },
    );
    seed.actors
        .get_mut("oren")
        .unwrap()
        .abilities
        .insert("shore-signal".into(), 1);
    seed.facts.get_mut("relic-location").unwrap().proposition =
        "The tideglass is under the third stone of the dry well.".into();
    seed.facts.get_mut("beacon-mark").unwrap().proposition =
        "A keeper’s repair mark inside the dry well reads short, long, short.".into();
    for (id, location, proposition) in [
        (
            "tower-lens",
            "tower",
            "The tower lens is jammed between three notches.",
        ),
        (
            "shore-signals",
            "pier",
            "Two low shore-lamp flashes tell the ferry to take the inner channel.",
        ),
    ] {
        seed.facts.insert(
            id.into(),
            Fact {
                proposition: proposition.into(),
                discoverable_at: Some(location.into()),
                known_by: Default::default(),
            },
        );
    }
    for belief in &mut seed.beliefs {
        belief.source = Evidence::Seed(seed.id.clone());
    }
    for commitment in seed.commitments.values_mut() {
        commitment.source = Evidence::Seed(seed.id.clone());
    }
    seed
}
