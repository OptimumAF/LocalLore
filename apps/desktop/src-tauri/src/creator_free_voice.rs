//! Free narration is presentation only. The caller checks the meaning
//! against the current receipt and can repair a rejected line.
use super::{Fallback, Generation, Role};
use serde_json::{json, Value};

pub(super) fn draft(
    speaker: &str,
    direction: &str,
    words: &str,
    task: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!(
        "Speak as {speaker} to one visitor. {direction} The visitor says {}. {task} Give a brief, natural spoken reply, no stage directions, labels or quotes. Speak only for yourself. Return JSON with text.",
        json!(words)
    );
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 100,
        schema: Some(json!({
            "type":"object", "properties":{"text":{"type":"string","maxLength":204}},
            "required":["text"],"additionalProperties":false
        })),
    })
    .ok()?;
    let output: Value = serde_json::from_str(&raw).ok()?;
    let line = output["text"].as_str()?.trim();
    let lower = line.to_lowercase().replace('’', "'");
    let name = speaker.split_whitespace().next()?.to_lowercase();
    if !(8..=204).contains(&line.chars().count())
        || !line.ends_with(['.', '?', '!'])
        || line.chars().any(char::is_control)
        || line.contains(['*', '[', ']', '<', '>', '`', ':', '"'])
        || lower.starts_with(&format!("{name},"))
        || lower == words.trim().to_lowercase()
        || [
            "i promise",
            "we agreed",
            "i signed",
            "i'll tell",
            "we proved",
            "you decided",
            "we learned",
            "i gave",
            "i handed",
            "i took",
            "you must",
            "you need to",
        ]
        .iter()
        .any(|term| lower.contains(term))
    {
        return None;
    }
    Some(line.into())
}

pub(super) fn question(text: &str) -> bool {
    text.ends_with('?')
        && text.matches('?').count() == 1
        && !text[..text.len() - 1].contains(['.', '!'])
}

/// Generate the open part separately when a tiny model tends to distort
/// the observed movement. Only the shape of the field is fixed.
pub(super) fn follow(
    speaker: &str,
    style: &str,
    fact: &str,
    direction: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!(
        "You are {speaker}. {style}\nThe visitor is speaking to you. Context: {}. {direction} Ask the visitor one short question in your own voice. Don't narrate or invent an outcome.",
        json!(fact)
    );
    let raw=generate(Generation{
        role:Role::Narrator,prompt,max_tokens:72,
        schema:Some(json!({"type":"object","properties":{"question":{"type":"string","pattern":r"^[^.!?\n]{7,118}[?]$"}},"required":["question"],"additionalProperties":false})),
    }).ok()?;
    let data: Value = serde_json::from_str(&raw).ok()?;
    let line = data["question"].as_str()?.trim();
    let lower = line.to_lowercase().replace('’', "'");
    if !question(line)
        || line.contains(['*', '[', ']', '<', '>', ':', '"'])
        || line.chars().any(char::is_control)
        || [
            "i heard",
            "you heard",
            "i'll",
            "i will",
            "i did",
            "i saw",
            "i've",
            "we've",
            "you already",
            "we agreed",
            "promised",
            "you saw",
            "they saw",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return None;
    }
    Some(line.to_owned())
}

pub(super) fn gesture(
    speaker: &str,
    style: &str,
    player: &str,
    motion: &str,
    recall: bool,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let when = if recall { "Earlier" } else { "Just now" };
    let context = format!(
        "{when}, speaking to the visitor: I saw that {motion}. They ask: {}",
        json!(player)
    );
    let question = follow(
        speaker,
        style,
        &context,
        if recall {
            "Find out how they want you to respond next time. The meaning of their gesture is still up to them."
        } else {
            "The visitor is trying a signal. Ask something that would help you recognize it or know when to respond. The visitor decides what it means."
        },
        generate,
    )?;
    let lower = question.to_lowercase();
    if [
        "how fast",
        "why did you",
        "what did you see",
        "when did you",
        "my hand",
        "my finger",
        "my palm",
        "did you notice",
        "did you know",
        "you meant to",
    ]
    .iter()
    .any(|w| lower.contains(w))
        || super::spoken_question::echoes_player(player, &question)
    {
        return None;
    }
    // Glue only the literal evidence to the reply. No inference about the
    // gesture can be added to the witnessed fact.
    Some(format!("I saw that {motion}. {question}"))
}
