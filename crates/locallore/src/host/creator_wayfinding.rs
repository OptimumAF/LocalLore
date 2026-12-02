//! A Director classifies the complete player utterance. It receives only the
//! current speaker's shared scene and discreet indexable options. Generated
//! words are never applied directly to the ledger.
use super::*;
use std::collections::BTreeSet;

#[derive(Serialize, Clone, PartialEq, Eq)]
pub struct WayfindingScene {
    pub speaker: String,
    pub disposition: String,
    pub here: String,
    /// Advice may refer to this place and to a demonstration shared by the
    /// people in this exchange. Other model tasks keep their existing inputs.
    #[serde(skip)]
    pub current_place: Option<String>,
    #[serde(skip)]
    pub last_shared_movement: Option<String>,
    /// Used to interpret the player's aim. A private goal must never enter another speaker's prompt.
    #[serde(skip)]
    active_player_goal: Option<String>,
    pub exits: Vec<(String, Vec<String>)>,
    pub props: Vec<(String, Vec<String>)>,
    pub evidence: Vec<String>,
    #[serde(skip)]
    pub perception_limits: Vec<String>,
    #[serde(skip)]
    pub situated_account: Option<Vec<(String, bool)>>,
    #[serde(skip)]
    pub declared_cost: Option<Vec<String>>,
    #[serde(skip)]
    pub observation_under_constraint: Option<String>,
    #[serde(skip)]
    pub own_scene_statements: Vec<String>,
    pub recent: Vec<String>,
    pub open_threads: Vec<String>,
    /// Only actions the player names or the present audience has heard about.
    #[serde(skip)]
    pub mentioned_tasks: Vec<String>,
    #[serde(skip)]
    pub personal_words: Option<(u64, String, String)>,
    #[serde(skip)]
    pub witnessed_prompt: Option<String>,
    #[serde(skip)]
    pub reported_preference: Option<(u64,String,bool)>,
    #[serde(skip)]
    pub report_reply: Option<crate::engine::ReportReply>,
    #[serde(skip)]
    pub own_persona: String,
    pub open_offer: Option<(u64, String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub division: Option<crate::engine::WorkDivisionView>,
    #[serde(skip)]
    pub needs_recipient_in_audience: bool,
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
            let normalized = scene.replace('“', "\"").replace('”', "\"");
            let pieces: Vec<_> = normalized.split('"').collect();
            for at in (1..pieces.len()).step_by(2) {
                let prior = pieces[at-1].trim_end().trim_end_matches(['.', '!', '?', ':', ',']);
                let before = prior.rsplit(['.', '!', '?']).next().unwrap_or("").trim().to_lowercase();
                let after = pieces.get(at+1).copied().unwrap_or("").trim_start().to_lowercase();
                let names: Vec<_> = engine.state().actors.iter().filter(|(_, actor)| {
                    actor.name.split_whitespace().next().is_some_and(|first|
                        before.split(|c:char| !c.is_alphanumeric()).any(|w| w == first.to_lowercase()))
                }).map(|(id,_)| id.as_str()).collect();
                let says_after = engine.state().actors.iter().find_map(|(id,actor)| {
                    let first = actor.name.split_whitespace().next()?.to_lowercase();
                    ["says", "asks", "answers", "replies", "whispers"].iter().any(|verb|
                        after.starts_with(&format!("{first} {verb}")) || after.starts_with(&format!("{verb} {first}"))).then_some(id.as_str())
                });
                if says_after.map_or(names.as_slice() == [speaker], |id| id == speaker) {
                    let mut previous: Option<&str> = None;
                    for line in pieces[at].split_inclusive(['.', '?', '!']).map(str::trim).take(5) {
                        if line.len() > 180 || !line.ends_with(['.', '!']) { previous = None; continue; }
                        // “I missed it” is not a standalone account. Keep the
                        // antecedent from this uninterrupted speech by the same
                        // person when offering a sentence with a reference.
                        let refers_back = line.split(|c:char| !c.is_alphanumeric())
                            .any(|w| matches!(w.to_lowercase().as_str(), "it" | "that" | "them" | "him" | "her" | "there"));
                        let account = previous.filter(|p| refers_back && p.len()+line.len()<225)
                            .map_or_else(||line.to_owned(), |p|format!("{p} {line}"));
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
        let mentioned_tasks = origin.creator_rules.iter().flat_map(|rules| &rules.stats)
            .flat_map(|stat| &stat.changes)
            .filter(|change| change.action.is_some())
            .filter(|change| {
                if Engine::nominal_task_performed(performed, &change.phrase) {
                    return true;
                }
                let pattern: Vec<_> = words(&change.phrase).collect();
                !pattern.is_empty()
                    && std::iter::once(draft).chain(evidence.iter().chain(&recent).map(String::as_str))
                        .any(|text| words(text).collect::<Vec<_>>().windows(pattern.len()).any(|span| span == pattern))
            })
            .map(|change| change.phrase.clone()).take(12).collect();
        let shared = |e: &crate::contracts::AcceptedEvent| e.witnesses().contains(&seed.player) && audience.is_subset(e.witnesses());
        let last_shared_movement = engine.receipts().iter().rev()
            .filter(|r|r.events().iter().any(|e| shared(e) && matches!(e.outcome(),Effect::Said(_))))
            .take(4)
            .flat_map(|r|r.events().iter().rev())
            .filter(|e|shared(e))
            .find_map(|e| {
                let Effect::CreatorDialogue(fx)=e.outcome() else {return None};
                fx.gameplay.iter().rev().find_map(|g|g.demonstration.as_deref().or_else(||{
                    let account=g.testimony.as_ref()?;
                    (account.observer==speaker).then(||account.evidence.strip_prefix("I saw that ")).flatten()
                })).map(|movement|bounded(movement.trim_end_matches('.'),160))
            });
        let division=engine.relay_conversation(speaker,&audience,draft).or_else(||engine.work_conversation(speaker,&audience,draft));
        let needs_recipient_in_audience=division.as_ref().filter(|d|d.recipient_here).and_then(|d|d.recipient.as_ref())
            .is_some_and(|name|engine.state().actors.iter().any(|(id,actor)|&actor.name==name && !audience.contains(id)));
        let personal_words = {
                let words = draft.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).collect::<Vec<_>>();
                let reports = words.iter().any(|word| matches!(word.as_str(),
                    "introduce" | "repeat" | "recount" | "quote" | "read" | "announce" | "say" | "tell" | "explain"));
                let refers_to_another = words.iter().any(|word| matches!(word.as_str(),
                    "she" | "he" | "they" | "their" | "her" | "his"))
                    || engine.state().actors.iter().any(|(id, person)| id != speaker && audience.contains(id)
                        && person.name.split_whitespace().next().is_some_and(|name| words.contains(&name.to_lowercase())));
                if reports && refers_to_another {
                    engine.select_shared_words(&audience, Some(speaker))
                } else {
                    engine.shared_personal_words(&audience)
                }
            };
        let witnessed_prompt = personal_words.as_ref().and_then(|(source, _, _)| {
            let receipt = engine.receipts().iter().find(|r|
                r.events().iter().any(|e| e.sequence() == *source && shared(e)))?;
            receipt.events().iter().find_map(|e| match e.outcome() {
                Effect::Said(claim) if claim.speaker == seed.player && shared(e)
                    && claim.source < *source => Some(claim.text.clone()),
                _ => None,
            })
        });
        Ok(WayfindingScene {
            speaker: character.speaker,
            disposition: character.persona.unwrap_or_default(),
            reported_preference: engine.reported_preference(speaker,&audience,draft),
            report_reply: engine.report_reply(speaker, &audience, draft),
            own_scene_statements,
            perception_limits: character.perception_limits,
            situated_account: character.situated_account,
            declared_cost: character.declared_cost,
            observation_under_constraint: character.observation_under_constraint,
            personal_words,
            witnessed_prompt,
            // The speaker can use their own public character sheet before
            // every listener has seen it. This excludes confidences and
            // private exchanges, which have separate witness records.
            own_persona: character_slot(engine,speaker).and_then(|slot| slot.checked_sub(1))
                .and_then(|slot| origin.accepted.characters.get(slot)).map(|person|bounded(&person.description,280)).unwrap_or_default(),
            division,
            mentioned_tasks,
            needs_recipient_in_audience,
            open_offer: engine.current_role_offer(speaker, &audience),
            open_threads: engine
                .state()
                .creator
                .as_ref()
                .map(|s| s.open_threads_for(speaker, &audience))
                .unwrap_or_default(),
            active_player_goal: engine
                .state()
                .creator
                .as_ref()
                .and_then(|state| state.goal.as_ref())
                .filter(|goal| goal.status == crate::engine::CreatorGoalStatus::Active)
                .map(|goal| goal.title.clone()),
            current_place: character.current_place,
            last_shared_movement,
            here: here_name,
            exits,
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
        self.creator_checked_dialogue_summary(session,scope,revision,speaker,listeners,candidate,interpretation).map(|(effect,_)|effect)
    }

    pub fn creator_checked_dialogue_summary(
        &self,
        session: &str,
        scope: &Scope,
        revision: u64,
        speaker: &str,
        listeners: &[String],
        candidate: &str,
        interpretation: Option<crate::contracts::DialogueInterpretation>,
    ) -> Option<(crate::engine::CreatorGameplayEffect,bool)> {
        let mut state = self.state.lock().ok()?;
        let engine = current_engine(&mut state, session, scope, revision).ok()?;
        let audience = std::iter::once(speaker.to_owned())
            .chain(listeners.iter().cloned())
            .collect();
        if let Some(wire) = candidate.strip_prefix("Open scene: ").and_then(|wire|serde_json::from_str::<serde_json::Value>(wire).ok()) {
            if let Some(line) = wire["line"].as_str() {
                let person=engine.state().actors.get(speaker)?;
                let shared=engine.state().actors.iter().any(|(id,other)|id!=speaker && other.name.split_whitespace().next()==person.name.split_whitespace().next());
                if !shared && uses_own_vocative(line,&person.name) {return None;}
                // A lightly edited copy can exchange the roles even if one
                // extra word defeats the exact-substring check. Attributed
                // evidence in a reported choice is deliberately quoted.
                if wire["report_source"].is_null() {
                    if let Some(original)=wire["original"].as_str() {
                        let response:Vec<_>=words(line).collect();
                        let player:Vec<_>=words(original).collect();
                        let copied = response.windows(3).filter(|part|player.windows(3).any(|span|span==*part)).count();
                        if response.len()>=8 && copied*4 >= (response.len()-2)*3 {return None;}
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
        let receipt = engine
            .preview(&request, &Engine::proposal(&request).ok()?)
            .ok()?;
        creator_effects(&receipt).flat_map(|fx| {
            fx.gameplay.iter().map(move |effect| (effect.clone(),fx.checked_action.is_some()))
        }).last()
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

impl WayfindingScene {
    pub fn retires_tactic(&self, draft: &str) -> bool {
        let Some(goal) = &self.active_player_goal else {
            return false;
        };
        retires_tactic(goal, draft)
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
                let mode = match read.decision.as_str() {
                    "come_along" => "[come along]",
                    "stay_here" => "[stay here]",
                    _ => return None,
                };
                (
                    "Invite this person to help",
                    format!("I invite you to help with {} {mode}", terms?),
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
