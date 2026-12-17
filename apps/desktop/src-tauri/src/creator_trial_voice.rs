//! Voice a checked plan without granting permission, performing work or
//! supplying the other observer's reading.
use super::{CreatorVoiceContext, Fallback, Generation, Role};
use locallore::host::creator_voice::TrialVoice;
use serde_json::{json, Value};

pub(super) fn speak(
    context: &CreatorVoiceContext,
    plan: &TrialVoice,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let direction = if plan.performed {
        "You just used the tool. Describe what you did in the past tense, naming your tool and your position. You can only attest to that setup. Ask the visitor about their view. No measured result yet."
    } else if plan.speaker_position.is_none() {
        "You are willing but need a spot. Name your tool and ask WHERE to put it. Nothing has happened."
    } else {
        "You agree to this setup. In future tense name your tool and your own position. Wait for the visitor's cue before starting. Ask for that signal. Nothing has happened yet."
    };
    let mut prompt = format!(
        "Speak as {} to the visitor. {} Visitor says: {}. Current setup: {}. speaker_position is yours; player_position is the visitor's. {} {} Give a short first-person reply and a question. No stage directions. Output JSON with text.",
        context.speaker(), context.example_voice_direction(""), json!(context.player_words()),
        json!(plan), direction, if plan.player_position.is_some() {"Mention the visitor's position separately as theirs."} else {"Do not assign a position to the visitor."}
    );
    for _ in 0..2 {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 110,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"text":{"type":"string","maxLength":225}},"required":["text"],"additionalProperties":false}),
            ),
        })?;
        let value: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let text = value["text"].as_str().unwrap_or("").trim();
        if grounded(text, plan)
            && !context.addresses_self(text)
            && !super::spoken_question::echoes_player(context.player_words(), text)
        {
            return Ok(text.into());
        }
        prompt.push_str(" Be specific. Use the exact tool and position names. Start with I. End with one direct question.");
    }
    Err(Fallback::WordingRejected)
}

fn grounded(text: &str, plan: &TrialVoice) -> bool {
    if !(10..=225).contains(&text.chars().count())
        || !text.ends_with(['?', '.', '!'])
        || text.chars().any(char::is_control)
        || text.contains(['*', '<', '>', '[', ']', '`', ':'])
    {
        return false;
    }
    let line = text.to_lowercase().replace('’', "'");
    let has = |terms: &[&str]| terms.iter().any(|term| line.contains(term));
    let tool = plan.tool.to_lowercase();
    if !line.contains(&tool)
        || has(&[
            "you saw",
            "you've seen",
            "you noticed",
            "i refuse",
            "i won't help",
            "i signed",
            "i gave",
            "i handed",
            "we proved",
            "confirmed",
            "it worked",
            "results show",
        ])
    {
        return false;
    }
    if let Some(site) = &plan.speaker_position {
        let Some(mine) = line.find(&site.to_lowercase()) else {
            return false;
        };
        if let Some(other) = &plan.player_position {
            let Some(theirs) = line.find(&other.to_lowercase()) else {
                return false;
            };
            if mine >= theirs || !line[mine..].contains("you") {
                return false;
            }
        }
    }
    if plan.performed {
        return has(&[
            "i used",
            "i held",
            "i tried",
            "i placed",
            "i kept",
            "i put",
            "i tested",
            "i set",
            "i caught",
            "i've used",
            "i've held",
            "i took",
            "we used",
            "we held",
        ]) && text.ends_with('?');
    }
    !has(&[
        "i've ",
        "we've ",
        "already ",
        "i used",
        "i saw",
        "we saw",
        "i held",
        "we tried",
        "i placed",
        "i checked",
        "i caught",
        "i found",
        "i started",
    ]) && if plan.speaker_position.is_none() {
        has(&["where", "which position", "which spot"]) && text.ends_with('?')
    } else {
        has(&[
            "cue",
            "signal",
            "ready",
            "give me",
            "let me know",
            "when should",
            "wait for",
            "when can",
            "shall i",
        ])
    }
}
