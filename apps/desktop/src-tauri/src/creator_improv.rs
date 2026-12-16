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

fn quoted_line(s: &str) -> Option<&str> {
    [('“', '”'), ('‘', '’'), ('"', '"')]
        .into_iter()
        .find_map(|(left, right)| {
            let (_, tail) = s.split_once(left)?;
            let (line, _) = tail.split_once(right)?;
            (line.split_whitespace().count() >= 3).then_some(line.trim())
        })
}

pub(in super::super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prior = scene.shared_improv.as_ref();
    if !creative_cue(draft, prior.is_some()) || chooses_time_passage(draft) {
        return None;
    }
    let lower = draft.to_lowercase();
    let excerpt = quoted_line(draft);
    let context = format!(
        "You are {}. Earlier shared verse or tale: {}. Player: {}.",
        json!(scene.speaker),
        json!(prior),
        json!(draft)
    );
    // A deliberate pause for another teller is not an invitation to speak
    // for them. Isolate the quoted fiction from surrounding stage directions.
    let yielding = [
        "pause for ",
        "leave room for ",
        "wait for ",
        "leave a gap",
        "leave the ending open",
    ]
    .iter()
    .any(|p| lower.contains(p));
    let cue = [
        "next line",
        "your line",
        "carry on",
        "pick up where",
        "your turn",
        "add a line",
        "make up",
        "what happens next",
    ]
    .iter()
    .any(|p| lower.contains(p));
    let open = if yielding && excerpt.is_some() {
        true
    } else if cue && (excerpt.is_some() || prior.is_some()) {
        false
    } else {
        let schema = json!({"type":"object","additionalProperties":false,
            "properties":{"kind":{"enum":["other","listen","contribute"]}},"required":["kind"]});
        let kind = generate(Generation {
            role: Role::Director,
            prompt: format!("{context} Is the player making up fiction or verse together? Choose contribute if inviting YOU to improvise the next line, listen if offering an unfinished line to someone else or waiting for their turn, otherwise other. Real instructions, real objects, questions about past events, ending a job or changing the subject are other."),
            schema: Some(schema), max_tokens: 22
        }).ok()?;
        let choice: Value = serde_json::from_str(&kind).ok()?;
        match choice["kind"].as_str()? {
            "listen" => true,
            "contribute" => false,
            _ => return None,
        }
    };
    let task = if open {
        "Ask ONE playful question about the fictional character's next choice. Use a concrete image from this line and leave the ending open. End with ?"
    } else {
        "Invent ONE new line of the fiction or verse itself. Bring a specific image from their idea into a surprising next event. No preamble."
    };
    let subject = excerpt.or_else(|| prior.and_then(|(first, _)| quoted_line(first)));
    let prompt = if let Some(seed) = subject.filter(|_| open) {
        format!("An unfinished tale: {}. {task}", json!(seed))
    } else {
        format!("{context} {task} Do not write stage directions or speak for anyone in the room.")
    };
    let schema = json!({"type":"object","additionalProperties":false,
        "properties":{"reply":{"type":"string","maxLength":155}},"required":["reply"]});
    for pass in ["", " Make it fresh, vivid and short."] {
        let result = generate(Generation {
            role: Role::Narrator,
            prompt: format!("{prompt}{pass} Write only the line in reply."),
            schema: Some(schema.clone()),
            max_tokens: 75,
        })
        .ok()?;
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
