//! Voice a decision that already belongs to this resident. Movement and any
//! further agreement still require their own engine turn.
use super::{Fallback, Generation, Role};
use serde_json::{json, Value};

pub(super) fn speak(
    comes_along: bool,
    brief: &Value,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    // Generate only the words. The choice belongs to the committed invitation,
    // and neither a new job nor the journey itself can start in this reply.
    let boundary = if comes_along {
        "You choose to go with them for ONE visit. Say that limit explicitly."
    } else {
        "You choose to stay here this time. Say that explicitly."
    };
    let speaker = brief["speaker"].as_str().unwrap_or_default();
    let invitation = &brief["invitation"];
    let schema = json!({"type":"object","additionalProperties":false,"required":["decision","question"],
        "properties":{"decision":{"type":"string","maxLength":134},
            "question":{"type":"string","maxLength":125}}});
    for context in [brief.clone(), json!({"speaker":speaker, "invitation":invitation})] {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 105,
            prompt: format!(
                "You are {speaker}. {context}\nReply to the invitation {invitation}. {boundary} In decision give just your spoken answer in one short first-person sentence. Mention who or what the invitation concerns. Speak naturally. No one has moved yet. No other promise or action. In question optionally ask about the visit, otherwise leave it empty."
            ),
            schema: Some(schema.clone()),
        })?;
        let line: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let Some(decision) = line["decision"].as_str().map(str::trim) else { continue };
        if !bounded_decision(decision, comes_along) {
            continue;
        }
        // Judge the proposed wording blind to the requested choice. Being
        // asked, agreeing to go, and already having gone are distinct.
        let check = generate(Generation {
            role: Role::Director,
            max_tokens: 20,
            prompt: format!(
                "What does the speaker decide in {}? Choose accompany for agreeing to go once, stay for remaining here, or other for uncertainty, conditions, additional commitments or action already taken.",
                json!(decision)
            ),
            schema: Some(json!({"type":"object","properties":{"intent":{"enum":["accompany","stay","other"]}},
                "required":["intent"],"additionalProperties":false})),
        })?;
        let answer: Value = serde_json::from_str(&check).map_err(|_| Fallback::WordingRejected)?;
        if answer["intent"] != if comes_along { "accompany" } else { "stay" } {
            continue;
        }
        let question = line["question"].as_str().unwrap_or("").trim();
        return if usable_question(question, brief) {
            Ok(format!("{decision} {question}"))
        } else {
            Ok(decision.to_owned())
        };
    }
    Err(Fallback::WordingRejected)
}

fn bounded_decision(text: &str, comes_along: bool) -> bool {
    let Some(body) = text.strip_suffix(['.', '!']) else { return false };
    if body.chars().count() > 132 || body.contains(['.', '!', '?', ';', ':', '*', '"', '[', ']', '<', '>'])
        || body.chars().any(char::is_control)
    {
        return false;
    }
    let lower = body.to_lowercase().replace('’', "'");
    let words = lower.split(|ch: char| !ch.is_alphabetic()).collect::<Vec<_>>();
    let has = |terms: &[&str]| words.iter().any(|w| terms.contains(w));
    has(&["i", "me"]) && !has(&["if", "unless", "already", "did", "arrived"])
        && if comes_along {
            has(&["one", "once", "single"]) && !has(&["not", "stay", "never", "won", "t"])
        } else {
            has(&["stay", "staying", "remain", "here"]) && !has(&["go", "join", "come"])
        }
}

fn usable_question(question: &str, brief: &Value) -> bool {
    let Some(body) = question.strip_suffix('?') else {
        return false;
    };
    if body.is_empty()
        || body.chars().count() > 115
        || !body
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | ',' | '’' | '\'' | '-'))
    {
        return false;
    }
    let q = body.to_lowercase();
    if ![
        "what should i ",
        "who should i ",
        "which ",
        "should i ",
        "what would you like me to ",
        "who would you like me to ",
        "what do you want me to ",
        "would you like me to ",
    ]
    .iter()
    .any(|opening| q.starts_with(opening))
    {
        return false;
    }
    let context = [
        brief["invitation"].as_str().unwrap_or(""),
        brief["location"].as_str().unwrap_or(""),
    ]
    .join(" ")
    .to_lowercase();
    let known: Vec<_> = context
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let common="what should i we who would you like want me to do first when there here listen speak ask say look bring back for about tell which us with by then them their the a an at on in and or";
    q.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .all(|word| common.split_whitespace().any(|w| w == word) || known.contains(&word))
}
