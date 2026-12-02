//! Keep a refusal of one technique and a question about its consequences
//! inside the current assignment. The model supplies the resident's answer.
//! A performed clause gets its own preview and checked receipt.
use super::{spoken_question, CreatorActionCandidate, CreatorInterpretation, Fallback};
use locallore::{engine::Engine, host::creator_voice::WayfindingScene};
use locallore_local_runtime::{Generation, Role};
use serde_json::{json, Value};

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

enum Stance<'a> {
    Refused,
    Conditional(&'a str),
}

/// The player can give up their own assignment. Leaving an invitation or a
/// note for others does not establish that anyone accepted the work.
fn relinquishes_assignment(draft: &str) -> bool {
    if draft.contains(['?', '"', '“', '”']) {
        return false;
    }
    let mut clauses = draft
        .split(['.', '!', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let Some(first) = clauses.next() else {
        return false;
    };
    let input = words(first);
    let parts = input.iter().map(String::as_str).collect::<Vec<_>>();
    let [actor, action @ .., determiner, object] = parts.as_slice() else {
        return false;
    };
    if *actor != "i"
        || !matches!(*determiner, "this" | "the" | "my" | "that")
        || !matches!(
            *object,
            "job" | "task" | "assignment" | "duty" | "role" | "goal"
        )
    {
        return false;
    }
    let action = match action {
        ["am" | "m", rest @ ..] => rest,
        rest => rest,
    };
    if !matches!(
        action,
        ["quit"
            | "quitting"
            | "decline"
            | "declining"
            | "abandon"
            | "abandoning"
            | "drop"
            | "dropping"
            | "leave"
            | "leaving"]
            | ["withdraw" | "withdrawing" | "resign" | "resigning", "from"]
            | ["step" | "stepping", "away" | "back", "from"]
            | ["step" | "stepping", "down", "from"]
            | ["give" | "giving", "up"]
    ) {
        return false;
    }
    match (clauses.next(), clauses.next()) {
        (None, None) => true,
        (Some(rest), None) => {
            let terms = words(rest);
            let terms = terms.iter().map(String::as_str).collect::<Vec<_>>();
            matches!(
                terms.as_slice(),
                ["i", "leave", ..] | ["i", "ll" | "will", "leave", ..]
            ) && terms.iter().any(|w| matches!(*w, "to" | "for"))
                && !terms
                    .iter()
                    .any(|w| matches!(*w, "if" | "unless" | "then" | "and" | "but"))
        }
        _ => false,
    }
}

fn stance<'a>(scene: &'a WayfindingScene, draft: &str) -> Option<Stance<'a>> {
    let tokens = words(draft);
    let has = |term: &str| tokens.iter().any(|w| w == term);
    if !has("i")
        || ["quit", "resign", "withdraw", "abandon", "cancel"]
            .iter()
            .any(|term| has(term))
        || ["job", "assignment", "duty", "goal", "role"]
            .iter()
            .any(|term| has(term))
            && ["leave", "drop", "give", "decline", "refuse"]
                .iter()
                .any(|term| has(term))
    {
        return None;
    }
    let mut known = scene.mentioned_tasks.iter().filter(|phrase| {
        let pattern = words(phrase);
        let mut meaningful = pattern
            .iter()
            .filter(|term| !matches!(term.as_str(), "i" | "the" | "a" | "an" | "to"));
        let Some(verb) = meaningful.next() else {
            return false;
        };
        (has(verb)
            || tokens
                .iter()
                .any(|w| w.strip_suffix("ing") == Some(verb.trim_end_matches('e'))))
            && (meaningful.any(|obj| has(obj)) || has("it") || has("that"))
    });
    let task = known.next()?;
    if known.next().is_some() {
        return None;
    }
    if has("if")
        || has("unless")
        || has("suppose")
        || has("hypothetically")
        || draft.trim_end().ends_with('?')
            && ["would", "could", "might", "should"]
                .iter()
                .any(|term| has(term))
    {
        Some(Stance::Conditional(task))
    } else if tokens.windows(2).any(|pair| {
        pair[0] == "i"
            && matches!(
                pair[1].as_str(),
                "won" | "don" | "refuse" | "decline" | "never"
            )
    }) || tokens.windows(3).any(|w| {
        w[0] == "i" && matches!(w[1].as_str(), "will" | "do" | "am" | "m") && w[2] == "not"
    }) {
        Some(Stance::Refused)
    } else {
        None
    }
}

// Reuse a publicly stated conditional benefit, without disclosing a hidden
// authored reward or asserting that the visitor has already earned it.
fn possible_benefit(scene: &WayfindingScene, task: &str) -> Vec<String> {
    let task = task.trim_end_matches(['.', '!']);
    for sentence in scene
        .evidence
        .iter()
        .flat_map(|fact| fact.split(['.', '!', '?']))
        .map(str::trim)
    {
        let lower = sentence.to_lowercase();
        if lower.starts_with(&task.to_lowercase()) {
            if let Some((_, benefit)) = sentence.split_once(" and ") {
                if benefit
                    .split_whitespace()
                    .any(|w| matches!(w, "can" | "could" | "would" | "will"))
                {
                    return vec![
                        format!("If you {task}, {benefit}."),
                        format!("You could {task}. That would mean {benefit}."),
                    ];
                }
            }
        }
    }
    vec![
        "It would be a way to try. The result is still an open question.".into(),
        "We could find out by trying it. I can't promise an outcome in advance.".into(),
    ]
}

fn answers_to_question(scene: &WayfindingScene, question: &str, result: &str) -> Vec<String> {
    let tokens = words(question);
    let focus: Vec<_> = match tokens.as_slice() {
        [q, subject, ..] if q == "which" || q == "whose" => vec![subject],
        _ => tokens
            .iter()
            .filter(|w| {
                w.len() > 3
                    && !matches!(
                        w.as_str(),
                        "when"
                            | "what"
                            | "where"
                            | "which"
                            | "would"
                            | "could"
                            | "does"
                            | "will"
                            | "that"
                            | "this"
                            | "with"
                            | "they"
                            | "them"
                            | "their"
                            | "about"
                            | "have"
                            | "from"
                    )
            })
            .collect(),
    };
    let mut answers = vec![
        "I don't know that. We'd have to ask the people involved.".into(),
        "I can say what we saw here. I can't speak for anyone else's plans.".into(),
    ];
    // "Who could use it?" can be answered by a public consequence in the
    // opening. An imperative leading up to that consequence is not the answer.
    if tokens.first().is_some_and(|word| word == "who") {
        for fact in &scene.evidence {
            for sentence in fact.split(['.', '!', '?']) {
                if let Some((_, consequence)) = sentence.split_once(" and ") {
                    let consequence_words = words(consequence);
                    let known_verb = tokens.iter().any(|part| {
                        part.len() >= 3
                            && !matches!(
                                part.as_str(),
                                "who"
                                    | "can"
                                    | "could"
                                    | "would"
                                    | "the"
                                    | "make"
                                    | "that"
                                    | "this"
                            )
                            && consequence_words.contains(part)
                    });
                    if known_verb
                        && consequence_words
                            .iter()
                            .any(|w| matches!(w.as_str(), "can" | "will" | "could"))
                    {
                        let mut chars = consequence.chars();
                        if let Some(initial) = chars.next() {
                            return vec![
                                format!("{}{}.", initial.to_uppercase(), chars.as_str()),
                                format!("From what we know, {consequence}."),
                            ];
                        }
                    }
                }
            }
        }
    }
    for line in scene
        .evidence
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(result))
        .flat_map(|fact| fact.split_inclusive(['.', '?', '!']))
        .map(str::trim)
    {
        if line.len() < 180
            && line.ends_with('.')
            && !line.starts_with(&scene.speaker)
            && focus.iter().any(|term| words(line).contains(term))
            && !answers.iter().any(|a| a == line)
        {
            answers.push(line.to_owned());
        }
    }
    answers
}

pub(super) fn interpret(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview_deed: impl Fn(&str) -> Option<String>,
    validate: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if scene.has_player_goal() && relinquishes_assignment(draft) {
        let label = "Step away from the assignment";
        let mut replies = vec![
            "All right. What do you want to do next?",
            "Understood. I'll leave that choice with you.",
        ];
        if draft
            .trim_end_matches(['.', '!'])
            .contains(['.', '!', ';', '\n'])
        {
            replies.insert(
                0,
                "The others can decide for themselves whether to take it on.",
            );
        }
        let request = Generation {
            role: Role::Narrator, max_tokens: 45,
            prompt: format!("Speak as {}. Your outlook: {}. The visitor explicitly steps away from their work: {}. Choose your reply. Only they have made a decision; nobody else has agreed.", scene.speaker, scene.own_persona, json!(draft)),
            schema: Some(json!({"type":"object","properties":{"text":{"enum":replies}},"required":["text"],"additionalProperties": false})),
        };
        if let Ok(raw) = generate(request) {
            if let Ok(value) = serde_json::from_str::<Value>(&raw) {
                if let Some(line) = value["text"].as_str().filter(|s| replies.contains(s)) {
                    let wire = json!({"act":"withdraw","original":draft,"line":line});
                    let text = format!("Open scene: {wire}");
                    if validate(&text, label).as_deref() == Some("Stepped away") {
                        return Some(CreatorInterpretation::LocalModel {
                            candidate: CreatorActionCandidate {
                                label: label.into(),
                                text,
                            },
                            model_profile: profile.to_owned(),
                        });
                    }
                }
            }
        }
        let candidate = CreatorActionCandidate {
            label: label.into(),
            text: "I drop my goal.".into(),
        };
        return Some(CreatorInterpretation::Clarification {
            candidates: vec![candidate],
            model_profile: None,
        });
    }
    if scene.mentioned_tasks.is_empty() {
        return None;
    }
    let parts = Engine::deed_and_question(draft);
    let first = parts.map_or(draft, |(clause, _)| clause);
    let mut tasks = scene
        .mentioned_tasks
        .iter()
        .filter(|task| Engine::nominal_task_performed(first, task));
    let alias = tasks
        .next()
        .filter(|_| tasks.next().is_none())
        .map(|task| format!("I {task}"));
    let performed = alias.as_deref().unwrap_or(first);
    let deed =
        parts.and_then(|(_, question)| Some((performed, question, preview_deed(performed)?)));
    let (question, alternatives, free_reply) = match &deed {
        Some((_, question, effect)) => (
            *question,
            answers_to_question(scene, question, effect),
            false,
        ),
        None => match stance(scene, draft)? {
            Stance::Conditional(action) => (draft, possible_benefit(scene, action), false),
            Stance::Refused => (
                draft,
                vec![
                    "All right. How would you like to help instead?".into(),
                    "That step can wait. What else should we try?".into(),
                ],
                true,
            ),
        },
    };
    let instruction =
        "They declined this one step. Ask one short question about how else they would like to help. Address them as you.";
    let prompt = format!(
        "Roleplay. You are {name}, speaking directly to the visitor at {place}. Your outlook: {outlook}\nShared situation: {facts}\nVisitor: {question}\n{instruction}\n{name}'s spoken answer, in your own voice. Return one short JSON text string.",
        name=scene.speaker, place=scene.here, outlook=scene.own_persona,
        facts=scene.evidence.join(" "), question=question, instruction=instruction
    );
    let mut generation = Generation {
        role: Role::Narrator,
        max_tokens: 75,
        prompt,
        schema: Some(
            json!({"type":"object","additionalProperties":false,"properties":{"text":{"type":"string","minLength":8,"maxLength":155}},"required":["text"]}),
        ),
    };
    let candidate = |line: &str| {
        let mut wire = json!({"act":"respond", "original":draft, "line":line});
        let (label, expected) = if let Some((clause, _, _)) = &deed {
            wire["performed_clause"] = Value::String((*clause).to_owned());
            ("Act and ask a follow-up", "Answer to your follow-up")
        } else {
            ("Discuss this step", "Scene conversation")
        };
        let text = format!("Open scene: {wire}");
        (validate(&text, label).as_deref() == Some(expected)).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    label: label.into(),
                    text,
                },
                model_profile: profile.into(),
            }
        })
    };
    if let Some(raw) = free_reply
        .then(|| generate(generation.clone()).ok())
        .flatten()
    {
        let value: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
        if let Some(text) = value["text"].as_str() {
            // A small model sometimes prefixes its real answer with a copy of
            // the visitor's words. Consider only an independently spoken line.
            // This invitation is a question about an alternative. A generated
            // preface can claim the visitor attempted the very step they
            // declined. Speak only the independent question.
            for part in text
                .split_inclusive(['.', '!', '?', '\n'])
                .map(str::trim)
                .filter(|sentence| sentence.ends_with('?'))
            {
                if let Some(line) = spoken_question::spoken_reply(
                    &json!({"text":part}).to_string(),
                    draft,
                    &scene.speaker,
                ) {
                    let words = words(&line);
                    let self_name = scene
                        .speaker
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_lowercase();
                    if !line.ends_with('?')
                        || !words
                            .iter()
                            .any(|word| matches!(word.as_str(), "you" | "your" | "we"))
                        || words.iter().any(|word| {
                            matches!(
                                word.as_str(),
                                "must"
                                    | "force"
                                    | "refusing"
                                    | "incorrectly"
                                    | "correctly"
                                    | "failed"
                                    | "already"
                            )
                        })
                        || words.contains(&self_name)
                        || words
                            .iter()
                            .any(|w| matches!(w.as_str(), "visitor" | "player" | "json"))
                        || instruction
                            .to_lowercase()
                            .contains(&line.trim_end_matches(['.', '?', '!']).to_lowercase())
                    {
                        continue;
                    }
                    if let Some(answer) = candidate(&line) {
                        return Some(answer);
                    }
                }
            }
        }
    }
    generation.prompt = format!("Speak as {}. Your outlook: {}. The visitor asks {}. Available evidence: {}. Choose the line that directly answers this visitor. Use an uncertain answer if the requested information is missing.",scene.speaker, scene.own_persona,question,json!(scene.evidence));
    generation.schema = Some(
        json!({"type":"object","additionalProperties":false,"properties":{"text":{"enum":alternatives}},"required":["text"]}),
    );
    if let Ok(raw) = generate(generation) {
        if let Ok(value) = serde_json::from_str::<Value>(&raw) {
            if let Some(line) = value["text"]
                .as_str()
                .filter(|line| alternatives.iter().any(|answer| answer == *line))
            {
                if let Some(answer) = candidate(line) {
                    return Some(answer);
                }
            }
        }
    }
    // Preserve literal wording for normal voice recovery if the model is
    // unavailable. Refusing one step must never retire the entire assignment.
    Some(CreatorInterpretation::AuthoredFallback {
        reason: Fallback::Grounded,
    })
}
