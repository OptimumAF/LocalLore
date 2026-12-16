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
                "if" | "without"
                    | "after"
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
    // Give the model the topic in direct address. Naming the addressee
    // in both the prompt and its subject can turn a simple question into
    // "what do you think you think" or a question about someone else.
    let mut direct: Vec<_> = topic.split_whitespace().collect();
    if matches!(direct.get(1), Some(&("he" | "she" | "they"))) {
        direct[1] = "you";
        if let Some(verb) = direct.get_mut(2) {
            *verb = match *verb {
                "thinks" => "think",
                "wants" => "want",
                "knows" => "know",
                "sees" => "see",
                "prefers" => "prefer",
                "is" => "are",
                "has" => "have",
                other => other,
            };
        }
    }
    let subject = direct.join(" ");
    let collective = direct.contains(&"we");
    let schema = json!({"type":"object","properties":{"question":{"type":"string","maxLength":160}},
        "additionalProperties":false,"required":["question"]});
    for instruction in [
        "Ask them in your own words.",
        "Use the topic words, changing he or she to you.",
    ] {
        let prompt = format!(
            "You are {}. You offered to speak first on a visit. Ask the person beside you one short, natural question. The player wants you to find out {}. {} Keep the same words including we should or should we for a joint decision. Otherwise address the listener as you. No names, answers or stage directions.",
            scene.speaker,
            json!(subject),
            instruction
        );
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
            || words.iter().any(|w| w.eq_ignore_ascii_case(first))
            || words
                .iter()
                .filter(|w| matches!(w.as_str(), "think" | "thinks"))
                .count()
                > 1
            || (collective
                && !(words.iter().any(|s| s == "we" || s == "us")
                    && (!direct.contains(&"should")
                        || words.iter().any(|w| w == "should" || w == "could"))))
            || (!collective && !words.iter().any(|s| s == "you" || s == "your"))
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

/// "What do you think?" continues the companion's actual question, but
/// never imports it into a new audience or changes the player's wording.
pub(super) fn respond(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = scene.question_for_me.as_deref()?;
    let prompt = draft.trim();
    let body = prompt
        .split_once(',')
        .and_then(|(name, rest)| {
            let first = scene.speaker.split_whitespace().next()?;
            (name.eq_ignore_ascii_case(first) || name.eq_ignore_ascii_case(&scene.speaker))
                .then_some(rest.trim())
        })
        .unwrap_or(prompt);
    let terms = named_parties::tokens(body);
    if !body.ends_with('?')
        || terms.is_empty()
        || terms.len() > 9
        || !terms.iter().all(|w| {
            matches!(
                w.as_str(),
                "and"
                    | "so"
                    | "well"
                    | "your"
                    | "you"
                    | "yours"
                    | "do"
                    | "would"
                    | "what"
                    | "which"
                    | "of"
                    | "that"
                    | "this"
                    | "about"
                    | "for"
                    | "us"
                    | "then"
                    | "it"
                    | "make"
                    | "think"
                    | "say"
                    | "choose"
                    | "prefer"
                    | "answer"
                    | "thoughts"
                    | "take"
                    | "opinion"
                    | "how"
                    | "feel"
                    | "decide"
                    | "me"
                    | "agree"
                    | "pick"
                    | "one"
            )
        })
    {
        return None;
    }
    let subject = named_parties::tokens(question);
    let anchor = |w: &str| {
        w.len() >= 4
            && !matches!(
                w,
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
                    | "wants"
                    | "have"
                    | "would"
                    | "could"
                    | "should"
                    | "when"
                    | "from"
                    | "does"
                    | "will"
                    | "them"
                    | "this"
                    | "here"
                    | "there"
            )
    };
    if !subject.iter().any(|s| anchor(s)) {
        return None;
    }
    let schema = json!({"type":"object","additionalProperties":false,"required":["reply"],"properties":{
        "reply":{"type":"string","maxLength":180}}});
    let facts = format!(
        "{} {}",
        scene.own_persona,
        scene.current_place.as_deref().unwrap_or_default()
    );
    let known = named_parties::tokens(&facts);
    for guide in [
        "Speak from your point of view with a practical suggestion.",
        "Suggest one step or say what you'd need to ask first.",
    ] {
        let prompt = format!(
            "You are {}. Background: {}. This is the exact question you need to answer: {} The visitor says {}. Answer the earlier question directly in character. {} Use a specific word from that question. One short sentence of dialogue. Do not claim to know another's wishes or add objects or actions to the scene.",
            scene.speaker,
            json!(facts),
            json!(question),
            json!(draft),
            guide
        );
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(schema.clone()),
            max_tokens: 80,
        })
        .ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let line = parsed["reply"].as_str()?.trim();
        let words = named_parties::tokens(line);
        if !spoken_question::displayable_speech(line, &scene.own_persona)
            || line.contains(['*', '"', ':', '\n', '“', '”'])
            || !(4..=35).contains(&words.len())
            || !words.iter().any(|s| anchor(s) && subject.contains(s))
            || words.iter().any(|s| {
                matches!(
                    s.as_str(),
                    "saw"
                        | "did"
                        | "already"
                        | "decided"
                        | "promised"
                        | "told"
                        | "agreed"
                        | "watched"
                        | "chose"
                        | "gave"
                        | "heard"
                )
            })
            || words.windows(2).any(|pair| {
                matches!(
                    pair[0].as_str(),
                    "the" | "a" | "an" | "this" | "that" | "other"
                ) && anchor(&pair[1])
                    && !subject.contains(&pair[1])
                    && !known.contains(&pair[1])
            })
            || line.eq_ignore_ascii_case(question)
        {
            continue;
        }
        return Some(format!(
            "Open scene: {}",
            json!({"act":"respond","line":line,"original":draft})
        ));
    }
    None
}
