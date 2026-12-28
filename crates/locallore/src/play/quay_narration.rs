//! Player-visible grounding for ordinary Lantern Quay narration.
use super::{
    prose_words, NarratorEvidenceV22, PlayProfile, PlayRecord, PRESENTATION_PROMPT_VERSION,
    PROMPT_VERSION,
};
use crate::{
    contracts::{AcceptedEvent, Effect, Error, Receipt},
    engine::Engine,
    lantern_adventure,
    player_goal::PlayerGoalStatus,
};
use serde_json::json;
use std::collections::BTreeSet;

pub(super) fn applies(engine: &Engine, profile: &PlayProfile) -> bool {
    engine.seed().id == lantern_adventure::SEED_ID && profile.id == "qwen3-0.6b-q8-cpu-v1"
}

struct Place<'a> {
    name: &'a str,
    props: &'static str,
}

fn scene<'a>(engine: &'a Engine, location: &str) -> Option<Place<'a>> {
    let (name, props) = match location {
        "quay" => ("the quay", "bench, tower stair, path, wind"),
        "pier" => ("the ferry pier", "rail, lower steps, shoal, water"),
        "tower" => ("the lantern tower", "shutter, lens, tide posts"),
        "dry-well" => ("the dry well", "rope, well lining, net sheds"),
        "old-ruins" => ("the old ruins", ""),
        "bellwake-isle" => ("Bellwake Isle", "stone landing, steps, inlet"),
        _ => (engine.state().world_locations.get(location)?.as_str(), ""),
    };
    Some(Place { name, props })
}

/// Ambient colour belongs to narration. Only visible, public landmarks
/// are appropriate for a listener answering a question about their view.
pub(super) fn view_here(engine: &Engine, listener: &str) -> Option<String> {
    if engine.seed().id != lantern_adventure::SEED_ID {
        return None;
    }
    let actors = &engine.state().actors;
    let person = actors.get(listener)?;
    if !person.alive || person.location != actors.get(&engine.seed().player)?.location {
        return None;
    }
    let here = scene(engine, &person.location)?;
    let visible = here.props.split(", ").filter(|s| !matches!(*s, "" | "wind"))
        .collect::<Vec<_>>().join(", ");
    (!visible.is_empty()).then_some(visible)
}

pub(super) fn place_name<'a>(engine: &'a Engine, location: &str) -> Option<&'a str> {
    scene(engine, location).map(|place| place.name)
}

fn place<'a>(engine: &'a Engine, approved: &'a Receipt) -> Option<(&'a str, Place<'a>)> {
    let player = &engine.seed().player;
    let current = &engine.state().actors.get(player)?.location;
    let location = approved
        .events()
        .iter()
        .rev()
        .find_map(|event| match event.outcome() {
            Effect::Moved { actor, to, .. } if actor == player => Some(to.as_str()),
            _ => None,
        })
        .unwrap_or(current);
    Some((location, scene(engine, location)?))
}

pub(super) fn approved_place_name<'a>(
    engine: &'a Engine,
    approved: &'a Receipt,
) -> Option<&'a str> {
    place(engine, approved).map(|(_, place)| place.name)
}

fn accepted_people<'a>(engine: &'a Engine, location: &str, event: &AcceptedEvent) -> Vec<&'a str> {
    let attendees = match event.outcome() {
        Effect::Said(claim) => &claim.audience,
        Effect::Given { to, .. } => {
            return person_here(engine, location, event, to)
                .into_iter()
                .collect();
        }
        _ => return Vec::new(),
    };
    attendees
        .iter()
        .filter_map(|id| person_here(engine, location, event, id))
        .collect()
}

fn person_here<'a>(
    engine: &'a Engine,
    location: &str,
    event: &AcceptedEvent,
    id: &str,
) -> Option<&'a str> {
    let actor = engine.state().actors.get(id)?;
    (id != engine.seed().player
        && event.witnesses().contains(id)
        && actor.alive
        && actor.location == location)
        .then_some(actor.name.as_str())
}

fn wait_duration(approved: &Receipt) -> Option<String> {
    let [event] = approved.events() else {
        return None;
    };
    let Effect::TimeAdvanced { from, to } = event.outcome() else {
        return None;
    };
    let ticks = to.checked_sub(*from)?;
    Some(if ticks == 1 {
        "one tide tick".into()
    } else {
        format!("{ticks} tide ticks")
    })
}

fn scene_line(
    engine: &Engine,
    approved: &Receipt,
    location: &str,
    place: &Place<'_>,
) -> Option<String> {
    let [event] = approved.events() else {
        return None;
    };
    let name = place.name;
    match event.outcome() {
        Effect::TimeAdvanced { .. } => {
            let duration = wait_duration(approved)?;
            Some(format!("You wait at {name} for {duration}."))
        }
        Effect::Moved { actor, .. } if actor == &engine.seed().player => {
            Some(format!("You make your way to {name}."))
        }
        Effect::Said(claim) if claim.speaker == engine.seed().player => {
            let people = accepted_people(engine, location, event);
            let (last, others) = people.split_last()?;
            let listeners = if others.is_empty() {
                (*last).to_owned()
            } else {
                format!("{} and {last}", others.join(", "))
            };
            Some(format!("You speak to {listeners} at {name}."))
        }
        Effect::Given {
            from,
            to,
            item,
            quantity: 1,
        } if from == &engine.seed().player && item == "potion" => {
            let recipient = person_here(engine, location, event, to)?;
            Some(format!("You hand the potion to {recipient} at {name}."))
        }
        _ => None,
    }
}

pub(super) fn prompt(
    engine: &Engine,
    approved: &Receipt,
    evidence: &NarratorEvidenceV22,
) -> Result<String, Error> {
    let scene = place(engine, approved);
    let goal = engine
        .state()
        .goal
        .as_ref()
        .filter(|goal| goal.status == PlayerGoalStatus::Active)
        .map(|goal| json!({"family": goal.family, "target": goal.target}));
    let input = json!({
        "place": scene.as_ref().map(|(_, place)| place.name),
        "visible_props": scene.as_ref().map(|(_, place)| place.props),
        "people_involved_here": scene.as_ref().and_then(|(location, _)| approved.events().first()
            .map(|event| accepted_people(engine, location, event))),
        "active_goal_before_action": goal,
        "accepted": evidence,
        "suggested_line": scene.as_ref().and_then(|(location, place)| scene_line(engine, approved, location, place)),
    });
    Ok(format!(
        concat!(
            "Write one short sentence starting with You. Describe only the accepted action as already ",
            "resolved, using the current place or a listed prop and only the people involved. ",
            "Keep place names as shown. A suggested line may be used verbatim. For a delivered ",
            "statement, describe speaking to its listeners without quoting or inventing a reply. ",
            "A listed observation is a discovery from this action. The goal is prior context. ",
            "Do not add scenery, reactions, new actions or additional progress. Return JSON text, ",
            "event_ids and speaker narrator. Player-visible scene and approved evidence: {}"
        ),
        serde_json::to_string(&input).map_err(|_| Error::TooLarge)?
    ))
}

fn action_words(effect: &Effect) -> &'static str {
    match effect {
        Effect::Given { .. } => "give hand pass transfer",
        Effect::Consumed { .. } => "use drink consume",
        Effect::AbilityUsed { .. } => "use perform",
        Effect::Learned { .. } => "learn study",
        Effect::Moved { .. } => "move step go walk climb reach return head make way arrive",
        Effect::Said(_) => "speak talk address",
        Effect::Discovered { .. } => "discover find notice see",
        Effect::TimeAdvanced { .. } => "wait pause",
        _ => "",
    }
}

pub(super) fn grounded(
    engine: &Engine,
    approved: &Receipt,
    evidence: &NarratorEvidenceV22,
    text: &str,
) -> bool {
    let Some((location, place)) = place(engine, approved) else {
        return false;
    };
    let Some(event) = approved.events().first() else {
        return false;
    };
    let Some(sentence) = text.trim().strip_suffix('.') else {
        return false;
    };
    if sentence.contains(['.', '!', '?', ':', ';', '\n', '\r']) {
        return false;
    }
    let words = prose_words(sentence);
    if words.first().map(String::as_str) != Some("you") || words.len() > 26 {
        return false;
    }
    let actions = prose_words(action_words(event.outcome()));
    let scenery = prose_words(&format!("{} {}", place.name, place.props));
    if !words.iter().any(|word| actions.contains(word))
        || !words
            .iter()
            .any(|word| word != "the" && scenery.contains(word))
    {
        return false;
    }
    let mut allowed: BTreeSet<_> = actions.into_iter().chain(scenery).collect();
    allowed.extend(prose_words(
        "a an the you your here of on in at by beside near with from to for and",
    ));
    allowed.extend(prose_words(evidence.mechanical_summary()));
    for observation in evidence.observations() {
        allowed.extend(prose_words(observation.proposition()));
    }
    if let Some(duration) = wait_duration(approved) {
        let duration = prose_words(&duration);
        if !words.windows(duration.len()).any(|part| part == duration) {
            return false;
        }
        allowed.extend(duration);
    }
    let contains =
        |term: &[String]| !term.is_empty() && words.windows(term.len()).any(|part| part == term);
    if matches!(event.outcome(), Effect::Moved { .. }) && !contains(&prose_words(place.name)) {
        return false;
    }
    let people = accepted_people(engine, location, event);
    if matches!(event.outcome(), Effect::Given { .. } | Effect::Said(_)) {
        if people.is_empty() || people.iter().any(|name| !contains(&prose_words(name))) {
            return false;
        }
        allowed.extend(people.iter().flat_map(|name| prose_words(name)));
    }
    if let Effect::Given { item, quantity, .. } = event.outcome() {
        let item = prose_words(&item.replace('-', " "));
        if !contains(&item) {
            return false;
        }
        if *quantity == 1 {
            allowed.insert("one".into());
        }
        allowed.extend(item);
    }
    words.iter().all(|word| allowed.contains(word))
}

pub(super) fn fallback(
    engine: &Engine,
    approved: &Receipt,
    evidence: Option<&NarratorEvidenceV22>,
    record: &PlayRecord,
) -> Option<String> {
    if !applies(engine, &record.profile)
        || !matches!(
            record.prompt_version.as_str(),
            PROMPT_VERSION | PRESENTATION_PROMPT_VERSION
        )
    {
        return None;
    }
    let (location, place) = place(engine, approved)?;
    let line = if let Some([observation]) = evidence.map(NarratorEvidenceV22::observations) {
        format!(
            "You find evidence at {}. {}",
            place.name,
            observation.proposition()
        )
    } else {
        scene_line(engine, approved, location, &place)?
    };
    engine.validate_story_narration(&line).ok()?;
    Some(line)
}
