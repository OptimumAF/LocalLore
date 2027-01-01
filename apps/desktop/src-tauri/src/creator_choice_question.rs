//! Two ordinary questions need different evidence. A resident owns their
//! next preference. A limitation on observation comes from shared scene facts.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

/// A relayed preference and a practical question have different speakers. Keep
/// the source attribution while answering the question as the receiving character.
fn answer_after_report(
    scene: &WayfindingScene,
    claim: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt =
        format!(
        "You are {} at {}. Your role: {}. The visitor reports this other person's preference: {}. \
         NOW the visitor asks YOU: {}. Answer ONLY that second question. Say what you can do, \
         what you would suggest, or ask for one piece of information that changes your decision. \
         Mention the thing being decided. You have not made the change. Don't repeat the report.",
        scene.speaker, scene.here, scene.own_persona, json!(claim), json!(question)
    );
    let response = generate(Generation {
        role: Role::Narrator, prompt, max_tokens: 95,
        schema: Some(json!({
            "type":"object","additionalProperties":false,"required":["text"],
            "properties":{"text":{"type":"string","pattern":r"^(I (can |could |would |need |don't |wouldn't )|I'd (like |want |need |rather )|We (can |could |should )|Do (they |we |you )|Would (they |you ))[A-Za-z][^.!?\n]{5,110}[.!?]$"}}
        })),
    }).ok();
    let words = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 2)
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    // When a proposal is qualified, that condition is the part whose
    // feasibility the player is testing, rather than the general activity.
    let lower = question.to_lowercase();
    let condition = ["without ", "provided ", "as long as ", "instead of "]
        .iter()
        .filter_map(|prefix| {
            lower
                .match_indices(prefix)
                .find(|(i, _)| *i == 0 || lower[..*i].ends_with(char::is_whitespace))
                .map(|(i, _)| i)
        })
        .min()
        .and_then(|i| lower.get(i..))
        .map(|part| part.trim_end_matches(['?', '.', '!']).trim())
        .filter(|part| part.len() < 95);
    let topic: Vec<_> = words(condition.unwrap_or(question))
        .into_iter()
        .filter(|w| {
            !matches!(
                w.as_str(),
                "can"
                    | "the"
                    | "you"
                    | "our"
                    | "may"
                    | "this"
                    | "that"
                    | "could"
                    | "what"
                    | "which"
                    | "who"
                    | "how"
                    | "are"
                    | "have"
                    | "should"
                    | "would"
                    | "with"
                    | "without"
                    | "when"
                    | "will"
                    | "they"
                    | "their"
                    | "for"
                    | "and"
                    | "about"
            )
        })
        .collect();
    if let Some(line) = response
        .as_deref()
        .and_then(|raw| spoken_question::spoken_reply(raw, question, &scene.speaker))
    {
        let reply = words(&line);
        // Matching the name of a restricted object does not show that an
        // answer respected the restriction ("without showing her drawing").
        // If the generated line drops that condition, ask the speaker to
        // choose whether to agree or to seek permission below.
        let honors_condition = condition.is_none_or(|part| {
            !part.starts_with("without ")
                || reply.iter().any(|w| {
                    matches!(
                        w.as_str(),
                        "without"
                            | "instead"
                            | "only"
                            | "just"
                            | "never"
                            | "private"
                            | "permission"
                            | "consent"
                            | "before"
                            | "not"
                    )
                })
        });
        if honors_condition
            && topic.iter().any(|w| reply.contains(w))
            && spoken_question::displayable_speech(&line, &scene.own_persona)
            && !line.to_lowercase().contains("i saw")
        {
            return Some(line);
        }
    }
    // Ask about the unresolved part of the question. Bind the topic to the
    // visitor's own words so a recovery cannot invent a new reservation,
    // person, or requirement. The character can defer or offer to check.
    if let Some(condition) = condition {
        let who = claim.split_whitespace().next()?;
        let communication = lower.split_whitespace().any(|w| {
            matches!(
                w,
                "tell" | "explain" | "repeat" | "relay" | "quote" | "share"
            )
        });
        let alternatives = [
            format!("Did {who} also ask for that part, “{condition}”? I'd want to check before I decide."),
            if communication {
                format!("I can pass on your account {condition}. I'll say who told me.")
            } else {
                format!("I'm willing to consider it {condition}. I'd want to hear from {who} before we change anything.")
            },
        ];
        let raw = generate(Generation {
            role: Role::Narrator, max_tokens: 32,
            prompt: format!("{}: {}. The player asks {}. Do you want to check whether {} asked for that condition, or would you consider it subject to their choice?", scene.speaker, scene.own_persona, json!(question), who),
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"answer":{"enum":["check","consider"]}},"required":["answer"]})),
        }).ok()?;
        let result: Value = serde_json::from_str(&raw).ok()?;
        return match result["answer"].as_str()? {
            "check" => Some(alternatives[0].clone()),
            "consider" => Some(alternatives[1].clone()),
            _ => None,
        };
    }
    let raw = generate(Generation {
        role: Role::Narrator, max_tokens: 65,
        prompt: format!("The visitor asks {}. Copy one short noun phrase from the question naming the thing being decided, including its article if present. Choose whether you want the affected person's preference or need to check authority.", json!(question)),
        schema: Some(json!({"type":"object","additionalProperties":false,"required":["subject","need"],
            "properties":{"subject":{"type":"string","pattern":"^[A-Za-z][A-Za-z '-]{1,39}$"},
            "need":{"enum":["preference","authority"]}}})),
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let subject = parsed["subject"].as_str()?.trim();
    let subject_words = words(subject);
    if subject.split_whitespace().count() > 6
        || !topic.iter().any(|w| subject_words.contains(w))
        || !question.to_lowercase().contains(&subject.to_lowercase())
    {
        return None;
    }
    match parsed["need"].as_str()? {
        "preference" => Some(format!(
            "Before I decide about {subject}, did they tell you what they'd like me to do?"
        )),
        "authority" => Some(format!(
            "Before we make a decision about {subject}, who has the final say?"
        )),
        _ => None,
    }
}

pub(super) fn answer_elsewhere(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let claim = scene.elsewhere_gesture.as_ref()?;
    let (_, question) = draft.split_once(['.', '!', ';', '\n'])?;
    let prompt = format!(
        "You're {} at {}. The visitor did something somewhere else, out of reach: {}. They ask you {}. You missed it. Ask the visitor to repeat the gesture for you here so you can check for yourself. Speak as yourself in a single short question. Don't assume it worked.",
        scene.speaker, scene.here, json!(claim), json!(question.trim()),
    );
    let retry = format!("You only have the visitor's words: {}. Describe the one practical thing you'd need in order to check this. First person, one short sentence. No results.", json!(draft));
    [prompt, retry].into_iter().find_map(|prompt| {
        free_voice::spoken_reply(&scene.speaker, draft, prompt, &mut generate).filter(|line| {
            let lower = line.to_lowercase().replace('’', "'");
            !scene.assigns_self_as_other(line)
                && (lower.ends_with('?') || lower.starts_with("i ") || lower.starts_with("i'"))
                && !lower[..lower.len() - 1].contains(['?', '.', '!', ';'])
                && ![
                    "i saw",
                    "i felt",
                    "i could feel",
                    "i heard it",
                    "i noticed",
                    "i'll ",
                    "i will ",
                ]
                .iter()
                .any(|s| lower.contains(s))
                && scene.unsupported_object(draft, line).is_none()
        })
    })
}

pub(super) fn account(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if let Some(report) = &scene.report_reply {
        let options: Vec<_> = report.options.iter().map(|(_, line)| line).collect();
        let limits = if report.is_unsigned_handoff() {
            "Keep the account unsigned. Choose one of these checked replies, respecting who is here."
        } else if report.delivers_personal_choice() {
            "These are your own words. Decide whether to tell the named listener now or keep your preference private. Sharing it is not doing anything else."
        } else if report.is_personal_choice_exchange() {
            "Choose the answer that matches what you actually heard about their preference. Do not invent a choice or permission."
        } else {
            "You can relay only what was told to you, or keep the account private. Respond with your chosen wording."
        };
        let prompt = format!(
            "As {} at {}, choose your reply. Your outlook is {}. The visitor asks {}. {limits}",
            scene.speaker,
            scene.here,
            scene.own_persona,
            json!(draft)
        );
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 125,
            schema: Some(
                json!({"type":"object","additionalProperties":false,"required":["reply"],
                "properties":{"reply":{"enum":options}}}),
            ),
        })
        .ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let line = parsed["reply"].as_str()?;
        let (label, _) = report.options.iter().find(|(_, text)| text == line)?;
        let wire = format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"relayed_source":report.source,"line":line})
        );
        if checked(&wire, label).as_deref() != Some(*label) {
            return None;
        }
        return Some(CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text: wire,
                label: (*label).into(),
            },
            model_profile: profile.into(),
        });
    }
    let (source, claim, recall) = scene.reported_preference.as_ref()?;
    let question = draft
        .split_inclusive(['.', '!', '?', ';', '\n'])
        .map(str::trim)
        .find(|part| part.ends_with('?'))
        .map(|part| {
            locallore::play::report_and_question(part).map_or(part, |(_, question)| question)
        });
    let reaction = if *recall {
        let choices = ["I only know it from your account.", "I heard it from you."];
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 30,
            prompt: format!("You are {}. The visitor asks {}. You heard their account earlier. Which answer suits your voice?", scene.speaker, json!(draft)),
            schema: Some(json!({"type":"object","additionalProperties":false,"required":["reply"],
                "properties":{"reply":{"enum":choices}}})),
        }).ok()?;
        let selected: Value = serde_json::from_str(&raw).ok()?;
        choices
            .into_iter()
            .find(|line| Some(*line) == selected["reply"].as_str())?
            .to_owned()
    } else if let Some(answer) =
        question.and_then(|q| answer_after_report(scene, claim, q, &mut generate))
    {
        answer
    } else {
        // A clear report has already supplied its source. Choosing how to
        // acknowledge it must not reinterpret that statement as a new goal.
        let choices = [
            "I can use your account to ask a better question.",
            "I can check that before I make up my mind.",
            "I'll keep your account separate from what I see for myself.",
        ];
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 42,
            prompt: format!("You are {}. The visitor tells you {}. Acknowledge their report without claiming you saw it or that anyone has agreed to act.", scene.speaker, json!(claim)),
            schema: Some(json!({"type":"object","additionalProperties":false,"required":["reply"],
                "properties":{"reply":{"enum":choices}}})),
        }).ok()?;
        let selected: Value = serde_json::from_str(&raw).ok()?;
        choices
            .into_iter()
            .find(|line| Some(*line) == selected["reply"].as_str())?
            .to_owned()
    };
    let line = format!("You told me, “{claim}.” {reaction}");
    let wire = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"report_source":source,"line":line})
    );
    let expected = if *recall {
        "Source of the account"
    } else {
        "Heard the player's account"
    };
    if checked(&wire, expected).as_deref() != Some(expected) {
        return None;
    }
    Some(CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            text: wire,
            label: expected.into(),
        },
        model_profile: profile.into(),
    })
}

fn alternatives(draft: &str) -> Option<(&str, &str, [&'static str; 2])> {
    let question = draft
        .trim_end()
        .strip_suffix('?')?
        .rsplit(['.', '!', '?', '\n', ';'])
        .next()?
        .trim();
    let lower = question.to_ascii_lowercase();
    let (left, right) = lower.split_once(" or ")?;
    let leads = [
        "would you like ",
        "would you rather ",
        "would you prefer ",
        "do you prefer ",
        "do you want ",
        "would you choose ",
        "should i ",
        "shall i ",
        "may i ",
    ];
    let start = leads
        .iter()
        .filter_map(|lead| {
            left.match_indices(lead)
                .find(|(i, _)| *i == 0 || left[..*i].trim_end().ends_with(','))
                .map(|(i, _)| (i, *lead))
        })
        .min()?;
    let after = if start.1.ends_with("i ") {
        start.0 + start.1.len() - 2
    } else {
        start.0 + start.1.len()
    };
    let first = question[after..left.len()].trim_end_matches([',', ' ']);
    let second_lead = leads.into_iter().find(|lead| right.starts_with(*lead));
    let offset = second_lead.map_or(0, |lead| {
        if lead.ends_with("i ") {
            lead.len() - 2
        } else {
            lead.len()
        }
    });
    let second = question[left.len() + 4 + offset..].trim();
    (!first.is_empty() && !second.is_empty() && !second.to_ascii_lowercase().contains(" or "))
        .then_some((first, second, [start.1, second_lead.unwrap_or(start.1)]))
}

/// The addressee's choice to share something personal is separate from
/// deciding whether to sign or seal a witnessed record.
pub(super) fn personal_disclosure_choice(scene: &WayfindingScene, draft: &str) -> bool {
    let Some(question) = opening_question::question_for_speaker(&scene.speaker, draft) else {
        return false;
    };
    let lower = question.to_ascii_lowercase();
    if !["would you ", "do you "]
        .iter()
        .any(|lead| lower.starts_with(lead))
        || question.contains(['"', '“', '”'])
    {
        return false;
    }
    let Some((first, second, _)) = alternatives(draft) else {
        return false;
    };
    let first = named_parties::tokens(first);
    let second = named_parties::tokens(second);
    fn option(words: &[String]) -> &[String] {
        if words.first().is_some_and(|word| word == "to") {
            &words[1..]
        } else {
            words
        }
    }
    let privacy = |words: &[String]| {
        let words = option(words);
        words
            .first()
            .is_some_and(|word| matches!(word.as_str(), "keep" | "leave"))
            && (words.iter().any(|word| word == "private")
                || words
                    .windows(2)
                    .any(|pair| pair == ["between", "us"] || pair == ["to", "yourself"]))
    };
    let disclose = |words: &[String]| {
        let [verb, rest @ ..] = option(words) else {
            return false;
        };
        matches!(
            verb.as_str(),
            "explain" | "describe" | "show" | "tell" | "share" | "talk"
        ) && rest
            .iter()
            .any(|word| matches!(word.as_str(), "your" | "yourself"))
    };
    !first.iter().chain(&second).any(|word| {
        matches!(
            word.as_str(),
            "sign"
                | "signature"
                | "initial"
                | "initials"
                | "report"
                | "account"
                | "record"
                | "trial"
                | "test"
                | "check"
                | "inspection"
                | "handoff"
                | "findings"
                | "results"
        )
    }) && (disclose(&first) && privacy(&second) || disclose(&second) && privacy(&first))
}

/// Reflect the visitor's offer back from the speaker's point of view.
fn as_preference(offer: &str) -> String {
    let mut words = Vec::new();
    for (i, word) in offer.split_whitespace().enumerate() {
        words.push(match word.to_ascii_lowercase().as_str() {
            "i" if i == 0 => "you to",
            "i" | "me" => "you",
            "my" => "your",
            "mine" => "yours",
            "myself" => "yourself",
            "yourself" => "myself",
            "you" if i == 0 => "to",
            "you" => "me",
            "your" => "my",
            "yours" => "mine",
            _ => word,
        });
    }
    words.join(" ")
}

/// When the choice is who should speak, keep the roles attached to the
/// offered work. Neither alternative is an instruction to deliver it now.
fn role_alternatives(first: &str, second: &str) -> Option<[String; 2]> {
    fn visitor_action(offer: &str) -> Option<&str> {
        let lower = offer.to_ascii_lowercase();
        ["have me ", "let me ", "ask me to ", "me to ", "i "]
            .iter()
            .find(|prefix| lower.starts_with(**prefix))
            .map(|prefix| offer[prefix.len()..].trim())
    }
    let (own, theirs, reverse) = match (visitor_action(first), visitor_action(second)) {
        (None, Some(theirs)) => (first, theirs, false),
        (Some(theirs), None) => (second, theirs, true),
        _ => return None,
    };
    let normalized = own.to_ascii_lowercase();
    let own = own.strip_prefix("to ").unwrap_or(own);
    if ![
        "ask ", "tell ", "speak ", "talk ", "explain ", "invite ", "take ", "carry ", "pass ",
        "read ", "show ", "send ",
    ]
    .iter()
    .any(|verb| own.to_ascii_lowercase().starts_with(verb))
        || normalized.starts_with("me ")
        || theirs.is_empty()
    {
        return None;
    }
    let i_speak = format!("I'd rather {}.", as_preference(own));
    let you_speak = format!("I'd like you to {}.", as_preference(theirs));
    Some(if reverse {
        [you_speak, i_speak]
    } else {
        [i_speak, you_speak]
    })
}

fn preference_line(option: &str, lead: &str) -> String {
    if let Some(visitor_action) = option.strip_prefix("you to ") {
        format!("I'd like you to {visitor_action}.")
    } else if lead.ends_with("i ") {
        format!("I'd like you to {option}.")
    } else if let Some(own_action) = option.strip_prefix("to ") {
        format!("I'd prefer to {own_action}.")
    } else if lead == "would you rather " {
        format!("I'd rather {option}.")
    } else {
        format!("I'd choose “{option}.”")
    }
}

/// "Are you ready to … or do you need time?" offers a delay. Treat
/// readiness as the speaker's preference, not permission to execute work.
fn timing_options(scene: &WayfindingScene, draft: &str) -> Option<[String; 2]> {
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?;
    if question.contains(['"', '“', '”', ':']) {
        return None;
    }
    let lower = question.to_ascii_lowercase();
    let (left, right) = lower.split_once(" or ")?;
    let lead = [
        "are you ready to ",
        "would you like to ",
        "do you want to ",
        "would you rather ",
        "will you ",
        "could you ",
        "can you ",
    ]
    .into_iter()
    .find(|lead| left.starts_with(lead))?;
    let act = question[lead.len()..left.len()].trim_end_matches([',', ' ']);
    if act.is_empty()
        || act.contains(',')
        || act.len() > 112
        || named_parties::tokens(act).iter().any(|w| {
            matches!(
                w.as_str(),
                "if" | "unless"
                    | "instead"
                    | "not"
                    | "already"
                    | "and"
                    | "then"
                    | "until"
                    | "after"
                    | "before"
            )
        })
    {
        return None;
    }
    let delay = [
        "do you need ",
        "would you like ",
        "do you want ",
        "would you prefer ",
        "need ",
    ]
    .into_iter()
    .find_map(|lead| right.strip_prefix(lead))?;
    if !matches!(
        delay,
        "a minute"
            | "a moment"
            | "some time"
            | "more time"
            | "time"
            | "a little time"
            | "a bit more time"
            | "a little more time"
            | "a break"
    ) {
        return None;
    }
    Some([
        format!("I'm ready to {}.", as_preference(act)),
        format!("I'd like {delay}."),
    ])
}

/// An invitation to talk here leaves the person's view up to them.
/// It is not, by itself, a request to testify or speak to somebody else.
fn open_floor(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let q = opening_question::question_for_speaker(&scene.speaker, draft)?;
    let terms = named_parties::tokens(q);
    if !terms.iter().any(|w| w == "you")
        || !terms
            .iter()
            .any(|w| matches!(w.as_str(), "like" | "want" | "feel" | "care"))
        || terms.iter().any(|w| w == "or")
        || scene
            .present_helpers
            .iter()
            .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
            .any(|name| {
                named_parties::tokens(name)
                    .iter()
                    .any(|w| terms.contains(w))
            })
    {
        return None;
    }
    // A subject is needed. Don't take an offer by the visitor to do
    // something for the speaker, or an offer of work, as the floor.
    let about = terms.iter().position(|word| word == "about")?;
    let before = &terms[..about];
    if before.iter().any(|w| {
        matches!(
            w.as_str(),
            "me" | "him" | "her" | "them" | "us" | "we" | "i"
        )
    }) || before.len() < 4
        || terms.len() == about + 1
    {
        return None;
    }
    let audience = if scene.co_listeners.is_empty() {
        "You are alone with a visitor".to_owned()
    } else {
        format!(
            "{} can hear you. You are speaking to a visitor",
            scene.co_listeners.join(", ")
        )
    };
    let prompt = format!(
        "Your role: {}. {} {audience} who asks: {q}? Speak as yourself. Say what you'd like or what you'd rather keep to yourself. No other voices.",
        scene.speaker, scene.own_persona,
    );
    let short = format!(
        "You are {}. {} {audience}. The visitor asks: {q}? Give one short sentence about what you prefer. You may decline.",
        scene.speaker, scene.own_persona,
    );
    [prompt, short].into_iter().find_map(|p| {
        free_voice::spoken_reply(&scene.speaker, draft, p, generate).filter(|line| {
            !scene.assigns_self_as_other(line)
                && spoken_question::displayable_speech(line, &scene.own_persona)
                && scene.unsupported_object(draft, line).is_none()
        })
    })
}

// The speaker is choosing a role. The following offer is context for
// the choice, not evidence of consent or of either task being completed.
pub(super) fn role_choice(draft: &str) -> Option<(&str, &str)> {
    let (question, rest) = draft.trim().split_once('?')?;
    let offer = division::offered_part(rest.trim())?;
    if offer.trim_end_matches(['.', '!']).is_empty()
        || offer.contains(['?', '"', '“', '”'])
        || question.contains(['.', ';', '!', '"', '“', '”'])
    {
        return None;
    }
    let (left, right, leads) = alternatives(draft.trim().get(..=question.len())?)?;
    leads
        .iter()
        .all(|lead| lead.contains("you"))
        .then_some((left, right))
}

fn choose_role(
    scene: &WayfindingScene,
    draft: &str,
    options: (&str, &str),
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (left, right) = options;
    let topics = [named_parties::tokens(left), named_parties::tokens(right)];
    let setting = format!(
        "You are {}. Your priorities: {}.",
        scene.speaker, scene.own_persona
    );
    for prompt in [
        format!("{setting} Your visitor asks {}. Say which part you prefer and why in one sentence. They can take the other role. Speak only for yourself. Nobody has done anything yet.",json!(draft)),
        format!("Which role would you prefer, to {left} or to {right}? {setting} Give one first-person preference. Choose one or decline both. No promises."),
        format!("Your two options are {left} and {right}. Which do you prefer? Give one short sentence beginning with I prefer. Mention only the one you like best."),
    ] {
        let Some(line) = division::utter_with_minimum(prompt, 3, generate) else { continue };
        // A generated explanation may go on to volunteer for the other
        // job. Only the speaker's own complete preference can stand alone.
        let first = line.split_inclusive(['.', '!', '?']).next()?.trim();
        let conditional = named_parties::tokens(&line).iter().any(|w|
            matches!(w.as_str(), "if" | "unless" | "only" | "provided"));
        for reply in [line.as_str(), first] {
            let words = named_parties::tokens(reply);
            let mentions = |i: usize| topics[i].iter().any(|word|
                word.len() >= 3 && !topics[1 - i].contains(word) && words.contains(word));
            if (mentions(0) != mentions(1) || words.iter().any(|w| w == "neither"))
                && reply.ends_with(['.', '!'])
                && !scene.assigns_self_as_other(reply)
                && !spoken_question::echoes_player(draft, reply)
                && locallore::engine::Engine::nonbinding_answer(reply, draft)
                && scene.unsupported_object(draft, reply).is_none()
                && (reply == line || words.first().is_some_and(|w| w == "i")
                    && !conditional)
            {
                return Some(reply.into());
            }
        }
    }
    None
}

pub(super) fn offered_preference(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if let Some(options) = role_choice(draft) {
        let question = draft.get(..=draft.find('?')?)?;
        let addressed = opening_question::question_for_speaker(&scene.speaker, question)?;
        if addressed
            .split_once(',')
            .is_some_and(|(_, tail)| !tail.trim_start().to_ascii_lowercase().starts_with("or "))
        {
            return None;
        }
        let line = choose_role(scene, draft, options, &mut generate)?;
        return record_preference(draft, &line, profile, checked);
    }
    // A composer line break inside a single question isn't a second
    // direction. Fold it only for interpretation. The original text and
    // audience still go through validated recording, unchanged.
    let folded;
    let question = if draft.contains(['\n', '\r']) {
        folded = draft.split_whitespace().collect::<Vec<_>>().join(" ");
        let addressed = opening_question::question_for_speaker(&scene.speaker, &folded)?;
        let terms = named_parties::tokens(addressed);
        // Leave a leading player action, quoted speech, a new speaker
        // or multiple requests to the compound route.
        if addressed.contains(['"', '“', '”', ':', ','])
            || terms.get(1).is_none_or(|w| w != "you")
            || terms
                .iter()
                .any(|w| matches!(w.as_str(), "i" | "we" | "then"))
        {
            return None;
        }
        folded.as_str()
    } else {
        draft
    };
    if let Some([ready, pause]) = timing_options(scene, question) {
        let options = [ready, pause, "I'd rather not do that.".to_owned()];
        let prompt=format!("You are {}. Your motives: {}. Your visitor asks {}. Decide for yourself whether you're ready, would like a pause or want to decline. Nothing has happened yet. Choose your reply.",scene.speaker,scene.own_persona,json!(draft));
        let raw=generate(Generation {role:Role::Narrator, prompt, max_tokens:80,
            schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"enum":options}},"required":["reply"]}))}).ok()?;
        let result: Value = serde_json::from_str(&raw).ok()?;
        let line = options
            .iter()
            .find(|s| Some(s.as_str()) == result["reply"].as_str())?;
        return record_preference(draft, line, profile, checked);
    }
    if let Some(line) = open_floor(scene, question, &mut generate) {
        return record_preference(draft, &line, profile, checked);
    }
    let (first, second, leads) = alternatives(draft)?;
    let visitor_choices = leads.iter().all(|lead| lead.ends_with("i "));
    if let Some([first_line, second_line]) = (!visitor_choices)
        .then(|| role_alternatives(first, second))
        .flatten()
    {
        let choices = [
            first_line,
            second_line,
            "I'd rather leave that question here for now.".into(),
            "I'd like to decide who asks a little later.".into(),
        ];
        let raw = generate(Generation {role:Role::Narrator, max_tokens:88,
            prompt:format!("You are {} at {}. Your outlook is {}. Your recent conversation: {}. The visitor asks {}. Choose who YOU would prefer to speak, or defer. The conversation has not been delivered. Choose your reply exactly.", scene.speaker, scene.here, scene.own_persona, json!(scene.recent.iter().rev().take(2).collect::<Vec<_>>()), json!(draft)),
            schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"enum":choices}},"required":["reply"]}))}).ok()?;
        let picked: Value = serde_json::from_str(&raw).ok()?;
        let line = choices
            .iter()
            .find(|line| Some(line.as_str()) == picked["reply"].as_str())?;
        return record_preference(draft, line, profile, checked);
    }
    let options = [as_preference(first), as_preference(second)];
    let prompt = format!(
        concat!(
            "You are {} at {}. Your motives: {}. The visitor asks {}. Choose your own preference. ",
            "A is {}. B is {}. You can choose A, B, neither, or later. Nobody has carried out ",
            "either plan, and other people decide separately."
        ),
        scene.speaker,
        scene.here,
        scene.own_persona,
        json!(draft),
        json!(options[0]),
        json!(options[1])
    );
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 24,
        schema: Some(json!({
            "type":"object","additionalProperties":false,"required":["choice"],
            "properties":{"choice":{"enum":["A","B","neither","later"]}}
        })),
    })
    .ok()?;
    let response: Value = serde_json::from_str(&raw).ok()?;
    let line = match response["choice"].as_str()? {
        "A" => preference_line(&options[0], leads[0]),
        "B" => preference_line(&options[1], leads[1]),
        "neither" => "I'd rather we didn't do either of those.".to_owned(),
        "later" => "I'd like a little longer to decide between those two.".to_owned(),
        _ => return None,
    };
    record_preference(draft, &line, profile, checked)
}

/// A direct choice can overlap an opening keyword ("which side ...").
/// A factual question about those alternatives still belongs to the evidence
/// path. A recipient answering a delivered question needs its source instead.
pub(super) fn personal_options(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if scene.carried_job || scene.report_reply.is_some() {
        return None;
    }
    let folded = draft.split_whitespace().collect::<Vec<_>>().join(" ");
    let question = opening_question::question_for_speaker(&scene.speaker, &folded)?;
    if question.contains(['"', '“', '”', ';']) {
        return None;
    }
    let words = named_parties::tokens(question);
    if !words.iter().any(|w| w == "or")
        || !words.iter().any(|w| matches!(w.as_str(), "you" | "your"))
        || !words
            .first()
            .is_some_and(|w| matches!(w.as_str(), "which" | "what" | "where" | "how"))
        || words.iter().any(|w| {
            matches!(
                w.as_str(),
                "did" | "was" | "were" | "i" | "we" | "can" | "saw" | "know" | "heard"
            )
        })
    {
        return None;
    }
    let intent = division::ask_model(
        format!("What does the visitor want from the person addressed? {} preference = their own personal taste or choice between options. fact = knowledge, observation, ability, evidence or someone else's choice. task = a request for help or action.", json!(question)),
        "intent", &["preference", "fact", "task"], 16, &mut generate,
    )?;
    if intent != "preference" {
        return None;
    }
    let options = question.rsplit([',', ':']).next()?;
    let topics = if named_parties::tokens(options).iter().any(|w| w == "or") {
        options
    } else {
        question
    };
    let anchors = named_parties::tokens(topics);
    let context = format!(
        "You are {} at {}. Your concerns: {}.",
        scene.speaker, scene.here, scene.own_persona
    );
    for prompt in [
        format!("Please answer in the first person in about ten words. Choose your favourite and mention it by name. Visitor: {}. {context}", json!(draft)),
        format!("A friend asks you: {}. Give your own personal preference in one sentence. Say what you'd rather do and why. Don't repeat the question. {context}", json!(draft)),
        format!("Your visitor offers two options: {}. In one short sentence say which you like better and why. Mention your favourite by name. Speak only for yourself.", json!(topics.trim())),
    ] {
        let Some(line) = division::utter_with_minimum(prompt, 2, &mut generate) else {
            continue;
        };
        let mut parts = line.split_inclusive(['.', '!', '?']);
        let first = parts.next()?;
        // A short hesitation can precede the actual answer. Keep it
        // together with the choice, never a dangling extra fragment.
        let line = if first.split_whitespace().count() < 5 && !first.ends_with('?') {
            parts.next().map_or(first, |next| line[..first.len() + next.len()].trim())
        } else {
            first
        };
        let spoken = named_parties::tokens(line);
        if line.ends_with([',', ':', ';']) || line.contains('?') || scene.assigns_self_as_other(line)
            || !locallore::engine::Engine::nonbinding_answer(line, question)
            || !spoken.iter().any(|word| word.len() >= 3 && !matches!(
                word.as_str(), "the" | "your" | "you" | "and" | "would" | "which" | "what"
            ) && anchors.contains(word))
        {
            continue;
        }
        if let Some(reply) = record_preference(draft, line, profile, &checked) {
            return Some(reply);
        }
    }
    None
}

fn record_preference(
    draft: &str,
    line: &str,
    profile: &str,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line,"personal_words":{"answering":null}})
    );
    let label = "Give them the choice";
    if checked(&text, label).as_deref() != Some("In their own words") {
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

pub(super) fn surface_answer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    generate: impl FnOnce(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let facts = scene.surface_comparison.as_ref()?;
    let lines = match facts.as_slice() {
        [fact] => [fact.to_owned(), format!("Here's the difference. {fact}")],
        [] => [
            "I don't know how those sides differ.".into(),
            "I haven't got a description of both sides.".into(),
        ],
        _ => [
            "Which object do you mean? I know more than one description.".into(),
            "I'd need to check which one you're asking about.".into(),
        ],
    };
    let raw = generate(Generation {
        role: Role::Narrator, max_tokens: 100,
        prompt: format!("Speak as {}. The player asks {}. Choose the answer supported by the shared descriptions. No new inspection has happened.", scene.speaker, json!(draft)),
        schema: Some(json!({"type":"object","properties":{"reply":{"enum":lines}},
            "required":["reply"],"additionalProperties":false})),
    }).ok()?;
    let result: Value = serde_json::from_str(&raw).ok()?;
    let line = lines
        .iter()
        .find(|line| Some(line.as_str()) == result["reply"].as_str())?;
    let mut wire = json!({"act":"respond","original":draft,"line":line});
    if let [fact] = facts.as_slice() {
        wire["basis"] = json!(fact);
    }
    let text = format!("Open scene: {wire}");
    let label = "Ask about the object's surfaces";
    (checked(&text, label).as_deref() == Some("Scene conversation")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

fn uses_instrument(name: &str, line: &str) -> bool {
    let Some(noun) = name.split_whitespace().last() else {
        return false;
    };
    // Permit ordinary singular/plural shifts and omitted adjectives.
    let head = noun.trim_end_matches('s');
    named_parties::tokens(line)
        .iter()
        .any(|term| term == noun || head.len() >= 3 && term.trim_end_matches('s') == head)
}

fn attached_detail<'a>(context: &'a str, name: &str) -> Option<&'a str> {
    let mut sentences = context.split_inclusive(['.', '!', '?']);
    sentences.find(|s| uses_instrument(name, s))?;
    let detail = sentences.next()?.trim();
    let words = named_parties::tokens(detail);
    let [relation, det, ..] = words.as_slice() else {
        return None;
    };
    if !matches!(
        relation.as_str(),
        "on" | "under" | "inside" | "along" | "across"
    ) || !matches!(det.as_str(), "its" | "the")
        || detail.contains(['?', '"', '“', '”'])
        || words.len() < 6
    {
        return None;
    }
    Some(detail)
}

/// The next sentence can describe a feature of the very thing we
/// are discussing. Keep it attached rather than inviting the model to
/// arrange the object and that feature side by side.
fn visible_feature(
    supported: &impl Fn(&str) -> bool,
    context: &str,
    name: &str,
    speaker: &str,
    persona: &str,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let detail = attached_detail(context, name)?;
    let words = named_parties::tokens(detail);
    // Address the choice, not the object's acquisition. Lead with
    // what the speaker can see rather than the name of the person
    // addressed, which the narrator can mistake for the addressee.
    let request = draft
        .trim()
        .strip_prefix(speaker.split_whitespace().next()?)
        .and_then(|s| s.trim_start().strip_prefix(','))
        .unwrap_or(draft)
        .trim();
    // If a suggestion needs an unestablished prop, keep the same
    // evidence on retry. The witness can still disagree.
    let shared = named_parties::tokens(context);
    let question = named_parties::tokens(request);
    let suggestion = r"^[^.!?*:\n()]{12,139}[.]$";
    for (prompt, pattern) in [
        (format!("We have the {name}. {detail} They ask: {} Suggest asking them whether this matches what they saw. Use 15 words, mention the specific feature.", json!(request)), suggestion),
        (format!("We have the {name}. {detail} Suggest asking the witness if they saw this exact detail. Mention the detail itself. One short instruction in 15 words."), suggestion),
        (format!("{detail} Suggest asking whether that detail on the {name} matches what they saw. One short instruction."),
            r"^(Ask |Check |See |Compare |Find out )[^.!?*:\n()]{12,150}[.]$"),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, prompt,
            max_tokens: 105,
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{
                "text":{"type":"string","pattern":pattern}
            },"required":["text"]})),
        }).ok()?;
        let Some(line) = spoken_question::spoken_reply(&raw, draft, speaker) else { continue };
        let reply = named_parties::tokens(&line);
        let anchors = words.iter().skip(3).filter(|w| w.len() > 2 && reply.contains(w));
        if reply.windows(2).any(|pair| pair[0] == "your"
            && !shared.contains(&pair[1]) && !question.contains(&pair[1]))
        {
            continue;
        }
        // A direction to *show that* something matches presupposes
        // the answer. Keep the check open and let the witness decide.
        if line.len() <= 150 && anchors.take(2).count() == 2
            && reply.iter().any(|w| matches!(w.as_str(), "ask" | "whether" | "if" | "compare"))
            && spoken_question::displayable_speech(&line, persona)
            // A rejected noun in one attempt must not discard the evidence.
            && supported(&line)
        {
            return Some(line);
        }
    }
    None
}

/// A plain question may already be saved when its voice is retried.
/// Derive advice from the same opening without resubmitting the turn.
pub(super) fn opening_advice(
    supported: impl Fn(&str) -> bool,
    context: &str,
    speaker: &str,
    persona: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.trim_end().strip_suffix('?')?;
    if question.contains(['?', '.', ';', '!', '"', '“', '”']) {
        return None;
    }
    let setting = context.split('“').next()?;
    let question_words = named_parties::tokens(question);
    let opening_words = named_parties::tokens(setting);
    // Exclude modal questions about taking, spending or receiving
    // permission. Only offer a suggestion when the goal is a choice.
    let mut terms = question_words.iter().map(String::as_str);
    let purpose = terms.any(|word| matches!(word, "choice" | "choose" | "decide"));
    if !purpose {
        return None;
    }
    // Resolve by shared evidence instead of a particular wording. Several
    // words can describe one instrument. Prefer the head of that same
    // phrase, but don't pick between two distinct pieces of evidence.
    let mut candidates = question_words
        .iter()
        .filter(|word| word.len() > 3 && opening_words.contains(word))
        .filter_map(|word| attached_detail(setting, word).map(|detail| (word, detail)));
    let (mut object, attached) = candidates.next()?;
    for (word, detail) in candidates {
        if detail != attached {
            return None;
        }
        object = word;
    }
    // Keep the object's own description. The detail can refer to the
    // object indirectly while the reader still needs the named topic.
    let start = opening_words.iter().position(|word| word == object)?;
    let name = match opening_words.get(..start)? {
        [.., article, adjective]
            if matches!(article.as_str(), "a" | "an" | "the") && adjective.len() > 2 =>
        {
            format!("{adjective} {object}")
        }
        _ => object.clone(),
    };
    let intent = division::ask_model(
        format!("Question: {}. What does the visitor want? advice = an idea for how to use a visible object to help someone choose. permission = authority to take or spend something. other = anything else.", json!(draft)),
        "intent", &["advice", "permission", "other"], 16, &mut generate,
    )?;
    if intent != "advice" {
        return None;
    }
    visible_feature(
        &supported,
        setting,
        &name,
        speaker,
        persona,
        draft,
        &mut generate,
    )
}

/// A suggestion about evidence needs the clue as well as the object's
/// name. Keep a shared adjacent observation, not later
/// instructions or unshared facts. Ask for a check, never a result.
fn witness_suggestion(
    scene: &WayfindingScene,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let setting = scene.opening_evidence.as_deref()?;
    let setting = setting
        .strip_prefix(&format!("{}. ", scene.here))
        .unwrap_or(setting);
    let (opening, speech) = setting.split_once('“')?;
    let observation = speech.split(['.', '!', '”']).next()?;
    // In a room with several speakers an anonymous "I" cannot
    // establish the current speaker's own observation.
    if !scene.opening_belongs_to_speaker
        && named_parties::tokens(observation)
            .iter()
            .any(|w| matches!(w.as_str(), "i" | "my" | "me" | "our" | "we"))
    {
        return None;
    }
    let context = format!("{opening} {observation}");
    if context.chars().count() > 470 || observation.is_empty() {
        return None;
    }
    let topic = named_parties::tokens(question);
    let visible = named_parties::tokens(&context);
    let prompts = [
        format!("You are {}. I ask {} Clues: {context} Ask a witness to point out a specific observation for us to check. Speak directly to me. Keep it short.",scene.speaker,json!(question)),
        format!("Scene: {context} What happened and where? Suggest asking a person in this scene to show us the unusual detail so we can see it too. One sentence. Keep it specific."),
    ];
    for prompt in prompts {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 82,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"text":{"type":"string","pattern":r"^(Ask the |We could ask the |Let the )[^.!?\n]{14,162}[.]$"}},"required":["text"]})),
        }).ok()?;
        let Some(line) = spoken_question::spoken_reply(&raw, question, &scene.speaker) else {
            continue;
        };
        let reply = named_parties::tokens(&line);
        if spoken_question::displayable_speech(&line, &scene.own_persona)
            // The prompt's generic 'witness' isn't a person to speak to.
            && !reply.iter().any(|w| w == "witness" && !visible.contains(w))
            && reply.iter().any(|w| w.len() > 3 && visible.contains(w) && !topic.contains(w))
        {
            return Some(line);
        }
    }
    None
}

/// Only the participants in the latest exchange can continue it this way.
/// A reason is new speech about the preference, not a second vote on an
/// older invitation, an acceptance, or evidence that anyone did the work.
pub(super) fn preference_reason(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, u64)> {
    let (source, owner, reply) = scene.personal_words.as_ref()?;
    let question = draft.trim().strip_suffix('?')?;
    if owner != &scene.speaker
        || reply.ends_with('?')
        || scene.shared_previous_reply.as_ref() != Some(reply)
        || question.contains(['?', '.', '!', ';', '\n'])
    {
        return None;
    }
    let offer = scene.shared_cue_context.first()?;
    role_choice(offer)?;
    let prior = named_parties::tokens(reply);
    let words = named_parties::tokens(question);
    let topic = |w: &String| w.len() >= 4 && w != "prefer" && prior.contains(w);
    // A demonstrative can also introduce a completely new subject.
    let related = |w: &String| {
        topic(w)
            || matches!(
                w.as_str(),
                "job" | "role" | "part" | "task" | "one" | "choice"
            )
    };
    if !words.iter().any(related)
        && !question.eq_ignore_ascii_case("why")
        && !words
            .last()
            .is_some_and(|w| matches!(w.as_str(), "this" | "that" | "it"))
    {
        return None;
    }
    if words.len() > 1 {
        let intent = division::ask_model(
            format!("A visitor offered two jobs. You replied {}. They ask {}. Classify the question. reason = asks for your motivation for this preference. other = changes the subject, requests action, asks for recall, or makes another offer.", json!(reply), json!(draft)),
            "intent", &["reason", "other"], 16, &mut generate,
        )?;
        if intent != "reason" {
            return None;
        }
    }
    let shared = format!("{offer} {reply} {draft}");
    let aim = scene.speaker_aim.as_deref().unwrap_or_default();
    let context = format!("You are {} at {}. {} {aim} A visitor offered you a choice of work. You answered {}. They ask {}.", scene.speaker, scene.here, scene.own_persona, json!(reply), json!(draft));
    for prompt in [
        format!("{context} Explain one practical reason that task suits you. Name the task in your answer. Give only a short spoken sentence in the first person. No promises or claims of action."),
        format!("You are {} at {}. {} You just told a visitor {}. They ask {}. Explain one practical reason that task suits you. Name the task in your answer. Give only a short spoken sentence in the first person. No promises or claims of action.", scene.speaker, scene.here, scene.own_persona, json!(reply), json!(draft)),
        format!("{context} How would your preferred task help with what you care about? Mention {}. Answer in character, beginning with Because.", prior.iter().rev().find(|w| topic(w))?),
    ] {
        let Some(line) = free_voice::spoken_reply(&scene.speaker, draft, prompt, &mut generate) else {continue};
        let answer = named_parties::tokens(&line);
        // The character may repeat their own choice within a longer
        // explanation. Reject echoes of the player and bare restatements.
        if answer.iter().any(topic)
            && answer.iter().filter(|w| !prior.contains(w)).count() >= 3
            && !line.contains('?')
            && !spoken_question::echoes_player(draft, &line)
            && !scene.assigns_self_as_other(&line)
            && scene.unsupported_object(&shared, &line).is_none()
            && locallore::engine::Engine::nonbinding_answer(&line, draft)
        {
            return Some((line, *source));
        }
    }
    None
}

pub(super) fn earlier_preference(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, Option<u64>)> {
    let question = draft
        .trim()
        .strip_suffix('?')?
        .rsplit(['.', '!', ';', '\n'])
        .next()?;
    let lower = question.to_lowercase();
    let tokens = lower
        .split(|c: char| !c.is_alphanumeric())
        .collect::<Vec<_>>();
    let has = |word: &str| tokens.contains(&word);
    // Asked to repeat a proposal, the speaker may quote their own
    // witnessed reply. Never let a new first-person paraphrase turn
    // the player's part into the speaker's, or reveal a private line.
    if let Some((source, owner, reply)) = &scene.personal_words {
        let words = named_parties::tokens(question);
        let keys = words.iter().map(String::as_str).collect::<Vec<_>>();
        let own_choice = owner == &scene.speaker
            && !reply.ends_with('?')
            && question.trim() == draft.trim().strip_suffix('?')?;
        // The speaker and everyone listening must have shared both
        // halves of the immediately preceding exchange.
        let recent = own_choice
            && scene.shared_previous_reply.as_ref() == Some(reply)
            && scene
                .shared_cue_context
                .first()
                .is_some_and(|q| role_choice(q).is_some());
        let mut short = keys.clone();
        if recent {
            short.retain(|w| !matches!(*w, "just" | "earlier" | "again" | "now"));
            if matches!(short.as_slice(), ["what", "did", "you", "do"]) {
                // The only event was stating a preference. Quote that
                // speaker's words instead of inventing a performance.
                return Some((reply.clone(), Some(*source)));
            }
        }
        if own_choice
            && matches!(
                short.as_slice(),
                ["which" | "what", "did", "you", "choose" | "pick" | "prefer"]
                    | ["which", "one", "did", "you", "choose" | "pick" | "prefer"]
            )
        {
            if recent {
                return Some((reply.clone(), Some(*source)));
            }
            let kind = division::ask_model(
                format!("Are these words a personal preference between options? {} Choose preference for a speaker's own choice, doubt for an undecided speaker or other for a report or offer.", json!(reply)),
                "kind", &["preference", "doubt", "other"], 16, &mut generate,
            );
            if matches!(kind.as_deref(), Some("preference" | "doubt")) {
                return Some((reply.clone(), Some(*source)));
            }
        }
        if owner == &scene.speaker
            && question.trim() == draft.trim().strip_suffix('?')?
            && matches!(
                keys.as_slice(),
                [
                    "what",
                    "did",
                    "you",
                    "say" | "suggest" | "want" | "propose",
                    ..
                ]
            )
            && !has("or")
            && !has("and")
            && !has("why")
        {
            let subject = named_parties::tokens(reply);
            let topic = keys[4..]
                .iter()
                .filter(|w| {
                    !matches!(
                        **w,
                        "to" | "do" | "about" | "with" | "that" | "the" | "again" | "it" | "a"
                    )
                })
                .collect::<Vec<_>>();
            if topic.iter().all(|w| subject.iter().any(|term| term == **w)) {
                let raw = generate(Generation {
                    role: Role::Director,
                    prompt: format!("Is the visitor asking to hear your earlier words? Your words: {}. Question: {}", json!(reply), json!(draft)),
                    schema: Some(json!({"type":"object","properties":{"answer":{"enum":["yes","no"]}},"required":["answer"],"additionalProperties":false})),
                    max_tokens: 18,
                }).ok()?;
                if serde_json::from_str::<Value>(&raw).ok()?["answer"] == "yes" {
                    return Some((reply.clone(), Some(*source)));
                }
            }
        }
    }
    if has("or")
        || !has("you")
        || !has("which")
        || !(has("like") || has("prefer") || has("pick") || has("choose"))
        || !(has("two") || has("those") || has("these") || has("them") || has("one"))
    {
        return None;
    }
    // A past preference refers to the answer, not to the reason someone
    // suggested a pair in the first place. Reuse only the witnessed speaker.
    if has("did") {
        let (source, owner, reply) = scene.personal_words.as_ref()?;
        if owner != &scene.speaker || reply.ends_with('?') {
            return None;
        }
        let raw = generate(Generation {
            role: Role::Director,
            prompt: format!("Question {}. Is this your answer? {}", json!(draft),json!(reply)),
            schema: Some(json!({"type":"object","properties":{"answer":{"enum":["yes","no"]}},"required":["answer"],"additionalProperties":false})),
            max_tokens: 18,
        }).ok()?;
        return (serde_json::from_str::<Value>(&raw).ok()?["answer"] == "yes")
            .then(|| (reply.clone(), Some(*source)));
    }
    if scene.offered_options.is_empty() {
        if !has("two") {
            return None;
        }
        return super::free_voice::spoken_reply(&scene.speaker, draft,
            format!("Your friend asks {}. You don't know which two options they mean. Ask them to name both. One short question.",json!(draft)),&mut generate)
            .filter(|line| line.ends_with('?')).map(|line|(line,None));
    }
    // Resolve a reference only against an answer that this speaker gave
    // in the hearing of this audience. Repeating the question or asking
    // about one's own new subject must not expose the old private pair.
    let pair = scene
        .offered_options
        .iter()
        .enumerate()
        .max_by_key(|(idx, (setup, reply))| {
            let offered = named_parties::tokens(reply);
            let source = named_parties::tokens(setup);
            let score = |list: &[String]| {
                tokens
                    .iter()
                    .filter(|w| {
                        w.len() >= 4
                            && !matches!(
                                **w,
                                "what"
                                    | "would"
                                    | "could"
                                    | "those"
                                    | "this"
                                    | "these"
                                    | "that"
                                    | "which"
                                    | "like"
                                    | "better"
                                    | "prefer"
                                    | "your"
                            )
                            && list
                                .iter()
                                .any(|t| t.trim_end_matches('s') == w.trim_end_matches('s'))
                    })
                    .count()
            };
            (score(&offered), score(&source), std::cmp::Reverse(*idx))
        })
        .map(|(_, pair)| pair);
    pair.and_then(|(setup, choices)| {
            let prompt = format!("A visitor asks {}. What you said earlier: {}. Answer in one short sentence. Say which option you personally like and why. Include its name.",json!(draft),json!(choices));
            let line = super::free_voice::spoken_reply(&scene.speaker, draft, prompt, &mut generate)
                .or_else(||super::free_voice::spoken_reply(&scene.speaker,draft,format!("Earlier: {} You suggested {}. Which would you pick? Use one of those exact names and say why in a single sentence. Begin with I.",json!(setup),json!(choices)),&mut generate))?;
            if line.eq_ignore_ascii_case(choices) { return None; }
            let keys = named_parties::tokens(&line);
            let refers = named_parties::tokens(choices).iter().any(|word|
                word.len() >= 4 && !matches!(word.as_str(),"name"|"like"|"what"|"would"|"have"|"then"|"could") && keys.contains(word));
            (refers && !scene.assigns_self_as_other(&line) && !spoken_question::echoes_player(draft, &line))
                .then_some((line,None))
        })
}

pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let lower = draft.to_lowercase();
    let tokens: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |word: &str| tokens.contains(&word);
    let question = draft.trim_end().ends_with('?');
    let normalized = draft.split_whitespace().collect::<Vec<_>>().join(" ");
    let offered_alternatives = normalized.to_lowercase().contains(" or ")
        && [
            "would you like",
            "do you want",
            "would you choose",
            "do you prefer",
            "would suit you",
        ]
        .iter()
        .any(|question| lower.contains(question));
    let preference = question
        && (has("you") || has("your"))
        && (offered_alternatives
            || lower.contains("what would you like ")
            || has("prefer")
            || has("rather")
            || (has("where") || has("which") || has("how"))
                && (has("would") || has("want") || has("choose") || has("pick") || has("like")))
        && ![
            "should i",
            "can i",
            "would you help",
            "would you mind if",
            "where should",
            "how would i",
            "what would convince",
            "why would",
            "how would you know",
        ]
        .iter()
        .any(|s| lower.contains(s))
        && !(has("me") && (has("tell") || has("show") || has("stand")));
    // Asking how to use something together is advice, even if the
    // purpose clause contains a decision verb. Keep ownership and
    // permission questions in their own paths.
    // A shared object may itself be the subject. Retain its name as
    // the instrument of the proposal instead of recruiting the addressee.
    let single = question && !draft.trim_end_matches(['?', ' ']).contains(['.', '!', '?']);
    let how = tokens
        .windows(2)
        .position(|pair| pair[0] == "how" && matches!(pair[1], "can" | "could" | "might"))
        .map(|index| &tokens[index + 2..]);
    let subject = how.and_then(|tail| {
        let (det, rest) = tail.split_first()?;
        if !matches!(
            *det,
            "the" | "this" | "that" | "these" | "those" | "our" | "my"
        ) {
            return None;
        }
        let end = rest.iter().position(|term| *term == "help")?;
        let setting = scene
            .opening_evidence
            .as_deref()
            .or(scene.current_place.as_deref())?;
        let words = setting
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>();
        // Stop before a relative clause ("the card we found"). Matching
        // only an adjective could imply a different object was present.
        let name = rest[..end]
            .iter()
            .take_while(|w| {
                !matches!(
                    **w,
                    "i" | "we" | "they" | "you" | "she" | "he" | "which" | "that"
                )
            })
            .copied()
            .collect::<Vec<_>>();
        let mut remaining = words.iter();
        (!name.is_empty() && name.iter().all(|term| remaining.any(|word| word == term)))
            .then(|| name.join(" "))
    });
    let advice = single
        && (subject.is_some()
            || how.is_some_and(|tail| matches!(tail.first(), Some(&"we" | &"i")))
                && (has("use") || has("help")));
    let applied = single
        && tokens.windows(4).any(|part| {
            part[0] == "how"
                && matches!(part[1], "would" | "could" | "might")
                && part[2] == "you"
                && part[3] == "use"
        });
    let advice = advice || applied;
    let preference = preference && !applied;
    let perception = question
        && !applied
        && (scene.marking_observation
            || [
                "see", "hear", "visible", "spot", "sight", "view", "make out",
            ]
            .iter()
            .any(|s| {
                tokens.contains(s)
                    || lower.contains("make out")
                    || has("sightline")
                    || has("viewpoint")
            }))
        && !has("prefer")
        && !has("rather")
        && !lower.contains("would you like");
    let (line, label, target, basis) = if perception {
        let facts = if scene.marking_observation || scene.perception_limits.is_empty() {
            &scene.object_observations
        } else {
            &scene.perception_limits
        };
        if facts.is_empty() && !scene.marking_observation {
            return None;
        }
        let mut statements: Vec<_> = facts.iter().map(|s| s.to_string()).collect();
        let scoped_view = has("from")
            && (has("where") || has("controls") || has("position") || has("stand") || has("stood"))
            || has("sightline")
            || has("viewpoint");
        // A room-wide limit can describe another observer. Even a single
        // available fact is not automatically this speaker's own sighting.
        if scoped_view
            && !scene.marking_observation
            && !scene.perception_limits.is_empty()
            && scene.report_reply.is_none()
            && scene.situated_account.is_none()
        {
            statements = facts
                .iter()
                .map(|fact| {
                    format!("{fact} I’d need to check my own view before I could vouch for it.")
                })
                .collect();
        }
        if facts.is_empty() {
            statements
                .push("I haven’t seen what’s marked on that surface. We can check it.".into());
        } else if !scene.marking_observation && (facts.len() != 1 || !scoped_view) {
            statements.push("Different question".into());
        }
        let prompt = format!("You are {}. The visitor asks {}. Which of these shared observations or physical limits directly answers them? Pick the actual sentence, or Different question. Say what can be established from this viewpoint. A fact about one viewpoint does not establish what people at another position saw. {}",scene.speaker,json!(draft),json!(statements));
        let line = generate(Generation { role: Role::Narrator, prompt, max_tokens: 80, schema:Some(json!({
            "type":"object","properties":{"answer":{"enum":statements.clone()}},"required":["answer"],"additionalProperties":false
        })) }).ok().and_then(|r|serde_json::from_str::<Value>(&r).ok())?["answer"].as_str()?.to_owned();
        if line == "Different question" || !statements.contains(&line) {
            return None;
        }
        let basis = facts
            .iter()
            .find(|fact| line.starts_with(fact.as_str()))
            .cloned();
        (
            line,
            "Answer from this viewpoint",
            "Scene conversation",
            basis,
        )
    } else if preference || advice {
        let alternatives = normalized.split_once(" or ").map(|(first, second)| {
            let first = first.rsplit(['.', '!', '?']).next().unwrap_or(first).trim();
            (first, second.trim().trim_end_matches('?'))
        });
        let mut shared_setting = None;
        let (focus, grounded) = if let Some((first, second)) = alternatives {
            (format!("The two options just offered are {} and {}. State which you would prefer, or decline both. Center your answer on THAT difference. Your earlier preference may concern something else.", json!(first), json!(second)), false)
        } else {
            // The same noun can be a living thing, a model, or a drawing.
            // Only use the setting visible to this speaker and audience.
            let setting = scene
                .opening_evidence
                .as_deref()
                .or(scene.current_place.as_deref());
            // Preserve the surrounding clause for matched objects. A short
            // prompt keeps other characters' dialogue from becoming instructions.
            let setting = setting.unwrap_or_default();
            let topic = normalized
                .trim_end_matches('?')
                .rsplit(['.', '!', '?'])
                .next()?
                .to_lowercase();
            let topic = topic
                .split(|c: char| !c.is_alphanumeric())
                .collect::<Vec<_>>();
            let relevant = setting
                .split_inclusive(['.', '!', '?'])
                .filter(|line| {
                    line.split(|c: char| !c.is_alphanumeric()).any(|term| {
                        let word = term.to_lowercase();
                        word.len() > 3
                            && topic.contains(&word.as_str())
                            && !matches!(
                                word.as_str(),
                                "would"
                                    | "could"
                                    | "like"
                                    | "this"
                                    | "that"
                                    | "with"
                                    | "want"
                                    | "have"
                                    | "which"
                                    | "what"
                                    | "about"
                                    | "your"
                                    | "here"
                                    | "already"
                                    | "where"
                                    | "should"
                                    | "help"
                                    | "rather"
                            )
                    })
                })
                .take(2)
                .collect::<String>();
            if relevant.is_empty() && !preference {
                return None;
            }
            if relevant.is_empty() {
                ("Answer what you would like to do, and say where or how if asked. You can defer or explain what you need before choosing.".to_owned(), false)
            } else {
                let recent = scene.recent.iter().rev().take(2).collect::<Vec<_>>();
                // The next sentence may supply the most useful detail without
                // naming its subject again. Keep it with the matched sentence.
                let opening = setting.split('“').next().unwrap_or_default().trim();
                let context = if opening.chars().count() <= 520
                    && relevant
                        .trim()
                        .split_inclusive(['.', '!', '?'])
                        .all(|sentence| opening.contains(sentence.trim()))
                {
                    opening
                } else {
                    relevant.trim()
                };
                let focus = if let Some(name) = subject.as_ref().filter(|_| advice && !preference) {
                    shared_setting = Some(context.to_owned());
                    format!("{} My question: {} We have the {name} right here. Suggest a single physical move using the {name}. Let them decide for themselves. Speak directly to me in under 18 words.", json!(context), json!(draft))
                } else {
                    let mut focus = format!("Visible scene: {}.", json!(context));
                    if !recent.is_empty() {
                        focus.push_str(&format!(" Recent conversation: {}.", json!(recent)));
                    }
                    focus
                };
                (focus, true)
            }
        };
        let prompt = if !grounded {
            format!("You are {} at {}. Your outlook: {}. Visitor asks: {}. {} No one has acted yet. In your own first person, one complete sentence.", scene.speaker,scene.here,scene.own_persona,json!(draft),focus)
        } else if subject.is_some() && advice && !preference {
            format!("Your task is to help the person in the question make their own choice. {focus} Avoid describing the surroundings. Give a practical suggestion in one sentence.")
        } else {
            format!("You are {}. {} {} Answer my question: {}. Suggest one practical way to use what's in front of us right now. Be specific and brief.", scene.speaker,scene.own_persona,focus,json!(draft))
        };
        // A grammar-forced period at the character limit can turn a
        // partial token into an apparent complete word. For practical
        // advice leave room beyond the reader's 200-byte acceptance
        // limit and keep only a naturally finished sentence.
        let speech = if grounded {
            json!({"type":"string","maxLength":245})
        } else {
            json!({"type":"string","pattern":r"^(I'd (rather |like to |try |choose |pick |stay |go )|I (want to |would |prefer |haven't |need |can't decide |want a |think I'd ))[A-Za-z][^.!?\n]{3,105}[.!?]$"})
        };
        // If the question supplies an instrument, the player is asking
        // what to do with it. A generic request to question a witness can
        // answer an entirely different problem in the same opening.
        let instrument = subject
            .as_deref()
            .filter(|_| grounded && advice && alternatives.is_none());
        let suggestion =
            if let (Some(name), Some(setting)) = (instrument, shared_setting.as_deref()) {
                visible_feature(
                    &|line| scene.unsupported_object(draft, line).is_none(),
                    setting,
                    name,
                    &scene.speaker,
                    &scene.own_persona,
                    draft,
                    &mut generate,
                )
            } else if grounded
                && advice
                && alternatives.is_none()
                && instrument.is_none()
                && applied
                && (has("choose") || has("decide"))
            {
                witness_suggestion(scene, draft, &mut generate)
            } else {
                None
            };
        let line = suggestion.or_else(|| {
            let mut propose = |prompt| {
                let raw = generate(Generation {
                    role: Role::Narrator,
                    prompt,
                    max_tokens: if instrument.is_some() { 90 } else { 82 },
                    schema: Some(json!({"type":"object","additionalProperties":false,
                        "properties":{"text":speech},"required":["text"]})),
                }).ok()?;
                spoken_question::spoken_reply(&raw, draft, &scene.speaker)
                    .filter(|line| !grounded || !scene.assigns_self_as_other(line))
                    .filter(|line| instrument.is_none_or(|name|
                        uses_instrument(name, line) && spoken_question::displayable_speech(line, &scene.own_persona)))
            };
            let first = propose(prompt);
            let Some(name) = instrument else { return first; };
            if first.is_none() {
                return propose(format!(
                    "I ask {}. The {name} is already here. Mention it in one brief suggestion. Describe a concrete move that would help with the choice.", json!(draft)
                ));
            }
            let Some(setting) = shared_setting.as_deref() else {
                return first;
            };
            // Mentioning the prop may still just paraphrase the question.
            // Prefer a suggestion tied to another visible detail, without
            // making an exact noun match a requirement for speaking.
            let topic = named_parties::tokens(draft);
            let visible = named_parties::tokens(setting);
            let adds_detail = |line: &str| named_parties::tokens(line).iter().any(|word| {
                word.len() > 3 && !topic.contains(word) && visible.contains(word)
            });
            if first.as_deref().is_some_and(adds_detail) {
                return first;
            }
            let retry = format!(
                "You are {}. {} {} My question: {} We have the {name}. How might someone use it with something else they can see here? Suggest one specific physical gesture. Mention the {name} and keep it short.",
                scene.speaker, scene.own_persona, json!(setting), json!(draft)
            );
            propose(retry).filter(|line| adds_detail(line)).or(first)
        })
            .filter(|line| spoken_question::displayable_speech(line, &scene.own_persona))
            .filter(|line| {
                alternatives.is_none() || {
                    let lower = line.to_lowercase();
                    let ordinal = [
                        "the first",
                        "the second",
                        "option one",
                        "option two",
                        "first option",
                        "second option",
                    ]
                    .iter()
                    .any(|which| lower.contains(which));
                    !ordinal
                        && scene
                            .personal_words
                            .as_ref()
                            .is_none_or(|(_, owner, prior)| {
                                owner != &scene.speaker || !line.eq_ignore_ascii_case(prior)
                            })
                }
            });
        let line = if let Some(line) = line {
            line
        } else {
            let (first, second) = alternatives?;
            let prompt = format!("You are {}. {} Choose between the actual offers or ask the visitor to let you decide later. First: {} Second: {} What would YOU like?",scene.speaker,scene.own_persona,json!(first),json!(second));
            let first_option = first.trim_end_matches([',', ' ']);
            let first_option = first_option
                .split_once(',')
                .map_or(first_option, |(_, offer)| offer.trim());
            let first_option = [
                "would you like ",
                "do you want ",
                "would you choose ",
                "do you prefer ",
            ]
            .iter()
            .find_map(|lead| {
                first_option
                    .to_ascii_lowercase()
                    .strip_prefix(lead)
                    .map(|tail| &first_option[first_option.len() - tail.len()..])
            })
            .unwrap_or(first_option);
            let opts = [
                format!("I'd choose “{first_option}.”"),
                format!("I'd choose “{second}.”"),
                format!(
                    "I'd like more time before I choose between “{first_option}” and “{second}.”"
                ),
            ];
            let raw=generate(Generation{role:Role::Narrator,prompt,max_tokens:38,schema:Some(json!({"type":"object","properties":{"answer":{"enum":opts}},"required":["answer"],"additionalProperties":false}))}).ok()?;
            let v: Value = serde_json::from_str(&raw).ok()?;
            let picked = v["answer"].as_str()?;
            if !opts.iter().any(|s| s == picked) {
                return None;
            }
            picked.to_owned()
        };
        (line, "Give them the choice", "In their own words", None)
    } else {
        return None;
    };
    let wire = if let Some(source) = basis {
        json!({"act":"respond","original":draft,"line":line,"basis":source})
    } else {
        json!({"act":"respond","original":draft,"line":line,"personal_words":{"answering":null}})
    };
    let text = format!("Open scene: {wire}");
    if checked(&text, label).as_deref() != Some(target) {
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
