use super::{free_voice, Fallback, Generation};
use locallore::engine::ExpressiveCue;
use serde_json::json;

pub(super) fn respond(
    speaker: &str,
    style: &str,
    cue: &ExpressiveCue,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let role = if cue.recalled.is_some() {
        "You remember this earlier performance. Answer what you saw, then say what it reminded you of."
    } else {
        "Respond to what you just saw. Answer any question and suggest a creative next step, leaving the choice to the visitor."
    };
    let stage = cue.stage.as_ref().map_or("", |(s, _)| s.as_str());
    let direction=format!("{style} {stage} You saw the visitor {}. The resemblance to {} is your impression. Only you are speaking. No one else has acted.",cue.motion,cue.image);
    for ask in [
        role,
        "Address the performer as you. Describe their movement and say what it resembles to you.",
    ] {
        if let Some(text) = free_voice::draft(speaker, &direction, draft, ask, &mut generate) {
            let lower = text.to_lowercase();
            if !lower.contains(&cue.image.to_lowercase())
                || lower.contains("i didn't see")
                || lower.contains("everyone")
                || lower.contains("you must")
            {
                continue;
            }
            let line = format!("{stage} {text}").trim().to_owned();
            return Some(format!(
                "Open scene: {}",
                json!({"act":"respond","expressive_cue":cue.motion,"original":draft,"line":line})
            ));
        }
    }
    None
}
