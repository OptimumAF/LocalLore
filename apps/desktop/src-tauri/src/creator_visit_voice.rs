//! Voice a decision that already belongs to this resident. Movement and any
//! further agreement still require their own engine turn.
use super::{Fallback, Generation, Role};
use serde_json::{json, Value};

pub(super) fn speak(
    comes_along: bool,
    brief: &Value,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    // The receipt tells the reader how many visits. The speaker can
    // acknowledge that decision without reciting its exact wording.
    let speaker = brief["speaker"].as_str().unwrap_or_default();
    let invitation = &brief["invitation"];
    let choice = if comes_along {
        "Agree to accompany the visitor. This is for one visit only."
    } else {
        "Decline the invitation and tell the visitor you'll stay here."
    };
    let prompts = [
        format!("You're {speaker}. {}. Your friend asks: {invitation}. {choice} Give your short answer in one first-person sentence. No travel yet and no other action.", brief["persona"]),
        format!("Answer as {speaker}. Your friend asks: {invitation}? {choice} Speak directly to the person inviting you. Use I for {speaker} and you for the visitor. Use fewer than ten words. No other action."),
        {
            let request = invitation.as_str().unwrap_or_default().trim_end_matches('?');
            let answer = if comes_along {
                "Accept their invitation for a single visit."
            } else {
                "Decline their invitation and explain that you will stay here."
            };
            format!("Answer as {speaker}. Your friend asks: {request}? {answer} Use the first person. Start with I'll and reply in 10 words.")
        },
    ];
    for prompt in prompts {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 65,
            prompt,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "required":["decision"],"properties":{"decision":{"type":"string","maxLength":125}}})),
        })?;
        let line: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let Some(decision) = line["decision"].as_str().map(str::trim) else {
            continue;
        };
        if !bounded_decision(decision, comes_along) {
            continue;
        }
        // Judge the proposed words without revealing what decision was
        // wanted. Never apply a new action, movement or permission here.
        let check = generate(Generation {
            role: Role::Director,
            max_tokens: 20,
            prompt: format!(
                "Classify this reply to an invitation: {}. Pick join if the reply agrees to come along. Pick stay if it chooses to remain here. Otherwise other.",
                json!(decision)
            ),
            schema: Some(json!({"type":"object","properties":{"intent":{"enum":["join","stay","other"]}},
                "required":["intent"],"additionalProperties":false})),
        })?;
        let answer: Value = serde_json::from_str(&check).map_err(|_| Fallback::WordingRejected)?;
        if answer["intent"] == if comes_along { "join" } else { "stay" } {
            return Ok(decision.to_owned());
        }
    }
    Err(Fallback::WordingRejected)
}

fn bounded_decision(text: &str, comes_along: bool) -> bool {
    let Some(body) = text.strip_suffix(['.', '!']) else {
        return false;
    };
    if body.chars().count() > 124
        || body.contains(['.', '!', '?', ';', ':', '*', '"', '[', ']', '<', '>'])
        || body.chars().any(|c| c.is_control() || c.is_numeric())
    {
        return false;
    }
    let lower = body.to_lowercase().replace('’', "'");
    let words = lower
        .split(|ch: char| !ch.is_alphabetic())
        .collect::<Vec<_>>();
    let has = |terms: &[&str]| words.iter().any(|w| terms.contains(w));
    has(&["i"])
        && !has(&[
            "if", "unless", "already", "arrived", "twice", "every", "always", "visits",
        ])
        && if comes_along {
            // The first-person subject is the invited speaker. Don't
            // let quotation of the invitation reverse the companion.
            !lower
                .split_whitespace()
                .zip(lower.split_whitespace().skip(1))
                .any(|(verb, object)| {
                    matches!(verb, "with" | "join" | "follow" | "accompany")
                        && object.trim_end_matches(',') == "me"
                })
                && !has(&["not", "stay", "never", "won", "t", "went", "came", "was"])
                && has(&[
                    "come",
                    "go",
                    "join",
                    "walk",
                    "accompany",
                    "follow",
                    "visit",
                    "along",
                    "there",
                ])
        } else {
            has(&["stay", "staying", "remain", "here"]) && !has(&["go", "come", "join", "not"])
        }
}
