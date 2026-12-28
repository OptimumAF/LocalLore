//! A listener's evidence is separate from both the Director and the narrator.
use super::{check, check_json_budget, Engine, StagedPlayV25};
use crate::{contracts::*, play::director_budget::named_dialogue_listener};
use serde::Serialize;

/// Transient input for a single listener. Words are untrusted speech, never
/// facts. Earlier exchanges describe past events only, not today's custody,
/// a promise's current status, permission to act, or a reply from the listener.
#[derive(Serialize)]
pub struct ListenerQuestionV1<'a> {
    version: u16,
    listener: &'a str,
    player_question: &'a str,
    earlier_exchanges: Vec<Exchange<'a>>,
    // Absent on the existing question path, including historical replay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reply_to: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Exchange<'a> {
    HeardPlayer { words: &'a str },
    ReceivedFromPlayer { item: &'a str, quantity: u16 },
    HeardPlayerPromise { terms: &'a str, deadline: u64 },
}

impl ListenerQuestionV1<'_> {
    pub(crate) fn accounts(mut self) -> Self {
        self.earlier_exchanges.retain(|e| match e {
            Exchange::HeardPlayer { words } => words.trim_end().ends_with('.'),
            _ => true,
        });
        self
    }

    pub(crate) fn has_account(&self) -> bool {
        !self.earlier_exchanges.is_empty()
    }

    pub(crate) fn has_transaction(&self) -> bool {
        self.earlier_exchanges
            .iter()
            .any(|e| !matches!(e, Exchange::HeardPlayer { .. }))
    }

    pub(crate) fn only_promise(&self) -> bool {
        matches!(
            self.earlier_exchanges.as_slice(),
            [Exchange::HeardPlayerPromise { .. }]
        )
    }

    pub(crate) fn player_words(&self) -> &str {
        self.player_question
    }

    pub(crate) fn listener_name(&self) -> &str {
        self.listener
    }

    pub(crate) fn heard_words(&self) -> impl Iterator<Item = &str> {
        self.earlier_exchanges.iter().filter_map(|e| match e {
            Exchange::HeardPlayer { words } => Some(*words),
            _ => None,
        })
    }

    pub(crate) fn promised_terms(&self) -> impl Iterator<Item = &str> {
        self.earlier_exchanges.iter().filter_map(|e| match e {
            Exchange::HeardPlayerPromise { terms, .. } => Some(*terms),
            _ => None,
        })
    }

    pub(crate) fn received_single_items(&self) -> impl Iterator<Item = &str> {
        self.earlier_exchanges.iter().filter_map(|e| match e {
            Exchange::ReceivedFromPlayer { item, quantity: 1 } => Some(*item),
            _ => None,
        })
    }
}

impl StagedPlayV25 {
    /// Private provenance only. No history digest is sent to the model.
    pub(crate) fn listener_policy(
        &self,
        question: &ListenerQuestionV1<'_>,
        answer: &str,
    ) -> Result<String, Error> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(b"locallore-staged-listener-v1\0");
        hash.update(self.basis.digest);
        let bound = (&self.approved, question, answer);
        hash.update(serde_json::to_vec(&bound).map_err(|_| Error::TooLarge)?);
        Ok(format!("listener-v1-{:x}", hash.finalize()))
    }
}

fn directly_heard(claim: &Claim, player: &str, listener: &str) -> bool {
    claim.speaker == player && claim.audience.len() == 1 && claim.audience.contains(listener)
}

fn item_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn asks_past_promise(text: &str) -> bool {
    let words = item_words(text);
    if text.contains(['"', '“', '”'])
        || words
            .iter()
            .any(|word| matches!(word.as_str(), "if" | "unless" | "or" | "and"))
    {
        return false;
    }
    words.iter().enumerate().any(|(index, verb)| {
        let past = (verb == "promise"
            && index >= 2
            && words[index - 2] == "did"
            && words[index - 1] == "i")
            || (verb == "promised" && index >= 1 && words[index - 1] == "i");
        if !past
            || !words[..index]
                .iter()
                .any(|word| matches!(word.as_str(), "what" | "which"))
        {
            return false;
        }
        // The listener must be the recipient of the promise, not the person
        // asked to remember a promise to another actor.
        let after = &words[index + 1..];
        let recipient = if after.first().is_some_and(|word| word == "to") {
            &after[1..]
        } else {
            after
        };
        recipient.first().is_some_and(|word| word == "you")
            && !recipient.get(1).is_some_and(|word| matches!(word.as_str(), "all" | "both"))
    })
}

impl Engine {
    /// The recent exchange window can lose a receipt after two asides. Use
    /// the transfer index only as a pointer. Neither current ownership nor
    /// the player's account is proof that this listener received something.
    pub(crate) fn focus_direct_receipt<'a>(
        &'a self,
        question: &mut ListenerQuestionV1<'a>,
        listener: &str,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Option<&'a str>, Error> {
        if question.reply_to.is_some() || self.state.item_transfers.is_empty() {
            return Ok(None);
        }
        let player = &self.seed.player;
        let topic = item_words(question.player_words());
        let mut found = None;
        for (item, transfer) in &self.state.item_transfers {
            check(cancel)?;
            if transfer.from != *player || transfer.to != listener {
                continue;
            }
            let name = item_words(item);
            if name.is_empty() || !topic.windows(name.len()).any(|phrase| phrase == name) {
                continue;
            }
            let index = self
                .records
                .partition_point(|r| r.last_revision() < transfer.sequence);
            let event = self
                .records
                .get(index)
                .and_then(|r| r.receipt())
                .and_then(|r| {
                    r.events()
                        .iter()
                        .find(|e| e.sequence() == transfer.sequence)
                });
            let Some(event) = event else { continue };
            let visible = |id| self.actor_event_eligible(id, self.scope(), self.revision(), event);
            if !visible(player)
                || !visible(listener)
                || !matches!(event.outcome(), Effect::Given { from, to, item: given, quantity: 1 }
                    if from == player && to == listener && given == item)
            {
                continue;
            }
            // Never pick between two subjects, or supplant a source for
            // the same object's attributed words or promised terms.
            if found.is_some()
                || question
                    .heard_words()
                    .chain(question.promised_terms())
                    .any(|text| {
                        item_words(text)
                            .windows(name.len())
                            .any(|phrase| phrase == name)
                    })
            {
                return Ok(None);
            }
            found = Some(item.as_str());
        }
        if let Some(item) = found {
            question.earlier_exchanges = vec![Exchange::ReceivedFromPlayer { item, quantity: 1 }];
        }
        Ok(found)
    }

    /// Resolve an explicit recall question against original promise receipts,
    /// even after unrelated dialogue has displaced them. The ledger is only
    /// a source pointer; current or completed status is not a listener account.
    /// Do not pick one of several witnessed promises without a unique source.
    pub(crate) fn focus_direct_promise<'a>(
        &'a self,
        question: &mut ListenerQuestionV1<'a>,
        listener: &str,
        cancel: &dyn Fn() -> bool,
    ) -> Result<bool, Error> {
        if question.reply_to.is_some() || !asks_past_promise(question.player_words()) {
            return Ok(false);
        }
        let player = &self.seed.player;
        let mut found = None;
        for (id, commitment) in &self.state.commitments {
            check(cancel)?;
            if commitment.from != *player || commitment.to != listener {
                continue;
            }
            let Evidence::Event(sequence) = commitment.source else {
                continue;
            };
            let index = self
                .records
                .partition_point(|r| r.last_revision() < sequence);
            let Some(event) = self
                .records
                .get(index)
                .and_then(|r| r.receipt())
                .and_then(|r| r.events().iter().find(|e| e.sequence() == sequence))
            else {
                continue;
            };
            let visible = |actor| self.actor_event_eligible(actor, self.scope(), self.revision(), event);
            if !visible(player) || !visible(listener) {
                continue;
            }
            let Effect::Promised {
                id: recorded_id,
                commitment: original,
            } = event.outcome() else {
                continue;
            };
            if recorded_id != id
                || original.from != *player
                || original.to != listener
                || original.source != Evidence::Event(sequence)
            {
                continue;
            }
            if found.is_some() {
                question.earlier_exchanges.clear();
                return Ok(true);
            }
            found = Some(Exchange::HeardPlayerPromise {
                terms: &original.terms,
                deadline: original.deadline,
            });
        }
        if let Some(promise) = found {
            question.earlier_exchanges = vec![promise];
            return Ok(true);
        }
        Ok(false)
    }

    /// Only the immediately preceding direct exchange can open an answer.
    /// Do not skip corrections, walk ancestors or chain generated follow-ups.
    pub(crate) fn previous_listener_question(&self, listener: &str) -> Option<&str> {
        let (speaker, line) = self.last_direct_reply()?;
        (speaker == listener && crate::play::listener_reply::is_question(line)).then_some(line)
    }

    // This is a routing hint only. Derive the speaker from the last proven
    // exchange, never a scan for someone who could have overheard it.
    pub(crate) fn continuing_listener(&self) -> Option<&str> {
        let (speaker, _) = self.last_direct_reply()?;
        let actor = self.state.actors.get(speaker)?;
        let player = self.state.actors.get(&self.seed.player)?;
        (actor.alive && actor.location == player.location && speaker != self.seed.player)
            .then_some(speaker)
    }

    fn last_direct_reply(&self) -> Option<(&str, &str)> {
        use crate::play::listener_reply::{is_question, PROMPT_VERSION};
        let previous = self.records.last()?.receipt()?;
        let play = previous.play()?;
        let listener = play.narration.speaker.as_str();
        let [event] = previous.events() else {
            return None;
        };
        let player = &self.seed.player;
        let direct = match event.outcome() {
            Effect::Said(claim) => {
                play.prompt_version == PROMPT_VERSION
                    && directly_heard(claim, player, listener)
                    && is_question(&claim.text)
            }
            // The recipient may have asked a new question, even though
            // the player's action itself contained no question or speech.
            Effect::Given {
                from,
                to,
                quantity: 1,
                ..
            } => {
                play.prompt_version == crate::play::recipient_reply::PROMPT_VERSION
                    && from == player
                    && to == listener
            }
            _ => false,
        };
        let heard = |id| self.actor_event_eligible(id, self.scope(), self.revision(), event);
        (direct
            && event.scope() == self.scope()
            && event.sequence() == self.revision()
            && !play.fallback
            && heard(listener)
            && heard(player))
        .then_some((listener, previous.narration()))
    }

    /// A trusted native caller may request the staged addressee's view of a
    /// direct Domain2 question. Reuse the full commit check so corrections,
    /// sibling histories and advanced heads cannot authorize stale evidence.
    /// The returned borrow cannot outlive this stage or engine snapshot.
    /// This does not generate, deliver, or authorize storing an NPC response.
    pub fn listener_question_v1<'a>(
        &'a self,
        staged: &'a StagedPlayV25,
        listener: &str,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Option<ListenerQuestionV1<'a>>, Error> {
        self.listener_input(staged, listener, false, cancel)
    }

    pub(crate) fn listener_input<'a>(
        &'a self,
        staged: &'a StagedPlayV25,
        listener: &str,
        allow_answer: bool,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Option<ListenerQuestionV1<'a>>, Error> {
        check(cancel)?;
        if self.domain_version() != 2 {
            return Ok(None);
        }
        self.revalidate_staged_play(staged, cancel)?;
        let approved = staged.approved();
        let Intent::FreeText {
            kind: PlayInputKind::Dialogue,
            text,
        } = &approved.request().intent
        else {
            return Ok(None);
        };
        let [event] = approved.events() else {
            return Ok(None);
        };
        let Effect::Said(claim) = event.outcome() else {
            return Ok(None);
        };
        let player = &self.seed.player;
        if listener == player
            || !directly_heard(claim, player, listener)
            || !event.witnesses().contains(listener)
            || !event.witnesses().contains(player)
            || claim.text != *text
        {
            return Ok(None);
        }
        // A staged proposal can also come from an independent native caller.
        // Apply the same named-addressee check as the live Director path.
        let question = crate::play::listener_reply::is_question(text);
        if !question && !allow_answer {
            return Ok(None);
        }
        let named = named_dialogue_listener(self, text)?;
        if named.as_deref().is_some_and(|id| id != listener) {
            return Err(Error::Agency);
        }
        let actor = self
            .state
            .actors
            .get(listener)
            .ok_or(Error::UnknownReference)?;
        if !question {
            let Some(prior) = self
                .previous_listener_question(listener)
                .filter(|_| named.is_some())
            else {
                return Ok(None);
            };
            let answer = ListenerQuestionV1 {
                version: 1,
                listener: &actor.name,
                player_question: text,
                earlier_exchanges: Vec::new(),
                reply_to: Some(prior),
            };
            check_json_budget(&answer, MAX_RECEIPT_BYTES)?;
            check(cancel)?;
            return Ok(Some(answer));
        }
        let mut earlier_exchanges = Vec::new();
        for event in self
            .records
            .iter()
            .rev()
            .filter_map(|record| record.receipt())
            .flat_map(|receipt| receipt.events().iter().rev())
        {
            check(cancel)?;
            let visible = |id| self.actor_event_eligible(id, self.scope(), self.revision(), event);
            if !visible(player) || !visible(listener) {
                continue;
            }
            let exchange = match event.outcome() {
                Effect::Said(prior) if directly_heard(prior, player, listener) => {
                    Exchange::HeardPlayer { words: &prior.text }
                }
                Effect::Given {
                    from,
                    to,
                    item,
                    quantity,
                } if from == player && to == listener => Exchange::ReceivedFromPlayer {
                    item,
                    quantity: *quantity,
                },
                Effect::Promised { commitment, .. }
                    if commitment.from == *player && commitment.to == listener =>
                {
                    Exchange::HeardPlayerPromise {
                        terms: &commitment.terms,
                        deadline: commitment.deadline,
                    }
                }
                _ => continue,
            };
            earlier_exchanges.push(exchange);
            if earlier_exchanges.len() == 2 {
                break;
            }
        }
        earlier_exchanges.reverse();
        let question = ListenerQuestionV1 {
            version: 1,
            listener: &actor.name,
            player_question: text,
            earlier_exchanges,
            reply_to: None,
        };
        check_json_budget(&question, MAX_RECEIPT_BYTES)?;
        check(cancel)?;
        Ok(Some(question))
    }
}
