//! The witness owns the opinion and any improvised verse. Never ask
//! generation to reconstruct a witnessed action or an earlier quotation.
use super::{free_voice, Fallback, Generation, Role};
use locallore::engine::{CueReply, ExpressiveCue};
use serde_json::{json, Value};

fn speak(
    field: &str,
    prompt: String,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let raw=generate(Generation{
        role: Role::Narrator,prompt,max_tokens:84,
        schema:Some(json!({"type":"object","properties":{(field):{"type":"string","pattern":r"^[^?\n]{7,128}[.!]$"}},"required":[field],"additionalProperties":false})),
    }).ok()?;
    let data: Value = serde_json::from_str(&raw).ok()?;
    let line = data[field].as_str()?.trim();
    let lower = line.to_lowercase().replace('’', "'");
    if line.chars().any(char::is_control)
        || line.contains(['*', '[', ']', '<', '>', '"', ':', '?'])
        || [
            "i saw you",
            "i see you",
            "you decided",
            "you must",
            "your turn",
            "the performer",
            "the visitor",
            "my fingers",
            "my wrist",
            "my sleeve",
            "i tapped",
            "you have to",
            "i remember you",
            "you meant",
            "you wanted",
            "i heard you",
            "we agreed",
            "we proved",
            "you were trying",
            "i didn't see",
            "i couldn't see",
        ]
        .iter()
        .any(|w| lower.contains(w))
    {
        return None;
    }
    Some(line.into())
}

pub(super) fn respond(
    speaker: &str,
    style: &str,
    cue: &ExpressiveCue,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let respond = |line: &str| {
        format!(
            "Open scene: {}",
            json!({"act":"respond","expressive_cue":cue.motion,"original":draft,"line":line})
        )
    };
    let stage = cue.stage.as_ref().map_or("", |(s, _)| s.as_str());
    let image = &cue.image;
    let part = match &cue.reply {
        CueReply::Quote(prior) => {
            let after = free_voice::follow(
                speaker,
                style,
                prior,
                "Ask whether they'd like to add a sound or change the rhythm.",
                &mut generate,
            )?;
            return Some(respond(&format!("I said, “{prior}” {after}")));
        }
        CueReply::Improvise(previous) => {
            let prompt=format!("Write one original lyric about {image} for a duet. You are {speaker}. {style} Your partner says: {}. Earlier: {}. Perform now with a vivid short rhyme about {image}. Only the lyric.",json!(draft),json!(previous));
            return speak("lyric", prompt, &mut generate)
                .filter(|l| !previous.contains(l) && !l.starts_with("I will"))
                .or_else(|| {
                    speak(
                        "verse",
                        format!("Write a short poem about {image} as {speaker}. One line."),
                        &mut generate,
                    )
                })
                .map(|s| respond(&s));
        }
        CueReply::Remember => {
            let observation = format!("I saw you {}. It reminded me of {image}.", cue.motion);
            let prompt=format!("You're {speaker}. {style} Your partner made you think of {image}. Tell them how that image makes you feel. A brief, personal reaction only.");
            if let Some(feeling) = speak("feeling", prompt, &mut generate) {
                return Some(respond(&format!("{observation} {feeling}")));
            }
            let question = free_voice::follow(
                speaker,
                style,
                image,
                "Ask about adding another sound.",
                &mut generate,
            )?;
            return Some(respond(&format!("{observation} {question}")));
        }
        CueReply::React => {
            let task = if draft.contains('?') {
                "Answer their question with your opinion and a reason. Speak to them directly."
            } else {
                "Suggest one imaginative addition to the performance in your own voice."
            };
            let prompt=format!("You are {speaker}. {style} {stage} Your partner performs this gesture: {}. It evokes {image}. They say: {}. {task} One short sentence.",cue.motion,json!(draft));
            speak("reply",prompt,&mut generate).or_else(||speak("suggestion",format!("You are {speaker}. What could we add to a performance about {image}? Suggest a concrete next step."),&mut generate))?
        }
    };
    Some(respond(format!("{stage} {part}").trim()))
}
