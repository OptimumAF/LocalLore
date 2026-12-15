use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorPractice {
    pub name: String,
    pub teacher: String,
    pub teacher_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    pub source: u64,
    pub activities: Vec<PracticeActivity>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PracticeActivity {
    kind: PracticeKind,
    actor: String,
    actor_id: String,
    purpose: String,
    source: u64,
    #[serde(skip)]
    location: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum PracticeKind {
    Applied,
    Shared,
    PerformedByCompanion,
}

struct Lesson {
    name: String,
    purpose: Option<String>,
    instruction: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RequestKind {
    Learn,
    Apply,
    Share,
    Delegate,
}

fn subject(input: &[String]) -> &[String] {
    match input {
        [first, rest @ ..] if matches!(first.as_str(), "the" | "a" | "an" | "your") => rest,
        _ => input,
    }
}

fn technique_tail<'a>(input: &'a [String], name: &str) -> Option<&'a [String]> {
    let input = if starts(input, &["how", "to"]) {
        &input[2..]
    } else if starts(input, &["to"]) {
        &input[1..]
    } else {
        input
    };
    let input = subject(input);
    let name = words(name).collect::<Vec<_>>();
    let meaningful = name
        .split_last()
        .filter(|(last, earlier)| !earlier.is_empty() && is_technique_marker(last))
        .map_or(name.as_slice(), |(_, earlier)| earlier);
    let (written, rest) = input.split_at_checked(meaningful.len())?;
    if meaningful.is_empty()
        || !written
            .iter()
            .zip(meaningful)
            .all(|(written, expected)| noun_key(written) == noun_key(expected))
    {
        return None;
    }
    let rest = match rest {
        [marker, rest @ ..] if is_technique_marker(marker) => rest,
        _ => rest,
    };
    match rest {
        [] => Some(rest),
        [filler] if matches!(filler.as_str(), "please" | "again" | "here" | "now") => Some(&[]),
        [preposition, _, ..]
            if matches!(preposition.as_str(), "to" | "for" | "with" | "on" | "from") =>
        {
            Some(rest)
        }
        _ => None,
    }
}

fn is_technique_marker(word: &str) -> bool {
    matches!(
        word,
        "technique" | "method" | "trick" | "drill" | "pattern" | "practice"
    )
}

fn lesson(line: &str, teacher: &[String], is_persona: bool) -> Option<Lesson> {
    let (description, instruction) = line
        .split_once(':')
        .map_or((line, None), |(name, instruction)| {
            (name, Some(compact(instruction)))
        });
    let input = words(description).collect::<Vec<_>>();
    let input = if let Some(rest) = input.strip_prefix(teacher) {
        rest
    } else if is_persona {
        input
            .first()
            .filter(|word| matches!(word.as_str(), "he" | "she" | "they"))
            .map_or(input.as_slice(), |_| &input[1..])
    } else {
        return None;
    };
    if ["not", "never", "secret", "won", "cannot", "if"]
        .iter()
        .any(|term| has(input, term))
    {
        return None;
    }

    let skill = [
        &["can", "teach", "you"][..],
        &["can", "teach"][..],
        &["teaches"][..],
        &["shows", "how", "to"][..],
        &["knows", "how", "to"][..],
        &["specializes", "in"][..],
        &["is", "trained", "in"][..],
        &["practices"][..],
        &["uses"][..],
    ]
    .into_iter()
    .find_map(|prefix| starts(input, prefix).then(|| &input[prefix.len()..]))
    .or_else(|| {
        // Occupation descriptions often subordinate the actual skill to "who".
        let who = input.iter().position(|word| word == "who")?;
        let method = &input[who + 1..];
        method.iter().any(|word| word == "by").then_some(method)
    })?;

    let (name, purpose) = if let Some(by) = skill.iter().position(|word| word == "by") {
        (&skill[by + 1..], Some(skill[..by].join(" ")))
    } else {
        let separator = skill
            .iter()
            .position(|word| matches!(word.as_str(), "for" | "to"));
        if let Some(separator) = separator.filter(|index| *index > 0 && *index + 1 < skill.len()) {
            (&skill[..separator], Some(skill[separator + 1..].join(" ")))
        } else {
            (skill, None)
        }
    };
    let name = subject(name);
    if !(1..=8).contains(&name.len())
        || name.iter().all(|word| is_technique_marker(word))
        || ["and", "or", "about", "my", "you", "them"]
            .iter()
            .any(|term| has(name, term))
        || name.last().is_some_and(|word| word == "how")
    {
        return None;
    }
    // A plain inventory reference is not necessarily a teachable method.
    if starts(input, &["uses"])
        && purpose.is_none()
        && !name.iter().any(|word| is_technique_marker(word))
    {
        return None;
    }
    Some(Lesson {
        name: name.join(" "),
        purpose,
        instruction: instruction.filter(|line| !line.is_empty()),
    })
}

fn requested_operation<'a>(input: &'a [String], speaker: &str) -> Option<&'a [String]> {
    let input = direct_tokens(input);
    let [first, rest @ ..] = input else {
        return None;
    };
    let operation = match first.as_str() {
        "please" => rest,
        "can" | "could" | "would" | "will" if starts(rest, &["you"]) => &rest[1..],
        "ask" | "have" | "get" => {
            let name = words(speaker).collect::<Vec<_>>();
            let rest = rest.strip_prefix(name.as_slice())?;
            if first == "have" {
                rest
            } else if starts(rest, &["to"]) {
                &rest[1..]
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(if starts(operation, &["please"]) {
        &operation[1..]
    } else {
        operation
    })
}

fn delegated_terms<'a>(input: &'a [String], speaker: &str) -> Option<&'a [String]> {
    let operation = requested_operation(input, speaker)?;
    let (verb, mut terms) = operation.split_first()?;
    if !matches!(
        verb.as_str(),
        "apply" | "use" | "try" | "practice" | "perform" | "demonstrate"
    ) {
        return None;
    }
    while let Some((last, rest)) = terms.split_last() {
        if !matches!(last.as_str(), "here" | "now" | "yourself" | "please") {
            break;
        }
        terms = rest;
    }
    Some(terms)
}

fn request<'a>(
    input: &'a [String],
    speaker: &str,
    delegate: bool,
) -> Option<(RequestKind, &'a [String])> {
    if delegate {
        if let Some(terms) = delegated_terms(input, speaker) {
            return Some((RequestKind::Delegate, terms));
        }
    }
    let input = match input {
        [modal, actor, verb, ..]
            if matches!(modal.as_str(), "can" | "could" | "may")
                && actor == "i"
                && verb == "learn" =>
        {
            &input[2..]
        }
        [modal, actor, verb, object, ..]
            if matches!(modal.as_str(), "can" | "could" | "will" | "would")
                && actor == "you"
                && matches!(verb.as_str(), "teach" | "show")
                && object == "me" =>
        {
            &input[2..]
        }
        [please, rest @ ..] if please == "please" => rest,
        _ => input,
    };
    let input = direct_tokens(input);
    let (command, rest) = input.split_first()?;
    let (kind, terms) = match (command.as_str(), rest) {
        ("teach" | "show", [me, terms @ ..]) if me == "me" => (RequestKind::Learn, terms),
        ("learn", terms) => (RequestKind::Learn, terms),
        ("apply" | "use" | "try" | "practice" | "perform" | "demonstrate", terms) => {
            (RequestKind::Apply, terms)
        }
        ("teach" | "show", [you, terms @ ..]) if you == "you" => (RequestKind::Share, terms),
        ("teach" | "show", rest) => {
            let name = words(speaker).collect::<Vec<_>>();
            (RequestKind::Share, rest.strip_prefix(name.as_slice())?)
        }
        ("pass", [on, terms @ ..]) if on == "on" => (RequestKind::Share, terms),
        ("share" | "pass", terms) => (RequestKind::Share, terms),
        _ => return None,
    };
    Some((kind, terms))
}

fn is_request_about_learning(input: &[String]) -> bool {
    (has(input, "what") || has(input, "which"))
        && ["learn", "teach", "technique", "method", "skill"]
            .iter()
            .any(|word| has(input, word))
}

fn words_for_match(text: &str) -> Vec<String> {
    words(text)
        .filter(|word| {
            !matches!(
                word.as_str(),
                "the"
                    | "a"
                    | "an"
                    | "of"
                    | "to"
                    | "at"
                    | "in"
                    | "with"
                    | "using"
                    | "for"
                    | "how"
                    | "by"
                    | "on"
                    | "is"
                    | "use"
                    | "technique"
                    | "method"
                    | "skill"
            )
        })
        .collect()
}

fn anchored(world: &SharedWorld<'_>, purpose: &str) -> bool {
    let terms = words_for_match(purpose);
    let targets = if terms.len() > 1 { &terms[1..] } else { &terms };
    let facts = world.local_pickup_facts.as_ref().unwrap_or(&world.facts);
    !targets.is_empty()
        && facts
            .iter()
            .filter(|fact| !fact.starts_with("Character "))
            .flat_map(|fact| fact.split(['.', '!', '?', ';']))
            .chain(world.items.iter().map(String::as_str))
            .map(words_for_match)
            .any(|fact| {
                targets
                    .iter()
                    .all(|target| fact.iter().any(|word| noun_key(word) == noun_key(target)))
            })
}

fn addresses_current(input: &[String], speaker: &str) -> bool {
    matches!(input, [you] if you == "you") || words(speaker).eq(input.iter().cloned())
}

fn meaning(word: &str) -> &str {
    let word = noun_key(word);
    word.strip_suffix("ing")
        .filter(|stem| stem.len() >= 3)
        .unwrap_or(word)
        .trim_end_matches('e')
}

fn same_term(left: &str, right: &str, outcome_requests: bool) -> bool {
    if meaning(left) == meaning(right) {
        return true;
    }
    if !outcome_requests {
        return false;
    }
    // English allows both keeping and dropping the silent e in some gerunds.
    // Compare the two attested spellings against the actual requested verb.
    [(left, right), (right, left)]
        .into_iter()
        .any(|(form, base)| {
            form.strip_suffix("ing").is_some_and(|stem| {
                stem.len() >= 2 && (stem == base || base.strip_suffix('e') == Some(stem))
            })
        })
}

fn applicable(
    tail: &[String],
    kind: RequestKind,
    purpose: &str,
    speaker: &str,
    outcome_requests: bool,
) -> bool {
    let [preposition, target @ ..] = tail else {
        return true;
    };
    if addresses_current(target, speaker) {
        return match kind {
            RequestKind::Learn => preposition == "from",
            _ => matches!(preposition.as_str(), "to" | "with"),
        };
    }
    if kind == RequestKind::Learn || preposition == "from" || preposition == "with" {
        return false;
    }
    let target = words_for_match(&target.join(" "));
    let purpose = words_for_match(purpose);
    !target.is_empty()
        && target.len() <= purpose.len()
        && target
            .iter()
            .rev()
            .zip(purpose.iter().rev())
            .all(|(a, b)| same_term(a, b, outcome_requests))
}

// A lesson about calibrating a station clock can transfer to a tower clock.
// Both the operation and class of object have to match. The new object itself
// must be visible here; a player's description cannot create it.
fn related_task(
    world: &SharedWorld<'_>,
    tail: &[String],
    purpose: &str,
    outcome_requests: bool,
) -> Option<String> {
    let [preposition, rest @ ..] = tail else {
        return None;
    };
    if !matches!(preposition.as_str(), "to" | "for") {
        return None;
    }
    let proposed = rest.join(" ");
    let terms = words_for_match(&proposed);
    let taught = words_for_match(purpose);
    let (action, object) = terms.split_first()?;
    let (original, original_object) = taught.split_first()?;
    if !same_term(action, original, outcome_requests)
        || object.len() < 2
        || object.len() > 5
        || object.last().map(|word| noun_key(word))
            != original_object.last().map(|word| noun_key(word))
        || object == original_object
    {
        return None;
    }
    let visible = world.local_pickup_facts.as_ref()?;
    visible
        .iter()
        .filter(|fact| !fact.starts_with("Character "))
        .flat_map(|fact| fact.split(['.', '!', '?', ';']))
        .chain(world.items.iter().map(String::as_str))
        .any(|fact| {
            words_for_match(fact).windows(object.len()).any(|window| {
                window
                    .iter()
                    .zip(object)
                    .all(|(seen, sought)| noun_key(seen) == noun_key(sought))
            })
        })
        .then_some(proposed)
}

fn active_goal_for(
    state: &CreatorState,
    speaker: &str,
    kind: RequestKind,
    name: &str,
    purpose: &str,
    recipe: CreatorRecipe,
) -> bool {
    let delegate = recipe.negotiation();
    state.goal.as_ref().is_some_and(|goal| {
        if goal.status != CreatorGoalStatus::Active {
            return false;
        }
        // A player can name the result they want before they learn the method
        // or choose who will carry it out.
        if delegate && matches!(kind, RequestKind::Apply | RequestKind::Delegate) {
            let task = words_for_match(purpose);
            let objective = words_for_match(&goal.title);
            if task.len() >= 2
                && task.len() == objective.len()
                && task.iter().zip(objective).all(|(expected, wanted)| {
                    same_term(expected, &wanted, recipe.outcome_requests())
                })
            {
                return true;
            }
        }
        request(&words(&goal.title).collect::<Vec<_>>(), speaker, delegate).is_some_and(
            |(action, terms)| {
                action == kind
                    && (technique_tail(terms, name).or_else(|| technique_tail(terms, purpose)))
                        .is_some_and(|tail| {
                            applicable(tail, kind, purpose, speaker, recipe.outcome_requests())
                        })
            },
        )
    })
}

fn complete(state: &mut CreatorState, turn: &mut GameplayTurn, source: u64) {
    if let Some(goal) = &mut state.goal {
        goal.status = CreatorGoalStatus::Completed;
        goal.source = source;
        turn.record(
            CreatorGameplayKind::GoalCompleted,
            "Goal completed",
            &goal.title,
            source,
            None,
        );
    }
}

fn ready(turn: &mut GameplayTurn, kind: CreatorInputKind) {
    turn.input_kind = kind;
    turn.quiet_rules = true;
    turn.ending_text = None;
}

fn purpose_phrase(recipe: CreatorRecipe, known: &CreatorPractice, purpose: &str) -> String {
    let transferred = known
        .purpose
        .as_deref()
        .is_some_and(|original| original != purpose);
    let infinitive = transferred
        && words(purpose)
            .next()
            .is_some_and(|verb| !verb.ends_with("ing"));
    let prep = if recipe.outcome_requests() && infinitive {
        "to"
    } else {
        "for"
    };
    format!("{prep} {purpose}")
}

// A player may ask for the result rather than knowing how the listener will
// achieve it. Match only acquired practices and an explicit operation plus
// object. The ordinary practice resolver still checks knowledge and location.
fn result_request<'a>(input: &'a [String], speaker: &str) -> Option<(Vec<String>, &'a [String])> {
    let operation = requested_operation(input, speaker)?;
    let split = operation
        .iter()
        .position(|w| w == "without")
        .unwrap_or(operation.len());
    let (mut task, qualifier) = operation.split_at(split);
    let excluded = subject(qualifier.get(1..).unwrap_or_default());
    if !qualifier.is_empty() && (excluded.is_empty() || excluded.len() > 5) {
        return None;
    }
    while task
        .last()
        .is_some_and(|w| matches!(w.as_str(), "here" | "now" | "yourself" | "please"))
    {
        task = &task[..task.len() - 1];
    }
    if task.len() < 2
        || task.len() > 10
        || input.iter().any(|w| {
            matches!(
                w.as_str(),
                "and" | "pretend" | "maybe" | "wouldn" | "couldn" | "shouldn"
            )
        })
    {
        return None;
    }
    let mut target = vec!["to".into()];
    target.extend_from_slice(task);
    Some((target, excluded))
}

#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn resolve(
    state: &mut CreatorState,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    persona: Option<&str>,
    text: &str,
    input: &[String],
    turn: &mut GameplayTurn,
    source: u64,
) -> bool {
    if text.trim_start().starts_with(['"', '“', '\'', '`', '('])
        || negated(input, names.recipe)
        || ["if", "unless", "or", "whether"]
            .iter()
            .any(|word| has(input, word))
    {
        return false;
    }

    let teacher = words(names.speaker_name).collect::<Vec<_>>();
    let teacher = teacher.as_slice();
    let lessons = || {
        persona
            .into_iter()
            .map(|line| (line, true))
            .chain(
                world
                    .facts
                    .iter()
                    .filter(|fact| !fact.starts_with("Character "))
                    .map(|fact| (*fact, false)),
            )
            .flat_map(|(text, is_persona)| {
                text.split(['.', '!', '?', ';', '\n'])
                    .filter_map(move |line| lesson(line, teacher, is_persona))
            })
    };

    let goal = goal_start(text, input);
    let terms = goal.as_ref().map_or(input, |(_, start)| &input[*start..]);
    let delegate = names.recipe.negotiation();
    let mut command = request(terms, names.speaker_name, delegate);
    if names.recipe.outcome_requests() {
        if let Some((kind @ (RequestKind::Learn | RequestKind::Share), terms)) = command {
            if starts(terms, &["how", "to", "use"]) || starts(terms, &["how", "to", "apply"]) {
                command = Some((kind, &terms[3..]));
            }
        }
    }
    let open_lesson = command.is_some_and(|(kind, terms)| {
        kind == RequestKind::Learn
            && (terms.is_empty()
                || matches!(terms, [word] if matches!(word.as_str(), "something" | "anything")))
    });
    if (command.is_none() && is_request_about_learning(input)) || open_lesson {
        let Some(lesson) = lessons().next() else {
            return false;
        };
        let detail = format!(
            "I can teach you {}. Ask me to show you and we'll go through it together.",
            lesson.name
        );
        ready(turn, CreatorInputKind::Dialogue);
        turn.record(
            CreatorGameplayKind::Lead,
            "Lesson available",
            &detail,
            source,
            None,
        );
        turn.reply = Some(detail);
        return true;
    }

    if command.is_none() && starts(input, &["how", "do", "you"]) {
        let action = &input[3..];
        if lessons().any(|known| technique_tail(action, &known.name).is_some()) {
            command = Some((RequestKind::Learn, action));
        }
    }
    if command.is_none() && text.trim_end().ends_with('?') && has(input, "remember") {
        let memory = state.practice.iter().find_map(|known| {
            let words = words(&known.name).collect::<Vec<_>>();
            if !input.windows(words.len()).any(|window| window == words) {
                return None;
            }
            if let Some(activity) = known
                .activities
                .iter()
                .rev()
                .find(|activity| activity.actor_id == names.listener)
            {
                let target = purpose_phrase(names.recipe, known, &activity.purpose);
                return Some(match activity.kind {
                    PracticeKind::Applied => {
                        format!("I remember seeing you use {} {target}.", known.name)
                    }
                    PracticeKind::Shared => format!(
                        "You showed me how to use {} {target}. I remember how we did it.",
                        known.name
                    ),
                    PracticeKind::PerformedByCompanion => {
                        format!("I used {} myself {target}. You were there.", known.name)
                    }
                });
            }
            (known.teacher_id == names.listener)
                .then(|| format!("We went through {} together when I taught you.", known.name))
        });
        if let Some(memory) = memory {
            ready(turn, CreatorInputKind::Dialogue);
            turn.reply = Some(memory);
            return true;
        }
    }
    let outcome = if names.recipe.outcome_requests() && command.is_none() && goal.is_none() {
        result_request(input, names.speaker_name)
    } else {
        None
    };
    let mut result_match = None;
    if let Some((tail, excluded)) = &outcome {
        let mut matches = Vec::new();
        let mut forbidden = false;
        let mut unseen = false;
        let requested = words_for_match(&tail[1..].join(" "));
        for (index, known) in state.practice.iter().enumerate() {
            let Some(purpose) = &known.purpose else {
                continue;
            };
            let taught = words_for_match(purpose);
            let same_task = requested.len() >= 2
                && requested.len() == taught.len()
                && requested
                    .iter()
                    .zip(&taught)
                    .all(|(a, b)| same_term(a, b, true))
                && anchored(world, purpose);
            if !same_task && related_task(world, tail, purpose, true).is_none() {
                unseen |= requested.len() >= 2
                    && taught.len() >= 2
                    && same_term(&requested[0], &taught[0], true)
                    && requested.last().map(|w| noun_key(w)) == taught.last().map(|w| noun_key(w));
                continue;
            }
            if !excluded.is_empty()
                && excluded
                    .iter()
                    .any(|term| words(&known.name).any(|part| noun_key(&part) == noun_key(term)))
            {
                forbidden = true;
                continue;
            }
            matches.push(index);
        }
        if matches
            .iter()
            .any(|&i| knows_practice(&state.practice[i], names.listener))
        {
            matches.retain(|&i| knows_practice(&state.practice[i], names.listener));
        }
        match matches.as_slice() {
            [index] => {
                command = Some((RequestKind::Delegate, tail));
                result_match = Some((*index, tail.as_slice()));
            }
            [first, second, ..] => {
                ready(turn, CreatorInputKind::Dialogue);
                let reply = if knows_practice(&state.practice[*first], names.listener) {
                    format!(
                        "I could use {} or {}. Which approach do you want me to take?",
                        state.practice[*first].name, state.practice[*second].name
                    )
                } else {
                    "I haven't learned how to do that. Which method can you show me?".into()
                };
                turn.reply = Some(reply);
                return true;
            }
            [] if forbidden => {
                ready(turn, CreatorInputKind::Dialogue);
                turn.setback("That rules out the method we have for this. Is there another way you can show me?",source);
                return true;
            }
            [] if unseen => {
                ready(turn, CreatorInputKind::Dialogue);
                turn.setback(
                    "Where can we do that? Show me what we're working on here first.",
                    source,
                );
                return true;
            }
            [] => {}
        }
    }
    let Some((kind, terms)) = command else {
        return false;
    };

    let named_lesson = || {
        let mut matches = lessons().filter(|lesson| {
            let purpose = lesson.purpose.as_deref().unwrap_or(&lesson.name);
            technique_tail(terms, &lesson.name)
                .or_else(|| technique_tail(terms, purpose))
                .is_some_and(|tail| {
                    applicable(
                        tail,
                        RequestKind::Learn,
                        purpose,
                        names.speaker_name,
                        names.recipe.outcome_requests(),
                    )
                })
        });
        let first = matches.next()?;
        matches
            .all(|lesson| lesson.name == first.name)
            .then_some(first)
    };
    let mut known_matches = state
        .practice
        .iter()
        .enumerate()
        .filter_map(|(index, known)| {
            let tail = technique_tail(terms, &known.name)
                .or_else(|| technique_tail(terms, known.purpose.as_deref()?))
                .or_else(|| {
                    let [that, method, tail @ ..] = terms else {
                        return None;
                    };
                    (kind == RequestKind::Delegate
                        && matches!(that.as_str(), "that" | "the")
                        && is_technique_marker(method)
                        && known.activities.iter().any(|prior| {
                            prior.kind == PracticeKind::Shared && prior.actor_id == names.listener
                        }))
                    .then_some(tail)
                })?;
            Some((index, tail))
        });
    let known_match = result_match.or_else(|| {
        known_matches
            .next()
            .filter(|_| known_matches.next().is_none())
    });
    let lesson = (kind == RequestKind::Learn).then(named_lesson).flatten();
    let explicit = terms.iter().any(|word| is_technique_marker(word))
        || direct_tokens(input)
            .first()
            .is_some_and(|word| matches!(word.as_str(), "demonstrate" | "practice"));
    if lesson.is_none()
        && known_match.is_none()
        && !explicit
        && (kind != RequestKind::Learn || !terms.is_empty() && !lessons().any(|_| true))
    {
        return false;
    }

    if let Some((title, _)) = goal {
        let lead = match (kind, known_match) {
            (RequestKind::Learn, _) => {
                format!("What would you like me to show you first so you can {title}?")
            }
            (RequestKind::Delegate, Some((index, _))) => {
                let known = &state.practice[index];
                if knows_practice(known, names.listener) {
                    format!("I know {}. Tell me when you want me to use it.", known.name)
                } else {
                    "You'll have to show me how before you leave it to me.".into()
                }
            }
            (_, Some((index, _))) => {
                let known = &state.practice[index];
                format!("How do you want to put {} to work here?", known.name)
            }
            _ => "Who might be able to teach you the technique you need?".into(),
        };
        ready(turn, CreatorInputKind::Dialogue);
        if state
            .goal
            .as_ref()
            .is_none_or(|goal| goal.title != title || goal.status != CreatorGoalStatus::Active)
        {
            turn.record(
                CreatorGameplayKind::GoalStarted,
                "Goal set",
                &title,
                source,
                None,
            );
            state.goal = Some(CreatorGoal {
                title,
                status: CreatorGoalStatus::Active,
                source,
                action: None,
            });
        }
        turn.reply = Some(lead);
        return true;
    }

    if !matches!(kind, RequestKind::Learn | RequestKind::Delegate)
        && (text.contains('?') || future_or_conditional(input))
    {
        return false;
    }
    if state.ending.as_ref().is_some_and(|ending| {
        state.goal.as_ref().is_none_or(|goal| {
            goal.status != CreatorGoalStatus::Active || goal.source <= ending.source
        })
    }) {
        return false;
    }
    ready(
        turn,
        if kind == RequestKind::Learn {
            CreatorInputKind::Dialogue
        } else {
            CreatorInputKind::Action
        },
    );
    if kind == RequestKind::Learn {
        if let Some((index, _)) = known_match {
            let known = &state.practice[index];
            if known.teacher_id == names.listener {
                turn.reply = Some(format!(
                    "We've already gone through {}. Is there a part you'd like to practice?",
                    known.name
                ));
                return true;
            }
            if lesson.is_some() {
                turn.reply = Some(format!("I can walk through {} with you here.", known.name));
                return true;
            }
        }
        let Some(lesson) = lesson else {
            turn.setback(
                "Which technique are you asking me to teach? We can start with something I know.",
                source,
            );
            return true;
        };
        let mut reply = format!("Let's go through {} together.", lesson.name);
        if let Some(instruction) = &lesson.instruction {
            reply.push_str(&format!(" {instruction}."));
        }
        if let Some(purpose) = &lesson.purpose {
            reply.push_str(&format!(" That's what I use for {purpose}."));
        }
        reply.push_str(" Try it when the same job comes up.");
        let detail = format!("Learned {} from {}.", lesson.name, names.speaker_name);
        turn.record(
            CreatorGameplayKind::Learned,
            "Technique learned",
            &detail,
            source,
            None,
        );
        if active_goal_for(
            state,
            names.speaker_name,
            kind,
            &lesson.name,
            lesson.purpose.as_deref().unwrap_or(&lesson.name),
            names.recipe,
        ) {
            complete(state, turn, source);
        }
        state.practice.push(CreatorPractice {
            name: lesson.name,
            teacher: names.speaker_name.into(),
            teacher_id: names.listener.into(),
            purpose: lesson.purpose,
            source,
            activities: vec![],
        });
        turn.reply = Some(reply);
        return true;
    }

    let Some((index, target)) = known_match else {
        let reason = if kind == RequestKind::Delegate {
            "Which technique do you want me to use? Tell me its name so we're working on the same thing."
        } else {
            "You'll need someone to teach you that technique before you can show it in practice."
        };
        turn.setback(reason, source);
        return true;
    };
    let known = &state.practice[index];
    let original_purpose = known.purpose.as_deref().unwrap_or(&known.name);
    if kind == RequestKind::Delegate && !knows_practice(known, names.listener) {
        turn.setback(
            "I don't know that method yet. Walk me through it once, then I can try it myself.",
            source,
        );
        return true;
    }
    let transfer = delegate
        .then(|| {
            related_task(
                world,
                target,
                original_purpose,
                names.recipe.outcome_requests(),
            )
        })
        .flatten();
    let purpose = if let Some(task) = transfer.as_deref() {
        task
    } else if applicable(
        target,
        kind,
        original_purpose,
        names.speaker_name,
        names.recipe.outcome_requests(),
    ) && anchored(world, original_purpose)
    {
        original_purpose
    } else {
        turn.setback(
            &format!(
                "That technique fits {original_purpose}. What here gives you a place to try it?"
            ),
            source,
        );
        return true;
    };
    let goal_matches = active_goal_for(
        state,
        names.speaker_name,
        kind,
        &known.name,
        purpose,
        names.recipe,
    );
    let phrase = purpose_phrase(names.recipe, known, purpose);
    if kind == RequestKind::Delegate
        && (starts(input, &["can", "you"]) || starts(input, &["could", "you"]))
        && !has(input, "please")
        && !has(input, "now")
    {
        ready(turn, CreatorInputKind::Dialogue);
        turn.reply = Some(format!(
            "Yes. I know how to use {} {phrase}. Leave it to me when you're ready.",
            known.name
        ));
        return true;
    }
    let activity = match kind {
        RequestKind::Share => PracticeKind::Shared,
        RequestKind::Delegate => PracticeKind::PerformedByCompanion,
        _ => PracticeKind::Applied,
    };
    if known.activities.iter().any(|prior| {
        prior.kind == activity
            && prior.actor_id == names.listener
            && (activity == PracticeKind::Shared
                || prior.location == names.location
                    && (!delegate || prior.purpose == purpose)
                    && !goal_matches)
    }) {
        turn.reply = Some(format!(
            "We've already gone through {} together here.",
            known.name
        ));
        return true;
    }
    let detail = match activity {
        PracticeKind::Applied => format!(
            "Used {} {phrase} with {} as witness.",
            known.name, names.speaker_name
        ),
        PracticeKind::Shared => format!(
            "Showed {} how to use {} {phrase}.",
            names.speaker_name, known.name
        ),
        PracticeKind::PerformedByCompanion => format!(
            "{} used {} {phrase} while you watched.",
            names.speaker_name, known.name
        ),
    };
    let (effect, title) = match activity {
        PracticeKind::Applied => (CreatorGameplayKind::Applied, "Technique demonstrated"),
        PracticeKind::Shared => (CreatorGameplayKind::Shared, "Technique shared"),
        PracticeKind::PerformedByCompanion => {
            (CreatorGameplayKind::Applied, "Companion used technique")
        }
    };
    let reply = match activity {
        PracticeKind::Applied => format!(
            "I saw you use {}. We can put it to work {phrase} here.",
            known.name
        ),
        PracticeKind::Shared => format!(
            "I followed your demonstration of {}. I can use it {phrase} here now.",
            known.name
        ),
        PracticeKind::PerformedByCompanion => format!(
            "There. I used {} {phrase}. How did that look from your side?",
            known.name
        ),
    };
    let purpose = purpose.to_owned();
    state.practice[index].activities.push(PracticeActivity {
        kind: activity,
        actor: names.speaker_name.into(),
        actor_id: names.listener.into(),
        purpose,
        source,
        location: names.location.into(),
    });
    turn.record(effect, title, &detail, source, None);
    if goal_matches {
        complete(state, turn, source);
    }
    turn.reply = Some(reply);
    true
}

fn knows_practice(known: &CreatorPractice, actor: &str) -> bool {
    known.teacher_id == actor
        || known
            .activities
            .iter()
            .any(|prior| prior.kind == PracticeKind::Shared && prior.actor_id == actor)
}
