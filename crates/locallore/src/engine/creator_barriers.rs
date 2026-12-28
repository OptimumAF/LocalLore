use super::*;

// Read only the mutually observed, local setup. Plans, guesses and old NPC
// utterances do not establish a lock, its contents, or which key operates it.
#[derive(Clone, Debug)]
struct Barrier {
    name: String,
    initial: Work,
    key: Option<String>,
}

pub(super) fn verb(word: &str) -> Option<Work> {
    match word {
        "open" => Some(Work::Open),
        "close" | "shut" => Some(Work::Close),
        "unlock" => Some(Work::Unlock),
        "lock" | "relock" => Some(Work::Lock),
        _ => None,
    }
}

pub(super) fn is_transition(work: Work) -> bool {
    matches!(work, Work::Open | Work::Close | Work::Unlock | Work::Lock)
}

// Reject a claimed physical crossing on its own terms. The description may be
// the player's idea, so it cannot establish that this fixture actually exists.
fn obstruction(clause: &str) -> Option<String> {
    let physical = clause.trim();
    if physical.starts_with(['\'', '‘', '"', '“']) || physical.ends_with('?') {
        return None;
    }
    let unquoted = physical.split(['"', '“', '‘']).next()?;
    let tokens: Vec<_> = words(unquoted).collect();
    let through = tokens.iter().position(|w| w == "through")?;
    let before = &tokens[..through];
    if future_or_conditional(&tokens)
        || before.iter().any(|w| {
            [
                "say", "says", "said", "tell", "told", "ask", "imagine", "pretend", "describe",
                "heard", "never", "not", "cannot", "t",
            ]
            .contains(&w.as_str())
        })
    {
        return None;
    }
    // Require the crossing itself to involve a physical movement. Looking or
    // calling through a window can work even when the window is locked.
    const MOVEMENT: &[&str] = &[
        "wave", "waved", "reach", "reached", "push", "pushed", "put", "pass", "passed", "slide",
        "slid", "thrust", "stick", "stuck", "walk", "walked", "step", "stepped", "move", "moved",
        "go", "goes", "went", "run", "ran", "crawl", "crawled",
    ];
    let moving = before
        .iter()
        .rposition(|w| MOVEMENT.contains(&noun_key(w)))?;
    if before[moving..].iter().any(|w| {
        [
            "at", "to", "toward", "towards", "and", "then", "while", "can", "see", "look", "hear",
            "speak", "call", "shout", "sound",
        ]
        .contains(&w.as_str())
    }) {
        return None;
    }
    let mut object = tokens[through + 1..].iter().map(String::as_str).peekable();
    if object
        .peek()
        .is_some_and(|w| matches!(*w, "the" | "a" | "an" | "that" | "this"))
    {
        object.next();
    }
    let condition = object.next()?;
    if !matches!(
        condition,
        "locked" | "shut" | "closed" | "sealed" | "solid" | "bolted"
    ) {
        return None;
    }
    if object
        .peek()
        .is_some_and(|w| matches!(*w, "glass" | "wooden" | "steel" | "metal"))
    {
        object.next();
    }
    let fixture = object.next()?;
    matches!(
        fixture,
        "door" | "gate" | "window" | "shutter" | "hatch" | "panel" | "wall" | "pane"
    )
    .then(|| format!("{condition} {fixture}"))
}

pub(super) fn passage_constraint(
    original: &str,
    proposed_line: Option<&str>,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    if !recipe.situated_advice() {
        return None;
    }
    let fixture = clauses(original)
        .find_map(obstruction)
        .or_else(|| proposed_line.and_then(|line| clauses(line).find_map(obstruction)))?;
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.social_reply = true;
    turn.setback(
        &format!("For anything to pass through a {fixture}, we'd need an opening. Where could we try from this side?"),
        source,
    );
    Some(turn)
}

fn local_clauses<'a>(world: &'a SharedWorld<'_>) -> impl Iterator<Item = Vec<String>> + 'a {
    world.local_pickup_facts.iter().flatten().flat_map(|fact| {
        fact.split(['.', '!', '?', ';', ':', '\n'])
            .map(|line| words(line).collect())
    })
}

fn name(input: &[String]) -> Option<String> {
    let parts = match input.first().map(String::as_str) {
        Some("a" | "an" | "the" | "my" | "your") => &input[1..],
        _ => input,
    };
    (!parts.is_empty()
        && parts.len() <= 5
        && parts.iter().all(|w| {
            is_subject(w)
                && !matches!(
                    w.as_str(),
                    "is" | "might" | "says" | "not" | "would" | "if" | "unless" | "or"
                )
        }))
    .then(|| parts.join(" "))
}

fn held_contents(line: &[String]) -> Option<(String, String, Work)> {
    let at = line
        .iter()
        .position(|term| matches!(term.as_str(), "contains" | "holds"))?;
    let subject = line[..at]
        .strip_prefix(&["the".to_owned()])
        .or_else(|| line[..at].strip_prefix(&["a".to_owned()]))
        .unwrap_or(&line[..at]);
    let (state, fixture) = subject.split_first()?;
    let work = match state.as_str() {
        "locked" => Work::Lock,
        "closed" | "shut" => Work::Close,
        "open" => Work::Open,
        _ => return None,
    };
    Some((name(fixture)?, name(&line[at + 1..])?, work))
}

fn positioned_item(line: &[String]) -> Option<String> {
    let at = line
        .iter()
        .position(|term| matches!(term.as_str(), "hangs" | "lies" | "rests" | "sits"))?;
    let place = line.get(at + 1)?.as_str();
    if !matches!(
        place,
        "beside" | "on" | "by" | "against" | "near" | "from" | "under" | "in" | "inside"
    ) {
        return None;
    }
    if line.iter().any(|word| {
        matches!(
            word.as_str(),
            "attached"
                | "bolted"
                | "mounted"
                | "anchored"
                | "fixed"
                | "nailed"
                | "tied"
                | "chained"
        )
    }) {
        return None;
    }
    name(&line[..at])
}

pub(super) fn positioned_nouns(text: &str) -> BTreeSet<String> {
    let mut nouns = BTreeSet::new();
    for clause in text.split(['.', '!', '?', ';', ':']) {
        let line = words(clause).collect::<Vec<_>>();
        let mut add = |label: String| {
            if let Some(noun) = words(&label).last() {
                nouns.insert(noun_key(&noun).to_owned());
            }
        };
        if let Some(label) = positioned_item(&line) {
            add(label);
        }
        if let Some((fixture, item, _)) = held_contents(&line) {
            add(fixture);
            add(item);
        }
        // "The spool is locked in the chest" fixes both objects to this place.
        if let Some(at) = line.windows(3).position(|w| {
            w[0] == "is" && w[1] == "locked" && matches!(w[2].as_str(), "in" | "inside")
        }) {
            if let (Some(item), Some(fixture)) = (name(&line[..at]), name(&line[at + 3..])) {
                add(item);
                add(fixture);
            }
        }
    }
    nouns
}

pub(super) fn pickup_label(world: &SharedWorld<'_>, noun: &str) -> Option<String> {
    let labels = local_clauses(world)
        .filter_map(|line| {
            positioned_item(&line).or_else(|| held_contents(&line).map(|(_, item, _)| item))
        })
        .filter(|label| {
            label
                .split_whitespace()
                .last()
                .is_some_and(|last| noun_key(last) == noun)
        })
        .collect::<BTreeSet<_>>();
    (labels.len() == 1)
        .then(|| labels.into_iter().next())
        .flatten()
}

fn barriers(world: &SharedWorld<'_>) -> Vec<Barrier> {
    let clauses: Vec<_> = local_clauses(world).collect();
    let mut found = BTreeMap::new();
    for line in &clauses {
        if world.contained_custody {
            if let Some((label, _, initial)) = held_contents(line) {
                found.entry(label.clone()).or_insert(Barrier {
                    name: label,
                    initial,
                    key: None,
                });
            }
        }
        let Some(index) = line.iter().position(|term| term == "is") else {
            continue;
        };
        let Some(subject) = name(&line[..index]) else {
            continue;
        };
        let Some((state, rest)) = line[index + 1..].split_first() else {
            continue;
        };
        let initial = match state.as_str() {
            "open" | "ajar" => Work::Open,
            "closed" | "shut" | "unlocked" => Work::Close,
            "locked" => Work::Lock,
            _ => continue,
        };
        let key = match rest {
            [] => None,
            [with, key @ ..] if with == "with" && key.last().is_some_and(|w| w == "key") => {
                name(key)
            }
            _ => continue,
        };
        found.entry(subject.clone()).or_insert(Barrier {
            name: subject,
            initial,
            key,
        });
    }
    // A local access requirement establishes a barrier, but does not
    // put the required key in anyone's hands. Explicit state wins.
    if world.scoped_exclusions {
        for line in &clauses {
            let Some(i) = line.windows(4).position(|w| w == ["cannot", "be", "opened", "without"]) else {
                continue;
            };
            let Some(subject) = name(&line[..i]) else { continue };
            if matches!(&line[i + 4..], [key] if key == "key")
                || matches!(&line[i + 4..], [det, key] if matches!(det.as_str(), "its" | "a" | "the") && key == "key")
            {
                found.entry(subject.clone()).or_insert(Barrier {
                    name: subject,
                    initial: Work::Lock,
                    key: None,
                });
            }
        }
    }
    for line in &clauses {
        let Some(index) = line.iter().position(|term| term == "unlocks") else {
            continue;
        };
        if line[..index].last().is_none_or(|word| word != "key") {
            continue;
        }
        let Some(subject) = name(&line[index + 1..]) else {
            continue;
        };
        if let Some(barrier) = found.get_mut(&subject) {
            barrier.key = name(&line[..index]);
        }
    }
    found
        .into_values()
        .filter(|barrier| {
            !barrier
                .name
                .split_whitespace()
                .last()
                .is_some_and(|noun| world.remote_fixtures.contains(noun_key(noun)))
        })
        .collect()
}

fn same_name(known: &str, request: &str) -> bool {
    known == request
        || known
            .strip_suffix(request)
            .is_some_and(|prefix| prefix.ends_with(' '))
}

pub(super) fn mentions_fixture(world: &SharedWorld<'_>, input: &[String]) -> bool {
    barriers(world).iter().any(|b| {
        b.name
            .split_whitespace()
            .last()
            .is_some_and(|word| has(input, word))
    })
}

pub(super) fn loose_key_name(world: &SharedWorld<'_>, subject: &str) -> Option<String> {
    if subject != "key" {
        return None;
    }
    let keys: BTreeSet<_> = barriers(world).into_iter().filter_map(|b| b.key).collect();
    let mut present = keys.into_iter().filter(|key| {
        local_clauses(world).any(|line| {
            let Some(at) = line
                .iter()
                .position(|word| matches!(word.as_str(), "rests" | "lies" | "sits" | "is"))
            else {
                return false;
            };
            let label = line[..at].join(" ");
            same_name(&label, key)
        })
    });
    let key = present.next()?;
    present.next().is_none().then_some(key)
}

pub(super) fn action(
    work: Work,
    args: &[String],
    world: &SharedWorld<'_>,
    reference: Option<&Action>,
) -> Option<Action> {
    let end = args
        .iter()
        .position(|word| {
            (world.scoped_exclusions && word == "without") || matches!(
                word.as_str(),
                "with" | "using" | "so" | "before" | "then" | "and"
            )
        })
        .unwrap_or(args.len());
    let target = if matches!(&args[..end], [pronoun] if pronoun == "it") {
        reference?.subject.clone()
    } else {
        name(&args[..end])?
    };
    let mut found = barriers(world)
        .into_iter()
        .filter(|b| same_name(&b.name, &target)
            || world.scoped_exclusions && b.initial == Work::Lock
                && target.strip_prefix("locked ").is_some_and(|noun| same_name(&b.name, noun)));
    let barrier = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let tool = if args
        .get(end)
        .is_some_and(|word| matches!(word.as_str(), "using" | "with"))
    {
        Some(name(&args[end + 1..])?)
    } else {
        None
    };
    Some(Action {
        work,
        subject: barrier.name,
        half: false,
        destination: None,
        material: tool,
    })
}

fn current(barrier: &Barrier, state: &CreatorState, names: &Participants<'_>) -> Work {
    state
        .work
        .iter()
        .filter(|record| {
            record.location.as_deref() == Some(names.location)
                && record.name == barrier.name
                && is_transition(record.work)
        })
        .max_by_key(|record| record.source)
        .map_or(barrier.initial, |record| record.work)
}

fn description(work: Work) -> &'static str {
    match work {
        Work::Open => "open",
        Work::Lock => "locked",
        _ => "closed and unlocked",
    }
}

pub(super) fn observed_condition(
    state: &CreatorState,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    target: &str,
) -> Option<String> {
    let mut matching = barriers(world)
        .into_iter()
        .filter(|b| same_name(&b.name, target));
    let barrier = matching.next()?;
    if matching.next().is_some() {
        return None;
    }
    let status = current(&barrier, state, names);
    let mut detail = format!("The {} is {}.", barrier.name, description(status));
    if status == Work::Lock {
        if let Some(key) = barrier.key {
            detail.push_str(&format!(" The {key} fits its lock."));
        }
    }
    Some(detail)
}

pub(super) fn condition(action: &Action) -> String {
    format!("The {} is {}.", action.subject, description(action.work))
}

fn contains_item(world: &SharedWorld<'_>, barrier: &Barrier, item: &str) -> bool {
    local_clauses(world).any(|line| {
        if world.contained_custody
            && held_contents(&line).is_some_and(|(fixture, object, _)| {
                fixture == barrier.name && same_name(&object, item)
            })
        {
            return true;
        }
        let Some(at) = line
            .iter()
            .position(|word| matches!(word.as_str(), "inside" | "in"))
        else {
            return false;
        };
        let Some(place) = name(&line[at + 1..]) else {
            return false;
        };
        let Some((verb, subject)) = line[..at].split_last() else {
            return false;
        };
        place == barrier.name
            && matches!(verb.as_str(), "is" | "lies" | "rests" | "sits")
            && subject.last().is_some_and(|noun| noun_key(noun) == item)
    })
}

fn carried(
    world: &SharedWorld<'_>,
    names: &Participants<'_>,
    state: &CreatorState,
    key: &str,
) -> bool {
    world.items.iter().any(|item| {
        let label = words(item).collect::<Vec<_>>().join(" ");
        label == key
            && !state.custody.iter().any(|held| {
                (held.display_name.eq_ignore_ascii_case(&label)
                    || held.subject == label.split_whitespace().last().unwrap_or_default())
                    && (held.quantity == 0
                        || held.holder_id != names.player
                        || held.allocation.starts_with("Supporting "))
            })
    })
}

pub(super) fn resistance(
    state: &CreatorState,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    action: &Action,
) -> Option<String> {
    if !is_transition(action.work)
        && !matches!(
            action.work,
            Work::Pickup | Work::Recover | Work::Entrust | Work::Carry | Work::Use | Work::Inspect
        )
    {
        return None;
    }
    let local = barriers(world);
    if !is_transition(action.work) {
        // Removing an item changes which side of the barrier it is on.
        if state
            .custody
            .iter()
            .any(|held| same_name(&action.subject, &held.subject) && held.quantity > 0)
        {
            return None;
        }
        let latest_placement = state
            .placements
            .iter()
            .filter(|placed| {
                same_name(&placed.name, &action.subject) || same_name(&action.subject, &placed.name)
            })
            .max_by_key(|placed| placed.source);
        let container = local.iter().find(|b| {
            current(b, state, names) != Work::Open
                && latest_placement.map_or_else(
                    || {
                        contains_item(
                            world,
                            b,
                            action.subject.split_whitespace().last().unwrap_or_default(),
                        )
                    },
                    |placed| placed.location == b.name,
                )
        })?;
        return Some(format!(
            "The {} is inside the {}. Open it first.",
            action.subject, container.name
        ));
    }
    let barrier = local.iter().find(|b| b.name == action.subject)?;
    let before = current(barrier, state, names);
    let label = &barrier.name;
    if state.work.len() >= 64
        && !state.work.iter().any(|w| {
            w.listener == names.listener
                && w.location.as_deref() == Some(names.location)
                && w.name == *label
                && is_transition(w.work)
        })
    {
        return Some("There's no room to save another change here.".into());
    }
    match (action.work, before) {
        (Work::Open, Work::Lock) => Some(format!(
            "The {label} won't open while it's locked. {}",
            barrier.key.as_ref().map_or_else(
                || "Find out which key fits.".to_owned(),
                |key| format!("You'll need the {key}.")
            )
        )),
        (Work::Lock, Work::Open) => Some(format!(
            "Close the {label} first. The lock won't catch while it's open."
        )),
        (Work::Unlock, Work::Close | Work::Open | Work::Unlock)
        | (Work::Close, Work::Unlock | Work::Lock) => {
            Some(format!("The {label} is already {}.", description(before)))
        }
        (want, known) if want == known => {
            Some(format!("The {label} is already {}.", description(before)))
        }
        (Work::Lock | Work::Unlock, _) => {
            // Trying a physically held key against a single local lock is an
            // action. A read-only inquiry never infers that the key fits.
            let tried_key =
                if world.contained_custody && local.len() == 1 && action.material.is_some() {
                    pickup_label(world, "key").filter(|key| {
                        action
                            .material
                            .as_ref()
                            .is_some_and(|tool| same_name(key, tool))
                    })
                } else {
                    None
                };
            let Some(key) = barrier.key.as_ref().or(tried_key.as_ref()) else {
                return Some(format!("I don't know which key fits the {label}."));
            };
            if let Some(tool) = action
                .material
                .as_ref()
                .filter(|tool| !same_name(key, tool))
            {
                Some(format!(
                    "The {tool} doesn't fit. This lock takes the {key}."
                ))
            } else if !carried(world, names, state, key) && barrier.key.is_none() {
                Some(format!(
                    "Take the {key} first. Then you can try it in the {label}."
                ))
            } else if !carried(world, names, state, key) {
                Some(format!(
                    "The {key} fits the {label}. You'll need it in your hand to turn the lock."
                ))
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn inquire(
    state: &CreatorState,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    turn: &mut GameplayTurn,
    source: u64,
) -> bool {
    if !text.trim_end().ends_with('?')
        || !input.iter().any(|term| {
            matches!(
                term.as_str(),
                "open" | "locked" | "unlock" | "shut" | "closed" | "key"
            )
        })
    {
        return false;
    }
    let local = barriers(world);
    let mut relevant = local
        .iter()
        .filter(|barrier| arrangement::mentions(input, &barrier.name));
    let Some(barrier) = relevant.next() else {
        return false;
    };
    if relevant.next().is_some() {
        return false;
    }
    let status = current(barrier, state, names);
    let mut reply = format!("The {} is {}.", barrier.name, description(status));
    if status == Work::Lock || has(input, "key") {
        if let Some(key) = &barrier.key {
            reply.push_str(&format!(" The {key} fits its lock."));
        }
    }
    turn.record(
        CreatorGameplayKind::Lead,
        "Observed condition",
        &reply,
        source,
        None,
    );
    turn.reply = Some(reply);
    turn.quiet_rules = true;
    turn.ending_text = None;
    true
}
