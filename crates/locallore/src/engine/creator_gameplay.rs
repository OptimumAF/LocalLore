#[path = "creator_located_deed.rs"]
pub(super) mod located_deed;
use super::*;
use crate::story_authoring::{creator_noun_key as noun_key, words};

#[path = "creator_advancement.rs"]
pub(super) mod advancement;
#[path = "creator_arrangement.rs"]
pub(super) mod arrangement;
#[path = "creator_barriers.rs"]
mod barriers;
#[path = "creator_comparison.rs"]
pub(super) mod comparison;
#[path = "creator_conduct.rs"]
pub(super) mod conduct;
#[path = "creator_cooperation.rs"]
mod cooperation;
#[path = "creator_coordination.rs"]
pub(super) mod coordination;
#[path = "creator_correspondence.rs"]
pub(super) mod correspondence;
#[path = "creator_direction.rs"]
pub(super) mod direction;
#[path = "field_comparison.rs"]
pub(super) mod field_comparison;
#[path = "creator_field_studies.rs"]
pub(super) mod field_studies;
#[path = "creator_follow_on.rs"]
pub(super) mod follow_on;
#[path = "creator_handoff.rs"]
pub(super) mod handoff;
#[path = "creator_open_episode.rs"]
pub(in crate::engine) mod open_episode;
#[path = "creator_practical.rs"]
pub(super) mod practical;
#[path = "creator_practice.rs"]
pub(super) mod practice;
#[path = "creator_scene_account.rs"]
mod scene_account;
#[path = "social_accord.rs"]
pub(super) mod social_accord;
#[path = "creator_testimony.rs"]
pub(super) mod testimony;
#[path = "creator_trust.rs"]
mod trust;
#[path = "creator_watch.rs"]
pub(super) mod watch;
#[path = "creator_work_division.rs"]
pub(super) mod work_division;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CreatorInputKind {
    Action,
    Dialogue,
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CreatorGameplayKind {
    Proposed,
    Agreed,
    Declined,
    Fulfilled,
    Entrusted,
    Returned,
    Performed,
    GoalStarted,
    GoalCompleted,
    GoalAbandoned,
    Learned,
    Applied,
    Shared,
    Lead,
    Setback,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorGameplayEffect {
    // Rebuilt while processing the question, before a later handoff can
    // replace its evidence. Never add a field to the archived receipt.
    #[serde(skip)]
    pub(crate) custody_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<ScenePosition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub division: Option<work_division::WorkDivisionView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub testimony: Option<testimony::Testimony>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demonstration: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accord: Option<social_accord::Accord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handoff: Option<handoff::Handoff>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conduct: Option<conduct::Conduct>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub practical: Option<practical::PracticalUse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trust: Option<trust::TrustRecord>,
    pub kind: CreatorGameplayKind,
    pub title: String,
    pub detail: String,
    pub source: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agreement: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CreatorAgreementStatus {
    Broken,
    Proposed,
    Agreed,
    Declined,
    Fulfilled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorAgreement {
    pub id: u64,
    pub partner: String,
    pub terms: String,
    pub status: CreatorAgreementStatus,
    pub source: u64,
    #[serde(skip)]
    listener: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partner_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub promisor_id: Option<String>,
    #[serde(skip)]
    action: Option<Action>,
    #[serde(skip)]
    reserve: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorCustody {
    pub name: String,
    pub holder: String,
    pub allocation: String,
    pub source: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness_id: Option<String>,
    #[serde(skip)]
    witness: String,
    #[serde(skip)]
    subject: String,
    #[serde(skip)]
    display_name: String,
    #[serde(skip)]
    holder_id: String,
    #[serde(skip)]
    supplier_id: String,
    #[serde(skip)]
    quantity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CreatorGoalStatus {
    Active,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorGoal {
    pub title: String,
    pub status: CreatorGoalStatus,
    pub source: u64,
    #[serde(skip)]
    action: Option<Action>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorWorkRecord {
    pub name: String,
    pub condition: String,
    pub source: u64,
    #[serde(skip)]
    listener: String,
    #[serde(skip)]
    location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub witness_id: Option<String>,
    #[serde(skip)]
    work: Work,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Plant,
    Place,
    Repair,
    Recover,
    Carry,
    Entrust,
    Return,
    Use,
    Inspect,
    Stabilize,
    Pickup,
    Guide,
    Visit,
    Access,
    Mediate,
    Document,
    Open,
    Close,
    Lock,
    Unlock,
}

// Preflight uses the same verb vocabulary as ordinary play, including
// obstacles. A refused literal move should reach the character's explanation.
#[cfg(feature = "host")]
pub(crate) fn literal_creator_action(verb: &str) -> bool {
    Work::parse_for(verb, CreatorRecipe::Grounded).is_some()
}

impl Work {
    fn parse_for(word: &str, recipe: CreatorRecipe) -> Option<Self> {
        // Offering an item gives the other person a decision. An offer
        // alone cannot establish that they accepted it or took custody.
        if recipe.witnessed_custody() && word == "offer" {
            return None;
        }
        if recipe.explicit_methods() && matches!(word, "employ" | "utilize") {
            return Some(Self::Use);
        }
        if recipe.physical_access() {
            if let Some(access) = barriers::verb(word) {
                return Some(access);
            }
        }
        if recipe.guidance() && matches!(word, "call" | "guide" | "warn" | "lead") {
            return Some(Self::Guide);
        }
        if recipe.keeper_loan_custody() && matches!(word, "steady" | "shore") {
            return Some(Self::Stabilize);
        }
        if recipe.pickup() && matches!(word, "take" | "pick") {
            return Some(Self::Pickup);
        }
        Self::parse(word).filter(|work| recipe.current() || *work != Self::Stabilize)
    }

    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "plant" | "sow" => Self::Plant,
            "place" | "put" | "store" | "stash" | "hide" => Self::Place,
            "repair" | "fix" | "mend" | "patch" => Self::Repair,
            "recover" | "rescue" | "salvage" | "save" | "retrieve" | "collect" | "take" => {
                Self::Recover
            }
            "carry" | "bring" | "move" | "haul" => Self::Carry,
            "entrust" | "give" | "hand" | "offer" | "lend" => Self::Entrust,
            "return" | "reclaim" => Self::Return,
            "use" | "open" | "unlock" | "close" | "seal" | "secure" | "light" | "mark"
            | "record" => Self::Use,
            "inspect" | "check" | "examine" | "look" | "search" | "investigate" | "test" => {
                Self::Inspect
            }
            "wrap" | "brace" | "lash" | "wedge" | "pad" | "bind" | "prop" | "tie" | "stabilize" => {
                Self::Stabilize
            }
            _ => return None,
        })
    }

    fn label(self) -> &'static str {
        match self {
            Self::Plant => "plant",
            Self::Place => "store",
            Self::Repair => "repair",
            Self::Recover => "recover",
            Self::Carry => "move",
            Self::Entrust => "entrust",
            Self::Return => "return",
            Self::Use => "use",
            Self::Inspect => "inspect",
            Self::Stabilize => "stabilize",
            Self::Pickup => "pick up",
            Self::Guide => "guide",
            Self::Visit => "visit",
            Self::Access => "access",
            Self::Mediate => "mediate",
            Self::Document => "document",
            Self::Open => "open",
            Self::Close => "close",
            Self::Unlock => "unlock",
            Self::Lock => "lock",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Action {
    work: Work,
    subject: String,
    half: bool,
    destination: Option<String>,
    material: Option<String>,
}

impl Action {
    fn matches(&self, other: &Self) -> bool {
        self.work == other.work
            && self.subject == other.subject
            && (!self.half || other.half)
            && self
                .destination
                .as_ref()
                .is_none_or(|place| other.destination.as_ref() == Some(place))
            && self
                .material
                .as_ref()
                .is_none_or(|material| other.material.as_ref() == Some(material))
    }
}

struct SharedWorld<'a> {
    scoped_exclusions: bool,
    contained_custody: bool,
    remote_fixtures: BTreeSet<String>,
    facts: Vec<&'a str>,
    local_pickup_facts: Option<Vec<&'a str>>,
    items: Vec<String>,
    unavailable_pickups: BTreeSet<String>,
}

impl SharedWorld<'_> {
    fn contains(&self, noun: &str) -> bool {
        self.facts
            .iter()
            .flat_map(|fact| words(fact))
            .chain(self.items.iter().flat_map(|name| words(name)))
            .any(|word| noun_key(&word) == noun)
    }

    fn loose_resource(&self, noun: &str) -> bool {
        !self.remote_fixtures.contains(noun)
            && !self.unavailable_pickups.contains(noun)
            && self
                .local_pickup_facts
                .as_ref()
                .unwrap_or(&self.facts)
                .iter()
                .any(|fact| {
                    fact.split(['.', '!', '?', ';']).any(|sentence| {
                        let tokens = words(sentence).collect::<Vec<_>>();
                        ![
                            "attached", "locked", "bolted", "mounted", "anchored", "fixed",
                            "holding", "has",
                        ]
                        .iter()
                        .any(|word| has(&tokens, word))
                            && tokens.iter().enumerate().any(|(index, word)| {
                                if noun_key(word) != noun {
                                    return false;
                                }
                                let context =
                                    &tokens[index.saturating_sub(2)..(index + 4).min(tokens.len())];
                                [
                                    "loose",
                                    "spare",
                                    "folded",
                                    "dropped",
                                    "discarded",
                                    "unclaimed",
                                    "lies",
                                    "lying",
                                    "rests",
                                    "resting",
                                    "sits",
                                    "sitting",
                                    "left",
                                ]
                                .iter()
                                .any(|marker| has(context, marker))
                            })
                    })
                })
    }
}

fn is_subject_for(word: &str, recipe: CreatorRecipe) -> bool {
    !(recipe.current() && word == "again") && is_subject(word)
}

fn is_subject(word: &str) -> bool {
    !matches!(
        word,
        "the"
            | "a"
            | "an"
            | "all"
            | "half"
            | "some"
            | "rest"
            | "remaining"
            | "left"
            | "leftover"
            | "my"
            | "your"
            | "our"
            | "this"
            | "that"
            | "these"
            | "those"
            | "it"
            | "them"
            | "me"
            | "you"
            | "us"
            | "to"
            | "of"
            | "for"
            | "with"
            | "on"
            | "in"
            | "into"
            | "back"
            | "over"
            | "out"
            | "at"
            | "up"
            | "now"
            | "today"
            | "first"
            | "then"
            | "and"
            | "carefully"
            | "quietly"
            | "quickly"
            | "safely"
    )
}

fn direct_tokens(input: &[String]) -> &[String] {
    if input.first().is_some_and(|word| word == "i") {
        &input[1..]
    } else {
        input
    }
}

// A use with a stated purpose is one attempt. The purpose's final word
// cannot become its object, and using the tool alone cannot prove success.
struct ToolUse<'a> {
    tool: &'a [String],
    relation: &'a str,
    purpose: &'a [String],
}

impl<'a> ToolUse<'a> {
    fn parse(input: &'a [String], recipe: CreatorRecipe) -> Option<Self> {
        let (verb, rest) = direct_tokens(input).split_first()?;
        if !recipe.explicit_methods() || !matches!(verb.as_str(), "use" | "employ" | "utilize") {
            return None;
        }
        let at = rest
            .iter()
            .position(|w| matches!(w.as_str(), "as" | "to" | "for" | "on" | "against"))?;
        Some(Self {
            tool: &rest[..at],
            relation: &rest[at],
            purpose: &rest[at + 1..],
        })
    }

    fn resolve(
        &self,
        world: &SharedWorld<'_>,
        reference: Option<&Action>,
        recipe: CreatorRecipe,
    ) -> Option<Action> {
        if self.relation != "to" || self.tool.is_empty() {
            return None;
        }
        let (verb, target) = self.purpose.split_first()?;
        if target.is_empty() {
            return None;
        }
        let work = Work::parse_for(verb, recipe)?;
        let arguments = [target, &["with".to_owned()], self.tool].concat();
        if matches!(work, Work::Lock | Work::Unlock) {
            return barriers::action(work, &arguments, world, reference);
        }
        if work == Work::Stabilize {
            let (subject, material) = stabilization(&arguments, world)?;
            return Some(Action {
                work,
                subject,
                half: false,
                destination: None,
                material: Some(material?),
            });
        }
        None
    }

    fn limit(&self, world: &SharedWorld<'_>) -> String {
        let tool = match self.tool {
            [article, rest @ ..] if matches!(article.as_str(), "a" | "an" | "the" | "my") => rest,
            rest => rest,
        };
        let known = !tool.is_empty()
            && tool.len() <= 8
            && world
                .facts
                .iter()
                .copied()
                .chain(world.items.iter().map(String::as_str))
                .any(|source| {
                    words(source)
                        .collect::<Vec<_>>()
                        .windows(tool.len())
                        .any(|span| span == tool)
                });
        if !known {
            return "I can't place the tool you mean. What do we actually have here that would work?".into();
        }
        let name = tool.join(" ");
        if self.relation == "as" && (1..=14).contains(&self.purpose.len()) {
            let purpose = self.purpose.join(" ");
            format!("I know about the {name}. I wouldn't rely on it as {purpose} without another way to check.")
        } else {
            format!("I know about the {name}. How would we check whether it can do what you need?")
        }
    }
}

fn parse_action(
    input: &[String],
    world: &SharedWorld<'_>,
    reference: Option<&Action>,
    recipe: CreatorRecipe,
) -> Option<Action> {
    if let Some(method) = ToolUse::parse(input, recipe) {
        return method.resolve(world, reference, recipe);
    }
    let (verb, arguments) = direct_tokens(input).split_first()?;
    let mut work = Work::parse_for(verb, recipe)?;
    if barriers::is_transition(work) {
        if let Some(action) = barriers::action(work, arguments, world, reference) {
            return Some(action);
        }
        // Unmodelled, authored uses (e.g. opening a meeting) keep their
        // previous interpretation. A local fixture must resolve unambiguously.
        if barriers::mentions_fixture(world, arguments) || Work::parse(verb) != Some(Work::Use) {
            return None;
        }
        work = Work::Use;
    }
    if work == Work::Guide {
        return None;
    }
    let arguments = if work == Work::Pickup && verb == "pick" {
        arguments.strip_prefix(&["up".to_owned()])?
    } else {
        arguments
    };
    if work == Work::Stabilize {
        let (target, material) = stabilization(arguments, world)?;
        return Some(Action {
            work,
            subject: target,
            half: false,
            destination: None,
            material: Some(material?),
        });
    }
    let arguments = if work == Work::Inspect
        && arguments
            .first()
            .is_some_and(|word| matches!(word.as_str(), "at" | "for" | "over"))
    {
        &arguments[1..]
    } else {
        arguments
    };
    let object = arguments
        .iter()
        .map(String::as_str)
        .take_while(|word| {
            if recipe.scoped_exclusions() && *word == "without" {
                return false;
            }
            !matches!(
                *word,
                "if" | "unless"
                    | "whether"
                    | "before"
                    | "after"
                    | "because"
                    | "while"
                    | "so"
                    | "then"
                    | "to"
                    | "in"
                    | "into"
                    | "above"
                    | "below"
                    | "for"
                    | "on"
                    | "at"
                    | "with"
                    | "and"
            )
        })
        .filter(|word| is_subject_for(word, recipe))
        .last();
    let pronoun = arguments.iter().any(|word| {
        matches!(
            word.as_str(),
            "it" | "them" | "rest" | "remaining" | "left" | "reserve"
        )
    });
    let subject = if let Some(object) = object {
        let noun = noun_key(object);
        world.contains(noun).then(|| noun.to_owned())
    } else if pronoun {
        reference.map(|action| action.subject.clone()).or_else(|| {
            (work == Work::Plant)
                .then(|| {
                    let mut materials = ["seed", "sapling", "seedling", "bulb", "cutting", "crop"]
                        .into_iter()
                        .filter(|noun| world.contains(noun));
                    let material = materials.next()?;
                    materials.next().is_none().then(|| material.to_owned())
                })
                .flatten()
        })
    } else {
        None
    }?;
    if work == Work::Pickup && !world.loose_resource(&subject) {
        let can_pick_up = world.contained_custody
            && !world.remote_fixtures.contains(&subject)
            && !world.unavailable_pickups.contains(&subject)
            && barriers::pickup_label(world, &subject).is_some();
        if !can_pick_up {
            return None;
        }
    }
    let destination = if matches!(work, Work::Carry | Work::Place) {
        let (_, location) = arguments.split_at(
            arguments.iter().position(|word| {
                matches!(
                    word.as_str(),
                    "to" | "at" | "in" | "into" | "on" | "above" | "below"
                )
            })? + 1,
        );
        let location = location
            .iter()
            .map(String::as_str)
            .take_while(|word| !matches!(*word, "and" | "if" | "then" | "before" | "after"))
            .filter(|word| is_subject_for(word, recipe))
            .collect::<Vec<_>>();
        let last = location.last()?;
        if !world.contains(noun_key(last)) {
            return None;
        }
        Some(location.join(" "))
    } else {
        None
    };
    let follows_partial_plan = pronoun
        && reference
            .is_some_and(|action| action.work == work && action.subject == subject && action.half);
    Some(Action {
        work,
        subject,
        half: has(arguments, "half") || follows_partial_plan && !has(arguments, "all"),
        destination,
        material: None,
    })
}

fn stabilization(
    arguments: &[String],
    world: &SharedWorld<'_>,
) -> Option<(String, Option<String>)> {
    let boundary = arguments.iter().position(|word| {
        matches!(
            word.as_str(),
            "with" | "using" | "around" | "against" | "under" | "over"
        )
    });
    let (target, material) = match boundary {
        Some(index) => {
            let (left, right) = arguments.split_at(index);
            if matches!(right[0].as_str(), "with" | "using") {
                (left, &right[1..])
            } else {
                (&right[1..], left)
            }
        }
        None => (arguments, &[][..]),
    };
    let object = |input: &[String]| {
        input
            .iter()
            .map(String::as_str)
            .take_while(|word| !matches!(*word, "to" | "for" | "because" | "so" | "and"))
            .filter(|word| is_subject(word))
            .last()
            .map(noun_key)
            .map(str::to_owned)
    };
    let target = object(target).filter(|target| world.contains(target))?;
    let material = object(material).and_then(|material| {
        let mut held = world
            .items
            .iter()
            .filter(|name| words(name).any(|word| noun_key(&word) == material));
        let item = held.next()?;
        held.next().is_none().then(|| item.clone())
    });
    Some((target, material))
}

fn unknown_attempt(input: &[String], world: &SharedWorld<'_>) -> Option<String> {
    let [person, verb, arguments @ ..] = input else {
        return None;
    };
    if person != "i"
        || [
            "see", "think", "believe", "remember", "know", "feel", "hear", "say", "have", "was",
            "am",
        ]
        .contains(&verb.as_str())
    {
        return None;
    }
    let marker = arguments.iter().position(|word| {
        matches!(
            word.as_str(),
            "with" | "using" | "around" | "against" | "under" | "into" | "onto"
        )
    })?;
    arguments[marker + 1..]
        .iter()
        .map(String::as_str)
        .take_while(|word| !matches!(*word, "to" | "so" | "and"))
        .filter(|word| is_subject(word))
        .map(noun_key)
        .filter(|noun| world.contains(noun))
        .last()
        .map(str::to_owned)
}

fn has(input: &[String], word: &str) -> bool {
    input.iter().any(|value| value == word)
}

pub(super) fn action_trigger(phrase: &str, recipe: CreatorRecipe) -> bool {
    let input = words(phrase).collect::<Vec<_>>();
    direct_tokens(&input).first().is_some_and(|word| {
        Work::parse_for(word, recipe).is_some()
            || (!recipe.first()
                && matches!(
                    word.as_str(),
                    "planted"
                        | "sowed"
                        | "sown"
                        | "placed"
                        | "stored"
                        | "repaired"
                        | "fixed"
                        | "mended"
                        | "recovered"
                        | "carried"
                        | "moved"
                        | "gave"
                        | "returned"
                        | "used"
                        | "opened"
                        | "closed"
                        | "inspected"
                ))
    })
}

fn starts(input: &[String], prefix: &[&str]) -> bool {
    input.len() >= prefix.len() && input.iter().zip(prefix).all(|(left, right)| left == right)
}

fn compact(text: &str) -> String {
    text.trim()
        .trim_end_matches(['?', '.', '!'])
        .chars()
        .take(160)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_intent(input: &[String]) -> &[String] {
    for prefix in [
        &["i", "will"][..],
        &["i", "ll"][..],
        &["i", "can"][..],
        &["i", "could"][..],
        &["i", "would"][..],
        &["we", "should"][..],
        &["let", "s"][..],
        &["how", "about", "we"][..],
        &["what", "if", "i"][..],
        &["will", "you"][..],
        &["could", "you"][..],
        &["can", "you"][..],
        &["please"][..],
    ] {
        if starts(input, prefix) {
            return &input[prefix.len()..];
        }
    }
    input
}

fn future_or_conditional(input: &[String]) -> bool {
    [
        "if", "unless", "would", "could", "should", "might", "maybe", "will", "ll", "intend",
    ]
    .iter()
    .any(|word| has(input, word))
}

fn explicit_closing(input: &[String]) -> bool {
    // An invitation to close is itself a conversational action. This exception
    // does not qualify a question about carrying out physical work.
    matches!(
        input,
        [a, b, c] if a == "can" && b == "we" && c == "finish"
    ) || starts(input, &["finish"])
        || starts(input, &["goodbye"])
        || starts(input, &["farewell"])
        || starts(input, &["here", "is"])
        || starts(input, &["here", "are"])
}

fn clauses(text: &str) -> impl Iterator<Item = &str> {
    let mut start = 0;
    let mut previous = None;
    let mut quote = None;
    let mut chars = text.char_indices().peekable();
    let mut boundaries = Vec::new();
    while let Some((index, current)) = chars.next() {
        let next = chars.peek().map(|(_, next)| *next);
        let apostrophe = matches!(current, '\'' | '’')
            && previous.is_some_and(char::is_alphanumeric)
            && next.is_some_and(char::is_alphanumeric);
        if !apostrophe {
            if quote == Some(current) {
                quote = None;
            } else if quote.is_none() {
                quote = match current {
                    '“' => Some('”'),
                    '‘' => Some('’'),
                    '"' | '\'' => Some(current),
                    _ => None,
                };
                if matches!(current, '.' | '!' | '?' | ';' | '\n') {
                    let end = index + current.len_utf8();
                    boundaries.push(&text[start..end]);
                    start = end;
                }
            }
        }
        previous = Some(current);
    }
    if start < text.len() {
        boundaries.push(&text[start..]);
    }
    boundaries.into_iter()
}

fn first_action_clause(text: &str, recipe: CreatorRecipe) -> Option<(&str, Vec<String>)> {
    let trimmed = text.trim();
    for clause in clauses(trimmed) {
        let clause = clause.trim();
        let unquoted = clause.trim_start_matches('*').trim().trim_end_matches('*');
        if unquoted.ends_with('?')
            || unquoted.starts_with(['"', '“', '\'', '‘', '('])
            || unquoted.ends_with(['"', '”', '’'])
        {
            continue;
        }
        let input = words(unquoted).collect::<Vec<_>>();
        if future_or_conditional(&input)
            || negated(&input, recipe)
            || recipe.guidance() && ["or", "whether"].iter().any(|word| has(&input, word))
        {
            continue;
        }
        if direct_tokens(&input)
            .first()
            .is_some_and(|word| Work::parse_for(word, recipe).is_some())
        {
            return Some((unquoted, input));
        }
    }
    None
}

fn negated(input: &[String], recipe: CreatorRecipe) -> bool {
    ["not", "never", "don", "won"]
        .iter()
        .any(|word| has(input, word))
        || !recipe.first() && ["refuse", "decline"].iter().any(|word| has(input, word))
}

pub(super) struct GameplayTurn {
    /// Additional recipient of the helper's outgoing question only.
    pub(super) delivered_to: Option<String>,
    pub input_kind: CreatorInputKind,
    pub effects: Vec<CreatorGameplayEffect>,
    pub reply: Option<String>,
    /// The accepted action or affirmative spoken statement eligible for authored endings.
    pub ending_text: Option<String>,
    pub(super) ending_decision: Option<crate::story_authoring::CreatorEndingDecisionV1>,
    pub quiet_rules: bool,
    pub(super) checked_change: Option<String>,
    pub(super) sample_cost: Option<String>,
    pub(super) evidence_object: Option<String>,
    pub(super) course_delta: Option<(String, i32, String)>,
    pub(super) comparison: bool,
    pub(super) field_comparison: bool,
    pub(super) social_reply: bool,
    pub(super) practical: bool,
    pub(super) follow_through: Option<String>,
    pub(super) read_only: bool,
    work: Option<Work>,
    subject: Option<String>,
    recipe: CreatorRecipe,
}

impl GameplayTurn {
    pub(super) fn recall(text: &str, recipe: CreatorRecipe) -> Self {
        let mut turn = Self::dialogue(text, &words(text).collect::<Vec<_>>(), recipe);
        turn.quiet_rules = true;
        turn.read_only = true;
        turn.ending_text = None;
        turn
    }

    fn dialogue(text: &str, input: &[String], recipe: CreatorRecipe) -> Self {
        let explicit =
            explicit_closing(input) && !text.trim_start().starts_with(['"', '“', '\'', '‘', '(']);
        let ending_text = if recipe.first() {
            (explicit && !future_or_conditional(input)).then(|| text.to_owned())
        } else if explicit && !future_or_conditional(input) && !negated(input, recipe) {
            Some(text.to_owned())
        } else {
            clauses(text)
                .next()
                .map(str::trim)
                .filter(|clause| {
                    let statement = words(clause).collect::<Vec<_>>();
                    !statement.is_empty()
                        && !clause.ends_with('?')
                        && !clause.contains(['"', '“', '”', '‘'])
                        && !clause.starts_with(['\'', '('])
                        && !future_or_conditional(&statement)
                        && !negated(&statement, recipe)
                        && !action_trigger(clause, recipe)
                        && ![
                            "how", "what", "where", "when", "why", "could", "can", "should",
                        ]
                        .contains(&statement[0].as_str())
                })
                .map(str::to_owned)
        };
        Self {
            delivered_to: None,
            input_kind: CreatorInputKind::Dialogue,
            effects: vec![],
            reply: None,
            ending_text,
            ending_decision: None,
            checked_change: None,
            sample_cost: None,
            course_delta: None,
            evidence_object: None,
            comparison: false,
            field_comparison: false,
            social_reply: false,
            practical: false,
            follow_through: None,
            read_only: false,
            quiet_rules: false,
            work: None,
            subject: None,
            recipe,
        }
    }

    pub(super) fn fulfills_ending_phrase(&self, phrase: &str) -> bool {
        let pattern = words(phrase).collect::<Vec<_>>();
        let Some((verb, rest)) = direct_tokens(&pattern).split_first() else {
            return false;
        };
        if self.work.is_none()
            || self.work == Some(Work::Use)
            || Work::parse_for(verb, self.recipe) != self.work
        {
            return false;
        }
        if matches!(rest, [object] if matches!(object.as_str(), "it" | "them")) {
            return true;
        }
        if !self.recipe.pickup() {
            return false;
        }
        let qualifier = rest
            .iter()
            .take_while(|word| {
                !matches!(
                    word.as_str(),
                    "to" | "for" | "with" | "using" | "on" | "at" | "into"
                )
            })
            .filter(|word| is_subject(word))
            .last();
        if qualifier.is_some_and(|word| self.subject.as_deref() != Some(noun_key(word))) {
            return false;
        }
        let accepted = self
            .action_text()
            .map(|text| words(text).collect::<Vec<_>>());
        rest.iter()
            .filter(|word| !matches!(word.as_str(), "the" | "a" | "an"))
            .all(|term| {
                accepted
                    .as_ref()
                    .is_some_and(|input| input.iter().any(|word| noun_key(word) == noun_key(term)))
            })
    }

    pub(super) fn action_text(&self) -> Option<&str> {
        if self.recipe.first_person_actions() && self.checked_change.is_some() && !self.quiet_rules
        {
            self.ending_text.as_deref()
        } else {
            self.work.and(self.ending_text.as_deref())
        }
    }

    pub(super) fn record(
        &mut self,
        kind: CreatorGameplayKind,
        title: &str,
        detail: &str,
        source: u64,
        agreement: Option<u64>,
    ) {
        self.effects.push(CreatorGameplayEffect {
            custody_source: None,
            position: None,
            division: None,
            testimony: None,
            demonstration: None,
            accord: None,
            handoff: None,
            conduct: None,
            practical: None,
            trust: None,
            kind,
            title: title.into(),
            detail: detail.into(),
            source,
            agreement,
        });
    }

    pub(super) fn record_observation_comparison(
        &mut self,
        before: &str,
        after: String,
        source: u64,
        basis: u64,
    ) {
        self.input_kind = CreatorInputKind::Mixed;
        self.record(
            CreatorGameplayKind::Performed,
            "Visible demonstration",
            &after,
            source,
            None,
        );
        if let Some(effect) = self.effects.last_mut() {
            effect.demonstration = Some(after.clone());
        }
        let comparison = format!(
            "First, {before}. Then, {after}. The change beyond the gesture remains unmeasured."
        );
        self.record(
            CreatorGameplayKind::Shared,
            "Views compared",
            &comparison,
            source,
            Some(basis),
        );
    }

    pub(super) fn recall_visual_count(&mut self, count: u8, source: u64, basis: u64) {
        self.record(
            CreatorGameplayKind::Lead,
            "Visual cue recalled",
            &format!("The witness counted {count} contacts by watching. Hearing and touch were not tested."),
            source,
            Some(basis),
        );
    }

    pub(super) fn record_visual_count(&mut self, count: u8, source: u64) {
        self.record(
            CreatorGameplayKind::Shared,
            "Visual cue count",
            &format!("The witness counted {count} contacts by watching. Hearing and touch were not tested."),
            source,
            None,
        );
    }

    fn setback(&mut self, detail: &str, source: u64) {
        self.record(
            CreatorGameplayKind::Setback,
            "Work still open",
            detail,
            source,
            None,
        );
        self.quiet_rules = true;
        if !self.recipe.first() {
            self.ending_text = None;
        }
        self.reply = Some(detail.into());
    }
}

/// A player's affirmative action may be followed by a separate decision to
/// leave something else alone. Match the entire first clause against the
/// creator's checked action; never turn the qualification into another effect.
fn action_before_abstention(input: &[String]) -> Option<&[String]> {
    if input.first()?.as_str() != "i" || future_or_conditional(input) {
        return None;
    }
    let boundary = input
        .iter()
        .position(|word| matches!(word.as_str(), "and" | "but" | "without"))?;
    let action = &input[..boundary];
    let (join, tail) = input[boundary..].split_first()?;
    let tail = direct_tokens(tail);
    let verb = tail.first()?.as_str();
    let (abstained_verb, object) = if join == "without" && verb.ends_with("ing") {
        (verb, &tail[1..])
    } else if verb == "leave"
        && tail.len() >= 3
        && tail.last().is_some_and(|state| {
            state.starts_with("un") || matches!(state.as_str(), "alone" | "open" | "intact")
        })
    {
        (verb, &tail[1..tail.len() - 1])
    } else if tail.len() >= 4
        && ((verb == "do" && tail[1] == "not") || (verb == "don" && tail[1] == "t"))
    {
        (tail[2].as_str(), &tail[3..])
    } else {
        return None;
    };
    // A disclaimer about the action itself may retract it. Require an explicit
    // separate subject matter rather than resolving "but I don't do it" as a deed.
    let main_verb = action.get(1)?.as_str();
    let repeats_action = abstained_verb == main_verb
        || abstained_verb
            .strip_suffix("ing")
            .is_some_and(|stem| stem == main_verb.trim_end_matches('e'));
    let topics = |word: &String| {
        !matches!(
            word.as_str(),
            "a" | "an"
                | "the"
                | "that"
                | "this"
                | "those"
                | "these"
                | "it"
                | "them"
                | "anything"
                | "something"
                | "about"
                | "on"
                | "at"
                | "in"
                | "my"
                | "your"
                | "their"
        )
    };
    let separate = object
        .iter()
        .filter(|word| topics(word))
        .all(|word| !action[2..].contains(word))
        && object.iter().any(topics);
    (!repeats_action && separate).then_some(action)
}

/// Match the complete action. Discussions, promises and rehearsals cannot spend
/// a resource by merely mentioning its trigger phrase.
fn resolve_checked_change(
    rules: &crate::story_authoring::CreatorRulesV1,
    state: &mut CreatorState,
    origin: &crate::story_authoring::InitialWorldOriginV1,
    names: &Participants<'_>,
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let text = text.trim().trim_matches('*').trim();
    if text.contains(['"', '“', '”', ';', '\n']) || text.starts_with(['(', '‘', '\'']) {
        return false;
    }
    let input = words(text).collect::<Vec<_>>();
    let affirmative = names
        .recipe
        .qualified_actions()
        .then(|| action_before_abstention(&input))
        .flatten();
    let accepts_player_pledge = names.recipe.player_commitments() || names.recipe.studio_pledges();
    let pledge = match input.as_slice() {
        [i, promise, to, rest @ ..]
            if accepts_player_pledge && i == "i" && promise == "promise" && to == "to" =>
        {
            Some(rest)
        }
        _ => None,
    };
    let request = match input.as_slice() {
        [will, you, rest @ ..] if will == "will" && you == "you" => Some(rest),
        [please, rest @ ..] if please == "please" => Some(rest),
        _ => None,
    };
    if request.is_none() && (text.contains('?') || future_or_conditional(&input))
        || negated(affirmative.unwrap_or(&input), names.recipe)
    {
        return false;
    }
    fn terms(tokens: &[String]) -> Vec<&str> {
        tokens
            .iter()
            .map(String::as_str)
            .filter(|word| !matches!(*word, "the" | "a" | "an"))
            .collect()
    }
    let direct = terms(pledge.or(request).unwrap_or_else(|| direct_tokens(&input)));
    let qualified = affirmative.map(|clause| terms(direct_tokens(clause)));
    // A creator may have authored a more specific placement at this exact
    // destination. Its own permission, costs and outcome take precedence.
    let exact_authored = names.recipe.located_deeds()
        && rules
            .stats
            .iter()
            .flat_map(|stat| &stat.changes)
            .filter(|change| change.action.is_some())
            .any(|change| {
                let pattern = words(&change.phrase).collect::<Vec<_>>();
                terms(direct_tokens(&pattern)) == direct
            });
    for (stat, definition) in state.stats.iter().zip(&rules.stats) {
        for change in &definition.changes {
            let Some(check) = &change.action else {
                continue;
            };
            let pattern = words(&change.phrase).collect::<Vec<_>>();
            let trigger = if names.recipe.first_person_actions() {
                direct_tokens(&pattern)
            } else {
                &pattern
            };
            let trigger = terms(trigger);
            let located = if names.recipe.located_deeds()
                && !exact_authored
                && request.is_none()
                && pledge.is_none()
                && qualified.is_none()
                && direct != trigger
            {
                located_deed::assess(names, origin, text, &trigger, &direct)
            } else {
                None
            };
            if (direct != trigger && qualified.as_ref() != Some(&trigger) && located.is_none())
                || request.is_some() && check.promise.is_none()
            {
                continue;
            }
            turn.input_kind = if request.is_some() || pledge.is_some() {
                CreatorInputKind::Dialogue
            } else {
                CreatorInputKind::Action
            };
            turn.checked_change = Some(change.id.clone());
            if let Some(role) = check.speaker {
                let index = role.index();
                if let Some(actor) = origin.accepted.characters.get(index) {
                    if actor.name != names.speaker_name {
                        turn.setback(
                            &format!("Take that up with {}. That's their call.", actor.name),
                            source,
                        );
                        return true;
                    }
                }
            }
            if let Some(Err(clarification)) = located {
                turn.setback(&clarification, source);
                return true;
            }
            if state.completed_actions.contains(&change.id) {
                turn.setback(
                    "We already did that. The original result is still in the record.",
                    source,
                );
                return true;
            }
            let pending = state.agreements.iter().position(|agreement| {
                agreement.listener == names.listener
                    && state.pending_actions.get(&agreement.id) == Some(&change.id)
            });
            if pledge.is_some() || request.is_some() {
                turn.quiet_rules = true;
                turn.ending_text = None;
                let player_pledge = pledge.is_some();
                let act = change.phrase.trim().trim_end_matches(['.', '!']);
                let act = if act
                    .get(..2)
                    .is_some_and(|start| start.eq_ignore_ascii_case("i "))
                {
                    &act[2..]
                } else {
                    act
                };
                let (terms, reply) = if player_pledge {
                    (
                        format!("You promised {} to {act}.", names.speaker_name),
                        format!("I'll hold you to that. You promised to {act}."),
                    )
                } else {
                    let terms = check
                        .promise
                        .as_ref()
                        .expect("matched an authored speaker promise")
                        .clone();
                    (terms.clone(), terms)
                };
                if let Some(index) = pending {
                    let prior = &state.agreements[index];
                    let prior_is_player = prior.promisor_id.as_deref() == Some(names.player);
                    turn.reply = Some(if prior_is_player && !player_pledge {
                        format!("You offered to {act}. I’m leaving that in your hands.")
                    } else if !prior_is_player && player_pledge {
                        format!("I already agreed to {act}. I’ll take care of it.")
                    } else {
                        reply
                    });
                } else if state.agreements.len() >= 64 {
                    turn.setback("I already have too many open commitments.", source);
                } else {
                    state.pending_actions.insert(source, change.id.clone());
                    state.agreements.push(CreatorAgreement {
                        id: source,
                        partner: names.speaker_name.into(),
                        terms: terms.clone(),
                        status: CreatorAgreementStatus::Agreed,
                        source,
                        listener: names.listener.into(),
                        partner_id: Some(names.listener.into()),
                        promisor_id: accepts_player_pledge.then(|| {
                            if player_pledge {
                                names.player.into()
                            } else {
                                names.listener.into()
                            }
                        }),
                        action: None,
                        reserve: false,
                    });
                    turn.record(
                        CreatorGameplayKind::Agreed,
                        if player_pledge {
                            "Your promise"
                        } else {
                            "Promise made"
                        },
                        &terms,
                        source,
                        Some(source),
                    );
                    turn.reply = Some(reply);
                }
                return true;
            }
            if !state
                .studies
                .knows(names.listener, check.required_finding.as_deref())
                || !state
                    .comparisons
                    .allows(names.listener, check.required_comparison)
                || check.condition.as_ref().is_some_and(|guard| {
                    !super::creator_dialogue::condition_met(&state.stats, guard)
                })
            {
                turn.setback(&check.refusal, source);
                return true;
            }
            if !(stat.min..=stat.max).contains(&(stat.value + change.delta)) {
                turn.setback(
                    &format!(
                        "There's no further change to make. {} stands at {}.",
                        stat.name, stat.value
                    ),
                    source,
                );
                return true;
            }
            if names.recipe.trust_history()
                && !names
                    .social
                    .permits(state, names.listener, source, change, turn)
            {
                return true;
            }
            if let Some(index) = pending {
                let prior = &mut state.agreements[index];
                state.pending_actions.remove(&prior.id);
                prior.status = CreatorAgreementStatus::Fulfilled;
                prior.source = source;
                turn.record(
                    CreatorGameplayKind::Fulfilled,
                    "Promise kept",
                    &check.success,
                    source,
                    Some(prior.id),
                );
            }
            turn.ending_text = Some(text.to_owned());
            turn.reply = Some(check.success.clone());
            turn.record(
                CreatorGameplayKind::Performed,
                &change.phrase,
                &check.success,
                source,
                None,
            );
            return true;
        }
    }
    false
}

struct Participants<'a> {
    social: trust::Context<'a>,
    listener: &'a str,
    location: &'a str,
    speaker_name: &'a str,
    player: &'a str,
    player_name: &'a str,
    recipe: CreatorRecipe,
}

fn set_custody<'a>(
    state: &'a mut CreatorState,
    subject: &str,
    name: &str,
    person: (&str, &str),
    participants: &Participants<'_>,
    quantity: u8,
    source: u64,
) -> &'a mut CreatorCustody {
    let allocation = match quantity {
        0 => "Used",
        1 => "Half available",
        _ => "Available",
    };
    let custody = CreatorCustody {
        name: if participants.recipe.first() {
            subject
        } else {
            name
        }
        .into(),
        holder: person.1.into(),
        allocation: allocation.into(),
        source,
        witness_id: (!participants.recipe.first()).then(|| participants.listener.into()),
        witness: participants.listener.into(),
        subject: subject.into(),
        display_name: name.into(),
        holder_id: person.0.into(),
        supplier_id: participants.player.into(),
        quantity,
    };
    let index = if let Some(index) = state
        .custody
        .iter()
        .position(|item| item.subject == subject)
    {
        state.custody[index] = custody;
        index
    } else {
        state.custody.push(custody);
        state.custody.len() - 1
    };
    &mut state.custody[index]
}

fn material_name(action: &Action) -> String {
    if action.work == Work::Plant && !action.subject.ends_with('s') {
        format!("{}s", action.subject)
    } else {
        action.subject.clone()
    }
}

fn is_reserve_clause(input: &[String]) -> bool {
    ["keep", "save", "hold", "store", "reserve", "safeguard"]
        .iter()
        .any(|word| has(input, word))
        && ["rest", "half", "remaining", "reserve", "remainder", "other"]
            .iter()
            .any(|word| has(input, word))
}

// A polite handback request is actionable even though other "would" questions
// discuss hypothetical choices. Match the entire object phrase before using
// the existing custody check, so a condition or third-party recipient cannot
// become an immediate handover.
fn asks_about_custody(input: &[String]) -> bool {
    if arrangement::any(input, &["if", "unless", "suppose", "imagine"]) {
        return false;
    }
    starts(input, &["whose"])
        || starts(input, &["where", "is"])
        || starts(input, &["where", "are"])
        || starts(input, &["what", "happened", "to"])
        || arrangement::any(
            input,
            &["custody", "possession", "holder", "owner", "reserved"],
        )
        || (arrangement::any(
            input,
            &["who", "whom", "where", "do", "does", "did", "still"],
        ) && arrangement::any(
            input,
            &[
                "have",
                "has",
                "got",
                "hold",
                "holds",
                "holding",
                "keep",
                "kept",
                "gave",
                "give",
                "entrust",
                "entrusted",
                "returned",
                "left",
                "put",
                "took",
            ],
        ))
}

fn direct_handback_subject(input: &[String], recipe: CreatorRecipe) -> Option<&[String]> {
    if !recipe.contextual_requests() || !starts(input, &["would", "you"]) {
        return None;
    }
    let rest = &input[2..];
    let rest = if starts(rest, &["please"]) {
        &rest[1..]
    } else {
        rest
    };
    let (verb, object) = rest.split_first()?;
    if verb != "return" {
        return None;
    }
    let object = match object {
        [object @ .., adverb] if matches!(adverb.as_str(), "please" | "now") => object,
        object => object,
    };
    let object = match object {
        [object @ .., to, me] if to == "to" && me == "me" => object,
        object => object,
    };
    let object = if starts(object, &["the"]) {
        &object[1..]
    } else {
        object
    };
    (!object.is_empty()).then_some(object)
}

/// Match the party, verb and subject of the same request. A purpose such as
/// "so people can collect their parcels" does not ask the speaker to return
/// a reserve, even when another sentence contains "I can" or ends in "?".
fn requested_reserve_clause(
    text: &str,
    speaker: &str,
    recipe: CreatorRecipe,
) -> Option<Vec<String>> {
    let name = words(speaker).collect::<Vec<_>>();
    for clause in clauses(text) {
        if clause.trim_start().starts_with(['"', '“', '\'', '‘']) {
            continue;
        }
        let input = words(clause).collect::<Vec<_>>();
        let mut w = input.as_slice();
        if let Some(rest) = w.strip_prefix(name.as_slice()) {
            w = rest;
        } else if let Some(first) = name.first() {
            if let Some(rest) = w.strip_prefix(std::slice::from_ref(first)) {
                w = rest;
            }
        }
        let head = w.iter().map(String::as_str).collect::<Vec<_>>();
        let head = head.strip_prefix(&["please"]).unwrap_or(&head);
        let verb_phrase = match head {
            ["can" | "could" | "may" | "would" | "will", "you" | "i" | "we", tail @ ..] => tail,
            ["i", "ask", "you", "to", tail @ ..] | ["i", "ask", "for", tail @ ..] => tail,
            ["i", tail @ ..] => tail,
            tail => tail,
        };
        let verb_phrase = verb_phrase.strip_prefix(&["please"]).unwrap_or(verb_phrase);
        let [verb, subject @ ..] = verb_phrase else {
            continue;
        };
        if subject.is_empty()
            || matches!(subject.first(), Some(&"to" | &"from" | &"if" | &"when"))
            || subject
                .iter()
                .any(|w| matches!(*w, "if" | "unless" | "later" | "tomorrow"))
        {
            continue;
        }
        let handback = if recipe.observer_setup() {
            // "Take the card to the back row" names a destination. A handback
            // needs "back" as a particle and must not redirect the item elsewhere.
            let end = subject
                .iter()
                .position(|w| matches!(*w, "while" | "and" | "so" | "because" | "before"))
                .unwrap_or(subject.len());
            let object = &subject[..end];
            let recipient = object.windows(2).find(|pair| pair[0] == "to");
            recipient.is_none_or(|pair| matches!(pair[1], "me" | "us"))
                && object.iter().enumerate().any(|(i, word)| {
                    *word == "back"
                        && (i == 0
                            || !matches!(
                                object[i - 1],
                                "the"
                                    | "a"
                                    | "my"
                                    | "your"
                                    | "our"
                                    | "its"
                                    | "at"
                                    | "in"
                                    | "on"
                                    | "to"
                                    | "from"
                            ))
                })
        } else {
            subject.contains(&"back")
        };
        let custody = matches!(*verb, "return" | "retrieve" | "reclaim" | "collect")
            || matches!(
                *verb,
                "hand" | "give" | "get" | "bring" | "take" | "have" | "want" | "need"
            ) && handback;
        if custody {
            return Some(verb_phrase.iter().map(|w| w.to_string()).collect());
        }
    }
    None
}

fn request_for_return(input: &[String], text: &str, recipe: CreatorRecipe) -> bool {
    if recipe.current()
        && (starts(input, &["return"])
            || (has(input, "back") && (starts(input, &["give"]) || starts(input, &["hand"]))))
    {
        return !future_or_conditional(input) && !negated(input, recipe);
    }
    if recipe.situated_requests()
        && has(input, "back")
        && ![
            "give", "hand", "get", "have", "take", "bring", "return", "collect", "retrieve",
            "reclaim",
        ]
        .iter()
        .any(|verb| has(input, verb))
    {
        return false;
    }
    ["return", "back", "collect", "retrieve", "reclaim"]
        .iter()
        .any(|word| has(input, word))
        && (starts(input, &["i", "ask"])
            || starts(input, &["please"])
            || text.trim_end().ends_with('?')
                && ["can", "could", "will", "may", "please"]
                    .iter()
                    .any(|word| has(input, word)))
}

fn goal_start(text: &str, input: &[String]) -> Option<(String, usize)> {
    goal_start_for(text, input, false)
}

fn goal_start_for(text: &str, input: &[String], next_job: bool) -> Option<(String, usize)> {
    if text.trim_end().ends_with('?') || has(input, "not") {
        return None;
    }
    let prefix = [
        &["my", "goal", "is", "to"][..],
        &["i", "want", "to"][..],
        &["i", "aim", "to"][..],
        &["change", "my", "goal", "to"][..],
        &["revise", "my", "goal", "to"][..],
        &["my", "new", "goal", "is", "to"][..],
        &["set", "a", "goal", "to"][..],
    ]
    .into_iter()
    .chain(
        next_job
            .then_some([
                &["my", "next", "goal", "is", "to"][..],
                &["my", "next", "job", "is", "to"],
                &["our", "next", "job", "is", "to"],
                &["next", "i", "want", "to"],
                &["next", "i", "want", "us", "to"],
            ])
            .into_iter()
            .flatten(),
    )
    .find(|prefix| starts(input, prefix))?;
    let title = text
        .splitn(prefix.len() + 1, char::is_whitespace)
        .last()
        .map(compact)
        .filter(|title| !title.is_empty())?;
    Some((title, prefix.len()))
}

/// Stage a stated goal and one affirmative checked action in order. Declining
/// either interpretation leaves the ordinary whole-turn routes untouched.
#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
fn resolve_goal_checked_action(
    rules: &crate::story_authoring::CreatorRulesV1,
    state: &mut CreatorState,
    origin: &crate::story_authoring::InitialWorldOriginV1,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let mut segments = clauses(text).map(str::trim).filter(|part| !part.is_empty());
    let (Some(goal), Some(action)) = (segments.next(), segments.next()) else {
        return false;
    };
    if segments.next().is_some() || goal.starts_with(['"', '“', '\'', '‘', '(']) {
        return false;
    }
    let goal = goal.trim_end_matches(';');
    let action = action
        .split_once(char::is_whitespace)
        .filter(|(prefix, _)| prefix.trim_end_matches(',').eq_ignore_ascii_case("then"))
        .map_or(action, |(_, clause)| clause.trim_start());
    let goal_words = words(goal).collect::<Vec<_>>();
    let action_words = words(action).collect::<Vec<_>>();
    if action_words.first().is_none_or(|word| word != "i")
        || (goal_start_for(goal, &goal_words, names.recipe.open_cooperation()).is_none()
            && !(names.recipe.directed_scene() && starts(&goal_words, &["my", "goal", "is", "to"])))
    {
        return false;
    }

    let mut next = state.clone();
    let mut goal_turn = GameplayTurn::dialogue(goal, &goal_words, names.recipe);
    let mut action_turn = GameplayTurn::dialogue(action, &action_words, names.recipe);
    if !resolve_player_goal(
        &mut next,
        names,
        world,
        goal,
        &goal_words,
        source,
        &mut goal_turn,
    ) || !resolve_checked_change(
        rules,
        &mut next,
        origin,
        names,
        action,
        source,
        &mut action_turn,
    ) || action_turn.input_kind != CreatorInputKind::Action
    {
        return false;
    }
    // The action's normal rule flags still decide whether it earns a stat.
    action_turn.input_kind = CreatorInputKind::Mixed;
    goal_turn.effects.append(&mut action_turn.effects);
    action_turn.effects = goal_turn.effects;
    *state = next;
    *turn = action_turn;
    true
}

fn resolve_player_goal(
    state: &mut CreatorState,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    input: &[String],
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let recipe = names.recipe;
    // A chosen purpose can contain a negative constraint ("ask them not to ring").
    let explicit_goal = recipe
        .directed_scene()
        .then(|| {
            text.get(..14)
                .filter(|prefix| prefix.eq_ignore_ascii_case("My goal is to "))
                .map(|_| {
                    if recipe.witness_direction() {
                        text[14..]
                            .trim()
                            .trim_end_matches(['.', '?', '!'])
                            .to_owned()
                    } else {
                        compact(&text[14..])
                    }
                })
                .filter(|title| !title.is_empty())
                .map(|title| (title, 4))
        })
        .flatten();
    if let Some((title, prefix)) =
        explicit_goal.or_else(|| goal_start_for(text, input, recipe.open_cooperation()))
    {
        let terms = &input[prefix..];
        let action = parse_action(terms, world, None, recipe).or_else(|| {
            recipe
                .guidance()
                .then(|| cooperation::stabilization_goal(terms, world, recipe))
                .flatten()
        });
        let (action, access_lead) = if recipe.arrangements() {
            arrangement::goal(state, names, terms)
                .map_or((action, None), |(action, lead)| (Some(action), Some(lead)))
        } else {
            (action, None)
        };
        let (action, access_lead) = if recipe.negotiation() {
            correspondence::goal(terms, state.correspondence.as_ref())
                .map_or((action, access_lead), |(work, lead)| {
                    (Some(work), Some(lead))
                })
        } else {
            (action, access_lead)
        };
        let access_lead = access_lead.or_else(|| {
            let action = action
                .as_ref()
                .filter(|a| barriers::is_transition(a.work))?;
            barriers::observed_condition(state, names, world, &action.subject)
        });
        if state
            .goal
            .as_ref()
            .is_none_or(|goal| goal.title != title || goal.status != CreatorGoalStatus::Active)
        {
            state.goal = Some(CreatorGoal {
                title: title.clone(),
                status: CreatorGoalStatus::Active,
                source,
                action,
            });
            if recipe.directed_scene() {
                direction::set_focus(state, &title, source);
                state.set_aside_practical_work();
            }
            turn.record(
                CreatorGameplayKind::GoalStarted,
                "Goal set",
                &title,
                source,
                None,
            );
        }
        turn.quiet_rules = true;
        turn.ending_text = None;
        turn.reply = Some(access_lead.unwrap_or_else(|| {
            if recipe.witness_direction() {
                "All right. What would you like to try first?".into()
            } else {
                format!("That's a goal we can work toward. What is your first step to {title}?")
            }
        }));
        return true;
    }
    if recipe.guidance()
        && !text.trim().ends_with(['?', '"', '”', '\'', '’', '`'])
        && matches!(direct_tokens(input), [action, my, goal]
            if matches!(action.as_str(), "abandon" | "drop") && my == "my" && goal == "goal")
    {
        turn.quiet_rules = true;
        turn.ending_text = None;
        if let Some(goal) = state
            .goal
            .take_if(|goal| goal.status == CreatorGoalStatus::Active)
        {
            turn.record(
                CreatorGameplayKind::GoalAbandoned,
                "Goal abandoned",
                &goal.title,
                source,
                None,
            );
            turn.reply = Some("All right. What would you like to work toward now?".into());
        } else {
            turn.reply = Some("You don't have an active goal to drop.".into());
        }
        return true;
    }
    false
}

fn agreement_index(state: &CreatorState, listener: &str) -> Option<usize> {
    state.agreements.iter().rposition(|agreement| {
        agreement.listener == listener
            && agreement.status == CreatorAgreementStatus::Agreed
            && !state.pending_actions.contains_key(&agreement.id)
            && !state
                .arrangements
                .iter()
                .any(|plan| plan.id == agreement.id)
    })
}

fn recorded_work<'a>(
    state: &'a CreatorState,
    listener: &str,
    subject: &str,
) -> Option<&'a CreatorWorkRecord> {
    state
        .work
        .iter()
        .filter(|work| work.listener == listener && work.name == subject)
        .max_by_key(|work| work.source)
}

fn note_work(
    state: &mut CreatorState,
    names: &Participants<'_>,
    action: &Action,
    condition: String,
    source: u64,
) {
    if let Some(known) = state.work.iter_mut().find(|known| {
        known.listener == names.listener
            && known.name == action.subject
            && if barriers::is_transition(action.work) {
                barriers::is_transition(known.work)
                    && known.location.as_deref() == Some(names.location)
            } else {
                known.work == action.work
            }
    }) {
        known.work = action.work;
        known.condition = condition;
        known.source = source;
        known.location = names.recipe.guidance().then(|| names.location.into());
    } else if state.work.len() < 64 {
        state.work.push(CreatorWorkRecord {
            name: action.subject.clone(),
            condition,
            source,
            listener: names.listener.into(),
            location: names.recipe.guidance().then(|| names.location.into()),
            witness_id: (!names.recipe.first()).then(|| names.listener.into()),
            work: action.work,
            material: if barriers::is_transition(action.work) {
                None
            } else {
                action.material.clone()
            },
        });
    }
}

fn proposal(
    state: &mut CreatorState,
    names: &Participants<'_>,
    first: &str,
    input: &[String],
    world: &SharedWorld<'_>,
    turn: &mut GameplayTurn,
    source: u64,
) {
    let terms = compact(first);
    let action = if turn.recipe.cooperation() {
        coordination::offer_terms(input)
    } else {
        strip_intent(input)
    };
    let plan = parse_action(action, world, None, turn.recipe);
    let reserve = is_reserve_clause(input);
    let mut status = if plan.is_some() {
        CreatorAgreementStatus::Agreed
    } else {
        CreatorAgreementStatus::Declined
    };
    let out_of_stock = plan.as_ref().is_some_and(|action| {
        state.custody.iter().any(|item| {
            item.subject == action.subject && (item.quantity == 0 || item.holder_id != names.player)
        })
    });
    if out_of_stock {
        status = CreatorAgreementStatus::Declined;
    }
    if let Some(prior) = state.agreements.iter().rev().find(|agreement| {
        agreement.listener == names.listener
            && agreement.terms == terms
            && agreement.status == status
    }) {
        turn.reply = Some(format!(
            "We already discussed that offer. I {} it at the time.",
            if prior.status == CreatorAgreementStatus::Agreed {
                "accepted"
            } else {
                "declined"
            }
        ));
        return;
    }
    if state.agreements.len() >= 64 {
        turn.setback(
            "There are too many saved offers to open another one in this session.",
            source,
        );
        return;
    }
    let mut agreement = CreatorAgreement {
        id: source,
        partner: names.speaker_name.into(),
        terms,
        status: CreatorAgreementStatus::Proposed,
        source,
        listener: names.listener.into(),
        promisor_id: None,
        partner_id: (!names.recipe.first()).then(|| names.listener.into()),
        action: plan,
        reserve,
    };
    turn.record(
        CreatorGameplayKind::Proposed,
        "Offer made",
        &agreement.terms,
        source,
        Some(agreement.id),
    );
    turn.reply = Some(match status {
        CreatorAgreementStatus::Agreed => {
            turn.record(
                CreatorGameplayKind::Agreed,
                "Terms accepted",
                &agreement.terms,
                source,
                Some(agreement.id),
            );
            if reserve && turn.recipe.first() {
                "Yes. I agree to keep the rest safe. Bring your part of the plan into the world first, and then I can take care of what is left.".into()
            } else if reserve
                && turn.recipe.current()
                && agreement
                    .action
                    .as_ref()
                    .is_some_and(|action| action.work == Work::Plant)
            {
                "Plant your half, and I'll keep the rest safe until you ask for it.".into()
            } else if reserve {
                "Yes. Do your part first. When you're done, I'll keep what's left safe.".into()
            } else {
                "Yes, I agree to those terms. Come back to the agreement when you've done your part.".into()
            }
        }
        _ => {
            turn.record(
                CreatorGameplayKind::Declined,
                "Offer declined",
                &agreement.terms,
                source,
                Some(agreement.id),
            );
            if out_of_stock {
                "I can't agree to that while the supply is spoken for. We could work with what's actually available.".into()
            } else {
                "I can't agree to that as it stands. What are we working with, and what would you actually do?".into()
            }
        }
    });
    agreement.status = status;
    state.agreements.push(agreement);
}

fn returned(
    state: &mut CreatorState,
    names: &Participants<'_>,
    subject: Option<&str>,
    input: &[String],
    turn: &mut GameplayTurn,
    source: u64,
) -> bool {
    let mut available = state.custody.iter().filter(|item| {
        item.holder_id == names.listener
            && item.supplier_id == names.player
            && item.quantity > 0
            && subject.map_or_else(
                || input.iter().any(|word| noun_key(word) == item.subject),
                |subject| subject == item.subject,
            )
    });
    let matched = available.next().cloned();
    let item = matched.filter(|_| available.next().is_none()).or_else(|| {
        let mut eligible = state.custody.iter().filter(|item| {
            item.holder_id == names.listener
                && item.supplier_id == names.player
                && item.quantity > 0
        });
        let item = eligible.next()?;
        (eligible.next().is_none()
            && input.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "it" | "them" | "rest" | "remaining" | "remainder"
                )
            }))
        .then(|| item.clone())
    });
    let Some(item) = item else {
        return false;
    };
    set_custody(
        state,
        &item.subject,
        &item.display_name,
        (names.player, names.player_name),
        names,
        item.quantity,
        source,
    );
    let detail = format!(
        "{} returned the reserved {}.",
        names.speaker_name,
        if turn.recipe.first() {
            &item.name
        } else {
            &item.display_name
        }
    );
    turn.record(
        CreatorGameplayKind::Returned,
        "Custody returned",
        &detail,
        source,
        None,
    );
    if !turn.recipe.first() {
        complete_goal(state, turn, source, |goal| {
            matches!(goal.work, Work::Return | Work::Recover) && goal.subject == item.subject
        });
    }
    turn.reply = Some(if turn.recipe.first() {
        format!("Here are the {} I was holding for you.", item.name)
    } else {
        format!(
            "Here you go. I kept the {} safe for you.",
            item.display_name
        )
    });
    true
}

fn perform(
    state: &mut CreatorState,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    action: &Action,
    clause: &str,
    turn: &mut GameplayTurn,
    source: u64,
) {
    if names.recipe.physical_access() {
        if let Some(reason) = barriers::resistance(state, names, world, action) {
            turn.setback(&reason, source);
            return;
        }
    }
    let name = if action.work == Work::Pickup && names.recipe.physical_access() {
        world
            .contained_custody
            .then(|| barriers::pickup_label(world, &action.subject))
            .flatten()
            .or_else(|| barriers::loose_key_name(world, &action.subject))
            .unwrap_or_else(|| material_name(action))
    } else if action.work == Work::Entrust && names.recipe.physical_access() {
        state
            .custody
            .iter()
            .find(|held| held.subject == action.subject)
            .map_or_else(|| material_name(action), |held| held.display_name.clone())
    } else {
        material_name(action)
    };
    let quantity = if action.half { 1 } else { 2 };
    let cited_agreement = state.agreements.iter().rposition(|agreement| {
        agreement.listener == names.listener
            && agreement.status == CreatorAgreementStatus::Agreed
            && agreement
                .action
                .as_ref()
                .is_some_and(|plan| plan.matches(action))
    });
    let reserve = cited_agreement.is_some_and(|index| state.agreements[index].reserve);
    let agreement = cited_agreement.map(|index| state.agreements[index].id);
    let existing = state
        .custody
        .iter()
        .find(|item| item.subject == action.subject);
    let available = existing.map_or(2, |item| item.quantity);
    if action.work == Work::Guide {
        if recorded_work(state, names.listener, &action.subject)
            .is_some_and(|known| known.work == Work::Guide)
        {
            turn.setback(
                "You've already called them up. We can check who heard and who still needs help.",
                source,
            );
            return;
        }
        let Some(place) = &action.destination else {
            turn.setback("Where should they go?", source);
            return;
        };
        let condition = format!("You called to the {name} and showed them the way up the {place}.");
        note_work(state, names, action, condition.clone(), source);
        turn.reply = Some(condition);
    } else if action.work == Work::Plant {
        if state.agreements.iter().any(|plan| {
            plan.listener == names.listener
                && plan.status == CreatorAgreementStatus::Agreed
                && plan.reserve
                && plan
                    .action
                    .as_ref()
                    .is_some_and(|planned| planned.subject == action.subject && planned.half)
        }) && !action.half
        {
            turn.setback("We agreed to set a share aside. Plant the share you offered and leave the rest for safekeeping.", source);
            return;
        }
        let withdrawn = if action.half { quantity } else { available };
        if available == 0
            || available < withdrawn
            || existing.is_some_and(|item| item.holder_id != names.player)
        {
            turn.setback("You need the available supply in your hands before you can use it. Ask whoever is holding it to return it.", source);
            return;
        }
        let remainder = available - withdrawn;
        let holder = if reserve && remainder > 0 {
            (names.listener, names.speaker_name)
        } else {
            (names.player, names.player_name)
        };
        set_custody(
            state,
            &action.subject,
            &name,
            holder,
            names,
            remainder,
            source,
        );
        turn.reply = Some(if reserve && remainder > 0 {
            let detail = format!(
                "{} took custody of the remaining {name} and can return them to you.",
                names.speaker_name
            );
            turn.record(
                CreatorGameplayKind::Entrusted,
                "Reserve entrusted",
                &detail,
                source,
                agreement,
            );
            format!(
                "You planted your share. I'll keep the rest of the {name} safe. Ask me when you need them."
            )
        } else if remainder > 0 {
            format!("There. You've planted your share, and you still have the rest of the {name}.")
        } else {
            format!("The {name} are in the ground.")
        });
    } else if action.work == Work::Entrust {
        if names.recipe.contained_custody()
            && existing.is_none()
            && !world.items.iter().any(|item| {
                words(item)
                    .last()
                    .is_some_and(|noun| noun_key(&noun) == action.subject)
            })
        {
            turn.setback(
                &format!("I can't take the {name} from you until you have it in your hands."),
                source,
            );
            return;
        }
        if existing.is_some_and(|item| item.holder_id != names.player || item.quantity == 0) {
            turn.setback(
                "You need to have the item before you can hand it over.",
                source,
            );
            return;
        }
        set_custody(
            state,
            &action.subject,
            &name,
            (names.listener, names.speaker_name),
            names,
            available,
            source,
        );
        let detail = format!("{} took custody of the {name}.", names.speaker_name);
        turn.record(
            CreatorGameplayKind::Entrusted,
            "Custody entrusted",
            &detail,
            source,
            agreement,
        );
        turn.reply = Some(format!(
            "I'll keep the {name} safe. Ask me when you need it again."
        ));
    } else if action.work == Work::Pickup {
        if existing.is_some() {
            turn.setback(&format!("The {name} has already been collected."), source);
            return;
        }
        set_custody(
            state,
            &action.subject,
            &name,
            (names.player, names.player_name),
            names,
            2,
            source,
        );
        turn.reply = Some(format!("You've got the {name}."));
    } else if barriers::is_transition(action.work) {
        let condition = barriers::condition(action);
        note_work(state, names, action, condition.clone(), source);
        turn.reply = Some(condition);
    } else if let Some(material) = &action.material {
        if state
            .work
            .iter()
            .any(|known| known.name == action.subject && known.work == Work::Stabilize)
        {
            turn.setback(
                &format!("The {name} already has a support. Check it before adding another."),
                source,
            );
            return;
        }
        if state
            .work
            .iter()
            .any(|known| known.material.as_ref() == Some(material))
        {
            turn.setback(&format!("The {material} is already being used as a support. Which other material can you use?"), source);
            return;
        }
        let condition = format!(
            "The {name} is steadied by the {material}. The support needs to stay in place."
        );
        note_work(state, names, action, condition.clone(), source);
        if turn.recipe.pickup() {
            if let Some(held) = state
                .custody
                .iter_mut()
                .find(|item| item.holder_id == names.player && &item.display_name == material)
            {
                held.allocation = format!("Supporting the {name}");
                held.source = source;
            }
        }
        turn.reply = Some(condition);
    } else if action.work == Work::Repair {
        if state.work.iter().any(|known| {
            known.listener == names.listener
                && known.name == action.subject
                && known.work == Work::Repair
        }) {
            turn.setback(
                &format!(
                    "The {name} is already repaired. Let's check it before taking it apart again."
                ),
                source,
            );
            return;
        }
        let condition = format!("The {name} is repaired.");
        note_work(state, names, action, condition.clone(), source);
        turn.reply = Some(condition);
    } else if let Some(place) = &action.destination {
        if recorded_work(state, names.listener, &action.subject)
            .is_some_and(|known| known.condition == format!("The {name} is at the {place}."))
        {
            turn.setback(&format!("The {name} is already at the {place}."), source);
            return;
        }
        let condition = format!("The {name} is at the {place}.");
        note_work(state, names, action, condition.clone(), source);
        turn.reply = Some(condition);
    } else if action.work == Work::Inspect {
        turn.reply = names
            .recipe
            .physical_access()
            .then(|| barriers::observed_condition(state, names, world, &action.subject))
            .flatten()
            .or_else(|| {
                recorded_work(state, names.listener, &action.subject)
                    .map(|known| known.condition.clone())
            })
            .or_else(|| {
                Some(format!(
                    "We can examine the {name} from here. What are you looking for?"
                ))
            });
    } else {
        turn.reply = Some(format!("I saw you {} the {name}.", action.work.label()));
    }
    let detail = if action.work == Work::Guide {
        turn.reply.clone().unwrap_or_default()
    } else if action.work == Work::Plant && action.half {
        format!("You planted half of the {name}.")
    } else {
        format!(
            "{} witnessed you {} the {name}.",
            names.speaker_name,
            action.work.label()
        )
    };
    turn.record(
        CreatorGameplayKind::Performed,
        "Action witnessed",
        &detail,
        source,
        agreement,
    );
    if let Some(index) = cited_agreement {
        let fulfilled = &mut state.agreements[index];
        fulfilled.status = CreatorAgreementStatus::Fulfilled;
        fulfilled.source = source;
        turn.record(
            CreatorGameplayKind::Fulfilled,
            "Agreement fulfilled",
            &fulfilled.terms,
            source,
            agreement,
        );
    }
    complete_goal(state, turn, source, |required| required.matches(action));
    turn.ending_text = Some(clause.into());
    turn.work = Some(action.work);
    turn.subject = Some(action.subject.clone());
    turn.quiet_rules = false;
}

fn complete_goal(
    state: &mut CreatorState,
    turn: &mut GameplayTurn,
    source: u64,
    performed: impl FnOnce(&Action) -> bool,
) {
    if let Some(goal) = &mut state.goal {
        if goal.status != CreatorGoalStatus::Active || !goal.action.as_ref().is_some_and(performed)
        {
            return;
        }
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

impl Engine {
    /// An unknown proposed action and a supply that is spoken for both
    /// appear as Declined in legacy receipts. Only the former can be a
    /// discussion. Consult the staged agreement, never infer from prose.
    #[cfg(feature = "host")]
    pub(crate) fn unbound_offer(&self, request: &Request, proposal: &Proposal, id: u64) -> bool {
        self.resolve_turn(request, proposal, CreatorRecipe::for_seed(&self.seed))
            .ok()
            .and_then(|(state, _)| state.creator)
            .is_some_and(|state| state.agreements.last().is_some_and(|terms| {
                terms.id == id && terms.status == CreatorAgreementStatus::Declined
                    && terms.action.is_none() && !terms.reserve
            }))
    }

    pub(super) fn creator_opening<'a>(
        &self,
        origin: &'a crate::story_authoring::InitialWorldOriginV1,
    ) -> Option<&'a crate::story_authoring::CreatorAlternateOpeningV1> {
        let (_, marker) = ["session-o-", "reply-o-", "continue-o-"]
            .into_iter()
            .find_map(|prefix| {
                self.scope
                    .branch
                    .strip_prefix(prefix)
                    .map(|marker| (prefix, marker))
            })?;
        let (id, suffix) = marker.rsplit_once('-')?;
        if suffix.len() != 20
            || !suffix
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return None;
        }
        origin
            .creator_rules
            .as_ref()?
            .alternate_openings
            .iter()
            .find(|opening| opening.id == id)
    }

    fn creator_record_answer(
        &self,
        state: &CreatorState,
        speaker: &str,
        text: &str,
        recipe: CreatorRecipe,
    ) -> Option<String> {
        let input = words(text).collect::<Vec<_>>();
        if !text.trim_end().ends_with('?')
            && !matches!(
                input.first().map(String::as_str),
                Some("how" | "what" | "which")
            )
        {
            return None;
        }
        let player_recall = recipe.player_commitments()
            && (starts(&input, &["what", "did", "i", "promise"])
                || starts(&input, &["what", "have", "i", "promised"]));
        if player_recall
            || starts(&input, &["what", "did", "you", "promise"])
            || starts(&input, &["what", "have", "you", "promised"])
        {
            let promise = state.agreements.iter().rev().find(|agreement| {
                agreement.listener == speaker
                    && (!recipe.player_commitments()
                        || (agreement.promisor_id.as_deref() == Some(self.seed.player.as_str()))
                            == player_recall)
                    && matches!(
                        agreement.status,
                        CreatorAgreementStatus::Agreed | CreatorAgreementStatus::Fulfilled
                    )
            });
            if player_recall {
                return Some(match promise {
                    Some(agreement) => {
                        let action = agreement
                            .terms
                            .strip_prefix(&format!("You promised {} to ", agreement.partner))
                            .unwrap_or(&agreement.terms)
                            .trim_end_matches('.');
                        if agreement.status == CreatorAgreementStatus::Fulfilled {
                            format!("You promised to {action}. You kept your word.")
                        } else {
                            format!("You promised to {action}. I’m still counting on you.")
                        }
                    }
                    None => "You haven’t promised me anything here.".into(),
                });
            }
            return Some(match promise {
                Some(agreement) if agreement.status == CreatorAgreementStatus::Fulfilled => {
                    format!(
                        "That’s taken care of. My commitment was: {}",
                        agreement.terms
                    )
                }
                Some(agreement) => format!("We still have an open agreement: {}", agreement.terms),
                None => "I haven’t made you a promise here.".to_owned(),
            });
        }
        if !starts(&input, &["how", "many"])
            && !starts(&input, &["how", "much"])
            && !has(&input, "remaining")
            && !has(&input, "count")
        {
            return None;
        }
        let rules = self.seed.initial_world.as_ref()?.creator_rules.as_ref()?;
        let terms = input
            .iter()
            .map(|word| noun_key(word))
            .collect::<BTreeSet<_>>();
        let mut candidates = rules
            .stats
            .iter()
            .filter_map(|stat| {
                let score = words(&stat.name)
                    .filter(|word| terms.contains(noun_key(word)))
                    .count();
                (score != 0).then_some((score, stat))
            })
            .collect::<Vec<_>>();
        candidates.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        let (score, stat) = *candidates.first()?;
        if candidates.get(1).is_some_and(|(other, _)| *other == score) {
            let names = candidates
                .iter()
                .take_while(|(s, _)| *s == score)
                .map(|(_, s)| s.name.as_str())
                .collect::<Vec<_>>();
            return Some(format!("Which count do you mean — {}?", names.join(" or ")));
        }
        let latest = self
            .records
            .iter()
            .rev()
            .filter_map(CanonicalRecord::receipt)
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| {
                self.actor_event_eligible(speaker, &self.scope, self.revision(), event)
                    && self.actor_event_eligible(
                        &self.seed.player,
                        &self.scope,
                        self.revision(),
                        event,
                    )
            })
            .find_map(|event| match event.outcome() {
                Effect::CreatorDialogue(effects) => effects
                    .stats
                    .iter()
                    .find(|change| change.id == stat.id)
                    .map(|change| change.value),
                _ => None,
            });
        let unit = if stat.unit.is_empty() {
            String::new()
        } else {
            format!(" {}", stat.unit)
        };
        Some(match latest {
            Some(value) => format!("My last recorded count for {} is {value}{unit}.", stat.name),
            None => format!(
                "The starting count for {} was {}{unit}. I haven’t witnessed a later count.",
                stat.name, stat.initial
            ),
        })
    }

    pub(super) fn creator_gameplay(
        &self,
        state: &mut CreatorState,
        speaker: &str,
        audience: &BTreeSet<String>,
        text: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> Result<GameplayTurn, Error> {
        if recipe.open_episode() && open_episode::is_wire(text) {
            return open_episode::accept(self, state, speaker, audience, text, source, recipe);
        }
        if recipe.scoped_inquiries() {
            if let Some(inquiry) = self.scoped_inquiry(speaker, audience, text, recipe) {
                return Ok(inquiry.record(text, &inquiry.lines[0], source, recipe));
            }
        }
        // Handle an unambiguous authored deed even when the model is down or
        // its follow-up wording was rejected. A measurement is not a pickup.
        if recipe.named_deeds() {
            let question = Self::deed_and_question(text);
            let first = question.map_or(text, |(action, _)| action);
            if let Some(rules) = self
                .seed
                .initial_world
                .as_ref()
                .and_then(|world| world.creator_rules.as_ref())
            {
                let mut matches =
                    rules
                        .stats
                        .iter()
                        .flat_map(|stat| &stat.changes)
                        .filter(|change| {
                            change.action.is_some()
                                && (Self::nominal_task_performed(first, &change.phrase)
                                    || question.is_some()
                                        && first.strip_prefix("I ").is_some_and(|raw| {
                                            raw.eq_ignore_ascii_case(&change.phrase)
                                        }))
                        });
                if let Some(change) = matches.next().filter(|_| matches.next().is_none()) {
                    let canonical = format!("I {}", change.phrase);
                    if canonical != text {
                        let mut next = state.clone();
                        let mut checked = self.creator_gameplay(
                            &mut next, speaker, audience, &canonical, source, recipe,
                        )?;
                        if checked.checked_change.is_some() {
                            if question.is_some() {
                                let detail =
                                    "I can confirm that step. Your question is still open.";
                                checked.record(
                                    CreatorGameplayKind::Lead,
                                    "Follow-up still open",
                                    detail,
                                    source,
                                    None,
                                );
                                checked.reply = Some(detail.into());
                            }
                            *state = next;
                            return Ok(checked);
                        }
                    }
                }
            }
        }
        if let Some(turn) = barriers::passage_constraint(text, None, source, recipe) {
            return Ok(turn);
        }
        if let Some(choice) = self.local_position_choice(speaker, audience, text, recipe) {
            return Ok(choice.record(self, state, text, 0, source, recipe));
        }
        // A named lesson or performance keeps its authored prerequisites and
        // cost even when an earlier companion's open job could also be recalled.
        if recipe.named_signals() {
            if let Some(course) = self
                .seed
                .initial_world
                .as_ref()
                .and_then(|world| world.creator_rules.as_ref())
                .and_then(|rules| rules.advancement.as_ref())
            {
                if recipe.training_invitation_recall() {
                    if let Some(turn) = advancement::recall_invitation(
                        self, state, course, speaker, audience, text, source, recipe,
                    ) {
                        return Ok(turn);
                    }
                }
                if advancement::addresses_technique(text, &course.ability)
                    || recipe.explicit_training_invitations()
                        && advancement::pending_invitation_addressed(
                            self, state, course, speaker, text, recipe,
                        )
                {
                    if let Some(turn) =
                        advancement::lesson(self, state, course, speaker, text, source, recipe)
                    {
                        return Ok(turn);
                    }
                }
            }
        }
        if recipe.directed_scene() {
            if text
                .get(..14)
                .is_some_and(|s| s.eq_ignore_ascii_case("My goal is to "))
            {
                return self.creator_player_turn(state, speaker, audience, text, source, recipe);
            }
            if recipe.open_episode() {
                if let Some(turn) =
                    testimony::resolve(self, state, speaker, audience, text, source, recipe)
                {
                    return Ok(turn);
                }
            }
            if let Some(turn) =
                direction::conversation(self, state, speaker, audience, text, source, recipe)
            {
                return Ok(turn);
            }
        }
        // A passage read aloud is a player's account, even if the quoted
        // sentence itself describes training, a job or a physical action.
        if recipe.review_passages() {
            let context = trust::Context {
                engine: self,
                audience,
            };
            if let Some(turn) = context.read_offered_passage(speaker, text, source, recipe) {
                return Ok(turn);
            }
        }
        let course = self
            .seed
            .initial_world
            .as_ref()
            .and_then(|o| o.creator_rules.as_ref())
            .and_then(|r| r.advancement.as_ref())
            .filter(|_| recipe.academy_term());
        if recipe.later_assignment_count() > 0 {
            if let Some(turn) = watch::resolve(self, state, speaker, audience, text, source, recipe)
            {
                return Ok(turn);
            }
        }
        let returning_loan = recipe.active_loan_return()
            && state.follow_on.as_ref().is_some_and(|loan| {
                self.state
                    .actors
                    .get(speaker)
                    .is_some_and(|actor| loan.returning_to_keeper(text, &actor.name))
            });
        if recipe.follow_on_assignments() || returning_loan {
            if let Some(turn) =
                follow_on::resolve(self, state, speaker, audience, text, source, recipe)
            {
                return Ok(turn);
            }
        }
        if recipe.mark_comparisons() {
            if let Some(mut turn) = field_comparison::marks::resolve(
                self, state, speaker, audience, text, source, recipe,
            ) {
                if let Some(course) = course {
                    advancement::assess(self, state, course, audience, source, &mut turn);
                }
                return Ok(turn);
            }
        }
        if let Some(course) = course {
            if let Some(turn) =
                advancement::lesson(self, state, course, speaker, text, source, recipe)
            {
                return Ok(turn);
            }
            let mut turn =
                self.creator_ordinary_turn(state, speaker, audience, text, source, recipe)?;
            advancement::assess(self, state, course, audience, source, &mut turn);
            return Ok(turn);
        }
        self.creator_ordinary_turn(state, speaker, audience, text, source, recipe)
    }

    fn creator_ordinary_turn(
        &self,
        state: &mut CreatorState,
        speaker: &str,
        audience: &BTreeSet<String>,
        text: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> Result<GameplayTurn, Error> {
        if recipe.player_methods() {
            if let Some(mut turn) =
                social_accord::conversation(self, state, speaker, audience, text, source, recipe)
            {
                turn.social_reply = recipe.new_group_reading();
                return Ok(turn);
            }
        }
        if recipe.open_cooperation() {
            if let Some(turn) =
                conduct::conversation(self, state, speaker, audience, text, source, recipe)
            {
                return Ok(turn);
            }
        }
        if recipe.trust_history() || recipe.spoken_confidences() {
            if let Some(turn) = (trust::Context {
                engine: self,
                audience,
            })
            .conversation(state, speaker, text, source, recipe)
            {
                return Ok(turn);
            }
        }
        if recipe.portable_handoffs() {
            if let Some(turn) =
                handoff::conversation(self, state, speaker, audience, text, source, recipe)
            {
                return Ok(turn);
            }
        }
        if recipe.witnessed_counts() {
            if let Some(reply) = self.creator_record_answer(state, speaker, text, recipe) {
                let mut turn =
                    GameplayTurn::dialogue(text, &words(text).collect::<Vec<_>>(), recipe);
                turn.reply = Some(reply);
                turn.ending_text = None;
                turn.quiet_rules = true;
                turn.read_only = true;
                return Ok(turn);
            }
        }
        let mut turn = self.creator_player_turn(state, speaker, audience, text, source, recipe)?;
        if recipe.open_cooperation() {
            conduct::act(self, speaker, audience, source, &mut turn);
        }
        if recipe.player_methods() {
            social_accord::initiative(self, speaker, audience, text, source, &mut turn);
        }
        if recipe.trust_history() {
            let context = trust::Context {
                engine: self,
                audience,
            };
            context.record_loan_outcome(state, speaker, &mut turn, source);
            trust::voice_clearance(&mut turn);
        }
        // Let the player finish their current action. A pending character task
        // can surface on the next ordinary exchange with its original witness.
        if turn.input_kind != CreatorInputKind::Dialogue
            || turn.quiet_rules
            || !turn.effects.is_empty()
            || turn.checked_change.is_some()
            || state.pending_actions.is_empty()
        {
            return Ok(turn);
        }
        let Some(rules) = self
            .seed
            .initial_world
            .as_ref()
            .and_then(|origin| origin.creator_rules.as_ref())
        else {
            return Ok(turn);
        };
        for agreement in &mut state.agreements {
            if agreement.listener != speaker
                || agreement.status != CreatorAgreementStatus::Agreed
                || agreement.promisor_id.as_deref() == Some(self.seed.player.as_str())
            {
                continue;
            }
            let Some(id) = state.pending_actions.get(&agreement.id) else {
                continue;
            };
            let Some((stat, change)) =
                state
                    .stats
                    .iter()
                    .zip(&rules.stats)
                    .find_map(|(value, stat)| {
                        stat.changes
                            .iter()
                            .find(|change| &change.id == id)
                            .map(|change| (value, change))
                    })
            else {
                continue;
            };
            let Some(action) = &change.action else {
                continue;
            };
            if !state
                .comparisons
                .allows(speaker, action.required_comparison)
                || state.completed_actions.contains(id)
                || !state
                    .studies
                    .knows(speaker, action.required_finding.as_deref())
                || !(stat.min..=stat.max).contains(&(stat.value + change.delta))
                || action.condition.as_ref().is_some_and(|guard| {
                    !super::creator_dialogue::condition_met(&state.stats, guard)
                })
            {
                continue;
            }
            if recipe.trust_history()
                && (action.trust_witness.is_some()
                    || recipe.job_credit() && action.required_credit.is_some())
            {
                let context = trust::Context {
                    engine: self,
                    audience,
                };
                let Some(before) = self.state.creator.as_ref() else {
                    continue;
                };
                if !context.permits(before, speaker, source, change, &mut turn) {
                    return Ok(turn);
                }
            }
            turn.checked_change = Some(id.clone());
            turn.follow_through = Some(action.success.clone());
            if recipe.trust_history() {
                trust::voice_clearance(&mut turn);
            }
            if recipe.first_person_actions() {
                turn.ending_text = Some(change.phrase.clone());
            }
            if recipe.portable_handoffs() {
                handoff::apply(self, speaker, audience, source, &mut turn);
            }
            turn.record(
                CreatorGameplayKind::Fulfilled,
                "Promise kept",
                &action.success,
                source,
                Some(agreement.id),
            );
            agreement.status = CreatorAgreementStatus::Fulfilled;
            agreement.source = source;
            state.pending_actions.remove(&agreement.id);
            break;
        }
        Ok(turn)
    }

    fn creator_player_turn(
        &self,
        state: &mut CreatorState,
        speaker: &str,
        audience: &BTreeSet<String>,
        text: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> Result<GameplayTurn, Error> {
        let speaker_actor = self
            .state
            .actors
            .get(speaker)
            .ok_or(Error::UnknownReference)?;
        let player = &self.seed.player;
        let player_name = &self
            .state
            .actors
            .get(player)
            .ok_or(Error::UnknownReference)?
            .name;
        let names = Participants {
            social: trust::Context {
                engine: self,
                audience,
            },
            listener: speaker,
            location: &speaker_actor.location,
            speaker_name: &speaker_actor.name,
            player,
            player_name,
            recipe,
        };
        let speaker_facts = self.observed_facts(speaker, &self.scope, self.revision())?;
        let player_facts = self.observed_facts(player, &self.scope, self.revision())?;
        let origin = self.seed.initial_world.as_ref().ok_or(Error::Version)?;
        if recipe.fixture_answers() {
            if let Some(mut turn) = located_deed::answer(state, origin, &names, text, source) {
                if turn.checked_change.is_some() && recipe.portable_handoffs() {
                    handoff::apply(self, speaker, audience, source, &mut turn);
                }
                return Ok(turn);
            }
        }
        let prefix = self
            .seed
            .id
            .strip_prefix("world-")
            .ok_or(Error::CorruptHistory)?;
        let opening_id = format!("f-{prefix}-location-{}", origin.accepted.player_location);
        let shared = |id: &str| {
            let known = speaker_facts.get(id)?;
            player_facts
                .get(id)
                .filter(|player| player.proposition == known.proposition)
                .map(|_| known.proposition.as_str())
        };
        let alternative = self
            .creator_opening(origin)
            .filter(|_| !recipe.first())
            .filter(|_| {
                shared(&opening_id).is_some_and(|text| {
                    self.seed
                        .facts
                        .get(&opening_id)
                        .is_some_and(|seed| seed.proposition == text)
                })
            });
        let loan = recipe
            .guidance()
            .then(|| {
                cooperation::KeeperLoan::from_origin(
                    origin,
                    prefix,
                    self.creator_opening(origin)
                        .map(|opening| opening.opening.as_str()),
                    recipe,
                )
            })
            .flatten()
            .filter(|loan| !recipe.keeper_loan_custody() || loan.preserves_custody(state));
        let facts = speaker_facts.keys().filter_map(|id| {
            if alternative.is_some() && id == &opening_id {
                return origin
                    .accepted
                    .locations
                    .get(usize::from(origin.accepted.player_location))
                    .map(|location| location.name.as_str());
            }
            shared(id)
        });
        // Reviewed premises are the public setup text. This does not include
        // hidden world facts, private beliefs, or unwitnessed character notes.
        let revision = self.revision();
        let witnessed_notes = self
            .records
            .iter()
            .filter_map(CanonicalRecord::receipt)
            .flat_map(|receipt| receipt.events())
            .filter(|event| {
                self.actor_event_eligible(player, &self.scope, revision, event)
                    && self.actor_event_eligible(speaker, &self.scope, revision, event)
            })
            .filter_map(|event| match event.outcome() {
                Effect::CreatorDialogue(effects) => Some(&effects.notes),
                _ => None,
            })
            .flatten()
            .map(|note| note.id.as_str())
            .collect::<BTreeSet<_>>();
        let notes = self
            .state
            .creator
            .iter()
            .flat_map(|creator| &creator.notes)
            .filter(|note| !recipe.first() && witnessed_notes.contains(note.id.as_str()))
            .flat_map(|note| [note.title.as_str(), note.note.as_str()]);
        let local_facts = || {
            speaker_facts
                .keys()
                .filter_map(|id| {
                    let fact = self.seed.facts.get(id)?;
                    if fact.discoverable_at.as_deref() != Some(names.location)
                        && !(fact.discoverable_at.is_none()
                            && id.starts_with(&format!("f-{prefix}-world-"))
                            && self
                                .seed
                                .actors
                                .get(speaker)
                                .is_some_and(|actor| actor.location == names.location))
                    {
                        return None;
                    }
                    if alternative.is_some() && id == &opening_id {
                        return alternative.map(|opening| opening.opening.as_str());
                    }
                    shared(id)
                })
                .collect()
        };
        let local_pickup_facts = recipe.guidance().then(local_facts);
        let remote_fixtures = if recipe.contained_custody() {
            let mut anchored = BTreeSet::new();
            for (index, location) in origin.accepted.locations.iter().enumerate() {
                if names.location != format!("l-{prefix}-{index}") {
                    anchored.extend(barriers::positioned_nouns(&location.description));
                }
            }
            if let Some(here) = origin
                .accepted
                .locations
                .iter()
                .enumerate()
                .find(|(i, _)| names.location == format!("l-{prefix}-{i}"))
                .map(|(_, place)| place)
            {
                for noun in barriers::positioned_nouns(&here.description) {
                    anchored.remove(&noun);
                }
            }
            anchored
        } else {
            BTreeSet::new()
        };
        let mut world = SharedWorld {
            scoped_exclusions: recipe.scoped_exclusions(),
            contained_custody: recipe.contained_custody(),
            remote_fixtures,
            facts: facts
                .chain([origin.reviewed.premise.as_str()])
                .chain(notes)
                .chain(alternative.map(|opening| opening.opening.as_str()))
                .collect(),
            local_pickup_facts,
            items: Vec::new(),
            unavailable_pickups: origin
                .accepted
                .possessions
                .iter()
                .map(|item| item.name.as_str())
                .chain(
                    origin
                        .accepted
                        .locations
                        .iter()
                        .map(|place| place.name.as_str()),
                )
                .chain(
                    origin
                        .accepted
                        .characters
                        .iter()
                        .map(|actor| actor.name.as_str()),
                )
                .flat_map(words)
                .map(|word| noun_key(&word).to_owned())
                .collect(),
        };
        if let Some(loan) = &loan {
            loan.add_world(&mut world, &names);
        }
        if let Some(origin) = &self.seed.initial_world {
            let prefix = self
                .seed
                .id
                .strip_prefix("world-")
                .ok_or(Error::CorruptHistory)?;
            for (index, possession) in origin.accepted.possessions.iter().enumerate() {
                let item_id = format!("i-{prefix}-{index}");
                if self
                    .state
                    .items
                    .get(&item_id)
                    .is_some_and(|item| item.quantity > 0 && item.owner == *player)
                {
                    world.items.push(possession.name.clone());
                }
            }
        }
        if recipe.pickup() {
            world.items.extend(
                state
                    .custody
                    .iter()
                    .filter(|item| item.holder_id == *player && item.quantity > 0)
                    .map(|item| item.display_name.clone()),
            );
        }
        let input = words(text).collect::<Vec<_>>();
        let mut turn = GameplayTurn::dialogue(text, &input, recipe);

        let checked_rules = origin.creator_rules.as_ref().filter(|rules| {
            recipe.goal_checked_actions()
                && rules
                    .stats
                    .iter()
                    .any(|stat| stat.changes.iter().any(|change| change.action.is_some()))
        });
        if let Some(rules) = checked_rules {
            if resolve_goal_checked_action(
                rules, state, origin, &names, &world, text, source, &mut turn,
            ) {
                if recipe.portable_handoffs() {
                    handoff::apply(self, speaker, audience, source, &mut turn);
                }
                return Ok(turn);
            }
        }
        // Without a separate checked deed, a change of goal has its own turn.
        if recipe.explicit_play_intent()
            && (input.iter().take(4).any(|w| w == "goal")
                || recipe.open_cooperation() && input.iter().take(3).any(|w| w == "next"))
            && resolve_player_goal(state, &names, &world, text, &input, source, &mut turn)
        {
            return Ok(turn);
        }
        // A named Studio instrument has authored uses and a keeper. Give that
        // trial its own reading before general comparison or scene narration.
        if recipe.checked_title_tools()
            && practical::declared_title_turn(
                state, origin, &names, &world, text, source, &mut turn,
            )
        {
            if recipe.assess_checked_practical() {
                advancement::assess_checked_practical(self, state, audience, source, &mut turn);
            }
            return Ok(turn);
        }
        if recipe.scene_account() {
            let here = origin
                .accepted
                .locations
                .iter()
                .enumerate()
                .find(|(index, _)| names.location == format!("l-{prefix}-{index}"));
            if let Some((index, place)) = here {
                let scene = alternative
                    .filter(|_| index == usize::from(origin.accepted.player_location))
                    .map_or(place.description.as_str(), |opening| {
                        opening.opening.as_str()
                    });
                // Only consult authored facts everyone is entitled to know. A
                // private confidence or a persona description is not scenery.
                let public = origin
                    .accepted
                    .facts
                    .iter()
                    .filter(|fact| fact.known_by.len() == origin.accepted.characters.len() + 1)
                    .map(|fact| fact.text.as_str());
                if let Some(reply) = scene_account::answer(text, scene, public, recipe) {
                    // A speaker who participated at the requested position can cite
                    // that completed setup. A public sightline alone cannot grant it.
                    let account = recipe
                        .situated_requests()
                        .then(|| practical::sight_account(state, &names, &input))
                        .flatten();
                    let reply = account
                        .as_ref()
                        .map_or(reply, |(finding, _)| finding.clone());
                    turn.quiet_rules = true;
                    turn.read_only = true;
                    turn.ending_text = None;
                    turn.record(
                        CreatorGameplayKind::Lead,
                        "Scene observation",
                        &reply,
                        source,
                        None,
                    );
                    if let Some((_, basis)) = account {
                        turn.effects.last_mut().unwrap().conduct = Some(conduct::Conduct {
                            kind: conduct::ConductKind::AccountRecalled,
                            observer: names.listener.into(),
                            basis,
                            account: None,
                            goal: None,
                        });
                    }
                    turn.reply = Some(reply);
                    return Ok(turn);
                }
            }
        }
        // A follow-up on a witnessed setup already has an instrument and a
        // witness. Resolve it before starting a new field investigation.
        if (recipe.comparative_trials() || recipe.positioned_trials())
            && practical::compare(state, origin, &names, &world, text, source, &mut turn)
        {
            return Ok(turn);
        }
        if recipe.player_methods()
            && field_comparison::resolve(
                state, origin, &names, &world, text, &input, source, &mut turn,
            )
        {
            return Ok(turn);
        }
        if recipe.comparisons()
            && comparison::resolve(
                state, origin, &names, &world, text, &input, source, &mut turn,
            )
        {
            return Ok(turn);
        }
        if let Some(rules) = &origin.creator_rules {
            if recipe.field_studies()
                && field_studies::resolve(
                    rules, state, origin, &names, &world, text, &input, source, &mut turn,
                )
            {
                return Ok(turn);
            }
            if resolve_checked_change(rules, state, origin, &names, text, source, &mut turn) {
                if recipe.portable_handoffs() {
                    handoff::apply(self, speaker, audience, source, &mut turn);
                }
                return Ok(turn);
            }
        }

        if recipe.practical_methods()
            && practical::resolve(state, origin, &names, &world, text, source, &mut turn)
        {
            return Ok(turn);
        }
        if recipe.open_experiments()
            && field_studies::consult(
                state, origin, &names, &world, text, &input, source, &mut turn,
            )
        {
            return Ok(turn);
        }
        if recipe.arrangements()
            && arrangement::resolve(
                self, state, &names, &mut turn, origin, &world, text, &input, source,
            )
        {
            return Ok(turn);
        }

        if recipe.negotiation()
            && correspondence::resolve(
                self, state, &names, &mut turn, origin, &world, text, &input, source,
            )
        {
            return Ok(turn);
        }

        if !recipe.first() && (starts(&input, &["i", "tell"]) || starts(&input, &["i", "report"])) {
            if recipe.shared_placement()
                && coordination::report_move(state, &names, &mut turn, &input, source)
            {
                return Ok(turn);
            }
            turn.quiet_rules = true;
            turn.ending_text = None;
            turn.reply = Some(
                "I hear your account. If we need to verify it, we can ask someone who was there."
                    .into(),
            );
            return Ok(turn);
        }

        if recipe.arrangements() {
            let prefix = format!("Character {}: ", names.speaker_name);
            let persona = speaker_facts
                .values()
                .find_map(|fact| fact.proposition.strip_prefix(&prefix));
            if practice::resolve(
                state, &names, &world, persona, text, &input, &mut turn, source,
            ) {
                return Ok(turn);
            }
        }

        if resolve_player_goal(state, &names, &world, text, &input, source, &mut turn) {
            return Ok(turn);
        }
        if loan
            .as_ref()
            .is_some_and(|loan| loan.interact(state, &names, text, &mut turn, source))
        {
            return Ok(turn);
        }
        let first = clauses(text).next().unwrap_or(text);
        let first_words = words(first).collect::<Vec<_>>();
        let open_inquiry = recipe.cooperation()
            && coordination::open_question(&first_words, first, recipe)
            && !coordination::invites_agreement(&first_words, recipe);
        if recipe.cooperation() {
            let scene_id = &self.state.actors[speaker].location;
            let scene_label = scene_id
                .rsplit_once('-')
                .and_then(|(_, index)| index.parse::<usize>().ok())
                .and_then(|index| origin.accepted.locations.get(index))
                .map_or(scene_id.as_str(), |location| location.name.as_str());
            let can_act = state.ending.as_ref().is_none_or(|ending| {
                state.goal.as_ref().is_some_and(|goal| {
                    goal.status == CreatorGoalStatus::Active && goal.source > ending.source
                })
            });
            if coordination::resolve(
                state,
                &names,
                &mut turn,
                &world,
                origin,
                prefix,
                scene_id,
                scene_label,
                text,
                &input,
                source,
                can_act,
            ) {
                return Ok(turn);
            }
            if open_inquiry {
                turn.quiet_rules = !recipe.shared_placement() || has(&first_words, "if");
                turn.ending_text = None;
            }
        }
        let direct_handback = direct_handback_subject(&input, recipe).filter(|&object| {
            let target = object.join(" ");
            matches!(target.as_str(), "it" | "them")
                || matches!(object, [noun] if world.contains(noun_key(noun)))
                || world.items.iter().any(|name| target == name.to_lowercase())
                || state.custody.iter().any(|item| {
                    item.witness == speaker
                        && (target == item.subject || target == item.display_name.to_lowercase())
                })
        });
        let scoped = (!open_inquiry && recipe.scoped_return())
            .then(|| requested_reserve_clause(text, names.speaker_name, recipe))
            .flatten();
        let old_request =
            !recipe.scoped_return() && !open_inquiry && request_for_return(&input, text, recipe);
        let requested = direct_handback
            .or(scoped.as_deref())
            .or_else(|| old_request.then_some(input.as_slice()));
        if let Some(handback) = requested {
            if returned(state, &names, None, handback, &mut turn, source) {
                turn.input_kind = CreatorInputKind::Mixed;
                turn.quiet_rules = true;
                turn.ending_text = None;
            } else {
                turn.setback(
                    "I don't have a matching reserve to return. Which item do you mean?",
                    source,
                );
            }
            return Ok(turn);
        }
        if recipe.physical_access()
            && barriers::inquire(state, &names, &world, text, &input, &mut turn, source)
        {
            return Ok(turn);
        }
        if text.trim_end().ends_with('?') {
            let holding = state.custody.iter().find(|item| {
                let witnessed = if recipe.witnessed_custody() {
                    // A keeper's name alone omits actual bystanders. Do not
                    // expose a later private transfer to earlier witnesses, or
                    // include new listeners in a private readback.
                    self.records.iter().rev().filter_map(CanonicalRecord::receipt)
                        .flat_map(|receipt| receipt.events())
                        .find(|event| event.sequence() == item.source)
                        .is_some_and(|event| {
                            event.witnesses().contains(speaker)
                                && audience.is_subset(event.witnesses())
                        })
                } else if recipe.first() {
                    (item.supplier_id == player.as_str() || item.holder_id == player.as_str())
                        && (item.supplier_id == speaker || item.holder_id == speaker)
                } else {
                    item.witness == speaker
                };
                witnessed && input.iter().any(|word| noun_key(word) == item.subject)
            });
            if let Some(item) =
                holding.filter(|_| !recipe.custody_topics() || asks_about_custody(&input))
            {
                let detail = if recipe.first() {
                    format!(
                        "{} has the {} reserve. {}",
                        item.holder, item.subject, item.allocation
                    )
                } else if recipe.current() && item.holder_id == *player {
                    format!(
                        "You have the reserved {}. {}.",
                        item.display_name, item.allocation
                    )
                } else {
                    format!(
                        "{} has the reserved {}. {}.",
                        item.holder,
                        if recipe == CreatorRecipe::GroundedV3 {
                            &item.name
                        } else {
                            &item.display_name
                        },
                        item.allocation
                    )
                };
                turn.record(
                    CreatorGameplayKind::Lead,
                    "Known custody",
                    &detail,
                    source,
                    None,
                );
                // Only the new recipes checked every listener against the
                // original event. Do not create a source link on older claims.
                if recipe.witnessed_custody() {
                    if let Some(answer) = turn.effects.last_mut() {
                        answer.custody_source = Some(item.source);
                    }
                }
                turn.reply = Some(
                    if (recipe.witnessed_custody() || recipe.spoken_custody()) && item.allocation == "Available" {
                        if item.holder_id == speaker {
                            format!(
                                "I have the {}. You can ask me for it back.",
                                item.display_name
                            )
                        } else if item.holder_id == *player {
                            format!("You have the {}.", item.display_name)
                        } else {
                            format!("{} has the {}.", item.holder, item.display_name)
                        }
                    } else {
                        detail
                    },
                );
                return Ok(turn);
            }
            if let Some(work) = state
                .work
                .iter()
                .filter(|work| {
                    work.listener == speaker && input.iter().any(|word| noun_key(word) == work.name)
                })
                .max_by_key(|work| work.source)
            {
                turn.record(
                    CreatorGameplayKind::Lead,
                    "Known condition",
                    &work.condition,
                    source,
                    None,
                );
                turn.reply = Some(work.condition.clone());
                return Ok(turn);
            }
        }

        let invites_consent = ["agree", "deal", "trade", "promise", "offer"]
            .iter()
            .any(|word| has(&input, word));
        let proposal_input = if recipe.cooperation() {
            coordination::invites_agreement(&first_words, recipe)
                || (!open_inquiry
                    && invites_consent
                    && if recipe.guidance() {
                        coordination::offers_action(&first_words, recipe)
                    } else {
                        future_or_conditional(&first_words)
                    })
        } else {
            (future_or_conditional(&input) || starts(&input, &["let", "s"]))
                && (invites_consent || (has(&input, "if") && has(&input, "you")))
        };
        if state.ending.as_ref().is_some_and(|ending| {
            state.goal.as_ref().is_none_or(|goal| {
                goal.status == CreatorGoalStatus::Completed
                    || !recipe.first() && goal.source <= ending.source
            })
        }) {
            // An inherited ending stays in the record while ordinary discussion
            // remains available. A new pursuit is required to resume work.
            if recipe.first()
                || proposal_input
                || first_action_clause(text, recipe).is_some()
                || starts(&input, &["may", "we", "continue"])
            {
                return Err(Error::Rule);
            }
            turn.quiet_rules = true;
            turn.ending_text = None;
            return Ok(turn);
        }
        if proposal_input {
            turn.quiet_rules = true;
            turn.ending_text = None;
            proposal(
                state,
                &names,
                first,
                &first_words,
                &world,
                &mut turn,
                source,
            );
            return Ok(turn);
        }

        let reference = agreement_index(state, speaker)
            .and_then(|index| state.agreements[index].action.as_ref())
            .or_else(|| state.goal.as_ref().and_then(|goal| goal.action.as_ref()))
            .cloned();
        if let Some((clause, action_words)) = first_action_clause(text, recipe) {
            turn.input_kind = if clause.trim() == text.trim() {
                CreatorInputKind::Action
            } else {
                CreatorInputKind::Mixed
            };
            if direct_tokens(&action_words)
                .first()
                .is_some_and(|word| word == "return")
            {
                let subject = parse_action(&action_words, &world, reference.as_ref(), recipe)
                    .map(|action| action.subject);
                if returned(
                    state,
                    &names,
                    subject.as_deref(),
                    &action_words,
                    &mut turn,
                    source,
                ) {
                    turn.quiet_rules = true;
                } else {
                    turn.setback(
                        "I don't have a matching reserve to return. Which item do you mean?",
                        source,
                    );
                }
                return Ok(turn);
            }
            // A Studio world can have a local lock without enabling the
            // inventory system. Consult the same shared constraints for
            // resistance only. Don't grant tools or introduce new work.
            if recipe.scoped_exclusions() && !recipe.physical_access() {
                if let Some((verb, args)) = direct_tokens(&action_words).split_first() {
                    if barriers::verb(verb) == Some(Work::Open) {
                        world.local_pickup_facts.get_or_insert_with(local_facts);
                        if let Some(reason) = barriers::action(Work::Open, args, &world, reference.as_ref())
                            .and_then(|a| barriers::resistance(state, &names, &world, &a))
                        {
                            turn.social_reply = true;
                            turn.setback(&reason, source);
                            return Ok(turn);
                        }
                    }
                }
            }
            if let Some(action) = parse_action(&action_words, &world, reference.as_ref(), recipe) {
                if loan
                    .as_ref()
                    .is_none_or(|loan| loan.guard_action(state, &names, &action, &mut turn, source))
                {
                    perform(state, &names, &world, &action, clause, &mut turn, source);
                }
            } else if let Some(method) = ToolUse::parse(&action_words, recipe) {
                turn.setback(&method.limit(&world), source);
            } else if let Some((target, _)) = direct_tokens(&action_words)
                .split_first()
                .filter(|(verb, _)| Work::parse_for(verb, recipe) == Some(Work::Stabilize))
                .and_then(|(_, arguments)| stabilization(arguments, &world))
            {
                turn.setback(&format!("You're trying to steady the {target}. What can you use as a support that you have with you?"), source);
            } else if direct_tokens(&action_words)
                .first()
                .is_some_and(|verb| Work::parse_for(verb, recipe) == Some(Work::Pickup))
            {
                turn.setback(
                    "Which loose item within reach do you want to pick up?",
                    source,
                );
            } else {
                turn.setback("We need to identify what you're working with before you can do that. What is available here?", source);
            }
            return Ok(turn);
        }

        if recipe.current()
            && !text.contains('?')
            && !future_or_conditional(&input)
            && !negated(&input, recipe)
        {
            if let Some(target) = unknown_attempt(&input, &world) {
                turn.input_kind = CreatorInputKind::Action;
                turn.setback(&format!("I can see you're trying to work on the {target}. Tell me what you have to work with and what change you'd like to make."), source);
                return Ok(turn);
            }
        }

        // A signed-off farewell is already spoken. A future detail in
        // the next clause cannot perform work or undo that dialogue.
        let farewell = recipe.scoped_trial()
            && turn.ending_text.is_some()
            && (starts(&first_words, &["goodbye"]) || starts(&first_words, &["farewell"]))
            && !open_inquiry
            && !negated(&input, recipe);
        if future_or_conditional(&input) && !farewell {
            turn.ending_text = None;
        }
        if let Some(agreement) =
            agreement_index(state, speaker).map(|index| &state.agreements[index])
        {
            if has(&input, "agree") || has(&input, "promise") || has(&input, "deal") {
                turn.reply = Some(format!(
                    "I remember what we agreed: {}. Your part is still open.",
                    agreement.terms
                ));
            }
        }
        Ok(turn)
    }
}
