//! Advice on consulting someone later is a decision for the current
//! conversation. The proposed interviewee neither hears nor accepts a job.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?;
    if question.contains(['"', '“', '”', ':', ',']) {
        return None;
    }
    let words = named_parties::tokens(question);
    let at = words
        .iter()
        .position(|v| matches!(v.as_str(), "ask" | "consult" | "asking" | "consulting"))?;
    let lead = &words[..at];
    if !lead.iter().any(|w| {
        matches!(
            w.as_str(),
            "should" | "worth" | "better" | "suggest" | "recommend" | "rather" | "sense" | "shall"
        )
    }) || !words.iter().any(|w| {
        matches!(
            w.as_str(),
            "later" | "tomorrow" | "afterward" | "afterwards" | "eventually"
        )
    }) || words.iter().any(|w| {
        matches!(
            w.as_str(),
            "did"
                | "already"
                | "promised"
                | "heard"
                | "told"
                | "remember"
                | "said"
                | "agreed"
                | "and"
                | "instead"
                | "or"
        )
    }) {
        return None;
    }
    let recipient = words.get(at + 1)?;
    let mut matches = scene.present_helpers.iter().filter(|person| {
        person
            .split_whitespace()
            .next()
            .is_some_and(|n| n.eq_ignore_ascii_case(recipient))
    });
    let first = matches.next()?.split_whitespace().next()?;
    if matches.next().is_some() {
        return None;
    }
    let schema = json!({"type":"object","additionalProperties":false,"required":["text"],"properties":{
        "text":{"type":"string","pattern":r"^(I'd ask |I would ask |I'd wait |I'd rather |I wouldn't |I don't think |I think we should |We should |I'd suggest )[A-Za-z][^.!?\n]{5,120}\.$"}
    }});
    let prompt=format!("You are {}. {} You are advising the player, not speaking to {}. The visitor asks {}. Should they ask {} later? Give your own opinion on the timing in one sentence. Use their name. No action, agreement, predictions or invented details.",
        scene.speaker,json!(scene.own_persona),first,json!(question),first);
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        schema: Some(schema),
        max_tokens: 72,
    })
    .ok()?;
    let line = if let Some(response) = spoken_question::spoken_reply(&raw, draft, &scene.speaker)
        .filter(|line| {
            let reply = named_parties::tokens(line);
            let known = named_parties::tokens(&scene.own_persona);
            spoken_question::displayable_speech(line, &scene.own_persona)
                && reply.contains(recipient)
                && reply
                    .iter()
                    .any(|w| matches!(w.as_str(), "ask" | "asking" | "later" | "wait" | "tomorrow"))
                && !reply.iter().any(|s| {
                    matches!(
                        s.as_str(),
                        "will"
                            | "already"
                            | "agreed"
                            | "promised"
                            | "heard"
                            | "said"
                            | "saw"
                            | "wants"
                            | "knows"
                            | "asked"
                            | "told"
                            | "did"
                    )
                })
                && !reply.windows(2).any(|pair| {
                    matches!(pair[0].as_str(), "the" | "a" | "an")
                        && !words.contains(&pair[1])
                        && !known.contains(&pair[1])
                })
        }) {
        response
    } else {
        let choices = [
            format!("I'd give {first} time, then ask the question without suggesting an answer."),
            format!("I'd rather ask {first} now, while we're here."),
            format!("I'd leave it to {first} to bring it up."),
        ];
        let prompt = format!(
            "As {}, {}. Choose advice for {}. Pick one option from {}.",
            scene.speaker,
            scene.own_persona,
            json!(question),
            json!(choices)
        );
        let raw=generate(Generation{role:Role::Narrator,prompt,schema:Some(json!({"type":"object","required":["text"],"additionalProperties":false,"properties":{"text":{"enum":choices}}})),max_tokens:56}).ok()?;
        let reply: Value = serde_json::from_str(&raw).ok()?;
        let selected = reply["text"].as_str()?;
        choices.into_iter().find(|c| c == selected)?
    };
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    ))
}
