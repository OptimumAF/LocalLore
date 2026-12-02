use super::super::{frontier_jobs::transfer_item, FERRY_LINE, LASHED_TOWER};
use super::{present, record_fact, ISLAND, KEEPER};
use crate::contracts::{Effect, Error, Item, Projection, Seed};

const TOKEN: &str = "bellwake-trade-token";
const DRAUGHT: &str = "bellwake-healing-draught";
pub(super) const WICKS: &str = "bellwake-wick-bundle";
const STOCKED: &str = "commission-stock-storehouse";
const REDEEM_LINE: &str = "frontier-redeem-line";
const REDEEM_DRAUGHT: &str = "frontier-redeem-draught";
const REQUEST_WICKS: &str = "frontier-request-wicks";
const COLLECT_WICKS: &str = "frontier-collect-wicks";
const DELIVER_WICKS: &str = "frontier-deliver-wicks";
const ORDER: (&str, &str) = (
    "bellwake-wick-order",
    "After the oil delivery, Nell ordered one bundle of replacement lamp wicks from Oren.",
);

pub(super) fn interaction(
    seed: &Seed,
    state: &mut Projection,
    id: &str,
    sequence: u64,
) -> Option<Result<(Effect, Option<String>), Error>> {
    let (location, contact) = match id {
        REDEEM_LINE | REDEEM_DRAUGHT | REQUEST_WICKS | DELIVER_WICKS => (ISLAND, KEEPER),
        COLLECT_WICKS => ("pier", "oren"),
        _ => return None,
    };
    Some((|| {
        let player = seed.player.as_str();
        if state.actors[player].location != location || !present(state, contact, location) {
            return Err(Error::Location);
        }
        let established = |action: &str| state.goal_evidence.contains_key(action);
        if !established(STOCKED) {
            return Err(Error::Rule);
        }

        match id {
            REDEEM_LINE | REDEEM_DRAUGHT => {
                let (reward, healing) = if id == REDEEM_LINE {
                    if established(LASHED_TOWER) || established("secure-tower") {
                        return Err(Error::Rule);
                    }
                    (FERRY_LINE, false)
                } else {
                    (DRAUGHT, true)
                };
                if !held(state, TOKEN, player) || state.items.contains_key(reward) {
                    return Err(Error::Inventory);
                }
                transfer_item(state, TOKEN, player, KEEPER, sequence);
                issue_from(state, reward, KEEPER, player, healing, sequence);
            }
            REQUEST_WICKS => {
                if established(REQUEST_WICKS) || !held(state, TOKEN, KEEPER) {
                    return Err(Error::Rule);
                }
                record_fact(state, ORDER.0, ORDER.1, [player, KEEPER], sequence);
            }
            COLLECT_WICKS => {
                if !established(REQUEST_WICKS) || established(COLLECT_WICKS) {
                    return Err(Error::Rule);
                }
                if state.items.contains_key(WICKS) {
                    return Err(Error::Inventory);
                }
                issue_from(state, WICKS, contact, player, false, sequence);
                record_fact(state, ORDER.0, ORDER.1, [contact], sequence);
            }
            DELIVER_WICKS => {
                if !established(COLLECT_WICKS) || established(DELIVER_WICKS) {
                    return Err(Error::Rule);
                }
                if !held(state, WICKS, player) || !held(state, TOKEN, KEEPER) {
                    return Err(Error::Inventory);
                }
                transfer_item(state, WICKS, player, KEEPER, sequence);
                transfer_item(state, TOKEN, KEEPER, player, sequence);
                record_fact(
                    state,
                    "bellwake-wick-order-filled",
                    "Nell received Oren's lamp wicks for the storehouse and paid the courier one supply token.",
                    [player, KEEPER],
                    sequence,
                );
            }
            _ => unreachable!("only Bellwake supply actions enter this resolver"),
        }
        state.goal_evidence.insert(id.into(), sequence);
        Ok((
            Effect::GoalInteracted { id: id.into() },
            Some(contact.into()),
        ))
    })())
}

fn held(state: &Projection, id: &str, owner: &str) -> bool {
    state
        .items
        .get(id)
        .is_some_and(|item| item.owner == owner && item.quantity == 1 && item.return_to.is_none())
}

fn issue_from(
    state: &mut Projection,
    id: &str,
    from: &str,
    to: &str,
    healing: bool,
    sequence: u64,
) {
    state.items.insert(
        id.into(),
        Item {
            owner: from.into(),
            quantity: 1,
            return_to: None,
            healing,
        },
    );
    transfer_item(state, id, from, to, sequence);
}

pub(super) fn outcome_line(id: &str) -> Option<&'static str> {
    Some(match id {
        REDEEM_LINE => {
            "Nell takes one Bellwake supply token and hands you a coil of spare dry ferry line."
        }
        REDEEM_DRAUGHT => "Nell takes one Bellwake supply token and hands you a healing draught.",
        REQUEST_WICKS => {
            "Nell orders one bundle of lamp wicks. Oren has the bundle at the ferry pier."
        }
        COLLECT_WICKS => "Oren hands you the bundle of lamp wicks Nell ordered.",
        DELIVER_WICKS => "Nell shelves the wick bundle and pays you one Bellwake supply token.",
        _ => return None,
    })
}
