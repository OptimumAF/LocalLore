use super::{free_voice, Fallback, Generation, Role};
use serde_json::{json, Value};

pub(super) fn respond(
    speaker: &str,
    style: &str,
    options: &[(String, String)],
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (key, observation) = if let [only] = options {
        only
    } else {
        let prompt = format!(
            "A visitor puts on a show: {}. Choose one spontaneous audience reaction to this staging. Return its key as pick. Choices: {}",
            json!(draft), json!(options)
        );
        let keys = options.iter().map(|o| o.0.as_str()).collect::<Vec<_>>();
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 30,
            schema: Some(json!({
                "type":"object","properties":{"pick":{"type":"string","enum":keys}},
                "required":["pick"],"additionalProperties":false
            })),
        })
        .ok()?;
        let data: Value = serde_json::from_str(&raw).ok()?;
        let pick = data["pick"].as_str()?;
        options.iter().find(|o| o.0 == pick)?
    };
    let context = match key.as_str() {
        "consider" => {
            "We could let the audience decide between two directions. This is still a proposal."
                .to_owned()
        }
        "defer" => format!("This is an idea for a future performance. Nothing has happened yet. The proposal is {draft}"),
        "unknown" => format!("The visitor asks: {draft} You have no firsthand answer."),
        _ => format!("We are performing together. This already happened: {observation}"),
    };
    let prompt = match key.as_str() {
        "consider" => "Ask the visitor how to handle two conflicting votes. This is only a proposal.",
        "defer" => "Ask how the visitor wants to prepare one specific part of that idea.",
        "unknown" => "Ask the visitor what they saw.",
        "follow" | "other" => "Ask what sound or movement might bring the next moment to life.",
        "recall" => "You remember the audience's choice. Ask if we should follow that choice or surprise them.",
        _ => "One spectator has picked a direction. Ask your partner whether to follow that choice or surprise the audience.",
    };
    for direction in [
        prompt,
        "Ask your partner what they want to do next.",
        "Ask for one small suggestion.",
    ] {
        let Some(question) = free_voice::follow(speaker, style, &context, direction, &mut generate)
        else {
            continue;
        };
        if draft.to_lowercase().contains(&question.to_lowercase())
            || question
                .to_lowercase()
                .split(|c: char| !c.is_alphabetic())
                .any(|w| {
                    matches!(
                        w,
                        "left"
                            | "right"
                            | "promised"
                            | "signed"
                            | "agreed"
                            | "proved"
                            | "unanimous"
                            | "everyone"
                    )
                })
        {
            continue;
        }
        let line = format!("{observation} {question}").trim_start().to_owned();
        return Some(format!(
            "Open scene: {}",
            json!({
                "act":"respond","original":draft,"line":line,"audience_play":key
            })
        ));
    }
    None
}
