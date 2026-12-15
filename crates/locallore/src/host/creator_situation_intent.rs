//! Plausible readings of a free-form turn. Everything in this shortlist is a
//! preview at the current head. The reader chooses before it changes the world.
use super::{
    character_slot, creator_effects, preview_dialogue, words, CreatorActionCandidate,
    CreatorGameplayKind as Kind, Engine, SharedCharacterContext, SituationCandidate,
};
use crate::{engine::CreatorGoalStatus, story_authoring::CreatorKeeperRoleV1};

fn contains_phrase(source: &str, phrase: &str) -> bool {
    let needle: Vec<_> = words(phrase).collect();
    !needle.is_empty()
        && words(source)
            .collect::<Vec<_>>()
            .windows(needle.len())
            .any(|s| s == needle)
}

// Ground a paraphrased job in a known noun or a compound from shared evidence
// ("filter cartridges" lets "cartridges" refer back to "filters"). A model
// must not turn an unrelated gesture into the only authored job in the room.
fn refers_to_job(draft: &str, phrase: &str, character: &SharedCharacterContext) -> bool {
    let talk: Vec<_> = words(draft).filter(|w| super::voice_keyword(w)).collect();
    let nouns: Vec<_> = words(phrase)
        .skip_while(|w| w == "i")
        .skip(1)
        .filter(|w| {
            super::voice_keyword(w) && !matches!(w.as_str(), "four" | "five" | "eight" | "both")
        })
        .collect();
    let eq = |a: &str, b: &str| super::noun_key(a) == super::noun_key(b);
    if nouns.iter().any(|n| talk.iter().any(|w| eq(w, n))) {
        return true;
    }
    character
        .scene
        .iter()
        .chain(&character.shared_facts)
        .chain(character.witnessed_dialogue.iter().map(|line| &line.text))
        .any(|s| {
            words(s).collect::<Vec<_>>().windows(2).any(|pair| {
                nouns.iter().any(|n| pair.iter().any(|part| eq(part, n)))
                    && talk.iter().any(|w| pair.iter().any(|part| eq(part, w)))
            })
        })
}

fn proposed_operation<'a>(draft: &'a str) -> Option<(&'a str, &'a str)> {
    // Substitute only the operation. Keep the player's objects, destination,
    // conditions and question intact. The subsequent preview must be a proposal.
    let words: Vec<_> = draft.split_whitespace().collect();
    let actor = words
        .iter()
        .take(4)
        .position(|w| ["i", "we"].iter().any(|a| w.eq_ignore_ascii_case(a)))?;
    let verb = *words.get(actor + 1)?;
    if !verb.chars().all(char::is_alphabetic)
        || [
            "can", "could", "should", "would", "may", "might", "must", "never", "do", "did", "am",
            "will", "have", "was", "had", "want", "refuse", "prefer", "need", "wish", "only",
        ]
        .contains(&verb.to_lowercase().as_str())
    {
        return None;
    }
    let offset = verb.as_ptr() as usize - draft.as_ptr() as usize;
    Some((&draft[..offset], &draft[offset + verb.len()..]))
}

fn new_priority(draft: &str) -> Option<&str> {
    let draft = draft.trim().trim_end_matches(['.', '!']);
    let lower = draft.to_ascii_lowercase();
    let prefix = [
        "i would rather ",
        "i'd rather ",
        "i’d rather ",
        "i want to focus on ",
        "i want to work on ",
        "instead, i want to ",
        "let's focus on ",
        "let’s focus on ",
        "i'm switching to ",
        "i’m switching to ",
    ]
    .into_iter()
    .find(|prefix| lower.starts_with(prefix))?;
    let goal = draft.get(prefix.len()..)?.trim();
    (goal.chars().count() >= 3 && goal.chars().count() <= 110 && !goal.contains(['?', '.', '\n']))
        .then_some(goal)
}

/// A short answer can accept, turn down or simply discuss the offer on
/// the table. Preview both deeds on this exact branch. The player confirms
/// any interpretation before the engine can make the agreement binding.
pub(super) fn reply_to_offer(engine: &Engine, speaker: &str) -> Vec<SituationCandidate> {
    use crate::engine::SocialAccordStage as Stage;
    let Some(last) = engine
        .canonical_records()
        .iter()
        .rev()
        .find_map(|record| record.receipt())
    else {
        return vec![];
    };
    let offered = creator_effects(last)
        .flat_map(|fx| &fx.gameplay)
        .filter_map(|g| g.accord.as_ref())
        .any(|a| a.authority == speaker && matches!(a.kind, Stage::Offered | Stage::Returned));
    if !offered {
        return vec![];
    }
    [
        ("accept_offer", "I agree to those terms."),
        ("decline_offer", "I decline."),
    ]
    .into_iter()
    .filter_map(|(intent, text)| {
        let receipt = preview_dialogue(engine, speaker, text)?;
        let accord = creator_effects(&receipt)
            .flat_map(|fx| &fx.gameplay)
            .filter_map(|g| g.accord.as_ref())
            .find(|a| {
                a.authority == speaker
                    && matches!(
                        a.kind,
                        Stage::Settled | Stage::Withdrawn | Stage::Delegated | Stage::Passed
                    )
            })?;
        let verb = if intent == "accept_offer" {
            "Accept"
        } else {
            "Decline"
        };
        let subject = accord.guest.as_deref().unwrap_or(&accord.issue);
        Some(SituationCandidate {
            intent,
            candidate: CreatorActionCandidate {
                label: format!("{verb} the proposed terms for {subject}"),
                text: text.into(),
            },
        })
    })
    .collect()
}

pub(super) fn candidates(
    engine: &Engine,
    speaker: &str,
    draft: &str,
    character: &SharedCharacterContext,
) -> Vec<SituationCandidate> {
    let mut options = Vec::new();
    let mut add = |intent, label: String, text: String| {
        if label.chars().count() <= 160
            && text.len() <= 2048
            && !options
                .iter()
                .any(|c: &SituationCandidate| c.candidate.text == text)
        {
            options.push(SituationCandidate {
                intent,
                candidate: CreatorActionCandidate { label, text },
            });
        }
    };
    let goal = engine
        .state()
        .creator
        .as_ref()
        .and_then(|s| s.goal.as_ref())
        .filter(|g| g.status == CreatorGoalStatus::Active);
    let rules = engine
        .seed()
        .initial_world
        .as_ref()
        .and_then(|o| o.creator_rules.as_ref());
    let tokens: Vec<_> = words(draft).collect();
    let mentions_job = tokens.iter().any(|w| {
        matches!(
            w.as_str(),
            "job"
                | "task"
                | "work"
                | "role"
                | "assignment"
                | "goal"
                | "objective"
                | "responsibility"
                | "count"
                | "participate"
                | "quit"
                | "quitting"
                | "resign"
                | "resigning"
                | "withdraw"
                | "withdrawing"
                | "bowing"
                | "decline"
        )
    });
    let question = draft.contains('?');
    let shared_goal = goal.filter(|g| {
        engine
            .receipts()
            .iter()
            .rev()
            .flat_map(|r| r.events())
            .any(|e| {
                e.sequence() == g.source
                    && e.witnesses().contains(speaker)
                    && e.witnesses().contains(&engine.seed().player)
            })
    });
    if !question {
        if let Some(next) = new_priority(draft)
            .filter(|_| goal.is_none_or(|g| !super::wayfinding::retires_tactic(&g.title, draft)))
        {
            let text = format!("Change my goal to {next}.");
            if preview_dialogue(engine, speaker, &text).is_some_and(|r| {
                creator_effects(&r)
                    .any(|fx| fx.gameplay.iter().any(|g| g.kind == Kind::GoalStarted))
            }) {
                add("new_goal", format!("Set my goal to {next}"), text);
            }
        }
        if goal.is_some()
            && mentions_job
            && preview_dialogue(engine, speaker, "I drop my goal.").is_some_and(|r| {
                creator_effects(&r)
                    .any(|fx| fx.gameplay.iter().any(|g| g.kind == Kind::GoalAbandoned))
            })
        {
            add(
                "decline",
                shared_goal.map_or_else(
                    || "Leave my current goal".into(),
                    |g| format!("Leave my goal to {}", g.title),
                ),
                "I drop my goal.".into(),
            );
        }
        if let Some(rules) = rules.filter(|_| !super::protected_speech(draft, &tokens)) {
            let role = character_slot(engine, speaker)
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| CreatorKeeperRoleV1::ALL.get(i).copied());
            for change in rules.stats.iter().flat_map(|s| &s.changes) {
                let Some(action) = &change.action else {
                    continue;
                };
                if action.speaker.is_some_and(|who| Some(who) != role) {
                    continue;
                }
                let phrase = change.phrase.trim().trim_end_matches(['.', '!']);
                // No secret author triggers. Only suggest work that the player
                // and speaker already discussed or that the draft itself names.
                let known = shared_goal.is_some_and(|g| contains_phrase(&g.title, phrase))
                    || character
                        .witnessed_dialogue
                        .iter()
                        .any(|line| contains_phrase(&line.text, phrase))
                    || contains_phrase(draft, phrase);
                if !known || !refers_to_job(draft, phrase, character) {
                    continue;
                }
                let text = if phrase.to_ascii_lowercase().starts_with("i ") {
                    format!("{phrase}.")
                } else {
                    format!("I {phrase}.")
                };
                if preview_dialogue(engine, speaker, &text).is_some_and(|r| {
                    creator_effects(&r).any(|fx| fx.checked_action.as_ref() == Some(&change.id))
                }) {
                    add("act", text.clone(), text);
                }
            }
        }
    }
    if let (Some(rules), Some((before, after))) = (rules, proposed_operation(draft)) {
        for tool in &rules.practical_objects {
            if !contains_phrase(draft, &tool.name) {
                continue;
            }
            for capability in &tool.affordances {
                let text = format!("{before}{capability}{after}");
                if text.eq_ignore_ascii_case(draft) {
                    continue;
                }
                if preview_dialogue(engine, speaker, &text).is_some_and(|r| {
                    creator_effects(&r).any(|fx| {
                        fx.gameplay
                            .iter()
                            .any(|g| g.title == "Practical method proposed")
                    })
                }) {
                    add(
                        "proposal",
                        format!("Propose using the {} to {capability}", tool.name),
                        text,
                    );
                }
            }
        }
    }
    options.truncate(8);
    options
}

/// When the literal request still has no method, let the director distinguish
/// among this local keeper's actual operations. Each candidate is an offer,
/// never a loan or a completed experiment.
pub(super) fn trial_readings(
    engine: &Engine,
    speaker: &str,
    draft: &str,
    input: &[String],
    direct: Option<&crate::contracts::Receipt>,
) -> Option<Vec<SituationCandidate>> {
    let unresolved = creator_effects(direct?)
        .flat_map(|fx| &fx.gameplay)
        .any(|g| {
            matches!(
                g.title.as_str(),
                "Available uses" | "Operation unverified" | "Choose a use"
            )
        });
    if !unresolved
        || draft.len() > 1000
        || input.iter().any(|w| {
            matches!(
                w.as_str(),
                "never" | "not" | "refuse" | "won" | "don" | "borrow" | "lend"
            )
        })
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "who" | "whose" | "where" | "why" | "what" | "how" | "which"
            )
        })
    {
        return None;
    }
    let rules = engine
        .seed()
        .initial_world
        .as_ref()?
        .creator_rules
        .as_ref()?;
    let mut options = Vec::new();
    // The category is an index into this turn's validated choices only.
    const READINGS: [&str; 4] = ["first_use", "second_use", "third_use", "fourth_use"];
    for tool in &rules.practical_objects {
        let name = words(&tool.name).collect::<Vec<_>>();
        if !contains_phrase(draft, &tool.name) && !name.last().is_some_and(|n| input.contains(n)) {
            continue;
        }
        for capability in &tool.affordances {
            let Some(intent) = READINGS.get(options.len()) else {
                return Some(options);
            };
            let text = format!(
                "Could we use the {} to {}? My proposed setup: {draft}",
                tool.name, capability
            );
            let label = format!("Discuss using {} to {}", tool.name, capability);
            if text.len() > 2048 || label.chars().count() > 160 {
                continue;
            }
            if preview_dialogue(engine, speaker, &text).is_some_and(|r| {
                creator_effects(&r).any(|fx| {
                    fx.gameplay.iter().any(|g| {
                        matches!(
                            g.title.as_str(),
                            "Supervised trial offered" | "Trial agreed"
                        )
                    })
                })
            }) {
                options.push(SituationCandidate {
                    intent,
                    candidate: CreatorActionCandidate { label, text },
                });
            }
        }
    }
    (!options.is_empty()).then_some(options)
}

/// Offer a reading of an unfamiliar change to a witnessed setup. The model
/// chooses among discussion-only previews; the original words and the option
/// to say them as written stay available until the player confirms.
pub(super) fn comparison_readings(
    engine: &Engine,
    speaker: &str,
    draft: &str,
    input: &[String],
    direct: Option<&crate::contracts::Receipt>,
) -> Option<Vec<SituationCandidate>> {
    let preview = direct?;
    if draft.len() > 850
        || input.iter().any(|w| {
            matches!(
                w.as_str(),
                "borrow"
                    | "lend"
                    | "give"
                    | "promise"
                    | "refuse"
                    | "never"
                    | "not"
                    | "stop"
                    | "cancel"
            )
        })
        || !input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "could"
                    | "shall"
                    | "would"
                    | "might"
                    | "can"
                    | "suppose"
                    | "let"
                    | "try"
                    | "i"
                    | "we"
            ) || contains_phrase(draft, "what if")
        })
    {
        return None;
    }
    if creator_effects(preview).any(|fx| {
        fx.gameplay_version.is_none_or(|v| v < 120)
            || fx.checked_action.is_some()
            || !fx.notes.is_empty()
            || !fx.stats.is_empty()
            || fx.gameplay.iter().any(|g| {
                !matches!(g.kind, Kind::Lead | Kind::Setback)
                    || g.conduct.is_some()
                    || g.trust.is_some()
                    || g.title == "Comparison pending"
            })
    }) {
        return None;
    }
    let tool = engine
        .receipts()
        .iter()
        .rev()
        .flat_map(|r| r.events().iter().rev())
        .filter(|e| {
            e.witnesses().contains(speaker) && e.witnesses().contains(&engine.seed().player)
        })
        .find_map(|e| match e.outcome() {
            crate::contracts::Effect::CreatorDialogue(fx) => fx
                .gameplay
                .iter()
                .rev()
                .find_map(|g| g.practical.as_ref().map(|p| p.tool.as_str())),
            _ => None,
        })?;
    let tool_words: Vec<_> = words(tool).collect();
    let mentions_tool =
        contains_phrase(draft, tool) || tool_words.last().is_some_and(|w| input.contains(w));
    // A bare pronoun refers to the tool only within the immediate trial. A
    // later scene needs an explicit noun and a successful local preview.
    let recent_tool = engine.receipts().last().is_some_and(|r| r.events().iter()
        .any(|e| e.witnesses().contains(speaker) && matches!(e.outcome(),
            crate::contracts::Effect::CreatorDialogue(fx) if fx.practical && fx.gameplay.iter().any(|g|
                contains_phrase(&g.detail, tool)))));
    if !(mentions_tool || recent_tool && input.iter().any(|w| w == "it")) {
        return None;
    }
    let adjustments = [
        ("adjust_angle", "rotate", "at another angle"),
        ("adjust_height", "shift", "to a different height"),
        ("adjust_distance", "move", "a different distance"),
        ("adjust_side", "try", "from the other side"),
    ];
    let mut choices = Vec::new();
    for (intent, verb, axis) in adjustments {
        let text = format!("Could we {verb} the {tool} {axis} and compare it with the first setup? My proposed method: {draft}");
        let valid = preview_dialogue(engine, speaker, &text).is_some_and(|r| {
            creator_effects(&r).any(|fx| {
                fx.gameplay.len() == 1
                    && fx.gameplay[0].kind == Kind::Agreed
                    && fx.gameplay[0].title == "Comparison agreed"
            })
        });
        if valid {
            choices.push(SituationCandidate {
                intent,
                candidate: CreatorActionCandidate {
                    label: format!("Try the {tool} {axis} and compare"),
                    text,
                },
            });
        }
    }
    (!choices.is_empty()).then_some(choices)
}
