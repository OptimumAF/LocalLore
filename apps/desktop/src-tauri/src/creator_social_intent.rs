//! The local worker may select only the wording already previewed by the host.
use super::{CreatorActionCandidate, CreatorInterpretation, Generation, Role};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reading {
    present: bool,
}

pub(super) fn generation(draft: &str) -> Generation {
    let prompt = format!(
        concat!(
            "Is this sentence a request or an action in the current moment?\n",
            "Only output {{\"present\":true}} for a request, instruction, or action now.\n",
            "Output {{\"present\":false}} if it describes something that already happened, merely proposes a future action, or describes what someone else did.\n",
            "\"I heard she tried it.\" => {{\"present\":false}}\n",
            "\"Could you run me through the rope braid?\" => {{\"present\":true}}\n",
            "\"Watch me demonstrate the reef knot.\" => {{\"present\":true}}\n",
            "\"Tomorrow I might demonstrate the reef knot.\" => {{\"present\":false}}\n",
            "Sentence:\n{}"
        ),
        json!(draft)
    );
    Generation {
        role: Role::Director,
        prompt,
        schema: Some(json!({
            "type": "object",
            "additionalProperties": false,
            "properties": { "present": { "type": "boolean" } },
            "required": ["present"]
        })),
        max_tokens: 29,
    }
}

pub(super) fn read(
    raw: &str,
    candidate: CreatorActionCandidate,
    profile: String,
) -> CreatorInterpretation {
    if raw.len() <= 120 && serde_json::from_str::<Reading>(raw).is_ok_and(|read| read.present) {
        CreatorInterpretation::LocalModel {
            candidate,
            model_profile: profile,
        }
    } else {
        CreatorInterpretation::Clarification {
            candidates: vec![candidate],
            model_profile: None,
        }
    }
}

pub(super) fn choice_generation(draft: &str, choices: &[CreatorActionCandidate]) -> Generation {
    let prompt = format!(
        "Interpret the player's wording. Choose 1 through {} only when the player clearly asks for that precise act now, with the same recipient and conditions. Choose 0 for ordinary conversation, another action, changed terms, a thought, a question, a hypothetical or a past event. Choose -1 for unresolved alternatives. Do not choose an act just because it is available.\nAvailable choices, numbered from 1: {}\nPlayer wording: {}",
        choices.len(), json!(choices.iter().map(|choice| &choice.text).collect::<Vec<_>>()), json!(draft)
    );
    Generation {
        role: Role::Director,
        prompt,
        schema: Some(json!({
            "type": "object", "additionalProperties": false,
            "properties": {"choice": {"type":"integer","minimum":-1,"maximum":choices.len()}},
            "required":["choice"]
        })),
        max_tokens: 24,
    }
}

pub(super) fn read_choice(
    raw: &str,
    choices: &[CreatorActionCandidate],
    profile: String,
    draft: &str,
) -> CreatorInterpretation {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Selection {
        choice: i32,
    }
    let selected = (raw.len() <= 96)
        .then(|| serde_json::from_str::<Selection>(raw).ok())
        .flatten()
        .map(|s| s.choice);
    if selected == Some(0) {
        return CreatorInterpretation::AuthoredFallback {
            reason: super::Fallback::Grounded,
        };
    }
    let index = selected.filter(|n| *n > 0).map(|n| n as usize - 1);
    let ambiguous = draft
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case("or"));
    if let Some(candidate) = index.and_then(|index| choices.get(index)) {
        // Reporting assent could omit a new condition in the original. Show the
        // exact interpretation before recording the witness's permission report.
        if !ambiguous
            && !candidate
                .text
                .ends_with("approved the visit on the agreed terms.")
        {
            return CreatorInterpretation::LocalModel {
                candidate: candidate.clone(),
                model_profile: profile,
            };
        }
    }
    clarify_choices(choices, draft, Some(profile))
}

pub(super) fn clarify_choices(
    choices: &[CreatorActionCandidate],
    draft: &str,
    profile: Option<String>,
) -> CreatorInterpretation {
    let mut candidates = choices.to_vec();
    if !draft.chars().any(char::is_control) {
        candidates.push(CreatorActionCandidate {
            label: "Say it as written".into(),
            text: draft.into(),
        });
    }
    CreatorInterpretation::Clarification {
        candidates,
        model_profile: profile,
    }
}

pub(super) fn situation_generation(
    prompt: String,
    choices: &[super::SituationCandidate],
) -> Generation {
    let categories: std::collections::BTreeSet<_> = std::iter::once("talk")
        .chain(choices.iter().map(|c| c.intent))
        .collect();
    Generation {
        role: Role::Director,
        prompt,
        max_tokens: 30,
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"intent":{"enum":categories}},"required":["intent"]})),
    }
}

/// Even a plausible paraphrase can drop a reservation. The model nominates
/// the reading and the player decides before changing anything lasting.
pub(super) fn situation_reading(
    raw: &str,
    choices: &[super::SituationCandidate],
    profile: String,
) -> Option<CreatorInterpretation> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Selection {
        intent: String,
    }
    let reading: Selection = serde_json::from_str(raw).ok()?;
    let candidates: Vec<_> = choices
        .iter()
        .filter(|c| c.intent == reading.intent)
        .map(|c| c.candidate.clone())
        .collect();
    if candidates.is_empty() || candidates.len() > 4 {
        return None;
    }
    Some(CreatorInterpretation::Clarification {
        candidates,
        model_profile: Some(profile),
    })
}
