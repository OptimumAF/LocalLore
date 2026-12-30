#[path = "creator_proposed_evidence.rs"]
mod proposed;

use super::{noun_key, voice_keyword, voice_relevance, words, CreatorVoiceContext};

#[derive(Clone, Copy, PartialEq)]
enum Question {
    Method,
    Evidence,
    Description,
    ConstrainedObservation,
    UntriedMethod,
    FieldMethod,
    OpenMethod,
}

/// Material that both participants can use for this question. Previous speech
/// resolves references, but does not turn a player's suggestion into evidence.
pub struct SourceQuestion<'a> {
    kind: Question,
    speaker: &'a str,
    question: &'a str,
    subject: Vec<String>,
    sources: Vec<&'a str>,
    physical_detail: Option<(&'a str, &'static str)>,
    personal_condition: Option<String>,
    attribution: bool,
}

fn method_word(word: &str) -> bool {
    matches!(
        word,
        "ask"
            | "check"
            | "confirm"
            | "compare"
            | "contact"
            | "inspect"
            | "listen"
            | "measure"
            | "measures"
            | "observe"
            | "obtain"
            | "record"
            | "request"
            | "show"
            | "test"
            | "verify"
            | "watch"
            | "weigh"
    )
}

/// Retrieve an observation from facts the participants share. A name in the
/// question may describe the subject indirectly ("blue" -> "glaze tile").
pub(super) fn asks_personal_preference(draft: &str) -> bool {
    let t = draft.to_lowercase();
    t.contains("would you rather")
        || t.contains("do you prefer")
        || ["where", "which"].iter().any(|word| t.contains(word))
            && ["would you", "do you want", "would feel", "would suit you"]
                .iter()
                .any(|s| t.contains(s))
}

/// Ground a question about a possible cost in an eligible authored exchange.
/// Match both the proposed use and the affected party for a conditional
/// question. Never use an action's unpublished consequence or an ending.
pub(super) fn declared_cost(query: &[String], facts: &[&str]) -> Option<Vec<String>> {
    let has = |word: &str| query.iter().any(|w| w == word);
    let asks_price = has("cost")
        || has("spend")
        || has("sacrifice")
        || has("many") && has("how") && (has("happens") || has("take") || has("need"));
    if !(has("would") || has("if") || has("will")) {
        return None;
    }

    let if_at = query.iter().position(|word| word == "if");
    let consequence_question = if_at.is_some_and(|at| {
        query
            .first()
            .is_some_and(|word| matches!(word.as_str(), "will" | "would"))
            && query[..at].iter().any(|word| {
                matches!(
                    word.as_str(),
                    "have" | "get" | "lose" | "keep" | "remain" | "be"
                )
            })
    });
    if !asks_price && !consequence_question {
        return None;
    }
    let anchors = |terms: &[String]| -> Vec<String> {
        terms
            .iter()
            .filter(|word| {
                voice_keyword(word)
                    && !matches!(
                        word.as_str(),
                        "actually"
                            | "cost"
                            | "costs"
                            | "take"
                            | "takes"
                            | "will"
                            | "many"
                            | "happens"
                            | "spend"
                            | "sacrifice"
                            | "goes"
                            | "going"
                            | "lose"
                            | "keep"
                            | "remain"
                            | "using"
                            | "move"
                            | "moves"
                            | "moving"
                            | "send"
                            | "bring"
                            | "mean"
                    )
            })
            .cloned()
            .collect()
    };
    let affected = anchors(&query[..if_at.unwrap_or(query.len())]);
    let proposed = if_at.map(|at| anchors(&query[at + 1..]));
    if !asks_price && (affected.is_empty() || proposed.as_ref().is_none_or(|part| part.len() < 2)) {
        return None;
    }
    let matches_terms = |wanted: &[String], observed: &[String]| {
        wanted
            .iter()
            .map(|word| noun_key(word))
            .filter(|wanted| observed.iter().any(|word| noun_key(word) == *wanted))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    };
    let exchanges = facts
        .iter()
        .flat_map(|fact| fact.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|fact| fact.ends_with('.') && fact.chars().count() <= 230);
    let mut matches = Vec::new();
    for fact in exchanges {
        let terms: Vec<_> = words(fact).collect();
        let Some(boundary) = terms.iter().position(|word| {
            matches!(
                word.as_str(),
                "costs"
                    | "cost"
                    | "requires"
                    | "consumes"
                    | "spends"
                    | "takes"
                    | "leaves"
                    | "leaving"
                    | "forgoes"
                    | "sacrifices"
            )
        }) else {
            continue;
        };
        let score = if let Some(proposed) = &proposed {
            let changed = matches_terms(&affected, &terms[boundary + 1..]);
            let overlap = matches_terms(proposed, &terms[..boundary]);
            if changed == 0 || overlap < 2 {
                continue;
            }
            changed + overlap
        } else {
            voice_relevance(&affected, fact)
        };
        if score > 0 {
            matches.push((score, fact));
        }
    }
    let Some(best) = matches.iter().map(|(score, _)| *score).max() else {
        return Some(Vec::new());
    };
    let unique: std::collections::BTreeSet<_> = matches
        .into_iter()
        .filter(|(score, _)| *score == best)
        .map(|(_, fact)| fact)
        .collect();
    Some(unique.into_iter().take(3).map(str::to_owned).collect())
}

/// A request for the limits of a position differs from asking what to do there.
/// Keep only shared sentences about the subject or an explicit observation boundary.
pub(super) fn situated_account(query: &[String], facts: &[&str]) -> Option<Vec<(String, bool)>> {
    let text = query.join(" ");
    let (_, tail) = text.split_once(" about ")?;
    let (subject, position) = tail.split_once(" from ")?;
    if ![
        "here",
        "this spot",
        "this position",
        "where we stand",
        "where we re standing",
        "where we are",
        "where you stand",
        "where you re standing",
    ]
    .contains(&position)
    {
        return None;
    }
    let request = text.split_once(" about ")?.0.rsplit("what ").next()?;
    let verbs: Vec<_> = request
        .split_whitespace()
        .filter(|w| {
            !matches!(
                *w,
                "honestly"
                    | "actually"
                    | "really"
                    | "already"
                    | "personally"
                    | "still"
                    | "confidently"
            )
        })
        .collect();
    if !matches!(
        verbs.as_slice(),
        [
            "can" | "could",
            "we" | "you",
            "say" | "tell" | "establish" | "verify" | "know" | "confirm"
        ] | ["do", "we" | "you", "know"]
    ) {
        return None;
    }
    let topics: Vec<_> = subject
        .split_whitespace()
        .filter(|w| voice_keyword(w))
        .map(noun_key)
        .collect();
    if topics.is_empty() {
        return None;
    }
    let mut choices: Vec<_> = facts
        .iter()
        .flat_map(|f| f.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|s| s.ends_with('.') && s.chars().count() <= 175)
        .filter_map(|s| {
            let lower = s.to_lowercase();
            let limit = [
                "cannot see",
                "can't see",
                "cannot hear",
                "can't hear",
                "out of sight",
                "out of earshot",
                "blocks the view",
                "not visible",
            ]
            .iter()
            .any(|boundary| lower.contains(boundary));
            (limit || words(s).any(|w| topics.contains(&noun_key(&w))))
                .then_some((s.to_owned(), limit))
        })
        .collect();
    choices.sort_by_cached_key(|(line, _)| std::cmp::Reverse(voice_relevance(query, line)));
    choices.dedup();
    Some(choices.into_iter().take(6).collect())
}

fn perception_target(query: &[String]) -> Option<&[String]> {
    let start = query.iter().position(|word| {
        matches!(
            word.as_str(),
            "what" | "which" | "see" | "hear" | "visible" | "make"
        )
    })?;
    let clause = &query[start..];
    let qualifier = clause
        .iter()
        .position(|word| matches!(word.as_str(), "of" | "on"))?;
    let target = &clause[qualifier + 1..];
    let end = target
        .iter()
        .position(|word| {
            matches!(
                word.as_str(),
                "from"
                    | "at"
                    | "in"
                    | "before"
                    | "while"
                    | "can"
                    | "could"
                    | "is"
                    | "are"
                    | "do"
                    | "does"
                    | "would"
                    | "you"
                    | "we"
            )
        })
        .unwrap_or(target.len());
    Some(&target[..end])
}

fn perception_object(query: &[String]) -> Option<&str> {
    perception_target(query)?
        .iter()
        .rfind(|word| voice_keyword(word))
        .map(|word| noun_key(word))
}

// A row and its seats name the same area. Match a group of seats or a
// row, rather than treating a single seat as evidence about the whole row.
fn seating_area(terms: &[String]) -> Option<&'static str> {
    terms.windows(2).find_map(|pair| {
        if !matches!(pair[1].as_str(), "row" | "seats") {
            return None;
        }
        match pair[0].as_str() {
            "back" | "rear" | "last" => Some("rear"),
            "front" | "first" => Some("front"),
            _ => None,
        }
    })
}

fn marking_question(query: &[String]) -> Option<(&str, Option<&'static str>)> {
    let verb = query.iter().position(|word| {
        matches!(
            word.as_str(),
            "drawn"
                | "drawing"
                | "doodle"
                | "written"
                | "inked"
                | "printed"
                | "stamped"
                | "markings"
                | "inscription"
        )
    })?;
    let on = query[verb + 1..].iter().position(|word| word == "on")? + verb + 1;
    let trailing = &query[on + 1..];
    let side = trailing
        .iter()
        .take(3)
        .find_map(|word| match word.as_str() {
            "back" | "reverse" | "underside" => Some("back"),
            "front" => Some("front"),
            _ => None,
        });
    let object_words = if side.is_some() {
        &trailing[trailing.iter().position(|word| word == "of")? + 1..]
    } else {
        trailing
    };
    let object = object_words
        .iter()
        .take_while(|word| !matches!(word.as_str(), "from" | "at" | "here" | "now" | "or"))
        .filter(|word| voice_keyword(word))
        .last()?;
    Some((noun_key(object), side))
}

pub(super) fn object_perception_evidence(
    query: &[String],
    facts: &[&str],
    scene: Option<&str>,
) -> (Vec<String>, bool) {
    let marking = marking_question(query);
    let names_observation = query
        .iter()
        .any(|word| matches!(word.as_str(), "see" | "hear" | "visible" | "spot"))
        || query.windows(2).any(|words| words == ["make", "out"]);
    let Some(object) = marking
        .map(|(object, _)| object)
        .or_else(|| perception_object(query).filter(|_| names_observation))
    else {
        return (Vec::new(), false);
    };
    let asks_for_part = query.windows(2).any(|pair| {
        matches!(pair[0].as_str(), "which" | "what")
            && matches!(
                pair[1].as_str(),
                "part" | "side" | "edge" | "face" | "end" | "surface" | "section"
            )
    });
    let mut details = Vec::new();
    for source in facts.iter().copied().chain(scene) {
        let mut named_before = false;
        for sentence in source.split_inclusive(['.', '!', '?']).map(str::trim) {
            let names_object = words(sentence).any(|word| noun_key(&word) == object);
            let lower = sentence.to_lowercase();
            let describes_part = named_before
                && [
                    "on the back ",
                    "on the front ",
                    "on the reverse ",
                    "on its ",
                    "inside it ",
                    "its ",
                    "underneath it ",
                ]
                .iter()
                .any(|start| lower.starts_with(start));
            named_before = names_object;
            let has_part = describes_part
                || names_object
                    && words(sentence).any(|word| {
                        matches!(
                            word.as_str(),
                            "back"
                                | "front"
                                | "edge"
                                | "end"
                                | "face"
                                | "stamped"
                                | "drawn"
                                | "marked"
                                | "surface"
                        )
                    });
            let relevant_mark = marking.is_none_or(|(_, side)| {
                let terms: Vec<_> = words(sentence).collect();
                terms.iter().any(|word| {
                    matches!(
                        word.as_str(),
                        "drawn"
                            | "drawing"
                            | "drew"
                            | "doodle"
                            | "written"
                            | "writes"
                            | "inked"
                            | "printed"
                            | "stamped"
                            | "marked"
                            | "markings"
                            | "inscription"
                            | "blank"
                            | "inscribed"
                    )
                }) && side.is_none_or(|part| {
                    terms.iter().any(|word| {
                        word == part
                            || part == "back" && matches!(word.as_str(), "reverse" | "underside")
                    })
                })
            });
            if (names_object || describes_part)
                && relevant_mark
                && (!asks_for_part || has_part)
                && sentence.ends_with('.')
                && sentence.len() <= 210
                && !sentence.contains(['“', '”', '"'])
                && !details.iter().any(|(_, prior)| prior == sentence)
            {
                details.push((describes_part, sentence.to_owned()));
            }
        }
    }
    details.sort_by_key(|(specific_part, _)| !specific_part);
    (
        details
            .into_iter()
            .take(4)
            .map(|(_, sentence)| sentence)
            .collect(),
        marking.is_some(),
    )
}

/// An already described contrast is evidence about a prop, not a request
/// to operate it. The caller supplies only facts shared with the audience.
pub(super) fn surface_comparison(
    draft: &str,
    speaker: &str,
    facts: &[&str],
    opening: Option<&str>,
) -> Option<Vec<String>> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['.', '?', '!', ';', '\n', '"', '“', '”']) {
        return None;
    }
    let question = question
        .split_once(',')
        .filter(|(name, _)| {
            name.trim().eq_ignore_ascii_case(speaker)
                || speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
        })
        .map_or(question, |(_, body)| body);
    let terms: Vec<_> = words(question).collect();
    let asks_contrast =
        |word: &str| matches!(word, "difference" | "different" | "differ" | "differs");
    let part_kind = |word: &str| match word {
        "side" | "sides" | "face" | "faces" | "surface" | "surfaces" => Some("surface"),
        "end" | "ends" => Some("end"),
        _ => None,
    };
    let (index, part) = terms.windows(2).enumerate().find_map(|(i, pair)| {
        (pair[1] == "of")
            .then(|| part_kind(&pair[0]))
            .flatten()
            .map(|part| (i, part))
    })?;
    if !terms
        .first()
        .is_some_and(|word| matches!(word.as_str(), "what" | "how"))
        || !terms.iter().any(|word| asks_contrast(word))
        || terms
            .iter()
            .any(|word| matches!(word.as_str(), "if" | "after" | "once"))
        || terms[..index].iter().any(|word| {
            matches!(
                word.as_str(),
                "i" | "we" | "you" | "try" | "test" | "check" | "would"
            )
        })
    {
        return None;
    }
    let object: Vec<_> = terms[index + 2..]
        .iter()
        .skip_while(|word| matches!(word.as_str(), "a" | "an" | "the" | "this" | "that"))
        .take_while(|word| !asks_contrast(word))
        .map(|word| noun_key(word))
        .collect();
    if object.is_empty() || object.len() > 5 {
        return None;
    }
    let contrasts = facts
        .iter()
        .copied()
        .chain(opening)
        .flat_map(|source| {
            source
                .split(['"', '“', '”'])
                .step_by(2)
                .flat_map(|part| part.split_inclusive(['.', '!', '?']))
        })
        .map(str::trim)
        .filter(|line| line.ends_with('.') && line.len() <= 210)
        .filter(|line| {
            let tokens: Vec<_> = words(line).collect();
            let Some(predicate) = tokens
                .iter()
                .position(|word| matches!(word.as_str(), "is" | "has" | "feels" | "reads"))
            else {
                return false;
            };
            let subject: Vec<_> = tokens[..predicate]
                .iter()
                .map(|word| noun_key(word))
                .collect();
            let description = &tokens[predicate + 1..];
            subject.ends_with(&object)
                && description
                    .windows(2)
                    .any(|pair| pair[0] == "one" && part_kind(&pair[1]) == Some(part))
                && description.iter().any(|word| word == "other")
                && description
                    .iter()
                    .any(|word| matches!(word.as_str(), "and" | "but" | "while"))
        })
        .collect::<std::collections::BTreeSet<_>>();
    Some(contrasts.into_iter().take(2).map(str::to_owned).collect())
}

pub(super) fn opposing_effect(
    draft: &str,
    facts: &[&str],
    opening: Option<&str>,
) -> Option<(String, &'static str, String)> {
    let lower = draft.trim().strip_suffix('?')?.to_lowercase();
    if lower.contains(['.', '?', '!', ';', '\n', '"', '“', '”'])
        || !(lower.contains("tell which")
            || lower.contains("distinguish")
            || lower.contains("tell them apart")
            || lower.contains("tell one from the other"))
    {
        return None;
    }
    let terms: Vec<_> = words(&lower).collect();
    let mut answers = facts
        .iter()
        .copied()
        .chain(opening)
        .flat_map(|source| {
            source
                .split(['"', '“', '”'])
                .step_by(2)
                .flat_map(|part| part.split_inclusive(['.', '!', '?']))
        })
        .map(str::trim)
        .filter(|fact| fact.len() <= 180)
        .filter_map(|fact| {
            let clause = fact.strip_suffix(" in opposite directions.")?;
            let (subject, action, target) = [
                (" pull ", "pulls"),
                (" push ", "pushes"),
                (" move ", "moves"),
                (" turn ", "turns"),
                (" tilt ", "tilts"),
                (" roll ", "rolls"),
            ]
            .into_iter()
            .find_map(|(verb, singular)| {
                clause
                    .split_once(verb)
                    .map(|(subject, target)| (subject, singular, target))
            })?;
            let noun = words(subject).last()?;
            let root = noun_key(&noun);
            if root.len() < 3
                || !terms.iter().any(|term| noun_key(term) == root)
                || target.split_whitespace().count() > 6
                || target.contains([',', ':', ';'])
            {
                return None;
            }
            let target = target
                .strip_prefix("a ")
                .or_else(|| target.strip_prefix("an "))
                .map_or_else(|| target.to_owned(), |noun| format!("the {noun}"));
            Some((fact.to_owned(), action, target))
        });
    let answer = answers.next()?;
    // Select only when the named object picks out one shared contrast.
    answers.all(|other| other == answer).then_some(answer)
}

pub(super) fn perception_limits(query: &[String], facts: &[&str]) -> Vec<String> {
    let seeing = query.iter().any(|w| {
        matches!(
            w.as_str(),
            "see" | "seen" | "visible" | "spot" | "sight" | "view" | "viewpoint"
        )
    }) || query.windows(2).any(|p| p[0] == "make" && p[1] == "out");
    let hearing = query
        .iter()
        .any(|w| matches!(w.as_str(), "hear" | "heard" | "audible" | "earshot"));
    if !seeing && !hearing {
        return Vec::new();
    }
    let object = perception_object(query);
    let area = seeing
        .then(|| seating_area(perception_target(query)?))
        .flatten();
    let mut lines: Vec<_> = facts
        .iter()
        .flat_map(|s| s.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|s| {
            s.len() <= 230 && s.ends_with('.') && {
                let s = s.to_lowercase();
                [
                    "cannot see",
                    "can't see",
                    "cannot hear",
                    "can't hear",
                    "out of sight",
                    "blocks the view",
                    "obstructs the view",
                    "not visible",
                    "cannot make out",
                    "can't make out",
                    "not in sight",
                    "blocks sight",
                    "out of earshot",
                    "could not see",
                    "couldn't see",
                    "could not hear",
                ]
                .iter()
                .any(|limit| s.contains(limit))
            }
        })
        .collect();
    lines.sort_by_cached_key(|line| std::cmp::Reverse(voice_relevance(query, line)));
    lines
        .into_iter()
        .filter(|line| {
            let lower = line.to_lowercase();
            let auditory = [" hear", "earshot", "audible"]
                .iter()
                .any(|w| lower.contains(w));
            // The words after the negative sight verb name what is hidden.
            // A row mentioned as the origin is not the object of that restriction.
            let same_area = area.is_some_and(|area| {
                [
                    "cannot see ",
                    "can't see ",
                    "cannot make out ",
                    "can't make out ",
                ]
                .iter()
                .any(|verb| {
                    lower.split_once(verb).is_some_and(|(_, target)| {
                        seating_area(&words(target).collect::<Vec<_>>()) == Some(area)
                    })
                })
            });
            ((seeing && !auditory) || (hearing && auditory))
                && (same_area
                    || object
                        .is_none_or(|object| words(line).any(|word| noun_key(&word) == object)))
                && (same_area
                    || voice_relevance(query, line) > 0
                    || query.iter().any(|w| {
                        matches!(
                            w.as_str(),
                            "from" | "position" | "personally" | "actually" | "viewpoint"
                        )
                    }))
        })
        .take(4)
        .map(str::to_owned)
        .collect()
}

// For “what can this record tell us?”, match the subject of the question to
// the subject of an authored observation. Keep its exclusions with its claims.
fn named_record_evidence<'a>(query: &[String], facts: &[&'a str]) -> Option<&'a str> {
    let modal = query
        .iter()
        .position(|w| matches!(w.as_str(), "can" | "could" | "do" | "does"))?;
    let tail = &query[modal + 1..];
    let predicate = tail.iter().position(|w| {
        matches!(
            w.as_str(),
            "tell"
                | "show"
                | "say"
                | "list"
                | "record"
                | "establish"
                | "reveal"
                | "indicate"
                | "measure"
                | "prove"
        )
    })?;
    let subject = &tail[..predicate];
    // Asking someone to tell or show us something is a different speech act.
    if subject.is_empty()
        || subject
            .iter()
            .any(|w| matches!(w.as_str(), "i" | "you" | "we" | "he" | "she" | "they"))
    {
        return None;
    }
    let mut matches = facts
        .iter()
        .flat_map(|fact| fact.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|sentence| sentence.ends_with('.') && sentence.chars().count() <= 235)
        .filter(|sentence| {
            let terms: Vec<_> = words(sentence).collect();
            let Some(verb) = terms.iter().position(|w| {
                matches!(
                    w.as_str(),
                    "shows"
                        | "lists"
                        | "records"
                        | "reveals"
                        | "indicates"
                        | "measures"
                        | "displays"
                        | "tracks"
                )
            }) else {
                return false;
            };
            let Some(head) = terms[..verb].last() else {
                return false;
            };
            subject.iter().any(|w| noun_key(w) == noun_key(head))
                && terms[verb + 1..]
                    .iter()
                    .any(|w| matches!(w.as_str(), "not" | "only" | "cannot" | "except"))
        });
    let first = matches.next()?;
    matches.all(|line| line == first).then_some(first)
}

pub(super) fn observation_under_constraint<'a>(
    query: &[String],
    facts: &[&'a str],
) -> Option<&'a str> {
    let Some(boundary) = query
        .iter()
        .position(|w| matches!(w.as_str(), "without" | "before" | "while"))
    else {
        return named_record_evidence(query, facts);
    };
    if !query[..boundary].iter().any(|w| {
        matches!(
            w.as_str(),
            "learn"
                | "tell"
                | "know"
                | "find"
                | "discover"
                | "see"
                | "check"
                | "show"
                | "read"
                | "prove"
                | "establish"
                | "observe"
        )
    }) {
        return None;
    }
    let useful = |w: &str| {
        voice_keyword(w)
            && !matches!(
                w,
                "learn"
                    | "discover"
                    | "before"
                    | "without"
                    | "while"
                    | "possible"
                    | "using"
                    | "touching"
                    | "putting"
                    | "whether"
                    | "anything"
                    | "find"
                    | "show"
                    | "observe"
                    | "check"
                    | "read"
                    | "prove"
                    | "establish"
            )
    };
    let subject: Vec<_> = query[..boundary]
        .iter()
        .filter(|w| useful(w))
        .cloned()
        .collect();
    if subject.is_empty() {
        return None;
    }
    let sentences: Vec<_> = facts
        .iter()
        .flat_map(|f| f.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|s| s.ends_with('.') && s.chars().count() <= 235)
        .collect();
    let anchors: Vec<_> = sentences
        .iter()
        .filter(|s| voice_relevance(&subject, s) > 0)
        .flat_map(|s| words(s))
        .filter(|w| useful(w))
        .collect();
    let mut best = None;
    for s in sentences {
        let ws: Vec<_> = words(s).collect();
        let Some(verb) = ws.iter().position(|w| {
            matches!(
                w.as_str(),
                "shows"
                    | "reveals"
                    | "records"
                    | "carries"
                    | "lists"
                    | "indicates"
                    | "tracks"
                    | "displays"
                    | "measures"
                    | "reads"
                    | "marks"
            )
        }) else {
            continue;
        };
        if ws[..verb].iter().filter(|w| useful(w)).any(|w| {
            query[boundary + 1..]
                .iter()
                .any(|avoid| noun_key(avoid) == noun_key(w))
        }) {
            continue;
        }
        let direct = voice_relevance(&subject, s);
        let related = voice_relevance(&anchors, s);
        if direct == 0 && related == 0 {
            continue;
        }
        let bounded = ws.iter().any(|w| {
            matches!(
                w.as_str(),
                "cannot" | "only" | "except" | "until" | "but" | "not"
            )
        });
        let rank = (bounded, direct, related);
        if best.is_none_or(|(prior, _)| rank > prior) {
            best = Some((rank, s));
        }
    }
    best.map(|(_, s)| s)
}

// A model may soften "shows ... but cannot show ..." into "can show ...
// but not ...". Keep the actor, predicate, both objects and their order.
fn same_observation(source: &str, reply: &str) -> bool {
    let original: Vec<_> = words(source).collect();
    let spoken: Vec<_> = words(reply).collect();
    if original == spoken {
        return true;
    }
    let Some(boundary) = original.iter().position(|w| w == "but") else {
        return false;
    };
    let [cannot, operation, beyond @ ..] = &original[boundary + 1..] else {
        return false;
    };
    if cannot != "cannot" || beyond.is_empty() {
        return false;
    }
    let Some(verb) = original[..boundary]
        .iter()
        .position(|w| w.strip_suffix('s') == Some(operation.as_str()))
    else {
        return false;
    };
    let mut positive = original[..verb].to_vec();
    positive.extend(["can".to_owned(), operation.clone()]);
    positive.extend_from_slice(&original[verb + 1..boundary]);
    let Some(split) = spoken.iter().position(|w| w == "but") else {
        return false;
    };
    let limit = &spoken[split + 1..];
    (spoken[..split] == original[..boundary] || spoken[..split] == positive)
        && (limit == &original[boundary + 1..]
            || matches!(limit,[not,rest @ ..] if not=="not" && rest==beyond))
}

fn evidence_question(query: &[String]) -> bool {
    query.iter().any(|word| {
        matches!(
            word.as_str(),
            "convince" | "convinces" | "persuade" | "evidence" | "proof" | "prove" | "establish"
        )
    }) || query.windows(3).any(|w| w == ["change", "your", "mind"])
}

fn descriptive_question(line: &str) -> bool {
    [
        "what color",
        "what colour",
        "what material",
        "what shape",
        "what size",
        "what does ",
        "what is ",
        "what s ",
        "who is ",
        "who s ",
        "where is ",
        "describe ",
        "tell me about ",
        "what can you tell me about ",
        "what do you know about ",
        "what do you remember about ",
        "what can you remember about ",
        "what do you recall about ",
        "do you remember the ",
        "remind me about ",
    ]
    .iter()
    .any(|prefix| line.starts_with(prefix))
}

const COLOUR_TERMS: &str = "color colour hue red orange yellow green blue indigo violet purple pink white black gray grey brown silver gold crimson teal ochre amber copper";
pub fn colour_term(word: &str) -> bool {
    COLOUR_TERMS.split_whitespace().skip(3).any(|term| term.eq_ignore_ascii_case(word))
}

/// Rank a touch reference only for a method question. Do not treat
/// an inability to see as evidence that a particular test succeeded.
pub fn tactile_comparison(question: &str) -> bool {
    let Some(text) = question.trim().strip_suffix('?') else { return false; };
    if text.contains(['?', '!', '.', ';', '"', '“', '”']) {
        return false;
    }
    let tokens = words(text).collect::<Vec<_>>();
    let has = |term| tokens.iter().any(|w| w == term);
    let no_sight = tokens.windows(2).any(|pair| matches!(
        (pair[0].as_str(), pair[1].as_str()),
        ("without", "looking" | "seeing") | ("eyes", "shut" | "closed")
    ));
    let tactile = tokens.iter().any(|word| matches!(word.as_str(),
        "touch" | "feel" | "fingertip" | "dark" | "darkness"
    ));
    (no_sight || tactile)
        && (has("apart") || has("compare") || has("hand") && (has("one") || has("single")))
        && (has("how") || has("what") && has("do"))
}

const TEXTURE_TERMS: &str = "grain texture ribbed rough smooth ridged polished pitted splintered worn coarse fine ridges grooves groove soft hard prickly slick sticky fuzzy";
pub fn texture_term(word: &str) -> bool {
    TEXTURE_TERMS.split_whitespace().skip(2).any(|term| term.eq_ignore_ascii_case(word))
}

const MATERIAL_TERMS: &str = "made material wood wooden oak pine cedar metal iron bronze brass steel aluminum aluminium glass stone clay ceramic porcelain paper cloth wool silk leather resin plastic";

/// The first two words identify the question, not an observed substance.
pub fn material_term(word: &str) -> bool {
    MATERIAL_TERMS.split_whitespace().skip(2).any(|term| term.eq_ignore_ascii_case(word))
}

// A question about one attribute needs evidence for that attribute on the
// requested object. Its location, owner or role cannot stand in for a texture.
fn physical_property(query: &[String]) -> Option<&'static str> {
    let has = |terms: &str| {
        query
            .iter()
            .any(|word| terms.split_whitespace().any(|term| term == word))
    };
    if has("grain texture thumb rough smooth ridges surface") || has("feel") && has("like") {
        Some(TEXTURE_TERMS)
    } else if has("color colour hue") {
        Some(COLOUR_TERMS)
    } else if has("material") || has("made") && has("of from") {
        Some(MATERIAL_TERMS)
    } else {
        None
    }
}

// A mention of the container gives no evidence about its contents.
fn contents_evidence(query: &str, sentence: &str) -> bool {
    let Some(container) = [
        "what is inside ",
        "what s inside ",
        "what is in ",
        "what s in ",
    ]
    .iter()
    .find_map(|prefix| query.strip_prefix(prefix)) else {
        return true;
    };
    let name = container
        .strip_prefix("the ")
        .or_else(|| container.strip_prefix("a "))
        .or_else(|| container.strip_prefix("an "))
        .unwrap_or(container);
    let candidate = format!(" {} ", words(sentence).collect::<Vec<_>>().join(" "));
    ["in", "inside", "within"].iter().any(|relation| {
        ["the ", "a ", "an ", ""]
            .iter()
            .any(|article| candidate.contains(&format!(" {relation} {article}{name} ")))
    }) || [
        "contains",
        "holds",
        "is full of",
        "is empty",
        "has nothing inside",
        "is filled with",
    ]
    .iter()
    .any(|relation| candidate.contains(&format!(" {name} {relation} ")))
}

impl CreatorVoiceContext {
    fn permission_condition(&self, subject: &[String]) -> Option<String> {
        let mut applicable = Vec::new();
        for source in self
            .character
            .persona
            .iter()
            .chain(self.want.iter())
            .chain(self.stakes.iter())
        {
            for sentence in source.split_inclusive(['.', '!', '?']).map(str::trim) {
                if !sentence.ends_with('.') || sentence.chars().count() > 235 {
                    continue;
                }
                let condition = words(sentence).any(|w| {
                    matches!(
                        w.as_str(),
                        "until" | "unless" | "once" | "before" | "after" | "provided" | "requires"
                    )
                });
                if !condition {
                    continue;
                }
                // Only the addressed speaker can describe their own terms. A
                // third party's wish in a persona does not authorize consent.
                let name = self.speaker();
                let first = name.split_whitespace().next().unwrap_or(name);
                let spoken = if sentence.starts_with("I ") {
                    sentence.to_owned()
                } else {
                    let Some(rest) = [name, first, "She", "He", "They"].iter().find_map(|owner| {
                        sentence
                            .strip_prefix(owner)
                            .and_then(|s| s.strip_prefix(' '))
                    }) else {
                        continue;
                    };
                    let Some((verb, remainder)) = rest.split_once(' ') else {
                        continue;
                    };
                    let verb = match verb {
                        "wants" | "want" => "want",
                        "needs" | "need" => "need",
                        "requires" | "require" => "require",
                        "keeps" | "keep" => "keep",
                        "refuses" | "refuse" => "refuse",
                        "cannot" => "cannot",
                        "won't" | "won’t" => "won't",
                        _ => continue,
                    };
                    format!("I {verb} {remainder}")
                };
                let score = voice_relevance(subject, sentence);
                if (score > 0 || subject.is_empty())
                    && !applicable.iter().any(|(_, prior)| prior == &spoken)
                {
                    applicable.push((score, spoken));
                }
            }
        }
        applicable.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let (best, _) = applicable.first()?;
        if applicable.get(1).is_some_and(|(score, _)| score == best) {
            return None;
        }
        Some(applicable.remove(0).1)
    }

    /// The model asks the follow-up. The preceding clause attributes the
    /// unperformed method to the player even when its premises are uncertain.
    pub fn present_voice(&self, line: &str) -> String {
        if let Some(q) = self
            .source_question()
            .filter(|q| q.kind == Question::UntriedMethod)
        {
            return proposed::present(q.sources[0], line);
        }
        line.into()
    }

    pub fn source_question(&self) -> Option<SourceQuestion<'_>> {
        if let Some(method) = self.open_method.as_deref() {
            if let Some(reaction) = self.accepted_reply.as_deref() {
                return Some(SourceQuestion {
                    kind: Question::OpenMethod,
                    speaker: self.speaker(),
                    question: method,
                    subject: vec![],
                    sources: vec![reaction],
                    physical_detail: None,
                    personal_condition: None,
                    attribution: false,
                });
            }
        }
        if let Some(observable) = self
            .field_method
            .as_deref()
            .filter(|_| !self.fixed_gameplay_reply)
        {
            return Some(SourceQuestion {
                kind: Question::FieldMethod,
                speaker: self.speaker(),
                question: &self.player_words,
                subject: words(observable).collect(),
                sources: vec![observable],
                physical_detail: None,
                personal_condition: None,
                attribution: false,
            });
        }
        if self.protected || self.player_self_description.is_some() || self.fixed_gameplay_reply {
            return None;
        }
        if let Some(method) = proposed::procedure(&self.player_words) {
            return Some(SourceQuestion {
                kind: Question::UntriedMethod,
                speaker: self.speaker(),
                question: &self.player_words,
                subject: vec![],
                sources: vec![method],
                physical_detail: None,
                personal_condition: None,
                attribution: false,
            });
        }
        let query = words(&self.player_words).collect::<Vec<_>>();
        if self.player_words.contains('?') {
            if let Some(scope) = self.character.observation_under_constraint.as_deref() {
                return Some(SourceQuestion {
                    kind: Question::ConstrainedObservation,
                    speaker: self.speaker(),
                    question: &self.player_words,
                    subject: vec![],
                    sources: vec![scope],
                    physical_detail: None,
                    personal_condition: None,
                    attribution: false,
                });
            }
        }
        let line = query.join(" ");
        let asks = self.player_words.contains('?')
            || descriptive_question(&line)
            || matches!(
                query.first().map(String::as_str),
                Some("what" | "which" | "how" | "who" | "would")
            );
        if !asks {
            return None;
        }
        let asks_for_terms = query.iter().any(|w| {
            matches!(
                w.as_str(),
                "convince" | "persuade" | "consent" | "permission"
            )
        }) || line.contains("change your mind")
            || line.contains("what would it take")
            || line.starts_with("under what conditions")
            || line.starts_with("what are your terms");
        let attribution = query.first().is_some_and(|word| word == "who")
            && query.get(1).is_some_and(|word| {
                !matches!(
                    word.as_str(),
                    "is" | "are" | "am" | "s" | "would" | "could" | "should"
                )
            });
        let (kind, mut subject) = if asks_for_terms || evidence_question(&query) {
            (Question::Evidence, query.clone())
        } else if let Some(subject) = self.advice_subject() {
            (Question::Method, subject)
        } else if attribution || descriptive_question(&line) && self.priority_answer().is_none() {
            (Question::Description, query.clone())
        } else {
            return None;
        };
        subject.retain(|w| {
            voice_keyword(w)
                && !matches!(
                    w.as_str(),
                    "convince"
                        | "convinces"
                        | "establish"
                        | "evidence"
                        | "proof"
                        | "prove"
                        | "persuade"
                        | "change"
                        | "mind"
                        | "remember"
                        | "recall"
                        | "remind"
                        | "describe"
                        | "does"
                        | "before"
                        | "eyes"
                        | "about"
                        | "tell"
                        | "would"
                )
        });
        if subject.is_empty() {
            if let Some(prior) = self
                .character
                .witnessed_dialogue
                .iter()
                .rev()
                .find(|row| row.speaker == "player")
            {
                subject.extend(words(&prior.text).filter(|w| voice_keyword(w)));
            }
        }

        let personal_condition = asks_for_terms
            .then(|| self.permission_condition(&subject))
            .flatten();
        let property = (kind != Question::Evidence)
            .then(|| physical_property(&query))
            .flatten();
        let mut physical_detail = None;
        let candidates = self
            .character
            .persona
            .iter()
            .chain(self.character.shared_facts.iter())
            .chain(self.character.scene.iter())
            .chain(self.character.witnessed_work.iter())
            .chain(self.want.iter())
            .chain(self.stakes.iter());
        let mut ranked = Vec::new();
        for sentence in candidates.flat_map(|source| source.split_inclusive(['.', '!', '?'])) {
            let sentence = sentence.trim();
            if sentence.is_empty()
                || kind == Question::Description && !contents_evidence(&line, sentence)
                || sentence.chars().count() > 240
                || !sentence.ends_with(['.', '!', '?'])
            {
                continue;
            }
            let overlap = voice_relevance(&subject, sentence);
            let property_matches = property.is_some_and(|terms| {
                let is_attribute = |word: &str| terms.split_whitespace().any(|term| term == word);
                words(sentence).any(|w| is_attribute(&w))
                    && subject.iter().any(|word| {
                        !is_attribute(word)
                            && words(sentence).any(|w| noun_key(&w) == noun_key(word))
                    })
            });
            if property_matches && physical_detail.is_none() {
                physical_detail = property.map(|terms| (sentence, terms));
            }
            if kind == Question::Description && property.is_some() && !property_matches {
                continue;
            }
            if attribution {
                // The speaker must know something about this act and its
                // subject. An unrelated person or a mention of the place
                // alone cannot identify the witness or author.
                let predicate = &query[1];
                let subject_words: Vec<_> = query[2..]
                    .iter()
                    .filter(|w| voice_keyword(w))
                    .cloned()
                    .collect();
                if !words(sentence).any(|word| noun_key(&word) == noun_key(predicate))
                    || !subject_words.is_empty() && voice_relevance(&subject_words, sentence) == 0
                {
                    continue;
                }
            }
            let method = words(sentence).any(|w| method_word(&w));
            let actionable = words(sentence).next().is_some_and(|w| method_word(&w));
            let relevant = overlap > 0 || kind != Question::Description && method;
            if !relevant || ranked.iter().any(|(_, prior)| *prior == sentence) {
                continue;
            }
            let score = match kind {
                Question::Evidence => (actionable as usize, method as usize, overlap),
                Question::Method => (method as usize, overlap, actionable as usize),
                Question::OpenMethod
                | Question::FieldMethod
                | Question::UntriedMethod
                | Question::ConstrainedObservation
                | Question::Description => (overlap, 0, 0),
            };
            ranked.push((score, sentence));
        }
        ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let detail = physical_detail.map(|(sentence, _)| sentence);
        let sources = detail
            .into_iter()
            .chain(
                ranked
                    .into_iter()
                    .map(|(_, text)| text)
                    .filter(|text| Some(*text) != detail),
            )
            .take(4)
            .collect();
        Some(SourceQuestion {
            kind,
            physical_detail,
            personal_condition,
            attribution,
            speaker: self.speaker(),
            question: &self.player_words,
            subject,
            sources,
        })
    }
}

impl SourceQuestion<'_> {
    pub fn prompt(&self, focus: &str) -> String {
        if self.kind == Question::UntriedMethod {
            return proposed::prompt(self.speaker, self.sources[0], focus);
        }
        if self.kind == Question::ConstrainedObservation {
            return format!("As {}, answer the player's question with what this source can establish. Player: {}\nKnown observation: {}\nKeep every limit. A brief personal introduction is optional. Repeat the known observation exactly. Leave the decision to the player. {focus} Return JSON text.",self.speaker,self.question,self.sources[0]);
        }
        if self.kind == Question::OpenMethod {
            if crate::story_authoring::field_proposal::ExperimentIdea::literal(self.question)
                == Some(crate::story_authoring::field_proposal::ExperimentIdea::Response)
            {
                return format!("Ask a question about repeat responses. Use a physical detail in this proposal: {}\nStart: Could the same person. Stop at the question mark. Output JSON text.",self.question);
            }
            return format!("Speak as {}. Player's proposed experiment: {}. Your established response: {}. Ask one practical question in ten words using a concrete word from the player's proposal. Stop at the question mark. Do not report an event, name a new participant, assume anyone agreed, or state a result. Begin with How, Who, Would, or Could. {focus} Return JSON with one field named text.",self.speaker,self.question,self.sources[0]);
        }
        if self.kind == Question::FieldMethod {
            let observable = self.sources[0];
            return format!("Speak as {}. The player proposes this field method: {}. The experiment has not happened. Ask one brief practical question about timing, intervals or repetition to help them refine the measurement. Name the observable exactly: {observable}. Start with How often, How long, or When. Do not assert a result or introduce other equipment or people. {focus} Return JSON with one field named text.", self.speaker, self.question);
        }
        if let Some(condition) = &self.personal_condition {
            return format!("You are {}. The player asks: {}\nYour own terms: {condition}\nAnswer with your terms in the first person. Preserve the complete requirement and its order. You are explaining what you need, without granting permission or saying it happened. Return one short spoken sentence.", self.speaker, self.question);
        }
        if self.kind == Question::Method {
            if let Some((detail, _)) = self.physical_detail {
                return format!("Observation: {detail}\nQuestion: {}\nAs {}, suggest how to check using the specific physical detail in the observation. Start with I'd and name the detail you would check. Keep it to a single sentence. {focus}", self.question, self.speaker);
            }
            if let Some(source) = self.sources.first() {
                let mut prompt = format!("Answer from exactly this source: {source}\nPlayer: {}\nUse this form in your reply: I'd [source verb] the [object in question] [source method]. Return the single short sentence.", self.question);
                if !focus.is_empty() {
                    prompt.push(' ');
                    prompt.push_str(focus);
                }
                return prompt;
            }
        }
        let material = serde_json::json!({
            "speaker": self.speaker, "question": self.question, "available_details": self.sources
        });
        let direction = match self.kind {
            Question::Method => "Suggest one way to check using a technique in the available details. Begin with I'd. Name the object under discussion. Describe the comparison you would make, without predicting what you will find.",
            Question::Evidence => "Say exactly what the player could check, request, or bring as evidence. Use the most relevant available detail including its named person or object. A request does not mean the result is already known.",
            Question::OpenMethod | Question::FieldMethod | Question::ConstrainedObservation | Question::Description | Question::UntriedMethod => "Answer from an available detail about the requested subject. Preserve the stated description. If the requested property or person's view is unknown, say that you don't know.",
        };
        format!("Speak as the character in this data: {material}\n{direction} Use only names, objects, and physical features supported by the details. The question is not a source of facts. {focus} Return one spoken sentence as JSON with one field named text.")
    }

    pub(super) fn fallback(&self) -> String {
        if let Some(condition) = &self.personal_condition {
            return condition.clone();
        }
        if self.kind == Question::UntriedMethod {
            return proposed::present(self.sources[0], "What would you use as a reference?");
        }
        let first = self.sources.first().copied();
        if self.attribution && first.is_none() {
            let subject = self
                .question
                .trim()
                .trim_end_matches(['?', '.', '!'])
                .trim();
            if subject.chars().count() <= 150 {
                let rest = subject
                    .split_once(char::is_whitespace)
                    .map(|(_, rest)| rest.trim());
                if let Some(rest) = rest.filter(|rest| !rest.is_empty()) {
                    return format!(
                        "I couldn't tell you who {rest}. We'd need someone who saw it."
                    );
                }
            }
            return "I don't know who did that. We'd need someone who saw it.".into();
        }
        if let Some((detail, _)) = self.physical_detail {
            return detail.into();
        }
        if let Some(source) = first {
            if self.kind != Question::Description
                && words(source).next().is_some_and(|w| method_word(&w))
            {
                return source.into();
            }
            if self.kind == Question::Method {
                // Many creator personas describe a practice as "by touch" or
                // "by listening". Reuse that method without claiming a result.
                if let Some((_, method)) = source.trim_end_matches('.').rsplit_once(" by ") {
                    if (1..=5).contains(&method.split_whitespace().count())
                        && !method.contains([',', ';'])
                    {
                        return format!("I'd check it by {method} before deciding.");
                    }
                }
            }
        }
        match self.kind {
            Question::UntriedMethod => proposed::present(self.sources[0], "What would you use as a reference?"),
            Question::ConstrainedObservation => self.sources[0].into(),
            Question::OpenMethod | Question::FieldMethod => self.question.to_string(),
            Question::Evidence => "I'd want a firsthand account before I called it settled. Who could show us?".into(),
            Question::Method => "I'd compare it directly with one we can identify. I couldn't tell you the difference without checking.".into(),
            Question::Description => first.map_or_else(
                || "I don't have a firsthand account of that yet.".into(),
                |source| format!("This is as much as I know. {source}")
            ),
        }
    }

    pub(super) fn supports(&self, reply: &str) -> bool {
        if self.kind == Question::UntriedMethod {
            return proposed::supports(reply, self.sources[0]);
        }
        if self.kind == Question::ConstrainedObservation {
            let lower = reply.to_lowercase();
            let source = self.sources[0].to_lowercase();
            return [
                "",
                "from here, ",
                "i can tell you this: ",
                "here's what i know: ",
                "here’s what i know: ",
            ]
            .iter()
            .any(|prefix| {
                lower
                    .strip_prefix(prefix)
                    .is_some_and(|rest| same_observation(&source, rest))
            });
        }
        if self.kind == Question::OpenMethod {
            let ws: Vec<_> = words(reply).collect();
            if words(self.question).eq(ws.iter().cloned()) {
                return false;
            }
            let glue="how who would could can do does should shall we i you they us them each one two once twice an a the at by on in to with from if of for and or while ensure keeping during their our your this that it tell know distinguish different same between sure make verify check test tell whether willing choose chooses volunteers willing nobody anyone signals signal response replies respond count person people reach identify without again";
            let source: Vec<_> = words(self.question).chain(words(self.sources[0])).collect();
            let discusses_privacy = source.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "anonymous" | "anonymity" | "identifying" | "private" | "privacy"
                )
            });
            let privacy_term =
                |w: &str| discusses_privacy && matches!(w, "anonymous" | "anonymity" | "privacy");
            return reply.ends_with('?')
                && !reply[..reply.len() - 1].contains(['.', '!', '?'])
                && ws
                    .first()
                    .is_some_and(|w| matches!(w.as_str(), "how" | "who" | "would" | "could"))
                && (voice_relevance(&ws, self.question) > 0 || ws.iter().any(|w| privacy_term(w)))
                && ws.iter().all(|w| {
                    source.iter().any(|known| noun_key(known) == noun_key(w))
                        || privacy_term(w)
                        || glue.split_whitespace().any(|s| s == w)
                });
        }
        if self.kind == Question::FieldMethod {
            let tokens: Vec<_> = words(reply).collect();
            let line = tokens.join(" ");
            let connective = "how often long when many times should shall could do would we you i want to us the this it a an before after each at for on between and first next again sample compare measure watch observe check count record track monitor take readings reading intervals interval seconds minutes cycles cycle repeat start stop does occur occurs is are measured measurement experiment repeatedly duration last lasts";
            return reply.ends_with('?')
                && !reply[..reply.len() - 1].contains(['.', '!', '?'])
                && ["how often ", "how long ", "when ", "how many "]
                    .iter()
                    .any(|start| line.starts_with(start))
                && tokens
                    .windows(self.subject.len())
                    .any(|span| span == self.subject)
                && tokens.iter().all(|word| {
                    self.subject.contains(word)
                        || words(self.question).any(|mentioned| mentioned == *word)
                        || connective.split_whitespace().any(|known| known == word)
                });
        }
        let spoken = reply.to_lowercase().replace('’', "'");
        let bounded = words(&spoken).collect::<Vec<_>>();
        if let Some(condition) = &self.personal_condition {
            // Preserve both sides of the prerequisite, including negation.
            // Merely repeating the name of the item does not answer the question.
            return words(condition).eq(bounded.iter().cloned());
        }
        let suggests = ["i'd ", "i would ", "i might ", "you could ", "we could "]
            .iter()
            .any(|opening| spoken.starts_with(opening));
        if self.kind == Question::Method && !suggests
            || reply.split_terminator(['.', '?', '!']).count() != 1
        {
            return false;
        }
        if let Some((detail, property)) = self.physical_detail {
            let names_detail = words(detail).any(|word| {
                property.split_whitespace().any(|term| term == word) && bounded.contains(&word)
            });
            if !names_detail {
                return false;
            }
        }

        // Match the individual content words, not just one topical noun. A
        // reply can mention a whale and still invent a shell, a marking, or
        // a witness. Dialogue glue and hypothetical examination are harmless.
        let connective = concat!(
            "a an the i d m s ll t re ve am is are was were be been being to of on in into at from for by as ",
            "and or but with without against alongside before after than until then that this those these there ",
            "it its they them he she him her his their me my we our us you your yourself myself ",
            "would could should might may can do does did don doesn didn couldn wouldn shouldn will have has had ",
            "if whether when what who whom whose how where which why so also first only yet still again ",
            "one another some any both each other more much same different difference instead ",
            "look looking closely compare comparing check checking feel feeling ask asking find finding out ",
            "see seeing tell telling know knowing learn learning confirm confirming verify verifying try trying ",
            "need needed want wonder rather exactly already sure"
        );
        let admitted = |word: &str| {
            connective.split_ascii_whitespace().any(|w| w == word)
                || self
                    .sources
                    .iter()
                    .any(|source| words(source).any(|w| noun_key(&w) == noun_key(word)))
                || self.kind != Question::Description
                    && words(self.question).any(|w| noun_key(&w) == noun_key(word))
        };
        if !bounded.iter().all(|word| admitted(word)) {
            return false;
        }
        // A factual reply must retain the order in a single observation.
        // A bag of words would accept reversing which person holds an item.
        if self.kind == Question::Description {
            let clean = |text: &str| {
                words(text)
                    .filter(|w| !matches!(w.as_str(), "a" | "an" | "the"))
                    .collect::<Vec<_>>()
            };
            let utterance = clean(reply);
            return utterance.len() >= 2
                && self.sources.iter().any(|source| {
                    clean(source)
                        .windows(utterance.len())
                        .any(|span| span == utterance)
                });
        }
        if self.kind == Question::Evidence
            && !suggests
            && !bounded.first().is_some_and(|w| method_word(w))
            && !self.sources.iter().any(|source| {
                words(source).eq(bounded.iter().cloned())
                    && bounded.iter().any(|word| {
                        matches!(
                            word.as_str(),
                            "before"
                                | "until"
                                | "unless"
                                | "once"
                                | "requires"
                                | "need"
                                | "require"
                        )
                    })
            })
        {
            return false;
        }
        let topical = self.subject.is_empty() || voice_relevance(&self.subject, reply) > 0;
        let specific_source_word = bounded.iter().any(|w| {
            voice_keyword(w)
                && !connective.split_ascii_whitespace().any(|glue| glue == w)
                && !words(self.question).any(|q| q == *w)
                && self
                    .sources
                    .iter()
                    .any(|s| words(s).any(|term| noun_key(&term) == noun_key(w)))
        });
        specific_source_word && (topical || self.kind == Question::Evidence)
    }
}
