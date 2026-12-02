use super::{
    character_slot, creator_effects, preview_dialogue, words, CreatorActionCandidate, Engine,
    SharedCharacterContext,
};
use crate::story_authoring::CreatorKeeperRoleV1;

// Changes use the creator's wording. Rephrasing the operation can never drop a
// recipient, quantity, condition or part of the entity named in the draft.
fn reading(input: &[String]) -> Option<(usize, Vec<&str>)> {
    const OPERATIONS: &[&[&str]] = &[
        &[
            "inspect",
            "examine",
            "scrutinize",
            "study",
            "check",
            "look over",
            "look closely at",
            "take a closer look at",
        ],
        &["record", "log", "document", "write down"],
        &["transfer", "deliver", "hand over"],
        &["install", "fit"],
        &["prepare", "ready", "set up"],
    ];
    if input.first().is_some_and(|word| word == "please") {
        return None;
    }
    let input = super::action_words(input);
    for (i, alternatives) in OPERATIONS.iter().enumerate() {
        for phrase in *alternatives {
            let mut command = input.iter().map(String::as_str);
            if !phrase
                .split_whitespace()
                .all(|word| command.next() == Some(word))
            {
                continue;
            }
            let target: Vec<_> = command
                .filter(|word| !matches!(*word, "the" | "an" | "a"))
                .collect();
            if !target.is_empty() {
                return Some((i, target));
            }
        }
    }
    None
}

pub(super) fn candidates(
    engine: &Engine,
    speaker: &str,
    draft: &str,
    tokens: &[String],
    character: &SharedCharacterContext,
) -> Vec<CreatorActionCandidate> {
    if !draft
        .trim()
        .trim_end_matches(['.', '!'])
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '‐' | '‑'))
    {
        return Vec::new();
    }
    let Some(reading_of_draft) = reading(tokens) else {
        return Vec::new();
    };
    let Some(rules) = engine
        .seed()
        .initial_world
        .as_ref()
        .and_then(|o| o.creator_rules.as_ref())
    else {
        return Vec::new();
    };
    let Some(role) = character_slot(engine, speaker)
        .and_then(|slot| slot.checked_sub(1))
        .and_then(|index| CreatorKeeperRoleV1::ALL.get(index).copied())
    else {
        return Vec::new();
    };
    let (_, target) = &reading_of_draft;
    let visible = character
        .shared_facts
        .iter()
        .chain(character.scene.iter())
        .chain(character.persona.iter())
        .chain(character.witnessed_work.iter())
        .chain(
            character
                .witnessed_dialogue
                .iter()
                .filter(|line| line.speaker == "character")
                .map(|line| &line.text),
        );
    if !visible.into_iter().any(|line| {
        let known: Vec<_> = words(line)
            .filter(|word| !matches!(word.as_str(), "the" | "an" | "a"))
            .collect();
        known
            .windows(target.len())
            .any(|span| span.iter().map(String::as_str).eq(target.iter().copied()))
    }) {
        return Vec::new();
    }
    let mut choices = Vec::new();
    for change in rules.stats.iter().flat_map(|stat| &stat.changes) {
        let Some(action) = &change.action else {
            continue;
        };
        if action.speaker.is_some_and(|required| required != role) {
            continue;
        }
        let authored = words(&change.phrase).collect::<Vec<_>>();
        if reading(&authored).as_ref() != Some(&reading_of_draft) {
            continue;
        }
        let phrase = change.phrase.trim().trim_end_matches(['.', '!']);
        let text = if authored.first().is_some_and(|word| word == "i") {
            format!("{phrase}.")
        } else {
            format!("I {phrase}.")
        };
        if text.chars().count() > 160 {
            continue;
        }
        let Some(preview) = preview_dialogue(engine, speaker, &text) else {
            continue;
        };
        // Refusals (resources, permissions, or prerequisites) are legitimate
        // readings too. Let the exact rule deliver the reason without a spend.
        if creator_effects(&preview)
            .any(|effects| effects.checked_action.as_ref() == Some(&change.id))
            && !choices
                .iter()
                .any(|choice: &CreatorActionCandidate| choice.text == text)
        {
            choices.push(CreatorActionCandidate {
                label: text.clone(),
                text,
            });
        }
    }
    choices
}
