use super::*;
use locallore::host::creator_voice::WayfindingScene;

// An observation followed by a request for the speaker's own question has two
// different sources: a visible fact, and an opinion the speaker may form now.
fn parts(draft: &str) -> Option<(&str, &str)> {
    if !draft.trim_end().ends_with('?') {
        return None;
    }
    let lower = draft.to_ascii_lowercase();
    let split = [", and ", " and ", "? ", "; ", ". ", "\n"]
        .into_iter()
        .flat_map(|delimiter| {
            lower
                .match_indices(delimiter)
                .map(move |(i, _)| (i, delimiter.len()))
        })
        .find(|(i, n)| {
            let second = lower[i + n..].trim_start();
            ["what ", "which ", "who ", "how ", "where ", "why "]
                .iter()
                .any(|q| second.starts_with(q))
                && [
                    " ask",
                    " put to ",
                    " want to know",
                    " want to hear",
                    " find out from",
                    " want to learn",
                ]
                .iter()
                .any(|q| second.contains(q))
        })?;
    let first = draft[..split.0].trim();
    let first_lower = first.to_ascii_lowercase();
    let asking = [
        "what ",
        "which ",
        "how ",
        "can you tell",
        "can you see",
        "can you read",
        "do you know",
    ];
    if !asking.iter().any(|q| first_lower.contains(q)) {
        return None;
    }
    Some((first, draft[split.0 + split.1..].trim()))
}

fn observation_topic(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| {
            w.len() > 2
                && !matches!(
                    w.as_str(),
                    "what"
                        | "which"
                        | "does"
                        | "can"
                        | "could"
                        | "would"
                        | "should"
                        | "tell"
                        | "tells"
                        | "you"
                        | "your"
                        | "personally"
                        | "the"
                        | "this"
                        | "that"
                        | "and"
                        | "from"
                        | "with"
                        | "when"
                        | "while"
                        | "wait"
                        | "here"
                )
        })
        .collect()
}
fn stem(word: &str) -> &str {
    ["ing", "ed", "es", "s"]
        .iter()
        .find_map(|suffix| word.strip_suffix(suffix).filter(|w| w.len() >= 3))
        .unwrap_or(word)
}

// A question can smuggle in an unobserved feature as a definite possession.
// Keep such a premise only if this speaker's evidence actually contains it.
fn supported_possessions(question: &str, evidence: &str) -> bool {
    let normalize = |s: &str| s.to_lowercase().replace('’', "'");
    let evidence = normalize(evidence);
    let question = normalize(question);
    let words = question
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    words.windows(2).all(|pair| {
        let owner = pair[0];
        !owner.ends_with("'s")
            || matches!(
                owner,
                "it's" | "what's" | "who's" | "where's" | "that's" | "there's" | "let's"
            )
            || evidence.contains(&format!("{owner} {}", pair[1]))
    })
}
/// A request to suggest a question is addressed to this speaker. Quoting the
/// question here does not deliver it to its eventual recipient.
fn question_for_someone(draft: &str) -> Option<(&str, &str)> {
    let question = draft
        .trim_end()
        .strip_suffix('?')?
        .rsplit([',', '.', '!', '?', ';', '\n'])
        .next()?
        .trim();
    let lower = question.to_ascii_lowercase();
    let (frame, rest) = lower.split_once(" ask ")?;
    let (modal, complement) = frame.split_once(" you")?;
    let (what, auxiliary) = modal.rsplit_once(' ')?;
    if !matches!(what, "what" | "which question")
        || !matches!(auxiliary, "do" | "would" | "will" | "might" | "could" | "should")
        || !matches!(complement.split_whitespace().collect::<Vec<_>>().as_slice(),
            [] | ["want" | "like" | "hope" | "choose", "to"])
    {
        return None;
    }
    let (recipient, _) = rest.split_once(" about ")?;
    if recipient.trim().is_empty() || recipient.split_whitespace().count() > 6 {
        return None;
    }
    let start = frame.len() + " ask ".len();
    let end = start + recipient.len();
    let topic = question[end + " about ".len()..].trim();
    (!topic.is_empty() && topic.split_whitespace().count() <= 12)
        .then_some((&question[start..end], topic))
}

// The proposed question is a rehearsal, never a delivery. Use the same
// speaker-visible detail both before Send and when voicing an already
// committed first exchange. A retry must not append another receipt.
pub(super) fn rehearse(
    speaker: &str,
    place: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (recipient, topic) = question_for_someone(draft)?;
    let subject = observation_topic(topic);
    let related = |word: &str| subject.iter().any(|t| stem(t) == stem(word)
        || stem(t).len() >= 4 && word.starts_with(stem(t)));
    let evidence = opening_question::opening_sentences(place)
        .filter(|fact| fact.split_whitespace().count() >= 4)
        .max_by_key(|fact| observation_topic(fact).iter().filter(|w| related(w)).count())?;
    let known = observation_topic(evidence);
    if !known.iter().any(|w| related(w)) { return None; }
    for prompt in [
        format!("You are {speaker}. What you know: {}. What would you ask {} about {}? Return one direct question for them, phrased as if speaking to them. Ask about something you can see. Let them give it meaning.",json!(evidence),json!(recipient),json!(topic)),
        format!("Here is what you can see: {}. Ask {} a short question about {} using one visible detail. Speak directly to them as you. Let them tell you what it means.",json!(evidence),json!(recipient),json!(topic)),
    ] {
        let raw = generate(Generation {role:Role::Narrator, prompt, max_tokens:75,
            schema:Some(json!({"type":"object","properties":{"question":{"type":"string",
                "pattern":r"^[A-Z][^.!?\n]{9,112}\?$"}},"required":["question"],"additionalProperties":false}))}).ok()?;
        let Ok(v) = serde_json::from_str::<Value>(&raw) else {continue};
        let Some(ask) = v["question"].as_str().map(str::trim) else {continue};
        if !ask.ends_with('?') || ask[..ask.len()-1].contains(['.','?','!','\n']) { continue; }
        let words = observation_topic(ask);
        if ask.chars().count() < 112 && supported_possessions(ask, evidence)
            && words.iter().any(|w| related(w) || known.contains(w))
            && !spoken_question::echoes_player(draft, ask)
            && spoken_question::displayable_speech(ask, "")
        {
            return Some(format!("I'd ask {recipient}: {ask}"));
        }
    }
    None
}

pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let lower = draft.to_lowercase();
    let paired = parts(draft);
    let contextual = lower.trim_end().ends_with('?')
        && (lower.contains("while we wait")
            || lower.contains("while i wait")
            || lower.starts_with("before ") && lower.contains(','));
    let perspective = [
        "what mark",
        "what do you see",
        "what can you",
        "what does",
        "what would you like",
        "which detail",
        "which part",
        "what detail",
        "what will you",
        "what did you",
        "what is visible",
    ]
    .iter()
    .any(|q| lower.contains(q));
    if paired.is_none() && question_for_someone(draft).is_some() {
        let reply = rehearse(&scene.speaker, scene.current_place.as_deref()?, draft, &mut generate)?;
        let wire = json!({"act":"respond","original":draft,"line":reply});
        return Some((format!("Open scene: {wire}"), "Rehearse a question"));
    }
    let proposed_question = question_for_someone(draft);
    if paired.is_none() && proposed_question.is_none() && !(contextual && perspective) {
        return None;
    }
    let wants_question = proposed_question.is_some()
        || paired.is_some()
        || lower.contains("would you like") && lower.contains("show");
    let inquiry = paired.map_or_else(
        || proposed_question.map_or(draft, |(_, topic)| topic),
        |(first, _)| first,
    );
    // A timing preface tells us when the visitor asks. It is not the
    // object they want the speaker to describe.
    let subject = if contextual {
        inquiry
            .split_once(',')
            .filter(|(frame, _)| {
                let frame = frame.trim().to_ascii_lowercase();
                frame.starts_with("before ") || frame.starts_with("while ")
            })
            .map_or(inquiry, |(_, question)| question.trim_start())
    } else {
        inquiry
    };
    let topic: Vec<_> = observation_topic(subject)
        .into_iter()
        .filter(|term| {
            !scene
                .speaker
                .to_lowercase()
                .split_whitespace()
                .any(|name| name == term)
        })
        .collect();
    let place = scene.current_place.as_deref()?;
    let mut facts = opening_question::opening_sentences(place)
        .filter(|f| f.split_whitespace().count() >= 4)
        .collect::<Vec<_>>();
    let score = |fact: &str| {
        observation_topic(fact)
            .iter()
            .filter(|w| {
                topic
                    .iter()
                    .any(|t| stem(t) == stem(w) || stem(t).len() >= 4 && w.starts_with(stem(t)))
            })
            .count()
    };
    let best = facts.iter().map(|fact| score(fact)).max()?;
    if best == 0 && proposed_question.is_some() {
        return None;
    }
    let asks_for_detail = contextual
        && topic
            .iter()
            .any(|term| matches!(term.as_str(), "part" | "side" | "detail" | "mark" | "read"));
    let descriptive_detail = asks_for_detail
        .then(|| {
            facts.windows(2).find_map(|pair| {
                let [object, detail] = pair else { return None };
                // In "A ticket ... . On the back ...", the second sentence
                // describes the visible part of the object in the first.
                let adjacent = place
                    .find(object)
                    .and_then(|offset| place.get(offset + object.len()..))
                    .is_some_and(|rest| rest.trim_start().starts_with(detail));
                let surface = ["on the back ", "on the front ", "on its surface "]
                    .iter()
                    .any(|prefix| detail.to_ascii_lowercase().starts_with(prefix));
                (adjacent && surface && best > 0 && score(object) == best).then_some(*detail)
            })
        })
        .flatten();
    if let Some(detail) = descriptive_detail {
        facts = vec![detail];
    } else if best > 0 {
        facts.retain(|s| score(s) == best);
    }
    facts.truncate(7);
    let fact = if let [one] = facts.as_slice() {
        *one
    } else {
        let raw=generate(Generation{role:Role::Narrator,max_tokens:78,
            prompt:format!("At {}, which of these visible facts is the most useful answer to {}? Choose the full fact from {}.",scene.here,json!(inquiry),json!(facts)),
            schema:Some(json!({"type":"object","properties":{"seen":{"enum":facts}},"required":["seen"],"additionalProperties":false}))}).ok()?;
        let v: Value = serde_json::from_str(&raw).ok()?;
        facts
            .iter()
            .find(|f| Some(**f) == v["seen"].as_str())
            .copied()?
    };
    let known = observation_topic(fact);
    let reply = if wants_question {
        // Generate as though addressing that person directly. Repeating the
        // player's wording here makes a small model ask for instructions.
        let prompt=format!("You are {} at {}. Here is what you personally have to go on: {}. Speak to the person with firsthand knowledge. Ask them ONE short question about the visible detail. What did THEY see, intend or notice? Use “you” for the maker or witness. Ask what they noticed without assuming any other physical detail. Say just your own direct question.",scene.speaker,scene.here,json!(fact));
        let prompt = if let Some((recipient, topic)) = proposed_question {
            format!("You are {}. Your own evidence is {}. You want to ask {} about {}. What do YOU want to learn from them about that subject? Write your exact proposed question as if speaking to them directly. Use the subject in the question. Stick to the facts you have.", scene.speaker, json!(fact), json!(recipient), json!(topic))
        } else {
            prompt
        };
        let form = r"^(What did you|What was|Where did you|Which part|How did you|Did you|Was the|When did you|Could you show me) [^.!?\n]{5,93}\?$";
        let gen=generate(Generation{role:Role::Narrator,prompt,max_tokens:70,schema:Some(json!({"type":"object","properties":{"ask":{"type":"string","pattern":form}},"required":["ask"],"additionalProperties":false}))}).ok();
        let free = gen
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| v["ask"].as_str().map(str::to_owned))
            .filter(|ask| {
                let words = observation_topic(ask);
                let low = ask.to_lowercase();
                proposed_question.is_none_or(|_| {
                    words
                        .iter()
                        .any(|w| topic.iter().any(|t| stem(t) == stem(w)))
                }) && supported_possessions(ask, fact)
                    && !low.contains("the person")
                    && !low.contains("would you like to")
                    && !low.contains("what did you mean")
                    && words
                        .iter()
                        .any(|w| known.iter().any(|n| stem(n) == stem(w)))
                    && !spoken_question::echoes_player(draft, ask)
                    && spoken_question::displayable_speech(ask, &scene.own_persona)
            });
        let question = match free {
            Some(q) => q,
            None => {
                let options = if let Some((_, topic)) = proposed_question {
                    [
                        format!("What do you want me to know about {topic}?"),
                        format!("Which detail about {topic} matters most to you?"),
                        format!("What did you notice about {topic}?"),
                    ]
                } else {
                    [
                        "Which part would you show me first?",
                        "Could you show me exactly where you noticed it?",
                        "What did it look like from where you were?",
                    ]
                    .map(String::from)
                };
                let r=generate(Generation{role:Role::Narrator,max_tokens:48,prompt:format!("You are {}. You have this observation: {}. Choose what you most want the other person to show or explain.",scene.speaker,json!(fact)),
                    schema:Some(json!({"type":"object","properties":{"ask":{"enum":options}},"required":["ask"],"additionalProperties":false}))}).ok()?;
                let v: Value = serde_json::from_str(&r).ok()?;
                options
                    .into_iter()
                    .find(|s| Some(s.as_str()) == v["ask"].as_str())?
            }
        };
        if let Some((recipient, _)) = proposed_question.filter(|_| paired.is_none()) {
            format!("I'd ask {recipient}: {question}")
        } else {
            format!("{fact} I'd ask: {question}")
        }
    } else {
        let choices = [
            fact.to_string(),
            format!("Here's what I can point to: {fact}"),
        ];
        let r=generate(Generation{role:Role::Narrator,max_tokens:90,prompt:format!("You are {}. Answer {} using the visible evidence {}. Choose the phrasing that fits without guessing what anybody else saw.",scene.speaker,json!(draft),json!(fact)),
            schema:Some(json!({"type":"object","properties":{"line":{"enum":choices}},"required":["line"],"additionalProperties":false}))}).ok()?;
        let v: Value = serde_json::from_str(&r).ok()?;
        choices
            .into_iter()
            .find(|s| Some(s.as_str()) == v["line"].as_str())?
    };
    if reply.len() > 300 {
        return None;
    };
    let wire = json!({"act":"respond","original":draft,"basis":fact,"line":reply});
    Some((format!("Open scene: {wire}"), "Ask about the evidence"))
}
