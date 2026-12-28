//! Finite supported-English single-action input guard, not arbitrary NLP or mechanical rules.
//! Unknown IDs remain literal for Engine validation; no parser outcome establishes an effect.
use crate::{contracts::*, engine::Engine};

pub const INPUT_GUARD_VERSION: &str = "supported-english-v1";

/// Match a reported verb to its base form. Call only at a verb
/// position. This comparison does not establish that anything happened.
pub(crate) fn reported_past(report: &str, action: &str) -> bool {
    matches!(
        (report, action),
        ("held", "hold")
            | ("kept", "keep")
            | ("went", "go")
            | ("gone", "go")
            | ("made", "make")
            | ("took", "take")
            | ("taken", "take")
            | ("left", "leave")
            | ("wrote", "write")
            | ("written", "write")
            | ("spoke", "speak")
            | ("spoken", "speak")
            | ("brought", "bring")
            | ("said", "say")
            | ("told", "tell")
            | ("gave", "give")
            | ("given", "give")
            | ("chose", "choose")
            | ("chosen", "choose")
            | ("drew", "draw")
    )
}

fn word(actual: &str, expected: &str) -> bool {
    actual.eq_ignore_ascii_case(expected)
}
fn literal(value: &str) -> Result<String, Error> {
    if !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        Ok(value.into())
    } else {
        Err(Error::ClarificationRequired)
    }
}
fn number(value: &str) -> Option<u16> {
    if word(value, "one") {
        Some(1)
    } else {
        value
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| value.parse().ok())
            .flatten()
    }
}
fn article<'a>(words: &'a [&'a str]) -> &'a [&'a str] {
    if words
        .first()
        .is_some_and(|s| word(s, "my") || word(s, "the"))
    {
        &words[1..]
    } else {
        words
    }
}
fn item(words: &[&str]) -> Result<(String, u16), Error> {
    let words = if words.len() >= 2
        && word(words[0], "my")
        && (word(words[1], "last") || word(words[1], "sole"))
    {
        &words[2..]
    } else if words.first().is_some_and(|s| word(s, "another")) {
        &words[1..]
    } else {
        article(words)
    };
    match words {
        [id] => Ok((literal(id)?, 1)),
        [quantity, id] => Ok((
            literal(id)?,
            number(quantity).ok_or(Error::ClarificationRequired)?,
        )),
        _ => Err(Error::ClarificationRequired),
    }
}
// Player-facing lists show compound identifiers. A spaced rendering
// can only denote a single carried object. Prefer the existing literal
// and quantity syntax, including unavailable IDs and their engine errors.
fn carried_item(engine: &Engine, words: &[&str]) -> Result<(String, u16), Error> {
    if let Ok(original) = item(words) {
        return Ok(original);
    }
    let words = article(words);
    let (amount, parts) = words.split_first()
        .and_then(|(first, rest)| number(first).map(|n| (n, rest)))
        .unwrap_or((1, words));
    if parts.len() < 2 || parts.iter().any(|s| literal(s).is_err()) {
        return Err(Error::ClarificationRequired);
    }
    let name = parts.join(" ");
    let mut matches = engine.state().items.iter().filter(|(id, object)| {
        object.owner == engine.seed().player
            && id.replace(['-', '_'], " ").eq_ignore_ascii_case(&name)
    });
    let (id, _) = matches.next().ok_or(Error::ClarificationRequired)?;
    if matches.next().is_some() {
        return Err(Error::ClarificationRequired);
    }
    Ok((id.clone(), amount))
}

fn ability(words: &[&str]) -> Result<String, Error> {
    let words = article(words);
    match words {
        [prefix, id] if word(prefix, "ability") => literal(id),
        [id, suffix] if word(suffix, "ability") => literal(id),
        [id] => literal(id),
        _ => Err(Error::ClarificationRequired),
    }
}
fn actor(engine: &Engine, words: &[&str]) -> Result<String, Error> {
    let reference = words.join(" ");
    // Canonical identifiers are exact and case-sensitive. Never normalize them into another ID.
    if engine.state().actors.contains_key(&reference) {
        return Ok(reference);
    }
    let player = &engine.state().actors[&engine.seed().player];
    let mut matches = engine.state().actors.iter().filter(|(_, a)| {
        a.alive && a.location == player.location && a.name.eq_ignore_ascii_case(&reference)
    });
    if let Some((id, _)) = matches.next() {
        if matches.next().is_some() {
            return Err(Error::ClarificationRequired);
        }
        return Ok(id.clone());
    }
    // This may be an unavailable explicit ID. Engine owns UnknownReference/Location decisions.
    literal(&reference)
}

fn movement(engine: &Engine, verb: &str, arguments: &[&str]) -> Option<Command> {
    let stock_verb = word(verb, "move") || word(verb, "go");
    let lantern = engine.seed().id == crate::lantern_adventure::SEED_ID;
    if !(stock_verb
        || lantern
            && ["walk", "head", "return", "travel"]
                .iter()
                .any(|form| word(verb, form)))
    {
        return None;
    }
    let arguments = match arguments {
        [direction, rest @ ..]
            if lantern
                && ["back", "down", "up", "over"]
                    .iter()
                    .any(|form| word(direction, form)) =>
        {
            rest
        }
        _ => arguments,
    };
    let (preposition, destination) = arguments.split_first()?;
    if !word(preposition, "to") {
        return None;
    }
    let destination = match destination {
        [article, rest @ ..] if word(article, "the") => rest,
        _ => destination,
    };
    if lantern {
        // Only ordinary routes already available from this head are candidates.
        // Crossings and site developments require their explicit native action.
        let name = destination.join(" ").to_ascii_lowercase();
        let to = match name.as_str() {
            "quay" | "lantern quay" => Some("quay"),
            "pier" | "ferry pier" => Some("pier"),
            "tower" | "lantern tower" => Some("tower"),
            "dry-well" | "dry well" => Some("dry-well"),
            "old-ruins" | "old ruins" => Some("old-ruins"),
            _ => None,
        };
        let current = &engine.state().actors.get(&engine.seed().player)?.location;
        if let Some(to) = to.filter(|to| {
            engine
                .seed()
                .routes
                .iter()
                .any(|(from, destination)| from == current && destination == *to)
        }) {
            return Some(Command::Move { to: to.into() });
        }
    }
    if let (true, [id]) = (stock_verb, destination) {
        return Some(Command::Move {
            to: literal(id).ok()?,
        });
    }
    None
}

/// An explicit placement in a named recipient's hand is a give, not
/// permission to infer what happens to an item merely placed nearby.
/// Restrict apostrophes to the possessive boundary. All other quoting,
/// contractions and compound inputs still fail closed.
fn hand_delivery(engine: &Engine, verb: &str, arguments: &[&str]) -> Result<Command, Error> {
    let invalid = Error::ClarificationRequired;
    if !(word(verb, "put") || word(verb, "place") || word(verb, "slip")) {
        return Err(invalid);
    }
    let (hand, body) = arguments.split_last().ok_or(Error::ClarificationRequired)?;
    if !["hand", "hands", "palm", "palms"].iter().any(|part| word(hand, part)) {
        return Err(invalid);
    }
    let (name, before) = body.split_last().ok_or(Error::ClarificationRequired)?;
    let owner = name.strip_suffix("'s").or_else(|| name.strip_suffix("’s"))
        .ok_or(Error::ClarificationRequired)?;
    let stop = before.iter().position(|s| word(s, "in") || word(s, "into"))
        .ok_or(Error::ClarificationRequired)?;
    let (item, quantity) = carried_item(engine, &before[..stop])?;
    let mut recipient = before[stop + 1..].to_vec();
    recipient.push(owner);
    if recipient.iter().any(|w| w.is_empty() || w.contains(['\'', '’'])) {
        return Err(invalid);
    }
    Ok(Command::Give { item, quantity, to: actor(engine, &recipient)? })
}

/// Compile exactly one documented supported-English form. Unsupported syntax must be clarified;
/// it is never guessed into a different valid command. This function does not mutate the Engine.
pub fn compile_action(engine: &Engine, text: &str) -> Result<Command, Error> {
    if text.len() > MAX_TEXT_BYTES {
        return Err(Error::TooLarge);
    }
    if text.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                '"' | '`' | '“' | '”' | '‘' | ';' | ',' | '&'
            )
    }) {
        return Err(Error::ClarificationRequired);
    }
    let text = text.trim();
    let text = text.strip_suffix('.').unwrap_or(text);
    let words = text.split_whitespace().collect::<Vec<_>>();
    if words.iter().any(|s| {
        [
            "and", "then", "or", "not", "never", "no", "but", "instead", "except",
        ]
        .iter()
        .any(|reserved| word(s, reserved))
    }) {
        return Err(Error::ClarificationRequired);
    }
    let words = if words.first().is_some_and(|s| word(s, "i")) {
        &words[1..]
    } else {
        &words[..]
    };
    let Some((verb, arguments)) = words.split_first() else {
        return Err(Error::ClarificationRequired);
    };
    if text.contains(['\'', '’']) {
        return hand_delivery(engine, verb, arguments);
    }
    // Preserve "return back to the quay" and other established movement.
    if let Some(command) = movement(engine, verb, arguments) {
        return Ok(command);
    }
    if word(verb, "give") || word(verb, "hand") || word(verb, "return") {
        let boundary = arguments
            .iter()
            .position(|s| word(s, "to"))
            .ok_or(Error::ClarificationRequired)?;
        let object = &arguments[..boundary];
        let (item, quantity) = item(object).or_else(|_| {
            let subject = match object {
                [before @ .., back] if word(back, "back") => before,
                [back, rest @ ..] if word(back, "back") => rest,
                _ => object,
            };
            if subject != object && carried_item(engine, object).is_ok() {
                return Err(Error::ClarificationRequired);
            }
            carried_item(engine, subject)
        })?;
        if arguments[boundary + 1..].is_empty() {
            return Err(Error::ClarificationRequired);
        }
        return Ok(Command::Give {
            item,
            to: actor(engine, &arguments[boundary + 1..])?,
            quantity,
        });
    }
    if word(verb, "consume") || word(verb, "drink") {
        let arguments = article(arguments);
        return match arguments {
            [id] => Ok(Command::Consume { item: literal(id)? }),
            _ => Err(Error::ClarificationRequired),
        };
    }
    if word(verb, "use") {
        return Ok(Command::UseAbility {
            ability: ability(arguments)?,
        });
    }
    if word(verb, "learn") {
        return Ok(Command::Learn {
            ability: ability(arguments)?,
        });
    }
    if word(verb, "wait") {
        let arguments = if arguments.first().is_some_and(|s| word(s, "for")) {
            &arguments[1..]
        } else {
            arguments
        };
        let Some((count, rest)) = arguments.split_first() else {
            return Err(Error::ClarificationRequired);
        };
        let ticks = number(count).ok_or(Error::ClarificationRequired)?;
        let rest = if rest.first().is_some_and(|s| word(s, "tide")) {
            &rest[1..]
        } else {
            rest
        };
        return match rest {
            [unit] if word(unit, "tick") || word(unit, "ticks") => Ok(Command::Wait { ticks }),
            _ => Err(Error::ClarificationRequired),
        };
    }
    if word(verb, "discover") {
        let arguments = if arguments.first().is_some_and(|s| word(s, "fact")) {
            &arguments[1..]
        } else {
            arguments
        };
        return match arguments {
            [id] => Ok(Command::Discover { fact: literal(id)? }),
            _ => Err(Error::ClarificationRequired),
        };
    }
    if word(verb, "believe") {
        let arguments = if arguments.first().is_some_and(|s| word(s, "claim")) {
            &arguments[1..]
        } else {
            arguments
        };
        let arguments = if arguments.first().is_some_and(|s| word(s, "event")) {
            &arguments[1..]
        } else {
            arguments
        };
        return match arguments {
            [id] if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
                Ok(Command::Believe {
                    claim_event: id.parse().map_err(|_| Error::ClarificationRequired)?,
                })
            }
            _ => Err(Error::ClarificationRequired),
        };
    }
    Err(Error::ClarificationRequired)
}

/// Compare after the Engine's ordinary request/scope/head preflight. This guard binds intent,
/// while Engine resolution still owns ownership, abilities, references, locations and effects.
pub fn validate_action(
    engine: &Engine,
    request: &Request,
    proposal: &Proposal,
) -> Result<(), Error> {
    let Intent::FreeText {
        kind: PlayInputKind::Action,
        text,
    } = &request.intent
    else {
        return Err(Error::Agency);
    };
    let expected = compile_action(engine, text)?;
    if proposal.commands.as_slice() == [expected] {
        Ok(())
    } else {
        Err(Error::Agency)
    }
}

fn time_unit(word: &str) -> bool {
    matches!(
        word.trim_end_matches('s'),
        "time" | "moment" | "second" | "minute" | "hour" | "day" | "night" | "beat"
    )
}

fn interval_duration(phrase: &str) -> bool {
    let mut words = phrase.split_whitespace().rev();
    words.next().is_some_and(time_unit)
        && words.all(|word| {
            word.parse::<u32>().is_ok()
                || matches!(
                    word,
                    "a" | "an"
                        | "the"
                        | "next"
                        | "another"
                        | "few"
                        | "some"
                        | "more"
                        | "little"
                        | "one"
                        | "two"
                        | "three"
                        | "four"
                        | "five"
                        | "ten"
                        | "couple"
                        | "of"
                )
        })
}

/// An elapsed interval is a player's action, separate from a declaration
/// that another person will wait or an incidental question about timing.
pub fn ends_with_elapsed_interval(draft: &str) -> bool {
    let text = draft.trim_end().to_lowercase().replace('’', "'");
    if text.ends_with('?') {
        return false;
    }
    let Some(last) = text
        .split(['.', '!', '?', ';', '\n'])
        .map(str::trim)
        .rfind(|s| !s.is_empty())
    else {
        return false;
    };
    let last = last.strip_prefix("then ").unwrap_or(last);
    if last.contains(['"', '“', '”']) {
        return false;
    }
    let clean_context = |context: &str| {
        matches!(context, "" | "here" | "quietly" | "in silence")
            || [
                "in ", "at ", "near ", "beside ", "so ", "to see ", "to hear ",
            ]
            .iter()
            .any(|prefix| context.starts_with(prefix))
    };
    if let Some(rest) = [
        "i wait ",
        "we wait ",
        "i pause ",
        "we pause ",
        "let's wait ",
    ]
    .iter()
    .find_map(|prefix| last.strip_prefix(prefix))
    {
        let parts: Vec<_> = rest
            .split_whitespace()
            .skip_while(|word| matches!(*word, "for" | "quietly" | "here" | "just"))
            .collect();
        let Some(end) = parts.iter().position(|word| time_unit(word)) else {
            return false;
        };
        return interval_duration(&parts[..=end].join(" "))
            && clean_context(&parts[end + 1..].join(" "));
    }
    let Some(rest) = ["let ", "i let ", "we let ", "let's let "]
        .iter()
        .find_map(|prefix| last.strip_prefix(prefix))
    else {
        return false;
    };
    let Some((duration, context)) = rest
        .split_once(" pass")
        .or_else(|| rest.split_once(" go by"))
        .or_else(|| rest.split_once(" elapse"))
    else {
        return false;
    };
    interval_duration(duration) && clean_context(context.trim())
}

pub fn chooses_time_passage(draft: &str) -> bool {
    let text = draft.to_lowercase().replace('’', "'");
    text.split_inclusive(['.', '!', '?', ';', '\n'])
        .any(|sentence| {
            let sentence = sentence.trim();
            if sentence.ends_with('?') || sentence.contains(['"', '“', '”']) {
                return false;
            }
            let sentence = sentence.trim_end_matches(['.', '!', ';']);
            if [
                "what if ", "if ", "suppose ", "imagine ", "did ", "should ", "could ", "can ",
                "would ", "do ",
            ]
            .iter()
            .any(|p| sentence.starts_with(p))
            {
                return false;
            }
            sentence
                .split([',', ':'])
                .flat_map(|c| c.split(" and then "))
                .flat_map(|c| {
                    c.split(" and i ").enumerate().map(|(i, x)| {
                        if i > 0 {
                            format!("i {x}")
                        } else {
                            x.to_owned()
                        }
                    })
                })
                .any(|clause| {
                    let clause = clause
                        .trim()
                        .trim_start_matches("then ")
                        .trim_start_matches("now ");
                    [
                        "i wait",
                        "we wait",
                        "i'll wait",
                        "we'll wait",
                        "let's wait",
                        "i choose to wait",
                        "i decide to wait",
                        "i let time pass",
                        "we let time pass",
                        "let time pass",
                        "skip ahead",
                        "skip forward",
                        "jump ahead",
                        "move ahead in time",
                        "fast forward",
                        "fast-forward",
                        "some time later",
                        "after a while",
                    ]
                    .iter()
                    .any(|p| {
                        clause == *p
                            || clause
                                .strip_prefix(p)
                                .is_some_and(|rest| rest.starts_with(' '))
                    })
                })
        })
}
