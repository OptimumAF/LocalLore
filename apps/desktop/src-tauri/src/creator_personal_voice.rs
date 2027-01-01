//! Invite the person in front of the player to speak for themselves, or
//! answer something everyone in this conversation actually heard.
use super::opening_question::opening_sentences;
use super::*;
use locallore::host::creator_voice::WayfindingScene;
#[path = "creator_witness_voice.rs"]
mod witness_voice;

/// The same speaker who volunteered can give their account. Do not turn
/// readiness into a transfer, a new witness, or another character's words.
pub(super) fn take_floor(
    scene: &WayfindingScene,
    draft: &str,
    listeners: usize,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, who, line) = scene.personal_words.as_ref()?;
    if who != &scene.speaker || draft.contains(['?', '"', '“', '”', ';']) {
        return None;
    }
    let ready = line.strip_prefix("I'm ready to ")?;
    let (address, request) = draft.trim().split_once(',').unwrap_or((who, draft));
    let first = who.split_whitespace().next()?;
    if !address.eq_ignore_ascii_case(first) && !address.eq_ignore_ascii_case(who) {
        return None;
    }
    let request = request.trim().to_lowercase();
    let brief = matches!(
        request.trim_end_matches(['.', '!']),
        "go ahead" | "you first" | "go on" | "the floor is yours" | "your turn"
    );
    // Ellipsis can refer only to an immediately preceding, shared offer.
    let brief = brief
        && scene
            .recent
            .iter()
            .rev()
            .find(|s| s.contains(": "))
            .is_some_and(|s| s.ends_with(line));
    let request = if brief { ready.to_lowercase() } else { request };
    let act = [
        "go ahead and ",
        "go ahead. ",
        "go ahead, ",
        "please ",
        "your turn. ",
    ]
    .into_iter()
    .find_map(|lead| request.strip_prefix(lead))
    .unwrap_or(&request);
    let action = named_parties::tokens(act);
    let planned = named_parties::tokens(ready);
    let verb = action.first()?;
    if !matches!(
        verb.as_str(),
        "show" | "describe" | "explain" | "tell" | "share" | "say"
    ) || planned.first() != Some(verb)
        || act
            .trim_end_matches(['.', '!'])
            .contains(['.', '!', ',', '\n'])
        || action.iter().any(|s| {
            matches!(
                s.as_str(),
                "not"
                    | "never"
                    | "unless"
                    | "later"
                    | "if"
                    | "and"
                    | "after"
                    | "before"
                    | "instead"
                    | "without"
                    | "except"
            )
        })
        || (listeners == 0
            && scene.present_helpers.iter().any(|name| {
                name.split_whitespace()
                    .next()
                    .is_some_and(|n| action.iter().any(|s| n.eq_ignore_ascii_case(s)))
            }))
    {
        return None;
    }
    let shared_subject = planned.iter().skip(1).any(|s| {
        s.len() >= 3
            && !matches!(
                s.as_str(),
                "the"
                    | "now"
                    | "your"
                    | "own"
                    | "this"
                    | "that"
                    | "you"
                    | "with"
                    | "words"
                    | "what"
                    | "how"
            )
            && action.contains(s)
    });
    if !shared_subject {
        return None;
    }
    // A public description can draw from the shared place. A biography
    // may include secrets and is not evidence of what anyone else can see.
    let facts =
        opening_sentences(scene.current_place.as_deref().unwrap_or_default()).collect::<Vec<_>>();
    let anchors: Vec<_> = facts.iter().map(|s| named_parties::tokens(s)).collect();
    let schema = json!({"type":"object","additionalProperties":false,"required":["text"],"properties":{
        "text":{"type":"string","pattern":r"^(Look at |Notice |See |My |Watch |Here's )[A-Za-z][^.!?\n]{5,116}\.$"}
    }});
    for guide in [
        "Point out a physical detail in your own words.",
        "Tell them where to look, using specific words from the scene.",
    ] {
        if facts.is_empty() {
            break;
        }
        let prompt = format!("You are {}. You are speaking directly to the people here. {} Describe a detail you can see. Location details: {}. The visitor has asked you to {}. Use one short sentence. Do not ask a question or narrate a new action.",who,guide,json!(facts),json!(ready));
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(schema.clone()),
            max_tokens: 80,
        })
        .ok()?;
        let Some(reply) = spoken_question::spoken_reply(&raw, draft, who) else {
            continue;
        };
        let words = named_parties::tokens(&reply);
        if words.iter().any(|s| {
            s.eq_ignore_ascii_case(first)
                || matches!(
                    s.as_str(),
                    "handed"
                        | "gave"
                        | "passed"
                        | "will"
                        | "promised"
                        | "ready"
                        | "agreed"
                        | "please"
                        | "describe"
                        | "explain"
                )
        }) || !words.windows(2).any(|pair| {
            pair.iter().any(|s| s.len() >= 4 && !action.contains(s))
                && anchors
                    .iter()
                    .any(|known| known.windows(2).any(|span| span == pair))
        }) || !spoken_question::displayable_speech(&reply, &scene.own_persona)
        {
            continue;
        }
        if let Some(reply) = accepted_words(draft, reply, Some(*source), profile, &checked) {
            return Some(reply);
        }
    }
    // When some listeners have no shared view, propose a way to communicate
    // instead of importing a private observation or inventing a prop. Even
    // accepting this proposal still takes a separate turn.
    if !matches!(verb.as_str(), "describe" | "explain") {
        return None;
    }
    let subject = ready
        .split_once(' ')?
        .1
        .trim_end_matches('.')
        .trim_end_matches(" now");
    let moves = [
        "raise one hand",
        "tap my wrist",
        "nod",
        "open my fingers",
        "hum a note",
        "lift my chin",
        "say it aloud",
    ];
    let timing = [
        "once",
        "twice",
        "on the next beat",
        "and wait for a nod",
        "when you're ready",
    ];
    let prompt=format!("As {}, {} The group asks you to {}. Decide whether to suggest a gesture or sound, ask for clarification, or decline. Select how you would do it. No one has acted yet.",who,scene.own_persona,json!(ready));
    let schema = json!({"type":"object","additionalProperties":false,"required":["idea","method","timing"],"properties":{
        "idea":{"enum":["suggest","clarify","decline"]},
        "method":{"enum":moves},
        "timing":{"enum":timing}
    }});
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        schema: Some(schema),
        max_tokens: 84,
    })
    .ok()?;
    let answer: Value = serde_json::from_str(&raw).ok()?;
    let reply = match answer["idea"].as_str()? {
        "suggest" => {
            let method = answer["method"].as_str()?;
            let when = answer["timing"].as_str()?;
            if !moves.contains(&method) || !timing.contains(&when) {
                return None;
            }
            format!("For {subject}, I could {method} {when}. Would that work?")
        }
        "clarify" => format!("What part of {subject} should I start with?"),
        "decline" => format!("I'd rather leave {subject} for another time."),
        _ => return None,
    };
    accepted_words(draft, reply, Some(*source), profile, &checked)
}

/// The model can choose how to distinguish movement from intent. It never
/// receives a private gesture when a new listener joins the conversation.
// A question can describe a past movement more specifically than it
// describes an earlier conversation. Let the director distinguish that
// from a fresh request, advice or a question about somebody else.
pub(super) fn named_movement(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, u64)> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['?', '.', '!', ';', '"', '“', '”', '\n']) {
        return None;
    }
    let terms = super::named_parties::tokens(question);
    if !terms
        .iter()
        .any(|s| matches!(s.as_str(), "i" | "me" | "my"))
    {
        return None;
    }
    let mut sources = scene.shared_demonstrations.iter().filter(|(_, motion)| {
        let words = super::named_parties::tokens(motion);
        let matches = words
            .iter()
            .filter(|w| {
                w.len() >= 4
                    && !matches!(w.as_str(), "your" | "with" | "from" | "that" | "this")
                    && terms.contains(w)
            })
            .collect::<std::collections::BTreeSet<_>>();
        matches.len() >= 2
    });
    let (source, motion) = sources.next()?;
    if sources.next().is_some() {
        return None;
    }
    let prompt = format!("A visitor asks {}. You observed {}. Are they asking you to recall that movement (memory), or asking a different question, advice, what to do next, what another person saw or an imagined situation (other)?", json!(draft), json!(motion));
    if super::division::ask_model(prompt, "topic", &["memory", "other"], 20, generate)? != "memory"
    {
        return None;
    }
    let line = super::free_voice::gesture(
        &scene.speaker,
        &scene.disposition,
        draft,
        motion,
        true,
        generate,
    )?;
    let wire = json!({"act":"respond","line":line,"original":draft,"movement_source":source});
    Some((format!("Open scene: {wire}"), *source))
}

/// Ask about the speaker's own choice, never the underlying player's intent.
pub(super) fn own_response(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, u64)> {
    let (source, deed) = scene.last_imitation.as_ref()?;
    let action = deed
        .as_deref()
        .map(|s| s.replace("my ", "their "))
        .unwrap_or_else(|| "asked about the meaning of the signal.".into());
    let fact = format!("{} {}.", scene.speaker, action.trim_end_matches('.'));
    let prompt = format!("You were asked to copy a gesture. The record says {}. The visitor asks {}. Is the question about your own choice or action just then (response), or another subject, a request, or someone else's action (other)?", json!(fact), json!(draft));
    if super::division::ask_model(prompt, "topic", &["response", "other"], 20, generate)?
        != "response"
    {
        return None;
    }
    for prompt in [
        format!("Tell your friend what you did in first person. Change only the pronouns: {fact}"),
        format!(
            "What did you do? Answer with the exact action in your own words: I {}.",
            action.trim_end_matches('.').replace("their ", "my ")
        ),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, prompt, max_tokens: 94,
            schema: Some(json!({"type":"object","properties":{"reply":{"type":"string",
                "pattern":r"^I [^.!?\n]{4,150}[.]$"}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let Ok(response) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let Some(line) = response["reply"].as_str() else {
            continue;
        };
        if locallore::engine::Engine::matches_imitation(line, deed.as_deref()) {
            let wire =
                json!({"act":"respond","line":line,"original":draft,"imitation_source":source});
            return Some((format!("Open scene: {wire}"), *source));
        }
    }
    None
}

pub(super) fn group_recall(
    draft: &str,
    movement: Option<&str>,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let options = if let Some(action) = movement {
        let action = action.trim_end_matches('.');
        [
            format!("I saw that {action}. What did you want me to take from it?"),
            format!("I can tell you what I saw: {action}. I can't speak for what you meant."),
        ]
    } else {
        [
            "Can we talk about that privately first?".to_owned(),
            "What part would you like to share with everyone here?".to_owned(),
        ]
    };
    let prompt=format!("The visitor asks {}. Choose a response for the current audience. Only describe what was observed. The visitor decides what it means. Choose from {}.",json!(draft),json!(options));
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 128,
        schema: Some(
            json!({"type":"object","additionalProperties":false,"required":["choice"],
            "properties":{"choice":{"enum":[0,1]}}}),
        ),
    })
    .ok()?;
    let result: Value = serde_json::from_str(&raw).ok()?;
    let line = options.get(usize::try_from(result["choice"].as_u64()?).ok()?)?;
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    ))
}

// Quote a small cue as words shared with the current audience. A spoken
// question cannot establish anyone else's perception, reaction or consent.
fn spoken_cue(text: &str) -> Option<(&str, &str)> {
    let (head, tail) = text.split_once(['“', '"'])?;
    let start = head
        .rsplit(['.', '!', '\n', ';'])
        .next()?
        .trim()
        .trim_end_matches(',')
        .trim()
        .to_lowercase();
    if !matches!(
        start.as_str(),
        "i whisper"
            | "i say"
            | "i call"
            | "i murmur"
            | "i call out"
            | "i softly say"
            | "i say softly"
            | "i whisper softly"
    ) {
        return None;
    }
    let (words, rest) = tail.split_once(['”', '"'])?;
    let words = words.trim().trim_end_matches(['.', '!', ',']);
    let question = rest
        .trim()
        .trim_start_matches("once")
        .trim_start_matches(['.', '!', ','])
        .trim();
    (!words.is_empty()
        && words.len() <= 38
        && words.split_whitespace().count() <= 5
        && words
            .chars()
            .all(|c| c.is_alphabetic() || c == ' ' || c == '-')
        && (question.is_empty() || asks_word(question)))
    .then_some((words, question))
}

fn asks_word(question: &str) -> bool {
    let q = question.trim().to_lowercase();
    !q.strip_suffix('?')
        .unwrap_or(&q)
        .contains(['!', '.', '?', ';'])
        && [
            "which word",
            "what word",
            "what did you hear",
            "what could you hear",
            "what did you catch",
            "what did i say",
            "what did i whisper",
            "what did i call out",
            "which words",
            "what words",
            "what was the word",
            "what was my cue",
            "what reached you",
            "what did you make out",
        ]
        .iter()
        .any(|intro| q.starts_with(intro))
}

fn cue_follow_up(q: &str) -> bool {
    asks_word(q)
        && (q.starts_with("what did you hear me ")
            || q.starts_with("what could you hear me ")
            || q.starts_with("what did i ")
            || q.starts_with("what was my cue")
            || q.starts_with("what was the word")
            || ((q.starts_with("what word") || q.starts_with("which word"))
                && (q.contains(" i ") || q.contains(" reached ") || q.contains(" you ")))
            || matches!(
                q,
                "what did you hear"
                    | "what reached you"
                    | "what did you catch"
                    | "what did you hear just now"
                    | "what did you hear just then"
            ))
}

// Asking a second listener the same question doesn't replace the cue.
// Stop at a change of subject, a new action or a different quotation.
fn witnessed_cue(scene: &WayfindingScene) -> Option<&str> {
    for line in &scene.shared_cue_context {
        if let Some((word, _)) = spoken_cue(line) {
            return Some(word);
        }
        let question = line.trim().strip_suffix('?')?;
        if question.contains(['.', ';', '!', '?', '“', '"', '\n']) {
            return None;
        }
        let follow_up = question
            .split_once(',')
            .filter(|(who, _)| {
                scene
                    .present_helpers
                    .iter()
                    .chain(std::iter::once(&scene.speaker))
                    .any(|name| {
                        who.trim().eq_ignore_ascii_case(name)
                            || name
                                .split_whitespace()
                                .next()
                                .is_some_and(|first| who.trim().eq_ignore_ascii_case(first))
                    })
            })
            .map_or(question, |(_, q)| q.trim())
            .to_lowercase();
        if !cue_follow_up(&follow_up) {
            return None;
        }
    }
    None
}

/// Keep the quote fixed. Only the listener's next question is open to
/// invention. It grants no permission and cannot establish an outcome.
fn cue_next_question(
    scene: &WayfindingScene,
    draft: &str,
    cue: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!(
        "You are {} at {}. {} Your priority: {}. Current scene: {}. The visitor asks {}. You just answered that you heard {}. Ask the visitor one short practical question in your own voice about what you should do with that cue. Let them choose. Use only what you know. Do not repeat the word or assume what happened.",
        scene.speaker, scene.here, scene.own_persona,scene.disposition,json!(scene.evidence),json!(draft),json!(cue)
    );
    let raw = generate(Generation{role:Role::Narrator,prompt,max_tokens:80,
        schema:Some(json!({"type":"object","additionalProperties":false,"required":["text"],
            "properties":{"text":{"type":"string","pattern":r"^(Should I |Could I |Do you want me to |Would you like me to |What should I |Where should I |When should I |How should I )[a-z][^.!?\n]{5,95}[?]$"}}}))}).ok()?;
    let line = spoken_question::spoken_reply(&raw, draft, &scene.speaker)?;
    if !line.ends_with('?')
        || !spoken_question::displayable_speech(&line, &scene.own_persona)
        || scene.assigns_self_as_other(&line)
        || scene.unsupported_object(draft, &line).is_some()
        || line.contains(['“', '”', '"'])
    {
        return None;
    }
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":format!("I heard “{cue}.” {line}"),"original":draft})
    );
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text)
}

// A future spoken signal can be discussed without performing it. Keep
// quoted words as player data; the model chooses the listener's response.
// Quoted wording belongs to the player. Keep it separate from a direction
// to use it later and from a line actually spoken on this turn.
fn quoted_signal(text: &str) -> Option<(&str, &str, &str)> {
    let (head, tail) = text.split_once(['“', '"'])?;
    let (word, rest) = tail.split_once(['”', '"'])?;
    let word = word.trim().trim_end_matches(['.', ',', '!']);
    (!word.is_empty()
        && word.len() <= 38
        && word.split_whitespace().count() <= 5
        && word
            .chars()
            .all(|c| c.is_alphabetic() || c == ' ' || c == '-')
        && !rest.contains(['“', '"', '”']))
    .then_some((head, word, rest))
}

fn proposed_signal(text: &str) -> Option<&str> {
    let (head, word, _) = quoted_signal(text)?;
    let clause = head
        .trim_end_matches([' ', ','])
        .rsplit(['.', '!', ';', '?', '\n'])
        .next()?
        .trim()
        .to_lowercase();
    if clause.split_whitespace().any(|w| {
        matches!(
            w,
            "never"
                | "not"
                | "don't"
                | "don’t"
                | "won't"
                | "won’t"
                | "instead"
                | "unless"
                | "pretend"
                | "should"
                | "if"
                | "might"
        )
    }) {
        return None;
    }
    let cue = [
        "wait for me to ",
        "wait until i ",
        "wait till i ",
        "hold off until i ",
        "listen for me to ",
        "wait for the word",
        "listen for the word",
    ]
    .iter()
    .any(|start| {
        clause.rsplit_once(start).is_some_and(|(lead, verb)| {
            (lead.is_empty() || lead.ends_with([' ', ',']))
                && matches!(verb, "" | "say" | "call" | "whisper" | "call out" | "shout")
        })
    });
    cue.then_some(word)
}

// A conditional pause can preview as a rejected bargain because it
// starts with "if". Never override terms involving a transfer or work.
pub(super) fn conditional_pause(terms: &str, draft: &str) -> bool {
    let lower = terms.to_lowercase();
    let Some((condition, instruction)) = lower.split_once(',') else {
        return false;
    };
    condition.starts_with("if you ")
        && matches!(
            instruction.trim(),
            "hold still" | "stay still" | "wait" | "pause" | "stay put" | "hold on"
        )
        && proposed_signal(draft).is_some()
}

pub(super) fn signal_answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let prior = scene.signal_direction.as_ref();
    let retired = prior.is_some_and(|(label, _)| label == "Retire the cue");
    let previous = prior
        .filter(|_| !retired)
        .and_then(|(_, text)| quoted_signal(text))
        .map(|(_, word, _)| word);
    let words = super::named_parties::tokens(draft);
    let has = |w: &str| words.iter().any(|part| part == w);
    let signal = has("cue") || has("signal") || has("word") || has("phrase");
    let quoted = quoted_signal(draft);
    let reminder = prior.is_some()
        && signal
        && (has("remind")
            || has("forgot")
            || has("forgotten")
            || words.windows(2).any(|p| p[0] == "i" && p[1] == "forget")
            || (has("again") && draft.trim_end().ends_with('?')));
    // Use the whole utterance for an indirect counteroffer. A quote alone
    // cannot change a plan, and an actual call belongs to the hearing path.
    let candidate = previous.and(quoted).filter(|(_, word, _)| {
        !reminder
            && !has("if")
            && !has("not")
            && !has("don")
            && !has("never")
            && !has("pretend")
            && !has("heard")
            && spoken_cue(draft).is_none()
            && previous.is_some_and(|old| !old.eq_ignore_ascii_case(word))
    });
    let change = candidate.filter(|(head,_,tail)| {
        let before = head.to_lowercase();
        let switch = has("switch") || has("change") || has("replace");
        let alternative = tail.to_lowercase().contains("instead");
        if (signal || switch || alternative)
            && ["use ", "make it ", "switch to ", "change it to ", "listen for "].iter().any(|v|before.ends_with(v))
            && !draft.trim_end().ends_with('?') && !has("might") {
            return true;
        }
        if !(switch || alternative || signal || has("try") || has("about")) {
            return false;
        }
        let intent = generate(Generation{
            role:Role::Director,
            prompt:format!("The speaker has been asked to listen for the future signal {}. Read the player's whole turn: {}. Are they offering the quoted words as a different signal? Choose propose for a suggested new cue. Choose other for reciting a line, unrelated conversation, a past event, or asking what would happen.",json!(previous),json!(draft)),
            schema:Some(json!({"type":"object","properties":{"intent":{"enum":["propose","other"]}},"required":["intent"],"additionalProperties":false})),
            max_tokens:20,
        }).ok().and_then(|s|serde_json::from_str::<Value>(&s).ok());
        intent.is_some_and(|r| r["intent"] == "propose")
    });
    let retire = words
        .iter()
        .position(|w| {
            matches!(
                w.as_str(),
                "drop" | "forget" | "cancel" | "scrap" | "ditch" | "skip"
            )
        })
        .is_some_and(|at| {
            let object = &words[at + 1..];
            let subject = object.iter().find(|s| {
                !matches!(
                    s.as_str(),
                    "the" | "our" | "that" | "this" | "spoken" | "old" | "special"
                )
            });
            subject.is_some_and(|s| matches!(s.as_str(), "cue" | "signal" | "word" | "phrase"))
        });
    let (label, options) = if previous.is_some()
        && retire
        && !reminder
        && ![
            "if", "might", "should", "maybe", "would", "what", "not", "don", "never", "could",
            "forgot",
        ]
        .iter()
        .any(|v| has(v))
        && !draft.trim_end().ends_with('?')
        && !draft.contains(['“', '"'])
    {
        (
            "Retire the cue",
            [
                "All right. I won't wait for a special word. How do you want to do this?".into(),
                "I'll let that signal go. Would you rather take the lead yourself?".into(),
            ],
        )
    } else if let Some((_, cue, _)) = change {
        (
            "Replace the cue",
            [
                format!("All right, “{cue}” instead. I'll listen for that."),
                format!("“{cue}” it is. I'll let the old one go."),
            ],
        )
    } else if let Some(cue) = proposed_signal(draft) {
        (
            "Discuss a future cue",
            [
                format!(
                    "I'll listen for “{cue}”. Give me a moment to catch it before you move on."
                ),
                format!("I can wait for “{cue}”. If I miss it, will you say it again?"),
            ],
        )
    } else {
        if !reminder {
            let question = super::opening_question::question_for_speaker(&scene.speaker, draft)?
                .to_lowercase();
            let words = super::named_parties::tokens(&question);
            let has = |w: &str| words.iter().any(|part| part == w);
            if !matches!(words.first()?.as_str(), "what" | "which")
                || !(has("cue")
                    || (has("you")
                        && (has("waiting") || has("listen") || has("listening"))
                        && (has("word")
                            || has("hear")
                            || (has("for") && (has("listen") || has("listening"))))))
                || has("did")
                || has("heard")
                || has("if")
            {
                return None;
            }
        }
        if retired {
            (
                "Recall a retired cue",
                [
                    "We dropped the signal. I'm not waiting for a word now.".into(),
                    "You called that off. Do you want to pick a new cue?".into(),
                ],
            )
        } else if let Some(cue) = previous {
            (
                "Recall a proposed cue",
                [
                    format!("You suggested “{cue}”. Is that still the word?"),
                    format!("“{cue}” was the word you proposed. I'll listen for it."),
                ],
            )
        } else if has("word") && has("waiting") && has("you") {
            (
                "Ask for the missing signal",
                [
                    "Which word should I listen for? I don't want to guess.".into(),
                    "Could you give me the word first? I might miss it otherwise.".into(),
                ],
            )
        } else {
            return None;
        }
    };
    let line = select_scene_fact(
        &options,
        format!(
            "You are {}. {} Your priority: {}. Respond to {}. Choose whether to ask for reassurance.",
            scene.speaker, scene.own_persona, scene.disposition, json!(draft)
        ),
        &mut generate,
    )?;
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    );
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some((text, label))
}

// This narrower form also requires wayfinding::spoken_recall_check at the call
// site. Never widen spoken_cue: its words can be repeated on later turns.
pub(super) fn compact_spoken_marker<'a>(draft: &'a str, listeners: &[String]) -> Option<&'a str> {
    if !listeners.is_empty() || draft.chars().any(char::is_control) {
        return None;
    }
    let (_, tail) = draft.split_once(['“', '"'])?;
    let (cue, _) = tail.split_once(['”', '"'])?;
    let cue = cue.trim().trim_end_matches('.').trim_end();
    // The identifier itself must mix letters and digits. A verb followed
    // by a quantity can be a request for work.
    let (label, code) = cue.rsplit_once(' ').unwrap_or(("", cue));
    (cue.len() <= 38
        && label.bytes().all(|c| c.is_ascii_alphabetic())
        && (2..=16).contains(&code.len())
        && code.bytes().all(|c| c.is_ascii_alphanumeric())
        && code.bytes().any(|c| c.is_ascii_digit())
        && code.bytes().any(|c| c.is_ascii_alphabetic()))
    .then_some(cue)
}

const CHECK_MARKER: [&str; 2] = [
    "I heard letters and numbers. Could you repeat the last part more slowly?",
    "I caught a mix of letters and numbers. Would you spell it out so I can check the order?",
];
const HEARD_AGAIN: [&str; 2] = [
    "I heard the same mix of letters and numbers both times.",
    "I caught the same letters and numbers again.",
];

// The host binds these observations to the same latest receipt. A shared
// line alone could have been addressed to a larger audience.
pub(super) fn repeated_marker(
    marker: &str,
    previous: Option<&str>,
    reply: Option<&str>,
    other_witnesses: Option<&[String]>,
) -> bool {
    matches!(other_witnesses, Some([]))
        && reply.is_some_and(|line| CHECK_MARKER.contains(&line) || HEARD_AGAIN.contains(&line))
        && previous.and_then(|line| compact_spoken_marker(line, &[])) == Some(marker)
}

pub(super) fn clarify_marker(
    draft: &str,
    repeated: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // The selector sees no marker, prior dialogue or speaker identity.
    let (options, prompt) = if repeated {
        (
            HEARD_AGAIN,
            "A visitor repeated a phrase. Choose an acknowledgment without quoting it.",
        )
    } else {
        (
            CHECK_MARKER,
            "A visitor asked what you heard. Choose how to check the wording without repeating it.",
        )
    };
    let options = options.map(str::to_owned);
    let line = select_scene_fact(&options, prompt.into(), &mut generate)?;
    // Only the line is spoken. The host needs the exact input to check the turn.
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    );
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text)
}

/// Reply as the witness, never as the performer. A previous private
/// demonstration is unavailable when the audience changes.
pub(super) fn cue_recall(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    if !draft.trim_end().ends_with('?') {
        return None;
    }
    let question =
        super::opening_question::question_for_speaker(&scene.speaker, draft).map(str::to_lowercase);
    let options = if question.as_deref().is_some_and(|q| {
        [
            "what shape did i ",
            "which shape did i ",
            "what shape was i ",
            "what did i trace",
            "what did i sketch",
        ]
        .iter()
        .any(|p| q.starts_with(p))
    }) {
        let motion = scene.last_shared_movement.as_deref()?;
        if !["you traced ", "you sketched ", "you drew ", "you outlined "]
            .iter()
            .any(|p| motion.starts_with(p))
        {
            return None;
        }
        [
            format!("I saw that {motion}. What should it mean?"),
            format!("From here, {motion}. Is that the cue you want me to watch for?"),
        ]
    } else {
        let cue = if let Some((word, _)) = spoken_cue(draft).filter(|(_, q)| !q.is_empty()) {
            Some(word)
        } else if question.as_deref().is_some_and(cue_follow_up) {
            witnessed_cue(scene)
        } else {
            return None;
        };
        if let Some(cue) = cue {
            if question.is_some()
                && scene
                    .shared_cue_context
                    .first()
                    .is_some_and(|s| spoken_cue(s).is_none())
            {
                if let Some(text) = cue_next_question(scene, draft, cue, &mut generate) {
                    return Some(text);
                }
            }
            [
                format!("I heard “{cue}.” Did I catch that at the right moment?"),
                format!("“{cue}” reached me. I can't tell you who else heard it."),
            ]
        } else if question.as_deref().is_some_and(|q| {
            q.ends_with("that time")
                || q.ends_with("just then")
                || q.ends_with("just now")
                || q.starts_with("what did you hear me ")
                || q.starts_with("what did i whisper")
                || q.starts_with("which word did i ")
        }) && !scene.recent.is_empty()
        {
            [
                "I can't place that sound. Would you try it again while I listen?".into(),
                "Which moment do you mean? I don't want to guess what you said.".into(),
            ]
        } else {
            return None;
        }
    };
    let line = select_scene_fact(
        &options,
        format!(
            "Speak as {}. {} Choose how to answer {} from your own observation only.",
            scene.speaker,
            scene.own_persona,
            json!(draft)
        ),
        &mut generate,
    )?;
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    );
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text)
}

/// A requested test does not establish its result. Link to the speaker's
/// own offer only if it was shared with everyone being addressed now.
pub(super) fn follow_offer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, _, offer) = scene
        .personal_words
        .as_ref()
        .filter(|_| scene.pending_suggestion)?;
    let aim = WayfindingScene::stated_outcome(draft)?;
    let request = draft.trim()[aim.len()..].trim_matches(|c: char| !c.is_alphanumeric());
    let shared = named_parties::tokens(offer);
    let terms = named_parties::tokens(request);
    if !terms.iter().any(|w| {
        w.len() >= 4
            && shared.contains(w)
            && !matches!(
                w.as_str(),
                "that"
                    | "your"
                    | "with"
                    | "what"
                    | "would"
                    | "when"
                    | "could"
                    | "from"
                    | "this"
                    | "have"
                    | "will"
                    | "they"
            )
    }) || terms.iter().any(|w| {
        matches!(
            w.as_str(),
            "won"
                | "never"
                | "not"
                | "instead"
                | "stop"
                | "leave"
                | "cancel"
                | "refuse"
                | "unless"
                | "don"
        )
    }) {
        return None;
    }
    let prompt=format!("You are {}. {} Your suggestion: {}. Their aim: {}. Request: {}. Invite the visitor to watch for something specific, ask for a change, or refuse. Speak as I and call them you. Do not report a result.",scene.speaker,scene.own_persona,json!(offer),json!(aim),json!(request));
    let raw=generate(Generation{
        role:Role::Narrator,prompt:prompt.clone(),max_tokens:75,
        schema:Some(json!({"type":"object","additionalProperties":false,
            "properties":{"text":{"type":"string","pattern":r"^(I'd |I could |Could you |Would you |Please |I need |I can't |I'd rather |Can you )[A-Za-z][^.!?\n]{6,132}[.!?]$"}},
            "required":["text"]})),
    }).ok()?;
    let line = spoken_question::spoken_reply(&raw, draft, &scene.speaker).filter(|s| {
        !scene.assigns_self_as_other(s) && scene.unsupported_object(draft, s).is_none()
    });
    if let Some(answer) =
        line.and_then(|s| accepted_words(draft, s, Some(*source), profile, &checked))
    {
        return Some(answer);
    }
    let scope = offer.split(['.', '!', '?']).next()?.trim();
    let options = [
        format!("I'd try it. When I said “{scope}”, what did you picture watching for?"),
        format!("I'd like to switch roles. I said “{scope}”, but could you show me first?"),
        "I need to know what counts as a change before I try that. What should I watch for?"
            .to_owned(),
    ];
    let chosen = select_scene_fact(&options, prompt, &mut generate)?;
    accepted_words(draft, chosen.clone(), Some(*source), profile, &checked)
}

// An unquoted “my …” in a witness's reply now belongs to the
// witness. Catch accidental transfers from a heard first-person line.
fn borrowed_possession(source: &str, speech: &str) -> bool {
    let owned = |s: &str| {
        let words = s
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>();
        words
            .windows(2)
            .filter(|pair| pair[0] == "my")
            .map(|pair| pair[1].clone())
            .collect::<Vec<_>>()
    };
    let from = owned(source);
    owned(speech).iter().any(|word| from.contains(word))
}

pub(super) fn interpret(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if let Some(line) = describe_tool_use(scene, draft, &mut generate)
        .or_else(|| describe_current_place(scene, draft, &mut generate))
    {
        return accepted_words(draft, line, None, profile, &checked);
    }
    let tokens: Vec<_> = draft
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let has = |set: &[&str]| tokens.iter().any(|word| set.contains(&word.as_str()));
    let asks = has(&["you", "your", "yourself"]) || tokens.first().is_some_and(|w| w == "please");
    let expresses = has(&[
        "word",
        "words",
        "mean",
        "meant",
        "choose",
        "choice",
        "rather",
        "prefer",
        "name",
        "call",
        "title",
        "describe",
        "explain",
        "yourself",
        "speak",
        "label",
        "caption",
        "like",
        "say",
        "tell",
        "think",
        "draw",
        "drew",
        "introduce",
        "read",
        "repeat",
        "quote",
    ]);
    // The player can propose a job and offer to be the messenger themselves.
    // Their own later speech clause does not ask this witness to repeat anyone.
    let lower = draft.to_lowercase();
    if let Some(split) = [
        " while i ",
        " and i ",
        " so i ",
        " while i'll ",
        " then i'll ",
    ]
    .iter()
    .filter_map(|s| lower.find(s))
    .min()
    {
        let request = &lower[..split];
        let player_part = &lower[split..];
        // A request to choose or say something can itself be a job.
        // Let the work interpreter decide both parts before a witnessed
        // quotation supplies an answer to a question nobody asked.
        if player_part.starts_with(" while i ")
            && request.split_whitespace().any(|w| w == "you")
            && !super::division::past_question(draft, &scene.speaker)
            && !["could you see ", "could you hear ", "do you remember "]
                .iter()
                .any(|lead| request.contains(lead))
            && !player_part.split_whitespace().nth(2).is_some_and(|word| {
                matches!(word, "was" | "did" | "had" | "went" | "watched" | "stood")
            })
        {
            return None;
        }
        if ["would you", "could you", "will you", "can you"]
            .iter()
            .any(|s| request.contains(s))
            && ![
                " tell ",
                " say ",
                " repeat ",
                " explain ",
                " describe ",
                " choose ",
                " prefer ",
                " rather ",
            ]
            .iter()
            .any(|s| request.contains(s))
            && [
                " tell ",
                " ask ",
                " let ",
                " say ",
                " explain ",
                " share ",
                " report ",
            ]
            .iter()
            .any(|s| player_part.contains(s))
        {
            return None;
        }
    }
    let heard = scene.personal_words.as_ref();
    // A leading question can assume an attempt. Answer from the shared
    // proposal, not that assumption. Leave real trials to their result path.
    if scene.pending_suggestion
        && draft.contains('?')
        && has(&["you", "it", "that"])
        && has(&[
            "happened",
            "worked",
            "tried",
            "attempted",
            "result",
            "outcome",
            "went",
        ])
        && !has(&["if", "would", "could", "suppose", "might"])
    {
        let (source, _, offer) = heard?;
        let idea = offer.split(['.', '?', '!']).next()?.trim();
        let blocked = idea.to_lowercase().replace('’', "'");
        let replies = if blocked.starts_with("i can't ") || blocked.starts_with("i cannot ") {
            [
                format!("I said “{idea}”. That's what stopped me. Could we change that part?"),
                format!("I can only tell you the problem: “{idea}”. What could we try instead?"),
                format!("“{idea}” was my objection. I don't have a result for you."),
            ]
        } else {
            [
                format!("I said “{idea}”. That's an idea, not a result. What should we watch for?"),
                format!("We discussed “{idea}”. Do you want to try it together and see?"),
                format!("I can tell you what I proposed: “{idea}”. I can't say how it turned out."),
            ]
        };
        let prompt = format!("As {} ({}) answer {}. You discussed a method. There is no witnessed result. Choose how to respond.",scene.speaker,scene.disposition,json!(draft));
        let answer = select_scene_fact(&replies, prompt, &mut generate)?;
        return accepted_words(draft, answer.clone(), Some(*source), profile, &checked);
    }
    if !asks || !(expresses || heard.is_some() && draft.contains('?')) {
        return None;
    }
    // A word such as "say" may instead be part of a proposed job, movement
    // or question about evidence. Preserve the other interpreters in that case.
    let context = heard
        .map(|(_, who, words)| format!("{who} said: {words}"))
        .unwrap_or_default();
    let modes = if heard.is_some() {
        vec!["own", "answer", "other"]
    } else {
        vec!["own", "other"]
    };
    let classify = Generation {
        role: Role::Director,
        prompt: format!("Choose the visitor's intention. Own = asks THIS speaker to express their own meaning, name or preference. Answer = asks this speaker to respond to another person's earlier words. Other = practical advice, a physical job, another person's intentions or unrelated discussion. Speaker: {}. Earlier words shared here: {}. Visitor: {}", scene.speaker, context, json!(draft)),
        max_tokens: 25,
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":modes}},"required":["kind"]})),
    };
    let direct_meaning = tokens.windows(2).any(|pair| {
        matches!(
            (pair[0].as_str(), pair[1].as_str()),
            ("you", "mean")
                | ("you", "meant")
                | ("your", "interpretation")
                | ("your", "preference")
        )
    });
    let asks_to_revoice = heard.is_some_and(|(_, name, _)| name != &scene.speaker)
        && has(&[
            "introduce",
            "repeat",
            "recount",
            "quote",
            "read",
            "announce",
            "say",
            "tell",
        ])
        && has(&[
            "she", "he", "they", "their", "her", "his", "heard", "earlier", "words", "choice",
            "chose", "picked",
        ]);
    let kind = if direct_meaning {
        "own".into()
    } else if asks_to_revoice {
        "answer".into()
    } else {
        let raw = generate(classify).ok()?;
        serde_json::from_str::<Value>(&raw).ok()?["kind"]
            .as_str()?
            .to_owned()
    };
    let basis = match kind.as_str() {
        "own" => None,
        "answer" => Some(heard?.0),
        _ => return None,
    };
    // With just the reply, a short follow-up can elicit the same
    // preamble again. Supply both sides of this witnessed exchange.
    // Neither side is available across a newly widened audience.
    if let Some((_, who, words)) = heard.filter(|(_, who, _)| {
        (basis.is_some() || direct_meaning)
            && who == &scene.speaker
            && draft.trim().ends_with('?')
            && !draft.trim_end_matches(['?', ' ']).contains('?')
    }) {
        if let Some(question) = scene.witnessed_prompt.as_deref() {
            let topic = question.split_whitespace().collect::<Vec<_>>().join(" ");
            let initial = opening_question::question_for_speaker(who, &topic)
                .unwrap_or(&topic)
                .trim_end_matches('?');
            let prompt = format!(
                "You are {who}. {} The visitor wants to hear the rest of your answer to “{initial}?” Give just one short line about that subject in your own voice.",
                scene.own_persona,
            );
            let retry = format!(
                "You are {who}. {} The original subject was {}. {} Your visitor asks {}. Add one new detail about why it matters to you. Speak in first person.",
                scene.own_persona, json!(initial), json!(words), json!(draft),
            );
            // For a follow-up which supplies a detail of its own,
            // make the new question the focus of both generations.
            let specific = format!(
                "You are {who}. {} You said {} in response to {}. Now the visitor asks {}. Answer this NEW question directly as yourself. Use a concrete detail. What can you do or why can't you?",
                scene.own_persona, json!(words), json!(initial), json!(draft),
            );
            let handoff = has(&["need", "help"])
                && has(&["me", "my"])
                && !draft.trim().trim_end_matches('?').contains(['.', '!', ';'])
                && scene.division.is_none();
            let suggestion = format!(
                "Your part: {}. Your partner asks {}. Give them one specific small movement to help you. Refer to a concrete detail of your part. Keep it short. Your situation: {}",
                json!(words), json!(draft), scene.own_persona,
            );
            let directions = if handoff {
                [suggestion, specific]
            } else if direct_meaning
                || draft.contains(['!', ';'])
                || !has(&["tell", "say", "share"])
                || has(&["could", "would", "will", "can"])
            {
                [specific, retry]
            } else {
                [prompt, retry]
            };
            for instruction in directions {
                if let Some(line) = free_voice::spoken_reply(who, draft, instruction, &mut generate)
                    .filter(|line| {
                        !witness_voice::same_statement(words, line)
                            && !scene.assigns_self_as_other(line)
                            && !spoken_question::echoes_player(draft, line)
                            && !spoken_question::echoes_player(question, line)
                            && scene.unsupported_object(draft, line).is_none()
                    })
                {
                    return accepted_words(draft, line, basis, profile, &checked);
                }
            }
        }
    }
    let history = heard.filter(|_|basis.is_some()).map(|(_,who,words)| {
        if who == &scene.speaker {format!("Earlier you said: {words}")}
        else {format!("You were there when {who} said: {words}. The words were theirs. You may use what you heard.")}
    }).unwrap_or_default();
    let prompt = format!(
        "You are {} at {}. {} {}\nSomeone has come to talk with you: {}\nSpeak in the first person. Give a short, concrete reply. A specific shape, place or name is easier to use than a lesson or metaphor. Answer their actual question aloud. Only speak for yourself.",
        scene.speaker, scene.here, scene.own_persona, history, json!(draft)
    );
    // Generate a spoken line rather than a JSON explanation of the classifier.
    // The opening constraint discourages narrator stage directions; the content
    // and even whether to voice a preference remain the speaker's choices.
    let generation = Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 80,
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"text":{"type":"string","pattern":r"^(I |My |It |To me, |For me, |The |I'd |I'll |I'm |I'd rather |She |He |They |That's |Let |We |Maybe |Please |No, |Yes, )[A-Za-z][^.!?\n]{4,123}[.!?]$"}},
            "required":["text"]})),
    };
    let other = heard.filter(|(_, who, _)| basis.is_some() && who != &scene.speaker);
    let line = if let Some((_, who, words)) = other.filter(|_| asks_to_revoice) {
        witness_voice::answer(scene, draft, who, words, &mut generate)?
    } else {
        let mut request = generation;
        let mut first = None;
        for _ in 0..2 {
            let raw = generate(request.clone()).ok()?;
            let spoken = spoken_question::spoken_reply(&raw, draft, &scene.speaker)?;
            if basis.is_some()
                && heard.is_some_and(|(_, who, words)| {
                    who == &scene.speaker && witness_voice::same_statement(&spoken, words)
                })
            {
                request.prompt.push_str(" That is what you said before. Address what they just asked with one new detail.");
                continue;
            }
            if let Some((_, name, _)) =
                other.filter(|(_, _, original)| borrowed_possession(original, &spoken))
            {
                request.prompt.push_str(&format!(" In the earlier quote, ‘my’ means {name}'s. Refer to it as theirs. Explain what YOU hoped would happen, in fresh words."));
                continue;
            }
            if scene.assigns_self_as_other(&spoken) {
                request
                    .prompt
                    .push_str(" Speak as yourself using I, not your name.");
                continue;
            }
            if let Some(object) = scene.unsupported_object(draft, &spoken) {
                request.prompt.push_str(&format!(" There is no source for {object:?}. Use only the shared evidence {} and this question. Admit uncertainty if needed.",json!(scene.evidence)));
                continue;
            }
            first = Some(spoken);
            break;
        }
        let first = first?;
        if let Some((_, who, words)) =
            other.filter(|(_, _, words)| witness_voice::same_statement(words, &first))
        {
            witness_voice::answer(scene, draft, who, words, &mut generate)?
        } else {
            first
        }
    };
    accepted_words(draft, line, basis, profile, &checked)
}

// A question about a past journey must not start a new visit. Only the
// speaker's own route is available here, never a bystander's movement.
pub(super) fn trip_account(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let question = draft.trim().strip_suffix('?')?;
    let question = question
        .split_once(',')
        .filter(|(name, _)| {
            scene.speaker.eq_ignore_ascii_case(name)
                || scene
                    .speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| first.eq_ignore_ascii_case(name))
        })
        .map_or(question, |(_, rest)| rest.trim());
    if question.contains(['.', '!', '?', ';', ',', '\n']) {
        return None;
    }
    // Match a question about our own finished journey, not an object
    // we brought along, another visitor, a proposal, or a destination.
    let terms = named_parties::tokens(question);
    let mut words = terms.iter().map(String::as_str).collect::<Vec<_>>();
    let here = named_parties::tokens(&scene.here);
    if !here.is_empty() {
        let place: Vec<_> = here.iter().map(String::as_str).collect();
        if let Some(i) = words.windows(place.len()).position(|w| w == place) {
            words.splice(i..i + place.len(), ["here"]);
        }
    }
    let q = match words.as_slice() {
        ["how" | "where", rest @ ..] => rest,
        other => other,
    };
    let ["did", "you" | "we", "come" | "get" | "travel" | "arrive" | "reach", rest @ ..] = q else {
        return None;
    };
    let dest = rest
        .strip_suffix(&["with", "me"])
        .or_else(|| rest.strip_suffix(&["together"]))
        .unwrap_or(rest);
    if !(matches!(
        dest,
        ["here"] | ["to" | "at", "here"] | ["to" | "at", "the", "here"]
    ) || dest.is_empty() && !rest.is_empty()
        || words.first() == Some(&"where") && dest == ["from"])
    {
        return None;
    }
    let fact = if let Some(from) = &scene.shared_trip_from {
        format!("You and I came here together from {from}. Tell me where we came from. Use we.")
    } else if scene.here_since_opening {
        "You were already here before this conversation. You have stayed in this place all along. Speak about yourself alone.".into()
    } else {
        return None;
    };
    let direct = if scene.shared_trip_from.is_some() && words.first() == Some(&"did") {
        format!(
            "You are {}. Your companion asks {}. Confirm the shared trip in the past tense in one short sentence. Speak directly as one of the two travelers.",
            scene.speaker,
            json!(draft)
        )
    } else {
        format!(
            "In the voice of {}, describe your own whereabouts in a short sentence. Stay in character. {fact}",
            scene.speaker
        )
    };
    for prompt in [
        format!(
            "You are {} at {}. {} I ask you: {} Answer me directly in one short past-tense sentence. Fact: {fact}",
            scene.speaker,
            scene.here,
            scene.own_persona,
            json!(draft)
        ),
        format!(
            "Question: {}. Speak as {}. {fact} State that fact in your own words, first person, very short.",
            json!(draft),
            scene.speaker
        ),
        direct,
    ] {
        let Some(answer) = free_voice::spoken_reply(&scene.speaker, draft, prompt, &mut generate)
        else {
            continue;
        };
        let line = answer.split_inclusive(['.', '!', '?']).next()?.trim();
        let tokens = named_parties::tokens(line);
        let has = |word: &str| tokens.iter().any(|w| w == word);
        if line.ends_with('?')
            || scene.assigns_self_as_other(line)
            || scene.unsupported_object(&fact, line).is_some()
        {
            continue;
        }
        if let Some(from) = &scene.shared_trip_from {
            let origin = has("from") && line.to_lowercase().contains(&from.to_lowercase());
            // A direct confirmation needn't repeat the name of the place.
            // A different departure point still cannot be volunteered.
            let confirms = words.first() == Some(&"did")
                && !has("from")
                && (has("together") || has("yes") || has("did"));
            if !(has("we") || has("you") && has("i"))
                || !(origin || confirms)
                || has("no")
                || has("never")
                || has("alone")
                || has("not")
                || has("t")
            {
                continue;
            }
        } else if !has("i")
            || !(has("already") || has("stayed") || has("been") || has("was"))
            || !(has("here") || line.to_lowercase().contains(&scene.here.to_lowercase()))
            || has("together")
            || tokens.windows(2).any(|pair| {
                matches!(pair[0].as_str(), "i" | "we")
                    && matches!(
                        pair[1].as_str(),
                        "came" | "arrived" | "walked" | "traveled" | "travelled"
                    )
            })
            || has("scene")
            || tokens.windows(2).any(|pair| {
                matches!(pair[0].as_str(), "was" | "wasn" | "been")
                    && matches!(pair[1].as_str(), "not" | "t")
            })
        {
            continue;
        }
        if let Some(reply) = accepted_words(draft, line.into(), None, profile, &checked) {
            return Some(reply);
        }
    }
    None
}

pub(super) fn scheduled_arrival_answer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (traveler, is_traveler) = scene.witnessed_scheduled_arrival.as_ref()?;
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['.', '!', '?', ';', '\n']) {
        return None;
    }
    let lower = question.to_lowercase();
    let query = lower
        .split_once(',')
        .filter(|(prefix, _)| {
            prefix.eq_ignore_ascii_case(&scene.speaker)
                || scene
                    .speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|name| prefix.eq_ignore_ascii_case(name))
        })
        .map_or(lower.as_str(), |(_, tail)| tail.trim());
    let words: Vec<_> = query
        .split(|ch: char| !ch.is_alphabetic())
        .filter(|part| !part.is_empty())
        .collect();
    if !matches!(
        words.first().copied(),
        Some("who" | "what" | "did" | "can" | "could" | "were")
    ) || !words.iter().any(|word| {
        matches!(
            *word,
            "arrive" | "arrived" | "arrival" | "reach" | "reached"
        )
    }) {
        return None;
    }
    let options = if *is_traveler {
        vec![
            "I made the trip. Ask me about what I found when I arrived.".into(),
            "I arrived before we spoke. I can tell you what I saw when I got there.".into(),
        ]
    } else {
        vec![
            format!("I saw {traveler} arrive. That's all I saw of the trip."),
            format!("{traveler} arrived while I was there. I can't speak for what happened along the way."),
        ]
    };
    let selected = select_scene_fact(
        &options,
        format!("You are {}. Your outlook is {}. The player asks {}. Choose a firsthand answer from the numbered lines:", scene.speaker, scene.own_persona, json!(draft)),
        &mut generate,
    )?;
    accepted_words(draft, selected.clone(), None, profile, checked)
}

/// After a shared preference, the visitor can offer their own part
/// and check whether the speaker's part would be possible. Keep the
/// two roles separate and don't narrate the proposed work as completed.
pub(super) fn discuss_roles(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, who, earlier) = scene.personal_words.as_ref()?;
    if who != &scene.speaker || scene.division.is_some() || earlier.ends_with('?') {
        return None;
    }
    let (setup, question) = draft
        .trim()
        .strip_suffix('?')?
        .rsplit_once(['.', '!', ';', '\n'])?;
    if setup.contains(['?', '.', '!', '"', '“', '”'])
        || !named_parties::tokens(setup).windows(2).any(|pair| {
            pair[0] == "i" && matches!(pair[1].as_str(), "will" | "ll" | "could" | "can")
        })
        || !matches!(
            named_parties::tokens(question)
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice(),
            ["can" | "could", "you", _, ..]
        )
    {
        return None;
    }
    let details = named_parties::tokens(question);
    let role = named_parties::tokens(setup);
    let context = format!("{earlier} {draft}");
    let request = format!("{}?", question.trim());
    for prompt in [
        format!("Your earlier preference: {}. A partner will do this part: {}. They ask about YOUR part: {}. What could you do? Answer in one short sentence with a concrete possibility, not a completed action.", json!(earlier), json!(setup), json!(request)),
        format!("Someone asks: {}. In one sentence say how you could help with their new plan. Your previous idea was {}. Build on it. No one has acted yet.", json!(request), json!(earlier)),
        format!("Earlier: {}. Your friend asks: {} In a few words say how you might help. Begin with I could.", json!(earlier), request),
        format!("You're still planning. Your friend wants to know: {} Answer in one sentence. What would you try? {}", request, scene.own_persona),
    ] {
        let Some(line) = free_voice::spoken_reply(who, draft, prompt, &mut generate) else {
            continue;
        };
        let line = line.split_inclusive(['.', '?', '!']).next()?.trim();
        let tokens = named_parties::tokens(line);

        // Do not let the answer appropriate the player's proposed role.
        if role.windows(2).any(|pair| pair[0] != "i" && pair[1].len() >= 3 &&
            !details.contains(&pair[1]) && tokens.windows(2).any(|p| p == pair)) {
            continue;
        }
        // A speaker cannot infer they moved to the player's position.
        if role.iter().any(|w| w.len() >= 4 && !details.contains(w)
            && !matches!(w.as_str(), "will" | "then" | "could" | "instead")
            && !named_parties::tokens(earlier).contains(w)
            && tokens.contains(w) && !tokens.iter().any(|w| w == "you"))
        {
            continue;
        }
        // Only the speaker can describe their own ability. Do not
        // accept a direction to the player or a report of completion.
        if !tokens.windows(2).any(|w| w[0] == "i" &&
            matches!(w[1].as_str(), "could" | "would" | "might" | "can" | "need" | "d"))
            || !details.iter().any(|w| w.len() >= 4 && w != "could" && tokens.contains(w))
            || scene.assigns_self_as_other(line)
            || spoken_question::echoes_player(draft, line)
            || scene.unsupported_object(&context, line).is_some()
            || witness_voice::same_statement(earlier, line)
            || line.ends_with('?')
        {
            continue;
        }
        return accepted_words(draft, line.to_owned(), Some(*source), profile, checked);
    }
    None
}

fn accepted_words(
    draft: &str,
    line: String,
    basis: Option<u64>,
    profile: &str,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (label, expected) = if basis.is_some() {
        ("Answer the choice you heard", "Answered a witnessed choice")
    } else {
        ("Give them the floor", "In their own words")
    };
    let text = format!(
        "Open scene: {}",
        json!({
            "act":"respond","original":draft,"line":line,"personal_words":{"answering":basis}
        })
    );
    if text.len() > locallore::contracts::MAX_TEXT_BYTES
        || checked(&text, label).as_deref() != Some(expected)
    {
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

fn describe_tool_use(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.trim().strip_suffix('?')?.to_lowercase();
    let text = question
        .split_once(',')
        .filter(|(name, _)| {
            *name == scene.speaker.to_lowercase()
                || scene
                    .speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| *name == first.to_lowercase())
        })
        .map_or(question.as_str(), |(_, text)| text)
        .trim();
    if text.contains(['?', '!', '.', '\n', ';']) {
        return None;
    }
    let terms: Vec<_> = text
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .collect();
    if !matches!(
        terms.as_slice(),
        [
            "how" | "what",
            "can" | "could" | "would",
            "i" | "we" | "you",
            "use",
            ..
        ] | ["what", "can" | "could", "i" | "we", "do", "with", ..]
    ) {
        return None;
    }

    let mut facts = Vec::new();
    for (name, uses) in &scene.props {
        let name_words: Vec<_> = name
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|term| !term.is_empty())
            .map(str::to_lowercase)
            .collect();
        if !name_words.is_empty()
            && terms.windows(name_words.len()).any(|words| {
                words
                    .iter()
                    .copied()
                    .eq(name_words.iter().map(String::as_str))
            })
        {
            facts.extend(tool_facts(name, uses));
        }
    }
    facts.truncate(6);
    select_scene_fact(
        &facts,
        format!(
            "You are {} in {}. The visitor asks: {}. Choose a use of the named tool that answers the question. No test has happened. Choose the number from these shared facts:",
            scene.speaker, scene.here, json!(draft),
        ),
        generate,
    )
    .cloned()
}

fn tool_facts<'a>(name: &'a str, uses: &'a [String]) -> impl Iterator<Item = String> + 'a {
    uses.iter()
        .take(2)
        .filter(|action| !action.contains(['?', '!', '“', '”', '"']))
        .map(|action| {
            format!(
                "The {} can {}.",
                name.to_lowercase(),
                action.trim_end_matches('.').to_lowercase()
            )
        })
}

// A rehearsal of an explanation is speech about what this person can see.
// A selected authored detail cannot establish that a visitor was told or moved.
fn describe_current_place(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.trim().to_lowercase();
    let here = scene.here.to_lowercase();
    let mentions_here = [
        "this place",
        "where we are",
        "this room",
        "what happens here",
        "what we do here",
    ]
    .iter()
    .any(|subject| question.contains(subject))
        || (!here.is_empty() && question.contains(&format!("the {here}")));
    let asks_for_an_example = [
        "how would you explain",
        "how would you describe",
        "how could you describe",
        "how might you explain",
        "would you point out",
        "would you show",
    ]
    .iter()
    .any(|request| question.contains(request));
    if !question.ends_with('?') || !mentions_here || !asks_for_an_example {
        return None;
    }

    let explaining = question.contains(" explain ") || question.contains(" describe ");
    let mut facts = Vec::new();
    // Practical objects are already approved for the speaker's current place.
    // The listed affordance is possible here. The reply does not perform it.
    for (name, uses) in scene.props.iter().take(2) {
        facts.extend(tool_facts(name, uses));
    }
    let useful_affordances = facts.len();
    for line in scene
        .current_place
        .iter()
        .chain(&scene.opening_evidence)
        .chain(&scene.evidence)
        .flat_map(|evidence| opening_sentences(evidence))
        .filter(|line| {
            line.starts_with("The ") || line.starts_with("A ") || line.starts_with("An ")
        })
    {
        if !facts.iter().any(|fact| fact == line) {
            facts.push(line.to_owned());
        }
        if facts.len() >= 6 {
            break;
        }
    }
    // Explain what this place does using something an author said a person can
    // use here. The opening's passing details can still answer what to point out.
    if useful_affordances > 1 || (explaining && useful_affordances > 0) {
        facts.truncate(useful_affordances);
    }
    if facts.len() > 1 {
        if let Some((_, speaker, previous)) = &scene.personal_words {
            if speaker == &scene.speaker {
                let alternate: Vec<_> = facts
                    .iter()
                    .filter(|fact| !previous.contains(fact.as_str()))
                    .cloned()
                    .collect();
                if !alternate.is_empty() {
                    facts = alternate;
                }
            }
        }
    }
    let fact = select_scene_fact(
        &facts,
        format!(
            "You are {} in {}. The visitor asks for your example of how to introduce this place: {}. Select the most useful thing in the current scene to point out. Choose a detail that helps explain what the place does. Choose the number from these shared facts:",
            scene.speaker, scene.here, json!(draft),
        ),
        generate,
    )?;
    let introduction = if explaining {
        "I’d show them how we use what’s here."
    } else {
        "I’d point this out."
    };
    Some(format!("{introduction} {fact}"))
}

fn select_scene_fact<'a>(
    facts: &'a [String],
    prompt: String,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<&'a String> {
    if facts.is_empty() {
        return None;
    }
    let choices = facts
        .iter()
        .enumerate()
        .map(|(number, fact)| json!({"choice": number, "detail": fact}))
        .collect::<Vec<_>>();
    let generated = generate(Generation {
        role: Role::Narrator,
        prompt: format!(
            "{prompt} {}. Return only a choice number in JSON.",
            json!(choices)
        ),
        max_tokens: 24,
        schema: Some(json!({
            "type": "object", "additionalProperties": false,
            "properties": { "choice": { "enum": (0..facts.len()).collect::<Vec<_>>() } },
            "required": ["choice"],
        })),
    })
    .ok()?;
    let chosen = serde_json::from_str::<Value>(&generated).ok()?["choice"].as_u64()?;
    facts.get(usize::try_from(chosen).ok()?)
}

#[cfg(test)]
mod marker_hearing_tests {
    use super::*;

    #[test]
    fn current_marker_is_direct_only_and_does_not_expand_quotation_or_signal_rules() {
        for draft in [
            "I whisper, “Beacon a1b2c3d4.” What did you hear?",
            r#"I say, "K9." What did I say?"#,
            r#"I say, "Bell B1234567". What could you hear?"#,
        ] {
            assert!(compact_spoken_marker(draft, &[]).is_some());
            assert!(compact_spoken_marker(draft, &["second".into()]).is_none());
            assert!(spoken_cue(draft).is_none());
            assert!(quoted_signal(draft).is_none());
        }
        assert!(spoken_cue("I whisper, “Blue copper lantern.” What did you hear?").is_some());
        for code in [
            "Bring 2",
            "Bring 12",
            "Bell 01234567",
            "Blue copper lantern",
            "1234",
            "A3 B4",
            "A2; open the door",
            "A2\n",
            "abc_",
            "A1!",
            "A1234567890123456",
            "X1 and Y2",
            "X7@example.test",
        ] {
            let draft = format!("I whisper, “{code}.” What did you hear?");
            assert!(compact_spoken_marker(&draft, &[]).is_none(), "{code}");
        }
    }

    #[test]
    fn only_the_immediately_shared_direct_marker_can_repeat() {
        let current = "Beacon a1b2";
        let same = Some(r#"I say, "Beacon a1b2". What did you hear?"#);
        let alone: Option<&[String]> = Some(&[]);
        for answer in CHECK_MARKER.into_iter().chain(HEARD_AGAIN) {
            assert!(repeated_marker(current, same, Some(answer), alone));
        }
        let reply = Some(CHECK_MARKER[0]);
        for previous in [
            None,
            Some("Where are we?"),
            Some("I say, “Beacon A1B2.” What did you hear?"),
            Some("I say, “Beacon a1b3.” What did you hear?"),
            Some("I say, “Bell a1b2.” What did you hear?"),
        ] {
            assert!(!repeated_marker(current, previous, reply, alone));
        }
        assert!(!repeated_marker(current, same, None, alone));
        assert!(!repeated_marker(current, same, Some("What now?"), alone));
        assert!(!repeated_marker(current, same, reply, None));
        assert!(!repeated_marker(
            current,
            same,
            reply,
            Some(&["other".into()])
        ));
    }

    #[test]
    fn repetition_acknowledges_without_another_question_or_quoted_identifier() {
        let draft = "I whisper, “Beacon a1b2.” What did you hear?";
        for (choice, expected) in HEARD_AGAIN.iter().enumerate() {
            let text = clarify_marker(draft, true, |r| {
                assert!(!r.prompt.contains("Beacon") && !r.prompt.contains("a1b2"));
                Ok(json!({"choice":choice}).to_string())
            })
            .unwrap();
            let line: Value =
                serde_json::from_str(text.strip_prefix("Open scene: ").unwrap()).unwrap();
            assert_eq!(
                line,
                json!({"act":"respond","line":expected,"original":draft})
            );
            assert!(!expected.contains(['?', '1', '2']) && !expected.contains("Beacon"));
        }
        assert!(clarify_marker(draft, true, |_| Err(Fallback::Busy)).is_none());
    }

    #[test]
    fn hearing_selector_cannot_emit_the_marker_or_create_an_action() {
        let draft = "I whisper, “Lantern m3k72x.” What did you hear?";
        for choice in 0..2 {
            let text = clarify_marker(draft, false, |r| {
                assert!(!r.prompt.contains("Lantern") && !r.prompt.contains("m3k72x"));
                assert_eq!(
                    r.schema.unwrap()["properties"]["choice"]["enum"],
                    json!([0, 1])
                );
                Ok(json!({"choice":choice}).to_string())
            })
            .unwrap();
            let line: Value =
                serde_json::from_str(text.strip_prefix("Open scene: ").unwrap()).unwrap();
            let answer = line["line"].as_str().unwrap();
            assert!(answer.contains("letters and numbers"));
            assert!(
                answer.ends_with('?') && !answer.contains("Lantern") && !answer.contains("m3k72x")
            );
            assert_eq!(
                line,
                json!({"act":"respond","line":answer,"original":draft})
            );
        }
        for raw in [
            "{}",
            "unparsed",
            r#"{"choice":-1}"#,
            r#"{"choice":2}"#,
            r#"{"choice":"0"}"#,
        ] {
            assert!(clarify_marker(draft, false, |_| Ok(raw.to_owned())).is_none());
        }
        assert!(clarify_marker(draft, false, |_| Err(Fallback::Busy)).is_none());
    }
}
