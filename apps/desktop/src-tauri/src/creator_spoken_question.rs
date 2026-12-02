use super::Fallback;
use locallore::host::creator_voice::WayfindingScene;
use locallore_local_runtime::{Generation, Role};
use serde::Deserialize;
use serde_json::{json, Value};

fn request(role: Role, prompt: String, properties: Value, fields: &[&str]) -> Generation {
    Generation {
        role,
        prompt,
        max_tokens: 88,
        schema: Some(json!({"type":"object", "additionalProperties":false,
            "properties":properties,"required":fields})),
    }
}

/// Answer a factual identity question from this resident's own visible speech.
pub(super) fn own_statement(scene: &WayfindingScene, draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>) -> Option<(String, &'static str)> {
    if scene.own_scene_statements.is_empty() || !draft.trim_end().ends_with('?') {return None;}
    let question = draft.to_lowercase();
    let words: Vec<_> = question.split(|c:char| !c.is_alphanumeric()).collect();
    if !words.iter().any(|w| matches!(*w,"who"|"whose"|"which")) ||
        words.contains(&"which") && words.iter().any(|w| matches!(*w,"see"|"hear"|"visible"|"view"|"sight")) {
        return None;
    }
    let mut choices = vec!["No answer in my words".to_owned()];
    choices.extend(scene.own_scene_statements.iter().cloned());
    let prompt = format!("You are {}. You yourself said these sentences in this scene: {}. The visitor now asks {}. Which sentence directly answers the visitor's factual question? Select it in your own voice, exactly as you said it. If your words do not give the requested identity or fact, select No answer in my words. Never claim another person's words.",
        scene.speaker, json!(scene.own_scene_statements), json!(draft));
    let raw = generate(request(Role::Narrator, prompt, json!({"answer":{"enum":choices}}), &["answer"])).ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let line = value["answer"].as_str()?;
    if !scene.own_scene_statements.iter().any(|source|source == line) || echoes_player(draft, line) {return None;}
    let wire = json!({"act":"respond","basis":line,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Recall their own words"))
}

#[derive(Deserialize)]
struct Reading {
    intent: String,
    evidence: usize,
}

/// Report only a piece of evidence the addressed character can actually see.
/// Rehearsing a question for another person neither calls them into the room
/// nor commits the character to telling them anything.
pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let facts: Vec<_> = scene
        .evidence
        .iter()
        .flat_map(|line| line.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|line| line.ends_with('.') && line.len() <= 160 && !line.contains(['“', '”', '"']))
        .take(12)
        .collect();
    if facts.is_empty() {
        return None;
    }
    let numbered: Vec<_> = facts
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{}. {s}", i + 1))
        .collect();
    let prompt=format!("Read the player's question: {}. Choose firsthand only if they ask what the addressed character noticed about a concrete thing here. Choose rehearse only if they ask for the words the character might say to someone. For plans, evidence standards, permission, already heard testimony, test results, missing knowledge or anything else choose other. Select the one visible fact that answers the question or would be worth asking the other person about. A physical feature is more informative than an object's location. Use 0 for no supporting fact. Facts: {}",
        json!(draft),numbered.join(" "));
    let raw = generate(request(
        Role::Director,
        prompt,
        json!({"intent":{"enum":["firsthand","rehearse","other"]},
        "evidence":{"type":"integer","minimum":0,"maximum":facts.len()}}),
        &["intent", "evidence"],
    ))
    .ok()?;
    let reading: Reading = serde_json::from_str(&raw).ok()?;
    let evidence = *facts.get(reading.evidence.checked_sub(1)?)?;
    if !matches!(reading.intent.as_str(), "firsthand" | "rehearse") {
        return None;
    }
    // Asking somebody what they would say can involve any of the people or
    // things in the scene. Mentioning a person alone never asks for a rehearsal.
    let tokens: Vec<_> = draft
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .collect();
    let asks_for_words = tokens.iter().any(|w| {
        matches!(
            w.as_str(),
            "say"
                | "tell"
                | "ask"
                | "explain"
                | "address"
                | "reassure"
                | "reply"
                | "word"
                | "phrase"
                | "speak"
        )
    }) && tokens.iter().any(|w| {
        matches!(
            w.as_str(),
            "would" | "could" | "might" | "if" | "suppose" | "imagine"
        )
    });
    // "Would you leave room so she can tell us what she noticed?" is
    // addressed to the helper. Its purpose clause is not an eyewitness query.
    let main_question = draft.split_inclusive(['.', '!', '?'])
        .filter(|s| s.trim_end().ends_with('?')).last().unwrap_or(draft).to_lowercase();
    let subject = main_question.split(" so ").next().unwrap_or(&main_question);
    let observed = subject.split(|c: char| !c.is_alphabetic()).any(|w| {
        matches!(
            w,
            "saw"
                | "see"
                | "seen"
                | "notice"
                | "noticed"
                | "hear"
                | "heard"
                | "look"
                | "looked"
                | "happen"
                | "happened"
                | "describe"
                | "described"
                | "part"
                | "colour"
                | "color"
                | "shape"
        )
    });
    if reading.intent == "firsthand" && !observed || reading.intent == "rehearse" && !asks_for_words {
        return None;
    }
    let rehearsal = asks_for_words;
    let (task, label) = if rehearsal {
        ("Write the single question you might ask a visitor in person. Ask them about their own experience of this detail. Address the listener directly as you. This is a rehearsal.", "Ask what they might say")
    } else {
        ("Write one question you might ask the person beside you about what this visible detail means to them. Use the words of the detail. Leave its meaning open.", "Ask what they noticed")
    };
    let prompt=format!("You are {}. What you know: {evidence} {task} Write only one natural spoken question. No new claims, names, tools or events. Return JSON text.",scene.speaker);
    let raw = generate(request(
        Role::Narrator,
        prompt,
        json!({"text":{"type":"string","minLength":8,"maxLength":135}}),
        &["text"],
    ))
    .ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let question = value["text"]
        .as_str()?
        .trim()
        .trim_matches(['“', '”', '"'])
        .trim();
    if !question.ends_with('?')
        || question[..question.len() - 1].contains(['.', '!', '?', ':', ';', '[', ']'])
        || question.chars().any(char::is_control)
        || draft
            .to_lowercase()
            .contains(&question.to_lowercase().trim_end_matches('?').to_string())
    {
        return None;
    }
    // A sourced observation stays verbatim. The model contributes a separate
    // spoken question; asking about an experience is never proof it occurred.
    let spoken = if !rehearsal {
        format!("{evidence} {question}")
    } else {
        question.into()
    };
    if spoken.chars().count() > 250 {
        return None;
    }
    let wire = json!({"act":"respond","basis":evidence,"line":spoken,"original":draft});
    let text = format!("Open scene: {wire}");
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some((text, label))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Advice {
    Placement,
    Coordination,
    Explanation,
}

/// A question about giving someone the floor calls for a way to invite their
/// account. The object they want to discuss is already part of the question.
fn invitation_aim(draft: &str) -> Option<String> {
    let lower = draft.to_lowercase();
    let aim = lower.split_once(" so that ").or_else(|| lower.split_once(" so "))
        .or_else(|| lower.split_once("make room for "))
        .or_else(|| lower.split_once("make space for "))
        .map_or(lower.as_str(), |(_, purpose)| purpose).trim_end_matches(['?', '.', '!']).trim();
    let invites = ["first word", "speak first", "speak for", "speak freely", "chance to speak",
        "chance to explain", "chance to choose", "chance to decide", "side of the story",
        "own words", "gets to choose", "gets to decide", "get to choose", "get to decide",
        "let her explain", "let him explain", "let them explain", "her to explain", "him to explain",
        "them to explain"].iter().any(|phrase| aim.contains(phrase));
    (invites && draft.contains('?')).then(|| aim.to_owned())
}

fn invitation_reply(raw: &str, draft: &str, speaker: &str) -> Option<String> {
    let value:Value=serde_json::from_str(raw).ok()?;
    let line=value["text"].as_str()?.trim();
    let (intro,quoted)=line.split_once(", “")?;
    if !matches!(intro, "I’d ask" | "We could ask" | "I would ask" | "Try asking") { return None; }
    let question=quoted.strip_suffix('”')?;
    if !question.ends_with('?') || !question.split(|c:char|!c.is_alphabetic()).any(|w|matches!(w,"you"|"your")) { return None; }
    let lower=question.to_lowercase();
    if ["still available", "still there", "confirm that", "still exists", "able to find"].iter().any(|p|lower.contains(p)) {return None;}
    spoken_reply(&json!({"text":question}).to_string(),draft,speaker)?;
    Some(line.into())
}

pub(super) fn advice_kind(scene: &WayfindingScene, draft: &str) -> Option<Advice> {
    let plain = draft.to_lowercase();
    let clauses: Vec<_> = plain
        .split_inclusive(['.', '!', '?', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let first = *clauses.first()?;
    let first = first
        .split_once(',')
        .filter(|(name, _)| {
            scene
                .speaker
                .to_lowercase()
                .split_whitespace()
                .any(|w| w == name.trim())
        })
        .map_or(first, |(_, q)| q.trim_start());
    let stated_meaning = [
        "when i do that",
        "when i do this",
        "when you see me",
        "by that i mean",
        "by that i meant",
        "i meant that",
        "it was my way of",
        "that was how i",
        "that means",
        "the signal means",
        "the gesture means",
        "it means",
        "i meant it as",
        "that was my way of",
    ]
    .iter()
    .any(|p| first.starts_with(p));
    // An explanation can introduce a real question even when the listener
    // never witnessed the act. Only a witness can discuss it as shared history.
    let explains = scene.last_shared_movement.is_some() && stated_meaning;
    for clause in std::iter::once(first).chain(clauses.iter().skip(1).copied()) {
        if !clause.ends_with('?') {
            continue;
        }
        // A premise or vocative can precede the actual question.
        let clause = clause.rsplit(',').map(str::trim).find(|part| {
            ["how ", "what ", "where ", "which ", "is there "].iter()
                .any(|lead| part.starts_with(lead))
        }).unwrap_or(clause);
        let words = clause
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>();
        let asks_where = matches!(
            words.as_slice(),
            [
                "where",
                "should" | "could" | "can" | "would" | "might" | "do",
                "i" | "we",
                ..
            ]
        ) || matches!(
            words.as_slice(),
            ["which" | "what", "spot" | "place" | "position", ..]
        );
        let physical = words.iter().any(|w| {
            matches!(
                *w,
                "stand"
                    | "standing"
                    | "wait"
                    | "sit"
                    | "place"
                    | "put"
                    | "move"
                    | "position"
                    | "start"
                    | "line"
                    | "queue"
            )
        });
        if asks_where && physical {
            return Some(Advice::Placement);
        }
        let asks_about_an_option = matches!(words.as_slice(), ["would" | "could", "you", ..])
            && words.windows(2).any(|pair| matches!(pair, ["so", "she" | "he" | "they" | "we" | "someone"]));
        if asks_about_an_option || invitation_aim(clause).is_some() || matches!(
            words.as_slice(),
            [
                "how",
                "should" | "could" | "can" | "might" | "would" | "do",
                "we" | "i",
                ..
            ] | ["what", "should" | "can" | "could", "i" | "we", ..]
                | ["what", "would", "work", ..]
                | ["is", "there", "a", "way", ..]
        ) {
            return Some(if explains {
                Advice::Explanation
            } else {
                Advice::Coordination
            });
        }
    }
    explains.then_some(Advice::Explanation)
}

/// For an advice turn, input and output remain speech. The narrator can
/// propose a trial; the player has not moved, committed or delegated.
pub(super) fn practical_advice(
    scene: &WayfindingScene,
    draft: &str,
    kind: Advice,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let setting = scene.current_place.as_deref().unwrap_or(&scene.here);
    let witnessed = scene.last_shared_movement.as_deref().unwrap_or("");
    let recent = scene.recent.iter().rev().take(2).collect::<Vec<_>>();
    let placement_question = draft
        .split_inclusive(['.', '!', '?', '\n'])
        .find(|sentence| sentence.trim_end().ends_with('?'))
        .map(str::trim)
        .unwrap_or(draft);
    let voice_goal = (kind == Advice::Coordination).then(|| invitation_aim(draft)).flatten();
    let initial_invitation = |aim:&str| format!("Scene: {setting}.\nThe group wants to hear from one person: {aim}. Imagine they are here. What would you ask them, face to face, about the detail or choice that belongs to them? Address them as you or your. Leave the answer open, including the option to decline. Offer the visitor the exact words you would use, as quoted dialogue.");
    let account = placement_account(setting, placement_question);
    let comparison = kind == Advice::Placement
        && account.is_some()
        && draft.split(|c: char| !c.is_alphanumeric()).any(|w| {
            ["same", "repeat", "again", "recreate", "replicate"]
                .contains(&w.to_ascii_lowercase().as_str())
        });
    let mut prompt = match kind {
        Advice::Placement if comparison => format!("Reported by a witness: {}\nWhat the visitor asks now: {placement_question}\nName the starting position already used for this observation. Suggest trying it without predicting the result. Speak briefly to the visitor.", account.as_deref().unwrap_or(setting)),
        Advice::Placement => format!("The visitor asks you, {}\nYou are {}. {}. Present setting: {}. Respond to the visitor with your own practical idea. Pick any one: a possible position, a constraint to respect, a check that could settle their question, or one missing fact. If the position is unknown, avoid specific directions. Give a short spoken answer.",json!(placement_question),scene.speaker,scene.disposition,account.as_deref().unwrap_or(&scene.here)),
        Advice::Explanation => format!("You are {}. {}\nSomebody else has explained the purpose of their gesture. Their words: {}\nReply to their proposal, as a listener. Acknowledge what THEY said about how THEY felt, then ask one concrete question or offer an option for the person affected. Don't decide, act, or claim to share what the visitor felt. One concise spoken reply.",scene.speaker,scene.disposition,json!(draft)),
        Advice::Coordination if voice_goal.is_some() => initial_invitation(voice_goal.as_deref().unwrap_or(draft)),
        Advice::Coordination => format!("Player asks: {}. Speak as {}. Here: {}. Shared observations: {}. Recent exchange: {}. Suggest ONE practical next step the player could take about the person or object in their question. Use their details. If somebody else needs to choose, suggest how to let them. Nothing has happened yet. Reply in one short sentence.",json!(draft),scene.speaker,setting,json!(scene.evidence),json!(recent)),
    };
    for attempt in 0..2 {
        let (schema, fields): (_, &[&str]) = match (kind, attempt) {
            (Advice::Placement, 0) if comparison => (
                json!({"text":{"type":"string","pattern":"^(Try|Start|Sit|Could you|Can you|First) [^.!?\\n]{5,92}[.?!]$"}}),
                &["text"],
            ),
            (Advice::Placement, 0) => (
                json!({"mode":{"enum":["condition","experiment","question","suggestion"]},"text":{"type":"string","minLength":8,"maxLength":155}}),
                &["mode", "text"],
            ),
            (Advice::Placement, _) => (
                json!({"text":{"type":"string","pattern":"^(Try|Stand|Stay|Leave|Wait|Ask|Keep|Could you|Can you|Hold|Give|First|See if|Look for) [^\\n]{5,130}[.?!]$"}}),
                &["text"],
            ),
            (Advice::Coordination, _) if voice_goal.is_some() => (
                json!({"text":{"type":"string","pattern":r"^(I’d ask|We could ask|I would ask|Try asking), “(What did you|What would you|How did you|How would you|Would you like to|Which would you|Could you describe|How do you|What do you) [^.!?\n]{6,120}\?”$"}}),
                &["text"],
            ),
            (Advice::Coordination, _) => (
                json!({"text":{"type":"string","pattern":"^(Ask|Try|Let|Give|Tell|We could|We can|You could|I would|I can|Could we|Would you) [^.!?\n]{5,140}[.?!]$"}}),
                &["text"],
            ),
            _ => (
                json!({"text":{"type":"string","minLength":8,"maxLength":185}}),
                &["text"],
            ),
        };
        let raw = generate(request(Role::Narrator, prompt, schema, fields)).ok()?;
        let raw = if kind == Advice::Placement {
            trim_malformed_continuation(&raw)
                .or_else(|| trim_echoed_purpose(&raw, draft))
                .unwrap_or(raw)
        } else if kind == Advice::Coordination && voice_goal.is_none() {
            trim_copied_tail(&raw, draft).unwrap_or(raw)
        } else {
            raw
        };
        let reply=if voice_goal.is_some() {
            invitation_reply(&raw,draft,&scene.speaker)
        } else {spoken_reply(&raw,draft,&scene.speaker)};
        if let Some(line) = reply.filter(|line| advice_supported(scene, draft, setting, line, kind))
        {
            let basis = if kind == Advice::Explanation {
                format!("Witnessed movement: {witnessed}. The visitor explained in their own words: {draft}")
            } else {
                setting.to_owned()
            };
            let wire = json!({"act":"respond","basis":basis.chars().take(260).collect::<String>(),"line":line,"original":draft});
            let text = format!("Open scene: {wire}");
            return (text.len() <= locallore::contracts::MAX_TEXT_BYTES)
                .then_some((text, "Ask for practical advice"));
        }
        if attempt == 1 {
            break;
        }
        prompt = if let Some(aim) = &voice_goal {
            format!("{} is helping a visitor make room for someone to answer. The open question for that person concerns this: {aim}. Offer a single, short example of what you could ask that person about their experience or preference. Use your own words.", scene.speaker)
        } else if kind == Advice::Placement {
            format!("The visitor asks {}. You are at the {}. The exact layout is unknown. What would you want to check WITH this person in order to answer them? Talk to them using \"can you\" or \"can I\". Keep it concrete and friendly.",json!(placement_question),scene.here)
        } else {
            format!("Answer as {}. {}. At {}: {}. Their words to you: {}. Give YOUR own short suggestion. Explain one condition for trying it, or ask the visitor how THEY would like it handled. Speak about only what you can see or have heard.",scene.speaker,scene.disposition,scene.here,setting,json!(draft))
        };
    }
    None
}

/// Preserve a complete generated suggestion when the model trails off while
/// echoing a long clause of the question. Never discard a condition or refusal.
fn trim_copied_tail(raw: &str, draft: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(raw).ok()?;
    let line = value["text"].as_str()?;
    let (suggestion, copied) = line.rsplit_once(" and ")?;
    let prefix = copied.split_whitespace().take(8).collect::<Vec<_>>();
    if prefix.len() < 8 || !draft.to_lowercase().contains(&prefix.join(" ").to_lowercase())
        || suggestion.split_whitespace().count() < 6
        || !["we can ", "we could ", "you could ", "try ", "let "].iter()
            .any(|p| suggestion.to_lowercase().starts_with(p))
        || !line.trim_end_matches(['?', '!']).trim_end().ends_with(['\'', '’']) {
        return None;
    }
    value["text"] = json!(format!("{}.", suggestion.trim_end()));
    Some(value.to_string())
}

/// A useful model question sometimes ends by copying the player's reason
/// word for word, leaving "you" pointed at the wrong person. Retain only a
/// complete independent question; never supply a location or a solution.
fn trim_echoed_purpose(raw: &str, draft: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(raw).ok()?;
    let text = value["text"].as_str()?.trim();
    let (ask, purpose) = text.split_once(" so ")?;
    let who = ask.to_lowercase();
    if ![
        "can you ",
        "could you ",
        "would you ",
        "do you ",
        "which ",
        "where ",
    ]
    .iter()
    .any(|p| who.starts_with(p))
        || ask.split_whitespace().count() < 5
        || ask.contains(['?', '!', '.'])
    {
        return None;
    }
    let lower_draft = draft.to_lowercase();
    let (_, stated) = lower_draft.split_once(" so ")?;
    let source = stated
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let copied = purpose
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if copied.len() < 6
        || 4 * copied
            .iter()
            .filter(|w| source.contains(&w.as_str()))
            .count()
            < 3 * copied.len()
    {
        return None;
    }
    value["text"] = json!(format!("{}?", ask.trim_end_matches(',')));
    Some(value.to_string())
}

/// Pull relevant statements from the room introduction. Quoted questions in
/// the opening belong to an earlier speaker and are not a location report.
fn placement_account(setting: &str, draft: &str) -> Option<String> {
    let terms = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .map(|w| match w.to_lowercase().as_str() {
                "sit" | "sitting" | "seated" | "seats" => "seat".to_owned(),
                word => word.trim_end_matches('s').to_owned(),
            })
            .filter(|w| {
                w.len() > 2
                    && ![
                        "the", "their", "that", "this", "who", "what", "would", "should", "can",
                        "same", "for", "you", "and", "how", "where", "with", "from", "they",
                        "were", "are", "into", "not", "out", "one", "see", "about", "but",
                    ]
                    .contains(&w.as_str())
            })
            .collect::<Vec<_>>()
    };
    let query = terms(draft);
    let statements = setting
        .split_inclusive(['.', '!', '?'])
        .map(|part| part.trim().trim_start_matches(['“', '”', '"']).trim())
        .filter(|part| part.ends_with(['.', '!']))
        .collect::<Vec<_>>();
    let matched = statements
        .iter()
        .filter(|part| terms(part).iter().any(|w| query.contains(w)))
        .copied()
        .take(4)
        .collect::<Vec<_>>();
    let selected = if matched.is_empty() {
        statements
    } else {
        matched
    };
    (!selected.is_empty()).then(|| selected.join(" "))
}

/// Small models sometimes complete their suggestion and then trail off in
/// a second clause. Preserve an independent imperative they actually wrote.
fn trim_malformed_continuation(raw: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(raw).ok()?;
    let line = value["text"].as_str()?.trim();
    let (suggestion, rest) = line.split_once(", then ")?;
    if !line.ends_with('?')
        || [
            "can ", "could ", "should ", "would ", "do ", "which ", "where ", "what ",
        ]
        .iter()
        .any(|p| rest.starts_with(p))
    {
        return None;
    }
    let lower = suggestion.to_lowercase();
    if !["start ", "try ", "sit ", "stand "]
        .iter()
        .any(|p| lower.starts_with(p))
        || suggestion.split_whitespace().count() < 5
    {
        return None;
    }
    value["text"] = json!(format!("{suggestion}."));
    Some(value.to_string())
}

fn answers_placement(line: &str, draft: &str) -> bool {
    let words = line
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    if [
        "promise",
        "guarantee",
        "guaranteed",
        "proves",
        "proven",
        "confirmed",
        "definitely",
        "always",
    ]
    .iter()
    .any(|w| words.contains(w))
        || [
            "is now ",
            "are now ",
            "will see ",
            "will be visible",
            "can see it now",
            "has been ",
            "have been ",
        ]
        .iter()
        .any(|p| line.contains(p))
    {
        return false;
    }
    let spatial = words.iter().any(|w| {
        matches!(
            *w,
            "seat"
                | "seats"
                | "sit"
                | "sitting"
                | "stand"
                | "standing"
                | "side"
                | "next"
                | "beside"
                | "behind"
                | "near"
                | "opposite"
                | "apart"
                | "space"
                | "spot"
                | "place"
                | "position"
                | "room"
                | "path"
                | "where"
                | "clearance"
                | "clear"
                | "reach"
                | "from"
                | "alongside"
                | "away"
                | "move"
                | "route"
                | "located"
                | "placed"
                | "through"
                | "across"
                | "between"
                | "around"
                | "there"
        )
    });
    let relevant = words
        .iter()
        .filter(|w| {
            w.len() >= 4
                && ![
                    "what", "would", "should", "could", "about", "with", "that", "when", "your",
                    "have", "will", "some", "this", "where", "them",
                ]
                .contains(w)
        })
        .any(|w| {
            draft
                .split(|c: char| !c.is_alphanumeric())
                .any(|d| d.eq_ignore_ascii_case(w))
        });
    spatial || line.ends_with('?') && relevant
}

fn advice_supported(
    scene: &WayfindingScene,
    draft: &str,
    setting: &str,
    line: &str,
    kind: Advice,
) -> bool {
    if kind == Advice::Explanation {
        // The visitor supplied a personal interpretation. The witness can say
        // how they would respond without adopting the visitor's past feelings.
        let lower = line.to_lowercase();
        if [
            " for me",
            " i felt ",
            " i was ",
            " i couldn’t ",
            " i couldn't ",
            " my experience",
        ]
        .iter()
        .any(|p| format!(" {lower} ").contains(p))
        {
            return false;
        }
    }
    let supported = format!("{setting} {} {draft}", scene.here).to_lowercase();
    let lower = line.to_lowercase();
    if kind == Advice::Placement
        && (!answers_placement(&lower, draft)
            || lower.contains("between you and")
            || lower.contains("directly in front") && draft.to_lowercase().contains("between")
            || lower.starts_with("i should stand")
            || lower.starts_with("i need to stand"))
    {
        return false;
    }
    // Definite landmarks and facilities require a shared source. A reversible
    // position relative to a person or the work itself doesn't populate a map.
    let words = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(|w| w.trim_end_matches('s').to_owned())
            .collect::<Vec<_>>()
    };
    let available = words(&supported);
    let output = words(&lower);
    !output.iter().any(|w| {
        matches!(
            w.as_str(),
            "wall"
                | "door"
                | "doorway"
                | "entrance"
                | "exit"
                | "counter"
                | "shelf"
                | "aisle"
                | "hallway"
                | "corridor"
                | "bench"
                | "cabinet"
                | "rack"
                | "table"
                | "cart"
                | "rail"
                | "gate"
                | "sign"
                | "screen"
                | "window"
                | "microphone"
                | "speaker"
                | "curtain"
                | "stair"
                | "platform"
                | "corner"
                | "left"
                | "right"
                | "north"
                | "south"
                | "east"
                | "west"
        ) && !available.contains(w)
    })
}

/// Keep contractions inside dialogue, and leave actions between quoted lines
/// out of the listener's half of the conversation.
fn spoken_words(draft: &str) -> String {
    let mut spans = Vec::new();
    let mut open = None;
    let mut previous = None;
    let mut chars = draft.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        let apostrophe = matches!(ch, '\'' | '’')
            && previous.is_some_and(char::is_alphanumeric)
            && chars.peek().is_some_and(|(_, c)| c.is_alphanumeric());
        if !apostrophe {
            if let Some((end, start)) = open {
                if ch == end {
                    spans.push(draft[start..index].trim());
                    open = None;
                }
            } else if matches!(ch, '"' | '“' | '‘' | '\'')
                && !previous.is_some_and(char::is_alphanumeric)
            {
                let end = match ch {
                    '“' => '”',
                    '‘' => '’',
                    _ => ch,
                };
                open = Some((end, index + ch.len_utf8()));
            }
        }
        previous = Some(ch);
    }
    if spans.is_empty() {
        draft.to_owned()
    } else {
        spans.join(" ")
    }
}

/// A line in the transcript must end as speech. A fragment from the character
/// sheet can begin after an otherwise plausible first sentence.
pub(super) fn displayable_speech(line: &str, persona: &str) -> bool {
    let line = line.trim().trim_end_matches(['”', '’', '"']);
    if !line.ends_with(['.', '?', '!']) || line.ends_with("...") || line.contains('*') {
        return false;
    }
    let tail = line.trim_end_matches(['.', '?', '!']).trim_end();
    if tail.ends_with(['—', '–', '-', ',', ':', ';', '…']) ||
        tail.split_whitespace().last().is_some_and(|word| matches!(word.to_lowercase().as_str(),"the"|"a"|"an")) {
        return false;
    }
    let tokens = |s: &str| s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let reply = tokens(line);
    let role = tokens(persona);
    !reply.windows(7).any(|part| role.windows(7).any(|original| original == part))
}
/// In dialogue, a speaker describes their own thoughts in the first person.
/// Mentioning a name alone (for example on a drawing) is still legitimate.
pub(super) fn narrates_own_mind(line: &str, speaker: &str) -> bool {
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
        .map(str::to_lowercase).collect::<Vec<_>>();
    let line = words(line);
    let name = words(speaker);
    if name.is_empty() { return false; }
    line.iter().enumerate().filter(|(_, w)| *w == &name[0]).any(|(start, _)| {
        let rest = &line[start..];
        let skip = if rest.starts_with(&name) { name.len() } else { 1 };
        let verb = rest.get(skip).map(String::as_str);
        let action = rest.get(skip + 1).map(String::as_str);
        matches!(verb, Some("thinks"|"wants"|"believes"|"knows"|"wonders"|"feels"|"hopes")) ||
        matches!(verb, Some("is"|"was"|"s")) && matches!(action, Some("thinking"|"hoping"|"wondering"|"feeling"|"deciding"|"worried"|"ready"))
    })
}
pub(super) fn spoken_reply(raw: &str, draft: &str, speaker: &str) -> Option<String> {
    let value: Value = serde_json::from_str(raw).ok()?;
    let line = value["text"]
        .as_str()?
        .trim()
        .trim_matches(['"', '“', '”'])
        .trim();
    // A capped JSON string sometimes ends in the middle of the next sentence.
    // Keep the complete response when present; never manufacture its ending.
    let end = line.rfind(['.', '?', '!'])?;
    let line = line.get(..=end)?.trim();
    let first = speaker.split_whitespace().next()?;
    let names_self = line.starts_with(first)
        && line
            .get(first.len()..)
            .is_some_and(|tail| tail.starts_with(' '));
    ((8..=200).contains(&line.len())
        && !names_self && !narrates_own_mind(line, speaker)
        && line.ends_with(['.', '?', '!'])
        && !line.chars().any(char::is_control)
        && !line.contains(['“', '”', '"', '*', '[', ']'])
        && !echoes_player(draft, line))
    .then(|| line.to_owned())
}

pub(super) fn respond_to_motion(
    scene: &WayfindingScene,
    draft: &str,
    motion: &str,
    proposed_pose: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str, &'static str)> {
    if proposed_pose {
        let prompt=format!("Did the player actually make a simple, immediately visible movement with their own body or clothing? Full message: {}. Proposed physical observation: {}. Choose performed only for a harmless gesture the player actually performs; choose other for a hypothesis, a recollection, pretend dialogue, a plan, an inability, injury or a change that requires equipment or permission.",json!(draft),json!(motion));
        let raw = generate(request(
            Role::Director,
            prompt,
            json!({"mode":{"enum":["performed","other"]}}),
            &["mode"],
        ))
        .ok()?;
        if serde_json::from_str::<Value>(&raw)
            .ok()?
            .get("mode")?
            .as_str()?
            != "performed"
        {
            return None;
        }
    }
    let speech = spoken_words(draft);
    let mut prompt = if speech.contains('?') {
        format!(
            "You are {}, speaking to the visitor in {}. {}\nThe visitor just spoke to you: {}. Their gesture: {}.\nReply directly to them, in character. Make a choice about their proposal, or answer the question. Say what would help you, or what specific condition has to change. Speak only for yourself.",
            scene.speaker, scene.here, scene.disposition, json!(speech), json!(motion)
        )
    } else {
        format!(
            "Two-person roleplay. You are {} at {}.\nYour character notes: {}\nYou witnessed this motion by the visitor: {}.\nThe visitor says to you: {}\nAnswer the visitor. First decide if the idea helps you, costs you too much, needs a change, or if they are simply asking you a question. Write the decision and a short line of dialogue in that voice. Make clear what YOU need so the visitor can decide what to do.",
            scene.speaker, scene.here, scene.disposition, json!(motion), json!(speech)
        )
    };
    let mut line = None;
    for _ in 0..2 {
        let generation = request(
            Role::Narrator,
            prompt.clone(),
            json!({"decision":{"enum":["accept","object","counter","answer"]}, "text":{"type":"string","minLength":8,"maxLength":165}}),
            &["decision", "text"],
        );
        let Ok(raw) = generate(generation) else { break };
        line = spoken_reply(&raw, draft, &scene.speaker);
        if line.is_some() {
            break;
        }
        prompt.push_str(" The previous answer did not give a clear reply. Start with your own request or decision. Use a reason the visitor did not already give. Write what you would say aloud.");
    }
    let expected = if line.is_some() {
        "Scene conversation"
    } else {
        "Visible demonstration"
    };
    if line.is_none() && !proposed_pose {
        // Literal movements are already certified on ordinary Send.
        return None;
    }
    let line = line.unwrap_or_default();
    let mut wire = json!({"act":"respond","basis":motion,"line":line,"original":draft});
    if proposed_pose {
        wire["shown_pose"] = json!(motion);
    }
    let text = format!("Open scene: {wire}");
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some((
        text,
        "Show the movement and speak",
        expected,
    ))
}

/// A short repeated noun is useful grounding. A copied first-person clause
/// hands the player's voice to their listener.
pub(super) fn echoes_player(draft: &str, line: &str) -> bool {
    let tokens = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let spoken = tokens(line);
    let player = tokens(draft);
    if spoken.is_empty() || player.len() >= 4 && spoken.windows(player.len()).any(|span| span == player) {
        return true;
    }
    if player.windows(spoken.len()).any(|w| w == spoken) {
        return true;
    }
    // Rearranged pieces of several player clauses can reverse who is giving
    // help. A useful shared noun or a short acknowledgement is still allowed.
    let mut copied = vec![false; spoken.len()];
    for (start, phrase) in spoken.windows(3).enumerate() {
        if player.windows(3).any(|words| words == phrase) {
            copied[start..start + 3].fill(true);
        }
    }
    let repeated = copied.iter().filter(|&&word| word).count();
    if repeated >= 7 && repeated * 2 >= spoken.len() {
        return true;
    }
    player.windows(5).any(|span| {
        spoken.windows(5).any(|w| w == span)
            && span
                .iter()
                .any(|w| matches!(w.as_str(), "i" | "my" | "me" | "you" | "your"))
    })
}
