use super::{
    negated, resolve_checked_change, words, CreatorGameplayKind as Kind, CreatorState,
    GameplayTurn, Participants, SharedWorld,
};
use crate::story_authoring::{CreatorRulesV1, CreatorStatChangeV1, InitialWorldOriginV1};
use std::collections::{BTreeMap, BTreeSet};

#[path = "creator_open_experiments.rs"]
mod open;
pub(super) use open::consult;

/// Rebuilt by event replay. An unfinished plan belongs to the two witnesses in
/// its scene. A stat unlocked by one study does not distribute its finding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct FieldNotebook {
    player_idea: Option<open::OpenMethod>,
    consulted: BTreeMap<(String, String), open::OpenMethod>,
    plans: BTreeMap<(String, String), (String, String)>,
    learned: BTreeMap<String, BTreeSet<String>>,
}

impl FieldNotebook {
    pub(super) fn knows(&self, person: &str, requirement: Option<&str>) -> bool {
        requirement.is_none_or(|id| self.learned.get(person).is_some_and(|set| set.contains(id)))
    }
}

fn includes(input: &[String], phrase: &str) -> bool {
    let target: Vec<_> = words(phrase).collect();
    !target.is_empty() && input.windows(target.len()).any(|part| part == target)
}

fn method_start(tokens: &[String]) -> Option<(bool, usize)> {
    let proposals = [
        "what if we",
        "what if i",
        "could we",
        "could i",
        "can we",
        "suppose we",
        "suppose i",
        "i propose we",
        "i suggest we",
        "instead we could",
        "instead i could",
        "we could",
    ];
    for start in proposals {
        let n = start.split_whitespace().count();
        if tokens
            .iter()
            .take(n)
            .map(String::as_str)
            .eq(start.split_whitespace())
        {
            return Some((true, n));
        }
    }
    match tokens.first()?.as_str() {
        "i" => Some((false, 1)),
        "instead" if tokens.get(1).is_some_and(|word| word == "i") => Some((false, 2)),
        _ => None,
    }
}

fn measurement(word: &str) -> bool {
    matches!(
        word,
        "count"
            | "watch"
            | "observe"
            | "measure"
            | "time"
            | "compare"
            | "sample"
            | "monitor"
            | "listen"
            | "track"
            | "trace"
            | "sketch"
            | "photograph"
            | "check"
            | "inspect"
            | "test"
            | "record"
            | "log"
            | "chart"
            | "map"
            | "mark"
            | "note"
            | "tally"
    )
}

fn extra_instrument_is_known(input: &[String], world: &SharedWorld<'_>) -> bool {
    for (i, word) in input.iter().enumerate() {
        if !matches!(word.as_str(), "with" | "using" | "against" | "via") {
            continue;
        }
        let tool: Vec<_> = input[i + 1..]
            .iter()
            .map(String::as_str)
            .take_while(|word| {
                !matches!(
                    *word,
                    "before" | "after" | "over" | "during" | "at" | "for" | "to"
                )
            })
            .skip_while(|word| matches!(*word, "a" | "an" | "the" | "my" | "our"))
            .collect();
        let visible = world
            .facts
            .iter()
            .copied()
            .chain(world.items.iter().map(String::as_str));
        if tool.is_empty()
            || !visible
                .into_iter()
                .any(|fact| includes(&words(fact).collect::<Vec<_>>(), &tool.join(" ")))
        {
            return false;
        }
    }
    true
}

fn resolve_as_checked(
    rules: &CreatorRulesV1,
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    names: &Participants<'_>,
    change: &CreatorStatChangeV1,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    resolve_checked_change(rules, state, origin, names, &change.phrase, source, turn)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    rules: &CreatorRulesV1,
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let studies = || {
        rules
            .stats
            .iter()
            .flat_map(|s| &s.changes)
            .filter_map(|change| Some((change, change.action.as_ref()?.field_study.as_ref()?)))
    };
    if studies().next().is_none()
        || text.contains([';', '"', '“', '”', '\n'])
        || negated(input, names.recipe)
    {
        return false;
    }
    let key = (names.listener.to_string(), names.location.to_string());
    let pending = state.studies.plans.get(&key);
    let line = input.join(" ");
    let run_plan = matches!(
        line.as_str(),
        "i try it"
            | "i send the invitation"
            | "i try that"
            | "i try that method"
            | "i run the experiment"
            | "i carry out the experiment"
            | "i try the revised method"
    );
    let sharing = [
        "i share my observation of ",
        "i report my finding about ",
        "i show you my notes on ",
    ]
    .iter()
    .any(|start| line.starts_with(start));
    let recall = text.trim_end().ends_with('?')
        && [
            "what did we learn",
            "what did we see",
            "what did we observe",
            "what did you see",
            "what did you learn",
            "what did we find",
            "what did i share",
        ]
        .iter()
        .any(|start| line.starts_with(start));
    let literal_action =
        studies().any(|(change, _)| line == words(&change.phrase).collect::<Vec<_>>().join(" "));
    let start = method_start(input).or(literal_action.then_some((false, 0)));
    if !run_plan
        && !recall
        && !sharing
        && !start.is_some_and(|(_, i)| input.get(i).is_some_and(|v| measurement(v)))
    {
        return false;
    }
    let mut matches = studies().filter(|(c, s)| {
        if run_plan {
            pending.is_some_and(|(id, _)| id == &c.id)
        } else {
            includes(input, &s.observable)
        }
    });
    let Some((change, study)) = matches.next() else {
        return false;
    };
    if matches.next().is_some() {
        turn.setback(
            "Which observation should we make first? Pick one object or signal.",
            source,
        );
        return true;
    }
    if sharing {
        let target = words(&study.observable).collect::<Vec<_>>().join(" ");
        let addressed = words(names.speaker_name).collect::<Vec<_>>().join(" ");
        let rest = line
            .split_once(&target)
            .map(|(_, rest)| rest.trim())
            .unwrap_or_default();
        if !rest.is_empty() && rest != "with you" && rest != format!("with {addressed}") {
            turn.setback(
                "Choose the person you want to receive the field report.",
                source,
            );
            return true;
        }
    }
    // A private readback or disclosure can use only what each participant
    // learned through actual work or an explicit report.
    if recall || sharing {
        let witness = if sharing {
            names.player
        } else {
            names.listener
        };
        let known = state
            .studies
            .learned
            .get(witness)
            .is_some_and(|set| set.contains(&change.id));
        let (kind, reply) = if !known {
            (
                Kind::Setback,
                if sharing {
                    "We need an observation before there's a finding to pass on.".to_owned()
                } else {
                    "I haven't seen a result for that. If you have field notes, tell me what you observed.".to_owned()
                },
            )
        } else {
            if sharing {
                state
                    .studies
                    .learned
                    .entry(names.listener.into())
                    .or_default()
                    .insert(change.id.clone());
            }
            (Kind::Lead, study.finding.clone())
        };
        turn.quiet_rules = true;
        turn.ending_text = None;
        turn.checked_change = Some(change.id.clone());
        turn.record(
            kind,
            if sharing {
                "Field report"
            } else {
                "Field notes"
            },
            &reply,
            source,
            None,
        );
        turn.reply = Some(reply);
        return true;
    }
    // A pledge, a rehearsal, an alternative, and a quoted action all remain
    // the player's own speech. Never infer that one of them performed work.
    if !run_plan
        && (line.contains(" or ")
            || line.contains(" and then ")
            || line.contains(" and i ")
            || line.contains(" if ") && !line.starts_with("what if ")
            || line.contains(" pretend ")
            || line.contains(" rehearse ")
            || text.trim_start().starts_with(['\'', '‘', '(']))
    {
        return false;
    }
    let proposal = !run_plan && start.is_some_and(|(p, _)| p);
    if !proposal && text.contains('?') {
        return false;
    }
    if let Some((_, verb)) = start.filter(|_| !run_plan) {
        let target: Vec<_> = words(&study.observable).collect();
        let after_verb = &input[verb + 1..];
        let Some(offset) = after_verb
            .windows(target.len())
            .position(|span| span == target)
        else {
            return false;
        };
        if !after_verb[..offset].iter().all(|word| "a an the our my at to in on of between for changes change movement motion movement timing time pauses spaces intervals marks shadows cycles rhythm readings signal sound color colour return peaks pulse pulses".split_whitespace().any(|term| term == word)) {
            turn.checked_change = Some(change.id.clone());
            turn.setback("Which observable are we measuring directly?", source);
            return true;
        }
    }
    // Check the same party, access, resource availability and prerequisite
    // that the creator's direct action requires, without mutating it on talk.
    let mut preview = GameplayTurn::dialogue(&change.phrase, input, names.recipe);
    if !resolve_as_checked(
        rules,
        &mut state.clone(),
        origin,
        names,
        change,
        source,
        &mut preview,
    ) {
        return false;
    }
    if preview.quiet_rules {
        *turn = preview;
        return true;
    }
    let available = world
        .facts
        .iter()
        .copied()
        .chain(world.items.iter().map(String::as_str))
        .any(|fact| includes(&words(fact).collect::<Vec<_>>(), &study.observable));
    turn.checked_change = Some(change.id.clone());
    if !available {
        turn.setback(
            "We need a view of the thing we're measuring before we can try that here.",
            source,
        );
        return true;
    }
    if !run_plan && !extra_instrument_is_known(input, world) {
        state.studies.plans.remove(&key);
        turn.setback("I can't place the other equipment or reference you're counting on here. What could we measure with what we have?", source);
        return true;
    }
    if !run_plan
        && [
            " to prove ",
            " to identify ",
            " to determine who ",
            " to find out who ",
            " as proof ",
            " as a register ",
            " as a census ",
            " to establish who ",
            " to name ",
            " to confirm who ",
            " to show who ",
        ]
        .iter()
        .any(|p| line.contains(p))
    {
        state.studies.plans.remove(&key);
        turn.record(Kind::Setback, "Method needs revision", text, source, None);
        turn.setback(
            &format!("{} What could we record directly?", study.limit),
            source,
        );
        return true;
    }
    if proposal {
        let revised = state
            .studies
            .plans
            .insert(key, (change.id.clone(), text.to_owned()))
            .is_some();
        turn.quiet_rules = true;
        turn.ending_text = None;
        let reply = format!(
            "{} I'll watch the {} with you. Tell me when you're ready to try it.",
            study.limit, study.observable
        );
        turn.record(
            Kind::Proposed,
            if revised {
                "Revised experiment"
            } else {
                "Proposed experiment"
            },
            text,
            source,
            None,
        );
        turn.reply = Some(reply);
        return true;
    }
    let method = if run_plan {
        pending.expect("matched pending study").1.clone()
    } else {
        text.to_owned()
    };
    if !resolve_as_checked(rules, state, origin, names, change, source, turn) {
        return false;
    }
    for witness in [names.listener, names.player] {
        state
            .studies
            .learned
            .entry(witness.to_owned())
            .or_default()
            .insert(change.id.clone());
    }
    state.studies.plans.remove(&key);
    state.studies.consulted.remove(&key);
    turn.record(Kind::Performed, "Method used", &method, source, None);
    turn.record(
        Kind::Lead,
        "Field observation",
        &study.finding,
        source,
        None,
    );
    true
}
