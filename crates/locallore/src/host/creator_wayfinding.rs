//! A Director classifies the complete player utterance. It receives only the
//! current speaker's shared scene and discreet indexable options. Generated
//! words are never applied directly to the ledger.
use super::*;
use std::collections::BTreeSet;

pub struct CreatorDialoguePreview {
    pub unbound_offer: bool,
    pub last_effect: Option<(crate::engine::CreatorGameplayEffect, bool)>,
    pub earns_ending: bool,
    pub witnessed_reply: bool,
    pub practical: bool,
    pub runs_trial: bool,
    pub opening_voice_eligible: bool,
}

/// A complete, directly shared exchange, selected before generation. A
/// reference to speech is not evidence that a proposed action took place.
#[derive(Clone, PartialEq, Eq)]
pub struct DialogueReference {
    pub turn: WitnessedTurn,
    pub question: String,
    pub answer: String,
    pub interpretation: String,
    pub relevance: usize,
    pub distance: usize,
}

/// Separate a conversational referent from older related speech. Never
/// serialize these into the general world projection or storage.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct DialogueFocus {
    pub subject: Option<DialogueReference>,
    pub related: Option<DialogueReference>,
}

impl DialogueFocus {
    fn select(engine: &Engine, speaker: &str, draft: &str) -> Self {
        let player = &engine.seed().player;
        let query: BTreeSet<_> = words(draft).filter(|w| voice_keyword(w)).collect();
        let mut focus = Self::default();
        let mut adjacent = true;
        for (distance, receipt) in engine.receipts().iter().rev().take(48).enumerate() {
            // A missing or different audience breaks implicit pronouns.
            // Deliberate topic matches can still reach earlier shared speech.
            let contiguous = adjacent;
            adjacent = false;
            let Intent::Dialogue { interpretation: Some(i), .. } = &receipt.request().intent
            else { continue };
            let [ask, _, answer] = receipt.events() else { continue };
            if !receipt.events().iter().all(|e| e.witnesses().contains(player)
                && e.witnesses().contains(speaker)) { continue; }
            let (Effect::Said(input), Effect::Said(reply)) = (ask.outcome(), answer.outcome())
            else { continue };
            if &input.speaker != player || reply.speaker != speaker
                || !input.audience.contains(speaker) || !reply.audience.contains(player)
                || input.audience.len() != 1 || reply.audience.len() != 1
                || i.model_profile.is_none() || input.text != i.original
                || input.text.len() > 360 || reply.text.len() > 300
                || stock_prompt(&reply.text) { continue; }
            if matches!(i.label.as_str(), "Review timing evidence" | "Review spoken evidence") {
                adjacent = contiguous;
                continue;
            }
            let relevance = if contiguous { 0 } else {
                let hits: BTreeSet<_> = words(&input.text).chain(words(&reply.text))
                    .filter(|t| query.contains(t)).collect();
                if hits.is_empty() || focus.related.as_ref().is_some_and(
                    |earlier| earlier.relevance >= hits.len()) { continue; }
                hits.len()
            };
            let pair = DialogueReference {
                turn: WitnessedTurn {
                    original: receipt.request().scope.clone(), player: player.clone(),
                    turn: receipt.request().turn.clone(), before: receipt.request().expected_revision,
                    after: answer.sequence(),
                },
                question: input.text.clone(), answer: reply.text.clone(),
                interpretation: i.label.clone(), relevance, distance,
            };
            if contiguous { focus.subject = Some(pair); }
            else { focus.related = Some(pair); }
        }
        focus
    }
}

#[derive(Serialize, Clone, PartialEq, Eq)]
pub struct WayfindingScene {
    #[serde(skip)]
    pub keeping: Option<crate::engine::Keeping>,
    #[serde(skip)]
    pub(super) known_terms: BTreeSet<String>,
    pub speaker: String,
    pub disposition: String,
    /// Own authored aim for perspective questions. Never serialize this
    /// into the general route planner or substitute the player's private goal.
    #[serde(skip)]
    pub speaker_aim: Option<String>,
    pub here: String,
    /// Advice may refer to this place and to a demonstration shared by the
    /// people in this exchange. Other model tasks keep their existing inputs.
    #[serde(skip)]
    pub current_place: Option<String>,
    #[serde(skip)]
    pub opening_evidence: Option<String>,
    #[serde(skip)]
    pub opening_belongs_to_speaker: bool,
    #[serde(skip)]
    pub recalls_player_action: bool,
    #[serde(skip)]
    pub reported_action: Option<String>,
    #[serde(skip)]
    pub elsewhere_gesture: Option<String>,
    #[serde(skip)]
    pub personal_checkin: bool,
    #[serde(skip)]
    pub received_motion_source: Option<(u64, String, bool)>,
    #[serde(skip)]
    pub last_shared_movement: Option<String>,
    #[serde(skip)]
    pub last_imitation: Option<(u64, Option<String>)>,
    /// Consecutive player lines, newest first, for short cue follow-ups.
    /// Never cross a receipt the whole current audience did not hear.
    #[serde(skip)]
    pub shared_cue_context: Vec<String>,
    /// Same receipt as the latest cue. Never join separate turns by their text.
    #[serde(skip)]
    pub shared_previous_reply: Option<String>,
    #[serde(skip)]
    pub focus: DialogueFocus,
    /// Private context for resolving the missing target of an inspection.
    #[serde(skip)]
    pub unresolved_inspection: Option<(String, String)>,
    #[serde(skip)]
    pub previous_consultation: bool,
    /// A blocked request is not an acceptance. Link the response and
    /// the failed attempt only inside the same witnessed exchange.
    #[serde(skip)]
    pub shared_permission_block: Option<(String, String)>,
    /// Count only speech newer than the most recent demonstration. It
    /// must also be present in the uninterrupted shared audience window.
    #[serde(skip)]
    pub after_demonstration: usize,
    /// A method is still open for this operator and these listeners.
    #[serde(skip)]
    pub undecided_instrument: Option<String>,
    /// Latest accepted cue direction for this speaker heard by this audience.
    #[serde(skip)]
    pub signal_direction: Option<(String, String)>,
    #[serde(skip)]
    pub shared_demonstrations: Vec<(u64, String)>,
    #[serde(skip)]
    pub asks_about_view_report: bool,
    #[serde(skip)]
    pub surface_contact: Option<String>,
    #[serde(skip)]
    pub hypothetical_contact: Option<String>,
    #[serde(skip)]
    pub contact_report: Option<(u64, u8)>,
    #[serde(skip)]
    pub witnessed_contact: Option<crate::engine::ContactWitness>,
    #[serde(skip)]
    pub observation_attempt: Option<(u64, String)>,
    #[serde(skip)]
    pub listening_attempt: Option<(u64, String)>,
    #[serde(skip)]
    pub agreed_player_attempt: bool,
    #[serde(skip)]
    pub coordinated_comparison: Option<(u64, String, String, Option<String>)>,
    #[serde(skip)]
    pub comparison_reference: Option<(u64, String)>,
    #[serde(skip)]
    pub reference_with_roles: Option<(u64, String)>,
    #[serde(skip)]
    pub reference_to_keep: Option<crate::engine::TrialReference>,
    #[serde(skip)]
    pub active_observation_prompt: Option<String>,
    pub active_helper_observation: Option<String>,
    #[serde(skip)]
    pub player_comparison_report: Option<(u64, String, bool)>,
    #[serde(skip)]
    pub player_view_check: Option<u64>,
    #[serde(skip)]
    pub trial_sighting: Option<crate::engine::TrialSighting>,
    #[serde(skip)]
    pub observation_comparison: Option<(u64, String, String)>,
    #[serde(skip)]
    pub observation_account: Option<(u64, String, String)>,
    #[serde(skip)]
    pub practical_account: Option<(Option<u64>, String)>,
    #[serde(skip)]
    pub handoff_question: Option<(Option<u64>, String)>,
    #[serde(skip)]
    pub coordinated_account: Option<(Option<u64>, String)>,
    #[serde(skip)]
    pub recent_duty_account: Option<(Option<u64>, String)>,
    #[serde(skip)]
    pub completed_duty_account: Option<(Option<u64>, String)>,
    #[serde(skip)]
    pub listening_duty_account: Option<(Option<u64>, String)>,
    #[serde(skip)]
    pub recent_comparison_account: Option<(Option<u64>, String)>,
    /// Used to interpret the player's aim. A private goal must never enter another speaker's prompt.
    #[serde(skip)]
    active_player_goal: Option<String>,
    pub exits: Vec<(String, Vec<String>)>,
    #[serde(skip)]
    pub present_helpers: Vec<String>,
    #[serde(skip)]
    pub account_comparison: Option<crate::engine::AccountComparison>,
    #[serde(skip)]
    pub named_duty: Option<crate::engine::NamedDutyAccount>,
    #[serde(skip)]
    pub direct_questions: Vec<(u64, String, [String; 2])>,
    #[serde(skip)]
    pub addressed_question: Option<(u64, String, String)>,
    #[serde(skip)]
    pub heard_after_question: Option<(u64, String, String)>,
    #[serde(skip)]
    pub visit_topic: Option<String>,
    #[serde(skip)]
    pub visit_listeners: Vec<String>,
    /// Names of the other current listeners. Presence alone does not grant a hearing.
    #[serde(skip)]
    pub co_listeners: Vec<String>,
    #[serde(skip)]
    pub question_for_me: Option<(String, String)>,
    /// Only this speaker's last question, heard by the entire current audience.
    #[serde(skip)]
    pub last_question: Option<String>,
    /// The player question behind a request to identify an object. Use only
    /// the immediately preceding receipt, with all current listeners present.
    pub object_question: Option<String>,
    pub props: Vec<(String, Vec<String>)>,
    pub evidence: Vec<String>,
    #[serde(skip)]
    pub perception_limits: Vec<String>,
    #[serde(skip)]
    pub advice_context: Option<String>,
    #[serde(skip)]
    pub object_observations: Vec<String>,
    #[serde(skip)]
    pub surface_comparison: Option<Vec<String>>,
    #[serde(skip)]
    pub marking_observation: bool,
    #[serde(skip)]
    pub opposing_effect: Option<(String, &'static str, String)>,
    #[serde(skip)]
    pub situated_account: Option<Vec<(String, bool)>>,
    #[serde(skip)]
    pub declared_cost: Option<Vec<String>>,
    #[serde(skip)]
    pub inquiry: Option<(String, Vec<String>)>,
    #[serde(skip)]
    pub player_declaration: Option<(u64, String)>,
    #[serde(skip)]
    pub recent_advice: Vec<(u64, String)>,
    #[serde(skip)]
    pub alternative: Option<(u64, String, String)>,
    #[serde(skip)]
    pub own_suggestion: Option<(u64, String, [String; 2])>,
    #[serde(skip)]
    pub position_question: Option<(String, Vec<String>)>,
    #[serde(skip)]
    pub observation_under_constraint: Option<String>,
    #[serde(skip)]
    pub own_scene_statements: Vec<String>,
    /// An earlier set of options is usable only by its speaker, with
    /// everyone here already a witness to both question and reply.
    #[serde(skip)]
    pub offered_options: Vec<(String, String)>,
    pub recent: Vec<String>,
    /// Recent story seeds and lines from this speaker witnessed by everyone listening, newest first.
    #[serde(skip)]
    pub shared_improv: Vec<(String, String)>,
    /// (Player setup, speaker answer) under the same witness fence.
    /// Kept apart from casting so it cannot be mistaken for a new role.
    #[serde(skip)]
    pub shared_attempts: Vec<(String, String)>,
    /// Original player action and this person's reply on the same witnessed beat.
    /// Never use an unrelated listener's words as this person's observation.
    #[serde(skip)]
    pub shared_observation: Option<(String, String)>,
    /// Same-speaker action and response for first-hand detail questions.
    /// Supplied scene claims remain separately available for attribution.
    #[serde(skip)]
    pub observed_action: Option<(String, String)>,
    #[serde(skip)]
    pub open_course_terms: Option<String>,
    #[serde(skip)]
    pub audience_options: Vec<(String, String)>,
    #[serde(skip)]
    pub expressive_cue: Option<crate::engine::ExpressiveCue>,
    /// Spoken beats by this speaker and the named listeners, newest first.
    /// Never expose another actor's private direction or an unshared line.
    #[serde(skip)]
    pub rehearsal: Vec<(String, String, bool)>,
    pub open_threads: Vec<String>,
    /// A speaker can act on a witnessed undertaking. Don't parse a natural
    /// language summary, which may be truncated or supplied by the player.
    #[serde(skip)]
    pub open_responsibility: Option<String>,
    /// Only an immediate witnessed agreement can resolve a bare object pronoun.
    #[serde(skip)]
    pub just_agreed: bool,
    #[serde(skip)]
    pub priority_answer: Option<(u64, String, bool)>,
    #[serde(skip)]
    pub work_evidence: Option<(u64, String, bool)>,
    /// An earlier acknowledgment by this speaker, shared with this audience.
    #[serde(skip)]
    pub own_detail_acknowledgment: Option<(u64, String, String)>,
    #[serde(skip)]
    pub shared_trip_from: Option<String>,
    #[serde(skip)]
    pub here_since_opening: bool,
    #[serde(skip)]
    pub witnessed_scheduled_arrival: Option<(String, bool)>,
    /// Only actions the player names or the present audience has heard about.
    #[serde(skip)]
    pub mentioned_tasks: Vec<String>,
    #[serde(skip)]
    pub personal_words: Option<(u64, String, String)>,
    #[serde(skip)]
    pub pending_suggestion: bool,
    #[serde(skip)]
    pub witnessed_prompt: Option<String>,
    #[serde(skip)]
    pub reported_preference: Option<(u64, String, bool)>,
    #[serde(skip)]
    pub report_reply: Option<crate::engine::ReportReply>,
    #[serde(skip)]
    pub own_persona: String,
    pub open_offer: Option<(u64, String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub division: Option<crate::engine::WorkDivisionView>,
    #[serde(skip)]
    pub private_work_reply: bool,
    /// Other witnesses to the last exchange with this speaker. A visible
    /// act has its own witness set, independent of the spoken audience.
    /// Never serialize these names into unrelated generation prompts.
    #[serde(skip)]
    pub last_heard_with: Option<Vec<String>>,
    #[serde(skip)]
    pub last_saw_with: Option<(String, Vec<String>)>,
    #[serde(skip)]
    pub needs_recipient_in_audience: bool,
    #[serde(skip)]
    pub gives_visit_floor: bool,
    #[serde(skip)]
    pub takes_visit_floor: bool,
    #[serde(skip)]
    pub recipient_cue: Option<String>,
    #[serde(skip)]
    pub player_pickup: Option<String>,
    #[serde(skip)]
    pub joint_start: bool,
    #[serde(skip)]
    pub check_paused_part: bool,
    #[serde(skip)]
    pub confirmed_restart: bool,
    #[serde(skip)]
    pub withdrawn_work_cue: bool,
    #[serde(skip)]
    pub deferred_restart: bool,
    #[serde(skip)]
    pub just_deferred: bool,
    #[serde(skip)]
    pub returned_offer: Option<(String, Option<String>)>,
    #[serde(skip)]
    pub suggested_performer: Option<crate::engine::ProposedDivision>,
    #[serde(skip)]
    pub carried_job: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum WayfindingIntent {
    Talk,
    Goal,
    Travel,
    Recruit,
    Decline,
    Testimony,
    Trial,
    Cue,
    Clarify,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WayfindingReading {
    pub intent: WayfindingIntent,
    #[serde(default)]
    pub terms: String,
    #[serde(default)]
    pub destination: String,
    #[serde(default)]
    pub decision: String,
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub operation: String,
    #[serde(default)]
    pub keeper_position: String,
    #[serde(default)]
    pub player_position: String,
}

fn clipped(value: &str) -> &str {
    value
        .trim()
        .trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace())
}

fn quote<'a>(draft: &'a str, phrase: &str) -> Option<&'a str> {
    let phrase = clipped(phrase);
    if phrase.is_empty() {
        return None;
    }
    let start = draft
        .to_ascii_lowercase()
        .find(&phrase.to_ascii_lowercase())?;
    draft.get(start..start + phrase.len())
}

fn witnessed_scheduled_arrival(engine: &Engine, speaker: &str) -> Option<(String, bool)> {
    engine.receipts().iter().rev().find_map(|receipt| {
        let (arrival, public) = receipt.events().split_last()?;
        if !arrival.witnesses().contains(speaker)
            || !engine.is_unseen_timed_arrival(public, arrival)
        {
            return None;
        }
        let crate::contracts::Effect::Moved { actor, .. } = arrival.outcome() else {
            return None;
        };
        let traveler = engine.state().actors.get(actor)?;
        Some((bounded(&traveler.name, 64), actor == speaker))
    })
}

// Resolve "what did I put on ...?" from a witnessed exchange. A mention
// elsewhere, even in the same room, cannot establish who placed anything.
fn witnessed_placement(
    engine: &Engine,
    speaker: &str,
    here: &str,
    audience: &BTreeSet<String>,
    draft: &str,
) -> Option<(String, Vec<String>)> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['.', ';', '?', '!', '\n']) {
        return None;
    }
    let tokens = |s: &str| {
        words(s)
            .filter(|w| !matches!(w.as_str(), "the" | "an" | "a"))
            .collect::<Vec<_>>()
    };
    let q = tokens(question);
    let [what, did, who, motion, prep, place @ ..] = q.as_slice() else {
        return None;
    };
    let placement = |word: &str| matches!(word, "put" | "set" | "place" | "lay");
    if what != "what"
        || did != "did"
        || who != "i"
        || !placement(motion)
        || !matches!(
            prep.as_str(),
            "on" | "under" | "in" | "beside" | "behind" | "by" | "near"
        )
        || place.is_empty()
    {
        return None;
    }
    let player = &engine.seed().player;
    let mut found = None;
    for beat in engine.state().creator.as_ref()?.open_scenes.iter().rev() {
        if beat.speaker != speaker || beat.location != here || !audience.is_subset(&beat.audience) {
            continue;
        }
        let Some(detail) = &beat.detail else { continue };
        let name = tokens(detail);
        if name.is_empty()
            || !tokens(&beat.line)
                .windows(name.len())
                .any(|span| span == name)
        {
            continue;
        }
        let witnessed = |e: &crate::contracts::AcceptedEvent| {
            e.witnesses().contains(player) && audience.is_subset(e.witnesses())
        };
        let receipt = engine.receipts().iter().rev().find(|r| {
            r.events().iter().any(|e| {
                e.sequence() == beat.source
                    && witnessed(e)
                    && matches!(e.outcome(), crate::contracts::Effect::CreatorDialogue(_))
            })
        })?;
        let matches = receipt.events().iter().any(|e| {
            let crate::contracts::Effect::Said(claim) = e.outcome() else {
                return false;
            };
            if &claim.speaker != player || claim.source >= beat.source || !witnessed(e) {
                return false;
            }
            let deed = claim.text.split(['.', ';', '!', '\n']).next().unwrap_or("");
            let action = tokens(deed);
            matches!(action.as_slice(), [i, verb, rest @ ..] if i == "i" && placement(verb)
                && !deed.contains('?') && rest.strip_prefix(name.as_slice()) == Some(&q[4..]))
        });
        if matches {
            if found.is_some_and(|prior| prior != detail) {
                return None;
            }
            found = Some(detail);
        }
    }
    let item = found?;
    Some((
        "Scene conversation".into(),
        vec![
            format!("It was the {item}."),
            format!("I remember the {item}."),
        ],
    ))
}

fn own_detail_acknowledgment(
    engine: &Engine,
    speaker: &str,
    here: &str,
    audience: &BTreeSet<String>,
    draft: &str,
) -> Option<(u64, String, String)> {
    if !draft.trim_end().ends_with('?') {
        return None;
    }
    let draft = words(draft).collect::<Vec<_>>();
    let (beat, detail) = engine
        .state()
        .creator
        .as_ref()?
        .open_scenes
        .iter()
        .rev()
        .find_map(|beat| {
            if beat.speaker != speaker
                || beat.location != here
                || !audience.is_subset(&beat.audience)
            {
                return None;
            }
            let detail = beat.detail.as_ref()?;
            let name = words(detail).collect::<Vec<_>>();
            let names_detail = !name.is_empty()
                && draft.windows(name.len() + 1).any(|reference| {
                    matches!(reference[0].as_str(), "the" | "this" | "that")
                        && reference[1..] == name
                });
            names_detail.then_some((beat, detail))
        })?;
    let witnessed = engine
        .receipts()
        .iter()
        .rev()
        .flat_map(|receipt| receipt.events())
        .any(|event| {
            event.sequence() == beat.source
                && event.witnesses().contains(&engine.seed().player)
                && audience.is_subset(event.witnesses())
                && matches!(
                    event.outcome(),
                    crate::contracts::Effect::CreatorDialogue(_)
                )
        });
    witnessed.then(|| (beat.source, detail.clone(), bounded(&beat.line, 160)))
}

impl Host {
    pub fn creator_wayfinding_scene(
        &self,
        session: &str,
        scope: &Scope,
        revision: u64,
        speaker: &str,
        draft: &str,
        listeners: &[String],
    ) -> Result<WayfindingScene, CreatorVoiceSourceError> {
        use CreatorVoiceSourceError::{Stale, Unsupported};
        if draft.trim().is_empty() || draft.len() > MAX_TEXT_BYTES || listeners.len() > 6 {
            return Err(Unsupported);
        }
        let mut state = self.state.lock().map_err(|_| Stale)?;
        let engine = current_engine(&mut state, session, scope, revision)?;
        let seed = engine.seed();
        let origin = seed.initial_world.as_ref().ok_or(Unsupported)?;
        let here = &engine
            .state()
            .actors
            .get(speaker)
            .ok_or(Unsupported)?
            .location;
        let mut audience = BTreeSet::from([speaker.to_owned()]);
        for listener in listeners {
            if !engine
                .state()
                .actors
                .get(listener)
                .is_some_and(|actor| actor.alive && &actor.location == here)
                || listener == &seed.player
            {
                return Err(Unsupported);
            }
            audience.insert(listener.clone());
        }
        let character = shared_character_context(engine, speaker, 0, draft, None, Some(&audience))
            .ok_or(Unsupported)?;
        let named_location = |id: &str| -> Option<String> {
            let index: usize = id.rsplit('-').next()?.parse().ok()?;
            Some(origin.accepted.locations.get(index)?.name.clone())
        };
        let here_name = named_location(here).ok_or(Unsupported)?;
        let exits = seed
            .routes
            .iter()
            .filter(|(from, _)| from == here)
            .filter_map(|(_, to)| {
                let residents = engine
                    .state()
                    .actors
                    .iter()
                    .filter(|(id, a)| *id != &seed.player && a.alive && a.location == *to)
                    .map(|(_, a)| a.name.clone())
                    .collect::<Vec<_>>();
                // Only expose destinations surfaced in the reader's cast/travel menu.
                if residents.is_empty() {
                    return None;
                }
                Some((named_location(to)?, residents))
            })
            .collect();
        let present_helpers = engine
            .state()
            .actors
            .iter()
            .filter(|(id, actor)| {
                *id != &seed.player
                    && id.as_str() != speaker
                    && actor.alive
                    && &actor.location == here
            })
            .map(|(_, actor)| actor.name.clone())
            .take(6)
            .collect();
        let props = origin
            .creator_rules
            .as_ref()
            .map(|rules| {
                rules
                    .practical_objects
                    .iter()
                    .filter(|tool| {
                        tool.place
                            .as_deref()
                            .is_none_or(|loc| loc.eq_ignore_ascii_case(&here_name))
                    })
                    .filter(|tool| {
                        tool.place.is_some()
                            || character
                                .shared_facts
                                .iter()
                                .chain(character.scene.iter())
                                .any(|s| s.to_lowercase().contains(&tool.name.to_lowercase()))
                    })
                    .take(8)
                    .map(|tool| (tool.name.clone(), tool.affordances.clone()))
                    .collect()
            })
            .unwrap_or_default();
        // Attribute quoted opening dialogue only where the selected, shared
        // scene identifies a single resident next to the quote. Narrator prose
        // and the private accounts of absent characters are never their speech.
        let mut own_scene_statements = Vec::new();
        if let Some(scene) = character.scene.as_deref() {
            let normalized = scene.replace(['“', '”'], "\"");
            let pieces: Vec<_> = normalized.split('"').collect();
            for at in (1..pieces.len()).step_by(2) {
                let prior = pieces[at - 1]
                    .trim_end()
                    .trim_end_matches(['.', '!', '?', ':', ',']);
                let before = prior
                    .rsplit(['.', '!', '?'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_lowercase();
                let after = pieces
                    .get(at + 1)
                    .copied()
                    .unwrap_or("")
                    .trim_start()
                    .to_lowercase();
                let names: Vec<_> = engine
                    .state()
                    .actors
                    .iter()
                    .filter(|(_, actor)| {
                        actor.name.split_whitespace().next().is_some_and(|first| {
                            before
                                .split(|c: char| !c.is_alphanumeric())
                                .any(|w| w == first.to_lowercase())
                        })
                    })
                    .map(|(id, _)| id.as_str())
                    .collect();
                let says_after = engine.state().actors.iter().find_map(|(id, actor)| {
                    let first = actor.name.split_whitespace().next()?.to_lowercase();
                    ["says", "asks", "answers", "replies", "whispers"]
                        .iter()
                        .any(|verb| {
                            after.starts_with(&format!("{first} {verb}"))
                                || after.starts_with(&format!("{verb} {first}"))
                        })
                        .then_some(id.as_str())
                });
                if says_after.map_or(names.as_slice() == [speaker], |id| id == speaker) {
                    let mut previous: Option<&str> = None;
                    for line in pieces[at]
                        .split_inclusive(['.', '?', '!'])
                        .map(str::trim)
                        .take(5)
                    {
                        if line.len() > 180 || !line.ends_with(['.', '!']) {
                            previous = None;
                            continue;
                        }
                        // “I missed it” is not a standalone account. Keep the
                        // antecedent from this uninterrupted speech by the same
                        // person when offering a sentence with a reference.
                        let refers_back = line.split(|c: char| !c.is_alphanumeric()).any(|w| {
                            matches!(
                                w.to_lowercase().as_str(),
                                "it" | "that" | "them" | "him" | "her" | "there"
                            )
                        });
                        let account = previous
                            .filter(|p| refers_back && p.len() + line.len() < 225)
                            .map_or_else(|| line.to_owned(), |p| format!("{p} {line}"));
                        own_scene_statements.push(account);
                        previous = Some(line);
                    }
                }
            }
        }
        let mut evidence = Vec::new();
        if let Some(scene) = character.scene {
            evidence.push(bounded(&scene, 200));
        }
        evidence.extend(
            character
                .shared_facts
                .iter()
                .take(3)
                .map(|s| bounded(s, 150)),
        );
        let mut recent: Vec<_> = character
            .witnessed_dialogue
            .iter()
            .rev()
            .take(3)
            .map(|line| format!("{}: {}", line.speaker, bounded(&line.text, 150)))
            .collect();
        recent.reverse();
        recent.extend(
            character
                .witnessed_work
                .iter()
                .rev()
                .take(1)
                .map(|s| bounded(s, 160)),
        );
        let performed = Engine::deed_and_question(draft).map_or(draft, |(clause, _)| clause);
        let mentioned_tasks = origin
            .creator_rules
            .iter()
            .flat_map(|rules| &rules.stats)
            .flat_map(|stat| &stat.changes)
            .filter(|change| change.action.is_some())
            .filter(|change| {
                if Engine::nominal_task_performed(performed, &change.phrase) {
                    return true;
                }
                let pattern: Vec<_> = words(&change.phrase).collect();
                !pattern.is_empty()
                    && std::iter::once(draft)
                        .chain(evidence.iter().chain(&recent).map(String::as_str))
                        .any(|text| {
                            words(text)
                                .collect::<Vec<_>>()
                                .windows(pattern.len())
                                .any(|span| span == pattern)
                        })
            })
            .map(|change| change.phrase.clone())
            .take(12)
            .collect();
        let shared = |e: &crate::contracts::AcceptedEvent| {
            e.witnesses().contains(&seed.player) && audience.is_subset(e.witnesses())
        };
        let others = |event: &crate::contracts::AcceptedEvent| {
            event.witnesses().iter()
                .filter(|id| **id != seed.player && id.as_str() != speaker)
                .map(|id| engine.state().actors.get(id).map(|a| a.name.clone()))
                .collect::<Option<Vec<_>>>()
        };
        // Inspect the last arrival, never an older journey that happened
        // to have a more convenient audience. Co-location is not travel.
        let last_trip = engine.receipts().iter().rev().find_map(|r| {
            r.events().iter().rev().find_map(|e| match e.outcome() {
                crate::contracts::Effect::Moved { actor, from, to } if actor == speaker =>
                    Some((r, e, from, to)),
                _ => None,
            })
        });
        let shared_trip_from = last_trip.and_then(|(r, arrival, origin, dest)| {
            if dest == here && shared(arrival) && r.events().iter().any(|e| {
                matches!(e.outcome(), crate::contracts::Effect::Moved { actor, from, to }
                    if actor == &seed.player && from == origin && to == dest)
            }) {
                named_location(origin)
            } else {
                None
            }
        });
        let responsibility = engine.state().creator.as_ref()
            .and_then(|s| s.responsibilities.get(speaker))
            .map(|job| job.active())
            .filter(|r| r.continued_at.is_none() && audience.is_subset(&r.audience));
        // Only the most recent turn can supply an implicit question. All
        // current listeners must also have witnessed that exact line.
        let question_for_me = engine.receipts().last().and_then(|receipt| {
            let event = receipt.events().last()?;
            let Effect::Said(line) = event.outcome() else {
                return None;
            };
            if !shared(event)
                || line.speaker == speaker
                || !engine.visiting_companion(&line.speaker)
            {
                return None;
            }
            let (address, question) = line.text.split_once(',')?;
            let first = character.speaker.split_whitespace().next()?;
            let visitor = engine.state().actors.get(&line.speaker)?;
            (address.eq_ignore_ascii_case(first) && question.ends_with('?'))
                .then(|| (visitor.name.clone(), question.trim().to_owned()))
        });
        // Testimony can be heard later. Only the demonstration itself
        // establishes that every current participant witnessed the act.
        let shared_demonstrations = engine
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| shared(event))
            .filter_map(|event| match event.outcome() {
                Effect::CreatorDialogue(fx) => fx.gameplay.iter().find_map(|effect| {
                    effect
                        .demonstration
                        .as_ref()
                        .filter(|s| s.len() <= 160)
                        .map(|s| (effect.source, s.clone()))
                }),
                _ => None,
            })
            .take(4)
            .collect();
        let last_shared_movement = engine
            .receipts()
            .iter()
            .rev()
            .filter(|r| {
                r.events()
                    .iter()
                    .any(|e| shared(e) && matches!(e.outcome(), Effect::Said(_)))
            })
            .take(4)
            .flat_map(|r| r.events().iter().rev())
            .filter(|e| shared(e))
            .find_map(|e| {
                let Effect::CreatorDialogue(fx) = e.outcome() else {
                    return None;
                };
                fx.gameplay
                    .iter()
                    .rev()
                    .find_map(|g| {
                        g.demonstration.as_deref().or_else(|| {
                            let account = g.testimony.as_ref()?;
                            (account.observer == speaker)
                                .then(|| account.evidence.strip_prefix("I saw that "))
                                .flatten()
                        })
                    })
                    .map(|movement| bounded(movement.trim_end_matches('.'), 160))
            });
        let division = engine
            .relay_conversation(speaker, &audience, draft)
            .or_else(|| engine.work_conversation(speaker, &audience, draft));
        let takes_visit_floor = division.as_ref()
            .is_some_and(|r| engine.takes_visit_floor(speaker, r, draft));
        let needs_recipient_in_audience = division
            .as_ref()
            .filter(|d| d.recipient_here)
            .and_then(|d| d.recipient.as_ref())
            .is_some_and(|name| {
                engine
                    .state()
                    .actors
                    .iter()
                    .any(|(id, actor)| &actor.name == name && !audience.contains(id))
            });
        let personal_words = {
            let words = draft
                .split(|c: char| !c.is_alphanumeric())
                .map(str::to_lowercase)
                .collect::<Vec<_>>();
            let reports = words.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "introduce"
                        | "repeat"
                        | "recount"
                        | "quote"
                        | "read"
                        | "announce"
                        | "say"
                        | "tell"
                        | "explain"
                )
            });
            let refers_to_another = words.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "she" | "he" | "they" | "their" | "her" | "his"
                )
            }) || engine.state().actors.iter().any(|(id, person)| {
                id != speaker
                    && audience.contains(id)
                    && person
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|name| words.contains(&name.to_lowercase()))
            });
            if reports && refers_to_another {
                engine.select_shared_words(&audience, Some(speaker))
            } else {
                engine.shared_personal_words(&audience)
            }
        };
        // A response to words is tagged Performed for the act of speaking.
        // It says nothing about whether the suggested work took place.
        let pending_suggestion = personal_words.as_ref().is_some_and(|(source, who, line)| {
            let lower = line.to_lowercase().replace('’', "'");
            if who != &character.speaker
                || lower.contains('“')
                || ![
                    "i can ",
                    "i can't ",
                    "i cannot ",
                    "i could ",
                    "i would ",
                    "we could ",
                    "i'd ",
                    "i'm ready to ",
                    "please ",
                    "i'll ",
                    "could you ",
                    "would you ",
                    "can you ",
                    "i need ",
                ]
                .iter()
                .any(|p| lower.starts_with(p))
            {
                return false;
            }
            !engine
                .receipts()
                .iter()
                .rev()
                .flat_map(|r| r.events().iter().rev())
                .take_while(|e| e.sequence() > *source)
                .filter(|e| shared(e))
                .any(|e| {
                    let Effect::CreatorDialogue(fx) = e.outcome() else {
                        return false;
                    };
                    fx.gameplay.iter().any(|g| {
                        !matches!(
                            g.kind,
                            crate::engine::CreatorGameplayKind::Lead
                                | crate::engine::CreatorGameplayKind::Proposed
                        )
                    })
                })
        });
        let witnessed_prompt = personal_words.as_ref().and_then(|(source, _, _)| {
            let receipt = engine.receipts().iter().find(|r| {
                r.events()
                    .iter()
                    .any(|e| e.sequence() == *source && shared(e))
            })?;
            receipt.events().iter().find_map(|e| match e.outcome() {
                Effect::Said(claim)
                    if claim.speaker == seed.player && shared(e) && claim.source < *source =>
                {
                    Some(claim.text.clone())
                }
                _ => None,
            })
        });
        let mut rehearsal = Vec::new();
        let mut shared_improv = Vec::new();
        let mut shared_attempts = Vec::new();
        // The reader labels supplied scene details as claims even on old
        // receipts that called them observations. Do not let a claim replace
        // an action. Conversely a newer demonstrated action must supersede
        // an older observation, even if this audience cannot see the new one.
        let observed_action = engine.receipts().iter().rev().take(12)
            .take_while(|r| !r.events().iter().any(|e| {
                matches!(e.outcome(), Effect::Moved { actor, .. }
                    if actor == speaker || actor == &seed.player)
            }))
            .find_map(|r| {
                let intent = &r.request().intent;
                if Engine::is_player_scene_claim(intent) {
                    return None;
                }
                let source = r.events().iter().find(|e| {
                    e.witnesses().contains(&seed.player) && e.witnesses().contains(speaker)
                        && matches!(e.outcome(), Effect::CreatorDialogue(fx)
                            if fx.gameplay.iter().any(|g| g.source == e.sequence()
                                && (g.title == "Shared observation" || g.demonstration.is_some())))
                })?;
                Some((r, source))
            })
            .and_then(|(receipt, source)| {
                let (Intent::Dialogue { interpretation: Some(i), .. }
                    | Intent::GroupDialogue { interpretation: Some(i), .. }) = &receipt.request().intent
                else { return None };
                let [ask, effect, reply] = receipt.events() else { return None };
                let (Effect::Said(input), Effect::Said(response)) = (ask.outcome(), reply.outcome())
                    else { return None };
                (effect.sequence() == source.sequence() && receipt.events().iter().all(shared)
                    && input.speaker == seed.player && input.text == i.original
                    && response.speaker == speaker && response.audience.contains(&seed.player)
                    && i.original.len() <= 320 && i.model_profile.is_some())
                    .then(|| (i.original.clone(), response.text.clone()))
            });
        let mut shared_observation = None;
        for beat in engine
            .state()
            .creator
            .iter()
            .flat_map(|s| s.open_scenes.iter().rev())
            .take(12)
        {
            if !audience.is_subset(&beat.audience) {
                continue;
            }
            let mine = beat.speaker == speaker;
            if !mine && (beat.location != *here || !audience.contains(&beat.speaker)) {
                continue;
            }
            let Some(receipt) = engine.receipts().iter().rev().find(|r| {
                r.events().iter().any(|e| {
                    e.sequence() == beat.source
                        && e.witnesses().contains(&seed.player)
                        && audience.is_subset(e.witnesses())
                })
            }) else {
                continue;
            };
            let (Intent::Dialogue {
                interpretation: Some(i),
                ..
            }
            | Intent::GroupDialogue {
                interpretation: Some(i),
                ..
            }) = &receipt.request().intent
            else {
                continue;
            };
            if mine && shared_observation.is_none() && beat.location == *here
                && i.original.len() <= 320 && i.model_profile.is_some()
                && receipt.events().iter().any(|e| {
                    shared(e) && matches!(e.outcome(), Effect::CreatorDialogue(fx)
                        if fx.gameplay.iter().any(|g| g.source == beat.source && g.title == "Shared observation"))
                })
            {
                shared_observation = Some((i.original.clone(), beat.line.clone()));
            }
            if mine && i.label == "Discuss the attempt" && i.model_profile.is_some()
                && shared_attempts.len() < 4
            {
                shared_attempts.push((bounded(&i.original, 320), beat.line.clone()));
            }
            let revision = i.label == "Revise the rehearsal";
            if (!revision && i.label != "Improvise together") || i.model_profile.is_none() {
                continue;
            }
            if mine && shared_improv.len() < 5 {
                shared_improv.push((bounded(&i.original, 320), beat.line.clone()));
            }
            if beat.location == *here {
                if let Some(who) = engine.state().actors.get(&beat.speaker) {
                    rehearsal.push((who.name.clone(), beat.line.clone(), revision));
                }
            }
        }
        Ok(WayfindingScene {
            keeping: engine.keeping_request(speaker, &audience, draft),
            received_motion_source: engine.received_motion_source(speaker, &audience, draft),
            audience_options: engine.audience_options(speaker, &audience, draft),
            expressive_cue: engine.expressive_cue(speaker, &audience, draft),
            undecided_instrument: engine.state().creator.as_ref()
                .and_then(|state| state.undecided_instrument(speaker, here, &audience))
                .map(str::to_owned),
            known_terms: character.shared_vocabulary,
            speaker: character.speaker,
            disposition: character.persona.unwrap_or_default(),
            speaker_aim: origin.creator_rules.as_ref()
                .and_then(|rules| rules.speaker_agendas.as_ref())
                .and_then(|agendas| agendas.get(character_slot(engine, speaker)?.checked_sub(1)?))
                .and_then(|agenda| agenda.want.as_ref())
                .map(|want| bounded(want, 180)),
            reported_preference: engine
                .reported_preference(speaker, &audience, draft)
                .or_else(|| engine.current_trial_report(speaker, draft)),
            report_reply: engine
                .personal_choice_reply(speaker, &audience, draft, true, true)
                .or_else(|| engine.report_reply(speaker, &audience, draft))
                .or_else(|| engine.unsigned_handoff_reply(speaker, &audience, draft)),
            own_scene_statements,
            offered_options: engine.receipts().iter().rev().take(16).filter_map(|receipt| {
                let (wire, who, _) = receipt.request().intent.addressed_dialogue()?;
                if who != speaker || !receipt.events().iter().all(shared) {return None;}
                let said = |id: &str| receipt.events().iter().find_map(|e| {
                    let Effect::Said(line) = e.outcome() else { return None; };
                    (line.speaker == id && line.text.len() <= 280).then_some(&line.text)
                });
                let options = said(speaker)?;
                if !options.to_lowercase().contains(" or ") || !wire.starts_with("Open scene: ") {
                    return None;
                }
                Some((said(&seed.player)?.clone(), options.clone()))
            }).take(3).collect(),
            perception_limits: character.perception_limits,
            object_observations: character.object_observations,
            surface_comparison: character.surface_comparison,
            marking_observation: character.marking_observation,
            opposing_effect: character.opposing_effect,
            situated_account: character.situated_account,
            declared_cost: character.declared_cost,
            position_question: engine.scene_position_question(speaker, &audience, draft),
            player_declaration: engine.player_declaration(speaker, &audience, draft),
            recent_advice: engine.advice_after_motion(speaker, &audience, draft),
            alternative: engine.idea_context(speaker, &audience, draft, false).into_iter().next(),
            own_suggestion: engine.own_suggestion_followup(speaker, &audience, draft),
            inquiry: engine
                .creator_scoped_inquiry(speaker, &audience, draft)
                .map(|answer| (answer.validated_title().to_owned(), answer.lines))
                .or_else(|| witnessed_placement(engine, speaker, here, &audience, draft)),
            observation_under_constraint: character.observation_under_constraint,
            personal_words,
            pending_suggestion,
            witnessed_prompt,
            // The speaker can use their own public character sheet before
            // every listener has seen it. This excludes confidences and
            // private exchanges, which have separate witness records.
            own_persona: character_slot(engine, speaker)
                .and_then(|slot| slot.checked_sub(1))
                .and_then(|slot| origin.accepted.characters.get(slot))
                .map(|person| bounded(&person.description, 280))
                .unwrap_or_default(),
            just_deferred: listeners.is_empty() && division.as_ref().is_some_and(|role| {
                engine.state().actors.get(speaker).is_some_and(|a| a.name == role.helper) && role.step == "accept"
                    && engine.receipts().last().is_some_and(|last| last.events().iter().any(|event| {
                        shared(event) && matches!(event.outcome(), Effect::CreatorDialogue(turn)
                            if turn.gameplay.iter().any(|item| item.title == "Duty on hold"
                                && item.agreement == Some(role.source)))
                    }))
            }),
            deferred_restart: division.as_ref().is_some_and(|role|
                engine.defers_restart(role, speaker, &audience, draft)),
            withdrawn_work_cue: division.as_ref().is_some_and(|role|
                engine.withdrawn_work_cue(role, speaker, &audience, draft)),
            confirmed_restart: division.as_ref().is_some_and(|role|
                engine.confirms_paused_part(role, speaker, &audience, draft)),
            check_paused_part: division.as_ref().is_some_and(|role|
                engine.check_paused_part(role, draft, &audience)),
            joint_start: division.as_ref().is_some_and(|role|
                engine.simultaneous_start(role, draft, &audience).is_some()),
            player_pickup: division.as_ref().and_then(|r| engine.player_pickup(r, speaker, &audience, draft)),
            recipient_cue: division.as_ref().and_then(|r| engine.recipient_cue(r, speaker, &audience, draft)),
            carried_job: division.as_ref().is_some_and(|r| engine.carried_job(r)),
            // A participant in the original plan need not have heard
            // the private reply. Match both the source and its actual speech.
            private_work_reply: listeners.is_empty() && division.as_ref().is_some_and(|role| {
                matches!(role.step.as_str(), "choose" | "accept" | "counter" | "decline")
                    && engine.receipts().last().is_some_and(|receipt| {
                    receipt.events().iter().any(|e| shared(e) && e.sequence() == role.source)
                        && receipt.events().last().is_some_and(|e| shared(e) && e.witnesses().len() == 2
                            && matches!(e.outcome(), Effect::Said(line)
                                if line.speaker == speaker && line.text == role.answer
                                    && line.audience.len() == 1 && line.audience.contains(&seed.player)))
                })
            }),
            unresolved_inspection: engine.unresolved_inspection(speaker, &audience),
            division,
            mentioned_tasks,
            needs_recipient_in_audience,
            takes_visit_floor,
            gives_visit_floor: engine.gives_visit_floor(speaker, draft),
            returned_offer: engine.returned_offer(speaker, &audience, draft),
            suggested_performer: engine.suggested_performer(speaker, &audience, draft),
            open_offer: engine.current_role_offer(speaker, &audience),
            open_course_terms: if listeners.is_empty() {
                engine.open_course_terms(speaker, draft)
            } else {
                None
            },
            shared_improv,
            shared_attempts,
            shared_observation,
            observed_action,
            rehearsal,
            work_evidence: engine.state().creator.as_ref()
                .and_then(|s| s.work_evidence(speaker, &audience, draft)),
            priority_answer: engine.job_priority_answer(speaker, &audience, draft),
            just_agreed: responsibility.is_some_and(|job| {
                engine.receipts().last().is_some_and(|turn| {
                    let restated = matches!(&turn.request().intent,
                        Intent::Dialogue { interpretation: Some(i), .. }
                        | Intent::GroupDialogue { interpretation: Some(i), .. }
                            if i.label == "Answer the choice of job");
                    turn.events().iter().any(|e| shared(e) && (
                        e.sequence() == job.source || restated && matches!(e.outcome(), Effect::Said(line)
                            if line.speaker == speaker && line.text == job.answer)
                    ))
                })
            }),
            open_responsibility: responsibility.map(|r| r.answer.clone()),
            open_threads: engine
                .state()
                .creator
                .as_ref()
                .map(|s| s.open_threads_for(speaker, &audience))
                .unwrap_or_default(),
            own_detail_acknowledgment: own_detail_acknowledgment(
                engine, speaker, here, &audience, draft,
            ),
            shared_trip_from,
            here_since_opening: last_trip.is_none(),
            witnessed_scheduled_arrival: witnessed_scheduled_arrival(engine, speaker),
            active_player_goal: engine
                .state()
                .creator
                .as_ref()
                .and_then(|state| state.goal.as_ref())
                .filter(|goal| goal.status == crate::engine::CreatorGoalStatus::Active)
                .map(|goal| goal.title.clone()),
            current_place: character.current_place,
            advice_context: character.advice_context,
            personal_checkin: draft.trim_end().ends_with('?')
                && !draft.trim_end().trim_end_matches('?').contains(['.', '!', '?', ';', '\n'])
                && character.personal_history.as_ref().is_some_and(|h| h.addressed_by(draft)),
            elsewhere_gesture: engine.elsewhere_gesture(draft).map(str::to_owned),
            reported_action: character.relevant_result.as_ref()
                .filter(|r| r.player_account).map(|r| r.detail.clone()),
            recalls_player_action: character.action_question
                && character.relevant_result.as_ref().is_none_or(|r| r.player_account || r.demonstration.is_some()),
            opening_evidence: character.opening_evidence,
            opening_belongs_to_speaker: character.opening_belongs_to_speaker,
            last_imitation: engine.last_imitation(speaker, &audience, draft),
            last_shared_movement,
            // A change made privately supersedes the old cue. Select the most
            // recent direction to this person before testing the wider audience,
            // so a newer private revision cannot resurrect an obsolete word.
            signal_direction: engine
                .receipts()
                .iter()
                .rev()
                .find_map(|receipt| {
                    let i = match &receipt.request().intent {
                        Intent::Dialogue {
                            interpretation: Some(i),
                            audience,
                            ..
                        } if audience.contains(speaker) => i,
                        Intent::GroupDialogue {
                            interpretation: Some(i),
                            speaker: who,
                            ..
                        } if who == speaker => i,
                        _ => return None,
                    };
                    if !matches!(
                        i.label.as_str(),
                        "Discuss a future cue" | "Replace the cue" | "Retire the cue"
                    ) {
                        return None;
                    }
                    let heard = receipt.events().iter().any(|e| {
                        shared(e)
                            && matches!(e.outcome(), Effect::Said(line) if line.speaker == speaker)
                    });
                    Some(heard.then(|| (i.label.clone(), i.original.clone())))
                })
                .flatten(),
            after_demonstration: engine.receipts().iter().rev().take(7)
                .position(|r| r.events().iter().any(|event| shared(event)
                    && matches!(event.outcome(), Effect::CreatorDialogue(fx)
                        if fx.gameplay.iter().any(|g| g.demonstration.is_some()))))
                .unwrap_or(0),
            shared_permission_block: engine.receipts().last().and_then(|r| {
                let said = r.events().iter().any(|event| shared(event)
                    && matches!(event.outcome(), Effect::Said(line)
                        if line.speaker == speaker && line.audience.contains(&seed.player)));
                if !said {
                    return None;
                }
                r.events().iter().find_map(|event| {
                    let Effect::CreatorDialogue(fx) = event.outcome() else { return None; };
                    let [result] = fx.gameplay.as_slice() else { return None; };
                    if !shared(event) || result.kind != CreatorGameplayKind::Setback
                        || result.title != "Keeper's decision"
                        || result.agreement.is_some() || result.accord.is_some()
                    {
                        return None;
                    }
                    // Only resolve names present in this exact engine receipt.
                    // Do not expose invisible rules or infer a holder from location.
                    let objects = &origin.creator_rules.as_ref()?.practical_objects;
                    engine.state().actors.values().find_map(|owner| {
                        objects.iter().find(|tool| result.detail.starts_with(&format!(
                            "{} controls the {}.", owner.name, tool.name
                        ))).map(|tool| (owner.name.clone(), tool.name.clone()))
                    })
                })
            }),
            visit_topic: engine.receipts().last().and_then(|r| {
                if !matches!(&r.request().intent,
                    Intent::Dialogue { interpretation: Some(i), .. }
                    | Intent::GroupDialogue { interpretation: Some(i), .. }
                        if i.label == "Check for a reply") {
                    return None;
                }
                // The answer can contain a pronoun or just a pause. Supply
                // the earlier subject, never the contents of a private aside.
                let event = r.events().last()?;
                if !shared(event) || !matches!(event.outcome(), Effect::Said(line) if line.speaker == speaker) {
                    return None;
                }
                engine.receipts().iter().rev().skip(1).take(5)
                    .map_while(|turn| turn.events().last())
                    .take_while(|event| matches!(event.outcome(), Effect::Said(_)))
                    .find_map(|event| {
                        let (_, topic) = engine.question_target(event, speaker, &audience)?;
                        Some(topic.clone())
                    })
            }),
            previous_consultation: engine.receipts().last().is_some_and(|r| {
                r.events().iter().any(|event| shared(event)
                    && matches!(event.outcome(), Effect::Said(line) if line.speaker == speaker))
                    && matches!(&r.request().intent,
                    Intent::Dialogue { interpretation: Some(i), .. }
                    | Intent::GroupDialogue { interpretation: Some(i), .. }
                        if i.label == "Discuss possible terms"
                            || (matches!(i.label.as_str(), "Consider the proposal" | "Discuss a possibility")
                                && draft.trim_end().ends_with('?')
                                && draft.split_whitespace().any(|s| s.eq_ignore_ascii_case("if"))))
            }),
            last_heard_with: engine.receipts().last().and_then(|r| {
                let first = r.events().iter().find(|e| matches!(e.outcome(),
                    Effect::Said(line) if line.speaker == seed.player))?;
                let last = r.events().last()?;
                if !shared(first) || !shared(last) || first.witnesses() != last.witnesses()
                    || !matches!(last.outcome(), Effect::Said(line) if line.speaker == speaker)
                {
                    return None;
                }
                others(last)
            }),
            last_saw_with: engine.receipts().last().and_then(|r| {
                r.events().iter().rev().filter(|e| shared(e)).find_map(|e| {
                    let Effect::CreatorDialogue(fx) = e.outcome() else { return None };
                    let action = fx.gameplay.iter().find_map(|g| g.demonstration.as_ref())?;
                    Some((bounded(action, 180), others(e)?))
                })
            }),
            focus: if listeners.is_empty() { DialogueFocus::select(engine, speaker, draft) }
                else { DialogueFocus::default() },
            shared_previous_reply: engine.receipts().last().and_then(|r| {
                r.events().iter().rev().find_map(|event| {
                    let Effect::Said(line) = event.outcome() else { return None; };
                    (shared(event) && line.speaker == speaker && line.audience.contains(&seed.player))
                        .then(|| bounded(&line.text, 240))
                })
            }),
            shared_cue_context: engine
                .receipts()
                .iter()
                .rev()
                .take(6)
                .map_while(|r| {
                    // Inspect the player's actual utterance, never an NPC's
                    // reply or a model's quotation of something heard earlier.
                    let event = r.events().iter().find(|event| {
                        matches!(event.outcome(), Effect::Said(line) if line.speaker == seed.player)
                    })?;
                    let Effect::Said(line) = event.outcome() else {
                        return None;
                    };
                    (shared(event) && line.text.len() <= 600).then(|| line.text.clone())
                })
                .collect(),
            shared_demonstrations,
            asks_about_view_report: engine
                .shared_view_report(speaker, &audience, draft)
                .is_some(),
            surface_contact: engine
                .creator_surface_contact(speaker, draft)
                .map(|action| action.replace(" with my ", " with your ")),
            contact_report: engine.creator_contact_report(speaker, draft),
            witnessed_contact: engine.witnessed_contact(speaker, &audience, draft),
            observation_attempt: engine.agreed_observation_attempt(speaker, &audience, draft),
            listening_attempt: engine.agreed_listening_attempt(speaker, &audience, draft),
            agreed_player_attempt: engine.attempting_agreed_part(speaker, &audience, draft),
            coordinated_comparison: engine.coordinated_comparison(speaker, &audience, draft),
            comparison_reference: engine.comparison_reference(speaker, &audience, draft),
            reference_with_roles: engine.comparison_reference_with_roles(speaker, &audience, draft),
            reference_to_keep: engine.trial_reference_to_keep(speaker, &audience, draft),
            active_observation_prompt: engine.active_observation_prompt(speaker, &audience, draft),
            active_helper_observation: engine.active_helper_observation(speaker, &audience, draft),
            player_comparison_report: engine.player_comparison_report(speaker, &audience, draft),
            player_view_check: engine.player_view_check(speaker, &audience, draft),
            trial_sighting: engine.trial_sighting(speaker, &audience, draft),
            observation_comparison: engine.compare_observed_views(speaker, &audience, draft),
            observation_account: engine.observed_views_account(speaker, &audience, draft),
            practical_account: engine.firsthand_trial_account(speaker, &audience, draft),
            handoff_question: engine.bounded_handoff_question(speaker, &audience, draft),
            coordinated_account: engine.coordinated_trial_account(speaker, &audience, draft),
            recent_duty_account: engine.recent_duty_account(speaker, &audience, draft),
            completed_duty_account: engine.completed_duty_account(speaker, &audience, draft),
            listening_duty_account: engine.listening_duty_account(speaker, &audience, draft),
            recent_comparison_account: engine.recent_comparison_account(speaker, &audience, draft),
            hypothetical_contact: draft.trim().to_lowercase().strip_suffix('?').and_then(
                |question| {
                    let contact = [
                        "what would happen if i ",
                        "what could happen if i ",
                        "what if i ",
                    ]
                    .into_iter()
                    .find_map(|prefix| question.strip_prefix(prefix))?;
                    // A would-be act supplies vocabulary for an answer only.
                    // It never enters the action wire or the witness record.
                    engine
                        .creator_surface_contact(speaker, &format!("I {contact}"))
                        .map(|action| action.replace(" with my ", " with your "))
                },
            ),
            here: here_name,
            exits,
            account_comparison: engine.account_comparison(speaker, &audience, draft),
            named_duty: engine.named_duty_account(speaker, &audience, draft),
            addressed_question: engine.last_addressed_question(speaker, &audience),
            heard_after_question: engine.heard_after_question(speaker, &audience),
            direct_questions: if draft.trim_end().ends_with('?') && draft.to_lowercase().contains("ask") {
                engine.direct_questions(speaker, &audience)
            } else {
                Vec::new()
            },
            present_helpers,
            question_for_me,
            object_question: engine.receipts().last().and_then(|receipt| {
                let (Intent::Dialogue { interpretation: Some(i), .. }
                    | Intent::GroupDialogue { interpretation: Some(i), .. }) = &receipt.request().intent
                    else { return None };
                let [ask, _, answer] = receipt.events() else { return None };
                let (Effect::Said(input), Effect::Said(line)) = (ask.outcome(), answer.outcome())
                    else { return None };
                (i.label == "Identify the indicated item" && i.model_profile.is_some()
                    && receipt.events().iter().all(shared) && line.speaker == speaker
                    && input.speaker == seed.player && input.text == i.original
                    && line.text.trim_end().ends_with('?') && i.original.len() <= 240)
                    .then(|| i.original.clone())
            }),
            last_question: engine.receipts().last().and_then(|receipt| {
                let event = receipt.events().last()?;
                let Effect::Said(line) = event.outcome() else { return None; };
                (shared(event) && line.speaker == speaker && line.text.trim_end().ends_with('?'))
                    .then(|| line.text.clone())
            }),
            co_listeners: listeners
                .iter()
                .filter_map(|id| engine.state().actors.get(id).map(|a| a.name.clone()))
                .collect(),
            visit_listeners: if engine.visiting_companion(speaker) {
                listeners
                    .iter()
                    .filter_map(|id| engine.state().actors.get(id).map(|a| a.name.clone()))
                    .collect()
            } else {
                Vec::new()
            },
            props,
            evidence,
            recent,
        })
    }

    /// Check the actual candidate against current rules and audience. Only
    /// meaningful game effects qualify; a conversational echo is insufficient.
    pub fn creator_wayfinding_effect(
        &self,
        session: &str,
        scope: &Scope,
        revision: u64,
        speaker: &str,
        listeners: &[String],
        candidate: &str,
    ) -> Option<String> {
        self.creator_checked_dialogue_effect(
            session, scope, revision, speaker, listeners, candidate, None,
        )
    }

    /// Preview an interpreted utterance with precisely the provenance that the
    /// ordinary Send request will use. The preview writes no dialogue or state.
    #[allow(
        clippy::too_many_arguments,
        reason = "Match the host call signature including scope and revision."
    )]
    pub fn creator_checked_dialogue_effect(
        &self,
        session: &str,
        scope: &Scope,
        revision: u64,
        speaker: &str,
        listeners: &[String],
        candidate: &str,
        interpretation: Option<crate::contracts::DialogueInterpretation>,
    ) -> Option<String> {
        self.creator_checked_dialogue_record(
            session,
            scope,
            revision,
            speaker,
            listeners,
            candidate,
            interpretation,
        )
        .map(|effect| effect.title)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Match the host call signature including scope and revision."
    )]
    pub fn creator_checked_dialogue_record(
        &self,
        session: &str,
        scope: &Scope,
        revision: u64,
        speaker: &str,
        listeners: &[String],
        candidate: &str,
        interpretation: Option<crate::contracts::DialogueInterpretation>,
    ) -> Option<crate::engine::CreatorGameplayEffect> {
        self.creator_checked_dialogue_summary(
            session,
            scope,
            revision,
            speaker,
            listeners,
            candidate,
            interpretation,
        )
        .map(|(effect, _)| effect)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Match the host call signature including scope and revision."
    )]
    pub fn creator_checked_dialogue_summary(
        &self,
        session: &str,
        scope: &Scope,
        revision: u64,
        speaker: &str,
        listeners: &[String],
        candidate: &str,
        interpretation: Option<crate::contracts::DialogueInterpretation>,
    ) -> Option<(crate::engine::CreatorGameplayEffect, bool)> {
        self.creator_dialogue_preview(
            session,
            scope,
            revision,
            speaker,
            listeners,
            candidate,
            interpretation,
        )
        .and_then(|preview| preview.last_effect)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Match the host call signature including scope and revision."
    )]
    pub fn creator_dialogue_preview(
        &self,
        session: &str,
        scope: &Scope,
        revision: u64,
        speaker: &str,
        listeners: &[String],
        candidate: &str,
        interpretation: Option<crate::contracts::DialogueInterpretation>,
    ) -> Option<CreatorDialoguePreview> {
        let mut state = self.state.lock().ok()?;
        let engine = current_engine(&mut state, session, scope, revision).ok()?;
        let audience = std::iter::once(speaker.to_owned())
            .chain(listeners.iter().cloned())
            .collect();
        if let Some(wire) = candidate
            .strip_prefix("Open scene: ")
            .and_then(|wire| serde_json::from_str::<serde_json::Value>(wire).ok())
        {
            if let Some(line) = wire["line"].as_str() {
                let person = engine.state().actors.get(speaker)?;
                let shared = engine.state().actors.iter().any(|(id, other)| {
                    id != speaker
                        && other.name.split_whitespace().next()
                            == person.name.split_whitespace().next()
                });
                if !shared && uses_own_vocative(line, &person.name) {
                    return None;
                }
                // A lightly edited copy can exchange the roles even if one
                // extra word defeats the exact-substring check. Attributed
                // evidence in a reported choice is deliberately quoted.
                if wire["report_source"].is_null() {
                    if let Some(original) = wire["original"].as_str() {
                        let response: Vec<_> = words(line).collect();
                        let player: Vec<_> = words(original).collect();
                        let copied = response
                            .windows(3)
                            .filter(|part| player.windows(3).any(|span| span == *part))
                            .count();
                        if response.len() >= 8 && copied * 4 >= (response.len() - 2) * 3 {
                            // An explicit agreement must be able to read back
                            // the work verbatim. Only the helper's validated
                            // clause can qualify. The engine still verifies
                            // the original, both roles and the commitment.
                            let work = &wire["division"];
                            let own_role = wire["act"] == "respond"
                                && work["step"] == "accept"
                                && work["source"].is_null()
                                && work["helper_task"].as_str().is_some_and(|task| {
                                    Engine::work_acceptance_lines(task, &person.name)
                                        .iter()
                                        .any(|form| form == line)
                                });
                            if !(own_role
                                || wire["act"] == "respond"
                                    && Engine::qualified_identity_reply(original, line))
                            {
                                return None;
                            }
                        }
                    }
                }
            }
        }
        let intent = if listeners.is_empty() {
            Intent::Dialogue {
                text: candidate.into(),
                audience,
                interpretation,
            }
        } else {
            Intent::GroupDialogue {
                text: candidate.into(),
                speaker: speaker.into(),
                audience,
                interpretation,
            }
        };
        let request = Request {
            version: VERSION,
            scope: scope.clone(),
            expected_revision: revision,
            turn: format!("wayfinding-preview-{revision}"),
            intent,
        };
        let proposal = Engine::proposal(&request).ok()?;
        let receipt = engine.preview(&request, &proposal).ok()?;
        let earns_ending = creator_effects(&receipt).any(|effect| effect.ending.is_some());
        let last_effect = creator_effects(&receipt)
            .flat_map(|fx| {
                fx.gameplay
                    .iter()
                    .map(move |effect| (effect.clone(), fx.checked_action.is_some()))
            })
            .last();
        let witnessed_reply = engine.witnessed_answer(&request).is_some();
        let practical = creator_effects(&receipt).any(|effect| effect.practical);
        let runs_trial = creator_effects(&receipt).any(|fx| {
            fx.gameplay.iter().any(|e| {
                e.kind == crate::engine::CreatorGameplayKind::Performed && e.practical.is_some()
            })
        });
        let unbound_offer = last_effect.as_ref().is_some_and(|(e, checked)| {
            !checked && e.kind == crate::engine::CreatorGameplayKind::Declined
                && e.agreement.is_some_and(|id| engine.unbound_offer(&request, &proposal, id))
        });
        Some(CreatorDialoguePreview {
            unbound_offer,
            runs_trial,
            last_effect,
            earns_ending,
            witnessed_reply,
            practical,
            opening_voice_eligible: allows_opening_voice(&receipt),
        })
    }
}

/// Negative preferences about a method do not commit the player to a new
/// objective. An explicit reference to the whole job or its title can still
/// go through the ordinary withdrawal / replacement interpretation.
pub(super) fn retires_tactic(goal: &str, draft: &str) -> bool {
    let first_clause = draft.split(['.', '!', '?', ';']).next().unwrap_or(draft);
    let clause = words(first_clause).collect::<Vec<_>>();
    let Some(action) = clause.iter().position(|word| {
        matches!(
            word.as_str(),
            "drop"
                | "abandon"
                | "scrap"
                | "ditch"
                | "skip"
                | "forget"
                | "stop"
                | "cancel"
                | "shelve"
        )
    }) else {
        return false;
    };
    let prefatory = &clause[..action];
    if !prefatory.iter().all(|word| {
        matches!(
            word.as_str(),
            "i" | "d"
                | "m"
                | "ll"
                | "we"
                | "let"
                | "s"
                | "would"
                | "rather"
                | "sooner"
                | "want"
                | "like"
                | "to"
                | "just"
                | "please"
                | "will"
                | "can"
                | "should"
                | "going"
        )
    }) {
        return false;
    }
    let subject = &clause[action + 1..];
    !subject.iter().any(|word| {
        matches!(
            word.as_str(),
            "goal" | "objective" | "job" | "assignment" | "responsibility" | "project"
        )
    }) && !words(goal)
        .filter(|word| voice_keyword(word))
        .any(|word| subject.iter().any(|term| noun_key(term) == noun_key(&word)))
}

// Thanking someone for an earlier act cannot authorize a new invitation.
// A separate request can still carry an invitation in the same turn.
pub(super) fn gratitude_only(draft: &str, speaker: &str) -> bool {
    if Engine::simple_acknowledgment(draft, speaker) {
        return true;
    }
    let name = words(speaker).collect::<Vec<_>>();
    let mut clauses = draft
        .split(['.', '!', '?', ';', ',', '\n', '—'])
        .map(|clause| words(clause).collect::<Vec<_>>())
        .filter(|clause| {
            !clause.is_empty()
                && clause != &name
                && name
                    .first()
                    .is_none_or(|first| clause.as_slice() != std::slice::from_ref(first))
        })
        .peekable();
    clauses.peek().is_some()
        && clauses.all(|clause| {
            let tokens = clause.iter().map(String::as_str).collect::<Vec<_>>();
            let thanks = matches!(
                tokens.as_slice(),
                ["thanks", ..]
                    | ["thank", "you", ..]
                    | ["many", "thanks", ..]
                    | ["i", "appreciate", ..]
            );
            let asks_again = tokens.windows(3).any(|words| {
                matches!(
                    words,
                    ["and" | "but", "can" | "could" | "will" | "would", "you"]
                        | ["and" | "but", "please", _]
                        | ["and" | "but", "i", "invite"]
                )
            });
            thanks && !asks_again
        })
}

impl WayfindingScene {
    pub fn suggestion_for(&self, action: &str) -> Option<&str> {
        let reply = self.shared_previous_reply.as_deref()?;
        action_account::continues_idea(self.shared_cue_context.first()?, reply, action)
            .then_some(reply)
    }

    pub fn matches_account(&self, line: &str) -> bool {
        self.reported_action.as_ref().is_some_and(|source| action_account::supports(source, line))
    }

    /// Check a whole phrase within one source the current audience can use.
    pub fn has_established_detail(&self, detail: &str) -> bool {
        let detail = words(detail).collect::<Vec<_>>();
        !detail.is_empty()
            && self
                .evidence
                .iter()
                .chain(self.current_place.iter())
                .chain(self.opening_evidence.iter())
                .any(|source| {
                    let words = words(source).collect::<Vec<_>>();
                    words.windows(detail.len()).any(|known| known == detail)
                })
    }

    pub fn retires_tactic(&self, draft: &str) -> bool {
        let Some(goal) = &self.active_player_goal else {
            return false;
        };
        retires_tactic(goal, draft)
    }

    /// In a mixed turn, "I want [someone] to ... . [request]" explains
    /// why we are trying something. It does not cancel an existing job.
    pub fn stated_outcome(draft: &str) -> Option<&str> {
        let (aim, request) = draft.trim().split_once(['.', '!', ';', '\n'])?;
        let aim = aim.trim();
        if request.trim().is_empty() || aim.contains(['?', '“', '"']) || aim.chars().count() > 160
        {
            return None;
        }
        let lower = aim.to_ascii_lowercase();
        let target = ["i want ", "i'd like ", "i’d like ", "i need "]
            .into_iter()
            .find_map(|p| lower.strip_prefix(p))?;
        let (who, what) = target.split_once(" to ")?;
        (!who.starts_with("to ")
            && who != "you"
            && !who.trim().is_empty()
            && !what.trim().is_empty())
        .then_some(aim)
    }

    pub fn assigns_self_as_other(&self, reply: &str) -> bool {
        let Some(name) = self.speaker.split_whitespace().next() else {
            return false;
        };
        let words: Vec<_> = words(reply).collect();
        words.windows(2).any(|p| {
            p[1].eq_ignore_ascii_case(name)
                && matches!(
                    p[0].as_str(),
                    "need" | "want" | "ask" | "tell" | "let" | "have" | "help" | "with"
                )
        })
    }

    pub fn has_player_goal(&self) -> bool {
        self.active_player_goal.is_some()
    }

    pub fn candidate(
        &self,
        draft: &str,
        read: &WayfindingReading,
    ) -> Option<CreatorActionCandidate> {
        use WayfindingIntent::*;
        if matches!(read.intent, Goal | Decline) && self.retires_tactic(draft) {
            return None;
        }
        let terms = quote(draft, &read.terms);
        let (label, text) = match read.intent {
            Goal => ("Set my goal", format!("My goal is to {}", terms?)),
            Decline => ("Leave this job", format!("I leave this job to {}", terms?)),
            Recruit => {
                if gratitude_only(draft, &self.speaker) {
                    return None;
                }
                let mode = match read.decision.as_str() {
                    "come_along" => "[come along]",
                    "stay_here" => "[stay here]",
                    _ => return None,
                };
                // The command carries the full scope on one line. The
                // interpretation retains the player’s original draft.
                let terms = terms?.split_whitespace().collect::<Vec<_>>().join(" ");
                (
                    "Invite this person to help",
                    format!("I invite you to help with {terms} {mode}"),
                )
            }
            Testimony => (
                "Ask for their own account",
                format!("I ask you to speak for yourself about {}", terms?),
            ),
            Travel => {
                let (place, people) = self.exits.iter().find(|(name, residents)| {
                    name.eq_ignore_ascii_case(&read.destination)
                        || residents
                            .iter()
                            .any(|p| p.eq_ignore_ascii_case(&read.destination))
                })?;
                // Require a destination named by the player or a resident they
                // name explicitly. Never move for a hypothetical suggestion.
                if quote(draft, place).is_none()
                    && !people
                        .iter()
                        .any(|p| words(p).any(|word| words(draft).any(|token| token == word)))
                {
                    return None;
                }
                ("Travel to this location", format!("Go to {place}"))
            }
            Trial => {
                let (tool, ops) = self
                    .props
                    .iter()
                    .find(|(tool, _)| tool.eq_ignore_ascii_case(&read.tool))?;
                let op = ops
                    .iter()
                    .find(|op| op.eq_ignore_ascii_case(&read.operation))?;
                let keeper = quote(draft, &read.keeper_position)?;
                let player = quote(draft, &read.player_position)?;
                if player.eq_ignore_ascii_case(keeper) {
                    return None;
                }
                ("Propose two observing positions",format!("Could you {op} at the {keeper} using the {tool} while I watch from the {player}? {}",terms.unwrap_or("")))
            }
            Talk | Cue | Clarify => return None,
        };
        (text.len() <= MAX_TEXT_BYTES && !text.chars().any(char::is_control)).then(|| {
            CreatorActionCandidate {
                label: label.into(),
                text,
            }
        })
    }
}
