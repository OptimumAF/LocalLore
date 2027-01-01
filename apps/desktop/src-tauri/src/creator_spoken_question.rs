use super::{opening_question, require_complete_wording, Fallback};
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

/// Asking about a subject doesn't establish that a prop exists. Keep the
/// regular physical checks for the rest of the answer and for any topic
/// with a predicate, location or further instruction attached.
fn physical_claims(line: &str) -> &str {
    let Some((before, topic)) = line.rsplit_once(" about ") else {
        return line;
    };
    // A report about a subject can still be a claim. Only questions
    // someone proposes asking and expressions of curiosity qualify.
    let stem = before.to_lowercase();
    let terms: Vec<_> = stem.split_whitespace().collect();
    if !(matches!(terms.last().copied(), Some("curiosity" | "curious"))
        || (terms
            .iter()
            .any(|w| matches!(*w, "could" | "might" | "would" | "i'd" | "i’d"))
            && terms
                .iter()
                .rev()
                .take(2)
                .any(|w| matches!(*w, "ask" | "asking"))))
    {
        return line;
    }
    let mut words = topic.trim_end_matches(['.', '!']).split_whitespace();
    let mut next = words.next();
    while next == Some("the") {
        if !words
            .next()
            .is_some_and(|n| n.chars().all(char::is_alphabetic))
        {
            return line;
        }
        match words.next() {
            None => return before,
            Some("of" | "and" | "or") => next = words.next(),
            _ => break,
        }
    }
    line
}

/// A question about the stakes or a possible next step asks this speaker
/// for judgment. A relative clause can name a choice without asking the
/// speaker to repeat an old line about who or which one it was.
pub(super) fn perspective(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?;
    let normalized = question.to_lowercase();
    let words: Vec<_> = normalized.split_whitespace().collect();
    let main = match words.as_slice() {
        ["then" | "so" | "and" | "but", rest @ ..] => rest,
        _ => words.as_slice(),
    };
    let advice = match main {
        ["why", "does" | "do" | "is" | "are" | "should", ..] => false,
        ["what" | "how" | "which", "would" | "might", "you", ..] => true,
        _ => return None,
    };
    let place = scene.current_place.as_ref().unwrap_or(&scene.here);
    // Keep the visible setup apart from quoted opening dialogue and
    // private background. Short references can borrow the previous subject.
    let setting = place.split(['“', '"']).next()?.trim();
    let linked = main.len() != words.len()
        || words
            .iter()
            .any(|w| matches!(*w, "it" | "this" | "that" | "them" | "her" | "him"));
    let earlier = scene
        .recent
        .iter()
        .rev()
        .find(|s| linked && s.starts_with("player: "))
        .map_or("", String::as_str);
    let name = scene.speaker.split_whitespace().next()?;
    let prompt_question = if advice {
        "Which thing here would you show or use to help them?"
    } else {
        "Why does their choice matter for your goal?"
    };
    for attempt in 0..2 {
        let prompt = if let Some(aim) = scene.speaker_aim.as_ref().filter(|_| attempt == 0) {
            // A reason can concern an open choice or simply why a fact
            // matters. Avoid presupposing a decision in the latter case.
            let task = if advice && main.len() != words.len() {
                format!("{prompt_question} Suggest one thing you would do and why. No promises.")
            } else if advice {
                "Offer to help with one specific thing they asked about. Make a suggestion, no promises.".into()
            } else if words
                .iter()
                .any(|w| matches!(*w, "which" | "whether" | "who"))
            {
                format!(
                    "{prompt_question} Explain what could happen, using a detail from this scene."
                )
            } else {
                "Give a concrete reason in your own words. Explain why it matters to someone here."
                    .into()
            };
            format!("You are talking to a visitor. Goal: {aim}\nScene: {setting}\n{earlier}\nVisitor: {question}?\n{task} Give a direct spoken answer. One short sentence in the first person.")
        } else {
            let task = if advice {
                "Answer the new question, giving your own practical suggestion. Say how it helps."
            } else {
                "From your perspective, explain what could go wrong here and why."
            };
            let persona = &scene.own_persona;
            format!("You are {name}. {persona}\nScene: {setting}\n{earlier}\nVisitor: {question}?\n{task} Use one sentence of dialogue, first person. No names, no narration.")
        };
        let raw = generate(request(
            Role::Narrator,
            prompt,
            json!({"text":{"type":"string","maxLength":200}}),
            &["text"],
        ))
        .ok()?;
        let Some(answer) = spoken_reply(&raw, draft, &scene.speaker) else {
            continue;
        };
        // A model can preface an otherwise complete answer with the
        // directing question. Never place the instruction in the story.
        let line = answer
            .strip_prefix(prompt_question)
            .unwrap_or(&answer)
            .trim();
        if line.len() < 8
            || line.contains('?')
            || names_another_place(scene, draft, line)
            || echoes_player(draft, line)
            || narrates_own_mind(line, &scene.speaker)
            || !displayable_speech(line, &scene.disposition)
            || scene
                .unsupported_object(draft, physical_claims(line))
                .is_some()
            || scene
                .shared_previous_reply
                .as_ref()
                .is_some_and(|prior| echoes_player(prior, line))
            || scene.recent.iter().any(|s| s.ends_with(line))
            || place.contains(line)
        {
            continue;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), "Ask for their perspective"));
    }
    None
}

/// A quote can be true of last night without identifying who has a job
/// now. If the scene has no account of that activity, let the speaker
/// acknowledge the gap before offering unrelated historical quotations.
pub(super) fn unidentified_actor(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let activity = ["who is ", "who's ", "who’s ", "who are "]
        .iter()
        .find_map(|prefix| question.strip_prefix(prefix))?;
    let (verb, object) = activity.split_once(' ')?;
    let stem = verb.strip_suffix("ing")?;
    let topic = object.split_whitespace().last()?;
    let stem = stem
        .chars()
        .next_back()
        .and_then(|c| stem.strip_suffix(c).filter(|s| s.ends_with(c)))
        .unwrap_or(stem);
    if stem.len() < 3
        || topic.len() < 3
        || matches!(topic, "that" | "this" | "them" | "him" | "her")
        || !activity
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-'))
        || activity
            .split_whitespace()
            .any(|w| matches!(w, "and" | "or" | "if" | "going" | "instead"))
        || scene.report_reply.is_some()
        || scene.situated_account.is_some()
    {
        return None;
    }

    // Defer to the normal attribution paths whenever evidence or an
    // agreement could identify the actor. Use the speaker's view only.
    let related = |source: &str| {
        let source = source.to_lowercase();
        source.split(['.', '!', '?', '\n']).any(|sentence| {
            sentence
                .split_once(stem)
                .is_some_and(|(_, tail)| tail.contains(topic))
        })
    };
    if scene
        .opening_evidence
        .iter()
        .chain(scene.current_place.iter())
        .chain(&scene.own_scene_statements)
        .chain(&scene.evidence)
        .chain(&scene.recent)
        .chain([&scene.own_persona])
        .any(|s| related(s))
        || scene
            .division
            .as_ref()
            .is_some_and(|r| related(&r.helper_task) || related(&r.player_task))
    {
        return None;
    }
    for attempt in 0..2 {
        let prompt = if attempt == 0 {
            format!("You are {}. {} A visitor asks {}. You cannot confirm who is {}. Reply in character in a single short sentence. Say what you don't know about that activity. Mention the subject, never name or appoint someone.", scene.speaker, scene.own_persona, json!(draft), activity)
        } else {
            format!("Someone asks {}. Answer in first person. Express uncertainty about who is {}. Keep the word {}. One sentence without names or guesses.", json!(draft), activity, topic)
        };
        let Some(line) = super::division::utter_with_minimum(prompt, 4, &mut generate) else {
            continue;
        };
        let lower = line.to_lowercase().replace('’', "'");
        // A negative answer can contain the entire question as an
        // embedded clause. Require the qualifier before it instead of
        // rejecting it as a bare echo of the player's words.
        let Some((qualifier, answer)) = lower.split_once("who") else {
            continue;
        };
        if !answer.contains(topic)
            || !line.ends_with('.')
            || line[..line.len() - 1].contains(['.', '!', '?'])
            || !["n't", "not ", "unsure", "no idea", "unclear"]
                .iter()
                .any(|w| qualifier.contains(w))
            || scene.present_helpers.iter().any(|name| {
                name.split_whitespace().next().is_some_and(|n| {
                    line.split(|c: char| !c.is_alphanumeric())
                        .any(|w| w.eq_ignore_ascii_case(n))
                })
            })
            || scene.unsupported_object(draft, &line).is_some()
        {
            continue;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        return Some((
            format!("Open scene: {wire}"),
            "Ask about a current activity",
        ));
    }
    None
}

/// Answer a factual identity question from this resident's own visible speech.
pub(super) fn own_statement(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    // Selecting one old line as the entire answer to several questions
    // can silently drop a decision, permission check or second subject.
    // A possible assignment is not a question of historical identity.
    if scene.own_scene_statements.is_empty()
        || (scene.previous_consultation
            && draft
                .split_whitespace()
                .any(|w| matches!(w.to_ascii_lowercase().as_str(), "would" | "should")))
        || !draft.trim_end().ends_with('?')
        || draft.matches('?').count() > 1
    {
        return None;
    }
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    if question.starts_with("why ") {
        return None;
    }
    let words: Vec<_> = question.split(|c: char| !c.is_alphanumeric()).collect();
    if !words
        .iter()
        .any(|w| matches!(*w, "who" | "whose" | "which"))
        || words.contains(&"which")
            && words
                .iter()
                .any(|w| matches!(*w, "see" | "hear" | "visible" | "view" | "sight"))
    {
        return None;
    }
    let mut choices = vec!["No answer in my words".to_owned()];
    choices.extend(scene.own_scene_statements.iter().cloned());
    let prompt = format!("You are {}. You yourself said these sentences in this scene: {}. The visitor now asks {}. Which sentence directly answers the visitor's factual question? Select it in your own voice, exactly as you said it. If your words do not give the requested identity or fact, select No answer in my words. Never claim another person's words.",
        scene.speaker, json!(scene.own_scene_statements), json!(draft));
    let raw = generate(request(
        Role::Narrator,
        prompt,
        json!({"answer":{"enum":choices}}),
        &["answer"],
    ))
    .ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let line = value["answer"].as_str()?;
    if !scene
        .own_scene_statements
        .iter()
        .any(|source| source == line)
        || echoes_player(draft, line)
    {
        return None;
    }
    let wire = json!({"act":"respond","basis":line,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Recall their own words"))
}

#[derive(Deserialize)]
struct Reading {
    intent: String,
    evidence: usize,
}

pub(super) fn phrase_question(
    speaker: &str,
    draft: &str,
    evidence: &str,
    rehearsal: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let (task, label) = if rehearsal {
        ("Write the single question you might ask a visitor in person. Ask them about their own experience of this detail. Address the listener directly as you. This is a rehearsal.", "Ask what they might say")
    } else {
        ("Write one question you might ask the person beside you about what this visible detail means to them. Use the words of the detail. Leave its meaning open.", "Ask what they noticed")
    };
    let prompt=format!("You are {}. What you know: {evidence} {task} Write only one natural spoken question. No new claims, names, tools or events. Return JSON text.",speaker);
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
    Some((question.to_owned(), label))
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
    let asks_for_words = super::two_part_question::question_for_someone(draft).is_some()
        || tokens.windows(3).enumerate().any(|(at, words)| {
            matches!(
                words[0].as_str(),
                "would" | "could" | "might" | "will" | "can"
            ) && words[1] == "you"
                && matches!(
                    words[2].as_str(),
                    "say" | "tell" | "ask" | "explain" | "address" | "reassure" | "reply" | "speak"
                )
                && !tokens
                    .get(at + 3)
                    .is_some_and(|word| matches!(word.as_str(), "me" | "us"))
        });
    // "Would you leave room so she can tell us what she noticed?" is
    // addressed to the helper. Its purpose clause is not an eyewitness query.
    let main_question = draft
        .split_inclusive(['.', '!', '?'])
        .rfind(|s| s.trim_end().ends_with('?'))
        .unwrap_or(draft)
        .to_lowercase();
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
    if reading.intent == "firsthand" && !observed || reading.intent == "rehearse" && !asks_for_words
    {
        return None;
    }
    let rehearsal = reading.intent == "rehearse";
    let (question, label) = phrase_question(&scene.speaker, draft, evidence, rehearsal, generate)?;
    // A sourced observation stays verbatim. The model contributes a separate
    // spoken question; asking about an experience is never proof it occurred.
    let spoken = if !rehearsal {
        format!("{evidence} {question}")
    } else {
        question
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
    let aim = lower
        .split_once(" so that ")
        .or_else(|| lower.split_once(" so "))
        .or_else(|| lower.split_once("make room for "))
        .or_else(|| lower.split_once("make space for "))
        .map_or(lower.as_str(), |(_, purpose)| purpose)
        .trim_end_matches(['?', '.', '!'])
        .trim();
    let invites = [
        "first word",
        "speak first",
        "speak for",
        "speak freely",
        "chance to speak",
        "chance to explain",
        "chance to choose",
        "chance to decide",
        "side of the story",
        "own words",
        "gets to choose",
        "gets to decide",
        "get to choose",
        "get to decide",
        "let her explain",
        "let him explain",
        "let them explain",
        "her to explain",
        "him to explain",
        "them to explain",
    ]
    .iter()
    .any(|phrase| aim.contains(phrase));
    (invites && draft.contains('?')).then(|| aim.to_owned())
}

fn invitation_reply(raw: &str, draft: &str, speaker: &str) -> Option<String> {
    let value: Value = serde_json::from_str(raw).ok()?;
    let line = value["text"].as_str()?.trim();
    let (intro, quoted) = line.split_once(", “")?;
    if !matches!(
        intro,
        "I’d ask" | "We could ask" | "I would ask" | "Try asking"
    ) {
        return None;
    }
    let question = quoted.strip_suffix('”')?;
    if !question.ends_with('?')
        || !question
            .split(|c: char| !c.is_alphabetic())
            .any(|w| matches!(w, "you" | "your"))
    {
        return None;
    }
    let lower = question.to_lowercase();
    if [
        "still available",
        "still there",
        "confirm that",
        "still exists",
        "able to find",
    ]
    .iter()
    .any(|p| lower.contains(p))
    {
        return None;
    }
    spoken_reply(&json!({"text":question}).to_string(), draft, speaker)?;
    Some(line.into())
}

// A hypothetical cue can come after a favor and one or more explanatory
// sentences. Keep the favor as context for the cue, not a performed action.
fn trial_cue(draft: &str) -> Option<(&str, &str)> {
    let mut questions = draft
        .split_inclusive(['.', '!', '?', '\n'])
        .map(str::trim)
        .filter(|clause| clause.ends_with('?'));
    let favor = questions.next()?;
    let criterion = questions.next_back()?;
    let lower = criterion.to_ascii_lowercase();
    let asks_for_cue = [
        "what would tell me ",
        "what would tell us ",
        "what could tell me ",
        "what could tell us ",
        "how would i know ",
        "how would we know ",
        "how can i know ",
        "how can we know ",
        "how will i know ",
        "how will we know ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix));
    if !asks_for_cue {
        return None;
    }
    let lower_favor = favor.to_ascii_lowercase();
    let action = ["could you ", "would you ", "can you "]
        .iter()
        .filter_map(|prefix| lower_favor.find(prefix).map(|at| at + prefix.len()))
        .min()?;
    Some((favor.get(action..)?.trim_end_matches('?'), criterion))
}

fn record_advice_supported(line: &str, shared: &str) -> bool {
    let shared = shared.to_lowercase();
    line.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| matches!(*word, "x" | "xyz" | "placeholder" | "tbd"))
        .all(|word| {
            shared
                .split(|c: char| !c.is_alphanumeric())
                .any(|known| known == word)
        })
}

// “What entry in the ledger would help?” asks for evidence in a
// named source. An apparent request to speak can introduce that question.
fn evidence_source(draft: &str) -> Option<String> {
    let question = draft
        .split_inclusive(['.', '!', '?', '\n'])
        .map(str::trim)
        .rfind(|clause| clause.ends_with('?'))?;
    let lower = question.to_ascii_lowercase();
    let words = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    let help = words.windows(2).position(|phrase| {
        matches!(phrase[0], "could" | "would" | "can" | "will") && phrase[1] == "help"
    })?;
    let question_word = words[..help]
        .iter()
        .rposition(|word| matches!(*word, "what" | "which"))?;
    let from = words[question_word + 1..help]
        .iter()
        .rposition(|word| matches!(*word, "in" | "on" | "from"))?;
    let source = words[question_word + 2 + from..help]
        .iter()
        .copied()
        .skip_while(|word| matches!(*word, "the" | "a" | "an" | "this" | "that"))
        .collect::<Vec<_>>();
    (!source.is_empty()
        && source.len() <= 5
        && !source
            .iter()
            .any(|word| matches!(*word, "it" | "there" | "here" | "you" | "them")))
    .then(|| source.join(" "))
}

fn alternative_method_question<'a>(draft: &'a str, speaker: &str) -> Option<&'a str> {
    let question = opening_question::question_for_speaker(speaker, draft)?;
    if question.contains(['"', '“', '”', '‘', ':']) {
        return None;
    }
    let lower = question.to_ascii_lowercase();
    [
        "how else could we ",
        "how else can we ",
        "what other way could we ",
        "what other way can we ",
        "could you suggest another way to ",
        "can you suggest another way to ",
        "could you suggest a different way to ",
        "can you think of a different way to ",
        "can you think of another way to ",
    ]
    .iter()
    .find_map(|lead| lower.strip_prefix(lead))
    .filter(|method| !method.trim().is_empty())
    .map(|_| question)
}

fn alternative_uses_local_detail(line: &str, visible: &str) -> bool {
    let words = |text: &str| {
        text.to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let local = words(visible);
    words(line).iter().any(|word| {
        word.len() >= 3
            && ![
                "ask", "before", "can", "check", "compare", "could", "count", "first", "from",
                "have", "here", "know", "look", "make", "more", "read", "see", "that", "the",
                "their", "then", "there", "thing", "this", "want", "what", "which", "with",
                "without", "would", "you", "your",
            ]
            .contains(&word.as_str())
            && local.iter().any(|known| {
                known == word
                    || known.strip_suffix('s') == Some(word.as_str())
                    || word.strip_suffix('s') == Some(known.as_str())
            })
    })
}

fn grounded_alternative_methods(question: &str, visible: &str) -> Option<[String; 2]> {
    let asked = question.to_ascii_lowercase();
    let matches_word = |sentence: &str, terms: &[&str]| {
        sentence
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| terms.contains(&word))
    };
    let visible = visible.to_ascii_lowercase();
    if matches_word(&asked, &["count", "tally", "total"]) {
        let source = ["ledger", "manifest", "register", "logbook", "checklist"]
            .into_iter()
            .find(|source| matches_word(&visible, &[*source]))?;
        return Some([
            format!("We could check the {source} for a recorded count before moving anything."),
            format!("We could read the {source} first and compare its count with what we can see."),
        ]);
    }
    let asks_about_drawing = matches_word(&asked, &["drawing", "sketch", "picture"]);
    let shared_drawing = matches_word(&visible, &["drawing", "sketch", "picture", "drawn"]);
    if asks_about_drawing && shared_drawing {
        return Some([
            "We could describe the parts of the drawing we can each see from here and compare what we noticed.".into(),
            "We could start with the clearest mark on the drawing and see if we agree on its shape from here.".into(),
        ]);
    }
    None
}

pub(super) fn advice_kind(scene: &WayfindingScene, draft: &str) -> Option<Advice> {
    if trial_cue(draft).is_some()
        || evidence_source(draft).is_some()
        || requested_player_step(draft, &scene.speaker).is_some()
        || alternative_method_question(draft, &scene.speaker).is_some()
    {
        return Some(Advice::Coordination);
    }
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
        let clause = clause
            .rsplit(',')
            .map(str::trim)
            .find(|part| {
                ["how ", "what ", "where ", "which ", "is there "]
                    .iter()
                    .any(|lead| part.starts_with(lead))
            })
            .unwrap_or(clause);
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
            && words
                .windows(2)
                .any(|pair| matches!(pair, ["so", "she" | "he" | "they" | "we" | "someone"]));
        if asks_about_an_option
            || invitation_aim(clause).is_some()
            || matches!(
                words.as_slice(),
                [
                    "how",
                    "should" | "could" | "can" | "might" | "would" | "do",
                    "we" | "i",
                    ..
                ] | ["what", "should" | "can" | "could", "i" | "we", ..]
                    | ["what", "would", "work", ..]
                    | ["is", "there", "a", "way", ..]
            )
        {
            return Some(if explains {
                Advice::Explanation
            } else {
                Advice::Coordination
            });
        }
    }
    explains.then_some(Advice::Explanation)
}

pub(super) fn names_another_place(scene: &WayfindingScene, draft: &str, line: &str) -> bool {
    let draft = draft.to_lowercase();
    let line = line.to_lowercase();
    scene.exits.iter().any(|(place, _)| {
        let place = place.to_lowercase();
        if draft.contains(&place) || !line.contains(&place) {
            return false;
        }
        // A visitor may refer to a room by its final noun. Only let
        // that disambiguate a shared fact if the exit is unique and
        // the current place does not use the same noun. No movement.
        let Some(noun) = place.split_whitespace().last() else {
            return true;
        };
        let mentions = |text: &str| {
            text.split(|c: char| !c.is_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case(noun))
        };
        noun.len() < 3
            || !mentions(&draft)
            || mentions(&scene.here)
            || scene
                .exits
                .iter()
                .any(|(other, _)| !other.eq_ignore_ascii_case(&place) && mentions(other))
    })
}

/// The first question asks how the visitor can act. A subordinate clause
/// about the other person gives context, unless it separately asks for help.
fn requested_player_step(draft: &str, speaker: &str) -> Option<bool> {
    let question = draft
        .split_inclusive(['.', '!', '?', '\n'])
        .next()
        .filter(|part| part.trim_end().ends_with('?'))?;
    let question = question.trim().to_ascii_lowercase();
    if question.contains(['“', '”', '"']) {
        return None;
    }
    let name = speaker.to_ascii_lowercase();
    let question = question
        .split_once(',')
        .filter(|(prefix, _)| *prefix == name || name.split_whitespace().next() == Some(*prefix))
        .map_or(question.as_str(), |(_, rest)| rest.trim_start());
    let words = |clause: &str| {
        clause
            .split(|c: char| !c.is_alphabetic())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let modal = |word: &str| {
        matches!(
            word,
            "should" | "can" | "could" | "would" | "might" | "do" | "will"
        )
    };
    if words(question).windows(3).any(|terms| {
        matches!(terms[0].as_str(), "and" | "then") && modal(&terms[1]) && terms[2] == "you"
    }) {
        return None;
    }
    let action = question.split(',').map(words).find_map(|terms| {
        let (question_word, rest) = terms.split_first()?;
        let words_before_modal = match (question_word.as_str(), rest.first().map(String::as_str)) {
            ("what" | "which", Some("part" | "job" | "task" | "step")) => 1..=6,
            ("how" | "what" | "where", _) => 0..=0,
            _ => return None,
        };
        let index = words_before_modal.into_iter().find(|index| {
            rest.get(*index..).is_some_and(|tail| {
                matches!(tail,
                [helper, visitor, _, ..] if modal(helper) && visitor == "i")
            })
        })?;
        Some(rest[index + 2..].to_vec())
    })?;
    let asks_for_words = match action[0].as_str() {
        "tell" => !matches!(
            action.get(1).map(String::as_str),
            Some("whether" | "if" | "which" | "when" | "how" | "what")
        ),
        "say" | "explain" | "ask" | "address" | "reassure" | "answer" | "warn" => true,
        _ => false,
    };
    Some(asks_for_words)
}

pub(super) fn asks_player_step(draft: &str, speaker: &str) -> bool {
    requested_player_step(draft, speaker).is_some()
}

// Keep an explicitly assigned companion's part separate from the advice the
// visitor asked for. A description of that part isn't another player action.
fn speaker_condition(question: &str) -> Option<&str> {
    let lower = question.to_ascii_lowercase();
    let (index, marker) = [
        "while you ",
        "when you ",
        "as you ",
        "while your ",
        "when your ",
        "as your ",
    ]
    .into_iter()
    .flat_map(|marker| lower.match_indices(marker))
    .find(|(index, _)| *index == 0 || lower.as_bytes()[index - 1].is_ascii_whitespace())?;
    let start = index + marker.find("you")?;
    let condition = question[start..].split([',', '?', '!', '.']).next()?.trim();
    (!condition.is_empty()).then_some(condition)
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
    let recent = scene
        .recent
        .iter()
        .rev()
        .filter(|line| !names_another_place(scene, draft, line))
        .take(2)
        .collect::<Vec<_>>();
    let local_evidence = scene
        .evidence
        .iter()
        .filter(|line| !names_another_place(scene, draft, line))
        .collect::<Vec<_>>();
    let placement_question = draft
        .split_inclusive(['.', '!', '?', '\n'])
        .find(|sentence| sentence.trim_end().ends_with('?'))
        .map(str::trim)
        .unwrap_or(draft);
    let trial = (kind == Advice::Coordination)
        .then(|| trial_cue(draft))
        .flatten();
    let evidence = (kind == Advice::Coordination && trial.is_none())
        .then(|| evidence_source(draft))
        .flatten();
    let voice_goal = (kind == Advice::Coordination && trial.is_none() && evidence.is_none())
        .then(|| invitation_aim(draft))
        .flatten();
    let player_step = (kind == Advice::Coordination && voice_goal.is_none())
        .then(|| requested_player_step(draft, &scene.speaker))
        .flatten();
    let alternative = (kind == Advice::Coordination
        && trial.is_none()
        && evidence.is_none()
        && voice_goal.is_none()
        && player_step.is_none())
    .then(|| alternative_method_question(draft, &scene.speaker))
    .flatten();
    let alternative_evidence = alternative.map(|_| {
        let local = local_evidence
            .iter()
            .map(|line| line.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        format!("{setting} {local}")
    });
    if let Some(methods) = alternative
        .zip(alternative_evidence.as_deref())
        .and_then(|(question, visible)| grounded_alternative_methods(question, visible))
    {
        let raw = generate(request(
            Role::Narrator,
            format!(
                concat!(
                    "You are {}. Your outlook is {}. The visitor asks {}. ",
                    "Choose the next check you would suggest. The visitor can decide whether to try it. ",
                    "Choose first for {} or second for {}."
                ),
                scene.speaker, scene.own_persona, json!(draft), json!(methods[0]), json!(methods[1]),
            ),
            json!({"choice":{"enum":["first","second"]}}),
            &["choice"],
        ))
        .ok()?;
        let response: Value = serde_json::from_str(&raw).ok()?;
        let line = match response["choice"].as_str() {
            Some("first") => &methods[0],
            Some("second") => &methods[1],
            _ => return None,
        };
        let wire = json!({"act":"respond","basis":setting.chars().take(260).collect::<String>(),"line":line,"original":draft});
        let text = format!("Open scene: {wire}");
        return (text.len() <= locallore::contracts::MAX_TEXT_BYTES)
            .then_some((text, "Ask for practical advice"));
    }
    let alternative_prompt = |question: &str| {
        format!(
            concat!(
                "Speak as {} at {}. Your outlook: {}. The visitor asks for a different method: {}. ",
                "Local scene: {}. Shared evidence: {}. Recent conversation: {}. ",
                "Begin with 'We could' and a concrete verb such as compare, read, count, or ask. ",
                "Name one object or person from the local scene and use it in a check that answers ",
                "the visitor's question. Respect any action they want to avoid. The visitor decides ",
                "whether to try it. Nobody has agreed, acted, or checked anything new. ",
                "If necessary, ask a question about one concrete detail already in the scene."
            ),
            scene.speaker, scene.here, scene.own_persona, json!(question), json!(setting),
            json!(local_evidence), json!(recent),
        )
    };
    let lower_question = placement_question.to_ascii_lowercase();
    let speech_question = lower_question
        .match_indices(" while you ")
        .find(|(at, _)| lower_question[..*at].contains(" i "))
        .map_or(placement_question, |(at, _)| {
            placement_question[..at].trim_end()
        });
    let speech_prompt = || {
        format!(
        "You are {} in {}. A visitor asks for words they can use with someone else. Their question: {}. Relevant local facts: {}. Suggest what the visitor can say to those people. Keep their requested message and any uncertainty. Begin Tell them, Say that, Explain that, Ask them, or Let them know. Use indirect speech without quotation marks. Don't add a new recipient, time, commitment, or outcome.",
        scene.speaker, scene.here, json!(speech_question), json!(local_evidence),
    )
    };
    let companion_part = speaker_condition(placement_question).map_or_else(String::new, |condition| {
        format!(" The visitor described YOUR part of the plan: {}. In those words, 'you' and 'your' mean you, the speaker. Leave that part to yourself. Give only the visitor's next step, independently of describing your own part.", json!(condition))
    });
    let limit = scene
        .perception_limits
        .iter()
        .find(|fact| !names_another_place(scene, draft, fact));
    let context = scene
        .advice_context
        .as_deref()
        .filter(|fact| !names_another_place(scene, draft, fact));
    let player_step_prompt = || {
        if let Some(boundary) = limit.filter(|_| companion_part.is_empty()) {
            // Answer from the known limit, not a tool or vantage point
            // the player explicitly says they lack.
            return format!("{boundary} Explain that limitation and suggest asking someone else who can. Reply under 18 words.");
        }
        if let Some(details) =
            super::wayfinding::opening_pair(scene, draft).filter(|_| companion_part.is_empty())
        {
            return format!("Your friend asks: {draft} Use only these details: {details} Give a short answer to your friend. What could you both check? Use one specific detail.");
        }
        if let Some(details) = context.filter(|_| companion_part.is_empty()) {
            if placement_question
                .split(|c: char| !c.is_alphabetic())
                .any(|w| w.eq_ignore_ascii_case("dark") || w.eq_ignore_ascii_case("darkness"))
            {
                return format!("Facts: {details}. They ask: {placement_question} Suggest a specific way to tell things apart by touch if they cannot see. Give one reason it might work. 18 words.");
            }
            return format!("Question: {placement_question} Available evidence: {details} Suggest how I could work around the limitation. Speak to me in one short sentence.");
        }
        format!(
            "You are {}. A visitor asks for your advice: {}. Conditions you both know: {}. Scene: {}. Previous remarks: {}. Answer the visitor in person. Suggest one specific action they could try under those constraints. Say which object to use and how, or explain the obstacle and a way around it. Nobody has tried it yet.{companion_part} Keep it under 20 words.",
            scene.speaker, json!(placement_question),json!(local_evidence),json!(setting),json!(recent),
        )
    };
    let cue_prompt = |favor, criterion| {
        format!(
        "You are {} at {}. The visitor asks whether YOU could do this: {}. They want a cue: {}. Their full proposal: {}. Give one observable cue they could check if you try this together. Name a concrete object or change from the proposal. Use I for the work they ask you to do, and you for the visitor. The trial has not happened. Do not rehearse dialogue or ask about a past experience.",
        scene.speaker, scene.here, json!(favor), json!(criterion), json!(draft),
    )
    };
    let evidence_prompt = |source: &str| {
        format!(
        "You are {} at {}. The visitor asks what evidence to check: {}. The source they mean is {}. Shared scene: {}. Relevant shared details: {}. In one spoken sentence, name the source and say what to look for or compare. Tie the check to the thing the visitor wants to identify. If no entry is known, describe what would count as a match or ask about one identifying detail. Never fill in an example value, invent an entry, or claim anyone has checked it.",
        scene.speaker, scene.here, json!(draft), json!(source), json!(setting), json!(local_evidence),
    )
    };
    let initial_invitation = |aim: &str| {
        format!("Scene: {setting}.\nThe group wants to hear from one person: {aim}. Imagine they are here. What would you ask them, face to face, about the detail or choice that belongs to them? Address them as you or your. Leave the answer open, including the option to decline. Offer the visitor the exact words you would use, as quoted dialogue.")
    };
    let account = placement_account(setting, placement_question);
    let comparison = kind == Advice::Placement
        && account.is_some()
        && draft.split(|c: char| !c.is_alphanumeric()).any(|w| {
            ["same", "repeat", "again", "recreate", "replicate"]
                .contains(&w.to_ascii_lowercase().as_str())
        });
    // A stated message can be rehearsed without letting the model replace
    // it with a new subject, audience, or promise.
    if player_step == Some(true) {
        let lower = speech_question.to_ascii_lowercase();
        let content_at = [
            " we’re ",
            " we're ",
            " we are ",
            " we need ",
            " we haven’t ",
            " we haven't ",
        ]
        .iter()
        .filter_map(|lead| lower.find(lead))
        .min();
        if let Some(message) = content_at
            .and_then(|at| speech_question.get(at + 1..))
            .map(|words| words.trim().trim_end_matches('?'))
            .filter(|words| {
                words.len() <= 100 && !words.contains(['“', '”', '"', '.', '?', '!', ';'])
            })
        {
            let options = [
                format!("Tell them {message}."),
                format!("You can say {message}."),
            ];
            let response = generate(request(
                Role::Narrator,
                format!("You are {}. The visitor asks what to say. Choose a way to suggest the words they supplied: {}.", scene.speaker, json!(message)),
                json!({"text":{"enum":options}}), &["text"],
            )).ok()?;
            let value: Value = serde_json::from_str(&response).ok()?;
            let line = value["text"].as_str()?;
            if !options.iter().any(|option| option == line) {
                return None;
            }
            let wire = json!({"act":"respond","basis":setting.chars().take(260).collect::<String>(),"line":line,"original":draft});
            let text = format!("Open scene: {wire}");
            return (text.len() <= locallore::contracts::MAX_TEXT_BYTES)
                .then_some((text, "Suggest what to say"));
        }
    }
    let mut prompt = match kind {
        Advice::Placement if comparison => format!("Reported by a witness: {}\nWhat the visitor asks now: {placement_question}\nName the starting position already used for this observation. Suggest trying it without predicting the result. Speak briefly to the visitor.", account.as_deref().unwrap_or(setting)),
        Advice::Placement => format!("The visitor asks you, {}\nYou are {}. {}. Present setting: {}. Respond to the visitor with your own practical idea. Pick any one: a possible position, a constraint to respect, a check that could settle their question, or one missing fact. If the position is unknown, avoid specific directions. Give a short spoken answer.",json!(placement_question),scene.speaker,scene.disposition,account.as_deref().unwrap_or(&scene.here)),
        Advice::Explanation => format!("You are {}. {}\nSomebody else has explained the purpose of their gesture. Their words: {}\nReply to their proposal, as a listener. Acknowledge what THEY said about how THEY felt, then ask one concrete question or offer an option for the person affected. Don't decide, act, or claim to share what the visitor felt. One concise spoken reply.",scene.speaker,scene.disposition,json!(draft)),
        Advice::Coordination if trial.is_some() => {
            let (favor, criterion) = trial?;
            cue_prompt(favor, criterion)
        }
        Advice::Coordination if evidence.is_some() => evidence_prompt(evidence.as_deref()?),
        Advice::Coordination if voice_goal.is_some() => initial_invitation(voice_goal.as_deref().unwrap_or(draft)),
        Advice::Coordination if player_step == Some(true) => speech_prompt(),
        Advice::Coordination if player_step.is_some() => player_step_prompt(),
        Advice::Coordination if alternative.is_some() => alternative_prompt(alternative?),
        // Quoted questions in the opening can distract from the actual
        // visitor. When they ask how to use what is in front of them,
        // put the visible setup and their own request last.
        Advice::Coordination if recent.is_empty() && placement_question.ends_with('?')
            && placement_question.contains(" with ")
            && setting.contains('“') &&
            alternative_uses_local_detail(placement_question, setting) => {
                let setup = setting.split('“').next()?;
                format!("You are {}\n{setup} The visitor asks: {draft}\nWhat would you like to ask the person who knows best? Mention something specific you can see, in a single line.", scene.disposition)
            }
        Advice::Coordination => format!("Player asks: {}. Speak as {}. Both of you are in {}. Local scene: {}. Observations about this place: {}. Recent exchange: {}. Suggest one concrete thing the player can check or try in the place they asked about. Use only details in the local scene. In the player's question, 'your' refers to you, the speaker. Say 'my' when describing your own part. If you lack a detail, ask about it. Nothing has happened yet. Reply in one short sentence.",json!(draft),scene.speaker,scene.here,setting,json!(local_evidence),json!(recent)),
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
            (Advice::Coordination, _) if trial.is_some() => (
                json!({"text":{"type":"string","pattern":r"^(If|Feel|Listen|Watch|Wait|Check|Try|I can|I could|You’ll know|You'll know|You'd know) [^.!?\n]{5,140}[.!]$"}}),
                &["text"],
            ),
            (Advice::Coordination, _) if evidence.is_some() => (
                json!({"text":{"type":"string","pattern":r"^(Check|Look|Compare|Try|Ask|See if|Could you) [^.!?\n]{5,140}[.?!]$"}}),
                &["text"],
            ),
            (Advice::Coordination, _) if voice_goal.is_some() => (
                json!({"text":{"type":"string","pattern":r"^(I’d ask|We could ask|I would ask|Try asking), “(What did you|What would you|How did you|How would you|Would you like to|Which would you|Could you describe|How do you|What do you) [^.!?\n]{6,120}\?”$"}}),
                &["text"],
            ),
            (Advice::Coordination, _) if player_step == Some(true) => (
                json!({"text":{"type":"string","pattern":r"^(Tell them|Say that|Explain that|Ask them|Let them know) [^.!?
]{5,140}[.?!]$"}}),
                &["text"],
            ),
            (Advice::Coordination, 0)
                if player_step == Some(false)
                    && limit.is_none()
                    && companion_part.is_empty()
                    && trial.is_none()
                    && evidence.is_none()
                    && super::wayfinding::opening_pair(scene, draft).is_some() =>
            {
                (
                    json!({"text":{"type":"string","pattern":r"^(I|We|You|Could we|What if we) [^.!?*:\n]{12,110}[.?]$"}}),
                    &["text"],
                )
            }
            (Advice::Coordination, _) if player_step.is_some() => (
                json!({"text":{"type":"string","pattern":r"^[^.!?\n]{6,150}[.?!]$"}}),
                &["text"],
            ),
            (Advice::Coordination, _) if alternative.is_some() => (
                json!({"text":{"type":"string","pattern":r"^((We could|You could|I could|Could we) (compare|check|read|count|examine|review|match|ask|describe|look at|listen to)|Which|What) [^.!?\n]{5,130}[.?!]$"}}),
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
        let reply = if voice_goal.is_some() {
            invitation_reply(&raw, draft, &scene.speaker)
        } else {
            spoken_reply(&raw, draft, &scene.speaker)
        };
        if let Some(line) = reply.filter(|line| {
            let addresses_trial = trial.is_none_or(|(favor, _)| {
                let spoken = line.to_ascii_lowercase();
                favor
                    .to_ascii_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|word| {
                        word.len() > 3
                            && ![
                                "about", "after", "against", "before", "could", "give", "help",
                                "just", "like", "make", "please", "that", "this", "what", "when",
                                "where", "while", "with", "would", "your",
                            ]
                            .contains(word)
                    })
                    .any(|detail| {
                        spoken
                            .split(|c: char| !c.is_alphanumeric())
                            .any(|word| word == detail)
                    })
            });
            let names_source = evidence.as_ref().is_none_or(|source| {
                line.to_ascii_lowercase().contains(source)
                    && record_advice_supported(
                        line,
                        &format!("{draft} {setting} {}", json!(local_evidence)),
                    )
            });
            let uses_local_detail = alternative_evidence
                .as_ref()
                .is_none_or(|visible| alternative_uses_local_detail(line, visible));
            let responds_to_limit = player_step != Some(false)
                || trial.is_some()
                || evidence.is_some()
                || !companion_part.is_empty()
                || limit.is_none_or(|source| alternative_uses_local_detail(line, source));
            addresses_trial
                && !line.to_lowercase().contains("address the visitor")
                && !line
                    .trim_end_matches(['.', '!', '?'])
                    .trim_end()
                    .ends_with([',', ':', ';'])
                && responds_to_limit
                && names_source
                && uses_local_detail
                && advice_supported(scene, draft, setting, line, kind)
        }) {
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
        prompt = if let Some((favor, criterion)) = trial {
            format!("{} Point to something they can sense. Keep this a plan, and leave the result open.", cue_prompt(favor, criterion))
        } else if let Some(source) = &evidence {
            format!("{} Start with Look for, Compare, or Ask. Describe a match you could recognize using the scene or the visitor's question. Use ordinary words, with no substitute values or placeholders.", evidence_prompt(source))
        } else if let Some(aim) = &voice_goal {
            format!("{} is helping a visitor make room for someone to answer. The open question for that person concerns this: {aim}. Offer a single, short example of what you could ask that person about their experience or preference. Use your own words.", scene.speaker)
        } else if player_step == Some(true) {
            format!(
                "{} Give usable words about their question, not instructions about an object.",
                speech_prompt()
            )
        } else if let Some(facts) = super::wayfinding::opening_pair(scene, draft)
            .filter(|_| player_step.is_some() && limit.is_none() && companion_part.is_empty())
        {
            format!("Your visitor asks {}. You see this: {facts} What would you suggest, and why? Answer them in a single spoken sentence using the facts in front of you.", json!(draft))
        } else if player_step.is_some() {
            format!("{} If you cannot identify the exact signal, ask them to check one particular object from the local evidence.", player_step_prompt())
        } else if let Some(question) = alternative {
            format!(
                "{} Give a specific proposed next step instead of repeating the goal.",
                alternative_prompt(question)
            )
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
    if prefix.len() < 8
        || !draft
            .to_lowercase()
            .contains(&prefix.join(" ").to_lowercase())
        || suggestion.split_whitespace().count() < 6
        || !["we can ", "we could ", "you could ", "try ", "let "]
            .iter()
            .any(|p| suggestion.to_lowercase().starts_with(p))
        || !line
            .trim_end_matches(['?', '!'])
            .trim_end()
            .ends_with(['\'', '’'])
    {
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
    if names_another_place(scene, draft, line) {
        return false;
    }
    if kind == Advice::Coordination {
        let input = draft.to_lowercase();
        let output = line.to_lowercase();
        if requested_player_step(draft, &scene.speaker) == Some(false)
            && speaker_condition(draft).is_some()
            && speaker_condition(line).is_some()
        {
            return false;
        }
        for lead in ["while your ", "when your ", "as your "] {
            if let Some((_, rest)) = input.split_once(lead) {
                if rest
                    .split(|c: char| !c.is_alphanumeric())
                    .next()
                    .is_some_and(|part| {
                        !part.is_empty() && output.contains(&format!("your {part}"))
                    })
                {
                    return false;
                }
            }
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
    let mut tail = "";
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
                    tail = draft[index + ch.len_utf8()..].trim();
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
    // A short quoted cue can be followed by an unquoted question to the speaker.
    if open.is_none() && tail.ends_with('?') {
        spans.push(tail);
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
    if tail.ends_with(['—', '–', '-', ',', ':', ';', '…'])
        || tail
            .split_whitespace()
            .last()
            .is_some_and(|word| matches!(word.to_lowercase().as_str(), "the" | "a" | "an"))
    {
        return false;
    }
    let tokens = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let reply = tokens(line);
    let role = tokens(persona);
    !reply
        .windows(7)
        .any(|part| role.windows(7).any(|original| original == part))
}
/// In dialogue, a speaker describes their own thoughts in the first person.
/// Mentioning a name alone (for example on a drawing) is still legitimate.
pub(super) fn narrates_own_mind(line: &str, speaker: &str) -> bool {
    let words = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let line = words(line);
    let name = words(speaker);
    if name.is_empty() {
        return false;
    }
    line.iter()
        .enumerate()
        .filter(|(_, w)| *w == &name[0])
        .any(|(start, _)| {
            let rest = &line[start..];
            let skip = if rest.starts_with(&name) {
                name.len()
            } else {
                1
            };
            let verb = rest.get(skip).map(String::as_str);
            let action = rest.get(skip + 1).map(String::as_str);
            matches!(
                verb,
                Some("thinks" | "wants" | "believes" | "knows" | "wonders" | "feels" | "hopes")
            ) || matches!(verb, Some("is" | "was" | "s"))
                && matches!(
                    action,
                    Some(
                        "thinking"
                            | "hoping"
                            | "wondering"
                            | "feeling"
                            | "deciding"
                            | "worried"
                            | "ready"
                    )
                )
        })
}
/// Scene prose can lead the model to repeat its own name as the subject
/// of a past-tense observation. That name and "I" refer to the same speaker.
pub(super) fn first_person_observation(line: String, speaker: &str) -> String {
    if line.contains(['"', '“', '”']) {
        return line;
    }
    for name in [
        speaker,
        speaker.split_whitespace().next().unwrap_or(speaker),
    ] {
        if name.is_empty() {
            continue;
        }
        for (at, _) in line.match_indices(name) {
            let before = line[..at].trim_end();
            let subject_position = before.is_empty()
                || before.ends_with(['.', ';', ','])
                || before
                    .split_whitespace()
                    .last()
                    .is_some_and(|word| matches!(word, "and" | "but"));
            let after = &line[at + name.len()..];
            if subject_position
                && after.starts_with(char::is_whitespace)
                && after
                    .split(|c: char| !c.is_alphanumeric())
                    .find(|word| !word.is_empty())
                    .is_some_and(|word| {
                        matches!(
                            word,
                            "missed"
                                | "saw"
                                | "heard"
                                | "noticed"
                                | "ran"
                                | "watched"
                                | "checked"
                                | "looked"
                                | "read"
                                | "drew"
                                | "wrote"
                                | "waited"
                        )
                    })
            {
                return format!("{}I{after}", &line[..at]);
            }
        }
    }
    line
}

pub(super) fn spoken_reply(raw: &str, draft: &str, speaker: &str) -> Option<String> {
    spoken_field(raw, draft, speaker, "text")
}

fn spoken_field(raw: &str, draft: &str, speaker: &str, field: &str) -> Option<String> {
    let value: Value = serde_json::from_str(raw).ok()?;
    let line = value[field]
        .as_str()?
        .trim()
        .trim_matches(['"', '“', '”'])
        .trim();
    // A capped JSON string sometimes ends in the middle of the next sentence.
    // Keep the complete response when present; never manufacture its ending.
    let end = line.rfind(['.', '?', '!'])?;
    let line = line.get(..=end)?.trim();
    require_complete_wording(line).ok()?;
    let first = speaker.split_whitespace().next()?;
    let names_self = line.starts_with(first)
        && line
            .get(first.len()..)
            .is_some_and(|tail| tail.starts_with(' '));
    ((8..=200).contains(&line.len())
        && !names_self
        && !narrates_own_mind(line, speaker)
        && line.ends_with(['.', '?', '!'])
        && !line.chars().any(char::is_control)
        && !line.contains(['“', '”', '"', '*', '[', ']'])
        && !echoes_player(draft, line))
    .then(|| line.to_owned())
}

pub(super) fn question_after_recall(draft: &str) -> Option<&str> {
    let (_, rest) = draft.split_once('?')?;
    let next = rest.trim();
    (next.ends_with('?') && !next.trim_end_matches('?').contains(['!', '?', ';', '\n']))
        .then_some(next)
}

pub(super) fn answer_contact_followup(
    speaker: &str,
    evidence: &str,
    question: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<Result<String, Fallback>> {
    if !["I saw that you tapped ", "I saw that you knocked "]
        .iter()
        .any(|prefix| evidence.starts_with(prefix))
        || !question.split(|ch: char| !ch.is_alphabetic()).any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "sound" | "hear" | "listen" | "vibration" | "cue" | "signal" | "carry"
            )
        })
    {
        return None;
    }
    let prompt = format!(
        "You are {speaker}. You already told the visitor what you saw: {}. Answer their separate question: {}. The source only establishes the contact. Choose a relevant next check: compare positions, check whether a quieter cue reaches the listener, or check whether the pattern is recognizable. Nobody has done this check yet.",
        json!(evidence), json!(question),
    );
    Some(
        generate(request(
            Role::Narrator,
            prompt,
            json!({
                "response":{"enum":["position","audible","pattern"]}
            }),
            &["response"],
        ))
        .and_then(|raw| {
            let reading: Value =
                serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
            let line = match reading["response"].as_str() {
                Some("position") => "Let's compare the same cue from both spots before we use it.",
                Some("audible") => {
                    "I'd have to listen from where it's meant to reach. Could you try it there?"
                }
                Some("pattern") => {
                    "I'd compare the two patterns from one spot and see if I can tell them apart."
                }
                _ => return Err(Fallback::WordingRejected),
            };
            Ok(line.to_owned())
        }),
    )
}

// A player can ask about visibility before showing anything. Parse only
// the condition for context. The conditional supplies no new evidence.
pub(super) fn possible_gesture(
    speaker: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let lower = opening_question::question_for_speaker(speaker, draft)?.to_lowercase();
    let (gesture, query) = lower.strip_prefix("if ")?.split_once(',')?;
    if ![
        "could you see",
        "would you see",
        "can you see",
        "would you notice",
        "could you spot",
    ]
    .iter()
    .any(|prefix| {
        query
            .trim()
            .strip_prefix(prefix)
            .is_some_and(|tail| matches!(tail, " it" | " that" | " the signal" | " my hand"))
    }) {
        return None;
    }
    if gesture.contains([';', '\n', '!', '.', '?'])
        || gesture
            .split_whitespace()
            .any(|w| matches!(w, "deny" | "decline" | "refuse" | "cancel" | "and" | "but"))
    {
        return None;
    }
    let motion = locallore::engine::Engine::visible_player_action(gesture)?;
    let prompt = format!(
        "Speak as {}. The visitor asks {}. The movement {} is only hypothetical. Explain that you would need to test its visibility, then invite them to show you. No agreement or test yet.",
        speaker, json!(draft), json!(motion)
    );
    let raw = generate(request(
        Role::Narrator, prompt,
        json!({"text":{"type":"string","pattern":r"^I('d| would) (need|want) to (check|test|try) (that|it|the signal|the movement)( from here| first|)[.] (Can|Would|Could) you (show me|try it|do it)( once| from there| so I can watch|)[?]$"}}),
        &["text"],
    )).ok()?;
    let answer: Value = serde_json::from_str(&raw).ok()?;
    let line = answer["text"].as_str()?;
    Some(line.to_owned())
}

/// A single quotation can be the visitor's actual question, with no
/// instruction to perform it. A separate physical clause stays intact.
pub(super) fn quoted_conditional(draft: &str) -> bool {
    let text = draft.trim();
    let Some(question) = text
        .strip_prefix('“')
        .and_then(|s| s.strip_suffix('”'))
        .or_else(|| text.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
    else {
        return false;
    };
    !question.contains(['“', '”', '"']) && hypothetical_question(question)
}

/// A connective before "what if" is not a job for the listener. A
/// supposition followed by a question about its consequence is still a
/// possibility. Preserve separate instructions and the original wording.
pub(super) fn framed_alternative(draft: &str) -> bool {
    let lower = draft.trim().to_ascii_lowercase();
    let Some(body) = lower.strip_suffix('?') else {
        return false;
    };
    if body.contains([';', '!', '?', '"', '“', '”']) {
        return false;
    }
    if let Some((prefix, _)) = lower.split_once("what if ") {
        let words = super::named_parties::tokens(prefix);
        return (1..=2).contains(&words.len())
            && words
                .iter()
                .all(|w| matches!(w.as_str(), "then" | "so" | "but" | "and" | "or" | "well"))
            && hypothetical_question(&lower[prefix.len()..]);
    }
    let Some(idea) = body
        .strip_prefix("suppose ")
        .or_else(|| body.strip_prefix("supposing "))
    else {
        return false;
    };
    let Some((premise, consequence)) = idea.split_once(['.', '\n']) else {
        return false;
    };
    if premise.trim().is_empty() || consequence.trim().contains(['.', '\n']) {
        return false;
    }
    let mut words = consequence.split_whitespace();
    matches!(words.next(), Some("would" | "could" | "might" | "does"))
        && matches!(words.next(), Some("that" | "this" | "it"))
}

/// An explicit hypothetical cannot supply a role, consent, or a performed clause.
pub(super) fn hypothetical_question(draft: &str) -> bool {
    let text = draft.trim().to_lowercase();
    let Some(body) = text.strip_suffix('?') else {
        return false;
    };
    if body.contains(['.', '!', ';', '\n']) {
        return false;
    }
    if let Some((_, consequence)) = body.trim_end_matches('?').split_once('?') {
        // Two questions can form one conditional. Keep direct invitations
        // out of a purely speculative turn.
        let mut words = consequence.split_whitespace();
        if consequence.contains('?')
            || !matches!(words.next(), Some("would" | "could" | "might"))
            || matches!(words.next(), None | Some("you" | "we" | "i"))
        {
            return false;
        }
    }
    [
        "what would happen if ",
        "what could happen if ",
        "what happens if ",
        // A bystander, object, group or circumstance can be the subject.
        "what if ",
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
}

pub(super) fn answer_hypothetical(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    // Preserve the person who gets the choice. The assistant must not
    // replace "let them choose" with a decision by the two speakers.
    let lower = draft.trim_end_matches('?').to_ascii_lowercase();
    let delegated = lower.split_once(" let ").and_then(|(_, rest)| {
        [" choose ", " decide ", " pick ", " vote ", " select "]
            .iter()
            .find_map(|action| rest.split_once(action))
            .map(|(who, _)| who.trim())
            .filter(|name| {
                !name.is_empty()
                    && name.split_whitespace().count() <= 4
                    && !name.split_whitespace().any(|word| {
                        matches!(
                            word,
                            "me" | "my" | "you" | "your" | "us" | "our" | "them" | "him" | "her"
                        )
                    })
            })
    });
    let names = scene
        .present_helpers
        .iter()
        .chain(scene.exits.iter().flat_map(|(_, people)| people))
        .filter(|person| {
            person.split_whitespace().next().is_some_and(|first| {
                lower
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w.eq_ignore_ascii_case(first))
            })
        })
        .collect::<Vec<_>>();
    let pair = draft
        .trim()
        .trim_end_matches('?')
        .split_once('?')
        .filter(|(_, tail)| !tail.trim().is_empty());
    if let Some((idea, question)) = pair {
        // Answer the consequence, not the mere presence of a character or
        // object in the proposal. The checked result can only be speech.
        let question = question.trim();
        if let Some(line) = sound_audience(question)
            .and_then(|_| check_perception(scene, &format!("{question}?"), idea, &mut generate))
        {
            let wire = json!({"act":"respond","original":draft,"line":line});
            let text = format!("Open scene: {wire}");
            if text.len() <= locallore::contracts::MAX_TEXT_BYTES {
                return Some((text, "Consider what might happen"));
            }
        }
        if delegated.is_none() && names.is_empty() {
            if let Some(line) = super::opening_question::assess_change(scene, draft, &mut generate)
            {
                let text = format!(
                    "Open scene: {}",
                    json!({"act":"respond","original":draft,"line":line})
                );
                if text.len() <= locallore::contracts::MAX_TEXT_BYTES {
                    return Some((text, "Consider what might happen"));
                }
            }
        }
        let premise = super::named_parties::tokens(idea);
        let perspective = super::named_parties::tokens(question);
        let first = if premise.iter().any(|s| s == "we")
            && premise
                .iter()
                .chain(&perspective)
                .any(|s| s == "us" || s == "our")
        {
            format!("Speak to a friend. They ask {draft} Respect the roles: we = you and your friend. Give a short conditional answer. Don't promise anything.")
        } else if perspective.iter().any(|s| s == "me") {
            format!("A friend asks: {draft} Answer thoughtfully in one short sentence. Don't make promises.")
        } else {
            format!("A friend asks: {draft} Answer yes, no, or maybe and explain why. Only a single spoken sentence. No special privileges.")
        };
        let second = format!("You are {} at {}. Imagine {}. A friend asks {}? Give one practical reason for or against the idea. No agreement yet. One brief spoken reply.", scene.speaker, scene.here, json!(idea), question);
        for prompt in [first, second] {
            let raw = generate(request(
                Role::Narrator,
                prompt,
                json!({"text":{"type":"string","maxLength":176}}),
                &["text"],
            ))
            .ok()?;
            let Some(line) = spoken_reply(&raw, draft, &scene.speaker) else {
                continue;
            };
            if scene.assigns_self_as_other(&line)
                || line.contains('?')
                || line.contains("I will ")
                || line.contains("I'll ")
            {
                continue;
            }
            let wire = json!({"act":"respond","original":draft,"line":line});
            let text = format!("Open scene: {wire}");
            if text.len() <= locallore::contracts::MAX_TEXT_BYTES {
                return Some((text, "Consider what might happen"));
            }
        }
    }
    if pair.is_none() {
        if let Some((helper, player)) = lower
            .strip_prefix("what if you ")
            .and_then(|s| s.split_once(" while i "))
        {
            // Discussion has no work proposal on the wire. Keep the roles
            // visible without assuming a commitment or the trial's result.
            let prompt = format!("Imagine I {player} while you {helper}. What could we figure out together? Start with We could. One short sentence.");
            if let Some(line) =
                super::free_voice::spoken_reply(&scene.speaker, draft, prompt, &mut generate)
                    .filter(|s| {
                        let terms = super::named_parties::tokens(s);
                        terms
                            .iter()
                            .any(|w| matches!(w.as_str(), "might" | "could" | "would"))
                            && !s.contains("I'll")
                            && !s.contains("I will")
                            && scene.unsupported_object(draft, s).is_none()
                    })
            {
                let wire = json!({"act":"respond","original":draft,"line":line});
                let text = format!("Open scene: {wire}");
                if text.len() <= locallore::contracts::MAX_TEXT_BYTES {
                    return Some((text, "Consider what might happen"));
                }
            }
        }
    }
    let consultation = if pair.is_some() {
        // A question about a specific consequence needs its own reply.
        None
    } else if let Some(who) = delegated {
        Some([
            format!("We could give {who} a choice and try their version once before we commit."),
            format!(
                "I’d ask {who} first. If they’d rather watch, we could keep the original plan."
            ),
        ])
    } else if let [who] = names.as_slice() {
        if lower.split_whitespace().any(|w| {
            matches!(
                w,
                "invite" | "invited" | "ask" | "asked" | "consult" | "consulted"
            )
        }) {
            Some([
                format!("We could ask {who}. Until they answer, I wouldn’t count on their help."),
                format!("That might work if {who} agrees. I’d want to hear their terms first."),
            ])
        } else {
            None
        }
    } else {
        None
    };
    if let Some(lines) = consultation {
        let prompt=format!("You are {}. {} Question: {}. Nobody has acted. Pick a reply reflecting your own priorities. Which next step would you suggest?",scene.speaker,scene.own_persona,json!(draft));
        let raw = generate(request(
            Role::Narrator,
            prompt,
            json!({"reply":{"enum":lines}}),
            &["reply"],
        ))
        .ok()?;
        let result: Value = serde_json::from_str(&raw).ok()?;
        let line = result["reply"].as_str()?;
        if !lines.iter().any(|item| item == line) {
            return None;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        let text = format!("Open scene: {wire}");
        return (text.len() <= locallore::contracts::MAX_TEXT_BYTES)
            .then_some((text, "Consider who decides"));
    }
    if lower.contains(" if you ")
        && ["cue", "gesture", "signal"]
            .iter()
            .any(|t| lower.contains(t))
        && lower.contains("show")
    {
        if let Some(method) = scene
            .division
            .as_ref()
            .filter(|role| role.helper == scene.speaker)
            .and_then(locallore::engine::Engine::signal_idea)
        {
            let lines = [
                format!("I could {method}. You could tell me whether it’s clear."),
                format!("If I were to {method}, would you know when to start?"),
            ];
            let raw = generate(request(Role::Narrator,format!("You are {}. {} Consider {} without performing it. Choose a suggestion from {}.",scene.speaker, scene.disposition,json!(draft),json!(lines)),json!({"reply":{"enum":lines}}),&["reply"])).ok()?;
            let result: Value = serde_json::from_str(&raw).ok()?;
            let line = result["reply"].as_str()?;
            if !lines.iter().any(|allowed| allowed == line) {
                return None;
            }
            let wire = json!({"act":"respond","original":draft,"line":line});
            return Some((format!("Open scene: {wire}"), "Consider a proposed cue"));
        }
    }
    if let Some(contact) = &scene.hypothetical_contact {
        let prompt = format!(
            "You are {}, at {}. {} The visitor asks what might happen, without doing it: {}. The proposed contact is {}. What would you suggest first: check whether the pattern is distinct, check from the place the signal needs to reach, or agree on its meaning before using it? Choose one. Return JSON only.",
            scene.speaker, scene.here, scene.disposition, json!(draft), json!(contact),
        );
        let raw = generate(request(
            Role::Narrator,
            prompt,
            json!({
                "response":{"enum":["pattern","reach","meaning"]}
            }),
            &["response"],
        ))
        .ok()?;
        let chosen: Value = serde_json::from_str(&raw).ok()?;
        let line = match chosen["response"].as_str()? {
            "pattern" => {
                "It could make a distinct sound. I'd compare both patterns before counting on it."
            }
            "reach" => "We'd have to listen from the place you want the sound to reach.",
            "meaning" => {
                "Someone might hear it. We'd have to agree what it means before using it as a cue."
            }
            _ => return None,
        };
        let wire = json!({"act":"respond","original":draft,"line":line});
        let text = format!("Open scene: {wire}");
        return (text.len() <= locallore::contracts::MAX_TEXT_BYTES)
            .then_some((text, "Consider what might happen"));
    }
    // A visit under discussion is context for a suggestion, never a move.
    // The helper and everyone listening must have heard the invitation.
    let destination = lower
        .split_whitespace()
        .any(|w| w == "there")
        .then(|| {
            scene.shared_cue_context.iter().find_map(|line| {
                line.strip_prefix("I invite you to help with ")?
                    .strip_suffix(" [come along]")
            })
        })
        .flatten();
    let trip = destination.map(|terms| format!(
        "The proposed visit was {}. Answer what you personally could do there. Keep the other person's answer open.",
        json!(terms))).unwrap_or_default();
    // A revised proposal often refers to something in the last answer.
    // The speaker and all listeners must share this context. Earlier ideas
    // are alternatives, not evidence that any of them were carried out.
    let exchange = scene.recent.iter().rev().take(2).collect::<Vec<_>>();
    let revised = (!exchange.is_empty() && trip.is_empty()).then(|| {
        format!(
            "You are {}. {} In your last exchange (most recent first): {}. The visitor now asks {}. What difference would this new idea make? Give one practical consequence, reason or reservation. No one has acted. Speak directly in one short sentence, without repeating the question.",
            scene.speaker, scene.disposition, json!(exchange), json!(draft),
        )
    });
    let situated = || {
        format!(
        "You are {}, at {}. {}\nWhat you can see: {}. {trip}\nThe visitor asks about an action that hasn't happened: {}. Give one practical possibility or limitation in character. Answer using could, might, or would. Do not assign work, agree to a task, or say that anyone did it. Answer in one brief sentence.",
        scene.speaker, scene.here, scene.disposition, json!(scene.evidence), json!(draft),
    )
    };
    // Reconsider with scene facts instead of guessing a missing reference.
    // A rejected wording does not by itself make the player's intent ambiguous.
    let limit = || {
        let voice = format!("You are {}. {}", scene.speaker, scene.disposition);
        format!("{voice} A visitor suggests: {draft} What is one difficulty with that? Answer as yourself, in a few words.")
    };
    // A rejected paraphrase is a voice problem, not a second meaning
    // for the player's question. Let the subject of the idea lead the
    // reply instead of forcing a particular pronoun or sentence start.
    let risk = || {
        format!(
        "Visitor: {}. You have doubts. Warn them what might go wrong with one specific part of this. Speak in ten simple words.",
        json!(draft),
    )
    };
    let practical = || {
        format!(
        "You are {}. {} They ask {}. Give a practical objection or benefit in one line of dialogue. What could happen? No repetition. Under twelve words.",
        scene.speaker, scene.disposition, json!(draft),
    )
    };
    for (prompt, retry) in revised
        .into_iter()
        .chain(std::iter::once_with(situated))
        .chain(trip.is_empty().then(limit))
        .map(|prompt| (prompt, false))
        // Refocus on the proposed method before adding the character's
        // wider concerns again. Those can otherwise replace the proposal.
        .chain(
            (trip.is_empty() && pair.is_none())
                .then(risk)
                .map(|p| (p, true)),
        )
        .chain(
            (trip.is_empty() && pair.is_none())
                .then(practical)
                .map(|p| (p, true)),
        )
    {
        let shape = if retry {
            json!({"type":"string","maxLength":180})
        } else {
            json!({"type":"string","pattern":r"^(I|We|You|They|That|It) (could|might|would) [^.!?\n]{6,133}[.]$"})
        };
        let raw = generate(request(
            Role::Narrator,
            prompt,
            json!({"text":shape}),
            &["text"],
        ))
        .ok()?;
        let Some(mut line) = spoken_reply(&raw, draft, &scene.speaker) else {
            continue;
        };
        if retry {
            if let Some(end) = line.find(". ") {
                line.truncate(end + 1);
            }
            if !super::division::shares_subject(&line, draft)
                || !displayable_speech(&line, &scene.own_persona)
                || scene.assigns_self_as_other(&line)
                || names_another_place(scene, draft, &line)
            {
                continue;
            }
        }
        let lower = line.to_lowercase().replace('’', "'");
        if scene.unsupported_object(draft, &line).is_some()
            || !lower
                .split_whitespace()
                .any(|word| matches!(word, "could" | "might" | "would"))
            || lower.contains("i will")
            || lower.contains("i'll")
        {
            continue;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        let text = format!("Open scene: {wire}");
        if text.len() <= locallore::contracts::MAX_TEXT_BYTES {
            return Some((text, "Consider what might happen"));
        }
    }
    None
}

pub(super) fn recount_contact(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let (source, count) = scene.contact_report?;
    let prompt = format!(
        "You are {}, at {}. {} The visitor asks {}. You counted {count} by watching. The sound and vibration were not measured. Decide whether it's most useful to explain what you could honestly tell someone, or propose a fresh listening check. Leave any new work or telling the other person up to the visitor.",
        scene.speaker, scene.here, scene.disposition, json!(draft),
    );
    let raw = generate(request(
        Role::Narrator,
        prompt,
        json!({
            "response":{"enum":["account","check"]}
        }),
        &["response"],
    ))
    .ok()?;
    let selection: Value = serde_json::from_str(&raw).ok()?;
    let remark = match selection["response"].as_str()? {
        "account" => {
            "That's what I could tell them. I can't say what they'd hear from somewhere else."
        }
        "check" => "We'd need a listening check before we could vouch for the sound.",
        _ => return None,
    };
    let line = format!("I counted {count} by watching. {remark}");
    let wire = json!({"act":"respond","line":line,"original":draft,"contact_report":source});
    let text = format!("Open scene: {wire}");
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES)
        .then_some((text, "Recall the visual count"))
}

pub(super) fn signal_response(
    speaker: &str,
    direction: &str,
    motion: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let speech = spoken_words(draft);
    let prompt = format!(
            "You are {}. {} You saw this: {}. The player says {}. Should you check when to respond to their signal (timing), try to see it from farther away (distance), or ask to rehearse it (practice)? Pick a next question without committing anyone.",
            speaker, direction, json!(motion), json!(speech)
        );
    let raw = generate(request(
        Role::Narrator,
        prompt,
        json!({"response":{"enum":["timing","distance","practice"]}}),
        &["response"],
    ))?;
    let selection: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
    let question = match selection["response"]
        .as_str()
        .ok_or(Fallback::WordingRejected)?
    {
        "timing" => "Do I act the moment I see it, or wait for you to finish?",
        "distance" => "Could we check whether I can see that from farther back?",
        "practice" => "Can we try that once together before anyone relies on it?",
        _ => return Err(Fallback::WordingRejected),
    };
    Ok(format!("I saw that {motion}. {question}"))
}

pub(super) fn checks_shown_motion(draft: &str) -> bool {
    let Some((_, question)) = draft
        .trim_end()
        .strip_suffix('?')
        .and_then(|s| s.rsplit_once(['.', '!', ';', '\n']))
    else {
        return false;
    };
    let q = question.trim().to_ascii_lowercase();
    [
        "could you see ",
        "did you see ",
        "can you see ",
        "did you notice ",
        "could you spot ",
    ]
    .iter()
    .any(|start| {
        q.strip_prefix(start).is_some_and(|s| {
            matches!(
                s,
                "this" | "that" | "it" | "my gesture" | "the signal" | "my hand"
            )
        })
    }) && locallore::engine::Engine::visible_player_action(draft).is_some()
}

/// A player can try an idea out in conversation. Never attach a physical
/// demonstration or speak on behalf of the person who might try it.
pub(super) fn discuss_suggestion(
    scene: &WayfindingScene,
    draft: &str,
    suggestion: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let body = draft.trim().strip_suffix('?')?;
    let lower = body.to_lowercase();
    let (proposal, follow_up) = lower.split_once('?').unwrap_or((&lower, ""));
    let asks_only = follow_up.is_empty()
        || (!follow_up.contains('?')
            && matches!(
                follow_up.split_whitespace().next(),
                Some("would" | "could" | "how" | "why" | "what")
            ));
    if body.contains(['.', '!', ';', '\n', '"'])
        || !asks_only
        || !(super::open_scene::hypothetical_question(draft)
            || ["what if i ", "what if we ", "suppose i ", "suppose we "]
                .iter()
                .any(|start| proposal.starts_with(start)))
    {
        return None;
    }
    let topic = suggestion.to_lowercase();
    let shared = body.split(|c: char| !c.is_alphabetic()).any(|word| {
        let w = word.to_lowercase();
        w.len() >= 4
            && !matches!(
                w.as_str(),
                "what" | "would" | "could" | "with" | "that" | "they"
            )
            && topic
                .split(|c: char| !c.is_alphabetic())
                .any(|term| term == w)
    });
    if !shared {
        return None;
    }
    let prompt = format!(
        "You are {}. Your earlier idea was {}. The visitor asks {}. Nobody has tried it yet. In a short sentence, explain why it might work or what to change.",
        scene.speaker, json!(suggestion), json!(draft)
    );
    let raw = generate(request(Role::Narrator, prompt,
        json!({"text":{"type":"string","pattern":r"^(Yes|No|I |That |It |They |We |You |Maybe |If |The |Try |Let )[^.!?\n]{9,212}[.!?]$"}}),
        &["text"])).ok()?;
    let line = spoken_reply(&raw, draft, &scene.speaker)?;
    let wire = json!({"act":"respond","line":line,"original":draft});
    Some(format!("Open scene: {wire}"))
}

pub(super) fn answer_demonstration(
    scene: &WayfindingScene,
    draft: &str,
    motion: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (_, question) = draft.split_once('.')?;
    let line = if locallore::engine::Engine::paired_display(draft).is_some() {
        let subject = motion.split_whitespace().nth(3)?;
        let prompts = [
            format!("You are {}. A visitor says {}. Answer the question from your own point of view. State your preference and one reason. Use I. One short sentence, no claims about results.", scene.speaker, json!(draft)),
            format!("A visitor shows you two positions: {}. They ask you: {}. Give your own preference between the positions and why in one short sentence. No test has been completed.", json!(motion), json!(question.trim())),
        ];
        prompts
            .into_iter()
            .find_map(|prompt| {
                let raw = generate(request(
                    Role::Narrator,
                    prompt,
                    json!({"text":{"type":"string","pattern":r"^I [^.!?\n]{9,196}[.]$"}}),
                    &["text"],
                ))
                .ok()?;
                spoken_reply(&raw, draft, &scene.speaker).filter(|s| {
                    s.split(|c: char| !c.is_alphabetic())
                        .any(|w| w.eq_ignore_ascii_case(subject))
                        && scene.unsupported_object(draft, s).is_none()
                })
            })
            .unwrap_or_default()
    } else {
        let prompt = format!(
            "You are {}. {} Your friend shows you: {}. They ask {}. Say whether it might work and why. Address your friend as you. Nobody else has acted. One short line.",
            scene.speaker, scene.own_persona, json!(motion), json!(question.trim())
        );
        let raw = generate(request(Role::Narrator, prompt,
            json!({"text":{"type":"string","pattern":r"^(Yes|No|I |That |It |They |We |You |Maybe |If |The |Try |Let )[^.!?\n]{9,212}[.!?]$"}}),
            &["text"])).ok()?;
        spoken_reply(&raw, draft, &scene.speaker).unwrap_or_default()
    };
    let wire =
        json!({"act":"respond","basis":motion,"line":line,"original":draft,"shown_pose":motion});
    let text = format!("Open scene: {wire}");
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text)
}

/// A request for auditory feedback does not itself make a sound.
pub(super) fn unverified_count(
    scene: &WayfindingScene,
    draft: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // A described attempt does not establish an auditory measurement.
    // Do not feed the proposed count to the model as an observed result.
    let query = super::named_parties::tokens(question);
    let asks_count = query.iter().any(|w| w == "many" || w == "count");
    let asks_about_attempt = query.iter().any(|w| w == "did" || w == "heard");
    if query.iter().any(|w| w == "you")
        && query.iter().any(|w| w == "hear" || w == "heard")
        && (asks_count || asks_about_attempt)
        && !query
            .iter()
            .any(|w| matches!(w.as_str(), "about" | "when" | "while" | "if" | "from"))
    {
        let uncertain = if asks_count {
            "how many you heard"
        } else {
            "what sound reached you"
        };
        let prompt = format!("A friend describes an attempt: {draft}. Explain why you can't confirm {uncertain}. One concise sentence in first person.");
        let repair = format!("You have no verified sound. Say why you can't confirm {uncertain}. One concise sentence in first person.");
        for task in [prompt, repair] {
            if let Some(line) =
                super::free_voice::spoken_reply(&scene.speaker, draft, task, generate).filter(|s| {
                    let lower = s.to_lowercase().replace('’', "'");
                    lower.starts_with("i ")
                        && (lower.contains("can't") || lower.contains("cannot"))
                        && !lower.contains(" but ")
                        && !lower.contains("you heard")
                        && !lower.contains("i heard ")
                        && s.matches('.').count() == 1
                        && scene.unsupported_object(draft, s).is_none()
                })
            {
                return Some(line);
            }
        }
    }
    None
}

/// Hearing a proposal and testing an actual sound need different evidence.
/// The host only supplies a previous visitor line if this entire audience
/// witnessed it. Never substitute a nearby private turn or an NPC's reply.
fn heard_proposal(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prior = scene.shared_cue_context.first()?;
    let words = super::named_parties::tokens(draft);
    if !words.iter().any(|w| w == "what")
        || !words
            .iter()
            .any(|w| matches!(w.as_str(), "me" | "my" | "i"))
        || !words.iter().any(|w| matches!(w.as_str(), "hear" | "heard"))
        || !prior.trim_end().ends_with('?')
        || prior.len() > 180
        || prior.contains(['“', '”', '"', '\n'])
    {
        return None;
    }
    // The small director tends to select "idea" even for unrelated
    // noises if it sees an earlier question first. Look for the subject
    // independently and require it in both sides of the exchange.
    let topic = generate(request(
        Role::Narrator,
        format!("What specifically is someone asking to recall in this question? {}. Answer in three words.", json!(draft)),
        json!({"text":{"type":"string","maxLength":180}}), &["text"],
    )).ok()?;
    let topic = serde_json::from_str::<Value>(&topic).ok()?;
    let source = super::named_parties::tokens(prior);
    let anchors = super::named_parties::tokens(topic["text"].as_str()?);
    let stem = |s: &str| s.trim_end_matches('s').to_owned();
    if !anchors.iter().any(|w| {
        w.len() >= 4
            && words.contains(w)
            && !matches!(
                w.as_str(),
                "what" | "hear" | "heard" | "about" | "that" | "your"
            )
            && source.iter().any(|v| stem(v) == stem(w))
    }) {
        return None;
    }
    let raw = generate(request(
        Role::Director,
        format!("I said: {}. Now I ask: {}. Am I asking you to repeat my idea, or to describe an actual sound?", json!(prior), json!(draft)),
        json!({"answer":{"enum":["idea","sound","other"]}}), &["answer"],
    )).ok()?;
    if serde_json::from_str::<Value>(&raw).ok()?["answer"] != "idea" {
        return None;
    }

    // Quote the visitor's own suggestion if a paraphrase loses the
    // attribution or turns a possibility into an agreement.
    let raw = generate(request(
        Role::Narrator,
        format!("You are {}. You heard a visitor ask {}. They now ask {}. Tell them what they suggested, addressing them as you. Use the details from their question. One short sentence, no decision or result.", scene.speaker, json!(prior), json!(draft)),
        json!({"text":{"type":"string","maxLength":180}}), &["text"],
    )).ok()?;
    let line = spoken_reply(&raw, draft, &scene.speaker)
        .filter(|line| {
            let reply = super::named_parties::tokens(line);
            reply.iter().any(|w| w == "you")
                && reply
                    .iter()
                    .any(|w| matches!(w.as_str(), "suggested" | "suggest" | "proposed" | "asked"))
                && reply
                    .iter()
                    .filter(|w| w.len() >= 4 && source.contains(w))
                    .count()
                    >= 2
                && !reply
                    .iter()
                    .any(|w| matches!(w.as_str(), "accepted" | "agreed" | "decided" | "promised"))
                && !line.ends_with('?')
                && !scene.assigns_self_as_other(line)
                && scene.unsupported_object(prior, line).is_none()
                && displayable_speech(line, &scene.own_persona)
        })
        .unwrap_or_else(|| format!("“{prior}”"));
    let wire = json!({"act":"respond","original":draft,"line":line});
    Some(format!("Open scene: {wire}"))
}

fn sound_check(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.trim().strip_suffix('?')?;
    let text = question.to_lowercase();
    if !question.contains(['?', '.', '!', ';', '\n', '"']) {
        if let Some(account) = heard_proposal(scene, draft, generate) {
            return Some(account);
        }
    }
    let (_, subject) = text.split_once("you hear ")?;
    if question.contains(['?', '.', '!', ';', '\n', '"'])
        || subject.starts_with("about ")
        || subject.starts_with("from ")
        || !scene.perception_limits.is_empty()
        || scene.received_motion_source.is_some()
        || text
            .split_whitespace()
            .any(|w| matches!(w, "while" | "when" | "if" | "and" | "that" | "whether"))
    {
        return None;
    }
    let context = scene.shared_cue_context.first().filter(|previous| {
        !previous.contains('?')
            && subject
                .split_whitespace()
                .any(|word| word.len() > 3 && previous.to_lowercase().contains(word))
    });
    let meaning = generate(Generation {
        role: Role::Director,
        prompt: format!("What is the visitor asking you to hear in {}? Describe the requested sound. Choose sound for immediate auditory feedback, report for news or gossip, job for future work.", json!(draft)),
        schema: Some(json!({"type":"object","properties":{"subject":{"type":"string","maxLength":72},"kind":{"enum":["sound","report","job"]}},"required":["subject","kind"],"additionalProperties":false})),
        max_tokens: 56,
    }).ok()?;
    let intent: Value = serde_json::from_str(&meaning).ok()?;
    if intent["kind"] != "sound" {
        return None;
    }
    let unsourced = context.is_none();
    let detail = context
        .map(|s| format!("The visitor's previous words were {}.", json!(s)))
        .unwrap_or_default();
    let sound = subject
        .strip_prefix("my ")
        .map(|s| format!("your {s}"))
        .unwrap_or_else(|| subject.to_owned());
    for prompt in [
        format!("An ordinary conversation with a friend. Tell them in everyday language you can’t hear {sound} clearly. Suggest another place to stand or a change to try. One short answer."),
        format!("You are {} in {}. Someone is testing whether you can hear {sound}. Tell them in your own words which noise wasn’t clear and suggest a small change for the next try. Be specific. One short line. No questions.", scene.speaker, scene.here),
        format!("You are {} at {}. {} {detail} A visitor asks {}. You can't make out the sound for certain. Answer the visitor directly and suggest a small adjustment to try. Mention the sound they asked about. One brief spoken line, first person.", scene.speaker, scene.here, scene.own_persona, json!(draft)),
        format!("A visitor asks {}. You are unsure. Tell them which sound you couldn't hear clearly. Speak in first person. One short sentence.", json!(draft)),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, prompt, max_tokens: 92,
            schema: Some(json!({"type":"object","properties":{"text":{"type":"string","maxLength":190}},"required":["text"],"additionalProperties":false})),
        }).ok()?;
        let Some(line) = spoken_reply(&raw, draft, &scene.speaker) else { continue; };
        let normalized = line.to_lowercase().replace('’', "'");
        // A question on its own supplies neither a location for the sound
        // nor proof it occurred. Require a personal limit in that case.
        if unsourced && !normalized.starts_with("i ") { continue; }
        if !subject.split_whitespace().any(|word| word.len() >= 3 && word != "the"
                && normalized.contains(&word[..word.char_indices().nth(5).map_or(word.len(), |(i, _)| i)]))
            || normalized.contains("i can hear") || normalized.contains("i heard ")
            || normalized.contains(" my ") || normalized.contains("i did hear")
            || normalized.contains("i could hear") || normalized.contains("i will ") || normalized.contains("i'll ")
            || !normalized.split(|c: char| !c.is_alphabetic() && c != '\'').any(|word|
                word.ends_with("n't") || matches!(word, "unsure" | "unclear" | "cannot" | "not" | "hard" | "difficult" | "faint"))
            || scene.assigns_self_as_other(&line)
            || names_another_place(scene, draft, &line)
        {
            continue;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        return Some(format!("Open scene: {wire}"));
    }
    None
}

// Recognize the inverted form of a witness question as well as an
// embedded one. Limit the direct form to the action just performed.
// A question about a sound, result or another actor needs its own evidence.
fn direct_witness(question: &str) -> bool {
    let terms = super::named_parties::tokens(question);
    let words = terms.iter().map(String::as_str).collect::<Vec<_>>();
    let ["what", "did", "you", rest @ ..] = words.as_slice() else {
        return false;
    };
    let rest = rest.strip_prefix(&["just"]).unwrap_or(rest);
    matches!(
        rest,
        ["see" | "notice" | "watch", "me", "do" | "doing"] | ["see", "me", "just", "do"]
    )
}

/// Distinguish immediate sensory feedback from a request to take on
/// work. The report is speech. Only the usual action validator can add
/// a gesture, a job, or a finding to the receipt.
pub(super) fn asks_witness(question: &str) -> bool {
    if direct_witness(
        question
            .rsplit_once('.')
            .map_or(question, |(_, q)| q.trim()),
    ) {
        return true;
    }
    let terms = super::named_parties::tokens(question);
    terms.windows(3).any(|part| {
        part[0] == "what"
            && part[1] == "you"
            && matches!(part[2].as_str(), "saw" | "heard" | "noticed")
    }) && terms.iter().any(|w| w == "me")
        && !terms
            .iter()
            .any(|w| matches!(w.as_str(), "while" | "and" | "when" | "if" | "tomorrow"))
}

pub(super) fn immediate_feedback(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let Some((act, question)) = draft.trim().split_once('.') else {
        return sound_check(scene, draft, &mut generate);
    };
    let question = question.trim();
    let lower = question.strip_suffix('?')?.to_lowercase();
    let direct = direct_witness(question);
    if !direct {
        lower
            .strip_prefix("can you ")
            .or_else(|| lower.strip_prefix("could you "))?;
    }
    let actor = act
        .split_whitespace()
        .take(2)
        .any(|word| word.eq_ignore_ascii_case("i"));
    if !actor
        || act.contains(['?', '!', ';', '"', '“', '”'])
        || lower.contains(['.', '?', '!', ';', '"'])
        || lower
            .split_whitespace()
            .any(|w| matches!(w, "while" | "and" | "when" | "if" | "tomorrow"))
        || !scene.perception_limits.is_empty()
        || scene.surface_contact.is_some()
    {
        return None;
    }
    let literal = locallore::engine::Engine::visible_player_action(draft).is_some();
    let action = act.to_lowercase().replace('’', "'");
    let withheld = action
        .split_whitespace()
        .any(|w| w.ends_with("n't") || matches!(w, "not" | "never" | "refuse" | "cannot"));
    if !literal
        && action.split_whitespace().any(|w| {
            matches!(
                w,
                "if" | "could" | "might" | "would" | "will" | "promise" | "pretend" | "locked"
            )
        })
    {
        return None;
    }
    let witness_query = asks_witness(question);
    let prompt = format!("Explain the meaning of the question \"{question}\" in a few words. Is it requesting an action (task) or asking what is detectable right now (observation)?");
    let decision = generate(Generation {
        role: Role::Director, prompt, max_tokens: 67,
        schema: Some(json!({"type":"object","properties":{"meaning":{"type":"string","maxLength":123},"kind":{"enum":["task","observation"]}},"required":["meaning","kind"],"additionalProperties":false})),
    }).ok()?;
    let sense: Value = serde_json::from_str(&decision).ok()?;
    let meaning = sense["meaning"].as_str()?.to_lowercase();
    if !witness_query
        && sense["kind"] != "observation"
        && !meaning.split(|c: char| !c.is_alphabetic()).any(|w| {
            matches!(
                w,
                "seen" | "visible" | "detected" | "audible" | "perceive" | "heard"
            )
        })
    {
        return None;
    }
    // A declined demonstration supplies neither a gesture nor an observation.
    let cue = scene.expressive_cue.as_ref().filter(|cue| {
        !withheld
            && cue.reply == locallore::engine::CueReply::React
            && cue.recalled.is_none()
            && cue.stage.is_none()
    });
    // The performed part gives us a sighting. It doesn't establish that
    // sound or touch reached this observer. Leave that test open, even
    // when the model has a plausible explanation for the gesture.
    if direct && !withheld && !literal && cue.is_none() {
        return None;
    }
    let indirect = !withheld
        && !witness_query
        && match lower.split_whitespace().nth(2) {
            Some("feel" | "hear" | "smell" | "taste") => true,
            Some("tell") => matches!(
                lower.split_whitespace().nth(3),
                Some("where" | "which" | "what" | "whether" | "how")
            ),
            _ => false,
        };
    let prompts = if indirect {
        [
            format!("Someone asks: {question} You have only seen a gesture. Tell them you can't tell just by looking, in under twelve words."),
            format!("You are {}. You only watched a demonstration. They ask: {question} Explain what remains uncertain, using the words of their question. One short spoken sentence.", scene.speaker),
        ]
    } else if witness_query && !withheld && (literal || cue.is_some()) {
        let prompt = format!(
            "My movement: {act}. Tell me what you saw me do in one brief sentence. Use I saw you."
        );
        let limit = act.split_whitespace().count() + 4;
        [
            prompt.clone(),
            format!("{prompt} Keep it under {limit} words."),
        ]
    } else if withheld {
        [
            format!("You are talking to a visitor who chose not to demonstrate anything. They say {}. Tell them directly, using I and you, that you didn't see them do it. Name the action or object. One brief sentence.", json!(draft)),
            format!("They chose not to demonstrate. In a few words address them directly. Deny seeing the action in {}. Use you instead of I for their part.", json!(act)),
        ]
    } else {
        [
        format!("A visitor says \"{act}.\" They ask you \"{question}\" You are watching. Speak directly to them. What is hard to tell from here? Mention the part you are looking at. One short sentence."),
        format!("You are {}. Your friend says {}. They are doing the action, you are only watching. Tell them what you can notice about their movement, in one short sentence. Begin with I.", scene.speaker, json!(draft))
    ]
    };
    for (pass, prompt) in prompts.into_iter().enumerate() {
        let text = if indirect && pass == 1 {
            json!({"type":"string","pattern":r"^I (can't tell|cannot tell|can’t tell|couldn't tell|am not sure|don't know|don’t know) [^.!?*:\n]{6,116}[.]$"})
        } else {
            json!({"type":"string","maxLength":200})
        };
        let raw = generate(Generation {
            role: Role::Narrator, prompt, max_tokens: 94,
            schema: Some(json!({"type":"object","properties":{"text":text},"required":["text"],"additionalProperties":false})),
        }).ok()?;
        // An answer can share the subject of the demonstration and the
        // question without copying the visitor's side of the dialogue.
        let Some(line) = spoken_reply(&raw, question, &scene.speaker) else {
            continue;
        };
        let wording = line.to_lowercase();
        // A direct question like ‘what did you see me do?’ names no object.
        // Check the reply against the declined motion in its first clause.
        let subject = if indirect || withheld && !direct {
            question
        } else {
            act
        };
        let normalized = wording.replace('’', "'");
        if indirect
            && (!normalized
                .split_whitespace()
                .any(|w| w.ends_with("n't") || matches!(w, "cannot" | "not" | "unsure"))
                || normalized.split(" i ").skip(1).any(|clause| {
                    let verb = clause
                        .trim_start_matches("have ")
                        .trim_start_matches("only ");
                    !verb.starts_with("watched ") && !verb.starts_with("saw ")
                })
                || wording.contains(" but ")
                || wording.contains(" yet,")
                || scene.speaker.split_whitespace().next().is_some_and(|name| {
                    wording
                        .split(|c: char| !c.is_alphabetic())
                        .any(|word| word.eq_ignore_ascii_case(name))
                }))
        {
            continue;
        }
        // A witness may describe the movement, but a second invented
        // action is not part of the observation. Retry a shorter reading.
        if witness_query && !withheld && wording.contains(" and ") && !action.contains(" and ") {
            continue;
        }
        if direct && withheld && !normalized.split_whitespace().any(|w| w == "you") {
            continue;
        }
        if withheld
            && !wording
                .replace('’', "'")
                .split_whitespace()
                .any(|w| w.ends_with("n't") || matches!(w, "not" | "cannot" | "unsure"))
        {
            continue;
        }
        if !wording.starts_with("i ")
            || wording.contains(" my ")
            || wording.contains(" will ")
            || !subject
                .split(|c: char| !c.is_alphabetic())
                .any(|word| word.len() > 3 && wording.contains(&word.to_lowercase()))
            || names_another_place(scene, draft, &line)
        {
            continue;
        }
        let wire = if let Some(cue) = cue {
            json!({"act":"respond","rehearsal":true,"interrupted":true,"expressive_cue":cue.motion,"original":draft,"line":line})
        } else {
            json!({"act":"respond","original":draft,"line":line})
        };
        return Some(format!("Open scene: {wire}"));
    }
    None
}

/// A prospective listener in a new question is not the helper whose
/// voice happens to have been recorded on the preceding turn.
pub(super) fn sound_audience(draft: &str) -> Option<String> {
    let query = draft
        .trim_end_matches('?')
        .rsplit(['?', '.', '!', ';', '\n'])
        .next()?;
    let words = super::named_parties::tokens(query);
    let [modal, article, rest @ ..] = words.as_slice() else {
        return None;
    };
    let end = rest.iter().position(|w| w == "hear")?;
    (matches!(modal.as_str(), "can" | "could" | "will" | "would")
        && article == "the"
        && (1..=3).contains(&end))
    .then(|| rest[..end].join(" "))
}

pub(super) fn check_perception(
    scene: &WayfindingScene,
    draft: &str,
    motion: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let speech = spoken_words(draft);
    // A third person's perception does not follow from the visitor's pose.
    // The speaker can suggest a test without answering for the other person.
    let question = speech
        .split_inclusive(['.', '!', '?'])
        .find(|q| q.ends_with('?'));
    let observer = question.and_then(|q| {
        let words = super::named_parties::tokens(q);
        let mut others = scene
            .present_helpers
            .iter()
            .chain(scene.exits.iter().flat_map(|(_, cast)| cast))
            .filter(|actor| {
                super::named_parties::tokens(actor)
                    .first()
                    .is_some_and(|w| words.contains(w))
            });
        let who = others.next().filter(|_| others.next().is_none())?;
        words
            .iter()
            .any(|w| {
                matches!(
                    w.as_str(),
                    "see" | "hear" | "feel" | "notice" | "tell" | "sense"
                )
            })
            .then_some(who)
    });
    // A player can ask about a family or crowd that has no cast slot.
    // A mention does not place them here or add them as witnesses.
    if observer.is_none() {
        let query = question?.trim();
        let terms = super::named_parties::tokens(query);
        if !terms.iter().any(|word| {
            matches!(
                word.as_str(),
                "see" | "hear" | "feel" | "notice" | "tell" | "sense"
            )
        }) || terms
            .iter()
            .take(2)
            .any(|w| matches!(w.as_str(), "you" | "we" | "i"))
        {
            return None;
        }
        // In an infinitive of perception, the noun being discussed
        // may be the thing perceived. Offer a test directly instead of
        // recruiting a guessed observer from an extracted noun phrase.
        if let Some(at) = terms.windows(2).position(|w| {
            w[0] == "to" && matches!(w[1].as_str(), "see" | "hear" | "feel" | "notice" | "sense")
        }) {
            let focus = &terms[..at];
            let context = scene
                .opening_evidence
                .as_deref()
                // This location fact is already filtered to the shared
                // audience. In a room with several residents, only use
                // introductory narration, never attribute a quoted line.
                .and_then(|s| s.split(['“', '"', '‘']).next())
                .and_then(|text| {
                    text.split_inclusive(['.', '!', '?']).find(|sentence| {
                        super::named_parties::tokens(sentence)
                            .iter()
                            .any(|word| word.len() > 3 && focus.contains(word))
                            && !super::named_parties::tokens(sentence)
                                .iter()
                                .any(|w| matches!(w.as_str(), "i" | "my" | "we" | "our"))
                    })
                })
                .unwrap_or("");
            let prompts = [
                format!("Context: {context} Someone asks: {draft} Ask them to check the SAME detail twice, once with the gesture and once without. Use a short everyday sentence."),
                format!("Narrative: {context} The visitor asks: {query} What could they try? Answer the visitor by naming the detail from the narrative in a suggestion. Begin with Try. One short sentence."),
            ];
            for (pass, prompt) in prompts.into_iter().enumerate() {
                let spoken = if pass == 0 {
                    super::cue_voice::speak("suggestion", prompt, generate)
                } else {
                    super::free_voice::spoken_reply(&scene.speaker, draft, prompt, generate)
                };
                let Some(line) = spoken else { continue };
                let words = super::named_parties::tokens(&line);
                if focus
                    .iter()
                    .chain(super::named_parties::tokens(context).iter())
                    .any(|term| term.len() > 3 && words.contains(term))
                    && displayable_speech(&line, &scene.own_persona)
                    && !echoes_player(query, &line)
                    && !scene.assigns_self_as_other(&line)
                    && scene.unsupported_object(draft, &line).is_none()
                    && !super::open_scene::commitment(&line, "accept")
                    && !line.ends_with('?')
                {
                    return Some(line);
                }
            }
            return None;
        }
        if let Some(audience) = sound_audience(query) {
            // A proposal may refer to where to stand or what to repeat
            // without repeating the name of the listeners. Keep the movement
            // and question together, including on a hypothetical second clause.
            let source = draft
                .split_once(['.', '!', '?'])
                .map(|(action, _)| action.trim())
                .filter(|part| !part.is_empty() && !query.starts_with(part))
                .unwrap_or(motion);
            let details = super::named_parties::tokens(source);
            let prompts = [
                format!("I ask you: {source}. {query} Suggest a way to test for this. Write one sentence beginning Try. Address me as you."),
                format!("A friend says: {source}. {query} Ask them to repeat this motion at different speeds for the {audience}. Mention what they are doing. Give a concise suggestion beginning Try."),
                format!("Your friend asks: {source}. {query} Give them one practical suggestion about how to vary the distance to check. Mention what they are doing. One sentence."),
            ];
            for prompt in prompts {
                let Some(line) =
                    super::free_voice::spoken_reply(&scene.speaker, draft, prompt, generate)
                else {
                    continue;
                };
                let words = super::named_parties::tokens(&line);
                if line
                    .trim_start()
                    .to_lowercase()
                    .starts_with(&query.trim().to_lowercase())
                    || line.matches(['.', '!', '?']).count() > 2
                    || details.get(1).is_some_and(|verb| {
                        line.to_lowercase()
                            .replace('’', "'")
                            .contains(&format!("the {verb}'s "))
                    })
                    || !words.iter().any(|w| {
                        matches!(
                            w.as_str(),
                            "ask" | "could" | "try" | "compare" | "let" | "suggest" | "invite"
                        )
                    })
                    || words.iter().any(|w| {
                        matches!(
                            w.as_str(),
                            "heard" | "did" | "already" | "confirmed" | "agreed"
                        )
                    })
                    || words.iter().any(|w| w == "my" || w == "mine")
                    || line.contains('…')
                    || scene.assigns_self_as_other(&line)
                    || scene.unsupported_object(draft, &line).is_some()
                {
                    continue;
                }
                if details.iter().any(|word| {
                    word.len() >= 3
                        && !matches!(
                            word.as_str(),
                            "the" | "and" | "this" | "that" | "you" | "with" | "for" | "from"
                        )
                        && words.iter().any(|w| {
                            w == word || w.strip_suffix("ing").is_some_and(|v| v.starts_with(word))
                        })
                }) {
                    return Some(line);
                }
            }
        }
        let raw = generate(request(Role::Director,
            format!("Question: {query} Who is being asked to perceive something? Extract the person or group expected to see, hear or work something out. Copy only their exact name or noun phrase. Empty for the speaker or listener."),
            json!({"observer":{"type":"string","maxLength":46}}), &["observer"])).ok()?;
        let value: Value = serde_json::from_str(&raw).ok()?;
        let group = value["observer"].as_str()?.trim();
        let subject = super::named_parties::tokens(group);
        if subject.is_empty()
            || subject.len() > 5
            || !terms.windows(subject.len()).any(|w| w == subject)
            || !group.chars().all(|c| c.is_alphabetic() || c == ' ')
        {
            return None;
        }
        let referent = subject.last()?;
        let known = scene.evidence.first()?;
        let prompts = [
            format!("Scene: {known} {draft} How might you ask {group} to help? One sentence. Begin with We could ask {group} to."),
            format!("Read this question: {query} Suggest a practical way to find out. Start with Let’s ask {group} to. Respond in 12 words."),
            format!("Your friend asks: {query} Suggest a test. Ask {group} what they notice without giving the answer away. One short sentence."),
        ];
        return prompts.into_iter().find_map(|prompt| {
            super::free_voice::spoken_reply(&scene.speaker, draft, prompt, generate).filter(
                |line| {
                    let words = super::named_parties::tokens(line);
                    !line.contains(['…', '“', '”'])
                        && !line.contains("...")
                        && !line.contains(", '")
                        && words.len() > subject.len() + 4
                        && words.contains(referent)
                        && words.iter().any(|s| {
                            matches!(s.as_str(), "ask" | "try" | "check" | "test" | "compare")
                        })
                        && !scene.assigns_self_as_other(line)
                        && scene.unsupported_object(draft, line).is_none()
                },
            )
        });
    }
    let other = observer?;
    let available = if scene.present_helpers.contains(other) {
        "here"
    } else {
        "elsewhere"
    };
    let name = other.split_whitespace().next()?;
    let prompt = format!(
        "You are {}. Speak only to your friend who says {}. {name} is {available}. How could your friend find out what {name} noticed without telling them what to expect? One suggestion in the third person about {name}.",
        scene.speaker, json!(draft),
    );
    let retry = format!(
        "A friend made this gesture: {motion}. They ask you: {}. Only {name} can answer. Suggest a practical way to find out together. Begin with Let's ask {name}.",
        json!(speech),
    );
    let indirect = format!("A friend asks: {draft} Suggest a way for your friend to test this by repeating the movement, then asking {name} for feedback. Address the friend as you. One sentence.");
    let test = format!("I ask you: {draft} Suggest a way to test for this. Write one sentence beginning Try. Address me as you. Include {name} as the person to ask.");
    [test, indirect, prompt, retry]
        .into_iter()
        .find_map(|prompt| {
            super::free_voice::spoken_reply(&scene.speaker, draft, prompt, generate).filter(
                |line| {
                    let words = super::named_parties::tokens(line);
                    words.contains(&name.to_lowercase())
                        && !line
                            .to_lowercase()
                            .starts_with(&format!("{},", name.to_lowercase()))
                        && !words
                            .iter()
                            .any(|w| matches!(w.as_str(), "already" | "saw"))
                        && !line.contains('?')
                        && words.iter().any(|w| {
                            matches!(
                                w.as_str(),
                                "ask"
                                    | "try"
                                    | "check"
                                    | "could"
                                    | "test"
                                    | "let"
                                    | "find"
                                    | "need"
                                    | "suggest"
                                    | "invite"
                                    | "compare"
                            )
                        })
                        && !scene.assigns_self_as_other(line)
                        && scene.unsupported_object(draft, line).is_none()
                },
            )
        })
}

pub(super) fn respond_to_motion(
    scene: &WayfindingScene,
    draft: &str,
    motion: &str,
    proposed_pose: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str, &'static str)> {
    if proposed_pose
        && locallore::engine::Engine::proposed_body_gesture(draft).as_deref() == Some(motion)
    {
        // A short definition helps the small model separate movement from
        // feeling. Never publish the definition, infer a purpose or promote
        // the visitor's quoted words to a witnessed action.
        let phrase = json!(motion);
        for prompt in [
            format!("In the phrase {phrase}, define the verb for a learner of English. Then classify the action as a personal opinion (thought), harm to the body (injury), a plan (proposal), a simple motion made with the body (gesture) or other."),
            format!("You watch someone. They write {} What does the action {phrase} mean in plain English? Describe it then classify the action. A harmless visible body movement is a gesture. A feeling is a thought. Harm is an injury. An idea for later is a proposal.", json!(draft)),
        ] {
            let raw = generate(request(
                Role::Director,
                prompt,
                json!({
                    "meaning":{"type":"string","maxLength":95},
                    "mode":{"enum":["injury","thought","proposal","other","gesture"]}
                }),
                &["meaning", "mode"],
            )).ok()?;
            if serde_json::from_str::<Value>(&raw).ok()?["mode"] != "gesture" {
                return None;
            }
        }
    } else if proposed_pose {
        let prompt = if locallore::engine::Engine::coordinated_gesture(draft).as_deref()
            == Some(motion)
        {
            // Both parts belong to this player and must be happening now.
            format!("Read this roleplay turn: {}. Is this entire observation consistent with movements the player makes now: {}? Choose performed for both visible actions, other if either is only discussed, imagined, planned, or performed by somebody else.", json!(draft), json!(motion))
        } else if let Some((act, reason)) =
            draft.split_once(['.', '!', '\n']).filter(|(act, tail)| {
                !tail.trim().is_empty()
                    && locallore::engine::Engine::proposed_path(act).as_deref() == Some(motion)
            })
        {
            format!("Read this first-person action: {}. Does the player do this now ({motion})? Choose performed if they demonstrate this movement themselves, other for a conditional or imagined action. The next sentence {} is context only, not part of the action.", json!(act), json!(reason))
        } else if let Some(statement) = draft
            .split_inclusive(['.', '!', ';'])
            .find(|sentence| {
                locallore::engine::Engine::proposed_bounded_motion(sentence).as_deref()
                    == Some(motion)
            })
            .filter(|s| {
                s.len() < draft.len() && draft.trim_end_matches(['”', '"', '’']).ends_with('?')
            })
        {
            format!("Classify this first action: {}. Is the visitor narrating a movement now ({motion}) or only discussing it? The later question in {} isn't part of the movement. A gesture they make now is performed. A plan or an imagined action is other.", json!(statement), json!(draft))
        } else {
            format!("Did the player actually make a simple, immediately visible movement with their own body or clothing? Full message: {}. Proposed physical observation: {}. Choose performed only for a harmless gesture the player actually performs; choose other for a hypothesis, a recollection, pretend dialogue, a plan, an inability, injury or a change that requires equipment or permission.",json!(draft),json!(motion))
        };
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
    let surface_contact = scene.surface_contact.as_deref() == Some(motion);
    if surface_contact {
        if let Some(count) = locallore::engine::Engine::creator_contact_count(draft, motion) {
            let prompt = format!(
                "You are {}, at {}. {} You counted {count} contacts by watching. The visitor asks: {}. An independent sound or touch result has not been checked. Choose the next useful test: listen without looking (listen), or compare from where someone would need to notice it (position).",
                scene.speaker, scene.here, scene.disposition, json!(speech),
            );
            let raw = generate(request(
                Role::Narrator,
                prompt,
                json!({
                    "response":{"enum":["listen","position"]}
                }),
                &["response"],
            ))
            .ok()?;
            let selection: Value = serde_json::from_str(&raw).ok()?;
            let remark = match selection["response"].as_str()? {
                "listen" => "I'd need to try with my eyes shut to tell what I actually hear.",
                "position" => {
                    "To test what carries, I'd need to listen from where the cue is meant to reach."
                }
                _ => return None,
            };
            let line = format!("I counted {count} by watching. {remark}");
            let wire = json!({"act":"respond","line":line,"original":draft,
                "surface_contact":motion,"contact_count":count});
            let text = format!("Open scene: {wire}");
            return (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some((
                text,
                "Report the visual count",
                "Visual cue count",
            ));
        }
        // The engine supplies the performed action. The model decides which
        // uncertainty or next check to voice, avoiding sensory claims it
        // cannot infer just from the act.
        let prompt = format!(
            "You are {} at {}. {}\nYou saw this: {}. The visitor says: {}. Choose the most useful thing to add after confirming what you saw: separate a sound from a vibration (uncertain); see if the same cue can be repeated (repeat); compare two placements (compare); or stop before assigning it any meaning (unassigned).",
            scene.speaker, scene.here, scene.disposition, json!(motion), json!(speech),
        );
        let raw = generate(request(
            Role::Narrator,
            prompt,
            json!({
                "response":{"enum":["uncertain","repeat","compare","unassigned"]}
            }),
            &["response"],
        ))
        .ok()?;
        let selection = serde_json::from_str::<Value>(&raw).ok()?;
        let remark = match selection["response"].as_str()? {
            "uncertain" => "I can't tell whether it carried as sound or vibration.",
            "repeat" => "Could you repeat it so I can check what reaches me?",
            "compare" => "Could we compare it from another position?",
            "unassigned" => "What did you want that to signal?",
            _ => return None,
        };
        let line = format!("I saw that {motion}. {remark}");
        let wire = json!({"act":"respond","line":line,"original":draft,"surface_contact":motion});
        let text = format!("Open scene: {wire}");
        return (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some((
            text,
            "Check the witnessed contact",
            "Visible demonstration",
        ));
    }
    // The count is visible. Its purpose and any agreement to act on it are not.
    // Keep questions on the dialogue path below, including requests for help.
    if !speech.contains('?')
        && locallore::engine::Engine::counted_player_signal(draft).as_deref() == Some(motion)
    {
        let line = signal_response(
            &scene.speaker,
            &scene.disposition,
            motion,
            draft,
            &mut generate,
        )
        .ok()?;
        let wire = json!({"act":"respond","basis":motion,"line":line,"original":draft});
        let text = format!("Open scene: {wire}");
        return (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some((
            text,
            "Check the signal",
            "Scene conversation",
        ));
    }
    // A proposal for a cue directed at just one listener is still heard by
    // the current audience. No response here certifies privacy or success.
    let question = speech.to_lowercase();
    let directed = question.ends_with('?')
        && [
            "just to you",
            "only to you",
            "you alone",
            "just for you",
            "only for you",
            "just you",
            "only you",
            "in your ear",
        ]
        .iter()
        .any(|s| question.contains(s))
        && ["whisper", "speak", "call", "cue", "hear"].iter().any(|s| {
            question
                .split(|c: char| !c.is_alphabetic())
                .any(|w| w == *s)
        })
        && [
            "can i ",
            "could i ",
            "may i ",
            "could we ",
            "what if ",
            "how about ",
            "would you ",
        ]
        .iter()
        .any(|s| question.contains(s))
        && !question.split(|c: char| !c.is_alphabetic()).any(|w| {
            matches!(
                w,
                "secret" | "private" | "promise" | "not" | "never" | "stop" | "instead"
            )
        });
    if directed && scene.surface_contact.is_none() && !proposed_pose {
        let prompt=format!("You are {} in {}. {} Your last words: {}. You just saw this: {}. They ask: {}. Decide for yourself whether to try listening for their voice alongside this gesture (listen), ask them to time the word relative to the movement (timing), or object because others might hear it (object).",scene.speaker,scene.here,scene.own_persona,json!(scene.personal_words.as_ref().map(|p|&p.2)),json!(motion),json!(speech));
        let raw = generate(request(
            Role::Narrator,
            prompt,
            json!({"choice":{"enum":["listen","timing","object"]}}),
            &["choice"],
        ))
        .ok()?;
        let choice: Value = serde_json::from_str(&raw).ok()?;
        let line=match choice["choice"].as_str()? {
            "listen"=>"Try it softly, just for me. Let me listen with my eyes shut first, so we know it's your voice I'm following.",
            "timing"=>"I'd try it. Should I listen for your voice at the start of that movement or at the end?",
            "object"=>"I wouldn't count on being the only one to hear you. Can we try it at a distance first?",
            _=>return None
        };
        let wire = json!({"act":"respond","basis":motion,"line":line,"original":draft});
        let text = format!("Open scene: {wire}");
        return (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some((
            text,
            "Discuss the cue",
            "Scene conversation",
        ));
    }
    if proposed_pose
        && (locallore::engine::Engine::coordinated_gesture(draft).as_deref() == Some(motion)
            || locallore::engine::Engine::proposed_path(draft).as_deref() == Some(motion))
        && (!draft.contains('?') || checks_shown_motion(draft))
    {
        let aim = draft.trim().trim_end_matches(['.', '!']);
        let purpose = aim
            .rsplit_once(['.', '!', '\n'])
            .map(|(_, s)| s.trim())
            .filter(|s| {
                !draft.contains(['?', '"', '“', '”'])
                    && s.len() <= 512
                    && s.to_ascii_lowercase().starts_with("i ")
                    && super::wayfinding::stated_goal(s).is_some()
            });
        let prompts = if let Some(goal) = purpose {
            [
                format!("You are {}. A friend demonstrates an idea: {}. Then they explain: {}. Ask one short practical question about how to help with this aim. Keep the decision open.", scene.speaker, json!(motion), json!(goal)),
                format!("Your friend says {}. Ask them one question about their aim, using a detail from their words. Speak directly to them.", json!(goal)),
            ]
        } else {
            [
                format!("You are {}. {} A visitor showed you a signal. Ask one direct question about a detail of their signal. No preface or explanation. Here is what you saw: {}", scene.speaker, scene.disposition, json!(motion)),
                format!("What would you ask someone who just did this: {}? Address them as you. Name one body part from the observation in your question.", json!(motion)),
            ]
        };
        let mut first = None;
        for prompt in prompts {
            let Some(line) = generate(request(
                Role::Narrator,
                prompt,
                json!({"text":{"type":"string","pattern":r"^[^?!.\n]{7,90}[?]$"}}),
                &["text"],
            ))
            .ok()
            .and_then(|raw| spoken_reply(&raw, draft, &scene.speaker))
            .filter(|line| line.ends_with('?') && scene.unsupported_object(draft, line).is_none()) else {
                continue;
            };
            // Prefer the question that actually refers to the demonstration.
            // Keep natural paraphrases if the second reading adds nothing.
            if alternative_uses_local_detail(&line, purpose.unwrap_or(motion))
                && !line.to_lowercase().contains(motion)
            {
                first = Some(line);
                break;
            }
            if !line.to_lowercase().contains(motion) || first.is_none() {
                first = Some(line);
            }
        }
        if let Some(line) = first {
            let mut wire = json!({"act":"respond","basis":motion,"line":line,"original":draft,"shown_pose":motion});
            // The second sentence can introduce a priority, never
            // another participant's consent or a replacement assignment.
            if !scene.has_player_goal() && scene.division.is_none() {
                if let Some(goal) = purpose {
                    wire["purpose"] = json!(goal);
                }
            }
            return Some((
                format!("Open scene: {wire}"),
                "Check the visible gesture",
                "Scene conversation",
            ));
        }
    }
    if !surface_contact && checks_shown_motion(draft) {
        if let Some(line) = super::free_voice::gesture(
            &scene.speaker,
            &scene.disposition,
            draft,
            motion,
            false,
            &mut generate,
        )
        .filter(|line| {
            line.split_once(". ")
                .is_some_and(|(_, ask)| scene.unsupported_object(draft, ask).is_none())
        }) {
            let wire = json!({"act":"respond","basis":motion,"line":line,"original":draft});
            return Some((
                format!("Open scene: {wire}"),
                "Check the visible gesture",
                "Scene conversation",
            ));
        }
        let prompt = format!(
            "Speak as {}. {} You saw the visitor do this: {}. They ask {}. Ask one short question about its meaning or when to use it, without claiming agreement.",
            scene.speaker, scene.disposition, json!(motion), json!(draft)
        );
        let raw = generate(request(
            Role::Narrator, prompt,
            json!({"question":{"type":"string","pattern":r"^(What (does|should|would) (that|this|that gesture|this motion) (mean|tell me|mean to you)|When (should|would) I (watch|look) for (it|that|that movement)|How should I (respond|react) (if|when) I see (it|that)( again|))[?]$"}}),
            &["question"],
        )).ok()?;
        let answer: Value = serde_json::from_str(&raw).ok()?;
        let question = answer["question"].as_str()?;
        let line = format!("I saw that {motion}. {question}");
        let wire = json!({"act":"respond","basis":motion,"line":line,"original":draft});
        return Some((
            format!("Open scene: {wire}"),
            "Check the visible gesture",
            "Scene conversation",
        ));
    }
    // A short quoted cue can ask for attention without creating a job.
    // Let the witness ask for direction, leaving the visitor's choice open.
    let listening = proposed_pose
        .then(|| draft.rsplit_once(['.', '!', ';', '\n']))
        .flatten()
        .and_then(|(_, question)| unverified_count(scene, draft, question, &mut generate));
    if let Some(line) = listening.or_else(|| check_perception(scene, draft, motion, &mut generate))
    {
        let mut wire = json!({"act":"respond","basis":motion,"line":line,"original":draft});
        if proposed_pose {
            wire["shown_pose"] = json!(motion);
        }
        let text = format!("Open scene: {wire}");
        if text.len() <= locallore::contracts::MAX_TEXT_BYTES {
            return Some((
                text,
                "Check what another person can sense",
                "Scene conversation",
            ));
        }
    }
    let follow_through = proposed_pose
        && locallore::engine::Engine::proposed_bounded_motion(draft).as_deref() == Some(motion);
    if proposed_pose && !follow_through && speech != draft && !speech.contains('?') {
        let prompt = format!("You are {}. A visitor speaks to you while making a gesture. Their words: {} Ask them a question using one of their words. Offer an action you might take to help. Leave the choice to them.", scene.speaker, json!(speech));
        let question = generate(request(
            Role::Narrator,
            prompt,
            json!({"text":{"type":"string","pattern":"^[^?!.]{8,100}[?]$"}}),
            &["text"],
        ))
        .ok()
        .and_then(|raw| spoken_reply(&raw, draft, &scene.speaker));
        if let Some(line) = question.filter(|s| scene.unsupported_object(draft, s).is_none()) {
            let wire = json!({"act":"respond","basis":motion,"shown_pose":motion,"line":line,"original":draft});
            let text = format!("Open scene: {wire}");
            if text.len() <= locallore::contracts::MAX_TEXT_BYTES {
                return Some((text, "Show the movement and speak", "Scene conversation"));
            }
        }
    }
    // Unquoted prose carries the same question as a quoted line. Keep
    // the first-person movement with its author when giving advice.
    let question = draft
        .rsplit(['.', '!', ';', '\n'])
        .next()
        .unwrap_or_default();
    let terms = super::named_parties::tokens(question);
    // A movement is context, not permission to replace a different question
    // with a tip about the movement. Keep other questions on their normal path.
    let advice = !proposed_pose
        && !surface_contact
        && matches!(terms.first().map(String::as_str), Some("how" | "what"))
        && terms
            .iter()
            .any(|w| matches!(w.as_str(), "would" | "should" | "could" | "might"))
        && locallore::engine::Engine::visible_player_action(draft).as_deref() == Some(motion);
    let wording = advice
        && terms
            .iter()
            .any(|w| matches!(w.as_str(), "say" | "tell" | "phrase"));
    let direct_question = (follow_through || advice)
        && speech == draft
        && draft.trim_end().ends_with('?')
        && draft.matches('?').count() == 1;
    let mut prompt = if direct_question {
        format!("A friend demonstrates an idea and asks you a question: {}. Answer their last question with a concrete possibility in one short sentence. Speak directly to them as you. They made the movement, you only watched.", json!(draft))
    } else if follow_through && speech.contains('?') && speech != draft {
        let aim = scene.speaker_aim.as_ref().unwrap_or(&scene.own_persona);
        format!("Goal: {aim}. You see a visitor making a gesture. Their movement: {motion}. They ask you: {}. Answer the question in a short spoken sentence. Refer to the gesture and say how it could help or why you doubt it. Speak only for yourself.", json!(speech))
    } else if follow_through {
        // Keep the instruction and the visitor's movement in distinct roles.
        // Only the immediately shared line can complete an elliptical answer.
        let earlier = scene
            .shared_previous_reply
            .as_ref()
            .map_or_else(String::new, |reply| format!("You said: {} ", json!(reply)));
        let mut exchange = String::new();
        for part in draft
            .split_inclusive(['.', '!', '?', ';', '\n'])
            .map(str::trim)
        {
            if let Some(action) = part.strip_prefix("I ").filter(|_| {
                locallore::engine::Engine::proposed_bounded_motion(part).as_deref() == Some(motion)
            }) {
                exchange.push_str(&format!(
                    "You watch them {} ",
                    action.replace(" my ", " their ")
                ));
            } else if !part.is_empty() {
                exchange.push_str(&format!("Your friend says: {} ", json!(part)));
            }
        }
        format!("{earlier}{exchange}Write a single sentence telling your friend what you're willing to try next. Mention one relevant detail.")
    } else if speech.contains('?') {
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
    for pass in 0..2 {
        // When the model echoed the question or attributed the gesture
        // to itself, separate what the visitor did from what they asked.
        if pass == 1 && direct_question && advice && !wording {
            prompt = format!("Someone shows you a gesture and asks for advice: {}. You watched them. Suggest one practical way they could use that gesture. Talk to them as you, keep it a possibility. A single sentence spoken aloud.", json!(draft));
        } else if pass == 1 && direct_question {
            let mut clauses = draft.split_inclusive(['.', '!', ';', '\n']).map(str::trim);
            if let Some(question) = clauses.next_back().filter(|s| s.ends_with('?')) {
                if let Some(action) = clauses
                    .find(|s| {
                        locallore::engine::Engine::proposed_bounded_motion(s).as_deref()
                            == Some(motion)
                    })
                    .and_then(|s| s.strip_prefix("I "))
                {
                    let shown = action.replace(" my ", " their ");
                    prompt = format!("You watch a visitor {shown} They ask you: {} What would you try? Give a short answer in one sentence. Use the gesture they showed you.", json!(question));
                }
            }
        }
        let wording_subject = draft
            .split_inclusive(['.', '!', ';', '\n'])
            .rev()
            .map(str::trim)
            .find(|s| {
                !s.contains('?') && s.split_whitespace().any(|w| w.eq_ignore_ascii_case("or"))
            });
        let generation = if let Some(choice) =
            wording_subject.filter(|_| wording && direct_question && pass == 0)
        {
            request(
                Role::Narrator,
                format!("The visitor can decide. {choice} Ask the visitor one short question. Start with Would you."),
                json!({"reply":{"type":"string","pattern":r"^[^!?.\n]{10,130}[?]$"}}),
                &["reply"],
            )
        } else if direct_question && advice && !wording && pass == 0 {
            // Ask for advice, not a declaration that the plan has worked.
            request(
                Role::Narrator,
                format!("Someone asks: {} Suggest one small adjustment to their gesture. Give a specific tip to your friend in one sentence, using the word you.", json!(draft)),
                json!({"reply":{"type":"string","maxLength":200}}),
                &["reply"],
            )
        } else if follow_through || direct_question && pass == 1 {
            request(
                Role::Narrator,
                prompt.clone(),
                json!({"reply":{"type":"string","maxLength":200}}),
                &["reply"],
            )
        } else {
            request(
                Role::Narrator,
                prompt.clone(),
                json!({"decision":{"enum":["accept","object","counter","answer"]}, "text":{"type":"string","minLength":8,"maxLength":165}}),
                &["decision", "text"],
            )
        };
        let Ok(raw) = generate(generation) else { break };
        line = if follow_through
            || direct_question && (!wording || pass == 1 || wording_subject.is_some())
        {
            spoken_field(&raw, draft, &scene.speaker, "reply")
                .filter(|s| scene.shared_previous_reply.as_ref() != Some(s))
        } else {
            spoken_reply(&raw, draft, &scene.speaker)
        };
        if direct_question && advice {
            // Prefer a concrete suggestion over a generic response. A past
            // report about bystanders can't make the proposed outcome real.
            line = line.filter(|reply| {
                let terms = super::named_parties::tokens(reply);
                (pass > 0 || wording || alternative_uses_local_detail(reply, draft))
                    && !terms.windows(2).any(|w| w[0] == "my" && w[1] == "friend")
                    && (!terms
                        .windows(2)
                        .any(|w| w[0] == "i" && matches!(w[1].as_str(), "watched" | "saw"))
                        || terms
                            .iter()
                            .any(|w| matches!(w.as_str(), "could" | "might" | "try")))
            });
        }
        if let Some(object) = line
            .as_deref()
            .and_then(|s| scene.unsupported_object(draft, s))
        {
            if direct_question {
                prompt.push_str(
                    " Use only details in their question and movement. No extra equipment.",
                );
            } else {
                prompt.push_str(&format!(" No evidence for {object:?}. Stick to what you saw. Say whether you could recognize this movement next time and what would help. Do not introduce any equipment."));
            }
            line = None;
            continue;
        }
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
    if spoken.is_empty()
        || player.len() >= 4 && spoken.windows(player.len()).any(|span| span == player)
    {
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

#[cfg(test)]
mod tests {
    use super::{
        alternative_method_question, alternative_uses_local_detail, grounded_alternative_methods,
    };

    #[test]
    fn alternate_method_questions_keep_the_addressee_and_constraint() {
        for (draft, speaker, question) in [
            (
                "Orrin, could you suggest another way to check the count before we touch the tag?",
                "Orrin",
                "could you suggest another way to check the count before we touch the tag",
            ),
            (
                "Cleo, what other way could we read the drawing without standing up?",
                "Cleo Moss",
                "what other way could we read the drawing without standing up",
            ),
            (
                "How else could we verify the count without moving the tag, Inez?",
                "Inez",
                "How else could we verify the count without moving the tag",
            ),
        ] {
            assert_eq!(alternative_method_question(draft, speaker), Some(question));
        }
    }

    #[test]
    fn alternate_method_questions_do_not_capture_deeds_permissions_or_other_speakers() {
        for draft in [
            "I move the tag. Could you suggest another way to check the count?",
            "Could you check the count before we touch the tag?",
            "Would you rather check the tag or count the loads?",
            "Inez, could you suggest another way to check the count?",
            "Could you repeat “how else can we do it”?",
        ] {
            assert_eq!(alternative_method_question(draft, "Orrin"), None, "{draft}");
        }
    }

    #[test]
    fn alternate_method_requires_a_visible_detail() {
        let visible = "A ferry tag is beside the ledger.";
        assert!(alternative_uses_local_detail(
            "We could compare the ledger with the tag.",
            visible,
        ));
        assert!(!alternative_uses_local_detail(
            "We could check what you were thinking.",
            visible,
        ));
    }

    #[test]
    fn grounded_methods_pair_the_request_with_a_relevant_source() {
        let count = "how else could we verify the count without moving the tag";
        let plans =
            grounded_alternative_methods(count, "A brass clip lies beside the ledger.").unwrap();
        assert!(plans.iter().all(|line| line.contains("ledger")));
        assert!(grounded_alternative_methods(count, "A brass clip lies by the gate.").is_none());
        let drawing = "what other way could we read the drawing without standing up";
        let plans =
            grounded_alternative_methods(drawing, "Someone has drawn on the back of the ticket.")
                .unwrap();
        assert!(plans
            .iter()
            .all(|line| line.ends_with("from here.") || line.contains("from here and")));
    }

    #[test]
    fn trailing_context_keeps_the_last_question_separate_from_the_initial_favor() {
        use super::{evidence_source, trial_cue};

        assert_eq!(trial_cue("No question here."), None);
        assert_eq!(trial_cue("Could you check the gate?"), None);
        assert_eq!(
            trial_cue("Could you check the gate? Why?\nHow would I know it opened? Wait here."),
            Some(("check the gate", "How would I know it opened?"))
        );
        assert_eq!(
            evidence_source(
                "What entry in the ledger would help?\nWhich mark on the map could help? Wait."
            ),
            Some("map".to_owned())
        );
        assert_eq!(
            evidence_source("What entry in the ledger would help? Why?"),
            None
        );
    }
}
