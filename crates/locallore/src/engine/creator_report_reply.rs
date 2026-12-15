//! A visitor can ask the person they briefed to pass on one particular
//! account. Only the requested account crosses the original audience boundary.
use super::*;

#[derive(Clone, PartialEq, Eq)]
pub struct ReportReply {
    pub source: u64,
    pub claim: String,
    pub options: Vec<(&'static str, String)>,
    pub(crate) testimony: Option<super::creator_gameplay::testimony::Testimony>,
}

impl ReportReply {
    pub fn is_unsigned_handoff(&self) -> bool {
        self.options
            .first()
            .is_some_and(|(label, _)| label.starts_with("Unsigned "))
    }

    pub fn is_personal_choice_exchange(&self) -> bool {
        use super::creator_personal_choice::{HEARD, PENDING, PRIVATE, SHARED, UNKNOWN};
        self.options.first().is_some_and(|(label, _)| {
            matches!(*label, SHARED | PRIVATE | PENDING | HEARD | UNKNOWN)
        })
    }

    pub fn delivers_personal_choice(&self) -> bool {
        self.is_personal_choice_exchange() && self.testimony.is_some()
    }

    pub fn delivers_unsigned_account(&self) -> bool {
        self.is_unsigned_handoff() && self.testimony.is_some()
    }
}

impl Engine {
    pub(crate) fn report_reply(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<ReportReply> {
        let words: Vec<_> = crate::story_authoring::words(draft).collect();
        let name = |id: &str| self.state.actors.get(id).map(|a| a.name.as_str());
        let contains = |phrase: &[&str]| words.windows(phrase.len()).any(|w| w == phrase);
        let speaker_name = name(speaker)?;
        let retelling = contains(&["i", "told", "you"])
            || contains(&["i", "just", "told", "you"])
            || contains(&["you", "heard", "from", "me"]);
        let source_question = draft.trim().ends_with('?')
            && (contains(&["who", "told", "you"])
                || contains(&["how", "do", "you", "know"])
                || contains(&["how", "did", "you", "hear"])
                || contains(&["hear", "that", "from"])
                || contains(&["hear", "it", "yourself"]));
        // The player can also withhold a report. Merely naming a prospective
        // recipient does not bring that person into this conversation.
        let first = draft.split(['.', '!', '?', '\n']).next()?.trim();
        let instruction = first
            .split_once(',')
            .filter(|(who, _)| {
                who.trim().eq_ignore_ascii_case(speaker_name)
                    || speaker_name
                        .split_whitespace()
                        .next()
                        .is_some_and(|n| n.eq_ignore_ascii_case(who.trim()))
            })
            .map_or(first, |(_, rest)| rest.trim());
        let instruction = instruction.to_lowercase().replace('’', "'");
        let instruction = instruction.strip_prefix("please ").unwrap_or(&instruction);
        let hold = audience.len() == 1
            && [
                "don't tell ",
                "do not tell ",
                "don't share ",
                "do not share ",
            ]
            .iter()
            .any(|lead| instruction.starts_with(lead));
        if !retelling && !source_question && !hold {
            return None;
        }
        let recipient = audience.iter().find(|id| id.as_str() != speaker);
        if retelling && !hold {
            let recipient = name(recipient?)?;
            // The player owns the original disclosure. Ask for an explicit,
            // named delivery to one person who is actually in this exchange.
            // A denial, quoted request or hypothetical is no authorization.
            let receiver = recipient.split_whitespace().next()?.to_lowercase();
            let command = draft
                .trim()
                .split_once(',')
                .filter(|(who, _)| {
                    who.trim().eq_ignore_ascii_case(speaker_name)
                        || speaker_name
                            .split_whitespace()
                            .next()
                            .is_some_and(|n| who.trim().eq_ignore_ascii_case(n))
                })
                .map_or(draft.trim(), |(_, request)| request.trim());
            let request: Vec<_> = crate::story_authoring::words(command).collect();
            let request = request
                .strip_prefix(&["could".into(), "you".into()])
                .or_else(|| request.strip_prefix(&["can".into(), "you".into()]))
                .unwrap_or(&request);
            let request = request.strip_prefix(&["please".into()]).unwrap_or(request);
            if audience.len() != 2
                || !matches!(
                    request.first().map(String::as_str),
                    Some("tell" | "remind" | "explain" | "repeat" | "relay")
                )
                || !request
                    .get(1..3)
                    .is_some_and(|w| w[0] == receiver || w[0] == "to" && w[1] == receiver)
                || request.iter().skip(1).take(6).any(|w| {
                    matches!(
                        w.as_str(),
                        "later" | "tomorrow" | "afterward" | "afterwards" | "eventually"
                    )
                })
                || words.iter().any(|w| {
                    matches!(
                        w.as_str(),
                        "not"
                            | "never"
                            | "unless"
                            | "if"
                            | "instead"
                            | "actually"
                            | "except"
                            | "wait"
                    )
                })
                || contains(&["don", "t"])
                || draft.contains(['“', '”', '"'])
            {
                return None;
            }
        }
        let mut deferred = BTreeSet::new();
        let mut named_account = None;
        for receipt in self.receipts().iter().rev() {
            let Some((_, actor, _)) = receipt.request().intent.addressed_dialogue() else {
                continue;
            };
            for ev in receipt.events() {
                let Effect::CreatorDialogue(fx) = ev.outcome() else {
                    continue;
                };
                if !ev.witnesses().contains(&self.seed.player) || !ev.witnesses().contains(speaker)
                {
                    continue;
                }
                for record in &fx.gameplay {
                    if actor == speaker && record.title == "Agreed to wait before sharing" {
                        deferred.extend(record.agreement);
                    }
                    let received_report = record.testimony.as_ref().filter(|account| {
                        !retelling
                            && source_question
                            && audience.is_subset(ev.witnesses())
                            && record.title == "Unsigned account delivered"
                            && account.listeners.iter().any(|listener| listener == speaker)
                    });
                    if let Some(account) = received_report {
                        let teller = name(&account.observer)?;
                        let place: Vec<_> = crate::story_authoring::words(&account.place).collect();
                        let named_check = !place.is_empty()
                            && words.windows(place.len()).any(|part| part == place)
                            && words.iter().any(|word| {
                                matches!(
                                    word.as_str(),
                                    "check"
                                        | "checked"
                                        | "trial"
                                        | "test"
                                        | "tested"
                                        | "report"
                                        | "account"
                                )
                            });
                        let named_teller = teller
                            .split_whitespace()
                            .next()
                            .is_some_and(|first| words.contains(&first.to_lowercase()))
                            && words.iter().any(|word| {
                                matches!(word.as_str(), "unsigned" | "report" | "account")
                            });
                        if named_check || named_teller {
                            let evidence = &account.evidence;
                            let options = vec![
                                ("Source of the unsigned account", format!("{teller} told me how the check was done: “{evidence}”")),
                                ("Source of the unsigned account", format!("I heard it from {teller}: “{evidence}” That was their report.")),
                            ];
                            return Some(ReportReply {
                                source: record.source,
                                claim: evidence.clone(),
                                options,
                                testimony: None,
                            });
                        }
                    }
                    if !matches!(
                        record.title.as_str(),
                        "Heard the player's account" | "Passed on the visitor's account"
                    ) {
                        continue;
                    }
                    let terms: Vec<_> = crate::story_authoring::words(&record.detail).collect();
                    let Some(subject) = terms.first() else {
                        continue;
                    };
                    let same_topic = ["choice", "decision", "preference", "wishes"]
                        .iter()
                        .any(|word| words.iter().any(|w| w == word))
                        || terms.iter().skip(2).any(|w| {
                            w.len() > 3
                                && !matches!(
                                    w.as_str(),
                                    "that"
                                        | "they"
                                        | "some"
                                        | "with"
                                        | "their"
                                        | "told"
                                        | "would"
                                        | "about"
                                )
                                && words.contains(w)
                        });
                    if hold
                        && actor == speaker
                        && record.title == "Heard the player's account"
                        && words.contains(subject)
                        && same_topic
                    {
                        return Some(ReportReply {source:record.source,claim:record.detail.clone(),testimony:None,options:vec![
                            ("Agreed to wait before sharing", "I'll keep that between us for now. You can decide whether to pass it on.".into()),
                            ("Agreed to wait before sharing", "I can wait. Let me know when they've had their say.".into()),
                        ]});
                    }
                    if retelling
                        && actor == speaker
                        && record.title == "Heard the player's account"
                        && words.contains(subject)
                        && same_topic
                    {
                        let first = name(recipient?)?.split_whitespace().next()?;
                        let mut options = vec![
                            (
                                "Passed on the visitor's account",
                                format!(
                                    "{first}, the visitor told me, “{}.” That's how I know.",
                                    record.detail
                                ),
                            ),
                            (
                                "Passed on the visitor's account",
                                format!(
                                    "I heard it from the visitor, {first}: “{}.”",
                                    record.detail
                                ),
                            ),
                        ];
                        let prior = receipt.request().intent.original_input().unwrap_or("");
                        let told: Vec<_> = crate::story_authoring::words(prior).collect();
                        let named_job = told.windows(2).any(|pair| {
                            matches!(pair[0].as_str(), "tell" | "remind" | "update" | "brief")
                                && pair[1].eq_ignore_ascii_case(first)
                        });
                        let volunteered = receipt.events().iter().any(|event| matches!(event.outcome(),
                            Effect::Said(line) if &line.speaker == actor && line.text.contains("I can pass on your account") &&
                                line.text.ends_with("I'll say who told me.")));
                        if !named_job || !volunteered || deferred.contains(&record.source) {
                            options.push((
                                "Kept the account private",
                                "I'd like them to give permission before I repeat their choice."
                                    .into(),
                            ));
                        }
                        return Some(ReportReply {
                            source: record.source,
                            claim: record.detail.clone(),
                            testimony: None,
                            options,
                        });
                    }
                    if !retelling
                        && source_question
                        && actor != speaker
                        && record.title == "Passed on the visitor's account"
                        && audience.is_subset(ev.witnesses())
                    {
                        let teller = name(actor)?.split_whitespace().next()?;
                        let account = ReportReply {source:record.source,claim:record.detail.clone(),testimony:None,options:vec![
                            ("Source of the relayed account",format!("{teller} passed on what you reported: “{}.” That's who I heard it from.",record.detail)),
                            ("Source of the relayed account",format!("I heard it from {teller}, who was repeating your account: “{}.”",record.detail)),
                        ]};
                        if same_topic
                            || contains(&["who", "told", "you", "that"])
                            || contains(&["hear", "it", "yourself"])
                        {
                            return Some(account);
                        }
                        // A player can ask what a named person wanted using different
                        // terms from the account. Offer the actual quote and teller.
                        // More specific shared evidence still wins, including on replay.
                        if named_account.is_none()
                            && words.contains(subject)
                            && words.iter().any(|w| {
                                matches!(
                                    w.as_str(),
                                    "want"
                                        | "wants"
                                        | "wanted"
                                        | "chose"
                                        | "choose"
                                        | "picked"
                                        | "preferred"
                                )
                            })
                        {
                            named_account = Some(account);
                        }
                    }
                }
            }
        }
        named_account
    }
}
