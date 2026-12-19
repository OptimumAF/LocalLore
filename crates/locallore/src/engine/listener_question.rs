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
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Exchange<'a> {
    HeardPlayer { words: &'a str },
    ReceivedFromPlayer { item: &'a str, quantity: u16 },
    HeardPlayerPromise { terms: &'a str, deadline: u64 },
}

fn directly_heard(claim: &Claim, player: &str, listener: &str) -> bool {
    claim.speaker == player && claim.audience.len() == 1 && claim.audience.contains(listener)
}

impl Engine {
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
            || !text
                .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '”'))
                .ends_with(['?', '？'])
        {
            return Ok(None);
        }
        // A staged proposal can also come from an independent native caller.
        // Apply the same named-addressee check as the live Director path.
        if named_dialogue_listener(self, text)?.is_some_and(|id| id != listener) {
            return Err(Error::Agency);
        }
        let actor = self
            .state
            .actors
            .get(listener)
            .ok_or(Error::UnknownReference)?;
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
        };
        check_json_budget(&question, MAX_RECEIPT_BYTES)?;
        check(cancel)?;
        Ok(Some(question))
    }
}
