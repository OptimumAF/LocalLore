// Answer questions about a place or a sound before classifying them as a new
// object or task. All named places come from the same speaker-facing menu.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

pub(super) fn observation_for_question<'a>(scene: &'a WayfindingScene, draft: &str) -> Option<&'a str> {
    let question = draft.trim().strip_suffix('?')?;
    let first = question.split_whitespace().next()?.to_ascii_lowercase();
    if question.contains(['.', '?', '!', ';'])
        || !matches!(first.as_str(), "what" | "which" | "how" | "can" | "could" | "do" | "does" | "would") {
        return None;
    }
    scene.observation_under_constraint.as_deref()
}

pub(super) fn cost_answer(
    scene: &WayfindingScene, draft: &str, profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let question=draft.trim().strip_suffix('?')?;
    if question.contains(['.','!','?',';','\n']) { return None; }
    let facts=scene.declared_cost.as_ref()?;
    let lines=match facts.as_slice() {
        [fact] => vec![fact.to_owned(),format!("Here's what it would mean. {fact}")],
        _ => vec!["Which arrangement are you asking me to price?".into(),
            "Which of the proposed terms do you mean?".into()],
    };
    let raw=generate(Generation{role:Role::Narrator,max_tokens:100,
        prompt:format!("Speak as {}. The visitor asks {}. This is a discussion before anyone acts. State the cost you know, or ask them to identify the terms when unclear.",scene.speaker,json!(draft)),
        schema:Some(json!({"type":"object","properties":{"line":{"enum":lines}},"required":["line"],"additionalProperties":false}))}).ok()?;
    let chosen:Value=serde_json::from_str(&raw).ok()?;
    let line=lines.iter().find(|s|Some(s.as_str())==chosen["line"].as_str())?;
    let mut wire=json!({"act":"respond","original":draft,"line":line});
    if let [source]=facts.as_slice() {wire["basis"]=json!(source);}
    let text=format!("Open scene: {wire}");
    let label="Ask about a possible cost";
    (checked(&text,label).as_deref()==Some("Scene conversation")).then(||
        CreatorInterpretation::LocalModel{candidate:CreatorActionCandidate{text,label:label.into()},model_profile:profile.into()})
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
        let subject = lower.split_once(" about ").and_then(|(_, s)| s.split_once(" from ")).map(|(s, _)| s)?;
        let significant = |s: &str| s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 2 && !matches!(*w, "the"|"this"|"that"|"our"|"your"|"some"|"any"))
            .map(|w| w.to_lowercase().trim_end_matches('s').to_owned()).collect::<Vec<_>>();
        let terms = significant(subject);
        let names_subject = |fact: &str| {
            // A room named for a material is not an observation of that material.
            let subject_text = fact.to_lowercase().replace(&scene.here.to_lowercase(), "");
            significant(&subject_text).iter().any(|w| terms.contains(w))
        };
        // A directly relevant observation remains useful even if it cannot
        // settle the visitor's entire question. A shared opening remark can
        // connect that subject to the speaker without assigning anybody a trial.
        let own: Vec<_> = scene.own_scene_statements.iter().map(String::as_str)
            .filter(|s| s.len() < 165 && s.ends_with('.') && names_subject(s)).collect();
        let limits: Vec<_> = facts.iter().filter(|(_, limit)| *limit).map(|(line, _)| line.as_str()).collect();
        let direct: Vec<_> = facts.iter().filter(|(line, limit)| !limit && names_subject(line))
            .map(|(line, _)| line.as_str()).collect();
        let mut answers: Vec<(String, Option<&str>)> = direct.into_iter()
            .map(|line| (line.to_owned(), Some(line))).collect();
        for statement in own {
            if limits.is_empty() {
                answers.push((statement.to_owned(), Some(statement)));
            } else {
                // Preserve what this person already said and label the actual
                // observation boundary without inventing a check by the witness.
                for &limit in &limits {
                    let line = format!("{statement} {limit}");
                    if line.len() < 240 { answers.push((line, Some(limit))); }
                }
            }
        }
        // Narrated biography is not first-person dialogue. The engine rejects a
        // speaker tag; don't offer that generation and then lose the whole question.
        if let Some(first) = scene.speaker.split_whitespace().next() {
            answers.retain(|(line, _)| !(line.starts_with(&format!("{first} ")) || line.starts_with(&format!("{first},"))));
        }
        if answers.is_empty() { answers.push((uncertain.to_owned(), None)); }
        answers.extend(limits.into_iter().map(|line| (line.to_owned(), Some(line))));
        let wording: Vec<_> = answers.iter().map(|(s, _)| s).collect();
        let raw = generate(Generation {role:Role::Narrator, max_tokens:100,
            prompt:format!("Speak as {} at {}. The visitor asks {}. Choose the shared observation that directly answers from this position. Prefer a physical limit over a past remark when the visitor asks what they can know from their current position. If none of these facts supports the subject, say you can't establish it. Don't infer a visit by another person.",scene.speaker,scene.here,json!(draft)),
            schema:Some(json!({"type":"object","properties":{"reply":{"enum":wording}},"required":["reply"],"additionalProperties":false}))}).ok()?;
        let parsed:Value=serde_json::from_str(&raw).ok()?;
        let (line,basis)=answers.into_iter().find(|(s,_)|Some(s.as_str())==parsed["reply"].as_str())?;
        let mut wire=json!({"act":"respond","original":draft,"line":line});
        if let Some(basis)=basis { wire["basis"]=json!(basis); }
        let text=format!("Open scene: {wire}");
        let label="What this position establishes";
        return (checked(&text,label).as_deref()==Some("Scene conversation")).then(||
            CreatorInterpretation::LocalModel { candidate:CreatorActionCandidate{text,label:label.into()},model_profile:profile.into() });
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
        let text = format!("Open scene: {}", json!({"act":"respond","line":line,"original":draft}));
        return (checked(&text, label).as_deref() == Some("Scene conversation")).then(|| {
            CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate { text, label: label.into() },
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
