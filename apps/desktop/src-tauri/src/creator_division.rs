//! Spoken agreements retain both roles and the independent recipient's answer.
use super::*;
#[path = "inspection_voice.rs"]
mod inspection_voice;
#[path = "return_place_voice.rs"]
mod return_place_voice;
use locallore::{engine::Engine, host::creator_voice::WayfindingScene};

// Decisions are local to this request. A granted role does not move an item
// until the engine accepts the holder's corresponding action.
pub(super) fn keeping(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str, u64)> {
    let plan = scene.keeping.as_ref()?;
    let item = &plan.item;
    let position = &plan.position;
    let (mode, title) = if let Some(kind) = plan.question {
        (
            kind,
            if kind == "origin" {
                "Transfer recalled"
            } else {
                "Holder’s opinion"
            },
        )
    } else if plan.recall.is_some() {
        (
            "recall",
            if plan.refused {
                "Refusal recalled"
            } else {
                "Position recalled"
            },
        )
    } else {
        let intent = ask_model(
            format!("Does the visitor ask the listener to put the {item} {position}? Use yes for orders and placement requests, no for hypothetical discussion. Visitor: {}",json!(draft)),
            "decision", &["yes","no"], 24, generate)?;
        if intent != "yes" {
            return None;
        }
        let agrees = plan.limit.is_none() && ask_model(
            format!("You are {}. {} The visitor asks you to put the {item} {position}. Decide whether to do it now. You can decline for your own reasons.", scene.speaker, scene.disposition),
            "decision", &["do","decline"], 24, generate)? == "do";
        if agrees {
            ("place", "Item positioned")
        } else {
            ("decline", "Placement declined")
        }
    };
    for retry in 0..2 {
        let prompt = if mode == "origin" {
            if retry == 0 {
                format!("Visitor asks: {}. Speak directly to them. They gave you the {item} for safekeeping. You only witnessed that handoff. Explain in one sentence what you know about how it reached you, using you for the visitor.",json!(draft))
            } else {
                format!("Speak directly to me. I gave you the {item}. Who gave you the {item}? Answer with just one short sentence starting with You, include the object.")
            }
        } else if mode == "view" {
            // The host supplies only the location evidence the listeners
            // share. Keep the actual scene together rather than quoting a
            // single noun out of context.
            let evidence = scene
                .opening_evidence
                .as_deref()
                .and_then(|text| text.split_once(". ").map(|(_, body)| body))
                .unwrap_or(&scene.here);
            let scene_text: String = evidence.chars().take(430).collect();
            if retry == 0 {
                format!("You are {}. {}\n{scene_text}\nVisitor: {draft}\nTell me why the {item} matters to you here in one brief sentence. Speak as yourself. Include the word {item}.", scene.speaker, scene.disposition)
            } else {
                format!("You are {}. {}\n{scene_text}\nYou have the {item} in your hands. Why do you care about this {item} in particular? Talk about one concrete detail from this scene. A single short personal reply, in character.",scene.speaker,scene.disposition)
            }
        } else if plan.refused {
            format!("A visitor asks what you did with the {item}. You could not move it. Your reason: {}. Explain why it is still in your hands. One short sentence.",json!(plan.recall))
        } else if let Some(limit) = &plan.limit {
            let request = if retry == 0 {
                format!("wants you to put the {item} {position}")
            } else {
                format!("asks: {}", json!(draft))
            };
            format!("A visitor {request}. You need to refuse because {limit}. Answer in your own voice. Give a short reason and nothing else.")
        } else if mode == "decline" {
            format!("You are {}. {} Explain why you prefer not to hold the {item} {position}. Give one brief reason.",scene.speaker,scene.disposition)
        } else if retry == 0 {
            format!("I just moved an object. Tell the visitor where I placed it. Object: {item}. Exact position: {position}. Use a complete first-person sentence including the object and its exact position.")
        } else {
            format!("You are {}. You have just moved the {item}. Tell the visitor where you placed it, in the first person. Keep the words {}. Use one full sentence.",scene.speaker,json!(position))
        };
        let Some(line) = utter_with_minimum(prompt, 3, generate) else {
            continue;
        };
        if !plan.accepts_words(mode, &line) {
            continue;
        }
        let wire = json!({"act":"respond","original":draft,"keeping":mode,
            "holding_source":plan.basis,"holding_position":position,"line":line});
        return Some((format!("Open scene: {wire}"), title, plan.basis));
    }
    None
}

fn spoken_with_minimum(raw: &str, words: usize) -> Option<String> {
    let parsed: Value = serde_json::from_str(raw).ok()?;
    let line = parsed["reply"]
        .as_str()?
        .trim()
        .trim_matches(['"', '“', '”']);
    (line.split_whitespace().count() >= words
        && line.len() <= 300
        && !line.chars().any(char::is_control))
    .then(|| line.to_owned())
}

fn spoken(raw: &str) -> Option<String> {
    spoken_with_minimum(raw, 4)
}

pub(super) fn ask_model(
    prompt: String,
    field: &str,
    choices: &[&str],
    limit: usize,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let schema = json!({"type":"object","properties":{(field):{"enum":choices}},
        "required":[field],"additionalProperties":false});
    let raw = generate(Generation {
        role: Role::Director,
        prompt,
        schema: Some(schema),
        max_tokens: limit as u16,
    })
    .ok()?;
    serde_json::from_str::<Value>(&raw).ok()?[field]
        .as_str()
        .map(str::to_owned)
}

fn utter(
    prompt: String,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    utter_with_minimum(prompt, 4, generate)
}

pub(super) fn utter_with_minimum(
    prompt: String,
    minimum: usize,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let schema = json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false});
    spoken_with_minimum(
        &generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(schema),
            max_tokens: 94,
        })
        .ok()?,
        minimum,
    )
}

// On very short tasks a narrator can return just the inflected verb.
// Recover the speaker without manufacturing a completed-action sentence.
// The role and verb still have to pass the engine's normal preview.
fn repair_single_verb(
    task: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let schema = json!({"type":"object","additionalProperties":false,
        "properties":{"reply":{"type":"string","pattern":r"^I [a-zA-Z]{2,30}[.]$"}},"required":["reply"]});
    let raw = generate(Generation {
        role: Role::Narrator, schema: Some(schema), max_tokens: 32,
        prompt: format!("Change 'I {task}' to the simple past tense. Reply only with that sentence in a JSON reply."),
    }).ok()?;
    let line = spoken_with_minimum(&raw, 2)?;
    (!line
        .strip_prefix("I ")?
        .trim_end_matches('.')
        .eq_ignore_ascii_case(task))
    .then_some(line)
}

// A model may return only the infinitive, even after it decides to act.
// Ask again with a first-person subject. The whole result must still match
// the helper's task in the engine, including its object and qualifiers.
fn repair_report(
    task: &str,
    shifted: bool,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let schema = json!({"type":"object","additionalProperties":false,
        "properties":{"reply":{"type":"string","pattern":r"^I [a-z]+ [^.!?\n]{2,130}[.]$"}},"required":["reply"]});
    let raw = generate(Generation {
        role: Role::Narrator, schema: Some(schema), max_tokens: 72,
        // This repair follows two rejected accounts. Changing a determiner
        // or possessive can silently move the action to another target.
        prompt: if shifted {
            format!("Rewrite this sentence in simple past tense: {}", json!(format!("I {task}.")))
        } else {
            format!(
            "Edit only the first verb to put this sentence in simple past tense. Copy everything after that verb exactly, including all articles, pronouns and prepositions. Sentence: {}",
                json!(format!("I {task}."))
            )
        },
    }).ok()?;
    spoken_with_minimum(&raw, 3)
}

fn repair_modifier(
    task: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (verb, complement) = task.split_once(char::is_whitespace)?;
    if complement.len() > 75
        || !complement
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '-')
    {
        return None;
    }
    // The small model sometimes describes the speaker instead of
    // the act. Preserve the modifier and let it inflect the verb.
    // Constrain only the start of the word on the last repair.
    let stem = verb
        .chars()
        .take(2)
        .filter(char::is_ascii_alphabetic)
        .collect::<String>()
        .to_ascii_lowercase();
    let pattern = format!("^I {stem}[a-z]{{1,24}} {complement}[.!]$");
    let schema = json!({"type":"object","additionalProperties":false,
        "properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"]});
    let raw = generate(Generation {
        role: Role::Narrator,
        schema: Some(schema),
        max_tokens: 52,
        prompt: format!(
            "Yesterday, I had to {task}. I finished. Put '{task}' in the past tense after I."
        ),
    })
    .ok()?;
    spoken_with_minimum(&raw, 3)
}

fn own_offer(task: &str, speaker: &str) -> [String; 2] {
    let task = if Engine::signal_choice(task) {
        task.trim_end_matches(" for yourself")
    } else {
        task
    };
    Engine::work_acceptance_lines(task, speaker)
}

fn voice_reciprocal(
    speaker: &str,
    task: &str,
    retry: usize,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let phrase = Engine::reciprocal_task(task)?;
    let speaker = speaker.split_whitespace().next()?;
    let prompt = if retry == 0 {
        format!("You are {speaker}. Write a line of dialogue where you agree to help. Use the exact phrase {} after \"I will\" or \"I'll\". One short sentence in your own voice.",json!(phrase))
    } else {
        format!("You are {speaker}. You are taking on this task: {phrase}. Start with I will. Keep the whole phrase {} exactly as written. Speak directly to your friend.",json!(phrase))
    };
    let line = utter_with_minimum(prompt, 3, generate)?;
    let text = line.trim_end_matches(['.', '!']).to_lowercase();
    let lead = text.strip_suffix(&phrase.to_lowercase())?;
    // Never change the owner, add work or report a result in an acceptance.
    (lead.ends_with(' ')
        && !lead.contains(['.', '!', '?', ';'])
        && lead.split_whitespace().count() <= 5)
        .then_some(line)
}

fn confirm_own_task(
    speaker: &str,
    motive: &str,
    task: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let [line, short] = own_offer(task, speaker);
    if Engine::signal_choice(task) {
        let gestures = Engine::SIGNAL_METHODS;
        if let Some(gesture) = ask_model(
            format!("You are {speaker}. {motive}. You agreed to {task}. Which simple visible movement would suit you? It is an idea for the player, not a performance."),
            "gesture",&gestures,24,generate).filter(|g|gestures.contains(&g.as_str())) {
            return Some(format!("{short} I could {gesture}. You can change your mind."));
        }
    }
    let choice = ask_model(
        format!("{speaker}, your motive is {motive}. You agreed to {}. Choose the acceptance that sounds more like you: first {} or second {}. The role stays exactly as offered.", json!(task), json!(line), json!(short)),
        "answer", &["first", "second"], 22, generate,
    )?;
    match choice.as_str() {
        "first" => Some(line),
        "second" => Some(short),
        _ => None,
    }
}

fn exact<'a>(draft: &'a str, span: &str) -> Option<&'a str> {
    let span = span.trim().trim_matches(['.', '?', '!', ',', ';', ' ']);
    if span.split_whitespace().count() < 2 {
        return None;
    }
    let at = draft
        .to_ascii_lowercase()
        .find(&span.to_ascii_lowercase())?;
    draft.get(at..at + span.len())
}

fn concurrent_roles(draft: &str) -> Option<(&str, &str)> {
    let lower = draft.to_ascii_lowercase();
    let separator = " while you ";
    let split = lower.find(separator)?;
    if lower[split + separator.len()..].contains(separator) {
        return None;
    }
    let clause_at = draft[..split]
        .rfind(['.', '!', '?', ';', '\n'])
        .map_or(0, |at| at + 1);
    let player = draft[clause_at..split].trim();
    let prefix = ["i can ", "i will ", "i'll "]
        .into_iter()
        .find(|prefix| player.to_ascii_lowercase().starts_with(prefix))?;
    let helper = draft[split + separator.len()..]
        .split(['.', '!', '?', ';', '\n'])
        .next()?
        .trim();
    Some((
        exact(draft, helper)?,
        exact(draft, player.get(prefix.len()..)?)?,
    ))
}

/// Preserve a clear condition spoken by the character when open-scene
/// interpretation supplied the first usable reply to a two-role proposal.
pub(super) fn spoken_work_counteroffer(draft: &str, line: &str) -> Option<Value> {
    if !Engine::mutual_work_condition(line) {
        return None;
    }
    let (helper, player) = concurrent_roles(draft)?;
    shares_subject(line, helper)
        .then(|| json!({"step":"counter","helper_task":helper,"player_task":player}))
}

fn addressed(clause: &str) -> Option<&'static str> {
    let lower = clause.to_ascii_lowercase();
    ["could you ", "would you ", "can you ", "will you "]
        .into_iter()
        .find(|prefix| lower.starts_with(prefix))
}

// Only pure withdrawals can close a clarification. A second clause
// containing another proposal must reach the ordinary director intact.
pub(super) fn withdraws_inspection(draft: &str) -> bool {
    let lower = draft.to_lowercase().replace('’', "'");
    let mut clauses = lower
        .split(['.', '!', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .peekable();
    clauses.peek().is_some() && clauses.all(Engine::withdraws_proposal)
}

pub(super) fn inspect_alone(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    // An imperative with no new target cannot settle the speaker's
    // question. Only continue an exchange that this audience heard.
    let context = scene.unresolved_inspection.as_ref();
    if context.is_some() && withdraws_inspection(draft) {
        let prompt = format!(
            "As {}, reply to {}. They no longer need you to check anything. Respect that decision in a few friendly words, without promises or questions.",
            scene.speaker, json!(draft)
        );
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 48,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","pattern":r"^[A-Z][^.!?:;\n]{2,64}[.!]$"}},
                "required":["reply"]})),
        })
        .ok()?;
        let value = serde_json::from_str::<Value>(&raw).ok()?;
        let line = value["reply"].as_str()?;
        if scene.assigns_self_as_other(line)
            || scene.unsupported_object(draft, line).is_some()
            || super::spoken_question::echoes_player(draft, line)
        {
            return None;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), "Scene conversation"));
    }
    let clarified =
        context.and_then(|(ask, reply)| Engine::clarified_inspection(ask, reply, draft));
    let direct = clarified
        .as_deref()
        .or_else(|| Engine::individual_inspection(draft));
    let task = direct.or_else(|| {
        let (ask, reply) = context?;
        if !Engine::target_still_missing(ask, reply, draft) {
            return None;
        }
        Engine::individual_inspection(ask)
    })?;
    let words = named_parties::tokens(task);
    if words.iter().any(|w| w == "then") {
        return None;
    }
    // Don't change the historical parser. An accepted job must still
    // replay, even if the new director would ask for its target.
    if Engine::missing_inspection_target(task) {
        // This chain has already been validated against the private
        // audience. A later cue supplies no object, but the exclusion
        // still matters. Do not mine earlier unrelated conversation.
        let excluded = context.filter(|_| direct.is_none()).and_then(|(ask, _)| {
            std::iter::once(draft)
                .chain(
                    scene
                        .shared_cue_context
                        .iter()
                        .map(String::as_str)
                        .take_while(|s| *s != ask),
                )
                .find_map(Engine::inspection_exclusion)
        });
        if let Some(ruled_out) = excluded {
            let prompt = format!(
                "You are {}. The player needs a visual check, but they ruled out {}. Ask them for an alternative in one question. Explicitly mention {} as the thing to skip. Do not pick a replacement yourself or promise anything.",
                scene.speaker, json!(ruled_out), json!(ruled_out)
            );
            let prompt = if scene
                .shared_previous_reply
                .as_deref()
                .is_some_and(|line| line.to_lowercase().contains(&ruled_out))
            {
                format!("You are {}. Your last question was {}. The player wants you to proceed, but you cannot start without the item's name. Ask a different question about exactly what they want you to examine instead of {}. Include the original inspection verb: {}.",
                    scene.speaker, json!(scene.shared_previous_reply), json!(ruled_out), json!(words[0]))
            } else {
                prompt
            };
            let generated = generate(Generation {
                role: Role::Narrator,
                prompt,
                max_tokens: 58,
                schema: Some(json!({"type":"object","additionalProperties":false,
                    "properties":{"reply":{"type":"string","pattern":r"^(What |Which )[^.!?:;\n]{6,110}[?]$"}},
                    "required":["reply"]})),
            });
            let value = generated
                .ok()
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
            if let Some(line) = value.as_ref().and_then(|v| v["reply"].as_str()) {
                let lower = line.to_lowercase();
                let contrast = [
                    "instead of ",
                    "other than ",
                    "apart from ",
                    "besides ",
                    "except ",
                ]
                .iter()
                .any(|p| lower.contains(&format!("{p}{ruled_out}")));
                if contrast
                    && scene.unsupported_object(&ruled_out, line).is_none()
                    && !scene.assigns_self_as_other(line)
                {
                    let wire = json!({"act":"respond","original":draft,"line":line});
                    return Some((format!("Open scene: {wire}"), "Scene conversation"));
                }
            }
        }
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: if let Some((ask, reply)) = context.filter(|_| direct.is_none()) {
                format!("You are {}. They asked {}. You replied {}. They answered {} but did not name a target for your check. Ask which other thing to check. Do not name any objects. No promises.",
                    scene.speaker, json!(ask), json!(reply), json!(draft))
            } else { format!(
                "You are {}. {} Your friend asks {}. Ask which thing to examine. Do not volunteer or assume a target.",
                scene.speaker, scene.disposition, json!(draft)
            ) },
            max_tokens: 48,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","pattern":r"^(What |Which )[^.!?:;\n]{6,84}[?]$"}},
                "required":["reply"]})),
        }).ok()?;
        let value = serde_json::from_str::<Value>(&raw).ok()?;
        let line = value["reply"].as_str()?;
        if scene.unsupported_object(draft, line).is_some()
            || scene.assigns_self_as_other(line)
            || line.contains("I will")
        {
            return None;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), "Scene conversation"));
    }
    direct?;
    let request = if clarified.is_some() {
        format!(
            "My request: {}. Your question: {}. My answer: {}.",
            context?.0, context?.1, draft
        )
    } else {
        draft.to_owned()
    };
    let intent = ask_model(format!(
        "Read the whole message {}. Choose inspection for a request for you to examine an object, other for a hypothetical, a question about your knowledge, a transfer or changing the world.", json!(request)),
        "intent", &["inspection", "other"], 18, &mut generate)?;
    if intent != "inspection" {
        return None;
    }
    // Decide first. Retrying a narrator must never turn a refusal into
    // acceptance, or authorize more than the requested inspection.
    let decision = ask_model(format!(
        "As {}, {} Your friend asks {}. Do you agree to {}? Accept or decline based on your own priorities. No result yet.",
        scene.speaker, scene.own_persona, json!(request), task),
        "decision", &["accept", "decline"], 14, &mut generate)?;
    let (step, title, tense) = match decision.as_str() {
        "accept" => ("accept", "Roles agreed", "I will"),
        "decline" => ("decline", "Role declined", "I cannot"),
        _ => return None,
    };
    let line = [
        format!("Your friend asks you to {}. You {}. Answer in one short sentence beginning with {}. Keep the exact task. Do not add any other action.", task, step, tense),
        format!("Rewrite this action in the first person starting with {}. Keep every word of the action in order. Action: {}.", tense, task),
    ].into_iter().find_map(|p| {
        let generated = utter_with_minimum(p, 3, &mut generate)?;
        let line = generated.split_inclusive('.').next()?.trim();
        let spoken = line.trim_end_matches('.').to_lowercase().replace('’', "'");
        let lead = spoken.strip_suffix(&task.to_lowercase())?.trim();
        matches!((step, lead), ("accept", "i will" | "i'll")
            | ("decline", "i cannot" | "i can't" | "i won't" | "i will not"))
            .then(|| line.to_owned())
    })?;
    let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
        "division":{"step":step,"helper_task":task}});
    Some((format!("Open scene: {wire}"), title))
}

// A change of direction and a new request can share the same Send.
// Expose the two spans for interpretation, never for a second commit.
pub(super) fn separate_request(draft: &str) -> Option<(&str, &str)> {
    let (before, question) = draft
        .trim()
        .strip_suffix('?')?
        .rsplit_once(['.', '!', ';', '\n'])?;
    if before.trim().is_empty()
        || before.contains(['?', '"', '“', '”'])
        || question.contains(['?', '"', '“', '”'])
    {
        return None;
    }
    let question = question.trim();
    let request = question.get(addressed(question)?.len()..)?.trim();
    (!request.is_empty()).then_some((before, request))
}

// A player can state their part before or after the question. Preserve
// the original span and use the same boundaries in either order.
pub(super) fn offered_part(clause: &str) -> Option<&str> {
    let lower = clause.to_ascii_lowercase();
    let prefix = ["i'll ", "i’ll ", "i will ", "i can "]
        .into_iter()
        .find(|prefix| lower.starts_with(prefix))?;
    clause.get(prefix.len()..).map(str::trim)
}

/// A first-person action can accompany a request. Keep the two spans
/// verbatim. This proposes no physical effect: the engine independently
/// checks the demonstration on the full, original input.
pub(super) fn action_and_request(draft: &str) -> Option<(&str, &str)> {
    let (before, request) = separate_request(draft)?;
    // A preface such as an acknowledgment isn't the player's job.
    let action = before.rsplit(['.', '!', ';', '\n']).next()?.trim();
    // Asking for a description of the move just made offers no future job.
    if spoken_question::asks_witness(request) {
        return None;
    }
    // A courtesy suffix describes the beneficiary, not the job. The
    // original, including the beneficiary, remains on the exchange.
    let request = request
        .strip_suffix(" for me")
        .filter(|task| task.split_whitespace().count() >= 2)
        .unwrap_or(request);
    // When both subjects are explicit, take the two spans from the
    // request itself. A first-person aside can include a contraction.
    let (request, player) = if let Some(roles) = Engine::simultaneous_work(request) {
        let words = named_parties::tokens(action);
        if words.first()?.as_str() != "i"
            || words.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "if" | "unless" | "never" | "not" | "pretend" | "suppose" | "imagine"
                )
            })
            || action.to_lowercase().replace('’', "'").contains("n't")
        {
            return None;
        }
        roles
    } else {
        let player = offered_part(action)
            .or_else(|| action.strip_prefix("I "))
            .or_else(|| action.strip_prefix("i "))?;
        (request, player)
    };
    Some((exact(draft, request.trim())?, exact(draft, player.trim())?))
}

/// A prospective addressed question and the player's own following commitment
/// form two independent clauses. Preserve the whole positive job and the
/// player's conditions, rather than copying the superseded alternative.
fn sequential_roles(draft: &str) -> Option<(&str, &str)> {
    let (question, commitment) = draft.trim().split_once('?')?;
    let question = question.trim();
    let question = if addressed(question).is_some() {
        question
    } else {
        let (lead, remainder) = question.split_once(',')?;
        if lead.split_whitespace().count() > 3 || lead.to_ascii_lowercase().starts_with("if ") {
            return None;
        }
        remainder.trim()
    };
    if question.contains(['?', '.', '!', ';', '\n', '"', '“', '”']) {
        return None;
    }
    let helper = question.get(addressed(question)?.len()..)?.trim();
    let lower = helper.to_ascii_lowercase();
    let end = [" instead of ", " rather than "]
        .into_iter()
        .filter_map(|marker| lower.find(marker))
        .min()
        .unwrap_or(helper.len());
    let helper = helper.get(..end)?.trim();
    let commitment = commitment.trim().trim_end_matches(['.', '!']);
    if commitment.contains(['?', '.', '!', ';', '\n', '"', '“', '”']) {
        return None;
    }
    let player = offered_part(commitment)?;
    Some((exact(draft, helper)?, exact(draft, player)?))
}

pub(super) fn refers_to_offer(scene: &WayfindingScene, draft: &str) -> bool {
    scene.division.as_ref().is_some_and(|r| {
        r.step == "accept"
            && r.helper == scene.speaker
            && r.recipient_here
            && r.recipient.as_deref().is_some_and(|who| {
                scene.gives_visit_floor
                    || Engine::refers_to_delivery(draft, who)
                    || Engine::directed_delivery(draft, who) == Some(true)
            })
    })
}

pub(super) fn revises_offered_role(scene: &WayfindingScene, draft: &str) -> bool {
    scene.division.as_ref().is_some_and(|role| {
        role.helper == scene.speaker
            && role.step == "accept"
            && role.recipient.is_some()
            && role.relay.is_none()
    }) && sequential_roles(draft).is_some()
}

// In a conditional offer the second person may be the beneficiary,
// with no work of their own. Interpret that clause independently before
// turning the two verbatim spans into a binding assignment.
fn condition_only(
    draft: &str,
    helper: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> bool {
    let lower = draft.to_ascii_lowercase();
    let Some((_, condition)) = lower.rsplit_once(" if you ") else {
        return false;
    };
    if !condition.starts_with(&helper.to_ascii_lowercase()) {
        return false;
    }
    // An explicit exchange with the player as the indirect object
    // ("... me a ...") describes work coming back the other way.
    let mut tokens = condition.split_whitespace();
    if matches!((tokens.next(), tokens.next(), tokens.next()),
        (Some(verb), Some("me"), Some("a" | "an" | "the" | "your"))
            if !verb.ends_with("ed"))
    {
        return false;
    }
    let schema = json!({"type":"object","additionalProperties":false,
        "properties":{"description":{"type":"string","maxLength":68},"kind":{"enum":["condition","action"]}},
        "required":["description","kind"]});
    let prompt = format!("Explain in plain English what this describes and why: {} Identify the verb and its tense, then label this phrase action for a voluntary action or condition for a state of mind, preference, need, circumstance or past event.",json!(format!("If you {helper}.")));
    let classification = generate(Generation {
        role: Role::Director,
        prompt,
        schema: Some(schema),
        max_tokens: 49,
    })
    .ok()
    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    !classification.is_some_and(|v| v["kind"] == "action")
}

// A question can contain both participants and a timing clause without
// offering a job. Keep this in interpretation so older accepted divisions
// still replay under their original recipe.
/// An explicit question about someone's own task has a stronger
/// source than a loosely related preference from an earlier exchange.
pub(super) fn asks_helper(scene: &WayfindingScene, draft: &str) -> bool {
    let Some(role) = scene
        .division
        .as_ref()
        .filter(|r| r.helper == scene.speaker)
    else {
        return false;
    };
    let lower = draft.trim().to_lowercase();
    let Some(question) = lower.strip_suffix('?') else {
        return false;
    };
    let Some((_, predicate)) = ["did you ", "have you ", "were you ", "had you "]
        .into_iter()
        .find_map(|w| question.split_once(w))
    else {
        return false;
    };
    if question.contains(['.', '?', '!', ';', '"', '“', '”']) {
        return false;
    }
    // A player can ask what the helper did with the object without
    // supplying the answer (the agreed verb) in their question.
    if predicate.starts_with("do ")
        && role.helper_task.split_once(' ').is_some_and(|(_, object)| {
            object.split_whitespace().any(|word| {
                word.len() >= 4
                    && predicate
                        .split_whitespace()
                        .any(|w| w == word.to_lowercase())
            }) && shares_subject(predicate, object)
        })
    {
        return true;
    }
    let Some(action) = role.helper_task.split_whitespace().next() else {
        return false;
    };
    let verb = action.to_lowercase();
    let stem = verb.trim_end_matches('e');
    stem.len() >= 3
        && predicate.split(|c: char| !c.is_alphabetic()).any(|w| {
            w == verb
                || ["ing", "d", "ed"].iter().any(|suffix| {
                    w.strip_suffix(suffix)
                        .is_some_and(|s| s == verb || s == stem)
                })
        })
        && shares_subject(predicate, &role.helper_task)
}

pub(super) fn past_question(draft: &str, speaker: &str) -> bool {
    let Some(question) = super::opening_question::question_for_speaker(speaker, draft) else {
        return false;
    };
    let mut words = question.split_whitespace();
    if matches!(
        words
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "what" | "when" | "where" | "why" | "how" | "who" | "which"
    ) {
        return Engine::asks_about_past_work(
            &format!("{}?", words.collect::<Vec<_>>().join(" ")),
            speaker,
        );
    }
    false
}

// The visitor cancelled this task. A bare cue is not renewed consent.
// Keep the target out of the question so the speaker cannot reassign it.
pub(super) fn revisit_withdrawal(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    if !scene.withdrawn_work_cue {
        return None;
    }
    let job = scene.division.as_ref()?;
    let fact = format!("The visitor cancelled your plan and now says {}. Nothing has happened. Your last reply was {}", json!(draft), json!(job.answer));
    for prompt in [
        format!("You are {}. {} {fact} Ask about their NEXT idea after they called off the plan. Address the visitor as you, mention the plan in the past tense. One question.", scene.speaker, scene.disposition),
        format!("You are {}. The old plan was cancelled. Ask what to do next. Mention that the plan was cancelled in the same question.", scene.speaker),
    ] {
        let Some(line) = free_voice::single_question(prompt, generate) else { continue; };
        let lower = line.to_lowercase();
        if ["called off", "cancelled", "canceled"].iter().any(|term| lower.contains(term))
            && !lower.contains("why ")
        {
            return Some(line);
        }
    }
    None
}

/// A question followed by a change of mind is one turn. Only the
/// uncommitted proposal may be withdrawn here. Existing jobs, conditions
/// and fresh instructions go through the usual agreement checks.
pub(super) fn reconsidered(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (ask, after) = draft.trim().split_once('?')?;
    let after = after.trim().trim_end_matches(['.', '!']);
    if Engine::qualified_short_work(draft).is_some() {
        return None;
    }
    if after.is_empty()
        || after.contains(['?', '.', ';', '!', '\n'])
        || ask.contains(['.', ';', '!', '\n'])
        || addressed(ask).is_none()
        || sequential_roles(draft).is_some()
        || Engine::short_work_roles(draft).is_some()
    {
        return None;
    }
    let prompt = format!("A visitor first makes a request. Their VERY LAST words are {}. Do these words retract the request outright? Choose withdraw to dismiss it. Choose continue if they add anything, suggest a change, or offer help.", json!(after));
    if ask_model(prompt, "decision", &["continue", "withdraw"], 14, generate)? != "withdraw" {
        return None;
    }
    let prompt = format!("You are {}. {} I changed my mind before anyone acted. I told you: {}. Respect that and ask me directly what I would prefer instead. Use you for me. Just one brief question, no action, no promise.", scene.speaker, scene.disposition, json!(draft));
    let direct = |line: &str| {
        !line.to_lowercase().contains("the visitor")
            && !scene.assigns_self_as_other(line)
            && !spoken_question::echoes_player(draft, line)
    };
    free_voice::spoken_reply(&scene.speaker, draft, prompt, generate)
        .filter(|line| free_voice::question(line) && direct(line))
        .or_else(|| {
            // Repeating the first question here can make the model offer
            // the cancelled task back, with both participants reversed.
            let context = format!("The visitor has changed their mind. They finished with {}. No one acted.", json!(after));
            [(scene.disposition.as_str(), context), ("", "The visitor decided against their plan.".to_owned())]
                .into_iter().find_map(|(style, context)| {
                    free_voice::follow(&scene.speaker, style, &context,
                        "Ask me directly for my next idea. Use you for me. No mention of the cancelled activity or other people.",
                        generate,
                    ).filter(|line| direct(line))
                })
        })
}

// A past time reference in the player's half is evidence against treating
// either half as a new promise. It is not evidence that the scene happened.
fn past_overlap(draft: &str) -> Option<(&str, &str)> {
    Engine::simultaneous_work(draft).filter(|(_, player)| {
        player
            .split_whitespace()
            .next()
            .is_some_and(|word| matches!(word.to_ascii_lowercase().as_str(), "was" | "had" | "did"))
    })
}

pub(super) fn initial_overlap(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = super::opening_question::question_for_speaker(&scene.speaker, draft)?;
    let (request, context) = past_overlap(question)?;
    let subject = request.get(addressed(request)?.len()..)?.trim();
    let (sense, object) = subject.split_once(' ')?;
    if !matches!(sense.to_lowercase().as_str(), "see" | "hear" | "feel")
        || !scene.perception_limits.is_empty()
        || question.contains(['"', '“', '”', ','])
    {
        return None;
    }
    let opening = scene.opening_evidence.as_deref()?;
    // If the setting actually places the player in that moment,
    // leave it to the normal witness path.
    if context
        .split_whitespace()
        .nth(1)
        .is_none_or(|action| opening.to_lowercase().contains(&action.to_lowercase()))
    {
        return None;
    }
    let prompt = format!("Your partner asks {}. You have no record of that exact moment. Speak in first person. Say whether you can remember perceiving {} at that time. Express uncertainty. No advice or new actions. One short sentence.", json!(draft), json!(object));
    let line = utter(prompt, &mut generate)?;
    let lower = line.to_lowercase().replace('’', "'");
    let topic = object.to_lowercase();
    let anchor = topic.split_whitespace().max_by_key(|word| word.len())?;
    if !lower.contains(anchor)
        || !lower
            .split_whitespace()
            .any(|w| matches!(w, "not" | "unsure" | "uncertain" | "no") || w.ends_with("n't"))
        || scene.assigns_self_as_other(&line)
    {
        return None;
    }
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    ))
}

// Two people and two explicit clauses. Let the director judge whether
// this is a proposal, without making it copy the assignments from memory.
pub(super) fn paired_request<'a>(draft: &'a str, speaker: &str) -> Option<(&'a str, &'a str)> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['?', '.', '!', ';', '"', '“', '”', '\n'])
        || Engine::short_work_roles(draft).is_some()
    {
        return None;
    }
    let request = match question.split_once([',', ':']) {
        Some((who, task))
            if who.trim().eq_ignore_ascii_case(speaker)
                || speaker
                    .split_whitespace()
                    .next()?
                    .eq_ignore_ascii_case(who.trim()) =>
        {
            task.trim()
        }
        _ => question,
    };
    let pair = request.get(addressed(request)?.len()..)?.trim();
    let (helper, player) = Engine::simultaneous_work(pair)?;
    let lower = pair.to_lowercase().replace('’', "'");
    if lower.contains("n't")
        || lower.split_whitespace().any(|w| {
            matches!(
                w,
                "not"
                    | "never"
                    | "unless"
                    | "if"
                    | "was"
                    | "did"
                    | "were"
                    | "had"
                    | "instead"
                    | "without"
            )
        })
        || helper.eq_ignore_ascii_case(player)
    {
        return None;
    }
    Some((exact(draft, helper)?, exact(draft, player)?))
}

fn terms(
    draft: &str,
    scene: &WayfindingScene,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, String, Option<String>)> {
    let speaker = scene.speaker.as_str();
    if super::spoken_question::checks_shown_motion(draft)
        || Engine::asks_about_past_work(draft, speaker)
        || past_question(draft, speaker)
        || super::spoken_question::asks_player_step(draft, speaker)
    {
        return None;
    }
    if let Some((helper, player)) = Engine::qualified_short_work(draft) {
        let prompt = format!("A visitor says {}. Does the final word describe how they want you to do the task {}? Choose manner if they give you a way to do it, otherwise choose other.", json!(draft), json!(helper));
        if ask_model(prompt, "kind", &["manner", "other"], 14, generate)? == "manner" {
            return Some((helper, player.to_owned(), None));
        }
        return None;
    }
    // Offering to cover the remaining part leaves the listener a choice.
    // Never turn both alternatives into a single accepted duty.
    if super::choice_question::role_choice(draft).is_some() {
        return None;
    }
    // The modal in "could you ... while I was ..." is ambiguous
    // in isolation. A past subordinate clause describes a recollection,
    // never a job the player is offering to take on now.
    if past_overlap(draft).is_some() {
        return None;
    }
    let action_first = action_and_request(draft);
    let directed = Engine::short_work_roles(draft).or_else(|| paired_request(draft, speaker));
    let sequential = sequential_roles(draft).or(action_first).or(directed);
    let low = draft.to_ascii_lowercase();
    let boundaries = [
        " while i",
        " and i'll ",
        " and i’ll ",
        " and i ",
        " and i can ",
        " meanwhile i",
        "; i'll ",
        "; i’ll ",
        " if i ",
        " while you ",
        " if you ",
        "; could you ",
        ". could you ",
        " and you ",
    ];
    let split = boundaries.iter().find_map(|b| low.find(b).map(|i| (i, *b)));
    // “What did you do while I was away?” describes two people in the
    // past. Their names and two clauses cannot establish a new agreement.
    if let Some((boundary, marker)) = split {
        let main_clause = low[..boundary]
            .rsplit(['.', '!', '?', '\n'])
            .next()
            .unwrap_or("");
        // A condition on the helper belongs to that same instruction. A later
        // first-person sentence cannot make the earlier imperative the player’s part.
        let player_before_condition = main_clause
            .split(|c: char| !c.is_alphabetic())
            .any(|word| word == "i");
        if matches!(marker, " while you " | " if you ") && !player_before_condition {
            return None;
        }
        if ["did you ", "were you ", "had you ", "have you "]
            .iter()
            .any(|auxiliary| main_clause.contains(auxiliary))
        {
            return None;
        }
    }
    let words: Vec<_> = low.split(|c: char| !c.is_alphabetic()).collect();
    if !words.contains(&"i")
        || (split.is_none() && !(words.contains(&"you") || low.contains("your part")))
    {
        return None;
    }
    if split.is_none()
        && sequential.is_none()
        && ![
            ", ",
            "; ",
            ". ",
            " instead ",
            " together ",
            " take care ",
            " handle ",
        ]
        .iter()
        .any(|s| low.contains(s))
    {
        return None;
    }
    // The syntax already separates two spans. Let the model decide
    // whether this is a proposal, without asking it to retype both
    // sides, swap pronouns or shorten a timing condition.
    let v: Value = if let Some((helper, player)) = sequential {
        // Read the direct question on its own. The subsequent decision
        // still sees the complete message and can counter or decline.
        let request = if Engine::short_work_roles(draft).is_some() {
            draft
                .split_once('?')?
                .0
                .rsplit(['.', '!', ';', ',', '\n'])
                .next()?
                .trim()
        } else {
            draft
        };
        if action_first.is_some() {
            // Classify the request separately: the preceding action is
            // evidence about the player and can swamp a short question.
            // Normalize the modal only here, never in the saved utterance.
            if helper
                .split_whitespace()
                .any(|word| word.eq_ignore_ascii_case("if"))
            {
                return None;
            }
            let prompt = format!(
                r#"In "Could you {helper}?", what response does the speaker want? Choose action for asking a person to take on a task, answer for information or an opinion."#
            );
            // A request for an answer from a third party is still a job
            // for the person addressed. The named recipient must be real
            // and cannot speak or learn anything at negotiation time.
            let intent = ask_model(prompt, "intent", &["action", "answer"], 14, generate)?;
            let mut targets = scene
                .present_helpers
                .iter()
                .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
                .filter(|name| Engine::named_work_recipient(helper, name));
            if intent != "action" && (targets.next().is_none() || targets.next().is_some()) {
                return None;
            }
        } else {
            let prompt = format!("The player says {} to {}. Is the player proposing that this person {} while the player will {}? Choose divide for a new joint plan, other for discussion, past work or a hypothetical.", json!(request), speaker, json!(helper), json!(player));
            if ask_model(prompt, "kind", &["divide", "other"], 14, generate)? != "divide" {
                // Polite requests can be read as uncertain ability questions.
                // Check the addressee's own part, without turning a direct
                // request for help into an invitation to travel.
                let (own, _) = directed?;
                let purpose = format!("The visitor says {}. Are they asking you to do something ({}) or just asking for information? Choose help for a request, discuss for information or a hypothetical.", json!(request), json!(own));
                if ask_model(purpose, "purpose", &["help", "discuss"], 14, generate)? != "help" {
                    return None;
                }
            }
        }
        Value::Null
    } else {
        let schema = json!({"type":"object","properties":{"kind":{"enum":["divide","other"]},"helper":{"type":"string"},"player":{"type":"string"},"recipient":{"type":"string"}},"required":["kind","helper","player","recipient"],"additionalProperties":false});
        let prompt=format!("Read the player's words: {}. Are they offering a division of work? In divide, copy only {}'s specific task and the PLAYER'S task exactly from the message (short verb phrases). A different named person's task remains separately open. If your helper must speak to someone else, copy the listener's name as recipient. The helper is never the recipient. Otherwise recipient is empty. A discussion of an earlier event is other.",json!(draft),speaker);

        let raw = generate(Generation {
            role: Role::Director,
            prompt,
            schema: Some(schema),
            max_tokens: 128,
        })
        .ok()?;
        serde_json::from_str(&raw).ok()?
    };
    // Once the model sees a proposal, recover two separately offered
    // parts from the original. Its helper field can contain just the
    // person's name. This grants no consent and records no performance.
    let offered = || {
        if v["kind"] != "divide" || draft.contains(['?', '"', '“', '”']) {
            return None;
        }
        let mut parts = draft
            .split(['.', '!', ';', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let (first, second) = (parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        [(first, second), (second, first)]
            .into_iter()
            .find_map(|(mine, theirs)| {
                let task = offered_part(mine)?;
                let (actor, rest) = theirs.split_once(char::is_whitespace)?;
                let (modal, help) = rest.trim_start().split_once(char::is_whitespace)?;
                if !actor.eq_ignore_ascii_case("you") || !modal.eq_ignore_ascii_case("can") {
                    return None;
                }
                Some((exact(draft, help.trim())?, exact(draft, task)?))
            })
    };
    let roles = sequential
        .or_else(|| concurrent_roles(draft))
        .or_else(offered)
        .or_else(|| {
            split.and_then(|(i, b)| {
                let left = draft[..i].trim().trim_end_matches([',', '?', '.', ';']);
                let boundary = i;
                let right = draft[boundary..]
                    .trim_start_matches([';', '.', ',', ' '])
                    .split(['?', '!', '.', ';'])
                    .next()?
                    .trim()
                    .trim_end_matches(['?', '.', '!']);
                let reverse = b.contains("you");
                let (helper, player) = if reverse {
                    (right, left)
                } else {
                    (left, right)
                };
                // A change of subject can precede the actual request. Don't
                // file its preface (or the words "I'd like you to") as a duty.
                let clause = helper.rsplit(['.', '!', '\n']).next()?.trim();
                let hl = clause.to_ascii_lowercase();
                let explicit = [
                    "i'd like you to ",
                    "i’d like you to ",
                    "i want you to ",
                    "i would like you to ",
                ]
                .iter()
                .find(|p| hl.starts_with(**p));
                let helper = if let Some(prefix) = explicit {
                    &clause[prefix.len()..]
                } else {
                    helper
                };
                let hl = helper.to_ascii_lowercase();
                let helper = [
                    "could you ",
                    "would you ",
                    "will you ",
                    "can you ",
                    "how about you ",
                    "if you ",
                    "while you ",
                    "and you ",
                ]
                .iter()
                .find_map(|p| hl.rfind(p).map(|i| &helper[i + p.len()..]))
                .unwrap_or(helper)
                .trim();
                let pl = player.to_ascii_lowercase();
                let player = ["i'll ", "i’ll ", "i can ", "i will ", "i "]
                    .iter()
                    .find_map(|p| pl.find(p).map(|i| &player[i + p.len()..]))
                    .unwrap_or(player);
                Some((exact(draft, helper)?, exact(draft, player)?))
            })
        });
    if v["kind"] != "divide"
        && (roles.is_none()
            || [
                "did you ",
                "were you ",
                "have you ",
                "do you remember ",
                "could you see ",
                "could you hear ",
            ]
            .iter()
            .any(|p| low.contains(p)))
    {
        return None;
    }
    let model_roles = || {
        Some((
            exact(draft, v["helper"].as_str()?)?,
            exact(draft, v["player"].as_str()?)?,
        ))
    };
    let named = Engine::named_work_actor(draft, std::iter::once(speaker)).is_some();
    let (helper, player) = if sequential.is_some() {
        sequential
    } else if named {
        model_roles().filter(|(h, p)| h != p).or(roles)
    } else {
        roles.or_else(model_roles)
    }?;
    let helper =
        Engine::named_work_actor(helper, std::iter::once(speaker)).map_or(helper, |(_, task)| task);
    // The separator in "I … while I …" describes timing. A model
    // suggestion cannot assign the first clause to the listener.
    if helper
        .split_once(char::is_whitespace)
        .is_some_and(|(actor, _)| {
            matches!(actor.to_ascii_lowercase().as_str(), "i" | "i'm" | "i’m")
        })
    {
        return None;
    }
    // Recover a known participant from the full span even when the
    // proposal was split into two exact clauses without a model name.
    let mut delegates = scene
        .present_helpers
        .iter()
        .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
        .filter(|name| name.as_str() != speaker && Engine::delegated_role(helper, name).is_some());
    if let Some(person) = delegates.next() {
        if delegates.next().is_some() {
            return None;
        }
        return Some((helper.into(), player.into(), Some(person.clone())));
    }
    let name = v["recipient"].as_str().unwrap_or("").trim();
    let recipient = helper
        .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'')
        .filter(|s| s.chars().next().is_some_and(char::is_uppercase) && s.len() > 1)
        .find(|s| name.eq_ignore_ascii_case(s))
        .map(str::to_owned)
        .or_else(|| {
            let tokens: Vec<_> = helper.split_whitespace().collect();
            tokens.windows(2).find_map(|w| {
                let n = w[1].trim_matches(|c: char| !c.is_alphabetic());
                ([
                    "ask", "offer", "tell", "with", "to", "show", "invite", "give",
                ]
                .contains(&w[0].to_ascii_lowercase().as_str())
                    && n.chars().next().is_some_and(char::is_uppercase))
                .then(|| n.to_owned())
            })
        });
    let recipient = recipient.filter(|name| {
        !name.eq_ignore_ascii_case(speaker)
            && !speaker
                .split_whitespace()
                .next()
                .is_some_and(|first| name.eq_ignore_ascii_case(first))
            && (!named || Engine::named_work_recipient(helper, name))
    });
    Some((helper.into(), player.into(), recipient))
}

fn surroundings(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let words = named_parties::tokens(draft);
    // Visiting someone can use the same verb as a sightline question.
    // A companion must answer the invitation before we describe the room.
    if super::wayfinding::invites_companion(scene, draft)
        || !scene.perception_limits.is_empty()
        || !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "see" | "visible" | "view" | "around" | "surroundings"
            )
        })
        || words.len() > 10
    {
        return None;
    }
    // A past action is not part of a room description. Only use a
    // movement that everyone in the conversation actually witnessed.
    if words.windows(2).any(|w| w == ["see", "me"]) {
        let bare = words
            .iter()
            .map(String::as_str)
            .filter(|word| !matches!(*word, "actually" | "just" | "exactly"))
            .collect::<Vec<_>>();
        if bare == ["what", "did", "you", "see", "me", "do"] {
            let (_, motion) = scene.shared_demonstrations.first()?;
            let mut query = bare.join(" ");
            query[..1].make_ascii_uppercase();
            return super::free_voice::firsthand(&scene.speaker, draft, motion, generate).or_else(
                || {
                    super::free_voice::firsthand(
                        &scene.speaker,
                        &format!("{query}?"),
                        motion,
                        generate,
                    )
                },
            );
        }
        return None;
    }
    let question = ask_model(
        format!("Question: {}. Classify view only for a broad request to describe the immediate surroundings. Select specific for questions about a particular object, person or an action.", json!(draft)),
        "subject", &["view", "specific"], 14, generate,
    )?;
    if question != "view" {
        return None;
    }
    let place = scene
        .current_place
        .as_deref()
        .unwrap_or(&scene.here)
        .split(['“', '"'])
        .next()
        .unwrap_or(&scene.here);
    let nearby: Vec<_> = scene.props.iter().map(|(name, _)| name.as_str()).collect();
    let person = scene.present_helpers.iter().find(|name| {
        named_parties::tokens(name)
            .iter()
            .any(|word| words.contains(word))
    });
    // Use physical presence, not the earlier conversation, to describe
    // the view. Being here by itself doesn't establish anyone's actions.
    let prompt = if let Some(person) = person {
        format!("A visitor asks about {person}: {}. You are {}. You see {person} here at {place}, but you can't tell what they're doing. Give a brief, candid first-person answer. No guesses.", json!(draft), scene.speaker)
    } else {
        format!("Answer as {}. A visitor asks {}. You are looking around {place}. Also present: {}. Nearby objects: {}. Describe this view to the visitor. Mention a person or object by name. One short spoken sentence. No new actions.", scene.speaker, json!(draft), json!(scene.present_helpers), json!(nearby))
    };
    let reminder = format!("You are {} at {}. Visible details: {}. People present: {}. A visitor asks {}. Use I see and name one thing or person there. Stick to what is present.", scene.speaker, scene.here, place, json!(scene.present_helpers), json!(draft));
    for request in [prompt, reminder] {
        let Some(line) = utter(request, generate) else {
            continue;
        };
        if scene.assigns_self_as_other(&line) || line.contains('?') {
            continue;
        }
        let spoken = named_parties::tokens(&line);
        // Articles and pronouns from opening prose are not visual evidence.
        let mentions = |s: &str| {
            named_parties::tokens(s).iter().any(|w| {
                w.chars().count() >= 3
                    && !matches!(
                        w.as_str(),
                        "the" | "she" | "his" | "her" | "and" | "one" | "you"
                    )
                    && !words.contains(w)
                    && spoken.contains(w)
            })
        };
        if let Some(name) = person {
            if uncertain(&line)
                && named_parties::tokens(name)
                    .iter()
                    .any(|w| spoken.contains(w))
            {
                return Some(line);
            }
        } else if mentions(place)
            || scene.present_helpers.iter().any(|name| mentions(name))
            || nearby.iter().any(|name| mentions(name))
        {
            return Some(line);
        }
    }
    None
}

/// Direct the next beat from receipts, keeping the player's half and
/// the accepted recipient's half independent and separately witnessed.
pub(super) fn follow_through(
    scene: &mut WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    mut check: impl FnMut(&str, &str, &str, Option<u64>) -> bool,
) -> Option<(String, &'static str)> {
    if let Some((source, observer, undelivered)) = &scene.received_motion_source {
        let tokens = named_parties::tokens(draft);
        let receiving = tokens
            .windows(2)
            .any(|p| matches!(p[0].as_str(), "tell" | "told") && p[1] == "you");
        let relay = !receiving
            && tokens.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "tell" | "repeat" | "share" | "explain" | "say" | "pass"
                )
            });
        let intent = if *undelivered {
            Some("status".to_owned())
        } else if receiving {
            Some("report".to_owned())
        } else if relay {
            // A request to reach an actual cast member must retain the
            // choice of recipient and any travel or permission checks.
            let terms = named_parties::tokens(draft);
            if scene
                .present_helpers
                .iter()
                .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
                .any(|name| {
                    name != &scene.speaker
                        && named_parties::tokens(name)
                            .iter()
                            .any(|n| terms.contains(n))
                })
            {
                return None;
            }
            ask_model(
                format!("Classify this question: {}. Is it about what you could say to other people (advice), ordering you to go do something (action), or something else (other)?", json!(draft)),
                "intent", &["advice","action","other"], 16, &mut generate,
            )
        } else {
            ask_model(
            format!("Classify the question {}. Your previous topic was a gesture described to you by someone else. Report means asking about that account or whether you personally saw the gesture. Sound means asking about hearing the sound of something. Other means a new request or different subject.", json!(draft)),
            "intent", &["report", "sound", "other"], 16, &mut generate,
        )
        };
        if matches!(intent.as_deref(), Some("report" | "advice" | "status")) {
            // Use the existing recall operation, including its original
            // audience and gesture checks. A stale match must not substitute
            // another testimony for the source found in this turn.
            let text = format!("Recall a received account: {observer} — {draft}");
            let label = if *undelivered {
                "Check whether the account was passed on"
            } else if relay {
                "Discuss passing on the account"
            } else {
                "Ask where the account came from"
            };
            if check(&text, label, "Listener recalls the account", Some(*source)) {
                return Some((text, label));
            }
        }
    }
    let role = scene.division.as_ref()?;
    // A helper can look around during a job without taking the question
    // as a cue. Keep the pending roles out of the observation prompt.
    let observation = |generate: &mut _| {
        if let Some(line) = surroundings(scene, draft, generate) {
            let label = "Ask about the surroundings";
            let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft});
            let text = format!("Open scene: {wire}");
            return Some((text, label));
        }
        None
    };
    if role.helper == scene.speaker
        && role.step == "accept"
        && draft.trim().ends_with('?')
        && !draft
            .trim()
            .trim_end_matches('?')
            .contains(['?', '.', ';', '!', '\n'])
    {
        if let Some(answer) = observation(&mut generate)
            .filter(|(text, label)| check(text, label, "Scene conversation", None))
        {
            return Some(answer);
        }
    }
    // Resolve an unstated subject against the question the addressee
    // actually heard. Keep the helper's private instructions out of both
    // classification and generation. A new subject leaves the offer open.
    if role.step == "carry"
        && role.recipient_here
        && role.recipient.as_deref() == Some(scene.speaker.as_str())
        && free_voice::question(draft.trim())
        && !draft.contains([';', '\n', '"', '“'])
    {
        if let Some(answer) = observation(&mut generate)
            .filter(|(text, label)| check(text, label, "Scene conversation", None))
        {
            return Some(answer);
        }
        let continuing = !responding_to_offer(scene, draft);
        let question = opening_question::question_for_speaker(&scene.speaker, draft)?;
        let words = named_parties::tokens(question);
        // An interrogative pronoun alone supplies no new options. Preserve
        // the antecedent even if the director reads a name as a new topic.
        let elided = matches!(
            words
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice(),
            [
                "which" | "what",
                "do" | "would",
                "you",
                "prefer" | "choose" | "pick" | "like"
            ]
        );
        let implicit = continuing && role.answer.ends_with('?')
            && !words.iter().any(|word| word == "or")
            && (elided || ask_model(
            format!("You just heard {}. Now someone asks {}. Classify the second question. same = asks you to give your own answer to that same choice without adding details. new = proposes new options, asks for facts, changes subject or asks about another person.", json!(role.answer), json!(draft)),
            "intent", &["same", "new"], 12, &mut generate,
        ).as_deref() == Some("same"));
        let relation = if implicit {
            Some("floor".to_owned())
        } else if scene.carried_job {
            ask_model(
                format!("Which question does this resemble? {} options = offers a method or asks for a preference between options; floor = asks you for your opinion of a previous proposal; information = asks what you know or see.", json!(draft)),
                "intent", &["options", "floor", "information"], 16, &mut generate,
            )
        } else {
            return None;
        };
        if relation.as_deref() == Some("information") && continuing {
            scene.division = None;
            scene.carried_job = false;
            return None;
        }
        let context = format!(
            "You are {} at {}. Your concerns: {}.",
            scene.speaker, scene.here, scene.own_persona
        );
        let prior = role.answer.as_str();
        let (subject, prompts) = match relation.as_deref() {
            Some("floor") if continuing && prior.ends_with('?') => (prior, [
                format!("You are {}. {} A friend asks {} about this choice: {} Reply to the choice in your own words. Name what you prefer or what makes you hesitate. No actions, promises or other people's decisions.", scene.speaker, scene.own_persona, json!(draft), json!(prior)),
                format!("You are {}. A friend asks {} Reply in one short first person sentence. Mention the thing they asked about. You can choose or disagree. Speak only for yourself.", scene.speaker, json!(prior)),
            ]),
            Some("options") if scene.carried_job => (draft, [
                format!("A friend asks you: {}. Give your own personal preference in one sentence. Say what you'd rather do and why. Don't repeat the question. {context}", json!(draft)),
                format!("{context} You have been asked {}. Someone now suggests {}. Reply to this NEW suggestion as yourself in one short sentence. Pick one option and say why. You can disagree. No promises, past actions or stage directions.", json!(prior), json!(draft)),
            ]),
            _ => return None,
        };
        for prompt in prompts {
            let Some(line) = utter(prompt, &mut generate) else {
                continue;
            };
            if line.contains('?')
                || !shares_subject(&line, subject)
                || scene.assigns_self_as_other(&line)
                || scene.unsupported_object(subject, &line).is_some()
                || !Engine::nonbinding_answer(&line, prior)
            {
                continue;
            }
            let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
                "division":{"step":"choose","source":role.source}});
            let text = format!("Open scene: {wire}");
            let label = "Hear the recipient's choice";
            if check(&text, label, "Recipient answered", Some(role.source)) {
                return Some((text, label));
            }
        }
        // Never convert a rejected revision into consent to older terms.
        if subject == draft {
            scene.division = None;
            scene.carried_job = false;
        }
        return None;
    }
    if role.step == "choose"
        && role.speaker != scene.speaker
        && !role.answer.is_empty()
        && draft.trim().ends_with('?')
        && !draft.trim_end_matches('?').contains(['?', '.', ';', '!'])
    {
        let words = named_parties::tokens(draft);
        let name = role.speaker.split_whitespace().next()?;
        if words.iter().any(|w| w.eq_ignore_ascii_case(name))
            && words
                .iter()
                .any(|w| matches!(w.as_str(), "did" | "was" | "has"))
        {
            let intent = ask_model(
                format!("Someone asks you {}. You heard {name} say {}. Choose account if asked to report their response or decision. Choose other for an unrelated subject, a new request or an action.",json!(draft),json!(role.answer)),
                "intent", &["account","other"], 16, &mut generate,
            );
            // A question naming both the preference and its subject can be
            // answered with the actual words, even when
            // the model understands "account" as a request for a summary.
            let quotes_choice = words
                .iter()
                .any(|word| matches!(word.as_str(), "want" | "wanted" | "prefer" | "preferred"))
                && shares_subject(&role.answer, draft);
            if intent.as_deref() == Some("account") || quotes_choice {
                // The name and quotation are part of the evidence. A
                // generated introduction could itself change their meaning.
                let line = format!("{} said, “{}”", role.speaker, role.answer);
                let text = format!(
                    "Open scene: {}",
                    json!({"act":"respond","original":draft,"basis":draft,"line":line,"division":{"step":"recall","source":role.source}})
                );
                let label = "Ask what they heard";
                if check(&text, label, "Work account", Some(role.source)) {
                    return Some((text, label));
                }
            }
        }
    }
    // A renewed request isn't a new observation. Only the proposed
    // recipient can speak to this choice. Give the model the question
    // that reached them, never the player's private terms with a helper.
    // Never collapse an action followed by a question into the negotiation.
    let single = draft.trim().trim_end_matches(['?', '!', '.']);
    if role.step == "choose"
        && role
            .choice
            .as_deref()
            .is_some_and(|choice| choice != "accept")
        && !single.contains(['?', '!', '.', ';', '\n'])
        && !single
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("I"))
        && role.speaker == scene.speaker
        && role.recipient.as_deref() == Some(scene.speaker.as_str())
        && (shares_subject(draft, &role.helper_task) || shares_subject(draft, &role.answer))
    {
        let request = ask_model(
            format!("Someone asked {}. You replied {}. Now the visitor says {}. Classify ONLY their new message. request = pressing you to do that work. advice = asking how to work around your concern. other = asking about the past, changing the plan, or doing or showing something themselves.", json!(role.helper_task), json!(role.answer), json!(draft)),
            "intent", &["request", "advice", "other"], 14, &mut generate,
        );
        if matches!(request.as_deref(), Some("request" | "advice")) {
            let instruction = if request.as_deref() == Some("advice") {
                "Answer how to address your concern. Give a practical change to try."
            } else {
                "You have not agreed. Offer a different approach, or explain the condition under which you'd help."
            };
            for prompt in [
                format!("I asked {} but you objected: {}. {instruction} What could we change? Use one short sentence as if talking to a friend. JSON reply.", json!(draft), json!(role.answer)),
                format!("You objected to a plan: {}. The other person is asking you again. What precaution would address your worry? Name a concrete change that would make it safer, in your own words. JSON reply.", json!(role.answer)),
                format!("We are at {}. I asked you {}. You replied {}. My new message is {}. {instruction} Suggest one small practical adjustment that addresses your concern. Talk to me in one sentence as yourself. No stage directions. JSON reply.", scene.here, json!(role.helper_task), json!(role.answer), json!(draft)),
                format!("Your worry: {}. Your friend says {}. Give a concrete alternative in under 18 words. Use we could or I would. JSON reply.", json!(role.answer), json!(draft)),
            ] {
                let Some(line) = utter(prompt, &mut generate) else { continue; };
                // A generation limit can cut a second thought mid-word.
                // Never display a fragment or speak for another participant.
                let Some(end) = line.rfind(['.', '!', '?']) else { continue; };
                let line = &line[..=end];
                if line.to_lowercase().contains(&role.answer.to_lowercase())
                    || line.eq_ignore_ascii_case(draft)
                    || scene.assigns_self_as_other(line)
                    || (!shares_subject(line, &role.answer) && !shares_subject(line, &role.helper_task))
                {
                    continue;
                }
                let label = "Reconsider the request";
                let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft});
                let text = format!("Open scene: {wire}");
                if check(&text, label, "Scene conversation", None) {
                    return Some((text, label));
                }
            }
        }
    }
    // An immediate deictic question can refer to any completed job, even
    // when it isn't the authored demonstration. Quote the scoped receipt;
    // don't ask a second narrator to infer a new result or perform again.
    if role.step == "perform"
        && role.helper == scene.speaker
        && role.speaker == scene.speaker
        && super::opening_question::question_for_speaker(&scene.speaker, draft)
            .is_some_and(|q| recent_action_question(&q.to_lowercase()))
    {
        let options = [
            format!("I said, “{}”", role.answer),
            format!("My words were “{}”", role.answer),
        ];
        let prompt = format!("As {} answer {} by recalling your own words. Select the account that fits your voice from {}.", scene.speaker, json!(draft), json!(options));
        if let Some(line) = ask_model(
            prompt,
            "account",
            &[&options[0], &options[1]],
            128,
            &mut generate,
        )
        .filter(|line| options.contains(line))
        {
            let label = "Ask what they heard";
            let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
                "division":{"step":"recall","source":role.source}});
            let text = format!("Open scene: {wire}");
            if check(&text, label, "Work account", Some(role.source)) {
                return Some((text, label));
            }
        }
    }
    if role.step == "choose"
        && role.choice.as_deref() == Some("accept")
        && role.speaker == scene.speaker
        && role.recipient.as_deref() == Some(scene.speaker.as_str())
    {
        let lower = draft
            .trim()
            .trim_end_matches(['.', '!'])
            .to_lowercase()
            .replace('’', "'");
        let command = lower
            .split_once(',')
            .filter(|(who, _)| {
                scene
                    .speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| {
                        who.trim().eq_ignore_ascii_case(first)
                            || who.trim().eq_ignore_ascii_case(&scene.speaker)
                    })
            })
            .map_or(lower.as_str(), |(_, rest)| rest.trim());
        let command = command.strip_prefix("please ").unwrap_or(command);
        let hold = command
            .strip_prefix("don't ")
            .or_else(|| command.strip_prefix("do not "))
            .and_then(|rest| rest.strip_suffix(" yet"))
            .is_some_and(|task| {
                !task.is_empty()
                    && role
                        .answer
                        .trim_end_matches(['.', '!'])
                        .to_lowercase()
                        .split(" while ")
                        .next()
                        .is_some_and(|answer| answer.ends_with(&format!(" {task}")))
            });
        if hold || matches!(command, "not yet" | "hold off" | "wait a moment") {
            for prompt in [
                format!("You are {}. You previously said {}. Player says {}. You haven't acted. Answer by agreeing to wait for their signal. Begin I'll wait or I'll hold off. One sentence, JSON reply.",scene.speaker,json!(role.answer),json!(draft)),
                String::from("Someone asks you to pause. Say you will wait for their signal in five to ten words. JSON reply."),
            ] {
                let Some(line) = utter_with_minimum(prompt, 2, &mut generate) else { continue; };
                let l = line.to_lowercase().replace('’', "'");
                if ["i'll wait", "i will wait", "i'll hold off", "i will hold off"]
                    .iter()
                    .any(|prefix| l.starts_with(prefix))
                    && !l.contains("already")
                {
                    let label = "Hold the question";
                    let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft});
                    let text = format!("Open scene: {wire}");
                    if check(&text, label, "Scene conversation", None) {
                        return Some((text, label));
                    }
                }
            }
            return None;
        }
    }
    let coordinated = role.helper == scene.speaker
        && (scene.joint_start || Engine::joint_work_motion(role, draft).is_some());
    if role.helper == scene.speaker && Engine::directed_work_gesture(role, draft).is_some() {
        // A look can invite the agreed action or mean something else.
        // Preserve an interruption or revision as the player's next move.
        let intent = ask_model(
            format!("Player agreed to {}. {} agreed to {}. Player now writes {}. Classify the whole turn. Cue means they do their part (possibly in different words) and signal the partner to take their turn. Change means a different act, a delay, or a signal to stop. Other means no cue.",json!(role.player_task),scene.speaker,json!(role.helper_task),json!(draft)),
            "intent", &["cue", "change", "other"], 16, &mut generate,
        )?;
        if !coordinated || intent != "cue" {
            let prompt = format!(
                "You are {}. You agreed to {}. You expected your friend to {}. They do this instead: {}. You are holding off. Ask your friend just ONE short question about the change or whether you should wait. Mention your part or their gesture. Reply with your spoken question only.",
                scene.speaker, json!(role.helper_task), json!(role.player_task), json!(draft)
            );
            let line = utter(prompt, &mut generate)?;
            if !line.ends_with('?') || line.contains(['.', '!', '\n']) {
                return None;
            }
            let wire = json!({"act":"respond","original":draft,"basis":draft,"line":line});
            let text = format!("Open scene: {wire}");
            let label = "Check the cue";
            return check(&text, label, "Scene conversation", None).then_some((text, label));
        }
    }
    // Stored helper tasks are in the player's voice. Shift the perspective
    // once for every generation attempt, never in the agreement itself.
    let own = (coordinated || scene.confirmed_restart)
        .then(|| {
            Engine::reciprocal_task(Engine::work_action_for_helper(
                &role.helper_task,
                &role.helper,
            ))
        })
        .flatten();
    let spoken_task = own.as_deref().unwrap_or(&role.helper_task);
    let label = "Follow through";
    let (step, effect, prompts) = if let Some(motion) = &scene.player_pickup {
        // Don't feed the previous reply back as a sample for the next one.
        let action = motion.strip_prefix("you ")?;
        ("player_part","Player followed through",[
            format!("You are {} watching a friend. Your friend says: I {action}. React in one spoken sentence to how they did it. Refer to a detail of their movement. Speak to the friend as you. JSON reply.",scene.speaker),
            format!("You just watched someone {action}. In a brief line of dialogue as {}, offer one surprising change to their movement or say which detail you liked. JSON reply.",scene.speaker),
        ])
    } else {
        let task = if coordinated || scene.confirmed_restart {
            let cue = if scene.confirmed_restart {
                format!("Your promise was {}. They are giving you the agreed cue. Only your part is established.", json!(role.answer))
            } else {
                "The other person has finished their share.".to_owned()
            };
            let decision = ask_model(
                format!("You are {}. {} You agreed to {} while the player would {}. The player now says {}. {cue} It's your turn. Will you fulfill the agreement, or is there a specific obstacle?",scene.speaker,scene.own_persona,json!(role.helper_task),json!(role.player_task),json!(draft)),
                "action", &["fulfill", "obstacle"], 16, &mut generate,
            )?;
            if decision == "obstacle" {
                let line = utter(format!(
                    "As {} you agreed to {}. {} Explain one practical concern in first person and ask for what you need. They said: {}. You haven't performed yet.",
                    scene.speaker,json!(role.helper_task),scene.own_persona,json!(draft)),&mut generate)?;
                let wire = json!({"act":"respond","original":draft,"basis":draft,"line":line});
                let text = format!("Open scene: {wire}");
                return (line.ends_with('?') && check(&text, label, "Scene conversation", None))
                    .then_some((text, label));
            }
            if decision != "fulfill" {
                return None;
            }
            spoken_task
        } else {
            scene.recipient_cue.as_ref()?
        };
        (
            "perform",
            "Role carried out",
            [
                if coordinated || scene.confirmed_restart {
                    format!("You took your turn. You promised: {}. Say exactly what you did in first person past tense. Only your own action: {}. One short sentence. JSON reply.", json!(role.answer), json!(task))
                } else {
                    format!("Your promise was {}. The cue was {}. You just finished this action: {}. Speak as {} in first person past tense about the action itself. Keep it brief and personal. No other events. JSON reply.", json!(role.answer), json!(draft), json!(task), scene.speaker)
                },
                // A second attempt can lose the entire source or prepositional
                // phrase. Keep it in view without supplying the helper's answer.
                if let Some((_, detail)) = task.split_once(' ') {
                    // A perspective shift already fixed the target. Keep the
                    // helper's complete first-person frame as well as the object.
                    if own.is_some() {
                        format!("Say what you have just done. Use the present perfect tense. Keep every object and detail including {}. Start with I have. Task: {task}", json!(detail))
                    } else {
                        format!("Say what you just did. Use first person and the past tense. The exact words after the verb are {}. Keep them verbatim. Do not change whose things they are. Task: {task}", json!(detail))
                    }
                } else {
                    format!("Change 'I {task}' to the simple past tense. Reply only with that sentence in a JSON reply.")
                },
            ],
        )
    };
    let mut alternative = None;
    // Attempt a final repair only after normal generation and retry failed.
    let single =
        !role.helper_task.is_empty() && role.helper_task.chars().all(|c| c.is_ascii_alphabetic());
    let repair = (coordinated || scene.confirmed_restart) && step == "perform";
    for prompt in prompts.into_iter().map(Some).chain(repair.then_some(None)) {
        let candidate = match prompt {
            Some(prompt) => {
                utter_with_minimum(prompt, if step == "perform" { 2 } else { 4 }, &mut generate)
            }
            None if single => repair_single_verb(&role.helper_task, &mut generate),
            None if Engine::short_adverbial_task(&role.helper_task) => {
                repair_modifier(&role.helper_task, &mut generate)
                    .filter(|line| Engine::complete_short_report(&role.helper_task, line))
            }
            None => repair_report(spoken_task, own.is_some(), &mut generate),
        };
        let Some(line) = candidate else {
            continue;
        };
        if line.eq_ignore_ascii_case(&role.answer)
            || line.eq_ignore_ascii_case(draft)
            || (repair
                && own.is_some()
                && Engine::reciprocal_report(
                    &line,
                    Engine::work_action_for_helper(&role.helper_task, &role.helper),
                ) != Some(true))
        {
            continue;
        }
        let text = format!(
            "Open scene: {}",
            json!({
                "act":"respond","original":draft,"basis":draft,"line":line,
                "division":{"step":step,"source":role.source,"coordinated_cue":coordinated}
            })
        );
        if !check(&text, label, effect, Some(role.source)) {
            continue;
        }
        if scene
            .player_pickup
            .as_ref()
            .is_some_and(|motion| !shares_subject(&line, motion))
        {
            alternative = Some((text, label));
            continue;
        }
        return Some((text, label));
    }
    alternative
}

/// A just-addressed question is evidence that the companion spoke, not
/// that the listener answered. Only observed speech can answer it, and
/// last_addressed_question checks the full audience before supplying a name.
pub(super) fn check_reply(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, Option<u64>)> {
    let (_, listener, _) = scene
        .addressed_question
        .as_ref()
        .or(scene.heard_after_question.as_ref())?;
    let first = listener.split_whitespace().next()?;
    let body = draft.trim().strip_suffix('?')?;
    if body.contains(['?', '.', '!', ';', '\n', '"', '“'])
        || Engine::visible_player_action(draft).is_some()
    {
        return None;
    }
    let words = named_parties::tokens(body);
    let position = words.iter().position(|w| {
        w.eq_ignore_ascii_case(first)
            || matches!(w.as_str(), "he" | "she" | "they" | "his" | "her" | "their")
    })?;
    let tail = &words[position + 1..];
    let past = words[..position]
        .iter()
        .any(|w| matches!(w.as_str(), "did" | "has" | "have" | "was"));
    let response = tail.iter().any(|w| {
        matches!(
            w.as_str(),
            "answer" | "reply" | "response" | "answered" | "replied" | "responded" | "said"
        ) || past && matches!(w.as_str(), "say" | "agree" | "respond")
    });
    if !response
        || words
            .iter()
            .any(|w| matches!(w.as_str(), "if" | "would" | "might" | "will" | "could"))
        || scene.present_helpers.iter().any(|person| {
            person != listener
                && person
                    .split_whitespace()
                    .next()
                    .is_some_and(|name| words.iter().any(|w| w.eq_ignore_ascii_case(name)))
        })
    {
        return None;
    }
    if let Some((at, name, reply)) = &scene.heard_after_question {
        let perspective = ask_model(
            format!("As {}, respond to {}. You heard {name} say {}. Stress that you heard it yourself (witness) or simply quote them (quote)?", scene.speaker, json!(draft), json!(reply)),
            "voice", &["witness", "quote"], 14, &mut generate,
        )?;
        let line = match perspective.as_str() {
            "witness" => format!("I heard {name} say, “{reply}”"),
            "quote" => format!("{name} said, “{reply}”"),
            _ => return None,
        };
        let wire = json!({"act":"respond","original":draft,"basis":draft,"line":line,
            "division":{"step":"recall","source":at}});
        return Some((format!("Open scene: {wire}"), Some(*at)));
    }
    for prompt in [
        format!("I asked {listener} a question just now. There is no response yet. I'm waiting patiently. Rephrase this in one short first-person sentence of dialogue. Include the name and the word waiting."),
        format!("You're {}. I ask {}. You are still waiting for {first} to reply. Explain why you can't speak for {first}. One spoken sentence in first person. Use the word waiting.", scene.speaker, json!(draft)),
    ] {
        let Some(line) = utter(prompt, &mut generate) else { continue };
        let terms = named_parties::tokens(&line);
        if terms.first().is_some_and(|w| w == "i")
            && terms.iter().any(|w| w == "waiting")
            && !terms.iter().any(|w| matches!(w.as_str(), "said" | "agreed" | "answered" | "yes" | "no" | "replied"))
            && line.ends_with('.')
            && !line[..line.len() - 1].contains(['.', '?', '!', '"', '“'])
            && !scene.assigns_self_as_other(&line)
        {
            return Some((format!("Open scene: {}", json!({"act":"respond","original":draft,"line":line})), None));
        }
    }
    None
}

/// The previous question is a subject to explore, not a sighting. A
/// suggestion can leave both the original question and a helper's job open.
pub(super) fn explore_question(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    // For direct questions use the witness-checked speech event. A later
    // readback is itself a shared line, not another delivery to that person.
    let line = scene.shared_previous_reply.as_deref()?;
    let question = match (&scene.visit_topic, &scene.addressed_question) {
        (Some(q), _) => q.as_str(),
        (_, Some((_, _, q))) if line == q => q.as_str(),
        _ => line.split_once('“')?.1.strip_suffix('”')?,
    };
    let (_, subject) = question.split_once(',')?;
    let subject = subject.trim().strip_suffix('?')?;
    let body = draft.trim().strip_suffix('?')?;
    let words = named_parties::tokens(body);
    if body.contains(['.', '?', '!', ';', '\n'])
        || !words
            .first()
            .is_some_and(|w| matches!(w.as_str(), "what" | "how" | "which"))
        || !words.iter().any(|w| w == "we")
        || !words
            .iter()
            .any(|w| matches!(w.as_str(), "should" | "could" | "might"))
    {
        return None;
    }
    // Extract a possible *new* topic from the player's words alone. An
    // example repeated by the model isn't a topic the player introduced.
    let focus = utter_with_minimum(
        format!(
            r#"Pick the focus of the user's question. "How can we help the painter?" => painter. "What else might help?" => same. "What should we ask the teacher?" => teacher. "How could we check?" => same. {} =>"#,
            json!(draft)
        ),
        1,
        &mut generate,
    )?;
    let topic = named_parties::tokens(subject);
    if named_parties::tokens(&focus)
        .iter()
        .any(|w| words.contains(w) && !topic.contains(w) && w != "same")
    {
        return None;
    }
    if scene.visit_topic.is_some() {
        // Advice must remain a proposal. A readback gives us the subject
        // of a conversation, not authority to act or to speak for someone.
        let prompts = [
            format!("Give a practical suggestion about {question} Context: {line}. The player asks: {draft} Suggest where we might put the object to let them choose, without making the decision for them. One short sentence."),
            format!("Give a practical suggestion about {question} Context: {line}. The player asks: {draft} Begin with We could. Mention the object. Describe where to put it to let them choose. One short sentence."),
        ];
        for prompt in prompts {
            let Some(reply) = utter(prompt, &mut generate) else {
                continue;
            };
            if !(shares_subject(&reply, subject)
                || line
                    .split_once('“')
                    .is_some_and(|(_, quote)| shares_subject(&reply, quote)))
                || spoken_question::echoes_player(draft, &reply)
                || scene.assigns_self_as_other(&reply)
                || !reply.ends_with('.')
                || reply[..reply.len() - 1].contains(['.', '!', '?'])
                || reply.contains(['*', '“', '”'])
            {
                continue;
            }
            if ask_model(
                format!(
                    "Is this a suggestion for the future or a record of a result? {}",
                    json!(reply)
                ),
                "speech",
                &["suggestion", "result"],
                14,
                &mut generate,
            )? != "suggestion"
            {
                continue;
            }
            let label = "Discuss options after a question";
            let text = format!(
                "Open scene: {}",
                json!({"act":"respond","original":draft,"line":reply})
            );
            if preview(&text, label).as_deref() == Some("Scene conversation") {
                return Some(CreatorInterpretation::LocalModel {
                    candidate: CreatorActionCandidate {
                        text,
                        label: label.into(),
                    },
                    model_profile: profile.into(),
                });
            }
        }
    }
    let prompts = [
        format!("Help me investigate: {subject}? {draft} Suggest a clue. Start with a verb such as Check or Look. Be concrete. One sentence."),
        format!("Earlier I asked \"{subject}?\" {draft} Propose one small alternative that would leave them free to say no. Mention what I asked about. Start with We could."),
    ];
    for prompt in prompts {
        let Some(reply) = utter(prompt, &mut generate) else {
            continue;
        };
        if !shares_subject(&reply, subject)
            || spoken_question::echoes_player(draft, &reply)
            || scene.assigns_self_as_other(&reply)
            || !reply.ends_with(['.', '!', '?'])
        {
            continue;
        }
        let intent = ask_model(
            format!(
                "Is this a suggestion for the future or a record of a result? {}",
                json!(reply)
            ),
            "speech",
            &["suggestion", "result"],
            14,
            &mut generate,
        )?;
        if intent == "suggestion" {
            // The preview must be speech alone, never a completed task.
            if let Some(answer) = agreement_reply(draft, profile, &reply, &preview) {
                return Some(answer);
            }
        }
    }
    None
}

/// A question the player heard on the previous turn is stronger evidence
/// than an earlier agreement. Check the address before involving generation.
pub(super) fn recent_question(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, Option<u64>)> {
    let body = draft.trim().strip_suffix('?')?;
    if body.contains(['?', '.', '!', ';', '\n', '"', '“']) {
        return None;
    }
    let words = named_parties::tokens(body);
    let mut query = words.iter().map(String::as_str).collect::<Vec<_>>();
    if scene
        .speaker
        .split_whitespace()
        .next()
        .is_some_and(|s| query.first().is_some_and(|w| w.eq_ignore_ascii_case(s)))
    {
        query.remove(0);
    }
    let query = query.strip_suffix(&["yet"]).unwrap_or(&query);
    let [aux, "you", verb, target] = query.strip_prefix(&["what"]).unwrap_or(query) else {
        return None;
    };
    if !matches!((*aux, *verb), ("did", "ask") | ("have" | "had", "asked")) {
        return None;
    }
    let indirect = matches!(*target, "him" | "her" | "them");
    // The helper may have promised to leave this question to the player.
    // Never substitute an unrelated choice or supply a recipient's answer.
    if let Some(role) = scene.division.as_ref().filter(|r| {
        r.step == "decline"
            && r.helper == scene.speaker
            && r.speaker == r.helper
            && r.recipient
                .as_deref()
                .and_then(|name| name.split_whitespace().next())
                .is_some_and(|first| indirect || target.eq_ignore_ascii_case(first))
            && r.helper_task.starts_with("ask ")
            && !r.answer.is_empty()
    }) {
        let prompt = format!("Rewrite this in the past tense. Keep it negative. Repeat the full task. Use I didn’t. Just one short sentence: {}", json!(role.answer));
        let line = utter_with_minimum(prompt, 3, &mut generate)?;
        let wire = json!({"act":"respond","original":draft,"basis":draft,"line":line,
            "division":{"step":"recall","source":role.source}});
        return Some((format!("Open scene: {wire}"), Some(role.source)));
    }
    let prior = scene.last_question.as_deref()?;
    if let Some((source, name, question)) = &scene.addressed_question {
        let named = name
            .split_whitespace()
            .next()
            .is_some_and(|first| target.eq_ignore_ascii_case(first));
        if (named || indirect) && question == prior {
            let intent = ask_model(
                format!("You just asked {name} {}. The player says {}. Are they asking whether or what you already asked that person (quote), or requesting a new action or a different topic (other)?", json!(question), json!(draft)),
                "intent", &["quote", "other"], 12, &mut generate,
            )?;
            if intent == "quote" {
                let wire = json!({"act":"respond","original":draft,"basis":draft,
                    "line":format!("I asked, “{question}”"),
                    "division":{"step":"recall","source":source}});
                return Some((format!("Open scene: {wire}"), Some(*source)));
            }
        }
    }
    // A different listener or an offer to speak is not a delivery. Leave
    // older formal commissions to the receipt lookup.
    if scene
        .division
        .as_ref()
        .is_some_and(|work| work.recipient.is_some())
        || scene.named_duty.is_some()
        || !scene.co_listeners.is_empty()
        || (!indirect
            && !scene.present_helpers.iter().any(|person| {
                person
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| first.eq_ignore_ascii_case(target))
            }))
    {
        return None;
    }
    let line = utter(
        format!("You are {}. They ask {}. You can't verify that. Ask what they would like you to ask next, in your own words. One short question only. Do not claim an earlier conversation.", scene.speaker, json!(draft)),
        &mut generate,
    )?;
    if !line.ends_with('?')
        || line[..line.len() - 1].contains(['.', '!', '?', ':', ';'])
        || named_parties::tokens(&line)
            .iter()
            .any(|w| matches!(w.as_str(), "asked" | "answered" | "heard" | "told" | "said"))
    {
        return None;
    }
    let wire = json!({"act":"respond","original":draft,"line":line});
    Some((format!("Open scene: {wire}"), None))
}

pub(super) fn compare_accounts(
    account: &locallore::engine::AccountComparison,
    speaker: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, Option<u64>)> {
    let lines = &account.lines;
    let choice = ask_model(
        format!("As {speaker}, choose a natural response to {}. The visitor decides whom to believe. Choose 0: {} or 1: {}.",
            json!(draft), json!(lines[0]), json!(lines[1])),
        "answer", &["0", "1"], 14, &mut generate,
    )?;
    let line = match choice.as_str() {
        "0" => &lines[0],
        "1" => &lines[1],
        _ => return None,
    };
    let source = account.sources.first().copied();
    let wire = json!({"act":"respond","original":draft,"line":line,
        "division":{"step":"compare_accounts","source":source}});
    Some((format!("Open scene: {wire}"), source))
}

pub(super) fn named_account(
    account: &locallore::engine::NamedDutyAccount,
    speaker: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, Option<u64>)> {
    let name = &account.helper;
    let (line, source) = match (
        &account.alternatives,
        &account.receipt,
        &account.unconfirmed,
    ) {
        // A receipt may point to the player's report. Only the engine can
        // decide whose words this speaker heard and what they saw directly.
        (Some(lines), receipt, _) | (None, receipt @ None, Some(lines)) => {
            let choice = ask_model(
                format!("As {speaker}, choose the most natural reply to the visitor's words {}. Your only answers are 0: {} or 1: {}.", json!(draft), json!(lines[0]), json!(lines[1])),
                "answer", &["0", "1"], 14, &mut generate,
            )?;
            let line = match choice.as_str() {
                "0" => &lines[0],
                "1" => &lines[1],
                _ => return None,
            };
            (line.clone(), receipt.as_ref().map(|(source, _)| *source))
        }
        (None, Some((source, answer)), _) => {
            let perspective = ask_model(
                format!("As {speaker} answer {}. You heard {name} say {}. Should you stress that you heard it yourself (witness), or simply quote the speaker (quote)?", json!(draft), json!(answer)),
                "voice", &["witness", "quote"], 14, &mut generate,
            )?;
            let line = match perspective.as_str() {
                "witness" => format!("I heard {name} say, “{answer}”"),
                "quote" => format!("{name} said, “{answer}”"),
                _ => return None,
            };
            (line, Some(*source))
        }
        (None, None, None) => {
            let subject = if account.asks_terms {
                "what was agreed"
            } else {
                "whether the work actually happened"
            };
            // A three-word admission of uncertainty is a complete answer.
            let line = utter_with_minimum(
                format!("As {speaker} reply to {}. You can't verify {subject} for {name}. Answer briefly in first person beginning I don't know. Refer to {name} without inventing any task or result.",json!(draft)),
                2, &mut generate,
            )?;
            // Keep the speaker's standalone uncertainty. A possible next
            // step after it is neither a witnessed fact nor an agreement.
            let answer = line.split([',', ';', '—', '.', '!']).next()?.trim();
            let line = if [
                "i don't know",
                "i don’t know",
                "i can't say",
                "i’m not sure",
            ]
            .iter()
            .any(|s| answer.eq_ignore_ascii_case(s))
            {
                format!("{answer}.")
            } else {
                line
            };
            (line, None)
        }
    };
    let wire = json!({"act":"respond","original":draft,"basis":draft,"line":line,
        "division":{"step":"named_account","source":source}});
    Some((format!("Open scene: {wire}"), source))
}

/// Asking whether a question arrived is not an invitation to answer it.
/// Match the person in the room, but use only this listener's receipts.
pub(super) fn question_receipt(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, Option<u64>)> {
    let body = draft.trim().strip_suffix('?')?;
    if body.contains(['?', '!', '.', ';', '"', '“', '\n']) {
        return None;
    }
    if let Some(account) = &scene.named_duty {
        return named_account(account, &scene.speaker, draft, generate);
    }
    let words = named_parties::tokens(body);
    let mut query = words.iter().map(String::as_str).collect::<Vec<_>>();
    if let Some(name) = scene.speaker.split_whitespace().next() {
        if query.first().is_some_and(|s| s.eq_ignore_ascii_case(name)) {
            query.remove(0);
        }
    }
    let ask = query.iter().position(|s| matches!(*s, "ask" | "asked"))?;
    if !matches!(query.first()?, &"did" | &"has" | &"what")
        || ask < 2
        || query.get(ask + 1) != Some(&"you")
        || !query[ask + 2..].iter().all(|word| {
            matches!(
                *word,
                "anything"
                    | "something"
                    | "a"
                    | "question"
                    | "yet"
                    | "already"
                    | "just"
                    | "now"
                    | "here"
            )
        })
    {
        return None;
    }
    let name = query[1..ask]
        .iter()
        .copied()
        .filter(|word| {
            !matches!(
                *word,
                "did" | "has" | "actually" | "just" | "already" | "ever" | "really"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut candidates = scene.present_helpers.iter().filter(|person| {
        person.eq_ignore_ascii_case(&name)
            || person
                .split_whitespace()
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(&name))
    });
    let visitor = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    let heard = match &scene.division {
        Some(role)
            if role.step == "carry"
                && role.speaker == *visitor
                && role.helper == *visitor
                && role.recipient.as_ref() == Some(&scene.speaker)
                && !role.answer.is_empty() =>
        {
            let first = visitor.split_whitespace().next()?;
            Some((
                role.source,
                [
                    format!("{first} asked me: “{}”", role.answer),
                    format!("I heard {visitor} say: “{}”", role.answer),
                ],
            ))
        }
        None => scene
            .direct_questions
            .iter()
            .find(|(_, person, _)| person == visitor)
            .map(|(id, _, lines)| (*id, lines.clone())),
        _ => return None,
    };
    let (line, source) = match heard {
        Some((source, quotes)) => {
            let line = ask_model(format!("You are {}. {} Answer {} by identifying the question you heard. Choose the most natural direct quotation from {}. Leave your decision open.",scene.speaker,scene.own_persona,json!(draft),json!(quotes)), "account", &[&quotes[0], &quotes[1]],128,&mut generate)?;
            if !quotes.contains(&line) {
                return None;
            }
            (line, Some(source))
        }
        None => {
            if !scene.co_listeners.is_empty() {
                return None;
            }
            let first = visitor.split_whitespace().next()?;
            // A different kind of spoken question may have reached this listener
            // outside a work agreement. Never turn that into a blanket denial.
            if scene
                .recent
                .iter()
                .any(|entry| entry.starts_with(visitor) && entry.contains('?'))
            {
                return None;
            }
            let line = utter(format!("You are {}. {} Reply to {}. No question from {visitor} has reached you in this exchange. In a single short sentence say that you haven't heard a question from {first} yet. Mention {first} and the word question. Begin I haven't heard. Do not infer a decision.",scene.speaker,scene.own_persona,json!(draft)), &mut generate)?;
            // The small model sometimes drops a possessive or an article.
            let line = line
                .replace(&format!("{first} question"), &format!("{first}'s question"))
                .replace("heard question from ", "heard a question from ");
            let words = named_parties::tokens(&line);
            if !words.iter().any(|w| w.eq_ignore_ascii_case(first))
                || !words.iter().any(|w| w == "question")
            {
                return None;
            }
            (line, None)
        }
    };
    let mut division = json!({"step":"recall"});
    if let Some(id) = source {
        division["source"] = json!(id);
    }
    let wire = json!({"act":"respond","original":draft,"basis":draft,"line":line,
        "division":division});
    Some((format!("Open scene: {wire}"), source))
}

/// Do not fabricate an answer for a different listener, or deny a
/// conversation outside this audience. Confirm the one known recipient.
pub(super) fn check_addressee(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let role = scene.division.as_ref()?;
    if role.step != "carry" || role.helper != scene.speaker || role.speaker != role.helper {
        return None;
    }
    let name = role.recipient.as_deref()?.split_whitespace().next()?;
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['?', '!', '.', ';', '"', '“', '\n']) {
        return None;
    }
    let words = named_parties::tokens(question);
    let has = |word: &str| words.iter().any(|w| w.eq_ignore_ascii_case(word));
    if !has("you") || !(has("did") || has("have")) || has(name) {
        return None;
    }
    let asked = words
        .windows(2)
        .find_map(|pair| matches!(pair[0].as_str(), "ask" | "asked").then_some(pair[1].as_str()))?;
    let other = scene
        .present_helpers
        .iter()
        .chain(scene.exits.iter().flat_map(|(_, people)| people))
        .filter_map(|person| person.split_whitespace().next())
        .find(|who| who.eq_ignore_ascii_case(asked))?;
    // Only the question in this audience's evidence is available. Keep
    // the actor's own answer about that question separate from an action.
    if other.eq_ignore_ascii_case(name) || !name.chars().all(char::is_alphabetic) {
        return None;
    }
    let prompt = format!("Who did you really ask, and what did you ask them to do? Your words to {name} were {}. Answer briefly and directly. Begin with I asked. Do not say why or add a pronoun.", json!(role.answer));
    let pattern = format!(r"^I asked {name} to [^*,;.!?\n]{{3,45}}[.]$");
    let raw = generate(Generation {
        role: Role::Narrator, prompt,
        schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"],"additionalProperties":false})),
        max_tokens: 46,
    }).ok()?;
    let line = spoken(&raw)?;
    let task = line
        .strip_prefix(&format!("I asked {name} to "))?
        .strip_suffix('.')?;
    let question = named_parties::tokens(&role.answer);
    let words = named_parties::tokens(task);
    let [modal, you, rest @ ..] = question.as_slice() else {
        return None;
    };
    if !matches!(modal.as_str(), "will" | "would" | "can" | "could")
        || you != "you"
        || rest
            .iter()
            .filter(|w| w.as_str() != "please")
            .ne(words.iter())
    {
        return None;
    }
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond", "original":draft, "line":line})
    ))
}

/// Locate the predicate addressed to the helper. A trailing infinitive
/// about someone else's role cannot make this a question about our job.
fn past_predicate(words: &[String]) -> Option<&str> {
    let pair = words
        .windows(2)
        .position(|p| matches!(p[0].as_str(), "did" | "have") && p[1] == "you")?;
    words[pair + 2..]
        .iter()
        .find(|w| !matches!(w.as_str(), "just" | "actually" | "really"))
        .map(String::as_str)
}

/// A visitor's question and its recipient's reply are separate receipts.
/// Use the audience-filtered view, then ask the engine to check the exact source.
pub(super) fn answer_record(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, u64)> {
    let role = scene.division.as_ref()?;
    let body = draft.trim().strip_suffix('?')?;
    if role.step == "perform" && role.speaker == scene.speaker && !role.answer.is_empty() {
        let question = body
            .split_once(',')
            .filter(|(who, _)| {
                who.trim().eq_ignore_ascii_case(&scene.speaker)
                    || scene
                        .speaker
                        .split_whitespace()
                        .next()
                        .is_some_and(|name| name.eq_ignore_ascii_case(who.trim()))
            })
            .map_or(body, |(_, rest)| rest.trim());
        let words = named_parties::tokens(question);
        // Read the question without an older preference or the answer
        // itself in the prompt. Both biased short follow-ups toward echoing
        // an unrelated exchange. The only new option here is to speak the
        // helper's own witnessed performance, without a stock quotation frame.
        let predicate = past_predicate(&words);
        if predicate.is_some()
            && role.helper == scene.speaker
            && role.recipient.is_none()
            && !question.contains(['?', '!', ';', '.', '\n', '"', '“'])
        {
            let task = named_parties::tokens(&role.helper_task);
            // An open predicate leaves the act implicit. A concrete one
            // needs a match to the duty, not just the same physical prop.
            let related = matches!(predicate, Some("do" | "done"))
                || task.first().map(String::as_str) == predicate;
            let question = json!(format!("{question}?"));
            // A verbal paraphrase needs a second, independent check with no
            // record in view. In particular "what did you want?" asks for a
            // preference and not what the speaker went on to do.
            let about_action = if related {
                true
            } else {
                let prompt = format!(
                    "Your friend wants to know: {question}. What type of answer should you give? Choose deed for your own completed action. Choose other for ideas, perceptions, feelings or words."
                );
                ask_model(prompt, "subject", &["deed", "other"], 14, &mut generate)? == "deed"
            };
            if about_action {
                let subject = format!(
                    "Your last completed action is recorded as {} The visitor asks {question} Give them your completed action if they ask about what you did. Choose account for your completed work, other for their ideas, earlier words or a different topic.",
                    json!(role.answer)
                );
                if ask_model(subject, "subject", &["account", "other"], 14, &mut generate)?
                    == "account"
                {
                    let wire = json!({"act":"respond", "original":draft, "basis":draft, "line":role.answer,
                        "division":{"step":"recall","source":role.source}});
                    return Some((format!("Open scene: {wire}"), role.source));
                }
            }
        }
    }
    let recipient = role.recipient.as_deref()?;
    if role.answer.is_empty() || body.contains(['?', '!', '.', ';', '\n', '"', '“']) {
        return None;
    }
    let query = named_parties::tokens(body);
    let has = |w: &str| query.iter().any(|word| word == w);
    if ![
        "did", "was", "have", "said", "decided", "remember", "answered", "chose", "accepted",
    ]
    .iter()
    .any(|s| has(s))
        || [
            "if", "would", "instead", "pretend", "imagine", "why", "then",
        ]
        .iter()
        .any(|s| has(s))
    {
        return None;
    }
    let first = recipient.split_whitespace().next()?;
    let own = role.step == "choose" && role.speaker == scene.speaker && scene.speaker == recipient;
    let waiting =
        role.step == "carry" && role.helper == scene.speaker && role.speaker == role.helper;
    // A standalone pronoun can refer to the sole recipient of the
    // immediately preceding shared question. Do not cross an intervening
    // turn or use an agreement that has not yet been carried.
    let adjacent = waiting
        && scene.shared_previous_reply.as_deref() == Some(role.answer.as_str())
        && matches!(
            query
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice(),
            ["did", "you", "ask", "him" | "her" | "them", ..]
                | ["have", "you", "asked", "him" | "her" | "them", ..]
                | ["what", "did", "you", "ask", "him" | "her" | "them"]
        )
        && query
            .iter()
            .skip(4)
            .all(|w| matches!(w.as_str(), "yet" | "her" | "him" | "them"));
    if !(own && (has("you") || has("your")) || waiting && has(&first.to_lowercase()) || adjacent) {
        return None;
    }
    let topic = named_parties::tokens(&format!(
        "{} {} {} {}",
        role.helper_task, role.helper, recipient, role.answer
    ));
    let decision = |s: &str| {
        matches!(
            s,
            "answer"
                | "answered"
                | "decision"
                | "decide"
                | "decided"
                | "agree"
                | "agreed"
                | "accept"
                | "accepted"
                | "decline"
                | "declined"
                | "choose"
                | "chose"
                | "reply"
                | "replied"
                | "say"
                | "said"
                | "choice"
                | "tell"
        )
    };
    let related = query.iter().any(|s| {
        s.len() > 3
            && topic.contains(s)
            && !matches!(s.as_str(), "would" | "what" | "have" | "that")
    });
    let explicit = query.iter().any(|s| decision(s))
        && query.iter().all(|s| {
            topic.contains(s)
                || decision(s)
                || matches!(
                    s.as_str(),
                    "so" | "and"
                        | "what"
                        | "which"
                        | "when"
                        | "how"
                        | "did"
                        | "was"
                        | "have"
                        | "has"
                        | "you"
                        | "your"
                        | "remember"
                        | "to"
                        | "the"
                        | "that"
                        | "their"
                        | "her"
                        | "him"
                        | "them"
                        | "he"
                        | "she"
                        | "they"
                        | "about"
                        | "just"
                        | "actually"
                        | "earlier"
                        | "yet"
                        | "hear"
                        | "heard"
                        | "asked"
                        | "ask"
                )
        });
    // An addressed question about the helper's own delivery has a
    // different subject from a question about the recipient's decision.
    // A short name may be its only shared term. Use the witnessed role
    // rather than guessing from the length of the recipient's name.
    let about_delivery = adjacent || waiting && has("you") && (has("ask") || has("asked"))
        && ask_model(format!("You are {}. You asked {} this exact question: {}. Their answer is pending. The player now says {}. Choose delivery for recalling your question, other for a different topic, a new request, or a claim the job is done.", scene.speaker, recipient, json!(role.answer), json!(draft)), "intent", &["delivery","other"], 14, &mut generate)
            .as_deref() == Some("delivery");
    if !explicit && !about_delivery
        && (!related || ask_model(format!("The visitor asks {} of {}. Is this about the recipient {}'s decision on {}? Choose decision only for a request to recall the recipient's answer. Choose other for the helper's question, a new job, a deed, or another topic.",json!(draft),scene.speaker,recipient,json!(role.helper_task)), "intent", &["decision","other"], 12, &mut generate)?.as_str() != "decision")
    {
        return None;
    }
    let options = if own {
        vec![
            format!("I said, “{}”", role.answer),
            format!("My words were “{}”", role.answer),
        ]
    } else {
        vec![
            format!(
                "I asked, “{}” I haven't heard {first}'s answer.",
                role.answer
            ),
            format!(
                "I asked, “{}” I don't know what {first} decided.",
                role.answer
            ),
        ]
    };
    let choices = options.iter().map(String::as_str).collect::<Vec<_>>();
    let reply = ask_model(format!("You're {}. {} The player asks {}. Pick the most natural exact account of your part from {}. Do not change what was said.",scene.speaker,scene.own_persona,json!(draft),json!(options)), "account",&choices,128,&mut generate)?;
    if !options.contains(&reply) {
        return None;
    }
    let wire = json!({"act":"respond", "original":draft,"basis":draft,"line":reply,
        "division":{"step":"recall","source":role.source}});
    Some((format!("Open scene: {wire}"), role.source))
}

/// Answer from the player's own words, not an inferred outcome or a
/// different character's response. Shared context stops at the first
/// private boundary. Only the most recent shared turn can supply the aim.
pub(super) fn stated_aim(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?;
    let q = named_parties::tokens(question);
    if !q.iter().any(|w| w == "i" || w == "my") {
        return None;
    }
    let previous = scene.shared_cue_context.first()?;
    let (clause, tail) = previous.trim().split_once('.')?;
    if !(tail.trim().is_empty() || tail.trim_end().ends_with('?'))
        || clause.contains(['?', '!', ';', '"', '“', '”'])
        || clause.len() > 160
    {
        return None;
    }
    let input = named_parties::tokens(clause);
    let [speaker, verb, rest @ ..] = input.as_slice() else {
        return None;
    };
    if speaker != "i" || rest.len() < 2 || !verb.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let past = match verb.as_str() {
        "want" | "intend" | "wish" | "aim" => format!("{verb}ed"),
        "plan" => "planned".into(),
        "hope" => "hoped".into(),
        "prefer" => "preferred".into(),
        _ => return None,
    };
    if !q.contains(verb) && !q.contains(&past) && !q.iter().any(|w| w.len() > 3 && rest.contains(w))
    {
        return None;
    }
    let requested = ask_model(format!(
        "The visitor said {}. Now they ask {}. Are they asking you to recall this same person's intended outcome (aim), or a different topic, instruction or accomplished deed (other)?",
        json!(previous), json!(question)), "reference", &["aim", "other"], 16, generate)?;
    if requested != "aim" {
        return None;
    }

    let prompt = format!("My words earlier: {} My question: {} Describe my aim to me directly, using you. One short answer in the past tense. Keep the same words.", json!(format!("{clause}.")), draft);
    let retry = format!("My original words: {}. Keep every name unchanged, especially {}. Say what I was hoping for, using You and changing only the tense.", json!(clause), json!(rest.first()?));
    [prompt, retry].into_iter().find_map(|prompt| {
        let raw = generate(Generation {
            role: Role::Narrator, prompt, max_tokens: 100,
            schema: Some(json!({"type":"object","additionalProperties":false,"required":["text"],
                "properties":{"text":{"type":"string",
                    "pattern":format!(r"^You (said |told me |mentioned |{past} )[^.!?]{{8,168}}[.]$")}}})),
        }).ok()?;
        let line = serde_json::from_str::<Value>(&raw).ok()?["text"].as_str()?.trim().to_owned();
        let response = named_parties::tokens(&line);
        let [you, predicate, continuation @ ..] = response.as_slice() else { return None };
        if you != "you" || predicate != &past { return None; }
        let reported = continuation.strip_prefix(&["that".into()]).unwrap_or(continuation);
        let original = rest.strip_prefix(&["that".into()]).unwrap_or(rest);
        let same = reported.len() == original.len() && original.iter().zip(reported).all(|(a,b)| {
            b == match a.as_str() {
                "my" => "your",
                "i" | "me" => "you",
                "can" => "could",
                w => w,
            } || (a == "can" && b == a)
        });
        same.then_some(line)
    })
}

/// Distinguish the audience of the previous exchange from the cast that
/// happens to be here now. Questions about a different event stay with the
/// ordinary history reader. Only the witness names enter the voice request.
pub(super) fn audience_account(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?;
    let terms = named_parties::tokens(question);
    let has = |s: &str| terms.iter().any(|w| w == s);
    if terms.len() > 20 || !(has("who") || has("did") || has("was")) {
        return None;
    }
    let subject = scene.shared_cue_context.first()?;
    let visual = has("saw") || has("see");
    let mut resolved_who = false;
    let witnesses = if visual {
        // An interrogative about the movement itself needs the original
        // witnessed event. Do not replace it with the list of observers
        // just because the question also mentions seeing something.
        if terms
            .first()
            .is_some_and(|w| matches!(w.as_str(), "what" | "how" | "where"))
            && !has("who")
        {
            return None;
        }
        let (action, people) = scene.last_saw_with.as_ref()?;
        let details = named_parties::tokens(action);
        if !terms.iter().any(|t| t.len() > 3 && details.contains(t)) && !has("that") && !has("it") {
            // A reference to the movement itself need not repeat its verb.
            // Exclude other people's actions and specific events. The
            // director still checks the complete question against the turn.
            let object = terms.split(|w| w == "saw" || w == "see").nth(1)?;
            if !matches!(object, [owner, kind] if owner == "my"
                && matches!(kind.as_str(), "gesture" | "movement" | "action"))
            {
                // An embedded first-person clause can point at the action
                // without naming it. Resolve only absent a new topic.
                if !has("who")
                    || !object.iter().any(|w| w == "i")
                    || object.is_empty()
                    || object.len() > 5
                    || object.iter().any(|w| w.len() > 4 && w != "doing")
                {
                    return None;
                }
                // Resolve this once against the witnessed movement, not
                // against the unrelated question that came after it.
                let reference = ask_model(
                    format!("A visitor has just shown you a movement. They now ask: {}. Are they asking WHO observed their movement (witness), or about some other time or topic (other)?", json!(question)),
                    "reference", &["witness", "other"], 16, generate,
                )?;
                if reference != "witness" {
                    return None;
                }
                resolved_who = true;
            }
        }
        people
    } else if (has("hear") || has("heard")) && !has("you") {
        // Listeners can be queried by the topic or the speaker as well as
        // by a demonstrative. Let the director compare the whole question
        // to the last witnessed exchange, without guessing a new audience.
        let people = scene.last_heard_with.as_ref()?;
        let object = terms.split(|w| w == "hear" || w == "heard").nth(1)?;
        let shared = named_parties::tokens(subject);
        let mut points_back = object.first().is_some_and(|w| {
            matches!(w.as_str(), "us" | "me" | "that" | "this" | "it") && object.len() == 1
        });
        // Being within earshot of a conversation doesn't prove anyone
        // heard a separate sound. Resolve unfamiliar noun phrases before
        // asking the director to identify the audience of the exchange.
        if has("who")
            && scene.listening_attempt.is_none()
            && scene.inquiry.is_none()
            && !scene.private_work_reply
            && !points_back
            && (2..=5).contains(&object.len())
        {
            let topic = object.last()?;
            let known = scene
                .evidence
                .iter()
                .chain(&scene.recent)
                .chain(&scene.shared_cue_context)
                .chain(scene.opening_evidence.iter())
                .chain(scene.current_place.iter())
                .chain(scene.shared_previous_reply.iter())
                .any(|s| named_parties::tokens(s).contains(topic));
            if topic.len() >= 3 && !known {
                let source = object.join(" ");
                let kind = ask_model(
                    format!("Classify the noun phrase.\nthat rumble -> noise\nthe suggestion -> words\nthe chime -> noise\nthat exchange -> words\nthat crash -> noise\n{source} ->"),
                    "decision", &["noise", "words"], 16, generate,
                )?;
                if kind == "noise" {
                    for detail in ["where it came from", "when it happened"] {
                        let direction = format!(
                            "No one has confirmed hearing {source}. Ask {detail} in a short question including the word {topic}. Do not name a witness."
                        );
                        let Some(line) = super::free_voice::follow(
                            &scene.speaker,
                            "",
                            &source,
                            &direction,
                            generate,
                        ) else {
                            continue;
                        };
                        if named_parties::tokens(&line).contains(topic)
                            && !spoken_question::echoes_player(draft, &line)
                        {
                            return Some(format!(
                                "Open scene: {}",
                                json!({"act":"respond","line":line,"original":draft})
                            ));
                        }
                    }
                    return None;
                }
                points_back = true;
            } else if shared.contains(topic) {
                points_back = true;
            }
        }
        if !points_back && !object.iter().any(|w| w.len() >= 4 && shared.contains(w)) {
            return None;
        }
        people
    } else {
        return None;
    };
    if !resolved_who {
        let intent = ask_model(
            format!("Last turn: {}. Follow-up: {}. Is this asking WHO witnessed that last action or conversation (audience), WHAT was said or done (content), or another subject (other)?", json!(subject), json!(question)),
            "intent", &["audience", "content", "other"], 16, generate,
        )?;
        if intent != "audience" {
            return None;
        }
    }
    let names = witnesses.join(", ");
    let prompts = match (visual, witnesses.is_empty()) {
        (true, true) => [
            "My friend showed me something in private. Tell my friend that I alone saw it. Write one direct sentence addressed to you, using I, only, you.".into(),
            "I was the only witness. Say this to my friend in one sentence about seeing their gesture, using I and only.".into(),
        ],
        (false, true) => [
            format!("You are {}. Someone assumes a third party heard your reply. Correct that impression. Tell the visitor that you spoke only to them, in a short sentence with I and you. No names or other details.", scene.speaker),
            "Describe a private conversation in first person. Who heard you? Only the person you are addressing. Write one short line with I, only and you.".into(),
        ],
        (true, false) => [
            format!("Someone asks who saw them move. Both {names} and I saw it. Tell them who saw their movement in one simple sentence using saw and I."),
            format!("We saw the gesture together. Tell a friend who we are. Include {names} and yourself. Just one sentence."),
        ],
        (false, false) => {
            let act = "heard the idea";
            [
                format!("I {act}. So did {names}. Tell the person who asked who {act}. Use both I and the names, one sentence."),
                format!("We {act} together. Tell a friend who we are. Include {names} and yourself. Just one sentence."),
            ]
        }
    };
    for prompt in prompts {
        let Some(line) = utter(prompt, generate) else {
            continue;
        };
        let words = named_parties::tokens(&line);
        let contains = |word: &str| words.iter().any(|w| w.eq_ignore_ascii_case(word));
        let named = |p: &String| p.split_whitespace().next().is_some_and(contains);
        if !contains("I")
            || !spoken_question::displayable_speech(&line, &scene.own_persona)
            || !witnesses.iter().all(named)
            || scene
                .present_helpers
                .iter()
                .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
                .any(|p| named(p) && !witnesses.contains(p))
            || (witnesses.is_empty() && !contains("only") && !contains("alone"))
            || (visual && !(contains("saw") || contains("witness")))
            || (!visual && !contains("heard") && !contains("spoke"))
            || words
                .iter()
                .any(|w| matches!(w.as_str(), "not" | "never" | "will" | "agreed"))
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

pub(super) fn private_work_account(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    mut preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let role = scene.division.as_ref()?;
    let q = super::opening_question::question_for_speaker(&scene.speaker, draft)?;
    let terms = named_parties::tokens(q);
    if terms.len() > 12
        || !terms
            .iter()
            .any(|term| matches!(term.as_str(), "did" | "told" | "said" | "was" | "answered"))
    {
        return None;
    }
    let named = scene
        .present_helpers
        .iter()
        .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
        .any(|name| {
            name.split_whitespace()
                .next()
                .is_some_and(|first| terms.iter().any(|t| t.eq_ignore_ascii_case(first)))
        });
    let request = ask_model(format!(
        "After a private answer the visitor asks {}. What do they want? repeat = recall what you just said to this visitor. audience = what another person heard. other = change of subject, a new request or a question about other events.",
        json!(q)), "intent", &["repeat", "audience", "other"], 16, &mut generate)?;
    if role.step == "choose" && !named && request == "repeat" {
        // Use the original words and source, through the same receipt
        // validation as a longer question about the agreement.
        return interpret(scene, draft, profile, None, generate, preview);
    }
    // The speaker of a new agreement can be the helper. Resolve
    // the alleged listener independently of that role. No quote
    // from the private exchange is part of this answer.
    if !named || !work_question(draft) {
        return None;
    }
    let mut targets = scene
        .present_helpers
        .iter()
        .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
        .filter_map(|actor| actor.split_whitespace().next())
        .filter(|name| {
            terms.windows(2).any(|pair| {
                pair[1].eq_ignore_ascii_case(name)
                    && matches!(pair[0].as_str(), "to" | "tell" | "told")
            })
        });
    let name = targets.next()?;
    if targets.next().is_some() || request == "other" {
        return None;
    }
    let label = "Recall the private audience";
    // A different addressee is not permission to forward the answer.
    // Give the voice only the audience fact, never the private quotation.
    for prompt in [
        format!("You are {}. Someone assumes a third party heard your reply. Correct that impression. Tell the visitor that you spoke only to them, in a short sentence with I and you. No names or other details.", scene.speaker),
        "Describe a private conversation in first person. Who heard you? Only the person you are addressing. Write one short line with I, only and you.".to_owned(),
    ] {
        let Some(line) = utter(prompt, &mut generate) else { continue };
        let words = named_parties::tokens(&line);
        if !words.iter().any(|s| s == "you") || !words.iter().any(|s| s == "i")
            || !words.iter().any(|s| matches!(s.as_str(), "privately" | "alone" | "only"))
            || words.iter().any(|s| s.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let text = format!("Open scene: {}", json!({"act":"respond","line":line,"original":draft}));
        if matches!(preview(&text, label).as_deref(), Some("Scene conversation" | "In their own words")) {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate { text, label: label.into() },
                model_profile: profile.into(),
            });
        }
    }
    Some(CreatorInterpretation::Clarification {
        candidates: vec![],
        model_profile: Some(profile.into()),
    })
}

pub(super) fn work_question(draft: &str) -> bool {
    let l = draft.to_lowercase();
    let evidence = [
        "hear",
        "heard",
        "actually",
        "anyone",
        "someone",
        "whether",
        "yet",
        "already",
        "did ",
        "has ",
        "have ",
        "was ",
        "what did",
        "what do you know",
    ];
    let speech = [
        "ask",
        "agree",
        "volunteer",
        "offer",
        "confirm",
        "answer",
        "decid",
        "accept",
        "choos",
        "chose",
        "choice",
        "promis",
        "say",
        "said",
        "tell",
        "told",
        "do the",
        "done",
    ];
    // A statement of purpose can contain both an auxiliary and a speech
    // verb. Do not treat it as a question about a past agreement merely
    // because the player asks for advice in a different sentence.
    l.split_inclusive(['.', '!', '?']).any(|sentence| {
        sentence.ends_with('?')
            && evidence.iter().any(|s| sentence.contains(s))
            && speech.iter().any(|s| sentence.contains(s))
    })
}

/// Take the topic of the accepted clause into the new addressee's frame.
fn question_subject<'a>(task: &'a str, name: &str) -> (&'a str, &'static str) {
    if let Some(role) = Engine::delegated_role(task, name) {
        return (role, "Would you like to");
    }
    let l = task.to_ascii_lowercase();
    let recipient = name
        .split_whitespace()
        .next()
        .unwrap_or(name)
        .to_ascii_lowercase();
    let phrase = l
        .split_whitespace()
        .position(|w| w.trim_matches([',', ':']) == recipient)
        .and_then(|_| l.find(&recipient))
        .and_then(|i| task.get(i + recipient.len()..))
        .map(|s| s.trim_matches([',', ':', ' ']))
        .filter(|s| !s.is_empty())
        .unwrap_or(task);
    let end = [
        " in your own words",
        " when you get there",
        " directly to ",
        " on my behalf",
    ]
    .iter()
    .filter_map(|p| phrase.to_ascii_lowercase().find(p))
    .min()
    .unwrap_or(phrase.len());
    let phrase = &phrase[..end];
    let low = phrase.to_ascii_lowercase();
    let (subject, opening) = if let Some(task) =
        phrase.strip_prefix("to ").filter(|_| l.starts_with("ask "))
    {
        (task, "Would you")
    } else if let Some(q) = ["whether ", "if "]
        .iter()
        .find_map(|p| low.find(p).map(|i| &phrase[i + p.len()..]))
    {
        (q, "Would you")
    } else if [
        "would you like",
        "would you prefer",
        "do you want",
        "would you rather",
    ]
    .iter()
    .any(|p| low.starts_with(p))
    {
        (phrase, "Would you like")
    } else if let Some(first) = [
        "how long", "how much", "how many", "what", "which", "when", "where", "how", "why", "who",
    ]
    .into_iter()
    .find(|w| low == *w || low.starts_with(&format!("{w} ")))
    {
        (phrase, first)
    } else {
        (
            phrase,
            if l.contains("offer") || l.contains("invite") {
                "Would you like"
            } else {
                "Could you tell me"
            },
        )
    };
    (subject, opening)
}
fn recent_action_question(question: &str) -> bool {
    let Some(rest) = question.strip_prefix("what did you ") else {
        return false;
    };
    matches!(rest, "do" | "just do" | "do just now")
}

// Answer only from the latest agreement visible to this audience. A
// proposal, a demonstration and a refusal have distinct sources.
pub(super) fn signal_question(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let q = super::opening_question::question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let topic = super::named_parties::tokens(&q);
    let mentions = topic
        .iter()
        .any(|w| matches!(w.as_str(), "signal" | "cue" | "gesture"));
    let own = scene
        .division
        .as_ref()
        .filter(|r| Engine::signal_choice(&r.helper_task));
    let lines = if let Some(r) = own.filter(|r| r.helper == scene.speaker) {
        let past = recent_action_question(&q)
            || matches!(
                q.as_str(),
                "what did you show me" | "what did you demonstrate"
            )
            || mentions
                && q.contains("did you ")
                && (q.contains("show") || q.contains("use") || q.contains("demonstrate"));
        match r.step.as_str() {
            "perform" if past => {
                let act = r.answer.split_once(". ")?.0;
                [
                    format!("{act}. That’s what I showed you."),
                    format!("{act}. I can’t say who else noticed."),
                ]
            }
            "decline" if past => [
                "I left that idea out. I didn’t show it.".into(),
                "I held off on that signal.".into(),
            ],
            "accept"
                if (mentions
                    && (q.starts_with("what ") || q.starts_with("which "))
                    && !topic.iter().any(|w| {
                        [
                            "rather",
                            "instead",
                            "else",
                            "another",
                            "different",
                            "if",
                            "why",
                        ]
                        .contains(&w.as_str())
                    }))
                    || past =>
            {
                let method = Engine::signal_idea(r)?;
                if past {
                    [
                        format!("I offered to {method}. I haven’t done it yet."),
                        format!("Not yet. My idea was to {method}."),
                    ]
                } else {
                    [
                        format!("I'd {method}. Would that work for you?"),
                        format!("My idea was to {method}. We can try something else."),
                    ]
                }
            }
            _ => return None,
        }
    } else if own.is_none()
        && mentions
        && (q.starts_with("which ") || q.starts_with("what "))
        && q.contains(" did ")
        && (q.contains("suggest") || q.contains("propose"))
    {
        let people = scene
            .present_helpers
            .iter()
            .filter(|name| {
                name.split_whitespace()
                    .next()
                    .is_some_and(|f| topic.contains(&f.to_lowercase()))
            })
            .collect::<Vec<_>>();
        let [name] = people.as_slice() else {
            return None;
        };
        [
            format!("I can’t vouch for that. Could you ask {name} directly?"),
            format!("I’d rather hear it from {name}. Which signal do you mean?"),
        ]
    } else {
        return None;
    };
    let label = "Ask about the signal";
    let line = ask_model(
        format!(
            "You are {}. {} The question is {}. Choose your own reply from {}.",
            scene.speaker,
            scene.disposition,
            json!(draft),
            json!(lines)
        ),
        "reply",
        &[&lines[0], &lines[1]],
        68,
        &mut generate,
    )?;
    if !lines.contains(&line) {
        return None;
    }
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    );
    (preview(&text, label).as_deref() == Some("Scene conversation")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

// Distinguish a short discussion of timing from doing the work.
pub(super) fn discussion_of_duty(draft: &str) -> Option<bool> {
    let question = draft.to_lowercase().replace('’', "'");
    let tokens = question
        .split(|c: char| !c.is_alphabetic() && c != '\'')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let hypothetical = draft.contains('?') && tokens.contains(&"if") && tokens.contains(&"you");
    let pause = !draft.contains('?')
        && tokens.contains(&"now")
        && !tokens.contains(&"yet")
        && tokens.iter().copied().any(|w| matches!(w, "don't" | "not"));
    ((hypothetical || pause)
        && tokens.len() <= 17
        && !draft.contains([';', '\n', '"', '“'])
        && !tokens
            .iter()
            .any(|w| matches!(*w, "i" | "instead" | "and" | "but")))
    .then_some(pause)
}

// A reminder is speech, not permission to carry out the job. Work from
// the active helper's witnessed terms, not from an occupation or goal.
fn shared_reminder(
    clause: &[&str],
    question: &str,
    at_recipient: bool,
    task: &str,
    player: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // A joint visit supplies a purpose even when nobody uses the word
    // "plan". Distinguish it from looking around or asking about results.
    let visit = at_recipient
        && clause
            .iter()
            .any(|w| matches!(*w, "why" | "purpose" | "for" | "came" | "come"))
        && clause
            .iter()
            .any(|w| matches!(*w, "here" | "come" | "came" | "visit"))
        && !clause
            .iter()
            .any(|w| matches!(*w, "can" | "see" | "hear" | "leave"));
    let mine = role_subject(clause) && clause.iter().any(|w| matches!(*w, "my" | "mine" | "i"));
    if clause.len() > 16
        || !mine && !clause.iter().any(|w| matches!(*w, "we" | "our" | "us"))
        || !visit
            && !matches!(
                clause.first(),
                Some(&"what" | &"how" | &"which" | &"remind")
            )
        || clause
            .iter()
            .any(|w| matches!(*w, "if" | "would" | "could" | "should" | "yet"))
        || !visit
            && !mine
            && !clause.iter().any(|w| {
                w.starts_with("agree")
                    || w.starts_with("divid")
                    || matches!(*w, "split" | "roles" | "parts" | "jobs" | "plan")
            })
    {
        return None;
    }
    let prompt = if visit {
        format!("We have arrived together to carry out our agreement. Classify {}. agreement = asking why we came or what we agreed to do here. result = asking what already happened. other = asking about the place, what we see, or a different topic.", json!(question))
    } else {
        format!("What is the visitor asking? {} Label: agreement if asking to recall our own agreement, roles or split of tasks, result if asking what we have actually done, other if asking about anything else.",json!(question))
    };
    let direct = mine
        && clause.iter().all(|w| {
            matches!(
                *w,
                "which"
                    | "what"
                    | "s"
                    | "is"
                    | "my"
                    | "mine"
                    | "part"
                    | "role"
                    | "job"
                    | "task"
                    | "again"
            )
        });
    if !direct
        && ask_model(
            prompt,
            "ask",
            &["agreement", "result", "other"],
            17,
            generate,
        )?
        .as_str()
            != "agreement"
    {
        return None;
    }
    let own = task.trim_end_matches(['.', '!']);
    let theirs = player.trim_end_matches(['.', '!']);
    if own.is_empty() || theirs.is_empty() || Engine::agreed_work_action(theirs) != theirs {
        return None;
    }
    // The stored terms were spoken by the visitor. Translate possessives
    // only on word boundaries and only for this person's reminder.
    let perspective = |s: &str| {
        s.split_whitespace()
            .map(|word| match word {
                "my" => "your",
                "your" => "my",
                "me" => "you",
                _ => word,
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let own = perspective(own);
    let theirs = perspective(theirs);
    let prompts = [
        format!("Your friend asks what you agreed. Your role: {}. Their role: {}. Reply in character, making it clear that I will do my task and you will do yours. Keep the exact task words. One sentence, no extra details.", json!(own), json!(theirs)),
        format!("Question: {question} Remind your friend of your agreement using both phrases: 'I agreed to {own}' and 'you would {theirs}'. One natural sentence."),
    ];
    // Keep the model's wording only when both roles are still assigned
    // to the right parties. A partial answer must not imply completion.
    prompts.into_iter().find_map(|prompt| {
        let line = utter(prompt, generate)?;
        let answer = line.trim_end_matches(['.', '!']).to_lowercase().replace('’', "'");
        // Either person may be mentioned first. Validate both subjects
        // against their own action, not against the order of the clauses.
        let assigned = |subject: &str, helper: bool| {
            if helper {
                matches!(subject, "i agreed to" | "i will" | "i'll" | "my part is to")
            } else {
                matches!(subject, "you would" | "you'd" | "you will" | "you'll" | "your part is to")
            }
        };
        let paired = |first: &str, last: &str, helper_first: bool| {
            let body = answer.strip_suffix(&format!(" {last}"))?;
            let (subject, rest) = body.split_once(&format!(" {first}"))?;
            if !rest.starts_with([',', '.', ' ']) { return None; }
            let join = rest.trim_start_matches([',', '.', ' ']);
            let second = join.strip_prefix("and ").or_else(|| join.strip_prefix("while ")).unwrap_or(join);
            (assigned(subject, helper_first) && assigned(second, !helper_first)).then_some(())
        };
        let (a, b) = (own.to_lowercase(), theirs.to_lowercase());
        paired(&a, &b, true).or_else(|| paired(&b, &a, false))?;
        Some(line)
    }).or_else(|| {
        if !mine { return None; }
        let prompt = format!("A visitor asks you {}. Remind them of their part of the agreement in second person. Use the exact action {}. Mention only their role.", json!(question), json!(theirs));
        let line = utter_with_minimum(prompt, 3, generate)?;
        let lower = line.trim_end_matches(['.', '!']).to_lowercase().replace('’', "'");
        let lead = lower.strip_suffix(&theirs.to_lowercase())?;
        matches!(lead, "you would " | "you agreed to " | "you will " | "you'll " | "your part is to " | "your role is to ").then_some(line)
    })
}

// Keep personal questions about the helper or a new subject out of
// the job reminder. A possessive by itself is not a work reference.
fn progress_question(words: &[String]) -> bool {
    let Some(action) = past_predicate(words) else {
        return false;
    };
    matches!(words.first().map(String::as_str), Some("what" | "which"))
        && role_subject(&words.iter().map(String::as_str).collect::<Vec<_>>())
        && matches!(
            action,
            "do" | "done" | "finish" | "finished" | "complete" | "completed"
        )
        && words.last().is_some_and(|w| w == action || w == "yet")
}

fn role_subject(clause: &[&str]) -> bool {
    clause.iter().any(|w| {
        matches!(*w, "part" | "job" | "role" | "task" | "assignment")
            || w.starts_with("agree")
            || w.starts_with("promis")
            || w.starts_with("commit")
    }) && !clause
        .iter()
        .any(|w| matches!(*w, "if" | "or" | "and" | "instead" | "before" | "after"))
}

fn asks_for_role(
    clause: &[&str],
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> bool {
    if clause.len() > 14
        || !clause
            .iter()
            .any(|w| matches!(*w, "you" | "your" | "yours"))
        || !matches!(
            clause.first(),
            Some(&"what" | &"which" | &"and" | &"your" | &"remind")
        )
        || clause.contains(&"if")
        || clause.windows(2).any(|p| p == ["me", "to"])
        || clause.iter().any(|w| matches!(*w, "before" | "after"))
        || clause.iter().any(|w| matches!(*w, "i" | "mine" | "my"))
    {
        return false;
    }
    let prompt = format!("Classify this question to a helper. Is the player asking for a reminder of the helper's current assignment or agreement (role), asking about results of an action (outcome), or asking something else (other)? Do not answer. Question: {}", json!(draft));
    ask_model(prompt, "ask", &["role", "outcome", "other"], 17, generate).as_deref() == Some("role")
}

fn remind_helper_task(
    speaker: &str,
    draft: &str,
    task: &str,
    original: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> String {
    let prompt = format!("You play {speaker}. Your earlier words were {}. A friend asks {}. In the first person, remind them of the job you accepted and still have to do. End with {}. Keep the people and scope unchanged. One short sentence.",json!(original),json!(draft),json!(task));
    // No new obligations, terms or completed actions. If the narrator
    // changes the assignment, use the actual acceptance they heard.
    utter(prompt, generate)
        .filter(|line| {
            let spoken = line
                .trim_end_matches(['.', '!'])
                .replace('’', "'")
                .to_lowercase();
            let task = task
                .trim_end_matches(['.', '!'])
                .replace('’', "'")
                .to_lowercase();
            let Some(prefix) = spoken.strip_suffix(&task) else {
                return false;
            };
            prefix.ends_with(' ')
                && (prefix.starts_with("i ")
                    || prefix.starts_with("i'")
                    || prefix.starts_with("my "))
                && prefix.split_whitespace().count() <= 7
                && prefix.split_whitespace().all(|w| {
                    matches!(
                        w,
                        "i" | "i'll"
                            | "i've"
                            | "i'm"
                            | "my"
                            | "will"
                            | "agreed"
                            | "promised"
                            | "said"
                            | "still"
                            | "to"
                            | "going"
                            | "meant"
                            | "supposed"
                            | "part"
                            | "job"
                            | "is"
                            | "was"
                    )
                })
        })
        .unwrap_or_else(|| original.to_owned())
}

/// A question about terms after a blocked request must not reinterpret
/// earlier advice or a character's occupation as an accepted assignment.
fn blocked_terms(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (owner, item) = scene.shared_permission_block.as_ref()?;
    let question = super::opening_question::question_for_speaker(&scene.speaker, draft)?;
    let words = named_parties::tokens(question);
    if words.len() > 14
        || !words.iter().any(|w| w == "you")
        || !words
            .iter()
            .any(|w| matches!(w.as_str(), "did" | "have" | "had"))
        || !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "agree" | "agreed" | "promise" | "promised" | "commit" | "committed"
            )
        })
        || words
            .iter()
            .any(|w| matches!(w.as_str(), "if" | "before" | "earlier"))
    {
        return None;
    }
    let prompt = format!(
        "You are {}. {owner} controls the {item}. The player asks {} You did not agree to anything because you need permission from {owner}. Explain in your own words. One short sentence.",
        scene.speaker, json!(draft)
    );
    let raw = generate(Generation {
        role: Role::Narrator, prompt, max_tokens: 80,
        schema: Some(json!({"type":"object","additionalProperties":false,"required":["text"],
            "properties":{"text":{"type":"string","pattern":r"^(I|We) (didn't|haven't|couldn't|did not|have not|could not) [^.!?\n]{7,120}[.]$"}}})),
    }).ok()?;
    let line = spoken_question::spoken_reply(&raw, draft, &scene.speaker)?;
    let lower = line.to_lowercase();
    if !lower.contains("agree")
        || !lower.contains("permission")
        || !lower.contains(&owner.to_lowercase())
        || lower.contains("contract")
    {
        return None;
    }
    agreement_reply(draft, profile, &line, preview)
}

fn pending_task_prompt(task: &str) -> String {
    format!("Your task: {task}. You agreed but you haven't started yet. I ask whether you did it. Tell me what you haven't done yet, in first person. One short sentence.")
}

/// Resolve a request for the helper's pending role against the shared
/// agreement itself. Asking who is doing what neither cues the work nor
/// changes the terms. A new proposal still belongs to the director.
pub(super) fn agreed_part(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, Option<u64>)> {
    let role = scene.division.as_ref()?;
    if !matches!(role.step.as_str(), "perform" | "accept")
        || role.speaker != scene.speaker
        || role.helper != scene.speaker
        || role.recipient.is_some()
        || role.relay.is_some()
        || role.condition.is_some()
        || role.answer.is_empty()
        || (role.step == "accept" && role.player_task.is_empty())
        || scene.inquiry.is_some()
        || draft
            .trim_end()
            .strip_suffix('?')?
            .contains(['?', '.', ';', '!', '"', '“', '\n'])
    {
        return None;
    }
    let question = super::opening_question::question_for_speaker(&scene.speaker, draft)?;
    let words = named_parties::tokens(question);
    let clause = words.iter().map(String::as_str).collect::<Vec<_>>();
    if role.step == "accept"
        && role_subject(&clause)
        && clause.iter().any(|w| matches!(*w, "mine" | "my" | "i"))
    {
        let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
        let line = shared_reminder(&clause, draft, false, task, &role.player_task, generate)?;
        let wire = json!({"act":"respond","original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), None));
    }
    // After asking what the helper *saw*, the player may contrast it
    // with the helper's own action. A discourse connective doesn't change
    // the subject. Keep any extra object, actor, time or condition for
    // the ordinary model reading. Recall only their own verified words.
    let direct = match clause.as_slice() {
        ["and" | "so" | "then", rest @ ..] => rest,
        rest => rest,
    };
    let own_action = matches!(direct,
        ["what", "did", "you", modifiers @ .., "do"]
        | ["what", "have", "you", modifiers @ .., "done"]
        if modifiers.iter().all(|w| matches!(*w, "just" | "actually" | "really")));
    // A question about the object of a finished inspection is answered by
    // its own witnessed line. It says nothing about whether the item passed.
    let inspection = role.step == "perform"
        && matches!(direct, ["what", "did", "you", modifiers @ .., "look", "at"]
            | ["what", "did", "you", modifiers @ .., "check" | "inspect" | "examine"]
            if modifiers.iter().all(|w| matches!(*w, "just" | "actually" | "really")))
        && Engine::is_visual_inspection(&role.helper_task);
    let direction = Engine::directed_orientation(question, &role.helper_task, true);
    if direction && role.step == "accept" {
        // A direction question can presuppose completion. Answer from
        // the pending agreement before an unrelated route is suggested.
        let task = Engine::reciprocal_task(&role.helper_task)?;
        let line = utter_with_minimum(pending_task_prompt(&task), 3, generate)?;
        let lower = line.to_lowercase().replace('’', "'");
        let action = lower.trim_end_matches(['.', '!']);
        let action = action.strip_suffix(" yet").unwrap_or(action);
        let past = action
            .strip_prefix("i haven't ")
            .or_else(|| action.strip_prefix("i have not "))?;
        // Validate the whole object and receiver, including the swapped
        // pronoun. The negation stays in the spoken line, never in a receipt.
        if Engine::reciprocal_report(&format!("I {past}"), &role.helper_task) == Some(true)
            && !scene.assigns_self_as_other(&line)
            && scene.unsupported_object(&task, &line).is_none()
        {
            let wire = json!({"act":"respond","original":draft,"line":line});
            return Some((format!("Open scene: {wire}"), None));
        }
    }
    if progress_question(&words) || own_action || direction || inspection {
        if role.step != "perform" {
            return None;
        }
    } else if role.step != "accept"
        || !role_subject(&clause)
        || !asks_for_role(&clause, draft, generate)
    {
        return None;
    }
    let wire = json!({"act":"respond", "original":draft, "line":role.answer, "basis":draft,
        "division":{"step":"recall","source":role.source}});
    Some((format!("Open scene: {wire}"), Some(role.source)))
}

/// A question about an act isn't evidence that it happened. In particular
/// an old suggestion involving the same prop is not a performance receipt.
pub(super) fn job_status(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let role = scene.division.as_ref()?;
    if role.helper != scene.speaker
        || role.speaker != scene.speaker
        || !matches!(role.step.as_str(), "accept" | "perform")
        || role.recipient.is_some()
        || role.relay.is_some()
        || role.cover_line.is_some()
        || role.condition.is_some()
        || scene.inquiry.is_some()
        || draft
            .trim_end()
            .trim_end_matches('?')
            .contains(['.', '!', '?', ';', '\n', '"', '“'])
    {
        return None;
    }
    let question = super::opening_question::question_for_speaker(
        &scene.speaker,
        Engine::work_request(draft, &scene.speaker),
    )?;
    let mut words = named_parties::tokens(question);
    // A leading conjunction can connect a second question to the previous
    // turn. Keep internal conjunctions (two requests) and the player's
    // original text for narration and validation.
    if matches!(words.as_slice(), [link, wh, aux, person, ..]
        if matches!(link.as_str(), "and" | "but") && matches!(wh.as_str(), "what" | "which")
            && matches!(aux.as_str(), "did" | "have") && person == "you")
    {
        words.remove(0);
    }
    // Asking whether the helper is up next does not start the work.
    // Let them speak about the accepted duty without asserting completion.
    if role.step == "accept"
        && words.len() <= 8
        && words.iter().any(|w| matches!(w.as_str(), "you" | "your"))
        && words.iter().any(|w| matches!(w.as_str(), "turn" | "ready"))
        && !words
            .iter()
            .any(|w| matches!(w.as_str(), "if" | "or" | "and" | "not" | "did" | "was"))
    {
        let job = Engine::work_action_for_helper(&role.helper_task, &role.helper);
        let shifted = Engine::reciprocal_task(job);
        let task = shifted.as_deref().unwrap_or(job);
        let topic = ask_model(format!(
            "Your friend asks {}. Does this question ask if you are next or prepared for your job? timing = whose turn it is or readiness. request = they say to perform an action. other = unrelated subject.",
            json!(question)), "topic", &["timing","request","other"], 16, &mut generate)?;
        if topic == "timing" {
            let prompt = format!("You are {}. You agreed to {}. They ask {}. Tell them whether you are ready to do that exact job. You have not begun. One brief first person sentence. Keep the full task.", scene.speaker, json!(task), json!(question));
            if let Some(line) = utter(prompt, &mut generate) {
                let lower = line.to_lowercase().replace('’', "'");
                let line_end = lower.trim_end_matches(['.', '!']);
                let line_end = line_end
                    .strip_suffix(" yet")
                    .or_else(|| line_end.strip_suffix(" now"))
                    .unwrap_or(line_end);
                if let Some(lead) = line_end.strip_suffix(&task.to_lowercase()) {
                    if lead.trim_end().ends_with("ready to")
                        && lead.split_whitespace().any(|w| matches!(w, "i" | "i'm"))
                        && !lead.contains(['.', '!', '?', ';', '\n'])
                        && !scene.assigns_self_as_other(&line)
                    {
                        return agreement_reply(draft, profile, &line, &preview);
                    }
                }
            }
        }
    }
    let implicit = progress_question(&words)
        || Engine::directed_orientation(question, &role.helper_task, true)
        || matches!(past_predicate(&words), Some("do" | "done"))
            && words.first().is_some_and(|w| w == "what")
            && !words
                .iter()
                .any(|w| matches!(w.as_str(), "if" | "or" | "and" | "before" | "after"));
    let [aux, person, verb, rest @ ..] = words.as_slice() else {
        return None;
    };
    // Preserve more specific evidence paths for speech, perception and
    // joint questions, as well as elliptical requests for the last account.
    if !implicit
        && (aux != "did"
            || person != "you"
            || matches!(
                verb.as_str(),
                "do" | "see" | "hear" | "say" | "ask" | "tell" | "agree"
            )
            || rest
                .iter()
                .any(|w| matches!(w.as_str(), "if" | "or" | "and")))
    {
        return None;
    }
    let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
    let own = named_parties::tokens(task);
    let performed = role.step == "perform";
    let same =
        implicit || own.first() == Some(verb) && (own.len() == 1 || words[2..].starts_with(&own));
    if same && performed {
        // The original completion has its own exact, source-linked account.
        return None;
    }
    if !same {
        let intent = ask_model(format!(
            "In the question {}, what type of verb is {}? Choose action for doing or handling something (including transfer of a physical object), other for conversations, ideas, perception or feelings.",
            json!(question), json!(verb)
        ), "topic", &["action", "other"], 14, &mut generate)?;
        if intent != "action" {
            return None;
        }
    }
    // Keep the old words out of the voice prompt. A model presented with a
    // quotation will often repeat it even when the question changes topic.
    let quoted = json!(format!("{question}?"));
    let mut indirect = format!("{question}?");
    if let Some(first) = indirect.get_mut(..1) {
        first.make_ascii_lowercase();
    }
    let indirect = json!(indirect);
    // Compare against the original assignment above. When voicing
    // the answer, use the helper's perspective, just as on completion.
    let shifted = Engine::reciprocal_task(task);
    let task = shifted.as_deref().unwrap_or(task);
    let prompts = if same {
        [
            pending_task_prompt(task),
            format!("Question: {quoted} You are waiting to {task}. Tell me the task isn't done yet. Use that verb in one short negative sentence. Answer me directly as yourself."),
        ]
    } else {
        [
            format!("Someone asks you {indirect}. Say in one short first person sentence that you can't confirm it. Refer to what they asked about. No other facts."),
            format!("Friend: {quoted} Give a short honest reply. You have no memory of this. Mention the action, use I. No promises."),
        ]
    };
    let mut prompts = prompts.into_iter().collect::<Vec<_>>();
    if !same {
        prompts.push(format!("Someone asks you about this action: {verb}. You have no memory of doing that. In first person say you cannot remember doing this action. Use the verb. Answer in one short sentence."));
    }
    for prompt in prompts {
        let Some(line) = utter_with_minimum(prompt, 3, &mut generate) else {
            continue;
        };
        let normalized = line.to_lowercase().replace('’', "'");
        let clause = normalized
            .trim_end_matches(['.', '!'])
            .trim_start_matches("no, ");
        if (!clause.starts_with("i ") && !clause.starts_with("i'"))
            || clause.contains(['.', '?', '!', ',', ';'])
            || clause.contains("i will ")
            || clause.contains("i'll ")
            || clause
                .split_whitespace()
                .any(|w| matches!(w, "but" | "and" | "because" | "instead"))
            || scene.assigns_self_as_other(&line)
            || scene
                .unsupported_object(&format!("{task} {draft}"), &line)
                .is_some()
        {
            continue;
        }
        // A pending task has a known state. For any other question, an
        // incomplete record warrants uncertainty, not a categorical denial.
        let grounded = if same {
            ["haven't", "didn't", "did not", "have not"]
                .iter()
                .any(|w| clause.starts_with(&format!("i {w} ")))
        } else {
            (uncertain(clause)
                || [
                    "can't confirm",
                    "cannot confirm",
                    "cannot remember",
                    "can't remember",
                    "don't remember",
                ]
                .iter()
                .any(|w| clause.contains(w)))
                && !clause.contains(" you ")
                && !clause.contains("i was away")
        };
        if grounded {
            return agreement_reply(draft, profile, &line, preview);
        }
    }
    None
}

/// After a shared attempt the visitor can ask for a new direction
/// without naming the problem again. A suggestion neither changes the old
/// account nor commits anyone to doing more work.
pub(super) fn another_route(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let role = scene.division.as_ref()?;
    if role.step != "perform"
        || role.helper != scene.speaker
        || role.speaker != scene.speaker
        || role.recipient.is_some()
        || role.player_task.is_empty()
        || role.relay.is_some()
        || scene.inquiry.is_some()
        || scene.position_question.is_some()
        || draft
            .trim_end()
            .trim_end_matches('?')
            .contains(['.', '?', '!', ';', '\n'])
    {
        return None;
    }
    let question = super::opening_question::question_for_speaker(&scene.speaker, draft)?;
    let words = named_parties::tokens(question);
    if !words.iter().any(|s| s == "we")
        || words
            .iter()
            .any(|s| matches!(s.as_str(), "did" | "have" | "were" | "agreed"))
    {
        return None;
    }
    let prompt = format!(
        "Visitor: {}. Do they want you to suggest a different approach to a shared problem? Choose idea to ask for a new method, other for specific instructions, permission, invitations, facts or conversation.",
        json!(draft)
    );
    if ask_model(prompt, "intent", &["idea", "other"], 14, &mut generate)? != "idea" {
        return None;
    }
    let setting = scene.current_place.as_deref().unwrap_or(&scene.here);
    let roles = format!(
        "Your task was to {}. My part was to {}.",
        role.helper_task, role.player_task
    );
    // If the full opening pulls the response back to another speaker's
    // agenda, retry from the visible room before the opening dialogue.
    let room = setting.split(['“', '"']).next()?.trim();
    let props = room
        .strip_prefix(&scene.here)
        .unwrap_or(room)
        .trim_start_matches(['.', ' '])
        .split(". ")
        .take(2)
        .collect::<Vec<_>>()
        .join(". ");
    let anchor = format!("{} {} {room}", role.helper_task, role.player_task);
    for prompt in [
        format!("You are {}. {} Place: {setting}. {roles} I ask you: {} Suggest a new way we could use something already here. Speak directly, in a single short sentence. An idea only, no results.", scene.speaker,scene.own_persona,json!(draft)),
        format!("{}. {draft} Suggest one practical thing we could do with these objects. Say it simply.", props.trim_end_matches('.')),
        format!("You and a friend are here: {setting}. {roles} Your friend asks: {} Offer one different practical idea we could try with the same materials. One sentence.",json!(draft)),
        format!("{room} {draft} Suggest a new way to use a detail you can see. Ask a short question."),
    ] {
        let Some(line) = utter(prompt, &mut generate) else { continue };
        if spoken_question::echoes_player(draft, &line)
            || spoken_question::narrates_own_mind(&line, &scene.speaker)
            || scene.assigns_self_as_other(&line)
            || !shares_subject(&line, &anchor)
        {
            continue;
        }
        let spoken = named_parties::tokens(&line);
        if line.to_lowercase().replace('’', "'").contains("i'll ")
            || spoken.iter().any(|w| matches!(w.as_str(), "already" | "promised" | "promise"))
            || !line.ends_with(['.', '!', '?'])
            || line.trim_end_matches(['.', '!', '?']).ends_with(' ')
        {
            continue;
        }
        if let Some(object) = scene.unsupported_object(draft, &line) {
            // A proposed prop need not exist yet. Treat it only as an
            // idea, never as available equipment or as a result.
            let availability = format!("Does {} introduce {:?} as a possible new prop (idea), or rely on it already being here (present)?", json!(line), object);
            if ask_model(availability, "object", &["idea", "present"], 14, &mut generate)? != "idea" {
                continue;
            }
        }
        let verify = format!(
            "Does this reply offer a method to consider? {} Choose suggestion for an idea or instruction we could try, report for a result, a promise, a perception or an opinion.",
            json!(line)
        );
        if ask_model(verify, "speech", &["suggestion", "report"], 16, &mut generate)? == "suggestion" {
            return agreement_reply(draft, profile, &line, preview);
        }
    }
    None
}

/// A promise that has no later performance is not an eyewitness report.
/// Only answer for the task the current audience actually heard accepted.
pub(super) fn pending_answer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let Some(role) = scene.division.as_ref() else {
        return blocked_terms(scene, draft, profile, &mut generate, preview);
    };
    if role.step != "accept"
        || role.helper != scene.speaker
        || role.answer.is_empty()
        || role.relay.is_some()
        || role.cover_line.is_some()
    {
        return None;
    }
    let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
    if Engine::dismisses_pair(role, draft) {
        let own = Engine::reciprocal_task(task);
        let part = own.as_deref().unwrap_or(task);
        let label = "Call off the agreed task";
        for prompt in [
            format!("You are {}. {} Your partner says {}. Withdraw your part of the agreement. Say exactly what you will not do, in first person. Your part: {}. One short sentence.", scene.speaker, scene.disposition, json!(draft), json!(part)),
            format!("Make this a negative promise using I won't. Keep the original verb and object. No explanation. {}", json!(format!("I will {part}."))),
        ] {
            let Some(line) = utter_with_minimum(prompt, 3, &mut generate) else { continue; };
            let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
                "division":{"source":role.source,"step":"decline"}});
            let text = format!("Open scene: {wire}");
            if preview(&text, label).as_deref() == Some("Task called off") {
                return Some(CreatorInterpretation::LocalModel {
                    candidate: CreatorActionCandidate { text, label: label.into() },
                    model_profile: profile.into(),
                });
            }
        }
        return None;
    }
    if scene.takes_visit_floor {
        let prompt = format!("Turn this statement into a negative promise. Preserve the verb. Use I won’t. No explanation. {}", json!(format!("I will {}.",role.helper_task)));
        let line = utter_with_minimum(prompt, 3, &mut generate)?;
        let label = "Take back the question";
        let text = format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"line":line,"basis":draft,
            "division":{"source":role.source,"step":"decline"}})
        );
        return (preview(&text, label).as_deref() == Some("Task called off")).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            }
        });
    }
    if scene.check_paused_part {
        let spoken = Engine::reciprocal_task(task);
        let task_for_voice = spoken.as_deref().unwrap_or(task);
        let prompt = format!("You are {}. {} You agreed to {}. I asked you to wait. Now I say {}. Ask me whether you should start your part now. One short question, first person, include your task.", scene.speaker, scene.disposition, json!(task_for_voice), json!(draft));
        // A grammatical substitution request can return just the modal verb.
        // Ground a second attempt in the actual duty. The engine checks the
        // task and perspective again before accepting a later short assent.
        let repair = format!(
            "Write one question. Use all these words in order: {task_for_voice}. End with now?"
        );
        for pass in 0..2 {
            let line = if pass == 0 {
                utter(prompt.clone(), &mut generate)
            } else {
                let schema = json!({"type":"object","properties":{"reply":{"type":"string",
                    "pattern":"^(Should|Shall|Can|May) I [^?!.]{4,100}[?]$"}},
                    "required":["reply"],"additionalProperties":false});
                let raw = generate(Generation {
                    role: Role::Narrator,
                    prompt: repair.clone(),
                    schema: Some(schema),
                    max_tokens: 94,
                })
                .ok()?;
                spoken_with_minimum(&raw, 3)
            };
            let Some(line) = line else { continue };
            if Engine::checks_task_timing(task, &line) && !scene.assigns_self_as_other(&line) {
                let label = "Check when to start";
                let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
                    "division":{"source":role.source,"step":"check_timing"}});
                let text = format!("Open scene: {wire}");
                if preview(&text, label).as_deref() == Some("Player followed through") {
                    return Some(CreatorInterpretation::LocalModel {
                        candidate: CreatorActionCandidate {
                            text,
                            label: label.into(),
                        },
                        model_profile: profile.into(),
                    });
                }
            }
        }
        return None;
    }
    let movement = Engine::motion_with_hold(role, draft);
    if movement.is_some() || scene.deferred_restart || Engine::pauses_agreed_task(role, draft) {
        // The player vetoed immediate execution. Repeating the name of
        // the deed in the prompt led the narrator to perform it instead.
        let label = "Pause the agreed work";
        let prompt = format!("Your partner says {}. You choose to pause. Tell them in first person who or what you will wait for. A short promise only.", json!(draft));
        for pass in 0..3 {
            let line = if pass == 0 {
                utter_with_minimum(prompt.clone(), 2, &mut generate)
            } else if pass == 1 {
                // A reason to pause is not necessarily a release condition.
                // If the full turn led to an invented trigger, ground the
                // repair in the two people and their outstanding agreement.
                let repair = format!(
                    "You are {}. The person you are speaking to controls when you start. They asked you to pause. In one very short first-person promise, say you will wait for them. Address them directly. Do not add a condition or a reason.",
                    scene.speaker
                );
                utter_with_minimum(repair, 2, &mut generate)
            } else {
                let schema = json!({"type":"object","properties":{"reply":{"type":"string",
                    "pattern":r"^I('ll| will) wait( for [^,;?!.\n]{1,45})?[.!]$"}},
                    "required":["reply"],"additionalProperties":false});
                let raw = generate(Generation {
                    role: Role::Narrator,
                    prompt: "Your partner wants a pause. Acknowledge them directly in two to four words. No explanation.".into(),
                    schema: Some(schema), max_tokens: 94,
                }).ok()?;
                spoken_with_minimum(&raw, 2)
            };
            let Some(line) = line.filter(|s| Engine::affirms_wait(draft, s)) else {
                continue;
            };
            let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
                "division":{"source":role.source,"step":if movement.is_some() { "hold_motion" } else { "pause" }}});
            let text = format!("Open scene: {wire}");
            if preview(&text, label).as_deref() == Some("Duty on hold") {
                return Some(CreatorInterpretation::LocalModel {
                    candidate: CreatorActionCandidate {
                        text,
                        label: label.into(),
                    },
                    model_profile: profile.into(),
                });
            }
        }
        return None;
    }
    if Engine::named_work_activity(role, draft) {
        // A reason may use the opposite verb ("keep the room quiet").
        // Isolate the direction to the helper, then give the actor the
        // full turn when composing the reply.
        let order = draft.split(['.', '!']).next()?.trim();
        let intent = ask_model(
            format!("Someone asks to alter a performance. The action must be either 'remove' or 'retain'. Which action did they request? {}", json!(order)),
            "decision", &["retain", "remove"], 16, &mut generate,
        )?;
        if intent == "retain" {
            let context = format!(
                "You agreed to {task}. No one has acted. The visitor said {}",
                json!(draft)
            );
            let line = free_voice::follow(
                &scene.speaker,
                &scene.disposition,
                &context,
                "Check whether they still want you to do your part. Refer to yourself as I.",
                &mut generate,
            )
            .filter(|line| !scene.assigns_self_as_other(line))?;
            return agreement_reply(draft, profile, &line, preview);
        }
        for prompt in [
            format!("You are {}. {} The plan to {} is cancelled. I say {}. Agree to leave out your part. Tell me what you won't do, one short sentence.", scene.speaker, scene.disposition, json!(task), json!(draft)),
            // Repair only the previously agreed act. Replaying a persona
            // here led to an extra promise about the whole performance.
            format!("Turn this statement into a negative promise. Preserve the verb. Use I won’t. No explanation. {}", json!(format!("I will {task}."))),
        ] {
            let Some(line) = utter_with_minimum(prompt, 3, &mut generate)
                .filter(|line| Engine::stands_down_from_activity(role, draft, line)) else { continue };
            let label = "Call off the agreed task";
            let text = format!("Open scene: {}", json!({"act":"respond","original":draft,"line":line,"basis":draft,
                "division":{"source":role.source,"step":"decline"}}));
            if preview(&text, label).as_deref() == Some("Task called off") {
                return Some(CreatorInterpretation::LocalModel {
                    candidate: CreatorActionCandidate { text, label: label.into() },
                    model_profile: profile.into(),
                });
            }
        }
        return None;
    }
    let withdrawn = Engine::stand_down_reply(role, draft);
    let releasing = withdrawn.is_some();
    if let Some((step, lines)) = withdrawn
        .map(|lines| ("decline", lines))
        .or_else(|| Engine::offered_signal_response(role, draft))
    {
        let line = ask_model(
            format!("You are {}. {} Your proposal: {}. The player responds {}. Which line fits how you speak?", scene.speaker,scene.disposition,json!(role.answer),json!(draft)),
            "line",&[&lines[0],&lines[1]],72,&mut generate)?;
        if !lines.contains(&line) {
            return None;
        }
        let text = format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"line":line,"basis":draft,
            "division":{"source":role.source,"step":step}})
        );
        let (label, expected) = if step == "perform" {
            ("Show the agreed signal", "Role carried out")
        } else if releasing {
            ("Call off the agreed task", "Task called off")
        } else {
            ("Leave the signal out", "Role declined")
        };
        if preview(&text, label).as_deref() == Some(expected) {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            });
        }
        // The engine may see that a bare "no" has lost its referent.
        // Ask about this specific job without changing it.
        if !releasing {
            return None;
        }
    }
    let [acceptance, _] = own_offer(task, &role.helper);
    let part = acceptance.strip_prefix("I will ")?;
    let assent = draft.trim().trim_end_matches(['.', '!']).to_lowercase();
    let question = assent.trim_end_matches('?').replace('’', "'");
    let cancellation_question = [
        "what if you don't ",
        "what if you didn't ",
        "what happens if you don't ",
        "what happens if you skip ",
        "what if we don't ",
    ]
    .iter()
    .any(|p| {
        question
            .strip_prefix(p)
            .is_some_and(|s| s == task.trim_end_matches(['.', '!']).to_lowercase())
    });
    // A temporary pause or a hypothetical about this job is speech.
    // It neither cancels the agreement nor gives permission to act.
    if let Some(pause) = discussion_of_duty(draft).filter(|_| !releasing && !cancellation_question)
    {
        let prompt = format!("Conversation so far: {}. Now I say {}. Is this about waiting or discussing your existing duty (duty), or changing subject or arrangement (other)?", json!(role), json!(draft));
        if ask_model(prompt, "subject", &["duty", "other"], 16, &mut generate).as_deref()
            == Some("duty")
        {
            let request = if pause {
                "I want you to wait. Tell me in first person whose cue you will wait for, before you begin."
            } else {
                "What could you find out if you did that now? Answer with a possibility about that specific task. You have not done it yet."
            };
            let prompt = format!("You are {} at {}. You agreed to {}. I ask: {request} Only your spoken answer, one short sentence.", scene.speaker, scene.here, json!(task));
            let grounded = |line: &String| {
                !line.to_lowercase().contains("player")
                    && *line != Engine::work_completion_line(task, &role.helper)
                    && (pause || shares_subject(line, task))
            };
            let line = utter(prompt, &mut generate).filter(grounded).or_else(|| {
                // Give the reason for the task as well as the object if
                // the speaker loses the subject of an elliptical question.
                if pause || role.player_task.is_empty() {
                    return None;
                }
                let prompt = format!("You are helping someone {}. Explain the purpose of your task: {}. One sentence beginning with 'I could'.",
                    role.player_task.trim_end_matches('.'), task.trim_end_matches('.'));
                utter(prompt, &mut generate).filter(grounded)
            })?;
            return agreement_reply(draft, profile, &line, preview);
        }
    }
    let lines = if releasing
        || cancellation_question
        || (open_scene::improv::rethinking(draft) && !draft.contains('?'))
    {
        Engine::confirm_current_job(role)
    } else if matches!(
        assent.as_str(),
        "i accept your offer" | "i accept" | "i agree" | "it's a deal" | "we have a deal"
    ) && role.recipient.is_some()
        && scene
            .recent
            .iter()
            .any(|entry| entry.contains(&role.answer))
    {
        [
            format!("Then we’re agreed. I’ll {part}"),
            format!("That’s settled between us. I’ll {part}"),
        ]
    } else {
        let question =
            super::opening_question::question_for_speaker(&scene.speaker, draft)?.to_lowercase();
        // The accepted role already identifies the job and audience. A
        // question about the speaker's part does not cue the performance.
        let words = named_parties::tokens(&question);
        let clause = words
            .iter()
            .filter_map(|w| match w.as_str() {
                "again" | "exactly" | "just" | "please" => None,
                other => Some(other),
            })
            .collect::<Vec<_>>();
        if role.condition.is_none() {
            if let Some(line) = shared_reminder(
                &clause,
                draft,
                role.recipient_here,
                task,
                &role.player_task,
                &mut generate,
            ) {
                return agreement_reply(draft, profile, &line, preview);
            }
        }
        if matches!(
            clause.as_slice(),
            ["what", "did", "you", "agree" | "commit", "to"]
                | [
                    "what",
                    "did",
                    "you",
                    "agree" | "commit" | "promise" | "offer",
                    "to",
                    "do"
                ]
                | ["what", "did", "you", "promise" | "offer"]
                | ["what", "s", "your", "part" | "job" | "role"]
                | ["what", "is" | "was", "your", "part" | "job" | "role"]
                | ["what", "are", "you", "going" | "supposed", "to", "do"]
        ) || asks_for_role(&clause, draft, &mut generate)
        {
            let line = remind_helper_task(&role.helper, draft, task, &role.answer, &mut generate);
            return agreement_reply(draft, profile, &line, preview);
        } else {
            let asked = question
                .strip_prefix("did you ")
                .or_else(|| question.strip_prefix("have you "))?;
            let asked = asked.strip_suffix(" yet").unwrap_or(asked);
            let task_lower = task.to_lowercase();
            let (verb, object) = task_lower.split_once(' ')?;
            let (past, subject) = asked.split_once(' ')?;
            if object != subject
                || !(past == verb
                    || past == format!("{verb}ed")
                    || past == format!("{}ed", verb.trim_end_matches('e')))
            {
                return None;
            }
            [
                format!("Not yet. I agreed to {part}"),
                format!("I said I’d {part} I still owe you that."),
            ]
        }
    };
    let answer = ask_model(format!("You are {}. {} The job is agreed but still open. Which reply to {} sounds more like you? First {} Second {}",scene.speaker,scene.disposition,json!(draft),json!(lines[0]),json!(lines[1])), "answer", &["first","second"],22,&mut generate)?;
    let line = match answer.as_str() {
        "first" => &lines[0],
        "second" => &lines[1],
        _ => return None,
    };
    agreement_reply(draft, profile, line, preview)
}

/// Let a helper talk about themself without replacing, performing or
/// repeating their open job. Leave questions about the actual work,
/// evidence, or another participant to the source-aware paths below.
pub(super) fn personal_interruption(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let role = scene.division.as_ref()?;
    if role.step != "accept"
        || role.helper != scene.speaker
        || role.recipient.is_some()
        || role.condition.is_some()
        || role.shift.is_some()
        || role.cover_line.is_some()
        || role.relay.is_some()
        || scene.reported_action.is_some()
        || scene.recalls_player_action
        || scene.handoff_question.is_some()
        || scene.position_question.is_some()
        || scene.active_observation_prompt.is_some()
        || scene.active_helper_observation.is_some()
    {
        return None;
    }
    let question = super::opening_question::question_for_speaker(&scene.speaker, draft)?;
    let words = named_parties::tokens(question);
    if words.len() < 5
        || progress_question(&words)
        || !matches!(
            words.first()?.as_str(),
            "who" | "why" | "how" | "what" | "which" | "where"
        )
        || !words.iter().any(|s| matches!(s.as_str(), "you" | "your"))
        || words.iter().any(|s| {
            matches!(
                s.as_str(),
                "we" | "us"
                    | "me"
                    | "i"
                    | "our"
                    | "that"
                    | "this"
                    | "agree"
                    | "agreed"
                    | "promise"
                    | "promised"
                    | "see"
                    | "hear"
                    | "tell"
                    | "say"
            )
        })
        || shares_subject(question, &role.helper_task)
        || shares_subject(question, &role.player_task)
    {
        return None;
    }
    let prompt = format!("Classify a question to someone who has volunteered to {}. Is it about personal life, interests, background or a personal hypothetical (personal), or does it ask about a job, other people, a fact in the scene or a previous exchange (scene)? The question is {}", json!(role.helper_task), json!(draft));
    if ask_model(prompt, "topic", &["personal", "scene"], 14, &mut generate)? != "personal" {
        return None;
    }
    let subject = match words.first()?.as_str() {
        "who" => "Answer who, as a person recalling a small detail from your own life. Use a relationship rather than a proper name. If it was you, say you did it yourself.",
        _ if words.iter().any(|w| w == "would") =>
            "Imagine the situation in the question. What specific thing would you personally enjoy doing in that situation? It's a hypothetical, not a commitment.",
        _ => "Give a specific personal reason or detail that answers the question. Use your own words rather than repeating your job description.",
    };
    // A new question about your life need not refer back to the current
    // job. Keep unrelated dialogue out of both its record and its prompt.
    for background in [scene.own_persona.as_str(), ""] {
        let prompt = if words.first()?.as_str() == "who" && background.is_empty() {
            format!("Two friends are talking about their past. One asks {} Write the other person's answer in one short sentence. Start with My. No names.", json!(draft))
        } else {
            format!("You are {}. {background} {subject} One short conversational sentence. No stage directions or promises. Your friend asks: {}", scene.speaker, json!(draft))
        };
        let Some(line) = free_voice::spoken_reply(&scene.speaker, draft, prompt, &mut generate)
        else {
            continue;
        };
        let tokens = named_parties::tokens(&line);
        if scene.assigns_self_as_other(&line)
            || spoken_question::echoes_player(draft, &line)
            || tokens.windows(3).any(|w| w[0] == "i" && w[2] == "me")
            || words.first()?.as_str() == "who" && line.contains(['—', ';'])
            || scene
                .own_persona
                .to_lowercase()
                .contains(&line.to_lowercase())
        {
            continue;
        }
        if let Some(answer) = agreement_reply(draft, profile, &line, &preview) {
            return Some(answer);
        }
    }
    None
}

// Give the same pair access to the helper's exact timing answer. A
// promise to wait is not proof that time elapsed or a third party came.
pub(super) fn recall_pause(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let answer = scene.shared_previous_reply.as_deref()?;
    let terms = named_parties::tokens(draft);
    if !terms.iter().any(|w| w.starts_with("wait")) || draft.matches('?').count() != 1 {
        return None;
    }
    let topic = ask_model(format!("You just agreed to wait. Classify the question {}. Choose hold when asking about the reason, condition or person you are waiting for. Choose other for a hypothetical or a new request.", json!(draft)),
        "topic", &["hold", "other"], 16, generate)?;
    if topic != "hold" {
        return None;
    }
    let prompt = format!("You said {}. Answer {} using I am waiting and the same words for what comes next. Include whom or what you are waiting for. One sentence only.", json!(answer), json!(draft));
    let repair = format!(
        "Say this in the present continuous, using I and waiting. Preserve the complete reason: {}",
        json!(answer)
    );
    // If a paraphrase changes the reason, have the speaker inflect
    // their own words. Never reconstruct the job from the player's POV.
    let words = answer.split_whitespace().collect::<Vec<_>>();
    let reason = words
        .iter()
        .position(|w| matches!(w.to_ascii_lowercase().as_str(), "wait" | "waiting"))
        .map(|i| words[i + 1..].join(" "))
        .filter(|s| !s.is_empty());
    let literal = reason.map(|reason| format!("Complete this spoken answer using the phrase {} exactly after the word waiting. Start with I am waiting. Give the whole sentence.", json!(reason)));
    for prompt in [prompt, repair].into_iter().chain(literal) {
        let Some(line) = utter_with_minimum(prompt, 3, generate) else {
            continue;
        };
        if !Engine::preserves_wait_reason(answer, &line) {
            continue;
        }
        let text = format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"line":line})
        );
        let label = "Recall the pause";
        if matches!(
            preview(&text, label).as_deref(),
            Some("Duty pause recalled" | "Scene conversation")
        ) {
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

fn agreement_reply(
    draft: &str,
    profile: &str,
    line: &str,
    mut preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    );
    let label = "Check an open agreement";
    (preview(&text, label).as_deref() == Some("Scene conversation")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

pub(super) fn shares_subject(line: &str, topic: &str) -> bool {
    let stop = [
        "would", "could", "should", "their", "there", "which", "whether", "about", "please",
        "your", "with", "them", "they", "have", "that", "what", "will", "might", "from", "have",
        "yourself", "this", "some", "when", "does",
    ];
    let anchors: Vec<_> = topic
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.len() >= 4 && !stop.contains(&w.as_str()))
        .collect();
    // The existence of a promise is not evidence that an unrelated
    // question asks for it. An empty anchor set (often a short verb)
    // cannot establish a subject match.
    if anchors.is_empty() {
        let words = named_parties::tokens(line);
        return named_parties::tokens(topic)
            .iter()
            .any(|w| w.len() >= 2 && words.contains(w));
    }
    anchors.iter().any(|w| {
        line.to_lowercase()
            .contains(&w[..w.char_indices().nth(5).map(|(i, _)| i).unwrap_or(w.len())])
    })
}
fn uncertain(line: &str) -> bool {
    let l = line.to_lowercase().replace('’', "'");
    [
        "don't know",
        "not sure",
        "can't tell",
        "cannot tell",
        "need to check",
        "haven't checked",
        "couldn't say",
        "can't say",
        "not yet",
        "can't give",
        "cannot give",
        "too soon",
    ]
    .iter()
    .any(|w| l.contains(w))
}

/// Voice a bounded duty from the keeper's own record. An account of work
/// already done must be considered before interpreting new divisions of work.
fn station_turn(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    checked: Option<&str>,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
    preview: &mut impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let role = scene.division.as_ref()?;
    if role.helper != scene.speaker {
        return None;
    }
    let start = role.cover_line.as_deref();
    let report = role.shift.as_ref().and_then(|s| s.report.as_deref());
    let (available, account, step, label, title) = if let Some(account) = report {
        (
            "report",
            account,
            "recall",
            "Ask about the shift",
            "Work account",
        )
    } else if let Some(start) = start {
        (
            "start",
            start,
            "cover",
            "Begin the agreed duty",
            "Shift started",
        )
    } else {
        return None;
    };

    // The same engine preview that ordinary Send uses can recognize an
    // unambiguous instruction. Let the model read other ways of saying it;
    // the resulting proposal must still pass the actual turn validator.
    if checked != Some(title) {
        let meaning = if step == "cover" {
            "start means the player is authorizing the helper to begin their accepted duty now. A question about it, a future possibility, or a change to its terms is other."
        } else {
            "report means the player asks for an account of this duty since leaving, including a short follow-up. A new request or a question about another person's work is other."
        };
        let prompt = format!(
            "The player and {} agreed that this person would {}. The recorded stage is {}. Read the complete new message: {}. {} If it changes the subject choose other.",
            scene.speaker, role.helper_task, role.step, json!(draft), meaning
        );
        if ask_model(prompt, "intent", &[available, "other"], 16, generate)? != available {
            return None;
        }
    }
    let situation = if step == "cover" {
        "You are taking up the agreed duty right here. Describe what you are doing now."
    } else {
        "The player has returned and asked what you did. Answer in the past tense with the action you actually remember."
    };
    for concise in [false, true] {
        let prompt = if concise {
            format!("Say this in first person as a single line of dialogue: {account} Keep its meaning exactly. Output only the spoken sentence.")
        } else {
            format!("You are {} at {}. Your motive: {}. Player: {}. {} Your verified firsthand account is {}. Give a short reply in your own voice. Keep the specific thing and action; do not add a result, another person's actions, or a promise.", scene.speaker, scene.here, scene.disposition, json!(draft), situation, json!(account))
        };
        let Some(line) = utter(prompt, generate) else {
            continue;
        };
        let text = format!(
            "Open scene: {}",
            json!({
                "act": "respond", "original": draft, "line": line, "basis": draft,
                "division": {"step": step, "source": role.source}
            })
        );
        if preview(&text, label).as_deref() == Some(title) {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    label: label.into(),
                    text,
                },
                model_profile: profile.into(),
            });
        }
    }
    // Rendering an engine-written account as generated dialogue would
    // misidentify its author. Raw Send has already previewed this exact turn.
    (checked == Some(title)).then_some(CreatorInterpretation::AuthoredFallback {
        reason: Fallback::Grounded,
    })
}
/// Give the witness or listener a voice at the stage the engine can verify.
/// No generated reply is committed until the same source and stage validate.
fn relay_turn(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
    preview: &mut impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let role = scene.division.as_ref()?;
    let relay = role.relay.as_ref()?;
    if let Some(turn) = return_place_voice::interpret(scene, draft, profile, generate, preview) {
        return Some(turn);
    }
    let mut context = format!(
        "You are {} at {}. Your priorities: {}. Your recent conversation: {}. Player: {}.",
        scene.speaker,
        scene.here,
        scene.disposition,
        json!(scene.recent),
        json!(draft)
    );
    if scene.speaker == relay.issuer {
        context.push_str(&format!(" Your own limited account: {}. You are speaking to the visitor. {} would only hear the report later if the visitor carried it.",
            json!(relay.report), relay.recipient));
    } else {
        context.push_str(" You did not see the original check. Use only what you heard.");
    }
    if role.relay_intent.as_deref() == Some("inspect") {
        let finding = relay.finding.as_deref()?;
        let question = if finding.contains("can't") {
            inspection_voice::question(
                &scene.speaker,
                &scene.here,
                relay.inspection_part.as_deref()?,
                relay.next_task.as_deref()?,
                generate,
            )
        } else {
            let prompt = format!("You are {} at {}. Your own completed inspection established {}. Ask the player one short question about whether to wait, compare it, or ask another opinion. Leave the choice to them.", scene.speaker, scene.here, json!(finding));
            utter(prompt, generate)
        };
        if let Some(question) = question {
            let line = format!("{finding} {question}");
            let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,"division":{"step":"inspect_relay","source":role.source}});
            let text = format!("Open scene: {wire}");
            if preview(&text, "Inspection finding").as_deref() == Some("Inspection finding") {
                return Some(CreatorInterpretation::LocalModel {
                    candidate: CreatorActionCandidate {
                        label: "Inspection finding".into(),
                        text,
                    },
                    model_profile: profile.into(),
                });
            }
        }
        // The observed limitation is still playable if the NPC has no useful suggestion.
        return Some(CreatorInterpretation::AuthoredFallback {
            reason: Fallback::Grounded,
        });
    }
    if role.relay_intent.as_deref() == Some("reinspect") {
        // The second look is constrained to the same place. The engine reports
        // the result before any optional generated reaction in the reader.
        return Some(CreatorInterpretation::AuthoredFallback {
            reason: Fallback::Grounded,
        });
    }
    if let Some(finding) = &relay.finding {
        context.push_str(&format!(
            " Your own checked finding: {}. Proposed next decision: {}.",
            json!(finding),
            json!(role.choice)
        ));
    }
    let (step, title, direction) = match role.relay_intent.as_deref()? {
        "permission" => {
            let prompt = format!("{context} The player asks for permission to repeat your own words. Decide based on your concerns: permit or decline?");
            match ask_model(prompt, "decision", &["permit", "decline"], 16, generate).as_deref() {
                Some("permit") => ("permit_relay", "Permission to report", "Tell the visitor they may quote your single observation to the named person. That person is not the one asking. No extra conditions."),
                Some("decline") => ("decline_relay", "Report kept private", "Ask the player to keep your report private and give your reason."),
                _ => return None,
            }
        }
        "advice" => ("advise_relay", "Advice about the account", "Suggest what the player can tell someone about your one check. Leave events at other times open."),
        "delivery" => ("deliver_relay", "Account delivered", "You just heard the original speaker's account from the player. Acknowledge their observation and its limit."),
        "decide" => ("decide_relay", "Decision after inspection", "Answer only for yourself. If you are willing, say you will wait, take another look from a different angle HERE, or seek another opinion according to the player's proposal. Do not assume new lighting, tools or another witness are available. If not, say you would rather keep the decision open. No physical result or other person's agreement is established."),
        "decision" => ("act_on_relay", "Acted on the account", "Answer in first person. Say what YOU will do about the specific work the player is asking about now, or decline. Treat the other person's observation as secondhand. Name the thing you will personally check if you agree. Don't announce a physical finding."),
        "begin" => ("begin_relay", "Next task begun", "You are starting the check you agreed to do here. Say what you are inspecting now. Its eventual result is still unknown."),
        "recall" => ("recall_relay", "Attributed account", "Explain what the player told you and who made the original observation."),
        "challenge" => ("challenge_relay", "Account needs checking", "Say what the account established. Ask the player to check the part that goes beyond it."),
        _ => return None,
    };
    let accepted_task = relay.next_task.as_deref().unwrap_or("");
    for retry in [false, true] {
        let prompt = format!(
            "{context} Agreed next job, if any: {}. {direction} Use one short spoken sentence.",
            json!(accepted_task)
        );
        // On retry constrain the utterance to the speech act the model chose.
        // The remainder (including which work the listener takes on) is generated.
        let opening = match step {
            "permit_relay" => "You may tell|You can quote|Tell",
            "decline_relay" => "I prefer|Please keep|I'd rather not",
            "advise_relay" => "Tell them|You could say|Let them",
            "deliver_relay" => "You told me|I hear|So you heard",
            "act_on_relay" => "I'll check|I will inspect|I won't take|I'll leave",
            "decide_relay" => match role.choice.as_deref() {
                Some("wait") => "I'll wait|I'll hold off|I'd rather",
                Some("better_view") => "I'll take another look|I'll look again|I'd rather",
                _ => "I'll ask for a second opinion|I'd welcome another pair of eyes|I'd rather",
            },
            "begin_relay" => "I'm checking|I'm inspecting|I'm looking at",
            "recall_relay" => "You told me|I heard",
            _ => "Could you check|Which part",
        };
        let line = if retry {
            let pattern = format!("^({opening}) [^.!?\\n]{{4,125}}[.!?]$");
            let raw = generate(Generation {
                role: Role::Narrator,
                prompt,
                schema: Some(
                    json!({"type":"object","properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"],"additionalProperties":false}),
                ),
                max_tokens: 82,
            });
            raw.ok().and_then(|raw| spoken(&raw))
        } else {
            utter(prompt, generate)
        };
        let Some(line) = line else { continue };
        let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
            "division":{"step":step,"source":role.source}});
        let text = format!("Open scene: {wire}");
        if preview(&text, title).as_deref() == Some(title) {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    label: title.into(),
                    text,
                },
                model_profile: profile.into(),
            });
        }
    }
    Some(CreatorInterpretation::AuthoredFallback {
        reason: Fallback::Grounded,
    })
}

pub(super) fn recall_observation_comparison(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    mut preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, before, after) = scene.observation_account.as_ref()?;
    let prompt = format!(
        "You are {}. You witnessed these positions: {} then {}. The visitor asks: {}. Would you start by offering the firsthand account, or emphasizing the limit? Both options only describe what was observed. You have not told anyone else.",
        scene.speaker, json!(before), json!(after), json!(draft),
    );
    let next = ask_model(prompt, "report", &["report", "limit"], 22, &mut generate)?;
    let line = Engine::observation_account_reply(before, after, &next)?;
    let wire = json!({"act":"respond","original":draft,"line":line,
        "observation_account":{"source":source,"next":next}});
    let text = format!("Open scene: {wire}");
    let label = "Recall both observed views";
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES
        && preview(&text, label).as_deref() == Some("Comparison recalled"))
    .then(|| CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            label: label.into(),
            text,
        },
        model_profile: profile.into(),
    })
}

pub(super) fn report_observation_comparison(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    mut preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, before, after) = scene.observation_comparison.as_ref()?;
    let prompt = format!(
        "You are {}. You witnessed both poses. First: {}. Now: {}. The visitor asks: {}. You can compare their positions. There is no measurement of the effect beyond them. Choose what you would say next: give the comparison limit (compare), get a reference from the person who needs to see it (reference), or ask for another viewpoint (second_view).",
        scene.speaker, json!(before), json!(after), json!(draft),
    );
    let next = ask_model(
        prompt,
        "report",
        &["compare", "reference", "second_view"],
        22,
        &mut generate,
    )?;
    let line = Engine::observation_comparison_reply(after, &next)?;
    let wire = json!({"act":"respond","original":draft,"line":line,
        "observation_comparison":{"source":source,"next":next}});
    let text = format!("Open scene: {wire}");
    let label = "Compare the two observed views";
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES
        && preview(&text, label).as_deref() == Some("Views compared"))
    .then(|| CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            label: label.into(),
            text,
        },
        model_profile: profile.into(),
    })
}

pub(super) fn trial_sighting(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let sighting = scene.trial_sighting.as_ref()?;
    let prompt = format!(
        "You are {}. The visitor says {}. Choose the answer that sounds like you. First: {} Second: {}. The visitor’s account remains theirs. Do not claim an independent observation you didn't make.",
        scene.speaker, json!(draft), json!(sighting.answers[0]), json!(sighting.answers[1]),
    );
    let choice = ask_model(prompt, "answer", &["first", "second"], 24, &mut generate)?;
    let line = match choice.as_str() {
        "first" => &sighting.answers[0],
        "second" => &sighting.answers[1],
        _ => return None,
    };
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line,
        "division":{"step":"trial_sighting_current","source":sighting.source,"choice":choice}})
    );
    let label = "Discuss the player’s observation";
    (checked(&text, label).as_deref() == Some(sighting.title)).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

pub(super) fn player_view_check(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let source = scene.player_view_check?;
    let prompt = format!(
        "You are {}. Your outlook: {}. The visitor follows their agreed observation role in {}. You completed only your own part. Their view and the outcome are still unknown to you. Choose ask to invite their account or limit to say what you cannot vouch for.",
        scene.speaker, scene.disposition, json!(draft),
    );
    let choice = ask_model(prompt, "view", &["ask", "limit"], 24, &mut generate)?;
    let line = Engine::player_view_check_line(&choice)?;
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line,
        "division":{"step":"observer_check","source":source,"choice":choice}})
    );
    let label = "Compare from your own position";
    (checked(&text, label).as_deref() == Some("Player checks agreed view")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

pub(super) fn player_comparison_report(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, report, from_check) = scene.player_comparison_report.as_ref()?;
    let prompt = format!("You are {}. The traveler was the observer in the completed comparison. They report {}. Choose keep_account to use their viewpoint or check_again if you would want a second view. Let the report remain theirs.", scene.speaker,json!(report));
    let choice = ask_model(
        prompt,
        "report",
        &["keep_account", "check_again"],
        24,
        &mut generate,
    )?;
    let line = Engine::player_comparison_line(&choice, draft, *from_check)?;
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line,
        "division":{"step":"observer_report","source":source,"choice":choice,"comparison_details":true}})
    );
    let label = "Record your comparison";
    (checked(&text, label).as_deref() == Some("Player reports comparison")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

pub(super) fn comparison_reference(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if scene.reference_with_roles.is_some() {
        return None;
    }
    let (source, surface) = scene.comparison_reference.as_ref()?;
    let prompt = format!("As {}, answer {} about the unfinished comparison. The {surface} is in view. Choose fixed_point to suggest what to watch or same_setup to plan how to repeat the move. The question has not performed a new test.", scene.speaker, json!(draft));
    let choice = ask_model(
        prompt,
        "reference",
        &["fixed_point", "same_setup"],
        22,
        &mut generate,
    )?;
    let line = Engine::comparison_reference_line(surface, &choice)?;
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line,
        "division":{"step":"reference","source":source,"choice":choice}})
    );
    let label = "Plan what to compare";
    (checked(&text, label).as_deref() == Some("Possible fixed reference")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

pub(super) fn coordinated_comparison(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, deed, completion, reference) = scene.coordinated_comparison.as_ref()?;
    let context = reference.as_deref().map_or(String::new(), |surface| {
        format!(
            " The {surface} is already the reference you proposed. It hasn't supplied a reading."
        )
    });
    let prompt = format!(
        "You are {}. Your priorities are {}. {} The visitor tried {}. You have no verified result.{context} Choose coord_observe to say what remains unresolved or coord_reference to plan the comparison against a still reference.",
        scene.speaker, scene.own_persona, completion, json!(deed),
    );
    let choice = ask_model(
        prompt,
        "follow_up",
        &["coord_observe", "coord_reference"],
        24,
        &mut generate,
    )?;
    let line = Engine::coordinated_comparison_reply(completion, &choice, reference.as_deref())?;
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line,
        "division":{"step":"perform","source":source,"observation":choice,"records_player_motion":true}})
    );
    let label = "Carry out the coordinated comparison";
    (checked(&text, label).as_deref() == Some("Role carried out")).then(|| {
        CreatorInterpretation::LocalModel {
            candidate: CreatorActionCandidate {
                text,
                label: label.into(),
            },
            model_profile: profile.into(),
        }
    })
}

fn aside_body<'a>(
    scene: &WayfindingScene,
    words: &'a [String],
    question: bool,
) -> Option<&'a [String]> {
    let words = match words {
        [first, rest @ ..] if first == "i" => rest,
        words => words,
    };
    let rest = match words {
        [verb, to, rest @ ..] if verb == "whisper" && to == "to" => rest,
        [how, verb, rest @ ..]
            if matches!(how.as_str(), "privately" | "confidentially")
                && (verb == "tell" || question && verb == "ask") =>
        {
            rest
        }
        [how, verb, to, rest @ ..]
            if question
                && matches!(how.as_str(), "privately" | "confidentially")
                && verb == "speak"
                && to == "to" =>
        {
            rest
        }
        _ => return None,
    };
    let name = named_parties::tokens(&scene.speaker);
    Some(match rest {
        [first, body @ ..] if first == "you" => body,
        _ => rest
            .strip_prefix(name.as_slice())
            .or_else(|| rest.strip_prefix(name.get(..1)?))?,
    })
}

fn aside_subject(scene: &WayfindingScene, draft: &str) -> Option<String> {
    let words = named_parties::tokens(draft);
    let body = aside_body(scene, &words, false)?;
    if body.first()?.as_str() != "that"
        || body.len() < 3
        || draft
            .trim_end_matches(['.', '!'])
            .contains(['?', ';', '.', '!'])
    {
        return None;
    }
    Some(body[1..].join(" "))
}

/// Ask about the prior exchange without treating the word "whisper" as a
/// request to demonstrate a sound. Only uninterrupted, co-witnessed player
/// speech is available. Never repeat a confidence to a new listener.
pub(super) fn recall_aside(
    scene: &WayfindingScene,
    draft: &str,
    private: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let words = named_parties::tokens(draft);
    let [what, did, who, rest @ ..] = words.as_slice() else {
        return None;
    };
    if (what.as_str(), did.as_str(), who.as_str()) != ("what", "did", "i")
        || draft.trim_end_matches('?').contains(['.', ';', '!', '?'])
    {
        return None;
    }
    let target = match rest {
        [verb, to, name @ ..] if verb == "whisper" && to == "to" => name,
        [verb, name @ .., how] if verb == "tell" && how == "privately" => name,
        [how, verb, name @ ..] if how == "privately" && verb == "tell" => name,
        _ => return None,
    };
    let name = named_parties::tokens(&scene.speaker);
    let to_me =
        matches!(target, [you] if you == "you") || target == name || target == name.get(..1)?;
    let heard = (private && to_me)
        .then(|| {
            scene
                .shared_cue_context
                .iter()
                .find_map(|line| aside_subject(scene, line))
        })
        .flatten();
    let line = if let Some(subject) = heard {
        let prompt = format!("Your friend asks what they told you in confidence. You heard them say {}. Remind them of these exact words, beginning with You. One sentence. Do not add to their words.", json!(subject));
        let line = utter(prompt, &mut generate)?;
        let spoken = named_parties::tokens(&line);
        if spoken.first().is_none_or(|word| word != "you")
            || !spoken.ends_with(&named_parties::tokens(&subject))
        {
            return None;
        }
        line
    } else {
        // This prompt receives no account, even as an example. Missing
        // evidence is different from permission to share a private aside.
        let prompt = if private {
            format!("You are {}. Your friend asks: {} You were not part of their conversation. Answer your friend directly. Say you didn't hear them and ask them if they want to tell you. Mention no other facts.", scene.speaker, draft)
        } else {
            format!("You are {}. A friend wants you to repeat a confidence in front of other people. Suggest speaking in private instead. Ask one short question.", scene.speaker)
        };
        let retry =
            "Ask your friend if you could speak in private. One short question. Nothing else."
                .to_owned();
        [prompt, retry].into_iter().find_map(|p| {
            let reply = utter(p, &mut generate)?;
            let lower = reply.to_lowercase().replace('’', "'");
            if lower.contains("i asked") || lower.contains("access that information") {
                return None;
            }
            let discreet = lower.contains("privat") || lower.contains("alone");
            let unknown = uncertain(&reply)
                || lower.contains("cannot confirm")
                || lower.contains("n't hear")
                || lower.contains("n't catch");
            (reply.len() <= 148 && (private && unknown || discreet)).then_some(reply)
        })?
    };
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    ))
}

/// A private statement is something to react to, not a request for an
/// account of earlier work. Only a conversational response may be saved.
pub(super) fn consider_aside(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // The address is routing, not the subject of a private question.
    // Don't turn advice into a promise, a disclosure or a second job.
    if draft.trim_end().ends_with('?') {
        if draft
            .trim_end()
            .trim_end_matches('?')
            .contains(['.', ';', '!', '?'])
        {
            return None;
        }
        let words = named_parties::tokens(draft);
        let body = aside_body(scene, &words, true)?;
        // A private opinion about the visitor's next choice may also be
        // phrased indirectly. Leave the speaker's jobs and accounts of
        // past events to the work and memory paths.
        if !body
            .iter()
            .any(|w| matches!(w.as_str(), "i" | "me" | "we" | "us"))
            || body
                .iter()
                .any(|w| matches!(w.as_str(), "you" | "did" | "was" | "were" | "have" | "had"))
        {
            return None;
        }
        // Keep case, contractions and punctuation in the visitor's own words.
        let mut previous = false;
        let (start, _) = draft
            .char_indices()
            .filter(|(_, c)| {
                let word = c.is_alphanumeric();
                let begins = word && !previous;
                previous = word;
                begins
            })
            .nth(words.len() - body.len())?;
        let question = &draft[start..];
        let shared = scene
            .division
            .as_ref()
            .filter(|r| r.step == "accept" && r.helper == scene.speaker)
            .map(|r| {
                format!(
                    "Our plan: your part is to {}. My part is to {}.",
                    r.helper_task, r.player_task
                )
            });
        let prompts = [
            format!("You are {}. {} {} I ask you in confidence: {} Give me your advice and one reason. One short sentence. No promises.", scene.speaker, scene.own_persona, shared.unwrap_or_default(), question),
            format!("In private I ask: {question} Offer one specific suggestion about my question, in under fifteen words. Speak to me directly."),
            format!("My private question is: {question} Give me your opinion and one reason. Include the choice I asked about. Speak directly to me."),
        ];
        return prompts.into_iter().find_map(|prompt| {
            let raw = utter(prompt, &mut generate)?;
            // Keep a complete reply if the model ran out of room in
            // a later sentence. Never complete a sentence on its behalf.
            let line = raw.get(..=raw.rfind(['.', '?', '!'])?)?;
            if line
                .trim_end_matches(['.', '?', '!'])
                .ends_with([',', ';', ':'])
                || spoken_question::echoes_player(question, line)
                || spoken_question::narrates_own_mind(line, &scene.speaker)
            {
                return None;
            }
            let lower = line.to_lowercase().replace('’', "'");
            if !shares_subject(line, question)
                || scene.assigns_self_as_other(line)
                || scene.unsupported_object(draft, line).is_some()
                || lower.contains("i'll ")
                || lower.contains("i will ")
                || lower.contains("promise")
            {
                return None;
            }
            Some(format!(
                "Open scene: {}",
                json!({"act":"respond","original":draft,"line":line})
            ))
        });
    }
    let subject = aside_subject(scene, draft)?;
    let prompt = format!(
        "You are {}. {} A friend takes you aside to suggest: {}. Reply privately, in your own voice. Say what you think of this particular idea and why, or ask a specific question about it. No promises or completed actions. One sentence.",
        scene.speaker, scene.own_persona, json!(subject)
    );
    let retry = format!("A friend suggests {}. What do you want to know about this? Ask one short question using a concrete detail of the suggestion.",json!(subject));
    [prompt, retry].into_iter().find_map(|p| {
        let line = utter(p, &mut generate)?;
        if !shares_subject(&subject, &line)
            || spoken_question::echoes_player(draft, &line)
            || scene.assigns_self_as_other(&line)
        {
            return None;
        }
        Some(format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"line":line})
        ))
    })
}

/// A second declaration can have a different recipient and permissions.
/// Only offer the split when the first part is independently a complete cue.
/// The reader resubmits that exact prefix through normal interpretation.
pub(super) fn separate_cue(scene: &WayfindingScene, draft: &str) -> Option<CreatorInterpretation> {
    let role = scene.division.as_ref()?;
    if role.helper != scene.speaker || draft.contains(['?', '"', '“', '”']) {
        return None;
    }
    let line = draft.trim().trim_end_matches(['.', '!']);
    let (at, mark) = line.rmatch_indices(['.', '!', ';', '\n']).next()?;
    let (cue, remaining) = line.split_at(at + mark.len());
    let cue = cue.trim_end().trim_end_matches(';');
    if !remaining
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("i ")
    {
        return None;
    }
    Engine::joint_work_motion(role, cue)?;
    Some(CreatorInterpretation::Clarification {
        candidates: vec![CreatorActionCandidate {
            label: "Send the cue first".into(),
            text: cue.into(),
        }],
        model_profile: None,
    })
}

pub(super) fn unverified_attempt(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if !scene.agreed_player_attempt {
        return None;
    }
    let role = scene.division.as_ref()?;
    let prompt = format!(
        "You are {}. Your priorities are {}. You agreed to {} and the visitor agreed to {}. Their latest words are {}. We can’t yet verify an effect. Ask one concrete question about what the visitor needs you to watch, hear or compare, without claiming either person finished, starting another job or saying what the player does.",
        scene.speaker, scene.own_persona, role.helper_task, role.player_task, json!(draft),
    );
    let line = utter(prompt, &mut generate).filter(|line| {
        line.ends_with('?') && !line[..line.len() - 1].contains(['.', '?', ';', '!'])
    })?;
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    );
    let label = "Clarify the agreed attempt";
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

/// Treat a question about a just-performed cue as feedback on the
/// accepted task, before it can be mistaken for a second assignment.
pub(super) fn listen_to_motion(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let role = scene.division.as_ref()?;
    if role.helper != scene.speaker || scene.listening_attempt.is_some() {
        return None;
    }
    let motion = Engine::listening_motion(role, draft, scene.expressive_cue.as_ref())?;
    let prompt = format!("You listened as your friend made this movement: {motion}. Say why you cannot distinguish the sound. One sentence starting I listened, but I. No numbers.");
    let retry = format!("A friend describes an attempt: {draft}. Explain why you can't confirm what sound reached you. One concise sentence in first person.");
    let last = "You have no verified sound. Say why you can't confirm what sound reached you. One concise sentence in first person.";
    for request in [prompt, retry, last.to_owned()] {
        let Some(line) = super::free_voice::spoken_reply(&scene.speaker, draft, request, generate)
            .filter(|line| {
                Engine::uncertain_listening_report(line)
                    && scene.unsupported_object(draft, line).is_none()
            })
        else {
            continue;
        };
        let wire = json!({"act":"respond","original":draft,"line":line,
            "division":{"step":"perform","source":role.source,"observation":"attend_motion","records_player_motion":true}});
        return Some(format!("Open scene: {wire}"));
    }
    None
}

pub(super) fn report_observation(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    mut preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let listening = scene.listening_attempt.is_some();
    let (source, motion) = scene
        .listening_attempt
        .as_ref()
        .or(scene.observation_attempt.as_ref())?;
    let role = scene
        .division
        .as_ref()
        .filter(|role| role.source == *source)?;
    let (limits, choices): (&str, &[&str]) = if listening {
        ("You listened as agreed. The scene cannot verify an audible count. Choose listen_answer to report uncertainty or listen_retry to suggest a wider interval in a new attempt.", &["listen_answer", "listen_retry"])
    } else {
        ("The gesture is visible. The scene supplies no measured change beyond it. Choose reference for a before/after test, position if another viewpoint needs checking, or limit to report only the visible action.", &["reference", "position", "limit"])
    };
    let prompt = format!(
        "You are {}. Your outlook: {}. You agreed to {}. The visitor actually did this: {}. Their question: {}. {limits}",
        scene.speaker, scene.disposition, role.helper_task, json!(motion), json!(draft),
    );
    let choice = ask_model(prompt, "report", choices, 22, &mut generate)?;
    let line = Engine::agreed_observation_reply(motion, &choice)?;
    let wire = json!({"act":"respond","original":draft,"line":line,
        "division":{"step":"perform","source":source,"observation":choice,"records_player_motion":true}});
    let text = format!("Open scene: {wire}");
    let label = if listening {
        "Report what the observer could hear"
    } else {
        "Report what the observer could see"
    };
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES
        && preview(&text, label).as_deref() == Some("Role carried out"))
    .then(|| CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            label: label.into(),
            text,
        },
        model_profile: profile.into(),
    })
}

/// Match only a direct cue for the speaker's accepted inspection. A proposal,
/// a question or a change of terms goes through the conversational paths.
pub(super) fn inspection_completion(scene: &WayfindingScene, draft: &str) -> Option<String> {
    let role = scene.division.as_ref()?;
    if role.helper != scene.speaker
        || role.step != "accept"
        || role.recipient.is_some()
        || role.condition.is_some()
        || draft.trim_end().ends_with('?')
        || draft
            .to_ascii_lowercase()
            .replace('’', "'")
            .contains("don't")
        || draft
            .to_ascii_lowercase()
            .split(|c: char| !c.is_alphabetic())
            .any(|word| matches!(word, "not" | "stop" | "cancel" | "instead" | "forget"))
    {
        return None;
    }
    let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
    if !Engine::explicit_work_cue(draft, task, false) {
        return None;
    }
    let (verb, object) = task.split_once(' ')?;
    if object
        .split_whitespace()
        .any(|word| matches!(word, "and" | "or" | "while" | "then"))
    {
        return None;
    }
    let past = match verb {
        "read" => "read",
        "check" => "checked",
        "inspect" => "inspected",
        _ => return None,
    };
    Some(format!(
        "I {past} {object}. I don't have a result I can confirm yet."
    ))
}

// Resolve a missing noun from the player's own explanation. A question
// about another topic must not be mined for an answer to an older turn.
fn explained_object(
    speaker: &str,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let lead = draft
        .trim()
        .split_inclusive(['.', '!', '?', ';', '\n'])
        .next()?
        .trim();
    if lead.ends_with('?') {
        return None;
    }
    let lead = lead.trim_end_matches(['.', '!', ';']);
    let lead = lead
        .rsplit_once(',')
        .filter(|(_, name)| {
            speaker
                .split_whitespace()
                .next()
                .is_some_and(|n| n.eq_ignore_ascii_case(name.trim()))
        })
        .map_or(lead, |(text, _)| text);
    let schema = json!({"type":"object","properties":{"object":{"type":"string","maxLength":72}},
        "required":["object"],"additionalProperties":false});
    let raw = generate(Generation {
        role: Role::Director,
        prompt: format!(r#"Someone is explaining what they meant by "it". Copy the shortest noun phrase naming the concrete object from their explanation. If they only asked you a question, give an empty string. Message: {}"#, json!(lead)),
        schema: Some(schema),
        max_tokens: 38,
    }).ok()?;
    let parsed = serde_json::from_str::<Value>(&raw).ok()?;
    let noun = parsed["object"].as_str()?.trim().to_lowercase();
    let text = named_parties::tokens(lead);
    let anchor = named_parties::tokens(&noun);
    (!anchor.is_empty()
        && text.windows(anchor.len()).any(|w| w == anchor.as_slice())
        && !speaker
            .to_lowercase()
            .split_whitespace()
            .any(|name| name == noun))
    .then_some(noun)
}

fn explains_carried_question(scene: &WayfindingScene, draft: &str) -> bool {
    scene.division.as_ref().is_some_and(|r| {
        r.step == "carry"
            && r.recipient.as_ref() == Some(&scene.speaker)
            && r.answer.ends_with(" it?")
            && r.answer
                .split_whitespace()
                .any(|word| matches!(word, "want" | "prefer" | "like"))
            && draft.contains(['.', ';', '!'])
            && draft.trim_end().ends_with('?')
    })
}

pub(super) fn responding_to_offer(scene: &WayfindingScene, draft: &str) -> bool {
    let Some(r) = scene.division.as_ref() else {
        return false;
    };
    if Engine::open_preference(r, &scene.speaker) || explains_carried_question(scene, draft) {
        return true;
    }
    if r.step != "carry" || r.recipient.as_ref() != Some(&scene.speaker) {
        return false;
    }
    let low = draft.to_lowercase();
    let short = low.split_whitespace().count() < 12;
    if short
        && draft.trim().ends_with('?')
        && shares_subject(draft, &r.helper_task)
        && !low.contains(" instead")
        && !low.contains(" about ")
        && low.split_whitespace().any(|word| word == "you")
        && low
            .split_whitespace()
            .any(|word| matches!(word, "would" | "want" | "prefer"))
    {
        return true;
    }
    short
        && [
            "your decision",
            "your answer",
            "your call",
            "your turn",
            "do you think",
            "would you prefer",
            "would you be willing",
            "up to you",
            "do you want to",
            "would you like to",
            "your choice",
        ]
        .iter()
        .any(|q| low.contains(q))
        && !low.contains(" about ")
        && !low.contains(" instead")
}

fn answer_offer(
    retry: bool,
    speaker: &str,
    question: &str,
    motive: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let subject = question
        .split_whitespace()
        .skip(2)
        .filter(|word| {
            word.len() > 2 && !matches!(*word, "the" | "this" | "that" | "you" | "please")
        })
        .map(|word| word.trim_end_matches('?').to_lowercase())
        .collect::<Vec<_>>();
    let focus = if retry {
        format!("Name the action and its object: {}.", subject.join(" "))
    } else {
        String::new()
    };
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!("You are {}. {} Someone asks you {}. {focus} Choose whether to help, refuse or suggest another way. Give your personal answer in one short sentence about this task. No one has acted yet. Return JSON reply.",speaker,motive,json!(question)),
        schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","pattern":"^(Yes, |No, |I would rather |I prefer |I can't |I'd rather )[a-zA-Z ,’'—-]{6,135}[.!]$"}},"required":["reply"],"additionalProperties":false})),
        max_tokens: 77,
    }).ok()?;
    let line = spoken(&raw)?;
    let lower = line.to_lowercase();
    (line.len() < 136
        && !lower.contains("already")
        && (subject.is_empty() || subject.iter().any(|term| lower.contains(term))))
    .then_some(line)
}

pub(super) fn consider(
    speaker: &str,
    performer: &str,
    task: &str,
    player: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!("Would it work for {performer} to {task} while I {player}? As {speaker}, give one practical reason in under fifteen words. Mention {performer} by name. My question was {}. Return JSON reply.",json!(draft));
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","pattern":"^[A-Z][a-zA-Z ,’'—-]{9,150}[.!?]$"}},"required":["reply"],"additionalProperties":false})),
        max_tokens: 77,
    }).ok()?;
    spoken(&raw).filter(|line| {
        let lower = line.to_lowercase().replace('’', "'");
        ![
            "agreed",
            "said yes",
            "has decided",
            "i'll",
            "i will",
            "we'll",
            "we will",
        ]
        .iter()
        .any(|w| lower.contains(w))
            && (shares_subject(line, task)
                || shares_subject(line, player)
                || lower.contains(&performer.to_lowercase()))
    })
}

/// Separate only a complete two-role proposal from its introductory
/// sentence. Both the role spans and the discarded words remain on record.
pub(super) fn replacement_parts(draft: &str) -> Option<(&str, &str)> {
    let (lead, plan) = draft.trim().split_once(['.', ';', '!', '\n'])?;
    let plan = plan.trim();
    action_and_request(plan)?;
    Some((lead, plan))
}

pub(super) fn replacement(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (lead, plan) = replacement_parts(draft)?;
    // Don't infer a clean switch if the new task still refers back
    // to an item. A failed action can never authorize its own use.
    if named_parties::tokens(plan).iter().any(|w| {
        matches!(
            w.as_str(),
            "it" | "its" | "them" | "that" | "those" | "this"
        )
    }) {
        return None;
    }
    // The plain classification prompt returned the same intent for
    // opposite requests. Give contrasting examples before extracting spans.
    let prompt = format!(
        r#"Classify request about an item. "Keep the rope." = keep. "Leave the lamp behind." = drop. "We should take the torch." = keep. "Abandon the chair." = drop. {} ="#,
        json!(format!("{lead}."))
    );
    let raw = generate(Generation {
        role: Role::Director, prompt, max_tokens: 57,
        schema: Some(json!({"type":"object","properties":{"answer":{"type":"string","maxLength":121}},"required":["answer"],"additionalProperties":false})),
    }).ok()?;
    let answer: Value = serde_json::from_str(&raw).ok()?;
    if !answer["answer"]
        .as_str()?
        .trim()
        .eq_ignore_ascii_case("drop")
    {
        return None;
    }
    interpret_plan(scene, draft, profile, None, plan, generate, preview)
}

// Preserve the original for replay. Only join a wrap at the boundary
// between two explicit jobs within the same direct question.
pub(super) fn wrapped_proposal(draft: &str, speaker: &str) -> Option<String> {
    let (left, right) = draft.trim().strip_suffix('?')?.split_once('\n')?;
    if left.contains(['?', '.', '!', ';', '"', '“', '”'])
        || right.contains(['?', '.', '!', ';', '"', '“', '”', '\n'])
    {
        return None;
    }
    let (helper, _) = Engine::simultaneous_work(draft)?;
    if helper != left.trim_end() {
        return None;
    }
    let question = match helper.split_once([',', ':']) {
        Some((who, task))
            if who.trim().eq_ignore_ascii_case(speaker)
                || speaker
                    .split_whitespace()
                    .next()?
                    .eq_ignore_ascii_case(who.trim()) =>
        {
            task.trim()
        }
        _ => helper,
    };
    addressed(question)?;
    Some(format!("{helper} {}?", right.trim_start()))
}

pub(super) fn interpret(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    checked: Option<&str>,
    generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    interpret_plan(scene, draft, profile, checked, draft, generate, preview)
}

// A player volunteering is not another character joining them. A
// reaction can discuss the idea without performing it for either party.
fn consider_volunteer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
    preview: &mut impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let task = wayfinding::volunteer_task(draft)?;
    let place = scene.current_place.as_deref().unwrap_or(&scene.here);
    let outlook = &scene.disposition;
    let ask = format!("Your colleague volunteers to {}. Scene: {place}. {outlook}. Speak to your colleague. What could they try or watch out for? Name the object and address them as you.", json!(task));
    let retry = if task
        .split_whitespace()
        .any(|w| w.eq_ignore_ascii_case("so"))
    {
        format!("A volunteer offers to {task}. Ask how they would do it in one specific question. Name the activity.")
    } else {
        format!("You have just heard a proposal: I could {task}. Ask the proposer what they want to achieve by doing that. Use their exact wording for the task. One question.")
    };
    let text = [
        (ask, r"^[^.!?*:\n]{9,147}[.?]$"),
        (retry, r"^(What|How|Why) (do you plan to|will you|could you|do you hope to) [^.!?*\n]{7,105}[?]$"),
    ].into_iter().find_map(|(prompt, pattern)| {
        let raw = generate(Generation {
            prompt,
            role: Role::Narrator,
            max_tokens: 90,
            schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","pattern":pattern}},
                "required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let line = spoken(&raw)?;
        let lower = line.to_lowercase();
        if !shares_subject(&line, task)
            || !lower.contains("you")
            || lower.contains("me to ")
            || lower.contains("your friend")
            || lower.contains("i'll ")
            || lower.contains("i will ")
            || spoken_question::echoes_player(draft, &line)
            || scene.assigns_self_as_other(&line)
            || scene.unsupported_object(draft, &line).is_some()
        {
            return None;
        }
        let text = format!("Open scene: {}", json!({"act":"respond","line":line,"original":draft}));
        (preview(&text, "Respond to the offer").as_deref() == Some("Scene conversation")).then_some(text)
    })?;
    let label = "Respond to the offer";
    Some(CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            text,
            label: label.into(),
        },
        model_profile: profile.into(),
    })
}

fn interpret_plan(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    checked: Option<&str>,
    plan: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    mut preview: impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if let Some(turn) = relay_turn(scene, draft, profile, &mut generate, &mut preview) {
        return Some(turn);
    }
    if let Some(turn) = station_turn(scene, draft, profile, checked, &mut generate, &mut preview) {
        return Some(turn);
    }
    let wrapped = wrapped_proposal(draft, &scene.speaker);
    let plan = wrapped.as_deref().unwrap_or(plan);
    let record = scene.division.as_ref();
    let context = format!(
        "You are {} at {}. Your outlook: {}. Shared scene facts: {}.",
        scene.speaker,
        scene.here,
        scene.disposition,
        json!(scene.evidence)
    );
    let mut data = json!({});
    let mut speaker = &scene.speaker;
    let words = draft.to_lowercase().replace('’', "'");
    let tokens: Vec<_> = words
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let quoted_cue = words.contains('"') || words.contains('“');
    let hazard = tokens.iter().any(|w| {
        matches!(
            *w,
            "don't"
                | "not"
                | "unless"
                | "stop"
                | "cancel"
                | "instead"
                | "forget"
                | "waited"
                | "yesterday"
        )
    }) || words.contains("don't");
    let addressed = record
        .and_then(|r| r.recipient.as_deref())
        .and_then(|n| n.split_whitespace().next())
        .is_some_and(|n| words.starts_with(&format!("{},", n.to_lowercase())));
    if let Some((source, task)) = record.and_then(|role| {
        Engine::accepted_revision(role, &scene.speaker, draft).map(|task| (role.source, task))
    }) {
        let line = confirm_own_task(&scene.speaker, &scene.disposition, task, &mut generate)?;
        let wire = json!({"act":"respond","original":draft,"line":line,"basis":draft,
            "division":{"step":"accept","source":source}});
        let text = format!("Open scene: {wire}");
        let label = "Agree to the revised role";
        if preview(&text, label).as_deref() == Some("Roles agreed") {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            });
        }
        return None;
    }
    // A checked paired performance has already had its chance. If the
    // helper, action or timing no longer matches, never perform the old duty
    // merely because one clause, considered in isolation, sounds like a cue.
    if let Some(role) =
        record.filter(|role| role.helper == scene.speaker && Engine::multipart_handoff(role, draft))
    {
        // A vague confirmation here cannot ground a subsequent “yes”.
        // Ask about the original task when the handoff is direct, private
        // and addressed to this speaker. Amended terms stay open.
        let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
        let shifted = Engine::reciprocal_task(task);
        let own = shifted.as_deref().unwrap_or(task);
        if scene.co_listeners.is_empty() && !hazard && !quoted_cue {
            // A changed gesture need not satisfy the agreed job. Keep the
            // witness's observation separate from consent to the next step.
            let pose = Engine::proposed_player_pose(draft).or_else(|| {
                let motion = Engine::coordinated_gesture(draft)
                    .or_else(|| Engine::proposed_path(draft))
                    .or_else(|| Engine::motion_at_landmark(draft))?;
                let prompt = format!(
                    "Player turn: {}. Does the player physically make a visible gesture now consistent with this observation: {}? Choose gesture for performed movement, other for a plan, reported speech, negation, pretend action or condition.",
                    json!(draft), json!(motion)
                );
                let kind = ask_model(prompt, "kind", &["gesture", "other"], 16, &mut generate)?;
                (kind == "gesture").then_some(motion)
            });
            let prompt = format!("You were going to {own}. Ask your partner if you should do exactly that now. Use the entire task in one question in the first person.");
            let retry = format!("Change this statement into a question by replacing will with should. Statement: I will {own} now. Reply with the question only.");
            for prompt in [prompt, retry] {
                if let Some(line) =
                    utter(prompt, &mut generate).filter(|s| Engine::checks_task_timing(task, s))
                {
                    if let Some(motion) = &pose {
                        let label = "Check an open agreement";
                        let wire = json!({"act":"respond","original":draft,"line":line,
                            "basis":motion,"shown_pose":motion});
                        let text = format!("Open scene: {wire}");
                        if preview(&text, label).as_deref() == Some("Scene conversation") {
                            return Some(CreatorInterpretation::LocalModel {
                                candidate: CreatorActionCandidate {
                                    text,
                                    label: label.into(),
                                },
                                model_profile: profile.into(),
                            });
                        }
                    }
                    if let Some(answer) = agreement_reply(draft, profile, &line, &mut preview) {
                        return Some(answer);
                    }
                }
            }
        }
        let prompt = format!(
            "You are {}. You agreed to {} while the visitor would {}. They now say {}. You have not done your part. Check what they want you to do now. Ask one brief practical question about the mismatch in first person, no claims or promises. JSON reply.",
            scene.speaker, json!(role.helper_task), json!(role.player_task), json!(draft)
        );
        let concrete = |s: &String| {
            super::free_voice::question(s)
                && !scene.assigns_self_as_other(s)
                && scene.unsupported_object(draft, s).is_none()
                && !super::spoken_question::echoes_player(draft, s)
        };
        let question = utter(prompt, &mut generate).filter(&concrete).or_else(|| {
            let prompt = format!(
                "You agreed to {}. They changed the plan. They say: {}. In a few words, ask if they still want you to {} or do something different. No other actions.",
                role.helper_task, json!(draft), role.helper_task
            );
            let schema = json!({"type":"object","properties":{"reply":{"type":"string",
                "pattern":r"^(Should|Shall|Could|Can) I [^.!?\n]{7,95}[?]$"}},
                "required":["reply"],"additionalProperties":false});
            let raw = generate(Generation {
                role: Role::Narrator, prompt, schema: Some(schema), max_tokens: 94,
            }).ok()?;
            spoken(&raw).filter(concrete)
        });
        if let Some(line) = question {
            let label = "Check the revised handoff";
            let wire = json!({"act":"respond","original":draft,"line":line});
            let text = format!("Open scene: {wire}");
            if preview(&text, label).as_deref() == Some("Scene conversation") {
                return Some(CreatorInterpretation::LocalModel {
                    candidate: CreatorActionCandidate {
                        text,
                        label: label.into(),
                    },
                    model_profile: profile.into(),
                });
            }
        }
        return Some(CreatorInterpretation::Clarification {
            candidates: vec![],
            model_profile: Some(profile.into()),
        });
    }
    let checked_execution = record.filter(|role| {
        let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
        role.helper == scene.speaker
            && (role.step == "accept" && role.recipient.is_none()
                || role.step == "choose" && role.choice.as_deref() == Some("accept"))
            && (scene.active_observation_prompt.is_some()
                || scene.active_helper_observation.is_some()
                || Engine::explicit_work_cue(draft, task, false)
                || Engine::explicit_work_cue(draft, task, true)
                || Engine::explicit_referenced_work_cue(draft, task)
                || Engine::explicit_brief_work_cue(draft, task))
    });
    if let Some(role) = checked_execution {
        let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
        let omits_brief_duration = Engine::explicit_brief_work_cue(draft, task);
        let inspection = inspection_completion(scene, draft);
        if inspection.is_some()
            || omits_brief_duration
            || task.contains(" and ")
            || scene.active_observation_prompt.is_some()
            || scene.active_helper_observation.is_some()
        {
            let setup = inspection
                .as_ref()
                .and_then(|_| Engine::inspection_setup_request(&role.player_task, draft));
            let verified_lookup = scene
                .active_helper_observation
                .as_ref()
                .is_some_and(|line| {
                    Engine::unmeasured_compound_report(task).as_ref() == Some(line)
                });
            let (reason, allowed): (_, &[_]) = match (inspection.is_some() || verified_lookup, setup.as_deref()) {
                (true, Some(request)) => (
                    format!("Choose postpone only if you want to ask the player to get ready first. Your request would be {request}"),
                    &["perform", "postpone"],
                ),
                (true, None) => ("The cue is clear and you have no confirmed obstacle. Carry out your own part.".into(), &["perform"]),
                (false, _) => ("Choose postpone only if a known obstacle or an open term requires waiting.".into(), &["perform", "postpone"]),
            };
            let decision = ask_model(format!(
                "{context} You already agreed to {}. The player now cues that task: {}. Choose perform to carry out your part now. {reason} Nobody else acts and no result beyond your own work has been established.",
                json!(task), json!(draft),
            ), "action", allowed, 24, &mut generate);
            if let Some(choice) = decision {
                let (line, division, outcome) = if choice == "perform" {
                    if let Some(question) = &scene.active_observation_prompt {
                        (
                            question.clone(),
                            json!({"step":"perform","source":role.source,"observation_prompt":true,"comparison_details":true}),
                            "Comparison awaiting observation",
                        )
                    } else if let Some(observation) = &scene.active_helper_observation {
                        (
                            observation.clone(),
                            json!({"step":"perform","source":role.source,"helper_observation":true}),
                            "Role carried out",
                        )
                    } else {
                        (
                            inspection.unwrap_or_else(|| {
                                Engine::work_completion_line(&role.helper_task, &role.helper)
                            }),
                            json!({"step":"perform", "source":role.source, "omits_brief_duration":omits_brief_duration}),
                            "Role carried out",
                        )
                    }
                } else {
                    (
                        setup.unwrap_or_else(|| "Give me a moment before I do my part.".into()),
                        Value::Null,
                        "Scene conversation",
                    )
                };
                let text = format!(
                    "Open scene: {}",
                    json!({"act":"respond","original":draft,"line":line,"division":division})
                );
                let label = "Follow through on the agreed actions";
                if preview(&text, label).as_deref() == Some(outcome) {
                    return Some(CreatorInterpretation::LocalModel {
                        candidate: CreatorActionCandidate {
                            label: label.into(),
                            text,
                        },
                        model_profile: profile.into(),
                    });
                }
            }
        }
    }
    let named_in_question = explains_carried_question(scene, draft);
    let clarified = if named_in_question && !hazard && !quoted_cue {
        // A listener might have missed an intervening private exchange.
        // This explanation must stand on its own for the current audience.
        Some(explained_object(&scene.speaker, draft, &mut generate)?)
    } else if let Some(r) = record.filter(|r| Engine::open_preference(r, &scene.speaker)) {
        if hazard || quoted_cue {
            return None;
        }
        let intent = ask_model(
            format!("You were asked {}. You asked for clarification: {}. The player says {}. Does this supply the missing detail? Choose clarify when they name or describe the thing you were discussing. Choose other for a new topic, action, or different question.",
                json!(r.helper_task), json!(r.answer), json!(draft)),
            "intent", &["clarify", "other"], 16, &mut generate,
        )?;
        if intent != "clarify" {
            return None;
        }
        Some(explained_object(&scene.speaker, draft, &mut generate)?)
    } else {
        None
    };
    let cue = (!hazard && !quoted_cue)
        .then(|| {
            record.and_then(|r| match r.step.as_str() {
                "choose" if clarified.is_some() => Some("choose"),
                "carry"
                    if (addressed || r.recipient.as_deref() == Some(scene.speaker.as_str()))
                        && (responding_to_offer(scene, draft)
                            || shares_subject(draft, &r.helper_task)
                            || [
                                "your answer",
                                "your choice",
                                "what do you think",
                                "what would suit",
                                "what would you like",
                                "up to you",
                                "your call",
                                "your turn",
                                "how do you want",
                            ]
                            .iter()
                            .any(|p| words.contains(p))) =>
                {
                    Some("choose")
                }
                "accept"
                    if r.helper == scene.speaker
                        && (refers_to_offer(scene, draft)
                            || [
                                "go ahead",
                                "your turn",
                                "take it from here",
                                "over to you",
                                "the floor is yours",
                                "put the question",
                                "let's hear",
                            ]
                            .iter()
                            .any(|p| words.contains(p))
                            || (tokens.contains(&"now")
                                && tokens.iter().any(|w| {
                                    matches!(
                                        *w,
                                        "ask" | "speak" | "begin" | "start" | "tell" | "show"
                                    )
                                })
                                && !work_question(draft))) =>
                {
                    Some(if r.recipient.is_some() {
                        "carry"
                    } else {
                        "perform"
                    })
                }
                _ => None,
            })
        })
        .flatten();
    let reviewing_duty = draft.contains('?')
        && ["did you ", "were you ", "have you ", "had you "]
            .iter()
            .any(|phrase| words.contains(phrase))
        && record
            .is_some_and(|r| r.helper == scene.speaker && shares_subject(draft, &r.helper_task));
    let asks_previous_role = record.is_some_and(|r| {
        let actor = r
            .speaker
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        past_question(draft, &scene.speaker)
            && tokens.contains(&actor.as_str())
            && (tokens
                .iter()
                .any(|word| matches!(*word, "do" | "doing" | "done"))
                || shares_subject(draft, &r.helper_task))
    });
    let accepts_terms = record.is_some_and(|role| {
        role.step == "counter"
            && role.helper == scene.speaker
            && role
                .condition
                .as_deref()
                .is_some_and(|line| Engine::accepts_mutual_work_condition(draft, line))
    });
    if matches!(checked, None | Some("Work still open"))
        && checked_execution.is_none()
        && !hazard
        && !quoted_cue
    {
        if let Some(turn) = consider_volunteer(scene, draft, profile, &mut generate, &mut preview) {
            return Some(turn);
        }
    }
    let returned = scene
        .returned_offer
        .as_ref()
        .filter(|_| record.is_none() && matches!(checked, None | Some("Work still open")));
    if let Some((task, None)) = returned {
        // A bare assent contains no player role. Keep it a conversation.
        let prompt = format!("{context} You offered to {}. The visitor agreed. Ask them one short, practical question about this task before you act. Mention the object. Nothing has happened yet.", json!(task));
        let line = utter(prompt, &mut generate).filter(|s| {
            free_voice::question(s) && shares_subject(s, task) && !scene.assigns_self_as_other(s)
        })?;
        let text = format!(
            "Open scene: {}",
            json!({"act":"respond","original":draft,"line":line})
        );
        let label = "Discuss the offer";
        return (preview(&text, label).as_deref() == Some("Scene conversation")).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    text,
                    label: label.into(),
                },
                model_profile: profile.into(),
            }
        });
    }
    let sequential = sequential_roles(plan).is_some() || action_and_request(plan).is_some();
    let proposal = if sequential {
        Some(terms(plan, scene, &mut generate)?)
    } else if accepts_terms || cue.is_some() || reviewing_duty || checked_execution.is_some() {
        None
    } else if let Some((task, Some(player))) = returned {
        Some((task.clone(), player.clone(), None))
    } else if let Some(plan) = &scene.suggested_performer {
        Some((
            plan.request()?,
            plan.player.clone(),
            Some(plan.performer.clone()),
        ))
    } else {
        terms(
            Engine::work_request(wrapped.as_deref().unwrap_or(draft), &scene.speaker),
            scene,
            &mut generate,
        )
    };
    if let Some((helper, _, _)) = proposal.as_ref() {
        if returned.is_none() && !sequential && condition_only(plan, helper, &mut generate) {
            let prompt = format!("You are {}. {} Your friend offers: {}. Tell them whether that would help you and why. Speak directly in one short sentence. They haven't done it yet, and you haven't taken on any work.", scene.speaker,scene.own_persona,json!(draft));
            let retry = format!("Your friend is offering to help. They ask whether you need their help. Here is what THEY would do: {}. Answer in one short sentence. Say how this would affect you or what you would prefer them to do.", json!(draft));
            let line = [prompt, retry].into_iter().find_map(|request| {
                utter(request, &mut generate).filter(|s| {
                    !spoken_question::echoes_player(draft, s)
                        && !scene.assigns_self_as_other(s)
                        && scene.unsupported_object(draft, s).is_none()
                })
            })?;
            let text = format!(
                "Open scene: {}",
                json!({"act":"respond","line":line,"original":draft})
            );
            let label = "Respond to the offer";
            return (preview(&text, label).as_deref() == Some("Scene conversation")).then(|| {
                CreatorInterpretation::LocalModel {
                    candidate: CreatorActionCandidate {
                        text,
                        label: label.into(),
                    },
                    model_profile: profile.into(),
                }
            });
        }
    }
    let mut next = if sequential {
        "negotiate".to_owned()
    } else if accepts_terms {
        "accept".to_owned()
    } else if checked_execution.is_some() {
        "perform".to_owned()
    } else if let Some(act) = cue {
        act.to_owned()
    } else if proposal.is_some() {
        "negotiate".to_owned()
    } else if reviewing_duty || asks_previous_role || work_question(draft) {
        "recall".to_owned()
    } else if let Some(r) = record {
        let choices = match r.step.as_str() {
            "counter" => vec!["ordinary", "negotiate", "recall"],
            // A request for information is not a cue to address someone
            // else. Explicit instructions (including indirect ones) have
            // already been considered above. Keep the third party out of
            // guesses by the late conversation classifier.
            "accept"
                if r.recipient.is_some()
                    && super::opening_question::question_for_speaker(&scene.speaker, draft)
                        .is_some_and(|q| {
                            let lower = q.to_lowercase();
                            let mut parts = lower.split_whitespace();
                            matches!(
                                parts.next(),
                                Some("when" | "who" | "where" | "why" | "which" | "what" | "how")
                            ) && !lower.contains([',', ':', '"'])
                                && !parts.any(|w| matches!(w, "and" | "then"))
                        }) =>
            {
                vec!["ordinary", "recall"]
            }
            "accept" => vec![
                "ordinary",
                if r.recipient.is_some() {
                    "carry"
                } else {
                    "perform"
                },
                "recall",
            ],
            "carry" => vec!["ordinary", "choose", "recall"],
            "choose" if r.choice.as_deref() == Some("accept") => {
                vec!["ordinary", "perform", "recall"]
            }
            _ => vec!["ordinary", "recall"],
        };
        let prompt=format!("Conversation so far: {}. New player message: {}. Classify ONLY the new message. ordinary = changing subject, moving, new goal or unrelated conversation. negotiate = discussing the prior terms. carry = cue helper to put their real question to the other person now. perform = cue agreed work now. choose = invite the recipient's own answer to the question already put. recall = asks for an account of the work. Choose from {}.",json!(r),json!(draft),json!(choices));
        let act = ask_model(prompt, "act", &choices, 14, &mut generate)?;
        if act == "recall" && tokens.len() > 4 && !past_question(draft, &scene.speaker) {
            // A quoted agreement can bias the director toward repeating it.
            // Let it read a substantive new turn on its own. Short elliptical
            // follow-ups still need the context from the first reading.
            let intent = ask_model(format!(
                "A visitor says {}. What should the listener respond to? action = the visitor is doing something, idea = a suggestion about what to do, report = the visitor wants to recall past events, other = conversation. Classify.",
                json!(draft)
            ), "focus", &["idea", "action", "report", "other"], 15, &mut generate)?;
            if intent != "report" {
                return None;
            }
        }
        act
    } else {
        return None;
    };
    // The conversational reading knows who volunteered. For an
    // objectless direction, bind its proposed action to that helper
    // only. The engine also checks for competing witnessed duties.
    let checked_execution = checked_execution.or_else(|| {
        record.filter(|r| {
            next == "perform"
                && !hazard
                && r.step == "accept"
                && r.helper == scene.speaker
                && r.recipient.is_none()
                && Engine::visual_duty_reference(draft, &r.helper_task)
        })
    });
    if next == "ordinary" || next == "perform" && checked_execution.is_none() {
        return None;
    }
    let mut background = String::new();
    if let Some((helper, player, to)) = &proposal {
        data = json!({"helper_task":helper,"player_task":player,"recipient":to});
        background =
            format!("Your proposed part: {helper}. The player retains this part: {player}.");
    } else if let Some(r) = record {
        data["source"] = json!(r.source);
        if accepts_terms {
            data["confirm_mutual_condition"] = json!(true);
        }
        background=format!("Helper {} was asked to {}. Player's part: {}. The latest witnessed stage is {}: {} said {}. Recipient: {}. Last recorded condition: {}.",r.helper,r.helper_task,r.player_task,r.step,r.speaker,json!(r.answer),json!(r.recipient),json!(r.condition));
    }
    if next == "negotiate" {
        next=ask_model(format!("{context} {background} The player says {}. Decide if the division suits you. accept = agree to your part; counter = give a specific change you need; decline = turn the role down.",json!(draft)),"decision",&["accept","counter","decline"],14,&mut generate)?;
    }
    let mut plain = false;
    let instruction=match next.as_str(){
        "accept"=>"Agree to YOUR task only. Start 'I will' and say what you will do. The player's task stays theirs. You cannot answer for anyone else.",
        "counter"=>"State one concrete change or condition on your taking this role. Say what you would do if they agree.",
        "decline"=>"Decline your part in first person and give a reason. Do not take the job.",
        "carry" if !record?.recipient_here=>{plain=true;"The recipient is at a different place. Say where you have to be before you can speak to them; do not say you asked them."},
        "carry"=>"Ask the recipient the question right now in direct speech, ending with a question mark. Address them as 'you'. Do not promise to ask in the future or decide for them.",
        "choose"=>{
            let r=record?;speaker=r.recipient.as_ref()?;
            "Answer the actual question put to you. For an invitation you may accept, decline or suggest another choice. For a question about your work, give the information you know or say what you would need to check. Do not invent measurements or speak for the player."
        },
        "perform"=>"Describe the agreed part you have just performed in first person, in one concrete sentence. Do not promise a future act, imply another person's consent, or claim a change of custody.",
        "recall"=> "Answer the question using only the latest witnessed stage. Quote a few words you heard. An offer to ask is no proof the question reached its recipient. If you heard no relevant exchange, say that plainly. Avoid unrelated recollections.",
        _=>return None,
    };
    let personal = if next == "choose" {
        format!(
            "You are {} at {}. {} Someone just asked you: {}.",
            speaker,
            scene.here,
            if speaker == &scene.speaker {
                context.as_str()
            } else {
                "You can answer from your own preferences and the offer you just heard."
            },
            json!(record?.answer)
        )
    } else {
        format!(
            "{context} {background} Current evidenced recipient location: {}.",
            json!(record.and_then(|r| r.recipient_location.as_ref()))
        )
    };
    // For an accepted job the decision already considered both parties' terms.
    // Give the speaker their own clause to voice; repeating both clauses makes
    // a small model turn "while I..." into an undertaking by the wrong person.
    let own_task = proposal
        .as_ref()
        .map(|p| p.0.as_str())
        .or_else(|| record.map(|r| r.helper_task.as_str()));
    for retry in 0..3 {
        let prompt = format!(
            "{personal}\nPlayer: {}\n{instruction} Give only one short, natural spoken reply. {}",
            json!(draft),
            if retry == 1 {
                "Make the stage explicit. Answer in your own voice."
            } else {
                ""
            }
        );
        let (subject, opening) = question_subject(
            own_task.unwrap_or(draft),
            record.and_then(|r| r.recipient.as_deref()).unwrap_or(""),
        );
        let spoken_subject = if let Some(rest) = subject.strip_prefix(opening) {
            let rest = rest.trim_start();
            ["his ", "her ", "their "]
                .iter()
                .find_map(|pronoun| rest.strip_prefix(pronoun))
                .map(|remainder| format!("{opening} your {remainder}"))
        } else {
            None
        };
        let subject = spoken_subject.as_deref().unwrap_or(subject);
        // The invitation itself is the promised act. Its recipient
        // decides whether to take the role, not whether we should ask.
        // Keep this at generation time so old transcripts still replay.
        let invitation = (next == "carry" && !plain)
            .then(|| {
                let task = own_task?;
                let (verb, target) = task.split_once(' ')?;
                // Both forms delegate a request, not the recipient's answer.
                // Require the named recipient directly before the infinitive.
                if !verb.eq_ignore_ascii_case("invite") && !verb.eq_ignore_ascii_case("ask") {
                    return None;
                }
                let name = record?.recipient.as_deref()?;
                [name, name.split_whitespace().next()?]
                    .into_iter()
                    .find_map(|who| {
                        target
                            .get(..who.len())?
                            .eq_ignore_ascii_case(who)
                            .then_some(())?;
                        let role = target.get(who.len()..)?.strip_prefix(" to ")?;
                        (!role.is_empty()).then_some(role)
                    })
            })
            .flatten();
        let personal_request = invitation.is_none()
            && next == "carry"
            && !plain
            && own_task.is_some_and(|task| task.starts_with("ask ") && task.contains(" to "))
            && opening == "Would you";
        let destination = record
            .filter(|_| next == "carry" && plain)
            .and_then(|r| r.recipient_location.as_deref());
        // Preserve the interrogative and any intervening noun phrase.
        // Only shift an embedded subject, never another named person.
        let addressed_subject = subject
            .strip_prefix(opening)
            .filter(|_| next == "carry" && !plain)
            .and_then(|body| {
                let words: Vec<_> = body.split_whitespace().collect();
                let at = words
                    .iter()
                    .position(|p| matches!(*p, "she" | "he" | "they"))?;
                let modifiers = &words[..at];
                if at > 4
                    || words.get(at + 1).is_none()
                    || modifiers.iter().any(|word| {
                        word.chars().next().is_some_and(char::is_uppercase)
                            || matches!(*word, "you" | "and" | "if" | "when" | "because")
                    })
                {
                    return None;
                }
                Some((
                    words[at],
                    std::iter::once(opening)
                        .chain(modifiers.iter().copied())
                        .collect::<Vec<_>>()
                        .join(" "),
                ))
            });
        let indirect = addressed_subject.is_some();
        let asks_preference = next == "choose"
            && record.is_some_and(|r| {
                let text = r.answer.to_lowercase();
                text.split_whitespace().any(|w| w == "you")
                    && text
                        .split_whitespace()
                        .any(|w| matches!(w, "want" | "prefer" | "like"))
            });
        let prompt = if let Some((pronoun, _)) = addressed_subject
            .as_ref()
            .filter(|_| retry == 0 && !subject.ends_with(" it"))
        {
            format!("Turn this indirect query into a question asked directly to the person involved. Use you instead of {pronoun}: {subject}. Only the question.")
        } else if indirect && (retry > 1 || subject.ends_with(" it")) {
            format!(
                r#"Rewrite dialogue in second person. Example: "how she likes it" becomes "How do you like it?" Now: "{subject}". Write just the question."#
            )
        } else if indirect {
            format!("You are speaking to one person about their own preference. Ask them directly {subject}. Rewrite that indirect question in second person, using you. Only the question.")
        } else if let Some(place) = destination {
            let person = record?.recipient.as_deref()?;
            format!("You are {speaker}. You promised to speak to {person} but they are absent. They are at {place}. In one sentence tell me where we would need to go to ask them. Name the place. No one has gone yet. Do not answer for them.")
        } else if let Some(role) = invitation {
            if retry == 0 {
                format!("As {speaker}, invite the person in front of you to {}. Ask them directly if they want to do it. Use the exact activity and one short question.", json!(role))
            } else {
                format!("Ask a friend: Would you like to ...? Complete the question with this action: {}. Return only the direct question.", json!(role))
            }
        } else if personal_request {
            let opening = if subject.split_whitespace().count() == 1 {
                "Would you please"
            } else {
                "Would you"
            };
            format!("You are asking someone else to do a job. Put this exact task after {opening:?} and add a question mark: {}. One simple question, no extra tasks.", json!(subject))
        } else if next == "carry" && !plain {
            if retry == 0 {
                format!("Dialogue-writing exercise. Write a short natural spoken question about {:?} using the opening {:?}. Speak directly to the person who can answer. Output the whole question and end with a question mark.",subject,opening)
            } else {
                format!("{} is speaking directly to {}. Their question concerns {:?}. Write what they ask, beginning {:?}. Address this person as you. Keep the actual subject of the question.",scene.speaker,json!(record?.recipient),subject,opening)
            }
        } else if let Some(object) = &clarified {
            let question = &record?.helper_task;
            let noun = object.strip_prefix("the ").unwrap_or(object);
            let resolved = question.replace(" it?", &format!(" the {noun}?"));
            if retry == 0
                && question.to_ascii_lowercase().starts_with("where ")
                && !draft
                    .to_lowercase()
                    .split_whitespace()
                    .any(|word| word == "or")
            {
                format!("A visitor at {} asks you: {} Tell them where the {noun} should go. One short spoken reply in the first person. You are {speaker}.", scene.here, json!(resolved))
            } else if retry < 2 {
                format!("As {speaker}, answer your friend’s question {} in one short sentence. Your friend explains: {}. Express a preference or concern, naming the object. Speak for yourself. No actions or stage directions.", json!(resolved), json!(draft))
            } else {
                format!("A friend asks you: {} They meant the {object}. Speak as {speaker} at {}. Give your preference for the {object} in one first person sentence. Include its name. You can disagree or wait.", json!(question), scene.here)
            }
        } else if asks_preference && record?.answer.ends_with(" it?") {
            format!(
                r#"A friend asks "{}" without naming the object. Ask your friend what "it" refers to, in one short question. Don't guess."#,
                record?.answer
            )
        } else if asks_preference && retry > 0 {
            format!(
                r#"Speak for yourself, not the person asking. They asked you: "{}". Give your own preference, you can also suggest a different idea or hold off. Include the object in your answer. One short spoken sentence, no narration."#,
                record?.answer
            )
        } else if asks_preference {
            format!("You are {speaker}. {} Someone asks you {}. Reply in the first person with your own preference, a different idea or a reason to wait. Mention the object or choice. Nothing has been done yet. One short spoken sentence.", if speaker == &scene.speaker { &scene.disposition } else { "" }, json!(record?.answer))
        } else if next == "choose" {
            let q = &record?.answer;
            if retry > 0 && opening != "Would you like" && opening != "Would you" {
                format!("Speak as {}. The question is {:?}. You have no definite answer yet. Say what you still need to check about {:?} before giving one. Begin 'I need to check' or 'I cannot tell yet'. The response is your own short line of dialogue.",speaker,q,subject)
            } else if opening == "Would you like" || opening == "Would you" {
                format!("Someone asks you: {} You are {} and you get to choose. Give your own answer in first person. You may accept, prefer to stay, suggest something different, or decline. Do not speak for anyone else. Reply in one short sentence like a person speaking.",json!(q),speaker)
            } else {
                format!("You are {}. Your colleague asks you: {}. Your documented observations: {}. Answer the specific question in first person as you would at work. If you cannot give an exact answer based on those observations, say what you still need to check. Do not invent a number, narrate the setting, or decide someone else's job.",speaker,json!(q),if speaker==&scene.speaker{json!(scene.evidence)}else{json!([])})
            }
        } else if next == "perform" {
            let role = checked_execution?;
            let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
            // A bare verb can also be the name of an object. Repair it as
            // an action without adding a tool the speaker never needed.
            if retry > 0 && Engine::short_adverbial_task(task) {
                format!("Rewrite 'I will {task}.' as a completed action. Use just three words: I, a past-tense verb, and the same adverb. No more.")
            } else if retry > 0 && task.split_whitespace().count() == 1 {
                if retry == 1 {
                    format!("Rewrite 'I will {task}.' as a completed action in simple past tense. Answer with I and one verb. No object.")
                } else {
                    format!("Yesterday I did this action: {task}. Conjugate the verb in a two-word sentence beginning with I. Return just that past-tense sentence.")
                }
            } else if retry == 0 {
                format!("You just finished this task: {}. Say what you did in one sentence, in the past tense. Start with I.", json!(task))
            } else {
                format!("The job is {}. Write the past tense after I. Use the same pronoun and preposition. Keep every action in order. State no further result.", json!(task))
            }
        } else if next == "recall" {
            if let Some(r) = record {
                let lead = if scene.speaker == r.speaker {
                    "I said".to_owned()
                } else {
                    format!("I heard {} say", r.speaker)
                };
                format!("Write one line as {} answering what you personally heard. The player's question is {}. You witnessed this exact statement: {}. Start your answer with {:?} and repeat the exact statement. Do not add subsequent events or a different character's reply. {}",scene.speaker,json!(draft),json!(r.answer),lead,if retry>0{"Keep the exact words unchanged."}else{""})
            } else {
                format!("You are {}. You have no witnessed answer to the player's question {}. Say that plainly in first person. Begin 'I haven't heard' or 'I don't know'.",scene.speaker,json!(draft))
            }
        } else {
            prompt
        };
        let asked_to_act = next == "choose"
            && record.is_some_and(|r| {
                let q = r.answer.to_ascii_lowercase();
                ["would you ", "could you ", "will you ", "can you "]
                    .iter()
                    .any(|p| q.starts_with(p))
                    && !q.contains("tell me")
                    && !q.contains("tell us")
                    && scene.carried_job
            });
        let completed = checked_execution
            .filter(|r| next == "perform" && r.recipient.is_none())
            .and_then(|r| {
                Engine::reciprocal_task(Engine::work_action_for_helper(&r.helper_task, &r.helper))
            });
        let line = if let Some(expected) = completed {
            let prompt = format!("In dialogue change \"I will {expected}.\" to the simple past. Say only what you did. Keep the same recipient and object.");
            if retry == 0 {
                utter(prompt, &mut generate)
            } else {
                // Only repair the reference after unrestricted generation
                // changed it. The model must supply the action, and the engine
                // must still verify the verb, pronouns and the whole agreement.
                let (_, tail) = expected.split_once(' ')?;
                if !tail
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '-')
                {
                    continue;
                }
                let pattern = format!("^I [A-Za-z-]{{2,22}} {tail}[.!]$");
                let schema = json!({"type":"object","additionalProperties":false,
                    "properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"]});
                let raw = generate(Generation {
                    role: Role::Narrator,
                    prompt,
                    schema: Some(schema),
                    max_tokens: 60,
                })
                .ok()?;
                spoken_with_minimum(&raw, 3)
            }
        } else if let Some(role) = invitation {
            // Let the model phrase the invitation freely. If it starts
            // negotiating a second relay instead, keep the role verbatim
            // and generate just the direct question around it.
            if retry == 0
                || !role
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '-'))
            {
                utter_with_minimum(prompt, 3, &mut generate)
            } else {
                let pattern = format!("^[A-Z][a-z]{{1,8}} you [a-z ]{{0,24}}{role}[?]$");
                let schema = json!({"type":"object","additionalProperties":false,
                    "properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"]});
                let raw = generate(Generation {
                    role: Role::Narrator,
                    prompt,
                    schema: Some(schema),
                    max_tokens: 60,
                })
                .ok()?;
                spoken_with_minimum(&raw, 3)
            }
        } else if asked_to_act {
            let motive = if speaker == &scene.speaker {
                scene.disposition.as_str()
            } else {
                ""
            };
            answer_offer(retry > 0, speaker, &record?.answer, motive, &mut generate)
        } else if next == "accept"
            && retry < 2
            && proposal
                .as_ref()
                .is_some_and(|(_, _, recipient)| recipient.is_none())
            && Engine::reciprocal_task(own_task?).is_some()
        {
            voice_reciprocal(speaker, own_task?, retry, &mut generate)
        } else if next == "accept" && sequential && retry == 0 {
            let task = own_task?;
            utter(format!("You are {speaker}. {} Your new part is {}. Tell me in a single short sentence what you will do. Keep that exact action. Leave everyone else's decision open.", scene.disposition, json!(task)), &mut generate)
                .filter(|line| line.to_lowercase().trim_end_matches(['.', '!']).ends_with(&task.to_lowercase()))
        } else if next == "accept" && sequential && !Engine::signal_choice(own_task?) {
            let task = own_task?;
            utter(format!("Promise to {}. Tell the other person your part. Start with I will, keeping every condition. One short sentence.", json!(task)), &mut generate)
                .filter(|line| line.to_lowercase().trim_end_matches(['.', '!']).ends_with(&task.to_lowercase()))
                .or_else(|| confirm_own_task(speaker, &scene.disposition, task, &mut generate))
        } else if next == "accept" {
            let task = own_task?;
            if retry < 2
                && (task.split_whitespace().count() == 1 || Engine::short_adverbial_task(task))
            {
                let prompt = format!("You are {speaker}. {} Your decision is to {}. Say yes in your own voice in the first person. Include that exact task at the end. Nothing else. Use fewer than seven words.", scene.disposition, json!(task));
                utter_with_minimum(prompt, 2, &mut generate).filter(|line| {
                    // A second sentence may add another commitment or
                    // give the player an order instead of accepting.
                    let lower = line.to_lowercase();
                    let Some(lead) = lower
                        .trim_end_matches(['.', '!'])
                        .strip_suffix(&task.to_lowercase())
                    else {
                        return false;
                    };
                    lead.ends_with(' ')
                        && !lead.contains(['.', '?', '!', ';', ':', '\n'])
                        && lead.split_whitespace().count() <= 4
                        && lead
                            .split_whitespace()
                            .any(|s| s == "i" || s.starts_with("i'") || s.starts_with("i’"))
                })
            } else {
                confirm_own_task(speaker, &scene.disposition, task, &mut generate)
            }
        } else if next == "perform" && retry == 2 && Engine::is_visual_inspection(own_task?) {
            // After two rejected reports keep the whole object phrase.
            // In particular a demonstrative can point to a different item.
            // The model still inflects the verb and the engine must match it.
            repair_modifier(own_task?, &mut generate).or_else(|| utter(prompt, &mut generate))
        } else if next == "perform" && Engine::short_adverbial_task(own_task?) {
            let task = own_task?;
            let (_, adverb) = task.split_once(char::is_whitespace)?;
            let answer = if retry < 2 || !adverb.chars().all(|c| c.is_ascii_alphabetic()) {
                utter_with_minimum(prompt, 3, &mut generate)
            } else {
                repair_modifier(task, &mut generate)
            };
            answer.filter(|line| Engine::complete_short_report(task, line))
        } else if next == "perform" && own_task?.split_whitespace().count() == 1 {
            // A complete report of an intransitive action can be just
            // pronoun and verb. It must still pass the agreed-work check.
            utter_with_minimum(prompt, 2, &mut generate)
                .filter(|line| line.split_whitespace().count() == 2)
        } else {
            utter(prompt, &mut generate)
        };
        let Some(line) = line else {
            continue;
        };
        // A literal quotation may have a straight single quote on each
        // side. Only normalize the wrapper around a byte-exact witnessed
        // statement. Pass the attribution and the full answer through the
        // existing host checks; never rewrite contractions within them.
        let line = if let Some(role) = record.filter(|r| next == "recall" && !r.answer.is_empty()) {
            let quoted = format!("'{}'", role.answer);
            if let Some(intro) = line.strip_suffix(&quoted) {
                format!("{intro}“{}”", role.answer)
            } else if let Some(intro) = line.strip_suffix(&format!("'{}.'", role.answer)) {
                // Qwen supplied a sentence stop inside its quote. Keep the
                // witnessed span exact, including any internal apostrophes.
                format!("{intro}“{}.”", role.answer)
            } else {
                line
            }
        } else {
            line
        };
        if next == "perform" {
            let role = checked_execution?;
            let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
            // The engine must still reopen earlier literal account records.
            // On a new reply insist on the verified speaker perspective.
            if role.recipient.is_none() && Engine::reciprocal_report(&line, task) == Some(false) {
                continue;
            }
        }
        if addressed_subject.as_ref().is_some_and(|(_, head)| {
            !line.to_lowercase().starts_with(&head.to_lowercase())
                || !line
                    .split_whitespace()
                    .any(|w| w.eq_ignore_ascii_case("you"))
                || line.contains('*')
        }) {
            continue;
        }
        if let Some(place) = destination {
            let lower = line.to_lowercase();
            if !lower.contains(&place.to_lowercase())
                || lower.contains("already")
                || lower.contains("i asked")
                || lower.contains("i went")
            {
                continue;
            }
        }
        if let Some(role) = invitation {
            let lower = line.trim_end_matches('?').to_lowercase();
            if !lower
                .strip_suffix(&role.to_lowercase())
                .is_some_and(|head| {
                    head.ends_with(' ')
                        && head.split_whitespace().any(|word| word == "you")
                        && !head
                            .split_whitespace()
                            .any(|word| matches!(word, "me" | "i" | "ask" | "invite" | "not"))
                })
            {
                continue;
            }
        }
        if personal_request {
            let lower = line.to_lowercase();
            if !["would you ", "will you ", "could you ", "can you "]
                .iter()
                .any(|prefix| {
                    lower.strip_prefix(prefix).is_some_and(|tail| {
                        tail.trim_start_matches("please ")
                            .starts_with(&subject.to_lowercase())
                    })
                })
            {
                continue;
            }
        }
        if next == "carry" && !plain && (!line.ends_with('?') || !shares_subject(&line, subject)) {
            continue;
        }
        if next == "choose" && !asked_to_act {
            let l = line.to_lowercase();
            let first = speaker
                .split_whitespace()
                .next()
                .unwrap_or(speaker)
                .to_lowercase();
            if l.starts_with(&format!("{first} ")) || l.starts_with("the ") && !l.contains(" i ") {
                continue;
            }
            if !matches!(
                opening,
                "Would you like" | "Would you like to" | "Would you"
            ) {
                let clarification =
                    asks_preference && record?.answer.ends_with(" it?") && line.ends_with('?');
                if let Some(object) = &clarified {
                    if line.contains(['?', '[', ']']) || !shares_subject(&line, object) {
                        continue;
                    }
                } else if !clarification
                    && (asks_preference || !uncertain(&line))
                    && !shares_subject(&line, subject)
                {
                    continue;
                }
                let known = scene.evidence.join(" ").to_lowercase();
                if line.split(|c: char| !c.is_alphanumeric()).any(|w| {
                    (w.chars().any(|c| c.is_ascii_digit())
                        || [
                            "two", "three", "four", "five", "ten", "fifteen", "twenty", "thirty",
                            "half",
                        ]
                        .contains(&w))
                        && !known.contains(w)
                }) {
                    continue;
                }
            }
        }
        let stage = if next == "accept" && Engine::mutual_work_condition(&line) {
            "counter"
        } else {
            next.as_str()
        };
        let line = if let Some((trial, surface)) = scene
            .reference_with_roles
            .as_ref()
            .filter(|_| proposal.is_some() && matches!(stage, "accept" | "counter" | "decline"))
        {
            data["reference_trial"] = json!(trial);
            format!("{line} {}", Engine::reference_for_agreement(surface))
        } else if let Some(reference) = scene.reference_to_keep.as_ref().filter(|_| {
            stage == "accept"
                && (proposal.is_some() || accepts_terms)
                && proposal
                    .as_ref()
                    .is_none_or(|(_, _, recipient)| recipient.is_none())
        }) {
            data["reference_from"] = json!(reference.proposed_at);
            format!("{line} {}", Engine::kept_reference_line(&reference.surface))
        } else {
            line
        };
        // Say both parts when accepting a conditional division, without
        // taking over the player's part or claiming either has happened.
        let line = match &proposal {
            Some((_, player, _))
                if stage == "accept"
                    && words.contains(" if i ")
                    && !player.split_whitespace().any(|w| {
                        matches!(
                            w.to_ascii_lowercase().as_str(),
                            "i" | "my" | "me" | "your" | "you" | "mine" | "yours"
                        )
                    }) =>
            {
                format!("{line} Your part is to {player}.")
            }
            _ => line,
        };
        let mut wire = json!({"act":"respond","original":draft,"line":line,"basis":draft});
        if action_and_request(draft).is_some()
            && scene.expressive_cue.as_ref().is_some_and(|cue| {
                cue.reply == locallore::engine::CueReply::React
                    && cue.recalled.is_none()
                    && cue.stage.is_none()
            })
            && proposal.is_some()
        {
            data["paired_gesture"] = json!(true);
        }
        if !plain {
            data["step"] = json!(stage);
            if stage == "carry" {
                data["checked_floor"] = json!(true);
                data["checked_addressee"] = json!(true);
            }
            if stage == "accept" {
                data["honor_visit_terms"] = json!(true);
            }
            wire["division"] = data.clone();
        }
        let title = match stage {
            "accept" => "Roles agreed",
            "counter" => "Role terms open",
            "decline" => "Role declined",
            "carry" if plain => "Scene conversation",
            "carry" => "Question carried",
            "choose" => "Recipient answered",
            "perform" => "Role carried out",
            "recall" => "Work account",
            _ => return None,
        };
        let label = match next.as_str() {
            "recall" => "Ask what they heard",
            "carry" => "Give the helper the floor",
            "choose" => "Hear the recipient's choice",
            "perform" => "Follow through",
            _ => "Negotiate the division of work",
        };
        let text = format!("Open scene: {wire}");
        let accepted = preview(&text, label).as_deref() == Some(title);
        let repair = || {
            // Keep the model's own invitation, but quote the agreed role
            // instead of its paraphrase. This also drops invented context
            // that was never authorized for a third listener.
            if next != "carry" || plain || !line.ends_with('?') {
                return None;
            }
            let role = Engine::delegated_role(own_task?, record?.recipient.as_deref()?)?;
            let action = role.split_whitespace().next()?;
            let at = line
                .split_whitespace()
                .position(|w| w.eq_ignore_ascii_case(action))?;
            let lead = line.split_whitespace().take(at).collect::<Vec<_>>();
            if !(2..=5).contains(&at)
                || !lead[1].eq_ignore_ascii_case("you")
                || !lead.iter().all(|s| s.chars().all(char::is_alphabetic))
                || lead.iter().any(|s| s.eq_ignore_ascii_case("not"))
            {
                return None;
            }
            let mut offer = wire.clone();
            offer["line"] = json!(format!("{} {role}?", lead.join(" ")));
            Some(format!("Open scene: {offer}"))
        };
        if let Some(text) = accepted
            .then_some(text)
            .or_else(|| repair().filter(|fixed| preview(fixed, label).as_deref() == Some(title)))
        {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    label: label.into(),
                    text,
                },
                model_profile: profile.into(),
            });
        }
    }
    if checked_execution.is_some() {
        // Without an accepted account, leave the duty open and retain the cue.
        return Some(CreatorInterpretation::Clarification {
            candidates: vec![],
            model_profile: Some(profile.into()),
        });
    }
    // A private cue that could not safely become an outward question
    // must not leave the player with the impression it was delivered.
    if next == "carry" && scene.needs_recipient_in_audience {
        let recipient = record?.recipient.as_ref()?;
        let first = recipient.split_whitespace().next()?.to_lowercase();
        let prompt=format!("You are {}. You and the player are speaking privately. {} has not heard your question. Ask the PLAYER whether to bring {} into this conversation. Do not ask the recipient the original question.",scene.speaker,recipient,recipient);
        if let Some(line) = utter(prompt, &mut generate) {
            let l = line.to_lowercase();
            if l.contains(&first)
                && line.ends_with('?')
                && ["include", "join", "bring", "hear us", "invite"]
                    .iter()
                    .any(|k| l.contains(k))
            {
                let label = "Ask whether to include the recipient";
                let text = format!(
                    "Open scene: {}",
                    json!({"act":"respond","original":draft,"line":line,"basis":draft})
                );
                if preview(&text, label).as_deref() == Some("Scene conversation") {
                    return Some(CreatorInterpretation::LocalModel {
                        candidate: CreatorActionCandidate {
                            label: label.into(),
                            text,
                        },
                        model_profile: profile.into(),
                    });
                }
            }
        }
        return Some(CreatorInterpretation::Clarification {
            candidates: vec![],
            model_profile: Some(profile.into()),
        });
    }
    None
}

#[cfg(test)]
mod named_account_tests {
    use super::*;
    use locallore::engine::NamedDutyAccount;

    #[test]
    fn comparison_keeps_the_players_choice_and_does_not_let_the_model_pick_evidence() {
        let account = locallore::engine::AccountComparison {
            title: "Player judgment",
            lines: ["You trust Jo.".into(), "You're going with Jo.".into()],
            sources: vec![4, 7],
        };
        let draft = "On second thought, I believe Jo.";
        let (text, source) = compare_accounts(&account, "Mira", draft, |request| {
            assert_eq!(
                request.schema.unwrap()["properties"]["answer"]["enum"],
                json!(["0", "1"])
            );
            Ok(r#"{"answer":"1"}"#.to_owned())
        })
        .unwrap();
        let wire: Value = serde_json::from_str(text.strip_prefix("Open scene: ").unwrap()).unwrap();
        assert_eq!(wire["line"], account.lines[1]);
        assert_eq!(wire["original"], draft);
        assert_eq!(source, Some(4));
        assert_eq!(
            wire["division"],
            json!({"step":"compare_accounts","source":4})
        );
        for bad in ["{}", r#"{"answer":"Jo"}"#, r#"{"answer":"2"}"#] {
            assert!(compare_accounts(&account, "Mira", draft, |_| Ok(bad.into())).is_none());
        }
    }

    #[test]
    fn named_account_limits_unconfirmed_answers_to_engine_choices() {
        let lines = [
            "I can’t confirm that turn.".to_owned(),
            "I don’t know which way.".to_owned(),
        ];
        let account = NamedDutyAccount {
            helper: "Inez Vale".into(),
            asks_terms: false,
            specific_action: true,
            receipt: None,
            unconfirmed: Some(lines.clone()),
            alternatives: None,
            witnessed: false,
        };
        let draft = "Which way did Inez turn the map?";
        for (index, expected) in lines.iter().enumerate() {
            let (text, source) = named_account(&account, "Jo", draft, |request| {
                assert_eq!(
                    request.schema.unwrap()["properties"]["answer"]["enum"],
                    json!(["0", "1"])
                );
                Ok(json!({"answer": index.to_string()}).to_string())
            })
            .unwrap();
            assert_eq!(source, None);
            let wire: Value =
                serde_json::from_str(text.strip_prefix("Open scene: ").unwrap()).unwrap();
            assert_eq!(wire["original"], draft);
            assert_eq!(wire["line"].as_str(), Some(expected.as_str()));
            assert_eq!(
                wire["division"],
                json!({"step":"named_account","source":null})
            );
        }
        for raw in [
            r#"{"answer":"I saw her turn it to the left."}"#,
            r#"{"answer":"2"}"#,
            "{}",
        ] {
            assert!(named_account(&account, "Jo", draft, |_| Ok(raw.into())).is_none());
        }
    }

    #[test]
    fn named_account_acknowledges_a_report_then_attributes_the_follow_up() {
        let report = "Inez told me she turned the map toward me.";
        let mut account = NamedDutyAccount {
            helper: "Inez Vale".into(),
            asks_terms: false,
            specific_action: true,
            receipt: None,
            unconfirmed: None,
            alternatives: Some(["Thanks for telling me.".into(), "That’s news to me.".into()]),
            witnessed: false,
        };
        let (text, source) =
            named_account(&account, "Jo", report, |_| Ok(r#"{"answer":"0"}"#.into())).unwrap();
        let wire: Value = serde_json::from_str(text.strip_prefix("Open scene: ").unwrap()).unwrap();
        assert_eq!(source, None);
        assert_eq!(wire["original"], report);
        assert_eq!(wire["line"], "Thanks for telling me.");
        assert_eq!(
            wire["division"],
            json!({"step":"named_account","source":null})
        );

        // A linked report must never enter the legacy helper quotation prompt.
        account.receipt = Some((47, report.into()));
        let lines = [
            "You told me. I didn’t see it.".to_owned(),
            "I only have your word for it.".to_owned(),
        ];
        account.alternatives = Some(lines.clone());
        for (index, expected) in lines.iter().enumerate() {
            let (text, source) = named_account(&account, "Jo", "How do you know?", |request| {
                assert!(!request.prompt.contains(report));
                assert_eq!(
                    request.schema.unwrap()["properties"]["answer"]["enum"],
                    json!(["0", "1"])
                );
                Ok(json!({"answer": index.to_string()}).to_string())
            })
            .unwrap();
            let wire: Value =
                serde_json::from_str(text.strip_prefix("Open scene: ").unwrap()).unwrap();
            assert_eq!(source, Some(47));
            assert_eq!(wire["line"].as_str(), Some(expected.as_str()));
            assert_eq!(
                wire["division"],
                json!({"step":"named_account","source":47})
            );
        }
        for raw in [
            r#"{"voice":"witness"}"#,
            r#"{"answer":"I saw that."}"#,
            r#"{"answer":"-1"}"#,
        ] {
            assert!(
                named_account(&account, "Jo", "How do you know?", |_| Ok(raw.into())).is_none()
            );
        }
    }

    #[test]
    fn named_account_keeps_witnessed_words_and_source() {
        let account = NamedDutyAccount {
            helper: "Inez Vale".into(),
            asks_terms: false,
            specific_action: true,
            receipt: Some((29, "I turned the map toward the door.".into())),
            unconfirmed: None,
            alternatives: None,
            witnessed: false,
        };
        let draft = "Which way did Inez turn the map?";
        let (text, source) = named_account(&account, "Jo", draft, |_| {
            Ok(json!({"voice":"quote"}).to_string())
        })
        .unwrap();
        assert_eq!(source, Some(29));
        let wire: Value = serde_json::from_str(text.strip_prefix("Open scene: ").unwrap()).unwrap();
        assert_eq!(
            wire["line"],
            "Inez Vale said, “I turned the map toward the door.”"
        );
        assert_eq!(
            wire["division"],
            json!({"step":"named_account","source":29})
        );
    }
}
