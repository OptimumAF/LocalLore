//! Give a visiting partner the floor without making an absent person hear
//! the invitation. Resolve the same explicit address for preview and Send.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

pub(super) fn target<'a>(
    speaker: &str,
    others: impl Iterator<Item = &'a str>,
    draft: &str,
) -> Option<(&'a str, String)> {
    let (address, body) = draft.trim().split_once(',')?;
    if !speaker.eq_ignore_ascii_case(address.trim())
        && !speaker
            .split_whitespace()
            .next()?
            .eq_ignore_ascii_case(address.trim())
    {
        return None;
    }
    let mut request = body.trim().trim_end_matches(['.', '!', '?']);
    if let Some((cue, rest)) = request.split_once(['.', '!', ',']) {
        if matches!(
            cue.trim().to_ascii_lowercase().as_str(),
            "please"
                | "go ahead"
                | "you first"
                | "over to you"
                | "your turn"
                | "yes"
                | "go on"
                | "speak first"
                | "take it from here"
        ) {
            request = rest.trim();
        }
    }
    if request.contains(['.', ';', '!', '?', ':', ',', '\n', '“', '”', '‘', '"']) {
        return None;
    }
    let words = named_parties::tokens(request);
    let words = words
        .strip_prefix(&["please".to_string()])
        .unwrap_or(&words);
    let (verb, rest) = words.split_first()?;
    if verb != "ask"
        || rest.iter().any(|s| {
            matches!(
                s.as_str(),
                "after"
                    | "later"
                    | "then"
                    | "unless"
                    | "tomorrow"
                    | "secret"
                    | "privately"
                    | "private"
                    | "alone"
                    | "afterward"
                    | "first"
                    | "eventually"
                    | "when"
                    | "before"
                    | "instead"
                    | "and"
            )
        })
    {
        return None;
    }
    let mut candidates = others.filter_map(|name| {
        let names = named_parties::tokens(name);
        let topic = rest
            .strip_prefix(names.as_slice())
            .or_else(|| rest.strip_prefix(names.get(..1)?))?;
        if topic.len() < 3
            || !matches!(
                topic[0].as_str(),
                "what" | "how" | "whether" | "where" | "why" | "which" | "who" | "about"
            )
        {
            return None;
        }
        Some((name, topic.join(" ")))
    });
    let result = candidates.next()?;
    candidates.next().is_none().then_some(result)
}

pub(super) fn speak(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (listener, topic) = target(
        &scene.speaker,
        scene.present_helpers.iter().map(String::as_str),
        draft,
    )?;
    if !scene.visit_listeners.iter().any(|n| n == listener) {
        return None;
    }
    // Only the topic given on this turn. Earlier private instructions and
    // the partner's private observations aren't shared by making this request.
    let first = listener.split_whitespace().next()?;
    let schema = json!({"type":"object","properties":{"question":{"type":"string","maxLength":160}},
        "additionalProperties":false,"required":["question"]});
    for instruction in [
        "Ask them in your own words.",
        "Use the topic words, changing he or she to you.",
    ] {
        let prompt = format!("You are {}. You offered to speak first on a visit. Address {} directly. Ask one short question about {}. {} Use you. Do not answer it. No names or stage directions in the question.",scene.speaker, listener,json!(topic),instruction);
        let raw = generate(Generation {
            role: Role::Narrator,
            schema: Some(schema.clone()),
            prompt,
            max_tokens: 64,
        })
        .ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let q = parsed["question"].as_str()?.trim();
        let q = q
            .strip_prefix(first)
            .and_then(|s| s.strip_prefix(','))
            .unwrap_or(q)
            .trim();
        let Some(stem) = q.strip_suffix('?') else {
            continue;
        };
        let words = named_parties::tokens(stem);
        if stem.contains(['?', '!', '.', ':', ';', '*', '"', '“', '”'])
            || stem.chars().any(char::is_control)
            || !(4..=30).contains(&words.len())
            || !matches!(
                words[0].as_str(),
                "can"
                    | "would"
                    | "could"
                    | "what"
                    | "why"
                    | "where"
                    | "is"
                    | "which"
                    | "who"
                    | "do"
                    | "does"
                    | "how"
                    | "did"
                    | "have"
                    | "are"
            )
            || !words.iter().any(|s| s == "you" || s == "your")
            || !words.iter().any(|w| {
                w.len() >= 4
                    && !matches!(
                        w.as_str(),
                        "what"
                            | "about"
                            | "that"
                            | "your"
                            | "they"
                            | "where"
                            | "which"
                            | "whether"
                            | "with"
                            | "think"
                            | "want"
                    )
                    && topic.split_whitespace().any(|s| s == w)
            })
        {
            continue;
        }
        let line = format!(
            "{first}, {}{}",
            q.chars().next()?.to_lowercase(),
            q.get(1..)?
        );
        return Some(format!(
            "Open scene: {}",
            json!({"act":"respond","line":line,"original":draft})
        ));
    }
    None
}
