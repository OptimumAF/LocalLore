//! An account records where the observer saw something and who heard them say it.
//! Repeating it preserves attribution; it never moves the recipient to the original scene.
use super::*;

#[path = "creator_demonstration.rs"]
mod demonstration;
pub(in crate::engine) use demonstration::record as record_demonstration;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Testimony {
    pub observer: String,
    pub place: String,
    pub evidence: String,
    pub listeners: Vec<String>,
    pub reaction: String,
}

impl Engine {
    /// Trace the telling back to a witnessed demonstration. Having heard
    /// a report doesn't rule out also seeing the gesture in person.
    pub(crate) fn indirect_observer(
        &self, speaker: &str, audience: &BTreeSet<String>, source: u64,
    ) -> Option<String> {
        let events = || self.receipts().iter().flat_map(|r| r.events());
        let telling = events().find(|e| e.sequence() == source)?;
        if !telling.witnesses().contains(speaker) || !audience.is_subset(telling.witnesses()) {
            return None;
        }
        let Effect::CreatorDialogue(effect) = telling.outcome() else { return None; };
        let account = effect.gameplay.iter().find(|g| g.title == "Demonstration recounted" && g.source == source)?;
        let report = account.testimony.as_ref()?;
        let original = account.agreement?;
        let seen = events().find(|e| e.sequence() == original)?;
        if seen.witnesses().contains(speaker) || !seen.witnesses().contains(&report.observer)
            || !report.listeners.iter().any(|id| id == speaker)
            || !report.evidence.starts_with("I saw that ")
        {
            return None;
        }
        Some(self.state.actors.get(&report.observer)?.name.clone())
    }

    /// Find the other speaker behind a received movement. The listener's
    /// presence in the scene alone does not establish receipt.
    pub(crate) fn received_motion_source(
        &self, speaker: &str, audience: &BTreeSet<String>, draft: &str,
    ) -> Option<(u64, String, bool)> {
        let question = draft.trim().strip_suffix('?')?;
        // A short personal follow-up can point back only to the immediately
        // shared topic. A named object, a new turn or a wider audience must
        // never dig up a different private telling.
        let terms = words(question).collect::<Vec<_>>();
        let received = terms.windows(2).any(|pair| {
            matches!(pair[0].as_str(), "tell" | "told") && pair[1] == "you"
        }) && terms.iter().any(|w| matches!(w.as_str(), "it" | "that" | "this"));
        let relay = terms.len() <= 23
            && terms.iter().any(|w| matches!(w.as_str(), "it" | "that" | "this" | "heard"))
            && terms.iter().any(|w| matches!(w.as_str(), "tell" | "repeat" | "share" | "explain" | "say" | "pass"))
            && !terms.iter().any(|w| matches!(w.as_str(), "me" | "my" | "and" | "instead"))
            && !audience.iter().filter(|id| *id != &self.seed.player)
                .filter_map(|id| self.state.actors.get(id))
                .any(|actor| words(&actor.name).any(|w| terms.contains(&w)));
        // A private chain of consultation can establish non-delivery.
        // Don't infer a negative from merely failing to find a record.
        let delivery = terms.len() <= 16
            && terms.iter().any(|w| matches!(w.as_str(), "it" | "that" | "this"))
            && terms.iter().any(|w| matches!(w.as_str(), "anybody" | "anyone" | "someone" | "somebody" | "yet"))
            && matches!(terms.first().map(String::as_str), Some("did" | "have"))
            && terms.get(1).is_some_and(|subject| subject == "you")
            && terms.iter().any(|w| matches!(w.as_str(), "told" | "passed" | "shared" | "repeated" | "relayed" | "tell" | "share" | "pass"))
            && !terms.iter().any(|w| matches!(w.as_str(), "and" | "my" | "me" | "the" | "a" | "if"));
        let personal = terms.iter().any(|w| matches!(w.as_str(), "it" | "that" | "there"))
            && terms.iter().any(|w| matches!(w.as_str(), "see" | "saw" | "witness" | "present" | "there" | "firsthand"))
            && terms.len() <= 11
            && !terms.iter().any(|w| matches!(w.as_str(), "and" | "or" | "if" | "my" | "the" | "a" | "your"));
        if (personal || relay || delivery || received) && !question.contains(['?', '.', '!', ';', '\n'])
            && terms.iter().any(|w| w == "you")
        {
            let previous = self.receipts().last()?.events().iter().find_map(|e| match e.outcome() {
                Effect::CreatorDialogue(effect) if e.witnesses().contains(speaker)
                    && audience.is_subset(e.witnesses()) => Some(effect),
                _ => None,
            })?;
            let source = previous.gameplay.iter().find_map(|g| match g.title.as_str() {
                "Listener recalls the account" => g.agreement,
                "Demonstration recounted" => Some(g.source),
                _ => None,
            })?;
            if delivery {
                // The teller's utterance belongs to the same receipt.
                // Only allow immediately consecutive private recalls between
                // that telling and this question. Never cross a group reply,
                // other action, topic change or interruption.
                for r in self.receipts().iter().rev() {
                    if r.events().iter().any(|e| e.sequence() == source) { break; }
                    if !r.events().iter().any(|e| matches!(e.outcome(),
                        Effect::CreatorDialogue(fx) if fx.gameplay.len() == 1
                            && fx.gameplay[0].title == "Listener recalls the account"
                            && fx.gameplay[0].agreement == Some(source)))
                        || r.events().iter().any(|e| e.witnesses().iter().any(|id|
                            id != &self.seed.player && id != speaker))
                    {
                        return None;
                    }
                }
            }
            return Some((source, self.indirect_observer(speaker, audience, source)?, delivery));
        }
        if question.contains(['?', '.', '!', ';', '\n'])
            // Hearing a body make a sound is a perception question.
            // Hearing *about* it may refer to a received report.
            || !words(question).collect::<Vec<_>>().windows(2).any(|pair| {
                matches!(pair[0].as_str(), "hear" | "heard")
                    && matches!(pair[1].as_str(), "about" | "of" | "from" | "regarding")
            })
            || !words(question).any(|w| w == "my")
        {
            return None;
        }
        let recipe = CreatorRecipe::for_seed(&self.seed);
        self.receipts().iter().rev().flat_map(|r| r.events().iter().rev()).find_map(|event| {
            if !event.witnesses().contains(speaker) || !audience.is_subset(event.witnesses()) {
                return None;
            }
            let Effect::CreatorDialogue(effect) = event.outcome() else { return None; };
            effect.gameplay.iter().rev().find_map(|entry| {
                let report = entry.testimony.as_ref()?;
                if report.observer == speaker || !report.listeners.iter().any(|id| id == speaker)
                    || !report.evidence.starts_with("I saw that ")
                    || demonstration::relevant_account(draft, &report.evidence, recipe) != Some(true)
                {
                    return None;
                }
                let observer = &self.state.actors.get(&report.observer)?.name;
                Some((entry.source, observer.clone(), false))
            })
        })
    }
}

fn topic_words(text: &str) -> Vec<String> {
    words(text)
        .filter(|w| {
            w.len() > 2
                && !matches!(
                    w.as_str(),
                    "tell"
                        | "could"
                        | "would"
                        | "what"
                        | "that"
                        | "which"
                        | "when"
                        | "there"
                        | "where"
                        | "this"
                        | "your"
                        | "own"
                        | "the"
                        | "from"
                        | "about"
                        | "before"
                        | "speak"
                        | "words"
                        | "account"
                        | "remember"
                        | "describe"
                        | "heard"
                        | "please"
                        | "you"
                        | "saw"
                        | "see"
                        | "says"
                        | "said"
                )
        })
        .collect()
}

// A player can ask for a witness's memory without asserting that the witness was there.
fn asks_to_recall_movement(question: &str, recipe: CreatorRecipe) -> bool {
    if !recipe.scoped_return()
        || !question.trim_end().ends_with('?')
        || demonstration::relevant_account(question, "", recipe).is_none()
    {
        return false;
    }
    let words: Vec<_> = words(question).collect();
    let Some(listener) = words.iter().position(|word| word == "you") else {
        return false;
    };
    let subject = &words[listener + 1..];
    let Some(recall) = subject
        .iter()
        .position(|word| matches!(word.as_str(), "recall" | "remember"))
    else {
        return false;
    };
    let memory = &subject[recall + 1..];
    memory
        .iter()
        .any(|word| matches!(word.as_str(), "i" | "me" | "my"))
        && (memory.windows(3).any(|part| part == ["what", "i", "did"])
            || memory.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "seeing" | "watching" | "noticing" | "observing" | "witnessing" | "saw"
                )
            }))
}

fn source_description<'a>(
    engine: &'a Engine,
    speaker: &str,
    question: &str,
) -> Option<(&'a str, String)> {
    let seed = &engine.seed;
    let origin = seed.initial_world.as_ref()?;
    let home = &seed.actors.get(speaker)?.location;
    let index = home.rsplit('-').next()?.parse::<usize>().ok()?;
    let place = origin.accepted.locations.get(index)?;
    let id = format!(
        "f-{}-location-{index}",
        home.strip_prefix("l-")?.rsplit_once('-')?.0
    );
    let fact = seed.facts.get(&id)?;
    if !fact.known_by.contains(speaker) || fact.discoverable_at.as_ref() != Some(home) {
        return None;
    }
    let mut sought = topic_words(question);
    let names = seed
        .actors
        .values()
        .flat_map(|actor| words(&actor.name))
        .chain(words(&place.name))
        .collect::<BTreeSet<_>>();
    sought.retain(|w| !names.contains(w));
    // Narrative before the opening's first quoted dialogue is visible setup.
    // A character's spoken supposition must not turn into physical evidence.
    let visible = place.description.split(['“', '"']).next()?;
    let lines: Vec<_> = visible
        .split_terminator(['.', '!', '?'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let rank = |line: &str| {
        let terms: Vec<_> = words(line).collect();
        sought
            .iter()
            .filter(|w| terms.iter().any(|s| noun_key(s) == noun_key(w)))
            .count()
    };
    let (i, _) = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| rank(line) > 0)
        .max_by_key(|(i, line)| (rank(line), std::cmp::Reverse(*i)))?;
    let mut result = lines[i].to_owned();
    if let Some(next) = lines.get(i + 1) {
        if [
            "on the back",
            "on its",
            "on it",
            "inside",
            "its ",
            "beside it",
            "beneath it",
            "underneath",
            "it ",
            "the mark",
            "the inscription",
            "the drawing",
            "one side",
        ]
        .iter()
        .any(|a| next.to_lowercase().starts_with(a))
        {
            result.push_str(". ");
            result.push_str(next);
        }
    }
    result.push('.');
    Some((&place.name, result))
}

pub(super) fn resolve(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    if recipe.own_suggestion_recall() {
        if let Some((prior, _, lines)) = engine.own_suggestion_followup(speaker, audience, text) {
            return Some(open_episode::recall_own_suggestion(
                text, source, prior, &lines[0], recipe,
            ));
        }
    }
    let context = if recipe.witnessed_motion() {
        demonstration::conversational_subject(engine, speaker, text, recipe)
            .map(|motion| format!("{text} About the movement: {motion}"))
    } else {
        None
    };
    let text = context.as_deref().unwrap_or(text);
    let share = text
        .strip_prefix("Share a firsthand account with ")
        .and_then(|tail| tail.split_once(": "))
        .filter(|(recipient, _)| *recipient != speaker && audience.contains(*recipient));
    let recall = text.strip_prefix("Recall a received account: ");
    let located =
        demonstration::located_question(engine, speaker, share.map_or(text, |(_, q)| q), recipe);
    let scoped_motion = located.as_ref().is_some_and(|q| q.broad);
    let q = text.to_lowercase();
    let repeat_choice = text
        .strip_prefix("Repeat the witnessed movement: ")
        .map(|q| (q, true))
        .or_else(|| {
            text.strip_prefix("Keep the demonstration verbal: ")
                .map(|q| (q, false))
        });
    let demonstration_request = recipe.observed_action()
        && (repeat_choice.is_some()
            || ([
                "could you",
                "would you",
                "will you",
                "can you",
                "please",
                "try",
                "show",
                "repeat",
                "demonstrate",
            ]
            .iter()
            .any(|t| q.contains(t))
                && [
                    "show me",
                    "show us",
                    "demonstrate",
                    "repeat",
                    "copy",
                    "mirror",
                    "try",
                    "do it",
                    "show them",
                    "show her",
                    "show him",
                    "make the",
                ]
                .iter()
                .any(|t| q.contains(t))
                && [
                    "signal",
                    "gesture",
                    "movement",
                    "what i did",
                    "yourself",
                    "with your",
                ]
                .iter()
                .any(|t| q.contains(t))));
    let asks_action = scoped_motion
        || (recipe.indirect_motion_recall() && demonstration::asks_what_was_shown(text))
        || context.is_some()
        || asks_to_recall_movement(text, recipe)
        || recipe.observed_action()
            && text.contains('?')
            && [
                "see me",
                "see my",
                "saw me",
                "saw my",
                "did i do",
                "remember me",
                "see what i",
                "noticed me",
                "notice me",
                "did you notice about my",
                "what did you see",
            ]
            .iter()
            .any(|phrase| q.contains(phrase));
    let asks_basis = recipe.observed_action()
        && text.contains('?')
        && [
            "how do you know",
            "where did you learn",
            "how did you learn",
            "who showed",
            "on record",
            "vouch",
            "from whom",
            "who told",
            "who taught",
        ]
        .iter()
        .any(|p| q.contains(p));
    // A direct question about who said something can be answered from the listener's memory.
    let asks_source = asks_basis
        || recall.is_some()
        || text.contains('?')
            && ([
                "told",
                "tell you",
                "heard",
                "said",
                "repeat",
                "secondhand",
                "firsthand",
                "your source",
                "hear it",
                "hear what",
            ]
            .iter()
            .any(|w| q.contains(w)));
    if share.is_none() && !asks_source && !asks_action && !demonstration_request {
        return None;
    }
    let mut turn = GameplayTurn::recall(text, recipe);
    turn.social_reply = true;
    if demonstration_request {
        let request = repeat_choice.map_or(text, |(q, _)| q);
        if let Some((place, action, basis)) = demonstration::find(engine, speaker, request, recipe)
        {
            let (kind,title,reply) = match repeat_choice {
                Some((_,true)) => (CreatorGameplayKind::Performed, "Witness demonstrates the movement",
                    format!("I can show you the part I saw at {place}. Watch.").to_string()),
                Some((_,false)) => (CreatorGameplayKind::Declined, "Witness keeps the account verbal",
                    format!("I can describe what I saw: {action}. I'd like to know what it means before I use it myself.")),
                None => (CreatorGameplayKind::Proposed, "Witness considers the demonstration",
                    format!("I saw that {action}. Are you asking me to do the same?")),
            };
            let detail = if repeat_choice.is_some_and(|(_, v)| v) {
                format!("{} repeats the movement they saw: {action}. The original purpose remains unconfirmed.",engine.state.actors.get(speaker)?.name)
            } else {
                reply.clone()
            };
            turn.record(kind, title, &detail, source, Some(basis));
            // The people present may learn the original observer's account. A
            // reenactment does not make them eyewitnesses to the player's gesture.
            if recipe.situated_advice() && repeat_choice.is_some() {
                let listeners: Vec<_> = audience
                    .iter()
                    .filter(|id| id.as_str() != speaker)
                    .cloned()
                    .collect();
                if !listeners.is_empty() {
                    turn.effects.last_mut()?.testimony = Some(Testimony {
                        observer: speaker.into(),
                        place: place.clone(),
                        evidence: format!("I saw that {action}."),
                        listeners,
                        reaction:
                            "I heard what you saw. The meaning is still the player's to explain."
                                .into(),
                    });
                }
            }
            if repeat_choice.is_some_and(|(_, v)| v) {
                let description = action.trim_start_matches("you ").replace("your ", "their ");
                let spoken = if recipe.situated_advice() {
                    format!("I saw that {action}. Watch.")
                } else {
                    reply
                };
                turn.reply = Some(format!(
                    "{spoken}

{} {description}.",
                    engine.state.actors.get(speaker)?.name
                ));
            } else {
                turn.reply = Some(reply);
            }
            return Some(turn);
        }
    }
    if recipe.observed_action() && (share.is_some() || asks_action || asks_basis) {
        let question = share.map_or(text, |(_, query)| query);
        if let Some((place, action, basis)) = demonstration::find(engine, speaker, question, recipe)
        {
            // Convert the player's remaining comparative into the
            // observer's perspective, without rewriting the source claim.
            let action = if recipe.group_testimony() {
                action.strip_suffix(" as i can")
                    .or_else(|| action.strip_suffix(" as i could"))
                    .map(|stem| format!("{stem} as you could"))
                    .unwrap_or(action)
            } else {
                action
            };
            let evidence = format!("I saw that {action}.");
            let listeners = audience
                .iter()
                .filter(|a| a.as_str() != speaker)
                .cloned()
                .collect::<Vec<_>>();
            let has_listener = !listeners.is_empty();
            let reply = format!(
                "{evidence} I can tell you what it looked like. Only you know what you meant."
            );
            turn.record(
                if has_listener {
                    CreatorGameplayKind::Shared
                } else {
                    CreatorGameplayKind::Lead
                },
                if has_listener {
                    "Demonstration recounted"
                } else {
                    "Witness recalls demonstration"
                },
                &reply,
                source,
                Some(basis),
            );
            turn.effects.last_mut()?.testimony = Some(Testimony {
                observer:speaker.into(), place,evidence,listeners,
                reaction:"I heard the account. I can ask the person who made the gesture what they meant.".into()
            });
            turn.reply = Some(reply);
            return Some(turn);
        }
        // A question about the player's gesture cannot be answered with an unrelated room prop.
        // If the addressed person missed the demonstration, look for an attributed account below.
    }
    if let Some((recipient, query)) = share {
        let scene_source = if scoped_motion
            || recipe.witnessed_motion()
                && demonstration::relevant_account(query, "", recipe).is_some()
        {
            None
        } else {
            source_description(engine, speaker, query)
        };
        let Some((place, evidence)) = scene_source else {
            let reply =
                "I don't have a firsthand view of that detail. What should we look at together?";
            turn.record(
                CreatorGameplayKind::Lead,
                "Limits of the account",
                reply,
                source,
                None,
            );
            turn.reply = Some(reply.into());
            return Some(turn);
        };
        let mut listeners = audience
            .iter()
            .filter(|id| id.as_str() != speaker)
            .cloned()
            .collect::<Vec<_>>();
        listeners.sort_by_key(|id| id.as_str() != recipient);
        let names = listeners
            .iter()
            .filter_map(|id| engine.state.actors.get(id))
            .map(|a| a.name.clone())
            .collect::<Vec<_>>();
        let actor = engine.state.actors.get(speaker)?;
        let reply = format!("Here's what I saw at {place}. {evidence} I can speak for that much.");
        turn.record(
            CreatorGameplayKind::Shared,
            "Firsthand account shared",
            &reply,
            source,
            None,
        );
        let reaction =
            format!("I heard you. If I pass that on, I'll say it came from you at {place}.");
        turn.effects.last_mut()?.testimony = Some(Testimony {
            observer: speaker.into(),
            place: place.into(),
            evidence,
            listeners,
            reaction,
        });
        if !names.is_empty() {
            let dir = state.direction.get_or_insert_with(Default::default);
            dir.source = source;
            dir.decision = format!(
                "{} gave {} a firsthand account from {place}.",
                actor.name,
                names.join(" and ")
            );
            dir.next = format!(
                "Decide what to do with the account {} heard.",
                names.join(" and ")
            );
        }
        turn.reply = Some(reply);
        return Some(turn);
    }
    let query = recall.unwrap_or(text);
    let indirect = recipe.indirect_motion_recall() && demonstration::asks_what_was_shown(query);
    let result=engine.receipts().iter().rev().flat_map(|r| r.events().iter().rev()).find_map(|e|{
        if !e.witnesses().contains(speaker)|| !audience.is_subset(e.witnesses()) {return None;}
        let Effect::CreatorDialogue(fx)=e.outcome() else{return None;};
        fx.gameplay.iter().rev().find_map(|g|{
            if g.title == crate::engine::creator_personal_choice::SHARED { return None; }
            let t=g.testimony.as_ref()?;
            if !t.listeners.iter().any(|id|id==speaker) || located.as_ref().is_some_and(|q|q.place!=t.place) {return None;}
            if recipe.witnessed_motion() && demonstration::relevant_account(query,&t.evidence,recipe)==Some(false) {return None;}
            let against = topic_words(query);
            let mentioned=engine.state.actors.get(&t.observer).is_some_and(|a|words(&a.name).any(|n|against.contains(&n)));
            let topic=topic_words(&t.evidence);
            let refers_back=["their account","your source","tell you","tell me","hear it","they said","she said","he said","the account","her account","his account","repeat","told you","hear that","heard that","she saw","he saw"].iter().any(|s|q.contains(s));
            let demonstration = (demonstration_request || indirect) && t.evidence.starts_with("I saw that ");
            if !(scoped_motion || mentioned || refers_back || against.iter().any(|w| topic.contains(w)) || demonstration) {
                return None;
            }
            let witness=&engine.state.actors.get(&t.observer)?.name;
            let line=if let Some(action)=t.evidence.strip_prefix("I saw that ") {
                format!("{witness} told me that {action} That came from {witness}; I can only speak for the account I heard.")
            } else {format!("{witness} told me what they saw at {}: {} I heard their account. I didn't see it for myself.",t.place,t.evidence)};
            Some((line,g.source))
        })
    });
    if let Some((reply, basis)) = result {
        let reply = if demonstration_request {
            format!("{reply} I would have to see it myself before showing it to someone else.")
        } else {
            reply
        };
        turn.record(
            CreatorGameplayKind::Lead,
            "Listener recalls the account",
            &reply,
            source,
            Some(basis),
        );
        if recipe.scene_continuation() {
            turn.effects.last_mut()?.conduct = Some(conduct::Conduct {
                kind: conduct::ConductKind::AccountRecalled,
                observer: speaker.into(),
                basis,
                account: None,
                goal: None,
            });
        }
        turn.reply = Some(reply);
        return Some(turn);
    }
    let missing_motion = scoped_motion
        || recipe.witnessed_motion()
            && (asks_action || asks_basis || asks_source || demonstration_request)
            && demonstration::relevant_account(query, "", recipe).is_some();
    if recall.is_some() || missing_motion || indirect {
        let reply = if indirect {
            "I can’t place that from what I saw or heard. Could you show me what you mean?"
        } else if missing_motion {
            "I haven't seen that movement or heard an account of it. Who was there?"
        } else {
            "I didn't hear that account. Who was there to give it?"
        };
        turn.record(
            CreatorGameplayKind::Lead,
            "Account unheard",
            reply,
            source,
            None,
        );
        turn.reply = Some(reply.into());
        return Some(turn);
    }
    None
}
