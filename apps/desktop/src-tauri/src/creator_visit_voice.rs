//! Voice a decision that already belongs to this resident. Movement and any
//! further agreement still require their own engine turn.
use super::{Fallback, Generation, Role};
use serde_json::{json, Value};

pub(super) fn speak(
    comes_along: bool,
    brief: &Value,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let decisions = if comes_along {
        [
            "I'll come with you for one visit.",
            "One visit, yes. I'll come along.",
            "I'd like to join you this once.",
            "Count me in for one visit.",
        ]
    } else {
        [
            "I'll stay here this time.",
            "Go on without me. I'm staying here.",
            "I'd rather keep my place here.",
            "This time, I'll stay at my post.",
        ]
    };
    let raw = generate(Generation {
        role: Role::Narrator, max_tokens:105,
        prompt:format!("Speak as the resident in this exchange: {}. The resident has already decided whether to join for one visit or stay. Choose how they say that decision in their own voice. No one has moved. In question, you may ask one concrete question of the visitor about their invitation or what the visitor wants from you. Use their actual topic. Do not claim that anyone has done something, volunteer another person, or label the visitor's hidden purpose. If you have no question leave the field empty.", brief),
        schema:Some(json!({"type":"object","additionalProperties":false,"required":["decision","question"],
            "properties":{"decision":{"enum":decisions},
                "question":{"type":"string","maxLength":125}}})),
    })?;
    let line: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
    let decision = line["decision"]
        .as_str()
        .filter(|d| decisions.contains(d))
        .ok_or(Fallback::WordingRejected)?;
    let question = line["question"].as_str().unwrap_or("").trim();
    if usable_question(question, brief) {
        Ok(format!("{decision} {question}"))
    } else {
        // The optional new thought may be ungrounded. The model's spoken
        // decision is independently valid and can be displayed on this turn.
        Ok(decision.to_owned())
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
