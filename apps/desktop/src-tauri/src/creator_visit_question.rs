//! Give a visiting partner the floor without making an absent person hear
//! the invitation. Resolve the same explicit address for preview and Send.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

pub(super) fn target<'a>(
    speaker: &str,
    others: impl Iterator<Item = &'a str>,
    draft: &str,
) -> Option<(&'a str, String)> {
    let name = |s: &str| {
        speaker.eq_ignore_ascii_case(s.trim())
            || speaker
                .split_whitespace()
                .next()
                .is_some_and(|n| n.eq_ignore_ascii_case(s.trim()))
    };
    // Both sides of the comma can carry the address. Allow only a
    // handover of the floor before the name, never arbitrary private prose.
    let body = match draft.trim().split_once(',') {
        Some((address, rest)) if name(address) => rest,
        Some((cue, rest))
            if matches!(
                cue.trim().to_lowercase().as_str(),
                "go ahead"
                    | "over to you"
                    | "your turn"
                    | "go on"
                    | "you first"
                    | "you go first"
                    | "yes"
                    | "please"
            ) =>
        {
            let (address, question) = rest.split_once(['.', '!', ','])?;
            if !name(address) {
                return None;
            }
            question
        }
        // With no vocative, parse the entire request against the same
        // modal and imperative grammar used after a name. Only a direct
        // request for a unique, present listener can pass below.
        None if !draft
            .trim()
            .trim_end_matches(['.', '!', '?'])
            .contains(['.', ';', '!', '?', '\n']) =>
        {
            draft
        }
        _ => return None,
    };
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
    let words = match words.as_slice() {
        [go, ahead, and, tail @ ..] if go == "go" && ahead == "ahead" && and == "and" => tail,
        [modal, you, tail @ ..]
            if matches!(modal.as_str(), "can" | "will" | "could" | "would") && you == "you" =>
        {
            tail
        }
        other => other,
    };
    let words = words.strip_prefix(&["please".to_string()]).unwrap_or(words);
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
                    | "confidentially"
                    | "confidential"
                    | "confidence"
                    | "once"
                    | "apart"
                    | "separately"
                    | "between"
                    | "quietly"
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

// The fronted noun belongs to the listener's choice. Keep it (and
// the purpose after it) when turning a reported question into direct speech.
fn preference(topic: &str) -> Option<String> {
    let words: Vec<_> = topic.split_whitespace().collect();
    if !matches!(
        words.first()?,
        &"which" | &"where" | &"what" | &"how" | &"who"
    ) {
        return None;
    }
    let index = words
        .iter()
        .position(|w| matches!(*w, "she" | "he" | "they"))?;
    let (subject, tail) = words.split_at(index);
    if subject.len() > 5 || subject.contains(&"you") {
        return None;
    }
    let (modal, verb, rest) = match tail {
        [_, "wants" | "want", rest @ ..] => ("do", "want", rest),
        [_, "prefers" | "prefer", rest @ ..] => ("do", "prefer", rest),
        [_, "would" | "d", "like", rest @ ..] => ("would", "like", rest),
        [_, "would" | "d", "rather", rest @ ..] => ("would", "rather", rest),
        _ => return None,
    };
    let mut question = format!("{} {modal} you {verb}", subject.join(" "));
    for &word in rest {
        question.push(' ');
        question.push_str(match word {
            "her" | "his" | "their" => "your",
            "i" | "my" | "she" | "he" | "they" | "you" | "me" | "him" | "them" => return None,
            other => other,
        });
    }
    Some(question)
}

// A request to hold off stays with the selected audience. In particular,
// never add the person the visitor was asked *not* to approach.
pub(super) fn pause(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let normalized = draft
        .trim()
        .trim_end_matches(['.', '!'])
        .to_lowercase()
        .replace('’', "'");
    let first = scene.speaker.split_whitespace().next()?;
    let body = match normalized.split_once(',') {
        Some((name, body))
            if name.eq_ignore_ascii_case(first) || name.eq_ignore_ascii_case(&scene.speaker) =>
        {
            body.trim()
        }
        Some(_) => return None,
        None => normalized.as_str(),
    };
    let body = body.strip_prefix("please ").unwrap_or(body);
    let held = [
        "don't ask ",
        "do not ask ",
        "hold off on asking ",
        "wait before asking ",
    ]
    .iter()
    .find_map(|lead| body.strip_prefix(lead))?;
    let (person, _) = target(
        &scene.speaker,
        scene.present_helpers.iter().map(String::as_str),
        &format!("{first}, ask {held}"),
    )?;
    let name = person.split_whitespace().next()?;
    let options = [
        format!("All right. I'll leave the question for {name} alone."),
        format!("I'll hold off. Would you like to take the lead with {name}?"),
    ];
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt:format!("You're {}. {}. The player says {}. Respect their decision. Choose a reply from {}.",scene.speaker,scene.disposition,json!(draft),json!(options)),
        schema:Some(json!({"type":"object","required":["line"],"additionalProperties":false,"properties":{"line":{"enum":options}}})),
        max_tokens:64
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["line"].as_str()?;
    options.iter().any(|s| s == line).then(|| {
        format!(
            "Open scene: {}",
            json!({"act":"respond","line":line,"original":draft})
        )
    })
}

pub(super) fn indirect_topic(speaker: &str, draft: &str) -> Option<String> {
    target(speaker, ["him", "her", "them"].into_iter(), draft).map(|(_, topic)| topic)
}

// Finding a possible listener can offer a choice, never authorize it.
// Preview and performance use the same clause and privacy boundaries.
pub(super) fn suggestion_topic(listener: &str, draft: &str) -> Option<String> {
    let clause = draft.split(['.', '!', '?']).next()?;
    let words = named_parties::tokens(clause);
    let name = named_parties::tokens(listener);
    let at = words.iter().position(|w| name.first() == Some(w))?;
    let (address, subject) = words.split_at(at);
    let topic = subject
        .strip_prefix(name.as_slice())
        .unwrap_or(&subject[1..]);
    if address.is_empty()
        || topic.len() < 3
        || draft.contains(['“', '"', ';'])
        || !address
            .iter()
            .any(|s| matches!(s.as_str(), "tell" | "explain" | "share" | "pitch"))
        || named_parties::tokens(draft).iter().any(|s| {
            matches!(
                s.as_str(),
                "not"
                    | "don"
                    | "never"
                    | "wait"
                    | "later"
                    | "before"
                    | "after"
                    | "unless"
                    | "if"
                    | "when"
                    | "saw"
                    | "heard"
                    | "agreed"
                    | "promised"
                    | "decided"
                    | "private"
                    | "secret"
            )
        })
    {
        return None;
    }
    Some(topic.join(" "))
}

// A companion can bring up a new idea with an explicitly selected listener.
// Never use this reading to add a listener, quote the earlier private visit
// or turn the player's separate promise into an observation.
fn offered_idea<'a>(
    scene: &'a WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(&'a str, String)> {
    let [listener] = scene.visit_listeners.as_slice() else {
        return None;
    };
    let topic = suggestion_topic(listener, draft)?;
    let kind = super::division::ask_model(
        format!("Is the visitor asking you to share a suggestion with a listener now (idea), report something you saw (memory), or neither (other)? A plan is an idea. Never share if told to wait. Visitor: {}", json!(draft)),
        "decision", &["idea", "memory", "other"], 16, generate,
    )?;
    (kind == "idea").then_some((listener.as_str(), topic))
}

pub(super) fn speak(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let request = target(
        &scene.speaker,
        scene.present_helpers.iter().map(String::as_str),
        draft,
    )
    .or_else(|| {
        // Reuse the direct-request grammar. No guessed person, implicit
        // audience expansion or private instructions go to this listener.
        let [chosen] = scene.visit_listeners.as_slice() else {
            return None;
        };
        let topic = indirect_topic(&scene.speaker, draft)?;
        Some((chosen.as_str(), topic))
    });
    let pitch = request.is_none();
    let (listener, topic) = request.or_else(|| offered_idea(scene, draft, &mut generate))?;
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
    if let Some(i) = direct.windows(2).position(|p| {
        matches!(p[0], "we" | "you")
            && matches!(p[1], "should" | "can" | "could" | "would" | "will")
    }) {
        direct.swap(i, i + 1);
    }
    let offered = preference(&topic);
    let subject = offered.clone().unwrap_or_else(|| direct.join(" "));
    let collective = !pitch && direct.contains(&"we");
    // A modal request already supplies the content of the question.
    // Keep the addressee and conditional intact while letting the visitor
    // phrase the rest, instead of pulling in an unrelated scene agenda.
    let modal = match direct.as_slice() {
        [wh @ ("how" | "where" | "what" | "why" | "which"), verb @ ("can" | "would" | "should" | "could" | "will"), "you", ..] => {
            Some(format!(
                "{}{} {verb} you",
                wh[..1].to_ascii_uppercase(),
                &wh[1..]
            ))
        }
        _ => None,
    };
    let question_schema = if let Some(ask) = &offered {
        // The companion can leave room for the listener to decline.
        json!({"enum":[format!("{ask}?"), format!("{ask}, if you feel like choosing?")]})
    } else if let Some(prefix) = &modal {
        json!({"type":"string","pattern":format!("^{prefix} [A-Za-z][^.!?\\n]{{2,105}}\\?$")})
    } else {
        json!({"type":"string","maxLength":160})
    };
    let schema = json!({"type":"object","properties":{"question":question_schema},
        "additionalProperties":false,"required":["question"]});
    // A generic agreement question can drop the actual method. Prefer
    // preserving the concrete subject, not just a framing word like 'idea'.
    let focus = direct
        .iter()
        .rev()
        .copied()
        .filter(|w| {
            w.len() >= 4
                && !matches!(
                    *w,
                    "what"
                        | "about"
                        | "that"
                        | "through"
                        | "idea"
                        | "think"
                        | "your"
                        | "with"
                        | "from"
                )
        })
        .take(2)
        .collect::<Vec<_>>();
    let solo = !collective && offered.is_none() && modal.is_none();
    for attempt in 0..2 {
        // A first-person joint decision in the instructions can leak
        // into a question about one witness's sightline. Keep that
        // instruction for collective decisions only.
        let prompt = if pitch && attempt == 0 {
            format!("Someone proposes: {topic}. Ask if I would like to try the proposed method. Address me as you. One short spoken question using the method, no names or answers.")
        } else if pitch {
            format!("Your friend's suggestion: {topic}. Ask them if the idea would work. Mention the actual method. Just the question, no names.")
        } else if solo && attempt == 0 {
            format!("Ask a person {topic}. Address them as you. Write just the question, without their name.")
        } else if solo {
            format!("Your visitor wants to know {subject}. Ask the person directly, in the second person. Use the same subject and ask just one question.")
        } else {
            format!(
            "You are {}. You offered to speak first on a visit. Ask the person beside you one short, natural question. The player wants you to find out {}. {} Keep the same words including we should or should we for a joint decision. Otherwise address the listener as you. No names, answers or stage directions.",
            scene.speaker,
            json!(subject),
            if attempt == 0 { "Ask them in your own words." } else { "Use the topic words, changing he or she to you." }
        )
        };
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
        let normal = q
            .replace(" do we should ", " should we ")
            .replace(" do we could ", " could we ");
        let q = normal.as_str();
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
            || (pitch && !focus.is_empty() && !words.iter().any(|w| focus.contains(&w.as_str())))
            || (collective
                && !(words.iter().any(|s| s == "we" || s == "us")
                    && (!direct.contains(&"should")
                        || words.iter().any(|w| w == "should" || w == "could"))))
            || (!pitch
                && !collective
                && !words.iter().any(|s| s == "you" || s == "your")
                && (!solo
                    || direct
                        .iter()
                        .any(|s| matches!(*s, "he" | "she" | "they" | "you"))
                    || words
                        .iter()
                        .any(|s| matches!(s.as_str(), "we" | "he" | "she" | "they" | "i"))
                    || words.first().map(String::as_str) != direct.first().copied()))
            || offered.is_none()
                && !words.iter().any(|w| {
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
    let (visitor, question) = scene.question_for_me.as_ref()?;
    let prompt = draft.trim();
    let body = prompt
        .split_once(',')
        .and_then(|(name, rest)| {
            let first = scene.speaker.split_whitespace().next()?;
            (name.eq_ignore_ascii_case(first) || name.eq_ignore_ascii_case(&scene.speaker))
                .then_some(rest.trim())
        })
        .unwrap_or(prompt);
    // A vocative can also close a short follow-up. The player has
    // already selected this speaker, and the host checked that everyone
    // in the current audience heard the visitor's preceding question.
    let terms = named_parties::tokens(
        body.strip_suffix('?')
            .and_then(|body| body.rsplit_once(','))
            .filter(|(_, name)| {
                scene.speaker.eq_ignore_ascii_case(name.trim())
                    || scene
                        .speaker
                        .split_whitespace()
                        .next()
                        .is_some_and(|n| n.eq_ignore_ascii_case(name.trim()))
            })
            .map_or(body, |(question, _)| question),
    );
    // Tokenization splits an interrogative contraction at the apostrophe.
    // Keep the rest of the question, including any new subject.
    let terms = match terms.as_slice() {
        [wh, s, rest @ ..]
            if s == "s"
                && matches!(wh.as_str(), "what" | "how" | "which")
                && body.contains(['\'', '’']) =>
        {
            std::iter::once(wh.clone())
                .chain(rest.iter().cloned())
                .collect()
        }
        _ => terms,
    };
    let subject = named_parties::tokens(question);
    // This is the first turn since the visitor's question. The listener
    // can say what they need now, but has not yet answered the visitor.
    // Don't reinterpret a question with a different named subject.
    let pending = body.ends_with('?')
        && terms.len() <= 9
        && terms.iter().any(|s| {
            matches!(
                s.as_str(),
                "tell" | "reply" | "answer" | "say" | "respond" | "answered" | "replied"
            )
        })
        && terms
            .iter()
            .any(|s| matches!(s.as_str(), "did" | "have" | "was"))
        && terms.iter().all(|s| {
            matches!(
                s.as_str(),
                "so" | "and"
                    | "how"
                    | "what"
                    | "did"
                    | "have"
                    | "was"
                    | "you"
                    | "your"
                    | "tell"
                    | "say"
                    | "reply"
                    | "answer"
                    | "respond"
                    | "answered"
                    | "replied"
                    | "to"
                    | "him"
                    | "her"
                    | "them"
                    | "yet"
                    | "just"
                    | "then"
            )
        });
    // A speaker may repeat the actual question after an aside. Don't
    // discard the question or interpret the aside as a fiction prompt.
    let tail = body
        .trim_end_matches('?')
        .rsplit(['.', '!', '\n'])
        .next()?
        .trim();
    let repeated = named_parties::tokens(tail);
    let echoed = repeated.len() >= 4
        && subject.starts_with(&repeated)
        && !tail.contains('?')
        && !body.contains(['“', '"'])
        && locallore::engine::Engine::visible_player_action(draft).is_none();
    // The host bound the speaker to the exact question everybody heard.
    // A player can refer to the visitor's suggestion by name. A separate
    // question about that person isn't an invitation to answer for them.
    let named_follow = !pending && !echoed && body.ends_with('?')
        && terms.len() <= 14 && !body.contains(['.', '!', '\n', '“', '"'])
        && terms.contains(named_parties::tokens(visitor).first()?)
        && locallore::engine::Engine::visible_player_action(draft).is_none()
        && super::division::ask_model(
            format!("A visitor asked you a question. Classify the follow-up.\nWhere is Lee? -> other\nWould you try Lee's suggestion? -> answer\nWhat is Lee holding? -> other\nHow do you feel about what Lee said? -> answer\nWas Lee there? -> other\n{body} ->"),
            "decision", &["answer", "other"], 16, &mut generate,
        ).as_deref() == Some("answer");
    if !body.ends_with('?')
        || terms.is_empty()
        || !pending
            && !echoed
            && !named_follow
            && (terms.len() > 9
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
                }))
    {
        return None;
    }
    let anchor = |w: &str| {
        w.len() >= 4
            && ![
                "what", "about", "that", "your", "they", "where", "which", "whether", "with",
                "think", "want", "wants", "have", "would", "could", "should", "when", "from",
                "does", "will", "them", "this", "here", "there",
            ]
            .contains(&w)
    };
    let anchors: Vec<_> = subject.iter().filter(|word| anchor(word)).collect();
    if anchors.is_empty() {
        return None;
    }
    // Dialogue from the opening is not an example response. Feeding it back
    // to the small model can make it repeat the opening instead of answering.
    let known = named_parties::tokens(&format!(
        "{} {}",
        scene.own_persona,
        scene.current_place.as_deref().unwrap_or_default()
    ));
    let setting = scene
        .current_place
        .as_deref()
        .unwrap_or_default()
        .split(['“', '"'])
        .next()
        .unwrap_or_default();
    // A handed-over question about perception isn't itself a record of
    // seeing anything. A witness without a shared account can propose
    // a check. Use only a subject supplied in the question.
    let observation = (!pending
        && scene.reported_action.is_none()
        && scene.last_shared_movement.is_none()
        && subject.windows(3).any(|p| {
            p[0] == "did" && p[1] == "you" && matches!(p[2].as_str(), "see" | "hear" | "notice")
        }))
    .then(|| {
        subject
            .windows(2)
            .find(|p| matches!(p[0].as_str(), "the" | "a" | "an") && anchor(&p[1]))
            .map(|p| &p[1])
    })
    .flatten();
    let self_name = scene.speaker.split_whitespace().next()?;
    let (context, wording) = if pending {
        ("The visitor has just asked. You have not answered yet. Explain what you need to check before you can respond.",
         r"^(I haven't answered yet|I haven't replied yet|Not yet|I haven't answered that yet)[.] (I |We |The |Could |Let)[^.!?\n]{8,108}\.$")
    } else {
        (
            "The visitor wants your answer to the question you heard.",
            r"^(I'd try |I'd ask |I would ask |I don't know |I need |I'd rather |We could |I can't tell |Let's )[A-Za-z][^.!?\n]{6,118}\.$",
        )
    };
    let schema = json!({"type":"object","additionalProperties":false,"required":["reply"],"properties":{
        "reply":{"type":"string","pattern":wording}}});
    for (index, guide) in [
        "Give your opinion or suggest a next step.",
        "Explain what you would need before choosing.",
    ]
    .iter()
    .enumerate()
    {
        let prompt = format!(
            "You play {}. Your outlook: {}. Here is what is in front of you: {}. {context} {} Write one sentence in your own voice. Keep to the subject {}. Don't invent an object, a past event or another person's decision. Question: {}",
            scene.speaker,
            json!(scene.own_persona),
            json!(setting),
            guide,
            json!(anchors),
            json!(question)
        );
        let first_reply = !pending && index == 0;
        let prompt = if let (true, Some(about)) = (first_reply, observation) {
            format!("They ask: {question} You have no confirmed observation yet. What would you need to check about the {about}? Tell them your next step using the word {about}. Speak directly in one short sentence.")
        } else if first_reply {
            format!("Someone beside you asks {}. Speak for yourself as {}. {} Give your own decision or say what you need in order to answer. Mention the subject {}. Hearing a question is not evidence that you witnessed an event. No narration. One short sentence.", json!(question), scene.speaker, scene.own_persona, json!(anchors))
        } else if pending {
            format!(
                "You are {}. A visitor just asked you {}. Someone asks whether you answered. You haven't. Begin with Not yet. Continue with I need or I want. Say what you need to check first. Use the topic word {} in your reply. Give only your spoken words.",
                scene.speaker, json!(question), json!(anchors)
            )
        } else {
            prompt
        };
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(if first_reply {
                json!({"type":"object","additionalProperties":false,"required":["reply"],
                    "properties":{"reply":{"type":"string","maxLength":136}}})
            } else {
                schema.clone()
            }),
            max_tokens: 80,
        })
        .ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let line = parsed["reply"].as_str()?.trim();
        let words = named_parties::tokens(line);
        if !spoken_question::displayable_speech(line, &scene.own_persona)
            || first_reply
                && observation.is_some_and(|noun| {
                    !words.contains(noun)
                        || !words.iter().any(|word| {
                            matches!(
                                word.as_str(),
                                "could" | "need" | "would" | "want" | "try" | "can"
                            )
                        })
                })
            || first_reply
                && (!line.ends_with(['.', '!', '?'])
                    || !words
                        .iter()
                        .any(|s| matches!(s.as_str(), "i" | "my" | "me")))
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
            || words.windows(3).any(|p| {
                matches!(p[0].as_str(), "the" | "a" | "an")
                    && known.contains(&p[1])
                    && anchor(&p[2])
                    && !known.contains(&p[2])
                    && !subject.contains(&p[2])
            })
            || words.iter().any(|w| w.eq_ignore_ascii_case(self_name))
            || line.eq_ignore_ascii_case(question)
        {
            continue;
        }
        return Some(format!(
            "Open scene: {}",
            json!({"act":"respond","line":line,"original":draft})
        ));
    }
    // Keep the alternative inside this exchange. Let the listener decide
    // whether to seek the source or propose another check. Nothing is done yet.
    let mut options = vec![
        "I'd like to see it for myself before I make that call.".to_owned(),
        "I don't want to decide for someone else. Can we ask them first?".to_owned(),
    ];
    if let Some(noun) = subject.windows(3).find(|p| {
        p[0] == "the"
            && anchor(&p[1])
            && matches!(
                p[2].as_str(),
                "wants" | "thinks" | "wishes" | "prefers" | "means" | "intended" | "intends"
            )
    }) {
        options.insert(
            0,
            format!(
                "I'd rather ask the {} than guess. What caught your eye?",
                noun[1]
            ),
        );
    } else if subject[0] == "which"
        && subject
            .get(1)
            .is_some_and(|item| anchor(item) && known.contains(item))
    {
        let item = &subject[1];
        options.insert(
            0,
            format!("Could we try each {item} in turn? I'd like to compare them first."),
        );
    }
    if pending {
        // Even a grounded alternative must say the answer is outstanding.
        options = options
            .into_iter()
            .map(|line| format!("Not yet. {line}"))
            .collect();
    }
    let prompt = format!(
        "You are {}. {} Someone asked you {}. Pick your own next step. Keep the decision open. Select one line from {}.",
        scene.speaker,
        scene.own_persona,
        json!(question),
        json!(options)
    );
    let schema = json!({"type":"object","additionalProperties":false,"required":["choice"],"properties":{"choice":{"enum":options}}});
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        schema: Some(schema),
        max_tokens: 64,
    })
    .ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["choice"].as_str()?;
    options.iter().any(|s| s == line).then(|| {
        format!(
            "Open scene: {}",
            json!({"act":"respond","line":line,"original":draft})
        )
    })
}
