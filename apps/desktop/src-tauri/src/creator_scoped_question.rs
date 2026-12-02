// Answer questions about a place or a sound before classifying them as a new
// object or task. All named places come from the same speaker-facing menu.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

pub(super) fn observation_for_question<'a>(scene: &'a WayfindingScene, draft: &str) -> Option<&'a str> {
    let question = draft.trim().strip_suffix('?')?;
    let first = question.split_whitespace().next()?.to_ascii_lowercase();
    if question.contains(['.', '?', '!', ';'])
        || !matches!(first.as_str(), "what" | "which" | "how" | "can" | "could" | "do" | "does" | "would") {
        return None;
    }
    scene.observation_under_constraint.as_deref()
}

pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let question = draft.trim().strip_suffix('?')?;
    if let Some(fact) = observation_for_question(scene, draft) {
        let label = "Ask what the evidence establishes";
        // The same source and its limitation must survive interpretation and
        // speech. A question about a thing introduces no new physical detail.
        let mut lines = vec![fact.to_owned()];
        if fact.len() < 145 {
            lines.push(format!("Here's what I know. {fact}"));
        }
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 112,
            prompt: format!("You are {}. {} The visitor asks {}. Answer using the shared observation, including its limit. Choose how to say it.", scene.speaker, scene.own_persona, json!(draft)),
            schema: Some(json!({"type":"object","properties":{"reply":{"enum":lines}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let line = parsed["reply"].as_str()?;
        if !lines.iter().any(|candidate| candidate == line) {
            return None;
        }
        let text = format!("Open scene: {}", json!({"act":"respond","line":line,"original":draft}));
        return (checked(&text, label).as_deref() == Some("Scene conversation")).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate { text, label: label.into() },
                model_profile: profile.into(),
            }
        });
    }
    if question.contains(['.', '?', '!', ';', '\n']) {
        return None;
    }
    let lower = question.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |word| words.contains(&word);
    let spatial = (has("where") || has("place") && has("which"))
        && has("you")
        && ["choose", "pick", "prefer", "rather", "like"]
            .iter()
            .any(|w| has(w))
        && !has("or")
        && !has("should")
        && !has("me");
    let audible = (has("sounds") || has("sound") || has("noise") || has("noises"))
        && ["what", "which", "different", "hear"]
            .iter()
            .any(|w| has(w))
        && !["like", "idea", "plan", "proposal", "would", "if", "make"]
            .iter()
            .any(|w| has(w));
    if !spatial && !audible {
        return None;
    }
    let mut lines = Vec::new();
    if spatial {
        lines.push(format!("I'd like to stay here at {}.", scene.here));
        for (place, _) in &scene.exits {
            lines.push(format!("I'd like to try {}.", place));
        }
        lines.push("I'd like to look around before I choose a spot.".to_owned());
    } else {
        let comparison = has("different") || has("difference") || has("compared");
        for fact in
            super::opening_question::opening_sentences(scene.current_place.as_deref().unwrap_or(""))
                .chain(scene.perception_limits.iter().map(String::as_str))
        {
            let text = fact.to_lowercase();
            let heard = text.split(|c: char| !c.is_alphanumeric()).any(|w| {
                matches!(
                    w,
                    "knocks"
                        | "knocking"
                        | "claps"
                        | "clapping"
                        | "rings"
                        | "ringing"
                        | "squeaks"
                        | "rattles"
                        | "whispers"
                        | "heard"
                        | "louder"
                        | "quieter"
                        | "audible"
                )
            });
            if heard && fact.len() < 125 {
                lines.push(if comparison {
                    format!("{fact} I couldn't say how that compares.")
                } else {
                    fact.to_string()
                });
            }
        }
        lines.push(
            if comparison {
                "I don't have a comparison yet. Which sound should we listen for?"
            } else {
                "I can't pick out the sound yet. Can we listen together?"
            }
            .to_owned(),
        );
    }
    let raw=generate(Generation { role:Role::Narrator, max_tokens:100,
        prompt:format!("You are {} at {}. Your outlook: {}. The visitor asks {}. Choose what YOU want, or state what you could actually hear. A suggestion is only a preference and no one moves. If the evidence is insufficient, you can wait or ask the visitor.",scene.speaker,scene.here,scene.own_persona,json!(draft)),
        schema:Some(json!({"type":"object","properties":{"reply":{"enum":lines}},"required":["reply"],"additionalProperties":false})),
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["reply"].as_str()?;
    if !lines.iter().any(|s| s == line) {
        return None;
    }
    let mut wire = json!({"act":"respond","original":draft,"line":line});
    let (label, outcome) = if spatial {
        wire["personal_words"] = json!({"answering":null});
        ("Ask where they'd choose", "In their own words")
    } else {
        ("Ask what they heard", "Scene conversation")
    };
    let text = format!("Open scene: {wire}");
    if checked(&text, label).as_deref() != Some(outcome) {
        return None;
    }
    Some(CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            text,
            label: label.into(),
        },
        model_profile: profile.into(),
    })
}
