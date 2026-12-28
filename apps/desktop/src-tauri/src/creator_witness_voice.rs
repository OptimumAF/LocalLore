use super::*;

/// Record the decision to recount, defer, or decline separately from supplying
/// words to quote. A listener may share the speaker's exact public statement,
/// but cannot replace its subject or change it into the listener's own choice.
pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    who: &str,
    words: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.to_lowercase();
    let asks_source = [
        "did you hear",
        "hear it yourself",
        "were you there",
        "who told",
        "how do you know",
        "how did you learn",
        "tell you what",
    ]
    .iter()
    .any(|part| question.contains(part));
    if let Some(prompt) = scene.witnessed_prompt.as_deref().filter(|_| asks_source) {
        // A witness to an earlier choice may have missed a later one. The
        // question they actually heard distinguishes two identical answers.
        let replies = [
            format!("What I heard was your question, “{prompt}” {who} answered, “{words}” That's all I can speak to."),
            format!("I can speak to the exchange when you asked, “{prompt}” I'd leave the rest for {who} to say."),
        ];
        let options = replies
            .iter()
            .filter(|line| line.len() <= 320)
            .collect::<Vec<_>>();
        if !options.is_empty() {
            let raw = generate(Generation {
                role: Role::Narrator, max_tokens: 20,
                prompt: format!("As {} ({}), the visitor asks {}. Which answer would you give about the conversation you witnessed? Replies, indexed from zero: {}", scene.speaker,scene.own_persona,json!(draft),json!(options)),
                schema: Some(json!({"type":"object","properties":{"index":{"type":"integer",
                    "minimum":0,"maximum":options.len()-1}},"required":["index"],"additionalProperties":false})),
            }).ok()?;
            let parsed: Value = serde_json::from_str(&raw).ok()?;
            return options
                .get(parsed["index"].as_u64()? as usize)
                .map(|line| line.to_string());
        }
    }
    let stance = generate(Generation {
        role: Role::Director,
        prompt: format!(
            "You are {}. Your outlook: {}. {} just said: {}. The visitor asks: {}. Decide in character: report repeats precisely who said what; defer lets the original speaker give their own answer; decline declines to share. Choose what you will do.",
            scene.speaker, scene.own_persona, who, json!(words), json!(draft)
        ),
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"stance":{"enum":["report","defer","decline"]}},"required":["stance"]})),
        max_tokens: 24,
    }).ok()?;
    let stance: Value = serde_json::from_str(&stance).ok()?;
    let first = who.split_whitespace().next()?;
    let escaped = first
        .chars()
        .flat_map(|c| {
            if r"\.^$|?*+()[]{}".contains(c) {
                vec!['\\', c]
            } else {
                vec![c]
            }
        })
        .collect::<String>();
    let defer = format!(
        r"^(I'd rather let {0} speak|Let {0} (speak|explain|answer)|I'd like {0} to (speak|answer)|Please ask {0})(\.| (for|about|to|first|that) [^,.!?\n]{{2,47}}\.)$",
        escaped
    );
    let decline = format!(
        r"^(I won't (speak|choose) for {0}|I can't (speak|choose) for {0}|I'd rather not repeat {0}'s words)(\.| (because|until|without) [^,.!?\n]{{2,52}}\.)$",
        escaped
    );
    let (opening, direction, pattern) = match stance["stance"].as_str()? {
        "report" => (
            format!("{who} said, “{words}”"),
            "You have already repeated the speaker’s exact words with credit. Give one brief sentence of your own about what you are willing to do now.",
            r"^(I'll |I will |I can |I'd rather |I would |I think |My |We |Let |Please )[A-Za-z][^.!?\n]{3,85}[.!?]$",
        ),
        "defer" => (
            String::new(),
            "Give the original speaker the floor so they can explain their own choice. Speak to the visitor. Only decide for yourself.",
            defer.as_str(),
        ),
        "decline" => (
            String::new(),
            "Decline, in your own words, to put someone else's account in your mouth. State a useful reason, keeping the other person's choice open.",
            decline.as_str(),
        ),
        _ => return None,
    };
    let voice = generate(Generation {
        role: Role::Narrator,
        prompt: format!(
            "You are {} at {}. {} {} made the choice. The visitor asked {}. {} Avoid introducing unrelated events or people. Answer with one complete sentence.",
            scene.speaker, scene.here, scene.own_persona, who, json!(draft), direction
        ),
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"text":{"type":"string","pattern":pattern}},"required":["text"]})),
        max_tokens: 72,
    }).ok()?;
    let line = spoken_question::spoken_reply(&voice, draft, &scene.speaker)?;
    if same_statement(&line, words) {
        return None;
    }
    let speech = if opening.is_empty() {
        line
    } else {
        format!("{opening} {line}")
    };
    (speech.len() <= 320).then_some(speech)
}

pub(super) fn same_statement(a: &str, b: &str) -> bool {
    let words = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    words(a) == words(b)
}
