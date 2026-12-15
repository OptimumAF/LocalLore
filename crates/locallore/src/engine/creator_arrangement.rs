use super::coordination::{
    is_placed_scene_object, stage_visit_object, visit_object_place, visit_site, VisitSite,
};
use super::*;
use crate::story_authoring::{CreatorSpeakerAgendaV1, InitialWorldOriginV1};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::engine) struct Arrangement {
    pub(super) id: u64,
    liaison: String,
    liaison_name: String,
    keeper: String,
    keeper_name: String,
    site: VisitSite,
    visitors: String,
    purpose: String,
    protection: &'static str,
    group_limit: Option<u8>,
    keeper_informed: bool,
    permission: Option<bool>,
    reported_visit: bool,
    first_group_returned: bool,
}

pub(super) fn any(input: &[String], options: &[&str]) -> bool {
    options.iter().any(|word| has(input, word))
}

pub(super) fn mentions(input: &[String], phrase: &str) -> bool {
    let phrase: Vec<_> = words(phrase).collect();
    !phrase.is_empty() && input.windows(phrase.len()).any(|window| window == phrase)
}

fn visitor_key(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies") {
        return format!("{stem}y");
    }
    match word {
        "children" => "child",
        "people" => "person",
        "men" => "man",
        "women" => "woman",
        _ => noun_key(word),
    }
    .into()
}

fn visitor_candidates(input: &[String]) -> impl Iterator<Item = &[String]> {
    input.iter().enumerate().filter_map(|(index, word)| {
        if !matches!(
            word.as_str(),
            "bring"
                | "lead"
                | "guide"
                | "escort"
                | "take"
                | "admit"
                | "show"
                | "meet"
                | "invite"
                | "let"
        ) {
            return None;
        }
        let rest = &input[index + 1..];
        let start = rest.iter().position(|word| {
            !matches!(
                word.as_str(),
                "the" | "a" | "an" | "some" | "all" | "our" | "those"
            ) && !word.chars().all(char::is_numeric)
        })?;
        let rest = &rest[start..];
        let len = rest
            .iter()
            .take(6)
            .take_while(|word| {
                !matches!(
                    word.as_str(),
                    "to" | "up"
                        | "upstairs"
                        | "down"
                        | "downstairs"
                        | "along"
                        | "through"
                        | "over"
                        | "into"
                        | "for"
                        | "from"
                        | "at"
                        | "in"
                        | "with"
                        | "see"
                        | "view"
                        | "visit"
                        | "come"
                        | "look"
                        | "meet"
                        | "gather"
                        | "enter"
                        | "have"
                        | "can"
                        | "and"
                        | "if"
                )
            })
            .count();
        (len > 0).then_some(&rest[..len])
    })
}

fn visitor_grounding<'a>(
    input: &[String],
    facts: impl Iterator<Item = &'a str>,
) -> Option<(String, String)> {
    let candidates: Vec<_> = visitor_candidates(input).collect();
    let mut match_found = None;
    for sentence in facts.flat_map(|fact| fact.split(['.', '!', '?', ';'])) {
        let known: Vec<_> = words(sentence).map(|word| visitor_key(&word)).collect();
        for candidate in &candidates {
            let overlap = (1..=candidate.len()).rev().find(|length| {
                let tail = &candidate[candidate.len() - length..];
                !tail.iter().any(|word| {
                    matches!(
                        word.as_str(),
                        "it" | "them" | "me" | "him" | "her" | "us" | "you" | "there"
                    )
                }) && known
                    .windows(*length)
                    .any(|window| window.iter().zip(tail).all(|(a, b)| *a == visitor_key(b)))
            });
            if let Some(length) = overlap.filter(|length| {
                match_found
                    .as_ref()
                    .is_none_or(|(best, _, _)| *length > *best)
            }) {
                let group = candidate[candidate.len() - length..].join(" ");
                match_found = Some((length, group, compact(sentence)));
            }
        }
    }
    match_found.map(|(_, group, reason)| (group, reason))
}

pub(super) fn authored_want(
    world: &SharedWorld<'_>,
    name: &str,
    agenda: Option<&CreatorSpeakerAgendaV1>,
) -> Option<String> {
    if let Some(want) = agenda.and_then(|agenda| agenda.want.as_ref()) {
        return Some(want.clone());
    }
    let name = words(name).collect::<Vec<_>>().join(" ");
    world.facts.iter().find_map(|fact| {
        fact.split(['.', '!', '?', ':', ';'])
            .map(str::trim)
            .find(|sentence| {
                let sentence = words(sentence).collect::<Vec<_>>().join(" ");
                ["wants to", "needs to", "prefers to", "plans to"]
                    .iter()
                    .any(|verb| sentence.starts_with(&format!("{name} {verb} ")))
            })
            .map(str::to_owned)
    })
}

impl Arrangement {
    fn new(
        engine: &Engine,
        names: &Participants<'_>,
        origin: &InitialWorldOriginV1,
        world: &SharedWorld<'_>,
        input: &[String],
        source: u64,
    ) -> Option<(Self, String)> {
        let prefix = engine.seed.id.strip_prefix("world-")?;
        let first = format!("a-{prefix}-1");
        let second = format!("a-{prefix}-2");
        let (keeper, swap) = if names.listener == first {
            (second, true)
        } else if names.listener == second {
            (first, false)
        } else {
            return None;
        };
        let keeper_actor = engine
            .state
            .actors
            .get(&keeper)
            .filter(|actor| actor.alive)?;
        let agendas = origin
            .creator_rules
            .as_ref()
            .and_then(|rules| rules.speaker_agendas.as_ref());
        let (liaison_agenda, keeper_agenda) = agendas.map_or((None, None), |agendas| {
            if swap {
                (agendas.lead.as_ref(), agendas.supporting.as_ref())
            } else {
                (agendas.supporting.as_ref(), agendas.lead.as_ref())
            }
        });
        let liaison_want = authored_want(world, names.speaker_name, liaison_agenda)?;
        let keeper_want = authored_want(world, &keeper_actor.name, keeper_agenda)?;
        let site = visit_site(world, names, &liaison_want, &keeper_want)?;
        let public_context = liaison_agenda
            .and_then(|agenda| agenda.stakes.as_deref())
            .into_iter()
            .chain(world.facts.iter().copied());
        let (visitors, reason) = visitor_grounding(input, public_context)?;
        if names.recipe.negotiation() && is_placed_scene_object(world, names, &visitors)
            || [&site.object, &site.original, &site.destination, &site.route]
                .into_iter()
                .any(|place| {
                    place.split_whitespace().last().map(visitor_key)
                        == visitors.split_whitespace().last().map(visitor_key)
                })
        {
            return None;
        }
        let seen = words(&reason).collect::<Vec<_>>();
        let target = seen
            .windows(2)
            .position(|pair| pair[0] == "to" && matches!(pair[1].as_str(), "see" | "view" | "look"))
            .map(|index| seen[index + 2..].join(" "))
            .filter(|target| !target.is_empty());
        let purpose = target.map_or_else(
            || format!("see what is being kept in the {}", site.object),
            |target| format!("see {target}"),
        );
        let container = site.object.split_whitespace().last().is_some_and(|word| {
            matches!(
                word,
                "case" | "box" | "chest" | "trunk" | "cabinet" | "crate"
            )
        });
        let dry = words(&site.destination).any(|word| word == "dry");
        let protection = match (container, dry) {
            (true, true) => "stays dry and closed",
            (true, false) => "stays closed",
            (false, true) => "stays dry",
            _ => "stays in place",
        };
        let plan = Self {
            id: source,
            liaison: names.listener.into(),
            liaison_name: names.speaker_name.into(),
            keeper,
            keeper_name: keeper_actor.name.clone(),
            site,
            visitors,
            purpose,
            protection,
            group_limit: None,
            keeper_informed: false,
            permission: None,
            reported_visit: false,
            first_group_returned: false,
        };
        plan.at_site(input).then_some((plan, reason))
    }

    fn at_site(&self, input: &[String]) -> bool {
        mentions(input, &self.site.destination)
            || mentions(input, &self.site.route)
            || self
                .site
                .destination
                .split_whitespace()
                .last()
                .is_some_and(|place| has(input, place))
            || any(input, &["upstairs", "up", "downstairs", "down"])
                && any(
                    &words(&self.site.route).collect::<Vec<_>>(),
                    &["stairs", "steps", "stairway", "staircase"],
                )
    }

    fn mentions_visit(&self, input: &[String]) -> bool {
        self.mentions_group(input) || self.at_site(input)
    }

    fn mentions_group(&self, input: &[String]) -> bool {
        let visitor = self.visitors.split_whitespace().last().map(visitor_key);
        input.iter().any(|word| {
            visitor
                .as_ref()
                .is_some_and(|visitor| *visitor == visitor_key(word))
        }) || any(input, &["visit", "visiting", "tour", "visitors", "viewing"])
    }

    fn grouping(&self) -> String {
        self.group_limit.map_or_else(
            || "in small groups".into(),
            |size| {
                if size == 1 {
                    "one at a time".into()
                } else {
                    format!("at most {size} at a time")
                }
            },
        )
    }

    fn terms(&self) -> String {
        format!(
            "{} escorts the {} along the {} to the {} {} to {}. The {} {} there and visitors leave it alone.",
            self.liaison_name, self.visitors, self.site.route, self.site.destination, self.grouping(), self.purpose, self.site.object, self.protection
        )
    }

    fn work(&self, work: Work) -> Action {
        Action {
            work,
            subject: if work == Work::Visit {
                self.visitors.clone()
            } else {
                self.site.object.clone()
            },
            half: false,
            destination: Some(self.site.destination.clone()),
            material: None,
        }
    }
}

fn reply(
    turn: &mut GameplayTurn,
    kind: CreatorGameplayKind,
    title: &str,
    detail: String,
    source: u64,
    id: u64,
) {
    turn.quiet_rules = true;
    turn.ending_text = None;
    turn.record(kind, title, &detail, source, Some(id));
    turn.reply = Some(detail);
}

fn request_verb(input: &[String], person: &str, verbs: &[&str]) -> bool {
    let addressed = words(person).collect::<Vec<_>>();
    let action = input.strip_prefix(addressed.as_slice()).unwrap_or(input);
    let action = if starts(action, &["i", "ask"])
        || starts(action, &["ask"])
        || starts(action, &["i", "tell"])
    {
        action
            .iter()
            .position(|word| word == "to")
            .map_or(action, |index| &action[index + 1..])
    } else {
        [
            &["could", "you", "please"][..],
            &["can", "you", "please"][..],
            &["would", "you", "please"][..],
            &["please"][..],
            &["could", "you"][..],
            &["can", "you"][..],
            &["would", "you"][..],
            &["will", "you"][..],
            &["let", "s"][..],
            &["i"][..],
            &["we"][..],
        ]
        .into_iter()
        .find(|prefix| starts(action, prefix))
        .map_or(action, |prefix| &action[prefix.len()..])
    };
    action
        .first()
        .is_some_and(|verb| verbs.contains(&verb.as_str()))
}

const ESCORT_VERBS: &[&str] = &["bring", "lead", "guide", "escort", "take", "admit", "show"];

// A readiness update can precede the actual instruction. Only discard a
// positive readiness clause, never a condition, quoted order or refusal.
fn after_readiness(
    text: &str,
    participants: &Participants<'_>,
    plan: &Arrangement,
) -> Option<Vec<String>> {
    let (first, rest) = text.split_once(['.', '!'])?;
    let rest = rest.trim_start();
    if rest.starts_with(['"', '\'', '`', '(']) {
        return None;
    }
    let mut instruction: Vec<_> = words(rest).collect();
    if participants.recipe.contextual_requests() {
        let statement = first.trim();
        let statement = match statement.rsplit_once(',') {
            Some((statement, name))
                if name.trim().eq_ignore_ascii_case(participants.speaker_name) =>
            {
                statement
            }
            _ => statement,
        };
        let statement = words(statement).collect::<Vec<_>>().join(" ");
        if let Some(subject) = statement
            .strip_suffix(" is ready")
            .or_else(|| statement.strip_suffix(" are ready"))
        {
            let group = subject.strip_prefix("the ").unwrap_or(subject);
            let first_group = group.strip_prefix("first ").is_some_and(|noun| {
                matches!(noun, "person" | "pair" | "couple" | "group" | "batch")
            });
            if first_group || matches!(group, "rest" | "others") || group == plan.visitors {
                // Carry the subject into a direct order so "escort them" keeps
                // the agreed party size and never silently advances every visitor.
                if let Some(i) = instruction
                    .windows(2)
                    .position(|pair| ESCORT_VERBS.contains(&pair[0].as_str()) && pair[1] == "them")
                {
                    instruction.splice(i + 1..i + 2, words("the").chain(words(group)));
                }
                return Some(instruction);
            }
        }
    }
    let first = words(first).collect::<Vec<_>>().join(" ");
    if !matches!(
        first.as_str(),
        "they re ready"
            | "they are ready"
            | "we re ready"
            | "we are ready"
            | "everyone is ready"
            | "everybody is ready"
            | "all ready"
    ) {
        return None;
    }
    Some(instruction)
}

fn permission_request(input: &[String], question: bool, plan: &Arrangement) -> bool {
    if input
        .first()
        .is_some_and(|word| matches!(word.as_str(), "what" | "why" | "when" | "whether" | "if"))
    {
        return false;
    }
    let liaison = words(&plan.liaison_name).next();
    let permission = any(
        input,
        &[
            "permission",
            "approve",
            "allow",
            "agree",
            "consent",
            "okay",
            "mind",
        ],
    ) || input.windows(2).any(|pair| {
        matches!(pair[0].as_str(), "can" | "could" | "may")
            && (matches!(pair[1].as_str(), "we" | "they" | "he" | "she" | "i")
                || liaison.as_deref() == Some(pair[1].as_str()))
    });
    let asks = has(input, "ask")
        && (has(input, "if") || has(input, "whether"))
        && any(input, &["can", "could", "may"]);
    asks || permission && (question || any(input, &["ask", "please", "permission"]))
}

fn contrary_terms(input: &[String]) -> bool {
    [
        &["without", "permission"][..],
        &["without", "an", "escort"][..],
        &["without", "you"][..],
        &["all", "at", "once"][..],
        &["on", "their", "own"][..],
        &["let", "them", "touch"][..],
        &["let", "them", "handle"][..],
        &["let", "everyone", "in"][..],
        &["take", "them", "home"][..],
        &["leave", "it", "open"][..],
    ]
    .iter()
    .any(|phrase| {
        input
            .windows(phrase.len())
            .any(|window| starts(window, phrase))
    }) || input.windows(2).any(|pair| {
        matches!(pair[0].as_str(), "can" | "may" | "will")
            && matches!(pair[1].as_str(), "touch" | "handle" | "open" | "remove")
    })
}

fn group_limit(input: &[String]) -> Option<u8> {
    if any(input, &["pairs", "couples"]) {
        return Some(2);
    }
    let number = |word: &str| match word {
        "one" | "single" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        value => value.parse::<u8>().ok(),
    };
    for (i, token) in input.iter().enumerate() {
        if let Some(size) = number(token) {
            let rest = &input[i + 1..];
            if starts(rest, &["at", "a", "time"])
                || rest.len() >= 4 && starts(&rest[1..], &["at", "a", "time"])
                || i >= 2 && starts(&input[i - 2..], &["groups", "of"])
            {
                return Some(size);
            }
        }
    }
    None
}

fn incompatible_terms(input: &[String], current: bool) -> bool {
    if !current {
        return contrary_terms(input);
    }
    // Resolve the polarity of each restricted action within its own clause.
    // A ban on handling is a protective term, even following a positive invitation.
    for (i, word) in input.iter().enumerate() {
        if !matches!(word.as_str(), "touch" | "handle" | "open" | "remove") {
            continue;
        }
        let start = input[..i]
            .iter()
            .rposition(|w| matches!(w.as_str(), "but" | "though" | "however" | "and"))
            .map_or(0, |n| n + 1);
        let before = &input[start.max(i.saturating_sub(6))..i];
        let barred = any(
            before,
            &[
                "nobody", "never", "not", "no", "cannot", "without", "don", "mustn", "can", "won",
                "shouldn",
            ],
        );
        let barred =
            barred && (!has(before, "can") || any(before, &["nobody", "never", "not", "no", "t"]));
        if !barred
            && (before
                .last()
                .is_some_and(|w| matches!(w.as_str(), "may" | "can" | "will" | "to"))
                || any(
                    before,
                    &[
                        "let",
                        "letting",
                        "allow",
                        "allowing",
                        "allowed",
                        "permit",
                        "permitting",
                        "encourage",
                    ],
                )
                || mentions(before, "leave it"))
        {
            return true;
        }
    }
    let together = input.iter().enumerate().any(|(i, word)| {
        if !matches!(word.as_str(), "once" | "together") {
            return false;
        }
        let clause_start = input[..i]
            .iter()
            .rposition(|w| matches!(w.as_str(), "but" | "and" | "however"))
            .map_or(0, |j| j + 1);
        let clause = &input[clause_start..i];
        any(clause, &["all", "everyone", "everybody", "entire", "whole"])
            && !any(clause, &["never", "not", "no", "cannot", "t"])
    });
    together
        || [
            "without permission",
            "without an escort",
            "without you",
            "all at once",
            "on their own",
            "let everyone in",
            "take them home",
            "unescorted",
        ]
        .iter()
        .any(|phrase| {
            let tokens = words(phrase).collect::<Vec<_>>();
            input.windows(tokens.len()).enumerate().any(|(i, part)| {
                part == tokens.as_slice()
                    && !any(
                        &input[i.saturating_sub(3)..i],
                        &["not", "never", "cannot", "t"],
                    )
            })
        })
}

fn reported_assent(input: &[String]) -> bool {
    any(
        input,
        &[
            "agreed",
            "approved",
            "consented",
            "permission",
            "allowed",
            "yes",
            "accepted",
            "okay",
            "approves",
            "agrees",
            "allows",
            "authorizes",
            "authorized",
            "permits",
        ],
    ) || [
        "happy for",
        "happy with",
        "fine with",
        "fine by",
        "on board",
        "all right with",
        "no objection",
        "go ahead",
        "gave us the green light",
        "gave the green light",
        "gave her blessing",
        "gave his blessing",
        "said we can",
        "said you can",
        "doesn t mind",
        "does not mind",
    ]
    .iter()
    .any(|p| mentions(input, p))
}

fn report_permission(
    input: &[String],
    plan: &Arrangement,
    question: bool,
    current: bool,
) -> Option<bool> {
    if question
        || any(
            input,
            &["maybe", "suppose", "imagine", "pretend", "hypothetically"],
        )
        || input
            .iter()
            .position(|word| word == "if")
            .is_some_and(|index| {
                !(current && reported_assent(&input[..index])
                    || any(
                        &input[..index],
                        &["approved", "agreed", "gave", "allowed", "said", "yes"],
                    ))
            })
        || !(mentions(input, &plan.keeper_name)
            || any(input, &["she", "he", "her", "his", "they", "their"]))
    {
        return None;
    }
    if current
        && [
            "not happy",
            "not fine with",
            "not on board",
            "isn t happy",
            "isn t fine",
            "did not agree",
            "does not agree",
            "t give permission",
            "not approved",
            "no longer agrees",
            "cannot go ahead",
            "won t permit",
            "refuses",
            "objects to the visit",
        ]
        .iter()
        .any(|phrase| mentions(input, phrase))
    {
        return Some(false);
    }
    if any(input, &["refused", "denied", "declined"])
        || [
            "said no",
            "answered no",
            "no permission",
            "t agree",
            "t approve",
            "t allow",
        ]
        .iter()
        .any(|phrase| mentions(input, phrase))
    {
        return Some(false);
    }
    if current {
        return reported_assent(input).then_some(true);
    }
    any(
        input,
        &[
            "agreed",
            "approved",
            "consented",
            "permission",
            "allowed",
            "yes",
            "accepted",
            "okay",
        ],
    )
    .then_some(true)
}

fn retire(input: &[String], question: bool, visit: bool) -> bool {
    !question
        && (visit || any(input, &["it", "this", "plan"]))
        && (any(input, &["cancel", "scrap", "abandon"])
            || [
                "call off",
                "not going ahead",
                "won t proceed",
                "won t bring",
                "won t do it",
            ]
            .iter()
            .any(|phrase| mentions(input, phrase)))
}

pub(super) fn goal(
    state: &CreatorState,
    names: &Participants<'_>,
    input: &[String],
) -> Option<(Action, String)> {
    let plan = state.arrangements.iter().rev().find(|plan| {
        (plan.liaison == names.listener || plan.keeper == names.listener && plan.reported_visit)
            && (plan.mentions_visit(input) || mentions(input, &plan.site.object))
    })?;
    let agreement = state
        .agreements
        .iter()
        .find(|agreement| agreement.id == plan.id)?;
    if agreement.status != CreatorAgreementStatus::Fulfilled
        && agreement.status != CreatorAgreementStatus::Declined
        && any(
            input,
            &[
                "bring", "guide", "lead", "show", "escort", "arrange", "visit",
            ],
        )
    {
        return Some((
            plan.work(Work::Visit),
            format!("We can work toward the visit. {}", plan.terms()),
        ));
    }
    let trusted = agreement.status == CreatorAgreementStatus::Fulfilled
        && (plan.liaison == names.listener || plan.reported_visit);
    (trusted && access_activity(input)).then(|| {
        (plan.work(Work::Access), format!(
            "You kept the terms of the visit. For this, I can take you back to the {} myself. Ask me when you're ready.",
            plan.site.destination
        ))
    })
}

fn access_activity(input: &[String]) -> bool {
    any(
        input,
        &[
            "inspect",
            "check",
            "look",
            "see",
            "review",
            "inventory",
            "examine",
            "revisit",
            "visit",
            "return",
        ],
    )
}

fn asks_for_terms(input: &[String]) -> bool {
    [
        "what would convince you",
        "what would change your mind",
        "what would make it acceptable",
        "what would make this acceptable",
        "what would make that work",
        "what will it take",
        "how can i convince you",
        "what are your terms",
    ]
    .iter()
    .any(|phrase| mentions(input, phrase))
        || input.ends_with(&words("what would you need").collect::<Vec<_>>())
        || input.ends_with(&words("what do you need").collect::<Vec<_>>())
}

#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn resolve(
    engine: &Engine,
    state: &mut CreatorState,
    names: &Participants<'_>,
    turn: &mut GameplayTurn,
    origin: &InitialWorldOriginV1,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    source: u64,
) -> bool {
    if text.trim_start().starts_with(['"', '\'', '`', '(']) || goal_start(text, input).is_some() {
        return false;
    }
    let question = text.trim_end().ends_with('?')
        || names.recipe.physical_access()
            && text.split_once('?').is_some_and(|(asked, _)| {
                words(asked).next().is_some_and(|word| {
                    matches!(
                        word.as_str(),
                        "can" | "could" | "would" | "may" | "might" | "what" | "how"
                    )
                })
            });
    let latest = state
        .arrangements
        .iter()
        .rposition(|plan| plan.liaison == names.listener || plan.keeper == names.listener);
    if let Some(index) = latest {
        let plan = state.arrangements[index].clone();
        if let Some(agreement) = state
            .agreements
            .iter()
            .position(|agreement| agreement.id == plan.id)
        {
            if progress(
                state, names, turn, world, text, input, question, source, index, agreement, &plan,
            ) {
                return true;
            }
        }
    }

    if !question
        || !any(
            input,
            &[
                "bring", "lead", "guide", "escort", "take", "admit", "visit", "show", "come",
                "meet", "invite", "let",
            ],
        )
        || !any(
            input,
            &["if", "could", "can", "would", "may", "what", "how", "need"],
        )
    {
        return false;
    }
    let Some((plan, reason)) = Arrangement::new(engine, names, origin, world, input, source) else {
        return false;
    };
    if state.agreements.len() >= 64 {
        turn.setback(
            "We have too many arrangements to keep track of right now.",
            source,
        );
        return true;
    }
    let detail = if names.recipe.physical_access() {
        format!("{reason}. I could take the {} in small groups. Ask {} if we can {} at the {} while the {} {}. I'll wait here until you bring me an answer.", plan.visitors, plan.keeper_name, plan.purpose, plan.site.destination, plan.site.object, plan.protection)
    } else {
        format!("{reason}. We could do this in small groups. I can escort the {} along the {} to the {} so they can {}. Ask {} to approve a visit where the {} {} and nobody handles it. Then tell me their answer.", plan.visitors, plan.site.route, plan.site.destination, plan.purpose, plan.keeper_name, plan.site.object, plan.protection)
    };
    let terms = plan.terms();
    state.agreements.push(CreatorAgreement {
        id: source,
        partner: plan.liaison_name.clone(),
        promisor_id: None,
        partner_id: Some(plan.liaison.clone()),
        terms: terms.clone(),
        status: CreatorAgreementStatus::Proposed,
        source,
        listener: plan.liaison.clone(),
        action: None,
        reserve: false,
    });
    state.arrangements.push(plan);
    turn.record(
        CreatorGameplayKind::Proposed,
        "Visit proposed",
        &terms,
        source,
        Some(source),
    );
    reply(
        turn,
        CreatorGameplayKind::Lead,
        "Permission needed",
        detail,
        source,
        source,
    );
    true
}

#[allow(clippy::too_many_arguments)]
fn progress(
    state: &mut CreatorState,
    names: &Participants<'_>,
    turn: &mut GameplayTurn,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    question: bool,
    source: u64,
    index: usize,
    agreement: usize,
    plan: &Arrangement,
) -> bool {
    use CreatorAgreementStatus as Status;
    use CreatorGameplayKind as Effect;
    let status = state.agreements[agreement].status;
    let updated = names.recipe.negotiation();
    let requested_limit = updated.then(|| group_limit(input)).flatten();
    let incompatible = incompatible_terms(input, updated)
        || requested_limit.is_some_and(|size| size == 0 || size > plan.group_limit.unwrap_or(5));
    let keeper = plan.keeper == names.listener;
    let visit = plan.mentions_visit(input);
    let carries_terms =
        plan.mentions_group(input) && (plan.at_site(input) || mentions(input, &plan.liaison_name));
    let reference = any(
        input,
        &["them", "they", "it", "plan", "arrangement", "permission"],
    );
    let instruction = names
        .recipe
        .outcome_requests()
        .then(|| after_readiness(text, names, plan))
        .flatten();
    let instruction = instruction.as_deref().unwrap_or(input);
    let first_group = names.recipe.outcome_requests()
        && has(instruction, "first")
        && any(instruction, &["person", "pair", "couple", "group", "batch"]);
    let remainder = names.recipe.outcome_requests()
        && (mentions(instruction, "the others")
            || mentions(instruction, "the rest")
            || mentions(instruction, "each group")
            || mentions(instruction, "everyone"));
    let escort = request_verb(instruction, names.speaker_name, ESCORT_VERBS)
        && (plan.mentions_group(instruction)
            || has(instruction, "them")
            || first_group && (plan.at_site(instruction) || plan.keeper_informed)
            || remainder && plan.first_group_returned);
    let begin = request_verb(input, names.speaker_name, &["start", "begin", "proceed"])
        && (plan.mentions_group(input) || reference);
    let go_ahead = request_verb(input, names.speaker_name, &["go"]) && mentions(input, "go ahead");
    let finish = (escort || begin || go_ahead)
        && !any(
            input,
            &[
                "if", "unless", "wouldn", "couldn", "won", "don", "never", "not",
            ],
        );
    let visit_status = !updated
        || any(
            input,
            &[
                "visit",
                "escorted",
                "permission",
                "arrangement",
                "plan",
                "trip",
            ],
        )
        || plan.at_site(input)
        || starts(input, &["where", "are"])
        || starts(input, &["where", "did"])
        || starts(input, &["what", "happened"]);
    let personal_escort = updated
        && has(input, "me")
        && plan.at_site(input)
        && request_verb(
            input,
            names.speaker_name,
            &["escort", "guide", "take", "lead", "bring", "accompany"],
        );
    let response = if question && asks_for_terms(input) {
        let detail = if keeper && !plan.keeper_informed && !carries_terms {
            "Tell me which visit you have in mind. Who would be coming, and where?".into()
        } else if keeper {
            state.arrangements[index].keeper_informed = true;
            format!(
                "I'd trust {} to escort the {} in small groups. The {} {} at the {}, and nobody handles it. Bring me those terms before anyone goes up.",
                plan.liaison_name, plan.visitors, plan.site.object, plan.protection, plan.site.destination,
            )
        } else if status == Status::Agreed {
            format!("I'm ready to take them up. {0}", plan.terms())
        } else if status == Status::Fulfilled {
            format!("We've already done the visit. If you'd like to return yourself, I can escort you to the {}.", plan.site.destination)
        } else {
            format!(
                "I'd need {} to agree to this. {} Ask directly, then tell me the answer.",
                plan.keeper_name,
                plan.terms()
            )
        };
        (Effect::Lead, "Terms for the visit", detail)
    } else if status == Status::Fulfilled {
        if keeper
            && !question
            && mentions(input, &plan.liaison_name)
            && any(input, &["escorted", "brought", "led", "took", "showed"])
            && (plan.mentions_group(input) || has(input, "them"))
            && !any(input, &["if", "maybe", "not", "never", "suppose"])
            && !incompatible
        {
            state.arrangements[index].reported_visit = true;
            (
                Effect::Lead,
                "Visit reported",
                format!(
                    "I hear that {} showed them the {} under our terms. Thanks for tending to it.",
                    plan.liaison_name, plan.site.object
                ),
            )
        } else if (!keeper || plan.reported_visit)
            && (personal_escort
                || state.goal.as_ref().is_some_and(|goal| {
                    goal.status == CreatorGoalStatus::Active
                        && goal.action.as_ref() == Some(&plan.work(Work::Access))
                }) && (visit || reference || mentions(input, &plan.site.object))
                    && access_activity(input))
            && !incompatible
            && !any(input, &["if", "unless", "maybe", "not", "remove", "open"])
            && (!has(input, "take") || mentions(input, "take me"))
            && (!question
                || personal_escort
                || request_verb(
                    input,
                    names.speaker_name,
                    &["show", "take", "let", "lead", "come"],
                ))
        {
            if visit_object_place(state, world, names, &plan.site).as_deref()
                != Some(plan.site.destination.as_str())
            {
                return false;
            }
            turn.input_kind = CreatorInputKind::Mixed;
            complete_goal(state, turn, source, |required| {
                required == &plan.work(Work::Access)
            });
            (Effect::Performed, "Escorted access", format!("I take you along the {} to the {}. You're free to look through what you can see there with me. The {} stays where it is.", plan.site.route, plan.site.destination, plan.site.object))
        } else if updated
            && !keeper
            && question
            && has(input, "where")
            && mentions(input, &plan.site.object)
        {
            (
                Effect::Lead,
                "Last witnessed location",
                format!(
                    "I saw the {} at the {} when I took the {} up. We left it there.",
                    plan.site.object, plan.site.destination, plan.visitors
                ),
            )
        } else if !keeper && (visit || reference) && (question && visit_status || finish) {
            (Effect::Lead, "Visit completed", format!("I escorted the {} to the {} in small groups, then brought them back. The {} stayed at the {}. If you need a closer look yourself, I can take you back with me.", plan.visitors, plan.site.destination, plan.site.object, plan.site.destination))
        } else if keeper
            && (visit || reference)
            && question
            && visit_status
            && plan.permission == Some(true)
        {
            let detail = if plan.reported_visit {
                format!("You told me how the visit went. I can take you back to the {} if you need to look again.", plan.site.destination)
            } else {
                format!(
                    "I gave permission under our terms. Tell me how things went with {}.",
                    plan.liaison_name
                )
            };
            (Effect::Lead, "Visit follow-up", detail)
        } else {
            return false;
        }
    } else if status == Status::Declined {
        if updated && finish {
            (Effect::Setback, "Visit declined", format!("I'm keeping the {} here. {} declined those terms. Bring a new proposal before asking anyone to go.", plan.visitors, plan.keeper_name))
        } else if question
            && visit_status
            && (visit || reference)
            && !any(input, &["if", "could", "can", "may"])
            && any(input, &["what", "why", "where", "did", "still", "happened"])
        {
            (
                Effect::Lead,
                "Visit called off",
                if plan.first_group_returned {
                    format!("The first group saw the {}. The rest of the visit is off. We can discuss a new plan for the others.", plan.site.object)
                } else {
                    format!("That visit is off. The {} haven't been taken to the {}. We can discuss a new plan.", plan.visitors, plan.site.destination)
                },
            )
        } else {
            return false;
        }
    } else if retire(input, question, visit) && (!keeper || plan.permission.is_some()) {
        state.agreements[agreement].status = Status::Declined;
        state.agreements[agreement].source = source;
        (
            Effect::Declined,
            "Visit called off",
            if plan.first_group_returned {
                "We'll stop here. The first group is back and the remaining visitors will stay here.".into()
            } else {
                format!(
                    "We'll call off the visit. The {} won't be taken to the {} under this plan.",
                    plan.visitors, plan.site.destination
                )
            },
        )
    } else if keeper {
        let asking_permission = permission_request(input, question, plan)
            || updated
                && question
                && input.iter().enumerate().any(|(i, word)| {
                    if !matches!(word.as_str(), "can" | "could" | "may" | "might") {
                        return false;
                    }
                    let tail = &input[i + 1..];
                    let clause_end = tail
                        .iter()
                        .position(|w| matches!(w.as_str(), "if" | "unless" | "but"))
                        .unwrap_or(tail.len());
                    let subject_and_action = &tail[..clause_end];
                    (group_limit(subject_and_action).is_some()
                        || plan.mentions_group(subject_and_action))
                        && any(
                            subject_and_action,
                            &[
                                "come", "see", "view", "visit", "enter", "go", "look", "join",
                            ],
                        )
                        && !any(subject_and_action, &["not", "never"])
                });
        // A first approach to the keeper can introduce the proposal without
        // repeating the group's name. Require the player to identify the
        // actual escort and an object or destination known to the keeper.
        let introduces_escort = names.recipe.physical_access()
            && asking_permission
            && mentions(input, &plan.liaison_name)
            && (mentions(input, &plan.site.object) || plan.at_site(input))
            && (requested_limit.is_some() || plan.mentions_group(input))
            && any(
                input,
                &["escort", "bring", "guide", "lead", "accompany", "show"],
            );
        let asks_about_plan = introduces_escort
            || plan.keeper_informed && (visit || reference)
            || carries_terms
            || plan.mentions_group(input) && asking_permission;
        if !asks_about_plan {
            return false;
        }
        if !asking_permission {
            if !carries_terms
                || !any(
                    input,
                    &["tell", "explain", "report", "suggests", "proposes", "wants"],
                )
            {
                return false;
            }
            state.arrangements[index].keeper_informed = true;
            (Effect::Lead, "Visit discussed", format!(
                "I can consider that. The {} {} at the {}. Ask me about small groups going with {}.",
                plan.site.object, plan.protection, plan.site.destination, plan.liaison_name,
            ))
        } else if incompatible {
            state.arrangements[index].keeper_informed = true;
            if plan.permission != Some(true) {
                state.arrangements[index].permission = Some(false);
            }
            (Effect::Lead, "Permission refused", format!("I won't permit that. The {} {} at the {}. Ask for an escorted visit in small groups where no one handles it.", plan.site.object, plan.protection, plan.site.destination))
        } else {
            state.arrangements[index].keeper_informed = true;
            let place = visit_object_place(state, world, names, &plan.site);
            let staged = place.as_deref() == Some(&plan.site.original);
            if !staged && place.as_deref() != Some(&plan.site.destination) {
                (Effect::Setback, "Visit still open", format!("Locate the {} before we bring anyone through. It has to be secured at the {} first.", plan.site.object, plan.site.destination))
            } else {
                if staged {
                    stage_visit_object(state, world, names, &plan.site, source);
                    let moved = format!(
                        "I move the {} from the {} to the {}.",
                        plan.site.object, plan.site.original, plan.site.destination
                    );
                    turn.input_kind = CreatorInputKind::Mixed;
                    turn.record(
                        Effect::Performed,
                        "Viewing space prepared",
                        &moved,
                        source,
                        Some(plan.id),
                    );
                }
                state.arrangements[index].permission = Some(true);
                if let Some(size) = requested_limit {
                    let revised = &mut state.arrangements[index];
                    if revised.group_limit != Some(size) {
                        revised.group_limit = Some(size);
                        state.agreements[agreement].terms = revised.terms();
                        state.agreements[agreement].status = Status::Proposed;
                        state.agreements[agreement].source = source;
                    }
                }
                let preparation = if staged {
                    format!(
                        "I've moved the {} to the {}. ",
                        plan.site.object, plan.site.destination
                    )
                } else {
                    String::new()
                };
                (Effect::Lead, "Permission given", format!("{preparation}Yes. Tell {} they can escort the {} {}. The {} {} at the {}, and nobody handles it.", plan.liaison_name, plan.visitors, state.arrangements[index].grouping(), plan.site.object, plan.protection, plan.site.destination))
            }
        }
    } else if let Some(reported) = report_permission(input, plan, question, updated) {
        if plan.permission != Some(reported) || (reported && incompatible) {
            (Effect::Setback, "Permission unconfirmed", format!("I need {}'s actual answer before anyone goes up. Ask directly and come back with the terms.", plan.keeper_name))
        } else if reported {
            state.agreements[agreement].status = Status::Agreed;
            state.agreements[agreement].source = source;
            (
                Effect::Agreed,
                "Visit agreed",
                if names.recipe.physical_access() {
                    format!("I'll take the {} {} and make sure nobody handles the {}. Give me the word when they're ready.", plan.visitors, plan.grouping(), plan.site.object)
                } else {
                    format!(
                        "Then we're agreed. {} I can take them up when you say to begin.",
                        plan.terms()
                    )
                },
            )
        } else {
            state.agreements[agreement].status = Status::Declined;
            state.agreements[agreement].source = source;
            (Effect::Declined, "Permission refused", format!("I'll keep the {} here. We can seek different terms with {} or find another way for them to see.", plan.visitors, plan.keeper_name))
        }
    } else if finish {
        if status != Status::Agreed {
            (
                Effect::Setback,
                "Permission still needed",
                format!(
                    "Ask {} for permission first, then tell me what was agreed.",
                    plan.keeper_name
                ),
            )
        } else if incompatible
            || visit_object_place(state, world, names, &plan.site).as_deref()
                != Some(&plan.site.destination)
        {
            (
                Effect::Setback,
                "Visit still open",
                format!(
                    "I can take them up under the agreed terms once the {} is ready at the {}.",
                    plan.site.object, plan.site.destination
                ),
            )
        } else if first_group
            && plan.group_limit == Some(1)
            && any(instruction, &["pair", "couple"])
        {
            (Effect::Setback, "Group size exceeds permission", "Only one visitor at a time under these terms. I can take the first person through.".into())
        } else if first_group && !remainder {
            if plan.first_group_returned {
                (Effect::Lead, "First group returned", "The first group has already been through. The others are still waiting with me.".into())
            } else {
                state.arrangements[index].first_group_returned = true;
                turn.input_kind = CreatorInputKind::Mixed;
                (Effect::Performed, "First group returned", format!("I lead the first group along the {} to the {} and bring them back. They leave the {} in place. The others are still waiting with me.", plan.site.route, plan.site.destination, plan.site.object))
            }
        } else {
            state.agreements[agreement].status = Status::Fulfilled;
            state.agreements[agreement].source = source;
            turn.input_kind = CreatorInputKind::Mixed;
            let detail = if plan.first_group_returned {
                format!("I take the remaining visitors along the {} {} to {}. The {} stays in place. When I bring the last group back, everyone has had a turn.", plan.site.route, plan.grouping(), plan.purpose, plan.site.object)
            } else {
                format!("I take the {} along the {} {} to {}. They stay with me and leave the {} in place. I bring them back once everyone has had a turn.", plan.visitors, plan.site.route, plan.grouping(), plan.purpose, plan.site.object)
            };
            turn.record(
                Effect::Performed,
                "Visitors escorted",
                &detail,
                source,
                Some(plan.id),
            );
            complete_goal(state, turn, source, |required| {
                required == &plan.work(Work::Visit)
            });
            (Effect::Fulfilled, "Visit completed", detail)
        }
    } else if question && (visit || reference || mentions(input, &plan.keeper_name)) {
        if status == Status::Agreed {
            (
                Effect::Lead,
                "Visit ready",
                format!(
                    "{} I'm ready to lead the visit when you give the word.",
                    plan.terms()
                ),
            )
        } else {
            (
                Effect::Lead,
                "Permission needed",
                format!(
                    "{} Ask {} whether that's acceptable, then tell me their answer.",
                    plan.terms(),
                    plan.keeper_name
                ),
            )
        }
    } else {
        return false;
    };
    reply(turn, response.0, response.1, response.2, source, plan.id);
    true
}
