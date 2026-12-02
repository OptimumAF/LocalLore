//! Identify an asserted delivery separately from a question about its consequences.
use super::*;

pub(super) struct Delivery {
    pub document: Vec<String>,
    pub question: Vec<String>,
}

fn question_word(w: &str) -> bool {
    matches!(
        w,
        "who"
            | "whose"
            | "what"
            | "when"
            | "where"
            | "which"
            | "why"
            | "how"
            | "will"
            | "can"
            | "could"
            | "does"
            | "do"
            | "did"
            | "is"
            | "are"
            | "would"
            | "should"
    )
}

/// An imperative asks the listener to act. First-person handling may also be
/// purely private. Both are distinct from showing or giving the listener a document.
fn outward(action: &[String], offering: bool, speaker_name: &str, engine: &Engine) -> bool {
    if has_any(
        action,
        "myself yourself pocket bag pocketbook silently privately",
    ) || contains_text(action, "hold onto")
        || contains_text(action, "hold on to")
        || contains_text(action, "for myself")
        || contains_text(action, "to me")
        || contains_text(action, "to my")
        || contains_text(action, "for my")
        || contains_text(action, "from you")
        || contains_text(action, "back to me")
    {
        return false;
    }
    let addressed =
        |w: &str| matches!(w, "you" | "your") || words(speaker_name).next().as_deref() == Some(w);
    // A named signatory in the possessive ("Ada's order") is the source.
    // A person following "to" or before the document ("I hand Kit the order")
    // is a recipient and cannot be silently replaced by the addressee.
    for actor in engine
        .state
        .actors
        .values()
        .filter(|a| a.name != speaker_name)
    {
        let name: Vec<_> = words(&actor.name).collect();
        for i in 0..action.len() {
            // "you" addresses the listener even if the player persona is called You.
            if addressed(&action[i]) || action.get(i) != name.first() {
                continue;
            }
            let end = i + if action[i..].starts_with(&name) {
                name.len()
            } else {
                1
            };
            let possessive = action.get(end).is_some_and(|w| w == "s");
            let recipient = i > 0
                && matches!(
                    action[i - 1].as_str(),
                    "to" | "for" | "toward" | "towards" | "into"
                );
            if recipient
                && (!possessive
                    || action
                        .get(end + 1)
                        .is_some_and(|w| matches!(w.as_str(), "hand" | "hands" | "desk" | "lap")))
                || i == 2 && !possessive
            {
                return false;
            }
        }
    }
    for pair in action.windows(2) {
        if pair[0] == "to"
            && !addressed(&pair[1])
            && !matches!(
                pair[1].as_str(),
                "read"
                    | "show"
                    | "check"
                    | "inspect"
                    | "explain"
                    | "confirm"
                    | "verify"
                    | "compare"
                    | "review"
            )
        {
            return false;
        }
    }
    if offering {
        return true;
    }
    if action.first().is_none_or(|w| w != "i" && w != "we") {
        return false;
    }
    let Some(verb) = action.get(1) else {
        return false;
    };
    let tail = &action[2..];
    if tail
        .first()
        .is_some_and(|w| matches!(w.as_str(), "me" | "him" | "her" | "them"))
        || tail.windows(2).any(|w| {
            matches!(w[0].as_str(), "to" | "for") && matches!(w[1].as_str(), "him" | "her" | "them")
        })
    {
        return false;
    }
    let directed = tail.first().is_some_and(|w| addressed(w))
        || tail.windows(2).any(|w| {
            matches!(
                w[0].as_str(),
                "to" | "for" | "into" | "before" | "toward" | "towards"
            ) && addressed(&w[1])
        })
        || contains_text(tail, "in your hands")
        || contains_text(tail, "in front of you");
    match verb.as_str() {
        "hand" | "give" | "pass" | "show" | "present" | "deliver" | "relay" | "share" => {
            directed
                || tail.first().is_some_and(|w| {
                    matches!(
                        w.as_str(),
                        "the"
                            | "a"
                            | "this"
                            | "that"
                            | "my"
                            | "our"
                            | "over"
                            | "along"
                            | "back"
                            | "signed"
                    )
                })
                || tail.get(1).is_some_and(|w| w == "s")
        }
        "read" => directed || has_any(tail, "aloud"),
        "hold" | "bring" | "carry" | "put" | "lay" | "unfold" | "slide" | "place" | "leave"
        | "offer" => directed,
        _ => false,
    }
}

pub(super) fn hold_execution(text: &str, recipe: CreatorRecipe) -> bool {
    clauses(text).any(|s| {
        let w: Vec<_> = words(s).collect();
        has_any(&w, "wait pause stop postpone holdoff")
            || contains_text(&w, "hold off")
            || contains_text(&w, "not yet")
            || contains_text(&w, "hold on")
            || contains_text(&w, "for discussion")
            || contains_text(&w, "for review only")
            || (negated(&w, recipe) || has_any(&w, "no refuse decline"))
                && (w.len() <= 3
                    || has_any(
                        &w,
                        "enter sign record clear act proceed post initial change it",
                    ))
    })
}

pub(super) fn commit_cue(text: &str) -> bool {
    clauses(text).any(|s|{
        let w:Vec<_>=words(s).collect();
        if s.trim_end().ends_with('?') || s.trim_start().starts_with(['“','"','‘','\''])
            || future_or_conditional(&w) || negated(&w, CreatorRecipe::Grounded) {return false;}
        let w = if w.first().is_some_and(|w|w=="please") { &w[1..] } else { &w[..] };
        let task=has_any(w, "it that this arrangement entry plan line terms record proposal change instruction ledger roster");
        let work=has_any(w,"enter sign post record clear initial implement execute");
        let go=starts(w,&["go","ahead"]) || starts(w,&["proceed"]);
        go && (w.len()<=2 || task && work) || work && task && w.first().is_some_and(|v|matches!(v.as_str(),"enter"|"sign"|"post"|"record"|"clear"|"initial"|"implement"|"execute"))
            || contains_text(w,"you have my go ahead") && (w.len()<=6 || task)
            || contains_text(w,"i authorize you to") && work && task
    })
}

pub(super) fn delivery(
    text: &str,
    recipe: CreatorRecipe,
    speaker_name: &str,
    engine: &Engine,
) -> Option<Delivery> {
    let mut result: Option<Delivery> = None;
    for clause in clauses(text) {
        let clause = clause.trim();
        let input: Vec<_> = words(clause).collect();
        let Some(first) = input.first() else { continue };
        if let Some(found) = result.as_mut() {
            if question_word(first) || first == "ask" || clause.ends_with('?') {
                found.question.extend(input);
            }
            continue;
        }
        if clause.starts_with(['"', '“', '‘', '\'', '(']) || question_word(first) {
            continue;
        }
        let split = input.iter().enumerate().skip(1).find_map(|(i, word)| {
            let tail = input.get(i + 1)?;
            (word == "and" && (tail == "ask" || question_word(tail))).then_some(i)
        });
        let (action, question) = match split {
            Some(i) => (&input[..i], &input[i + 1..]),
            None if clause.ends_with('?') => continue,
            None => (input.as_slice(), &[][..]),
        };
        let verb = if first == "i" {
            action.get(1)
        } else {
            action.first()
        };
        let direct = verb.is_some_and(|w| {
            matches!(
                w.as_str(),
                "show"
                    | "bring"
                    | "hand"
                    | "give"
                    | "read"
                    | "pass"
                    | "unfold"
                    | "present"
                    | "relay"
                    | "share"
                    | "deliver"
                    | "carry"
                    | "lay"
                    | "slide"
                    | "offer"
                    | "hold"
                    | "place"
                    | "put"
                    | "leave"
            )
        });
        let offering = starts(action, &["here", "is"])
            || starts(action, &["here", "s"])
            || starts(action, &["here", "are"]);
        let document = has_any(action, "handoff report note account terms finding evidence signed countersign permission approval instruction order plan proposal initials initialled initialed check");
        let document = document
            || recipe.declared_operations()
                && (proposal_copy(action) || has_any(action, "authorization directive"));
        if (direct || offering)
            && (!recipe.explicit_handoffs() || outward(action, offering, speaker_name, engine))
            && document
            && !future_or_conditional(action)
            && !negated(action, recipe)
        {
            result = Some(Delivery {
                document: action.to_vec(),
                question: question.to_vec(),
            });
        }
    }
    result
}

/// A keeper's account and a crew proposal may both be signed. Only the
/// proposal communicates the player's arrangement to an absent reader.
pub(super) fn proposal_copy(input: &[String]) -> bool {
    has_any(input, "proposal arrangement plan")
        || has_any(input, "proposed agreed") && has_any(input, "terms copy entry")
}

pub(super) fn availability(input: &[String]) -> bool {
    has_any(input, "away absent unavailable missing")
        || has_any(input, "cannot unable") && has_any(input, "come attend present found reach")
        || contains_text(input, "isn t here")
        || contains_text(input, "not here")
        || contains_text(input, "can t make it")
        || contains_text(input, "can t come")
}

pub(super) fn asks_reader(input: &[String], ask: bool) -> bool {
    ask && (availability(input)
        || has_any(input, "who whose which either anyone required requires require must allowed needs need only instead substitute replacement")
            && has_any(input, "initials initial sign signoff reader reading read reads countersign check witness"))
}

/// Directing a reader to do the work is different from asking whether their
/// signature would count or asking them to describe somebody else's check.
pub(super) fn requests_reading(input: &[String]) -> bool {
    let mut words = input;
    if let [modal, addressee, rest @ ..] = words {
        if matches!(modal.as_str(), "can" | "could" | "will" | "would") && addressee == "you" {
            words = rest;
        }
    }
    if words.first().is_some_and(|w| w == "please") {
        words = &words[1..];
    }
    matches!(words.first().map(String::as_str), Some("initial" | "initials" | "check" | "inspect"
        | "compare" | "read" | "countersign"))
        && has_any(words, "line entry book names slate slates proposal terms account arrangement record it this that these those")
        && !has_any(words, "whether unless if not never")
}

/// A substitution can be described through the person, their mark, or the
/// authority who can change the agreement. Short references have a subject
/// only when the listener heard the immediately preceding discussion.
pub(super) fn asks_about_substitution(input: &[String], previous_terms: bool) -> bool {
    let term = |names: &str| has_any(input, names);
    let phrase = |text: &str| contains_text(input, text);
    let mark = term("initial initials signature signatures sign reader witness reading");
    let substitution = term("replace replaces substitute substitution instead swap switch alternate equivalent count counts")
        || phrase("stand in") || phrase("fill in") || phrase("in place of");
    if substitution && (mark || previous_terms)
        || mark && term("yours mine suffice sufficient enough eligible valid")
        || term("handoff agreement terms reader")
            && term("amend amends change renegotiate appoint designate")
    {
        return true;
    }
    previous_terms
        && (matches!(input, [w] if matches!(w.as_str(), "why" | "who" | "how"))
            || input.len() <= 3 && (phrase("why not") || phrase("how so") || phrase("says who"))
            || term("who whom whose")
                && term("ask decide decides approve approves agree agrees permission")
            || term("amend change renegotiate") && term("it that them those")
            || phrase("up to you")
            || phrase("your call"))
}

pub(super) fn previous_reader_exchange(engine: &Engine, speaker: &str) -> bool {
    engine.receipts().last().is_some_and(|receipt| {
        receipt.events().iter().any(|event| event.witnesses().contains(speaker)
            && matches!(event.outcome(), Effect::CreatorDialogue(fx) if fx.gameplay.iter().any(|effect|
                matches!(effect.title.as_str(), "Reader terms explained" | "Reader terms not witnessed"
                    | "Signed handoff read" | "Named reader needed" | "Reader changed"))))
    })
}

/// Link to the local reading when the speaker learned the condition from a
/// document. Its original negotiation may have been private.
pub(super) fn witnessed_handoff(engine: &Engine, speaker: &str, since: u64) -> Option<u64> {
    engine
        .receipts()
        .iter()
        .rev()
        .flat_map(|r| r.events().iter().rev())
        .take_while(|e| e.sequence() >= since)
        .filter(|e| e.witnesses().contains(speaker))
        .find_map(|event| match event.outcome() {
            Effect::CreatorDialogue(fx)
                if fx.gameplay.iter().any(|g| {
                    matches!(
                        g.title.as_str(),
                        "Signed handoff read" | "Reader changed" | "Watch accepted"
                    )
                }) =>
            {
                Some(fx.source)
            }
            _ => None,
        })
}

/// Resolve the incoming party of a requested amendment. The outgoing party
/// in “replace A with B” or “B in A's place” must not be assigned by accident.
pub(super) fn replacement_reader(
    input: &[String],
    engine: &Engine,
    crew: &[String],
    authority: &str,
) -> Option<String> {
    let mut candidates = BTreeSet::new();
    for id in crew.iter().filter(|id| id.as_str() != authority) {
        let name: Vec<_> = words(&engine.state.actors.get(id)?.name).collect();
        for (index, token) in input.iter().enumerate() {
            if Some(token) != name.first() {
                continue;
            }
            let before = &input[..index];
            let after = &input[index
                + if input[index..].starts_with(&name) {
                    name.len()
                } else {
                    1
                }..];
            let replaces = starts(after, &["instead", "of"])
                || starts(after, &["in", "place", "of"])
                || starts(after, &["in"])
                    && after
                        .iter()
                        .skip(1)
                        .take(4)
                        .any(|w| matches!(w.as_str(), "place" | "stead"))
                || before.last().is_some_and(|s| s == "with") && has_any(before, "replace swap")
                || before.last().is_some_and(|s| s == "for") && has_any(before, "switch")
                || before
                    .last()
                    .is_some_and(|s| matches!(s.as_str(), "name" | "appoint" | "designate"))
                    && has_any(after, "replacement substitute reader");
            if replaces {
                candidates.insert(id.clone());
            }
        }
    }
    (candidates.len() == 1)
        .then(|| candidates.into_iter().next())
        .flatten()
}

pub(super) fn reader_remit(
    reader: Option<&str>,
    speaker: &str,
    keeper: &str,
    authority: &str,
) -> Option<String> {
    let named = reader?;
    let remit = if speaker == keeper {
        format!("I named {named} for the independent reading. Bring a replacement to me before anyone initials that line.")
    } else if speaker == authority {
        format!("I can authorize the entry once {named} reads it. {keeper} has to agree to a different reader first.")
    } else if speaker == named {
        format!("Yes, my initials count for this reading. {keeper} put my name on this copy and only {keeper} can change the reader. Show me the proposed arrangement and I'll check it against our copy.")
    } else {
        format!("My initials can't stand in for {named}'s. That's whose reading {keeper} signed for. Ask {keeper} to amend the handoff, or leave the entry open for {named}.")
    };
    Some(if speaker == authority {
        remit
    } else {
        format!("{remit} {authority} still has to authorize the entry.")
    })
}

pub(super) fn reader_answer(
    reader: Option<&str>,
    crew_names: &str,
    keeper: &str,
    authority: &str,
    unavailable: bool,
    conditional: bool,
) -> String {
    match reader {
        Some(name) => {
            let mut answer = format!("{keeper}'s handoff names {name} for the independent reading. Only {authority} can authorize the change.");
            if unavailable {
                answer.push_str(&format!(" {name} isn't here. Leave the entry open or take a different reader back to {keeper} for an amended handoff."));
            } else if conditional {
                answer.push_str(&format!(" If {name} is unavailable, the entry waits. {keeper} can agree to a replacement before anyone else initials it."));
            }
            answer
        }
        None => format!("The handoff doesn't name an individual reader. {crew_names} can check the entry. A particular reader would have to be agreed with {keeper}; {authority} still signs the decision."),
    }
}

/// An identified author's signature cannot substitute for another person's.
/// A bare "the signed instruction" refers to the actual instruction in this watch.
pub(super) fn compatible_source(
    engine: &Engine,
    input: &[String],
    expected: &str,
    kinds: &str,
) -> bool {
    for actor in engine.state.actors.values().filter(|a| a.name != expected) {
        let name: Vec<_> = words(&actor.name).collect();
        for i in 0..input.len() {
            if name.first() != input.get(i) {
                continue;
            }
            let width = if input[i..].starts_with(&name) {
                name.len()
            } else {
                1
            };
            let tail = &input[i + width..];
            if tail.first().is_some_and(|w| w == "s") {
                let document = tail.iter().skip(1).find(|w| {
                    !matches!(
                        w.as_str(),
                        "signed"
                            | "written"
                            | "amended"
                            | "initialled"
                            | "initialed"
                            | "independent"
                    )
                });
                if document.is_some_and(|w| kinds.split_whitespace().any(|kind| w == kind)) {
                    return false;
                }
            }
            if i >= 2
                && input[i - 1] == "by"
                && matches!(
                    input[i - 2].as_str(),
                    "signed" | "initialled" | "initialed" | "countersigned"
                )
                && has_any(&input[..i - 2], kinds)
            {
                return false;
            }
        }
    }
    true
}
