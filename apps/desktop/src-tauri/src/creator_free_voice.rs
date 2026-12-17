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
    let context =
        format!("You witnessed your partner's gesture. Your account: I saw that {motion}.");
    let question = follow(
        speaker,
        style,
        &context,
        if recall {
            "Ask them directly how they would like you to react next time they signal. Address them as you. Leave the meaning up to them."
        } else {
            "Ask your partner directly what their gesture means to them or when it would help. Call it a gesture or signal."
        },
        generate,
    )?;
    let lower = question.to_lowercase();
    if [
        "the visitor",
        "your partner",
        "my gesture",
        "my signal",
        "i made",
        "i pressed",
        "i raised",
        "i moved",
        "i fanned",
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

/// The explanation belongs to the player. A witness may quote it without
/// treating the player's interpretation as a fact about a third party.
pub(super) fn meaning(
    scene: &locallore::host::creator_voice::WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let q = super::opening_question::question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let words: Vec<_> = q.split_whitespace().collect();
    if !q.starts_with("what ")
        || !words
            .iter()
            .any(|w| matches!(*w, "mean" | "meant" | "signify" | "stand"))
        || !words.iter().any(|w| {
            matches!(
                *w,
                "signal" | "cue" | "gesture" | "movement" | "motion" | "that" | "it"
            )
        })
        || words.iter().any(|w| {
            matches!(
                *w,
                "would" | "could" | "should" | "if" | "and" | "or" | "now" | "else"
            )
        })
    {
        return None;
    }
    scene.last_shared_movement.as_ref()?;
    // This window stops at any change of audience. Don't use a remembered
    // gesture to disclose a private explanation to a new listener.
    let clause = scene
        .shared_cue_context
        .first()?
        .split(['.', '!', '?'])
        .next()?
        .trim();
    let lower = clause.to_lowercase();
    if !(12..=155).contains(&clause.len())
        || clause.contains(['“', '”', '"', '\n', ':'])
        || ![
            "it means ",
            "that means ",
            "this means ",
            "i meant ",
            "the signal means ",
            "the gesture means ",
            "by that i mean ",
        ]
        .iter()
        .any(|p| lower.starts_with(p))
    {
        return None;
    }
    let ask = follow(&scene.speaker,&scene.disposition,clause,
        "They explained their signal. Ask them how you could help with that next time. Do not claim to know anyone else's wishes.",generate)?;
    if scene.unsupported_object(clause, &ask).is_some()
        || super::spoken_question::echoes_player(draft, &ask)
    {
        return None;
    }
    let line = format!("You told me, “{clause}.” {ask}");
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    );
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text)
}
