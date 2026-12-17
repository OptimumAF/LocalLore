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
        schema:Some(json!({"type":"object","properties":{(field):{"type":"string","pattern":r"^[^?\n]{7,192}[.!]$"}},"required":[field],"additionalProperties":false})),
    }).ok()?;
    let data: Value = serde_json::from_str(&raw).ok()?;
    let line = data[field]
        .as_str()?
        .trim()
        .split_inclusive(['.', '!'])
        .next()?
        .trim();
    let lower = line.to_lowercase().replace('’', "'");
    if line.chars().count() > 138
        || line.chars().any(char::is_control)
        || line.contains(['*', '[', ']', '<', '>', '"', ':', '?'])
        || [
            "i saw you",
            "the audience ",
            "the partner",
            "her partner",
            "his partner",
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
            "i heard ",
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
    if let Some(invitation) = cue.invitation(draft) {
        // Addressing someone by name shouldn't make them sing their own
        // name back. Keep the exact address in the interpreted turn.
        let name = speaker.split_whitespace().next()?;
        let invitation = invitation
            .split_once(',')
            .filter(|(who, _)| {
                who.trim().eq_ignore_ascii_case(name) || who.trim().eq_ignore_ascii_case(speaker)
            })
            .map_or(invitation, |(_, words)| words.trim_start());
        let prompt=format!("I am performing a duet about {image}. My partner asks {}. Write the sound I make with my voice, using onomatopoeia. Just a short, rhythmic phrase, no description.",json!(invitation));
        let contribution = speak("performance", prompt, &mut generate)
            .filter(|s| !s.contains(name) && !s.to_lowercase().starts_with("i can"))
            .or_else(|| {
                speak(
                    "verse",
                    format!("Sing eight words about {image} using rhyming sounds."),
                    &mut generate,
                )
            });
        if let Some(words) = contribution {
            let line = format!("{stage} {words}").trim().to_owned();
            return Some(format!(
                "Open scene: {}",
                json!({"act":"respond","duet":true,"expressive_cue":cue.motion,"original":draft,"line":line})
            ));
        }
    }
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
            let prompt = format!(
                "Your partner says {}. Sing a line about {image}. Just the lyrics, eight words.",
                json!(draft)
            );
            return speak("lyric", prompt, &mut generate)
                .filter(|l| !previous.contains(l) && !l.starts_with("I will"))
                .or_else(|| {
                    speak(
                        "verse",
                        format!("Give me an eight word verse about {image}."),
                        &mut generate,
                    )
                })
                .map(|s| respond(&s));
        }
        CueReply::Remember => {
            let observation = format!("I saw you {}. It reminded me of {image}.", cue.motion);
            let prompt=format!("You're {speaker}. {style} Your partner made you think of {image}. Name one feeling that gives you in six words. Start with I.");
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
        CueReply::RecalledDiscussion => {
            let question = free_voice::follow(
                speaker,
                style,
                "We only talked about the performance.",
                "Ask what to do instead.",
                &mut generate,
            )?;
            return Some(respond(&format!("We only talked about it. {question}")));
        }
        CueReply::Discuss => {
            let prompt=format!("You are {speaker}. Your partner says {}. No gesture happened. Respect their choice. Suggest a different way to suggest {image} in ten words.",json!(draft));
            speak("reply", prompt, &mut generate).or_else(|| {
                free_voice::follow(
                    speaker,
                    style,
                    draft,
                    "Ask about an alternative.",
                    &mut generate,
                )
            })?
        }
        CueReply::React => {
            let task = if draft.contains('?') {
                "Answer their question with your opinion and a reason. Speak to them directly."
            } else {
                "Offer to add one specific sound of your own."
            };
            let prompt=format!("Your partner says {}. You are {speaker}. {task} Give one short spoken line about {image} in eight words.",json!(draft));
            let own_voice = |line: &String| {
                let lower = line.to_lowercase();
                !cue.motion
                    .split_whitespace()
                    .zip(cue.motion.split_whitespace().skip(1))
                    .any(|(a, b)| a == "your" && lower.contains(&format!("my {b}")))
            };
            speak("reply", prompt, &mut generate)
                .filter(own_voice)
                .or_else(|| {
                    speak(
                        "suggestion",
                        format!("Suggest a sound to go with {image}. Ten words or less."),
                        &mut generate,
                    )
                    .filter(own_voice)
                })
                .or_else(|| {
                    free_voice::follow(
                        speaker,
                        style,
                        image,
                        "Ask about a new sound to accompany the movement.",
                        &mut generate,
                    )
                })?
        }
    };
    Some(respond(format!("{stage} {part}").trim()))
}
