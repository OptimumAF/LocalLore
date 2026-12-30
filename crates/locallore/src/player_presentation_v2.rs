//! Player-only display projection over accepted native history. No inference or
//! caller-selected observer; legacy/thin snapshot contracts remain separate.
use crate::{contracts::*, engine::Engine};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const DISPLAY_TURNS: usize = 20;
const MAX_CITED_TURNS: usize = 8;

// This predicate consumes read-bound event identities, not purported accepted
// receipts. A single visible event cannot disclose a partly hidden whole turn.
fn whole_visible<'a>(
    identities: impl IntoIterator<Item = (&'a Scope, u64)>,
    eligible: &BTreeSet<(Scope, u64)>,
) -> bool {
    let mut any = false;
    for (scope, sequence) in identities {
        any = true;
        if !eligible.contains(&(scope.clone(), sequence)) {
            return false;
        }
    }
    any
}

// Android's JSON number reader cannot represent every native u64 exactly.
// Change only this display DTO: accepted Request/Receipt serialization stays
// numeric, while these two unsigned action fields use canonical decimal text.
fn intent_wire(intent: &Intent) -> Result<Value, Error> {
    let mut value = json!(intent);
    if let Intent::Actions(commands) = intent {
        let actions = value["value"].as_array_mut().ok_or(Error::CorruptHistory)?;
        if actions.len() != commands.len() {
            return Err(Error::CorruptHistory);
        }
        for (command, action) in commands.iter().zip(actions) {
            let (field, number) = match command {
                Command::Promise { deadline, .. } => ("deadline", *deadline),
                Command::Believe { claim_event } => ("claim_event", *claim_event),
                _ => continue,
            };
            *action.get_mut(field).ok_or(Error::CorruptHistory)? = json!(number.to_string());
        }
    }
    Ok(value)
}

struct DisplayReceipt<'a> {
    receipt: &'a Receipt,
    events: &'a [AcceptedEvent],
    partial_narration: Option<&'a str>,
}

impl DisplayReceipt<'_> {
    fn complete(&self) -> bool {
        self.partial_narration.is_none()
    }
}

fn display_receipts(engine: &Engine) -> Result<Vec<DisplayReceipt<'_>>, Error> {
    let player = &engine.seed().player;
    // Reuse Core's current-scope/head/lineage/witness authority for both domains.
    // Neither the Host Story Lab grant nor a wire actor can widen this set.
    let eligible = engine
        .actor_receipts_v2(player, engine.scope(), engine.revision())?
        .into_iter()
        .flat_map(|receipt| receipt.events)
        .map(|event| (event.event.scope().clone(), event.event.sequence()))
        .collect::<BTreeSet<_>>();
    Ok(engine
        .canonical_records()
        .iter()
        .filter_map(|record| record.receipt())
        .filter_map(|receipt| {
            let events = receipt.events();
            if whole_visible(events.iter().map(|e| (e.scope(), e.sequence())), &eligible) {
                return Some(DisplayReceipt { receipt, events, partial_narration: None });
            }
            let public_count = events.iter().take_while(|e| eligible.contains(&(e.scope().clone(), e.sequence()))).count();
            let (public, private) = events.split_at(public_count);
            if let [arrival] = private {
                if engine.is_unseen_timed_arrival(public, arrival) {
                    let narration = match public.last().map(AcceptedEvent::outcome) {
                        Some(Effect::Said(claim)) => claim.text.as_str(),
                        _ => "Time passes.",
                    };
                    return Some(DisplayReceipt { receipt, events: public, partial_narration: Some(narration) });
                }
            }
            // Show the traveler their own arrival if a keeper worked privately
            // after they left. Never project the mixed receipt or its narration.
            let Intent::Actions(actions) = &receipt.request().intent else { return None };
            let [Command::Move { to } | Command::MoveAlone { to }] = actions.as_slice() else { return None };
            if !public.iter().any(|e| matches!(e.outcome(), Effect::Moved { actor, to: dest, .. }
                if actor == player && dest == to)) || private.is_empty() {
                return None;
            }
            if !private.iter().all(|e| !e.witnesses().contains(player)
                && matches!(e.outcome(), Effect::CreatorDialogue(c) if !c.gameplay.is_empty()
                    && c.gameplay.iter().all(|g| g.division.as_ref().is_some_and(|d| d.step == "checkpoint"))))
            {
                return None;
            }
            Some(DisplayReceipt { receipt, events: public, partial_narration: Some("You arrive.") })
        })
        .collect())
}

pub(crate) fn player_visible_receipts(engine: &Engine) -> Result<Vec<&Receipt>, Error> {
    Ok(display_receipts(engine)?
        .into_iter()
        .filter(|turn| turn.complete())
        .map(|turn| turn.receipt)
        .collect())
}

// Retain the latest evidence for a private personal check-in with each actor.
// As in creator voice retrieval, the player and that actor must both have
// witnessed the response and its basis. Selection of a source is independent
// of the display window; only whole player-visible receipts can be cited.
fn personal_history_sources(engine: &Engine, visible: &[DisplayReceipt<'_>]) -> BTreeSet<u64> {
    let player = &engine.seed().player;
    // Reuse the reader's lineage and visibility projection. A gap in
    // event numbers is not permission to fall back to a raw receipt.
    let evidence = |at| {
        let index = visible.partition_point(|r| r.events.last().is_some_and(|e| e.sequence() < at));
        let turn = visible.get(index).filter(|r| r.complete())?;
        turn.events.iter().find(|e| e.sequence() == at)
    };
    let mut observers = BTreeSet::new();
    let mut sources = BTreeSet::new();
    for event in visible.iter().rev().filter(|r| r.complete()).flat_map(|r| r.events.iter().rev()) {
        let Effect::CreatorDialogue(turn) = event.outcome() else {
            continue;
        };
        for effect in turn.gameplay.iter().rev() {
            let Some(trust) = &effect.trust else {
                continue;
            };
            if effect.source != event.sequence()
                || &trust.observer == player
                || !event.witnesses().contains(&trust.observer)
                || trust.voice_stance().is_none()
                || trust.basis.is_some_and(|basis| {
                    !evidence(basis)
                        .is_some_and(|prior| prior.witnesses().contains(&trust.observer))
                })
                || !observers.insert(trust.observer.as_str())
            {
                continue;
            }
            sources.insert(effect.source);
        }
    }
    sources
}

fn timed_arrival(events: &[AcceptedEvent]) -> Option<(&str, &str, u64)> {
    events.windows(2).find_map(|pair| {
        if !crate::engine::creator_timed_arrival::is_witnessed_arrival(&pair[0], &pair[1]) {
            return None;
        }
        let Effect::Moved { actor, to, .. } = pair[1].outcome() else {
            return None;
        };
        Some((actor.as_str(), to.as_str(), pair[1].sequence()))
    })
}

pub(crate) fn player_action_witnesses<'a>(
    player: &'a str,
    speaker: &'a str,
    audience: &'a BTreeSet<String>,
    witnesses: &BTreeSet<String>,
) -> Vec<&'a str> {
    if !witnesses.contains(player) {
        return Vec::new();
    }
    // The accepted intent establishes which participants the player addressed.
    // Other witness IDs can include observers the player has never met.
    std::iter::once(player)
        .chain(std::iter::once(speaker).filter(|id| *id != player))
        .chain(
            audience
                .iter()
                .map(String::as_str)
                .filter(|id| *id != player && *id != speaker),
        )
        .filter(|id| witnesses.contains(*id))
        .collect()
}

fn display_action_witnesses<'a>(
    engine: &'a Engine,
    shown: &'a DisplayReceipt<'_>,
    source: u64,
) -> Option<(Vec<&'a str>, Vec<&'a str>)> {
    let (_, speaker, audience) = shown
        .receipt
        .request()
        .intent
        .addressed_dialogue()
        .filter(|_| shown.complete())?;
    let event = shown
        .events
        .iter()
        .find(|event| event.sequence() == source)?;
    let player = &engine.seed().player;
    let (ids, names): (Vec<_>, Vec<_>) = player_action_witnesses(player, speaker, audience, event.witnesses())
        .into_iter()
        .filter_map(|id| {
            if id == player {
                Some((id, "You"))
            } else {
                engine
                    .state()
                    .actors
                    .get(id)
                    .map(|actor| (id, actor.name.as_str()))
            }
        })
        .unzip();
    Some((ids, names))
}

fn display_turn(engine: &Engine, shown: &DisplayReceipt<'_>) -> Result<Value, Error> {
    let player = &engine.seed().player;
    let receipt = shown.receipt;
    if !matches!(
        receipt.request().intent,
        Intent::Actions(_)
            | Intent::Dialogue { .. }
            | Intent::GroupDialogue { .. }
            | Intent::FreeText { .. }
    ) {
        return Err(Error::CorruptHistory);
    }
    let event_ids = shown
        .events
        .iter()
        .map(AcceptedEvent::sequence)
        .collect::<Vec<_>>();
    if event_ids.first().is_none_or(|id| *id == 0)
        || event_ids.last().is_some_and(|id| *id > engine.revision())
        || event_ids.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(Error::CorruptHistory);
    }
    let intent = intent_wire(&receipt.request().intent)?;
    let mut turn = json!({
        "original_scope":receipt.request().scope,"turn":receipt.request().turn,
        "event_ids":event_ids,"intent":intent,
        "narration":shown.partial_narration.unwrap_or_else(|| receipt.narration())
    });
    if let Intent::Actions(actions) = &receipt.request().intent {
        if matches!(
            actions.as_slice(),
            [Command::Move { .. } | Command::MoveAlone { .. }]
        ) {
            let mut arrivals = Vec::new();
            for event in shown.events {
                if let Effect::Said(claim) = event.outcome() {
                    if claim.audience.contains(player) && &claim.speaker != player {
                        arrivals.push(json!({"id":claim.speaker,"text":claim.text}));
                    }
                }
            }
            if let Some(last) = arrivals.pop() {
                turn["arrival_voice"] = last;
            }
            if !arrivals.is_empty() {
                turn["earlier_arrival_voices"] = json!(arrivals);
            }
        }
    }
    if let Some((id, _, source)) = timed_arrival(shown.events) {
        turn["timed_arrival"] = json!({"id": id, "source": source});
    }
    if !shown.complete() {
        // The last public event is not a legal whole-turn fork boundary.
        turn["can_fork_after"] = json!(false);
    } else if !shown.events.iter().any(|event| {
        // A signed decision need not repeat the topic noun ("count me in").
        // Never cover its cited readback with a lexical search of old speech.
        matches!(event.outcome(), Effect::CreatorDialogue(effects)
            if effects.gameplay.iter().any(|e| e.title == "Invitation record"
                && e.agreement.is_some_and(|source| source < event.sequence())))
    }) {
        if let Some(answer) = engine.witnessed_answer(receipt.request()) {
            turn["witnessed_answer"] = json!(answer);
        }
    }
    if let Some(effects) = shown.events.iter().find_map(|event| match event.outcome() {
        Effect::CreatorDialogue(effects) => Some(effects),
        _ => None,
    }) {
        turn["creator"] = json!(effects);
        // Label the attributed claim in the reader without changing the
        // accepted receipt that existing saves and replays depend on.
        let player_claim =
            shown.complete() && Engine::is_player_scene_claim(&receipt.request().intent);
        // The spoken report and its public agreement are the reader's sources.
        // The keeper's private checkpoint id is only for validating that report.
        if let Some(rows) = turn["creator"]
            .get_mut("gameplay")
            .and_then(Value::as_array_mut)
        {
            for (effect, row) in effects.gameplay.iter().zip(rows) {
                if let Some(source) = effect.custody_source.filter(|source| {
                    shown.complete() && *source > 0 && *source <= receipt.request().expected_revision
                }) {
                    row["custody_source"] = json!(source);
                }
                if player_claim && row["kind"] == "lead" && row["title"] == "Shared observation" {
                    row["title"] = json!("Player claim");
                }
                if effect.demonstration.is_some() || effect.practical.is_some() {
                    if let Some((ids, names)) = display_action_witnesses(engine, shown, effect.source) {
                        row["event_witnesses"] = json!(names);
                        row["event_witness_ids"] = json!(ids);
                    } else {
                        row["event_witness_ids"] = json!([]);
                    }
                }
                // A helper can carry a question out of a private conversation.
                // Identify only the named, witnessed recipient of the public
                // line. The visitor's private instruction has its own audience.
                if let Some(job) = effect.division.as_ref().filter(|job| job.step == "carry" && shown.complete()) {
                    if let (Some(name), Some(event)) = (job.recipient.as_ref(),
                        shown.events.iter().find(|e| e.sequence() == effect.source && e.witnesses().contains(player)))
                    {
                        let mut matching = event.witnesses().iter().filter(|id| {
                            *id != player && engine.state().actors.get(*id).is_some_and(|actor| &actor.name == name)
                        });
                        if let (Some(recipient), None) = (matching.next(), matching.next()) {
                            row["heard_question_by"] = json!(recipient);
                        }
                    }
                }
                if let Some(work) = row.get_mut("division").and_then(Value::as_object_mut) {
                    work.remove("shift");
                }
            }
        }
        if shown.complete()
            && effects.ending.is_some()
            && effects.notes.is_empty()
            && engine.terminal_continuation_prompt(receipt)
        {
            turn["creator"]["continuation_prompt"] = json!(true);
        }
    }
    Ok(turn)
}

pub(crate) fn project(engine: &Engine) -> Result<Value, Error> {
    let player = &engine.seed().player;
    let visible = display_receipts(engine)?;
    let total = visible.len();
    if total > MAX_HISTORY_RECEIPTS {
        return Err(Error::TooLarge);
    }
    let start = total.saturating_sub(DISPLAY_TURNS);
    let turns = visible[start..]
        .iter()
        .map(|r| display_turn(engine, r))
        .collect::<Result<Vec<_>, _>>()?;
    let state = engine.state();
    let self_state = state.actors.get(player).ok_or(Error::UnknownReference)?;
    let inventory = state
        .items
        .iter()
        .filter(|(_, item)| &item.owner == player)
        .collect::<BTreeMap<_, _>>();
    // Complete pairs and strings are preserved. Host/JNI retain their existing
    // independent reply caps and honestly reject an oversized fixed window.
    let mut view = json!({"version":2,"domain_version":engine.domain_version(),"scope":engine.scope(),
        "revision":engine.revision(),"rules":engine.seed().profile,
        "player":{"observer":player,"self_state":self_state},"inventory":inventory,
        "turns":turns,"window":{"total":total,"start":start,"end":total}});
    let arrival_rule = engine
        .seed()
        .initial_world
        .as_ref()
        .and_then(|origin| origin.creator_rules.as_ref())
        .and_then(|rules| rules.timed_arrival());
    let mut witnessed_visit = None;
    if let Some((id, _, _)) = arrival_rule.and_then(|_| {
        visible
            .iter()
            .rev()
            .find_map(|turn| timed_arrival(turn.events))
    }) {
        // Use the latest location witnessed on this branch, including
        // subsequent moves with the player.
        if let Some((place, source)) = visible
            .iter()
            .rev()
            .flat_map(|turn| turn.events.iter().rev())
            .find_map(|event| match event.outcome() {
                Effect::Moved { actor, to, .. } if actor == id => Some((to, event.sequence())),
                _ => None,
            })
        {
            witnessed_visit = Some(source);
            view["player"]["timed_visitor"] = json!({"id": id, "place": place, "source": source});
        }
    }
    if let Some((actor, _)) = engine.unseen_arrival_actor() {
        let present = state
            .actors
            .get(&actor)
            .is_some_and(|visitor| visitor.alive && visitor.location == self_state.location);
        view["player"]["scheduled_actor_presence"] = json!({"id": actor, "present": present});
        if present {
            // Co-location can establish where the visitor is now. Use the
            // player's own visible arrival as its source, never the hidden move.
            if let Some(source) = visible
                .iter()
                .rev()
                .flat_map(|turn| turn.events.iter().rev())
                .find_map(|event| match event.outcome() {
                    Effect::Moved {
                        actor: visitor, to, ..
                    } if visitor == player && to == &self_state.location => Some(event.sequence()),
                    _ => None,
                })
                // An earlier return cannot explain seeing a later arrival.
                .filter(|&discovery| witnessed_visit.is_none_or(|seen| discovery > seen))
            {
                view["player"]["timed_visitor"] =
                    json!({"id": actor, "place": self_state.location, "source": source});
            }
        }
    }
    if let Some(creator) = &state.creator {
        view["player"]["creator"] = json!(creator);
        // Intersect every citation with whole player-visible turns on this lineage.
        let mut cited = BTreeSet::new();
        if let Some(watch) = &creator.watch {
            cited.extend([
                watch.responsibility_source,
                watch.finding_source,
                watch.offer_source,
                watch.source,
            ]);
            cited.extend(
                [
                    watch.proposal_source,
                    watch.approval_source,
                    watch.terms_source,
                    watch.check_source,
                ]
                .into_iter()
                .flatten(),
            );
        } else if let Some(assignment) = &creator.follow_on {
            cited.insert(assignment.source);
            cited.extend(
                [
                    assignment.terms_source,
                    assignment.history_source,
                    assignment.finding_source,
                ]
                .into_iter()
                .flatten(),
            );
            if let Some(signal) = &assignment.signal {
                cited.insert(signal.source);
                cited.extend(signal.briefing_source);
            }
        }
        // A direction can be superseded by conversation while a helper's
        // last answer still matters. Identify the record before applying
        // the display budget, so a missing source never promotes an older
        // agreement to the most recent one.
        let last_role = visible.iter().rev().filter(|receipt| receipt.complete())
            .flat_map(|receipt| receipt.events.iter().rev())
            .find_map(|event| {
                let Effect::CreatorDialogue(turn) = event.outcome() else { return None };
                turn.gameplay.iter().rev().find_map(|effect| {
                    let division = effect.division.as_ref()?;
                    (division.relay.is_none()
                        && division.step != "checkpoint"
                        && division.source == event.sequence()
                        && effect.source == event.sequence()).then_some(effect.source)
                })
            });
        if let Some(source) = last_role {
            view["player"]["latest_role_source"] = json!(source);
        }
        let earlier = &visible[..start];
        let mut selected = BTreeSet::new();
        for (index, receipt) in earlier.iter().enumerate().rev() {
            if selected.len() >= MAX_CITED_TURNS {
                break;
            }
            if receipt.complete() && receipt.events.iter().any(|e| cited.contains(&e.sequence())) {
                selected.insert(index);
            }
        }
        // Keep the original account, handoff offer or signed check available
        // when it has left the transcript, within the same visibility budget.
        let account_sources = visible[start..]
            .iter()
            .flat_map(|r| r.events)
            .filter_map(|e| {
                if let Effect::CreatorDialogue(turn) = e.outcome() {
                    Some(turn)
                } else {
                    None
                }
            })
            .flat_map(|turn| &turn.gameplay)
            .filter_map(|effect| match effect.title.as_str() {
                "Known custody" => effect.custody_source,
                "Transfer recalled" | "Holder’s opinion" |
                "Position recalled" | "Refusal recalled" | "Item positioned" | "Placement declined" => effect.agreement,
                "Handoff scope confirmed" | "Witness signs the handoff" => effect
                    .conduct
                    .as_ref()
                    .filter(|conduct| conduct.kind == crate::engine::ConductKind::AccountRecalled)
                    .map(|conduct| conduct.basis),
                "Work account"
                | "Account reported"
                | "Accounts differ"
                | "Related account"
                | "Player judgment"
                | "Judgment recalled"
                | "Advice about the account"
                | "Account needs checking"
                | "Attributed account"
                | "Recalls the player’s view"
                | "Role carried out"
                | "Task called off"
                | "Role declined"
                | "Visual cue recalled"
                | "What the duty established"
                | "Agreed inspection status"
                | "Views compared"
                | "Comparison recalled"
                | "Invitation record"
                | "Completed assignment" => effect.agreement,
                _ if effect.division.as_ref().is_some_and(|d| d.relay.is_some()) => {
                    effect.agreement
                }
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        for (index, receipt) in earlier.iter().enumerate().rev() {
            if selected.len() >= MAX_CITED_TURNS {
                break;
            }
            if receipt.complete()
                && receipt
                    .events
                    .iter()
                    .any(|e| account_sources.contains(&e.sequence()))
            {
                selected.insert(index);
            }
        }
        // Keep live obligations reachable even after the original exchange
        // leaves the reader. Never displace assignment or account citations.
        let active_goal = creator.goal.iter()
            .filter(|goal| goal.status == crate::engine::CreatorGoalStatus::Active)
            .map(|goal| goal.source);
        let open_agreements = creator.agreements.iter()
            .filter(|a| matches!(a.status,
                crate::engine::CreatorAgreementStatus::Agreed
                | crate::engine::CreatorAgreementStatus::Proposed))
            .collect::<Vec<_>>();
        let current_agreement_sources = open_agreements.iter()
            .map(|a| a.source)
            .collect::<BTreeSet<_>>();
        // Establishing an agreement and later changing it are distinct events.
        // Prioritize the existing active goal and current terms first; only use
        // remaining citation slots for original agreements. Recent outcomes
        // may still need their original promise when only the outcome is recent.
        let open_origins = open_agreements.iter()
            .filter(|a| a.id != a.source)
            .map(|a| a.id)
            .collect::<BTreeSet<_>>();
        let recent_sources = visible[start..].iter()
            .filter(|receipt| receipt.complete())
            .flat_map(|receipt| receipt.events.iter().map(AcceptedEvent::sequence))
            .collect::<BTreeSet<_>>();
        let recently_changed_origins = creator.agreements.iter()
            .filter(|a| a.id != a.source && recent_sources.contains(&a.source))
            .map(|a| a.id)
            .collect::<BTreeSet<_>>();
        for source in active_goal
            .chain(current_agreement_sources.into_iter().rev())
            .chain(open_origins.into_iter().rev())
            .chain(recently_changed_origins.into_iter().rev())
            // The last decision can be a direction without a formal promise.
            // Keep its visible source behind all earlier citation priorities.
            .chain(creator.direction.iter().map(|d| d.source))
            .chain(last_role)
        {
            if selected.len() >= MAX_CITED_TURNS {
                break;
            }
            if let Some(index) = earlier.iter().rposition(|receipt| {
                receipt.complete() && receipt.events.iter().any(|e| e.sequence() == source)
            }) {
                selected.insert(index);
            }
        }
        // A later voice reply can recall a witnessed personal decision even
        // after its exchange leaves the transcript. Use only spare citation
        // slots, and never substitute an older stance for the latest one.
        if !earlier.is_empty() && selected.len() < MAX_CITED_TURNS {
            let personal_sources = personal_history_sources(engine, &visible);
            for (index, receipt) in earlier.iter().enumerate().rev() {
                if selected.len() >= MAX_CITED_TURNS {
                    break;
                }
                if receipt.complete()
                    && receipt
                        .events
                        .iter()
                        .any(|event| personal_sources.contains(&event.sequence()))
                {
                    selected.insert(index);
                }
            }
        }
        let older = selected
            .into_iter()
            .map(|index| display_turn(engine, &earlier[index]))
            .collect::<Result<Vec<_>, _>>()?;
        if !older.is_empty() {
            view["cited_turns"] = json!(older);
        }
    }
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_witnesses_require_direct_observation_and_a_player_known_participant() {
        let audience = ["player".into(), "fern".into(), "sol".into(), "morel".into()].into();
        let witnesses = [
            "player".into(),
            "fern".into(),
            "morel".into(),
            "hidden-observer".into(),
        ]
        .into();
        assert_eq!(
            player_action_witnesses("player", "fern", &audience, &witnesses),
            vec!["player", "fern", "morel"]
        );
        assert!(player_action_witnesses("absent-player", "fern", &audience, &witnesses).is_empty());
    }

    #[test]
    fn whole_turn_requires_every_event_and_original_scope() {
        let main = Scope {
            story: "story".into(),
            branch: "main".into(),
        };
        let foreign = Scope {
            story: "other".into(),
            branch: "main".into(),
        };
        let eligible = [(main.clone(), 1), (main.clone(), 2)].into();
        assert!(whole_visible([(&main, 1), (&main, 2)], &eligible));
        assert!(!whole_visible([(&main, 1), (&main, 3)], &eligible));
        assert!(!whole_visible([(&foreign, 1)], &eligible));
    }

    #[test]
    fn empty_or_entirely_hidden_event_set_never_discloses_a_turn() {
        let scope = Scope {
            story: "story".into(),
            branch: "main".into(),
        };
        let eligible = BTreeSet::new();
        assert!(!whole_visible([], &eligible));
        assert!(!whole_visible([(&scope, 1)], &eligible));
    }

    #[cfg(feature = "host")]
    #[test]
    fn a_recently_broken_agreement_cites_its_older_original_on_the_same_lineage() {
        use crate::story_authoring::{
            CreatorKindV1, InitialStoryInputV1, InitialWorldOriginV1, InitialWorldProposalV1,
        };

        let input: InitialStoryInputV1 = serde_json::from_value(json!({
            "version": 1, "premise": "Two friends meet in a garden.",
            "player_name": "You", "player_description": "A visitor.",
            "cast": [
                {"name": "Fern", "description": "A gardener."},
                {"name": "River", "description": "A neighbor."}
            ],
            "profile": "narrative_v1",
            "presentation": {"version": 1, "tone": "plain", "excluded_phrases": []}
        })).unwrap();
        let proposal: InitialWorldProposalV1 = serde_json::from_value(json!({
            "version": 1, "player_location": 0,
            "locations": [{"name": "Garden", "description": "A quiet garden."}],
            "characters": [
                {"name": "Fern", "description": "A gardener.", "location": 0, "known_by": [0, 1]},
                {"name": "River", "description": "A neighbor.", "location": 0, "known_by": [0, 2]}
            ],
            "routes": [], "facts": [], "beliefs": [], "possessions": []
        })).unwrap();
        let origin = InitialWorldOriginV1::manual(
            &input, &proposal, "Garden confidence", Some(CreatorKindV1::Story), None,
        ).unwrap();
        let scope = Scope { story: "agreement-source-test".into(), branch: "main".into() };
        let seed = crate::story_authoring::materialize(&origin, scope.clone()).unwrap();
        let mut engine = Engine::new(seed).unwrap();
        let actor = |name: &str| engine.seed().actors.iter()
            .find(|(_, actor)| actor.name == name).unwrap().0.clone();
        let fern = actor("Fern");
        let river = actor("River");

        fn speak(engine: &mut Engine, turn: &str, listener: &str, text: &str) {
            let request = engine.request(turn, Intent::Dialogue {
                text: text.into(), audience: [listener.to_owned()].into(), interpretation: None,
            });
            let proposal = Engine::proposal(&request).unwrap();
            let receipt = engine.preview(&request, &proposal).unwrap();
            engine.commit_prepared(&receipt).unwrap();
        }

        speak(&mut engine, "promise", &fern, "I promise to keep the blue envelope private.");
        let original = engine.state().creator.as_ref().unwrap().agreements[0].id;
        for index in 0..=DISPLAY_TURNS {
            speak(&mut engine, &format!("garden-{index}"), &river, "How is the garden today?");
        }
        let mut alternate = engine.fork("alternative", engine.revision()).unwrap();
        speak(&mut engine, "disclosure", &river, "I disclose the blue envelope.");
        let agreement = &engine.state().creator.as_ref().unwrap().agreements[0];
        assert_eq!(agreement.id, original);
        assert_ne!(agreement.source, original);
        assert_eq!(agreement.status, crate::engine::CreatorAgreementStatus::Broken);
        let view = project(&engine).unwrap();
        let citations = view["cited_turns"].as_array().unwrap();
        assert!(citations.len() <= MAX_CITED_TURNS);
        assert!(citations.iter().any(|turn| turn["turn"] == "promise"
            && turn["original_scope"] == json!(scope)
            && turn["intent"]["value"]["audience"] == json!([fern])
            && turn["event_ids"].as_array().unwrap().contains(&json!(original))));
        let turns = view["turns"].as_array().unwrap();
        assert!(!turns.iter().any(|turn| turn["turn"] == "promise"));
        assert!(turns.iter().any(|turn| turn["turn"] == "disclosure"
            && turn["intent"]["value"]["audience"] == json!([river])));

        speak(&mut alternate, "alternate-conversation", &river, "How is the garden today?");
        let alternate_view = project(&alternate).unwrap();
        assert_eq!(alternate_view["player"]["creator"]["agreements"][0]["status"], "agreed");
        assert!(alternate_view["cited_turns"].as_array().unwrap().iter().any(|turn|
            turn["turn"] == "promise" && turn["original_scope"] == json!(scope)));
        assert!(!alternate_view.to_string().contains("disclosure"));
    }
}
