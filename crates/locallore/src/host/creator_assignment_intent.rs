//! Suggest a supported meaning for an unfamiliar procedure. A suggestion
//! carries the player's complete method. Only the accepted turn checks it in.
use super::{
    creator_effects, preview_dialogue, protected_speech, words, CreatorActionCandidate, Engine,
    Receipt, SituationCandidate,
};

fn names_object(input: &[String], name: &str) -> bool {
    let parts: Vec<_> = words(name).collect();
    !parts.is_empty()
        && (input.windows(parts.len()).any(|w| w == parts)
            || input
                .iter()
                .any(|w| w.len() >= 4 && parts.iter().any(|part| part.ends_with(w.as_str()))))
}

pub(super) fn readings(
    engine: &Engine,
    speaker: &str,
    draft: &str,
    input: &[String],
    direct: Option<&Receipt>,
) -> Option<Vec<SituationCandidate>> {
    let creator = engine.state().creator.as_ref()?;
    let job = creator.follow_on.as_ref()?;
    let course = creator.advancement.as_ref()?;
    let addressed = &engine.state().actors.get(speaker)?.name;
    if job.completed
        || addressed != &job.keeper
        || input.is_empty()
        || draft.trim_start().starts_with(['"', '“', '‘', '\'', '('])
        || input.iter().any(|w| {
            matches!(
                w.as_str(),
                "never" | "not" | "don" | "refuse" | "pretend" | "yesterday" | "or"
            )
        })
    {
        return None;
    }
    // Preserve literal decisions and witnessed results, including a keeper's
    // refusal. A paraphrase must not get around the response to the same plan.
    if direct.is_some_and(|r| {
        creator_effects(r).any(|fx| {
            fx.gameplay.iter().any(|e| {
                matches!(
                    e.title.as_str(),
                    "Signal proposed"
                        | "Signal observed"
                        | "Signal arrangement"
                        | "Signal recorded"
                        | "Method proposed"
                        | "Loan terms offered"
                        | "Assignment finding"
                        | "Instrument already held"
                        | "Keeper needed"
                ) || e.conduct.is_some()
                    || e.accord.is_some()
                    || e.trust.is_some()
            })
        })
    }) {
        return None;
    }
    let tool = names_object(input, &job.object);
    let skill = names_object(input, &course.ability);
    if !tool && !skill {
        return None;
    }
    let has = |options: &[&str]| input.iter().any(|w| options.contains(&w.as_str()));
    let mut choices = Vec::new();
    let mut offer = |intent, label: String, text: String, expected: &str| {
        if preview_dialogue(engine, speaker, &text).is_some_and(|r| {
            creator_effects(&r).any(|fx| fx.gameplay.iter().any(|e| e.title == expected))
        }) {
            choices.push(SituationCandidate {
                intent,
                candidate: CreatorActionCandidate { label, text },
            });
        }
    };
    let asks = draft.trim_end().ends_with('?');
    let personal = has(&["i", "we", "my", "me", "us", "our", "let", "let's"]);
    if !personal {
        return None;
    }
    if asks
        && tool
        && !skill
        && job.holder == job.keeper
        && !has(&[
            "if", "when", "unless", "promise", "return", "instead", "why", "what", "how", "who",
            "whose", "where",
        ])
    {
        offer(
            "borrow_instrument",
            format!("Ask {addressed} to lend you the {}", job.object),
            format!("Could I borrow the {} for this assignment?", job.object),
            "Loan terms offered",
        );
    }
    if has(&[
        "might", "could", "suppose", "imagine", "what", "propose", "suggest", "instead", "maybe",
    ]) && !has(&["already", "promised", "said"])
    {
        offer(
            "propose_method",
            format!("Discuss a method with {addressed}"),
            format!("I propose {draft}"),
            "Method proposed",
        );
    } else if !asks && !protected_speech(draft, input) && (tool || job.approach.is_some()) {
        offer(
            "try_method",
            format!(
                "Try your method with {} and the {}",
                course.ability, job.object
            ),
            format!("I use {} with the {}: {draft}", course.ability, job.object),
            "Assignment finding",
        );
    }
    (!choices.is_empty()).then_some(choices)
}
