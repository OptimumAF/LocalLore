//! The person who made a choice owns the decision to pass it on.
use super::{creator_gameplay::testimony::Testimony, *};
use crate::story_authoring::{creator_noun_key, words};

pub(super) const SHARED: &str = "Shared their own preference";
pub(super) const PRIVATE: &str = "Kept the preference private";
pub(super) const PENDING: &str = "Preference still private";
pub(super) const HEARD: &str = "Source of the personal choice";
pub(super) const UNKNOWN: &str = "Preference unheard";

fn has(input: &[String], terms: &[&str]) -> bool {
    input.iter().any(|word| terms.contains(&word.as_str()))
}

fn name_length(input: &[String], name: &str) -> Option<usize> {
    let full: Vec<_> = words(name).collect();
    if !full.is_empty() && input.starts_with(&full) {
        Some(full.len())
    } else {
        (input.first()? == full.first()?).then_some(1)
    }
}

fn choice_question(input: &[String]) -> bool {
    has(
        input,
        &[
            "choice",
            "decision",
            "choose",
            "decide",
            "decides",
            "prefer",
            "preferred",
            "preference",
            "prefers",
            "wanted",
            "wants",
            "want",
            "picked",
            "pick",
            "chose",
            "wishes",
        ],
    ) || input
        .windows(2)
        .any(|pair| pair == ["d", "like"] || pair == ["you", "like"] || pair == ["would", "like"])
}

fn topics(text: &str) -> BTreeSet<String> {
    words(text)
        .filter(|word| word.len() >= 3)
        .filter_map(|word| match word.as_str() {
            "which" | "what" | "where" | "when" | "tell" | "told" | "could" | "would" | "your"
            | "you" | "should" | "who" | "she" | "him" | "her" | "they" | "them" | "own"
            | "words" | "rather" | "want" | "wanted" | "wants" | "prefer" | "prefers"
            | "preferred" | "preference" | "wish" | "choice" | "choose" | "decision" | "decide"
            | "decides" | "like" | "just" | "said" | "say" | "share" | "with" | "the" | "for"
            | "have" | "from" | "about" | "that" | "try" | "hear" | "heard" | "personally"
            | "yourself" | "themselves" | "himself" | "herself" => None,
            "sit" | "seat" | "seats" | "chair" | "spot" => Some("seat".to_owned()),
            _ => Some(creator_noun_key(&word).to_owned()),
        })
        .collect()
}

fn asks_about(recorded: &str, asked: &BTreeSet<String>) -> usize {
    topics(recorded).intersection(asked).count()
}

fn own_preference(line: &str) -> bool {
    let lower = line.to_lowercase().replace('’', "'");
    [
        "i prefer ",
        "i'd prefer ",
        "i'd rather ",
        "i'd like ",
        "i want ",
        "i chose ",
        "i'd choose ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

impl Engine {
    pub(crate) fn personal_choice_reply(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        include_witnessed: bool,
        include_personal_answers: bool,
    ) -> Option<ReportReply> {
        let actor = self.state.actors.get(speaker).filter(|actor| actor.alive)?;
        if !audience.contains(speaker)
            || self.state.actors.get(&self.seed.player)?.location != actor.location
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
        let input: Vec<_> = words(command).collect();
        let words_after_address = match input.as_slice() {
            [modal, you, rest @ ..]
                if matches!(modal.as_str(), "can" | "could" | "would" | "will") && you == "you" =>
            {
                rest
            }
            _ => &input,
        };
        let request = words_after_address
            .strip_prefix(&["please".into()])
            .unwrap_or(words_after_address);
        let restriction = request
            .strip_prefix(&["don".into(), "t".into()])
            .or_else(|| request.strip_prefix(&["do".into(), "not".into()]));
        let action = restriction.unwrap_or(request);
        if let Some(tail) = action
            .strip_prefix(&["tell".into()])
            .or_else(|| action.strip_prefix(&["share".into(), "with".into()]))
        {
            let first_clause = command.trim_end_matches(['?', '.', '!']);
            // Preserve consent and every condition in a different turn. This
            // reading owns a single affirmative request to speak now.
            if first_clause.contains(['"', '“', '”', '?', '.', '!', ';', '\n'])
                || has(action, &["not", "never", "don", "if", "unless", "maybe"])
            {
                return None;
            }
            let mut recipients = self.state.actors.iter().filter_map(|(id, person)| {
                (id.as_str() != speaker && id != &self.seed.player && person.alive).then_some(())?;
                name_length(tail, &person.name).map(|len| (id, person, len))
            });
            let (recipient, person, len) =
                recipients.next().filter(|_| recipients.next().is_none())?;
            let subject = &tail[len..];
            if !choice_question(subject)
                || has(subject, &["and", "or"])
                    && self.state.actors.iter().any(|(id, other)| {
                        id != recipient
                            && id.as_str() != speaker
                            && subject.windows(2).any(|pair| {
                                matches!(pair[0].as_str(), "and" | "or")
                                    && name_length(&pair[1..], &other.name).is_some()
                            })
                    })
            {
                return None;
            }
            // A restriction or deferred request can be answered without
            // surfacing the preference or enlisting the person mentioned.
            if restriction.is_some()
                || has(
                    subject,
                    &["later", "tomorrow", "afterward", "until", "wait"],
                )
            {
                return Some(ReportReply {
                    source: 0,
                    claim: String::new(),
                    testimony: None,
                    options: vec![
                        (PRIVATE, "I’ll keep that to myself for now.".into()),
                        (PRIVATE, "We can leave that between us for now.".into()),
                    ],
                });
            }
            let sought = topics(&subject.join(" "));
            let prior = self
                .receipts()
                .iter()
                .rev()
                .filter_map(|receipt| {
                    let intent = &receipt.request().intent;
                    if intent
                        .addressed_dialogue()
                        .is_none_or(|(_, who, _)| who.as_str() != speaker)
                    {
                        return None;
                    }
                    let shared = |event: &&AcceptedEvent| {
                        event.witnesses().contains(speaker)
                            && event.witnesses().contains(&self.seed.player)
                    };
                    let source = receipt.events().iter().filter(shared).find_map(|event| {
                        let Effect::CreatorDialogue(turn) = event.outcome() else {
                            return None;
                        };
                        turn.gameplay
                            .iter()
                            .any(|entry| entry.title == "In their own words")
                            .then_some(event.sequence())
                    })?;
                    let said =
                        receipt.events().iter().filter(shared).find_map(|event| {
                            match event.outcome() {
                                Effect::Said(line)
                                    if line.speaker == speaker
                                        && line.source > source
                                        && line.text.len() <= 200
                                        && own_preference(&line.text) =>
                                {
                                    Some(line.text.as_str())
                                }
                                _ => None,
                            }
                        })?;
                    let score = asks_about(said, &sought) * 3
                        + asks_about(intent.original_input().unwrap_or(""), &sought);
                    (sought.is_empty() || score > 0).then_some((source, said, score))
                })
                .max_by_key(|(source, _, score)| (*score, *source));
            let Some((source, preference, _)) = prior else {
                return Some(ReportReply {
                    source: 0,
                    claim: String::new(),
                    testimony: None,
                    options: vec![(PENDING, "Which choice would you like me to explain?".into())],
                });
            };
            let name = person.name.split_whitespace().next()?;
            if person.location != actor.location
                || !audience.contains(recipient)
                || audience.len() != 2
            {
                return Some(ReportReply {
                    source,
                    claim: String::new(),
                    testimony: None,
                    options: vec![
                        (
                            PENDING,
                            format!("I’d need to speak with {name} about that privately."),
                        ),
                        (
                            PENDING,
                            format!("Let’s wait until {name} can hear me without the others."),
                        ),
                    ],
                });
            }
            let options = vec![
                (SHARED, format!("{name}, {preference}")),
                (
                    SHARED,
                    format!("{preference} I wanted you to hear that from me, {name}."),
                ),
                (PRIVATE, "I’d rather keep that between us for now.".into()),
            ];
            return Some(ReportReply {
                source,
                claim: preference.to_owned(),
                options,
                testimony: Some(Testimony {
                    observer: speaker.into(),
                    place: String::new(),
                    evidence: preference.to_owned(),
                    listeners: vec![recipient.clone()],
                    reaction: "Thanks for telling me yourself. I hear what you’d prefer.".into(),
                }),
            });
        }

        if !command.ends_with('?') || !choice_question(&input) {
            return None;
        }
        let mut subjects = self.state.actors.iter().filter_map(|(id, person)| {
            if id.as_str() == speaker || id == &self.seed.player {
                return None;
            }
            let (at, len) = (0..input.len())
                .find_map(|at| name_length(&input[at..], &person.name).map(|len| (at, len)))?;
            let after = &input[at + len..];
            let verb = after
                .iter()
                .find(|word| !matches!(word.as_str(), "just" | "actually" | "personally"))?;
            let asks_what_heard = matches!(verb.as_str(), "told" | "tell" | "said" | "say")
                || at > 0 && input[at - 1] == "hear";
            // A witness can answer a short question about a choice by
            // quoting the choice itself. Do not infer motives, answer a
            // hypothetical, or substitute the listener's own preference.
            let asks_choice = include_personal_answers
                && at >= 2
                && matches!(input[at - 2].as_str(), "what" | "which" | "where")
                && matches!(input[at - 1].as_str(), "did" | "does")
                && matches!(verb.as_str(), "want" | "prefer" | "choose" | "decide" | "pick")
                && !has(after, &["and", "or", "if", "unless", "not", "instead"])
                && !command.trim_end_matches('?').contains(['?', '.', '!', ';', '\n']);
            (asks_what_heard || asks_choice).then_some((id, &person.name, at, len, !asks_what_heard))
        });
        let (id, name, at, len, needs_choice) =
            subjects.next().filter(|_| subjects.next().is_none())?;
        let sought = topics(&input[at + len..].join(" "));
        // Saying a preference in front of someone is itself a source.
        // Require both the accepted decision and that person's actual line
        // in the same turn. A mention, the prompt and physical presence alone
        // never grant knowledge. Keep the audience check for both events.
        let heard = self.receipts().iter().filter_map(|receipt| {
            if !include_witnessed {
                return None;
            }
            let intent = &receipt.request().intent;
            let (_, actor, _) = intent.addressed_dialogue()?;
            if actor != id {
                return None;
            }
            let witnessed = |event: &&AcceptedEvent| {
                event.witnesses().contains(speaker) && event.witnesses().contains(&self.seed.player)
            };
            let decision = receipt.events().iter().filter(witnessed).find(|event| {
                let Effect::CreatorDialogue(turn) = event.outcome() else {
                    return false;
                };
                turn.gameplay.iter().any(|entry| {
                    matches!(
                        entry.title.as_str(),
                        "In their own words" | "Answered a witnessed choice"
                    )
                })
            })?;
            let (spoken, line) = receipt
                .events()
                .iter()
                .filter(witnessed)
                .find_map(|event| match event.outcome() {
                    Effect::Said(line)
                        if &line.speaker == id
                            && event.sequence() > decision.sequence()
                            && line.text.len() <= 200 =>
                    {
                        Some((event, line.text.as_str()))
                    }
                    _ => None,
                })?;
            // Only quote the personal answer itself. General conversation
            // and someone else's account cannot establish a new preference.
            let direct = include_personal_answers
                && matches!(decision.outcome(), Effect::CreatorDialogue(turn)
                    if turn.gameplay.iter().any(|entry| entry.title == "In their own words"));
            if (needs_choice || !direct) && !own_preference(line) && !line.to_ascii_lowercase().starts_with("i would like ") {
                return None;
            }
            let score = asks_about(line, &sought) * 3
                + asks_about(intent.original_input().unwrap_or(""), &sought);
            (sought.is_empty() || score > 0).then_some((
                score,
                decision.sequence(),
                line,
                audience.is_subset(decision.witnesses()) && audience.is_subset(spoken.witnesses()),
                true,
            ))
        });
        let received = self
            .receipts()
            .iter()
            .flat_map(|receipt| receipt.events())
            .filter_map(|event| {
                if !event.witnesses().contains(speaker)
                    || !event.witnesses().contains(&self.seed.player)
                {
                    return None;
                }
                let Effect::CreatorDialogue(turn) = event.outcome() else {
                    return None;
                };
                let record = turn.gameplay.iter().find(|entry| entry.title == SHARED)?;
                let account = record.testimony.as_ref()?;
                if &account.observer != id
                    || !account.listeners.iter().any(|listener| listener == speaker)
                {
                    return None;
                }
                let original = record
                    .agreement
                    .and_then(|seq| {
                        self.receipts().iter().find(|receipt| {
                            receipt.events().iter().any(|event| event.sequence() == seq)
                        })
                    })
                    .and_then(|receipt| receipt.request().intent.original_input())
                    .unwrap_or("");
                let score =
                    asks_about(&account.evidence, &sought) * 3 + asks_about(original, &sought);
                (sought.is_empty() || score > 0).then_some((
                    score,
                    event.sequence(),
                    account.evidence.as_str(),
                    audience.is_subset(event.witnesses()),
                    false,
                ))
            })
            .chain(heard)
            .max_by_key(|(score, seq, ..)| (*score, *seq));
        // A bare request for someone's choice needs an honest account even
        // if no one shared it. Leave questions with a separate subject to
        // the regular conversation when no preference addresses that topic.
        if needs_choice && received.is_none() && !sought.is_empty() {
            return None;
        }
        let Some((_, source, line, true, firsthand)) = received else {
            return Some(ReportReply {
                source: 0,
                claim: String::new(),
                testimony: None,
                options: vec![if received.is_some() {
                    (PENDING, "I’d speak about that with you in private.".into())
                } else {
                    (UNKNOWN, format!("I haven’t heard {name} say what they’d prefer. Ask them what they’d like."))
                }],
            });
        };
        Some(ReportReply {
            source,
            claim: line.to_owned(),
            testimony: None,
            options: if firsthand {
                vec![
                    (HEARD, format!("I heard {name} say, “{line}”")),
                    (HEARD, format!("I was there. {name} said, “{line}”")),
                ]
            } else {
                vec![
                    (HEARD, format!("{name} told me directly: “{line}”")),
                    (HEARD, format!("I heard it from {name}: “{line}”")),
                ]
            },
        })
    }
}
