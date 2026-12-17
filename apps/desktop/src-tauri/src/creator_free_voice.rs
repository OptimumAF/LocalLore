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

pub(super) fn gesture(
    speaker: &str,
    style: &str,
    player: &str,
    motion: &str,
    recall: bool,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let when = if recall { "Earlier" } else { "Just now" };
    let task = format!(
        "{when} you saw the visitor do this: {}. Use those physical details, including speed and position. Address them as you. Their meaning is unknown. Tell them what you saw, then ask one curious question about how they want to use it. No one has agreed on what to do yet.",
        json!(motion)
    );
    let text = draft(speaker, style, player, &task, generate)?;
    let lower = text.to_lowercase();
    let (account, ask) = lower.rsplit_once(['.', '!'])?;
    // The observation itself must preserve the actor and the details.
    if !question(ask.trim())
        || !account.split_whitespace().any(|w| w == "you")
        || !motion
            .split_whitespace()
            .filter(|s| !matches!(*s, "you" | "your" | "the" | "on"))
            .all(|s| {
                account
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == s)
            })
        || [
            "not ",
            "didn't",
            "never",
            "couldn't",
            "didn’t",
            "couldn’t",
            "my ",
            "i also",
            "meaning",
            "means",
            "meant",
            "they ",
            "we ",
            "tried to",
            "wanted to",
            "to tell",
            "to show",
        ]
        .iter()
        .any(|w| account.contains(w))
    {
        return None;
    }
    Some(text)
}
