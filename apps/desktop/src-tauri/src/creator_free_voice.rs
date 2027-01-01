//! Free narration is presentation only. The caller checks the meaning
//! against the current receipt and can repair a rejected line.
use super::{Fallback, Generation, Role};
use serde_json::{json, Value};

pub(super) fn draft(
    speaker: &str,
    direction: &str,
    words: &str,
    task: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!(
        "Speak as {speaker} to one visitor. {direction} The visitor says {}. {task} Give a brief, natural spoken reply, no stage directions, labels or quotes. Speak only for yourself. Return JSON with text.",
        json!(words)
    );
    spoken_reply(speaker, words, prompt, generate)
}

/// The goal has already been checked and saved. Respond to the whole
/// utterance so the voice can hear the qualification, not just the short
/// phrase stored as the next objective.
pub(super) fn priority(
    speaker: &str,
    style: &str,
    words: &str,
    repair: bool,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let instruction = if repair {
        "Respect the person whose decision it is. What small thing can you offer to make that possible now? Use one short sentence in your own words. No new objects. No promises."
    } else {
        "Suggest a specific way to help them without deciding for them. Respond to the meaning of their words, including idioms. Speak one short sentence."
    };
    let prompt = format!(
        "You are {speaker}. {style}\nThe visitor tells you: {} {instruction}",
        json!(words)
    );
    spoken_reply(speaker, words, prompt, generate)
}

pub(super) fn spoken_reply(
    speaker: &str,
    words: &str,
    prompt: String,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 100,
        schema: Some(json!({
            "type":"object", "properties":{"text":{"type":"string","maxLength":204}},
            "required":["text"],"additionalProperties":false
        })),
    })
    .ok()?;
    let output: Value = serde_json::from_str(&raw).ok()?;
    let line = output["text"].as_str()?.trim();
    let lower = line.to_lowercase().replace('’', "'");
    let name = speaker.split_whitespace().next()?.to_lowercase();
    if !(8..=204).contains(&line.chars().count())
        || !line.ends_with(['.', '?', '!'])
        || line.chars().any(char::is_control)
        || line.contains(['*', '[', ']', '<', '>', '`', ':', '"'])
        || lower.starts_with(&format!("{name},"))
        || lower == words.trim().to_lowercase()
        || [
            "i promise",
            "we agreed",
            "i signed",
            "i'll tell",
            "we proved",
            "you decided",
            "we learned",
            "i gave",
            "i handed",
            "i took",
            "you must",
            "you need to",
        ]
        .iter()
        .any(|term| lower.contains(term))
    {
        return None;
    }
    Some(line.into())
}

pub(super) fn question(text: &str) -> bool {
    text.ends_with('?')
        && text.matches('?').count() == 1
        && !text[..text.len() - 1].contains(['.', '!'])
}

/// Generate the open part separately when a tiny model tends to distort
/// the observed movement. Only the shape of the field is fixed.
pub(super) fn follow(
    speaker: &str,
    style: &str,
    fact: &str,
    direction: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!(
        "You are {speaker}. {style}\nThe visitor is speaking to you. Context: {}. {direction} Ask the visitor one short question in your own voice. Don't narrate or invent an outcome.",
        json!(fact)
    );
    single_question(prompt, generate)
}

pub(super) fn single_question(
    prompt: String,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let raw=generate(Generation{
        role:Role::Narrator,prompt,max_tokens:72,
        schema:Some(json!({"type":"object","properties":{"question":{"type":"string","pattern":r"^[^.!?\n]{7,118}[?]$"}},"required":["question"],"additionalProperties":false})),
    }).ok()?;
    let data: Value = serde_json::from_str(&raw).ok()?;
    let line = data["question"].as_str()?.trim();
    let lower = line.to_lowercase().replace('’', "'");
    if !question(line)
        || line.contains(['*', '[', ']', '<', '>', ':', '"'])
        || line.chars().any(char::is_control)
        || [
            "i heard",
            "you heard",
            "i'll",
            "i will",
            "i did",
            "i saw",
            "i've",
            "we've",
            "you already",
            "we agreed",
            "promised",
            "you saw",
            "they saw",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return None;
    }
    Some(line.to_owned())
}

/// A request for a witness account need not turn the movement into a cue.
/// Let the model speak, then compare its *whole* description to the saved
/// observation. Reuse the engine's inflection for "you held" / "I saw you
/// hold". Never accept a normalized prefix with a new action on the end.
pub(super) fn firsthand(
    speaker: &str,
    player: &str,
    motion: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    use locallore::engine::Engine;

    // Completed roles can store a display sentence. Personal actions
    // store a clause. Normalize for comparison only, keeping the receipt.
    let clause = motion.trim_end_matches('.').to_lowercase();
    let motion = clause.as_str();
    let prompt = format!(
        "Your friend asks “{player}” Answer as witness. Your observation: {motion}. Give a concise answer in second person using the same words."
    );
    let retry = format!("You were watching. Describe this exact movement to the person who made it: {motion}. Speak in the first person, starting with I saw you. Only the movement, one sentence.");
    let direct = format!("A visitor asks {player} Answer with only what you saw them do: {motion}. Use the words of the observation and make it a short first-person reply to the visitor.");
    let observed = motion.strip_prefix("you ")?;
    let address = format!("A visitor says: {}. You watched this. In one brief sentence tell the visitor what you saw them do. Use I saw you. Keep the exact movement and nothing else.", json!(format!("I {observed}.")));
    [prompt, retry, direct, address]
        .into_iter()
        .find_map(|request| {
            let line = spoken_reply(speaker, player, request, generate)?;
            let lower = line.strip_suffix(['.', '!'])?.to_lowercase();
            let (prefix, action) = lower.split_once("you ")?;
            if !prefix
                .split_whitespace()
                .all(|w| matches!(w, "i" | "saw" | "noticed" | "remember" | "that" | "watched"))
            {
                return None;
            }
            if action != observed {
                let (base, rest) = observed.split_once(' ')?;
                let (verb, reported) = action.split_once(' ')?;
                if rest != reported || !verb.chars().all(char::is_alphabetic) {
                    return None;
                }
                // The receipt can be a base verb even for an action in the
                // past. Compare inflections only after the whole object/count
                // has matched. No word outside the observed clause may change.
                let regular_past = |past: &str, present: &str| {
                    past.strip_suffix("ed").is_some_and(|stem| {
                        let doubled = present.chars().last().is_some_and(|c| {
                            c.is_ascii_alphabetic() && stem.strip_suffix(c) == Some(present)
                        });
                        stem == present
                            || stem == present.strip_suffix('e').unwrap_or(present)
                            || doubled
                    })
                };
                // Perception takes a bare verb: “I saw you move” and “you
                // moved” can describe exactly the same saved movement.
                if regular_past(verb, base)
                    || (matches!(prefix, "i saw " | "i watched " | "i noticed ")
                        && regular_past(base, verb))
                {
                    return Some(line);
                }
                let replay = format!("I {}", action.replace("your ", "my "));
                let normalized = Engine::visible_player_action(&replay)
                    .or_else(|| Engine::proposed_player_pose(&replay))?;
                if normalized != motion {
                    return None;
                }
            }
            Some(line)
        })
}

/// The player has ruled out help while they do their part. They can
/// decide when (or whether) to invite the speaker in again.
pub(super) fn respect_boundary(
    scene: &locallore::host::creator_voice::WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let lower = draft.to_lowercase().replace('’', "'");
    let (lead, activity) = lower.trim_end_matches('.').split_once(" while i ")?;
    if !lead.starts_with("i don't want you to ") && !lead.starts_with("i do not want you to ")
        || activity.is_empty()
        || lower
            .trim_end_matches('.')
            .contains(['.', '?', ';', '!', '\n'])
    {
        return None;
    }
    let prompt = format!("I'm going to {activity} alone. Ask me what sign I could give when I'm ready. Use you for me.");
    let raw = generate(Generation {
        role: Role::Narrator, prompt, max_tokens: 72,
        schema: Some(json!({"type":"object","properties":{"question":{"type":"string","pattern":r"^[^.!?\n]{7,118}[?]$"}},"required":["question"],"additionalProperties":false})),
    }).ok()?;
    let response: Value = serde_json::from_str(&raw).ok()?;
    let line = response["question"].as_str()?.trim();
    let words = super::named_parties::tokens(line);
    (question(line)
        && words.iter().any(|w| w == "you")
        && !line.chars().any(char::is_control)
        && scene.unsupported_object(draft, line).is_none())
    .then(|| line.into())
}

pub(super) fn ask_which(
    speaker: &str,
    topic: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!("You are {speaker}. I just mentioned a {topic}. Ask me to clarify which {topic} I mean. Use you for me and include the word {topic}. No other person is here.");
    let line = single_question(prompt, generate)?;
    let words = super::named_parties::tokens(&line);
    (words.iter().any(|w| w == topic)
        && words.iter().any(|w| w == "you")
        && !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "saw" | "says" | "told" | "decided" | "heard" | "gave" | "agreed"
            )
        }))
    .then_some(line)
}

// A speaker's agenda can suggest future business, but must not turn a
// question about a witnessed movement into an invented shared past.
pub(super) fn about_motion(question: &str, motion: &str) -> bool {
    let evidence = super::named_parties::tokens(motion);
    let terms = super::named_parties::tokens(question);
    // Keep the observed predicate with its original actor. The helper
    // can ask how to respond, without claiming to have made the signal.
    if evidence.windows(2).any(|p| {
        p[0] == "you"
            && terms
                .windows(2)
                .any(|w| matches!(w[0].as_str(), "i" | "to") && w[1] == p[1])
    }) {
        return false;
    }
    terms.iter().any(|w| {
        matches!(w.as_str(), "gesture" | "signal" | "movement")
            || w.len() > 3
                && !matches!(w.as_str(), "that" | "with" | "your" | "what" | "when")
                && evidence.contains(w)
    }) || terms.windows(2).any(|w| {
        matches!(w[0].as_str(), "see" | "notice" | "spot") && matches!(w[1].as_str(), "it" | "that")
    })
}

pub(super) fn gesture(
    speaker: &str,
    style: &str,
    player: &str,
    motion: &str,
    recall: bool,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let context =
        format!("You witnessed your partner's gesture. Your account: I saw that {motion}.");
    let question = follow(
        speaker,
        style,
        &context,
        if recall {
            "Ask them directly how they would like you to react next time they signal. Address them as you. Leave the meaning up to them."
        } else {
            "Ask your partner directly what their gesture means to them or when it would help. Call it a gesture or signal."
        },
        generate,
    )?;
    let lower = question.to_lowercase();
    if [
        "the visitor",
        "your partner",
        "my gesture",
        "my signal",
        "i made",
        "i pressed",
        "i raised",
        "i moved",
        "i fanned",
        "how fast",
        "why did you",
        "what did you see",
        "when did you",
        "my hand",
        "my finger",
        "my palm",
        "did you notice",
        "did you know",
        "you meant to",
    ]
    .iter()
    .any(|w| lower.contains(w))
        || super::spoken_question::echoes_player(player, &question)
        || recall && !about_motion(&question, motion)
    {
        return None;
    }
    // Glue only the literal evidence to the reply. No inference about the
    // gesture can be added to the witnessed fact.
    Some(format!("I saw that {motion}. {question}"))
}

fn explanation(text: &str) -> Option<&str> {
    let clause = text.split(['.', '!', '?']).next()?.trim();
    let lower = clause.to_lowercase();
    ((12..=155).contains(&clause.len())
        && !clause.contains(['“', '”', '"', '\n', ':'])
        && [
            "it means ",
            "that means ",
            "this means ",
            "i meant ",
            "the signal means ",
            "the gesture means ",
            "by that i mean ",
        ]
        .iter()
        .any(|p| lower.starts_with(p)))
    .then_some(clause)
}

pub(super) fn recent_explanation(
    scene: &locallore::host::creator_voice::WayfindingScene,
) -> Option<&str> {
    for speech in scene
        .shared_cue_context
        .iter()
        .take(scene.after_demonstration)
    {
        if let Some(clause) = explanation(speech) {
            return Some(clause);
        }
        let lower = speech.to_lowercase();
        if [
            "forget that",
            "drop the signal",
            "new signal",
            "changed my mind",
            "no longer",
            "instead of",
            "doesn't mean",
            "doesn’t mean",
        ]
        .iter()
        .any(|w| lower.contains(w))
        {
            break;
        }
    }
    None
}

/// The explanation belongs to the player. A witness may quote it without
/// treating the player's interpretation as a fact about a third party.
pub(super) fn meaning(
    scene: &locallore::host::creator_voice::WayfindingScene,
    player: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let has_motion = scene.last_shared_movement.is_some() || recent_explanation(scene).is_some();
    let line = if has_motion && explanation(player).is_some() {
        let (_, part) = player.split_once(['.', '!'])?;
        if player.matches('?').count() != 1 {
            return None;
        }
        let question = super::opening_question::question_for_speaker(&scene.speaker, part.trim())?;
        if !question
            .to_lowercase()
            .split_whitespace()
            .any(|w| matches!(w, "can" | "could" | "would" | "should" | "shall"))
        {
            return None;
        }
        let response=draft(&scene.speaker, &scene.own_persona, player,
            "They just explained their gesture and asked you a question. Answer the question directly. Offer your view or a condition in one sentence. Leave the decision to them. No action has happened.", generate)?;
        let lower = response.to_lowercase();
        if scene.unsupported_object(player, &response).is_some()
            || super::spoken_question::echoes_player(player, &response)
            || [
                "i'll ", "we'll ", "i will ", "we will ", "i saw ", "i heard ", "we did ",
            ]
            .iter()
            .any(|k| lower.contains(k))
        {
            return None;
        }
        response
    } else {
        let q =
            super::opening_question::question_for_speaker(&scene.speaker, player)?.to_lowercase();
        let words: Vec<_> = q.split_whitespace().collect();
        let explicit = words
            .iter()
            .any(|w| matches!(*w, "signal" | "gesture" | "motion" | "movement"));
        if !q.starts_with("what ")
            || !words.contains(&"i")
            || !words
                .iter()
                .any(|w| matches!(*w, "mean" | "meant" | "signify" | "stand"))
            || !(explicit
                || has_motion && words.iter().any(|w| matches!(*w, "cue" | "it" | "that")))
            || words.iter().any(|w| {
                matches!(
                    *w,
                    "would" | "could" | "should" | "if" | "and" | "or" | "now" | "else"
                )
            })
        {
            return None;
        }
        // Stop at a change of audience. A witness of a gesture might
        // have missed the later private explanation.
        let prior = recent_explanation(scene);
        let (fact,task)=match prior {
            Some(clause)=>(clause,"Ask them directly how you could help with that next time. Leave other people's wishes open."),
            None=>("Your partner used a signal and asks you about its meaning. You are unsure.","Ask your partner what they meant by it. Speak to them as you. No third person."),
        };
        let ask = follow(
            &scene.speaker,
            if prior.is_some() {
                &scene.disposition
            } else {
                ""
            },
            fact,
            task,
            generate,
        )?;
        if scene.unsupported_object(fact, &ask).is_some()
            || super::spoken_question::echoes_player(player, &ask)
        {
            return None;
        }
        match prior {
            Some(clause) => format!("You told me, “{clause}.” {ask}"),
            None => ask,
        }
    };
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":player})
    );
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text)
}

/// An opinion of the visitor isn't evidence of a past deed. Keep the
/// question separate from asking to do a job or take an object.
pub(super) fn personal_opinion(speaker: &str, draft: &str) -> bool {
    if !question(draft) || draft.contains([';', '\n', '"', '“']) {
        return false;
    }
    let name = super::wayfinding::tokens(speaker);
    let input = super::wayfinding::tokens(draft);
    let addressed = input
        .strip_prefix(name.as_slice())
        .or_else(|| {
            name.first()
                .and_then(|first| input.strip_prefix(std::slice::from_ref(first)))
        })
        .unwrap_or(&input);
    let words = addressed.iter().map(String::as_str).collect::<Vec<_>>();
    let Some((start, rest)) = words.split_first_chunk::<2>() else {
        return false;
    };
    // Strip time and degree qualifiers, never a second job or action.
    let mut predicate = rest
        .iter()
        .copied()
        .filter(|w| !matches!(*w, "still" | "really" | "now" | "yet" | "anymore"));
    let personal = match start {
        ["do" | "can" | "could", "you"] => {
            matches!(predicate.next(), Some("trust" | "believe")) && predicate.next() == Some("me")
        }
        ["are", "we"] => predicate.next() == Some("okay"),
        _ => false,
    };
    personal
        && matches!(
            predicate.collect::<Vec<_>>().as_slice(),
            [] | ["with" | "after", "that" | "this" | "it"]
        )
}

pub(super) fn impression(
    speaker: &str,
    style: &str,
    words: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = json!(words);
    // No event is being recalled. Give the model the speaker's own
    // perspective without disclosing a bargain from another audience.
    let direct = format!(
        "You are {speaker}. {style}\nVisitor: {question}\nAnswer this visitor face to face in your own voice. Talk about what matters to you when deciding. Use \"you\" for the visitor. No past events or promises. Only your brief answer in JSON with text."
    );
    let retry = format!(
        "Speak as {speaker}. {style}\nThe visitor asks you: {question} Give a personal answer about how you feel toward the visitor right now. Use I and you. You can be unsure. Say what you need from them, but do not make a promise or describe past events. A single short sentence, JSON text."
    );
    [direct, retry].into_iter().find_map(|prompt| {
        let line = spoken_reply(speaker, words, prompt, generate)?;
        let lower = line.to_lowercase().replace('’', "'");
        (![
            "you can ",
            "you may ",
            "you kept",
            "you shared",
            "you told",
            "we've ",
            "i'll ",
            "i will ",
        ]
        .iter()
        .any(|claim| lower.contains(claim)))
        .then_some(line)
    })
}
