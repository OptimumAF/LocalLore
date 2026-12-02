use super::*;
use crate::story_authoring::field_proposal::ExperimentIdea;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct OpenMethod {
    idea: ExperimentIdea,
    method: String,
}

fn method_card(kind: ExperimentIdea, draft: &str) -> OpenMethod {
    OpenMethod {
        idea: kind,
        method: draft.to_owned(),
    }
}

fn shared_name(draft: &[String], world: &SharedWorld<'_>, name: &str) -> bool {
    let first = name.split_whitespace().next().unwrap_or(name);
    includes(draft, first)
        || world
            .facts
            .iter()
            .any(|fact| includes(&words(fact).collect::<Vec<_>>(), first))
}

fn clear_consent(line: &str) -> bool {
    let tokens = words(line).collect::<Vec<_>>();
    [
        "opt in",
        "choose to",
        "may decline",
        "can decline",
        "volunteer",
        "volunteers",
        "willing",
        "optional",
        "without obligation",
        "wants to",
        "want to answer",
        "at their discretion",
    ]
    .iter()
    .any(|term| includes(&tokens, term))
}

#[allow(clippy::too_many_arguments)]
pub(in super::super) fn consult(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let key = (names.listener.to_owned(), names.location.to_owned());
    let line = input.join(" ");
    let share = [
        "i share my experiment",
        "i share the proposed experiment",
        "i explain my experiment",
        "i relay my proposal",
        "i share my idea",
        "i explain my idea",
        "i tell you my idea",
        "i show you my proposal",
    ]
    .iter()
    .any(|start| {
        line.strip_prefix(start).is_some_and(|end| {
            let end = end.trim();
            end.is_empty()
                || end == "with you"
                || end == "to you"
                || ["with ", "to "].iter().any(|prefix| {
                    end.strip_prefix(prefix).is_some_and(|who| {
                        let name = names.speaker_name.to_lowercase();
                        who == name || name.split_whitespace().next() == Some(who)
                    })
                })
        })
    });
    let attempted = [
        "i try it",
        "i try that",
        "i run the experiment",
        "i carry out the experiment",
        "i send the invitation",
        "i try the revised method",
    ]
    .contains(&line.as_str());
    let readback = [
        "what was my idea",
        "what did i propose",
        "what experiment did we discuss",
    ]
    .contains(&line.as_str());
    let objection = text.trim_end().ends_with('?')
        && [
            "object",
            "objection",
            "refuse",
            "unfair",
            "consent",
            "worried",
            "risks",
        ]
        .iter()
        .any(|term| input.iter().any(|w| w == term));
    let evidence = text.trim_end().ends_with('?')
        && ["prove", "establish", "learn", "conclude", "test", "show"]
            .iter()
            .any(|term| input.iter().any(|w| w == term))
        && [
            "what could ",
            "what would ",
            "what can ",
            "what might ",
            "how could ",
            "how can ",
        ]
        .iter()
        .any(|p| line.starts_with(p));
    if attempted || readback || objection || evidence {
        if let Some(last) = state.studies.consulted.get(&key) {
            if attempted && state.studies.plans.contains_key(&key) {
                return false;
            }
            turn.quiet_rules = true;
            turn.ending_text = None;
            if attempted {
                turn.setback("We still need a way to observe the result here. Pick a channel or instrument we can actually check before starting.",source);
            } else {
                let reply = if readback {
                    format!("You proposed: “{}”", last.method)
                } else if last.idea == ExperimentIdea::Response && objection {
                    "The people you're asking might object to having silence counted against them. Let them decline, and keep whatever could identify them out of the report.".into()
                } else if last.idea == ExperimentIdea::Response {
                    "A fresh reply to a fresh challenge could establish that someone responded. It wouldn't tell us how many people were there or who they were.".into()
                } else if objection {
                    "I'd object to treating a difference as proof of its cause. Decide what stays the same before comparing the readings.".into()
                } else {
                    "Two observations under comparable conditions could show what changed. They wouldn't establish the cause on their own.".into()
                };
                turn.record(Kind::Lead, "Experiment discussed", &reply, source, None);
                turn.reply = Some(reply);
            }
            return true;
        }
        if readback {
            let reply = "You haven't brought an experiment to me yet. What's your idea?";
            turn.quiet_rules = true;
            turn.ending_text = None;
            turn.record(Kind::Lead, "Experiment discussed", reply, source, None);
            turn.reply = Some(reply.into());
            return true;
        }
        return false;
    }
    let idea = if share {
        let Some(idea) = state.studies.player_idea.clone() else {
            return false;
        };
        idea
    } else if let Some((kind, draft)) = ExperimentIdea::from_reading(text) {
        method_card(kind, draft)
    } else if let Some(kind) = ExperimentIdea::literal(text) {
        method_card(kind, text)
    } else {
        return false;
    };
    let user = words(&idea.method).collect::<Vec<_>>();
    let draft = user.join(" ");
    let studies = origin
        .creator_rules
        .iter()
        .flat_map(|r| &r.stats)
        .flat_map(|s| &s.changes);
    let mut channels = studies
        .filter_map(|change| {
            let check = change.action.as_ref()?;
            let study = check.field_study.as_ref()?;
            let channel = study.response_channel.as_deref()?;
            if !world
                .facts
                .iter()
                .any(|fact| includes(&words(fact).collect::<Vec<_>>(), channel))
            {
                return None;
            }
            let operator = check
                .speaker
                .and_then(|role| origin.accepted.characters.get(role.index()))
                .map(|person| person.name.as_str());
            if operator
                .is_some_and(|name| name != names.speaker_name && !shared_name(&user, world, name))
            {
                return None;
            }
            Some((change, channel, operator))
        })
        .collect::<Vec<_>>();
    // Prefer an explicitly selected reachable channel. An unresolved choice
    // cannot silently bind a different experiment or recipient.
    if channels.len() > 1 {
        channels.retain(|(_, channel, _)| includes(&user, channel));
    }
    let previous = state.studies.consulted.insert(key.clone(), idea.clone());
    state.studies.player_idea = Some(idea.clone());
    state.studies.plans.remove(&key);
    turn.quiet_rules = true;
    turn.ending_text = None;
    let title = if share {
        "Experiment shared"
    } else if previous.is_some() {
        "Revised field idea"
    } else {
        "New field idea"
    };
    turn.record(Kind::Proposed, title, &idea.method, source, None);
    let reply = if idea.idea == ExperimentIdea::Response {
        let medium = user
            .windows(2)
            .enumerate()
            .find(|(_, pair)| pair[0] == "on" && matches!(pair[1].as_str(), "the" | "a" | "an"))
            .and_then(|(i, _)| user.get(i + 2))
            .filter(|noun| noun.len() > 2 && noun.len() < 32);
        let mut response = if let Some(noun) = medium {
            format!("If the {noun} carries a reply, we'd know someone answered. One person could answer twice. Silence wouldn't tell us who was absent.")
        } else {
            "A reply can show someone answered. One person could answer twice, and silence doesn't tell us who's absent.".into()
        };
        match channels.as_slice() {
            [(change, channel, operator)]
                if operator.is_none_or(|who| who == names.speaker_name) =>
            {
                if clear_consent(&draft)
                    && includes(&user, channel)
                    && ![
                        "force",
                        "coerce",
                        "punish",
                        "unwilling",
                        "mandatory",
                        "no choice",
                        "without permission",
                        "without consent",
                        "require everyone",
                        "must answer",
                        "must reply",
                        " identify each",
                        " identify everyone",
                        " count residents",
                        " count people",
                        " name everyone",
                    ]
                    .iter()
                    .any(|term| draft.contains(term))
                {
                    state
                        .studies
                        .plans
                        .insert(key, (change.id.clone(), idea.method.clone()));
                    response=format!("I'll listen on the {channel}. Anyone can decline. We can record a live return without treating it as a head count. Send the invitation when you're ready.");
                } else {
                    response.push_str(&format!(" I can monitor the {channel}. How can people opt in without identifying themselves?"));
                }
            }
            [(_, channel, Some(operator))] => {
                response.push_str(&format!(" {operator} can monitor the {channel}. Take the idea to them and let each person choose whether to reply."));
            }
            _ => response.push_str(
                " Who can actually receive the signal, and how will participants opt in?",
            ),
        }
        response
    } else {
        "What would you measure first, and what would you hold constant for the comparison? We can record an observed difference without assuming its cause.".into()
    };
    turn.reply = Some(reply);
    true
}
