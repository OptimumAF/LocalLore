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
    let stage = cue.stage.as_ref().map_or("", |(s, _)| s.as_str());
    let memory = cue.recalled.is_some();
    let evidence = format!("I saw you {}.", cue.motion);
    let direction=format!("{style} {stage} Your observation: {evidence} It reminded you of {}. The other person is performing, you're watching.",cue.image);
    let task = if memory {
        "Give your personal impression of the performance, describing what it reminded you of. Speak directly to the performer."
    } else if draft.contains('?') {
        "Answer the visitor's question directly. Give your own practical opinion about the effect, in one or two short sentences."
    } else {
        "Offer a creative next step inspired by this sound or movement. What would you add? Leave the decision open."
    };
    let mut reaction = None;
    for instruction in [
        task,
        "Give one short suggestion for how to develop this moment. Stay in character.",
    ] {
        let Some(text) = free_voice::draft(speaker, &direction, draft, instruction, &mut generate)
        else {
            continue;
        };
        let lower = text.to_lowercase().replace('’', "'");
        if [
            "i didn't see",
            "i couldn't see",
            "everyone",
            "i was imitating",
            "i imitated",
            "i did",
            "my fingers",
            "my wrist",
            "my sleeve",
            "i tapped",
            "i've already",
            "you decided",
            "you meant",
            "you must",
            "you have to",
            "you were trying",
        ]
        .iter()
        .any(|p| lower.contains(p))
            || text.chars().count() > 158
            || lower.trim_end_matches('?') == draft.to_lowercase().trim_end_matches('?')
        {
            continue;
        }
        if memory && !lower.contains(&cue.image.to_lowercase()) {
            continue;
        }
        reaction = Some(text);
        break;
    }
    // Don't require a verbatim simile to keep the player's action. If voice
    // generation needs a tighter prompt, ask for a new response to the fact.
    let voice = if let Some(answer) = reaction {
        if memory {
            format!("{evidence} {answer}")
        } else {
            answer
        }
    } else {
        let question = free_voice::follow(
            speaker,
            style,
            &direction,
            "Ask how to develop the moment, without attributing actions to yourself.",
            &mut generate,
        )?;
        if memory {
            format!("{evidence} It reminded me of {}. {question}", cue.image)
        } else {
            question
        }
    };
    let line = format!("{stage} {voice}").trim().to_owned();
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","expressive_cue":cue.motion,"original":draft,"line":line})
    ))
}
