use super::{
    words, CreatorGameplayKind as Kind, CreatorInputKind, CreatorState, GameplayTurn, Participants,
    SharedWorld,
};
use crate::story_authoring::{
    creator_noun_key as noun, field_proposal::ExperimentIdea, CreatorComparisonGateV1 as Gate,
    CreatorFieldInstrumentV1 as Instrument, CreatorMeasurementModeV1 as Mode, InitialWorldOriginV1,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct ComparisonNotebook {
    plan: Option<Plan>,
    findings: BTreeMap<String, Vec<Finding>>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Finding {
    source: u64,
    outcome: Gate,
    statement: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Plan {
    topic: String,
    anchor: Option<String>,
    location: String,
    informed: BTreeSet<String>,
    measure: Option<String>,
    instrument: Option<Instrument>,
    witness: Option<(String, String)>,
    control: Option<String>,
    first: Option<Reading>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Reading {
    detail: String,
    value: Option<(String, String)>,
    cost: String,
}

impl ComparisonNotebook {
    pub(super) fn allows(&self, speaker: &str, gate: Option<Gate>) -> bool {
        gate.is_none_or(|g| {
            self.findings
                .get(speaker)
                .is_some_and(|notes| notes.iter().any(|f| g == Gate::Any || g == f.outcome))
        })
    }
    fn learn(&mut self, who: &str, finding: &Finding) {
        let notes = self.findings.entry(who.to_owned()).or_default();
        if !notes.iter().any(|f| f.source == finding.source) {
            notes.push(finding.clone());
        }
    }
}

fn terms(text: &str) -> Vec<String> {
    words(text).collect()
}
fn phrase(input: &[String], text: &str) -> bool {
    let tokens = terms(text);
    !tokens.is_empty() && input.windows(tokens.len()).any(|span| span == tokens)
}
fn any(input: &[String], choices: &str) -> bool {
    input
        .iter()
        .any(|w| choices.split_whitespace().any(|s| w == s))
}
fn mentions(input: &[String], word: &str) -> bool {
    input.iter().any(|w| noun(w) == noun(word))
}
fn say(turn: &mut GameplayTurn, kind: Kind, title: &str, message: String, source: u64) {
    turn.comparison = true;
    turn.quiet_rules = true;
    turn.ending_text = None;
    turn.read_only = true;
    turn.record(kind, title, &message, source, None);
    turn.reply = Some(message);
}
fn concise(text: &str) -> String {
    text.chars().take(155).collect()
}
fn visible<'a>(world: &'a SharedWorld<'_>) -> impl Iterator<Item = &'a str> {
    world
        .facts
        .iter()
        .copied()
        .chain(world.items.iter().map(String::as_str))
}
/// Use token boundaries to find the object, then slice the player's original
/// words. Apostrophes, capitalisation and the author’s terminology survive.
fn focus(text: &str, reading: bool) -> Option<String> {
    let mut begin = None;
    let mut word_start = None;
    let mut count = 0;
    for (at, ch) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        if ch.is_alphanumeric() {
            word_start.get_or_insert(at);
            continue;
        }
        let Some(start) = word_start.take() else {
            continue;
        };
        let word = text[start..at].to_lowercase();
        if let Some(from) = begin {
            let stop = matches!(
                word.as_str(),
                "while"
                    | "when"
                    | "before"
                    | "after"
                    | "until"
                    | "using"
                    | "through"
                    | "with"
                    | "between"
                    | "during"
                    | "once"
                    | "if"
            ) || reading && count >= 2 && matches!(word.as_str(), "in" | "on");
            if stop {
                let subject = text[from..start].trim_matches(|c: char| {
                    c.is_whitespace() || matches!(c, ',' | '.' | '?' | '!')
                });
                return (!subject.is_empty()).then(|| concise(subject));
            }
            count += 1;
        } else if matches!(
            word.as_str(),
            "compare"
                | "measure"
                | "watch"
                | "contrast"
                | "observe"
                | "record"
                | "count"
                | "track"
                | "mark"
                | "tally"
                | "plot"
                | "trace"
                | "gauge"
                | "check"
                | "photograph"
                | "sketch"
        ) {
            begin = Some(at);
        }
    }
    let subject = text
        .get(begin?..)?
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '?' | '!'));
    (!subject.is_empty()).then(|| concise(subject))
}
fn topic(text: &str) -> String {
    focus(text, false).unwrap_or_else(|| "the proposed observation".into())
}
fn anchor(words_: &str, world: &SharedWorld<'_>) -> Option<String> {
    terms(words_).into_iter().rev().find(|w| {
        w.len() > 2
            && !matches!(
                w.as_str(),
                "the"
                    | "same"
                    | "appears"
                    | "with"
                    | "our"
                    | "visible"
                    | "from"
                    | "what"
                    | "look"
                    | "that"
            )
            && visible(world).any(|f| mentions(&terms(f), w))
    })
}
fn visible_tools(
    origin: &InitialWorldOriginV1,
    world: &SharedWorld<'_>,
    location: &str,
) -> Vec<Instrument> {
    let here = location
        .rsplit('-')
        .next()
        .and_then(|i| i.parse::<usize>().ok())
        .and_then(|i| origin.accepted.locations.get(i));
    let mut result: Vec<_> = origin
        .creator_rules
        .iter()
        .flat_map(|r| &r.field_equipment)
        .filter(|tool| {
            tool.place
                .as_ref()
                .is_none_or(|place| here.is_some_and(|s| s.name.eq_ignore_ascii_case(place)))
        })
        .filter(|tool| visible(world).any(|fact| phrase(&terms(fact), &tool.name)))
        .cloned()
        .collect();
    if result.is_empty() {
        result.push(Instrument{name:"direct view".into(),mode:Mode::Visual,place:None,limit:"Changing where you stand changes the apparent position. Keep a fixed reference in both views.".into(),reads_stat:None,cost_stat:None});
    }
    result
}
fn is_reference(line: &str, input: &[String]) -> bool {
    (any(input,"same fixed stable steady matched still aligned anchored unchanged constant reference") &&
        any(input,"frame edge mark seam position angle exposure distance level notch baseline scale corner card viewpoint reference framing rail lettering"))
    || ["hold still","keep still","stay still","keep the framing"].iter().any(|p|line.contains(p))
}
fn stage(plan: &Plan) -> String {
    if plan.measure.is_none() {
        return format!(
            "What would you measure about {}, and what could you use to see it?",
            plan.topic
        );
    }
    let Some(tool) = &plan.instrument else {
        return "Which instrument here will you use for both readings?".into();
    };
    if plan.witness.is_none() {
        return format!("{} Who will witness both readings with you?", tool.limit);
    }
    if plan.control.is_none() {
        return format!("{} What reference will you hold fixed?", tool.limit);
    }
    if plan.first.is_some() {
        "The first reading is in the notebook. Take the second when you're ready to compare.".into()
    } else {
        "The method and witness are set. Take the first reading when you're ready.".into()
    }
}
fn snapshot(
    state: &CreatorState,
    plan: &Plan,
    world: &SharedWorld<'_>,
    names: &Participants<'_>,
    tool: &Instrument,
) -> Reading {
    let target = plan.anchor.as_deref().unwrap_or(&plan.topic);
    let observed = state.work.iter().rev().find(|w| {
        noun(&w.name) == noun(target)
            && w.listener == names.listener
            && w.location.as_deref().is_none_or(|l| l == names.location)
    });
    let label = plan
        .measure
        .as_deref()
        .and_then(|m| focus(m, true))
        .unwrap_or_else(|| "the chosen measure".into());
    let raw = terms(&label);
    let content = terms(&format!("{} {}", plan.topic, label));
    // Prefer descriptions that concern the chosen feature. Adjacent sentences
    // can describe a particular shadow or mark after naming the object.
    let focus = terms(&format!("{} {}", plan.topic, label));
    let source = visible(world)
        .flat_map(|fact| fact.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .map(|sentence| {
            let seen = terms(sentence);
            let matches = focus
                .iter()
                .filter(|w| {
                    w.len() > 2
                        && !matches!(
                            w.as_str(),
                            "the" | "and" | "same" | "using" | "with" | "about" | "once"
                        )
                        && mentions(&seen, w)
                })
                .count();
            let measured = seen.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "thumb"
                        | "width"
                        | "wide"
                        | "centimetres"
                        | "centimeters"
                        | "millimetres"
                        | "millimeters"
                        | "metres"
                        | "inches"
                        | "marks"
                        | "degrees"
                        | "ticks"
                )
            });
            (
                (measured && matches > 0, matches, mentions(&seen, target)),
                sentence,
            )
        })
        .filter(|((_, n, mentions), _)| *n > 0 || *mentions)
        .max_by_key(|(score, _)| *score)
        .map(|(_, s)| s);
    let cost = tool
        .cost_stat
        .as_ref()
        .and_then(|id| state.stats.iter().find(|s| s.id == *id))
        .map(|s| s.name.as_str());
    let meter = tool
        .reads_stat
        .as_ref()
        .and_then(|id| state.stats.iter().find(|s| s.id == *id))
        .filter(|s| {
            terms(&s.name)
                .iter()
                .any(|w| w.len() > 2 && mentions(&content, w))
        });
    let feature = if any(&raw, "locked lock unlock unlocked locking") {
        Some(("lock", ["locked", "unlocked"]))
    } else if any(&raw, "open opened closed closure opening") {
        Some(("closure", ["closed", "open"]))
    } else {
        None
    };
    let condition = observed.map(|w| w.condition.as_str()).or(source);
    let value = if let Some(stat) = meter {
        Some((stat.name.clone(), stat.value.to_string()))
    } else if let (Some((name, options)), Some(known)) = (feature, condition) {
        let terms = terms(known);
        options
            .into_iter()
            .find(|word| terms.iter().any(|w| w == word))
            .map(|v| (name.into(), v.into()))
    } else {
        None
    };
    let view = source
        .map(concise)
        .unwrap_or_else(|| "We have a view of the target.".to_owned());
    let detail = if let Some((what, value)) = &value {
        format!("The display shows {value} for {what}.")
    } else {
        format!("{view} We couldn't obtain a reliable new reading for {label}.")
    };
    Reading {
        value,
        detail,
        cost: cost.map_or_else(
            || "reusable equipment, no consumable spent".into(),
            |name| format!("1 unit of {name} spent"),
        ),
    }
}
fn reading_number(line: &str, input: &[String]) -> Option<u8> {
    if line.ends_with("reading")
        || line.contains("reading ")
        || any(input, "sample capture exposure")
        || line.contains("run the comparison")
        || line.contains("run the experiment")
        || line == "i try it"
    {
        if line.starts_with("i ")
            && any(input, "take record capture run make try collect log")
            && !any(
                input,
                "would could might promise plan if or pretend rehearse never not don",
            )
        {
            return Some(if any(input, "first baseline initial") {
                1
            } else if any(input, "second next final") {
                2
            } else {
                0
            });
        }
    }
    None
}
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let line = input.join(" ");
    let heard = names.listener;
    let report = [
        "i share my comparison",
        "i report my comparison",
        "i show you my comparison",
        "i share the comparison",
        "i share my readings",
        "i show you the readings",
    ];
    let recall = text.trim_end().ends_with('?')
        && [
            "what did the comparison",
            "what did our comparison",
            "what did we measure",
            "what did the readings",
            "what did we find",
            "what do the readings",
        ]
        .iter()
        .any(|p| line.starts_with(p));
    if recall
        || report.contains(&line.as_str())
        || report.iter().any(|p| {
            line == format!("{p} with you")
                || line == format!("{p} with {}", names.speaker_name.to_lowercase())
        })
    {
        let sharing = !recall;
        let owner = if sharing { names.player } else { heard };
        let Some(f) = state
            .comparisons
            .findings
            .get(owner)
            .and_then(|v| v.last())
            .cloned()
        else {
            if state.comparisons.plan.is_none() && state.comparisons.findings.is_empty() {
                return false;
            }
            say(
                turn,
                Kind::Lead,
                "Comparison notebook",
                "I don't have two witnessed readings for that yet.".into(),
                source,
            );
            return true;
        };
        if sharing {
            state.comparisons.learn(heard, &f);
        }
        say(
            turn,
            Kind::Lead,
            if sharing {
                "Comparison report"
            } else {
                "Comparison notebook"
            },
            f.statement,
            source,
        );
        return true;
    }
    let interpretation = ExperimentIdea::from_reading(text);
    let original = interpretation.map(|(_, s)| s).unwrap_or(text);
    let tokens = terms(original);
    let idea = interpretation
        .map(|(k, _)| k)
        .or_else(|| ExperimentIdea::literal(text));
    let proposal = idea == Some(ExperimentIdea::Comparison)
        && !origin
            .creator_rules
            .iter()
            .flat_map(|r| &r.stats)
            .flat_map(|s| &s.changes)
            .filter_map(|c| c.action.as_ref()?.field_study.as_ref())
            .any(|s| phrase(&tokens, &s.observable));
    if proposal {
        let subject = topic(original);
        let known = anchor(&subject, world);
        let plan = Plan {
            topic: subject,
            anchor: known,
            location: names.location.into(),
            informed: BTreeSet::from([heard.into()]),
            measure: None,
            instrument: None,
            witness: None,
            control: None,
            first: None,
        };
        let reply = stage(&plan);
        state.comparisons.plan = Some(plan);
        say(turn, Kind::Proposed, "Comparison proposed", reply, source);
        return true;
    }
    let Some(mut plan) = state.comparisons.plan.clone() else {
        return false;
    };
    let witness = any(input, "witness witnesss observe watch")
        && ([
            "will you",
            "can you",
            "could you",
            "would you",
            "please witness",
            "i ask you",
            "i invite you",
            "i'd like you",
            "i d like you",
        ]
        .iter()
        .any(|p| line.starts_with(p))
            || (line.starts_with("i ask ") || line.starts_with("i invite "))
                && mentions(
                    input,
                    names
                        .speaker_name
                        .split_whitespace()
                        .next()
                        .unwrap_or(heard),
                ));
    let number = reading_number(&line, input).filter(|_| !text.contains('?'));
    let reference = is_reference(&line, input);
    let tools = visible_tools(origin, world, names.location);
    let selected: Vec<_> = tools.iter().filter(|t| phrase(input, &t.name)).collect();
    let observation_verb = any(
        input,
        "count measure tally compare trace mark gauge track photograph",
    );
    let references_target = plan.anchor.as_ref().is_some_and(|a| mentions(input, a));
    let method = (!selected.is_empty()
        || observation_verb
        || references_target && any(input, "look watch listen check observe"))
        && !text.trim().ends_with('?')
        && !any(input, "promise rehearse pretend never")
        && !line.starts_with("i did ")
        && !line.starts_with("i told ");
    let sharing = [
        "i share my experiment",
        "i share my idea",
        "i explain my comparison",
        "i share my comparison plan",
    ]
    .iter()
    .any(|p| {
        line == *p
            || line == format!("{p} with you")
            || line == format!("{p} with {}", names.speaker_name.to_lowercase())
    });
    if !witness && number.is_none() && !reference && !method && !sharing {
        return false;
    }
    if plan.location != names.location {
        say(
            turn,
            Kind::Setback,
            "Comparison location",
            "We would need to return to the original observation point to compare the readings."
                .into(),
            source,
        );
        return true;
    }
    if !plan.informed.contains(heard) && !witness && !sharing {
        return false;
    }
    if sharing || witness {
        plan.informed.insert(heard.into());
    }
    if let Some(n) = number {
        if plan.instrument.is_none()
            || plan.measure.is_none()
            || plan.witness.is_none()
            || plan.control.is_none()
        {
            say(
                turn,
                Kind::Setback,
                "Comparison not ready",
                stage(&plan),
                source,
            );
            return true;
        }
        let (witness_id, witness_name) = plan.witness.as_ref().unwrap();
        if witness_id != heard {
            say(turn,Kind::Setback,"Witness needed",format!("Ask {witness_name} to join you for this reading. They agreed to witness the pair."),source);
            return true;
        }
        if n == 1 && plan.first.is_some() || n == 2 && plan.first.is_none() {
            say(turn, Kind::Setback, "Reading order", stage(&plan), source);
            return true;
        }
        let tool = plan.instrument.as_ref().unwrap();
        if plan.anchor.is_none() || !tools.iter().any(|t| t.name == tool.name) {
            say(turn,Kind::Setback,"View unavailable","We can't locate the target or instrument at this observation point. Choose something physically available here.".into(),source);
            return true;
        }
        if tool
            .cost_stat
            .as_ref()
            .is_some_and(|id| !state.stats.iter().any(|s| s.id == *id && s.value > s.min))
        {
            say(
                turn,
                Kind::Setback,
                "Instrument supply exhausted",
                format!(
                    "The {} needs another unit of its supply before we can take this reading.",
                    tool.name
                ),
                source,
            );
            return true;
        }
        let read = snapshot(state, &plan, world, names, tool);
        turn.sample_cost = tool.cost_stat.clone();
        turn.input_kind = CreatorInputKind::Action;
        if let Some(first) = &plan.first {
            let (outcome,result)=match (&first.value,&read.value) {
                (Some((left,before)),Some((right,after))) if left==right && before!=after =>
                    (Gate::Difference,format!("{left} changed from {before} to {after}. Those are our two readings. The cause still needs checking.")),
                (Some((left,before)),Some((right,after))) if left==right && before==after =>
                    (Gate::Unchanged,format!("Both readings of {left} were {before}. They don't tell us what happened between measurements.")),
                _=>(Gate::Inconclusive,format!("We couldn't establish a change in {} from these readings. Keep this as an unresolved observation for the next inspection.",plan.topic))
            };
            let statement = format!(
                "{result} {witness_name} witnessed both readings with the {}.",
                tool.name
            );
            turn.evidence_object = Some(tool.name.clone());
            let finding = Finding {
                source,
                outcome,
                statement: statement.clone(),
            };
            state.comparisons.learn(heard, &finding);
            state.comparisons.learn(names.player, &finding);
            say(
                turn,
                Kind::Performed,
                "Second reading",
                format!("{} — {} ({})", tool.name, read.detail, read.cost),
                source,
            );
            turn.record(
                Kind::Lead,
                match outcome {
                    Gate::Difference => "Observed difference",
                    Gate::Unchanged => "Matching readings",
                    _ => "Inconclusive comparison",
                },
                &statement,
                source,
                None,
            );
            turn.reply = Some(format!("Second reading: {} {statement}", read.detail));
            state.comparisons.plan = None;
            return true;
        }
        let reply=format!("First reading with the {}: {} I'll keep that as our baseline. Take the second from the same reference. ({})",tool.name,read.detail,read.cost);
        plan.first = Some(read);
        state.comparisons.plan = Some(plan);
        say(turn, Kind::Performed, "First reading", reply, source);
        return true;
    }
    if plan.first.is_some()
        && (method
            || reference
            || witness && plan.witness.as_ref().is_some_and(|(w, _)| w != heard))
    {
        say(turn,Kind::Setback,"Baseline already taken","Keep the same witness, instrument and reference for the second reading, or explicitly propose a new comparison.".into(),source);
        return true;
    }
    if method
        && selected.is_empty()
        && observation_verb
        && any(input, "using through with")
        && !reference
    {
        plan.instrument = None;
        state.comparisons.plan = Some(plan);
        say(
            turn,
            Kind::Setback,
            "Instrument unavailable",
            format!(
                "I can't verify that instrument here. We can use {}.",
                tools
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            source,
        );
        return true;
    }
    if selected.len() > 1 {
        say(
            turn,
            Kind::Setback,
            "Choose an instrument",
            "Those instruments would produce different readings. Which one should we use?".into(),
            source,
        );
        return true;
    }
    let mut message = String::new();
    if let Some(tool) = selected.first() {
        plan.instrument = Some((*tool).clone());
    }
    if let Some(tool) = selected.first() {
        turn.record(
            Kind::Proposed,
            "Instrument selected",
            &tool.name,
            source,
            None,
        );
    }
    if method && !reference && (plan.measure.is_none() || observation_verb) {
        if plan.anchor.is_none() {
            plan.anchor = anchor(&topic(text), world);
        }
        plan.measure = Some(concise(text));
        turn.record(Kind::Proposed, "Measure selected", text, source, None);
        message = format!("We'll record your proposed measure of {}. ", plan.topic);
        if plan.instrument.is_none() {
            message.push_str(&format!(
                "Here we can use {}. ",
                tools
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" or ")
            ));
        }
    }
    if witness {
        plan.witness = Some((heard.into(), names.speaker_name.into()));
        message.push_str("I'll witness both readings. ");
    }
    if reference {
        plan.control = Some(concise(text));
        turn.record(Kind::Proposed, "Reference selected", text, source, None);
        message.push_str("We'll hold that reference across both readings. ");
    }
    let reply = message + &stage(&plan);
    state.comparisons.plan = Some(plan);
    say(turn, Kind::Proposed, "Comparison method", reply, source);
    true
}
