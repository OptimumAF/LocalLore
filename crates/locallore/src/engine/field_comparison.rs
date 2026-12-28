//! A pair of sensory observations can answer a player's comparison without
//! promoting the player's explanation of it to a property of the world.
use super::*;
#[path = "marked_comparison.rs"]
pub(super) mod marks;
use crate::story_authoring::InitialWorldOriginV1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Sense {
    Sound,
    Air,
}

impl Sense {
    fn proposed(input: &[String]) -> Option<Self> {
        let listen = any(
            input,
            "listen listening hear hearing sound sounds note notes pitch tone",
        );
        if listen
            && any(
                input,
                "tap taps tapped tapping knock knocks knocking rap raps rapping",
            )
        {
            Some(Self::Sound)
        } else if any(input, "air draft draught breeze airflow warmth heat")
            && any(
                input,
                "feel feeling skin hand wrist cheek palm fingers compare comparing",
            )
        {
            Some(Self::Air)
        } else {
            None
        }
    }

    fn sample(self) -> &'static str {
        match self {
            Self::Sound => "the sound of a light tap",
            Self::Air => "what the exposed skin can feel",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Plan {
    sense: Sense,
    setup: String,
    proposal_witnesses: BTreeSet<String>,
    surface: Option<String>,
    helper: Option<(String, String)>,
    comparison: Option<String>,
    location: String,
    informed: BTreeSet<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct Observation {
    sense: Sense,
    purpose: String,
    proposal_witnesses: BTreeSet<String>,
    witnesses: BTreeSet<String>,
    location: String,
    surface: String,
    reference: String,
    helper: Option<(String, String)>,
    contact: String,
    source: u64,
}

impl Observation {
    fn firsthand(&self, observer: &str, recall: bool) -> String {
        match self.sense {
            Sense::Sound => {
                let act = match self.helper.as_ref() {
                    Some((id, _)) if id == observer => format!(
                        "I tapped both spots on the {} twice, as gently as I could.",
                        self.surface
                    ),
                    Some((_, name)) if recall => format!(
                        "I listened while {name} tapped both spots on the {} twice.",
                        self.surface
                    ),
                    Some((_, name)) => format!(
                        "{name} gives each spot on the {} a light tap, then repeats the pair.",
                        self.surface
                    ),
                    None => format!(
                        "I listened to your two taps on the {}, then to the repeats.",
                        self.surface
                    ),
                };
                format!("{act} I heard a note each time. I couldn't pick out a repeatable difference. The sound doesn't tell me what's happening underneath.")
            }
            Sense::Air => {
                if recall {
                    format!("I saw you hold your {} at both spots and then switch back. Only you could feel the air on your skin. I couldn't tell where it came from.",self.contact)
                } else {
                    format!("You hold your {} still at the first spot, then the second, then switch back. The difference is too slight for you to distinguish twice. I saw where you checked. I can't trace the source from that.",self.contact)
                }
            }
        }
    }
}

fn skin_contact(setup: &str, execution: &str) -> String {
    let terms = format!("{} {}", execution.to_lowercase(), setup.to_lowercase());
    for (description, contact) in [
        ("inside of my wrist", "inner wrist"),
        ("back of my wrist", "outer wrist"),
        ("back of my hand", "hand"),
        ("bare wrist", "bare wrist"),
        ("cheek", "cheek"),
        ("wrist", "wrist"),
        ("palm", "palm"),
        ("fingertips", "fingertips"),
        ("fingers", "fingers"),
    ] {
        if terms.contains(description) {
            return contact.into();
        }
    }
    "hand".into()
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(in super::super) struct Notebook {
    marks: marks::Notebook,
    pending: Option<Plan>,
    observed: Vec<Observation>,
}

fn any(input: &[String], terms: &str) -> bool {
    terms.split_whitespace().any(|t| has(input, t))
}

fn explicit_attempt(text: &str, helper: Option<&str>) -> bool {
    let clauses: Vec<_> = text
        .trim_end_matches(['.', '!'])
        .split(['.', '!', '?', ';', '\n'])
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    let last = clauses.last().copied().unwrap_or(text);
    let final_words: Vec<_> = words(last).collect();
    // An imperative followed by "I'll hold my wrist at both spots" is a
    // request plus its procedure. A bare conditional remains a proposal.
    if clauses.len() > 1
        && !text.trim_end().ends_with('?')
        && clauses[..clauses.len() - 1].iter().any(|c| {
            words(c).next().is_some_and(|w| {
                matches!(
                    w.as_str(),
                    "compare" | "take" | "check" | "sample" | "repeat"
                )
            })
        })
        && any(&final_words, "both each")
        && any(
            &final_words,
            "skin wrist palm hand cheek fingers tap taps knock listen",
        )
        && !any(
            &final_words,
            "if unless might maybe tomorrow later refuse never not pretend",
        )
    {
        return true;
    }
    let last = last.trim();
    let addressed = last.split_once(',').filter(|(first, _)| {
        helper.is_some_and(|name| {
            name.split_whitespace()
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(first.trim()))
                || name.eq_ignore_ascii_case(first.trim())
        })
    });
    let w: Vec<_> = words(addressed.map_or(last, |(_, line)| line)).collect();
    if text.trim_end().ends_with('?') || future_or_conditional(&w)
        || any(&w, "or think propose imagine pretend rehearse never not later tomorrow might want promise plan stop wonder")
        || w.windows(2).any(|p| p[1] == "t" && matches!(p[0].as_str(), "don"|"can"|"won"))
    { return false; }
    let direct = w.first().is_some_and(|s| {
        matches!(
            s.as_str(),
            "i" | "we"
                | "let"
                | "please"
                | "go"
                | "try"
                | "do"
                | "repeat"
                | "compare"
                | "listen"
                | "feel"
                | "run"
                | "take"
                | "tap"
                | "knock"
                | "check"
                | "give"
                | "make"
                | "hold"
                | "move"
                | "pass"
        )
    });
    direct
        && (any(
            &w,
            "listen feel compare run try take go proceed tap taps knock repeat do check start",
        ) || any(&w, "hold place sweep pass move")
            && any(&w, "skin hand wrist fingers palm cheek"))
        && !any(&w, "heard did would said meant")
}

fn pair(text: &str) -> Option<String> {
    for line in text.split(['.', '!', '?', ';', '\n']) {
        let w: Vec<_> = words(line).collect();
        if !any(&w, "compare comparing contrast against versus vs between baseline reference beside beneath under edge side")
        { continue; }
        // The two sites must be supplied. 'Let's compare both' is an instruction,
        // not a missing second site. Keep their full wording in the notebook.
        if w.iter().enumerate().any(|(i, s)| {
            i >= 2
                && i + 2 < w.len()
                && (matches!(
                    s.as_str(),
                    "with" | "against" | "versus" | "vs" | "and" | "then"
                ) || s == "to" && any(&w[..i], "compare comparing contrast"))
                && !matches!(
                    w[i + 1].as_str(),
                    "i" | "we" | "hear" | "see" | "learn" | "find" | "listen" | "feel" | "check"
                )
                && w[..i].iter().any(|s| s.len() >= 3)
        }) {
            return Some(line.trim().chars().take(220).collect());
        }
    }
    None
}

fn local_surface(
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &SharedWorld<'_>,
    input: &[String],
) -> Option<String> {
    let idx: usize = n.location.rsplit('-').next()?.parse().ok()?;
    let room = origin.accepted.locations.get(idx)?;
    let sources: Vec<_> = std::iter::once(room.description.as_str())
        .chain(world.items.iter().map(String::as_str))
        .collect();
    // Resolve a noun phrase the player actually located in this room. Avoid
    // extrapolating an inaccessible object from a single matching adjective.
    for start in 0..input.len() {
        if !matches!(
            input[start].as_str(),
            "the" | "a" | "an" | "this" | "that" | "its"
        ) {
            continue;
        }
        let tail: Vec<_> = input[start + 1..]
            .iter()
            .take_while(|s| {
                is_subject(s)
                    && !matches!(
                        s.as_str(),
                        "s" | "while"
                            | "beneath"
                            | "under"
                            | "near"
                            | "beside"
                            | "against"
                            | "through"
                            | "where"
                            | "has"
                            | "is"
                    )
            })
            .take(5)
            .cloned()
            .collect();
        if tail.is_empty() {
            continue;
        }
        for offset in 0..tail.len() {
            let phrase = &tail[offset..];
            if sources.iter().any(|src| {
                words(src)
                    .collect::<Vec<_>>()
                    .windows(phrase.len())
                    .any(|w| w == phrase)
            }) {
                return Some(phrase.join(" "));
            }
        }
    }
    None
}

fn named_helper(n: &Participants<'_>, input: &[String], sense: Sense) -> Option<(String, String)> {
    if sense != Sense::Sound {
        return None;
    }
    let actors = &n.social.engine.state.actors;
    let mentioned: Vec<_> = actors
        .iter()
        .filter(|(id, a)| {
            id.as_str() != n.player
                && a.alive
                && words(&a.name)
                    .next()
                    .is_some_and(|first| has(input, &first))
        })
        .collect();
    let (id, actor) = match mentioned.as_slice() {
        [one] => *one,
        [] if any(input, "you") && any(input, "could would will can please") => {
            actors.get_key_value(n.listener)?
        }
        _ => return None,
    };
    Some((id.clone(), actor.name.clone()))
}

fn say(turn: &mut GameplayTurn, kind: CreatorGameplayKind, title: &str, line: &str, source: u64) {
    turn.quiet_rules = true;
    turn.read_only = true;
    turn.comparison = true;
    turn.field_comparison = true;
    turn.ending_text = None;
    turn.record(kind, title, line, source, None);
    turn.reply = Some(line.into());
}
fn ready(plan: &Plan, n: &Participants<'_>) -> String {
    let Some(reference) = plan.comparison.as_deref() else {
        return format!("What would you compare {} with? Choose the two spots and we'll use the same touch at each.",plan.sense.sample());
    };
    if plan.surface.is_none() {
        return "I have your two spots. Which object here are we comparing them on?".into();
    }
    if let Some((id, name)) = &plan.helper {
        if !n
            .social
            .engine
            .state
            .actors
            .get(id)
            .is_some_and(|a| a.alive && a.location == n.location)
        {
            return format!("I've kept your reference. {name} would have to come here for the pair. Who could take that part here instead?");
        }
        if !n.social.audience.contains(id) {
            return format!("I've got the reference. Bring {name} into the conversation so we can ask for the same light tap at each spot.");
        }
    }
    format!("I have your reference: “{reference}”. We'll repeat the pair on the {} in the same order. Tell me when to start.",plan.surface.as_deref().unwrap())
}

fn proposed_plan(
    sense: Sense,
    t: &str,
    input: &[String],
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &SharedWorld<'_>,
) -> Plan {
    let setup = t.chars().take(280).collect::<String>();
    let initial_pair = if any(
        input,
        "compare comparing contrast between versus against baseline",
    ) {
        pair(t)
    } else {
        None
    };
    Plan {
        sense,
        comparison: initial_pair,
        surface: local_surface(origin, n, world, input),
        helper: named_helper(n, input, sense),
        location: n.location.into(),
        informed: n.social.audience.clone(),
        setup,
        proposal_witnesses: n.social.audience.clone(),
    }
}

fn observe(
    book: &mut Notebook,
    plan: Plan,
    n: &Participants<'_>,
    t: &str,
    source: u64,
    turn: &mut GameplayTurn,
) {
    let record = Observation {
        sense: plan.sense,
        contact: skin_contact(&plan.setup, t),
        witnesses: n.social.audience.clone(),
        surface: plan.surface.unwrap(),
        reference: plan.comparison.unwrap(),
        helper: plan.helper,
        location: plan.location,
        source,
        purpose: plan.setup,
        proposal_witnesses: plan.proposal_witnesses,
    };
    let detail = format!(
        "{} Our reference was “{}”.",
        record.firsthand(n.listener, false),
        record.reference
    );
    say(
        turn,
        CreatorGameplayKind::Performed,
        "Paired observation",
        &detail,
        source,
    );
    turn.input_kind = CreatorInputKind::Mixed;
    if n.recipe.mark_comparisons() {
        turn.evidence_object = n
            .social
            .engine
            .seed
            .initial_world
            .as_ref()
            .and_then(|world| world.creator_rules.as_ref())
            .and_then(|rules| {
                rules
                    .practical_objects
                    .iter()
                    .find(|item| item.name.eq_ignore_ascii_case(&record.surface))
            })
            .map(|item| item.name.clone());
    }
    book.observed.push(record);
}

// Crosscurrent recorded the player's setup as dialogue. Resume that immediately
// preceding conversation without rewriting its receipt or trusting generated prose.
fn legacy_plan(
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &SharedWorld<'_>,
) -> Option<Plan> {
    let engine = n.social.engine;
    let mut reference = None;
    for receipt in engine.receipts().iter().rev().take(2) {
        let (line, speaker, listeners) = receipt.request().intent.addressed_dialogue()?;
        if speaker!=n.listener || listeners!=n.social.audience || !receipt.events().iter().any(|event|
            event.witnesses().contains(n.listener) && event.witnesses().contains(n.player)
            && matches!(event.outcome(), Effect::CreatorDialogue(effect) if effect.gameplay_version==Some(34)
                && effect.gameplay.iter().all(|g| matches!(g.kind,CreatorGameplayKind::Lead|CreatorGameplayKind::Setback|CreatorGameplayKind::Proposed)))) {
            return None;
        }
        let w: Vec<_> = words(line).collect();
        if let Some(sense) = Sense::proposed(&w) {
            if !line.trim_end().ends_with('?')
                || any(&w, "never refuse pretend rehearsed yesterday heard did")
            {
                return None;
            }
            let mut plan = proposed_plan(sense, line, &w, origin, n, world);
            plan.comparison = reference.or(plan.comparison);
            return Some(plan);
        }
        if reference.is_some() {
            return None;
        }
        reference = Some(pair(line)?);
    }
    None
}

// Record the player's stated course, never an off-screen person's assent or
// an unobserved physical change (e.g. whether an entire job was postponed).
fn chosen_course(text: &str, input: &[String]) -> Option<String> {
    if text.trim_end().ends_with('?')
        || any(input, "if maybe might could pretend imagine not never")
    {
        return None;
    }
    let lower = text.to_lowercase();
    let first_person = [
        "i'll ",
        "i’ll ",
        "i will ",
        "i have decided to ",
        "i've decided to ",
        "i’ve decided to ",
        "i choose to ",
        "i ",
    ]
    .iter()
    .find(|p| lower.starts_with(**p))?;
    let course = text
        .get(first_person.len()..)?
        .trim()
        .trim_end_matches(['.', '!']);
    let terms: Vec<_> = words(course).collect();
    let verb = terms.first()?.as_str();
    let pending = matches!(verb, "wait" | "delay" | "postpone" | "hold" | "defer")
        && any(&terms, "for until pending")
        && terms.len() > 3;
    let consult = matches!(verb, "ask" | "seek" | "get" | "request")
        && any(&terms, "another second independent")
        && any(&terms, "look opinion reading check");
    let own_risk =
        matches!(verb, "take" | "accept" | "assume" | "own") && any(&terms, "responsibility risk");
    ((pending || consult || own_risk) && course.chars().count() <= 150).then(|| course.to_owned())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    use CreatorGameplayKind as K;
    let t = text.trim();
    if t.starts_with(['"', '“', '\'', '‘', '(']) || any(input, "or") {
        return false;
    }
    if let Some(course) = chosen_course(t, input) {
        let basis = state
            .field_comparisons
            .observed
            .iter()
            .rev()
            .find(|record| {
                record.location == n.location
                    && record.witnesses.contains(n.listener)
                    && n.social.audience.is_subset(&record.witnesses)
            })
            .map(|r| r.source);
        if let Some(basis) = basis.filter(|source| {
            state.goal.as_ref().is_none_or(|g| g.source <= *source)
                || any(input, "comparison readings taps evidence")
        }) {
            let announced = format!("My goal is to {course}.");
            let terms = words(&announced).collect::<Vec<_>>();
            if resolve_player_goal(state, n, world, &announced, &terms, source, turn) {
                turn.field_comparison = true;
                turn.comparison = true;
                turn.read_only = true;
                let line=format!("I've heard your decision to {course}. The two readings didn't settle the question. That's as far as I'll sign for.");
                turn.reply = Some(line.clone());
                turn.record(
                    K::Lead,
                    "A decision after the readings",
                    &line,
                    source,
                    None,
                );
                turn.effects.last_mut().unwrap().conduct = Some(conduct::Conduct {
                    kind: conduct::ConductKind::AccountRecalled,
                    observer: n.listener.into(),
                    basis,
                    account: None,
                    goal: None,
                });
                return true;
            }
        }
    }
    let book = &mut state.field_comparisons;
    let question = t.ends_with('?');
    if book.pending.is_none() && (pair(t).is_some() || explicit_attempt(t, None)) {
        book.pending = legacy_plan(origin, n, world);
    }
    let asks_purpose =
        question && any(input, "trying hoping purpose") && any(input, "learn find establish test");
    let asks_limit = question
        && any(
            input,
            "prove proved establish rule infer conclude distinguish certain",
        )
        && any(input, "pair comparison taps tapping readings result");
    let asks_sites = question
        && (any(input, "reference baseline")
            || any(input, "where which what")
                && any(input, "spots sites edges points")
                && any(input, "compare compared tap taps tapped test checked"));
    let asks_helper = question
        && has(input, "who")
        && any(input, "tapped taps knocking helped repeated listened");
    let hearing = any(input, "taps tapped tapping sound sounds notes")
        || any(input, "hear heard") && input.len() <= 5;
    let recalling = question
        && any(
            input,
            "what did remember recall anything tell found heard witnessed",
        )
        && (hearing
            || any(input, "comparison airflow draught readings")
            || any(input, "both") && any(input, "spots readings"));
    if (recalling || asks_purpose || asks_sites || asks_helper || asks_limit)
        && !any(input, "could would might")
    {
        let modality = if hearing {
            Some(Sense::Sound)
        } else if any(input, "air airflow draught wrist") {
            Some(Sense::Air)
        } else {
            None
        };
        if let Some(record) = book.observed.iter().rev().find(|o| {
            modality.is_none_or(|s| s == o.sense)
                && o.witnesses.contains(n.listener)
                && n.social.audience.is_subset(&o.witnesses)
        }) {
            let answer = if asks_sites {
                format!(
                    "We used the pair you chose on the {}: “{}”.",
                    record.surface, record.reference
                )
            } else if asks_helper {
                match record.helper.as_ref() {
                    Some((id, _)) if id == n.listener => {
                        "I made the taps. We both listened.".to_owned()
                    }
                    Some((_, name)) => format!("{name} made the taps. I listened to both pairs."),
                    None => "You took the readings. I witnessed the comparison.".to_owned(),
                }
            } else if asks_purpose {
                if record.proposal_witnesses.contains(n.listener)
                    && n.social.audience.is_subset(&record.proposal_witnesses)
                {
                    format!(
                        "You put the question this way: “{}”. The pair didn't settle it.",
                        record.purpose
                    )
                } else {
                    "I can speak to the readings I witnessed. We couldn't tell the two sites apart reliably.".into()
                }
            } else {
                record.firsthand(n.listener, true)
            };
            say(turn, K::Lead, "Our comparison", &answer, source);
            turn.effects.last_mut().unwrap().conduct = Some(conduct::Conduct {
                kind: conduct::ConductKind::AccountRecalled,
                observer: n.listener.into(),
                basis: record.source,
                account: None,
                goal: None,
            });
            return true;
        }
        if let Some(pending) = book
            .pending
            .as_ref()
            .filter(|p| modality.is_none_or(|s| s == p.sense))
        {
            let heard_plan = pending.informed.contains(n.listener)
                && n.social.audience.is_subset(&pending.informed);
            let answer = if !heard_plan {
                "I didn't witness those readings. What did you find?".to_owned()
            } else if asks_sites {
                pending.comparison.as_ref().map_or_else(
                    || "We hadn't chosen the reference yet. What would you use?".to_owned(),
                    |sites| {
                        format!("I have your reference: “{sites}”. We've still to make the pair.")
                    },
                )
            } else {
                "We've discussed the comparison. We haven't made the pair together yet.".to_owned()
            };
            say(turn, K::Lead, "Firsthand account", &answer, source);
            return true;
        }
        if !book.observed.is_empty() && modality.is_some() {
            let answer = if book
                .observed
                .iter()
                .any(|r| Some(r.sense) == modality && r.witnesses.contains(n.listener))
            {
                "I was there. Ask me privately about what we saw together."
            } else {
                "I didn't witness those readings. What did you find?"
            };
            say(turn, K::Lead, "Firsthand account", answer, source);
            return true;
        }
    }

    let sense = Sense::proposed(input);
    let share = starts(input, &["i", "explain"])
        || starts(input, &["i", "share"])
        || starts(input, &["i", "describe"]);
    if share
        && any(
            input,
            "comparison proposal experiment tapping airflow readings",
        )
    {
        if let Some(plan) = book.pending.as_mut().filter(|p| p.location == n.location) {
            plan.informed.extend(n.social.audience.iter().cloned());
            plan.proposal_witnesses
                .extend(n.social.audience.iter().cloned());
            let answer = format!("You proposed “{}”. {}", plan.setup, ready(plan, n));
            say(turn, K::Shared, "Comparison shared", &answer, source);
            return true;
        }
    }
    let same = book.pending.as_ref().is_some_and(|p| {
        p.location == n.location
            && (p.informed.contains(n.listener)
                || p.helper.as_ref().is_some_and(|(id, _)| id == n.listener))
    });
    let known_method = book.pending.as_ref().filter(|_| same).map(|p| p.sense);
    let continue_method = same && (sense.is_none() || sense == known_method);
    let compares = pair(t);
    if continue_method {
        let p = book.pending.as_mut().unwrap();
        if !question
            && (starts(input, &["forget", "it"])
                || starts(input, &["call", "it", "off"])
                || starts(input, &["i", "changed", "my", "mind"]))
        {
            book.pending = None;
            say(
                turn,
                K::Declined,
                "Comparison set aside",
                "We'll leave the comparison there.",
                source,
            );
            return true;
        }
        if any(input, "instead") && any(input, "tap tapping knock knocking") {
            if let Some(helper) = named_helper(n, input, Sense::Sound) {
                p.helper = Some(helper);
                let answer = ready(p, n);
                say(turn, K::Agreed, "Revised comparison roles", &answer, source);
                return true;
            }
        }
        let local = local_surface(origin, n, world, input);
        let attempting = explicit_attempt(t, p.helper.as_ref().map(|(_, name)| name.as_str()));
        let answered = compares.is_some()
            && (p.comparison.is_none()
                || any(
                    input,
                    "instead rather compare comparing versus against reference baseline",
                ));
        let gives_surface = p.surface.is_none() && local.is_some() && !question && input.len() < 24;
        let asks_helper = p.helper.as_ref().is_some_and(|(id, _)| id == n.listener)
            && any(input, "tap taps tapping knock knocking")
            && question;
        let refers_to_pair = any(
            input,
            "both pair comparison compare tap taps knock spots readings",
        ) || sense.is_some()
            || p.sense == Sense::Sound && any(input, "listen")
            || p.sense == Sense::Air && any(input, "skin hand wrist fingers palm cheek")
            || input.len() <= 6 && any(input, "it them ahead proceed");
        if answered || gives_surface || attempting && refers_to_pair || asks_helper {
            if any(input, "never pretend imagine refuse") || question && !asks_helper {
                return false;
            }
            if p.surface.is_none() {
                p.surface = local;
            }
            if answered {
                p.comparison = compares;
            }
            if asks_helper {
                p.informed.extend(n.social.audience.iter().cloned());
                let reply = format!(
                    "I'll keep the taps light and use the same touch. {}",
                    ready(p, n)
                );
                say(
                    turn,
                    K::Agreed,
                    "Helper joins the comparison",
                    &reply,
                    source,
                );
                return true;
            }

            let allowed = p
                .helper
                .as_ref()
                .is_none_or(|(id, _)| n.social.audience.contains(id));
            // Drawing a new listener's attention to the procedure can share
            // the setup again. An unexplained pronoun cannot.
            let explains = answered
                || sense.is_some()
                || any(input, "tap taps knock compare comparison spots readings");
            if !n.social.audience.is_subset(&p.informed) && !explains {
                say(
                    turn,
                    K::Lead,
                    "Bring the listeners in",
                    "Which comparison are you asking everyone here to make?",
                    source,
                );
                return true;
            }
            p.informed.extend(n.social.audience.iter().cloned());
            if attempting && allowed && p.surface.is_some() && p.comparison.is_some() {
                let p = book.pending.take().unwrap();
                observe(book, p, n, t, source, turn);
            } else {
                let line = ready(p, n);
                let kind = if answered { K::Agreed } else { K::Lead };
                say(turn, kind, "Reference for the comparison", &line, source);
            }
            return true;
        }
    }
    let Some(sense) = sense else {
        return false;
    };
    if any(input, "never refuse pretend rehearsed yesterday heard did")
        || !question && any(input, "not cancel")
    {
        return false;
    }
    let plan = proposed_plan(sense, t, input, origin, n, world);
    if plan.surface.is_some()
        && plan.comparison.is_some()
        && plan
            .helper
            .as_ref()
            .is_none_or(|(id, _)| n.social.audience.contains(id))
        && explicit_attempt(t, plan.helper.as_ref().map(|(_, name)| name.as_str()))
    {
        observe(book, plan, n, t, source, turn);
        return true;
    }
    let line = ready(&plan, n);
    say(turn, K::Proposed, "Comparison proposed", &line, source);
    // Store what the player actually said, including the reason for testing.
    turn.effects.last_mut().unwrap().detail = format!("{} {}", plan.setup, line);
    book.pending = Some(plan);
    true
}
