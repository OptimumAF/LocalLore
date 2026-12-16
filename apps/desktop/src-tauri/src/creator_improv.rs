//! Improv is speech. An invitation to take a line doesn't establish that
//! anyone performed a task, heard a private aside or accepted another role.
use super::*;

const OFFER: &str = "How about this line? “";
const SPACE: &str = "I'd leave the next line open. ";

fn creative_cue(draft: &str, ongoing: bool) -> bool {
    let lower = draft.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .collect();
    let has = |options: &[&str]| words.iter().any(|s| options.contains(s));
    let form = has(&[
        "song", "verse", "lyric", "lyrics", "rhyme", "poem", "lullaby", "tale", "story", "chorus",
        "fable", "joke", "couplet", "limerick", "parable", "ballad",
    ]) || lower.contains("once upon")
        || lower.contains("once there was");
    let prompt = has(&[
        "continue",
        "finish",
        "ending",
        "complete",
        "invent",
        "compose",
        "improvise",
        "sing",
        "write",
        "begin",
        "start",
        "rhyme",
        "pause",
        "add",
        "imagine",
    ]) || [
        "make up",
        "take it from",
        "your turn",
        "next line",
        "what happens",
        "pick up",
        "carry on",
        "goes like",
    ]
    .iter()
    .any(|p| lower.contains(p));
    (form && prompt)
        || (ongoing && (prompt || has(&["instead", "rewrite", "change", "again", "next"])))
}

pub(in super::super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // Only the open threads projected for *all* current listeners can supply
    // a previous line. In particular don't use private character recall here.
    let prior = scene
        .open_threads
        .iter()
        .find(|s| s.starts_with(OFFER) || s.starts_with(SPACE));
    if !creative_cue(draft, prior.is_some()) || chooses_time_passage(draft) {
        return None;
    }
    let context = format!(
        "Your role is {}. Earlier shared line if any: {}. Player's new words: {}.",
        json!(scene.speaker),
        json!(prior),
        json!(draft)
    );
    let kind = generate(Generation{role: Role::Director,
        prompt: format!("{context} Is the player making up fiction or verse together? Choose contribute if inviting YOU to improvise the next line, listen if offering an unfinished line to someone else or waiting for their turn, otherwise other. Real instructions, real objects, questions about past events, ending a job or changing the subject are other."),
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":["other","listen","contribute"]}},"required":["kind"]})),max_tokens:22
    }).ok()?;
    let choice: Value = serde_json::from_str(&kind).ok()?;
    let open = match choice["kind"].as_str()? {
        "listen" => true,
        "contribute" => false,
        _ => return None,
    };
    let task = if open {
        "Ask ONE playful open question about the unfinished fiction that gives its next teller room to invent the answer. Include a concrete detail from the story. Do not supply an ending."
    } else {
        "Invent ONE new line of the fiction or verse itself. Bring a specific image from their idea into a surprising next event. Do not comment on the writing. No preamble."
    };
    for pass in ["", " Make it fresh, vivid and short."] {
        let result = generate(Generation{role: Role::Narrator,
            prompt: format!("{context} In your voice ({}): {task}{pass} Do not speak for anyone in the room. Only the line in reply.",json!(scene.disposition)),
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":155}},"required":["reply"]})),max_tokens:75
        }).ok()?;
        let Some(line) = spoken_line(&result, draft, scene) else {
            continue;
        };
        if line.len() > 200 || open != line.ends_with('?') || line.contains(['“', '”', '"']) {
            continue;
        }
        let response = if open {
            format!("{SPACE}{line}")
        } else {
            format!("{OFFER}{line}”")
        };
        let text = format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"line":response})
        );
        return (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text);
    }
    None
}
