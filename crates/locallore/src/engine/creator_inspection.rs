//! A follow-up can narrow an agreed inspection to a particular face or part.
//! A local observation is distinct from clearing the whole object for use.
use super::*;

fn noun_phrase(raw: &str) -> Option<String> {
    let part = raw
        .trim()
        .trim_start_matches("the ")
        .trim_start_matches("its ")
        .trim_start_matches("that ");
    let tokens: Vec<_> = part.split_whitespace().collect();
    if !(1..=4).contains(&tokens.len())
        || tokens.iter().any(|t| {
            !t.chars().all(|c| c.is_alphabetic() || c == '-')
                || matches!(
                    *t,
                    "i" | "you"
                        | "we"
                        | "he"
                        | "they"
                        | "it"
                        | "me"
                        | "is"
                        | "are"
                        | "was"
                        | "what"
                        | "when"
                        | "who"
                        | "which"
                        | "if"
                        | "for"
                        | "before"
                        | "about"
                        | "tell"
                        | "can"
                        | "would"
                        | "to"
                        | "of"
                        | "and"
                        | "that"
                        | "your"
                        | "you'll"
                )
        })
    {
        return None;
    }
    Some(part.to_owned())
}

fn requested_part(text: &str, target: &str, started: bool) -> Option<String> {
    if says(
        text,
        &[
            "don't ",
            "do not ",
            "no need to ",
            "rather than ",
            "stop ",
            "cancel ",
            "not now",
            "instead of checking",
            "suppose ",
            "what if ",
            "pretend ",
            "if you were",
            "someone said",
            "would have",
            "never mind",
            "did you say",
        ],
    ) || text.contains(['“', '”', '"'])
    {
        return None;
    }
    let target_noun = target.split_whitespace().last()?;
    for clause in text.split(['.', '?', '!', ';', ',', '\n']).map(str::trim) {
        for (relation, part) in [
            ("underneath", "underside"),
            ("under", "underside"),
            ("beneath", "underside"),
            ("behind", "back"),
            ("inside", "inside"),
        ] {
            let tail = clause
                .rsplit_once(&format!("{relation} "))
                .map(|(_, s)| s.trim_start_matches("the "));
            if (tail == Some(target) || tail == Some(target_noun))
                && has(
                    clause,
                    &["look", "check", "see", "inspect", "peek", "examine"],
                )
            {
                return Some(part.into());
            }
        }
        let examined = [
            "look at ",
            "look under ",
            "examine ",
            "inspect ",
            "check ",
            "try ",
            "watch ",
            "compare ",
        ]
        .iter()
        .filter_map(|prefix| clause.rsplit_once(prefix).map(|(_, s)| s))
        .next();
        let reference = examined.unwrap_or(clause);
        if let Some((part, whole)) = reference.split_once(" of ") {
            let whole = whole.trim_start_matches("the ");
            if whole == target || whole == target_noun || whole == "it" {
                if let Some(part) = noun_phrase(part) {
                    return Some(part);
                }
            }
            continue;
        }
        for owner in [format!("{target}'s "), format!("{target_noun}'s ")] {
            if let Some((_, part)) = reference.rsplit_once(&owner) {
                if let Some(part) = noun_phrase(part) {
                    return Some(part);
                }
            }
        }
        // A complete noun-phrase answer to "which part?" needn't repeat
        // the object. Explicit unrelated objects keep their own referents.
        let implicit = reference.starts_with("its ")
            || started && (examined.is_some() || clause.starts_with("the "));
        if implicit
            && has(
                reference,
                &[
                    "underside",
                    "surface",
                    "edge",
                    "side",
                    "undersurface",
                    "base",
                    "bottom",
                    "top",
                    "face",
                    "corner",
                    "seam",
                    "rim",
                    "back",
                    "joint",
                    "tip",
                    "inside",
                    "outside",
                    "front",
                    "handle",
                    "end",
                    "lining",
                    "hinge",
                ],
            )
        {
            if let Some(part) = noun_phrase(reference) {
                return Some(part);
            }
        }
    }
    None
}

fn description<'a>(engine: &'a Engine, speaker: &str) -> Option<&'a str> {
    let actor = engine.state.actors.get(speaker)?;
    let world = engine.seed.id.strip_prefix("world-")?;
    engine
        .seed
        .initial_world
        .as_ref()?
        .accepted
        .locations
        .iter()
        .enumerate()
        .find(|(i, _)| actor.location == format!("l-{world}-{i}"))
        .map(|(_, place)| place.description.as_str())
}

fn finding(part: &str, target: &str, location: &str) -> String {
    // Only use authored descriptive evidence from the current location. A
    // requested condition or a secondhand account isn't evidence of a colour.
    let description = normalized(location);
    let direct = location
        .split_terminator(['.', '!', '?'])
        .map(str::trim)
        .find(|sentence| {
            let s = normalized(sentence);
            let reference = [
                format!("{part} of the {target}"),
                format!("{target}'s {part}"),
            ];
            reference.iter().any(|r| s.contains(r))
                && !says(
                    &s,
                    &[
                        "if ",
                        "maybe ",
                        "whether ",
                        "might ",
                        "suppose ",
                        "believes ",
                        "says ",
                    ],
                )
                && sentence.len() <= 135
        });
    if let Some(sentence) = direct {
        return format!("I checked the {part} of the {target}. {sentence}.");
    }
    if has(
        &description,
        &[
            "glow",
            "glows",
            "glowing",
            "glimmer",
            "flicker",
            "flickering",
            "dim",
            "dimly",
            "shadow",
            "shadows",
        ],
    ) {
        format!("I checked the {part} of the {target}. In this light I can't make out its shade well enough to call it.")
    } else {
        format!("I've looked at the {part} of the {target} from here. I can't distinguish its condition from this angle.")
    }
}

fn decision(text: &str) -> Option<&'static str> {
    if (query(text)
        && ![
            "will you ",
            "would you ",
            "can we ",
            "shall we ",
            "could we ",
            "could you ",
            "can you ",
        ]
        .iter()
        .any(|start| text.starts_with(start)))
        || text.contains(['“', '”', '"'])
        || says(
            text,
            &[
                "suppose ",
                "what if ",
                "might have",
                "would have",
                "did you ",
                "did they ",
                "why did",
                "you said ",
                "don't wait",
                "do not wait",
                "won't wait",
                "not going to wait",
                "do not want",
                "don't want",
                "won't ask",
                "without asking",
                "instead of waiting",
                "rather than waiting",
                "is it true",
            ],
        )
    {
        return None;
    }
    if has(
        text,
        &[
            "another opinion",
            "second opinion",
            "second pair of eyes",
            "another pair of eyes",
            "another witness",
        ],
    ) {
        Some("second_opinion")
    } else if has(
        text,
        &[
            "better light",
            "daylight",
            "brighter light",
            "light the",
            "turn it",
            "tilt it",
            "another angle",
            "different angle",
        ],
    ) {
        Some("better_view")
    } else if has(
        text,
        &[
            "wait",
            "hold off",
            "hold back",
            "give it time",
            "leave it for now",
            "hold the line",
            "hold the queue",
            "hold the call",
            "hold the signal",
            "keep waiting",
        ],
    ) {
        Some("wait")
    } else {
        None
    }
}

/// A framing statement may precede the request. Ignore non-proposals and
/// don't choose between two competing possible arrangements for the player.
fn proposed_decision(text: &str) -> Option<&'static str> {
    if text.contains(['“', '”', '"']) {
        return None;
    }
    let mut moves = text
        .split_inclusive(['.', '?', '!', ';'])
        .map(str::trim)
        .filter_map(|clause| {
            if clause.starts_with("maybe ") || clause.starts_with("if ") || clause.contains(" or ")
            {
                return None;
            }
            let requested = [
                "i'd like ",
                "i would like ",
                "i want ",
                "let's ",
                "let us ",
                "we can ",
                "i'll ",
                "i will ",
                "please ",
                "shall we ",
                "will you ",
                "could we ",
                "could you ",
                "would you ",
                "can you ",
                "can we ",
            ]
            .iter()
            .any(|p| clause.starts_with(p))
                || [
                    "wait", "hold", "give", "ask", "get", "take", "leave", "try", "bring", "tilt",
                    "turn", "look",
                ]
                .contains(&clause.split_whitespace().next()?.trim_matches(['.', ',']));
            requested.then(|| decision(clause)).flatten()
        });
    let first = moves.next()?;
    moves.all(|next| next == first).then_some(first)
}

pub(super) fn counter(relay: &RelayView) -> Option<String> {
    let part = relay.inspection_part.as_deref()?;
    Some(format!("I can try another angle on the {part} right here. I can't promise better light. Shall I take that second look?"))
}

/// Changing the observer's angle needs no new light source, equipment, or
/// custody. Unsupported conditions can be countered rather than promised.
pub(super) fn local_view_terms(line: &str, relay: &RelayView) -> bool {
    let l = normalized(line);
    if !says(&l, &["i'll ", "i can ", "i will ", "let me ", "let's "]) {
        return false;
    }
    let known = format!(
        "{} {}",
        relay.next_task.as_deref().unwrap_or(""),
        relay.inspection_part.as_deref().unwrap_or("")
    );
    let bounded = words(&l).all(|word| {
        has_name(&known, &word)
            || matches!(
                word.as_str(),
                "i" | "ll"
                    | "will"
                    | "can"
                    | "let"
                    | "let's"
                    | "lets"
                    | "s"
                    | "me"
                    | "take"
                    | "another"
                    | "look"
                    | "at"
                    | "the"
                    | "from"
                    | "a"
                    | "an"
                    | "different"
                    | "angle"
                    | "here"
                    | "again"
                    | "before"
                    | "deciding"
                    | "we"
                    | "decide"
                    | "it"
                    | "my"
                    | "own"
                    | "to"
                    | "see"
                    | "check"
                    | "for"
                    | "myself"
                    | "try"
                    | "shift"
                    | "position"
                    | "second"
                    | "this"
                    | "closer"
                    | "view"
                    | "our"
                    | "new"
                    | "better"
                    | "on"
                    | "side"
                    | "inspect"
                    | "by"
                    | "changing"
                    | "move"
                    | "around"
                    | "and"
                    | "of"
                    | "now"
                    | "without"
                    | "moving"
                    | "anything"
                    | "else"
                    | "just"
                    | "adjust"
                    | "slightly"
            )
    });
    bounded
}

fn go_ahead(text: &str, r: &RelayView) -> bool {
    if text.contains('?')
        || text.contains(['“', '”', '"'])
        || has(
            text,
            &[
                "if", "don't", "not", "stop", "cancel", "instead", "maybe", "later", "unless",
                "wait", "never",
            ],
        )
    {
        return false;
    }
    let cue = text
        .split(['.', '!', ',', ';', '\n'])
        .map(str::trim)
        .any(|clause| {
            [
                "go ahead",
                "yes",
                "agreed",
                "please do",
                "go ahead with that",
                "do that",
                "take another look",
                "take that second look",
                "try that angle",
                "give it a try",
                "over to you",
                "try it",
                "that works",
            ]
            .contains(&clause)
        });
    cue || r.inspection_part.as_ref().is_some_and(|part| {
        has_name(text, part)
            && has(text, &["again", "recheck", "closer", "angle"])
            && has(text, &["try", "inspect", "check", "look"])
    })
}

#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn intent(
    e: &Engine,
    speaker: &str,
    text: &str,
    step: &str,
    accepted_choice: Option<&str>,
    earlier_answer: &str,
    relay: &mut RelayView,
    second_look: bool,
    answering_offer: bool,
) -> Option<(&'static str, Option<String>)> {
    let agreed_view = step == "decide_relay"
        && accepted_choice == Some("better_view")
        && !declines(earlier_answer);
    let just_offered_view = answering_offer
        && relay
            .finding
            .as_deref()
            .and_then(|finding| earlier_answer.strip_prefix(finding))
            .is_some_and(|rest| {
                let offer = normalized(rest.trim());
                // Only a proposal to look again licenses an inspection here. A
                // suggestion to wait or to involve another person stays distinct.
                (offer.starts_with("can we ")
                    || offer.starts_with("could we ")
                    || offer.starts_with("shall we ")
                    || offer.starts_with("should we "))
                    && has(
                        &offer,
                        &[
                            "angle",
                            "another look",
                            "look again",
                            "second look",
                            "closer look",
                        ],
                    )
                    && !has(
                        &offer,
                        &["or", "if", "someone", "ask", "wait", "opinion", "daylight"],
                    )
                    && relay
                        .inspection_part
                        .as_ref()
                        .is_some_and(|p| has_name(&offer, p))
            });
    if second_look && (agreed_view || just_offered_view) && go_ahead(text, relay) {
        let target = relay.next_task.as_deref()?;
        let part = relay.inspection_part.as_deref()?;
        let first = relay.finding.as_deref()?;
        let result = if first.contains("In this light") {
            "The same light reaches it from both angles. I still can't judge its true shade."
        } else if first.contains("from this angle") {
            "I can see it from another side now, but that alone doesn't settle its condition."
        } else {
            first
                .split_once(". ")
                .map(|(_, result)| result)
                .unwrap_or(first)
        };
        relay.finding = Some(format!(
            "I changed my angle and checked the {part} of the {target} again. {result}"
        ));
        return Some(("reinspect", None));
    }
    if step == "inspect_relay" || (second_look && step == "reinspect_relay") {
        let choice = if second_look {
            proposed_decision(text)
        } else {
            decision(text)
        }?;
        return Some(("decide", Some(choice.into())));
    }
    if !matches!(step, "begin_relay" | "act_on_relay") {
        return None;
    }
    let target = relay.next_task.as_deref()?;
    let part = requested_part(text, target, relay.started.is_some())?;
    let place = description(e, speaker)?;
    relay.finding = Some(finding(&part, target, place));
    relay.inspection_part = Some(part);
    Some(("inspect", None))
}

pub(super) fn declines(line: &str) -> bool {
    let l = normalized(line);
    says(
        &l,
        &[
            "i'd rather",
            "i would rather",
            "i'd prefer",
            "i won't",
            "i wouldn't",
            "i don't want",
        ],
    )
}

pub(super) fn decision_matches(choice: Option<&str>, line: &str) -> bool {
    let l = normalized(line);
    if line.ends_with('?')
        || has(
            &l,
            &[
                "finished",
                "ready",
                "everyone",
                "already",
                "certain",
                "definitely",
            ],
        )
    {
        return false;
    }
    if declines(line) {
        return true;
    }
    match choice {
        Some("wait") => says(
            &l,
            &[
                "i'll wait",
                "i will wait",
                "i'll hold off",
                "i'll hold back",
                "let's wait",
                "i can wait",
            ],
        ),
        Some("second_opinion") => has(
            &l,
            &[
                "another pair of eyes",
                "another opinion",
                "second opinion",
                "second pair of eyes",
            ],
        ),
        Some("better_view") => has(
            &l,
            &[
                "another look",
                "better angle",
                "better light",
                "look again",
                "another angle",
            ],
        ),
        _ => false,
    }
}

pub(super) fn valid_line(step: &str, line: &str, relay: &RelayView) -> bool {
    if step == "decide_relay" {
        return true;
    } // checked against the actual choice in record()
    let Some(finding) = relay.finding.as_deref() else {
        return false;
    };
    if line == finding {
        return true;
    }
    // Only add a genuine question. The engine already resolved the evidence
    // in the finding; the actor can suggest where to go from there.
    line.strip_prefix(finding).is_some_and(|rest| {
        let q = normalized(rest.trim());
        q.len() <= 105
            && q.ends_with('?')
            && !q[..q.len() - 1].contains(['?', '!', '.', ';'])
            && [
                "could we ",
                "shall we ",
                "should we ",
                "would you ",
                "can we ",
                "what if we ",
            ]
            .iter()
            .any(|s| q.starts_with(s))
            && has(
                &q,
                &[
                    "wait",
                    "another look",
                    "another opinion",
                    "another angle",
                    "light",
                    "second opinion",
                    "another pair of eyes",
                    "hold off",
                    "compare",
                    "closer",
                    "look again",
                ],
            )
    })
}
