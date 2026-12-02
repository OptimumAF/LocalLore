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
            lower.match_indices(delimiter).map(move |(i, _)| (i, delimiter.len()))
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
    let asking =
        ["what ", "which ", "how ", "can you tell", "can you see", "can you read", "do you know"];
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
    if paired.is_none() && !(contextual && perspective) {
        return None;
    }
    let wants_question =
        paired.is_some() || lower.contains("would you like") && lower.contains("show");
    let inquiry = paired.map_or(draft, |(first, _)| first);
    let topic: Vec<_> = observation_topic(inquiry)
        .into_iter()
        .filter(|term| !scene.speaker.to_lowercase().split_whitespace().any(|name| name == term))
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
    let best = facts.iter().map(|s| score(s)).max()?;
    if best > 0 {
        facts.retain(|s| score(s) == best)
    }
    facts.truncate(7);
    let fact = if let [one] = facts.as_slice() {
        *one
    } else {
        let raw=generate(Generation{role:Role::Narrator,max_tokens:78,
            prompt:format!("At {}, which of these visible facts is the most useful answer to {}? Choose the full fact from {}.",scene.here,json!(inquiry),json!(facts)),
            schema:Some(json!({"type":"object","properties":{"seen":{"enum":facts}},"required":["seen"],"additionalProperties":false}))}).ok()?;
        let v: Value = serde_json::from_str(&raw).ok()?;
        facts.iter().find(|f| Some(**f) == v["seen"].as_str()).copied()?
    };
    let known = observation_topic(fact);
    let reply = if wants_question {
        // Generate as though addressing that person directly. Repeating the
        // player's wording here makes a small model ask for instructions.
        let prompt=format!("You are {} at {}. Here is what you personally have to go on: {}. Speak to the person with firsthand knowledge. Ask them ONE short question about the visible detail. What did THEY see, intend or notice? Use “you” for the maker or witness. Ask what they noticed without assuming any other physical detail. Say just your own direct question.",scene.speaker,scene.here,json!(fact));
        let form = r"^(What did you|What was|Where did you|Which part|How did you|Did you|Was the|When did you|Could you show me) [^.!?\n]{5,93}\?$";
        let gen=generate(Generation{role:Role::Narrator,prompt,max_tokens:70,schema:Some(json!({"type":"object","properties":{"ask":{"type":"string","pattern":form}},"required":["ask"],"additionalProperties":false}))}).ok();
        let free = gen
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| v["ask"].as_str().map(str::to_owned))
            .filter(|ask| {
                let words = observation_topic(ask);
                let low = ask.to_lowercase();
                supported_possessions(ask, fact)
                    && !low.contains("the person")
                    && !low.contains("would you like to")
                    && !low.contains("what did you mean")
                    && words.iter().any(|w| known.iter().any(|n| stem(n) == stem(w)))
                    && !spoken_question::echoes_player(draft, ask)
                    && spoken_question::displayable_speech(ask, &scene.own_persona)
            });
        let question = match free {
            Some(q) => q,
            None => {
                let options = [
                    "Which part would you show me first?",
                    "Could you show me exactly where you noticed it?",
                    "What did it look like from where you were?",
                ];
                let r=generate(Generation{role:Role::Narrator,max_tokens:48,prompt:format!("You are {}. You have this observation: {}. Choose what you most want the other person to show or explain.",scene.speaker,json!(fact)),
                    schema:Some(json!({"type":"object","properties":{"ask":{"enum":options}},"required":["ask"],"additionalProperties":false}))}).ok()?;
                let v: Value = serde_json::from_str(&r).ok()?;
                options.into_iter().find(|s| Some(*s) == v["ask"].as_str())?.to_string()
            }
        };
        format!("{fact} I'd ask: {question}")
    } else {
        let choices = [fact.to_string(), format!("Here's what I can point to: {fact}")];
        let r=generate(Generation{role:Role::Narrator,max_tokens:90,prompt:format!("You are {}. Answer {} using the visible evidence {}. Choose the phrasing that fits without guessing what anybody else saw.",scene.speaker,json!(draft),json!(fact)),
            schema:Some(json!({"type":"object","properties":{"line":{"enum":choices}},"required":["line"],"additionalProperties":false}))}).ok()?;
        let v: Value = serde_json::from_str(&r).ok()?;
        choices.into_iter().find(|s| Some(s.as_str()) == v["line"].as_str())?
    };
    if reply.len() > 300 {
        return None;
    };
    let wire = json!({"act":"respond","original":draft,"basis":fact,"line":reply});
    Some((format!("Open scene: {wire}"), "Ask about the evidence"))
}
