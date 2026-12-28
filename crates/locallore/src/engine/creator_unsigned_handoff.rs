//! An operator can pass along the bounded account of their own check. An
//! unsigned delivery is a new witnessed exchange, never a signature.
use super::*;

const ASK_FOR_RECIPIENT: &str = "Unsigned account awaiting recipient";
const WAITING_FOR_RECIPIENT: &str = "Unsigned delivery awaits recipient";
const DELIVERED: &str = "Unsigned account delivered";

impl Engine {
    pub(crate) fn unsigned_handoff_reply(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<ReportReply> {
        let actor = self.state.actors.get(speaker).filter(|actor| actor.alive)?;
        if !audience.contains(speaker)
            || self.state.actors.get(&self.seed.player)?.location != actor.location
            || draft.contains(['"', '“', '”'])
        {
            return None;
        }
        let command = draft
            .trim()
            .split_once(',')
            .filter(|(name, _)| {
                name.trim().eq_ignore_ascii_case(&actor.name)
                    || actor
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
            })
            .map_or(draft.trim(), |(_, rest)| rest.trim());
        let input = tokens(command);
        let direct = match input.as_slice() {
            [modal, you, rest @ ..]
                if matches!(modal.as_str(), "can" | "could" | "would") && you == "you" =>
            {
                rest
            }
            _ => &input,
        };
        let direct = direct.strip_prefix(&["please".into()]).unwrap_or(direct);
        let latest = self.receipts().last()?;
        let pending = latest
            .request()
            .intent
            .addressed_dialogue()
            .filter(|(_, actor, _)| *actor == speaker)
            .and_then(|_| {
                latest.events().iter().rev().find_map(|event| {
                    let Effect::CreatorDialogue(reply) = event.outcome() else {
                        return None;
                    };
                    if !event.witnesses().contains(&self.seed.player)
                        || !event.witnesses().contains(speaker)
                    {
                        return None;
                    }
                    reply
                        .gameplay
                        .iter()
                        .find(|entry| {
                            matches!(
                                entry.title.as_str(),
                                ASK_FOR_RECIPIENT | WAITING_FOR_RECIPIENT
                            )
                        })?
                        .agreement
                })
            });
        let exact_name = |person: &crate::contracts::Actor, words: &[String]| {
            person.name.split_whitespace().next().is_some_and(|first| {
                words.len() == 1 && words[0].eq_ignore_ascii_case(first)
                    || words == tokens(&person.name)
            })
        };
        let verb = direct.first()?.as_str();
        let bare_name = pending.is_some() && direct.len() <= 4 && !command.ends_with('?');
        if !(bare_name || matches!(verb, "carry" | "tell" | "share" | "pass" | "give" | "relay"))
            || any(direct, "if unless pretend later tomorrow afterward")
            || direct
                .iter()
                .enumerate()
                .any(|(at, word)| match word.as_str() {
                    "not" | "never" => direct.get(at + 1).is_none_or(|verb| verb != "sign"),
                    "don" if direct.get(at + 1).is_some_and(|next| next == "t") => {
                        direct.get(at + 2).is_none_or(|verb| verb != "sign")
                    }
                    _ => false,
                })
        {
            return None;
        }
        let unsigned = any(direct, "unsigned")
            || [
                "without signing",
                "without a signature",
                "not sign",
                "don t sign",
            ]
            .iter()
            .any(|phrase| contains(direct, phrase));

        let mut recipients = self.state.actors.iter().filter(|(id, person)| {
            id.as_str() != speaker
                && *id != &self.seed.player
                && person.alive
                && (bare_name && exact_name(person, direct)
                    || person.name.split_whitespace().next().is_some_and(|name| {
                        verb == "tell"
                            && direct
                                .get(1)
                                .is_some_and(|word| word.eq_ignore_ascii_case(name))
                            || contains(direct, &format!("to {name}"))
                            || contains(direct, &format!("and {name}"))
                            || contains(direct, &format!("or {name}"))
                    }))
        });
        let recipient = recipients.next();
        let several_recipients = recipients.next().is_some();
        let recipient = recipient.filter(|_| !several_recipients);
        if unsigned {
            if ![
                "the report",
                "this report",
                "the account",
                "this account",
                "what you checked",
                "the check",
                "the note",
            ]
            .iter()
            .any(|claim| contains(direct, claim))
            {
                return None;
            }
        } else if pending.is_none()
            || !recipient.is_some_and(|(_, person)| {
                bare_name && exact_name(person, direct)
                    || verb == "tell" && exact_name(person, &direct[1..])
            })
        {
            // A later short answer is bound to the offered account only
            // when it actually names its receiver in the immediately pending turn.
            return None;
        }

        let state = self.state.creator.as_ref()?;
        let owes_report = |offer| {
            self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter()).any(|event| {
            if !event.witnesses().contains(speaker) || !event.witnesses().contains(&self.seed.player) {
                return false;
            }
            matches!(event.outcome(), Effect::CreatorDialogue(dialogue) if dialogue.gameplay.iter().any(|entry|
                entry.title == "Handoff scope confirmed" && entry.agreement == Some(offer)
                    && entry.conduct.as_ref().is_some_and(|account| account.observer == speaker && account.basis == offer)))
        })
        };
        let mut work = state.practical.finished.iter().rev().filter(|work| {
            work.plan.method == Method::Declared
                && work.plan.operator == speaker
                && work.offered
                && !work.kept_private
                && work.signed.is_none()
                && work.offered_at.is_some_and(owes_report)
                && pending.is_none_or(|source| source == work.source)
        });
        let work = work.next().filter(|_| work.next().is_none())?;
        let reply = |label, first: String, second: String| ReportReply {
            source: work.source,
            claim: String::new(),
            options: vec![(label, first), (label, second)],
            testimony: None,
        };
        if several_recipients {
            return Some(reply(
                ASK_FOR_RECIPIENT,
                "Who should hear the unsigned account first?".into(),
                "Which person should I give the unsigned account to first?".into(),
            ));
        }
        let Some((recipient_id, person)) = recipient else {
            return Some(reply(
                ASK_FOR_RECIPIENT,
                "I’ll leave it unsigned. Who should hear my account?".into(),
                "We can pass on what I checked without a signature. Who is it for?".into(),
            ));
        };
        let name = person.name.split_whitespace().next()?;
        if person.location != actor.location {
            return Some(reply(WAITING_FOR_RECIPIENT,
                format!("I can tell {name} once we’re in the same place. They haven’t heard my account yet."),
                format!("I’ll leave it unsigned. Let’s speak to {name} when we’re together.")));
        }
        if audience.len() != 2 || !audience.contains(recipient_id) {
            return Some(reply(WAITING_FOR_RECIPIENT,
                format!("I can give {name} the unsigned account when we can speak with just them."),
                format!("Bring {name} into our conversation without the others. I’ll keep the account unsigned.")));
        }
        let report = format!(
            "We used the {} at the {} to {}.",
            work.plan.tool,
            work.plan.subject,
            work.plan.declared.as_deref()?.to_lowercase()
        );
        Some(ReportReply {
            source: work.source, claim: report.clone(),
            options: vec![
                (DELIVERED, format!("{name}, here’s the unsigned account of my check. {report} That’s the setup I can vouch for.")),
                (DELIVERED, format!("{name}, {report} That is how I checked it. I’m passing on the account without signing it.")),
            ],
            testimony: Some(super::super::creator_gameplay::testimony::Testimony {
                observer: speaker.into(), place: work.plan.subject.clone(), evidence: report,
                listeners: vec![recipient_id.clone()], reaction: "I’ll keep that as your account of the check.".into(),
            }),
        })
    }
}
