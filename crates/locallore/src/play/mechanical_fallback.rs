// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
use super::{PlayRecord, NARRATION_POLICY, PROMPT_VERSION};
use crate::{
    contracts::{AcceptedEvent, Effect, Receipt},
    engine::Engine,
};

/// A player-facing summary from the approved event and its in-scope actor.
/// The legacy render remains the mechanical evidence sent to the narrator.
pub(super) fn render(engine: &Engine, approved: &Receipt, record: &PlayRecord) -> Option<String> {
    if record.prompt_version != PROMPT_VERSION || record.policy != NARRATION_POLICY {
        return None;
    }
    let [event] = approved.events() else {
        return None;
    };
    let player = &engine.seed().player;
    match event.outcome() {
        Effect::Given {
            from,
            to,
            item,
            quantity: 1,
        } if from == player && item == "potion" => {
            let name = witnessed_name(engine, event, to)?;
            Some(format!("You give the potion to {name}."))
        }
        Effect::Said(claim) if &claim.speaker == player && claim.audience.len() == 1 => {
            let listener = claim.audience.first()?;
            let name = witnessed_name(engine, event, listener)?;
            Some(format!("You speak to {name}."))
        }
        _ => None,
    }
}

fn witnessed_name<'a>(engine: &'a Engine, event: &AcceptedEvent, actor: &str) -> Option<&'a str> {
    let player = &engine.seed().player;
    if actor == player || !event.witnesses().contains(player) || !event.witnesses().contains(actor)
    {
        return None;
    }
    let name = engine.state().actors.get(actor)?.name.as_str();
    (!name.is_empty()
        && name.len() <= 256
        && name.trim() == name
        && !name.chars().any(char::is_control))
    .then_some(name)
}
