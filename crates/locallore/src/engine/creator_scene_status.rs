//! An ordinary question about scene status can report an observed event or
//! leave the answer open. It cannot move anyone or establish a new world fact.
use super::{Effect, Engine};
use crate::story_authoring::words;
use std::collections::BTreeSet;

pub(super) const TITLE: &str = "Scene status";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Arrival,
    Departure,
    Ring,
    Open,
    Close,
    Start,
    Stop,
}

impl Status {
    fn verb(word: &str) -> Option<Self> {
        Some(match word {
            "arrive" | "arrives" | "arrived" | "arriving" => Self::Arrival,
            "leave" | "leaves" | "left" | "leaving" | "depart" | "departs" | "departed"
            | "departing" => Self::Departure,
            "ring" | "rings" | "rang" | "rung" | "ringing" => Self::Ring,
            "open" | "opens" | "opened" | "opening" => Self::Open,
            "close" | "closes" | "closed" | "closing" => Self::Close,
            "start" | "starts" | "started" | "starting" | "begin" | "began" | "begun" => {
                Self::Start
            }
            "stop" | "stops" | "stopped" | "stopping" => Self::Stop,
            _ => return None,
        })
    }

    fn past(self) -> &'static str {
        match self {
            Self::Arrival => "arrived",
            Self::Departure => "left",
            Self::Ring => "rang",
            Self::Open => "opened",
            Self::Close => "closed",
            Self::Start => "started",
            Self::Stop => "stopped",
        }
    }
}

struct Question<'a> {
    subject: &'a [String],
    site: Option<&'a [String]>,
    status: Status,
    current_state: bool,
    newer_event: bool,
}

fn time_word(word: &str) -> bool {
    matches!(
        word,
        "ever" | "just" | "already" | "yet" | "actually" | "now" | "still" | "again"
    )
}

fn article(word: &str) -> bool {
    matches!(word, "the" | "a" | "an" | "that" | "this")
}

fn question(input: &[String]) -> Option<Question<'_>> {
    let (lead, clause) = input.split_first()?;
    if !matches!(
        lead.as_str(),
        "did" | "has" | "have" | "is" | "are" | "was" | "were"
    ) || clause.iter().any(|word| {
        matches!(
            word.as_str(),
            "and"
                | "or"
                | "if"
                | "because"
                | "before"
                | "after"
                | "until"
                | "instead"
                | "not"
                | "never"
                | "unless"
        )
    }) {
        return None;
    }

    let at = clause
        .iter()
        .position(|word| Status::verb(word).is_some())?;
    let subject = &clause[..at];
    let subject = &subject[..subject.iter().rposition(|word| !time_word(word))? + 1];
    let status = Status::verb(&clause[at])?;
    if !(1..=7).contains(&subject.len())
        || subject.iter().all(|word| article(word))
        || subject.iter().any(|word| {
            matches!(
                word.as_str(),
                "i" | "you"
                    | "he"
                    | "she"
                    | "they"
                    | "we"
                    | "it"
                    | "anyone"
                    | "anything"
                    | "see"
                    | "hear"
                    | "notice"
                    | "know"
                    | "think"
                    | "say"
                    | "tell"
            )
        })
    {
        return None;
    }

    let tail = &clause[at + 1..];
    let tail = &tail[..tail
        .iter()
        .rposition(|word| !time_word(word))
        .map_or(0, |i| i + 1)];
    let site = match tail {
        [] => None,
        [preposition, place @ ..]
            if !place.is_empty()
                && matches!(
                    preposition.as_str(),
                    "at" | "on" | "in" | "from" | "to" | "near" | "outside" | "beyond"
                ) =>
        {
            Some(place)
        }
        place if status == Status::Departure && place.first().is_some_and(|w| article(w)) => {
            Some(place)
        }
        _ => return None,
    };

    Some(Question {
        subject,
        site,
        status,
        current_state: matches!(lead.as_str(), "is" | "are" | "was" | "were"),
        newer_event: clause
            .iter()
            .any(|word| matches!(word.as_str(), "next" | "again" | "another")),
    })
}

fn without_article(phrase: &[String]) -> &[String] {
    if phrase.first().is_some_and(|word| article(word)) {
        &phrase[1..]
    } else {
        phrase
    }
}

fn mention(line: &[String], phrase: &[String]) -> bool {
    let phrase = without_article(phrase);
    !phrase.is_empty() && line.windows(phrase.len()).any(|part| part == phrase)
}

fn matching_statement(line: &str, q: &Question<'_>) -> bool {
    if line.contains(['"', '“', '”', '?']) || line.len() > 230 {
        return false;
    }
    let input = words(line).collect::<Vec<_>>();
    if input.iter().any(|word| {
        matches!(
            word.as_str(),
            "maybe"
                | "no"
                | "never"
                | "whether"
                | "might"
                | "could"
                | "would"
                | "should"
                | "will"
                | "promise"
                | "promised"
                | "said"
                | "says"
                | "told"
                | "believes"
                | "hopes"
                | "expect"
                | "if"
                | "heard"
                | "can"
                | "cannot"
                | "waiting"
                | "supposed"
                | "expected"
        )
    }) {
        return false;
    }
    input.iter().enumerate().any(|(at, word)| {
        if Status::verb(word) != Some(q.status) {
            return false;
        }
        let end = input[..at]
            .iter()
            .rposition(|word| {
                !time_word(word)
                    && !matches!(
                        word.as_str(),
                        "has"
                            | "have"
                            | "had"
                            | "is"
                            | "are"
                            | "was"
                            | "were"
                            | "been"
                            | "not"
                            | "stands"
                            | "remains"
                    )
            })
            .map_or(0, |i| i + 1);
        input[..end].ends_with(without_article(q.subject))
            && q.site.is_none_or(|site| mention(&input[at + 1..], site))
    })
}

fn sentence(line: &str) -> String {
    format!("{}.", line.trim().trim_end_matches(['.', '!', ',']))
}

impl Engine {
    pub(super) fn scene_status_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        input: &[String],
    ) -> Option<(Option<u64>, Vec<String>)> {
        let q = question(input)?;
        let room = &self.state.actors.get(speaker)?.location;
        let notes = self
            .observed_facts(&self.seed.player, self.scope(), self.revision())
            .ok()?;
        let observers = audience
            .iter()
            .map(|id| self.observed_facts(id, self.scope(), self.revision()).ok())
            .collect::<Option<Vec<_>>>()?;
        let shared = |id: &str, text: &str| {
            observers
                .iter()
                .all(|facts| facts.get(id).is_some_and(|fact| fact.proposition == text))
        };

        if !q.newer_event
            && !q.current_state
            && matches!(q.status, Status::Arrival | Status::Departure)
        {
            let mut named = self.state.actors.iter().filter(|(_, actor)| {
                let name = words(&actor.name).collect::<Vec<_>>();
                let subject = without_article(q.subject);
                subject == name || subject.len() == 1 && subject.first() == name.first()
            });
            if let Some((id, actor)) = named.next().filter(|_| named.next().is_none()) {
                let origin = self.seed.initial_world.as_ref()?;
                let prefix = format!("l-{}-", self.seed.id.strip_prefix("world-")?);
                let destination = |location: &str| {
                    q.site.map_or(location == room, |site| {
                        location
                            .strip_prefix(&prefix)
                            .and_then(|index| index.parse::<usize>().ok())
                            .and_then(|index| origin.accepted.locations.get(index))
                            .is_some_and(|place| {
                                words(&place.name)
                                    .eq(without_article(site).iter().map(String::as_str))
                            })
                    })
                };
                if let Some(event) = self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter().rev()).find(|event| {
                    event.witnesses().contains(&self.seed.player) && audience.is_subset(event.witnesses())
                        && matches!(event.outcome(), Effect::Moved { actor, from, to } if actor == id
                            && destination(if q.status == Status::Arrival { to } else { from }))
                }) {
                    let status = format!("I saw {} {}.", actor.name,
                        if q.status == Status::Arrival { "arrive" } else { "leave" });
                    return Some((Some(event.sequence()), vec![status.clone(),
                        format!("{status} I can vouch for that part.")]));
                }
            }
        }

        // Scene and authored world facts are reference observations. Keep them
        // time-bounded and never treat dialogue, a plan, or a prop name as proof.
        if !q.newer_event {
            let current = room
                .strip_prefix("l-")
                .and_then(|suffix| suffix.rsplit_once('-'))
                .map(|(prefix, index)| format!("f-{prefix}-location-{index}"));
            let authored = format!("f-{}-world-", self.seed.id.strip_prefix("world-")?);
            let default_opening = self
                .seed
                .initial_world
                .as_ref()
                .and_then(|origin| self.creator_opening(origin))
                .is_none();
            let reference = notes
                .iter()
                .filter(|(id, fact)| {
                    (default_opening && current.as_ref().is_some_and(|room| room == *id)
                        || id.starts_with(&authored))
                        && self
                            .seed
                            .facts
                            .get(*id)
                            .and_then(|seed| seed.discoverable_at.as_ref())
                            .is_none_or(|place| place == room)
                        && shared(id, &fact.proposition)
                })
                .flat_map(|(_, fact)| fact.proposition.split_inclusive(['.', '!', '?']))
                .map(str::trim)
                .find(|line| matching_statement(line, &q));
            if let Some(line) = reference {
                let line = sentence(line);
                let bounds = if q.current_state {
                    "That's the earlier state. I haven't checked it again."
                } else {
                    "That's the earlier account I have."
                };
                return Some((
                    None,
                    vec![format!("{line} {bounds}"), format!("{bounds} {line}")],
                ));
            }
        }

        let subject = q.subject.join(" ");
        let statement = format!("whether {subject} {}", q.status.past());
        Some((
            None,
            vec![
                format!("I can't confirm {statement}. I'd check with someone who saw it."),
                format!("I don't know {statement}. We'd need a firsthand check."),
            ],
        ))
    }
}
