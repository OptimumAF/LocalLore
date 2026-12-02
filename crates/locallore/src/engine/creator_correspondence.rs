use super::arrangement::{any, authored_want, mentions};
use super::*;
use crate::story_authoring::InitialWorldOriginV1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::engine) struct Exchange {
    id: u64,
    first: String,
    second: String,
    first_name: String,
    second_name: String,
    position: String,
    answer: Option<String>,
    returned: bool,
    first_signs: bool,
    second_signs: bool,
    filed: bool,
}

fn objective(work: Work) -> Action {
    Action {
        work,
        subject: "positions".into(),
        half: false,
        destination: None,
        material: None,
    }
}

fn written(input: &[String]) -> bool {
    any(
        input,
        &[
            "statement",
            "account",
            "record",
            "minutes",
            "testimony",
            "positions",
            "letter",
            "notice",
        ],
    )
}

pub(super) fn goal(input: &[String], exchange: Option<&Exchange>) -> Option<(Action, String)> {
    if written(input)
        && (any(input, &["joint", "signatures", "signed", "public", "both"])
            || mentions(input, "on record"))
    {
        let lead = match exchange {
            Some(exchange) if exchange.first_signs && exchange.second_signs => "Both signatures are on the statement. You can file it now.",
            Some(exchange) if exchange.returned => "We've heard each other. Bring the same account to each of us to sign, then file the statement.",
            _ => "Let each of us hear the other's position privately. Then ask us both to sign the same account.",
        };
        Some((objective(Work::Document), lead.into()))
    } else if any(input, &["mediate", "mediation"])
        || [
            "hear each other",
            "exchange positions",
            "exchange statements",
            "both sides heard",
            "both sides are heard",
            "both sides to be heard",
        ]
        .iter()
        .any(|phrase| mentions(input, phrase))
    {
        Some((
            objective(Work::Mediate),
            "Start with one of us. Ask what you can tell the other, then bring back their answer."
                .into(),
        ))
    } else {
        None
    }
}

fn speaker_position(
    origin: &InitialWorldOriginV1,
    world: &SharedWorld<'_>,
    names: &Participants<'_>,
    first: bool,
) -> Option<String> {
    let agenda = origin
        .creator_rules
        .as_ref()
        .and_then(|r| r.speaker_agendas.as_ref())
        .and_then(|pair| {
            if first {
                pair.lead.as_ref()
            } else {
                pair.supporting.as_ref()
            }
        });
    authored_want(world, names.speaker_name, agenda)
        .map(|text| compact(&text))
        .filter(|text| !text.is_empty())
}

fn tell_me(input: &[String], other: &str) -> bool {
    let speech = any(
        input,
        &[
            "tell", "share", "relay", "quote", "carry", "pass", "convey", "repeat", "take", "give",
        ],
    );
    let ask = starts(input, &["what"])
        || starts(input, &["how"])
        || starts(input, &["may", "i"])
        || starts(input, &["can", "i"])
        || starts(input, &["could", "i"])
        || starts(input, &["would", "you"]);
    speech && ask && (mentions(input, other) || mentions(input, "the other"))
}

fn delivering(input: &[String], other: &str, question: bool) -> bool {
    if question
        || any(
            input,
            &[
                "if", "unless", "never", "not", "maybe", "pretend", "would", "should", "might",
                "could", "will",
            ],
        )
    {
        return false;
    }
    let action = input.strip_prefix(&["i".to_owned()]).unwrap_or(input);
    let verb = action.first().map(String::as_str);
    let reference = any(
        input,
        &[
            "statement",
            "words",
            "position",
            "answer",
            "reply",
            "message",
            "note",
            "side",
            "response",
            "testimony",
        ],
    );
    if matches!(
        verb,
        Some(
            "read"
                | "deliver"
                | "relay"
                | "pass"
                | "repeat"
                | "share"
                | "present"
                | "convey"
                | "bring"
                | "give"
        )
    ) && reference
    {
        return mentions(input, other) || any(input, &["their", "her", "his"]);
    }
    false
}

fn public(input: &[String]) -> bool {
    any(
        input,
        &[
            "publish",
            "public",
            "publicly",
            "post",
            "file",
            "broadcast",
            "print",
            "everybody",
            "everyone",
        ],
    )
}

fn filing(input: &[String], question: bool) -> bool {
    let verb = input
        .iter()
        .map(String::as_str)
        .skip_while(|word| matches!(*word, "i" | "we"))
        .next();
    !question
        && matches!(
            verb,
            Some("file" | "post" | "publish" | "release" | "display" | "print")
        )
        && !any(input, &["if", "unless", "maybe", "never", "not"])
}

fn respond(
    turn: &mut GameplayTurn,
    kind: CreatorGameplayKind,
    label: &str,
    detail: &str,
    words: String,
    source: u64,
    id: u64,
) -> bool {
    turn.quiet_rules = true;
    turn.ending_text = None;
    turn.record(kind, label, detail, source, Some(id));
    turn.reply = Some(words);
    true
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    engine: &Engine,
    state: &mut CreatorState,
    names: &Participants<'_>,
    turn: &mut GameplayTurn,
    origin: &InitialWorldOriginV1,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    source: u64,
) -> bool {
    use CreatorGameplayKind as Effect;
    if text.trim_start().starts_with(['"', '\'', '`', '(']) || goal_start(text, input).is_some() {
        return false;
    }
    let Some(prefix) = engine.seed.id.strip_prefix("world-") else {
        return false;
    };
    let lead = format!("a-{prefix}-1");
    let support = format!("a-{prefix}-2");
    let is_lead = names.listener == lead;
    let other_id = if is_lead {
        support
    } else if names.listener == support {
        lead
    } else {
        return false;
    };
    let Some(other) = engine.state.actors.get(&other_id).filter(|a| a.alive) else {
        return false;
    };
    let request = tell_me(input, &other.name);
    let question = text.trim_end().ends_with('?');
    if state.correspondence.is_none() {
        if !request || !question || public(input) {
            return false;
        }
        let Some(position) = speaker_position(origin, world, names, is_lead) else {
            return false;
        };
        if state.agreements.len() >= 64 {
            return false;
        }
        let terms = format!(
            "Carry {}'s position privately to {}, then bring back the reply.",
            names.speaker_name, other.name
        );
        state.agreements.push(CreatorAgreement {
            id: source,
            partner: names.speaker_name.into(),
            terms: terms.clone(),
            status: CreatorAgreementStatus::Agreed,
            source,
            listener: names.listener.into(),
            promisor_id: None,
            partner_id: Some(names.listener.into()),
            action: None,
            reserve: false,
        });
        state.correspondence = Some(Exchange {
            id: source,
            first: names.listener.into(),
            second: other_id,
            first_name: names.speaker_name.into(),
            second_name: other.name.clone(),
            position: position.clone(),
            answer: None,
            returned: false,
            first_signs: false,
            second_signs: false,
            filed: false,
        });
        return respond(turn, Effect::Agreed, "Private message entrusted", &terms, format!("Here is my position: {position}. You can give {} my words in private. Bring me their answer before either of us puts this on the record.", other.name), source, source);
    }
    let exchange = state.correspondence.as_mut().expect("active exchange");
    let first = exchange.first == names.listener;
    if !first && exchange.second != names.listener {
        return false;
    }
    let id = exchange.id;
    let heard = first || exchange.answer.is_some();
    let own_signature = mentions(input, "your signature") || mentions(input, "your name");
    let addressed = starts(input, &["please"])
        || starts(input, &["could", "you"])
        || starts(input, &["would", "you"])
        || starts(input, &["will", "you"])
        || starts(input, &["can", "you"]);
    let withdraw = own_signature
        && addressed
        && (any(input, &["withdraw", "retract", "remove", "strike"])
            || mentions(input, "take your name off"))
        && !any(input, &["if", "unless", "never", "not"]);
    let public_request =
        written(input) && (public(input) || any(input, &["sign", "signatures", "signing"]));
    if (public_request || withdraw) && heard {
        if withdraw {
            let signature = if first {
                &mut exchange.first_signs
            } else {
                &mut exchange.second_signs
            };
            if !*signature || exchange.filed {
                let reply = if exchange.filed {
                    "The signed statement is already on record. Both names were there when it was filed."
                } else {
                    "I haven't signed it. Keep it private unless we both put our names on it."
                };
                return respond(
                    turn,
                    Effect::Lead,
                    "Signature status",
                    reply,
                    reply.into(),
                    source,
                    id,
                );
            }
            *signature = false;
            turn.input_kind = CreatorInputKind::Mixed;
            let detail = format!(
                "{} withdrew their signature before the statement was filed.",
                names.speaker_name
            );
            return respond(
                turn,
                Effect::Performed,
                "Signature withdrawn",
                &detail,
                "I'll take my name off. Our positions still stand, but keep that copy between us."
                    .into(),
                source,
                id,
            );
        }
        if exchange.filed {
            let line = format!(
                "Both of our names are on the record. {}: {}. {}: {}.",
                exchange.first_name,
                exchange.position,
                exchange.second_name,
                exchange.answer.as_deref().unwrap_or_default()
            );
            return respond(
                turn,
                Effect::Lead,
                "Joint statement on record",
                &line,
                line.clone(),
                source,
                id,
            );
        }
        if !exchange.returned {
            let reply = if first {
                format!("I gave you my words for {} alone. Bring me their answer before asking me to sign anything.", exchange.second_name)
            } else {
                format!("Give {} my answer privately first. I want both sides heard before either position goes on record.", exchange.first_name)
            };
            return respond(
                turn,
                Effect::Setback,
                "Private permission only",
                &reply,
                reply.clone(),
                source,
                id,
            );
        }
        if filing(input, question) {
            if !(exchange.first_signs && exchange.second_signs) {
                let missing = if !exchange.first_signs {
                    &exchange.first_name
                } else {
                    &exchange.second_name
                };
                let reply = format!("Wait. {missing} still needs to sign the joint statement.");
                return respond(
                    turn,
                    Effect::Setback,
                    "Signature needed",
                    &reply,
                    reply.clone(),
                    source,
                    id,
                );
            }
            exchange.filed = true;
            let detail = format!(
                "Joint statement filed. {}: {}. {}: {}.",
                exchange.first_name,
                exchange.position,
                exchange.second_name,
                exchange.answer.as_deref().unwrap_or_default()
            );
            turn.input_kind = CreatorInputKind::Action;
            complete_goal(state, turn, source, |a| a.work == Work::Document);
            return respond(turn, Effect::Performed, "Joint statement filed", &detail, "There's the record, with both of our names on it. Anyone reading it can see exactly where we stand.".into(), source, id);
        }
        let sign = starts(input, &["please", "sign"])
            || (question
                && any(input, &["will", "would", "can", "could"])
                && has(input, "you")
                && has(input, "sign"));
        if sign && !any(input, &["if", "unless", "not", "never"]) {
            let already = if first {
                std::mem::replace(&mut exchange.first_signs, true)
            } else {
                std::mem::replace(&mut exchange.second_signs, true)
            };
            let all_signed = exchange.first_signs && exchange.second_signs;
            let reply = match (already, all_signed) {
                (false, true) => {
                    "I'll add my name beside theirs. You can file the joint statement now.".into()
                }
                (true, true) => "Both signatures are there. You can file the statement.".into(),
                _ => format!(
                    "My name is on it. Ask {} to sign the same two positions before you file it.",
                    other.name
                ),
            };
            let detail = format!(
                "{} signed the joint statement of both positions.",
                names.speaker_name
            );
            if !already {
                turn.input_kind = CreatorInputKind::Mixed;
            }
            return respond(
                turn,
                if already {
                    Effect::Lead
                } else {
                    Effect::Performed
                },
                "Joint statement signature",
                &detail,
                reply,
                source,
                id,
            );
        }
        let reply = "I can sign a statement that includes both of our positions in our own words. Ask each of us to sign that copy.".to_string();
        return respond(
            turn,
            Effect::Lead,
            "Terms for a shared record",
            &reply,
            reply.clone(),
            source,
            id,
        );
    }
    if !first
        && exchange.answer.is_none()
        && delivering(input, &exchange.first_name, question)
        && !public(input)
    {
        let Some(answer) = speaker_position(origin, world, names, is_lead) else {
            return false;
        };
        exchange.answer = Some(answer.clone());
        let detail = format!(
            "{} heard {}'s authorized position: {}.",
            exchange.second_name, exchange.first_name, exchange.position
        );
        let reply = format!(
            "I hear {}'s point: {}. Here's mine: {answer}. Take that answer back to {} privately.",
            exchange.first_name, exchange.position, exchange.first_name
        );
        turn.input_kind = CreatorInputKind::Mixed;
        return respond(
            turn,
            Effect::Shared,
            "Position heard",
            &detail,
            reply,
            source,
            id,
        );
    }
    if first
        && !exchange.returned
        && delivering(input, &exchange.second_name, question)
        && !public(input)
    {
        let Some(answer) = &exchange.answer else {
            let reply = format!(
                "Let {} hear my words first. I want their answer, in their own words.",
                exchange.second_name
            );
            return respond(
                turn,
                Effect::Setback,
                "Still waiting for an answer",
                &reply,
                reply.clone(),
                source,
                id,
            );
        };
        let detail = format!(
            "{} heard {}'s reply: {answer}. Both positions have been heard.",
            exchange.first_name, exchange.second_name
        );
        let reply = format!("So that's where {} stands: {answer}. I'm glad you brought their words back. If we put the two positions side by side, I'd consider signing my name.", exchange.second_name);
        exchange.returned = true;
        if let Some(agreement) = state.agreements.iter_mut().find(|a| a.id == id) {
            agreement.status = CreatorAgreementStatus::Fulfilled;
            agreement.source = source;
        }
        turn.input_kind = CreatorInputKind::Mixed;
        complete_goal(state, turn, source, |a| a.work == Work::Mediate);
        return respond(
            turn,
            Effect::Fulfilled,
            "Private exchange completed",
            &detail,
            reply,
            source,
            id,
        );
    }
    if heard
        && (request
            || question
                && any(
                    input,
                    &["heard", "message", "position", "reply", "statement"],
                )
                && (mentions(input, &other.name) || mentions(input, "your position")))
    {
        let reply = if first && !exchange.returned {
            format!("My position is unchanged: {}. Give {} that message in private and bring back the reply.", exchange.position, other.name)
        } else if first {
            format!(
                "{} told me through you: {}. My position was: {}.",
                other.name,
                exchange.answer.as_deref().unwrap_or_default(),
                exchange.position
            )
        } else {
            format!(
                "You brought me {}'s position: {}. My answer was: {}.",
                other.name,
                exchange.position,
                exchange.answer.as_deref().unwrap_or_default()
            )
        };
        return respond(
            turn,
            Effect::Lead,
            "Position recalled",
            &reply,
            reply.clone(),
            source,
            id,
        );
    }
    false
}
