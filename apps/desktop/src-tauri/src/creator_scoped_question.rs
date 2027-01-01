// Answer questions about a place or a sound before classifying them as a new
// object or task. All named places come from the same speaker-facing menu.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

// Ask whether an observation is sufficient for an action, regardless of the
// verb the player uses. A question like "would you ...?" alone could be an
// invitation. Leave it on the normal request path unless a reason is given.
fn advice_on_evidence<'a>(speaker: &str, draft: &'a str) -> Option<&'a str> {
    let question = opening_question::question_for_speaker(speaker, draft)?;
    if question.contains(['“', '”', '"']) {
        return None;
    }
    let lower = question.to_ascii_lowercase();
    let pair = [
        " on the strength of ",
        " on the basis of ",
        " based on ",
        " going by ",
        " judging by ",
        " just because ",
        " because of ",
        " given ",
        " from just ",
        " from that ",
        " from this ",
        " just from ",
        " just by ",
    ]
    .iter()
    .filter_map(|sep| lower.find(sep))
    .min();
    let action = if let Some(start) = [
        "should i ",
        "should we ",
        "would you ",
        "would it make sense to ",
        "do you think i should ",
        "do you think we should ",
        "would it be wise to ",
        "is it safe to ",
        "would it be fair to ",
    ]
    .iter()
    .find_map(|lead| lower.starts_with(lead).then_some(lead.len()))
    {
        question.get(start..pair?)?
    } else {
        if !["is ", "does ", "do ", "are ", "would ", "could ", "can "]
            .iter()
            .any(|lead| lower.starts_with(lead))
        {
            return None;
        }
        let start = [
            " enough to ",
            " enough reason to ",
            " reason enough to ",
            " enough evidence to ",
            " grounds to ",
            " good reason to ",
            " warrant ",
            " justify ",
        ]
        .iter()
        .filter_map(|sep| lower.find(sep).map(|i| i + sep.len()))
        .min()?;
        &question[start..]
    };
    let action = action.trim_matches([',', ' ']);
    (action.len() <= 96
        && action.split_whitespace().count() >= 2
        && !action.contains([',', ':'])
        && !action
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case("or")))
    .then_some(action)
}

// Qwen chooses the advice and invents the next check from the speaker's
// evidence. Restrict the check to a proposal. Never record it as performed.
fn considered_advice(
    scene: &WayfindingScene,
    draft: &str,
    action: &str,
    conditional: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = if conditional {
        format!("Speak as {}. {}. Recent shared conversation: {}. Here: {}. The player asks {}. You cannot assume anyone must {}. Suggest one small practical check before anyone decides. Use a concrete detail from your own recent work. Speak in your voice. Do not invent a rule, people, supplies or a result. Give only a short suggestion beginning I'd or Could we.",
            scene.speaker, scene.own_persona, json!(scene.recent), json!(scene.current_place), json!(draft), json!(action))
    } else {
        format!("You are {}. {} Situation: {}. Facts you can use: {}. Recent words: {}. Question: {}. They are weighing the evidence for a choice. Decide whether they should wait, leave the choice reversible, or check first. Propose one concrete way to learn what the evidence means. Mention a person, object or place FROM THE SCENE. Do not discuss availability, repeat their decision or invent facts. Speak directly, as one short suggestion.",
        scene.speaker, scene.own_persona, json!(scene.opening_evidence),json!(scene.evidence),json!(scene.recent),json!(draft))
    };
    let raw=generate(Generation{role:Role::Narrator,prompt,max_tokens:92,
        schema:Some(json!({"type":"object","additionalProperties":false,"required":["stance","text"],
            "properties":{"stance":{"enum":["wait","provisional","check"]},
            "text":{"type":"string","pattern":r"^(I'd |Could we |Let's )(ask|look|compare|check|try|test|show|watch|listen|find|see|take|hear|read|give|have|let|put|start|speak|follow) [^.!?\n]{9,118}[.?]$"}}}))}).ok()?;
    let response: Value = serde_json::from_str(&raw).ok()?;
    let stance = match response["stance"].as_str()? {
        "wait" => "I wouldn't act on that alone.",
        "provisional" => "Only if there's room to change our minds.",
        "check" => "I'd want another check.",
        _ => return None,
    };
    let line = spoken_question::spoken_reply(&raw, draft, &scene.speaker)?;
    let lower = line.to_lowercase();
    if !["i'd ", "could we ", "let's "]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
        || !spoken_question::displayable_speech(&line, &scene.own_persona)
        || scene.unsupported_object(draft, &line).is_some()
        || scene.assigns_self_as_other(&line)
        || [
            "availability",
            "available",
            "whether it is free",
            "sufficient",
            "the evidence",
            "the prop",
            "the situation",
            "the decision",
        ]
        .iter()
        .any(|term| lower.contains(term) && !draft.to_lowercase().contains(term))
        || lower.contains("already ")
    {
        return None;
    }
    let named = named_parties::tokens(&line);
    let sources = if conditional {
        // The player can introduce the condition. Its objects may be used in
        // a suggestion, without recording the hypothetical as an observation.
        named_parties::tokens(&format!(
            "{} {} {}",
            scene.recent.join(" "),
            scene.here,
            draft
        ))
    } else {
        named_parties::tokens(&format!(
            "{} {} {}",
            scene.opening_evidence.as_deref().unwrap_or(""),
            scene.evidence.join(" "),
            scene.recent.join(" ")
        ))
    };
    let target = named_parties::tokens(action);
    if !named.iter().any(|w| {
        w.len() >= 4
            && !matches!(
                w.as_str(),
                "that"
                    | "this"
                    | "with"
                    | "from"
                    | "your"
                    | "what"
                    | "have"
                    | "there"
                    | "them"
                    | "before"
                    | "could"
                    | "would"
                    | "should"
                    | "give"
                    | "show"
                    | "look"
                    | "check"
                    | "want"
                    | "please"
                    | "make"
                    | "does"
                    | "they"
                    | "their"
                    | "might"
                    | "hear"
                    | "first"
                    | "start"
            )
            && sources.contains(w)
            && !target.contains(w)
    }) {
        return None;
    }
    if conditional {
        // New comparisons and methods are suggestions, not witnessed facts.
        // Keep the topic anchor above without imposing the scene's vocabulary.
        // A suggestion must add a grounded next step, never a new obligation.
        if [
            " must ",
            " need to ",
            " have to ",
            " required ",
            " will ",
            " already ",
        ]
        .iter()
        .any(|term| lower.contains(term))
            || lower.contains(&action.to_lowercase())
        {
            return None;
        }
        return Some(format!("I wouldn't assume anyone has to {action}. {line}"));
    }
    Some(format!("{stance} {line}"))
}

// A request for a recommendation may name the same prop as a fact lookup.
// Treat it as advice only when the player asks a single decision question.
fn asks_for_decision(scene: &WayfindingScene, draft: &str) -> bool {
    let Some(question) = draft.trim().strip_suffix('?') else {
        return false;
    };
    if question.contains(['.', '!', '?', ';', '\n', '"', '“', '”']) {
        return false;
    }
    let question = question.to_lowercase();
    let speaker = scene.speaker.to_lowercase();
    let question = question
        .split_once(',')
        .filter(|(name, _)| {
            let name = name.trim();
            name == speaker || speaker.split_whitespace().next() == Some(name)
        })
        .map_or(question.as_str(), |(_, words)| words.trim());
    let decision = question
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| {
            matches!(
                word,
                "choose"
                    | "chooses"
                    | "choice"
                    | "decide"
                    | "decision"
                    | "pick"
                    | "guide"
                    | "trust"
                    | "rely"
                    | "recommend"
            )
        });
    let indirect_choice = question.contains(" tell ")
        && [" where to ", " whether to ", " which to "]
            .iter()
            .any(|cue| question.contains(cue));
    (decision || indirect_choice)
        && (question.starts_with("should ")
            || question.starts_with("would you rely ")
            || question.starts_with("would you trust ")
            || question.starts_with("would you recommend ")
            || question.contains(" enough to ")
            || (["could ", "can ", "does ", "would "]
                .iter()
                .any(|lead| question.starts_with(lead))
                && !["could you ", "can you ", "would you "]
                    .iter()
                    .any(|lead| question.starts_with(lead))
                && [" tell ", " guide ", " help ", " prove "]
                    .iter()
                    .any(|cue| question.contains(cue))))
}

/// A consultation question names a possible source of consent. Only use
/// people on the player's current cast and travel menus, and do not add the
/// person to the turn's audience or infer any preference they haven't voiced.
fn sharing_consultation<'a>(scene: &'a WayfindingScene, draft: &str) -> Option<(&'a str, bool)> {
    let target = named_parties::sharing_consultation_target(draft, &scene.speaker)?;
    mentioned_helper(scene, &target).map(|name| (name, target.iter().any(|word| word == "who")))
}

fn mentioned_helper<'a>(scene: &'a WayfindingScene, target: &[String]) -> Option<&'a str> {
    let visible_names = scene
        .present_helpers
        .iter()
        .chain(scene.exits.iter().flat_map(|(_, residents)| residents))
        .filter(|name| *name != &scene.speaker)
        .map(String::as_str);
    let mut matches = visible_names
        .filter_map(|name| {
            let full = named_parties::tokens(name);
            let first = full.first()?;
            let length = if target.starts_with(&full) {
                full.len()
            } else if target.first() == Some(first) {
                1
            } else {
                return None;
            };
            Some((length, name))
        })
        .collect::<Vec<_>>();
    matches.sort_unstable();
    matches.dedup();
    match matches.as_slice() {
        [.., (other_length, _), (length, _)] if other_length == length => None,
        [.., (_, name)] => Some(name),
        [] => None,
    }
}

// Asking whether an option would be compulsory is neither a request to do
// it nor a lookup about a named object. Preserve the player's own description
// of the possible cost. Never turn the condition into a fact or a promise.
fn conditional_requirement<'a>(speaker: &str, draft: &'a str) -> Option<(&'a str, [String; 2])> {
    let question = opening_question::question_for_speaker(speaker, draft)?;
    if question.contains(['“', '”', '"', ':']) {
        return None;
    }
    let folded = question.to_ascii_lowercase();
    let lower = folded.trim();
    let lower = lower
        .split_once(',')
        .filter(|(aside, _)| matches!(aside.trim(), "wait" | "so" | "but" | "hang on" | "then"))
        .map_or(lower, |(_, rest)| rest.trim());
    let clause = if let Some(condition) = lower.strip_prefix("if ") {
        let (given, ask) = condition.split_once(',')?;
        if given.trim().is_empty() {
            return None;
        }
        ask.trim()
    } else {
        let (ask, given) = lower.split_once(" if ")?;
        if given.trim().is_empty() {
            return None;
        }
        ask.trim()
    };
    let (modal, rest) = clause.split_once(' ')?;
    if !matches!(modal, "will" | "would" | "do" | "does" | "could" | "might") {
        return None;
    }
    let (subject, action) = [
        " have to ",
        " need to ",
        " be required to ",
        " be forced to ",
    ]
    .iter()
    .find_map(|sep| rest.split_once(sep))?;
    let action = action.trim();
    if subject.is_empty()
        || subject.split_whitespace().count() > 5
        || action.is_empty()
        || action.chars().count() > 68
        || clause.contains([',', '“', '”'])
        || clause.contains(" or ")
    {
        return None;
    }
    // Recover original casing, including proper names, from the same ASCII-folded slice.
    let start = folded.find(clause)? + clause.len() - action.len();
    let action = &question[start..start + action.len()];
    let advice = match subject {
        "i" | "we" | "you" => "Let's check the terms before we commit.",
        _ => "I'd explain what we know and ask what they want to do.",
    };
    Some((action, [
        format!("I wouldn't assume anyone has to {action}. {advice}"),
        format!("Before anyone has to {action}, I'd ask who sets that condition. I can't decide it for them."),
    ]))
}

pub(super) fn decision_answer(
    scene: &WayfindingScene,
    draft: &str,
    inspection: Option<(&str, &str)>,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let consultation = sharing_consultation(scene, draft);
    let words = named_parties::tokens(draft);
    let possible_listener = named_parties::disclosure_under_discussion(&words)
        .and_then(|target| mentioned_helper(scene, target));
    let requirement = conditional_requirement(&scene.speaker, draft);
    let advice = advice_on_evidence(&scene.speaker, draft);
    if inspection.is_none()
        && consultation.is_none()
        && possible_listener.is_none()
        && advice.is_none()
        && requirement.is_none()
        && !asks_for_decision(scene, draft)
    {
        return None;
    }
    if let Some(action) = requirement
        .as_ref()
        .map(|(action, _)| *action)
        .or(advice)
        .filter(|_| inspection.is_none() && consultation.is_none() && possible_listener.is_none())
    {
        if let Some(line) =
            considered_advice(scene, draft, action, requirement.is_some(), &mut generate)
        {
            if let Some(answer) =
                checked_advice(draft, &line, "Ask for a decision", profile, &checked)
            {
                return Some(answer);
            }
        }
    }
    let scene_facts = scene
        .current_place
        .iter()
        .chain(scene.opening_evidence.iter())
        .flat_map(|text| opening_question::opening_sentences(text))
        .take(8)
        .collect::<Vec<_>>();
    let evidence = scene.evidence.iter().take(5).collect::<Vec<_>>();
    let recent = scene.recent.iter().take(3).collect::<Vec<_>>();
    let question = draft.to_lowercase();
    let personal_choice = [
        " for them",
        " for her",
        " for him",
        " for someone",
        " let them ",
        " let her ",
        " let him ",
        " for themselves",
    ]
    .iter()
    .any(|cue| question.contains(cue))
        || (question.contains(" tell ") && question.contains(" where to "));
    let relevant_limit = scene_facts
        .iter()
        .copied()
        .chain(
            evidence
                .iter()
                .flat_map(|text| opening_question::opening_sentences(text)),
        )
        .find(|fact| {
            let fact = fact.to_lowercase();
            let has_limit = [" cannot ", " can't ", " not ", " only "]
                .iter()
                .any(|cue| fact.contains(cue));
            has_limit
                && fact
                    .split(|ch: char| !ch.is_alphanumeric())
                    .filter(|word| {
                        word.len() >= 4
                            && !matches!(
                                *word,
                                "that"
                                    | "this"
                                    | "there"
                                    | "what"
                                    | "which"
                                    | "could"
                                    | "would"
                                    | "should"
                                    | "only"
                                    | "does"
                            )
                    })
                    .any(|word| {
                        question
                            .split(|ch: char| !ch.is_alphanumeric())
                            .any(|term| term == word)
                    })
        });
    // Each line stays advisory. A choice belonging to a person calls for
    // their input. A factual threshold calls for an observation, not consent.
    let lines = if let Some((helper, task)) = inspection {
        [
            format!("Ask {helper} if they’d like to {task}. We can wait for their answer."),
            format!("I’d check with {helper} first. Ask if they want to {task}."),
        ]
    } else if let Some((person, asks_who)) = consultation {
        if asks_who {
            [
                format!("Ask {person} who should do the telling. I’d wait for their answer."),
                format!(
                    "Check with {person} first. Let them say who they’d like to speak for them."
                ),
            ]
        } else {
            [
                format!(
                    "Ask {person} what they’re comfortable sharing. I’d wait for their answer."
                ),
                format!("Check with {person} first. Let them say what they want passed on."),
            ]
        }
    } else if let Some(person) = possible_listener {
        [
            format!("I'd ask {person} if they want to hear it first. You can leave the details out until then."),
            format!("If you tell {person}, stick to what you know firsthand. Leave room for their side."),
        ]
    } else if let Some((_, lines)) = requirement {
        lines
    } else if personal_choice {
        [
            "I wouldn’t decide for them from this alone. I’d let them see it and choose.".into(),
            "Show them what we know, then let them tell us what works for them.".into(),
        ]
    } else if let (Some(_), Some(person)) = (advice, scene.present_helpers.first()) {
        [
            format!(
                "I wouldn’t rely on that alone. Ask {person} what they’d check before deciding."
            ),
            format!(
                "I’d keep that open. Let’s ask {person} for a second opinion before we decide."
            ),
        ]
    } else if let Some(limit) = relevant_limit {
        [
            format!("{limit} I’d check the actual condition before deciding."),
            format!("{limit} I’d use that to plan a check, not to settle the decision."),
        ]
    } else {
        [
            "It’s a clue. I’d compare it with what we can actually see before deciding.".into(),
            "I wouldn’t rely on that alone. Let’s find a separate way to check.".into(),
        ]
    };
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!(
            "You are {}. Your outlook: {}. Your current place and visible evidence: {}. Shared facts: {}. Recent exchange: {}. The player asks {}. Choose the line that answers the decision. A mark or account can be a clue without proving the result. If the player is asking whether someone should choose for themselves, address that choice directly. Do not recite the clue, perform an action, decide for a visitor, or claim that any proposed check has happened.",
            scene.speaker, json!(scene.own_persona), json!(scene_facts), json!(evidence),
            json!(recent), json!(draft)
        ),
        schema: Some(json!({"type":"object","properties":{"reply":{"enum":lines}},
            "required":["reply"],"additionalProperties":false})),
        max_tokens: 64,
    }).ok()?;
    let result: Value = serde_json::from_str(&raw).ok()?;
    let line = result["reply"].as_str()?;
    if !lines.iter().any(|candidate| candidate == line) {
        return None;
    }
    let label = if inspection.is_some() {
        "Ask about a proposed helper"
    } else if consultation.is_some() || possible_listener.is_some() {
        "Ask before sharing"
    } else {
        "Ask for a decision"
    };
    checked_advice(draft, line, label, profile, &checked)
}
fn checked_advice(
    draft: &str,
    line: &str,
    label: &str,
    profile: &str,
    checked: &impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    );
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

pub(super) fn observation_for_question<'a>(
    scene: &'a WayfindingScene,
    draft: &str,
) -> Option<&'a str> {
    let question = draft.trim().strip_suffix('?')?;
    let first = question.split_whitespace().next()?.to_ascii_lowercase();
    if question.contains(['.', '?', '!', ';'])
        || !matches!(
            first.as_str(),
            "what" | "which" | "how" | "can" | "could" | "do" | "does" | "would"
        )
    {
        return None;
    }
    scene.observation_under_constraint.as_deref()
}

pub(super) fn practical_account(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, evidence) = scene
        .completed_duty_account
        .as_ref()
        .or(scene.listening_duty_account.as_ref())
        .or(scene.handoff_question.as_ref())
        .or(scene.recent_comparison_account.as_ref())
        .or(scene.recent_duty_account.as_ref())
        .or(scene.practical_account.as_ref())
        .or(scene.coordinated_account.as_ref())?;
    let completed_duty = scene.completed_duty_account.is_some();
    let listening_duty = !completed_duty && scene.listening_duty_account.is_some();
    let handoff_question = !completed_duty && !listening_duty && scene.handoff_question.is_some();
    let comparison_report = !completed_duty
        && !listening_duty
        && !handoff_question
        && scene.recent_comparison_account.is_some();
    let recent_duty = !completed_duty
        && !listening_duty
        && !handoff_question
        && !comparison_report
        && scene.recent_duty_account.is_some();
    let coordinated = !completed_duty
        && !listening_duty
        && !handoff_question
        && !comparison_report
        && !recent_duty
        && scene.practical_account.is_none();
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!(
            "You are {}. The visitor asks {}. Your account is {}. Choose whether to give it directly or emphasize that anything beyond this belongs to another witness.",
            scene.speaker, json!(draft), json!(evidence)
        ),
        schema: Some(json!({"type":"object","properties":{"report":{"enum":["direct","limit"]}},
            "required":["report"],"additionalProperties":false})),
        max_tokens: 24,
    }).ok()?;
    let choice: Value = serde_json::from_str(&raw).ok()?;
    let emphasize_limit = match choice["report"].as_str()? {
        "direct" => false,
        "limit" => true,
        _ => return None,
    };
    let line = locallore::engine::Engine::practical_account_line(evidence, emphasize_limit);
    let mut wire = json!({"act":"respond","original":draft,"line":line,
        "practical_account":{"source":source,"emphasize_limit":emphasize_limit,
            "coordinated":coordinated,"recent_duty":recent_duty,"comparison_report":comparison_report,
            "listening_duty":listening_duty,"handoff_question":handoff_question,"strict_handoff":handoff_question}});
    if completed_duty {
        wire["practical_account"]["completed_duty"] = json!(true);
    }
    let text = format!("Open scene: {wire}");
    let label = "Ask what the witness can vouch for";
    let expected = match (source, handoff_question) {
        (Some(_), true) => "Handoff scope confirmed",
        (Some(_), false) if completed_duty => "Witness recalls duty",
        (Some(_), false) => "Witness recalls trial",
        (None, _) => "Firsthand account unavailable",
    };
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES
        && checked(&text, label).as_deref() == Some(expected))
    .then(|| CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            text,
            label: label.into(),
        },
        model_profile: profile.into(),
    })
}

pub(super) fn cost_answer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['.', '!', '?', ';', '\n']) {
        return None;
    }
    let facts = scene.declared_cost.as_ref()?;
    let lines = match facts.as_slice() {
        [fact] => vec![
            fact.to_owned(),
            format!("Here's what it would mean. {fact}"),
        ],
        [] => vec![
            "I can't say what that would cost from what I know.".into(),
            "I don't know what would happen under those terms.".into(),
        ],
        _ => vec![
            "I know more than one arrangement. Which do you mean?".into(),
            "Which of the proposed terms do you mean?".into(),
        ],
    };
    let raw=generate(Generation{role:Role::Narrator,max_tokens:100,
        prompt:format!("Speak as {}. The visitor asks {}. This is a discussion before anyone acts. Give the known trade-off, say what you don't know, or ask which of several terms they mean.",scene.speaker,json!(draft)),
        schema:Some(json!({"type":"object","properties":{"line":{"enum":lines}},"required":["line"],"additionalProperties":false}))}).ok()?;
    let chosen: Value = serde_json::from_str(&raw).ok()?;
    let line = lines
        .iter()
        .find(|s| Some(s.as_str()) == chosen["line"].as_str())?;
    let mut wire = json!({"act":"respond","original":draft,"line":line});
    if let [source] = facts.as_slice() {
        wire["basis"] = json!(source);
    }
    let text = format!("Open scene: {wire}");
    let label = "Ask about a possible cost";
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

pub(super) fn new_idea(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (_, question, prior) = scene.alternative.as_ref()?;
    // Offering a suggestion is not undertaking a job. Keep explicit
    // invitations, performed actions and questions about past words separate.
    // A forced binary classification commonly picks the first or last
    // option. Read the request in the director's own paraphrase instead.
    let intent = generate(super::wayfinding::meaning(draft))
        .ok()?
        .to_lowercase();
    let verb = intent.split_once(" to ")?.1.split_whitespace().next()?;
    if !matches!(
        verb,
        "suggest" | "consider" | "think" | "recommend" | "propose" | "imagine"
    ) {
        return None;
    }

    let problem = question
        .trim_end_matches('?')
        .rsplit(['.', '!', ';', '\n'])
        .next()?
        .trim();
    for prompt in [
        format!("The problem: {problem}?\nYour friend asks: {draft}\nSuggest a simple idea, without technology. Answer in a single short sentence."),
        format!("A friend asks: {draft} Think creatively. Give one suggestion. Answer briefly, with your idea only."),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(json!({"type":"object","properties":{"idea":{"type":"string",
                "pattern":"^[A-Za-z][a-zA-Z ,’'-]{4,144}[.!?]$"}},"required":["idea"],"additionalProperties":false})),
            max_tokens: 78,
        }).ok()?;
        let parsed = serde_json::from_str::<Value>(&raw).ok()?;
        let line = parsed["idea"].as_str()?.trim();
        if super::spoken_question::echoes_player(draft, line)
            || super::spoken_question::echoes_player(prior, line)
            || line.ends_with(",?") { continue; }
        if let Some(answer) = checked_advice(draft, line, "Suggest another idea", profile, &checked) {
            return Some(answer);
        }
    }
    None
}

pub(super) fn previous_idea(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if scene.recent_advice.is_empty() {
        return None;
    }
    // Give the director the actual words to evaluate. Classifying a
    // question about an earlier proposal without seeing it was routinely
    // mistaken for an invitation to invent another one.
    for (source, advice) in &scene.recent_advice {
        let raw = generate(Generation {
            role: Role::Director,
            prompt: format!("My question: {}. Does the following quotation answer that question? {}. Answer yes or no.",json!(draft),json!(advice)),
            schema: Some(json!({"type":"object","properties":{"answer":{"enum":["yes","no"]}},
                "required":["answer"],"additionalProperties":false})),
            max_tokens: 15,
        }).ok()?;
        if serde_json::from_str::<Value>(&raw).ok()?["answer"] != "yes" {
            continue;
        }
        let wire = json!({"act":"respond","original":draft,"line":format!("“{advice}”"),"own_suggestion":source});
        let text = format!("Open scene: {wire}");
        let label = "Recall their earlier words";
        if checked(&text, label).as_deref() == Some("Own suggestion recalled") {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            });
        }
    }
    None
}

pub(super) fn own_suggestion(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    generate: impl FnOnce(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, advice, lines) = scene.own_suggestion.as_ref()?;
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!(
            "You are {}. Your outlook: {}. You previously suggested {}. The player asks {}. Choose the response you would say: first = {}, second = {}.",
            scene.speaker, scene.disposition, json!(advice), json!(draft), json!(lines[0]), json!(lines[1])
        ),
        schema: Some(json!({"type":"object","properties":{"answer":{"enum":["first","second"]}},
            "required":["answer"],"additionalProperties":false})),
        max_tokens: 24,
    }).ok()?;
    let chosen: Value = serde_json::from_str(&raw).ok()?;
    let line = match chosen["answer"].as_str()? {
        "first" => &lines[0],
        "second" => &lines[1],
        _ => return None,
    };
    let wire = json!({"act":"respond","original":draft,"line":line,"own_suggestion":source});
    let text = format!("Open scene: {wire}");
    let label = "Ask about the speaker's suggestion";
    (checked(&text, label).as_deref() == Some("Own suggestion recalled")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

pub(super) fn inquiry(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (title, answers) = scene
        .position_question
        .as_ref()
        .or(scene.inquiry.as_ref())?;
    let scope = if scene.position_question.is_some() {
        "The player may move within this room. Choose only your own response. Honor any specific agreement that already exists. Never assert the result of an observation."
    } else {
        "Leave decisions with each person. Do not start work or promise an outcome."
    };
    let choices = answers
        .iter()
        .enumerate()
        .map(|(index, line)| (index.to_string(), line))
        .collect::<Vec<_>>();
    let keys = choices.iter().map(|(key, _)| key).collect::<Vec<_>>();
    let prompt = format!(
        "You are {}, at {}. Your outlook: {}. The player says {}. Choose the key for the response that fits your voice. {scope} Options: {}",
        scene.speaker, scene.here, scene.disposition, json!(draft), json!(choices),
    );
    let raw = generate(Generation { role: Role::Narrator, prompt, max_tokens: 24, schema: Some(json!({
        "type":"object","properties":{"answer":{"enum":keys}},"required":["answer"],"additionalProperties":false
    })) }).ok()?;
    let selected: Value = serde_json::from_str(&raw).ok()?;
    let key = selected["answer"].as_str()?;
    let (_, answer) = choices.iter().find(|(choice, _)| choice == key)?;
    let label = "Answer the open question";
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":answer})
    );
    (checked(&text, label).as_deref() == Some(title.as_str())).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

pub(super) fn capability(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['.', '?', ';', '!', '\n']) {
        return None;
    }
    let lower = question.to_lowercase();
    let question = lower
        .split_once(',')
        .filter(|(name, _)| {
            scene.speaker.eq_ignore_ascii_case(name)
                || scene
                    .speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| first.eq_ignore_ascii_case(name))
        })
        .map_or(lower.as_str(), |(_, rest)| rest.trim());
    let asked = ["can ", "could ", "does "]
        .iter()
        .find_map(|prefix| question.strip_prefix(prefix))?;
    let object = ["the ", "this ", "that "]
        .iter()
        .find_map(|article| asked.strip_prefix(article))?;
    let names_tool = |text: &str, name: &str| {
        let lower = name.to_lowercase();
        let starts_tool = |label: &str| {
            text.strip_prefix(label)
                .is_some_and(|rest| rest.starts_with(' '))
        };
        starts_tool(&lower) || lower.split_whitespace().last().is_some_and(starts_tool)
    };
    let mut tools = scene
        .props
        .iter()
        .filter(|(name, _)| names_tool(object, name));
    let (tool, uses) = tools.next()?;
    if tools.next().is_some() || uses.is_empty() {
        return None;
    }
    let noun = tool.split_whitespace().last()?.to_lowercase();
    let mentions_tool = |fact: &str| {
        fact.split(|c: char| !c.is_alphanumeric())
            .any(|word| word.eq_ignore_ascii_case(&noun))
    };
    let limits = |fact: &str| {
        let fact = fact.to_lowercase();
        [" cannot ", " can't ", " only ", " does not "]
            .iter()
            .any(|word| fact.contains(word))
    };
    let mut lines: Vec<String> = scene
        .current_place
        .iter()
        .map(String::as_str)
        .chain(scene.evidence.iter().map(String::as_str))
        .flat_map(super::opening_question::opening_sentences)
        .filter(|fact| mentions_tool(fact) && limits(fact))
        .map(str::to_owned)
        .collect();
    lines.sort();
    lines.dedup();
    if lines.is_empty() {
        lines.push(format!(
            "The {tool} can {}. That’s the use I know here.",
            uses.join(" or ").to_lowercase()
        ));
    }
    let raw=generate(Generation {role:Role::Narrator, max_tokens:90,
        prompt:format!("You are {}. The visitor is asking a question about a tool, not asking you to start a trial. Choose the fact that directly answers {}. Don’t offer custody, perform a test, or claim a result.", scene.speaker, json!(draft)),
        schema:Some(json!({"type":"object","properties":{"reply":{"enum":lines}}, "required":["reply"],"additionalProperties":false})),
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["reply"].as_str()?;
    if !lines.iter().any(|candidate| candidate == line) {
        return None;
    }
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    );
    let label = "Ask about a tool’s capabilities";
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

/// Ask how to follow up on a completed attempt. The limits come from scene
/// facts, and asking a helper to check remains a choice for a later turn.
pub(super) fn next_check(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if scene.division.as_ref()?.step != "perform" || draft.contains(['"', '“', '”']) {
        return None;
    }
    let question = draft
        .trim_end()
        .strip_suffix('?')?
        .rsplit(['.', ';', '!', '\n'])
        .next()?
        .trim();
    let lower = question.to_lowercase();
    let (check, helper) = lower.split_once(" and who ")?;
    if !["could check ", "might check ", "would check ", "can check "]
        .iter()
        .any(|verb| helper.starts_with(verb))
    {
        return None;
    }
    let question = check.trim_start();
    let subject = ["what ", "which "].iter().find_map(|word| {
        question.strip_prefix(word).or_else(|| {
            question
                .split_once(&format!(", {word}"))
                .map(|(_, rest)| rest)
        })
    })?;
    let subject = [
        " can we check",
        " could we check",
        " should we check",
        " can we use",
        " could we use",
    ]
    .iter()
    .find_map(|clause| subject.split_once(clause).map(|(subject, _)| subject))?;
    let terms = subject
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() > 3 && !matches!(*word, "source" | "other" | "another" | "here"))
        .collect::<Vec<_>>();
    if terms.is_empty() {
        return None;
    }
    let limits = scene
        .evidence
        .iter()
        .chain(scene.current_place.iter())
        .flat_map(|evidence| opening_question::opening_sentences(evidence))
        .filter(|fact| {
            let lower = fact.to_lowercase();
            [" cannot ", " can't ", " can only ", " does not "]
                .iter()
                .any(|word| lower.contains(word))
                && lower
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| terms.contains(&word))
                && fact.len() <= 165
        })
        .take(2)
        .collect::<Vec<_>>();
    let mut lines = Vec::new();
    for limit in limits {
        for name in &scene.present_helpers {
            let short = name.split_whitespace().next().unwrap_or(name);
            lines.push(format!(
                "{}. Ask {short} whether they have a separate way to check.",
                limit.trim_end_matches(['.', '!', '?'])
            ));
        }
        if scene.present_helpers.is_empty() {
            lines.push(format!("{}. I’d keep the decision open until we find someone who can check another source.",
                limit.trim_end_matches(['.', '!', '?'])));
        }
    }
    if lines.is_empty() {
        return None;
    }
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!("You are {}. Your outlook is {}. The player asks {} about what to check next and who might help. Choose a grounded answer to both parts. Don’t claim the next check is done or promise another person’s help.",
            scene.speaker, scene.own_persona, json!(draft)),
        schema: Some(json!({"type":"object","properties":{"reply":{"enum":lines}},
            "required":["reply"],"additionalProperties":false})),
        max_tokens: 100,
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["reply"].as_str()?;
    if !lines.iter().any(|candidate| candidate == line) {
        return None;
    }
    let mut wire = json!({"act":"respond","line":line,"original":draft});
    if let Some(motion) = locallore::engine::Engine::visible_player_action(draft) {
        // A literal visible action is already checked by the engine. Keep it
        // as the basis of this same spoken turn rather than asking again.
        wire["basis"] = json!(motion);
    }
    let text = format!("Open scene: {wire}");
    let label = "Ask who can make the next check";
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

/// A tool in a reported capability can be the reason for asking about a
/// different source, rather than a request to operate the reported tool.
pub(super) fn asks_for_separate_check(scene: &WayfindingScene, draft: &str) -> bool {
    fn tokens(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
    }

    let text = draft.trim().to_lowercase();
    let Some((report, rest)) = text.split_once('.') else {
        return false;
    };
    let Some(question) = rest.rsplit(['.', ';', '\n']).next().map(str::trim) else {
        return false;
    };
    if !question.ends_with('?')
        || !["independent", "separate", "different", "another", "else"]
            .iter()
            .any(|word| tokens(question).any(|part| part == *word))
        || !["check", "verify", "find", "consult"]
            .iter()
            .any(|word| tokens(question).any(|part| part == *word))
        || !["can you ", "could you ", "how ", "who ", "where ", "what "]
            .iter()
            .any(|lead| question.starts_with(lead))
    {
        return false;
    }
    let has_report = scene
        .present_helpers
        .iter()
        .chain(scene.exits.iter().flat_map(|(_, people)| people))
        .any(|name| {
            let name = name.to_lowercase();
            let names = [
                name.as_str(),
                name.split_whitespace().next().unwrap_or(&name),
            ];
            names.iter().any(|part| {
                report.trim_start().strip_prefix(part).is_some_and(|rest| {
                    [
                        " says ",
                        " said ",
                        " reports ",
                        " reported ",
                        " told ",
                        " explained ",
                    ]
                    .iter()
                    .any(|verb| rest.starts_with(verb))
                })
            })
        });
    has_report
        && scene.props.iter().any(|(name, _)| {
            let short = name
                .split_whitespace()
                .last()
                .unwrap_or(name)
                .to_lowercase();
            tokens(report).any(|word| word == short) && !tokens(rest).any(|word| word == short)
        })
}

pub(super) fn separate_check_reply(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let lines = [
        "I could ask for a separate check. Who would you trust to verify it?",
        "I don’t have another source here. Let’s keep the decision open while we find one.",
    ];
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!("You are {}. Your outlook is {}. The player asks {}. Choose whether to offer to look for a separate source or leave the decision open. The old tool is background. Nothing new has been checked, agreed, or done.",
            scene.speaker, scene.own_persona, json!(draft)),
        schema: Some(json!({"type":"object","properties":{"reply":{"enum":lines}},
            "required":["reply"],"additionalProperties":false})),
        max_tokens: 60,
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["reply"].as_str()?;
    if !lines.contains(&line) {
        return None;
    }
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    ))
}

pub(super) fn next_observer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (question, after) = draft.trim().split_once('?')?;
    let after = after.trim().to_lowercase().replace('’', "'");
    if !after.is_empty()
        && (!["i don't want ", "i want ", "i'd rather ", "that way "]
            .iter()
            .any(|prefix| after.starts_with(prefix))
            || after
                .trim_end_matches('.')
                .contains(['.', '?', ';', '!', '\n']))
    {
        return None;
    }
    let question = question.to_lowercase();
    if question.contains(['.', ';', '!', '\n'])
        || ![
            "can i ",
            "could i ",
            "can we ",
            "could we ",
            "should i ",
            "how can i ",
        ]
        .iter()
        .any(|lead| question.starts_with(lead))
    {
        return None;
    }
    let words = question
        .split(|c: char| !c.is_alphanumeric())
        .collect::<Vec<_>>();
    let has = |word: &str| words.contains(&word);
    if !["check", "ask", "test", "find", "compare"]
        .iter()
        .any(|word| has(word))
        || ![
            "hear", "hears", "see", "sees", "notice", "notices", "view", "sound",
        ]
        .iter()
        .any(|word| has(word))
    {
        return None;
    }
    // A named position and observer already accessible through the cast menu
    // can be suggested. A new observation or visit must still be played.
    let mut observers = scene
        .exits
        .iter()
        .filter(|(place, _)| {
            let place = place.to_lowercase();
            question.contains(&place)
                || place
                    .split_whitespace()
                    .last()
                    .is_some_and(|name| name.len() >= 4 && has(name))
        })
        .flat_map(|(place, residents)| {
            residents
                .iter()
                .filter(|resident| {
                    resident
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| has(first.to_lowercase().as_str()))
                })
                .map(move |resident| (place, resident))
        });
    let (place, name) = observers.next()?;
    if observers.next().is_some() {
        return None;
    }
    let name = name.split_whitespace().next()?;
    let lines = [
        format!("Ask {name} what they can make out from {place}. My view here can’t settle that."),
        format!("You could ask {name} for a separate check at {place}. Compare their account with mine."),
    ];
    let raw = generate(Generation {
        role: Role::Narrator, max_tokens: 85,
        prompt: format!("You are {}. Your outlook is {}. The player asks {} about a check with another witness. Suggest a separate check without assuming what that person notices, agrees to or does.", scene.speaker, scene.own_persona, json!(draft)),
        schema: Some(json!({"type":"object","properties":{"reply":{"enum":lines}},
            "required":["reply"],"additionalProperties":false})),
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["reply"].as_str()?;
    if !lines.iter().any(|candidate| candidate == line) {
        return None;
    }
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    );
    let label = "Ask how to check another position";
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

pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let question = draft.trim().strip_suffix('?')?;
    if let Some(facts) = &scene.situated_account {
        // The question asks what our position supports, not whether an absent
        // character has carried out a test. Choose an attributable statement or
        // acknowledge that these facts cannot settle it.
        let uncertain = "I can't establish that from here.";
        let lower = question.to_lowercase();
        let subject = lower
            .split_once(" about ")
            .and_then(|(_, s)| s.split_once(" from "))
            .map(|(s, _)| s)?;
        let significant = |s: &str| {
            s.split(|c: char| !c.is_alphanumeric())
                .filter(|w| {
                    w.len() > 2
                        && !matches!(
                            *w,
                            "the" | "this" | "that" | "our" | "your" | "some" | "any"
                        )
                })
                .map(|w| w.to_lowercase().trim_end_matches('s').to_owned())
                .collect::<Vec<_>>()
        };
        let terms = significant(subject);
        let names_subject = |fact: &str| {
            // A room named for a material is not an observation of that material.
            let subject_text = fact.to_lowercase().replace(&scene.here.to_lowercase(), "");
            significant(&subject_text).iter().any(|w| terms.contains(w))
        };
        // A directly relevant observation remains useful even if it cannot
        // settle the visitor's entire question. A shared opening remark can
        // connect that subject to the speaker without assigning anybody a trial.
        let own: Vec<_> = scene
            .own_scene_statements
            .iter()
            .map(String::as_str)
            .filter(|s| s.len() < 165 && s.ends_with('.') && names_subject(s))
            .collect();
        let limits: Vec<_> = facts
            .iter()
            .filter(|(_, limit)| *limit)
            .map(|(line, _)| line.as_str())
            .collect();
        let direct: Vec<_> = facts
            .iter()
            .filter(|(line, limit)| !limit && names_subject(line))
            .map(|(line, _)| line.as_str())
            .collect();
        let mut answers: Vec<(String, Option<&str>)> = direct
            .into_iter()
            .map(|line| (line.to_owned(), Some(line)))
            .collect();
        for statement in own {
            if limits.is_empty() {
                answers.push((statement.to_owned(), Some(statement)));
            } else {
                // Preserve what this person already said and label the actual
                // observation boundary without inventing a check by the witness.
                for &limit in &limits {
                    let line = format!("{statement} {limit}");
                    if line.len() < 240 {
                        answers.push((line, Some(limit)));
                    }
                }
            }
        }
        // Narrated biography is not first-person dialogue. The engine rejects a
        // speaker tag; don't offer that generation and then lose the whole question.
        if let Some(first) = scene.speaker.split_whitespace().next() {
            answers.retain(|(line, _)| {
                !(line.starts_with(&format!("{first} ")) || line.starts_with(&format!("{first},")))
            });
        }
        if answers.is_empty() {
            answers.push((uncertain.to_owned(), None));
        }
        answers.extend(limits.into_iter().map(|line| (line.to_owned(), Some(line))));
        let wording: Vec<_> = answers.iter().map(|(s, _)| s).collect();
        let raw = generate(Generation {role:Role::Narrator, max_tokens:100,
            prompt:format!("Speak as {} at {}. The visitor asks {}. Choose the shared observation that directly answers from this position. Prefer a physical limit over a past remark when the visitor asks what they can know from their current position. If none of these facts supports the subject, say you can't establish it. Don't infer a visit by another person.",scene.speaker,scene.here,json!(draft)),
            schema:Some(json!({"type":"object","properties":{"reply":{"enum":wording}},"required":["reply"],"additionalProperties":false}))}).ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let (line, basis) = answers
            .into_iter()
            .find(|(s, _)| Some(s.as_str()) == parsed["reply"].as_str())?;
        let mut wire = json!({"act":"respond","original":draft,"line":line});
        if let Some(basis) = basis {
            wire["basis"] = json!(basis);
        }
        let text = format!("Open scene: {wire}");
        let label = "What this position establishes";
        return (checked(&text, label).as_deref() == Some("Scene conversation")).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            }
        });
    }

    if let Some((fact, action, target)) = &scene.opposing_effect {
        let options = [
            format!("I’d compare which way each one {action} {target}. One at a time."),
            format!("{fact} Let’s test one at a time and watch how {target} moves."),
        ];
        let prompt = format!("You are {}. {} The visitor asks {}. We already know {}. Offer a way to distinguish them. Keep the check and the choice open. Pick the reply that fits your voice.",
            scene.speaker, scene.own_persona, json!(draft), json!(fact));
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 90,
            schema: Some(json!({
                "type":"object","properties":{"reply":{"enum":options}},
                "required":["reply"],"additionalProperties":false
            })),
        })
        .ok()?;
        let reply: Value = serde_json::from_str(&raw).ok()?;
        let line = reply["reply"].as_str()?;
        if !options.iter().any(|option| option == line) {
            return None;
        }
        let label = "Ask how to tell them apart";
        let text = format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"basis":fact,"line":line})
        );
        return (checked(&text, label).as_deref() == Some("Scene conversation")).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            }
        });
    }
    if let Some(fact) = observation_for_question(scene, draft) {
        let label = "Ask what the evidence establishes";
        // The same source and its limitation must survive interpretation and
        // speech. A question about a thing introduces no new physical detail.
        let mut lines = vec![fact.to_owned()];
        if fact.len() < 145 {
            lines.push(format!("Here's what I know. {fact}"));
        }
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 112,
            prompt: format!("You are {}. {} The visitor asks {}. Answer using the shared observation, including its limit. Choose how to say it.", scene.speaker, scene.own_persona, json!(draft)),
            schema: Some(json!({"type":"object","properties":{"reply":{"enum":lines}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let line = parsed["reply"].as_str()?;
        if !lines.iter().any(|candidate| candidate == line) {
            return None;
        }
        let text = format!(
            "Open scene: {}",
            json!({"act":"respond","line":line,"original":draft})
        );
        return (checked(&text, label).as_deref() == Some("Scene conversation")).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            }
        });
    }
    if question.contains(['.', '?', '!', ';', '\n']) {
        return None;
    }
    let lower = question.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |word| words.contains(&word);
    let spatial = (has("where") || has("place") && has("which"))
        && has("you")
        && ["choose", "pick", "prefer", "rather", "like"]
            .iter()
            .any(|w| has(w))
        && !has("or")
        && !has("should")
        && !has("me");
    let audible = (has("sounds") || has("sound") || has("noise") || has("noises"))
        && ["what", "which", "different", "hear"]
            .iter()
            .any(|w| has(w))
        && !["like", "idea", "plan", "proposal", "would", "if", "make"]
            .iter()
            .any(|w| has(w));
    if !spatial && !audible {
        return None;
    }
    let mut lines = Vec::new();
    if spatial {
        lines.push(format!("I'd like to stay here at {}.", scene.here));
        for (place, _) in &scene.exits {
            lines.push(format!("I'd like to try {}.", place));
        }
        lines.push("I'd like to look around before I choose a spot.".to_owned());
    } else {
        let comparison = has("different") || has("difference") || has("compared");
        for fact in
            super::opening_question::opening_sentences(scene.current_place.as_deref().unwrap_or(""))
                .chain(scene.perception_limits.iter().map(String::as_str))
        {
            let text = fact.to_lowercase();
            let heard = text.split(|c: char| !c.is_alphanumeric()).any(|w| {
                matches!(
                    w,
                    "knocks"
                        | "knocking"
                        | "claps"
                        | "clapping"
                        | "rings"
                        | "ringing"
                        | "squeaks"
                        | "rattles"
                        | "whispers"
                        | "heard"
                        | "louder"
                        | "quieter"
                        | "audible"
                )
            });
            if heard && fact.len() < 125 {
                lines.push(if comparison {
                    format!("{fact} I couldn't say how that compares.")
                } else {
                    fact.to_string()
                });
            }
        }
        lines.push(
            if comparison {
                "I don't have a comparison yet. Which sound should we listen for?"
            } else {
                "I can't pick out the sound yet. Can we listen together?"
            }
            .to_owned(),
        );
    }
    let raw=generate(Generation { role:Role::Narrator, max_tokens:100,
        prompt:format!("You are {} at {}. Your outlook: {}. The visitor asks {}. Choose what YOU want, or state what you could actually hear. A suggestion is only a preference and no one moves. If the evidence is insufficient, you can wait or ask the visitor.",scene.speaker,scene.here,scene.own_persona,json!(draft)),
        schema:Some(json!({"type":"object","properties":{"reply":{"enum":lines}},"required":["reply"],"additionalProperties":false})),
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let line = parsed["reply"].as_str()?;
    if !lines.iter().any(|s| s == line) {
        return None;
    }
    let mut wire = json!({"act":"respond","original":draft,"line":line});
    let (label, outcome) = if spatial {
        wire["personal_words"] = json!({"answering":null});
        ("Ask where they'd choose", "In their own words")
    } else {
        ("Ask what they heard", "Scene conversation")
    };
    let text = format!("Open scene: {wire}");
    if checked(&text, label).as_deref() != Some(outcome) {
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
