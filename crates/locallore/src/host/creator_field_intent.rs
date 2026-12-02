use super::{
    creator_effects, preview_dialogue, words, CreatorActionCandidate, CreatorGameplayKind, Engine,
};

fn word_spans(draft: &str) -> Vec<(String, usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (at, c) in draft
        .char_indices()
        .chain(std::iter::once((draft.len(), ' ')))
    {
        if c.is_alphanumeric() {
            start.get_or_insert(at);
        } else if let Some(from) = start.take() {
            spans.push((draft[from..at].to_lowercase(), from, at));
        }
    }
    spans
}

/// Keep the player's chosen variable, timing and control intact when resolving
/// an instrument alternative. Only the named equipment span may be replaced.
pub(super) fn instruments(
    engine: &Engine,
    speaker: &str,
    draft: &str,
) -> Vec<CreatorActionCandidate> {
    let spans = word_spans(draft);
    let Some(rules) = engine
        .seed()
        .initial_world
        .as_ref()
        .and_then(|o| o.creator_rules.as_ref())
    else {
        return vec![];
    };
    let mut tools = rules
        .field_equipment
        .iter()
        .map(|t| t.name.as_str())
        .chain(rules.practical_objects.iter().map(|t| t.name.as_str()))
        .filter_map(|name| {
            let names = words(name).collect::<Vec<_>>();
            let i = spans
                .windows(names.len())
                .position(|w| w.iter().map(|t| &t.0).eq(names.iter()))?;
            Some((i, i + names.len(), name))
        })
        .collect::<Vec<_>>();
    tools.sort_by_key(|(at, _, _)| *at);
    tools.dedup();
    let [(first, after_first, _), (second, after_second, _)] = tools.as_slice() else {
        return vec![];
    };
    if *after_first > *second {
        return vec![];
    }
    let between = &spans[*after_first..*second];
    if !between.iter().any(|w| w.0 == "or")
        || !between.iter().all(|w| {
            matches!(
                w.0.as_str(),
                "or" | "the" | "a" | "an" | "in" | "with" | "through" | "using"
            )
        })
    {
        return vec![];
    }
    let mut left = *first;
    if left > 0 && matches!(spans[left - 1].0.as_str(), "the" | "a" | "an") {
        left -= 1;
    }
    if left > 0 && spans[left - 1].0 == "either" {
        left -= 1;
    }
    tools
        .iter()
        .filter_map(|(_, _, name)| {
            let mut text = draft.to_owned();
            text.replace_range(
                spans[left].1..spans[*after_second - 1].2,
                &format!("the {name}"),
            );
            preview_dialogue(engine, speaker, &text)
                .is_some_and(|r| {
                    creator_effects(&r).any(|e| {
                        (e.practical
                            && e.gameplay.iter().any(|g| {
                                g.title == "Practical method proposed" || g.practical.is_some()
                            }))
                            || e.comparison
                                && e.gameplay.iter().any(|x| {
                                    x.kind == CreatorGameplayKind::Proposed
                                        && x.title == "Instrument selected"
                                        && x.detail == *name
                                })
                    })
                })
                .then(|| CreatorActionCandidate {
                    label: format!("Use the {name}"),
                    text,
                })
        })
        .collect()
}
/// Separate two complete procedures, leaving alternatives inside the same noun
/// phrase (for example, two colours) to their normal scene interpretation.
pub(super) fn procedures(
    engine: &Engine,
    speaker: &str,
    draft: &str,
) -> Vec<CreatorActionCandidate> {
    use crate::story_authoring::field_proposal::{could_propose, ExperimentIdea};
    if !could_propose(draft) || draft.matches('?').count() > 1 {
        return vec![];
    }
    let mut word_start = None;
    let mut spans = Vec::new();
    for (at, ch) in draft
        .char_indices()
        .chain(std::iter::once((draft.len(), ' ')))
    {
        if ch.is_alphanumeric() {
            word_start.get_or_insert(at);
        } else if let Some(start) = word_start.take() {
            spans.push((draft[start..at].to_lowercase(), start, at));
        }
    }
    let mut separators = spans.iter().enumerate().filter(|(_, w)| w.0 == "or");
    let Some((split, _)) = separators.next() else {
        return vec![];
    };
    if separators.next().is_some() {
        return vec![];
    }
    let procedure = |part: &[(String, usize, usize)]| {
        let idx = part.iter().position(|w| {
            !matches!(
                w.0.as_str(),
                "could"
                    | "can"
                    | "would"
                    | "should"
                    | "we"
                    | "i"
                    | "what"
                    | "if"
                    | "suppose"
                    | "propose"
                    | "instead"
                    | "either"
                    | "alternatively"
            )
        })?;
        let verb = part[idx].0.as_str();
        let kind = if matches!(
            verb,
            "compare"
                | "measure"
                | "contrast"
                | "observe"
                | "count"
                | "time"
                | "sample"
                | "inspect"
                | "watch"
                | "track"
                | "tally"
        ) {
            ExperimentIdea::Comparison
        } else if matches!(verb, "ask" | "invite" | "request")
            && part[idx + 1..]
                .iter()
                .any(|w| matches!(w.0.as_str(), "to" | "for"))
        {
            ExperimentIdea::Response
        } else {
            return None;
        };
        if part.len() < idx + 3 {
            return None;
        }
        Some((kind, part[idx].1, part.last()?.2))
    };
    let (Some(first), Some(second)) = (procedure(&spans[..split]), procedure(&spans[split + 1..]))
    else {
        return vec![];
    };
    let subject = if spans[..split]
        .iter()
        .take_while(|w| w.1 < first.1)
        .any(|w| w.0 == "i")
    {
        "I"
    } else {
        "we"
    };
    let mut choices = Vec::new();
    for (kind, begin, end) in [first, second] {
        let act = &draft[begin..end];
        let mut wording = format!("Could {subject} {act}?");
        if kind == ExperimentIdea::Response && ExperimentIdea::literal(&wording) != Some(kind) {
            // The parent sentence framed this as the alternative that recruits
            // participants. Keep their exact requested act and its recipient.
            wording = format!("Could {subject} {act} for a voluntary response experiment?");
        }
        if !could_propose(&wording) {
            wording = format!("Could {subject} {act} as an experiment?");
        }
        let text = kind.reading(&wording);
        let valid = preview_dialogue(engine, speaker, &text).is_some_and(|receipt| {
            creator_effects(&receipt).any(|e| {
                e.gameplay
                    .iter()
                    .any(|g| g.kind == CreatorGameplayKind::Proposed)
            })
        });
        if !valid {
            return vec![];
        }
        let mut chars = act.chars();
        let label = format!(
            "{}{}",
            chars.next().expect("nonempty act").to_uppercase(),
            chars.take(148).collect::<String>()
        );
        choices.push(CreatorActionCandidate { label, text });
    }
    choices
}

/// Resolve alternative acts only when the same engine would recognize both
/// readings separately. The composer retains the full source until selection.
pub(super) fn practical_methods(
    engine: &Engine,
    speaker: &str,
    draft: &str,
) -> Vec<CreatorActionCandidate> {
    let spans = word_spans(draft);
    let mut separators = spans.iter().filter(|w| w.0 == "or");
    let Some((_, start, end)) = separators.next() else {
        return vec![];
    };
    if separators.next().is_some() {
        return vec![];
    }
    let first = draft[..*start].trim_end().trim_end_matches(',').trim_end();
    let second = draft[*end..].trim();
    if first.is_empty() || second.is_empty() {
        return vec![];
    }
    let split_at = spans
        .iter()
        .find(|w| {
            !matches!(
                w.0.as_str(),
                "could"
                    | "can"
                    | "may"
                    | "would"
                    | "should"
                    | "i"
                    | "we"
                    | "please"
                    | "either"
                    | "let"
                    | "s"
            )
        })
        .map(|w| w.1)
        .unwrap_or(0);
    let prefix = &draft[..split_at];
    let second_word = second
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let right = if matches!(
        second_word.as_str(),
        "i" | "we" | "could" | "can" | "may" | "would" | "should" | "please"
    ) {
        second.to_owned()
    } else {
        format!("{prefix}{second}")
    };
    let left = format!(
        "{first}{}",
        if draft.trim_end().ends_with('?') {
            "?"
        } else {
            "."
        }
    );
    let choices = [left, right]
        .into_iter()
        .filter_map(|text| {
            let receipt = preview_dialogue(engine, speaker, &text)?;
            let practical = creator_effects(&receipt).any(|e| {
                e.gameplay.iter().any(|g| {
                    e.practical && (g.title == "Practical method proposed" || g.practical.is_some())
                        || e.comparison && g.kind == super::CreatorGameplayKind::Proposed
                        || g.accord
                            .as_ref()
                            .is_some_and(|a| a.kind == crate::engine::SocialAccordStage::Offered)
                })
            });
            if !practical {
                return None;
            }
            let label = text
                .trim_end_matches(['.', '?', '!'])
                .strip_prefix(prefix)
                .unwrap_or(&text)
                .trim();
            let mut chars = label.chars();
            let label = format!(
                "{}{}",
                chars.next()?.to_uppercase(),
                chars.take(145).collect::<String>()
            );
            Some(CreatorActionCandidate { label, text })
        })
        .collect::<Vec<_>>();
    if choices.len() == 2 && choices[0] != choices[1] {
        choices
    } else {
        vec![]
    }
}
