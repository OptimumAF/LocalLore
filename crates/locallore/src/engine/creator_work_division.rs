//! A character may undertake their share of a job. Asking somebody and
//! hearing that person's answer are separate witnessed events.
use super::*;
use crate::engine::creator_scene_position::view_checks::{
    address_scene_condition, asks_about_scene_condition, continues_scene_wait,
    releases_scene_condition,
};

#[path = "creator_account_language.rs"]
mod account_language;
#[path = "creator_object_language.rs"]
mod object_language;
#[path = "creator_object_evidence.rs"]
mod object_evidence;

/// A claim describes a single disputed question. A recipient, a holder
/// and an owner are independent roles, even when the names coincide.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ObjectClaim {
    teller: String,
    object: String,
    fact: ObjectFact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ObjectFact {
    Transfer { from: String, to: String },
    Holder(String),
    Owner(String),
    Action { actor: String, verb: String },
}

#[path = "creator_account_history.rs"]
mod account_history;

/// The voice may choose a response. It never selects a side or supplies
/// evidence. Rebuild every supporting link from the accepted dialogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountComparison {
    pub title: &'static str,
    pub lines: [String; 2],
    pub sources: Vec<u64>,
}

impl Engine {
    pub(crate) fn account_comparison(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        original: &str,
    ) -> Option<AccountComparison> {
        if !audience.contains(speaker) || original.trim().is_empty() {
            return None;
        }
        account_history::resolve(self, speaker, audience, original, None)
    }
}

impl AccountComparison {
    fn accepts(&self, line: &str, proposed: Option<u64>, current: u64) -> bool {
        self.sources.first().copied() == proposed
            && self.sources.iter().enumerate().all(|(i, &id)| {
                id != 0 && id < current && !self.sources[..i].contains(&id)
            })
            && self.lines.iter().any(|allowed| allowed == line)
            && !line.trim().is_empty()
            && line.len() <= 320
            && !line.chars().any(char::is_control)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedDutyAccount {
    pub helper: String,
    pub asks_terms: bool,
    /// A single scoped report or question, including a resolved follow-up.
    pub specific_action: bool,
    pub receipt: Option<(u64, String)>,
    /// Approved perspectives on a performance or a player's statement.
    pub alternatives: Option<[String; 2]>,
    pub witnessed: bool,
    /// Exact alternatives when the current audience has no matching account.
    pub unconfirmed: Option<[String; 2]>,
}

impl NamedDutyAccount {
    fn accepts(&self, source: Option<u64>, line: &str) -> bool {
        if let Some(lines) = &self.alternatives {
            if self.receipt.as_ref().map(|(id, _)| *id) != source { return false; }
            if lines.iter().any(|allowed| allowed == line) { return true; }
            // Saves made before perspective replies could quote a shared
            // performance verbatim. A player's report has no such quote.
            if !self.witnessed { return false; }
        }
        match &self.receipt {
            Some((prior, answer)) => source == Some(*prior)
                && line.strip_suffix(&format!("“{answer}”")).is_some_and(|intro| {
                    let who = intro.trim_end_matches([',', ':', ' ']);
                    who == format!("{} said", self.helper) || who == format!("I heard {} say", self.helper)
                }),
            None => source.is_none() && self.unconfirmed.as_ref().map_or_else(
                || unknown_account(line),
                |options| options.iter().any(|option| option == line),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DutyQuestion {
    Direction,
    Witness,
    Action,
    Source,
}

impl DutyQuestion {
    fn replies(self, name: &str, group: bool) -> [String; 2] {
        if group {
            return ["I can’t answer that here.".into(), "I’d leave that for another conversation.".into()];
        }
        match self {
            Self::Direction => [
                format!("I’m not sure which way. I’d ask {name}."),
                "I can’t say which way.".into(),
            ],
            Self::Witness => [
                "I can’t say I saw that.".into(),
                "I didn’t see that myself.".into(),
            ],
            Self::Action => [
                format!("I’m not sure. I’d ask {name}."),
                "I can’t say for sure.".into(),
            ],
            Self::Source => [
                "I don’t have a source for that.".into(),
                "I haven’t heard anything definite.".into(),
            ],
        }
    }

    // None means an unrelated task. Stop on a plausible but ambiguous
    // match rather than quoting an older performance as the latest one.
    fn match_task(self, verb: &str, object: &str, role: &WorkDivisionView) -> Option<bool> {
        let task = normalized(Engine::work_action_for_helper(&role.helper_task, &role.helper));
        let (action, rest) = task.split_once(' ')?;
        let turning = matches!(verb, "turn" | "rotate") && matches!(action, "turn" | "rotate");
        if verb != action && !turning { return None; }
        let target = rest.strip_prefix("the ").or_else(|| rest.strip_prefix("a "))
            .or_else(|| rest.strip_prefix("an ")).unwrap_or(rest);
        let tail = target.strip_prefix(object)?;
        if tail.is_empty() {
            return Some(!matches!(self, Self::Direction));
        }
        let destination = tail.strip_prefix(' ')?;
        if !turning && !matches!(verb, "move" | "point" | "face" | "orient") {
            return Some(verb == "hold" && matches!(destination, "steady" | "still" | "upright"));
        }
        let parts = destination.split_whitespace().collect::<Vec<_>>();
        Some(matches!(parts.as_slice(),
            ["toward" | "towards" | "to", place @ ..] if !place.is_empty()
                && !place.iter().any(|w| matches!(*w, "and" | "or" | "then" | "but" | "instead"))
        ) || matches!(parts.as_slice(),
            ["left" | "right" | "up" | "down" | "clockwise" | "counterclockwise"]
            | ["my" | "your", "way"]
        ))
    }
}

// Only shared speech establishes hearsay. A name in a question, an action
// description and the narrator's text carry no such authority.
#[derive(Debug, PartialEq, Eq)]
struct DutyTopic<'a> {
    helper: &'a str,
    supplied_name: String,
    verb: &'static str,
    object: String,
    kind: DutyQuestion,
}

fn duty_body<'a>(text: &'a str, speaker: &str) -> Option<&'a str> {
    let body = if let Some((body, address)) = text.split_once(',') {
        if address.trim().eq_ignore_ascii_case(speaker)
            || speaker.split_whitespace().next().is_some_and(|first| address.trim().eq_ignore_ascii_case(first))
        {
            body.trim()
        } else {
            after_helper_name(text, speaker)?.trim()
        }
    } else {
        text
    };
    body.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\'' | '’')).then_some(body)
}

fn duty_verb(word: &str) -> Option<(&'static str, &'static str)> {
    const FORMS: &[(&str, &str)] = &[
        ("turn", "turned"), ("rotate", "rotated"), ("move", "moved"),
        ("point", "pointed"), ("face", "faced"), ("orient", "oriented"),
        ("lift", "lifted"), ("inspect", "inspected"), ("check", "checked"),
        ("hold", "held"), ("show", "showed"), ("fold", "folded"),
        ("open", "opened"), ("close", "closed"),
    ];
    FORMS.iter().copied().find(|(base, past)| word == *base || word == *past)
}

impl<'a> DutyTopic<'a> {
    fn parse(
        text: &str,
        speaker: &str,
        names: impl Iterator<Item = &'a str>,
    ) -> Option<Self> {
        let body = duty_body(text.trim(), speaker)?;
        let lower = body.to_lowercase();
        let tokens = lower.split_whitespace().collect::<Vec<_>>();
        let (kind, rest, past) = match tokens.as_slice() {
            ["which" | "what", "way" | "direction", "did", rest @ ..] =>
                (DutyQuestion::Direction, rest, false),
            ["did", "you", "actually" | "really" | "personally", "see" | "watch" | "witness", rest @ ..]
            | ["did", "you", "see" | "watch" | "witness", rest @ ..] =>
                (DutyQuestion::Witness, rest.strip_suffix(&["yourself"]).unwrap_or(rest), false),
            ["were", "you", "there", "when", rest @ ..] => (DutyQuestion::Witness, rest, true),
            ["did", rest @ ..] => (DutyQuestion::Action, rest, false),
            ["i", "saw" | "watched", rest @ ..] => (DutyQuestion::Source, rest, false),
            ["i", "heard", "that", rest @ ..] | ["i", "heard", rest @ ..]
            | ["i", "was", "told", "that", rest @ ..] | ["i", "was", "told", rest @ ..] =>
                (DutyQuestion::Source, rest, true),
            rest => (DutyQuestion::Source, rest, true),
        };
        let at = rest.iter().position(|term| duty_verb(term).is_some())?;
        let (subject, action) = rest.split_at(at);
        let (verb, inflected) = duty_verb(action[0])?;
        if action[0] != if past { inflected } else { verb } { return None; }
        let subject = match subject {
            [name @ .., "told", "me", "that", "she" | "he" | "they"]
            | [name @ .., "told", "me", "she" | "he" | "they"]
            | [name @ .., "said", "that", "she" | "he" | "they"]
            | [name @ .., "said", "she" | "he" | "they"]
                if kind == DutyQuestion::Source && past => name,
            _ => subject.strip_suffix(&["actually"]).unwrap_or(subject),
        };
        let [_, "the" | "a" | "an", object @ ..] = action else { return None };
        // A proposed direction is not evidence. Look up the action itself.
        let directional = matches!(verb, "turn" | "rotate" | "move" | "point" | "face" | "orient");
        let object = match object {
            [target @ .., "left" | "right" | "clockwise" | "counterclockwise"]
            | [target @ .., "toward" | "towards" | "to", "me" | "you"]
                if directional => target,
            _ => object,
        };
        if subject.is_empty() || matches!(subject[0], "you" | "i" | "they" | "he" | "she")
            || kind == DutyQuestion::Direction && !directional
            || !(1..=3).contains(&object.len())
            || object.iter().any(|word| matches!(*word,
                "and" | "then" | "but" | "or" | "if" | "when" | "before" | "after" | "for"
                | "over" | "toward" | "towards" | "to" | "in" | "on" | "at" | "with" | "now" | "again"
                | "i" | "you" | "it" | "thing" | "one" | "other" | "please" | "instead"
                | "unless" | "maybe" | "probably" | "perhaps" | "not" | "never" | "yet" | "today" | "yesterday"))
        {
            return None;
        }
        let mut helpers = names.filter(|person| {
            let full = person.to_lowercase();
            full.split_whitespace().eq(subject.iter().copied())
                || subject.len() == 1 && full.split_whitespace().next() == Some(subject[0])
        });
        let helper = helpers.next()?;
        if helpers.next().is_some() || helper == speaker { return None; }
        let supplied_name = helper.split_whitespace().take(subject.len()).collect::<Vec<_>>().join(" ");
        Some(Self { helper, supplied_name, verb, object: object.join(" "), kind })
    }

    fn matches_report(&self, report: &Self) -> bool {
        report.kind == DutyQuestion::Source && self.helper == report.helper && self.object == report.object
            && (self.verb == report.verb || matches!((self.verb, report.verb), ("turn", "rotate") | ("rotate", "turn")))
    }

    fn witnessed<'b>(
        &self,
        player: &str,
        audience: &BTreeSet<String>,
        history: impl Iterator<Item = (&'b WorkDivisionView, &'b BTreeSet<String>)>,
    ) -> NamedDutyAccount {
        // A private repetition cannot mask an earlier shared performance.
        let receipt = history
            .filter(|(_, seen)| seen.contains(player) && audience.is_subset(seen))
            .map(|(entry, _)| entry)
            .filter(|entry| entry.step == "perform" && entry.speaker == self.helper && entry.helper == self.helper)
            .find_map(|entry| self.kind.match_task(self.verb, &self.object, entry).map(|exact| (entry, exact)))
            .and_then(|(entry, exact)| (exact && !entry.answer.is_empty()).then_some(entry))
            .map(|entry| (entry.source, entry.answer.clone()));
        let alternatives = receipt.as_ref().map(|(_, answer)| [
            // Name the object instead of affirming a direction supplied by the player.
            format!("I saw what {} did with the {}. {} said, “{answer}”", self.supplied_name, self.object, self.helper),
            format!("I was there. I heard {} say, “{answer}”", self.helper),
        ]);
        let unconfirmed = receipt.is_none().then(|| self.kind.replies(&self.supplied_name, audience.len() > 1));
        NamedDutyAccount {
            helper: if receipt.is_some() { self.helper.to_owned() } else { self.supplied_name.clone() },
            asks_terms: false,
            specific_action: true,
            witnessed: receipt.is_some(),
            receipt,
            alternatives,
            unconfirmed,
        }
    }

    fn reported(
        &self, source: u64, statement: &str, overheard: Option<&str>, group: bool, brief: bool,
    ) -> NamedDutyAccount {
        // A shared report is safe to cite in a group. Don't disclose or deny
        // anything a smaller audience might also have witnessed.
        let alternatives = match (overheard, group, brief) {
            (Some(who), _, true) => [
                format!("I heard you tell {who}."),
                format!("I was listening when you told {who}."),
            ],
            (Some(who), _, false) => [
                format!("I heard you tell {who}, “{statement}”"),
                format!("When you spoke to {who}, you said, “{statement}”"),
            ],
            (None, true, true) => [
                "That’s what you told us.".into(),
                "I’m going by what you said here.".into(),
            ],
            (None, true, false) => [
                format!("You told us, “{statement}”"),
                format!("What I heard you say was, “{statement}”"),
            ],
            (None, false, true) => [
                "You told me. I didn’t see it myself.".into(),
                "I only have your word for it.".into(),
            ],
            (None, false, false) => [
                format!("I didn’t see it myself. You told me, “{statement}”"),
                format!("I only know what you told me. You said, “{statement}”"),
            ],
        };
        NamedDutyAccount {
            helper: self.supplied_name.clone(),
            asks_terms: false,
            specific_action: true,
            witnessed: false,
            receipt: Some((source, statement.into())),
            alternatives: Some(alternatives),
            unconfirmed: None,
        }
    }

    fn acknowledge(&self) -> NamedDutyAccount {
        NamedDutyAccount {
            helper: self.supplied_name.clone(),
            asks_terms: false,
            specific_action: true,
            witnessed: false,
            receipt: None,
            alternatives: Some([
                format!("That’s your side of it. I’d like to hear {}’s, too.", self.supplied_name),
                format!("I hear you. I’d still like to ask {} about it.", self.supplied_name),
            ]),
            unconfirmed: None,
        }
    }
}

fn duty_followup(question: &str, speaker: &str) -> Option<DutyQuestion> {
    let text = duty_body(question, speaker)?.to_lowercase();
    match text.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["who", "told", "you"] | ["who", "told", "you", "that" | "this"]
        | ["who", "told", "you", "about", "it" | "that"]
        | ["how", "do" | "would", "you", "know"] | ["how", "do", "you", "know", "that"]
        | ["where", "did", "you", "hear", "that"] | ["who", "did", "you", "hear", "that", "from"]
        | ["what’s" | "what's", "your", "source"] => Some(DutyQuestion::Source),
        ["did", "you", rest @ ..] if matches!(rest.strip_prefix(&["actually"]).unwrap_or(rest),
            ["see" | "watch" | "witness", "that" | "it", "yourself"]
            | ["see" | "watch" | "witness", "that" | "it"]
            | ["see" | "watch" | "witness", "that" | "it", "or", "did", "someone" | "somebody", "tell", "you"]
            | ["see" | "watch" | "witness", "that" | "it", "yourself", "or", "did", "someone" | "somebody", "tell", "you"]
        ) => Some(DutyQuestion::Witness),
        ["which", "way", "did", "she" | "he" | "they", "turn" | "rotate", "it"]
        | ["which", "way"] => Some(DutyQuestion::Direction),
        _ => None,
    }
}

fn supposes_waiting(question: &[String], recipe: CreatorRecipe) -> bool {
    question.first().is_some_and(|word| {
        matches!(word.as_str(), "what" | "would" | "how")
            || recipe.player_wait_questions() && word == "could"
    }) && question.windows(3).any(|part| {
        part[0] == "if"
            && (matches!(part[1].as_str(), "you" | "we")
                || recipe.player_wait_questions() && part[1] == "i")
            && matches!(part[2].as_str(), "wait" | "waited" | "paused")
    })
}

fn asks_waiting_hypothetical(draft: &str, speaker: &str, recipe: CreatorRecipe) -> bool {
    let Some(body) = draft.trim().strip_suffix('?') else {
        return false;
    };
    if body.contains(['?', '.', '!', ';', '\n', '"', '“', '”']) {
        return false;
    }
    let question = after_helper_name(body, speaker).unwrap_or(body);
    supposes_waiting(&words(question).collect::<Vec<_>>(), recipe)
}

fn after_helper_name<'a>(text: &'a str, speaker: &str) -> Option<&'a str> {
    let (name, rest) = text.split_once(',')?;
    let first = speaker.split_whitespace().next()?;
    (name.trim().eq_ignore_ascii_case(speaker) || name.trim().eq_ignore_ascii_case(first))
        .then_some(rest)
}

// A name can address the same helper during an informational detour.
// Keep the entire question under the ordinary aside checks. A second
// clause could revise the job or tell the helper to start or stand down.
fn addressed_work_aside(text: &str, helper: &str) -> bool {
    let Some(rest) = after_helper_name(text, helper) else { return false; };
    let Some(body) = rest.trim().strip_suffix('?') else { return false; };
    if text.contains(['\n', '\r']) || !body.chars().all(|ch| ch.is_alphanumeric() || ch == ' ') {
        return false;
    }
    let mut terms = words(body);
    matches!(
        terms.next().as_deref(),
        Some("who" | "whose" | "what" | "where" | "when" | "which" | "why" | "how")
    ) && !terms.any(|term| matches!(term.as_str(),
        "and" | "or" | "then" | "but" | "instead" | "please" | "wait" | "start" | "resume" | "hold" | "pause"
    )) && super::open_episode::expression::direct_aside(rest.trim())
}

pub(crate) const DUTY_EVENT: &str = "Duty awaits event";
pub(crate) const DUTY_EVENT_RELEASED: &str = "Duty event condition released";
#[path = "creator_relay.rs"]
mod relay;
#[path = "creator_trial_sightings.rs"]
mod sightings;
pub use sightings::TrialSighting;
#[path = "creator_shift.rs"]
mod shift;
pub use relay::RelayView;
pub use shift::ShiftView;
pub(in crate::engine) use shift::{departure_checkpoint, stays_on_post};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reading {
    // Older agreements retain the travel semantics saved in their original request.
    #[serde(default)]
    honor_visit_terms: bool,
    #[serde(default)]
    checked_floor: bool,
    #[serde(default)]
    checked_addressee: bool,
    #[serde(default)]
    confirm_mutual_condition: bool,
    #[serde(default)]
    observation_prompt: bool,
    #[serde(default)]
    helper_observation: bool,
    // Extended observation syntax must be explicit on the saved request.
    #[serde(default)]
    comparison_details: bool,
    #[serde(default)]
    omits_brief_duration: bool,
    step: String,
    helper_task: Option<String>,
    player_task: Option<String>,
    recipient: Option<String>,
    source: Option<u64>,
    choice: Option<String>,
    observation: Option<String>,
    reference_trial: Option<u64>,
    reference_from: Option<u64>,
    #[serde(default)]
    records_player_motion: bool,
    #[serde(default)]
    paired_gesture: bool,
    #[serde(default)]
    coordinated_cue: bool,
}

impl Reading {
    pub(super) fn compares_accounts(&self) -> bool {
        self.step == "compare_accounts"
    }

    pub(super) fn named_account(&self) -> bool {
        self.step == "named_account"
    }

    pub(super) fn player_signal_pause(&self, original: &str) -> bool {
        self.step == "pause" && self.source.is_some()
            && Engine::player_signal(&normalized(original)).is_some()
    }

    // A permission question can also be a paired proposal. Admit only
    // the original two clauses, never speech on the recipient's behalf.
    pub(super) fn paired_delegation(&self, original: &str) -> bool {
        let (Some(helper), Some(player), Some(name)) = (
            &self.helper_task, &self.player_task, &self.recipient,
        ) else {
            return false;
        };
        self.source.is_none()
            && Engine::delegated_role(helper, name).is_some()
            && Engine::simultaneous_work(original.trim_end_matches('?')).is_some_and(|(request, act)| {
                request.ends_with(helper) && act == player
            })
    }

    pub(super) fn reading_assignment(&self, original: &str) -> bool {
        self.source.is_none() && self.recipient.is_none()
            && Engine::reading_roles(original).is_some_and(|(task, own, _)| {
                self.helper_task.as_deref() == Some(task) && self.player_task.as_deref() == Some(own)
            })
    }

    pub(super) fn records_player_motion(&self) -> bool {
        self.paired_gesture || self.coordinated_cue
            || self.records_player_motion && self.observation.is_some()
    }
}

/// A witnessed suggestion we retain as a candidate for a later trial.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrialReference {
    pub proposed_at: u64,
    pub earlier_trial: u64,
    pub surface: String,
    target: String,
}

/// A proposal for a third person, before anyone accepts work. Not a receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposedDivision {
    pub performer: String,
    pub task: String,
    pub player: String,
    pub ask_first: bool,
}

impl ProposedDivision {
    pub fn request(&self) -> Option<String> {
        self.ask_first.then(|| format!("ask {} to {}", self.performer, self.task))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WorkDivisionView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelayView>,
    /// Only set on the current interpretation view, never on saved receipts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay_intent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<ShiftView>,
    pub source: u64,
    pub origin: u64,
    pub step: String,
    pub speaker: String,
    pub helper: String,
    pub helper_task: String,
    pub player_task: String,
    pub answer: String,
    pub recipient: Option<String>,
    pub recipient_location: Option<String>,
    pub recipient_here: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_reference: Option<TrialReference>,
}

fn work_terms(text: &str) -> Vec<String> {
    words(text)
        .filter(|word| !matches!(word.as_str(), "a" | "an" | "the"))
        .collect()
}

// Only continuous visual attention is interchangeable here. Inspecting a
// thing, reporting a result, or taking custody still needs its own agreement.
fn watch_subject(terms: &[String]) -> Option<&[String]> {
    let rest = match terms {
        [verb, rest @ ..] if matches!(verb.as_str(), "watch" | "observe") => rest,
        [keep, eye, on, rest @ ..] if keep == "keep" && eye == "eye" && on == "on" => rest,
        _ => return None,
    };
    (!rest.is_empty()).then_some(rest)
}

fn normalized(s: &str) -> String {
    s.to_lowercase().replace('’', "'")
}
fn coordinated_target(terms: &[String]) -> Option<&str> {
    coordinated_fixture(terms, false)
}

fn coordinated_fixture(terms: &[String], allow_relative: bool) -> Option<&str> {
    let (action, object) = terms.split_first()?;
    if !matches!(
        action.as_str(),
        "draw" | "pull" | "tug" | "tilt" | "press" | "turn"
    ) {
        return None;
    }
    let target = object
        .iter()
        .take_while(|word| {
            !matches!(
                word.as_str(),
                "at" | "into"
                    | "toward"
                    | "towards"
                    | "away"
                    | "on"
                    | "with"
                    | "until"
                    | "then"
                    | "so"
            ) && (!allow_relative
                || !matches!(
                    word.as_str(),
                    "near"
                        | "nearest"
                        | "closer"
                        | "closest"
                        | "farther"
                        | "farthest"
                        | "beside"
                        | "against"
                ))
        })
        .last()?;
    let root = target.trim_end_matches('s');
    (root.len() >= 3 && !matches!(root, "one" | "them" | "it" | "him" | "her" | "you" | "me"))
        .then_some(root)
}

fn without_brief_duration(terms: &[String]) -> Option<&[String]> {
    // work_terms removes articles before matching the qualifier.
    let suffixes: &[&[&str]] = &[&["for", "moment"], &["for", "bit"], &["briefly"]];
    suffixes.iter().find_map(|suffix| {
        let end = terms.len().checked_sub(suffix.len())?;
        (end >= 2
            && terms[end..]
                .iter()
                .map(String::as_str)
                .eq(suffix.iter().copied()))
        .then_some(&terms[..end])
    })
}

fn mentions_duty_action(reported: &str, verb: &str) -> bool {
    reported == verb
        || ["ing", "ed"].iter().any(|suffix| {
            reported.strip_suffix(suffix).is_some_and(|stem| {
                stem == verb
                    || stem == verb.trim_end_matches('e')
                    || stem.strip_suffix(stem.chars().last().unwrap_or(' ')) == Some(verb)
            })
        })
        || matches!(
            (reported, verb),
            ("held", "hold")
                | ("kept", "keep")
                | ("drew", "draw")
                | ("laid", "lay")
                | ("steadied", "steady")
        )
}

fn sets_aside_reference(terms: &[String]) -> bool {
    terms.iter().any(|term| {
        matches!(
            term.as_str(),
            "without" | "instead" | "forget" | "ditch" | "different" | "another" | "not" | "never"
        )
    })
}

fn has_name(text: &str, name: &str) -> bool {
    let hay = words(text).collect::<Vec<_>>();
    let needle = words(name).collect::<Vec<_>>();
    !needle.is_empty() && hay.windows(needle.len()).any(|part| part == needle)
}
fn quoted_part(text: &str, span: Option<&str>) -> Result<String, Error> {
    let span = span.ok_or(Error::Rule)?.trim();
    if span.len() > 250 || span.chars().any(char::is_control) || span.split_whitespace().count() < 2
    {
        return Err(Error::Rule);
    }
    let index = text
        .to_ascii_lowercase()
        .find(&span.to_ascii_lowercase())
        .ok_or(Error::Rule)?;
    text.get(index..index + span.len())
        .map(str::to_owned)
        .ok_or(Error::Rule)
}
impl Engine {
    /// When a short action is qualified, a report about only imagining it
    /// is not a performance. Apply this before accepting new generated text.
    pub fn short_adverbial_task(task: &str) -> bool {
        let mut parts = task.split_whitespace();
        parts.next().is_some() && parts.next().is_some_and(|s| s.len() >= 5 && s.ends_with("ly"))
            && parts.next().is_none()
    }

    pub fn complete_short_report(task: &str, line: &str) -> bool {
        let spoken = work_terms(line);
        spoken.len() == 3 && Self::completed_agreed_work(line, task)
    }

    /// A separate manner modifier can complete a bare verb. Preserve both
    /// source spans. The speaker still decides whether to take this role.
    pub fn qualified_short_work(original: &str) -> Option<(String, &str)> {
        let (request, tail) = original.trim().split_once('?')?;
        let tail = tail.trim().trim_end_matches(['.', '!']).to_lowercase();
        let modifier = tail.strip_suffix("please").unwrap_or(&tail).trim_end_matches([' ', ',']);
        if modifier.len() < 5 || !modifier.ends_with("ly") || !modifier.chars().all(char::is_alphabetic) {
            return None;
        }
        let (helper, actor) = Self::short_work_roles(original.trim().get(..=request.len())?)?;
        if helper.contains(char::is_whitespace) {
            return None;
        }
        Some((format!("{helper} {modifier}"), actor))
    }

    /// For a directly addressed two-person request, the private address is
    /// routing information. Preserve the entire original as evidence. Use the
    /// very same span for model interpretation and validation on replay.
    pub fn work_request<'a>(original: &'a str, speaker: &str) -> &'a str {
        let Some((lead, question)) = original.trim().split_once([',', ':']) else {
            return original;
        };
        if !question.ends_with('?') || lead.contains(['?', '.', '!', ';', '\n', '"', '“', '”']) {
            return original;
        }
        let address = words(lead).collect::<Vec<_>>();
        let address = match address.as_slice() {
            [i, rest @ ..] if i == "i" => rest,
            other => other,
        };
        let target = match address {
            [verb, to, target @ ..] if verb == "whisper" && to == "to" => target,
            [how, ask, target @ ..] if matches!(how.as_str(), "privately" | "confidentially")
                && ask == "ask" => target,
            _ => return original,
        };
        let name = words(speaker).collect::<Vec<_>>();
        if !target.is_empty() && (target == name || name.get(..1) == Some(target)) {
            question.trim_start()
        } else {
            original
        }
    }

    /// Split two explicit subjects in a request before considering the
    /// lengths of their jobs. Return verbatim spans, never another person's
    /// first-person clause as part of the helper's instructions.
    pub fn simultaneous_work(request: &str) -> Option<(&str, &str)> {
        let lower = request.to_ascii_lowercase();
        // A new line immediately before the conjunction can be layout
        // inside one request. Keep both task slices in the original text
        // for validation, including when a third party must still choose.
        let mut splits = ["while i ", "as i "].into_iter().flat_map(|marker| {
            lower.match_indices(marker)
                .filter(|(at, _)| request[..*at].ends_with(char::is_whitespace))
                .map(move |(at, _)| (at, marker.len()))
        });
        let (at, len) = splits.next()?;
        if splits.next().is_some() {
            return None;
        }
        let helper = request.get(..at)?.trim();
        let player = request.get(at + len..)?.trim();
        (!helper.is_empty() && !player.is_empty()).then_some((helper, player))
    }

    /// A source can name the material being read or the observer's position.
    /// Keep the complete spans available to the director, never infer travel.
    pub fn reading_roles(request: &str) -> Option<(&str, &str, &str)> {
        let request = request.trim();
        let request = request.strip_suffix('?').unwrap_or(request);
        let (ask, own) = Self::simultaneous_work(request)?;
        let (modal, rest) = ask.split_once(' ')?;
        let (who, task) = rest.split_once(' ')?;
        if !matches!(modal.to_ascii_lowercase().as_str(), "would" | "could" | "can" | "will")
            || !who.eq_ignore_ascii_case("you")
            || request.contains(['.', ';', '!', '?', '\n', '"', '“', '”'])
            || words(request).any(|w| matches!(w.as_str(), "not" | "never" | "unless" | "if" | "or"))
        {
            return None;
        }
        let lower = task.to_ascii_lowercase();
        let (action, _) = lower.split_once(" from ")?;
        if !action.starts_with("read ") {
            return None;
        }
        let source = task.get(action.len() + " from ".len()..)?.trim();
        (!source.is_empty()).then_some((task, own, source))
    }

    /// A short role can stand alone when its full boundaries and both
    /// participants are explicit. Don't accept fragments of a longer job.
    pub fn short_work_roles(original: &str) -> Option<(&str, &str)> {
        // Only the direct question can supply jobs. Surrounding context
        // stays in the director's input, never in a third person's duty.
        let (question, tail) = original.trim().split_once('?')?;
        let tail = tail.trim().trim_end_matches(['.', '!']);
        if !tail.is_empty() {
            // A separate third-person possibility is context, not consent
            // or a condition on either of the two participants.
            let mut aside = words(tail);
            let subject = aside.next()?;
            if matches!(subject.as_str(), "i" | "you" | "we")
                || !matches!(aside.next()?.as_str(), "can" | "may" | "might" | "could")
                || aside.next().is_none()
                || tail.contains(['?', '.', ';', '!', ',', '\n', '"', '“', '”'])
                || words(tail).any(|w| matches!(w.as_str(), "i" | "you" | "we" | "not" | "unless" | "instead" | "only"))
            {
                return None;
            }
        }
        let full = question.trim_end();
        // The visitor can set an alternative aside, then address a new
        // proposal directly to the helper. Keep the complete turn for the
        // director. Only the final independent question supplies both jobs.
        let input = match full.rsplit_once(['.', '!', ';', ',', '\n']) {
            Some((lead, request)) => {
                if lead.contains(['?', '"', '“', '”'])
                    || !(!lead.contains([',', ';']) && full.contains('.')
                        || lead.to_ascii_lowercase().starts_with("instead of ")
                        || lead.to_ascii_lowercase().replace('’', "'").starts_with("let's "))
                    || words(lead).any(|w| matches!(w.as_str(),
                        "if" | "unless" | "only" | "never" | "not" | "pretend" | "suppose" | "imagine"))
                {
                    return None;
                }
                request.trim_start()
            }
            None => full,
        };
        let lower = input.to_ascii_lowercase();
        let prefix = ["how about you ", "can you ", "could you ", "would you ", "will you "]
            .into_iter().find(|p| lower.starts_with(p))?;
        let (helper, player) = Self::simultaneous_work(input.get(prefix.len()..)?)?;
        let short = |role: &str| role.chars().count() >= 2 && role.chars().all(char::is_alphabetic);
        if (!short(helper) && !short(player))
            || [helper, player].iter().any(|role| !short(role) && role.split_whitespace().count() < 2)
            || lower.contains("n't") || lower.contains("n’t") || lower.contains(['.', ';', '?', '!', '\n', '"', '“', '”'])
            || words(input).any(|word| matches!(word.as_str(),
                "not" | "never" | "unless" | "if" | "was" | "did" | "were" | "had" | "instead" | "without"))
        {
            return None;
        }
        Some((helper, player))
    }
}

// A model may copy a sentence after the quoted responsibility. Retain the
// contiguous job clause alone; an unrelated question remains in the player turn.
fn task_span(original: &str, proposed: Option<&str>, player: bool) -> Result<String, Error> {
    if let Some((helper, actor)) = Engine::qualified_short_work(original) {
        let part = if player { actor } else { &helper };
        if proposed.is_some_and(|s| s.eq_ignore_ascii_case(part)) {
            return Ok(part.to_owned());
        }
    }
    if let Some((helper, actor)) = Engine::short_work_roles(original) {
        let role = if player { actor } else { helper };
        if !role.contains(char::is_whitespace) && proposed.is_some_and(|s| role.eq_ignore_ascii_case(s)) {
            return Ok(role.to_owned());
        }
    }
    let quoted = quoted_part(original, proposed)?;
    let task = quoted
        .split(['.', '!', '?', ';', '\n'])
        .next()
        .ok_or(Error::Rule)?
        .trim();
    if task.split_whitespace().count() < 2 {
        return Err(Error::Rule);
    }
    let at = original.find(task).ok_or(Error::Rule)?;
    let before = normalized(&original[..at]);
    let beginning = normalized(task);
    let identified_player = beginning.starts_with("i ")
        || beginning.starts_with("i'll ")
        || ["while i ", "and i ", "i'll ", "let me "]
            .iter()
            .any(|p| before.ends_with(p));
    let identified_helper = beginning.starts_with("would you ")
        || beginning.starts_with("can you ")
        || ["would you ", "could you ", "will you ", "can you "]
            .iter()
            .any(|p| before.ends_with(p));
    if player && identified_helper || !player && identified_player {
        return Err(Error::Rule);
    }
    Ok(task.to_owned())
}

// A shared noun is not a job assignment. Look for a performed predicate and
// its objects from the player's clause, within a clause spoken as the helper.
// This still permits the helper to confirm the player's part in second person.
fn takes_players_part(line: &str, player: &str, helper: &str) -> bool {
    fn stem(word: &str) -> String {
        let w = if word.len() > 5 {
            word.strip_suffix("ing")
                .or_else(|| word.strip_suffix("ed"))
                .unwrap_or(word)
        } else {
            word
        };
        let w = w.trim_end_matches('s');
        if w.len() > 3 {
            w.trim_end_matches('e').into()
        } else {
            w.into()
        }
    }
    fn terms(s: &str) -> Vec<String> {
        words(s)
            .filter(|w| {
                ![
                    "the", "a", "an", "as", "to", "for", "of", "at", "in", "on", "and", "with",
                    "it", "her", "him", "them", "my", "your", "i", "you", "while", "we", "our",
                    "can", "should", "will", "would", "be", "here", "i'll", "i’ll", "keep", "let",
                    "do", "go", "me",
                ]
                .contains(&w.as_str())
            })
            .map(|w| stem(&w))
            .collect()
    }
    let lower = normalized(line);
    let task = terms(player);
    let shared = terms(helper);
    let Some(verb) = task.first() else {
        return false;
    };
    let parts = lower
        .replace(" while ", ";")
        .replace(" and then ", ";")
        .replace(" but ", ";")
        .replace(" and ", ";");
    for raw in parts.split(['.', ';', '?', '!', '—', ',']) {
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }
        // Report about the other worker, their freedom or their scope.
        if [
            "you ",
            "you'll ",
            "you'd ",
            "you can ",
            "your ",
            "that's yours",
            "that is yours",
            "leave you ",
            "leaving you ",
            "would you ",
            "can you ",
            "could you ",
            "let you ",
            "letting you ",
            "i'll let you ",
            "i'll leave you ",
        ]
        .iter()
        .any(|p| text.starts_with(p))
            || [
                " up to you",
                " is yours",
                " is your job",
                " leave to you",
                " i leave to you",
            ]
            .iter()
            .any(|p| text.contains(p))
        {
            continue;
        }
        let reply = terms(text);
        if !shared.contains(verb)
            && reply.contains(verb)
            && (task.len() == 1
                || task
                    .iter()
                    .skip(1)
                    .any(|w| !shared.contains(w) && reply.contains(w)))
        {
            return true;
        }
        // “I stay here as a guide” also reserves the guide role if the helper
        // drops the verb “stay” and instead claims “I'll guide them”.
        if let Some((_, role)) = normalized(player).split_once(" as a ") {
            if let Some(noun) = words(role).next() {
                if [
                    "i'll ",
                    "i will ",
                    "i can ",
                    "let me ",
                    "i am the ",
                    "i'll be the ",
                ]
                .iter()
                .any(|p| {
                    text.strip_prefix(p).is_some_and(|rest| {
                        words(rest)
                            .next()
                            .is_some_and(|word| stem(&word) == stem(&noun))
                    })
                }) {
                    return true;
                }
            }
        }
    }
    false
}

fn placement(text: &str, name: &str, place: &str) -> bool {
    let name = normalized(name);
    let place = normalized(place);
    text.split(['.', '!', '?', '\n']).any(|sentence| {
        let sentence = normalized(sentence.trim());
        let Some(rest) = sentence.strip_prefix(&name) else {
            return false;
        };
        if !rest.starts_with(' ') || !has_name(rest, &place) {
            return false;
        }
        if [
            " if ",
            " might ",
            " may ",
            " unless ",
            " not ",
            " never ",
            " no longer ",
            " either ",
            " or ",
        ]
        .iter()
        .any(|p| rest.contains(p))
        {
            return false;
        }
        let (before, after) = match [" at ", " in ", " by ", " near ", " outside ", " inside "]
            .iter()
            .find_map(|p| rest.split_once(p))
        {
            Some(parts) => parts,
            None => return false,
        };
        let location = after.trim_start_matches("the ").trim();
        location == place
            && (before.trim() == "is"
                || before.trim() == "waits"
                || before.trim() == "stands"
                || before.split_whitespace().any(|w| {
                    matches!(
                        w,
                        "waiting" | "standing" | "working" | "seated" | "sitting" | "stationed"
                    )
                }))
    })
}

struct Recipient {
    name: String,
    id: Option<String>,
    place: String,
}
impl Engine {
    pub fn signal_choice(task: &str) -> bool {
        let terms = work_terms(task.trim_end_matches(" for yourself"));
        let [verb, modifiers @ .., object] = terms.as_slice() else {
            return false;
        };
        matches!(verb.as_str(), "choose" | "pick" | "suggest" | "propose")
            && matches!(object.as_str(), "signal" | "cue" | "gesture")
            && modifiers.iter().all(|w| {
                [
                    "a", "one", "the", "quiet", "silent", "visual", "simple", "small",
                ]
                .contains(&w.as_str())
            })
    }

    pub const SIGNAL_METHODS: [&'static str; 6] = [
        "raise one finger",
        "turn my palm over",
        "nod once",
        "touch my shoulder",
        "open my hand slowly",
        "draw a circle in the air",
    ];

    pub fn signal_idea(role: &WorkDivisionView) -> Option<&str> {
        if role.step != "accept" || !Self::signal_choice(&role.helper_task) {
            return None;
        }
        let method = role
            .answer
            .split_once(" I could ")?
            .1
            .strip_suffix(". You can change your mind.")?;
        Self::SIGNAL_METHODS.contains(&method).then_some(method)
    }
    fn job_in_own_words(role: &WorkDivisionView) -> String {
        let action = Self::work_action_for_helper(&role.helper_task, &role.helper);
        let action = if Self::signal_choice(action) {
            action.trim_end_matches(" for yourself")
        } else {
            action
        };
        let [first, _] = Self::work_acceptance_lines(action, &role.helper);
        first
            .trim_start_matches("I will ")
            .trim_end_matches('.')
            .to_owned()
    }

    pub fn confirm_current_job(role: &WorkDivisionView) -> [String; 2] {
        let action = Self::job_in_own_words(role);
        [
            format!("Should I still {action}?"),
            format!("Where does that leave my part? Do you still want me to {action}?"),
        ]
    }

    // A temporary veto addresses this helper's accepted task. It cannot
    // dissolve the arrangement or postpone a different person's work.
    // Parse the complete, player-controlled timing instruction. Keep an
    // event, another actor's cue or an additional action on its own path.
    fn player_signal(text: &str) -> Option<&str> {
        let text = text.trim().trim_end_matches(['.', '!']);
        let text = text.strip_prefix("please ").unwrap_or(text);
        let (verb, subject) = text.split_once(" for ")?;
        if !matches!(verb, "wait" | "pause" | "hold off") { return None; }
        // Sequence and politeness don't introduce another participant.
        // Preserve the whole complement so another person's name, a
        // condition, or a second action cannot authorize this pause.
        let subject = subject.strip_suffix(" please").unwrap_or(subject);
        let subject = subject.strip_suffix(" first").unwrap_or(subject);
        if subject == "me" { return Some(subject); }
        subject.strip_prefix("my ").filter(|s| matches!(*s, "cue" | "signal"))
    }

    pub fn pauses_agreed_task(role: &WorkDivisionView, draft: &str) -> bool {
        if role.step != "accept" || role.condition.is_some()
            || role.shift.is_some() || role.cover_line.is_some() || role.relay.is_some() {
            return false;
        }
        let raw = normalized(draft);
        let words = raw.trim().trim_end_matches(['.', '!']);
        let words = words.strip_prefix("please ").unwrap_or(words);
        // A pause may be addressed to someone who has agreed to speak,
        // too. A reflective aside is not a new objective or release cue.
        // Keep conditions, actions and multi-party requests on their
        // own paths rather than treating a leading pause as the full turn.
        let mut clauses = words.split(['.', '!', ';', '\n']).map(str::trim).filter(|s| !s.is_empty());
        let first = clauses.next().unwrap_or_default();
        let instruction = first.strip_suffix("please").unwrap_or(first).trim_end_matches([',', ' ']);
        if matches!(instruction, "wait" | "pause" | "not yet" | "hold off")
            && clauses.next().is_none_or(|reason| {
                let parts = reason.split_whitespace().collect::<Vec<_>>();
                matches!(parts.as_slice(),
                    ["i", "need" | "want", "to", "think" | "decide" | "reconsider"]
                    | ["i", "need", "a", "moment" | "minute"]
                    | ["let", "me", "think" | "decide"])
            }) && clauses.next().is_none()
        {
            return true;
        }
        if role.recipient.is_some() {
            return Self::player_signal(words).is_some();
        }
        if Self::player_signal(words).is_some() {
            return true;
        }
        // Let the model voice the same direct delay that raw recall
        // already records. A named veto still needs an exact task match.
        let first = words.split(['.', '!', ',', '\n']).next().unwrap_or("").trim();
        if !draft.contains(['?', '"', '“', '”'])
            && Self::asks_to_delay_duty(first, true)
            && matches!(first, "not yet" | "hold off")
        {
            return true;
        }
        let Some(negative) = words.strip_prefix("don't ").or_else(|| words.strip_prefix("do not ")) else {
            return false;
        };
        let direct = negative.strip_prefix("go ahead and ").unwrap_or(negative);
        let Some(job) = [" right now", " just yet", " yet", " now"].iter()
            .find_map(|suffix| direct.strip_suffix(suffix)) else { return false; };
        let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
        !job.contains(['.', '!', '?', '\n', ';', '"', '“', '”'])
            && !job.is_empty() && work_terms(job) == work_terms(task)
    }

    // An imperative can name the activity instead of repeating the
    // accepted verb. Keep this a complete cue, never one clause of a
    // hypothetical or a direction involving another actor.
    fn activity_cue(draft: &str, task: &str) -> bool {
        let text = normalized(draft);
        let words = text.trim().trim_end_matches(['.', '!']);
        let words = words.strip_prefix("please ").unwrap_or(words);
        let Some((order, activity)) = words.split_once(" the ") else { return false };
        let task = work_terms(task);
        matches!(order, "try" | "begin" | "start") && task.len() == 1
            && activity.ends_with("ing") && mentions_duty_action(activity, &task[0])
    }

    /// In "leave out the singing", the gerund identifies the existing job.
    /// It is not itself a cue to perform. The narrator decides whether the
    /// player meant to withdraw it. Only consider an unqualified, named
    /// activity belonging to this helper, never a condition or a delivery.
    pub fn named_work_activity(role: &WorkDivisionView, draft: &str) -> bool {
        if role.step != "accept" || role.recipient.is_some() || role.condition.is_some()
            || role.shift.is_some() || role.cover_line.is_some() || role.relay.is_some()
            || Self::activity_cue(draft, &role.helper_task)
            || draft.contains(['?', '"', '“', '”', ';', '\n'])
        {
            return false;
        }
        let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
        let parts = work_terms(task);
        let Some(verb) = parts.first() else { return false };
        if parts.len() != 1 && !Self::short_adverbial_task(task) {
            return false;
        }
        let text = normalized(draft);
        let clause = text.split(['.', '!']).next().unwrap_or("");
        let Some((request, activity)) = clause.trim().rsplit_once(" the ") else {
            return false;
        };
        let order = request.rsplit(',').next().unwrap_or("").trim();
        !order.is_empty() && order.split_whitespace().count() <= 4
            && activity.ends_with("ing") && mentions_duty_action(activity, verb)
            && !words(&text).any(|w| matches!(w.as_str(),
                "if" | "not" | "unless" | "until" | "yet" | "later" | "when" | "could" | "might"))
            && !text.contains("n't")
    }

    // Releasing a named job is a narrow decline of the previous source.
    // Preserve the generated words but reject double negatives, a second
    // commitment or a different verb. No other duty can change here.
    pub fn stands_down_from_activity(role: &WorkDivisionView, draft: &str, line: &str) -> bool {
        if !Self::named_work_activity(role, draft) {
            return false;
        }
        let line = normalized(line);
        let Some((lead, task)) = line.split_once("i won't ").or_else(|| line.split_once("i will not ")) else {
            return false;
        };
        if lead.split_whitespace().count() > 2 || lead.contains(['?', ';', ':']) {
            return false;
        }
        let task = task.trim_end_matches(['.', '!']);
        let agreed = normalized(&Self::job_in_own_words(role));
        task == agreed || (Self::short_adverbial_task(&agreed)
            && agreed.split_whitespace().next() == Some(task))
    }

    fn short_refusal(draft: &str) -> bool {
        matches!(
            normalized(draft).trim().trim_end_matches(['.', '!']),
            "no" | "no thanks"
                | "no, thanks"
                | "no, don't"
                | "please don't"
                | "no, please don't"
                | "no, leave it"
                | "no, drop it"
        )
    }

    /// Only a proposal. A short refusal additionally requires the exact
    /// question on the immediately preceding shared receipt at validation.
    pub fn stand_down_reply(role: &WorkDivisionView, draft: &str) -> Option<[String; 2]> {
        if role.step != "accept"
            || role.answer.is_empty()
            || role.relay.is_some()
            || role.shift.is_some()
            || role.condition.is_some()
            || role.cover_line.is_some()
            || draft.contains(['?', '“', '”', '"'])
        {
            return None;
        }
        let task = Self::work_action_for_helper(&role.helper_task, &role.helper)
            .trim()
            .trim_end_matches(['.', '!']);
        let raw = normalized(draft);
        let words = raw.trim().trim_end_matches(['.', '!']).trim();
        let words = words
            .split_once(',')
            .filter(|(name, _)| {
                let n = name.trim();
                n == "no"
                    || n == normalized(&role.helper)
                    || role
                        .helper
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| n == normalized(first))
            })
            .map_or(words, |(_, rest)| rest.trim());
        let words = words.strip_prefix("please ").unwrap_or(words);
        if !Self::short_refusal(draft) {
            let target = [
                "don't ",
                "do not ",
                "no need to ",
                "you don't need to ",
                "you don't have to ",
                "you can skip ",
                "let's not ",
            ]
            .iter()
            .find_map(|p| words.strip_prefix(p))?
            .trim_end_matches(" anymore")
            .trim_end_matches(" after all")
            .trim();
            if target != normalized(task)
                && !(Self::signal_choice(task)
                    && target == normalized(task.trim_end_matches(" for yourself")))
            {
                return None;
            }
        }
        if task.is_empty() {
            return None;
        }
        let task = Self::job_in_own_words(role);
        Some([
            format!("All right. I won't {task}."),
            format!("I won't {task}, then. What would you prefer?"),
        ])
    }

    /// Only the actor's accepted, witnessed proposal can supply a movement.
    /// The visitor can also retire just this tactic without abandoning the aim.
    pub fn offered_signal_response(
        role: &WorkDivisionView,
        draft: &str,
    ) -> Option<(&'static str, [String; 2])> {
        if role.step != "accept"
            || role.recipient.is_some()
            || role.condition.is_some()
            || role.relay.is_some()
            || role.shift.is_some()
            || !Self::signal_choice(&role.helper_task)
        {
            return None;
        }
        let method = Self::signal_idea(role)?;
        let action = match method {
            "raise one finger" => "raised one finger",
            "turn my palm over" => "turned my palm over",
            "nod once" => "nodded once",
            "touch my shoulder" => "touched my shoulder",
            "open my hand slowly" => "opened my hand slowly",
            "draw a circle in the air" => "drew a circle in the air",
            _ => return None,
        };
        let raw = normalized(draft);
        let words = raw.trim().trim_end_matches(['.', '!', '?']).trim();
        let (first, tail) = words.split_once('.').unwrap_or((words, ""));
        if tail.is_empty()
            || tail.trim().starts_with("i still want ") && !tail.contains(['.', ';', '?', '!'])
        {
            let phrase = first
                .trim_start_matches("no, ")
                .trim_start_matches("let's ")
                .trim_start_matches("please ")
                .trim_end_matches(" for now");
            if [
                "leave that cue out",
                "drop that cue",
                "drop the signal",
                "skip the gesture",
                "leave that out",
                "skip that signal",
                "don't show me",
                "forget that gesture",
                "drop that idea",
            ]
            .contains(&phrase)
            {
                return Some((
                    "decline",
                    [
                        "I won't use it. Let's keep that part open.".into(),
                        "I won't give that signal. We can try another way.".into(),
                    ],
                ));
            }
        }
        let request = words
            .split_once(',')
            .filter(|(who, _)| {
                role.helper
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| *who == first.to_lowercase())
                    || *who == role.helper.to_lowercase()
            })
            .map_or(words, |(_, q)| q.trim());
        let request = request
            .trim_start_matches("yes, ")
            .trim_start_matches("please ");
        let request = ["could you ", "will you ", "would you ", "can you "]
            .iter()
            .find_map(|p| request.strip_prefix(p))
            .unwrap_or(request)
            .trim_start_matches("please ")
            .trim_end_matches(" now");
        let object = request
            .strip_prefix("show me ")
            .or_else(|| request.strip_prefix("demonstrate "))
            .or_else(|| request.strip_prefix("try "))?;
        if !matches!(
            object,
            "how you would do that"
                | "how you'd do it"
                | "how it works"
                | "it"
                | "that"
                | "your idea"
                | "what you mean"
                | "what you have in mind"
        ) && !["the ", "your ", "that ", "this "].iter().any(|p| {
            object.strip_prefix(p).is_some_and(|s| {
                matches!(
                    s,
                    "signal"
                        | "cue"
                        | "gesture"
                        | "movement"
                        | "quiet cue"
                        | "hand signal"
                        | "move"
                )
            })
        }) {
            return None;
        }
        Some((
            "perform",
            [
                format!("I {action}. That's the cue I'd use."),
                format!("I {action}. That's my cue."),
            ],
        ))
    }

    /// A direct question about an accomplished act cannot create a new duty.
    pub fn asks_about_past_work(draft: &str, speaker: &str) -> bool {
        let Some((question, _)) = draft.split_once('?') else {
            return false;
        };
        let question = question.trim();
        let question = question
            .split_once(',')
            .filter(|(address, _)| {
                let address = address.trim();
                address.eq_ignore_ascii_case(speaker)
                    || speaker
                        .split_whitespace()
                        .next()
                        .is_some_and(|name| address.eq_ignore_ascii_case(name))
            })
            .map_or(question, |(_, question)| question.trim());
        words(question).next().is_some_and(|auxiliary| {
            matches!(
                auxiliary.as_str(),
                "did" | "has" | "have" | "had" | "was" | "were"
            )
        })
    }

    /// A separate question asks the witness for more than the recorded duty.
    pub fn asks_about_other_observations(original: &str) -> bool {
        let Some((_, remainder)) = original.split_once('?') else {
            return false;
        };
        let next = remainder.trim().to_ascii_lowercase();
        next.ends_with('?')
            && ["what did you see ", "what did you hear "]
                .iter()
                .any(|prefix| next.starts_with(prefix))
    }

    /// Identify the actor explicitly put forward for a prospective job.
    /// A name elsewhere in the draft is a reference, not an addressee.
    pub fn named_work_actor<'name, 'draft>(
        draft: &'draft str,
        names: impl Iterator<Item = &'name str> + Clone,
    ) -> Option<(&'name str, &'draft str)> {
        let draft = draft.trim_start();
        let question = draft
            .split_once(',')
            .filter(|(address, _)| {
                names.clone().any(|name| {
                    address.trim().eq_ignore_ascii_case(name)
                        || name
                            .split_whitespace()
                            .next()
                            .is_some_and(|first| address.trim().eq_ignore_ascii_case(first))
                })
            })
            .map_or(draft, |(_, question)| question.trim_start());
        let (modal, subject) = question.split_once(char::is_whitespace)?;
        if !["can", "could", "will", "would"]
            .iter()
            .any(|word| modal.eq_ignore_ascii_case(word))
        {
            return None;
        }
        let subject = subject.trim_start();
        let candidates = names
            .filter_map(|name| {
                [name, name.split_whitespace().next()?]
                    .into_iter()
                    .find_map(|form| {
                        let task = subject.get(form.len()..)?;
                        (subject.get(..form.len())?.eq_ignore_ascii_case(form)
                            && task.starts_with(char::is_whitespace))
                        .then_some((form.len(), name, task.trim_start()))
                    })
            })
            .collect::<Vec<_>>();
        let longest = candidates.iter().map(|(len, _, _)| *len).max()?;
        let mut definite = candidates.into_iter().filter(|(len, _, _)| *len == longest);
        let (_, name, task) = definite.next()?;
        // Questions about knowledge or a past event do not solicit a new duty.
        let predicate = words(task).next()?;
        if definite.next().is_some()
            || !task.starts_with(char::is_alphabetic)
            || ["be", "have", "know", "remember", "ever"]
                .iter()
                .any(|word| predicate.eq_ignore_ascii_case(word))
        {
            return None;
        }
        Some((name, task))
    }

    fn place_name_for_division(&self, id: &str) -> Option<String> {
        let index = id.rsplit('-').next()?.parse::<usize>().ok()?;
        Some(
            self.seed
                .initial_world
                .as_ref()?
                .accepted
                .locations
                .get(index)?
                .name
                .clone(),
        )
    }
    /// A second worker mentioned in a condition is not the recipient of a
    /// relay. A relay needs language directing this helper to address them.
    /// In a causative task the helper can offer the opportunity, but
    /// the named person still has to hear it and make their own decision.
    /// Match a whole actor span, never a possessive or a prop.
    pub fn delegated_role<'a>(task: &'a str, name: &str) -> Option<&'a str> {
        let (verb, rest) = task.trim().split_once(char::is_whitespace)?;
        let verb = verb.to_ascii_lowercase();
        if !matches!(verb.as_str(), "let" | "allow" | "have") {
            return None;
        }
        let rest = rest.trim_start();
        let first = name.split_whitespace().next()?;
        let after = [name, first].into_iter().find_map(|who| {
            let prefix = rest.get(..who.len())?;
            let tail = rest.get(who.len()..)?;
            (prefix.eq_ignore_ascii_case(who) && tail.starts_with(char::is_whitespace))
                .then(|| tail.trim_start())
        })?;
        let role = if verb == "allow" { after.strip_prefix("to ")? } else { after };
        let action = role.split_whitespace().next()?;
        (!matches!(action.to_ascii_lowercase().as_str(), "and" | "or" | "for" | "at" | "by" | "the" | "a" | "an" | "in" | "on")
            && action.chars().all(char::is_alphabetic)).then_some(role)
    }

    pub fn named_work_recipient(task: &str, name: &str) -> bool {
        if Self::delegated_role(task, name).is_some() {
            return true;
        }
        let task = words(task).collect::<Vec<_>>();
        let name = words(name).collect::<Vec<_>>();
        let Some(first) = name.first() else {
            return false;
        };
        task.iter().enumerate().any(|(at, word)| {
            if word != first || at == 0 {
                return false;
            }
            match task[at - 1].as_str() {
                "ask" | "tell" | "offer" | "give" | "show" | "invite" => true,
                "to" | "with" => task[..at - 1].iter().rev().take(5).any(|word| {
                    matches!(
                        word.as_str(),
                        "ask"
                            | "tell"
                            | "offer"
                            | "give"
                            | "show"
                            | "invite"
                            | "say"
                            | "report"
                            | "share"
                            | "speak"
                            | "talk"
                            | "explain"
                            | "reply"
                            | "relay"
                    )
                }),
                _ => false,
            }
        })
    }

    /// The completed part of a duty excludes the other worker's condition or
    /// parallel action. Their agreement and actions require their own turn.
    pub fn agreed_work_action(task: &str) -> &str {
        let trimmed = task
            .split(['.', '?', '!', ';', '\n'])
            .next()
            .unwrap_or(task);
        let low = trimmed.to_ascii_lowercase();
        let end = [" while ", " if ", " once ", " when "]
            .iter()
            .filter_map(|condition| low.find(condition))
            .min()
            .unwrap_or(trimmed.len());
        trimmed[..end].trim()
    }

    /// Strip the addressee and politeness from a stored duty only when
    /// they belong to its validated helper.
    pub fn work_action_for_helper<'a>(task: &'a str, helper: &str) -> &'a str {
        let action = Self::agreed_work_action(task);
        let action = action
            .split_once(',')
            .filter(|(name, _)| {
                name.trim().eq_ignore_ascii_case(helper)
                    || helper
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| first.eq_ignore_ascii_case(name.trim()))
            })
            .map_or(action, |(_, action)| action.trim());
        let lower = action.to_ascii_lowercase();
        let start = if lower.starts_with("please ") {
            "please ".len()
        } else {
            0
        };
        let end = if lower.ends_with(" now") {
            action.len() - " now".len()
        } else {
            action.len()
        };
        action.get(start..end).unwrap_or(action).trim()
    }

    /// Switch perspective only within a direct, unquoted assignment. Keep
    /// the source clause unchanged in the record and in the engine preview.
    pub fn reciprocal_task(task: &str) -> Option<String> {
        let mut changed = false;
        let mut terms = Vec::new();
        for token in task.trim_end_matches(['.', '!', '?']).split_whitespace() {
            if !token.chars().all(|c| c.is_alphabetic() || c == '-') {
                return None;
            }
            let replacement = match token.to_ascii_lowercase().as_str() {
                "me" => "you",
                "my" => "your",
                "mine" => "yours",
                "your" => "my",
                "yours" => "mine",
                "you" | "i" | "we" | "our" | "say" | "quote" => return None,
                _ => token,
            };
            changed |= token != replacement;
            terms.push(replacement);
        }
        changed.then(|| terms.join(" "))
    }

    /// Check the object and receiver after shifting the player's words
    /// into a direct reply. No third party may be substituted.
    pub fn reciprocal_report(line: &str, task: &str) -> Option<bool> {
        let shifted = Self::reciprocal_task(task)?;
        Some(work_terms(line).len() == work_terms(&shifted).len() + 1
            && Self::completed_agreed_work(line, &shifted))
    }

    /// The helper may read their own assigned clause back as a commitment.
    /// Keep unresolved pronouns in the quoted terms instead of changing owners.
    pub fn work_acceptance_lines(task: &str, helper: &str) -> [String; 2] {
        let task = task.trim_matches([' ', '.', ',', ';', '!', '?']);
        let task = task
            .split_once(',')
            .filter(|(name, _)| {
                name.trim().eq_ignore_ascii_case(helper)
                    || helper
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
            })
            .map_or(task, |(_, action)| action.trim());
        let task = task
            .strip_prefix("please ")
            .or_else(|| task.strip_prefix("Please "))
            .unwrap_or(task);
        let has_player_referents = words(task).any(|word| {
            matches!(
                word.as_str(),
                "my" | "mine" | "our" | "ours" | "me" | "us" | "your" | "yours"
            )
        });
        let owned = if has_player_referents {
            "take the part you proposed"
        } else {
            task
        };
        [format!("I will {owned}."), format!("I’ll {owned}.")]
    }

    /// A bounded alternative when the model cannot phrase a duty's result
    /// without changing who did it or inventing what happened.
    pub fn work_completion_line(task: &str, helper: &str) -> String {
        let action = Self::work_action_for_helper(task, helper);
        format!("I finished the part we agreed on. My part was to {action}.")
    }

    /// Recognize an instruction about an already accepted duty. A player
    /// doing their own work cannot supply a cue to finish a helper's duty.
    pub fn signed_work_cue(draft: &str, task: &str) -> bool {
        Self::work_cue(draft, task, false, false, false)
    }

    /// A shortened cue may omit a known modifier while preserving the verb,
    /// object head and order. The caller still checks all live agreements.
    pub fn shortened_work_cue(draft: &str, task: &str) -> bool {
        Self::work_cue(draft, task, true, false, false)
    }

    pub fn explicit_work_cue(draft: &str, task: &str, shortened: bool) -> bool {
        !Self::asks_to_delay_duty(draft, true)
            && Self::work_cue(draft, task, shortened, true, false)
    }

    /// An exact execution cue may refer back to an unmeasured brief duration.
    /// The original agreed action and its duration stay on the record.
    pub fn explicit_brief_work_cue(draft: &str, task: &str) -> bool {
        !Self::asks_to_delay_duty(draft, true) && Self::work_cue(draft, task, true, true, true)
    }

    // Both clauses must stand on their own. Delaying a named job still
    // requires the same task, and a bystander cannot issue this receipt.
    pub fn motion_with_hold(role: &WorkDivisionView, draft: &str) -> Option<String> {
        if !Self::simple_pair(role, draft) || role.cover_line.is_some() {
            return None;
        }
        let (action, instruction) = draft.trim().split_once(['.', '!', ',', '\n'])?;
        let raw = normalized(instruction);
        let hold = raw.trim().trim_end_matches(['.', '!']);
        let hold = hold.strip_prefix("but ").unwrap_or(hold);
        let hold = hold.strip_prefix("please ").unwrap_or(hold);
        let veto = hold.strip_prefix("don't ").or_else(|| hold.strip_prefix("do not "));
        if hold.contains(['.', '!', ',', '\n'])
            || !(hold == "wait" || veto == Some("start yet") || Self::pauses_agreed_task(role, hold)) {
            return None;
        }
        Self::own_motion(role, action.trim())
    }

    fn asks_to_delay_duty(draft: &str, direct: bool) -> bool {
        const PAUSE: [&str; 6] = [
            "not yet",
            "hold off",
            "wait until",
            "wait till",
            "wait for my cue",
            "hold that thought",
        ];
        if draft.contains(['"', '“', '”']) {
            return false;
        }
        let text = normalized(draft);
        if !direct && PAUSE.iter().any(|phrase| text.contains(phrase)) {
            return true;
        }
        text.split_inclusive(['.', '?', '!', ';', ',', '\n'])
            .any(|clause| {
                if direct && clause.ends_with('?') {
                    return false;
                }
                let clause = clause
                    .trim()
                    .trim_start_matches("but ")
                    .trim_start_matches("please ")
                    .trim_end_matches(['.', '?', '!', ';', ',']);
                direct
                    && PAUSE.iter().any(|phrase| {
                        clause.strip_prefix(phrase).is_some_and(|tail| {
                            tail.is_empty() || tail.starts_with(char::is_whitespace)
                        })
                    })
                    || (clause.starts_with("don't ") || clause.starts_with("do not "))
                        && words(clause).any(|word| word == "yet")
            })
    }

    fn deferrable_duty(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<WorkDivisionView> {
        let role = self.division_for(speaker, audience, true, true)?;
        (role.step == "accept"
            && role.recipient.is_none()
            && self.state.actors.get(speaker)?.name == role.helper)
            .then_some(role)
    }

    fn duty_event_gate(
        &self,
        role: u64,
        speaker: &str,
    ) -> Option<(&CreatorGameplayEffect, &BTreeSet<String>)> {
        self.receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| {
                event.witnesses().contains(speaker) && event.witnesses().contains(&self.seed.player)
            })
            .find_map(|event| {
                let Effect::CreatorDialogue(turn) = event.outcome() else {
                    return None;
                };
                let condition = turn.gameplay.iter().find(|effect| {
                    effect.agreement == Some(role)
                        && matches!(effect.title.as_str(), DUTY_EVENT | DUTY_EVENT_RELEASED)
                })?;
                Some((condition, event.witnesses()))
            })
            .filter(|(condition, _)| condition.title == DUTY_EVENT)
    }

    fn duty_event_proof(
        &self,
        gate: &CreatorGameplayEffect,
        speaker: &str,
        audience: &BTreeSet<String>,
        recipe: CreatorRecipe,
    ) -> Option<u64> {
        self.state.actors.get(speaker).and_then(|actor| {
            let mut observers = audience.clone();
            observers.insert(self.seed.player.clone());
            self.witnessed_condition_since(
                &gate.detail,
                gate.source,
                &observers,
                &actor.location,
                recipe,
            )
        })
    }

    pub(crate) fn duty_event_for_player(&self, role: u64, helper: &str) -> Option<(String, bool)> {
        let mut actors = self
            .state
            .actors
            .iter()
            .filter(|(_, actor)| actor.name == helper);
        let (speaker, _) = actors.next().filter(|_| actors.next().is_none())?;
        let (gate, _) = self.duty_event_gate(role, speaker)?;
        let heard = self
            .duty_event_proof(
                gate,
                speaker,
                &BTreeSet::from([speaker.clone()]),
                CreatorRecipe::for_seed(&self.seed),
            )
            .is_some();
        Some((address_scene_condition(&gate.detail), heard))
    }

    pub(in crate::engine) fn duty_event_dialogue(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<(Option<u64>, &'static str, Vec<String>)> {
        let role = self.deferrable_duty(speaker, audience)?;
        let (gate, witnesses) = self.duty_event_gate(role.source, speaker)?;
        let proof = self.duty_event_proof(gate, speaker, audience, recipe);
        let observed = proof.is_some();
        let cue = !draft.trim_end().ends_with('?')
            && self.matches_work_cue(draft, speaker, audience, &role, recipe, false);
        let terms: Vec<_> = words(draft).collect();
        let hypothetical = recipe.player_wait_questions()
            && asks_waiting_hypothetical(draft, &role.helper, recipe);
        let question = draft.trim_end().ends_with('?') && {
            terms.starts_with(&["why".into(), "are".into(), "you".into(), "waiting".into()])
                || terms.starts_with(&["what".into(), "are".into(), "you".into(), "waiting".into()])
                || asks_about_scene_condition(draft, &gate.detail)
        };
        let waiting =
            recipe.witnessed_wait_continuations() && continues_scene_wait(draft, &gate.detail);
        let release = releases_scene_condition(draft);
        if !(question || hypothetical || waiting || cue && !observed || release) {
            return None;
        }
        let private = "Let’s discuss our timing separately before I do my part.";
        if !audience.is_subset(witnesses) {
            return Some((None, "Duty timing held privately", vec![private.into()]));
        }
        let condition = address_scene_condition(&gate.detail);
        if release {
            return Some((
                Some(role.source),
                DUTY_EVENT_RELEASED,
                vec![
                    "I won’t wait for that event anymore. Give me the cue when you’re ready."
                        .into(),
                    "We can set that condition aside. Tell me when to do my part.".into(),
                ],
            ));
        }
        if hypothetical {
            let state = if observed {
                "That has already happened."
            } else {
                "I haven’t witnessed it yet."
            };
            return Some((Some(gate.source), "Duty timing discussed", vec![
                format!("Waiting would leave the plan in place. We agreed to wait until {condition}. {state}"),
                format!("My agreed part is still the same. Our condition is that {condition}. {state}"),
            ]));
        }
        if waiting && !observed {
            return Some((Some(gate.source), "Duty wait continued", vec![
                format!("I’ll wait with you until {condition}. If you want a different cue, tell me what to watch for."),
                format!("We can keep the plan. I still need to witness that {condition} before I start."),
            ]));
        }
        let lines = if observed {
            vec![
                format!("We agreed to wait until {condition}. That has happened. Tell me when to start."),
                "I witnessed the condition we were waiting for. I’ll start when you give the cue.".into(),
            ]
        } else {
            vec![
                format!("We agreed to wait until {condition}. I haven’t witnessed that yet."),
                format!(
                    "I’m still waiting until {condition}. Tell me if you want to change the plan."
                ),
            ]
        };
        let source = if recipe.witnessed_wait_continuations() {
            proof.unwrap_or(gate.source)
        } else {
            gate.source
        };
        Some((Some(source), "Duty condition recalled", lines))
    }

    /// Asking whether the waiting witness can see the subject does not
    /// order the check or make an agreed angle a firsthand reading.
    pub(in crate::engine) fn pending_sightline_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
    ) -> Option<(u64, Vec<String>)> {
        let lead: &[&[&str]] = &[
            &["while", "we", "wait"],
            &["while", "i", "wait"],
            &["in", "the", "meantime"],
            &["until", "then"],
        ];
        let question = lead
            .iter()
            .find(|phrase| {
                question
                    .get(..phrase.len())
                    .is_some_and(|start| start == **phrase)
            })
            .map_or(question, |phrase| &question[phrase.len()..]);
        let [modal, you, see, target @ ..] = question else {
            return None;
        };
        if !matches!(modal.as_str(), "can" | "could") || you != "you" || see != "see" {
            return None;
        }
        let from = target.iter().position(|word| word == "from")?;
        if !matches!(&target[from + 1..], [here] if here == "here" || here == "there")
            && target[from + 1..] != ["your", "spot"]
            && target[from + 1..] != ["where", "you", "are"]
        {
            return None;
        }
        let role = self.deferrable_duty(speaker, audience)?;
        let (subject, mark, _) = self.observer_focus(speaker, &role.helper_task, true)?;
        let asked = work_terms(&target[..from].join(" "));
        let known = work_terms(&subject);
        if asked.is_empty() || !known.windows(asked.len()).any(|part| part == asked) {
            return None;
        }
        let source = self
            .duty_event_gate(role.source, speaker)
            .filter(|(_, witnesses)| audience.is_subset(witnesses))
            .map_or(role.source, |(gate, _)| gate.source);
        Some((source, vec![
            format!("I haven’t checked what I can see from here. We agreed to watch {subject} against {mark}."),
            format!("The check is to watch {subject} against {mark}. I can’t vouch for this view until I look."),
        ]))
    }

    pub(in crate::engine) fn duty_timing_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
        recipe: CreatorRecipe,
    ) -> Option<(u64, &'static str, Vec<String>)> {
        let waiting = [
            ["what", "are", "you", "waiting", "for"].as_slice(),
            ["why", "are", "you", "waiting"].as_slice(),
        ]
        .iter()
        .any(|phrase| {
            question
                .get(..phrase.len())
                .is_some_and(|start| start == *phrase)
        });
        let hypothetical = supposes_waiting(question, recipe);
        if !(waiting || hypothetical) {
            return None;
        }
        let role = self.deferrable_duty(speaker, audience)?;
        let action = Self::work_action_for_helper(&role.helper_task, &role.helper);
        let task = work_terms(action);
        if let Some(at) = question.iter().position(|word| word == "before") {
            let topic = work_terms(&question[at + 1..].join(" "));
            // "Before you watch it" can rely on our current duty. If the
            // player names a different job, don't answer as if it were this one.
            if !topic.iter().any(|word| {
                task.contains(word)
                    || word
                        .strip_suffix("ing")
                        .is_some_and(|stem| task.iter().any(|part| part == stem))
            }) {
                return None;
            }
        }
        let hold = self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|event| event.sequence() > role.source)
            .filter(|event| event.witnesses().contains(speaker) && audience.is_subset(event.witnesses()))
            .find(|event| matches!(event.outcome(), Effect::CreatorDialogue(turn) if turn.gameplay.iter()
                .any(|effect| effect.title == "Duty on hold" && effect.agreement == Some(role.source))));
        if waiting {
            return Some((hold?.sequence(), "Duty pause recalled", vec![
                format!("You asked me to wait for your cue. My part is still to {action}."),
                format!("I’m holding off as you asked. When you give the cue, my part is to {action}."),
            ]));
        }
        Some((
            hold.map_or(role.source, AcceptedEvent::sequence),
            "Duty timing discussed",
            vec![
                format!(
                    "Waiting would leave our plan in place. My part would still be to {action}."
                ),
                format!(
                    "We can leave the timing open. I would still {action} when you give the cue."
                ),
            ],
        ))
    }

    /// Defer a live duty on a direct request. A question about a hypothetical
    /// pause and a pause aimed at a different job do not change this plan.
    pub(in crate::engine) fn pending_duty_deferral(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<(u64, Option<String>, Vec<String>)> {
        let role = self.deferrable_duty(speaker, audience)?;
        if draft.contains(['"', '“', '”']) {
            return None;
        }
        let action = Self::work_action_for_helper(&role.helper_task, &role.helper);
        let task = work_terms(action);
        let verb = task.first()?;
        let full = normalized(draft);
        let mut pauses = 0;
        let mut condition = None;
        for clause in full
            .split_inclusive(['.', '!', ';', '?', '\n'])
            .map(str::trim)
        {
            if clause.is_empty() {
                continue;
            }
            let sentence = clause.trim_end_matches(['.', '!', ';', '?']);
            let sentence = sentence
                .split_once(',')
                .filter(|(name, _)| {
                    name.trim().eq_ignore_ascii_case(&role.helper)
                        || role
                            .helper
                            .split_whitespace()
                            .next()
                            .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
                })
                .map_or(sentence, |(_, sentence)| sentence.trim());
            let tokens = words(sentence).collect::<Vec<_>>();
            let direct = match tokens.as_slice() {
                [modal, you, rest @ ..]
                    if matches!(modal.as_str(), "can" | "could" | "will" | "would")
                        && you == "you" =>
                {
                    rest
                }
                _ if clause.ends_with('?') => return None,
                _ => &tokens,
            };
            let direct = direct.strip_prefix(&["please".into()]).unwrap_or(direct);
            let rest = match direct {
                [command, rest @ ..] if matches!(command.as_str(), "wait" | "pause") => Some(rest),
                [hold, off, rest @ ..] if hold == "hold" && off == "off" => Some(rest),
                [not, yet] if not == "not" && yet == "yet" => Some(&[][..]),
                [give, me, a, moment]
                    if give == "give" && me == "me" && a == "a" && moment == "moment" =>
                {
                    Some(&[][..])
                }
                _ => None,
            };
            if let Some(rest) = rest {
                let named_duty = |candidate: &[String]| {
                    let terms = work_terms(&candidate.join(" "));
                    !terms.is_empty()
                        && (terms[0] == *verb
                            || terms[0].strip_suffix("ing") == Some(verb.as_str()))
                        && (terms.len() == 1
                            || terms.iter().skip(1).any(|word| task.contains(word))
                            || terms[1..] == ["it"])
                };
                let scoped = match rest {
                    [] => true,
                    [preposition, you, duty @ ..] if preposition == "before" && you == "you" => {
                        named_duty(duty)
                    }
                    [preposition, duty @ ..]
                        if matches!(preposition.as_str(), "before" | "on" | "to") =>
                    {
                        named_duty(duty)
                    }
                    [until, i, give, you, ..]
                        if until == "until" && i == "i" && give == "give" && you == "you" =>
                    {
                        rest.iter()
                            .any(|term| matches!(term.as_str(), "cue" | "signal"))
                    }
                    [until, i, tell, you, ..]
                        if until == "until" && i == "i" && tell == "tell" && you == "you" =>
                    {
                        true
                    }
                    [until, event @ ..]
                        if until == "until" && recipe.conditioned_duty_deferral() =>
                    {
                        let (event, addressed_duty) = event
                            .iter()
                            .position(|word| word == "before")
                            .map_or((event, None), |at| (&event[..at], Some(&event[at + 1..])));
                        if event.len() < 2
                            || event.len() > 14
                            || event.iter().any(|word| {
                                matches!(word.as_str(), "and" | "then" | "or" | "if" | "unless")
                            })
                            || addressed_duty.is_some_and(|duty| {
                                !named_duty(duty.strip_prefix(&["you".into()]).unwrap_or(duty))
                            })
                        {
                            return None;
                        }
                        condition = Some(event.join(" "));
                        true
                    }
                    [prep, target] if prep == "for" && target == "me" => true,
                    [prep, ..] if prep == "for" => rest
                        .iter()
                        .any(|term| matches!(term.as_str(), "cue" | "signal" | "moment")),
                    _ => false,
                };
                if !scoped {
                    return None;
                }
                pauses += 1;
            } else if Self::agreed_attempt_clause(clause, &role.player_task).is_none() {
                return None;
            }
        }
        if pauses != 1 {
            return None;
        }
        let lines = if let Some(event) = &condition {
            let event = address_scene_condition(event);
            vec![
                format!("I’ll wait until {event}. My part is still to {action}."),
                format!(
                    "I won’t start until {event}. Tell me when you want me to begin after that."
                ),
            ]
        } else {
            vec![format!("I’ll wait for your cue. My part is still to {action}."),
                format!("I’ll hold off until you tell me to go ahead. We’re still set for me to {action}.")]
        };
        Some((role.source, condition, lines))
    }

    fn work_cue(
        draft: &str,
        task: &str,
        shortened: bool,
        explicit: bool,
        omit_brief: bool,
    ) -> bool {
        if draft.contains(['"', '“', '”']) {
            return false;
        }
        let task = Self::agreed_work_action(task);
        if explicit && !omit_brief && Self::activity_cue(draft, task) {
            return true;
        }
        let subject = work_terms(task);
        if subject.is_empty() {
            return false;
        }
        let brief_core = if omit_brief {
            let Some(core) = without_brief_duration(&subject) else {
                return false;
            };
            Some(core)
        } else {
            None
        };
        draft.split(['.', '!', '?', ';', ',', '\n']).any(|clause| {
            let normalized = normalized(clause);
            let clause = normalized.trim();
            if clause.starts_with("don't ")
                || words(clause).any(|word| {
                    matches!(
                        word.as_str(),
                        "not" | "if" | "unless" | "stop" | "cancel" | "instead" | "later"
                    )
                })
            {
                return false;
            }
            // Politeness can qualify the cue itself as well as the action.
            let clause = if explicit { clause.strip_prefix("please ").unwrap_or(clause) } else { clause };
            let instruction = Self::handoff_tail(clause);
            let instruction = match instruction {
                Some(_) if !explicit => return true,
                Some(tail) => match tail.trim() {
                    "" | "with your part" | "with the agreed task" => return !omit_brief,
                    tail => match tail
                        .strip_prefix("and ")
                        .or_else(|| tail.strip_prefix("to "))
                    {
                        Some(action) => action,
                        None => return false,
                    },
                },
                None => clause,
            };
            let input = work_terms(instruction);
            let mut action = input.as_slice();
            if let [modal, actor, rest @ ..] = action {
                if matches!(modal.as_str(), "could" | "would" | "can" | "will") && actor == "you" {
                    if !rest.iter().any(|word| word == "now") {
                        return false;
                    }
                    action = rest;
                }
            }
            if action
                .first()
                .is_some_and(|word| word == "please" || word == "now")
            {
                action = &action[1..];
            }
            if !shortened {
                return action.starts_with(&subject);
            }
            let end = action
                .iter()
                .position(|word| word == "now" || word == "please")
                .unwrap_or(action.len());
            let (action, remainder) = action.split_at(end);
            if let Some(core) = brief_core {
                // A new duration or position needs a distinct agreement.
                return action == core
                    && remainder
                        .iter()
                        .all(|word| matches!(word.as_str(), "now" | "please"));
            }
            // A paraphrase has to identify exactly the same target and
            // conditions. Use the shortened path to retain its uniqueness
            // check across all still-open, witnessed agreements.
            if explicit && action != subject && !draft.contains([',', ';', '\n'])
                && remainder.iter().all(|word| matches!(word.as_str(), "now" | "please"))
                && watch_subject(action).is_some_and(|target| Some(target) == watch_subject(&subject))
            {
                return true;
            }
            if action.len() < 2
                || action.len() >= subject.len()
                || action.first() != subject.first()
                || action.last() != subject.last()
            {
                return false;
            }
            let mut known = subject.iter();
            action
                .iter()
                .all(|word| known.by_ref().any(|part| part == word))
        })
    }

    /// A criterion followed by a request to look at one thing. The
    /// criterion is neither a player job nor proof that the check passed.
    pub fn individual_inspection(draft: &str) -> Option<&str> {
        let body = draft.trim().strip_suffix('?')?;
        let (context, question) = body.rsplit_once(['.', ';', '\n']).unwrap_or(("", body));
        let question = question.trim();
        let (modal, rest) = question.split_once(' ')?;
        let (subject, task) = rest.split_once(' ')?;
        if !subject.eq_ignore_ascii_case("you")
            || !matches!(modal.to_ascii_lowercase().as_str(), "could" | "would" | "can" | "will")
            || draft.trim().strip_suffix('?')?.contains(['?', '"', '“', '”', '!', ':'])
            || context.contains('.') || words(context).any(|w| matches!(w.as_str(),
                "i" | "we" | "if" | "when" | "unless" | "pretend" | "imagine" | "suppose"))
        { return None; }
        let terms = work_terms(task);
        if !(2..=7).contains(&terms.len()) || !matches!(terms[0].as_str(),
            "watch" | "spot" | "look" | "observe" | "inspect" | "check")
            || task.contains([',', ';']) || terms[1..].iter().any(|w| matches!(w.as_str(),
                "and" | "or" | "after" | "before" | "if" | "whether" | "until" | "while"
                | "when" | "not" | "my" | "your" | "me" | "you" | "out" | "in" | "into"))
        { return None; }
        Some(task.trim())
    }

    pub fn missing_inspection_target(task: &str) -> bool {
        !words(task).skip(1).any(|w| !matches!(w.as_str(),
            "at" | "for" | "it" | "that" | "this" | "them" | "these" | "those"
            | "there" | "again" | "now" | "please" | "more" | "once"))
    }

    /// A polite request naming an object supplies no permission or action.
    pub fn object_request(draft: &str) -> Option<String> {
        let lower = normalized(draft.trim().trim_end_matches(['.', '!']));
        let head = lower.strip_prefix("please ").unwrap_or(&lower);
        if head == lower && !lower.ends_with(" please") { return None; }
        Self::inspection_object(head).map(str::to_owned)
    }

    /// Resolve a private question in the reverse order too. Both the
    /// object and the action must come from the player, in adjacent turns.
    pub fn object_question(request: &str, reply: &str) -> Option<String> {
        let object = Self::object_request(request)?;
        let question = reply.trim().strip_suffix('?')?;
        let parts = words(&object).skip(1).collect::<Vec<_>>();
        (!question.contains(['.', '?', '!', ';'])
            && matches!(words(question).next()?.as_str(), "what" | "which")
            && words(question).collect::<Vec<_>>().windows(parts.len()).any(|c| c == parts))
            .then_some(object)
    }

    /// A reply naming only the object may fill an empty slot. Neither
    /// the model nor another speaker may supply a different task.
    pub fn clarified_inspection(request: &str, reply: &str, answer: &str) -> Option<String> {
        if let Some(object) = Self::object_question(request, reply) {
            let task = Self::individual_inspection(answer)?;
            let mut terms = words(task);
            let verb = terms.next()?;
            let target = terms.filter(|w| w != "at").collect::<Vec<_>>();
            return (target.len() == 1 && matches!(target[0].as_str(), "it" | "them"))
                .then(|| format!("{verb}{} {object}", if verb == "look" { " at" } else { "" }));
        }
        let task = Self::individual_inspection(request)?;
        let question = reply.trim().strip_suffix('?')?;
        if !Self::missing_inspection_target(task)
            || !matches!(words(question).next()?.as_str(), "what" | "which")
            || question.contains(['.', '?', '!', ';'])
        {
            return None;
        }
        // A contrast supplies exactly one target. Resolve both phrases
        // from the player's text, never a target invented by the speaker.
        let lower = normalized(answer.trim().trim_end_matches(['.', '!']));
        let chosen = lower.split_once([',', '—', '–']).and_then(|(a, b)| {
            let (a, b) = (a.trim(), b.trim());
            let (positive, negative) = match (a.strip_prefix("not "), b.strip_prefix("not ")) {
                (Some(n), None) => (b, n),
                (None, Some(n)) => (a, n),
                _ => return None,
            };
            let rejected = Self::inspection_object(negative)?;
            let target = Self::inspection_object(positive)?;
            (rejected != target).then_some(target)
        });
        let object = chosen.or_else(|| Self::inspection_object(&lower))?;
        let verb = work_terms(task).into_iter().next()?;
        let prep = if verb == "look" { " at" } else { "" };
        Some(format!("{verb}{prep} {object}"))
    }

    fn inspection_object(lower: &str) -> Option<&str> {
        let object = lower.strip_suffix(" please").unwrap_or(lower);
        let object = if object.len() < lower.len() {
            object.strip_suffix(',').unwrap_or(object)
        } else {
            object
        };
        let parts = words(object).collect::<Vec<_>>();
        if !(2..=6).contains(&parts.len())
            || !matches!(parts[0].as_str(), "the" | "this" | "that" | "these" | "those")
            || !object.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-'))
            || parts[1..].iter().any(|w| matches!(w.as_str(),
                "and" | "or" | "not" | "then" | "if" | "unless" | "but" | "instead"
                | "i" | "you" | "they" | "can" | "is" | "was" | "will" | "should"))
        {
            return None;
        }
        Some(object)
    }

    /// A lone exclusion can inform a follow-up question, never a duty.
    pub fn inspection_exclusion(answer: &str) -> Option<String> {
        let line = normalized(answer.trim().trim_end_matches(['.', '!']));
        Self::inspection_object(line.strip_prefix("not ")?).map(str::to_owned)
    }

    /// The previous question may still be missing its target. A negative
    /// answer followed by a cue supplies no target. Look through a short
    /// chain only while each exchange asks the same private clarification.
    pub(crate) fn unresolved_inspection(
        &self, speaker: &str, audience: &BTreeSet<String>,
    ) -> Option<(String, String)> {
        if audience.len() != 1 || !audience.contains(speaker) { return None; }
        let mut follow_ups = Vec::new();
        for receipt in self.receipts().iter().rev().take(4) {
            let [first, middle, last] = receipt.events() else { return None; };
            let (Effect::Said(request), Effect::CreatorDialogue(change), Effect::Said(reply)) =
                (first.outcome(), middle.outcome(), last.outcome()) else { return None; };
            if request.speaker != self.seed.player || request.audience != *audience
                || reply.speaker != speaker || reply.audience.len() != 1
                || !reply.audience.contains(&self.seed.player)
                || !matches!(change.gameplay.as_slice(), [g]
                    if g.title == "Scene conversation" && g.kind == CreatorGameplayKind::Lead)
                || !reply.text.ends_with('?')
                || !matches!(words(&reply.text).next()?.as_str(), "what" | "which")
            {
                return None;
            }
            if follow_ups.is_empty() && Self::object_question(&request.text, &reply.text).is_some() {
                return Some((request.text.clone(), reply.text.clone()));
            }
            if let Some(task) = Self::individual_inspection(&request.text) {
                if !Self::missing_inspection_target(task)
                    || follow_ups.iter().any(|&line| !Self::target_still_missing(&request.text, &reply.text, line))
                {
                    return None;
                }
                return Some((request.text.clone(), reply.text.clone()));
            }
            follow_ups.push(request.text.as_str());
        }
        None
    }

    pub fn target_still_missing(request: &str, reply: &str, draft: &str) -> bool {
        // A bare handoff cannot identify a missing object. Match the whole
        // utterance so a cancellation or a replacement can still take over.
        let line = normalized(draft.trim().trim_end_matches(['.', '!']));
        let cue = line.strip_prefix("please ").unwrap_or(&line);
        Self::individual_inspection(request).is_some_and(|task| {
            Self::missing_inspection_target(task)
                && (Self::visual_duty_reference(draft, task)
                    || Self::handoff_tail(cue).is_some_and(|tail|
                        matches!(tail.trim(), "" | "now" | "please")))
        })
            || Self::inspection_exclusion(&line)
                .is_some_and(|object| Self::clarified_inspection(request, reply, &object).is_some())
    }

    pub fn is_visual_inspection(task: &str) -> bool {
        matches!(work_terms(Self::agreed_work_action(task)).first().map(String::as_str),
            Some("watch" | "spot" | "look" | "observe" | "inspect" | "check"))
    }

    /// An objectless imperative can refer back to the only visible visual
    /// duty. A named target, question or condition needs its own reading.
    pub fn visual_duty_reference(draft: &str, task: &str) -> bool {
        if draft.contains(['?', '"', '“', '”', ':', ';', '\n'])
            || !Self::is_visual_inspection(task)
        {
            return false;
        }
        let terms = words(draft).collect::<Vec<_>>();
        let terms = terms.iter().map(String::as_str).collect::<Vec<_>>();
        let Some((start, end)) = terms.iter().position(|t| !matches!(*t, "yes" | "okay" | "ok" | "please" | "now"))
            .zip(terms.iter().rposition(|t| !matches!(*t, "please" | "now")))
            .filter(|(i,j)| i <= j) else { return false; };
        let core = &terms[start..=end];
        (terms.contains(&"now") || terms.contains(&"please"))
            && (matches!(core, ["take" | "have", "a", "look"])
                || matches!(core, ["look" | "check" | "watch" | "observe" | "inspect"] | ["check" | "watch" | "inspect", "it"]))
    }

    /// A short reference to an orientation can identify agreed work. For
    /// execution the destination must still match, and matches_work_cue
    /// checks the audience and competing agreements. Direction questions
    /// ask about the current duty only and can never trigger it.
    pub fn directed_orientation(draft: &str, task: &str, question: bool) -> bool {
        let task = work_terms(Self::agreed_work_action(task));
        let target = task.iter().map(String::as_str).collect::<Vec<_>>();
        let [verb, object @ .., prep, side] = target.as_slice() else { return false; };
        let orientation = |v: &str| matches!(v, "turn" | "rotate" | "face" | "orient" | "point");
        let toward = |terms: &[&str]| matches!(terms, ["toward" | "towards", "me"] | ["my", "way"]);
        if !orientation(verb) || !toward(&[prep, side]) || object.is_empty()
            || object.iter().any(|w| matches!(*w, "or" | "and" | "if" | "after" | "before" | "when"))
        {
            return false;
        }
        let terms = words(draft).collect::<Vec<_>>();
        let parts = terms.iter().map(String::as_str).collect::<Vec<_>>();
        if question {
            return matches!(parts.as_slice(),
                ["which" | "what", "way" | "direction", "did", "you", action, "it"]
                | ["where", "did", "you", action, "it"] if orientation(action));
        }
        let cue = parts.strip_prefix(&["yes"]).unwrap_or(&parts);
        let cue = cue.strip_prefix(&["please"]).unwrap_or(cue);
        let cue = cue.strip_suffix(&["now"]).unwrap_or(cue);
        matches!(cue, [requested, "it", direction @ ..] if orientation(requested) && toward(direction))
    }

    // A short object reference may identify an existing duty. The caller
    // still checks that no other pending witnessed duty matches the same cue.
    pub fn explicit_referenced_work_cue(draft: &str, task: &str) -> bool {
        if draft.contains(['?', '"', '“', '”'])
            || words(draft).any(|term| {
                matches!(
                    term.as_str(),
                    "not"
                        | "never"
                        | "later"
                        | "instead"
                        | "if"
                        | "unless"
                        | "until"
                        | "cancel"
                        | "stop"
                )
            })
        {
            return false;
        }
        if Self::directed_orientation(draft, task, false) {
            return true;
        }
        let task = work_terms(Self::agreed_work_action(task));
        let Some((_, subject)) = task.split_first() else {
            return false;
        };
        draft
            .rsplit(['.', '!', ';', '\n'])
            .find(|clause| !clause.trim().is_empty())
            .is_some_and(|clause| {
                let words = words(clause).collect::<Vec<_>>();
                let parts = words.iter().map(String::as_str).collect::<Vec<_>>();
                let parts = parts.strip_prefix(&["please"]).unwrap_or(&parts);
                let parts = parts.strip_suffix(&["now"]).unwrap_or(parts);
                // A possessive points at the addressee's agreed work, not
                // a new object. Keep this on the short-reference path so
                // a second open duty prevents an arbitrary choice. Require
                // a standalone imperative (no quoted, conditional or
                // reassigned work in an earlier clause).
                if draft.trim().trim_end_matches(['.', '!']) == clause.trim()
                    && {
                        let cue = parts.strip_prefix(&["now"]).unwrap_or(parts);
                        let cue = cue.strip_suffix(&["please"]).unwrap_or(cue);
                        matches!(cue, ["do", "your", "part" | "bit" | "share"])
                    }
                {
                    return true;
                }
                let ["go", "ahead", "with", "the" | "that" | "this", reference @ ..] = parts else {
                    return false;
                };
                !reference.is_empty()
                    && reference.len() <= 4
                    && !reference.iter().any(|term| {
                        matches!(
                            *term,
                            "not" | "later" | "instead" | "if" | "unless" | "and" | "or"
                        )
                    })
                    && subject.windows(reference.len()).any(|known| {
                        known
                            .iter()
                            .map(String::as_str)
                            .eq(reference.iter().copied())
                    })
            })
    }

    fn matches_work_cue(
        &self,
        original: &str,
        speaker: &str,
        audience: &BTreeSet<String>,
        role: &WorkDivisionView,
        recipe: CreatorRecipe,
        omit_brief: bool,
    ) -> bool {
        let action = |entry: &WorkDivisionView| {
            if recipe.vocative_work_tasks() {
                Self::work_action_for_helper(&entry.helper_task, &entry.helper).to_owned()
            } else {
                entry.helper_task.clone()
            }
        };
        let cue = |task: &str, shortened| {
            if recipe.explicit_duty_cue() {
                (!recipe.honors_duty_delay()
                    || !Self::asks_to_delay_duty(original, recipe.requires_direct_delay()))
                    && (Self::work_cue(original, task, shortened, true, false)
                        || (omit_brief
                            && shortened
                            && Self::explicit_brief_work_cue(original, task))
                        || (!omit_brief
                            && shortened
                            && recipe.referenced_work_cues()
                            && (Self::explicit_referenced_work_cue(original, task)
                                || Self::visual_duty_reference(original, task))))
            } else if shortened {
                Self::shortened_work_cue(original, task)
            } else {
                Self::signed_work_cue(original, task)
            }
        };
        let task = action(role);
        if omit_brief && !Self::explicit_brief_work_cue(original, &task) {
            return false;
        }
        if !omit_brief && cue(&task, false) {
            return true;
        }
        if !recipe.abbreviated_work_cues() || !cue(&task, true) {
            return false;
        }
        let mut seen = BTreeSet::new();
        // Consult only witnessed agreements. The newest stage of each
        // agreement supersedes its old offer, including completed work.
        self.division_history()
            .filter(|(entry, _)| seen.insert(entry.origin))
            .filter(|(entry, witnesses)| {
                witnesses.contains(speaker)
                    && audience.is_subset(witnesses)
                    && entry.helper == role.helper
                    && (entry.step == "accept" && entry.recipient.is_none()
                        || entry.step == "choose" && entry.choice.as_deref() == Some("accept"))
            })
            .filter(|(entry, _)| {
                let task = action(entry);
                cue(&task, false) || cue(&task, true)
            })
            .all(|(entry, _)| entry.origin == role.origin)
    }

    /// Validate that the helper's own reply claims the *agreed* work. A
    /// plausible first-person sentence about a different job cannot fulfill it.
    fn completed_agreed_work(line: &str, task: &str) -> bool {
        let task = Self::agreed_work_action(task);
        if Self::nominal_task_performed(line, task) {
            return true;
        }
        let task = work_terms(task);
        let input = work_terms(line);
        let Some(("i", reply)) = input
            .split_first()
            .map(|(first, rest)| (first.as_str(), rest))
        else {
            return false;
        };
        let reply = reply
            .iter()
            .skip_while(|word| matches!(word.as_str(), "have" | "just" | "already"))
            .collect::<Vec<_>>();
        let matches_part = |reported: &[&String], expected: &[String]| {
            let Some((verb, parts)) = expected.split_first() else {
                return false;
            };
            let Some((completed, objects)) = reported.split_first() else {
                return false;
            };
            // With a consonant + y, the regular past changes y to i.
            // Match the entire stem. Keep the existing object and role checks.
            let past_y = verb.strip_suffix('y').is_some_and(|stem| {
                stem.ends_with(|c: char| c.is_ascii_alphabetic() && !"aeiou".contains(c))
                    && completed.strip_suffix("ied") == Some(stem)
            });
            let same_verb = *completed == verb
                || past_y
                || completed
                    .strip_suffix("ed")
                    .is_some_and(|stem| {
                        stem == verb || stem == verb.trim_end_matches('e')
                            || stem.strip_prefix(verb.as_str()).is_some_and(|tail| {
                                tail.len() == 1 && tail.as_bytes()[0].is_ascii_alphabetic() && !"aeiou".contains(tail)
                                    && verb.ends_with(tail)
                            })
                    })
                || crate::intent_guard::reported_past(completed, verb);
            same_verb && objects.iter().copied().take(parts.len()).eq(parts.iter())
        };
        if matches_part(&reply, &task) {
            return true;
        }
        // An accepted two-part act still needs both predicates in the reply.
        // Matching the first verb can never certify the second one by itself.
        let expected = task.split(|word| word == "and").collect::<Vec<_>>();
        let reported = reply
            .split(|word| word.as_str() == "and")
            .collect::<Vec<_>>();
        expected.len() > 1
            && expected.len() == reported.len()
            && reported
                .iter()
                .zip(expected)
                .all(|(report, task)| matches_part(report, task))
    }

    /// The player's own half can be performed in front of someone who
    /// never heard the original negotiation. Only the new action is public.
    pub(crate) fn player_pickup(
        &self,
        role: &WorkDivisionView,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<String> {
        let input = draft.trim().trim_end_matches(['.', '!']);
        if role.step != "perform"
            || role.speaker != self.state.actors.get(speaker)?.name
            || input.len() > 160
            || input.contains(['?', '"', '“', ';', '.', '!', '\n'])
            || words(input).any(|w| {
                matches!(
                    w.as_str(),
                    "if" | "not"
                        | "unless"
                        | "never"
                        | "instead"
                        | "would"
                        | "or"
                        | "then"
                        | "and"
                        | "before"
                )
            })
        {
            return None;
        }
        let mut stages = self.division_history().filter(|(w, _)| w.origin == role.origin);
        let (performed, witnesses) = stages.next()?;
        if performed.source != role.source || !witnesses.contains(speaker) || !audience.is_subset(witnesses) {
            return None;
        }
        let (choice, _) = stages.next()?;
        if choice.step != "choose"
            || choice.choice.as_deref() != Some("accept")
            || choice.recipient.as_deref() != Some(&role.speaker)
        {
            return None;
        }
        let (origin, seen) = stages.find(|(w, _)| w.source == role.origin)?;
        if !seen.contains(&self.seed.player)
            || origin.step != "accept"
            || origin.player_task.is_empty()
            || origin.condition.is_some()
        {
            return None;
        }
        let body = input.get(2..)?.trim();
        if !input.get(..2)?.eq_ignore_ascii_case("I ")
            || !Self::completed_agreed_work(input, &origin.player_task)
            || words(body).any(|w| {
                matches!(
                    w.as_str(),
                    "spend"
                        | "pay"
                        | "borrow"
                        | "lend"
                        | "return"
                        | "sell"
                        | "buy"
                        | "trade"
                        | "unlock"
                        | "hand"
                        | "transfer"
                )
            })
        {
            return None;
        }
        Some(format!("you {body}"))
    }

    /// A messenger's agreement to ask isn't the recipient's consent. Only
    /// promote the task the recipient actually heard and agreed to, on a
    /// separate cue. No private terms from the commission follow it.
    pub(crate) fn recipient_cue(
        &self,
        role: &WorkDivisionView,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<String> {
        let actor = self.state.actors.get(speaker)?;
        if role.step != "choose"
            || role.choice.as_deref() != Some("accept")
            || role.speaker != actor.name
            || role.helper == actor.name
            || role.recipient.as_ref() != Some(&actor.name)
            || role.condition.is_some()
            || role.relay.is_some()
            || draft.contains(['"', '“', '”', ';', '\n'])
        {
            return None;
        }
        let mut history = self.division_history().filter(|(r, _)| r.origin == role.origin);
        let (latest, present) = history.next()?;
        if latest.source != role.source || !present.contains(speaker) || !audience.is_subset(present) {
            return None;
        }
        let (asked, heard) = history.next()?;
        if !heard.contains(speaker)
            || !audience.is_subset(heard)
            || asked.recipient != role.recipient
            || !self.carried_job(asked)
        {
            return None;
        }
        let question = asked.answer.trim().strip_suffix('?')?;
        let question = question.split_once(',').map_or(question, |(_, q)| q.trim());
        let task = ["Would you ", "Could you ", "Will you ", "Can you "].iter().find_map(|prefix| {
            question
                .get(..prefix.len())?
                .eq_ignore_ascii_case(prefix)
                .then(|| question[prefix.len()..].trim())
        })?;
        // A carried question is speech. Courtesy belongs to the question,
        // never to the action the recipient must agree to perform.
        let task = task.strip_prefix("please ").unwrap_or(task).trim();
        let consent = normalized(&role.answer);
        let yes = consent.trim_end_matches(['.', '!']);
        let agreed = ["yes, i can ", "yes, i will ", "yes, i'll ", "yes, i'd ", "yes, i could "]
            .iter()
            .find_map(|prefix| yes.strip_prefix(prefix))?;
        // Preserve the complete answer in history. A concurrent manner
        // ("while keeping ...") can qualify a yes, but a contingent
        // promise ("while you ...", "if ...") cannot authorize execution.
        let agreed = match agreed.split_once(" while ") {
            Some((core, manner))
                if manner.split_whitespace().next().is_some_and(|w| w.ends_with("ing"))
                    && !manner.contains([',', '.', ';', '!'])
                    && !words(manner).any(|w| matches!(w.as_str(),
                        "if" | "unless" | "until" | "and" | "or" | "not" | "never" | "without")) => core,
            _ => agreed,
        };
        // Agreement alone cannot commit a transfer, resource spend, travel
        // or a locked practical trial. Keep these under their own rules.
        if words(task).any(|w| {
            matches!(
                w.as_str(),
                "borrow"
                    | "lend"
                    | "pay"
                    | "spend"
                    | "buy"
                    | "trade"
                    | "hand"
                    | "return"
                    | "transfer"
                    | "unlock"
                    | "deliver"
                    | "move"
                    | "travel"
                    | "use"
                    | "take"
            )
        }) || normalized(task).starts_with("give ")
            && !normalized(task)
                .split_whitespace()
                .any(|s| matches!(s, "cue" | "signal" | "sign" | "nod" | "wave" | "warning" | "call"))
            || !task.eq_ignore_ascii_case(agreed)
            || work_terms(task).is_empty()
            || Self::agreed_work_action(task) != task
            || words(task).any(|w| {
                matches!(
                    w.as_str(),
                    "if" | "unless" | "when" | "and" | "or" | "not" | "never" | "without" | "instead"
                )
            })
        {
            return None;
        }
        let command = draft.trim().trim_end_matches(['.', '!', '?']);
        let command = command
            .split_once(',')
            .filter(|(who, _)| {
                who.trim().eq_ignore_ascii_case(&actor.name)
                    || actor
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|n| who.trim().eq_ignore_ascii_case(n))
            })
            .map_or(command, |(_, rest)| rest.trim());
        if command.contains([',', '.', '!', '?']) || !Self::explicit_work_cue(command, task, false) {
            return None;
        }
        let line = normalized(command);
        let action = line.trim_end_matches(" now").trim_end_matches(" please");
        let exact =
            ["", "please ", "now ", "go ahead and ", "could you ", "can you ", "would you ", "will you "]
                .iter()
                .any(|prefix| action.strip_prefix(prefix).is_some_and(|s| s.eq_ignore_ascii_case(task)));
        (exact || matches!(action, "go ahead" | "your turn" | "over to you" | "take it from here"))
            .then(|| task.to_owned())
    }

    /// Identify an addressed job offer by its source without exposing
    /// the private wording of the original negotiation to its recipient.
    pub(crate) fn carried_job(&self, role: &WorkDivisionView) -> bool {
        role.step == "carry"
            && self
                .division_history()
                .find(|(prior, _)| prior.source == role.origin)
                .is_some_and(|(prior, _)| {
                    prior.helper_task.starts_with("ask ")
                        && prior.helper_task.contains(" to ")
                        && prior.recipient == role.recipient
                })
    }

    /// An answer asking for clarification leaves the same recipient free
    /// to answer again. This is never authority to carry out a job.
    pub fn open_preference(role: &WorkDivisionView, speaker: &str) -> bool {
        role.step == "choose"
            && role.speaker == speaker
            && role.recipient.as_deref() == Some(speaker)
            && role.choice.is_none()
            && role.answer.trim_end().ends_with('?')
            && role.helper_task.trim_end().ends_with(" it?")
            && role.helper_task.split_whitespace().any(|w| {
                matches!(w.to_ascii_lowercase().as_str(), "want" | "prefer" | "like")
            })
    }

    /// Only the person who offered a different way of doing the job can
    /// take it on. A preference alone isn't an agreement or a performance.
    pub fn accepted_revision<'a>(
        role: &'a WorkDivisionView,
        speaker: &str,
        draft: &str,
    ) -> Option<&'a str> {
        if role.step != "choose"
            || role.choice.as_deref() != Some("alternative")
            || role.recipient.as_deref()? != speaker
            || role.speaker != speaker
            || draft.contains(['?', '"', '“', '”'])
        {
            return None;
        }
        let text = normalized(draft);
        let assent = text.trim().trim_end_matches(['.', '!']);
        let task = [
            "I would rather ",
            "I'd rather ",
            "I’d rather ",
            "I prefer to ",
        ]
        .iter()
        .find_map(|prefix| role.answer.strip_prefix(prefix))?
        .trim_end_matches(['.', '!']);
        let proposed = words(task).collect::<Vec<_>>();
        if proposed.len() < 2
            || task.contains(['.', '!', '?', ';', ','])
            || proposed.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "and"
                        | "or"
                        | "if"
                        | "unless"
                        | "not"
                        | "instead"
                        | "never"
                        | "rather"
                        | "but"
                        | "without"
                )
            })
            || !words(&role.helper_task).any(|word| word == proposed[0])
            || !proposed[1..].iter().any(|word| {
                word.len() >= 3
                    && !matches!(word.as_str(), "the" | "your" | "and")
                    && words(&role.helper_task).any(|old| old == *word)
            })
        {
            return None;
        }
        let reply = assent.strip_suffix(". go ahead").unwrap_or(assent);
        let specific = reply
            .strip_suffix(" works for me")
            .or_else(|| reply.strip_suffix(" is fine with me"))
            .is_some_and(|subject| {
                let part = subject.strip_prefix("the ").unwrap_or(subject);
                part == "that" || proposed.iter().any(|word| word == part)
            });
        (specific
            || matches!(
                reply,
                "agreed" | "that works" | "let's do that" | "go ahead" | "your way works"
            ))
        .then_some(task)
    }

    /// An answer can refer to the immediately preceding pair of private
    /// utterances. Only the player's own request supplies the helper's task.
    /// The response must volunteer that same task. This is a new proposal,
    /// never a source for a performance or permission to act on other people.
    pub(crate) fn returned_offer(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(String, Option<String>)> {
        if audience.len() != 1 || !audience.contains(speaker) || draft.contains(['?', '"', '“', '”']) {
            return None;
        }
        let mut clauses = draft.split(['.', '!', '\n']).map(str::trim).filter(|s| !s.is_empty());
        let yes = normalized(clauses.next()?);
        if !matches!(yes.trim().replace(',', "").as_str(), "please do" | "yes please" | "go ahead" | "please go ahead") {
            return None;
        }
        let player = match clauses.next() {
            None => None,
            Some(line) => {
                let lower = line.to_ascii_lowercase();
                let prefix = ["i'll ", "i’ll ", "i will "].into_iter().find(|p| lower.starts_with(p))?;
                let part = line.get(prefix.len()..)?.trim();
                if clauses.next().is_some() || task_span(draft, Some(part), true).is_err() {
                    return None;
                }
                Some(part.to_owned())
            }
        };
        let receipt = self.receipts().last()?;
        let [first, _, last] = receipt.events() else { return None };
        let (Effect::Said(ask), Effect::Said(reply)) = (first.outcome(), last.outcome()) else {
            return None;
        };
        if ask.speaker != self.seed.player || ask.audience != *audience || reply.speaker != speaker
            || reply.audience.len() != 1 || !reply.audience.contains(&self.seed.player)
        {
            return None;
        }
        let ask = ask.text.trim().strip_suffix('?')?;
        let question = ask.rsplit(['.', '!', '\n']).next()?.trim();
        let (modal, body) = question.split_once(' ')?;
        let (you, job) = body.trim_start().split_once(' ')?;
        let job = job.trim();
        if !matches!(modal.to_ascii_lowercase().as_str(), "will" | "can" | "would" | "could")
            || !you.eq_ignore_ascii_case("you") || words(job).count() < 2
        {
            return None;
        }
        let offer = reply.text.trim_end_matches(['.', '!']).rsplit(['.', '!', '\n']).next()?.trim();
        let offer = normalized(offer);
        let offer = offer.strip_prefix("yes, ").unwrap_or(&offer);
        let exact = normalized(job);
        let (lead, tail) = offer.split_once(&exact)?;
        // Reuse the commitment check but require a direct first-person
        // offer. Do not infer a task from something being discussed.
        if !commits(offer, true) || !matches!(lead, "let me " | "i'll " | "i will " | "i can ")
            || !(tail.is_empty() || tail.starts_with(" for "))
        {
            return None;
        }
        if [ask, reply.text.as_str(), draft].iter().any(|s| {
            let lower = normalized(s);
            lower.contains("n't") || lower.contains(['"', '“', '”', ';', '?'])
                || words(&lower).any(|w| matches!(w.as_str(),
                    "if" | "unless" | "never" | "not" | "only" | "instead" | "pretend" | "or" | "otherwise"))
        }) {
            return None;
        }
        Some((job.to_owned(), player))
    }

    /// The named performer owns the proposed job. The listener can take
    /// responsibility for asking, never for the performer's consent.
    pub(crate) fn suggested_performer(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<ProposedDivision> {
        let (plan, question) = draft
            .split_once(['.', '?', '!', ';', '\n'])
            .unwrap_or((draft, ""));
        let lower = plan.to_ascii_lowercase();
        let (at, separator) = [
            " while i ",
            " and i ",
            " while i'll ",
            " while i’ll ",
            " and i'll ",
            " and i’ll ",
        ]
        .into_iter()
        .find_map(|s| lower.find(s).map(|at| (at, s)))?;
        let subject = plan[..at].trim().trim_end_matches(',').trim_end();
        let (name, role) = subject
            .to_ascii_lowercase()
            .match_indices(' ')
            .find_map(|(i, _)| {
                let (name, rest) = subject.split_at(i);
                let (modal, role) = rest.trim_start().split_once(char::is_whitespace)?;
                matches!(
                    modal.to_ascii_lowercase().as_str(),
                    "could" | "might" | "can" | "would"
                )
                .then_some((name, role.trim()))
            })?;
        let recipient = self.division_recipient(name, audience)?;
        if recipient.id.as_deref()? == speaker {
            return None;
        }
        let player = plan[at + separator.len()..].trim();
        let player = player
            .strip_prefix("can ")
            .or_else(|| player.strip_prefix("will "))
            .unwrap_or(player);
        let request = words(question).collect::<Vec<_>>();
        let request = request.iter().map(String::as_str).collect::<Vec<_>>();
        let first = name.split_whitespace().next()?.to_lowercase();
        let wants_ask = match request.as_slice() {
            ["could" | "can" | "will" | "would", "you", rest @ ..] | ["please", rest @ ..] => {
                rest.strip_prefix(&["please"]).unwrap_or(rest)
            }
            other => other,
        };
        let wants_ask = match wants_ask {
            ["ask", rest @ ..] | ["check", "with", rest @ ..] => {
                let rest = match rest {
                    [who, tail @ ..] if matches!(*who, "her" | "him" | "them") || *who == first => {
                        tail
                    }
                    other => other,
                };
                matches!(rest, [] | ["first"] | ["please"] | ["about", "it"])
            }
            _ => false,
        };
        let direct = wants_ask
            && role.split_whitespace().count() >= 2
            && player.split_whitespace().count() >= 2
            && !words(role)
                .any(|w| matches!(w.as_str(), "not" | "never" | "unless" | "if" | "instead"))
            && !words(player).any(|w| matches!(w.as_str(), "not" | "unless" | "if"));
        Some(ProposedDivision {
            performer: name.into(),
            task: role.into(),
            player: player.into(),
            ask_first: direct,
        })
    }

    fn division_recipient(
        &self,
        candidate: &str,
        audience: &BTreeSet<String>,
    ) -> Option<Recipient> {
        let candidate = candidate.trim();
        if candidate.is_empty() || candidate.len() > 80 || candidate.split_whitespace().count() > 4
        {
            return None;
        }
        let mut actors = self.state.actors.iter().filter(|(id, actor)| {
            *id != &self.seed.player
                && actor.alive
                && (actor.name.eq_ignore_ascii_case(candidate)
                    || actor
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|name| name.eq_ignore_ascii_case(candidate)))
        });
        if let Some((id, actor)) = actors.next() {
            return actors.next().is_none().then(|| Recipient {
                name: actor.name.clone(),
                id: Some(id.clone()),
                place: actor.location.clone(),
            });
        }
        // Background participants need an affirmative authored placement in a fact
        // these people share; a model's imagined visitor does not establish presence.
        if !candidate.split_whitespace().all(|w| {
            w.chars().next().is_some_and(char::is_uppercase)
                && w.chars()
                    .all(|c| c.is_alphabetic() || c == '-' || c == '\'')
        }) {
            return None;
        }
        let mut places = self.seed.locations.iter().filter(|loc| {
            let Some(name) = self.place_name_for_division(loc) else {
                return false;
            };
            self.seed.facts.values().any(|f| {
                audience.is_subset(&f.known_by)
                    && f.known_by.contains(&self.seed.player)
                    && placement(&f.proposition, candidate, &name)
            })
        });
        let loc = places.next()?;
        places.next().is_none().then(|| Recipient {
            name: candidate.into(),
            id: None,
            place: loc.clone(),
        })
    }

    fn duty_topic<'a>(&'a self, text: &str, speaker: &str) -> Option<DutyTopic<'a>> {
        DutyTopic::parse(text, speaker, self.state.actors.iter()
            .filter(|(id, _)| *id != &self.seed.player).map(|(_, actor)| actor.name.as_str()))
    }

    /// Bind the player's exact words to their own event, never the reply or
    /// the action they described. Dialogue, its witnesses and its provenance
    /// are already in the receipt, including in saves predating this route.
    fn shared_duty_exchange<'a>(
        &self, turn: &'a Receipt, audience: &BTreeSet<String>,
    ) -> Option<(u64, &'a str, &'a str, &'a CreatorDialogueEffects)> {
        let [first, middle, last] = turn.events() else { return None };
        if !first.witnesses().contains(&self.seed.player) || !audience.is_subset(first.witnesses()) {
            return None;
        }
        let (Effect::Said(ask), Effect::CreatorDialogue(change), Effect::Said(reply)) =
            (first.outcome(), middle.outcome(), last.outcome()) else { return None };
        if ask.speaker != self.seed.player || !audience.is_subset(&ask.audience)
            || change.input_kind != Some(CreatorInputKind::Dialogue)
            || change.practical || change.checked_action.is_some()
            || !ask.audience.contains(&reply.speaker)
        {
            return None;
        }
        Some((first.sequence(), &ask.text, &reply.speaker, change))
    }

    /// A pronoun needs the current exchange. Never hunt through intervening
    /// topics, changes of speaker or private answers for something to quote.
    fn prior_duty_topic<'a>(
        &'a self, speaker: &str, audience: &BTreeSet<String>, kind: DutyQuestion,
    ) -> Option<DutyTopic<'a>> {
        let name = &self.state.actors.get(speaker)?.name;
        for turn in self.receipts().iter().rev().take(6) {
            let (_, ask, respondent, change) = self.shared_duty_exchange(turn, audience)?;
            if respondent != speaker || !turn.events().iter().all(|e| audience.is_subset(e.witnesses())) {
                return None;
            }
            let body = ask.trim().strip_suffix('?').unwrap_or_else(|| ask.trim().trim_end_matches(['.', '!']));
            if !change.gameplay.iter().any(|g| matches!(g.title.as_str(), "Player report" | "Work account" | "Player claim")) {
                return None;
            }
            if duty_followup(body, name).is_some() { continue; }
            let mut topic = self.duty_topic(body, name)?;
            topic.kind = kind;
            return Some(topic);
        }
        None
    }

    fn last_witnessed_duty(&self, speaker: &str, audience: &BTreeSet<String>) -> Option<NamedDutyAccount> {
        let turn = self.receipts().last()?;
        let (_, _, respondent, change) = self.shared_duty_exchange(turn, audience)?;
        if respondent != speaker || !turn.events().iter().all(|e| audience.is_subset(e.witnesses())) {
            return None;
        }
        let source = change.gameplay.iter().find(|g| g.title == "Work account")?.agreement?;
        let (role, _) = self.division_history().find(|(r, seen)| {
            seen.contains(&self.seed.player) && audience.is_subset(seen)
                && r.source == source && r.step == "perform" && r.helper == r.speaker && !r.answer.is_empty()
        })?;
        Some(NamedDutyAccount {
            helper: role.helper.clone(), asks_terms: false, specific_action: true,
            receipt: Some((source, role.answer.clone())), unconfirmed: None, witnessed: true,
            alternatives: Some([
                format!("I watched {} do it.", role.helper),
                format!("I was right there with {}. I saw it myself.", role.helper),
            ]),
        })
    }

    fn duty_response(
        &self, speaker: &str, audience: &BTreeSet<String>, draft: &str,
    ) -> Option<NamedDutyAccount> {
        let name = &self.state.actors.get(speaker)?.name;
        let question = draft.strip_suffix('?').unwrap_or_else(|| draft.trim_end_matches(['.', '!']));
        let followup = duty_followup(question, name);
        let brief = matches!(followup, Some(DutyQuestion::Source | DutyQuestion::Witness));
        // The latest reply may have answered a broad question like “What
        // did Mira actually do?” Follow its verified source, even if there
        // is no verb or object to parse in the question. A promise is not
        // a performance. Recheck both audiences before reading the action.
        if brief {
            if let Some(account) = self.last_witnessed_duty(speaker, audience) {
                return Some(account);
            }
        }
        let topic = match followup {
            Some(kind) => self.prior_duty_topic(speaker, audience, kind)?,
            None => {
                let topic = self.duty_topic(question, name)?;
                if topic.kind == DutyQuestion::Source {
                    if draft.ends_with('?') || draft.chars().count() > 160 { return None; }
                    let direct = topic.witnessed(&self.seed.player, audience, self.division_history());
                    return Some(if direct.witnessed { direct } else { topic.acknowledge() });
                }
                topic
            }
        };
        let account = topic.witnessed(&self.seed.player, audience, self.division_history());
        if account.witnessed { return Some(account); }

        for turn in self.receipts().iter().rev() {
            let Some((id, claim, listener, _)) = self.shared_duty_exchange(turn, audience) else { continue };
            if claim.contains('?') || claim.chars().count() > 160 { continue; }
            let Some(addressee) = self.state.actors.get(listener) else { continue };
            let body = claim.trim().trim_end_matches(['.', '!']);
            if self.duty_topic(body, &addressee.name).is_some_and(|report| topic.matches_report(&report)) {
                let overheard = (listener != speaker).then_some(addressee.name.as_str());
                return Some(topic.reported(id, claim, overheard, audience.len() > 1, brief));
            }
        }
        Some(account)
    }

    /// A named helper’s commitment and performance are separate events.
    pub(crate) fn named_duty_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<NamedDutyAccount> {
        if !audience.contains(speaker) { return None; }
        if let Some(account) = self.duty_response(speaker, audience, draft.trim()) {
            return Some(account);
        }
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', '!', ';', '"', '“']) {
            return None;
        }
        let terms: Vec<_> = words(question).collect();
        let has = |word: &str| terms.iter().any(|w| w == word);
        if !has("what") || !terms.iter().any(|w| matches!(w.as_str(), "did" | "had" | "has" | "was"))
            || terms.iter().any(|w| matches!(w.as_str(), "if" | "instead" | "would" | "else" | "before" | "after" | "and"))
        {
            return None;
        }
        let asks_terms = terms.iter().any(|w| matches!(w.as_str(),
            "agree" | "agreed" | "promise" | "promised" | "volunteer" | "volunteered" | "accept" | "accepted"));
        if !asks_terms && !has("done") && !(has("do") && has("actually")) {
            return None;
        }
        // Only the grammatical subject of this question. A helper named
        // as a recipient ("what did you promise Jo?") isn't the author.
        let start = terms.iter().position(|s| s == "what")?;
        let subject = match &terms[start + 1..] {
            [was, it, name, ..] if was == "was" && it == "it" => name,
            [aux, name, ..] if matches!(aux.as_str(), "did" | "has" | "had") => name,
            _ => return None,
        };
        let mut people = self.state.actors.iter().filter(|(id, a)| {
            *id != &self.seed.player && id.as_str() != speaker &&
                words(&a.name).next().as_ref() == Some(subject)
        });
        let (_, actor) = people.next().filter(|_| people.next().is_none())?;
        let witnessed = self.division_history().find(|(r, seen)| {
            r.speaker == actor.name && r.helper == actor.name && !r.answer.is_empty()
                && seen.contains(&self.seed.player) && audience.is_subset(seen)
                && matches!(r.step.as_str(), "accept" | "counter" | "decline" | "perform" | "carry")
        }).map(|(r, _)| r);
        let quoted = witnessed.and_then(|latest| {
            if asks_terms {
                self.division_history().find(|(r, seen)| r.origin == latest.origin
                    && r.speaker == actor.name && r.helper == actor.name && !r.answer.is_empty()
                    && seen.contains(&self.seed.player) && audience.is_subset(seen)
                    && matches!(r.step.as_str(), "accept" | "counter" | "decline"))
                    .map(|(r, _)| (r.source, r.answer.clone()))
            } else {
                matches!(latest.step.as_str(), "perform" | "carry")
                    .then(|| (latest.source, latest.answer.clone()))
            }
        });
        Some(NamedDutyAccount {
            helper: actor.name.clone(), asks_terms, specific_action: false,
            receipt: quoted, unconfirmed: None, alternatives: None, witnessed: false,
        })
    }

    fn division_history(&self) -> impl Iterator<Item = (&WorkDivisionView, &BTreeSet<String>)> {
        self.receipts()
            .iter()
            .rev()
            .flat_map(|r| r.events().iter().rev())
            .filter_map(|e| {
                let Effect::CreatorDialogue(effect) = e.outcome() else {
                    return None;
                };
                let entry = effect
                    .gameplay
                    .iter()
                    .rev()
                    .find_map(|g| g.division.as_ref())?;
                Some((entry, e.witnesses()))
            })
    }
    /// A visiting companion can ask a named listener a question without a
    /// formal division of work. Only the people who heard it may review it.
    pub fn direct_questions(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Vec<(u64, String, [String; 2])> {
        let Some(listener) = self.state.actors.get(speaker) else {
            return vec![];
        };
        let Some(first) = listener.name.split_whitespace().next() else {
            return vec![];
        };
        self.receipts()
            .iter()
            .rev()
            .flat_map(|r| r.events().iter().rev())
            .filter_map(|event| {
                let Effect::Said(said) = event.outcome() else { return None };
                if said.speaker == speaker || said.speaker == self.seed.player
                    || !event.witnesses().contains(speaker) || !audience.is_subset(event.witnesses())
                    || !said.text.trim_end().ends_with('?') || said.text.chars().count() > 170
                {
                    return None;
                }
                let address = said.text.split_once(',')?.0.trim();
                if !address.eq_ignore_ascii_case(first) && !address.eq_ignore_ascii_case(&listener.name) {
                    return None;
                }
                let actor = &self.state.actors.get(&said.speaker)?.name;
                let short = actor.split_whitespace().next()?;
                Some((event.sequence(), actor.clone(), [
                    format!("{short} asked me: “{}”", said.text),
                    format!("I heard {actor} say: “{}”", said.text),
                ]))
            })
            .take(6)
            .collect()
    }

    pub(crate) fn question_target<'a>(
        &self,
        event: &'a crate::contracts::AcceptedEvent,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<(&'a String, &'a String)> {
        let Effect::Said(line) = event.outcome() else { return None };
        if line.speaker != speaker || !audience.is_subset(event.witnesses())
            || !event.witnesses().contains(&self.seed.player)
            || !line.text.ends_with('?') || line.text.chars().count() > 170
        {
            return None;
        }
        let address = line.text.split_once(',')?.0.trim();
        let mut matches = line.audience.iter()
            .filter(|id| *id != &self.seed.player && event.witnesses().contains(*id))
            .filter(|id| self.state.actors.get(*id).is_some_and(|actor| {
                address.eq_ignore_ascii_case(&actor.name)
                    || actor.name.split_whitespace().next().is_some_and(|n| address.eq_ignore_ascii_case(n))
            }));
        let id = matches.next()?;
        matches.next().is_none().then_some((id, &line.text))
    }

    /// An unobserved private conversation cannot answer the asker's
    /// question. Do not skip travel, an action or an observed conversation.
    pub(crate) fn last_addressed_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<(u64, String, String)> {
        let event = self.receipts().iter().rev().take(5)
            .map_while(|r| r.events().last())
            .find(|e| e.witnesses().contains(speaker) || !matches!(e.outcome(), Effect::Said(_)))?;
        let (id, question) = self.question_target(event, speaker, audience)?;
        Some((event.sequence(), self.state.actors.get(id)?.name.clone(), question.clone()))
    }

    /// Quote only the listener's own most recent words. A question is
    /// never proof of a choice. Both lines must be known to all present.
    pub(crate) fn heard_after_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<(u64, String, String)> {
        let mut turns = self.receipts().iter().rev();
        let speech = turns.next()?.events().last()?;
        let Effect::Said(reply) = speech.outcome() else { return None };
        let shared = |event: &crate::contracts::AcceptedEvent| {
            event.witnesses().contains(speaker) && event.witnesses().contains(&self.seed.player)
                && audience.is_subset(event.witnesses())
        };
        if reply.speaker == speaker || reply.speaker == self.seed.player || !shared(speech)
            || reply.text.chars().count() > 170
        {
            return None;
        }
        let person = &self.state.actors.get(&reply.speaker)?.name;
        // A short aside to the asker may intervene. Stop at another
        // participant, a scene change, or a different addressed question.
        for turn in turns.take(4) {
            let event = turn.events().last()?;
            let Effect::Said(line) = event.outcome() else { return None };
            if !shared(event) || line.speaker != speaker { return None; }
            if !line.text.ends_with('?') { continue; }
            if self.question_target(event, speaker, audience)?.0 != &reply.speaker {
                return None;
            }
            return Some((speech.sequence(), person.clone(), reply.text.clone()));
        }
        None
    }

    pub fn witnessed_division(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<WorkDivisionView> {
        let mut view = self.division_for(speaker, audience, true, true)?;
        shift::enrich(self, speaker, audience, &mut view);
        Some(view)
    }
    /// Resolve a question about the addressee's part of the *next* check.
    /// A completed trial, privately accepted role, or other person's job
    /// cannot supply the terms of an answer to this audience.
    pub(in crate::engine) fn pending_work_choice(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
    ) -> Option<(Option<u64>, Vec<String>)> {
        let question = question.strip_prefix(&["from".into()]).unwrap_or(question);
        let subject = question.strip_prefix(&["which".into()])?;
        let (target, asked_action) = (1..=5)
            .filter_map(|index| {
                let (target, tail) = subject.split_at_checked(index)?;
                let action = [
                    &["will", "you"][..],
                    &["are", "you", "going", "to"],
                    &["are", "you", "planning", "to"],
                    &["do", "you", "plan", "to"],
                    &["do", "you", "want", "to"],
                ]
                .into_iter()
                .find_map(|frame| {
                    let prefix = tail.get(..frame.len())?;
                    prefix
                        .iter()
                        .zip(frame)
                        .all(|(word, expected)| word == expected)
                        .then_some(&tail[frame.len()..])
                })?;
                if action
                    .iter()
                    .any(|word| matches!(word.as_str(), "then" | "afterward" | "also"))
                {
                    return None;
                }
                Some((target, action.first()?.as_str()))
            })
            .next()?;
        let handling = |word| matches!(word, "hold" | "steady" | "keep" | "support" | "brace");
        if !(handling(asked_action)
            || matches!(asked_action, "check" | "inspect" | "watch" | "read"))
        {
            return None;
        }
        let unknown = || {
            (
                None,
                vec![
                    "Which check are we talking about? Tell me what you want me to do on this try."
                        .into(),
                    "Let's go over the setup first. Which part are you asking me about?".into(),
                ],
            )
        };
        let actor = self.state.actors.get(speaker)?;
        let player = self.state.actors.get(&self.seed.player)?;
        if !player.alive || !actor.alive || player.location != actor.location {
            return None;
        }
        let Some((role, witnesses)) = self.division_history().find(|(entry, witnesses)| {
            entry.helper == actor.name && entry.step != "checkpoint" && witnesses.contains(speaker)
        }) else {
            return Some(unknown());
        };
        if role.step != "accept"
            || role.recipient.is_some()
            || role.condition.is_some()
            || !audience.is_subset(witnesses)
            || self
                .receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .take_while(|event| event.sequence() > role.source)
                .any(|event| {
                    matches!(event.outcome(), Effect::Moved { actor, .. }
                    if actor == speaker || actor == &self.seed.player)
                })
        {
            return Some(unknown());
        }
        let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
        let terms = words(task).collect::<Vec<_>>();
        let task_matches = terms
            .iter()
            .any(|word| word == asked_action || handling(asked_action) && handling(word));
        if !task_matches {
            return Some(unknown());
        }
        use crate::story_authoring::creator_noun_key as noun;
        let unresolved = terms
            .windows(2)
            .any(|span| span == ["choose", "which"] || span == ["one", "of"]);
        let other = terms.iter().any(|word| word == "other");
        let recorded_object = terms
            .windows(2)
            .find(|span| span[0] == "which")
            .map(|span| span[1].as_str());
        let requested_object = target
            .last()
            .filter(|word| !matches!(word.as_str(), "one" | "ones"));
        let fixture = requested_object.map(String::as_str).or(recorded_object);
        let in_scene = |name: &str| {
            let singular = [noun(name).to_owned()];
            let plural = [format!("{}s", singular[0])];
            self.fixture_in_current_scene(speaker, &singular)
                || self.fixture_in_current_scene(speaker, &plural)
        };
        if let Some(name) = fixture {
            if !terms.iter().any(|word| noun(word) == noun(name)) {
                return Some(unknown());
            }
            if handling(asked_action) && (unresolved || other) && in_scene(name) {
                let object = noun(name);
                let lines = if other {
                    vec![
                        format!("I’ll steady the other {object}. Point out the one you’re going to test."),
                        format!("Show me which {object} you plan to test and I’ll keep the other still."),
                    ]
                } else {
                    vec![
                        format!("I haven’t picked a {object} yet. Point out the one you want to test and I’ll steady the other."),
                        format!("Let’s pick which {object} you want to test first. I can steady the other."),
                    ]
                };
                return Some((Some(role.source), lines));
            }
        } else if unresolved || other {
            return Some(unknown());
        }
        if task.len() > 165
            || task.chars().any(char::is_control)
            || terms
                .iter()
                .any(|word| matches!(word.as_str(), "my" | "our" | "your" | "me" | "us"))
        {
            return Some(unknown());
        }
        let task = task.trim_end_matches(['.', '!', '?']);
        Some((
            Some(role.source),
            vec![
                format!("I’ll {task}, as we agreed."),
                format!("My part is to {task}. That's still the plan."),
            ],
        ))
    }

    fn inspection_support(task: &str) -> Option<Vec<String>> {
        let terms = work_terms(Self::agreed_work_action(task));
        let [verb, object @ .., stability] = terms.as_slice() else {
            return None;
        };
        (matches!(verb.as_str(), "hold" | "keep")
            && matches!(stability.as_str(), "still" | "steady")
            && !object.is_empty()
            && !object
                .iter()
                .any(|word| matches!(word.as_str(), "it" | "them" | "and" | "or" | "your" | "my")))
        .then(|| object.to_vec())
    }

    fn describes_inspection_support(terms: &[String], target: &[String]) -> bool {
        let [who, action, rest @ ..] = terms else {
            return false;
        };
        who == "i"
            && matches!(action.as_str(), "hold" | "keep")
            && rest
                .strip_prefix(target)
                .and_then(|rest| rest.first())
                .is_some_and(|word| matches!(word.as_str(), "still" | "steady"))
            && !rest.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "not"
                        | "never"
                        | "if"
                        | "would"
                        | "almost"
                        | "pretend"
                        | "release"
                        | "drop"
                        | "let"
                )
            })
    }

    fn inspection_setup_line(target: &[String]) -> String {
        format!(
            "I want us both ready before I start. Hold the {} steady and tell me when you're set.",
            target.join(" ")
        )
    }

    /// A helper can ask the player to prepare their own agreed part. This
    /// names the setup without asserting an unseen obstacle or a result.
    pub fn inspection_setup_request(task: &str, draft: &str) -> Option<String> {
        let target = Self::inspection_support(task)?;
        let describes_ready = draft
            .split_inclusive(['.', '!', ';', '?', '\n'])
            .any(|clause| {
                let clause = clause.trim().to_ascii_lowercase().replace('’', "'");
                if clause.ends_with('?') {
                    return false;
                }
                let present = clause
                    .strip_prefix("i'm holding ")
                    .or_else(|| clause.strip_prefix("i am holding "))
                    .map(|tail| format!("i hold {tail}"))
                    .or_else(|| {
                        clause
                            .strip_prefix("i'm keeping ")
                            .or_else(|| clause.strip_prefix("i am keeping "))
                            .map(|tail| format!("i keep {tail}"))
                    });
                Self::describes_inspection_support(
                    &work_terms(present.as_deref().unwrap_or(&clause)),
                    &target,
                )
            });
        (!describes_ready).then(|| Self::inspection_setup_line(&target))
    }

    fn inspection_setup_subject(terms: &[String]) -> Option<(&str, &[String])> {
        let setup_question = terms
            .first()
            .is_some_and(|word| matches!(word.as_str(), "what" | "how"))
            && terms
                .iter()
                .take(6)
                .any(|word| matches!(word.as_str(), "need" | "needs" | "ready" | "waiting"));
        if !setup_question {
            return None;
        }
        let before = terms.iter().position(|word| word == "before")?;
        let tail = terms[before + 1..].strip_prefix(&["you".into()])?;
        let [verb, topic @ ..] = tail.strip_prefix(&["can".into()]).unwrap_or(tail) else {
            return None;
        };
        (!topic.is_empty() && matches!(verb.as_str(), "read" | "check" | "inspect"))
            .then_some((verb.as_str(), topic))
    }

    /// When the speaker has no matching, shared task, ask for the aim of
    /// the check. The question itself is not evidence of a prior inspection.
    pub(in crate::engine) fn inspection_setup_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
    ) -> Option<(Option<u64>, Vec<String>)> {
        let (verb, requested) = Self::inspection_setup_subject(question)?;
        let helper = &self.state.actors.get(speaker)?.name;
        if let Some(role) = self
            .division_for(speaker, audience, true, true)
            .filter(|role| {
                role.helper == *helper
                    && role.recipient.is_none()
                    && self
                        .division_history()
                        .find(|(entry, _)| entry.origin == role.origin)
                        .is_some_and(|(entry, _)| entry.source == role.source)
            })
        {
            let agreement = work_terms(Self::work_action_for_helper(&role.helper_task, helper));
            let held = Self::inspection_support(&role.player_task);
            if let [action, object @ ..] = agreement.as_slice() {
                let object = if object == ["it"] {
                    held.as_deref().unwrap_or(object)
                } else {
                    object
                };
                let named = requested
                    .iter()
                    .skip_while(|word| matches!(word.as_str(), "a" | "an" | "the"))
                    .take_while(|word| !matches!(word.as_str(), "again" | "now" | "today" | "next"))
                    .cloned()
                    .collect::<Vec<_>>();
                if action == verb
                    && !named.is_empty()
                    && (named == ["it"] || object.ends_with(&named))
                {
                    match role.step.as_str() {
                        "accept" => return Some((Some(role.source), vec![
                            "My part is still open. What would count as a useful check for you?".into(),
                        ])),
                        "perform" => return Some((Some(role.source), vec![
                            "I did the agreed check. What would you like me to look for this time?".into(),
                        ])),
                        _ => {}
                    }
                }
            }
        }
        Some((None, vec![
            "What are you trying to find out? Point me to the part you want me to look at.".into(),
            "Show me which part you want checked and tell me what would count as a useful reading.".into(),
        ]))
    }

    /// A player can get the setup ready without cueing an inspection. Ground
    /// the reply in the agreed roles and their current stage.
    pub(in crate::engine) fn coordinated_inspection_status(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<(u64, Vec<String>)> {
        let actor = self.state.actors.get(speaker)?;
        let player = self.state.actors.get(&self.seed.player)?;
        if !player.alive || actor.location != player.location || draft.contains(['“', '”', '"'])
        {
            return None;
        }
        let role = self.division_for(speaker, audience, true, true)?;
        if !matches!(role.step.as_str(), "accept" | "perform")
            || role.helper != actor.name
            || role.recipient.is_some()
            || role.condition.is_some()
            || self.duty_event_gate(role.source, speaker).is_some()
            || self
                .division_history()
                .find(|(view, _)| view.origin == role.origin)?
                .0
                .source
                != role.source
            || self
                .receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .take_while(|event| event.sequence() > role.source)
                .any(|event| {
                    matches!(event.outcome(), Effect::Moved { actor, .. }
                    if actor == speaker || actor == &self.seed.player)
                })
        {
            return None;
        }

        let object = Self::inspection_support(&role.player_task)?;
        let helper = Self::work_action_for_helper(&role.helper_task, &role.helper);
        let helper_terms = work_terms(helper);
        let (inspection, topic) = helper_terms.split_first()?;
        let topic = if topic == ["it"] {
            object.as_slice()
        } else {
            topic
        };
        if topic.is_empty()
            || topic.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "and" | "or" | "before" | "after" | "while" | "then"
                )
            })
        {
            return None;
        }
        let stem = |word: &str| {
            word.trim_end_matches("ing")
                .trim_end_matches("ed")
                .to_owned()
        };
        let names_topic = |word: &str| topic.iter().any(|name| stem(name) == stem(word));
        let status_prefix = ["did".into(), "you".into(), inspection.clone()];
        let completed = match inspection.as_str() {
            "read" => "read",
            "inspect" => "inspected",
            "check" => "checked",
            _ => return None,
        };

        let mut holding = false;
        let mut asks_status = false;
        let mut asks_result = false;
        let mut asks_setup = false;
        for clause in draft
            .split_inclusive(['.', '!', ';', '?', '\n'])
            .map(str::trim)
        {
            let terms = work_terms(clause);
            if clause.ends_with('?') {
                asks_status |= terms.strip_prefix(&status_prefix).is_some_and(|tail| {
                    tail.first()
                        .is_some_and(|word| word == "it" || names_topic(word))
                });
                asks_result |= terms.starts_with(&["what".into(), "do".into(), "you".into()])
                    && matches!(
                        terms.get(3).map(String::as_str),
                        Some("see" | "notice" | "read" | "make")
                    )
                    || terms.starts_with(&[
                        "what".into(),
                        "can".into(),
                        "you".into(),
                        "see".into(),
                    ]);
                if recipe.guided_inspection_setup() {
                    asks_setup |=
                        Self::inspection_setup_subject(&terms).is_some_and(|(verb, topic)| {
                            verb == inspection.as_str()
                                && topic
                                    .first()
                                    .is_some_and(|word| word == "it" || names_topic(word))
                        });
                }
                continue;
            }
            holding |= Self::describes_inspection_support(&terms, &object);
        }
        if role.step == "perform" && asks_status {
            return Some((
                role.source,
                vec![format!(
                    "I {completed} it. We can go over what I noted before drawing a conclusion."
                )],
            ));
        }
        if role.step == "accept" && asks_setup {
            return Some((role.source, vec![Self::inspection_setup_line(&object)]));
        }
        if role.step != "accept" || !(asks_status || holding && asks_result) {
            return None;
        }
        Some((
            role.source,
            vec![
                format!("I haven’t {completed} it yet. Keep it steady and wait for my cue."),
                format!(
                    "Hold it there. I haven’t {completed} it yet. I’ll tell you when I’m ready."
                ),
            ],
        ))
    }

    /// If the player does their part of a live observation task, the
    /// witness can complete the report immediately. This does not verify a
    /// physical effect outside the scene or perform the player's action for them.
    pub fn agreed_observation_attempt(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String)> {
        let role = self.division_for(speaker, audience, true, true)?;
        if role.step != "accept"
            || role.recipient.is_some()
            || role.helper != self.state.actors.get(speaker)?.name
            || self
                .division_history()
                .find(|(v, _)| v.origin == role.origin)?
                .0
                .source
                != role.source
        {
            return None;
        }
        let helper = words(&role.helper_task).collect::<Vec<_>>();
        if !helper.iter().any(|term| {
            matches!(
                term.as_str(),
                "tell" | "watch" | "see" | "describe" | "report" | "notice" | "observe" | "check"
            )
        }) {
            return None;
        }
        let motion = self.observation_motion(speaker, draft)?;
        let action = words(&motion).nth(1)?;
        let verb = match action.as_str() {
            "held" => "hold",
            "raised" => "raise",
            "lowered" => "lower",
            "brought" => "bring",
            "pinched" => "pinch",
            "tapped" => "tap",
            "knocked" => "knock",
            other => other,
        };
        let player = words(&role.player_task).collect::<Vec<_>>();
        if !player.iter().any(|task| task == verb || task == &action) {
            return None;
        }
        let question = draft.split_inclusive('?').find(|part| {
            part.ends_with('?')
                && words(part).any(|word| {
                    matches!(
                        word.as_str(),
                        "what" | "which" | "whether" | "how" | "could" | "did" | "does" | "see"
                    )
                })
        })?;
        let q = words(question.rsplit(['.', ';', '!', '\n']).next()?).collect::<Vec<_>>();
        let on_topic = helper.iter().any(|term| {
            term.len() >= 4
                && !matches!(
                    term.as_str(),
                    "could"
                        | "would"
                        | "should"
                        | "that"
                        | "this"
                        | "what"
                        | "when"
                        | "while"
                        | "tell"
                        | "watch"
                        | "notice"
                        | "about"
                        | "just"
                )
                && q.iter()
                    .any(|word| word.trim_end_matches('s') == term.trim_end_matches('s'))
        });
        let has_motion_term = |term: &str| words(&motion).any(|word| word == term);
        let changed_pose = ["apart", "together", "left", "right"]
            .iter()
            .any(|term| player.iter().any(|word| word == term) && !has_motion_term(term));
        let changed_fixture = player
            .iter()
            .position(|term| matches!(term.as_str(), "above" | "over" | "beside" | "near"))
            .and_then(|at| player[at + 1..].last())
            .is_some_and(|fixture| !has_motion_term(fixture));
        (on_topic && !changed_pose && !changed_fixture).then_some((role.source, motion))
    }

    /// A timing question has one subject. Do not use a question about the
    /// purpose of a job, an offer of another job, or a negative question.
    pub fn checks_task_timing(task: &str, line: &str) -> bool {
        let Some(q) = line.trim().strip_suffix('?') else { return false; };
        if q.contains(['?', '.', '!', ';', '"', '“', '”', '\n']) {
            return false;
        }
        let words = work_terms(q);
        let [modal, who, rest @ ..] = words.as_slice() else { return false; };
        if who != "i" || !matches!(modal.as_str(), "shall" | "should" | "can" | "may" | "could") {
            return false;
        }
        let end = rest.len() - usize::from(rest.last().is_some_and(|w| w == "now"));
        let start = usize::from(rest.first().is_some_and(|w| w == "still"));
        // A helper asking about the player's “my” or “me” must
        // address the player. Keep the stored task in its original voice.
        let spoken = Self::reciprocal_task(task);
        end > start && (rest[start..end] == work_terms(task)
            || spoken.is_some_and(|s| rest[start..end] == work_terms(&s)))
    }

    fn restates_player_task(role: &WorkDivisionView, part: &str) -> bool {
        part.strip_prefix("i'll ").or_else(|| part.strip_prefix("i will "))
            .is_some_and(|task| !task.is_empty()
                && task.split_whitespace().eq(normalized(&role.player_task).split_whitespace()))
    }

    /// Interpretation only. Do not turn half a revised arrangement into
    /// permission to carry out the earlier job. Archived inputs keep their
    /// original procedure for validating the recorded decision.
    pub fn revises_share_with_cue(role: &WorkDivisionView, draft: &str) -> bool {
        if !Self::simple_pair(role, draft) { return false; }
        let text = normalized(draft);
        let clauses = text.split(['.', '!', '\n']).map(str::trim)
            .filter(|s| !s.is_empty()).collect::<Vec<_>>();
        clauses.iter().any(|s| {
            let cue = s.strip_prefix("please ").unwrap_or(s);
            Self::handoff_tail(cue).is_some_and(|tail| matches!(tail.trim(), "" | "now"))
        }) && clauses.iter().any(|s| {
            s.starts_with("i won't ") || s.starts_with("i will not ")
                || (s.starts_with("i'll ") || s.starts_with("i will "))
                    && !Self::restates_player_task(role, s)
        })
    }

    /// Accept elliptical assent only immediately after this helper asked
    /// to rejoin a witnessed pair. The original task still owns
    /// every condition, permission, and the completed-work check.
    pub(crate) fn confirms_paused_part(
        &self,
        role: &WorkDivisionView,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> bool {
        if audience.len() != 1 || !audience.contains(speaker)
            || draft.contains(['?', '"', '“', '”', ';'])
        {
            return false;
        }
        let text = normalized(draft);
        // A future restatement of my agreed share is neither a new
        // invitation nor proof I performed it. Require exactly one
        // independent cue and one matching promise. Keep the full
        // input on the receipt; only the helper can act on this turn.
        let mut clauses = text.split(['.', '!', '\n']).map(str::trim).filter(|s| !s.is_empty());
        let first = clauses.next().unwrap_or_default();
        let cue = match (clauses.next(), clauses.next()) {
            (Some(other), None) if Self::restates_player_task(role, other) => first,
            (Some(other), None) if Self::restates_player_task(role, first) => other,
            (None, None) if !draft.contains('\n') => text.trim().trim_end_matches(['.', '!']),
            _ => return false,
        };
        let reply = cue.replace(',', "");
        if matches!(reply.as_str(), "yes" | "yes please" | "please do" | "yes now") {
            return self.has_timing_question(role, speaker, audience);
        }
        // A helper reminding me who they are waiting for is not an
        // invitation to recruit them again. Require a complete handoff
        // with explicit timing and the same pair's current hold.
        let cue = reply.strip_prefix("yes ").unwrap_or(&reply);
        let cue = cue.strip_prefix("please ").unwrap_or(cue);
        if !Self::direct_helper(role, draft) || role.cover_line.is_some()
            || Self::handoff_tail(cue).is_none_or(|tail| tail.trim() != "now")
        {
            return false;
        }
        self.live_pair_context(role, speaker, audience)
    }

    // An order can end with a request for acknowledgment. Unlike a
    // question about cancelling, its independent clause is imperative.
    pub fn dismisses_pair(role: &WorkDivisionView, draft: &str) -> bool {
        let text = normalized(draft);
        let text = text.trim().trim_end_matches(['.', '!']);
        let text = text.split_once(',').and_then(|(lead, rest)| {
            Self::simple_acknowledgment(lead, &role.helper)
                .then(|| rest.trim().strip_prefix("but ").unwrap_or(rest.trim()))
        }).unwrap_or(text);
        let order = match text.split_once(',') {
            Some((order, tag)) if matches!(tag.trim().split_whitespace().collect::<Vec<_>>().as_slice(),
                ["is", "that", "clear?" | "understood?"]) => order.trim(),
            Some(_) => return false,
            None => text,
        };
        if !Self::direct_helper(role, order) || role.cover_line.is_some() {
            return false;
        }
        let terms = order.split_whitespace().collect::<Vec<_>>();
        let terms = terms.strip_prefix(&["please"]).unwrap_or(&terms);
        let target = match terms {
            ["cancel", target @ ..] | ["call", target @ .., "off"] => target,
            ["forget", target @ ..] if target.len() == 2 => target,
            _ => return false,
        };
        matches!(target, ["it" | "that"] | ["the" | "our", "plan" | "agreement"])
    }

    // Only cross a complete social acknowledgment. A thank-you can
    // introduce a refusal or an entirely new instruction, so a positive
    // prefix or a generated answer alone cannot keep a cue live.
    pub fn simple_acknowledgment(draft: &str, speaker: &str) -> bool {
        let lower = normalized(draft);
        let name = normalized(speaker);
        let first = name.split_whitespace().next().unwrap_or("");
        let mut thanks = false;
        for clause in lower.split([',', '.', '!', '—']) {
            let clause = clause.trim();
            if clause.is_empty() || clause == first || clause == name {
                continue;
            }
            let words: Vec<_> = clause.split_whitespace().collect();
            match words.as_slice() {
                ["thanks"] | ["many", "thanks"] | ["thank", "you"]
                | ["i", "appreciate", "it" | "that"] => thanks = true,
                ["that" | "this", "helps" | "helped"] => {}
                _ => return false,
            }
        }
        thanks
    }

    fn pair_context<'a>(
        &'a self, role: &WorkDivisionView, speaker: &str,
    ) -> Option<(&'a Receipt, Option<&'a Receipt>)> {
        // Follow only an uninterrupted private thread. A question can have
        // a generated reply or no gameplay step at all. Permission comes
        // from the player's cue and the original receipt, never NPC prose.
        let mut history = self.receipts().iter().rev();
        let mut last = history.next()?;
        let private_pair = |receipt: &Receipt| receipt.events().iter().all(|e|
            e.witnesses().len() == 2 && e.witnesses().contains(speaker)
                && e.witnesses().contains(&self.seed.player));
        while let [ask, entry, answer] = last.events() {
            if entry.sequence() <= role.source || !private_pair(last)
                || !matches!(ask.outcome(), Effect::Said(q) if q.speaker == self.seed.player
                    && !q.text.contains(['"', '“', '”'])
                    && (super::open_episode::expression::direct_aside(&q.text)
                        || addressed_work_aside(&q.text, &role.helper)
                        || Self::simple_acknowledgment(&q.text, &role.helper)))
                || !matches!(answer.outcome(), Effect::Said(a) if a.speaker == speaker)
                || !matches!(entry.outcome(), Effect::CreatorDialogue(turn)
                    if turn.input_kind == Some(CreatorInputKind::Dialogue)
                        && !turn.comparison && !turn.practical && turn.checked_action.is_none()
                        && turn.ending.is_none() && turn.stats.is_empty() && turn.scenes.is_empty()
                        && turn.notes.is_empty()
                        && (turn.gameplay.is_empty() || matches!(turn.gameplay.as_slice(), [g]
                            if g.kind == CreatorGameplayKind::Lead
                                && (g.title == "Scene conversation" && g.agreement.is_none()
                                    // Quoting this very promise cannot perform it or cancel
                                    // a hold. Never cross a report about a different job.
                                    || role.step == "accept" && g.title == "Work account"
                                        && g.agreement == Some(role.source)))))
            {
                break;
            }
            let previous = history.next()?;
            if !private_pair(previous) { return None; }
            last = previous;
        }
        Some((last, history.next().filter(|r| private_pair(r))))
    }

    // An ambiguous cue after a withdrawal can prompt a conversation.
    // It cannot restore either role or give permission to do the work.
    pub(crate) fn withdrawn_work_cue(
        &self, role: &WorkDivisionView, speaker: &str, audience: &BTreeSet<String>, draft: &str,
    ) -> bool {
        if role.step != "decline" || audience.len() != 1 || !audience.contains(speaker)
            || self.state.actors.get(speaker).is_none_or(|actor| actor.name != role.helper)
            || draft.contains(['?', '"', '“', '”', ';', '\n'])
        {
            return false;
        }
        let text = normalized(draft);
        let cue = text.trim().trim_end_matches(['.', '!']).replace(',', "");
        let cue = cue.strip_prefix("please ").unwrap_or(&cue);
        if !matches!(Self::handoff_tail(cue).map(str::trim), Some("" | "now")) {
            return false;
        }
        self.pair_context(role, speaker).is_some_and(|(last, _)| {
            last.events().iter().any(|e| e.sequence() == role.source
                && e.witnesses().len() == 2 && e.witnesses().contains(speaker)
                && e.witnesses().contains(&self.seed.player)
                && matches!(e.outcome(), Effect::CreatorDialogue(turn)
                    if turn.gameplay.iter().any(|g| g.title == "Task called off"
                        && g.division.as_ref().is_some_and(|d| d.source == role.source))))
        })
    }

    fn live_pair_context(
        &self, role: &WorkDivisionView, speaker: &str, audience: &BTreeSet<String>,
    ) -> bool {
        let Some((last, before)) = self.pair_context(role, speaker) else { return false; };
        // Keep the original audience rules for an immediate handoff.
        if last.events().iter().any(|event| {
            event.sequence() == role.source && event.witnesses().contains(&self.seed.player)
                && event.witnesses().len() == 2 && audience.is_subset(event.witnesses())
                && matches!(event.outcome(), Effect::CreatorDialogue(turn)
                    if turn.gameplay.iter().any(|step| step.title == "Roles agreed"))
        }) || self.timing_question_in(last, role, speaker, audience) {
            return true;
        }
        // A direct handoff can follow the pause itself or a reminder of
        // it. In either case verify the same hold against the live job.
        // The short assent path above still needs a timing question.
        if self.state().actors.get(speaker).is_none_or(|actor| actor.name != role.helper) {
            return false;
        }
        // A private status check about this exact orientation doesn't
        // change the agreement. Only bridge one side-effect-free exchange
        // with the same pair. The authority still comes from the prior
        // hold and the player's explicit handoff above, never NPC prose.
        let last = match last.events() {
            [ask, entry, answer]
                if [ask, entry, answer].iter().all(|event|
                    event.witnesses().len() == 2 && event.witnesses().contains(speaker)
                        && event.witnesses().contains(&self.seed.player))
                    && matches!(ask.outcome(), Effect::Said(q)
                        if q.speaker == self.seed.player
                            && q.text.trim().ends_with('?')
                            && !q.text.trim().trim_end_matches('?').contains(['.', '!', '?', ';', '\n', '"', '“', '”'])
                            && Self::directed_orientation(&q.text, &role.helper_task, true))
                    && matches!(entry.outcome(), Effect::CreatorDialogue(turn)
                        if turn.gameplay.len() == 1 && turn.gameplay[0].title == "Scene conversation")
                    && matches!(answer.outcome(), Effect::Said(a) if a.speaker == speaker) =>
            {
                let Some(previous) = before else { return false; };
                previous
            }
            _ => last,
        };
        let Some(held) = last.events().iter().find_map(|event| {
            let Effect::CreatorDialogue(turn) = event.outcome() else { return None; };
            if !audience.is_subset(event.witnesses()) { return None; }
            turn.gameplay.iter().find_map(|step| match step.title.as_str() {
                "Duty on hold" if step.agreement == Some(role.source) => Some(event.sequence()),
                "Duty pause recalled" => step.agreement,
                _ => None,
            })
        }) else { return false; };
        self.receipts().iter().rev().flat_map(|r| r.events().iter().rev())
            .take_while(|event| event.sequence() > role.source)
            .any(|event| event.sequence() == held && audience.is_subset(event.witnesses())
                && matches!(event.outcome(), Effect::CreatorDialogue(turn)
                    if turn.gameplay.iter().any(|step| step.title == "Duty on hold"
                        && step.agreement == Some(role.source))))
    }

    /// Only a first-person commitment can put an agreement on hold.
    /// "Can't wait" can even express eagerness to begin.
    pub fn affirms_wait(draft: &str, line: &str) -> bool {
        let line = normalized(line);
        let line = line.trim().trim_end_matches(['.', '!']);
        let mut tokens = line.split_whitespace();
        let head = match tokens.next() {
            Some("i'll") => "will",
            Some("i'm") => "am",
            Some("i") => tokens.next().unwrap_or_default(),
            _ => return false,
        };
        if !matches!((head, tokens.next()), ("will", Some("wait")) | ("am", Some("waiting"))) {
            return false;
        }
        // A new condition would change what releases the helper. Accept
        // a shorter account, but keep its participants and actions in
        // source order rather than treating a shared name as sufficient.
        // Addressing the player directly adds no third party or condition.
        // Longer explanations still need the named terms in source order.
        if let Some(signal) = Self::player_signal(&normalized(draft)) {
            return tokens.clone().next().is_none() || tokens.clone().eq(["for", "you"])
                || signal != "me" && tokens.eq(["for", "your", signal]);
        }
        if tokens.clone().eq(["for", "you"]) {
            return true;
        }
        let mut source = words(draft);
        tokens.all(|term| {
            matches!(term, "for" | "to" | "the" | "a" | "an" | "here")
                || (!term.ends_with("n't") && !matches!(term, "not" | "never" | "cannot" | "but")
                    && source.any(|word| word == term))
        })
    }

    pub(crate) fn defers_restart(
        &self, role: &WorkDivisionView, speaker: &str, audience: &BTreeSet<String>, draft: &str,
    ) -> bool {
        if audience.len() != 1 || !audience.contains(speaker)
            || draft.contains(['?', '"', '“', '”', ';'])
        {
            return false;
        }
        // No answers the timing question only. A reason can follow it.
        // Leave a later instruction or a measured wait to the full reader.
        let raw = normalized(draft);
        let raw = raw.trim();
        let first = raw.split(['.', '!', '\n']).next().unwrap_or("").trim();
        let refusal = first.strip_prefix("no").filter(|s| s.is_empty() || s.starts_with([',', ' ']));
        let tail = refusal.unwrap_or(first).trim_start_matches([',', ' ']);
        let explicit_delay = matches!(tail, "not yet" | "let's wait" | "let us wait" | "please wait");
        // A request to keep the object in its current state declines
        // this action. It does not mean leaving the job or the scene.
        let keep_state = refusal.is_some() && !raw.trim_end_matches(['.', '!']).contains(['.', '!', '\n', ';'])
            && matches!(tail.trim_end_matches(['.', '!']).split_whitespace().collect::<Vec<_>>().as_slice(),
                ["let's", "leave" | "keep", "it" | "that", _]);
        if !(explicit_delay || refusal.is_some() && matches!(tail, "" | "thanks") || keep_state)
            || words(&raw[first.len()..]).any(|w|
                matches!(w.as_str(), "instead" | "now" | "wait" | "until" | "after" | "cancel"))
        {
            return false;
        }
        if self.has_timing_question(role, speaker, audience) {
            return true;
        }
        // An explicit delay can answer the agreement itself. Bare refusal
        // still needs a question. Never cross an intervening exchange or
        // infer consent from somebody else's work.
        explicit_delay && role.step == "accept" && role.recipient.is_none()
            && self.receipts().last().is_some_and(|last| {
                last.events().iter().any(|e| e.sequence() == role.source
                    && audience.is_subset(e.witnesses()) && e.witnesses().contains(&self.seed.player)
                    && matches!(e.outcome(), Effect::CreatorDialogue(_)))
                    && last.events().last().is_some_and(|e|
                        matches!(e.outcome(), Effect::Said(q) if q.speaker == speaker))
            })
    }

    fn has_timing_question(
        &self, role: &WorkDivisionView, speaker: &str, audience: &BTreeSet<String>,
    ) -> bool {
        self.receipts().last().is_some_and(|last|
            self.timing_question_in(last, role, speaker, audience))
    }

    fn timing_question_in(
        &self, last: &Receipt, role: &WorkDivisionView, speaker: &str, audience: &BTreeSet<String>,
    ) -> bool {
        let Some(question) = last.events().last() else { return false; };
        let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
        question.sequence() > role.source && audience.is_subset(question.witnesses())
            && matches!(question.outcome(), Effect::Said(q)
                if q.speaker == speaker && Self::checks_task_timing(task, &q.text))
            && last.events().iter().any(|e| e.sequence() > role.source
                && audience.is_subset(e.witnesses())
                && matches!(e.outcome(), Effect::Said(s) if s.speaker == self.seed.player
                    && (self.check_paused_part(role, &s.text, audience)
                        // An amended pair can leave just the helper's part
                        // open. Only answer their exact question on this
                        // private exchange, not an earlier offer or a cue
                        // someone else reported.
                        || Self::revises_share_with_cue(role, &s.text)
                            && audience.len() == 1 && audience.contains(speaker)
                            && self.state().actors.get(speaker).is_some_and(|a| a.name == role.helper)
                            && matches!(last.events(), [request, effect, _]
                                if request.sequence() == e.sequence()
                                    && last.events().iter().all(|event| event.witnesses().len() == 2
                                        && event.witnesses().contains(&self.seed.player)
                                        && event.witnesses().contains(speaker))
                                    && matches!(effect.outcome(), Effect::CreatorDialogue(d)
                                        if d.gameplay.len() == 1 && d.gameplay[0].title == "Scene conversation"))
                        // A changed surface doesn't complete the player's share.
                        // A direct handoff followed by the helper's exact timing
                        // question can still authorize just the helper's job.
                        || Self::multipart_handoff(role, &s.text)
                            && self.direct_handoff(role, &s.text).is_some())))
    }

    /// Doing your own part after a pause is a reason to check timing,
    /// never permission to finish the other person's job.
    pub(crate) fn check_paused_part(
        &self,
        role: &WorkDivisionView,
        draft: &str,
        audience: &BTreeSet<String>,
    ) -> bool {
        let action = draft.trim().trim_end_matches(['.', '!']);
        if !Self::simple_pair(role, draft)
            || action.contains(['.', '!', '\n'])
            || Self::directed_work_gesture(role, draft).is_some()
            || Self::own_motion(role, action).is_none()
        {
            return false;
        }
        self.receipts().iter().rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|event| event.sequence() > role.source)
            .any(|event| audience.is_subset(event.witnesses())
                && matches!(event.outcome(), Effect::CreatorDialogue(turn)
                    if turn.gameplay.iter().any(|effect|
                        effect.title == "Duty on hold" && effect.agreement == Some(role.source))))
    }

    fn handoff_tail(clause: &str) -> Option<&str> {
        [
            "go ahead",
            "your turn",
            "over to you",
            "take it from here",
            "the floor is yours",
        ]
        .iter()
        .find_map(|cue| {
            clause
                .strip_prefix(cue)
                .filter(|tail| tail.is_empty() || tail.starts_with(char::is_whitespace))
        })
    }

    // A loose single-task reading can otherwise take "your turn" out of a
    // revision or condition later in the same message. Use this only during
    // interpretation; archived turns keep their original validation policy.
    pub fn multipart_handoff(role: &WorkDivisionView, draft: &str) -> bool {
        let Some((action, rest)) = draft.split_once(['.', '!', ';', '\n']) else {
            return false;
        };
        if !Self::simple_pair(role, action) || words(action).next().as_deref() != Some("i") {
            return false;
        }
        rest.split([',', '.', '!', ';', '\n']).any(|part| {
            let part = normalized(part.trim());
            let part = part.strip_prefix("please ").unwrap_or(&part);
            let part = part.strip_prefix("don't ").or_else(|| part.strip_prefix("do not ")).unwrap_or(part);
            Self::handoff_tail(part).is_some()
                || part == "go on" || part.starts_with("go on ")
        })
    }

    // The player's completed share selects the job. A separate imperative
    // can pass the turn to its helper, but cannot add a third task, change
    // the audience or turn an unaccepted proposal into a performance.
    fn verbal_handoff(&self, role: &WorkDivisionView, draft: &str) -> Option<String> {
        let action = self.direct_handoff(role, draft)?;
        Self::own_motion(role, action)
    }

    fn own_motion(role: &WorkDivisionView, action: &str) -> Option<String> {
        if let Some(motion) = Self::paired_motion(role, action, true) {
            return Some(motion);
        }
        // The player may specify a means in place of the intended effect.
        // Require the same predicate and target and a personal gesture.
        // Starting the helper's part still requires independent consent.
        let input = work_terms(action);
        let agreed = work_terms(&role.player_task);
        let [who, verb, object, with, ..] = &input[..] else { return None; };
        if who != "i" || with != "with" || Self::blocked_pair_terms(&input)
            || verb == "give" || !matches!(&agreed[..], [v, n, prep, _]
                if v == verb && n == object && prep == "from")
        {
            return None;
        }
        Self::motion_at_landmark(&format!("{action}."))?;
        let own = action.split_once(' ')?.1;
        Some(format!("You {}.", Self::reciprocal_task(own)?))
    }

    fn direct_handoff<'a>(&self, role: &WorkDivisionView, draft: &'a str) -> Option<&'a str> {
        let line = draft.trim().trim_end_matches(['.', '!']);
        let (action, cue) = line.split_once(['.', '!', ';', '\n'])?;
        let cue = cue.trim();
        let is_helper = |address: &str| {
            let mut matches = self.state.actors.iter().filter(|(id, actor)| {
                **id != self.seed.player && (actor.name.eq_ignore_ascii_case(address)
                    || actor.name.split_whitespace().next().is_some_and(|s| s.eq_ignore_ascii_case(address)))
            });
            matches.next().is_some_and(|(_, a)| a.name == role.helper) && matches.next().is_none()
        };
        let cue = match cue.split_once(',') {
            Some((left, right)) if is_helper(left.trim()) => right.trim(),
            Some((left, right)) if is_helper(right.trim()) => left.trim(),
            Some(_) => return None,
            None => cue,
        };
        let cue = normalized(cue);
        let cue = cue.strip_prefix("please ").unwrap_or(&cue);
        let cue = cue.strip_suffix(" now").unwrap_or(cue);
        let tail = Self::handoff_tail(cue).or_else(|| {
            cue.strip_prefix("go on").filter(|rest| rest.is_empty() || rest.starts_with(' '))
        })?;
        matches!(tail.trim(), "" | "with your part" | "with the agreed task").then_some(action.trim())
    }

    /// The pair agreed on simultaneous timing. Only an immediate performance
    /// of the very action in that agreement can supply its own start signal.
    /// A pause, revision, separate job or intervening instruction still needs
    /// a fresh cue. Never infer this from the helper's words alone.
    pub(crate) fn simultaneous_start(
        &self,
        role: &WorkDivisionView,
        draft: &str,
        audience: &BTreeSet<String>,
    ) -> Option<String> {
        if !Self::simple_pair(role, draft) {
            return None;
        }
        let receipt = self.receipts().last()?;
        if !receipt.events().iter().any(|e| e.sequence() == role.source && audience.is_subset(e.witnesses())) {
            // A hold rules out automatic starts. The same private pair can
            // still choose to restart with an explicit, directed handoff.
            let held = audience.len() == 1 && role.cover_line.is_none()
                && receipt.events().iter().any(|e| {
                    e.witnesses().len() == 2 && e.witnesses().contains(&self.seed.player)
                        && audience.is_subset(e.witnesses())
                        && matches!(e.outcome(), Effect::CreatorDialogue(turn)
                            if turn.gameplay.iter().any(|item| item.title == "Duty on hold"
                                && item.agreement == Some(role.source)))
                });
            return held.then(|| self.verbal_handoff(role, draft)).flatten();
        }
        if let Some(motion) = self.verbal_handoff(role, draft) {
            return Some(motion);
        }
        if draft.trim().trim_end_matches(['.', '!']).contains(['.', '!']) {
            return None;
        }
        let line = receipt.events().iter().find_map(|event| match event.outcome() {
            Effect::Said(s) if s.speaker == self.seed.player && audience.is_subset(event.witnesses()) => Some(&s.text),
            _ => None,
        })?;
        let line = Self::work_request(line, &role.helper);
        let qualified = Self::qualified_short_work(line);
        let (request, share) = match &qualified {
            Some((helper, player)) => (helper.as_str(), *player),
            None => Self::short_work_roles(line).or_else(|| Self::simultaneous_work(line))?,
        };
        if work_terms(share) != work_terms(&role.player_task)
            || !work_terms(request).ends_with(&work_terms(&role.helper_task))
        {
            return None;
        }
        Self::paired_motion(role, draft, true)
    }

    /// A performed share followed by a cue addressed to the other
    /// participant. Doing one's own job alone never supplies that cue.
    pub fn joint_work_motion(role: &WorkDivisionView, draft: &str) -> Option<String> {
        Self::paired_motion(role, draft, false)
    }

    // In a paired movement "hand" can denote the player's own body.
    // Scope that reading to the possessive noun. Each transfer verb is
    // checked independently, even if the same word also appears as a noun.
    fn blocked_pair_terms(terms: &[String]) -> bool {
        terms.iter().enumerate().any(|(i, word)| match word.as_str() {
            "hand" => i < 2 || terms[i - 1] != "my",
            "if" | "not" | "never" | "unless" | "without" | "instead" | "before"
            | "pretend" | "spend" | "pay" | "borrow" | "lend" | "return"
            | "sell" | "buy" | "trade" | "unlock" | "transfer" => true,
            _ => false,
        })
    }

    fn paired_motion(role: &WorkDivisionView, draft: &str, simultaneous: bool) -> Option<String> {
        if !Self::simple_pair(role, draft) {
            return None;
        }
        if let Some((motion, compatible)) = Self::directed_work_gesture(role, draft) {
            return compatible.then_some(motion);
        }
        let input = work_terms(draft);
        let task = work_terms(&role.player_task);
        let Some((first, rest)) = input.split_first() else { return None; };
        if first != "i" || task.len() < 2 || !rest.starts_with(&task)
            || Self::blocked_pair_terms(rest) || rest.iter().any(|word| word == "give")
        {
            return None;
        }
        if simultaneous {
            return (rest == task).then(|| format!("You {}.", Self::reciprocal_task(&role.player_task)
                .unwrap_or_else(|| role.player_task.clone())));
        }
        let mut cue = &rest[task.len()..];
        while cue.first().is_some_and(|w| matches!(w.as_str(), "and" | "then" | "i")) {
            cue = &cue[1..];
        }
        // The final referent must be the agreed helper. Don't interpret
        // requests for a change of role, a delay or a new recipient here.
        let name = work_terms(&role.helper);
        let directed = cue.strip_suffix(name.as_slice())
            .or_else(|| cue.strip_suffix(name.get(..1)?))
            .or_else(|| (cue.last()?.as_str() == "you").then_some(&cue[..cue.len()-1]))?;
        if !matches!(directed, [verb, prep]
            if matches!((verb.as_str(), prep.as_str()),
                ("wait", "for") | ("look", "to") | ("turn", "to") | ("nod", "to") | ("nod", "at")))
        {
            return None;
        }
        Some(format!("You {}.", Self::reciprocal_task(&role.player_task)
            .unwrap_or_else(|| role.player_task.clone())))
    }

    fn simple_pair(role: &WorkDivisionView, draft: &str) -> bool {
        !role.player_task.is_empty() && Self::direct_helper(role, draft)
    }

    // A private check can be released or called off without a player
    // task. Never infer a paired motion or performance from that alone.
    fn direct_helper(role: &WorkDivisionView, draft: &str) -> bool {
        role.step == "accept" && role.recipient.is_none() && role.condition.is_none()
            && role.speaker == role.helper && !role.helper_task.is_empty()
            && role.relay.is_none() && role.shift.is_none() && role.trial_reference.is_none()
            && !draft.contains(['?', '"', '“', '”', ';'])
    }

    /// The exact witnessed motion plus whether it can satisfy the agreement.
    /// A different movement or an ambiguous expression can prompt a question
    /// but cannot enable a performance, even if the model reads it as a cue.
    pub fn directed_work_gesture(role: &WorkDivisionView, draft: &str) -> Option<(String, bool)> {
        // A wrapped conjunction can still join the same action and cue.
        // Normalize only the grammar input, never the player's stored turn.
        let normalized = draft.split_whitespace().collect::<Vec<_>>().join(" ");
        let line = normalized.trim_end_matches(['.', '!']);
        if !Self::simple_pair(role, draft) || line.contains(['.', '!']) {
            return None;
        }
        let (action, cue) = line.split_once(" and ").or_else(|| line.split_once(", "))?;
        let action = action.trim_end_matches(',');
        let input = work_terms(action);
        let (first, motion) = input.split_first()?;
        let task = work_terms(&role.player_task);
        if first != "i" || task.len() < 2 ||
            Self::blocked_pair_terms(&work_terms(line))
        {
            return None;
        }
        let mut compatible = true;
        if motion != task {
            // Light-verb construction with the same object. Require an
            // actual movement, never a new owner, item or transfer.
            let (verb, rest) = motion.split_first()?;
            let (movement, object) = rest.split_last()?;
            if verb != "give" || object != &task[1..]
                || !action.to_ascii_lowercase().ends_with(&format!(" a {movement}"))
            {
                return None;
            }
            compatible = movement == &task[0]
                || matches!((task[0].as_str(), movement.as_str()),
                    ("spin", "twirl") | ("twirl", "spin"));
            if !matches!(movement.as_str(), "twirl" | "turn" | "spin" | "shake" | "wave" | "tap" | "pull" | "push") {
                return None;
            }
        } else if motion.first()?.as_str() == "give" {
            return None;
        }
        let cue = work_terms(cue);
        let cue = cue.strip_prefix(&["then".into()]).unwrap_or(&cue);
        let cue = cue.strip_prefix(&["i".into()]).unwrap_or(cue);
        let names = work_terms(&role.helper);
        let target = |s: &[String]| s == names || s == &names[..1] || s == ["you"];
        let (verb, rest) = cue.split_first()?;
        if names.is_empty() {
            return None;
        }
        let directed = match verb.as_str() {
            "glance" | "look" | "smile" | "wave" | "wink" => {
                let tail = match rest {
                    [adv, tail @ ..] if matches!(adv.as_str(), "over" | "across" | "back") => tail,
                    _ => rest,
                };
                matches!(tail, [preposition, who @ ..] if matches!(preposition.as_str(), "at" | "toward" | "towards") && target(who))
            }
            "give" => {
                let (gesture, start) = rest.split_last()?;
                if !target(start) {
                    let (modifier, who) = start.split_last()?;
                    if !target(who) { return None; }
                    compatible &= matches!(modifier.as_str(), "encouraging" | "reassuring" | "approving");
                }
                matches!(gesture.as_str(), "smile" | "nod" | "wave" | "glance" | "wink")
            }
            _ => false,
        };
        if !directed { return None; }
        let performed = action.split_once(char::is_whitespace)?.1.trim();
        let action = Self::reciprocal_task(performed).unwrap_or_else(|| performed.to_owned());
        Some((format!("You {action}."), compatible))
    }

    /// Recognize the player’s part without treating their words as proof that
    /// the physical attempt succeeded. The witness still owes their part.
    pub fn attempting_agreed_part(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> bool {
        let Some(role) = self.division_for(speaker, audience, true, true) else {
            return false;
        };
        if role.step != "accept"
            || role.recipient.is_some()
            || self
                .state
                .actors
                .get(speaker)
                .is_none_or(|actor| actor.name != role.helper)
            || draft.contains(['“', '”', '"'])
        {
            return false;
        }
        Self::agreed_attempt_clause(draft, &role.player_task).is_some()
    }

    fn agreed_attempt_clause<'a>(draft: &'a str, task: &str) -> Option<&'a str> {
        draft
            .split_inclusive(['.', '!', ';', '?', '\n'])
            .map(str::trim)
            .find(|clause| {
                !clause.ends_with('?')
                    && !words(clause).any(|word| {
                        matches!(
                            word.as_str(),
                            "not" | "never" | "if" | "would" | "almost" | "pretend"
                        )
                    })
                    && Self::completed_agreed_work(clause, task)
            })
    }

    /// A reversible comparison on an object the setting puts within reach.
    /// The agreement can witness the attempted manipulation and the helper’s
    /// support. It cannot supply an unmeasured effect, grant or resource change.
    pub fn coordinated_comparison(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String, String, Option<String>)> {
        if !self.attempting_agreed_part(speaker, audience, draft) {
            return None;
        }
        let role = self.division_for(speaker, audience, true, true)?;
        if self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|event| event.sequence() > role.source)
            .any(|event| {
                matches!(event.outcome(), Effect::Moved { actor, .. }
                if actor == speaker || actor == &self.seed.player)
            })
        {
            return None;
        }
        let (support, rest) =
            Self::work_action_for_helper(&role.helper_task, &role.helper).split_once(' ')?;
        let past = match support.to_ascii_lowercase().as_str() {
            "hold" => "held",
            "keep" => "kept",
            "steady" => "steadied",
            _ => return None,
        };
        if role.condition.is_some()
            || words(rest).any(|word| {
                matches!(
                    word.as_str(),
                    "before"
                        | "unless"
                        | "until"
                        | "then"
                        | "while"
                        | "you"
                        | "your"
                        | "and"
                        | "or"
                )
            })
        {
            return None;
        }
        let task = work_terms(Self::agreed_work_action(&role.player_task));
        // A bench can identify the nearer ribbon without becoming the
        // manipulated object for the fixture and custody checks.
        let root = coordinated_fixture(&task, role.trial_reference.is_some())?;
        let is_target = |name: &str| words(name).any(|word| word.trim_end_matches('s') == root);
        // Declared practical tools have their own keeper and verification rules.
        if self
            .seed
            .initial_world
            .as_ref()
            .and_then(|world| world.creator_rules.as_ref())
            .is_some_and(|rules| {
                rules
                    .practical_objects
                    .iter()
                    .any(|tool| is_target(&tool.name))
            })
            || self.state.creator.as_ref().is_some_and(|state| {
                state
                    .custody
                    .iter()
                    .any(|item| is_target(&item.display_name))
            })
            || self.state.items.keys().any(|item| is_target(item))
        {
            return None;
        }
        let test = Self::agreed_attempt_clause(draft, &role.player_task)?;
        let motion = words(test).collect::<Vec<_>>();
        if motion
            .iter()
            .enumerate()
            .any(|(index, word)| match word.as_str() {
                "grab" | "break" | "cut" | "remove" | "away" => true,
                // Taking up slack changes tension, not custody. Other uses of
                // “take” still need a separately authorized inventory action.
                "take" => match &motion[index + 1..] {
                    [up, slack, ..] if up == "up" && slack == "slack" => false,
                    [up, the, slack, ..] if up == "up" && the == "the" && slack == "slack" => false,
                    _ => true,
                },
                _ => false,
            })
        {
            return None;
        }
        let singular = [root.to_owned()];
        let plural = [format!("{root}s")];
        if !self.fixture_in_current_scene(speaker, &singular)
            && !self.fixture_in_current_scene(speaker, &plural)
        {
            return None;
        }
        let reference = role
            .trial_reference
            .as_ref()
            .filter(|reference| {
                reference.target == root
                    && !sets_aside_reference(&motion)
                    && self
                        .fixture_in_current_scene(speaker, std::slice::from_ref(&reference.surface))
            })
            .map(|reference| reference.surface.clone());
        let completion = format!(
            "I {past} {} while you tried your part.",
            rest.trim_end_matches(['.', '!', '?'])
        );
        (test.len() <= 250 && completion.len() <= 180).then_some((
            role.source,
            test.to_owned(),
            completion,
            reference,
        ))
    }

    /// A past-tense request about a named coordinated attempt can reopen the
    /// witness record. If the speaker or any listener missed it, the response
    /// does not identify its participants or disclose what was observed.
    pub fn coordinated_trial_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', ';', '!', '\n', '"', '“', '”']) {
            return None;
        }
        let lower = question.to_lowercase();
        let direct_account = [
            "what did you see",
            "what did you hear",
            "what did you notice",
            "what did you observe",
            "what do you remember",
            "what could you personally see",
            "what you saw",
            "what you noticed",
            "what could you personally say",
        ]
        .iter()
        .any(|q| lower.contains(q));
        // The actor can answer what the latest named attempt established,
        // even if the player asks for the change rather than a recollection.
        let outcome_motion = ["what changed", "what moved", "what shifted"]
            .iter()
            .any(|phrase| lower.contains(phrase))
            .then(|| {
                [" when i ", " after i "]
                    .iter()
                    .find_map(|anchor| lower.split_once(anchor))
            })
            .flatten()
            .and_then(|(_, tail)| match words(tail).next()?.as_str() {
                "drew" => Some("draw"),
                "pulled" => Some("pull"),
                "tugged" => Some("tug"),
                "tilted" => Some("tilt"),
                "pressed" => Some("press"),
                "turned" => Some("turn"),
                _ => None,
            });
        if !direct_account && outcome_motion.is_none()
            || words(&lower).any(|word| {
                matches!(
                    word.as_str(),
                    "if" | "suppose" | "pretend" | "instead" | "next"
                )
            })
        {
            return None;
        }
        let input = words(&lower).collect::<Vec<_>>();
        let mut trials = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| event.witnesses().contains(&self.seed.player))
            .filter_map(|event| {
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                if !effect
                    .gameplay
                    .iter()
                    .any(|entry| entry.title == "Coordinated attempt")
                {
                    return None;
                }
                let role = effect
                    .gameplay
                    .iter()
                    .find_map(|entry| entry.division.as_ref())?;
                let task = work_terms(Self::agreed_work_action(&role.player_task));
                let root = coordinated_target(&task)?;
                let relevant = if direct_account {
                    input.iter().any(|word| word.trim_end_matches('s') == root)
                } else {
                    task.first()
                        .is_some_and(|word| Some(word.as_str()) == outcome_motion)
                        && task.iter().skip(1).any(|term| {
                            term.len() >= 4
                                && !matches!(
                                    term.as_str(),
                                    "nearest" | "first" | "toward" | "slightly" | "little"
                                )
                                && input.iter().any(|word| {
                                    word.trim_end_matches('s') == term.trim_end_matches('s')
                                })
                        })
                };
                (role.step == "perform" && relevant).then_some((event, role))
            });
        let (event, role) = trials.next()?;
        if direct_account && trials.any(|(_, prior)| prior.player_task != role.player_task) {
            return None;
        }
        if !direct_account
            && self
                .receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .take_while(|later| later.sequence() > event.sequence())
                .any(|later| {
                    matches!(later.outcome(), Effect::Moved { actor, .. }
                if actor == speaker || actor == &self.seed.player)
                })
        {
            return None;
        }
        if !event.witnesses().contains(speaker) {
            return Some((
                None,
                "I didn’t witness that attempt. Ask someone who was there.".into(),
            ));
        }
        if !audience.is_subset(event.witnesses()) {
            return Some((
                None,
                "I can’t give that account to this group. Some of us weren’t there.".into(),
            ));
        }
        let actor = self.state.actors.get(speaker)?;
        let account = if role.helper == actor.name {
            if direct_account {
                role.answer.clone()
            } else {
                let performed = role.answer.split_inclusive('.').next()?.trim_end();
                format!("{performed} I don’t have a verified reading of what changed.")
            }
        } else {
            "I was there for the attempt. I can't vouch for what moved first.".into()
        };
        Some((Some(event.sequence()), account))
    }

    /// The agreed action records that someone listened. Only a validated
    /// observation can supply an answer about what reached them.
    pub fn listening_duty_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', ';', '!', '\n', '"', '“', '”']) {
            return None;
        }
        let query = work_terms(question);
        let mentions_sound = query.iter().any(|word| {
            matches!(
                word.as_str(),
                "hear" | "heard" | "audible" | "sound" | "sounds"
            )
        });
        let past_check = query
            .iter()
            .any(|word| matches!(word.as_str(), "did" | "heard" | "listened" | "listening"));
        if !mentions_sound
            || !past_check
            || query.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "if" | "would"
                        | "suppose"
                        | "pretend"
                        | "next"
                        | "opening"
                        | "start"
                        | "arrived"
                )
            })
        {
            return None;
        }
        let (event, role, validated) = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| event.witnesses().contains(&self.seed.player))
            .find_map(|event| {
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                let role = effect
                    .gameplay
                    .iter()
                    .find_map(|entry| entry.division.as_ref())?;
                let task = work_terms(Self::work_action_for_helper(
                    &role.helper_task,
                    &role.helper,
                ));
                let (action, target) = task.split_first()?;
                let refers_to_check = target.iter().any(|term| {
                    term.len() >= 4
                        && !matches!(
                            term.as_str(),
                            "sound"
                                | "hear"
                                | "when"
                                | "another"
                                | "there"
                                | "while"
                                | "whether"
                                | "anything"
                                | "something"
                        )
                        && query
                            .iter()
                            .any(|word| word.trim_end_matches('s') == term.trim_end_matches('s'))
                });
                if role.step != "perform" || action != "listen" || !refers_to_check {
                    return None;
                }
                let validated = effect
                    .gameplay
                    .iter()
                    .any(|entry| entry.title == "Surface contact");
                Some((event, role, validated))
            })?;
        if !event.witnesses().contains(speaker) {
            return Some((
                None,
                "I didn’t witness that check. Ask someone who was there.".into(),
            ));
        }
        if !audience.is_subset(event.witnesses()) {
            return Some((
                None,
                "I can’t give that account to this group. Some of us weren’t there.".into(),
            ));
        }
        let actor = self.state.actors.get(speaker)?;
        let answer = if actor.name != role.helper {
            "I was there for the check. Ask the person who listened what reached them.".into()
        } else if validated {
            role.answer.clone()
        } else {
            "I listened, but I can’t confirm what sound reached me during that check.".into()
        };
        Some((Some(event.sequence()), answer))
    }

    /// Resolve a past observation question by its named action and full setup,
    /// before a tool name alone can lead to an unrelated trial.
    pub(in crate::engine) fn named_duty_observation(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        input: &[String],
    ) -> Option<(Option<u64>, Vec<String>)> {
        let timing = input
            .iter()
            .position(|word| matches!(word.as_str(), "while" | "when" | "as" | "after"))?;
        let question = &input[..timing];
        let asks_for_result = match question {
            [what, did, you, rest @ ..] if what == "what" && did == "did" && you == "you" => {
                rest.iter().any(|word| {
                    matches!(
                        word.as_str(),
                        "notice" | "see" | "observe" | "find" | "learn"
                    )
                })
            }
            [did, you, rest @ ..] if did == "did" && you == "you" => rest.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "notice" | "see" | "observe" | "find" | "learn"
                )
            }),
            [what, change, ..] => {
                what == "what" && matches!(change.as_str(), "changed" | "shifted" | "moved")
            }
            _ => false,
        };
        if !asks_for_result
            || input
                .iter()
                .any(|word| matches!(word.as_str(), "if" | "would" | "suppose" | "next"))
            || question
                .iter()
                .any(|word| matches!(word.as_str(), "earlier" | "previous" | "first"))
        {
            return None;
        }
        let clause = &input[timing + 1..];
        let action = match clause {
            [you, were, action @ ..] if you == "you" && were == "were" => action,
            [you, action @ ..] if you == "you" => action,
            [first, ..] if first.ends_with("ing") => clause,
            _ => return None,
        };
        let (verb, setup) = action.split_first()?;
        let setup = setup
            .iter()
            .filter(|word| !matches!(word.as_str(), "a" | "an" | "the"))
            .map(String::as_str)
            .collect::<Vec<_>>();
        if setup.is_empty() {
            return None;
        }
        let actor = self.state.actors.get(speaker)?;
        let position = |word: &str| {
            matches!(
                word,
                "against" | "at" | "by" | "near" | "on" | "under" | "over" | "from" | "beside"
            )
        };
        let mut mismatched_setup = false;
        let matched = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| event.witnesses().contains(&self.seed.player))
            .find_map(|event| {
                let Effect::CreatorDialogue(effects) = event.outcome() else {
                    return None;
                };
                let role = effects
                    .gameplay
                    .iter()
                    .find_map(|entry| entry.division.as_ref())?;
                if role.recipient.is_some()
                    || role.relay.is_some()
                    || !matches!(
                        role.step.as_str(),
                        "accept" | "counter" | "decline" | "perform"
                    )
                {
                    return None;
                }
                let terms = work_terms(Self::work_action_for_helper(
                    &role.helper_task,
                    &role.helper,
                ));
                let (task_verb, rest) = terms.split_first()?;
                if !mentions_duty_action(verb, task_verb) {
                    return None;
                }
                let exact_setup = rest.iter().map(String::as_str).eq(setup.iter().copied())
                    || without_brief_duration(&terms).is_some_and(|core| {
                        core[1..]
                            .iter()
                            .map(String::as_str)
                            .eq(setup.iter().copied())
                    });
                if !exact_setup {
                    // A question naming the same object at a different point
                    // does not inherit an observation from this setup.
                    if let Some(index) = setup.iter().position(|word| position(word)) {
                        mismatched_setup |= index > 0
                            && rest.iter().position(|word| position(word)) == Some(index)
                            && rest[..index]
                                .iter()
                                .map(String::as_str)
                                .eq(setup[..index].iter().copied());
                    }
                    return None;
                }
                let observed = effects.gameplay.iter().any(|entry| {
                    entry.practical.is_some()
                        || entry.demonstration.is_some()
                        || matches!(
                            entry.title.as_str(),
                            "Coordinated attempt" | "Comparison awaiting observation"
                        )
                });
                Some((event, role, observed))
            });
        let Some((event, role, observed)) = matched else {
            return mismatched_setup.then(|| {
                (
                    None,
                    vec![
                        "I don’t have a firsthand observation from that setup.".into(),
                        "I can’t tell you what happened at that position.".into(),
                    ],
                )
            });
        };
        // A specific observation belongs to its own checked readback.
        if observed {
            return None;
        }
        if !event.witnesses().contains(speaker) || !audience.is_subset(event.witnesses()) {
            return Some((
                None,
                vec![
                    "I can’t give a firsthand account of that work here.".into(),
                    "I don’t have a shared observation from that check.".into(),
                ],
            ));
        }
        let lines = if role.step != "perform" {
            vec![
                "That part hasn’t been carried out. I don’t have an observation to report from it."
                    .into(),
                "We discussed the setup. There’s no completed check for me to report yet.".into(),
            ]
        } else if role.helper == actor.name {
            let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
            vec![
                format!("I did {task}. I don’t have a separate result from that work."),
                format!("I did {task}. That’s the part I can confirm. It only tells us about the setup."),
            ]
        } else {
            vec![
                "I was there for that part. I wasn’t the one doing it, and I don’t have my own reading.".into(),
                "I witnessed the work. I can’t speak for what the person doing it could observe.".into(),
            ]
        };
        Some((Some(event.sequence()), lines))
    }

    /// Read back the addressee's own completed task under the original
    /// witness scope. The other person's task remains an agreement.
    pub fn completed_duty_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let text = draft.trim().strip_suffix('?')?;
        // A short reminder about the addressee's past work can precede
        // the actual question. It supplies no evidence. Check the subject
        // and the witnesses against the saved role below, as usual.
        let text = text.split_once(". ").filter(|(context, _)| {
            let terms = words(context).collect::<Vec<_>>();
            terms.len() <= 12 && !context.contains(['?', '.', '!', ';', '"', '“', '”'])
                && terms.iter().any(|w| w == "you")
                && terms.iter().any(|w| w.ends_with("ed"))
                && !terms.iter().any(|w| matches!(w.as_str(),"i"|"we"|"if"|"would"|"please"|"now"))
        }).map_or(text, |(_, question)| question.trim());
        if text.contains(['.', ';', '!', '\n', '"', '“', '”']) {
            return None;
        }
        let first = text.split_once('?').map_or(text, |(first, _)| first);
        let first = first.to_lowercase();
        let speaker_name = &self.state.actors.get(speaker)?.name;
        let first = first
            .split_once(',')
            .filter(|(name, _)| {
                name.trim().eq_ignore_ascii_case(speaker_name)
                    || speaker_name
                        .split_whitespace()
                        .next()
                        .is_some_and(|part| name.trim().eq_ignore_ascii_case(part))
            })
            .map_or(first.as_str(), |(_, question)| question.trim());
        let (question, next) = first
            .split_once(" and what ")
            .map_or((first, None), |(q, next)| (q, Some(next)));
        let next = text.split_once('?').map(|(_, rest)| rest).or(next);
        if next.is_some_and(|q| {
            q.contains('?') || !words(q).any(|w| matches!(w.as_str(), "my" | "me" | "i"))
        }) {
            return None;
        }
        let query = work_terms(question);
        if query.iter().any(|w| matches!(w.as_str(), "if" | "instead"))
            || !query
                .first()
                .is_some_and(|w| matches!(w.as_str(), "what" | "can" | "could" | "would"))
        {
            return None;
        }
        let deed = query.windows(3).position(|clause| {
            clause.iter().map(String::as_str).eq(["what", "did", "you"])
                || clause.iter().map(String::as_str).eq(["what", "you", "did"])
        })?;
        let reply_verb = query
            .iter()
            .skip(deed + 3)
            .find(|word| !matches!(word.as_str(), "just" | "really" | "actually"))?;
        let (event, role, same_speaker) = self.receipts().iter().rev().find_map(|receipt| {
            receipt
                .events()
                .iter()
                .rev()
                .filter(|event| event.witnesses().contains(&self.seed.player))
                .find_map(|event| {
                    let Effect::CreatorDialogue(effect) = event.outcome() else {
                        return None;
                    };
                    let role = effect
                        .gameplay
                        .iter()
                        .filter(|entry| entry.kind == CreatorGameplayKind::Fulfilled)
                        .filter_map(|entry| entry.division.as_ref())
                        .find(|role| {
                            let task = work_terms(Self::work_action_for_helper(
                                &role.helper_task,
                                &role.helper,
                            ));
                            role.step == "perform"
                                && (reply_verb == "do"
                                    || reply_verb == "with"
                                    || task.first() == Some(reply_verb))
                                && task.iter().skip(1).any(|word| {
                                    word.len() >= 4
                                        && !matches!(
                                            word.as_str(),
                                            "this" | "that" | "with" | "your" | "there" | "from"
                                        )
                                        && query.iter().any(|term| {
                                            term.trim_end_matches('s') == word.trim_end_matches('s')
                                        })
                                })
                        })?;
                    let same_speaker = receipt.events().iter().any(|speech| {
                        speech.sequence() > event.sequence()
                            && matches!(speech.outcome(), Effect::Said(claim)
                                if claim.speaker == speaker && claim.text == role.answer)
                    });
                    Some((event, role, same_speaker))
                })
        })?;
        if !event.witnesses().contains(speaker) {
            return Some((
                None,
                "I didn’t see that work. Ask the person who did it.".into(),
            ));
        }
        if !audience.is_subset(event.witnesses()) {
            return Some((
                None,
                "I’d rather discuss that work with the people who were there.".into(),
            ));
        }
        if !same_speaker {
            return Some((
                None,
                "I was there for the work. I can’t speak in the other person’s place.".into(),
            ));
        }
        let mut account = role.answer.clone();
        if next.is_some() && !role.player_task.is_empty() {
            let task = Self::agreed_work_action(&role.player_task).trim_end_matches('.');
            account.push_str(&format!(
                " Your part was to {task}. I can only vouch for my part."
            ));
        }
        Some((Some(event.sequence()), account))
    }

    /// A question about the check just performed refers to its recent role
    /// receipt, even when an older trial used the same object. The receipt
    /// establishes the action alone; it cannot establish what moved first.
    pub fn recent_duty_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', ';', '!', '\n', '"', '“', '”']) {
            return None;
        }
        let lower = question.to_lowercase();
        if ![
            "just tried",
            "just did",
            "just checked",
            "last trial",
            "last test",
            "last comparison",
        ]
        .iter()
        .any(|phrase| lower.contains(phrase))
            || ![
                "what could you",
                "what did you",
                "what did we",
                "what can you",
            ]
            .iter()
            .any(|phrase| lower.contains(phrase))
            || !words(question).any(|word| {
                matches!(
                    word.as_str(),
                    "test" | "trial" | "comparison" | "experiment"
                )
            })
        {
            return None;
        }
        let query = words(question).collect::<Vec<_>>();
        let (event, role) = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| event.witnesses().contains(&self.seed.player))
            .find_map(|event| {
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                let role = effect
                    .gameplay
                    .iter()
                    .find_map(|entry| entry.division.as_ref())?;
                let task = work_terms(&role.helper_task);
                (role.step == "perform"
                    && task.iter().any(|word| {
                        matches!(
                            word.as_str(),
                            "choose"
                                | "draw"
                                | "pull"
                                | "tilt"
                                | "press"
                                | "turn"
                                | "hold"
                                | "steady"
                                | "tap"
                                | "knock"
                        )
                    })
                    && task.iter().any(|word| {
                        word.len() >= 4
                            && !matches!(
                                word.as_str(),
                                "choose"
                                    | "that"
                                    | "little"
                                    | "just"
                                    | "have"
                                    | "test"
                                    | "trial"
                                    | "while"
                            )
                            && query
                                .iter()
                                .any(|q| q.trim_end_matches('s') == word.trim_end_matches('s'))
                    }))
                .then_some((event, role))
            })?;
        if !event.witnesses().contains(speaker) {
            return Some((
                None,
                "I didn’t witness that attempt. Ask someone who was there.".into(),
            ));
        }
        if !audience.is_subset(event.witnesses()) {
            return Some((
                None,
                "I can’t give that account to this group. Some of us weren’t there.".into(),
            ));
        }
        let actor = self.state.actors.get(speaker)?;
        let account = if role.helper == actor.name {
            format!(
                "{} I can vouch for my part, but I don’t have a verified result.",
                role.answer
            )
        } else {
            "I was there when the agreed part was carried out. I can’t vouch for what the comparison showed.".into()
        };
        Some((Some(event.sequence()), account))
    }

    pub fn recent_comparison_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let recent = self.recent_duty_account(speaker, audience, draft);
        if matches!(recent, Some((None, _))) {
            return None;
        }
        let comparison = recent.is_none();
        let trial = if let Some((Some(trial), _)) = recent {
            trial
        } else {
            let text = draft.trim().strip_suffix('?')?;
            let question = text.rsplit(['.', '!', ';', '\n']).next()?.trim();
            if !Self::asks_for_comparison_account(question) {
                return None;
            }
            // The preceding account may name the thing the final question
            // refers to. It does not make that account this witness's own.
            let query = work_terms(text);
            let mut trials = self
                .receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .filter(|event| event.witnesses().contains(&self.seed.player))
                .filter_map(|event| {
                    let Effect::CreatorDialogue(effect) = event.outcome() else {
                        return None;
                    };
                    if !effect
                        .gameplay
                        .iter()
                        .any(|entry| entry.title == "Comparison awaiting observation")
                    {
                        return None;
                    }
                    let role = effect
                        .gameplay
                        .iter()
                        .find_map(|entry| entry.division.as_ref())?;
                    let (target, reference) = Self::observer_target(&role.player_task, true)?;
                    let subject = words(target).last()?;
                    if !query.contains(&subject) {
                        return None;
                    }
                    let named = work_terms(target)
                        .into_iter()
                        .chain(work_terms(reference))
                        .filter(|word| query.contains(word))
                        .count();
                    Some((event, (target, reference), named))
                });
            let (mut trial, mut setup, mut named) = trials.next()?;
            let mut ambiguous = false;
            for (candidate, candidate_setup, candidate_named) in trials {
                if candidate_named > named {
                    (trial, setup, named) = (candidate, candidate_setup, candidate_named);
                    ambiguous = false;
                } else if candidate_named == named && setup != candidate_setup {
                    ambiguous = true;
                }
            }
            if ambiguous {
                return Some((None, "Which comparison do you mean? Tell me what you watched or what you used as the mark.".into()));
            }
            if !trial.witnesses().contains(speaker) {
                return Some((
                    None,
                    "I didn’t witness that attempt. Ask someone who was there.".into(),
                ));
            }
            if !audience.is_subset(trial.witnesses()) {
                return Some((
                    None,
                    "I can’t give that account to this group. Some of us weren’t there.".into(),
                ));
            }
            trial.sequence()
        };
        let report = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|event| event.sequence() > trial)
            .filter(|event| {
                event.witnesses().contains(&self.seed.player)
                    && event.witnesses().contains(speaker)
                    && audience.is_subset(event.witnesses())
            })
            .find_map(|event| {
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                let report = effect.gameplay.iter().find(|entry| {
                    entry.title == "Player reports comparison" && entry.agreement == Some(trial)
                })?;
                Some((event.sequence(), report))
            });
        if comparison {
            let (role, _) = self
                .division_history()
                .find(|(entry, _)| entry.source == trial)?;
            let part = if self.state.actors.get(speaker)?.name == role.helper {
                Self::work_completion_line(&role.helper_task, &role.helper)
            } else {
                "I was there for the trial.".into()
            };
            return Some(match report {
                Some((source, report)) => (
                    Some(source),
                    format!(
                        "{part} The view against the mark is what you described: “{}.”",
                        report.detail
                    ),
                ),
                None => (
                    Some(trial),
                    format!("{part} I don’t have a view against the mark to report."),
                ),
            });
        }
        let (source, report) = report?;
        let reply = format!("You described your view as “{}.” We still need a separate view to tell what moved first.", report.detail);
        Some((Some(source), reply))
    }

    fn asks_for_comparison_account(question: &str) -> bool {
        let lower = question.to_lowercase();
        !question.contains(['?', '.', ';', '!', '\n', '"', '“', '”'])
            && !words(question).any(|word| {
                matches!(
                    word.as_str(),
                    "if" | "would" | "suppose" | "pretend" | "next"
                )
            })
            && [
                "what can you personally",
                "what did you personally",
                "what could you see",
                "what did you see",
                "what did you hear",
                "what did you actually see",
                "what did you actually do",
            ]
            .iter()
            .any(|phrase| lower.contains(phrase))
    }

    pub(super) fn observer_target(task: &str, details: bool) -> Option<(&str, &str)> {
        let task = Self::agreed_work_action(task);
        let (verb, target) = task.split_once(' ')?;
        if !matches!(
            verb.to_ascii_lowercase().as_str(),
            "watch" | "compare" | "observe" | "check"
        ) {
            return None;
        }
        let alignment = details
            .then(|| target.strip_prefix("whether "))
            .flatten()
            .and_then(|test| {
                [
                    " stays aligned with ",
                    " stayed aligned with ",
                    " lines up with ",
                    " moves against ",
                    " shifts relative to ",
                ]
                .iter()
                .find_map(|relation| test.split_once(relation))
            });
        let (target, reference) = alignment
            .or_else(|| target.split_once(" against "))
            .or_else(|| target.split_once(" relative to "))?;
        let target = target.trim();
        let reference = reference.trim().trim_end_matches(['.', '?', '!']);
        (target.len() <= 85 && reference.len() <= 85 && words(target).any(|word| word.len() > 3))
            .then_some((target, reference))
    }

    fn observer_focus(
        &self,
        speaker: &str,
        task: &str,
        details: bool,
    ) -> Option<(String, String, String)> {
        let (target, reference) = Self::observer_target(task, details)?;
        let surface = self.proposed_fixed_reference(speaker, reference)?;
        Some((target.into(), reference.into(), surface))
    }

    /// Join the two accepted parts of the check without turning the observer's
    /// action into a claim that the scene changed.
    fn helper_view_line(target: &str, reference: &str) -> String {
        format!("I watched {target} against {reference}. That gives us another view, but I don’t have a result I can vouch for yet.")
    }

    /// The witness's newest own view takes precedence over an older test
    /// on the same fixture by other people.
    pub(in crate::engine) fn helper_view_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
    ) -> Option<(Option<u64>, Vec<String>)> {
        if question.first().is_none_or(|word| word != "what")
            || !question.iter().any(|word| word == "you")
            || !question
                .iter()
                .any(|word| matches!(word.as_str(), "see" | "notice" | "observe"))
            || question.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "earlier" | "before" | "first" | "if" | "suppose" | "think" | "means"
                )
            })
        {
            return None;
        }
        let actor = self.state.actors.get(speaker)?;
        let named = |label: &str| {
            let terms = work_terms(label);
            !terms.is_empty() && question.windows(terms.len()).any(|part| part == terms)
        };
        let (source, optics, witnesses) =
            self.division_history().find_map(|(role, witnesses)| {
                if role.step != "perform"
                    || role.helper != actor.name
                    || !witnesses.contains(speaker)
                    || !witnesses.contains(&self.seed.player)
                {
                    return None;
                }
                let (target, reference) = Self::observer_target(&role.helper_task, true)?;
                if !named(target) && !named(reference) {
                    return None;
                }
                (role.answer == Self::helper_view_line(target, reference)).then_some((
                    role.source,
                    (target, reference),
                    witnesses,
                ))
            })?;
        if !audience.is_subset(witnesses) {
            return Some((
                None,
                vec![
                    "I can’t recount that check to everyone here.".into(),
                    "Some of us weren’t there. I’d discuss my view separately.".into(),
                ],
            ));
        }
        let (target, reference) = optics;
        Some((Some(source), vec![
            format!("I watched {target} against {reference} as we agreed. I don’t have a clear reading to report."),
            format!("My part was watching {target} against {reference}. That check leaves the result open."),
        ]))
    }

    fn compound_inspection(task: &str) -> Option<(&str, &str)> {
        let (look, report) = task.split_once(" and ")?;
        let object = look
            .strip_prefix("look at ")
            .or_else(|| look.strip_prefix("watch "))?;
        let result = report.strip_prefix("tell me ")?;
        let result = result.trim_end_matches(['.', '?', '!']);
        let (kind, _) = result.split_once(' ')?;
        (!object.is_empty()
            && matches!(kind, "where" | "what" | "which")
            && !words(object).chain(words(result)).any(|word| {
                matches!(
                    word.as_str(),
                    "and" | "or" | "if" | "before" | "after" | "unless" | "you" | "your" | "my"
                )
            }))
        .then_some((object, result))
    }

    /// A request to look and report can be answered with an inconclusive
    /// observation. It cannot supply an unknown position or reading.
    pub fn unmeasured_compound_report(task: &str) -> Option<String> {
        let (object, result) = Self::compound_inspection(task)?;
        Some(format!(
            "I looked for {object}. I couldn't tell {result} from that check."
        ))
    }

    pub(in crate::engine) fn compound_check_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
    ) -> Option<(u64, String)> {
        let start = match question {
            [did, you, action, ..] if did == "did" && you == "you" => action,
            [what, did, you, action, ..] if what == "what" && did == "did" && you == "you" => {
                action
            }
            _ => return None,
        };
        if !matches!(start.as_str(), "see" | "notice" | "find" | "look" | "watch")
            || question
                .iter()
                .any(|word| matches!(word.as_str(), "if" | "would" | "next" | "earlier"))
        {
            return None;
        }
        let role = self.division_for(speaker, audience, true, true)?;
        if role.helper != self.state.actors.get(speaker)?.name
            || !matches!(role.step.as_str(), "perform" | "accept")
        {
            return None;
        }
        let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
        let (object, _) = Self::compound_inspection(task)?;
        let target = work_terms(object);
        if target.is_empty() || !question.windows(target.len()).any(|word| word == target) {
            return None;
        }
        if role.step == "accept" {
            return Some((
                role.source,
                "I haven't made that check yet. Tell me when you want me to look.".into(),
            ));
        }
        let expected = Self::unmeasured_compound_report(task)?;
        (role.answer == expected).then_some((role.source, expected))
    }

    pub fn active_helper_observation(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<String> {
        self.checked_helper_observation(
            speaker,
            audience,
            draft,
            CreatorRecipe::for_seed(&self.seed),
        )
    }

    fn checked_helper_observation(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<String> {
        if !self.attempting_agreed_part(speaker, audience, draft)
            || words(draft).any(|word| {
                matches!(
                    word.as_str(),
                    "not" | "never" | "if" | "unless" | "instead" | "stop" | "cancel" | "wait"
                )
            })
        {
            return None;
        }
        let role = self.division_for(speaker, audience, true, true)?;
        if role.condition.is_some()
            || !self.observer_work_cue(
                draft,
                speaker,
                audience,
                &role,
                CreatorRecipe::for_seed(&self.seed),
            )
            || self
                .receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .take_while(|event| event.sequence() > role.source)
                .any(|event| {
                    matches!(event.outcome(), Effect::Moved { actor, .. }
                    if actor == speaker || actor == &self.seed.player)
                })
        {
            return None;
        }
        if recipe.bounded_compound_inspections()
            && !draft.trim_end().ends_with('?')
            && self
                .division_history()
                .find(|(entry, _)| entry.origin == role.origin)
                .is_some_and(|(entry, _)| entry.source == role.source)
            && self.duty_event_gate(role.source, speaker).is_none()
        {
            let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
            if let Some(report) = Self::unmeasured_compound_report(task) {
                return Some(report);
            }
        }
        let (target, reference, _) = self.observer_focus(speaker, &role.helper_task, true)?;
        Some(Self::helper_view_line(&target, &reference))
    }

    pub fn active_observation_prompt(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<String> {
        self.checked_observation_prompt(
            speaker,
            audience,
            draft,
            CreatorRecipe::for_seed(&self.seed),
            true,
        )
    }

    fn checked_observation_prompt(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
        details: bool,
    ) -> Option<String> {
        let role = self.division_for(speaker, audience, true, true)?;
        if role.step != "accept"
            || role.helper != self.state.actors.get(speaker)?.name
            || role.recipient.is_some()
            || draft.contains(['"', '“', '”'])
        {
            return None;
        }
        let (target, reference, _) = self.observer_focus(speaker, &role.player_task, details)?;
        let target_terms = work_terms(&target);
        let reference_terms = work_terms(&reference);
        let observes = Self::agreed_attempt_clause(draft, &role.player_task).is_some()
            || details && draft.split_inclusive(['.', '!', ';', '?', '\n']).map(str::trim).any(|clause| {
                if clause.ends_with('?') { return false; }
                let terms = work_terms(clause);
                matches!(terms.as_slice(), [actor, verb, ..] if actor == "i" && verb == "watch")
                    && target_terms.iter().chain(&reference_terms).all(|word| terms.contains(word))
                    && !terms.iter().any(|word| matches!(word.as_str(), "not" | "never" | "if" | "would" | "pretend"))
            });
        let has_cue = if details {
            self.observer_work_cue(draft, speaker, audience, &role, recipe)
        } else {
            self.matches_work_cue(draft, speaker, audience, &role, recipe, false)
        };
        if !observes || !has_cue || !details && !draft.trim_end().ends_with('?') {
            return None;
        }
        if let Some(question) = draft.trim_end().strip_suffix('?') {
            let question = normalized(question.rsplit(['.', '!', ';', '\n']).next()?.trim());
            if !["what changed", "what moved", "what difference", "did "]
                .iter()
                .any(|prefix| question.starts_with(prefix))
                || words(&question).any(|word| matches!(word.as_str(), "if" | "suppose" | "would"))
            {
                return None;
            }
        }
        Some(format!(
            "{} What did you see {target} do against {reference}?",
            Self::work_completion_line(&role.helper_task, &role.helper)
        ))
    }

    fn observer_work_cue(
        &self,
        draft: &str,
        speaker: &str,
        audience: &BTreeSet<String>,
        role: &WorkDivisionView,
        recipe: CreatorRecipe,
    ) -> bool {
        if self.matches_work_cue(draft, speaker, audience, role, recipe, false) {
            return true;
        }
        let refers_to_one = |role: &WorkDivisionView| {
            let task = Self::work_action_for_helper(&role.helper_task, &role.helper);
            task.contains(" one ")
                && !draft.trim_end().ends_with('?')
                && Self::explicit_work_cue(draft, &task.replace(" one ", " that "), false)
        };
        let mut seen = BTreeSet::new();
        refers_to_one(role)
            && self
                .division_history()
                .filter(|(entry, _)| seen.insert(entry.origin))
                .filter(|(entry, witnesses)| {
                    entry.helper == role.helper
                        && entry.step == "accept"
                        && entry.recipient.is_none()
                        && audience.is_subset(witnesses)
                })
                .filter(|(entry, _)| refers_to_one(entry))
                .all(|(entry, _)| entry.origin == role.origin)
    }

    fn observation_noun(phrase: &str) -> Option<String> {
        work_terms(phrase)
            .into_iter()
            .take_while(|word| {
                !matches!(
                    word.as_str(),
                    "of" | "at"
                        | "from"
                        | "in"
                        | "near"
                        | "beside"
                        | "on"
                        | "over"
                        | "under"
                        | "above"
                        | "below"
                        | "against"
                        | "relative"
                        | "with"
                        | "to"
                )
            })
            .last()
            .filter(|word| {
                word.len() >= 3
                    && !matches!(
                        word.as_str(),
                        "you" | "one" | "them" | "him" | "her" | "first" | "last"
                    )
            })
            .map(|word| word.trim_end_matches('s').into())
    }

    // The reference is the player's intended comparison, not a measured scene fact.
    fn view_check_terms(task: &str, draft: &str) -> Option<(String, String)> {
        let (verb, target) = Self::agreed_work_action(task).split_once(' ')?;
        if !matches!(
            verb.to_ascii_lowercase().as_str(),
            "watch" | "compare" | "observe" | "check"
        ) {
            return None;
        }
        let subject = Self::observation_noun(target)?;
        let input = normalized(draft.trim().trim_end_matches('.'));
        if input.len() > 220
            || input.contains(['.', '?', '!', ';', ':', ',', '\n', '\r', '"', '“', '”'])
            || words(&input).any(|word| {
                matches!(
                    word.as_str(),
                    "not"
                        | "never"
                        | "suppose"
                        | "pretend"
                        | "if"
                        | "would"
                        | "could"
                        | "might"
                        | "before"
                        | "after"
                        | "then"
                        | "unless"
                        | "instead"
                )
            })
        {
            return None;
        }
        let check = if let Some(check) = input.strip_prefix("i compare ") {
            check
        } else {
            let positioned = input
                .strip_prefix("i stay ")
                .or_else(|| input.strip_prefix("i remain "))?;
            let (position, check) = positioned.split_once(" and compare ")?;
            let (at, position) = position.split_once(' ')?;
            let (_, agreed) = target.split_once(" from ")?;
            if !matches!(at, "in" | "at" | "by" | "behind" | "beside" | "near" | "on")
                || work_terms(position) != work_terms(agreed)
            {
                return None;
            }
            check
        };
        let (object, reference) = [" against ", " relative to ", " with ", " to "]
            .into_iter()
            .find_map(|separator| check.split_once(separator))?;
        if [object, reference].into_iter().any(|phrase| {
            phrase.len() > 85
                || words(phrase).any(|word| {
                    matches!(
                        word.as_str(),
                        "and" | "or" | "i" | "you" | "he" | "she" | "we" | "they"
                    )
                })
        }) || Self::observation_noun(object).as_deref() != Some(subject.as_str())
        {
            return None;
        }
        let reference = Self::observation_noun(reference)?;
        (subject != reference).then_some((subject, reference))
    }

    /// Continue the player's part without changing either person's location or role.
    pub fn player_view_check(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<u64> {
        let role = self.division_for(speaker, audience, true, true)?;
        let actor = self.state.actors.get(speaker)?;
        let player = self.state.actors.get(&self.seed.player)?;
        if !CreatorRecipe::for_seed(&self.seed).observed_action()
            || role.step != "perform"
            || role.helper != actor.name
            || role.recipient.is_some()
            || role.condition.is_some()
            || !actor.alive
            || !player.alive
            || actor.location != player.location
            || !audience.contains(speaker)
        {
            return None;
        }
        Self::view_check_terms(&role.player_task, draft)?;
        let mut events = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev());
        let event = loop {
            let event = events.next()?;
            if event.sequence() <= role.source {
                break event;
            }
            match event.outcome() {
                Effect::Moved { actor, .. } if actor == speaker || actor == &self.seed.player => {
                    return None
                }
                Effect::CreatorDialogue(effect)
                    if effect.gameplay.iter().any(|entry| {
                        entry.title == "Player checks agreed view"
                            && entry.agreement == Some(role.source)
                    }) =>
                {
                    return None
                }
                _ => {}
            }
        };
        (event.sequence() == role.source
            && event.witnesses().contains(speaker)
            && event.witnesses().contains(&self.seed.player)
            && audience.is_subset(event.witnesses()))
        .then_some(role.source)
    }

    pub fn player_view_check_line(choice: &str) -> Option<&'static str> {
        match choice {
            "ask" => Some("I can vouch for my part. What did you see when you made the comparison?"),
            "limit" => Some("Tell me what you could compare from your position. I can’t call a result from mine."),
            _ => None,
        }
    }

    fn comparison_report_question(draft: &str) -> bool {
        draft
            .trim()
            .split_once('.')
            .and_then(|(_, question)| question.trim().strip_suffix('?'))
            .is_some_and(Self::asks_for_comparison_account)
    }

    pub fn player_comparison_report(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String, bool)> {
        self.checked_player_comparison_report(speaker, audience, draft, true)
    }

    fn checked_player_comparison_report(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        details: bool,
    ) -> Option<(u64, String, bool)> {
        let role = self.division_for(speaker, audience, true, true)?;
        if role.step != "perform"
            || role.helper != self.state.actors.get(speaker)?.name
            || draft.contains(['"', '“', '”'])
        {
            return None;
        }
        let history = || {
            self.receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
        };
        let checked = if details {
            history()
                .take_while(|event| event.sequence() > role.source)
                .find_map(|event| {
                    if !event.witnesses().contains(speaker)
                        || !audience.is_subset(event.witnesses())
                    {
                        return None;
                    }
                    let Effect::CreatorDialogue(effect) = event.outcome() else {
                        return None;
                    };
                    let check = effect.gameplay.iter().find(|entry| {
                        entry.title == "Player checks agreed view"
                            && entry.agreement == Some(role.source)
                    })?;
                    let (subject, reference) =
                        Self::view_check_terms(&role.player_task, &check.detail)?;
                    Some((event, subject, reference))
                })
        } else {
            None
        };
        let from_check = checked.is_some();
        let (event, subject, surface) = if let Some(check) = checked {
            check
        } else {
            let (target, _, surface) = self.observer_focus(speaker, &role.player_task, details)?;
            let event = history().find(|event| event.sequence() == role.source && event.witnesses().contains(speaker)
                && audience.is_subset(event.witnesses())
                && matches!(event.outcome(), Effect::CreatorDialogue(effect) if effect.gameplay.iter().any(|entry| entry.title == "Comparison awaiting observation")))?;
            (event, words(&target).last()?, surface)
        };
        let closed = history()
            .take_while(|new| new.sequence() > event.sequence())
            .any(|new| match new.outcome() {
                Effect::CreatorDialogue(effect) => effect.gameplay.iter().any(|entry| {
                    entry.title == "Player reports comparison"
                        && entry.agreement == Some(event.sequence())
                }),
                Effect::Moved { actor, .. } => actor == speaker || actor == &self.seed.player,
                _ => false,
            });
        if closed {
            return None;
        }
        let first = if details && Self::comparison_report_question(draft) {
            draft.trim().split_once('.')?.0
        } else {
            draft.trim().trim_end_matches('.')
        };
        if first.contains(['.', '?', '!', ';', '\n']) {
            return None;
        }
        let lower = first.to_ascii_lowercase();
        let prefix = [
            "i saw ",
            "i noticed ",
            "i could see ",
            "i observed ",
            "from my angle",
            "from where i stood",
        ]
        .into_iter()
        .find(|prefix| {
            lower.strip_prefix(prefix).is_some_and(|rest| {
                prefix.ends_with(' ') || details && rest.starts_with([' ', ','])
            })
        })?;
        let report = first
            .get(prefix.len()..)?
            .trim_start_matches(',')
            .trim_start()
            .trim_start_matches("that ");
        let relevant = |needle| {
            words(report)
                .any(|word| word == needle || from_check && word.trim_end_matches('s') == needle)
        };
        if report.len() > 165
            || !relevant(subject.as_str())
            || !relevant(surface.as_str())
            || words(report).any(|word| {
                matches!(
                    word.as_str(),
                    "if" | "would" | "might" | "pretend" | "suppose"
                )
            })
            || !words(report).any(|word| {
                matches!(
                    word.as_str(),
                    "move"
                        | "moved"
                        | "shift"
                        | "shifted"
                        | "stay"
                        | "stayed"
                        | "align"
                        | "aligned"
                        | "pass"
                        | "passed"
                        | "drift"
                        | "drifted"
                        | "cross"
                        | "crossed"
                        | "rise"
                        | "rose"
                        | "fall"
                        | "fell"
                ) || from_check && matches!(word.as_str(), "end" | "ended" | "stop" | "stopped")
            })
        {
            return None;
        }
        Some((event.sequence(), report.into(), from_check))
    }

    pub fn player_comparison_line(choice: &str, draft: &str, from_check: bool) -> Option<String> {
        if from_check {
            return match choice {
                "keep_account" => Some("I’ll keep what you saw as your account. My part doesn’t establish what happened from where you watched.".into()),
                "check_again" => Some("That’s your view. I’d like another check before we call a result.".into()),
                _ => None,
            };
        }
        let next = match choice {
            "keep_account" => "I’ll keep what you saw against the mark as your account. We still need to check what moved first.",
            "check_again" => "Let’s keep your view and ask for another before we decide what moved first.",
            _ => return None,
        };
        let account = if Self::comparison_report_question(draft) {
            "I can vouch for doing my part. The view against the mark comes from you. "
        } else {
            ""
        };
        Some(format!("{account}{next}"))
    }

    pub fn comparison_reference(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String)> {
        let (ask, after) = draft.split_once('?')?;
        let after = normalized(after.trim());
        let states_intention = after.starts_with("i want to ")
            && !after
                .trim_end_matches('.')
                .contains(['.', '?', '!', ';', '\n']);
        if !after.is_empty() && !states_intention {
            return None;
        }
        let ask = normalized(ask);
        if ![
            "can we ",
            "could we ",
            "can i ",
            "could i ",
            "shall we ",
            "should we ",
            "what if we ",
        ]
        .iter()
        .any(|prefix| ask.starts_with(prefix))
            || !words(&ask).any(|word| word == "use")
            || !["reference", "fixed mark", "fixed point"]
                .iter()
                .any(|phrase| ask.contains(phrase))
        {
            return None;
        }
        let role = self.division_for(speaker, audience, true, true)?;
        if role.step != "perform" || role.helper != self.state.actors.get(speaker)?.name {
            return None;
        }
        let trial = self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter().rev())
            .find(|event| event.sequence() == role.source && event.witnesses().contains(speaker)
                && audience.is_subset(event.witnesses())
                && matches!(event.outcome(), Effect::CreatorDialogue(effect) if effect.gameplay.iter().any(|entry| entry.title == "Coordinated attempt")
                    || self.observer_focus(speaker, &role.player_task, true).is_some()))?;
        if self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|event| event.sequence() > trial.sequence())
            .any(|event| matches!(event.outcome(), Effect::Moved { actor, .. } if actor == speaker || actor == &self.seed.player))
        {
            return None;
        }
        Some((
            trial.sequence(),
            self.proposed_fixed_reference(speaker, &ask)?,
        ))
    }

    /// Resolve the first question without treating the proposed division of
    /// work that follows it as an observed movement or an agreed arrangement.
    pub fn comparison_reference_with_roles(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String)> {
        let (question, terms) = draft.split_once('?')?;
        let terms = normalized(terms.trim().trim_end_matches('.'));
        if !["i can ", "i could ", "i will ", "i'll ", "i want to "]
            .iter()
            .any(|lead| terms.starts_with(lead))
            || terms.contains(['.', '?', '!', ';', '\n', '"', '“', '”'])
            || !terms.contains(" while you ")
        {
            return None;
        }
        self.comparison_reference(speaker, audience, &format!("{question}?"))
    }

    /// Carry a candidate only along the latest local agreement, from the
    /// actual suggestion or the later receipt that retained it.
    pub fn trial_reference_to_keep(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<TrialReference> {
        let actor = self.state.actors.get(speaker)?;
        let player = self.state.actors.get(&self.seed.player)?;
        if !actor.alive || !player.alive || actor.location != player.location {
            return None;
        }
        let (role, witnesses) = self.division_history().find(|(role, seen)| {
            role.helper == actor.name && seen.contains(speaker) && role.step != "checkpoint"
        })?;
        if !audience.is_subset(witnesses)
            || role.recipient.is_some()
            || !matches!(role.step.as_str(), "accept" | "counter" | "perform")
        {
            return None;
        }
        let terms = work_terms(draft);
        if sets_aside_reference(&terms) {
            return None;
        }
        let settles_counter = role.step == "counter"
            && role
                .condition
                .as_deref()
                .is_some_and(|condition| Self::accepts_mutual_work_condition(draft, condition));
        let named_surface = self.proposed_fixed_reference(speaker, draft);
        if !settles_counter && named_surface.is_none() {
            return None;
        }
        // Older saves store the proposed reference in a lead. Recover it
        // from that exact utterance and its linked physical attempt.
        let proposal = self.receipts().iter().rev().find_map(|receipt| {
            let (draft, addressed, _) = receipt.request().intent.addressed_dialogue()?;
            if addressed != speaker {
                return None;
            }
            receipt.events().iter().find_map(|event| {
                if event.sequence() < role.source || !event.witnesses().contains(speaker) {
                    return None;
                }
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                let trial = effect
                    .gameplay
                    .iter()
                    .find(|step| step.title == "Possible fixed reference")?
                    .agreement?;
                Some((
                    event,
                    receipt.request().intent.original_input().unwrap_or(draft),
                    trial,
                ))
            })
        });
        let reference = if let Some((event, source_draft, earlier_trial)) = proposal {
            if !audience.is_subset(event.witnesses()) {
                return None;
            }
            let (question, _) = source_draft.split_once('?')?;
            let surface = self.proposed_fixed_reference(speaker, question)?;
            let trial_role = self
                .receipts()
                .iter()
                .flat_map(|receipt| receipt.events())
                .find_map(|trial| {
                    if trial.sequence() != earlier_trial || !audience.is_subset(trial.witnesses()) {
                        return None;
                    }
                    let Effect::CreatorDialogue(effect) = trial.outcome() else {
                        return None;
                    };
                    if !effect
                        .gameplay
                        .iter()
                        .any(|step| step.title == "Coordinated attempt")
                    {
                        return None;
                    }
                    effect
                        .gameplay
                        .iter()
                        .find_map(|step| step.division.as_ref())
                })?;
            if trial_role.helper != actor.name {
                return None;
            }
            let movement = work_terms(Self::agreed_work_action(&trial_role.player_task));
            let target = coordinated_fixture(&movement, true)?.to_owned();
            TrialReference {
                proposed_at: event.sequence(),
                earlier_trial,
                surface,
                target,
            }
        } else {
            role.trial_reference.clone()?
        };
        if !self.fixture_in_current_scene(speaker, std::slice::from_ref(&reference.surface))
            || self
                .receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .take_while(|event| event.sequence() > reference.earlier_trial)
                .any(|event| {
                    matches!(event.outcome(), Effect::Moved { actor, .. }
                    if actor == speaker || actor == &self.seed.player)
                })
        {
            return None;
        }
        // A new division has to name both the original subject and the same
        // surface. Explicit replacements go through the normal proposal path.
        let same_reference = named_surface.as_deref() == Some(reference.surface.as_str());
        let reuses_setup = same_reference
            && terms
                .iter()
                .any(|word| word.trim_end_matches('s') == reference.target);
        (reuses_setup || settles_counter && (named_surface.is_none() || same_reference))
            .then_some(reference)
    }

    pub fn kept_reference_line(surface: &str) -> String {
        format!("We can still try the {surface} as our fixed reference.")
    }

    pub fn reference_for_agreement(surface: &str) -> String {
        format!("The {surface} could give us a fixed point if it stays still.")
    }

    pub fn comparison_reference_line(surface: &str, choice: &str) -> Option<String> {
        match choice {
            "fixed_point" => Some(format!("The {surface} could give us a fixed point. Choose one part of the moving object to watch against it.")),
            "same_setup" => Some(format!("We could compare against the {surface}. What part will we watch before and after the same move?")),
            _ => None,
        }
    }

    pub fn coordinated_comparison_reply(
        completion: &str,
        choice: &str,
        reference: Option<&str>,
    ) -> Option<String> {
        let next = match (choice, reference) {
            ("coord_observe", Some(surface)) =>
                format!("The {surface} is still our reference to try. This pull didn't tell me what moved first."),
            ("coord_reference", Some(surface)) =>
                format!("Let’s check the movement against the {surface} before we call a result."),
            ("coord_observe", None) => "I still can’t tell what moved first.".into(),
            ("coord_reference", None) => "We need a still reference to tell what moved first.".into(),
            _ => return None,
        };
        Some(format!("{completion} {next}"))
    }

    /// A listener can attend an agreed beat without certifying a sound.
    /// Require the same physical action and the same participants. A stated
    /// number of repetitions belongs to the movement, never the hearing.
    pub fn listening_motion(
        role: &WorkDivisionView,
        draft: &str,
        cue: Option<&crate::engine::ExpressiveCue>,
    ) -> Option<String> {
        let (action, query) = draft.trim().strip_suffix('?')?.split_once(['.', '!', '\n'])?;
        if !Self::simple_pair(role, action) || !role.helper_task.eq_ignore_ascii_case("listen")
            || query.contains(['?', '.', '!', ';', '"', '“', '”'])
        {
            return None;
        }
        let ask = work_terms(query);
        if !ask.iter().any(|w| w == "you")
            || !ask.iter().any(|w| matches!(w.as_str(), "hear" | "heard" | "apart" | "distinguish"))
            || ask.iter().any(|w| matches!(w.as_str(), "if" | "would" | "instead" | "while" | "about" | "from" | "before"))
        {
            return None;
        }
        let act = work_terms(action);
        let (who, motion) = act.split_first()?;
        let task = work_terms(&role.player_task);
        let extra = motion.strip_prefix(task.as_slice())?;
        if who != "i" || task.len() < 2 || (!extra.is_empty()
            && !matches!(extra, [n] if n == "once" || n == "twice"))
        {
            return None;
        }
        Self::proposed_bounded_motion(action).or_else(|| {
            let cue = cue?;
            (cue.reply == crate::engine::CueReply::React && cue.recalled.is_none()
                && cue.stage.is_none() && cue.image.is_empty() && !cue.motion.is_empty())
                .then(|| format!("you {}", cue.motion.strip_prefix("you ").unwrap_or(&cue.motion)))
        })
    }

    /// A generated report may describe the listener's uncertainty, never
    /// turn an unseen outcome or a player-supplied count into a finding.
    pub fn uncertain_listening_report(line: &str) -> bool {
        let lower = normalized(line);
        let terms = work_terms(line);
        let rest = lower.strip_prefix("i listened")
            .map(|rest| rest.trim_start_matches([',', ' ']))
            .unwrap_or(&lower);
        let claim = rest.strip_prefix("but ").unwrap_or(rest);
        // Only an inability to distinguish the sound is a valid response.
        // An aside about some other uncertainty cannot qualify a positive
        // report. Tokens omit apostrophes, so check contractions on the text.
        terms.len() >= 5 && line.ends_with('.') && line.matches(['.', '!', '?', ';']).count() == 1
            && ["i cannot ", "i can't ", "i couldn't ", "i could not ", "i'm unsure "]
                .iter().any(|prefix| claim.starts_with(prefix))
            && terms.iter().any(|w| matches!(w.as_str(), "sound" | "noise" | "hear" | "heard" | "sounds" | "hearing"))
            && !claim.contains("you heard")
            && !claim.contains("i heard")
            && !claim.contains("your hearing")
            && !claim.contains(" but ")
            && !claim.contains(" and ")
            && !claim.contains(',')
            && !terms.iter().any(|w| matches!(w.as_str(), "once" | "twice" | "one" | "two" | "three" | "four" | "five"))
            && !line.chars().any(char::is_numeric)
    }

    /// Continue a listening agreement when the player explicitly touches its
    /// agreed fixture. The contact is authoritative. The sound is uncertain.
    pub fn agreed_listening_attempt(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String)> {
        let role = self.division_for(speaker, audience, true, true)?;
        if role.step != "accept"
            || role.recipient.is_some()
            || role.helper != self.state.actors.get(speaker)?.name
            || self
                .division_history()
                .find(|(v, _)| v.origin == role.origin)?
                .0
                .source
                != role.source
            || !words(&role.helper_task).any(|term| matches!(term.as_str(), "listen" | "hear"))
        {
            return None;
        }
        let question = draft
            .split_inclusive('?')
            .find(|part| part.ends_with('?'))?;
        let question = question.rsplit(['.', ';', '!', '\n']).next()?;
        if !words(question)
            .any(|word| matches!(word.as_str(), "hear" | "heard" | "audible" | "sound"))
            || words(question)
                .any(|word| matches!(word.as_str(), "if" | "would" | "another" | "elsewhere"))
        {
            return None;
        }
        let motion = self.creator_surface_contact(speaker, draft)?;
        let action = match words(&motion).nth(1)?.as_str() {
            "tapped" => "tap",
            "knocked" => "knock",
            _ => return None,
        };
        (words(&role.player_task).any(|term| term == action)
            && Self::contact_uses_agreed_surface(&motion, &role.player_task))
        .then_some((role.source, motion))
    }

    /// Pair a new, performed change of pose with the last agreed observation
    /// in this scene. A witness needs access to both views; an interruption
    /// in dialogue does not invalidate the earlier view.
    pub fn compare_observed_views(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String, String)> {
        let actor = self.state.actors.get(speaker)?;
        let player = self.state.actors.get(&self.seed.player)?;
        if !actor.alive || !player.alive || actor.location != player.location {
            return None;
        }
        let question = draft
            .rsplit_once('?')?
            .0
            .rsplit(['.', '!', ';', '\n'])
            .next()?;
        let question = words(question).collect::<Vec<_>>();
        let asks_change = question.iter().any(|word| {
            matches!(
                word.as_str(),
                "now" | "still" | "changed" | "change" | "different" | "difference"
            )
        });
        if !asks_change
            || question
                .iter()
                .any(|word| matches!(word.as_str(), "if" | "would" | "suppose"))
        {
            return None;
        }
        let after = self.observation_motion(speaker, draft)?;
        let motion_kind = |motion: &str| {
            words(motion).any(|word| {
                matches!(
                    word.trim_end_matches('s'),
                    "hand" | "finger" | "thumb" | "palm" | "wrist" | "knuckle"
                )
            })
        };
        for receipt in self.receipts().iter().rev() {
            for event in receipt.events().iter().rev() {
                if matches!(event.outcome(), Effect::Moved { actor, .. }
                    if actor == &self.seed.player || actor == speaker)
                {
                    return None;
                }
                if !event.witnesses().contains(speaker) || !audience.is_subset(event.witnesses()) {
                    continue;
                }
                let Effect::CreatorDialogue(effects) = event.outcome() else {
                    continue;
                };
                let Some(before) = effects
                    .gameplay
                    .iter()
                    .find_map(|effect| effect.demonstration.as_ref())
                else {
                    continue;
                };
                let role = effects
                    .gameplay
                    .iter()
                    .find_map(|effect| effect.division.as_ref())?;
                if role.step != "perform" || role.helper != actor.name || before == &after {
                    return None;
                }
                if !open_episode::has_recorded_motion(
                    receipt.request().intent.addressed_dialogue()?.0,
                ) {
                    return None;
                }
                let same_subject = words(&role.helper_task).any(|term| {
                    term.len() >= 4
                        && !matches!(
                            term.as_str(),
                            "could"
                                | "would"
                                | "tell"
                                | "what"
                                | "that"
                                | "about"
                                | "this"
                                | "which"
                                | "still"
                        )
                        && question
                            .iter()
                            .any(|word| word.trim_end_matches('s') == term.trim_end_matches('s'))
                });
                // The next pose must be another sample of the same kind of
                // movement, rather than a new act that happens to ask a question.
                return (same_subject && motion_kind(before) && motion_kind(&after))
                    .then(|| (event.sequence(), before.clone(), after));
            }
        }
        None
    }

    /// A question about what could be reported may retrieve the paired
    /// observations. Retelling the evidence to the current audience does
    /// not submit a report to an absent person or authorize a new promise.
    pub fn observed_views_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String, String)> {
        if self.observation_motion(speaker, draft).is_some() {
            return None;
        }
        let q = draft.to_lowercase();
        let asks_for_account = [
            "what can ",
            "what could ",
            "what would ",
            "what did ",
            "what do ",
        ]
        .iter()
        .any(|prefix| q.contains(prefix));
        let names_pair = [
            "both views",
            "two views",
            "both positions",
            "two positions",
            "comparison",
            "before and after",
            "the two checks",
        ]
        .iter()
        .any(|part| q.contains(part));
        if !q.contains('?') || !asks_for_account || !names_pair {
            return None;
        }
        let mut known_motions = BTreeMap::new();
        let mut latest = None;
        for receipt in self.receipts() {
            for event in receipt.events() {
                if !event.witnesses().contains(speaker) || !audience.is_subset(event.witnesses()) {
                    continue;
                }
                let Effect::CreatorDialogue(effects) = event.outcome() else {
                    continue;
                };
                let Some(motion) = effects
                    .gameplay
                    .iter()
                    .find_map(|effect| effect.demonstration.as_deref())
                else {
                    continue;
                };
                known_motions.insert(event.sequence(), motion);
                if let Some(prior) = effects
                    .gameplay
                    .iter()
                    .find(|effect| effect.title == "Views compared")
                    .and_then(|effect| effect.agreement)
                    .and_then(|prior| known_motions.get(&prior))
                {
                    latest = Some((event.sequence(), (*prior).to_owned(), motion.to_owned()));
                }
            }
        }
        latest
    }

    pub fn observation_account_reply(before: &str, after: &str, choice: &str) -> Option<String> {
        let lead = match choice {
            "report" => "I'd tell them what I saw.",
            "limit" => "Here's all I can vouch for.",
            _ => return None,
        };
        Some(format!(
            "{lead} First, {before}. Then, {after}. I can't say what another person could see."
        ))
    }

    pub fn observation_comparison_reply(after: &str, choice: &str) -> Option<String> {
        let check = match choice {
            "compare" => "That changes your hand position. It doesn't tell me which part was hidden.",
            "reference" => "We've got both hand positions. I'd still need to compare what the other person can actually see.",
            "second_view" => "I can compare the poses. I'd ask someone at the other viewpoint before promising them what they can see.",
            _ => return None,
        };
        Some(format!("I saw that {after}. {check}"))
    }

    pub fn agreed_observation_reply(motion: &str, choice: &str) -> Option<String> {
        let audio = match choice {
            "listen_limit" | "listen_answer" => {
                Some("I can’t confirm how many contacts reached me by sound.")
            }
            "listen_spacing" | "listen_retry" => {
                Some("I can’t confirm a count by sound. Try leaving a longer gap between contacts.")
            }
            _ => None,
        };
        if let Some(audio) = audio {
            let motion = if matches!(choice, "listen_answer" | "listen_retry") {
                motion.replace(" with my ", " with your ")
            } else {
                motion.to_owned()
            };
            return Some(format!("I listened when {motion}. {audio}"));
        }
        let advice = match choice {
            "reference" => "I need a view before and after to tell what changed.",
            "position" => "From here I can see the move. We'd need another viewpoint to check its effect there.",
            "limit" => "That's the part I can confirm. I can't tell what it changed beyond that.",
            _ => return None,
        };
        Some(format!("I saw that {motion}. {advice}"))
    }

    fn division_for(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        separate_roles: bool,
        spoken_delivery: bool,
    ) -> Option<WorkDivisionView> {
        let actor = self.state.actors.get(speaker)?;
        let (record, witnesses) = self.division_history().find(|(v, w)| {
            if v.step == "checkpoint" || !w.contains(speaker) {
                return false;
            }
            if audience.is_subset(w) {
                return true;
            }
            // An accepted commission to ask a named person authorizes delivering
            // the question. Other private words need fresh consent to be shared.
            v.step == "accept"
                && v.helper == actor.name
                && v.recipient
                    .as_ref()
                    .and_then(|n| self.division_recipient(n, w))
                    .and_then(|r| r.id)
                    .is_some_and(|id| audience.difference(w).all(|new| new == &id))
        })?;
        let mut view = record.clone();
        // A helper may deliver a question without disclosing the player's
        // private job. Original witnesses still retain their own earlier memory.
        if separate_roles && view.player_task.is_empty() {
            if let Some((origin, _)) = self.division_history().find(|(v, w)| {
                v.source == view.origin && w.contains(speaker) && audience.is_subset(w)
            }) {
                view.player_task = origin.player_task.clone();
                if spoken_delivery && view.helper_task == view.answer {
                    view.helper_task = origin.helper_task.clone();
                    view.condition = origin.condition.clone();
                }
            }
        }
        if !audience.is_subset(witnesses) {
            view.player_task.clear();
            view.trial_reference = None;
            view.answer.clear();
            view.condition = None;
        }
        let recipient = view
            .recipient
            .as_ref()
            .and_then(|n| self.division_recipient(n, witnesses));
        view.recipient_here = recipient
            .as_ref()
            .is_some_and(|r| r.place == actor.location);
        view.recipient_location = recipient.and_then(|r| self.place_name_for_division(&r.place));
        Some(view)
    }
}

fn commits(line: &str, separate_roles: bool) -> bool {
    let l = format!(" {} ", normalized(line));
    [
        "i'll ",
        "i will ",
        "i can ",
        "i agree",
        "i accept",
        "i'm willing",
        "let me ",
        "count on me",
        "leave it to me",
        "i take ",
        "i volunteer",
        "i'm happy to ",
        "i'd be happy to ",
    ]
    .iter()
    .any(|s| l.contains(s))
        && ![
            "i won't",
            "i'll not",
            "i can't",
            "i cannot",
            "i will not",
            "unless ",
            "might ",
            "i'm not sure",
            "i can only ",
            "i'll only ",
        ]
        .iter()
        .any(|s| l.contains(s))
        && !(if separate_roles {
            conditional_offer(&l)
        } else {
            l.contains("if ")
        })
        && !line.ends_with('?')
}
fn refuses(l: &str) -> bool {
    [
        "i won't",
        "i wouldn't",
        "i can't",
        "i cannot",
        "i refuse",
        "i decline",
        "i don't want",
        "i'd rather not",
        "i will not",
        "no,",
        "no thanks",
        "no thank",
        "not today",
    ]
    .iter()
    .any(|s| l.contains(s))
        || l.trim_matches(['.', '!', ' ']) == "no"
}
fn mutual_condition(reply: &str) -> bool {
    let text = normalized(reply);
    let Some((_, condition)) = [" as long as ", " only if ", " provided that "]
        .into_iter()
        .find_map(|start| text.rsplit_once(start))
    else {
        return false;
    };
    matches!(
        condition.trim_end_matches(['.', '?', '!', ' ']),
        "we're both okay"
            | "we are both okay"
            | "we both agree"
            | "you're okay with it"
            | "you are okay with it"
            | "you agree"
    )
}

impl Engine {
    /// A response to new options must not grant permission for the old
    /// invitation. Use the same interpretation as the saved choice.
    pub fn nonbinding_answer(line: &str, original_invitation: &str) -> bool {
        stance(line, original_invitation, true) != Some("accept")
    }

    pub fn mutual_work_condition(reply: &str) -> bool {
        mutual_condition(reply)
    }

    pub fn accepts_mutual_work_condition(draft: &str, condition: &str) -> bool {
        if !mutual_condition(condition) || draft.contains(['"', '“', '”']) {
            return false;
        }
        let text = normalized(draft);
        let Some(assent) = text.split(['.', '!', ';', '\n']).next() else {
            return false;
        };
        let assent = assent.trim();
        !assent.contains('?')
            && ![" not ", " if ", " unless ", " but "]
                .iter()
                .any(|word| assent.contains(word))
            && (matches!(
                assent,
                "yes" | "agreed" | "i agree" | "that works for me" | "i'm okay with that"
            ) || ["i'm okay with ", "i am okay with ", "i agree to "]
                .iter()
                .any(|start| assent.starts_with(start)))
    }
}

fn challenge(l: &str) -> bool {
    mutual_condition(l)
        || l.ends_with('?')
        || [
            " if ",
            "unless ",
            "only ",
            "instead",
            "rather ",
            "provided ",
            "on condition",
            "i need",
            "before i ",
            "i'd prefer",
        ]
        .iter()
        .any(|s| l.contains(s))
}
fn conditional_offer(line: &str) -> bool {
    line.trim_start().starts_with("if ")
        || line.split_once(" if ").is_some_and(|(before, _)| {
            let clause = before.rsplit(['.', ',', ';', '!']).next().unwrap_or(before);
            clause.contains("only")
                || !["ask", "check", "find out", "see whether"]
                    .iter()
                    .any(|w| clause.contains(w))
        })
}
fn stance(line: &str, question: &str, separate_roles: bool) -> Option<&'static str> {
    let l = normalized(line);
    if !separate_roles {
        // Frozen owner-review builds used an unqualified preference as assent.
        // Preserve their receipts without using that interpretation for new play.
        return if refuses(&l) {
            Some("decline")
        } else if challenge(&l) {
            Some("alternative")
        } else if commits(line, false)
            || [
                "i want ",
                "i would like ",
                "i'd like ",
                "i prefer ",
                "i choose ",
                "i'd love ",
                "i'd welcome ",
                "yes",
                "please ",
            ]
            .iter()
            .any(|p| l.starts_with(p))
        {
            Some("accept")
        } else {
            None
        };
    }
    let question = normalized(question);
    let q = question
        .split_once(',')
        .filter(|(who, _)| who.split_whitespace().count() <= 3)
        .map_or(question.as_str(), |(_, q)| q.trim());
    let factual = [
        "how long",
        "how much",
        "how many",
        "how soon",
        "when ",
        "where ",
        "what time",
        "what did",
        "what can you tell",
        "what would you tell",
        "why ",
        "who ",
    ];
    if factual.iter().any(|prefix| q.starts_with(prefix))
        || [
            "tell me when",
            "tell us when",
            "tell me how long",
            "tell us how long",
        ]
        .iter()
        .any(|phrase| q.contains(phrase))
    {
        // An estimate or a firsthand account is intelligible in its own
        // right. It is not permission to act or an acceptance of a job.
        return None;
    }
    if refuses(&l) {
        return Some("decline");
    }
    let restricted = ["on my own", "by myself", "alone", "without ", "just me"]
        .iter()
        .any(|p| l.contains(p) && !question.contains(p));
    if challenge(&l) || restricted {
        return Some("alternative");
    }
    if l.trim_matches(['.', '!', ' ']) == "yes"
        || [
            "yes,",
            "yes.",
            "yes please",
            "yes!",
            "i accept",
            "i agree",
            "i'd like that",
            "i would like that",
            "please do",
            "that would help",
            "that works",
        ]
        .iter()
        .any(|p| l.starts_with(p))
    {
        return Some("accept");
    }
    // A stated preference is not an affirmative reply to whatever was offered.
    // Keep the words so a different arrangement can be proposed.
    if commits(line, true)
        || [
            "i'd like ",
            "i would like ",
            "i want ",
            "i choose ",
            "i prefer ",
            "i'd welcome ",
            "please ",
        ]
        .iter()
        .any(|p| l.starts_with(p))
    {
        Some("alternative")
    } else {
        None
    }
}

fn unknown_account(line: &str) -> bool {
    let l = normalized(line);
    let epistemic = [
        "i didn't hear",
        "i did not hear",
        "i haven't heard",
        "i have not heard",
        "i never heard",
        "i don't know",
        "i do not know",
        "i wasn't there",
        "i was not there",
        "i couldn't hear",
        "i couldn't say",
        "i can't tell",
        "i cannot tell",
        "i can't say",
        "i can't vouch",
        "i haven't seen",
        "i haven't been told",
        "i wasn't told",
        "no one told me",
        "nobody told me",
        "i'm not sure",
    ];
    // A disclaimer cannot license a conclusion in the following clause.
    l.split(['.', '!', '?', ';', ',', '—'])
        .flat_map(|s| s.split(" but "))
        .flat_map(|s| s.split(" and "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .all(|s| {
            let s = s.trim_start_matches("so ").trim_start_matches("and ");
            epistemic.iter().any(|p| s.starts_with(p))
                || [
                    "you could ask ",
                    "you can ask ",
                    "ask ",
                    "we could ask ",
                    "we can ask ",
                    "you'd have to ask ",
                ]
                .iter()
                .any(|p| s.starts_with(p))
                || s.starts_with("whether ")
                || s.starts_with("what they chose")
        })
        && epistemic.iter().any(|p| l.contains(p))
}

fn names_different_participant(
    engine: &Engine,
    speaker: &str,
    v: &WorkDivisionView,
    question: &str,
    recipe: CreatorRecipe,
) -> bool {
    engine.state.actors.iter().any(|(id, a)| {
        // A roleplay persona may literally be named "You". In "did you hear"
        // the pronoun addresses this witness; it doesn't introduce an NPC.
        if recipe.addressed_work_recall() && id == &engine.seed.player {
            return false;
        }
        let name = a.name.split_whitespace().next().unwrap_or(&a.name);
        id != speaker
            && a.name != v.helper
            && v.recipient.as_ref() != Some(&a.name)
            && has_name(question, name)
    })
}

#[allow(
    clippy::too_many_arguments,
    reason = "Pass the witness and source inputs explicitly when building the record."
)]
fn recall(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    r: &Reading,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    if r.helper_task.is_some()
        || r.player_task.is_some()
        || r.recipient.is_some()
        || r.choice.is_some()
    {
        return Err(Error::Rule);
    }
    let visible = engine.witnessed_division(speaker, audience);
    let l = normalized(line);
    let valid = match (&visible, r.source) {
        (_, Some(id)) if engine.heard_after_question(speaker, audience)
            .is_some_and(|(at, name, reply)| at == id && (
                line == format!("I heard {name} say, “{reply}”")
                    || line == format!("{name} said, “{reply}”")
            )) => true,
        (_, Some(id)) if engine.last_addressed_question(speaker, audience)
            .is_some_and(|(at, _, question)| at == id && line == format!("I asked, “{question}”")) => true,
        (None, Some(id)) => engine.direct_questions(speaker, audience).iter()
            .any(|(source, _, options)| *source == id && options.iter().any(|s| s == line)),
        (None, None) => unknown_account(line),
        (Some(v), Some(id))
            if id == v.source
                && !v.answer.is_empty()
                && !(recipe.addressed_work_recall()
                    && names_different_participant(engine, speaker, v, original, recipe)) =>
        {
            // The helper may repeat their own exact performance or still
            // current agreement. A bystander’s quotation or any embellished
            // account must still pass the attribution checks below.
            if v.step == "decline" && v.recipient.is_some() && v.speaker == v.helper
                && engine.state.actors.get(speaker).is_some_and(|a| a.name == v.helper)
                && normalized(&v.answer).trim_end_matches(['.', '!'])
                    .strip_prefix("i won't ") == Some(normalized(&v.helper_task).as_str())
                && l.trim_end_matches(['.', '!']).strip_prefix("i didn't ")
                    .or_else(|| l.trim_end_matches(['.', '!']).strip_prefix("i did not "))
                    .is_some_and(|job| job == normalized(&v.helper_task))
                && engine.division_history().find(|(r, _)| r.origin == v.origin)
                    .is_some_and(|(r, witnesses)| r.source == id && audience.is_subset(witnesses))
            {
                true
            } else if (v.step == "perform" || (v.step == "accept" && v.condition.is_none()
                && v.relay.is_none() && !v.player_task.is_empty()
                && engine.division_history().find(|(r, _)| r.origin == v.origin)
                    .is_some_and(|(r, _)| r.source == id)))
                && v.recipient.is_none() && v.speaker == v.helper
                && engine.state.actors.get(speaker).is_some_and(|a| a.name == v.speaker)
                && line == v.answer
                && engine.receipts().iter().rev().any(|receipt| {
                    receipt.events().iter().any(|event| event.sequence() == id)
                        && receipt.events().iter().any(|event| {
                            audience.is_subset(event.witnesses())
                                && matches!(event.outcome(), Effect::Said(said)
                                    if said.speaker == speaker && said.text == line)
                        })
                })
            {
                true
            } else if line.contains(&v.answer) {
                // Require an attribution or self-report; no extra claims outside
                // the quotation, except an unresolved boundary the speaker knows.
                let (intro, tail) = line.split_once(&v.answer).ok_or(Error::Rule)?;
                let intro = normalized(intro);
                let tail = tail.trim_matches(|c: char| {
                    c.is_whitespace() || matches!(c, '“' | '”' | '"' | '.' | '!' | '?' | ',')
                });
                let own = engine
                    .state
                    .actors
                    .get(speaker)
                    .is_some_and(|a| a.name == v.speaker);
                let first = v.speaker.split_whitespace().next().unwrap_or(&v.speaker);
                (own && ["i said", "i asked", "i offered", "i agreed", "my words"]
                    .iter()
                    .any(|p| intro.contains(p))
                    || !own
                        && has_name(&intro, first)
                        && [
                            "heard", "asked", "said", "offered", "answered", "told", "agreed",
                        ]
                        .iter()
                        .any(|p| intro.contains(p)))
                    && (tail.is_empty() || unknown_account(tail))
            } else {
                let anchor = words(&v.helper_task)
                    .chain(words(&v.player_task))
                    .chain(words(&v.answer))
                    .chain(words(&v.helper))
                    .chain(v.recipient.iter().flat_map(|n| words(n)))
                    .any(|w| {
                        w.len() > 2
                            && ![
                                "the", "and", "was", "who", "with", "would", "will", "while",
                                "you", "they", "here", "can", "she", "that", "did", "ask", "said",
                                "want", "for", "her", "what", "your", "this", "have", "heard",
                            ]
                            .contains(&w.as_str())
                            && has_name(line, &w)
                    });
                let absent = unknown_account(line)
                    || [
                        "haven't heard",
                        "didn't hear",
                        "don't know",
                        "not heard",
                        "not sure",
                        "still has",
                        "hasn't answered",
                        "wasn't there",
                        "haven't seen",
                        "don't yet know",
                    ]
                    .iter()
                    .any(|p| l.contains(p));
                let claim = match v.step.as_str() {
                    "accept" => {
                        [
                            "agreed",
                            "offered",
                            "promised",
                            "will ask",
                            "going to",
                            "would ask",
                            "i'll ask",
                            "i can ask",
                            "said they'd",
                            "said he'd",
                            "said she'd",
                        ]
                        .iter()
                        .any(|p| l.contains(p))
                            && ![
                                "already asked",
                                "did ask",
                                "has asked",
                                "was asked",
                                " wanted ",
                                " chose ",
                            ]
                            .iter()
                            .any(|p| l.contains(p))
                            && absent
                    }
                    "carry" => {
                        ["heard", "asked", "put the question"]
                            .iter()
                            .any(|p| l.contains(p))
                            && absent
                    }
                    "counter" => {
                        ["terms", "wanted", "would", "only", "conditions", "asked"]
                            .iter()
                            .any(|p| l.contains(p))
                            && absent
                    }
                    "decline" => ["declined", "refused", "wouldn't", "couldn't", "would not"]
                        .iter()
                        .any(|p| l.contains(p)),
                    // The actual recipient's exact words are required when their
                    // decision is quoted; another person mustn't strengthen it.
                    _ => false,
                };
                claim && anchor
            }
        }
        _ => false,
    };
    if !valid {
        return Err(Error::Rule);
    }
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.social_reply = true;
    turn.reply = Some(line.to_owned());
    turn.record(
        CreatorGameplayKind::Lead,
        "Work account",
        line,
        source,
        r.source,
    );
    Ok(turn)
}

/// An unanswered status inquiry must not become a request to transfer
/// testimony about an unrelated object or gesture when narration fails.
pub(in crate::engine) fn raw_recall(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    original: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    if !recipe.work_division() {
        return None;
    }
    if recipe.report_relay() {
        if let Some(turn) = relay::raw(engine, speaker, audience, original, source, recipe) {
            return Some(turn);
        }
    }
    if recipe.covered_shift() {
        if let Some(turn) = shift::raw(engine, speaker, audience, original, source, recipe) {
            return Some(turn);
        }
    }
    let actor = engine.state.actors.get(speaker)?;
    if recipe.honors_duty_delay()
        && Engine::asks_to_delay_duty(original, recipe.requires_direct_delay())
    {
        if let Some(role) = engine.witnessed_division(speaker, audience).filter(|role| {
            role.helper == actor.name && role.step == "accept" && role.recipient.is_none()
        }) {
            let answer = "I'll wait before I do my part.";
            let mut turn = GameplayTurn::recall(original, recipe);
            turn.social_reply = true;
            turn.reply = Some(answer.into());
            turn.record(
                CreatorGameplayKind::Lead,
                "Duty on hold",
                answer,
                source,
                Some(role.source),
            );
            return Some(turn);
        }
    }
    let text = normalized(original);
    let question = text
        .split_once(',')
        .filter(|(who, _)| {
            actor
                .name
                .split_whitespace()
                .any(|n| who.trim().eq_ignore_ascii_case(n))
        })
        .map(|(_, q)| q.trim())
        .unwrap_or(text.trim());
    if !question.trim_end().ends_with('?') {
        return None;
    }
    let w = words(question).collect::<Vec<_>>();
    let has = |word: &str| w.iter().any(|t| t == word);
    // "What would happen if you asked for a witness?" has neither an
    // earlier question nor a witness account. Preserve prior raw receipts.
    if recipe.offered_method()
        && (question.starts_with("what would happen if ")
            || question.starts_with("what could happen if ")
            || question.starts_with("what happens if ")
            || question.starts_with("what if "))
        && !question
            .trim_end_matches('?')
            .contains(['.', '?', '!', ';', '\n'])
    {
        return None;
    }
    let heard = has("hear") || has("heard") || has("witness") || has("witnessed");
    let asks = has("ask") || has("asked") || has("asking");
    let terms = [
        "agree",
        "agreed",
        "promise",
        "promised",
        "decline",
        "declined",
        "volunteer",
        "volunteered",
        "accept",
        "accepted",
        "choice",
        "chosen",
        "choose",
        "chose",
        "answer",
        "answered",
    ]
    .iter()
    .any(|term| has(term));
    let past = matches!(
        w.first().map(String::as_str),
        Some("did" | "has" | "have" | "had" | "was" | "were" | "who" | "what")
    );
    let known = engine.witnessed_division(speaker, audience);
    if recipe.separates_past_work_questions()
        && (!recipe.narrows_unwitnessed_work()
            || [" while i ", " while we ", " during our "]
                .iter()
                .any(|clause| question.contains(clause)))
    {
        if let Some(asked) = question.strip_prefix("did ") {
            let queried_actor = engine
                .state
                .actors
                .iter()
                .filter(|(id, _)| *id != &engine.seed.player)
                .map(|(_, actor)| actor.name.as_str())
                .find(|name| {
                    name.split_whitespace().next().is_some_and(|first| {
                        asked
                            .strip_prefix(&first.to_lowercase())
                            .is_some_and(|part| part.starts_with(char::is_whitespace))
                    })
                });
            if let Some(name) = queried_actor {
                if known.as_ref().is_none_or(|role| role.helper != name) {
                    let answer = "I don't have a firsthand account of that work.";
                    let mut turn = GameplayTurn::recall(original, recipe);
                    turn.social_reply = true;
                    turn.reply = Some(answer.into());
                    turn.record(
                        CreatorGameplayKind::Lead,
                        "Work account",
                        answer,
                        source,
                        None,
                    );
                    return Some(turn);
                }
            }
        }
    }
    let completed_duty = recipe.completed_duty_readback()
        && known.as_ref().is_some_and(|role| {
            if role.step != "perform" {
                return false;
            }
            let task = work_terms(Engine::work_action_for_helper(
                &role.helper_task,
                &role.helper,
            ));
            let first_question = work_terms(question.split('?').next().unwrap_or(question));
            let ["did", "you", verb, object, ..] = first_question
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()[..]
            else {
                return false;
            };
            task.first().is_some_and(|action| action == verb)
                && (object == "it"
                    || task
                        .iter()
                        .skip(1)
                        .any(|name| first_question[3..].contains(name)))
        });
    let named_outcome = recipe.addressed_work_recall()
        && terms
        && known
            .as_ref()
            .and_then(|v| v.recipient.as_ref())
            .and_then(|name| name.split_whitespace().next())
            .is_some_and(|name| has_name(question, name))
        && [
            "did", "had", "has", "chose", "chosen", "answered", "decided", "accepted", "declined",
        ]
        .iter()
        .any(|token| has(token));
    if !past
        || !(heard && (asks || terms)
            || asks && (has("yet") || has("already") || has("actually"))
            || terms && (has("terms") || has("job") || has("roles"))
            || named_outcome
            || completed_duty)
    {
        return None;
    }
    if known
        .as_ref()
        .is_some_and(|v| names_different_participant(engine, speaker, v, question, recipe))
    {
        return None;
    }
    let line = known.as_ref().map_or_else(
        || "I haven't heard an answer. I can't tell you what they chose.".to_owned(),
        |record| {
            let author = if record.speaker == actor.name {
                "I said".into()
            } else {
                format!("I heard {} say", record.speaker)
            };
            let mut account = format!("{author}, “{}”", record.answer);
            if matches!(record.step.as_str(), "accept" | "carry" | "counter") {
                account.push_str(" I haven't heard their answer.");
            } else if record.step == "perform"
                && recipe.preserves_work_followup()
                && Engine::asks_about_other_observations(original)
            {
                account.push_str(" I can't tell you more from that check.");
            }
            account
        },
    );
    let r = Reading {
        checked_floor: false,
        checked_addressee: false,
        honor_visit_terms: false,
        confirm_mutual_condition: false,
        observation_prompt: false,
        helper_observation: false,
        comparison_details: false,
        omits_brief_duration: false,
        step: "recall".into(),
        source: known.map(|k| k.source),
        choice: None,
        observation: None,
        reference_trial: None,
        reference_from: None,
        records_player_motion: false,
        paired_gesture: false,
        coordinated_cue: false,
        helper_task: None,
        player_task: None,
        recipient: None,
    };
    recall(
        engine, speaker, audience, &r, original, &line, source, recipe,
    )
    .ok()
}

fn stage_meta(step: &str) -> Option<(CreatorGameplayKind, &'static str)> {
    use CreatorGameplayKind::*;
    Some(match step {
        "accept" => (Agreed, "Roles agreed"),
        "counter" => (Proposed, "Role terms open"),
        "decline" => (Declined, "Role declined"),
        "carry" => (Performed, "Question carried"),
        "choose" => (Shared, "Recipient answered"),
        "perform" => (Fulfilled, "Role carried out"),
        _ => return None,
    })
}

/// A privately addressed cue can authorize speaking to the designated
/// recipient. It does not turn their presence into blanket permission to
/// disclose this conversation or bring anyone else into it.
fn outward_cue(original: &str) -> bool {
    let text = normalized(original);
    let tokens = words(&text).collect::<Vec<_>>();
    if [
        "not",
        "no",
        "don't",
        "never",
        "unless",
        "instead",
        "cancel",
        "stop",
        "secretly",
        "privately",
        "yesterday",
        "pretend",
        "imagine",
        "rehearse",
        "hypothetically",
    ]
    .iter()
    .any(|w| tokens.iter().any(|t| t == w))
        || [
            "don't",
            "didn't",
            "wouldn't",
            "shouldn't",
            "not yet",
            "later",
            "tomorrow",
        ]
        .iter()
        .any(|p| text.contains(p))
        || text.contains(['"', '“', '”'])
        || [
            "what if",
            "should we",
            "if you",
            "what would",
            "did you",
            "why did",
            "when did",
            "what did",
            "do you want",
            "how would",
            "have you",
            "among ourselves",
            "between us",
            "keep this to yourself",
        ]
        .iter()
        .any(|w| text.contains(w))
    {
        return false;
    }
    [
        "go ahead",
        "the floor is yours",
        "over to you",
        "your turn",
        "take it from here",
        "put the question",
        "you can ask",
        "let's hear",
        "let them hear",
    ]
    .iter()
    .any(|w| text.contains(w))
        || tokens.iter().any(|w| w == "now" || w == "aloud")
            && tokens.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "ask" | "speak" | "tell" | "offer" | "invite" | "start" | "begin"
                )
            })
}

impl Engine {
    fn speaker_retains_floor(text: &str) -> bool {
        normalized(text)
            .split(['.', '!', ';', ',', '\n'])
            .any(|clause| {
                let Some((prefix, _)) = clause.split_once("take it from here") else {
                    return false;
                };
                words(prefix).any(|w| matches!(w.as_str(), "i" | "we" | "me" | "us"))
            })
    }

    /// A reply handing over the floor only has this meaning immediately
    /// after that companion arrived and invited the player to choose.
    /// No other line, bystander, or earlier visit can authorize disclosure.
    fn offered_visit_floor(&self, speaker: &str) -> bool {
        let Some(actor) = self.state.actors.get(speaker) else {
            return false;
        };
        let Some(receipt) = self.receipts().last() else {
            return false;
        };
        let Some((last, arrival)) = receipt.events().split_last() else {
            return false;
        };
        if !self.visiting_companion(speaker)
            || !matches!(last.outcome(), Effect::Said(s) if s.speaker == speaker && s.text.ends_with('?'))
            || !last.witnesses().contains(&self.seed.player)
            || !arrival.iter().any(|e| {
                matches!(e.outcome(), Effect::Moved { actor: id, to, .. }
                if id == speaker && to == &actor.location)
            })
        {
            return false;
        }
        true
    }

    pub(crate) fn takes_visit_floor(
        &self,
        speaker: &str,
        role: &WorkDivisionView,
        draft: &str,
    ) -> bool {
        if role.step != "accept"
            || !role.recipient_here
            || role.condition.is_some()
            || role.relay.is_some()
            || role.shift.is_some()
            || role.cover_line.is_some()
            || !self.offered_visit_floor(speaker)
            || draft.contains(['?', '“', '”', '"'])
        {
            return false;
        }
        let Some(name) = &role.recipient else {
            return false;
        };
        let Some(helper) = self.state.actors.get(speaker) else {
            return false;
        };
        if helper.name != role.helper {
            return false;
        }
        let line = normalized(draft);
        let mut parts = line.trim().trim_end_matches(['.', '!']).rsplit(['.', '!']);
        let Some(offer) = parts.next().map(str::trim) else {
            return false;
        };
        // A prior refusal can precede the statement of who takes over.
        // Do not silently reinterpret a conditional, new task, or aside.
        if let Some(before) = parts.next() {
            let Some(refusal) = before
                .trim()
                .strip_prefix("don't ")
                .or_else(|| before.trim().strip_prefix("do not "))
            else {
                return false;
            };
            let refusal = match refusal.split_once(',') {
                Some((body, addressed))
                    if helper
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|n| n.eq_ignore_ascii_case(addressed.trim())) =>
                {
                    body
                }
                None => refusal,
                _ => return false,
            };
            if !matches!(refusal, "go first" | "speak first" | "ask") || parts.next().is_some() {
                return false;
            }
        }
        let Some(action) = offer
            .strip_prefix("i'll ")
            .or_else(|| offer.strip_prefix("i will "))
            .or_else(|| offer.strip_prefix("let me "))
        else {
            return false;
        };
        if action == "take it from here" {
            return true;
        }
        let Some(target) = action.strip_prefix("ask ") else {
            return false;
        };
        let target = target
            .trim_end_matches(" myself")
            .trim_end_matches(" instead");
        name.eq_ignore_ascii_case(target)
            || name
                .split_whitespace()
                .next()
                .is_some_and(|n| n.eq_ignore_ascii_case(target))
    }

    pub(crate) fn gives_visit_floor(&self, speaker: &str, draft: &str) -> bool {
        if !self.offered_visit_floor(speaker) {
            return false;
        }
        let Some(actor) = self.state.actors.get(speaker) else {
            return false;
        };
        let cue = draft.trim().trim_end_matches(['.', '!']).trim();
        let same = |text: &str| {
            actor.name.eq_ignore_ascii_case(text.trim())
                || actor
                    .name
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| first.eq_ignore_ascii_case(text.trim()))
        };
        let body = match cue.split_once(',') {
            Some((who, cue)) if same(who) => cue.trim(),
            Some((cue, who)) if same(who) => cue.trim(),
            Some(_) => return false,
            None => cue,
        };
        matches!(
            body.to_ascii_lowercase().as_str(),
            "you first" | "you go first" | "speak first" | "you speak first"
        )
    }

    /// An explicitly addressed question has a narrower audience than
    /// a general floor cue. A mismatched destination or a qualifier after
    /// it cannot authorize sharing the old question with the old listener.
    pub fn directed_delivery(original: &str, recipient: &str) -> Option<bool> {
        let tokens = words(original).collect::<Vec<_>>();
        let words = tokens.iter().map(String::as_str).collect::<Vec<_>>();
        let at = words.iter().position(|w| matches!(*w, "question" | "request" | "invitation"))?;
        let (reference, rest) = words.split_at(at);
        let tail = rest[1..].strip_prefix(&["on"]).unwrap_or(&rest[1..]);
        let [to @ ("to" | "with"), name @ ..] = tail else { return None };
        if original.contains(['"', '“', '”', ';', '\n'])
            || original.trim_end_matches(['?', '!', '.', ' ']).contains(['.', '?', '!'])
        {
            return Some(false);
        }
        // Reduce just the reference to its short form. Check the whole
        // remaining destination under the same rule as "pass it to …".
        let request = match reference {
            ["would" | "can" | "could" | "will", "you", rest @ ..] => rest,
            other => other,
        };
        let [verb, "the" | "this" | "that"] = request.strip_prefix(&["please"]).unwrap_or(request)
        else { return Some(false) };
        Some(Self::refers_to_delivery(
            &format!("{verb} that {to} {}", name.join(" ")), recipient,
        ))
    }

    /// A deictic delivery request can refer to just the pending question.
    /// Bind the entire addressee, with no trailing instructions. This does
    /// not admit a new recipient or let the helper repeat private context.
    pub fn refers_to_delivery(original: &str, recipient: &str) -> bool {
        if original.contains(['"', '“', '”', ';']) || original.trim_end_matches(['?', '!', '.', ' ']).contains(['.', '?', '!']) {
            return false;
        }
        let parts = words(original).collect::<Vec<_>>();
        let names = words(recipient).collect::<Vec<_>>();
        let refs = parts.iter().map(String::as_str).collect::<Vec<_>>();
        let request = match refs.as_slice() {
            ["would" | "can" | "could" | "will", "you", rest @ ..] | ["please", rest @ ..] => rest,
            other => other,
        };
        let request = request.strip_suffix(&["now"]).unwrap_or(request);
        let name = match request {
            ["put" | "pass" | "relay" | "repeat", "that" | "this" | "it", "to", name @ ..]
            | ["share", "that" | "this" | "it", "with", name @ ..] => name,
            _ => return false,
        };
        !name.is_empty() && (name.len() == 1 || name.len() == names.len())
            && names.starts_with(&name.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }
}

fn public_question(line: &str, requested: &str, name: &str) -> bool {
    fn root(w: &str) -> String {
        let mut w = w.to_lowercase();
        for ending in ["ing", "ed", "es", "s"] {
            if w.len() > ending.len() + 2 && w.ends_with(ending) {
                w.truncate(w.len() - ending.len());
                break;
            }
        }
        w
    }
    let text = normalized(line);
    let target = name.split_whitespace().next().unwrap_or(name);
    let question = text
        .split_once(',')
        .filter(|(who, _)| {
            who.trim().eq_ignore_ascii_case(target) || who.trim().eq_ignore_ascii_case(name)
        })
        .map_or(text.trim(), |(_, q)| q.trim());
    if !question.ends_with('?')
        || question[..question.len() - 1].contains(['.', '!', '?', ';', ':', '“', '”', '"'])
    {
        return false;
    }
    let interrogative = [
        "would", "could", "should", "do", "did", "does", "have", "has", "how", "when", "what",
        "which", "where", "who", "why", "are", "is", "will", "can", "may",
    ];
    if !words(question)
        .next()
        .is_some_and(|w| interrogative.contains(&w.as_str()))
    {
        return false;
    }
    // Reasons, private conditions and other people's tasks aren't topics the
    // helper was commissioned to pass on, even when a generation echoes them.
    let low = normalized(requested);
    let subject = &low[..[
        " because ",
        " while ",
        " although ",
        " without telling ",
        " in confidence",
        " in your own words",
        " on my behalf",
        " between us",
        " but don't ",
        ";",
    ]
    .iter()
    .filter_map(|sep| low.find(sep))
    .min()
    .unwrap_or(low.len())];
    let grammar = [
        "the", "a", "an", "of", "for", "with", "about", "in", "at", "as", "or", "and", "can",
        "could", "may", "might", "will", "would", "should", "does", "is", "are", "has", "have",
        "did", "do", "who", "why", "what", "which", "when", "where", "how", "you", "your", "yours",
        "me", "we", "our", "us", "be", "it", "them", "this", "that", "those", "these", "to", "if",
        "still", "until", "before", "after", "any", "some", "another", "much", "long", "many",
        "more", "little", "want", "wants", "like", "prefer", "mind", "take", "need", "please",
        "tell", "say", "let", "know", "share", "try", "ready", "get", "getting", "very", "just",
        "right", "feel", "think", "enough", "now", "here", "there", "remain", "give", "possibly",
        "my", "i", "checking", "check", "come", "out", "finish", "done", "yourself",
    ];
    let anchors = words(subject)
        .filter(|w| {
            !grammar.contains(&w.as_str())
                && !["offer", "ask", "invite", "whether", "his", "her", "their"]
                    .contains(&w.as_str())
                && !w.eq_ignore_ascii_case(target)
        })
        .map(|w| root(&w))
        .collect::<BTreeSet<_>>();
    // A short indirect question can have no content nouns. In that
    // case accept only a lossless change to direct address, never a
    // guessed referent from an earlier private exchange.
    let task_words = words(subject).collect::<Vec<_>>();
    let spoken = words(question).collect::<Vec<_>>();
    if let ([ask, who, wh, person, verb, object], [start, aux, you, action, pronoun])
        = (task_words.as_slice(), spoken.as_slice())
    {
        if ask == "ask" && who.eq_ignore_ascii_case(target)
            && matches!(wh.as_str(), "how" | "where" | "when") && wh == start
            && matches!(person.as_str(), "he" | "she" | "they") && you == "you"
            && aux == "do" && (verb == action || verb.strip_suffix('s') == Some(action.as_str()))
            && matches!(object.as_str(), "it" | "them") && object == pronoun
        {
            return true;
        }
    }
    let mut matched = false;
    for word in words(question) {
        let key = root(&word);
        if anchors.contains(&key) {
            matched = true;
            continue;
        }
        if !grammar.contains(&word.as_str())
            && !subject
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == word)
        {
            return false;
        }
    }
    matched
}

#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn accept(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    r: &Reading,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let actor = engine.state.actors.get(speaker).ok_or(Error::Rule)?;
    if r.coordinated_cue && (r.step != "perform" || r.source.is_none()
        || !recipe.checked_work_execution() || r.observation.is_some()
        || r.observation_prompt || r.helper_observation || r.paired_gesture
        || r.omits_brief_duration || r.reference_trial.is_some() || r.reference_from.is_some())
    {
        return Err(Error::Rule);
    }
    if r.omits_brief_duration
        && (!recipe.explicit_duty_cue()
            || r.step != "perform"
            || r.source.is_none()
            || r.observation.is_some()
            || r.observation_prompt
            || r.helper_observation)
    {
        return Err(Error::Rule);
    }
    if r.observation.is_some() && (r.step != "perform" || r.source.is_none())
        || r.records_player_motion && r.observation.is_none()
        || r.observation_prompt && (r.step != "perform" || r.observation.is_some())
        || r.helper_observation
            && (r.step != "perform" || r.observation_prompt || r.observation.is_some())
        || r.comparison_details && !r.observation_prompt && r.step != "observer_report"
    {
        return Err(Error::Rule);
    }
    if engine
        .state
        .actors
        .get(&engine.seed.player)
        .is_none_or(|p| p.location != actor.location)
    {
        return Err(Error::Rule);
    }
    if r.compares_accounts() {
        let account = account_history::resolve(engine, speaker, audience, original, Some(line))
            .ok_or(Error::Rule)?;
        if !account.accepts(line, r.source, source) {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(original, recipe);
        turn.social_reply = true;
        turn.reply = Some(line.into());
        // The host validates the final entry as the primary response.
        for &id in account.sources.iter().skip(1) {
            turn.record(CreatorGameplayKind::Lead, "Related account",
                "Earlier exchange", source, Some(id));
        }
        turn.record(CreatorGameplayKind::Lead, account.title, line, source, r.source);
        return Ok(turn);
    }
    if matches!(r.step.as_str(), "pause" | "check_timing" | "hold_motion") {
        if !recipe.direct_duty_deferral() || r.helper_task.is_some() || r.player_task.is_some()
            || r.recipient.is_some() || r.choice.is_some() || r.reference_from.is_some()
            || r.reference_trial.is_some() || r.honor_visit_terms || r.confirm_mutual_condition
            || r.paired_gesture || !audience.contains(speaker) {
            return Err(Error::Rule);
        }
        let role = engine.deferrable_duty(speaker, audience)
            .or_else(|| {
                // A private hold never delivers the invitation. Retain
                // the accepted source for a separate, explicit cue.
                if r.step != "pause" || audience.len() != 1 || !Engine::affirms_wait(original, line) {
                    return None;
                }
                engine.witnessed_division(speaker, audience).filter(|role|
                    role.recipient.is_some() && role.helper == actor.name
                        && Engine::pauses_agreed_task(role, original))
            })
            .filter(|role| Some(role.source) == r.source).ok_or(Error::Rule)?;
        if r.step == "check_timing" {
            // The helper can witness the movement without starting their own
            // part. Keep the original agreement open for the answer.
            let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
            if !engine.check_paused_part(&role, original, audience)
                || !Engine::checks_task_timing(task, line)
                || engine.duty_event_gate(role.source, speaker).is_some() {
                return Err(Error::Rule);
            }
            let motion = Engine::own_motion(&role, original.trim().trim_end_matches(['.', '!']))
                .ok_or(Error::Rule)?;
            let mut turn = GameplayTurn::recall(original, recipe);
            turn.input_kind = CreatorInputKind::Mixed;
            turn.social_reply = true;
            turn.record(CreatorGameplayKind::Performed, "Player followed through", &motion, source, r.source);
            turn.effects.last_mut().ok_or(Error::Rule)?.demonstration = Some(motion);
            turn.reply = Some(line.to_owned());
            return Ok(turn);
        }
        let movement = if r.step == "hold_motion" {
            if audience.len() != 1 || !Engine::affirms_wait(original, line) {
                return Err(Error::Rule);
            }
            Some(Engine::motion_with_hold(&role, original).ok_or(Error::Rule)?)
        } else {
            None
        };
        if movement.is_none() && !Engine::pauses_agreed_task(&role, original)
            && !engine.defers_restart(&role, speaker, audience, original) {
            return Err(Error::Rule);
        }
        if engine.duty_event_gate(role.source, speaker).is_some() {
            return Err(Error::Rule);
        }
        // Earlier explicit vetoes/timing answers are saved under the
        // original wire rules. The new direct-agreement route has no
        // legacy receipts and requires affirmative timing.
        if (Engine::player_signal(&normalized(original)).is_some()
            || (!Engine::pauses_agreed_task(&role, original)
                && !engine.has_timing_question(&role, speaker, audience)))
            && !Engine::affirms_wait(original, line)
        {
            return Err(Error::Rule);
        }
        let reply = normalized(line);
        let first = reply.trim_end_matches(['.', '!']);
        if !first.starts_with("i") || first.contains(['.', '!', '?', ';', ','])
            || !words(first).any(|w| matches!(w.as_str(), "wait" | "waiting"))
            || words(first).any(|w| matches!(w.as_str(), "not" | "never" | "won't" | "can't" | "did" | "and"))
        {
            return Err(Error::Rule);
        }
        // Keep the agreement open even when the player has moved.
        let mut turn = GameplayTurn::recall(original, recipe);
        if let Some(motion) = movement {
            turn.input_kind = CreatorInputKind::Mixed;
            turn.record(CreatorGameplayKind::Performed, "Player followed through", &motion, source, r.source);
            turn.effects.last_mut().ok_or(Error::Rule)?.demonstration = Some(motion);
        }
        turn.social_reply = true;
        turn.record(CreatorGameplayKind::Lead, "Duty on hold", line, source, Some(role.source));
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if r.step == "player_part" {
        if !recipe.checked_work_execution() || r.helper_task.is_some() || r.player_task.is_some()
            || r.recipient.is_some() || r.choice.is_some() || r.reference_from.is_some()
            || r.reference_trial.is_some() || r.honor_visit_terms || r.confirm_mutual_condition {
            return Err(Error::Rule);
        }
        let mut role = engine.witnessed_division(speaker, audience)
            .filter(|work| Some(work.source) == r.source).ok_or(Error::Rule)?;
        let motion = engine.player_pickup(&role, speaker, audience, original).ok_or(Error::Rule)?;
        let mut turn = GameplayTurn::recall(original, recipe);
        turn.input_kind = CreatorInputKind::Mixed;
        turn.social_reply = true;
        turn.reply = Some(line.to_owned());
        turn.record(CreatorGameplayKind::Performed, "Player followed through", &motion, source, r.source);
        let entry = turn.effects.last_mut().ok_or(Error::Rule)?;
        entry.demonstration = Some(motion);
        role.source = source;
        role.step = r.step.clone();
        role.answer = line.to_owned();
        entry.division = Some(role);
        let direction = state.direction.get_or_insert_with(Default::default);
        direction.source = source;
        direction.decision = format!("{} · {line}", actor.name);
        direction.next.clear();
        return Ok(turn);
    }
    let full_reply = line;
    let kept_reference = if let Some(source) = r.reference_from {
        if r.step != "accept"
            || r.reference_trial.is_some()
            || r.recipient.is_some()
            || !audience.contains(speaker)
        {
            return Err(Error::Rule);
        }
        let reference = engine
            .trial_reference_to_keep(speaker, audience, original)
            .ok_or(Error::Rule)?;
        if reference.proposed_at != source {
            return Err(Error::Rule);
        }
        Some((Engine::kept_reference_line(&reference.surface), reference))
    } else {
        None
    };
    let reference = if let Some(trial) = r.reference_trial {
        if r.source.is_some()
            || !matches!(r.step.as_str(), "accept" | "counter" | "decline")
            || r.recipient.is_some()
            || !audience.contains(speaker)
        {
            return Err(Error::Rule);
        }
        let (basis, surface) = engine
            .comparison_reference_with_roles(speaker, audience, original)
            .ok_or(Error::Rule)?;
        if trial != basis {
            return Err(Error::Rule);
        }
        let answer = Engine::reference_for_agreement(&surface);
        Some((trial, surface, answer))
    } else {
        None
    };
    let reference_reply = reference
        .as_ref()
        .map(|(_, _, answer)| answer)
        .or_else(|| kept_reference.as_ref().map(|(answer, _)| answer));
    let line = if let Some(answer) = reference_reply {
        full_reply
            .strip_suffix(answer)
            .ok_or(Error::Rule)?
            .trim_end()
    } else {
        full_reply
    };
    if recipe.report_relay() {
        if let Some(result) =
            relay::checked(engine, speaker, audience, r, original, line, source, recipe)
        {
            return result;
        }
    }
    if recipe.covered_shift() && matches!(r.step.as_str(), "cover" | "recall") {
        if let Some(turn) = shift::read(
            engine, state, speaker, audience, r, original, line, source, recipe,
        ) {
            return turn;
        }
        if r.step == "cover" {
            return Err(Error::Rule);
        }
    }
    if r.named_account() {
        if r.helper_task.is_some() || r.player_task.is_some() || r.choice.is_some()
            || r.recipient.is_some() || reference_reply.is_some() || r.paired_gesture
        {
            return Err(Error::Rule);
        }
        let account = engine.named_duty_account(speaker, audience, original).ok_or(Error::Rule)?;
        if !account.accepts(r.source, line) {
            // A saved question could predate recognition of the player's
            // earlier claim. Only its exact, source-free uncertainty is safe.
            let legacy = r.source.is_none() && !account.witnessed && account.receipt.is_some()
                && account.alternatives.is_some()
                && original.trim().strip_suffix('?')
                    .and_then(|q| engine.duty_topic(q, &actor.name))
                    .is_some_and(|topic| topic.kind.replies(&topic.supplied_name, audience.len() > 1)
                        .iter().any(|choice| choice == line));
            if !legacy { return Err(Error::Rule); }
        }
        let mut turn = GameplayTurn::recall(original, recipe);
        turn.social_reply = true;
        turn.reply = Some(line.into());
        let title = if account.alternatives.is_some() && account.receipt.is_none() {
            "Player report"
        } else {
            "Work account"
        };
        turn.record(CreatorGameplayKind::Lead, title, line, source, r.source);
        return Ok(turn);
    }
    if r.step == "recall" {
        return recall(engine, speaker, audience, r, original, line, source, recipe);
    }
    if matches!(
        r.step.as_str(),
        "trial_sighting" | "trial_sighting_grounded" | "trial_sighting_current"
    ) {
        let read = engine
            .checked_trial_sighting(
                speaker,
                audience,
                original,
                r.step != "trial_sighting",
                r.step == "trial_sighting_current",
            )
            .ok_or(Error::Rule)?;
        let answer = match r.choice.as_deref() {
            Some("first") => &read.answers[0],
            Some("second") => &read.answers[1],
            _ => return Err(Error::Rule),
        };
        if r.source != read.source
            || answer != line
            || r.helper_task.is_some()
            || r.player_task.is_some()
            || r.recipient.is_some()
            || r.confirm_mutual_condition
            || r.honor_visit_terms
        {
            return Err(Error::Rule);
        }
        return Ok(read.record(original, line, source, recipe));
    }
    if r.step == "observer_check" {
        let trial = engine
            .player_view_check(speaker, audience, original)
            .ok_or(Error::Rule)?;
        if r.source != Some(trial)
            || r.helper_task.is_some()
            || r.player_task.is_some()
            || r.recipient.is_some()
            || r.confirm_mutual_condition
            || r.honor_visit_terms
            || r.choice.as_deref().and_then(Engine::player_view_check_line) != Some(line)
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(original, recipe);
        turn.input_kind = CreatorInputKind::Mixed;
        turn.social_reply = true;
        turn.record(
            CreatorGameplayKind::Performed,
            "Player checks agreed view",
            original.trim(),
            source,
            Some(trial),
        );
        turn.reply = Some(line.into());
        return Ok(turn);
    }
    if r.step == "observer_report" {
        let (trial, report, from_check) = engine
            .checked_player_comparison_report(speaker, audience, original, r.comparison_details)
            .or_else(|| {
                (!r.comparison_details)
                    .then(|| {
                        engine.checked_player_comparison_report(speaker, audience, original, true)
                    })
                    .flatten()
            })
            .ok_or(Error::Rule)?;
        if r.source != Some(trial)
            || r.helper_task.is_some()
            || r.player_task.is_some()
            || r.recipient.is_some()
            || r.confirm_mutual_condition
            || r.honor_visit_terms
            || r.choice
                .as_deref()
                .and_then(|choice| Engine::player_comparison_line(choice, original, from_check))
                .as_deref()
                != Some(line)
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(original, recipe);
        turn.social_reply = true;
        turn.record(
            CreatorGameplayKind::Shared,
            "Player reports comparison",
            &report,
            source,
            Some(trial),
        );
        turn.reply = Some(line.into());
        return Ok(turn);
    }
    if r.step == "reference" {
        let (trial, surface) = engine
            .comparison_reference(speaker, audience, original)
            .ok_or(Error::Rule)?;
        if r.source != Some(trial)
            || r.helper_task.is_some()
            || r.player_task.is_some()
            || r.recipient.is_some()
            || r.observation.is_some()
            || r.honor_visit_terms
            || r.choice
                .as_deref()
                .and_then(|choice| Engine::comparison_reference_line(&surface, choice))
                .as_deref()
                != Some(line)
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(original, recipe);
        turn.social_reply = true;
        turn.record(
            CreatorGameplayKind::Lead,
            "Possible fixed reference",
            line,
            source,
            Some(trial),
        );
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    let separate_roles = recipe.separate_work_roles();
    if recipe.player_wait_questions()
        && original.trim_end().ends_with('?')
        && matches!(r.step.as_str(), "accept" | "counter" | "decline")
        && asks_waiting_hypothetical(original, &actor.name, recipe)
    {
        return Err(Error::Rule);
    }
    let (kind, mut title) = stage_meta(&r.step).ok_or(Error::Rule)?;
    let lower = normalized(line);
    let mut clarified_preference = false;
    let mut rec = if let Some(id) = r.source {
        let mut visible = engine
            .division_for(speaker, audience, separate_roles, recipe.spoken_delivery())
            .filter(|v| v.source == id)
            .ok_or(Error::Rule)?;
        // An uninformed witness may recall an old offer but cannot execute a
        // stale transition after its owner has already changed or completed it.
        let (latest, heard) = engine.division_history()
            .find(|(v, _)| v.origin == visible.origin)
            .ok_or(Error::Rule)?;
        // The recipient can give a fresh answer in company after privately
        // asking for clarification. Keep the shared question as the public
        // source. Never copy the intervening private words or grant a role.
        clarified_preference = r.step == "choose"
            && visible.recipient_here
            && heard.contains(speaker)
            && Engine::open_preference(latest, &actor.name)
            && visible.recipient == latest.recipient
            && visible.helper_task == latest.helper_task
            && (latest.source == id || visible.step == "carry");
        if latest.source != id && !clarified_preference {
            return Err(Error::Rule);
        }
        if r.helper_task.is_some() || r.player_task.is_some() || r.recipient.is_some() {
            return Err(Error::Rule);
        }
        let is_helper = visible.helper == actor.name;
        if r.step == "perform"
            && engine
                .duty_event_gate(visible.source, speaker)
                .is_some_and(|(gate, _)| {
                    engine
                        .duty_event_proof(gate, speaker, audience, recipe)
                        .is_none()
                })
        {
            return Err(Error::Rule);
        }
        if r.confirm_mutual_condition
            && (r.step != "accept"
                || visible.step != "counter"
                || !visible
                    .condition
                    .as_deref()
                    .is_some_and(|terms| Engine::accepts_mutual_work_condition(original, terms)))
        {
            return Err(Error::Rule);
        }
        // Existing receipts replay their original delivery rule. A newly
        // checked delivery cannot turn a first-person takeover into consent.
        let takes_over = engine.takes_visit_floor(speaker, &visible, original);
        if r.checked_floor && r.step == "carry" && (takes_over || Engine::speaker_retains_floor(original)) {
            return Err(Error::Rule);
        }
        let signal_decision = recipe.proposed_signals()
            && is_helper
            && r.step == "decline"
            && Engine::offered_signal_response(&visible, original).is_some_and(
                |(step, choices)| step == r.step && choices.iter().any(|reply| reply == line),
            );
        let released = recipe.proposed_signals()
            && is_helper
            && r.step == "decline"
            && (!Engine::short_refusal(original)
                || engine
                    .receipts()
                    .last()
                    .and_then(|prior| prior.events().last())
                    .is_some_and(|event| {
                        event.sequence() > visible.source
                            && audience.is_subset(event.witnesses())
                            && matches!(event.outcome(), Effect::Said(q) if q.speaker == speaker
                            && Engine::confirm_current_job(&visible).contains(&q.text))
                    }))
            && (Engine::stand_down_reply(&visible, original)
                .is_some_and(|lines| lines.iter().any(|l| l == line))
                || Engine::stands_down_from_activity(&visible, original, line)
                || audience.len() == 1 && audience.contains(speaker)
                    && Engine::dismisses_pair(&visible, original)
                    && engine.live_pair_context(&visible, speaker, audience)
                    && {
                        let reply = normalized(line);
                        let task = Engine::work_action_for_helper(&visible.helper_task, &visible.helper);
                        let own = Engine::reciprocal_task(task).unwrap_or_else(|| task.to_owned());
                        let refusal = reply.trim_end_matches(['.', '!']);
                        refusal.strip_prefix("i won't ").or_else(|| refusal.strip_prefix("i will not "))
                            .is_some_and(|job| job == normalized(&own))
                    }
                || takes_over && normalized(line).trim_end_matches(['.', '!'])
                    .strip_prefix("i won't ").is_some_and(|task| task == normalized(&visible.helper_task)));
        match (r.step.as_str(), visible.step.as_str()) {
            ("decline", "accept") if released => title = "Task called off",
            ("decline", "accept") if signal_decision => {}
            ("accept" | "counter" | "decline", "counter") if is_helper => {}
            ("accept", "choose") => {
                let revised = Engine::accepted_revision(&visible, &actor.name, original)
                    .ok_or(Error::Rule)?;
                if !Engine::work_acceptance_lines(revised, &actor.name)
                    .iter()
                    .any(|s| s == line)
                {
                    return Err(Error::Rule);
                }
                visible.helper_task = revised.to_string();
                visible.helper = actor.name.clone();
                visible.recipient = None;
                visible.recipient_here = false;
                visible.recipient_location = None;
                visible.choice = None;
                visible.condition = None;
                visible.player_task.clear();
            }
            ("carry", "accept") if is_helper && visible.recipient_here => {}
            ("choose", "carry") if visible.recipient_here && !clarified_preference => {}
            ("choose", "choose" | "carry") if clarified_preference => {
                let lead = original.trim().split_inclusive(['.', '!', '?', ';', '\n'])
                    .next().ok_or(Error::Rule)?.trim();
                // Only a reply anchored in the player's explanation can
                // replace the question. Preserve the original as its source.
                if lead.ends_with('?') || line.contains('?') || r.choice.is_some()
                    || !words(lead).any(|term| {
                        term.chars().count() >= 3
                            && !words(&visible.helper_task).any(|known| known == term)
                            && !words(&actor.name).any(|name| name == term)
                            && words(line).any(|spoken| spoken == term)
                    })
                {
                    return Err(Error::Rule);
                }
            }
            ("perform", "accept") if is_helper && visible.recipient.is_none() => {}
            ("perform", "choose") if is_helper && visible.choice.as_deref() == Some("accept") => {}
            ("perform", "choose") if recipe.checked_work_execution() => {
                let task = engine.recipient_cue(&visible, speaker, audience, original).ok_or(Error::Rule)?;
                visible.helper = actor.name.clone();
                visible.helper_task = task;
                visible.recipient = None;
                visible.recipient_location = None;
                visible.recipient_here = false;
                visible.choice = None;
            }
            _ => return Err(Error::Rule),
        }
        visible
    } else {
        if r.confirm_mutual_condition
            || !matches!(r.step.as_str(), "accept" | "counter" | "decline")
            || recipe.separates_past_work_questions()
                && Engine::asks_about_past_work(original, &actor.name)
        {
            return Err(Error::Rule);
        }
        let job = |proposed: Option<&str>, player| {
            if separate_roles {
                task_span(original, proposed, player).or_else(|e| {
                    let request = Engine::work_request(original, &actor.name);
                    // Audience holds listeners. The player's own witness row
                    // is added separately by the dialogue event builder.
                    if audience.len() != 1 || !audience.contains(speaker) || request == original {
                        return Err(e);
                    }
                    let Some((helper, actor)) = Engine::short_work_roles(request) else {
                        return Err(e);
                    };
                    let role = if player { actor } else { helper };
                    if !proposed.is_some_and(|span| span.eq_ignore_ascii_case(role)) {
                        return Err(e);
                    }
                    Ok(role.to_owned())
                })
            } else {
                quoted_part(original, proposed)
            }
        };
        let named_work = if recipe.named_work_actor() {
            let names = engine
                .state
                .actors
                .iter()
                .filter(|(id, actor)| *id != &engine.seed.player && actor.alive)
                .map(|(_, actor)| actor.name.as_str());
            Engine::named_work_actor(original, names)
        } else {
            None
        };
        if named_work.is_some_and(|(name, _)| name != actor.name) {
            return Err(Error::Rule);
        }
        let clarified = (recipe.direct_duty_deferral() && r.player_task.is_none()
            && r.recipient.is_none() && audience.len() == 1 && audience.contains(speaker)
            && matches!(r.step.as_str(), "accept" | "decline"))
            .then(|| {
                let (request, reply) = engine.unresolved_inspection(speaker, audience)?;
                Engine::clarified_inspection(&request, &reply, original)
            })
            .flatten()
            .filter(|task| r.helper_task.as_ref() == Some(task));
        let helper = job(r.helper_task.as_deref(), false).or_else(|_| {
            if let Some(task) = &clarified {
                return Ok(task.clone());
            }
            if separate_roles && r.recipient.is_none() {
                if let Some((task, Some(part))) = engine.returned_offer(speaker, audience, original) {
                    if r.helper_task.as_ref() == Some(&task) && r.player_task.as_ref() == Some(&part) {
                        return Ok(task);
                    }
                }
            }
            // A derived request has exactly one valid recipient, action and
            // retained player task. Recompute all three on validation and replay.
            let plan = engine
                .suggested_performer(speaker, audience, original)
                .ok_or(Error::Rule)?;
            let expected = plan.request().ok_or(Error::Rule)?;
            if r.recipient.as_ref() != Some(&plan.performer)
                || r.player_task.as_ref() != Some(&plan.player)
                || r.helper_task.as_ref() != Some(&expected)
            {
                return Err(Error::Rule);
            }
            Ok(expected)
        })?;
        let player = if r.player_task.is_none() && recipe.direct_duty_deferral()
            && r.recipient.is_none() && audience.len() == 1 && !r.paired_gesture
            && r.reference_from.is_none() && r.reference_trial.is_none()
            && matches!(r.step.as_str(), "accept" | "decline")
            && (Engine::individual_inspection(original) == Some(helper.as_str())
                || clarified.as_ref() == Some(&helper))
            && work_terms(line).ends_with(&work_terms(&helper))
        {
            String::new()
        } else {
            job(r.player_task.as_deref(), true)?
        };
        if !player.is_empty() && (helper.to_lowercase().contains(&player.to_lowercase())
            || player.to_lowercase().contains(&helper.to_lowercase()))
        {
            return Err(Error::Rule);
        }
        let recipient = match r.recipient.as_deref().filter(|n| !n.is_empty()) {
            Some(name) => {
                let found = engine
                    .division_recipient(name, audience)
                    .ok_or(Error::Rule)?;
                if found.id.as_deref() == Some(speaker)
                    || recipe.named_work_recipient()
                        && named_work.is_some()
                        && !Engine::named_work_recipient(&helper, &found.name)
                {
                    return Err(Error::Rule);
                }
                let first = found.name.split_whitespace().next().ok_or(Error::Rule)?;
                let known = has_name(original, first)
                    || engine
                        .state
                        .claims
                        .iter()
                        .rev()
                        .filter(|c| {
                            c.speaker == engine.seed.player && audience.is_subset(&c.audience)
                        })
                        .take(4)
                        .any(|c| has_name(&c.text, first));
                if !known {
                    return Err(Error::Rule);
                }
                Some(found)
            }
            None => None,
        };
        WorkDivisionView {
            shift: None,
            relay: None,
            relay_intent: None,
            cover_line: None,
            source,
            origin: source,
            step: String::new(),
            speaker: actor.name.clone(),
            helper: actor.name.clone(),
            helper_task: helper,
            player_task: player,
            answer: String::new(),
            recipient: recipient.as_ref().map(|r| r.name.clone()),
            recipient_location: recipient
                .as_ref()
                .and_then(|r| engine.place_name_for_division(&r.place)),
            recipient_here: recipient.is_some_and(|r| r.place == actor.location),
            choice: None,
            condition: None,
            trial_reference: None,
        }
    };
    if let Some((_, reference)) = &kept_reference {
        let helper_names_target =
            words(&rec.helper_task).any(|word| word.trim_end_matches('s') == reference.target);
        let player_names_target =
            words(&rec.player_task).any(|word| word.trim_end_matches('s') == reference.target);
        if rec.recipient.is_some() || !(helper_names_target || player_names_target) {
            return Err(Error::Rule);
        }
        rec.trial_reference = Some(reference.clone());
    }
    let observation_motion = if let Some(choice) = r.observation.as_deref() {
        let (basis, motion) = if choice == "attend_motion" {
            if !recipe.qualified_motion_recall() || r.step != "perform" || r.source != Some(rec.source)
                || r.observation_prompt || r.helper_observation || r.paired_gesture || r.coordinated_cue
                || r.reference_from.is_some() || r.reference_trial.is_some() || r.comparison_details
                || !r.records_player_motion || !Engine::uncertain_listening_report(line)
            {
                return Err(Error::Rule);
            }
            let cue = engine.expressive_cue(speaker, audience, original);
            let motion = Engine::listening_motion(&rec, original, cue.as_ref()).ok_or(Error::Rule)?;
            (rec.source, motion)
        } else if choice.starts_with("coord_") {
            let (basis, action, completion, reference) = engine
                .coordinated_comparison(speaker, audience, original)
                .ok_or(Error::Rule)?;
            if Some(basis) != r.source
                || Engine::coordinated_comparison_reply(&completion, choice, reference.as_deref())
                    .as_deref()
                    != Some(line)
            {
                return Err(Error::Rule);
            }
            (basis, action)
        } else if choice.starts_with("listen_") {
            engine
                .agreed_listening_attempt(speaker, audience, original)
                .ok_or(Error::Rule)?
        } else {
            engine
                .agreed_observation_attempt(speaker, audience, original)
                .ok_or(Error::Rule)?
        };
        if choice != "attend_motion" && !choice.starts_with("coord_")
            && (Some(basis) != r.source
                || Engine::agreed_observation_reply(&motion, choice).as_deref() != Some(line))
        {
            return Err(Error::Rule);
        }
        let motion = if matches!(choice, "listen_answer" | "listen_retry") {
            motion.replace(" with my ", " with your ")
        } else {
            motion
        };
        Some(motion)
    } else {
        None
    };
    let paired_motion = if r.coordinated_cue {
        Some(Engine::joint_work_motion(&rec, original)
            .or_else(|| engine.simultaneous_start(&rec, original, audience))
            .ok_or(Error::Rule)?)
    } else {
        None
    };
    if recipe.checked_work_execution() && r.step == "perform" && observation_motion.is_none() {
        let task = if recipe.vocative_work_tasks() {
            Engine::work_action_for_helper(&rec.helper_task, &rec.helper)
        } else {
            &rec.helper_task
        };
        let exact_account = recipe.vocative_work_tasks()
            && !task.is_empty()
            && line == Engine::work_completion_line(&rec.helper_task, &rec.helper);
        // The cue belongs to the player. Prefix matching alone would
        // certify a reply that also claims the player's part or another deed.
        let checked_reply = if r.coordinated_cue {
            let terms = work_terms(line);
            let expected = work_terms(Engine::agreed_work_action(task));
            let spoken = terms.iter().skip(1)
                .skip_while(|w| matches!(w.as_str(), "have" | "just" | "already"));
            // Accept the speaker's perspective on the exact same task.
            // Preserve replay of earlier receipts in the original wording.
            spoken.count() == expected.len() && (Engine::completed_agreed_work(line, task)
                || Engine::reciprocal_report(line, task) == Some(true))
        } else if r.helper_observation {
            engine
                .checked_helper_observation(speaker, audience, original, recipe)
                .as_deref()
                == Some(line)
        } else if r.observation_prompt {
            engine
                .checked_observation_prompt(
                    speaker,
                    audience,
                    original,
                    recipe,
                    r.comparison_details,
                )
                .as_deref()
                == Some(line)
                || !r.comparison_details
                    && engine
                        .checked_observation_prompt(speaker, audience, original, recipe, true)
                        .as_deref()
                        == Some(line)
        } else {
            exact_account || Engine::completed_agreed_work(line, task)
                || recipe.vocative_work_tasks() && rec.recipient.is_none()
                    && Engine::reciprocal_report(line, task) == Some(true)
        };
        let demonstrates_offer = recipe.proposed_signals()
            && !r.observation_prompt
            && !r.helper_observation
            && !r.omits_brief_duration
            && Engine::offered_signal_response(&rec, original).is_some_and(|(stage, lines)| {
                stage == "perform" && lines.iter().any(|item| item == line)
            });
        if !demonstrates_offer
            && (!checked_reply
                || !r.observation_prompt
                    && !r.helper_observation
                    && paired_motion.is_none()
                    && !engine.confirms_paused_part(&rec, speaker, audience, original)
                    && !engine.matches_work_cue(
                        original,
                        speaker,
                        audience,
                        &rec,
                        recipe,
                        r.omits_brief_duration,
                    ))
        {
            return Err(Error::Rule);
        }
    }
    // A validated observation line explicitly reports the player’s motion
    // in second person. Free-form agreement replies still need role checks.
    if separate_roles
        && observation_motion.is_none()
        && !r.observation_prompt
        && !r.helper_observation
        && matches!(r.step.as_str(), "accept" | "perform")
        && takes_players_part(line, &rec.player_task, &rec.helper_task)
    {
        return Err(Error::Rule);
    }
    if r.step != "choose" && r.choice.is_some() {
        return Err(Error::Rule);
    }
    let mut delivered_to = None;
    match r.step.as_str() {
        "accept" if !commits(line, separate_roles) => return Err(Error::Rule),
        "counter" if !challenge(&lower) => return Err(Error::Rule),
        "decline" if !refuses(&lower) => return Err(Error::Rule),
        "carry" | "choose" => {
            let recipient = engine
                .division_recipient(rec.recipient.as_deref().ok_or(Error::Rule)?, audience)
                .ok_or(Error::Rule)?;
            let directed = (r.checked_addressee && r.step == "carry")
                .then(|| Engine::directed_delivery(original, &recipient.name)).flatten();
            if recipient.place != actor.location || directed == Some(false) {
                return Err(Error::Rule);
            }
            if let Some(id) = recipient.id.as_ref().filter(|id| !audience.contains(*id)) {
                if r.step != "carry"
                    || !recipe.spoken_delivery()
                    || !(directed == Some(true) || outward_cue(original)
                        || Engine::refers_to_delivery(original, &recipient.name)
                        || engine.gives_visit_floor(speaker, original))
                    || !public_question(line, &rec.helper_task, &recipient.name)
                    || Engine::recorded_player_motion(original, recipe).is_some()
                {
                    return Err(Error::Rule);
                }
                delivered_to = Some(id.clone());
                rec.player_task.clear();
                rec.trial_reference = None;
                rec.condition = None;
                rec.helper_task = line.to_owned();
            }
            if r.step == "carry" {
                // Direct address is the act of asking. An intention to ask
                // or a helper announcing somebody else's choice cannot qualify.
                if !line.ends_with('?')
                    || [
                        "i'll ask",
                        "i will ask",
                        "i already asked",
                        "she wants",
                        "he wants",
                    ]
                    .iter()
                    .any(|s| lower.contains(s))
                {
                    return Err(Error::Rule);
                }
            } else {
                if let Some(id) = &recipient.id {
                    if id != speaker {
                        return Err(Error::Rule);
                    }
                } else if rec.helper != actor.name {
                    return Err(Error::Rule);
                }
                // A preference clarified after a question does not confer
                // permission, even if it is voiced as an enthusiastic yes.
                let choice = if clarified_preference {
                    None
                } else {
                    stance(line, &rec.answer, separate_roles)
                };
                if r.choice.as_deref().is_some_and(|c| Some(c) != choice) {
                    return Err(Error::Rule);
                }
                rec.choice = choice.map(str::to_owned);
                rec.speaker = recipient.name;
            }
        }
        "perform"
            if !r.observation_prompt
                && (line.ends_with('?')
                    || ["i'll ", "i will ", "i might ", "would ", "if "]
                        .iter()
                        .any(|w| lower.contains(w))) =>
        {
            return Err(Error::Rule)
        }
        _ => {}
    }
    if r.step == "counter" {
        rec.condition = Some(line.into());
    } else if r.confirm_mutual_condition {
        rec.condition = None;
    }
    if r.step != "choose" {
        rec.speaker = actor.name.clone();
    }
    rec.source = source;
    rec.step = r.step.clone();
    rec.answer = full_reply.into();
    let description = format!("{}: “{}”", rec.speaker, full_reply);
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.delivered_to = delivered_to;
    turn.social_reply = true;
    if let Some(motion) = paired_motion {
        turn.input_kind = CreatorInputKind::Mixed;
        turn.record(CreatorGameplayKind::Performed, "Player followed through", &motion, source, r.source);
        turn.effects.last_mut().ok_or(Error::Rule)?.demonstration = Some(motion);
    }
    if let Some(motion) = observation_motion {
        turn.input_kind = CreatorInputKind::Mixed;
        let choice = r.observation.as_deref().unwrap_or_default();
        let title = if choice.starts_with("listen_") {
            "Surface contact"
        } else if choice.starts_with("coord_") {
            "Coordinated attempt"
        } else {
            "Visible demonstration"
        };
        turn.record(
            CreatorGameplayKind::Performed,
            title,
            &motion,
            source,
            r.source.filter(|_| choice.starts_with("coord_")),
        );
        if !choice.starts_with("coord_") {
            turn.effects.last_mut().ok_or(Error::Rule)?.demonstration = Some(motion);
        }
    }
    if let Some((trial, surface, answer)) = reference {
        if rec.step == "accept" {
            if let Some(action) = rec.player_task.strip_suffix(" against it") {
                rec.player_task = format!("{action} against the {surface}");
            }
        }
        turn.record(
            CreatorGameplayKind::Lead,
            "Possible fixed reference",
            &answer,
            source,
            Some(trial),
        );
    }
    if let Some((answer, reference)) = kept_reference {
        if let Some(action) = rec.player_task.strip_suffix(" against it") {
            rec.player_task = format!("{action} against the {}", reference.surface);
        }
        turn.record(
            CreatorGameplayKind::Lead,
            "Fixed reference carried forward",
            &answer,
            source,
            Some(reference.proposed_at),
        );
    }
    if r.paired_gesture {
        if r.source.is_some() || !matches!(r.step.as_str(), "accept" | "decline" | "counter") {
            return Err(Error::Rule);
        }
        // Recompute this from the original turn and actual audience. The
        // agreement cannot turn a proposal or a recollection into a deed.
        let cue = engine.expressive_cue(speaker, audience, original)
            .filter(|c| c.reply == CueReply::React && c.recalled.is_none() && c.stage.is_none())
            .ok_or(Error::Rule)?;
        turn.input_kind = CreatorInputKind::Mixed;
        turn.record(CreatorGameplayKind::Performed, "Expressive gesture", &format!("You {}.", cue.motion), source, None);
        turn.effects.last_mut().ok_or(Error::Rule)?.demonstration = Some(format!("you {}", cue.motion));
    }
    turn.record(kind, title, &description, source, r.source);
    turn.effects.last_mut().ok_or(Error::Rule)?.division = Some(rec.clone());
    if r.observation_prompt {
        turn.record(
            CreatorGameplayKind::Lead,
            "Comparison awaiting observation",
            line,
            source,
            r.source,
        );
    }
    turn.reply = Some(full_reply.into());
    let direction = state.direction.get_or_insert_with(Default::default);
    if r.honor_visit_terms
        && rec.step == "accept"
        && rec.recipient.is_none()
        && rec.condition.is_none()
        && shift::staying_at_current_place(engine, &actor.location, &rec.helper_task)
    {
        if let Some(partner) = direction.partners.get_mut(speaker).filter(|p| {
            p.location == actor.location
                && matches!(
                    p.role,
                    direction::Role::Visiting | direction::Role::Companion
                )
        }) {
            // Remaining behind retires the older invitation. It does not constitute
            // starting a shift, performing the work, or witnessing the visitor's journey.
            partner.role = direction::Role::Stationary;
            partner.terms = rec.helper_task.clone();
            partner.source = source;
        }
    }
    direction.source = source;
    direction.decision = format!("{title}. {description}");
    direction.next = match rec.step.as_str() {
        "accept" if rec.recipient.is_some() => format!(
            "{} agreed to {}. {} still has a choice.",
            rec.helper,
            rec.helper_task,
            rec.recipient.as_deref().unwrap_or("The recipient")
        ),
        "accept" if rec.player_task.is_empty() => format!("{} agreed to {}.",rec.helper,rec.helper_task),
        "accept" => format!(
            "{} agreed to {}. Your part: {}.",
            rec.helper, rec.helper_task, rec.player_task
        ),
        "carry" => format!(
            "{} has heard the question. Give them room to answer.",
            rec.recipient.as_deref().unwrap_or("The recipient")
        ),
        "choose" => format!("{} has answered. Decide how to respond.", rec.speaker),
        "counter" => format!("Decide whether {}'s terms work for you.", rec.helper),
        "decline" if title == "Task called off" => format!(
            "You asked {} to stand down. What would you like to do instead?",
            rec.helper
        ),
        "decline" => format!("{} declined. How would you like to proceed?", rec.helper),
        _ => "Decide what you want to do next.".into(),
    };
    Ok(turn)
}

// A speaker can restate the timing they gave. Only the tense can change.
// The condition, its participants and their order must survive intact.
impl Engine {
    pub fn preserves_wait_reason(original: &str, reply: &str) -> bool {
        fn terms(text: &str) -> Vec<String> {
            text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
                .map(str::to_lowercase).collect()
        }
        let old = terms(original);
        let new = terms(reply);
        let Some(start) = old.iter().position(|w| matches!(w.as_str(), "wait" | "waiting")) else { return false };
        let Some(end) = new.iter().position(|w| w == "waiting") else { return false };
        old.first().is_some_and(|w| w == "i")
            && !old[..start].iter().any(|w| matches!(w.as_str(), "not" | "never" | "t"))
            && new.first().is_some_and(|w| w == "i")
            && new[..end].iter().all(|w| matches!(w.as_str(), "i" | "m" | "am" | "still"))
            && old.len() > start + 1
            && new[end + 1..] == old[start + 1..]
    }
}

#[cfg(test)]
mod pair_context_tests {
    use super::addressed_work_aside;

    #[test]
    fn addressed_work_aside_requires_one_question_for_the_same_helper() {
        let helper = "Cleo Moss";
        for query in [
            "Cleo, what material is the rail?",
            "Cleo Moss, what is the rail made of?",
            "cleo, who ran the show last night?",
        ] {
            assert!(addressed_work_aside(query, helper), "{query}");
        }
        for query in [
            "Bo, what material is the rail?",
            "Cleo and Bo, what material is the rail?",
            "Cleo, what is the rail made of and turn the drawing?",
            "Cleo, what is the rail made of, go ahead?",
            "Cleo, what if we drop the job?",
            "Cleo, stop. What is the rail made of?",
            "Cleo, what is the rail made of? Who put it there?",
            "Cleo, “What is the rail made of?”",
            "Cleo, what is the rail made of? Cancel it.",
            "Cleo, will you start now?",
            "Cleo, I block the light, what is the rail made of?",
            "Cleo,\nwhat material is the rail?",
        ] {
            assert!(!addressed_work_aside(query, helper), "{query}");
        }
    }
}

#[cfg(test)]
mod named_duty_tests {
    use super::{duty_followup, DutyTopic, NamedDutyAccount, WorkDivisionView};
    use std::collections::BTreeSet;

    #[test]
    fn account_comparison_accepts_only_the_current_line_and_evidence() {
        let mut account = super::AccountComparison {
            title: "Player judgment",
            lines: ["You trust Jo.".into(), "You're going with Jo.".into()],
            sources: vec![4, 7],
        };
        let line = "You trust Jo.";
        assert!(account.accepts(line, Some(4), 10));
        assert!(!account.accepts("You trust Mira.", Some(4), 10));
        assert!(!account.accepts(line, Some(7), 10));
        assert!(!account.accepts(line, None, 10));
        for sources in [vec![4, 4], vec![4, 0], vec![4, 10], vec![4, 12]] {
            account.sources = sources;
            assert!(!account.accepts(line, Some(4), 10));
        }
        account.sources.clear();
        assert!(!account.accepts(line, Some(4), 10));
        assert!(account.accepts(line, None, 10));
    }

    fn duty(action: &str, reply: &str) -> WorkDivisionView {
        WorkDivisionView {
            relay: None, relay_intent: None, cover_line: None, shift: None,
            source: 12, origin: 2, step: "perform".into(),
            speaker: "Mira Lake".into(), helper: "Mira Lake".into(),
            helper_task: action.into(), player_task: "block the light".into(),
            answer: reply.into(), recipient: None, recipient_location: None,
            recipient_here: false, choice: None, condition: None, trial_reference: None,
        }
    }

    fn people(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    fn ask<'a>(
        text: &str,
        audience: &BTreeSet<String>,
        history: impl IntoIterator<Item = (&'a WorkDivisionView, &'a BTreeSet<String>)>,
    ) -> Option<NamedDutyAccount> {
        Some(topic(text)?.witnessed("player", audience, history.into_iter()))
    }

    fn topic(text: &str) -> Option<DutyTopic<'static>> {
        DutyTopic::parse(text, "Jo Reed", ["Mira Lake", "Jo Reed", "Kai"].into_iter())
    }

    #[test]
    fn reports_link_only_to_the_players_words() {
        let query = topic("Did you see Mira turn the drawing yourself").unwrap();
        for words in [
            "Mira told me she turned the drawing toward me",
            "I saw Mira Lake rotate the drawing toward me",
            "Jo, I heard Mira turned the drawing",
            "I heard that Mira turned the drawing",
            "Mira said that she turned the drawing",
            "Mira rotated the drawing",
        ] {
            let report = topic(words).unwrap();
            assert!(query.matches_report(&report), "{words}");
            let heard = query.reported(10, words, None, false, false);
            assert!(!heard.witnessed);
            for line in heard.alternatives.as_ref().unwrap() {
                assert!(line.contains(words));
                assert!(line.contains("You"));
                assert!(heard.accepts(Some(10), line));
                assert!(!heard.accepts(None, line));
                assert!(!heard.accepts(Some(11), line));
            }
            assert!(!heard.accepts(Some(10), &format!("Mira said, “{words}”")));
            assert!(!heard.accepts(Some(10), "I saw her turn it myself."));
            let reply = report.acknowledge();
            assert!(reply.receipt.is_none());
            for line in reply.alternatives.as_ref().unwrap() {
                assert!(reply.accepts(None, line));
                assert!(!reply.accepts(Some(10), line));
            }
        }
    }

    #[test]
    fn unrelated_objects_and_leading_questions_cannot_supply_evidence() {
        let query = topic("Were you there when Mira rotated the drawing").unwrap();
        for text in [
            "Did Mira turn the drawing", "Did you see Mira turn the drawing",
            "If Mira turned the drawing", "I didn't see Mira turn the drawing",
            "Mira never turned the drawing", "Mira almost turned the drawing",
            "I heard Mira turned the drawing and then left", "I heard Mira turned the drawing?",
            "I saw Mira turn the drawing board", "Mira turned the map", "Kai rotated the drawing",
            "I saw Mira fold the drawing", "Mira told me Kai turned the drawing",
            "Mira told me she might turn the drawing", "Mira turned the drawing unless I’m mistaken",
        ] {
            assert!(!topic(text).is_some_and(|claim| query.matches_report(&claim)), "{text}");
        }
        let audience = people(&["listener"]);
        let visible = people(&["player", "listener", "helper"]);
        let act = duty("rotate the drawing toward me", "I rotated the drawing toward you.");
        let known = query.witnessed("player", &audience, [(&act, &visible)].into_iter());
        assert!(known.witnessed);
        for line in known.alternatives.as_ref().unwrap() {
            assert!(known.accepts(Some(act.source), line));
            assert!(!known.accepts(Some(10), line));
            assert!(line.contains(&act.answer));
        }
        assert!(!known.accepts(Some(act.source), "I only heard that from you."));
    }

    #[test]
    fn an_overheard_report_names_the_recipient_and_brief_answers_keep_the_source() {
        let topic = topic("Did you see Mira turn the drawing").unwrap();
        for brief in [false, true] {
            let heard = topic.reported(17, "Mira turned the drawing.", Some("Kai"), false, brief);
            for line in heard.alternatives.as_ref().unwrap() {
                assert!(line.contains("Kai"));
                assert!(!line.contains("told me"));
                assert_eq!(line.contains("Mira turned the drawing."), !brief);
                assert!(heard.accepts(Some(17), line));
                assert!(!heard.accepts(Some(18), line));
            }
            let public = topic.reported(17, "Mira turned the drawing.", None, true, brief);
            assert!(public.alternatives.unwrap().iter().all(|line| !line.contains("didn’t see")));
        }
    }

    #[test]
    fn short_source_questions_need_a_specific_topic() {
        for ask in [
            "How do you know", "Jo, who told you that", "Who told you about it",
            "Did you actually see that or did someone tell you", "Did you see it yourself",
        ] {
            assert!(duty_followup(ask, "Jo Reed").is_some(), "{ask}");
            assert!(topic(ask).is_none());
        }
        for other in ["Who told you about the door", "How do you know about the map", "Did you see it and run"] {
            assert!(duty_followup(other, "Jo Reed").is_none(), "{other}");
        }
    }

    #[test]
    fn private_performance_and_no_performance_give_the_same_answer_and_no_link() {
        let private = people(&["player", "helper"]);
        let audience = people(&["listener"]);
        let role = duty("rotate the drawing toward me", "I rotated the drawing toward you.");
        for query in [
            "Which way did Mira turn the drawing",
            "Jo, what direction did Mira rotate the drawing",
            "Jo Reed, did you watch Mira turn the drawing",
            "Did you see Mira Lake turn the drawing",
            "Did Mira turn the drawing",
        ] {
            let unknown = ask(query, &audience, []).unwrap();
            assert_eq!(ask(query, &audience, [(&role, &private)]), Some(unknown.clone()));
            assert!(unknown.receipt.is_none());
            for line in unknown.unconfirmed.as_ref().unwrap() {
                assert!(unknown.accepts(None, line));
                assert!(!unknown.accepts(Some(role.source), line));
                assert!(!line.contains("toward"));
            }
            assert!(!unknown.accepts(None, "I don’t know, but she turned it toward you."));
            assert!(!unknown.accepts(Some(role.source), "Mira Lake said, “I rotated the drawing toward you.”"));
        }
    }

    #[test]
    fn a_shared_performance_survives_a_later_private_change_and_needs_the_exact_quote() {
        let visible = people(&["player", "helper", "listener"]);
        let private = people(&["player", "helper"]);
        let audience = people(&["listener"]);
        let role = duty("rotate the small paper drawing to the left", "I rotated the small paper drawing to the left.");
        let mut later = duty("turn the small paper drawing right", "I turned the small paper drawing right.");
        later.source = 27;
        let query = "Which way did Mira turn the small paper drawing";
        let known = ask(query, &audience, [(&later, &private), (&role, &visible)]).unwrap();
        assert_eq!(known.receipt, Some((role.source, role.answer.clone())));
        assert!(known.unconfirmed.is_none());
        let quote = format!("I heard Mira Lake say, “{}”", role.answer);
        assert!(known.accepts(Some(role.source), &quote));
        assert!(!known.accepts(Some(later.source), &quote));
        assert!(!known.accepts(Some(role.source), &format!("Mira Lake said, “{}”", later.answer)));
        let group = people(&["listener", "guest"]);
        let missing = ask(query, &group, [(&role, &visible)]).unwrap();
        assert_eq!(missing, ask(query, &group, []).unwrap());
        assert_eq!(missing.unconfirmed.as_ref().unwrap()[0], "I can’t answer that here.");
        assert!(!missing.accepts(Some(role.source), &quote));
    }

    #[test]
    fn a_newer_shared_direction_beats_an_older_one_even_with_a_named_destination() {
        let visible = people(&["player", "helper", "listener"]);
        let audience = people(&["listener"]);
        let first = duty("turn the map to the left", "I turned the map to the left.");
        let mut next = duty("rotate the map toward the door", "I rotated the map toward the door.");
        next.source = 20;
        for query in [
            "Which way did Mira turn the map",
            "Did Mira turn the map left",
            "Did Mira turn the map, Jo",
            "Did Mira actually turn the map toward me",
        ] {
            let got = ask(query, &audience, [(&next, &visible), (&first, &visible)]).unwrap();
            assert_eq!(got.receipt, Some((20, next.answer.clone())), "{query}");
            for line in got.alternatives.unwrap() {
                assert!(!line.starts_with("I saw it"));
                assert!(line.contains(&next.answer));
            }
        }
        next.helper_task = "turn the map".into();
        let got = ask("Which way did Mira turn the map", &audience, [(&next, &visible), (&first, &visible)]).unwrap();
        assert!(got.receipt.is_none());
        let lamp = duty("hold the lamp steady", "I held the lamp steady.");
        let got = ask("Did you see Mira hold the lamp", &audience, [(&lamp, &visible)]).unwrap();
        assert_eq!(got.receipt, Some((lamp.source, lamp.answer)));
    }

    #[test]
    fn duty_questions_require_the_right_helper_action_object_and_completion() {
        let visible = people(&["player", "listener", "helper"]);
        let audience = people(&["listener"]);
        let query = "Did Mira turn the card";
        for action in ["turn the card holder", "turn the card over", "turn the card and wave",
            "turn the card toward me then leave", "fold the card"] {
            let role = duty(action, "I finished.");
            assert!(ask(query, &audience, [(&role, &visible)]).unwrap().receipt.is_none(), "{action}");
        }
        let mut role = duty("fold the old card", "I folded the old card.");
        let check = "Did you see Mira fold the old card";
        assert!(ask(check, &audience, [(&role, &visible)]).unwrap().receipt.is_some());
        role.step = "accept".into();
        assert!(ask(check, &audience, [(&role, &visible)]).unwrap().receipt.is_none());
        role.step = "perform".into();
        role.speaker = "Kai".into();
        assert!(ask(check, &audience, [(&role, &visible)]).unwrap().receipt.is_none());
        for invalid in ["Did Mira turn the card and leave", "Did Mira read the card",
            "Did Mira turn it", "Who did Mira ask to turn the card",
            "Jo, did Kai ask Mira to turn the card", "Kai, did Mira turn the card",
            "Did Jo turn the card", "Did you turn the card", "Did Mira turn the card over",
            "Did Mira turn the card, then leave", "What direction did Mira inspect the card"] {
            assert!(ask(invalid, &audience, []).is_none(), "{invalid}");
        }
        assert!(DutyTopic::parse(query, "Jo Reed", ["Mira Lake", "Mira Dale"].into_iter()).is_none());
    }
}
