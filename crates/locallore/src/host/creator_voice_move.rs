//! An NPC may suggest investigating a lead. The proposal is speech, so it
//! cannot move either participant, spend supplies, or establish its own premise.
use super::{voice_keyword, voice_relevance, words, CreatorVoiceContext};
use serde::Serialize;

pub struct PersonalHistory {
    pub source: u64,
    pub stance: &'static str,
    pub cause: &'static str,
    pub fallback: &'static str,
}

impl PersonalHistory {
    pub(super) fn addressed_by(&self, line: &str) -> bool {
        let question = words(line).collect::<Vec<_>>();
        let personal = question
            .iter()
            .any(|w| matches!(w.as_str(), "you" | "your" | "us"));
        let feeling = question.iter().any(|w| {
            matches!(
                w.as_str(),
                "feeling"
                    | "feel"
                    | "holding"
                    | "okay"
                    | "nervous"
                    | "relieved"
                    | "comfortable"
                    | "afraid"
                    | "coping"
                    | "upset"
                    | "trust"
                    | "between"
            )
        });
        let personal_question = matches!(
            question.first().map(String::as_str),
            Some("how" | "are" | "do" | "can" | "what" | "is")
        ) || line
            .split_inclusive(['.', '!'])
            .next_back()
            .is_some_and(|s| matches!(words(s).next().as_deref(), Some("how" | "are" | "do")));
        // "We" can refer to the relationship. Do not read questions about
        // permission ("are we okay to ...") or a group task that way.
        let pair = question.iter().map(String::as_str).collect::<Vec<_>>();
        let mutual = match pair.as_slice() {
            ["are", "we", "still", "okay", rest @ ..] | ["are", "we", "okay", rest @ ..] => {
                matches!(rest, [] | ["now"] | ["after", "that"] | ["after", "all", "that"])
            }
            _ => false,
        };
        personal && feeling && personal_question || mutual
    }

    pub fn supports(&self, text: &str) -> bool {
        let line = text.to_lowercase().replace('’', "'");
        let first_person =
            line.starts_with("i ") || line.starts_with("i'm") || line.starts_with("i've");
        let context = format!("{} {} {}", self.stance, self.cause, self.fallback);
        let words = words(text).collect::<Vec<_>>();
        first_person
            && !text.ends_with('?')
            && text.split_terminator(['.', '!', '?']).count() == 1
            && voice_relevance(&words, &context) >= 1
            && line.contains(self.stance)
            && (line.contains(self.cause)
                || line.contains("you ") && voice_relevance(&words, self.cause) >= 2)
            && !line.contains("i shared")
            && !line.contains("i broke")
            && !line.contains("i kept")
            && ![
                "i had to",
                "will ",
                "everyone",
                "anything you",
                "completely",
                "no longer need",
                "the person asking",
                "my friend",
                "i decided to",
            ]
            .iter()
            .any(|claim| line.contains(claim))
    }
}

#[derive(Serialize)]
pub struct WitnessedResult {
    pub source: u64,
    pub detail: String,
    #[serde(skip)]
    pub practical: bool,
    #[serde(skip)]
    pub demonstration: Option<String>,
    #[serde(skip)]
    pub player_account: bool,
}

impl WitnessedResult {
    /// This is a witnessed deed, not a quotation or a second actor's
    /// performance. A substring match alone could let the speaker claim
    /// they also did the work.
    pub fn witnessed_deed(&self) -> Option<&str> {
        let deed = self.demonstration.as_deref()?;
        let (_, action) = self.detail.rsplit_once(" witnessed ")?;
        (deed.starts_with("you ") && action.strip_suffix('.') == Some(deed)).then_some(deed)
    }

    pub fn grounded_fallback(&self) -> String {
        if self.player_account { format!("You said, “{}”", self.detail) } else { self.detail.clone() }
    }

    pub fn supports(&self, answer: &str) -> bool {
        if self.player_account { return super::action_account::supports(&self.detail, answer); }
        if let Some(deed) = self.witnessed_deed() {
            let attribution = answer.trim_end_matches(['.', '!']).strip_suffix(deed);
            return matches!(attribution, Some("I saw " | "I watched " | "I noticed "
                | "I remember seeing " | "I remember watching "));
        }
        let topic: Vec<_> = words(answer).collect();
        let source = self.detail.to_lowercase();
        let line = answer.to_lowercase().replace('’', "'");
        let bounded = [
            "still need",
            "cannot",
            "can't",
            "only",
            "couldn't",
            "no evidence",
            "separate observation",
            "does not",
            "did not",
        ]
        .iter()
        .any(|w| source.contains(w));
        let keeps_limit = [
            "only",
            "cannot",
            "can't",
            "couldn't",
            "don't know",
            "still need",
            "separate",
            "would need",
            "wouldn't",
            "elsewhere",
            "doesn't",
            "didn't",
            "not yet",
            "not sure",
            "at that position",
            "at that seat",
        ]
        .iter()
        .any(|w| line.contains(w));
        // A demonstrated movement belongs to the player. A paraphrase
        // that omits the actor can silently reverse the observation.
        self.demonstration
            .as_deref()
            .is_none_or(|motion| line.contains(&motion.to_lowercase()))
            && !answer.ends_with('?')
            && voice_relevance(&topic, &self.detail) >= 2
            && (!bounded || keeps_limit)
    }
}

#[derive(Serialize)]
pub struct ConversationMove<'a> {
    speaker: &'a str,
    character: Option<&'a str>,
    motive: Option<&'a str>,
    stake: Option<&'a str>,
    addressed_request: bool,
    #[serde(skip)]
    comparison_exchange: bool,
    #[serde(skip)]
    scene_answer: bool,
    #[serde(skip)]
    directed_work: bool,
    player: &'a str,
    accepted: Option<&'a str>,
    witnessed_history: Option<&'a str>,
    leads: Vec<&'a str>,
}

/// A constraint can come from a shared authored fact or the witnessed scene.
/// Require the constrained object to be the target of the proposed operation:
/// moving a card beside a bolted lamp does not mean moving the lamp.
fn conflicts(proposal: &[String], fact: &str) -> bool {
    let source: Vec<_> = words(fact).collect();
    let fixed = source.iter().position(|w| {
        matches!(
            w.as_str(),
            "fixed" | "locked" | "bolted" | "welded" | "immovable" | "anchored" | "fastened"
        )
    });
    let unreachable = source
        .iter()
        .position(|w| matches!(w.as_str(), "unreachable" | "inaccessible"))
        .or_else(|| source.windows(3).position(|w| w == ["out", "of", "reach"]));
    let Some(predicate) = fixed.or(unreachable) else {
        return false;
    };
    if source[..predicate]
        .iter()
        .rev()
        .take(2)
        .any(|w| matches!(w.as_str(), "not" | "never" | "isn't"))
    {
        return false;
    }
    let Some(subject) = source[..predicate].iter().rev().find(|w| {
        !matches!(
            w.as_str(),
            "the"
                | "and"
                | "is"
                | "are"
                | "was"
                | "were"
                | "has"
                | "have"
                | "be"
                | "been"
                | "stays"
                | "stay"
                | "remains"
                | "remain"
                | "still"
                | "kept"
                | "firmly"
                | "permanently"
                | "always"
                | "completely"
        )
    }) else {
        return false;
    };
    for (i, verb) in proposal.iter().enumerate() {
        let movement = matches!(
            verb.as_str(),
            "carry"
                | "take"
                | "move"
                | "shift"
                | "roll"
                | "wheel"
                | "push"
                | "pull"
                | "drag"
                | "lift"
                | "bring"
                | "slide"
                | "turn"
                | "adjust"
                | "remove"
                | "detach"
                | "relocate"
                | "reposition"
                | "tilt"
                | "rotate"
                | "open"
        );
        if proposal[i.saturating_sub(3)..i]
            .iter()
            .any(|w| matches!(w.as_str(), "not" | "never" | "without" | "avoid" | "t"))
        {
            continue;
        }
        if !(movement
            || unreachable.is_some()
                && matches!(verb.as_str(), "reach" | "grab" | "touch" | "hold" | "use"))
        {
            continue;
        }
        let object = &proposal[i + 1..];
        let names_target = object
            .iter()
            .take_while(|w| {
                !matches!(
                    w.as_str(),
                    "to" | "toward"
                        | "near"
                        | "beside"
                        | "around"
                        | "under"
                        | "above"
                        | "before"
                        | "after"
                        | "behind"
                        | "next"
                        | "using"
                        | "with"
                        | "by"
                        | "on"
                        | "onto"
                        | "at"
                        | "from"
                        | "into"
                        | "against"
                        | "while"
                        | "and"
                )
            })
            .take(6)
            .any(|w| super::noun_key(w) == super::noun_key(subject));
        if names_target
            || object.first().is_some_and(|w| w == "it") && proposal[..i].contains(subject)
        {
            return true;
        }
    }
    false
}

impl CreatorVoiceContext {
    pub fn personal_checkin(&self) -> Option<&PersonalHistory> {
        let history = self.character.personal_history.as_ref()?;
        if self.protected || self.fixed_gameplay_reply || !self.player_words.contains('?') {
            return None;
        }
        history.addressed_by(&self.player_words).then_some(history)
    }

    /// Only repeat evidence already shared with this audience. Earlier
    /// replies are examples of wording to avoid, never a new source of facts.
    pub fn earlier_checkins(&self, history: &PersonalHistory) -> Vec<&str> {
        self.character
            .witnessed_dialogue
            .iter()
            .filter(|line| line.speaker == "character")
            .flat_map(|line| line.text.split_inclusive(['.', '!', '?']))
            .map(str::trim)
            .filter(|s| history.supports(s))
            .collect()
    }

    pub fn remembered_event(&self) -> Option<u64> {
        if self.spoken_scene.is_some() && self.observer_account_source.is_some() {
            return self.observer_account_source.flatten();
        }
        if let Some(result) = self.witnessed_result().filter(|result| result.player_account) {
            return Some(result.source);
        }
        if let Some(source) = self.observer_account_source {
            return source;
        }
        self.comparison_exchange
            .or_else(|| self.personal_checkin().map(|h| h.source))
            .or_else(|| self.witnessed_result().map(|h| h.source))
    }

    pub fn limiting_fact(&self) -> Option<&str> {
        if self.protected || self.fixed_gameplay_reply || self.includes_authored_answer {
            return None;
        }
        self.blocks_proposal(&self.player_words)
    }

    pub fn blocks_proposal(&self, proposed: &str) -> Option<&str> {
        let words: Vec<_> = words(proposed).collect();
        self.character
            .shared_facts
            .iter()
            .chain(self.character.scene.iter())
            .flat_map(|fact| fact.split_inclusive(['.', '!', '?']))
            .map(str::trim)
            .find(|fact| fact.chars().count() <= 180 && conflicts(&words, fact))
    }

    pub fn constraint_reply(&self, reply: &str, fact: &str) -> bool {
        let tokens = words(reply).collect::<Vec<_>>();
        let negative = tokens.iter().any(|w| {
            matches!(
                w.as_str(),
                "can't"
                    | "cannot"
                    | "fixed"
                    | "locked"
                    | "bolted"
                    | "welded"
                    | "immovable"
                    | "anchored"
                    | "fastened"
                    | "unreachable"
                    | "inaccessible"
            )
        });
        let negative = negative || reply.to_lowercase().contains("out of reach");
        negative && voice_relevance(&tokens, fact) >= 2 && !reply.ends_with('?')
    }

    pub fn witnessed_result(&self) -> Option<&WitnessedResult> {
        if self.protected
            || self.includes_authored_answer
            || self.fixed_gameplay_reply
            || !self.player_words.contains('?')
            || self.player_self_description.is_some()
            || self.observation_gap().is_some()
        {
            return None;
        }
        if self.character.relevant_result.as_ref().is_some_and(|result| result.player_account) {
            return self.character.relevant_result.as_ref();
        }
        if self.limiting_fact().is_some()
            || self.personal_checkin().is_some()
            || self.priority_answer().is_some()
            || self.aside_brief().is_some()
            || self.source_question().is_some()
        {
            return None;
        }
        self.character.relevant_result.as_ref()
    }

    fn last_spoken(&self) -> Option<&str> {
        self.character
            .witnessed_dialogue
            .iter()
            .rev()
            .find(|line| line.speaker == "character")
            .map(|line| line.text.as_str())
    }

    pub fn repeats_witnessed_reply(&self, reply: &str) -> bool {
        let new = words(reply).collect::<Vec<_>>();
        new.len() >= 5
            && self
                .character
                .witnessed_dialogue
                .iter()
                .filter(|line| line.speaker == "character")
                .flat_map(|line| line.text.split_inclusive(['.', '!', '?']))
                .any(|sentence| words(sentence).eq(new.iter().cloned()))
    }

    /// The previous question has already been spoken on this branch. Respond
    /// to the player's answer, even if it changes the subject or raises a limit.
    pub fn followup_brief(&self) -> Option<serde_json::Value> {
        let question = self
            .last_spoken()?
            .split_inclusive(['.', '!', '?'])
            .next_back()?
            .trim();
        if !question.ends_with('?')
            || self.player_words.contains('?')
            || self.protected
            || self.includes_authored_answer
            || self.fixed_gameplay_reply
            || self.player_self_description.is_some()
        {
            return None;
        }
        Some(serde_json::json!({
            "speaker":self.speaker(), "character":self.character.persona, "priority":self.want,
            "at_stake":self.stakes, "earlier_question":question, "new_comment":self.player_words,
            "shared_evidence":self.character.shared_facts,
            "recent_work":self.character.witnessed_work.last()
        }))
    }

    pub fn conversation_move(&self) -> Option<ConversationMove<'_>> {
        if self.observation_gap().is_some() || self.witnessed_result().is_some_and(|result| result.player_account) {
            return None;
        }
        // A location greeting can be the engine's original reply to an open
        // exchange. Its quoted questions belong to the opening, not this turn.
        if self.scene_answer || self.directed_work || self.comparison_exchange.is_some() {
            let lead = self.accepted_outcomes.last()?.detail.as_str();
            let mut leads = vec![lead];
            if self.scene_answer {
                leads.extend(
                    self.character
                        .scene
                        .iter()
                        .flat_map(|scene| scene.split_inclusive(['.', '!', '?']))
                        .map(str::trim)
                        .filter(|s| (8..=200).contains(&s.len()) && !s.ends_with('?'))
                        .take(6),
                );
            }
            return Some(ConversationMove {
                speaker: self.speaker(),
                character: self.character.persona.as_deref(),
                motive: self.want.as_deref(),
                stake: self.stakes.as_deref(),
                addressed_request: false,
                comparison_exchange: self.comparison_exchange.is_some(),
                scene_answer: self.scene_answer,
                directed_work: self.directed_work,
                player: &self.player_words,
                accepted: self.accepted_reply.as_deref(),
                witnessed_history: None,
                leads,
            });
        }
        let player = words(&self.player_words).collect::<Vec<_>>();
        let addressed_request = player.windows(2).enumerate().any(|(i, pair)| {
            // "Where would you sit?" asks for a preference. It does not ask
            // the speaker to perform or renegotiate the action.
            let question_word = i > 0
                && matches!(
                    player[i - 1].as_str(),
                    "what" | "where" | "when" | "who" | "which" | "why" | "how"
                );
            !question_word
                && matches!(
                    pair[0].as_str(),
                    "can" | "could" | "will" | "would" | "shall" | "may" | "might"
                )
                && matches!(pair[1].as_str(), "we" | "you" | "i")
        }) || player
            .iter()
            .any(|term| matches!(term.as_str(), "permission" | "lend" | "borrow"));
        if self.personal_checkin().is_some()
            || self.limiting_fact().is_some()
            || self.witnessed_result().is_some()
            || self.includes_authored_answer
            || self.open_method.is_some()
            || self.field_method.is_some()
            || self.aside_brief().is_some()
            || self.source_question().is_some()
            || self.priority_answer().is_some()
            || self.reason_brief().is_some()
            || self.fixed_gameplay_reply && !self.completed_action()
            || self.protected
                && (!self.completed_action()
                    || self.player_words.contains('?')
                    || self
                        .recorded_reply
                        .as_ref()
                        .is_some_and(|line| line.contains('?')))
        {
            return None;
        }
        if !addressed_request
            && !self.completed_action()
            && (self.player_words.contains('?')
                || matches!(
                    player.first().map(String::as_str),
                    Some(
                        "what"
                            | "where"
                            | "when"
                            | "who"
                            | "how"
                            | "why"
                            | "please"
                            | "tell"
                            | "explain"
                            | "show"
                            | "recall"
                            | "describe"
                    )
                )
                || self.accepted_reply.is_some()
                || self
                    .character
                    .witnessed_dialogue
                    .iter()
                    .rev()
                    .find(|line| line.speaker == "character")
                    .is_some_and(|line| line.text.ends_with('?')))
        {
            return None;
        }
        let mut leads = Vec::new();
        for lead in self
            .accepted_outcomes
            .iter()
            .rev()
            .map(|e| e.detail.as_str())
            .chain(self.character.shared_facts.iter().map(String::as_str))
        {
            if leads.len() == 4 {
                break;
            }
            if (8..=240).contains(&lead.chars().count())
                && lead.len() <= 600
                && !lead.chars().any(char::is_control)
                && !leads.contains(&lead)
            {
                leads.push(lead);
            }
        }
        if leads.is_empty() {
            return None;
        }
        Some(ConversationMove {
            speaker: self.speaker(),
            character: self.character.persona.as_deref(),
            motive: self.want.as_deref(),
            stake: self.stakes.as_deref(),
            addressed_request,
            comparison_exchange: false,
            scene_answer: false,
            directed_work: false,
            player: &self.player_words,
            accepted: self.accepted_reply.as_deref(),
            witnessed_history: self.character.witnessed_work.last().map(String::as_str),
            leads,
        })
    }
}

impl ConversationMove<'_> {
    // A method in the question is itself a lead. The speaker can ask
    // about testing it without having to turn a different fact from the
    // opening into a joint undertaking.
    pub fn proposed_method(&self) -> Option<&str> {
        if self.requires_lead() || !self.addressed_request || self.accepted.is_some() {
            return None;
        }
        // Purpose can follow a question. The method still belongs to
        // the visitor, including when they ask someone to supervise.
        let (request, purpose) = self.player.split_once('?')?;
        if request.contains(['.', '!']) || purpose.contains('?')
            || words(self.player).any(|w| matches!(w.as_str(), "borrow" | "lend" | "permission"))
        {
            return None;
        }
        let terms = words(request).collect::<Vec<_>>();
        let visitor = terms.windows(2).position(|pair| {
            matches!(pair[0].as_str(), "can" | "could" | "would" | "will" | "shall" | "may" | "might")
                && matches!(pair[1].as_str(), "i" | "we")
                || pair[0] == "let" && pair[1] == "me"
        })?;
        let action = terms.get(visitor + 3..)?;
        let method = action.iter().position(|w| {
            matches!(w.as_str(), "with" | "using" | "by" | "without" | "while")
        })?;
        action[method + 1..].iter().any(|word| voice_keyword(word)).then_some(self.player)
    }

    pub fn asks_about_method(&self, line: &str) -> bool {
        let topic = words(self.player).collect::<Vec<_>>();
        let answer = words(line).collect::<Vec<_>>();
        voice_relevance(&topic, line) > 0
            && !answer.windows(2).any(|pair| pair[0] == "my"
                && topic.windows(2).any(|other| other == pair))
            && !words(self.speaker).next().is_some_and(|name| answer.contains(&name))
    }

    pub fn chosen_direction(&self) -> Option<(&str, &str)> {
        self.directed_work
            .then(|| (self.player, self.accepted.unwrap_or(self.leads[0])))
    }

    pub fn observed_scene(&self) -> Option<&str> {
        self.leads.first().copied().filter(|_| self.scene_answer)
    }

    pub fn requires_lead(&self) -> bool {
        self.comparison_exchange || self.scene_answer || self.directed_work
    }

    pub fn direction(&self) -> &'static str {
        if self.directed_work {
            "You have just responded to the player's choice, invitation or observation. In this speaker's voice, ask the player one short practical follow-up question grounded in that decision or their own responsibilities. Respect who stayed, who agreed, and who witnessed it. Do not reopen a settled choice, dictate the player's line, or invent a result."
        } else if self.scene_answer {
            "The speaker has already answered what they can see. In their voice, offer one optional check of that detail, using only the people, conditions or tools in the supplied evidence. Ask a question. Do not claim it has been done."
        } else if self.comparison_exchange {
            "The engine has already given the speaker's account of this comparison. In the same voice, add just one optional, concrete question about a reference, observer, or comparison that would help. Ground it in the two setups. Do not assume a difference was measured, impose another requirement, or give the player's cue."
        } else if self.addressed_request {
            "The player proposed doing something together or asked to borrow something. Answer their specific plan with one concrete condition or counterproposal as a question. Name the part, tool or arrangement they mentioned. Leave the loan and the deed pending."
        } else {
            "Take the initiative. Suggest a specific new observation or comparison that would matter to you. Leave the decision to the player."
        }
    }

    // Very short nouns are normally too weak to identify an observation.
    // Here the same noun must also be part of the speaker's authored aim
    // and a definite object in the selected source.
    fn shared_subject(&self, topic: &[String], source: &str) -> usize {
        let overlap = voice_relevance(topic, source);
        if overlap != 0 || !self.addressed_request || self.requires_lead() {
            return overlap;
        }
        let Some(motive) = self.motive else { return 0 };
        let terms = words(source).collect::<Vec<_>>();
        usize::from(terms.windows(2).any(|pair| {
            let [article, noun] = pair else { return false; };
            matches!(article.as_str(), "a" | "an" | "the")
                && noun.chars().count() == 3
                && words(motive).any(|word| word == *noun)
                && topic.contains(noun)
        }))
    }

    /// For a personal remark, retry from the particular shared fact the
    /// player referred to. A short subject can select a source, never
    /// authorize a response: checked_lead still checks the final words.
    pub fn discussion_basis(&self) -> Option<(usize, &str)> {
        if self.addressed_request || self.requires_lead() || self.accepted.is_some()
            || self.player.contains('?')
        {
            return None;
        }
        let topic = words(self.player).collect::<Vec<_>>();
        self.leads.iter().enumerate()
            .flat_map(|(i, lead)| lead.split_inclusive(['.', '!'])
                .map(move |line| (i + 1, line.trim())))
            .filter(|(_, line)| line.chars().count() <= 180
                && words(line).any(|word| voice_keyword(&word)))
            .filter_map(|(index, line)| {
                let hits = voice_relevance(&topic, line);
                let subject = topic.windows(2).any(|pair| {
                    matches!(pair[0].as_str(), "a" | "an" | "the" | "my")
                        && pair[1].chars().count() >= 3
                        && words(line).any(|word| word == pair[1])
                });
                (subject || hits > 0).then_some(((subject, hits), index, line))
            })
            .max_by_key(|(weight, ..)| *weight)
            .map(|(_, index, line)| (index, line))
    }

    fn counteroffer_context(&self) -> String {
        let Some(motive) = self.motive else { return String::new(); };
        let role = self.character
            .and_then(|s| s.split_inclusive(['.', '!', '?']).next())
            .filter(|s| s.len() <= 150);
        match role {
            Some(role) => format!("{motive} {role} "),
            None => format!("{motive} "),
        }
    }

    /// Narrow a failed joint proposal to one piece of shared evidence.
    /// Return its original index so a generated counteroffer still goes
    /// through the same grounding, permissions and echo checks.
    pub fn counteroffer_basis(&self) -> Option<(usize, &str, String)> {
        if !self.addressed_request || self.requires_lead() || self.accepted.is_some() {
            return None;
        }
        let topic = words(self.player).collect::<Vec<_>>();
        // A biography may share the actor’s name and trade with many
        // historical facts. Rank the current purpose ahead of biography.
        let motives = words(self.motive.unwrap_or_default()).collect::<Vec<_>>();
        self.leads.iter().enumerate()
            .flat_map(|(index, lead)| lead.split_inclusive(['.', '!'])
                .map(move |sentence| (index + 1, sentence.trim())))
            .filter(|(_, sentence)| {
                sentence.ends_with(['.', '!']) && sentence.chars().count() <= 180
                    && words(sentence).any(|word| voice_keyword(&word))
            })
            .max_by_key(|(_, sentence)| (
                voice_relevance(&topic, sentence), self.shared_subject(&motives, sentence),
            ))
            .map(|(index, sentence)| (index, sentence, self.counteroffer_context()))
    }

    pub fn fallback_condition(&self) -> Option<String> {
        if !self.addressed_request || self.accepted.is_some() {
            return None;
        }
        // A rejected generation can still bring a concrete shared constraint
        // to the negotiation. Prefer complete sentences about the player's idea.
        let topic = words(self.player).collect::<Vec<_>>();
        let line = self
            .leads
            .iter()
            .flat_map(|s| s.split_inclusive(['.', '!']))
            .map(str::trim)
            .filter(|s| {
                // Stage directions that name this person belong to the narrator.
                let names_self = words(self.speaker)
                    .next()
                    .is_some_and(|name| words(s).any(|word| word == name));
                !names_self
                    && s.ends_with('.')
                    && s.chars().count() <= 180
                    && voice_relevance(&topic, s) > 0
            })
            .max_by_key(|s| voice_relevance(&topic, s))?;
        Some(format!(
            "{line} How would you account for that in your plan?"
        ))
    }

    pub fn lead_count(&self) -> usize {
        self.leads.len()
    }

    /// The model chooses a source and proposes an inquiry. Check that it
    /// is a single prospective question about that source, with no extra
    /// speaker or claimed result. Keep the exact source for the turn record.
    pub fn checked_lead(&self, index: usize, question: &str) -> Option<&str> {
        let source = *self.leads.get(index.checked_sub(1)?)?;
        if !(12..=200).contains(&question.chars().count())
            || !question.ends_with('?')
            || question[..question.len() - 1].contains([
                '.', '?', '!', ':', ';', '"', '<', '>', '[', ']', '\n', '\r', '`',
            ])
            || question.chars().any(char::is_control)
            || question.contains(['\u{2028}', '\u{2029}'])
        {
            return None;
        }
        let spoken = question.to_lowercase();
        if question.len() > 600
            || [
                "the lead",
                "the data",
                "the player",
                "story data",
                "my role",
            ]
            .iter()
            .any(|meta| spoken.contains(meta))
        {
            return None;
        }
        let topic = words(question).collect::<Vec<_>>();
        // Asking where or when to do something leaves the decision open
        // just as a yes/no proposal does. Keep grounding the whole question.
        let modal_clause = match topic.as_slice() {
            [wh, rest @ ..] if matches!(wh.as_str(), "where" | "when" | "how" | "what" | "why") => rest,
            clause => clause,
        };
        if !matches!(modal_clause, [modal, actor, ..] if
            matches!(modal.as_str(),"could"|"should"|"shall"|"can"|"might"|"may"|"would")
                && matches!(actor.as_str(),"we"|"i"|"you"|"it"))
            && !matches!(topic.as_slice(), [what, if_, who, ..] if what == "what" && if_ == "if" && matches!(who.as_str(),"we"|"i"|"you"))
        {
            return None;
        }
        if self.shared_subject(&topic, source) == 0
            || (self.addressed_request || self.directed_work)
                && voice_relevance(&topic, self.player) == 0
        {
            return None;
        }
        // A novel method can use fresh verbs. People, numbers and explicitly
        // named objects still need a source visible to the current audience.
        for name in question
            .split_whitespace()
            .skip(1)
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .filter(|w| {
                *w != "I"
                    && w.chars()
                        .next()
                        .is_some_and(|c| c.is_uppercase() || c.is_numeric())
            })
        {
            if !self
                .leads
                .iter()
                .copied()
                .chain([self.player, self.speaker])
                .any(|s| words(s).any(|w| w == name.to_lowercase()))
            {
                return None;
            }
        }
        Some(source)
    }
}

impl CreatorVoiceContext {
    /// An unsolicited reaction must contribute a concrete detail of the
    /// accepted event. A cast name alone cannot ground a change of feeling.
    pub(super) fn reaction_has_basis(&self, reply: &str) -> bool {
        let terms: Vec<_> = words(reply)
            .filter(|w| {
                voice_keyword(w)
                    && !matches!(
                        w.as_str(),
                        "worried"
                            | "worry"
                            | "afraid"
                            | "again"
                            | "glad"
                            | "relief"
                            | "relieved"
                            | "finally"
                            | "understand"
                            | "matters"
                    )
            })
            .collect();
        self.accepted_outcomes.iter().any(|e| {
            terms
                .iter()
                .filter(|w| voice_relevance(std::slice::from_ref(*w), &e.detail) > 0)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                >= 2
        })
    }
}
