//! A physical destination can qualify a placement the creator already wrote.
//! It never turns a delivery, gift, or new use of an object into that deed.
use super::*;

pub(in crate::engine) fn placement(phrase: &str) -> bool {
    let mut terms = words(phrase);
    let first = terms.next();
    let verb = if first.as_deref() == Some("i") {
        terms.next()
    } else {
        first
    };
    matches!(
        verb.as_deref(),
        Some("pin" | "post" | "hang" | "mount" | "tack" | "affix" | "fasten" | "attach" | "paste")
    )
}

fn fixture(word: &str) -> bool {
    matches!(
        word,
        "board"
            | "wall"
            | "panel"
            | "frame"
            | "rack"
            | "rail"
            | "easel"
            | "screen"
            | "stand"
            | "door"
            | "hook"
            | "shelf"
            | "pole"
            | "window"
            | "fence"
            | "gate"
            | "post"
            | "case"
    )
}

fn anchored_sentence(
    line: &str,
    head: &str,
    room_name: &[String],
    unique_short_name: bool,
    public: bool,
) -> Option<Vec<String>> {
    let w: Vec<_> = words(line).collect();
    if w.iter().any(|t| {
        matches!(
            t.as_str(),
            "not"
                | "no"
                | "never"
                | "without"
                | "might"
                | "could"
                | "if"
                | "would"
                | "was"
                | "were"
        )
    }) {
        return None;
    }
    let position = w.iter().position(|t| {
        matches!(
            t.as_str(),
            "hangs" | "rests" | "stands" | "sits" | "mounted" | "fixed" | "bolted"
        )
    });
    if position.is_none() && !w.windows(2).any(|p| p[0] == "room" && p[1] == "on") {
        return None;
    }
    let anchored_room = position
        .and_then(|verb| w.get(verb + 1..))
        .and_then(|rest| {
            if rest.first().is_some_and(|p| {
                matches!(p.as_str(), "in" | "inside" | "at" | "outside" | "beyond")
            }) {
                Some(rest)
            } else {
                None
            }
        });
    if let Some([prep, room @ ..]) = anchored_room {
        if matches!(prep.as_str(), "outside" | "beyond") {
            return None;
        }
        let room = room.strip_prefix(&[String::from("the")]).unwrap_or(room);
        // Only the object of the location preposition binds the fixture.
        // "in the mill, across from the cottage" is not in the cottage.
        let end = room
            .iter()
            .position(|w| {
                matches!(
                    w.as_str(),
                    "across" | "opposite" | "beside" | "near" | "and" | "but" | "where" | "with"
                )
            })
            .unwrap_or(room.len());
        let located = &room[..end];
        if !(located == room_name
            || unique_short_name && located.len() == 1 && located.last() == room_name.last())
        {
            return None;
        }
    } else if public {
        // A public world sentence needs an explicit current-room binding.
        return None;
    }
    let mut labels = Vec::new();
    for (i, term) in w.iter().enumerate() {
        if term == &format!("{head}s")
            || term == head
                && i > 0
                && matches!(
                    w[i - 1].as_str(),
                    "other" | "another" | "second" | "third" | "each" | "either"
                )
        {
            labels.extend(["#multiple".into(), "#other".into()]);
            continue;
        }
        if term != head {
            continue;
        }
        if let Some(start) = (i.saturating_sub(4)..i)
            .rev()
            .find(|&j| matches!(w[j].as_str(), "the" | "this" | "a" | "an" | "one"))
        {
            let label = &w[start + 1..=i];
            if !label
                .iter()
                .any(|t| matches!(t.as_str(), "on" | "at" | "to" | "and" | "or" | "in"))
            {
                labels.push(label.join(" "));
            }
        }
    }
    Some(labels)
}

pub(super) fn assess(
    names: &Participants<'_>,
    origin: &crate::story_authoring::InitialWorldOriginV1,
    text: &str,
    trigger: &[&str],
    direct: &[&str],
) -> Option<Result<(), String>> {
    let Some([prep, target @ ..]) = direct.strip_prefix(trigger) else {
        return None;
    };
    if !matches!(*prep, "to" | "on" | "onto")
        || !matches!(text.trim().get(..2),Some(s) if s.eq_ignore_ascii_case("i "))
        || text
            .trim_end_matches(['.', '!'])
            .contains(['.', ',', '?', '!', ';', ':', '\n', '"', '“', '”'])
        || !trigger.first().is_some_and(|verb| placement(verb))
        || !(1..=3).contains(&target.len())
    {
        return None;
    }
    let head = *target.last().unwrap();
    if !fixture(head) {
        let named_person = origin.accepted.characters.iter().any(|character| {
            let name = words(&character.name).collect::<Vec<_>>();
            name.iter().map(String::as_str).eq(target.iter().copied())
                || target.len() == 1 && name.first().is_some_and(|n| n == head)
        });
        return named_person
            .then(|| Err("That is a person. Which surface do you want to use?".into()));
    }
    let Some(room) = names
        .location
        .rsplit('-')
        .next()
        .and_then(|i| i.parse::<usize>().ok())
        .and_then(|i| origin.accepted.locations.get(i))
    else {
        return None;
    };
    let room_name: Vec<_> = words(&room.name).collect();
    let unique_short_name = origin
        .accepted
        .locations
        .iter()
        .filter(|l| words(&l.name).last().as_ref() == room_name.last())
        .count()
        == 1;
    let mut candidates = BTreeSet::new();
    for line in room.description.split(['.', '!', '?', ';']) {
        candidates.extend(
            anchored_sentence(line, head, &room_name, unique_short_name, false)
                .into_iter()
                .flatten(),
        );
    }
    // Public initial world text may position a fixture more precisely than
    // the opening. Only use a fact known to both people and anchored here.
    let e = names.social.engine;
    if !room_name.is_empty() {
        for (id, fact) in &e.seed.facts {
            if !id.contains("-world-")
                || !fact.known_by.contains(names.player)
                || !fact.known_by.contains(names.listener)
            {
                continue;
            }
            for line in fact.proposition.split(['.', '!', '?', ';']) {
                candidates.extend(
                    anchored_sentence(line, head, &room_name, unique_short_name, true)
                        .into_iter()
                        .flatten(),
                );
            }
        }
    }
    let wanted = target.join(" ");
    let unspecified_multiple = candidates.remove("#multiple");
    candidates.remove("#other");
    let generic = candidates.remove(head);
    if target.len() == 1 && (unspecified_multiple || candidates.len() > 1) {
        let question = if candidates.len() == 2 {
            format!(
                "Which do you mean, the {}?",
                candidates.into_iter().collect::<Vec<_>>().join(" or the ")
            )
        } else {
            format!("Which {head} do you mean?")
        };
        return Some(Err(question));
    }
    let found = if target.len() > 1 {
        candidates.contains(&wanted)
    } else {
        generic || candidates.len() == 1
    };
    Some(if found {
        Ok(())
    } else {
        Err(format!(
            "I can't place the {wanted} here. Which surface do you mean?"
        ))
    })
}

/// Only complete the immediately preceding, engine-checked question. The saved
/// receipt supplies the deed, the two choices and the audience across a restart.
pub(super) fn answer(
    state: &mut CreatorState,
    origin: &crate::story_authoring::InitialWorldOriginV1,
    names: &Participants<'_>,
    text: &str,
    source: u64,
) -> Option<GameplayTurn> {
    let short = text
        .trim()
        .trim_end_matches(['.', '!'])
        .trim()
        .to_lowercase();
    if short.is_empty()
        || short.split_whitespace().count() > 5
        || !short
            .chars()
            .all(|c| c.is_alphabetic() || c == ' ' || c == '-')
    {
        return None;
    }
    let receipt = names.social.engine.records.last()?.receipt()?;
    let (original, speaker, audience) = receipt.request().intent.addressed_dialogue()?;
    if speaker != names.listener || audience != names.social.audience {
        return None;
    }
    let prior = receipt
        .events()
        .iter()
        .find_map(|event| match event.outcome() {
            Effect::CreatorDialogue(effects) => Some(effects),
            _ => None,
        })?;
    let change = prior.checked_action.as_ref()?;
    let (left, right) = prior.gameplay.iter().find_map(|effect| {
        (effect.kind == CreatorGameplayKind::Setback)
            .then_some(&effect.detail)?
            .strip_prefix("Which do you mean, the ")?
            .strip_suffix('?')?
            .split_once(" or the ")
    })?;
    let mut turn = GameplayTurn::dialogue(text, &words(text).collect::<Vec<_>>(), names.recipe);
    if matches!(
        short.as_str(),
        "cancel" | "never mind" | "nevermind" | "leave it" | "neither"
    ) {
        turn.checked_change = Some(change.clone());
        turn.setback("All right. We'll leave it where it is.", source);
        return Some(turn);
    }
    let choice = short.strip_prefix("the ").unwrap_or(&short);
    let mut matches = [left, right].into_iter().filter(|label| {
        *label == choice
            || choice.strip_suffix(" one").is_some_and(|adjective| {
                label
                    .rsplit_once(' ')
                    .is_some_and(|(modifiers, _)| modifiers == adjective)
            })
    });
    let selected = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let (prefix, generic_head) = original
        .trim()
        .trim_end_matches(['.', '!'])
        .trim_end()
        .rsplit_once(char::is_whitespace)?;
    if !fixture(&generic_head.to_lowercase())
        || !selected
            .split_whitespace()
            .last()?
            .eq_ignore_ascii_case(generic_head)
    {
        return None;
    }
    // Keep the original actor, verb, object and preposition. Recheck current
    // authority, destination, eligibility, commitments and one-time award.
    let deed = format!("{prefix} {selected}");
    let mut next = state.clone();
    if !resolve_checked_change(
        origin.creator_rules.as_ref()?,
        &mut next,
        origin,
        names,
        &deed,
        source,
        &mut turn,
    ) || turn.checked_change.as_ref() != Some(change)
    {
        return None;
    }
    *state = next;
    Some(turn)
}
