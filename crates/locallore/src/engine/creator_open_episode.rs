//! Player-directed scene beats. The model proposes a line; only the request
//! can designate a place, a speaker and the people who were actually there.
use super::*;

#[path = "creator_audience_play.rs"]
mod participation;
#[path = "creator_keeping.rs"]
pub(in crate::engine) mod keeping;
#[path = "creator_expressive_cue.rs"]
pub(in crate::engine) mod expression;

const PREFIX: &str = "Open scene: ";

impl Engine {
    /// A first-person admission of uncertainty can contain an entire
    /// third-person question. Only the embedded clause may repeat it.
    /// Keep role reversals, quoted instructions and extra claims out.
    pub fn qualified_identity_reply(original: &str, line: &str) -> bool {
        let Some(question) = original.trim().strip_suffix('?') else { return false; };
        let Some(reply) = line.strip_suffix('.') else { return false; };
        let question = question.to_lowercase().replace('’', "'");
        let reply = reply.to_lowercase().replace('’', "'");
        let Some(prefix) = reply.strip_suffix(&question).and_then(|s| s.strip_suffix(' ')) else {
            return false;
        };
        let mut terms = question.split_whitespace();
        let activity = match terms.next() {
            Some("who") if matches!(terms.next(), Some("is" | "are")) => terms.next(),
            Some("who's") => terms.next(),
            _ => None,
        };
        activity.is_some_and(|v| v.ends_with("ing"))
            && terms.next().is_some()
            && question.chars().all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '\''))
            && !question.split_whitespace().any(|w| matches!(w, "i" | "you" | "my" | "your" | "me" | "we" | "our"))
            && matches!(prefix.split_whitespace().next(), Some("i" | "i'm"))
            && prefix.split_whitespace().count() <= 6
            && prefix.chars().all(|c| c.is_alphabetic() || matches!(c, ' ' | '\''))
            && (prefix.ends_with(" unsure") || prefix.ends_with(" uncertain")
                || prefix.split_whitespace().any(|w| w == "not" || w.ends_with("n't"))
                    && matches!(prefix.split_whitespace().last(), Some("sure" | "know" | "tell" | "confirm" | "certain")))
    }
}
pub(in crate::engine) fn is_wire(text: &str) -> bool {
    text.starts_with("Open scene: {")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Respond,
    Observe,
    Wait,
    Delegate,
    Withdraw,
    Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Undertaking {
    Accept,
    Decline,
    Continue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Responsibility {
    pub offer: String,
    pub answer: String,
    pub audience: BTreeSet<String>,
    pub source: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continued_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_job: Option<Box<Responsibility>>,
}

/// A personal account is evidence of what the speaker chose to say. Its
/// interpretation does not grant custody, settle another person's decision,
/// or establish the physical cause of an observation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalWords {
    #[serde(default)]
    answering: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposed {
    keeping: Option<String>,
    #[serde(rename = "holding_source")]
    _holding_source: Option<u64>,
    #[serde(rename = "holding_position")]
    _holding_position: Option<String>,
    act: Act,
    expressive_cue: Option<String>,
    #[serde(default, rename = "rehearsal")]
    _rehearsal: bool,
    #[serde(default, rename = "interrupted")]
    _interrupted: bool,
    #[serde(default)]
    duet: bool,
    audience_play: Option<String>,
    performed_clause: Option<String>,
    division: Option<work_division::Reading>,
    personal_words: Option<PersonalWords>,
    #[serde(default)]
    own_suggestion: Option<u64>,
    player_declaration: Option<u64>,
    report_source: Option<u64>,
    relayed_source: Option<u64>,
    original: String,
    #[serde(default)]
    shown_pose: Option<String>,
    surface_contact: Option<String>,
    contact_count: Option<u8>,
    contact_report: Option<u64>,
    touch_source: Option<u64>,
    movement_source: Option<u64>,
    imitation_source: Option<u64>,
    observation_comparison: Option<ObservationComparison>,
    observation_account: Option<ObservationComparison>,
    practical_account: Option<PracticalAccount>,
    undertaking: Option<Undertaking>,
    #[serde(default)]
    followup_to: Option<u64>,
    priority_to: Option<u64>,
    undertaking_basis: Option<String>,
    line: String,
    #[serde(default)]
    basis: String,
    detail: Option<String>,
    purpose: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObservationComparison {
    source: u64,
    next: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PracticalAccount {
    source: Option<u64>,
    emphasize_limit: bool,
    #[serde(default)]
    coordinated: bool,
    #[serde(default)]
    recent_duty: bool,
    #[serde(default)]
    completed_duty: bool,
    #[serde(default)]
    listening_duty: bool,
    #[serde(default)]
    comparison_report: bool,
    #[serde(default)]
    handoff_question: bool,
    #[serde(default)]
    strict_handoff: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SceneBeat {
    pub source: u64,
    pub act: Act,
    pub speaker: String,
    pub audience: BTreeSet<String>,
    pub location: String,
    pub line: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

impl Responsibility {
    // A newly accepted first step never erases the speaker's original job.
    fn active_mut(&mut self) -> Option<&mut Self> {
        if self
            .first_job
            .as_ref()
            .is_some_and(|job| job.continued_at.is_none())
        {
            self.first_job.as_deref_mut()
        } else {
            Some(self)
        }
    }

    pub(crate) fn active(&self) -> &Self {
        self.first_job
            .as_deref()
            .filter(|job| job.continued_at.is_none())
            .unwrap_or(self)
    }
}

impl Engine {
    /// Resolve a short answer only against a real, just-heard choice
    /// between an existing responsibility and a new first step.
    pub fn job_priority_answer(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        reply: &str,
    ) -> Option<(u64, String, bool)> {
        let state = self.state().creator.as_ref()?;
        let job = state.responsibilities.get(speaker)?;
        let question = state.open_scenes.last()?;
        if job.continued_at.is_some()
            || job.first_job.is_some()
            || !audience.is_subset(&job.audience)
            || !audience.contains(speaker)
            || question.speaker != speaker
            || question.act != Act::Respond
            || !question.line.ends_with('?')
            || !audience.is_subset(&question.audience)
            || self.state().actors.get(speaker)?.location != question.location
            || reply.contains(['?', '"', '“', '”', ';'])
        {
            return None;
        }
        let mut receipts = self.receipts().iter().rev();
        let last = receipts.next()?;
        if !last
            .events()
            .iter()
            .any(|e| e.sequence() == question.source && audience.is_subset(e.witnesses()))
            || !receipts
                .next()?
                .events()
                .iter()
                .any(|e| e.sequence() == job.source && audience.is_subset(e.witnesses()))
        {
            return None;
        }
        let prior = match &last.request().intent {
            Intent::Dialogue {
                interpretation: Some(i),
                ..
            }
            | Intent::GroupDialogue {
                interpretation: Some(i),
                ..
            } if i.label == "Discuss the change" => i.original.to_lowercase(),
            _ => return None,
        };
        let (_, task) = prior.split_once(" while you ")?;
        let new = task.trim().trim_end_matches('.');
        let old = job.answer.trim().trim_end_matches('.');
        let old = old
            .strip_prefix("I will ")
            .or_else(|| old.strip_prefix("I’ll "))
            .or_else(|| old.strip_prefix("I'll "))?;
        let before: Vec<_> = words(old).collect();
        let after: Vec<_> = words(new).collect();
        // A restatement of both steps can cross a line break. Treat
        // the first as a selection only when the second points back to
        // the original task, without granting any additional action.
        let full: Vec<_> = words(reply).collect();
        let mut clauses = full.split(|w| w == "then");
        let answer = clauses.next()?;
        let later = clauses.next();
        let conflict = |w: &str| matches!(w,
            "not" | "never" | "if" | "unless" | "maybe" | "but" | "or" | "don" | "won"
                | "t" | "and" | "neither" | "both"
        );
        if before.first()? != after.first()?
            || answer.is_empty()
            || answer.len() > 9
            || clauses.next().is_some()
            || full.iter().any(|w| conflict(w))
            || later.is_none() && reply.trim_end_matches(['.', '!', ' ']).contains(['.', '!'])
        {
            return None;
        }
        let mentions = |part: &[String], a: &[String], b: &[String]| {
            a.iter().any(|w| {
                w.len() > 3
                    && !b.contains(w)
                    && part.contains(w)
                    && words(&question.line).any(|t| &t == w)
            })
        };
        if let Some(later) = later {
            if later.len() > 10 || !mentions(answer, &after, &before)
                || !mentions(later, &before, &after) || mentions(later, &after, &before)
                || !later.iter().any(|w| w == &before[0] || w == "same" || w == "next")
            {
                return None;
            }
        }
        let changed = match (mentions(answer, &after, &before), mentions(answer, &before, &after)) {
            // Naming someone in a new thought is not permission to
            // change the order. Only attach a short selection here.
            (true, false)
                if answer[0] != "no"
                    && answer.iter().all(|w| {
                        after.contains(w)
                            || matches!(w.as_str(), "first" | "yes" | "please" | "instead")
                            || words(&question.line).any(|term| &term == w)
                    }) =>
            {
                true
            }
            (false, true) => false,
            (false, false) if answer.len() == 1 => {
                // A polar answer follows the order the character spoke, not
                // the order of the jobs in storage. Do not infer a switch
                // from a negative or disjunctive question.
                let spoken: Vec<_> = words(&question.line).collect();
                let mut clauses = spoken.split(|w| w == "before");
                let first = clauses.next()?;
                let last = clauses.next()?;
                if clauses.next().is_some() || spoken.iter().any(|w| {
                    matches!(w.as_str(), "or" | "not" | "never" | "t" | "instead" | "unless")
                }) {
                    return None;
                }
                let points_to = |part: &[String], target: &[String], other: &[String]| {
                    part.iter().any(|w| w.len() > 3 && target.contains(w) && !other.contains(w))
                };
                let new_first = points_to(first, &after, &before);
                let old_first = points_to(first, &before, &after);
                if new_first == old_first
                    || old_first != points_to(last, &after, &before)
                    || new_first != points_to(last, &before, &after)
                {
                    return None;
                }
                match answer[0].as_str() {
                    "yes" => new_first,
                    "no" if new_first => false,
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some((
            question.source,
            (if changed { new } else { old }).to_owned(),
            changed,
        ))
    }
}

impl CreatorState {
    /// A witness to an offer does not necessarily witness its continuation.
    /// Resolve both audiences and the actual beat before attributing words.
    pub(crate) fn work_evidence(
        &self, speaker: &str, audience: &BTreeSet<String>, draft: &str,
    ) -> Option<(u64, String, bool)> {
        let duty = self.responsibilities.get(speaker)?;
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['.', ';', '!', '?', '"', '“']) {return None;}
        let q = words(question).collect::<Vec<_>>();
        if !q.iter().any(|w| matches!(w.as_str(), "did" | "was" | "were" | "have" | "has" | "won" | "happened"))
            || !q.iter().any(|w| matches!(w.as_str(), "what" | "which" | "how" | "who"))
            || q.iter().any(|w| matches!(w.as_str(), "i" | "we" | "if" | "would" | "could"))
        {return None;}
        let identify = |duty: &Responsibility| {
            let id = duty.continued_at.unwrap_or(duty.source);
            if !audience.is_subset(&duty.audience) || !audience.contains(speaker) {return None;}
            let beat = self.open_scenes.iter().find(|b| b.source == id && b.speaker == speaker
                && audience.is_subset(&b.audience))?;
            let matches = q.iter().filter(|&w| w.len()>2 && !matches!(w.as_str(),
                "the"|"you"|"was"|"did"|"how"|"who"|"has"|"and"|"for"|"ask"|"what"|"which"|"with"|"were"|"have"|"your"|"them"|"they"|"that"|"this"|"about"|"there")
                && words(&beat.line).any(|part| part.trim_end_matches('s') == w.trim_end_matches('s'))).count();
            let own_job = q.iter().any(|s| s=="you") && q.iter().any(|s| matches!(s.as_str(),"job"|"task"|"responsibility"));
            (matches > 0 || own_job).then_some((matches, id, &beat.line, duty.continued_at.is_some()))
        };
        // Two jobs can refer to the same object. Prefer the closest
        // subject match, then the newest evidence the audience shares.
        std::iter::once(duty)
            .chain(duty.first_job.as_deref())
            .filter_map(identify)
            .max_by_key(|(score, source, _, _)| (*score, *source))
            .map(|(_, id, line, started)| (id, line.clone(), started))
    }

    pub fn open_threads_for(&self, speaker: &str, audience: &BTreeSet<String>) -> Vec<String> {
        let mut entries: Vec<_> = self
            .open_scenes
            .iter()
            .rev()
            .filter(|b| b.audience.contains(speaker) && audience.is_subset(&b.audience))
            .take(5)
            .map(|b| {
                let mut text = Vec::new();
                if let Some(detail) = &b.detail {
                    text.push(format!("Introduced in the scene: {detail}"));
                }
                if let Some(purpose) = &b.purpose {
                    text.push(format!("Player's chosen purpose: {purpose}"));
                }
                text.push(b.line.clone());
                text.join(" · ")
            })
            .collect();
        if let Some(duty) = self
            .responsibilities
            .get(speaker)
            .map(Responsibility::active)
            .filter(|r| audience.is_subset(&r.audience))
        {
            let status = if duty.continued_at.is_some() {
                "You continued your responsibility"
            } else {
                "Your accepted responsibility"
            };
            entries.insert(
                0,
                format!("{status}: {}. You said “{}”", duty.offer, duty.answer),
            );
        }
        entries
    }
}

impl Engine {
    /// Accept a separate operational question after a deed only when the
    /// first clause stands alone. The engine will check that entire clause
    /// against the authored action, including speaker, permissions and cost.
    pub fn deed_and_question(draft: &str) -> Option<(&str, &str)> {
        let draft = draft.trim();
        let lower = draft.to_ascii_lowercase();
        if !lower.starts_with("i ") {
            return None;
        }
        let (at, separator) = [
            ".",
            "!",
            ";",
            "\n",
            ", then ",
            " and then ",
            " and i ask ",
            " and ask ",
        ]
        .into_iter()
        .filter_map(|separator| lower.find(separator).map(|at| (at, separator)))
        .min_by_key(|(at, _)| *at)?;
        let (deed, rest) = draft.split_at(at);
        let mut question = rest[separator.len()..].trim();
        for prefix in ["then i ask ", "i ask ", "ask "] {
            if question
                .get(..prefix.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
            {
                question = question[prefix.len()..].trim();
                break;
            }
        }
        let first = question.split_whitespace().next()?.to_ascii_lowercase();
        if !matches!(
            first.as_str(),
            "who" | "what" | "when" | "where" | "why" | "how" | "which" | "whose"
        ) || question
            .trim_end_matches(['.', '?', '!'])
            .contains(['.', '?', '!', ';', '\n'])
            || deed.contains(['?', '“', '”', '"'])
        {
            return None;
        }
        Some((deed.trim(), question))
    }

    /// Match a performed event noun to the authored verb and the same object.
    /// Restrict "take" to measurements: taking a drawing from its owner is
    /// not the act of drawing that owner.
    pub fn nominal_task_performed(source: &str, task: &str) -> bool {
        if source.trim_end().ends_with('?') || source.contains(['"', '“', '”', ';', '\n']) {
            return false;
        }
        let input: Vec<_> = words(source).collect();
        let pattern: Vec<_> = words(task).collect();
        let [actor, light, rest @ ..] = input.as_slice() else {
            return false;
        };
        let [verb, object @ ..] = pattern.as_slice() else {
            return false;
        };
        if actor != "i"
            || !matches!(
                light.as_str(),
                "perform" | "complete" | "carry" | "take" | "make" | "do"
            )
        {
            return false;
        }
        let nouns: &[&str] = match verb.as_str() {
            "measure" => &["measure", "measurement"],
            "read" => &["reading"],
            "inspect" => &["inspection"],
            "observe" => &["observation"],
            "assess" => &["assessment"],
            "weigh" => &["weighing"],
            "compare" => &["comparison"],
            "count" => &["count"],
            "test" => &["test"],
            "scan" => &["scan"],
            "sample" => &["sample"],
            _ if light == "take" => return false,
            _ => &[],
        };
        let gerund = format!("{}ing", verb.trim_end_matches('e'));
        let significant = |w: &&String| !matches!(w.as_str(), "the" | "a" | "an");
        let object: Vec<_> = object.iter().filter(significant).collect();
        let rest = if light == "carry" {
            match rest.split_first() {
                Some((out, rest)) if out == "out" => rest,
                _ => return false,
            }
        } else {
            rest
        };
        let rest: Vec<_> = rest.iter().filter(significant).collect();
        if object.is_empty() || rest.len() <= object.len() {
            return false;
        }
        let noun = |w: &String| nouns.contains(&w.as_str()) || *w == gerund;
        // "take a reading from the gauge" or "take a gauge reading". Require
        // the entire complement, so a different object or a condition fails.
        if let Some((event, rest)) = rest.split_first() {
            if noun(event)
                && matches!(rest, [prep, tail @ ..]
                if matches!(prep.as_str(), "of" | "on" | "from" | "at") && tail == object)
            {
                return true;
            }
        }
        rest.split_last()
            .is_some_and(|(event, rest)| noun(event) && rest == object)
    }

    /// Describe only the observed part of trying a speaker's suggestion.
    /// No agreement, object state, or success follows from a demonstration.
    pub fn suggested_movement(original: &str, suggestion: &str) -> Option<String> {
        let motion = Self::demonstrated_part(original)?;
        let subject = motion.split(" and ").next()?.to_lowercase();
        let shared = suggestion.to_lowercase();
        let matches_subject = shared.split(|c: char| !c.is_alphabetic())
            .any(|term| term.len() > 3 && subject.split_whitespace().skip(1).any(|w| w == term)
                && !matches!(term, "with" | "from" | "around" | "that" | "into" | "over" | "this" | "under"));
        matches_subject.then(|| Self::as_observed(motion))
    }

    // In a side-by-side display the second object can share the
    // first verb. Require parallel spatial complements, never a
    // second action or an outcome. Only an explicit wire can opt in.
    pub fn paired_display(original: &str) -> Option<String> {
        let (setup, question) = original.trim().split_once('.')?;
        let (first, second) = setup.split_once(" and ")?;
        let direction = |s: &str| matches!(s,
            "towards" | "toward" | "away" | "under" | "over" | "above" | "below" |
            "beside" | "against" | "near" | "behind" | "left" | "right" | "up" | "down");
        let left = first.split_whitespace().collect::<Vec<_>>();
        let right = second.split_whitespace().collect::<Vec<_>>();
        let complement = |terms: &[&str]| match terms {
            [d] | [d, _] | [d, "the" | "a" | "from" | "to", _]
            | [d, "from" | "to", "the" | "a", _] => direction(d),
            _ => false,
        };
        if !matches!(&left[..], [_, _, "one", _, tail @ ..] if complement(tail))
            || !matches!(&right[..], ["the", "other", tail @ ..] if complement(tail))
        {
            return None;
        }
        // Reuse the same present-tense and uncertainty checks for each
        // half. Preserve the actual coordination in the observed account.
        Self::demonstrated_part(&format!("{first}.{question}"))?;
        Self::demonstrated_part(&format!("I {} {second}.{question}", left[1]))?;
        Some(Self::as_observed(setup.strip_prefix("I ")?))
    }

    fn as_observed(motion: &str) -> String {
        let description = motion.split_whitespace().map(|word|
            if word.eq_ignore_ascii_case("my") { "your" } else { word }
        ).collect::<Vec<_>>().join(" ");
        format!("you {description}")
    }

    fn demonstrated_part(original: &str) -> Option<&str> {
        let (action, question) = original.trim().split_once('.')?;
        let question = question.trim();
        let motion = action.strip_prefix("I ").or_else(|| action.strip_prefix("i "))?;
        if !question.ends_with('?') || question[..question.len()-1].contains(['.', '?', '!', ';', '\n'])
            || !motion.chars().all(|c| c.is_alphabetic() || matches!(c, ' ' | '-'))
        {
            return None;
        }
        let lower = motion.to_lowercase();
        let parts: Vec<_> = lower.split_whitespace().collect();
        let [verb, rest @ ..] = parts.as_slice() else { return None };
        if !matches!(*verb, "cup" | "spread" | "curl" | "shape" | "frame" | "fold" |
            "loop" | "bend" | "turn" | "tilt" | "angle" | "guide" | "trace" | "point" | "mime" | "wave")
            || !(2..=20).contains(&rest.len())
            || rest.iter().any(|w| matches!(*w, "if" | "unless" | "not" | "when" | "once" |
                "through" | "then" | "until" | "before" | "after" | "while" | "will" | "secretly" |
                "hidden" | "locked" | "pretend" | "imagine" | "their" | "his" | "her" | "your"))
        {
            return None;
        }
        let words = rest.split(|w| *w == "and").next()?;
        // A gap or opening describes the shape, not a second action.
        let tail = &rest[words.len()..];
        if !tail.is_empty() && !matches!(tail, ["and", "leave", "a", "gap", ..]
            | ["and", "leave", "an", "opening", ..]) {
            return None;
        }
        Some(motion)
    }

    pub(crate) fn shared_personal_words(
        &self,
        audience: &BTreeSet<String>,
    ) -> Option<(u64, String, String)> {
        self.select_shared_words(audience, None)
    }

    pub(crate) fn select_shared_words(
        &self,
        audience: &BTreeSet<String>,
        other_than: Option<&str>,
    ) -> Option<(u64, String, String)> {
        self.receipts().iter().rev().find_map(|receipt| {
            let (_, actor, _) = receipt.request().intent.addressed_dialogue()?;
            if other_than.is_some_and(|speaker| speaker == actor) {
                return None;
            }
            let shared = |event: &AcceptedEvent| {
                audience.is_subset(event.witnesses())
                    && event.witnesses().contains(&self.seed().player)
            };
            let source = receipt
                .events()
                .iter()
                .filter(|event| shared(event))
                .find_map(|event| {
                    let Effect::CreatorDialogue(fx) = event.outcome() else {
                        return None;
                    };
                    fx.gameplay
                        .iter()
                        .find(|g| {
                            matches!(
                                g.title.as_str(),
                                "In their own words" | "Answered a witnessed choice"
                            )
                        })
                        .map(|g| g.source)
                })?;
            let line = receipt
                .events()
                .iter()
                .filter(|event| shared(event))
                .find_map(|event| match event.outcome() {
                    Effect::Said(claim) if &claim.speaker == actor && claim.source >= source => {
                        Some(claim.text.clone())
                    }
                    _ => None,
                })?;
            Some((source, self.state.actors.get(actor)?.name.clone(), line))
        })
    }

    /// Hearing the player pass on a preference does not make the recipient a
    /// witness to the first conversation. Only the clause the player disclosed
    /// is carried into the recipient's dialogue or later recall.
    pub(crate) fn reported_preference(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String, bool)> {
        let lower = draft.to_lowercase();
        let recall = [
            "how do you know",
            "who told you",
            "did you hear",
            "were you there",
            "hear it yourself",
            "did you learn",
            "who did you hear",
            "where did you hear",
            "where did that come from",
        ]
        .iter()
        .any(|q| lower.contains(q));
        let receiver = &self.state.actors.get(speaker)?.name;
        for receipt in self.receipts().iter().rev() {
            let Some((_, actor, _)) = receipt.request().intent.addressed_dialogue() else {
                continue;
            };
            for ev in receipt.events() {
                let Effect::CreatorDialogue(fx) = ev.outcome() else {
                    continue;
                };
                if !ev.witnesses().contains(&self.seed.player) {
                    continue;
                }
                if ev.witnesses().contains(speaker) && audience.is_subset(ev.witnesses())
                {
                    if let Some(report) = fx
                        .gameplay
                        .iter()
                        .find(|g| g.title == "Heard the player's account"
                            && (recall || (g.agreement.is_none() && Self::asks_about_motion(draft, &g.detail))))
                    {
                        return Some((report.source, report.detail.clone(), true));
                    }
                }
                let Some(choice) = fx.gameplay.iter().find(|g| g.title == "In their own words")
                else {
                    continue;
                };
                if ev.witnesses().contains(speaker) || actor == speaker {
                    continue;
                }
                let who = &self.state.actors.get(actor)?.name;
                let first = who.split_whitespace().next()?;
                for sentence in draft.split_inclusive(['.', '!', '?', ';', '\n']) {
                    let clause = sentence.trim().trim_end_matches(['.', '!', ';']);
                    let clause = if clause.ends_with('?') {
                        let Some((statement, _)) = crate::play::report_and_question(clause) else {
                            continue;
                        };
                        statement
                    } else {
                        clause
                    };
                    let clause = clause
                        .split_once(',')
                        .filter(|(target, _)| {
                            receiver
                                .split_whitespace()
                                .next()
                                .is_some_and(|first| target.trim().eq_ignore_ascii_case(first))
                                || target.trim().eq_ignore_ascii_case(receiver)
                        })
                        .map_or(clause, |(_, claim)| claim.trim());
                    let Some((subject, rest)) = clause.split_once(' ') else {
                        continue;
                    };
                    let rest = if clause
                        .to_lowercase()
                        .starts_with(&format!("{} ", who.to_lowercase()))
                    {
                        clause.get(who.len() + 1..)?
                    } else if subject.eq_ignore_ascii_case(first) {
                        rest
                    } else {
                        continue;
                    };
                    let predicate = rest.split_whitespace().next().unwrap_or("").to_lowercase();
                    if clause.len() <= 155
                        && [
                            "wants",
                            "wanted",
                            "prefers",
                            "preferred",
                            "chose",
                            "picked",
                            "said",
                            "asked",
                            "told",
                            "would",
                        ]
                        .contains(&predicate.as_str())
                    {
                        return Some((choice.source, clause.to_owned(), false));
                    }
                }
            }
        }
        None
    }

    /// "The pendulum" can refer to the brass pendulum when the title has
    /// only one object with that noun. Reject ambiguous object descriptions.
    pub(in crate::engine) fn refers_to_trial_object(&self, input: &[String], name: &str) -> bool {
        let Some(noun) = words(name).last().filter(|noun| noun.len() >= 3) else {
            return false;
        };
        if !input
            .windows(2)
            .any(|pair| pair[0] == "the" && pair[1] == noun)
        {
            return false;
        }
        self.seed
            .initial_world
            .as_ref()
            .and_then(|world| world.creator_rules.as_ref())
            .is_some_and(|rules| {
                let mut names = rules
                    .practical_objects
                    .iter()
                    .map(|object| object.name.as_str())
                    .chain(
                        rules
                            .field_equipment
                            .iter()
                            .map(|instrument| instrument.name.as_str()),
                    );
                names.clone().any(|other| other == name)
                    && names
                        .all(|other| other == name || words(other).last().as_ref() != Some(&noun))
            })
    }

    /// Resolve a player-disclosed report against a performed trial the
    /// player actually witnessed. Only the player's uttered claim is passed
    /// on: the recipient never gains witness access to the source event.
    fn trial_report(
        &self,
        speaker: &str,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<(u64, String, bool)> {
        let receiver = &self.state.actors.get(speaker)?.name;
        let player = &self.seed.player;
        let clauses: Vec<_> = draft
            .split_inclusive(['.', '!', '?', ';', '\n'])
            .map(str::trim)
            .filter_map(|text| {
                if text.ends_with('?') {
                    crate::play::report_and_question(text).map(|(claim, _)| claim)
                } else {
                    Some(text.trim_end_matches(['.', '!', ';']))
                }
            })
            .collect();
        for receipt in self.receipts().iter().rev() {
            let Some((_, actor, _)) = receipt.request().intent.addressed_dialogue() else {
                continue;
            };
            if actor == speaker || actor == player {
                continue;
            }
            let Some(origin) = self.state.actors.get(actor) else {
                continue;
            };
            let Some(first_name) = origin.name.split_whitespace().next() else {
                continue;
            };
            for event in receipt.events() {
                if !event.witnesses().contains(player)
                    || !event.witnesses().contains(actor)
                    || event.witnesses().contains(speaker)
                {
                    continue;
                }
                let Effect::CreatorDialogue(fx) = event.outcome() else {
                    continue;
                };
                for effect in &fx.gameplay {
                    let Some(work) = effect.practical.as_ref() else {
                        continue;
                    };
                    if effect.kind != CreatorGameplayKind::Performed {
                        continue;
                    }
                    let tool = work.tool.to_lowercase();
                    for clause in &clauses {
                        let claim = clause
                            .split_once(',')
                            .filter(|(name, _)| {
                                receiver.eq_ignore_ascii_case(name.trim())
                                    || receiver.split_whitespace().next().is_some_and(|name_part| {
                                        name_part.eq_ignore_ascii_case(name.trim())
                                    })
                            })
                            .map_or(*clause, |(_, content)| content.trim());
                        let lower = claim.to_lowercase();
                        let author = [&origin.name[..], first_name].into_iter().find_map(|name| {
                            lower.strip_prefix(&format!("{} ", name.to_lowercase()))
                        });
                        let trial_object = lower.contains(&tool)
                            || recipe.accepts_trial_object_alias()
                                && self.refers_to_trial_object(
                                    &words(claim).collect::<Vec<_>>(),
                                    &work.tool,
                                );
                        if claim.len() <= 155
                            && trial_object
                            && author.is_some_and(|rest| {
                                ["said ", "told me ", "reported ", "explained "]
                                    .iter()
                                    .any(|predicate| rest.starts_with(predicate))
                            })
                        {
                            return Some((effect.source, claim.to_owned(), false));
                        }
                    }
                }
            }
        }
        None
    }

    pub(in crate::engine) fn literal_trial_report(
        &self,
        speaker: &str,
        draft: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> Option<GameplayTurn> {
        if !recipe.accepts_literal_trial_report() {
            return None;
        }
        let (basis, claim, _) = self.trial_report(speaker, draft, recipe)?;
        let mut turn = GameplayTurn::recall(draft, recipe);
        turn.social_reply = true;
        let follow_up = if draft.trim_end().ends_with('?') {
            " We still need to decide what to do about your question."
        } else {
            ""
        };
        turn.reply = Some(format!("You told me, “{claim}.”{follow_up}"));
        turn.record(
            CreatorGameplayKind::Shared,
            "Heard the player's account",
            &claim,
            source,
            Some(basis),
        );
        Some(turn)
    }

    pub(crate) fn current_trial_report(
        &self,
        speaker: &str,
        draft: &str,
    ) -> Option<(u64, String, bool)> {
        let recipe = CreatorRecipe::for_seed(self.seed());
        if !recipe.reported_trial_accounts() {
            return None;
        }
        self.trial_report(speaker, draft, recipe)
    }

    /// Resolve a short scope change against the most recent offer from this
    /// conversation. The source is an actual heard exchange, including for
    /// saves which predate explicit references to offers.
    pub fn current_role_offer(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<(u64, String, String)> {
        let state = self.state.creator.as_ref()?;
        let here = &self.state.actors.get(speaker)?.location;
        let beat = state.open_scenes.iter().rev().find(|beat| {
            beat.speaker == speaker
                && beat.location == *here
                && beat.act == Act::Delegate
                && audience.is_subset(&beat.audience)
        })?;
        if self.revision().saturating_sub(beat.source) > 28
            || state
                .responsibilities
                .get(speaker)
                .is_some_and(|d| d.source >= beat.source)
            || state
                .open_scenes
                .iter()
                .any(|b| b.source > beat.source && matches!(b.act, Act::Finish | Act::Withdraw))
        {
            return None;
        }
        let mut source = beat.source;
        for _ in 0..8 {
            let receipt = self.receipts().iter().rev().find(|r| {
                r.events()
                    .iter()
                    .any(|e| e.sequence() == source && audience.is_subset(e.witnesses()))
            })?;
            let text = match &receipt.request().intent {
                Intent::Dialogue { text, .. } | Intent::GroupDialogue { text, .. } => text,
                _ => return None,
            };
            let proposal = parse(text).ok()?;
            if proposal.act != Act::Delegate {
                return None;
            }
            match proposal.followup_to {
                Some(previous) if previous < source => source = previous,
                Some(_) => return None,
                None => return Some((beat.source, proposal.original, beat.line.clone())),
            }
        }
        None
    }
}

fn parse(text: &str) -> Result<Proposed, Error> {
    serde_json::from_str(text.strip_prefix(PREFIX).ok_or(Error::Rule)?).map_err(|_| Error::Rule)
}

pub(super) fn has_recorded_motion(wire: &str) -> bool {
    parse(wire).is_ok_and(|proposal| {
        proposal.expressive_cue.is_some()
            || proposal.observation_comparison.is_some()
            || proposal
                .division
                .is_some_and(|division| division.records_player_motion())
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactWitness {
    pub source: u64,
    pub target: String,
    pub verb: String,
    pub body: String,
    pub count: String,
    pub recipient: bool,
}

const OWN_SUGGESTION: &str = "Own suggestion recalled";

impl Engine {
    pub(crate) fn is_player_scene_claim(intent: &Intent) -> bool {
        intent.addressed_dialogue().is_some_and(|(wire, _, _)| {
            parse(wire).is_ok_and(|proposal| {
                proposal.act == Act::Observe
                    && proposal
                        .detail
                        .is_some_and(|detail| !detail.trim().is_empty())
            })
        })
    }

    pub fn touch_past(verb: &str) -> Option<&'static str> {
        match verb {
            "tap" => Some("tapped"),
            "pat" => Some("patted"),
            "touch" => Some("touched"),
            "squeeze" => Some("squeezed"),
            _ => None,
        }
    }

    /// Literal, bounded contact with the addressee. No condition, barrier,
    /// third party or additional action is implied by this reading.
    pub fn direct_touch(clause: &str) -> Option<(String, String, String)> {
        let literal = clause.trim().to_lowercase();
        let terms = literal.split_whitespace().collect::<Vec<_>>();
        let ["i", verb, "your", rest @ ..] = terms.as_slice() else { return None; };
        Self::touch_past(verb)?;
        let (body, count) = match rest {
            [body, count] | ["free" | "left" | "right" | "open", body, count] => (*body, *count),
            _ => return None,
        };
        if !matches!(count, "once" | "twice")
            || !matches!(body, "palm" | "arm" | "hand" | "wrist" | "shoulder" | "elbow")
        {
            return None;
        }
        Some(((*verb).into(), body.into(), count.into()))
    }

    /// Only the addressed listener is the target of "your" in a
    /// first-person action. Observers can remember seeing that attempt,
    /// not how it felt. An unrelated opinion is not evidence either way.
    pub(crate) fn witnessed_contact(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<ContactWitness> {
        let queried = Self::contact_question(draft)?;
        self.recent_touch(speaker, audience, &queried)
    }

    pub fn contact_question(draft: &str) -> Option<String> {
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', '!', ';', '"', '“', '”']) {
            return None;
        }
        let query = crate::story_authoring::words(question).collect::<Vec<_>>();
        if !query.windows(2).any(|w| w == ["did", "you"])
            || !query.iter().any(|w| w == "feel")
            || query.iter().any(|w| matches!(w.as_str(), "if" | "would" | "or" | "then" | "and"))
        {
            return None;
        }
        let part = query.windows(2).find(|w| w[0] == "your"
            && matches!(w[1].as_str(), "palm" | "arm" | "hand" | "wrist" | "shoulder" | "elbow"))?;
        Some(part[1].clone())
    }

    fn recent_touch(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        queried: &str,
    ) -> Option<ContactWitness> {
        for receipt in self.receipts().iter().rev() {
            let Some((wire, target, _)) = receipt.request().intent.addressed_dialogue() else { continue; };
            let Ok(record) = parse(wire) else { continue; };
            if record.act != Act::Observe || record.basis != record.original
                || receipt.request().intent.original_input() != Some(record.original.as_str()) {
                continue;
            }
            let Some((start, _)) = record.original.split_once(['.', '!', ';', '\n']) else { continue; };
            let Some((verb, body, count)) = Self::direct_touch(start) else { continue; };
            if body != queried { continue; }
            let Some(event) = receipt.events().iter().find(|e| matches!(e.outcome(),
                Effect::CreatorDialogue(fx) if fx.gameplay.iter().any(|g| g.title == "Shared observation")))
            else { continue; };
            if !event.witnesses().contains(speaker) || !event.witnesses().contains(&self.seed.player) {
                continue;
            }
            if !audience.is_subset(event.witnesses()) || !event.witnesses().contains(target) {
                return None;
            }
            return Some(ContactWitness {
                source: event.sequence(),
                target: self.state.actors.get(target)?.name.clone(),
                verb,
                body,
                count,
                recipient: speaker == target,
            });
        }
        None
    }

    /// Keep the speaker and addressee separate when an offer supplies the
    /// premise for a question. These slices are speech, never assignments.
    pub fn divided_offer(text: &str) -> Option<(&str, &str)> {
        let (setup, question) = text.trim().strip_suffix('?')?.rsplit_once(['.', '!', ';', '\n'])?;
        let setup = setup.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '!' | ';'));
        if !words(question).any(|w| w == "you") || setup.contains(['?', '"', '“', '.', '!', ';']) {
            return None;
        }
        let lower = setup.to_ascii_lowercase();
        let at = lower.find(" while ")?;
        let mine = setup[..at].trim().trim_end_matches(',').trim_end();
        let theirs = setup[at + " while ".len()..].trim();
        let mut clause = mine.split_whitespace();
        let first = clause.next()?.to_ascii_lowercase();
        if !(matches!(first.as_str(), "i'll" | "i’ll") ||
            first == "i" && matches!(clause.next()?, "can" | "could" | "will" | "might"))
            || clause.next().is_none() || !theirs.to_ascii_lowercase().starts_with("you ")
            || words(theirs).count() < 2
            || words(setup).any(|w| matches!(w.as_str(), "never" | "not" | "unless" | "if" | "whether"))
        {
            return None;
        }
        Some((mine, theirs))
    }

    /// A question about one's part asks for an earlier offer, not
    /// permission, an assignment or proof the work was performed.
    pub fn part_question(draft: &str) -> bool {
        let Some(query) = draft.trim().strip_suffix('?') else {
            return false;
        };
        if query.contains(['?', '.', '!', ';', '\n']) {
            return false;
        }
        let q = words(query).collect::<Vec<_>>();
        q.iter().any(|w| matches!(w.as_str(), "which" | "what"))
            && q.windows(2).any(|w| {
                w == ["was", "i"]
                    || w == ["was", "my"]
                    || w == ["was", "mine"]
                    || w == ["did", "i"]
                        && q.iter()
                            .any(|s| matches!(s.as_str(), "offer" | "propose" | "suggest" | "volunteer"))
            })
            && (q
                .iter()
                .any(|w| matches!(w.as_str(), "part" | "role" | "share"))
                || q.windows(2)
                    .any(|w| w == ["going", "to"] || w == ["offer", "to"] || w == ["volunteer", "to"]))
            && !q.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "actually"
                        | "finish"
                        | "perform"
                        | "complete"
                        | "yesterday"
                        | "last"
                        | "choose"
                        | "pick"
                )
            })
    }

    /// Limit word recall to a question about the player's own decision.
    /// A request for permission or to decide now has no historical source.
    pub fn declaration_question(draft: &str) -> Option<[String; 2]> {
        let query = draft.trim().strip_suffix('?')?;
        if query.contains(['?', '.', '!', ';', '\n']) { return None; }
        let question = words(query).collect::<Vec<_>>();
        // A phrasal verb such as picking up a tool is about the actual
        // action. Don't substitute a verbal choice for physical evidence.
        if question.windows(2).any(|w| w == ["pick", "up"] || w == ["call", "out"]) {
            return None;
        }
        let address = question.windows(3).find(|w| w[0] == "did" && matches!(w[1].as_str(), "i" | "we"))?;
        if !matches!(address[2].as_str(), "call" | "name" | "choose" | "pick" | "settle")
            || !question.iter().any(|w| matches!(w.as_str(), "what" | "which"))
        {
            return None;
        }
        Some([address[1].clone(), address[2].clone()])
    }

    /// A proposed name is a subject for conversation, never a change to
    /// a title, an item's identity or another participant's decision.
    pub fn proposed_name(text: &str) -> Option<(&str, &str)> {
        if text.contains(['“', '”', '"']) {return None;}
        text.split_inclusive(['.', '!', '?', ';', '\n']).rev().find_map(|part| {
            let clause = part.trim();
            if clause.len() > 155 || clause.ends_with('?') { return None; }
            let mut tokens = words(clause);
            if tokens.next()?.as_str() != "i"
                || tokens.any(|w| matches!(w.as_str(), "if" | "not" | "never" | "or" | "unless" | "whether" | "might" | "could" | "t" | "said" | "asked"))
            { return None; }
            let mut rest = clause.trim_end_matches(['.', '!', ';']);
            while let Some((verb, tail)) = rest.split_once(char::is_whitespace) {
                rest = tail.trim_start();
                if verb.eq_ignore_ascii_case("call") || verb.eq_ignore_ascii_case("name") {
                    let (it, subject) = rest.split_once(char::is_whitespace)?;
                    let title = subject.trim();
                    return (it.eq_ignore_ascii_case("it") && !title.is_empty() && title.len() <= 48
                        && title.chars().all(|c| c.is_alphanumeric() || " -'’".contains(c)))
                        .then_some((clause, title));
                }
            }
            None
        })
    }

    /// Recall a declaration as the player's words, not proof that a
    /// requested action happened. Search only the current branch and
    /// require the entire present audience to have heard the statement.
    pub(crate) fn player_declaration(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String)> {
        self.declaration_for(speaker, audience, draft, true, true)
    }

    fn declaration_for(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        include_name: bool,
        include_offers: bool,
    ) -> Option<(u64, String)> {
        if !audience.contains(speaker) { return None; }
        let role = Self::part_question(draft);
        let address = Self::declaration_question(draft);
        if !role && address.is_none() {return None;}
        for receipt in self.receipts().iter().rev().take(24) {
            for event in receipt.events() {
                let Effect::Said(said) = event.outcome() else { continue; };
                if said.speaker != self.seed.player || !audience.is_subset(event.witnesses())
                    || !audience.is_subset(&said.audience) || said.text.len() > 600
                {
                    continue;
                }
                if role {
                    // A verbal division may have been discussed without
                    // committing either party to work. Only quote the offer.
                    if include_offers {
                        if let Some((part, _)) = Self::divided_offer(&said.text) {
                            if part.len() <= 155 {
                                return Some((said.source, part.to_owned()));
                            }
                        }
                    }
                    let Some((part, _)) = Self::proposed_parts(&said.text) else {continue};
                    if part.len() > 155 || part.contains(['“', '”', '"']) {continue;}
                    // A quoted offer must come from a verified proposal, not
                    // another character, an unaccepted interpretation or a report.
                    if receipt.events().iter().any(|e| audience.is_subset(e.witnesses())
                        && matches!(e.outcome(), Effect::CreatorDialogue(fx) if fx.gameplay.iter()
                            .any(|g| g.title == "Proposed gesture"))) {
                        return Some((said.source, part.to_owned()));
                    }
                    continue;
                }
                let address = address.as_ref()?.as_slice();
                if include_name && address[0] == "i" && (words(draft).any(|w| w == "name")
                    || matches!(address[1].as_str(), "call" | "name"))
                {
                    if let Some((quote, _)) = Self::proposed_name(&said.text) {
                        return Some((said.source, quote.to_owned()));
                    }
                }
                let clause = said.text.split_inclusive(['.', '!', '?', ';', '\n']).next()?.trim();
                if clause.ends_with('?') || clause.len() > 155 || clause.contains(['“', '”', '"']) {
                    continue;
                }
                let parts = words(clause).collect::<Vec<_>>();
                let Some(start) = parts.windows(2).position(|w| w == address) else { continue; };
                if start > 1 || parts.len() <= start + 2
                    || parts.windows(2).any(|w| w == ["pick", "up"] || w == ["call", "out"])
                    || parts.iter().any(|s| matches!(s.as_str(), "if" | "unless" | "not" | "whether"))
                {
                    continue;
                }
                return Some((said.source, clause.to_owned()));
            }
        }
        None
    }

    /// Find original replies to demonstrated ideas, before asking the
    /// director which (if any) the player is asking to hear again. Recheck
    /// both audiences on replay. A private suggestion cannot be quoted to
    /// an expanded group, even if the gesture was public.
    pub(crate) fn advice_after_motion(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Vec<(u64, String)> {
        self.idea_context(speaker, audience, draft, true).into_iter()
            .map(|(source, _, answer)| (source, answer)).collect()
    }

    /// Alternatives use the problem we discussed, never a quotation as the
    /// new answer. Reuse the same topic, speaker and audience checks.
    pub(crate) fn idea_context(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recall: bool,
    ) -> Vec<(u64, String, String)> {
        let Some(question) = draft.trim().strip_suffix('?') else { return Vec::new(); };
        if question.contains(['?', '.', '!', ';', '\n'])
            || !words(question).any(|w| matches!(w.as_str(), "you" | "your"))
            || words(question).any(|w| matches!(w.as_str(), "did" | "was" | "were" | "had" | "again")) != recall
            || !recall && !words(question).any(|w|
                matches!(w.as_str(), "another" | "alternative" | "different" | "else" | "instead"))
        {
            return Vec::new();
        }
        // Require a subject in the original answer, not just a question
        // about an earlier event. Allow number and inflection differences.
        let subject = |word: String| {
            let root = crate::story_authoring::creator_noun_key(&word);
            let root = root.strip_suffix("ing").or_else(|| root.strip_suffix("ed")).unwrap_or(root);
            (root.len() >= 4 && !matches!(root, "your" | "what" | "which" | "have" | "that"
                | "were" | "them" | "with" | "would" | "could" | "again" | "suggest"))
                .then(|| root.to_owned())
        };
        let topic: BTreeSet<_> = words(question).filter_map(subject).collect();
        if topic.is_empty() { return Vec::new(); }
        let visible = |e: &crate::contracts::AcceptedEvent| {
            e.witnesses().contains(&self.seed.player) && audience.is_subset(e.witnesses())
        };
        self.receipts().iter().rev().take(24).filter_map(|receipt| {
            let (wire, addressed, _) = receipt.request().intent.addressed_dialogue()?;
            if addressed != speaker { return None; }
            let proposal = parse(wire).ok()?;
            // An alternative is itself a suggestion. Prefer it when the
            // speaker is asked again, but keep the original premise for
            // generating new alternatives. Quotes never become new sources.
            let alternative = recall && proposal.act == Act::Respond
                && proposal.own_suggestion.is_none()
                && matches!(&receipt.request().intent,
                    Intent::Dialogue { interpretation: Some(i), .. }
                    | Intent::GroupDialogue { interpretation: Some(i), .. }
                    if i.label == "Suggest another idea" && i.model_profile.is_some());
            if (proposal.expressive_cue.is_none() && !alternative) || proposal.duet
                || !proposal.original.ends_with('?') || proposal.original.len() > 400
                || !receipt.events().iter().all(visible)
            {
                return None;
            }
            let answer = receipt.events().iter().find_map(|e| {
                let Effect::Said(said) = e.outcome() else { return None; };
                (said.speaker == speaker && said.text.len() <= 190
                    && !said.text.ends_with('?') && !said.text.contains(['“', '”']))
                    .then_some(said)
            })?;
            (words(&answer.text).filter_map(subject).any(|w| topic.contains(&w))
                || alternative && words(&proposal.original).filter_map(subject).any(|w| topic.contains(&w)))
                .then(|| (answer.source, proposal.original, answer.text.clone()))
        }).take(4).collect()
    }

    pub(crate) fn own_suggestion_followup(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, String, [String; 2])> {
        let person = self.state.actors.get(speaker)?;
        let text = draft.trim().strip_suffix('?')?;
        let text = text
            .split_once(',')
            .filter(|(address, _)| {
                address.trim().eq_ignore_ascii_case(&person.name)
                    || person
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|name| address.trim().eq_ignore_ascii_case(name))
            })
            .map_or(text, |(_, tail)| tail.trim());
        let (reference, question) = text.split_once(['.', '!', ';', '\n'])?;
        let reference = reference.trim().to_lowercase();
        let reference = [
            "you said to ",
            "you suggested ",
            "you recommended ",
            "you advised ",
            "you told me to ",
            "you said we should ",
        ]
        .iter()
        .find_map(|lead| reference.strip_prefix(lead))?;
        let question = question.trim().to_lowercase();
        if ![
            "what would tell ",
            "what would show ",
            "what should i watch ",
            "what should we watch ",
            "what can i look for",
            "how would we know ",
            "how can we tell ",
            "how do we know ",
            "what would count ",
        ]
        .iter()
        .any(|lead| question.starts_with(lead))
        {
            return None;
        }
        let terms = |text: &str| {
            words(text)
                .filter(|word| {
                    word.len() >= 3
                        && !matches!(
                            word.as_str(),
                            "the"
                                | "one"
                                | "and"
                                | "then"
                                | "time"
                                | "with"
                                | "that"
                                | "this"
                                | "them"
                                | "first"
                                | "just"
                                | "each"
                                | "before"
                        )
                })
                .map(|word| crate::story_authoring::creator_noun_key(&word).to_owned())
                .collect::<BTreeSet<_>>()
        };
        let reference = terms(reference);
        if reference.is_empty() {
            return None;
        }
        for receipt in self.receipts().iter().rev() {
            let Some((stored, addressed, _)) = receipt.request().intent.addressed_dialogue() else {
                continue;
            };
            if addressed != speaker {
                continue;
            }
            let Some(reply) = receipt.events().iter().find_map(|event| {
                let Effect::Said(reply) = event.outcome() else {
                    return None;
                };
                (reply.speaker == speaker && audience.is_subset(event.witnesses())).then_some(reply)
            }) else {
                continue;
            };
            let lower = reply.text.to_lowercase();
            if ![
                "i’d ",
                "i'd ",
                "i would ",
                "let’s ",
                "let's ",
                "i suggest ",
                "we could ",
                "we can ",
            ]
            .iter()
            .any(|lead| lower.starts_with(lead))
                || reply.text.len() > 180
            {
                continue;
            }
            let spoken = terms(&reply.text);
            let asked = terms(receipt.request().intent.original_input().unwrap_or(stored));
            if reference.is_disjoint(&spoken)
                || !reference
                    .iter()
                    .all(|term| spoken.contains(term) || asked.contains(term))
            {
                continue;
            }
            let direction = reply
                .text
                .split_once("which way each one ")
                .and_then(|(_, rest)| rest.split_inclusive('.').next())
                .filter(|line| line.len() <= 90);
            let lines = if let Some(direction) = direction {
                let observation = direction.trim_end_matches('.');
                [
                    format!("I suggested watching which way each one {observation}. Match what you see against the direction you want before you pick one."),
                    format!("Yes. Watch which way each one {observation}. That shows what it does. We still need to compare it with the direction you mean."),
                ]
            } else {
                [
                    format!("That was my suggestion: “{}” I’d check what changes against the result you want.", reply.text),
                    format!("I did suggest that. “{}” Let's agree first on what result would count.", reply.text),
                ]
            };
            return Some((reply.source, reply.text.clone(), lines));
        }
        None
    }
}

pub(super) fn recall_own_suggestion(
    text: &str,
    source: u64,
    prior: u64,
    line: &str,
    recipe: CreatorRecipe,
) -> GameplayTurn {
    let mut turn = GameplayTurn::recall(text, recipe);
    turn.social_reply = true;
    turn.record(
        CreatorGameplayKind::Lead,
        OWN_SUGGESTION,
        line,
        source,
        Some(prior),
    );
    turn.reply = Some(line.to_owned());
    turn
}

pub(super) fn surface_contact(wire: &str, original: &str) -> Option<String> {
    let proposal = parse(wire).ok()?;
    (proposal.original == original && proposal.act == Act::Respond)
        .then_some(proposal.surface_contact)
        .flatten()
}

pub(in crate::engine) fn shown_pose(
    wire: &str,
    original: &str,
    recipe: CreatorRecipe,
) -> Option<String> {
    let proposal = parse(wire).ok()?;
    if proposal.original != original || proposal.act != Act::Respond {
        return None;
    }
    if recipe.independent_motion() {
        if let Some(action) = Engine::recorded_player_motion(original, recipe) {
            if proposal.shown_pose.as_ref() == Some(&action) {
                return Some(action);
            }
        }
    }
    // This opt-in reading is never inferred while replaying plain dialogue.
    if recipe.qualified_gestures() && proposal.shown_pose.is_some()
        && (Engine::bounded_motion_for(original, recipe.qualified_motion_recall()) == proposal.shown_pose
            || Engine::proposed_path(original) == proposal.shown_pose
            || Engine::coordinated_gesture(original) == proposal.shown_pose
            || Engine::paired_display(original) == proposal.shown_pose
            || Engine::motion_at_landmark(original) == proposal.shown_pose)
    {
        return proposal.shown_pose;
    }
    // Preserve previously accepted pose and demonstration readings. Only
    // the exact new proposal can add a simple personal gesture.
    if recipe.positioned_motion() {
        if let Some(action) = Engine::proposed_body_gesture(original) {
            if proposal.shown_pose.as_ref() == Some(&action) {
                return Some(action);
            }
        }
    }
    let candidate = Engine::recorded_pose(original, recipe).or_else(|| {
        // Only an explicit proposed pose reaches here. The witnessed words
        // and protected resources are checked again at acceptance.
        recipe.independent_motion().then(|| Engine::demonstrated_part(original).map(Engine::as_observed))?
    })?;
    (proposal.shown_pose.as_ref() == Some(&candidate)).then_some(candidate)
}

/// Machine proposals are carried in the request for deterministic replay.
/// The player's attributed speech and private memory use their actual words.
pub(in crate::engine) fn original<'a>(request: &'a Request, text: &str) -> Result<&'a str, Error> {
    let read = match &request.intent {
        Intent::Dialogue {
            interpretation: Some(i),
            ..
        }
        | Intent::GroupDialogue {
            interpretation: Some(i),
            ..
        } => i,
        _ => return Err(Error::Rule),
    };
    if read.model_profile.is_none() || parse(text)?.original != read.original {
        return Err(Error::Rule);
    }
    Ok(&read.original)
}
fn clause(original: &str, candidate: Option<String>) -> Result<Option<String>, Error> {
    let Some(text) = candidate.filter(|t| !t.trim().is_empty()) else {
        return Ok(None);
    };
    if text.len() > 512 || !original.to_lowercase().contains(&text.to_lowercase()) {
        return Err(Error::Rule);
    }
    Ok(Some(text))
}
impl Engine {
    /// Only the performer can answer for this decision. A gesture seen by
    /// everyone is not a public record of a private request to copy it.
    pub fn last_imitation(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(u64, Option<String>)> {
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', ';', '!', '"', '“', '”', '\n']) {
            return None;
        }
        let words = crate::story_authoring::words(question).collect::<Vec<_>>();
        if !words.iter().any(|w| w == "you")
            || !words.iter().any(|w| matches!(w.as_str(), "did" | "have" | "was" | "were"))
            || words.iter().any(|w| matches!(w.as_str(), "if" | "would" | "and" | "saw" | "see" | "hear" | "i"))
        {
            return None;
        }
        // An unqualified follow-up belongs to the preceding exchange. When
        // the player returns to the gesture by name, step over unrelated
        // conversation. Stop at a new demonstration or decision by this
        // speaker rather than answering for an older one.
        let subjects = creator_inquiry::subject_words(question);
        let names_cue = subjects.iter().any(|s| matches!(s.as_str(),
            "gesture" | "signal" | "movement" | "imitation"));
        let (receipt, event) = self.receipts().iter().rev()
            .take(if names_cue { usize::MAX } else { 1 })
            .find_map(|receipt| {
                receipt.events().iter().find_map(|event| {
                    let Effect::CreatorDialogue(turn) = event.outcome() else { return None };
                    if !event.witnesses().contains(&self.seed.player)
                        || !event.witnesses().contains(speaker)
                    {
                        return None;
                    }
                    if names_cue {
                        let newer_motion = turn.gameplay.iter().any(|g| g.demonstration.is_some());
                        let response = turn.gameplay.iter().any(|g| matches!(g.title.as_str(),
                            "Witness demonstrates the movement" | "Witness keeps the account verbal"))
                            && receipt.events().iter().any(|e| matches!(
                                e.outcome(), Effect::Said(line) if line.speaker == speaker));
                        if !newer_motion && !response { return None; }
                    }
                    Some((receipt, event))
                })
            })?;
        if !audience.is_subset(event.witnesses())
        {
            return None;
        }
        let Effect::CreatorDialogue(turn) = event.outcome() else { return None };
        let [step] = turn.gameplay.as_slice() else { return None };
        if step.source != event.sequence() || step.agreement? >= step.source {
            return None;
        }
        // An underspecified follow-up can point back to this deed. Once the
        // visitor names a different subject the previous beat cannot own it.
        let prior = creator_inquiry::subject_words(&step.detail);
        if !subjects.is_empty() && subjects.is_disjoint(&prior)
            && !names_cue
        {
            return None;
        }
        // Verify who answered on this exact receipt. Derive the performed
        // action from the witnessed source, never from generated speech.
        if !receipt.events().iter().any(|e| e.sequence() > step.source
            && audience.is_subset(e.witnesses())
            && matches!(e.outcome(), Effect::Said(line) if line.speaker == speaker
                && line.audience.contains(&self.seed.player)))
        {
            return None;
        }
        match (step.kind, step.title.as_str()) {
            (CreatorGameplayKind::Performed, "Witness demonstrates the movement") => {
                let source = step.agreement?;
                let origin = self.receipts().iter().rev().flat_map(|r| r.events())
                    .find(|e| e.sequence() == source && e.witnesses().contains(speaker)
                        && audience.is_subset(e.witnesses())
                        && e.witnesses().contains(&self.seed.player))?;
                let Effect::CreatorDialogue(original) = origin.outcome() else { return None };
                let motion = original.gameplay.iter()
                    .find_map(|g| g.demonstration.as_deref())?;
                let deed = motion.strip_prefix("you ")?;
                Some((step.source, Some(deed.replace("your ", "my "))))
            }
            (CreatorGameplayKind::Declined, "Witness keeps the account verbal") => Some((step.source, None)),
            _ => None,
        }
    }

    pub fn matches_imitation(answer: &str, deed: Option<&str>) -> bool {
        let Some(sentence) = answer.strip_suffix('.') else { return false };
        if sentence.contains(['?', '!', ';', '.', ':', '\n']) || answer.len() > 180 {
            return false;
        }
        let Some(statement) = sentence.strip_prefix("I ") else { return false };
        if let Some(action) = deed {
            return statement.strip_prefix("just ").unwrap_or(statement) == action.trim_end_matches('.');
        }
        // A reservation is not a second performance or a new promise.
        let Some(subject) = statement.strip_prefix("asked ") else { return false };
        let meaning = subject.strip_prefix("about the meaning of ")
            .or_else(|| subject.strip_prefix("what ")?.strip_suffix(" meant"));
        meaning.is_some_and(|s| matches!(s, "the signal" | "the gesture" | "the movement" | "it"))
    }
}

pub(in crate::engine) fn accept(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let p = parse(text)?;
    let actor = engine
        .state
        .actors
        .get(speaker)
        .ok_or(Error::UnknownReference)?;
    let line = p.line.trim();

    // A choice of whom to believe is dialogue, even when the reported
    // action contains a scene verb. Accept only this closed proposal shape.
    if let Some(division) = p.division.as_ref().filter(|d| d.compares_accounts()) {
        let args: serde_json::Value = serde_json::from_str(
            text.strip_prefix(PREFIX).ok_or(Error::Rule)?
        ).map_err(|_| Error::Rule)?;
        if !recipe.work_division() || p.act != Act::Respond
            || args.as_object().is_none_or(|m| m.len() != 4)
            || args["division"].as_object().is_none_or(|m| m.len() != 2 || !m.contains_key("source"))
        {
            return Err(Error::Rule);
        }
        return work_division::accept(
            engine, state, speaker, audience, division, &p.original, line, source, recipe,
        );
    }
    if let Some(reference) = p.imitation_source {
        let args = serde_json::from_str::<serde_json::Value>(
            text.strip_prefix(PREFIX).ok_or(Error::Rule)?,
        ).map_err(|_| Error::Rule)?;
        let (prior, deed) = engine.last_imitation(speaker, audience, &p.original).ok_or(Error::Rule)?;
        if p.act != Act::Respond || !recipe.observed_action() || prior != reference
            || args.as_object().is_none_or(|m| m.len() != 4)
            || !Engine::matches_imitation(line, deed.as_deref())
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        turn.record(CreatorGameplayKind::Lead, "Witness recalls own response", line, source, Some(prior));
        turn.reply = Some(line.into());
        return Ok(turn);
    }
    if let Some(reference) = p.movement_source {
        // A model may point to the source of an indirect question. Resolve
        // the observation afresh in this branch. No other effect can ride
        // on this private, read-only answer.
        let args = serde_json::from_str::<serde_json::Value>(
            text.strip_prefix(PREFIX).ok_or(Error::Rule)?,
        ).map_err(|_| Error::Rule)?;
        if !recipe.observed_action() || p.act != Act::Respond
            || audience.len() != 1 || !audience.contains(speaker)
            || args.as_object().is_none_or(|map| map.len() != 4)
            || !p.original.trim_end().ends_with('?')
        {
            return Err(Error::Rule);
        }
        let motion = engine.receipts().iter().rev().flat_map(|r| r.events().iter())
            .find_map(|e| {
                if e.sequence() != reference || !e.witnesses().contains(speaker)
                    || !e.witnesses().contains(&engine.seed.player) {
                    return None;
                }
                let Effect::CreatorDialogue(turn) = e.outcome() else { return None; };
                turn.gameplay.iter().find_map(|g| {
                    (g.source == reference).then_some(g.demonstration.as_deref()).flatten()
                })
            }).ok_or(Error::Rule)?;
        let prefix = format!("I saw that {motion}. ");
        let question = line.strip_prefix(&prefix).and_then(|q| q.strip_suffix('?')).ok_or(Error::Rule)?;
        if question.is_empty() || question.len() > 200 || question.contains(['.', '!', '?', '\n']) {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        turn.record(CreatorGameplayKind::Lead, "Witness recalls demonstration", line, source, Some(reference));
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(reference) = p.touch_source {
        // Only the four fields in the read-only answer are admissible.
        let args = serde_json::from_str::<serde_json::Value>(
            text.strip_prefix(PREFIX).ok_or(Error::Rule)?,
        ).map_err(|_| Error::Rule)?;
        let ContactWitness { source: prior, target, verb, body, count, recipient: mine } = engine
            .witnessed_contact(speaker, audience, &p.original).ok_or(Error::Rule)?;
        let (verb, body) = (verb.as_str(), body.as_str());
        let past = Engine::touch_past(verb).ok_or(Error::Rule)?;
        let gerund = format!("{}ing", past.trim_end_matches("ed"));
        let tokens = crate::story_authoring::words(line).collect::<Vec<_>>();
        let first = target.split_whitespace().next().ok_or(Error::Rule)?.to_lowercase();
        let count_pair = if count == "twice" { ["twice", "two"] } else { ["once", "one"] };
        if !recipe.observed_action() || p.act != Act::Respond || prior != reference
            || args.as_object().is_none_or(|map| map.len() != 4)
            || !audience.contains(speaker) || line.len() > 200 || line.contains(['?', '\n'])
            || !tokens.iter().any(|w| w == body)
            || tokens.iter().any(|w| w == past || w == &gerund)
                && !tokens.iter().any(|w| matches!(w.as_str(), "you" | "was" | "visitor"))
            || tokens.windows(2).any(|p| p[0] == "your" && p[1] == body)
            || tokens.iter().any(|w| w.chars().any(|c| c.is_numeric()))
            || !tokens.iter().any(|w| w.starts_with(verb.trim_end_matches('e')))
            || !tokens.iter().any(|w| count_pair.contains(&w.as_str()))
            || tokens.iter().any(|w| !count_pair.contains(&w.as_str()) && matches!(w.as_str(), "one" | "once" | "two" | "twice"))
            || tokens.iter().any(|w| matches!(w.as_str(), "three" | "thrice" | "agreed" | "promised"))
            || (mine && !tokens.iter().any(|w| w == "my"))
            || (!mine && (!tokens.contains(&first) || tokens.iter().any(|w| matches!(w.as_str(), "my" | "felt" | "feel"))))
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        turn.record(CreatorGameplayKind::Lead, "Contact recalled", line, source, Some(prior));
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if p.keeping.is_some() {
        return keeping::accept(engine, state, speaker, audience, text, source, recipe);
    }
    if p.expressive_cue.is_some() || p.duet {
        return expression::accept(engine, state, speaker, audience, text, source, recipe);
    }
    if p.audience_play.is_some() {
        return participation::accept(engine, state, speaker, audience, text, source, recipe);
    }
    if let Some(original_source) = p.own_suggestion.or(p.player_declaration) {
        if !recipe.own_suggestion_recall()
            || !audience.contains(speaker)
            || p.act != Act::Respond
            || p.performed_clause.is_some()
            || p.division.is_some()
            || p.personal_words.is_some()
            || p.report_source.is_some()
            || p.relayed_source.is_some()
            || p.shown_pose.is_some()
            || p.surface_contact.is_some()
            || p.contact_count.is_some()
            || p.contact_report.is_some()
            || p.observation_comparison.is_some()
            || p.observation_account.is_some()
            || p.practical_account.is_some()
            || p.undertaking.is_some()
            || p.followup_to.is_some()
            || p.undertaking_basis.is_some()
            || p.detail.is_some()
            || p.purpose.is_some()
            || !p.basis.is_empty()
        {
            return Err(Error::Rule);
        }
        if p.player_declaration.is_some() {
            // Old archives may have quoted an earlier, first-clause declaration.
            // Verify either selection against the same observer and source.
            let prior = original_source;
            if p.own_suggestion.is_some() || ![(true, true), (true, false), (false, false)].into_iter().any(|(names, offers)| {
                engine.declaration_for(speaker, audience, &p.original, names, offers)
                    .is_some_and(|(id, words)| id == prior && line == format!("“{words}”"))
            }) {
                return Err(Error::Rule);
            }
            let mut turn = GameplayTurn::recall(&p.original, recipe);
            turn.social_reply = true;
            turn.record(CreatorGameplayKind::Lead, "Player words recalled", line, source, Some(prior));
            turn.reply = Some(line.to_owned());
            return Ok(turn);
        }
        // A direct quotation carries no claim of acceptance or performance.
        // Only the exact sourced words can take this path.
        if line.starts_with('“') && engine.advice_after_motion(speaker, audience, &p.original)
            .iter().any(|(seq, advice)| *seq == original_source && line == format!("“{advice}”"))
        {
            return Ok(recall_own_suggestion(&p.original, source, original_source, line, recipe));
        }
        let (prior, _, lines) = engine
            .own_suggestion_followup(speaker, audience, &p.original)
            .ok_or(Error::Rule)?;
        if prior != original_source || !lines.iter().any(|candidate| candidate == line) {
            return Err(Error::Rule);
        }
        return Ok(recall_own_suggestion(
            &p.original,
            source,
            prior,
            line,
            recipe,
        ));
    }
    // Preserve earlier spatial readings on replay. Only a distinct, exact
    // proposal is eligible for the ordinary role and consent checks below.
    if let Some(choice) = engine.local_position_choice(speaker, audience, &p.original, recipe)
        .filter(|choice| {
            !matches!(choice.label, creator_scene_position::UNKNOWN | creator_scene_position::view_checks::RELOCATE)
                || !p.division.as_ref().is_some_and(|d| d.reading_assignment(&p.original))
        })
    {
        let index = choice
            .options
            .iter()
            .position(|(answer, _)| answer == line)
            .ok_or(Error::Rule)?;
        if p.act != Act::Respond {
            return Err(Error::Rule);
        }
        return Ok(choice.record(engine, state, &p.original, index, source, recipe));
    }
    if recipe.scoped_inquiries() {
        if let Some(inquiry) = engine.scoped_inquiry(speaker, audience, &p.original, recipe) {
            if p.division.as_ref().is_some_and(|d| match inquiry.validated_title() {
                "Choice remains open" => d.paired_delegation(&p.original),
                "Duty on hold" => d.player_signal_pause(&p.original),
                // In “Did Jo turn the map left?”, left is a direction.
                // Only a checked named task can take precedence here.
                crate::engine::creator_scene_status::TITLE => d.named_account()
                    && engine.named_duty_account(speaker, audience, &p.original)
                        .is_some_and(|account| account.specific_action),
                _ => false,
            }) {
                // An explicit role reading still needs the source and audience
                // checks below. Keep prior inquiry receipts on their original path.
            } else if p.act != Act::Respond || !(inquiry.lines.iter().any(|answer| answer == line)
                || inquiry.accepts_pause(engine, line))
            {
                return Err(Error::Rule);
            } else {
                return Ok(inquiry.record(&p.original, line, source, recipe));
            }
        }
    }
    if let Some(account) = &p.practical_account {
        if account.strict_handoff && !account.handoff_question {
            return Err(Error::Rule);
        }
        let (basis, answer) = if account.completed_duty {
            if account.listening_duty
                || account.handoff_question
                || account.comparison_report
                || account.recent_duty
                || account.coordinated
            {
                return Err(Error::Rule);
            }
            engine.completed_duty_account(speaker, audience, &p.original)
        } else if account.listening_duty {
            if account.handoff_question
                || account.comparison_report
                || account.recent_duty
                || account.coordinated
            {
                return Err(Error::Rule);
            }
            engine.listening_duty_account(speaker, audience, &p.original)
        } else if account.handoff_question {
            if account.comparison_report || account.recent_duty || account.coordinated {
                return Err(Error::Rule);
            }
            engine.bounded_handoff_question(speaker, audience, &p.original)
        } else if account.comparison_report {
            engine.recent_comparison_account(speaker, audience, &p.original)
        } else if account.recent_duty {
            engine.recent_duty_account(speaker, audience, &p.original)
        } else if account.coordinated {
            engine.coordinated_trial_account(speaker, audience, &p.original)
        } else {
            engine.firsthand_trial_account(speaker, audience, &p.original)
        }
        .ok_or(Error::Rule)?;
        if account.source != basis
            || line != Engine::practical_account_line(&answer, account.emphasize_limit)
            || p.act != Act::Respond
            || !recipe.reported_trial_accounts()
            || p.performed_clause.is_some()
            || p.division.is_some()
            || p.personal_words.is_some()
            || p.report_source.is_some()
            || p.relayed_source.is_some()
            || p.shown_pose.is_some()
            || p.surface_contact.is_some()
            || p.contact_count.is_some()
            || p.contact_report.is_some()
            || p.observation_comparison.is_some()
            || p.observation_account.is_some()
            || p.undertaking.is_some()
            || p.followup_to.is_some()
            || p.undertaking_basis.is_some()
            || !p.basis.is_empty()
            || p.detail.is_some()
            || p.purpose.is_some()
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        let title = match (basis, account.handoff_question) {
            (Some(_), true) => "Handoff scope confirmed",
            (Some(_), false) if account.completed_duty => "Witness recalls duty",
            (Some(_), false) => "Witness recalls trial",
            (None, _) => "Firsthand account unavailable",
        };
        // The bound offer is recorded separately so earlier checked receipts
        // continue to replay with the consent rule they originally carried.
        let agreement = if account.strict_handoff || account.completed_duty {
            basis
        } else {
            None
        };
        turn.record(CreatorGameplayKind::Lead, title, line, source, agreement);
        if let Some(basis) = basis {
            turn.effects.last_mut().ok_or(Error::Rule)?.conduct = Some(conduct::Conduct {
                observer: speaker.into(),
                kind: conduct::ConductKind::AccountRecalled,
                basis,
                account: None,
                goal: None,
            });
        }
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(account) = &p.observation_account {
        let (basis, before, after) = engine
            .observed_views_account(speaker, audience, &p.original)
            .ok_or(Error::Rule)?;
        if account.source != basis
            || p.act != Act::Respond
            || !recipe.observed_action()
            || p.performed_clause.is_some()
            || p.division.is_some()
            || p.personal_words.is_some()
            || p.report_source.is_some()
            || p.relayed_source.is_some()
            || p.shown_pose.is_some()
            || p.surface_contact.is_some()
            || p.contact_count.is_some()
            || p.contact_report.is_some()
            || p.observation_comparison.is_some()
            || p.undertaking.is_some()
            || p.followup_to.is_some()
            || p.undertaking_basis.is_some()
            || !p.basis.is_empty()
            || p.detail.is_some()
            || p.purpose.is_some()
            || Engine::observation_account_reply(&before, &after, &account.next).as_deref()
                != Some(line)
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.record(
            CreatorGameplayKind::Lead,
            "Comparison recalled",
            line,
            source,
            Some(basis),
        );
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(comparison) = &p.observation_comparison {
        let (basis, before, after) = engine
            .compare_observed_views(speaker, audience, &p.original)
            .ok_or(Error::Rule)?;
        if comparison.source != basis
            || p.act != Act::Respond
            || !recipe.observed_action()
            || p.performed_clause.is_some()
            || p.division.is_some()
            || p.personal_words.is_some()
            || p.report_source.is_some()
            || p.relayed_source.is_some()
            || p.shown_pose.is_some()
            || p.surface_contact.is_some()
            || p.contact_count.is_some()
            || p.contact_report.is_some()
            || p.undertaking.is_some()
            || p.followup_to.is_some()
            || p.undertaking_basis.is_some()
            || !p.basis.is_empty()
            || p.detail.is_some()
            || p.purpose.is_some()
            || Engine::observation_comparison_reply(&after, &comparison.next).as_deref()
                != Some(line)
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.record_observation_comparison(&before, after, source, basis);
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if p.contact_count.is_some() && p.surface_contact.is_none() {
        return Err(Error::Rule);
    }
    if let Some(basis) = p.contact_report {
        let (found, count) = engine
            .creator_contact_report(speaker, &p.original)
            .ok_or(Error::Rule)?;
        if basis != found
            || p.act != Act::Respond
            || !recipe.observed_action()
            || p.surface_contact.is_some()
            || p.performed_clause.is_some()
            || p.division.is_some()
            || p.personal_words.is_some()
            || p.report_source.is_some()
            || p.relayed_source.is_some()
            || p.shown_pose.is_some()
            || p.undertaking.is_some()
            || p.followup_to.is_some()
            || p.undertaking_basis.is_some()
            || p.detail.is_some()
            || p.purpose.is_some()
            || !line.starts_with(&format!("I counted {count} by watching."))
            || line.chars().count() > 165
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.recall_visual_count(count, source, basis);
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(contact) = &p.surface_contact {
        // This opt-in wire cannot affect any older receipt. Replay rechecks
        // the same authored location and the same literal player clause.
        if !recipe.observed_action()
            || p.act != Act::Respond
            || p.performed_clause.is_some()
            || p.division.is_some()
            || p.personal_words.is_some()
            || p.report_source.is_some()
            || p.relayed_source.is_some()
            || p.shown_pose.is_some()
            || p.undertaking.is_some()
            || p.followup_to.is_some()
            || p.undertaking_basis.is_some()
            || p.detail.is_some()
            || p.purpose.is_some()
            || line.is_empty()
            || line.chars().count() > 165
            || !engine
                .creator_surface_contact(speaker, &p.original)
                .is_some_and(|action| {
                    // Also replay the literal wording in the first contact receipts.
                    action == *contact || action.replace(" with my ", " with your ") == *contact
                })
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        if let Some(count) = p.contact_count {
            if Engine::creator_contact_count(&p.original, contact) != Some(count)
                || !line.starts_with(&format!("I counted {count} by watching."))
            {
                return Err(Error::Rule);
            }
            turn.record_visual_count(count, source);
        }
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if recipe.named_signals() && p.act == Act::Respond && !line.is_empty() {
        let tokenize = |s: &str| {
            s.split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
        };
        let request = tokenize(&p.original);
        // A source-checked report quotes what the player said on purpose.
        // The branch below still verifies the source and the exact quote.
        let reaction = if p.report_source.is_some() && recipe.verified_trial_witness_limits() {
            line.strip_prefix("You told me, “")
                .and_then(|quote| quote.split_once(".” "))
                .map_or(line, |(_, response)| response)
        } else {
            line
        };
        let response = tokenize(reaction);
        if request.len() >= 4 && response.windows(request.len()).any(|span| span == request)
            && !Engine::qualified_identity_reply(&p.original, line)
            || actor.name.split_whitespace().next().is_some_and(|name| {
                line.starts_with(&format!("{name},")) || line.starts_with(&format!("{name} "))
            })
        {
            return Err(Error::Rule);
        }
    }
    if !audience.contains(speaker)
        || line.len() > 320
        || line.chars().any(char::is_control)
        || p.basis.len() > 960
        || p.original.trim().is_empty()
    {
        return Err(Error::Rule);
    }
    if let Some(prior) = p.relayed_source {
        if !recipe.task_replies()
            || p.act != Act::Respond
            || p.performed_clause.is_some()
            || p.division.is_some()
            || p.report_source.is_some()
            || p.personal_words.is_some()
            || p.shown_pose.is_some()
            || p.undertaking.is_some()
            || p.undertaking_basis.is_some()
            || p.followup_to.is_some()
            || p.detail.is_some()
            || p.purpose.is_some()
            || !p.basis.is_empty()
        {
            return Err(Error::Rule);
        }
        use crate::engine::creator_personal_choice::{HEARD, PENDING, PRIVATE, UNKNOWN};
        let matches_receipt = |report: &crate::engine::ReportReply| {
            report.source == prior && report.options.iter().any(|(_, answer)| answer == line)
        };
        let report = engine
            .report_reply(speaker, audience, &p.original)
            .filter(matches_receipt)
            .or_else(|| {
                engine
                    .unsigned_handoff_reply(speaker, audience, &p.original)
                    .filter(matches_receipt)
            })
            .or_else(|| {
                engine
                    .personal_choice_reply(
                        speaker,
                        audience,
                        &p.original,
                        recipe.witnessed_preferences(),
                        recipe.witnessed_personal_answers(),
                    )
                    .filter(matches_receipt)
            })
            .ok_or(Error::Rule)?;
        let (label, _) = report
            .options
            .iter()
            .find(|(_, phrase)| phrase == line)
            .ok_or(Error::Rule)?;
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        if matches!(*label, "Kept the account private" | PRIVATE) {
            turn.record(CreatorGameplayKind::Declined, label, line, source, None);
        } else if *label == "Agreed to wait before sharing" {
            turn.record(
                CreatorGameplayKind::Agreed,
                label,
                line,
                source,
                Some(prior),
            );
        } else if matches!(
            *label,
            "Unsigned account awaiting recipient"
                | "Unsigned delivery awaits recipient"
                | PENDING
                | UNKNOWN
        ) {
            turn.record(
                CreatorGameplayKind::Lead,
                label,
                line,
                source,
                (prior != 0).then_some(prior),
            );
        } else {
            let kind = if matches!(
                *label,
                "Source of the relayed account" | "Source of the unsigned account" | HEARD
            ) {
                CreatorGameplayKind::Lead
            } else {
                CreatorGameplayKind::Shared
            };
            turn.record(kind, label, &report.claim, source, Some(prior));
            if let Some(testimony) = report.testimony {
                let effect = turn.effects.last_mut().ok_or(Error::Rule)?;
                effect.conduct = Some(conduct::Conduct {
                    kind: conduct::ConductKind::AccountRecalled,
                    observer: speaker.into(),
                    basis: prior,
                    account: None,
                    goal: None,
                });
                effect.testimony = Some(testimony);
            }
        }
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(deed) = &p.performed_clause {
        if !recipe.task_replies()
            || p.act != Act::Respond
            || line.is_empty()
            || p.division.is_some()
            || p.report_source.is_some()
            || p.personal_words.is_some()
            || p.shown_pose.is_some()
            || p.undertaking.is_some()
            || p.followup_to.is_some()
            || p.undertaking_basis.is_some()
            || p.detail.is_some()
            || p.purpose.is_some()
            || !p.basis.is_empty()
        {
            return Err(Error::Rule);
        }
        let (performed, _) = Engine::deed_and_question(&p.original).ok_or(Error::Rule)?;
        if performed != deed
            && !(recipe.named_deeds()
                && deed.strip_prefix("I ").is_some_and(|task| {
                    Engine::nominal_task_performed(performed, task)
                        && engine
                            .seed
                            .initial_world
                            .as_ref()
                            .and_then(|world| world.creator_rules.as_ref())
                            .is_some_and(|rules| {
                                rules
                                    .stats
                                    .iter()
                                    .flat_map(|s| &s.changes)
                                    .any(|change| change.action.is_some() && change.phrase == task)
                            })
                }))
        {
            return Err(Error::Rule);
        }
        // Re-evaluate the real action on the current branch. Merely mentioning
        // an authored phrase inside an interpretation cannot perform it.
        let mut turn = engine.creator_gameplay(state, speaker, audience, deed, source, recipe)?;
        if turn.checked_change.is_none()
            || !turn.effects.iter().any(|e| {
                matches!(
                    e.kind,
                    CreatorGameplayKind::Performed
                        | CreatorGameplayKind::Setback
                        | CreatorGameplayKind::Fulfilled
                )
            })
        {
            return Err(Error::Rule);
        }
        turn.record(
            CreatorGameplayKind::Lead,
            "Answer to your follow-up",
            line,
            source,
            None,
        );
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    // No prior event is a source for what the room hears now. This
    // request can record speech but never a gesture or assignment.
    if p.report_source == Some(0) {
        let claim = engine.elsewhere_gesture(&p.original).ok_or(Error::Rule)?;
        if p.act != Act::Respond || line.is_empty() || p.division.is_some()
            || p.personal_words.is_some() || p.shown_pose.is_some()
            || p.undertaking.is_some() || p.performed_clause.is_some()
            || p.detail.is_some() || p.purpose.is_some() || !p.basis.is_empty()
        {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        turn.record(CreatorGameplayKind::Shared, "Heard the player's account", claim, source, None);
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(basis) = p.report_source {
        if p.act != Act::Respond
            || p.division.is_some()
            || p.personal_words.is_some()
            || p.purpose.is_some()
            || p.undertaking.is_some()
            || p.detail.is_some()
            || !p.basis.is_empty()
        {
            return Err(Error::Rule);
        }
        let (prior, claim, recall) = engine
            .reported_preference(speaker, audience, &p.original)
            .or_else(|| {
                recipe
                    .reported_trial_accounts()
                    .then(|| engine.trial_report(speaker, &p.original, recipe))
                    .flatten()
            })
            .ok_or(Error::Rule)?;
        if basis != prior || !line.starts_with(&format!("You told me, “{claim}.”")) {
            return Err(Error::Rule);
        }
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        turn.record(
            if recall {
                CreatorGameplayKind::Lead
            } else {
                CreatorGameplayKind::Shared
            },
            if recall {
                "Source of the account"
            } else {
                "Heard the player's account"
            },
            &claim,
            source,
            Some(basis),
        );
        turn.reply = Some(line.to_string());
        return Ok(turn);
    }
    if let Some(turn) = barriers::passage_constraint(&p.original, Some(line), source, recipe) {
        return Ok(turn);
    }
    let personal = p.personal_words.as_ref();
    if let Some(reading) = personal {
        if !recipe.lived_consequences()
            || p.act != Act::Respond
            || line.is_empty()
            || p.division.is_some()
            || p.shown_pose.is_some()
            || p.undertaking.is_some()
            || p.undertaking_basis.is_some()
            || p.followup_to.is_some()
            || p.detail.is_some()
            || p.purpose.is_some()
            || !p.basis.is_empty()
        {
            return Err(Error::Rule);
        }
        if let Some(source) = reading.answering {
            if engine
                .shared_personal_words(audience)
                .is_none_or(|s| s.0 != source)
                && !(recipe.return_signals()
                    && engine
                        .select_shared_words(audience, Some(speaker))
                        .is_some_and(|s| s.0 == source))
            {
                return Err(Error::Rule);
            }
        }
    }
    if let Some(division) = &p.division {
        if !recipe.work_division()
            || p.act != Act::Respond
            || line.is_empty()
            || p.shown_pose.is_some()
            || p.undertaking.is_some()
            || p.undertaking_basis.is_some()
            || p.followup_to.is_some()
            || p.detail.as_deref().is_some_and(|s| !s.is_empty())
            || p.purpose.as_deref().is_some_and(|s| !s.is_empty())
        {
            return Err(Error::Rule);
        }
        return work_division::accept(
            engine,
            state,
            speaker,
            audience,
            division,
            &p.original,
            line,
            source,
            recipe,
        );
    }
    if recipe.report_relay()
        && engine
            .relay_conversation_version(speaker, audience, &p.original, recipe)
            .is_some()
    {
        // A separate untyped beat must not grant a permission, adopt a job or speak for
        // a witness when the player is negotiating delivery of a particular account.
        return Err(Error::Rule);
    }
    if p.shown_pose.is_some()
        && !(recipe.qualified_gestures() && (Engine::bounded_motion_for(&p.original, recipe.qualified_motion_recall()) == p.shown_pose
            || Engine::proposed_path(&p.original) == p.shown_pose
            || Engine::coordinated_gesture(&p.original) == p.shown_pose))
        && !(recipe.positioned_motion() && Engine::proposed_body_gesture(&p.original).as_ref() == p.shown_pose.as_ref())
        && Engine::recorded_pose(&p.original, recipe).is_none()
        && Engine::recorded_player_motion(&p.original, recipe).is_none()
    {
        let motion = if let Some(display) = Engine::paired_display(&p.original)
            .or_else(|| Engine::motion_at_landmark(&p.original))
            .filter(|m| recipe.qualified_gestures() && Some(m) == p.shown_pose.as_ref())
        {
            display
        } else {
            let (_, who, suggestion) = engine.shared_personal_words(audience).ok_or(Error::Rule)?;
            if actor.name != who { return Err(Error::Rule); }
            Engine::suggested_movement(&p.original, &suggestion).ok_or(Error::Rule)?
        };
        let lower = motion.to_lowercase();
        if engine.state.items.keys().any(|item| lower.contains(&item.to_lowercase())) {
            return Err(Error::Rule);
        }
    }
    if p.shown_pose.is_some()
        && (!recipe.observed_action() || shown_pose(text, &p.original, recipe).is_none())
    {
        return Err(Error::Rule);
    }
    if line.is_empty() {
        // The Director may have identified a performed relation even if no
        // generated reply was acceptable. This wire can only preserve that
        // observation. It cannot advance time, set a goal or speak for an NPC.
        if !recipe.independent_motion()
            || p.act != Act::Respond
            || p.undertaking.is_some()
            || p.undertaking_basis.is_some()
            || p.followup_to.is_some()
            || p.detail.as_deref().is_some_and(|s| !s.is_empty())
            || p.purpose.as_deref().is_some_and(|s| !s.is_empty())
        {
            return Err(Error::Rule);
        }
        let motion = shown_pose(text, &p.original, recipe).ok_or(Error::Rule)?;
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.reply = Some(format!("I saw that {motion}."));
        return Ok(turn);
    }
    let first_step = if let Some(id) = p.priority_to {
        let (asked, task, changed) = engine.job_priority_answer(speaker, audience, &p.original).ok_or(Error::Rule)?;
        let exact = line.trim_end_matches('.').strip_prefix("I will ").or_else(|| line.trim_end_matches('.').strip_prefix("I'll "));
        if !changed || asked != id || p.act != Act::Delegate || p.undertaking != Some(Undertaking::Accept)
            || p.followup_to.is_some() || p.purpose.is_some() || p.detail.is_some()
            || p.undertaking_basis.as_deref() != Some(line)
            || exact.is_none_or(|s| !s.eq_ignore_ascii_case(&task)) {
            return Err(Error::Rule);
        }
        Some(task)
    } else {
        None
    };
    let prior_offer = if let Some(id) = p.followup_to {
        let (source, offer, _) = engine
            .current_role_offer(speaker, audience)
            .ok_or(Error::Rule)?;
        if id != source || p.act != Act::Delegate {
            return Err(Error::Rule);
        }
        Some(offer)
    } else {
        None
    };
    let offer = prior_offer.as_ref().map_or_else(
        || p.original.clone(),
        |job| format!("{job} · Revised scope: {}", p.original),
    );
    let purpose = clause(&p.original, p.purpose)?;
    let detail = clause(&p.original, p.detail)?;
    let mut turn = GameplayTurn::recall(&p.original, recipe);
    turn.social_reply = true;
    let (kind, title) = match p.act {
        Act::Respond if personal.is_some_and(|p| p.answering.is_some()) => (
            CreatorGameplayKind::Performed,
            "Answered a witnessed choice",
        ),
        Act::Respond if personal.is_some() => (CreatorGameplayKind::Shared, "In their own words"),
        Act::Respond => (CreatorGameplayKind::Lead, "Scene conversation"),
        Act::Observe => (CreatorGameplayKind::Lead, "Shared observation"),
        Act::Wait => (CreatorGameplayKind::Performed, "Time passed"),
        Act::Delegate if prior_offer.is_some() && p.undertaking.is_none() => {
            (CreatorGameplayKind::Proposed, "Terms still open")
        }
        Act::Delegate => (CreatorGameplayKind::Proposed, "Responsibility offered"),
        Act::Withdraw => (CreatorGameplayKind::GoalAbandoned, "Stepped away"),
        Act::Finish => (CreatorGameplayKind::GoalCompleted, "Episode concluded"),
    };
    // An incidental detail is a contribution to this scene, never a grant of
    // equipment, store credit, custody, skill or access. A speaker owns only
    // their own line; quoted claims do not become independently verified facts.
    if let Some(goal) = &purpose {
        if state
            .goal
            .as_ref()
            .is_none_or(|g| g.title != *goal || g.status != CreatorGoalStatus::Active)
        {
            direction::set_focus(state, goal, source);
            state.set_aside_practical_work();
            state.goal = Some(CreatorGoal {
                title: goal.clone(),
                status: CreatorGoalStatus::Active,
                source,
                action: None,
            });
        }
    }
    if matches!(p.act, Act::Withdraw | Act::Finish) {
        state.set_aside_practical_work();
        if p.act == Act::Finish || purpose.is_none() {
            let name = state
                .goal
                .as_ref()
                .filter(|g| g.status == CreatorGoalStatus::Active)
                .map(|g| g.title.clone())
                .unwrap_or_else(|| p.original.clone());
            state.goal = Some(CreatorGoal {
                title: name,
                status: CreatorGoalStatus::Completed,
                source,
                action: None,
            });
        }
    }
    let dir = state.direction.get_or_insert_with(Default::default);
    dir.source = source;
    dir.decision = match p.act {
        Act::Finish => format!(
            "You chose to end the episode here. {} said “{line}”",
            actor.name
        ),
        Act::Withdraw => format!("You stepped away. {} said “{line}”", actor.name),
        _ => format!("{} said “{line}”", actor.name),
    };
    dir.next = if p.act == Act::Finish {
        String::new()
    } else if line.ends_with('?') {
        line.to_owned()
    } else {
        format!("Decide how to respond to {}.", actor.name)
    };
    let mut basis = personal
        .and_then(|statement| statement.answering)
        .or(p.followup_to)
        .or(p.priority_to);
    if let Some(decision) = p.undertaking {
        if recipe.verified_voice() {
            let quote = p
                .undertaking_basis
                .as_deref()
                .map(str::trim)
                .filter(|q| q.len() >= 4 && line.contains(q))
                .ok_or(Error::Rule)?;
            let tokens = words(quote).collect::<Vec<_>>();
            let first_person = tokens
                .iter()
                .any(|w| matches!(w.as_str(), "i" | "me" | "my" | "mine" | "we" | "us"));
            if !first_person || p.original.to_lowercase().contains(&quote.to_lowercase()) {
                return Err(Error::Rule);
            }
        }

        if !recipe.scene_continuation() {
            return Err(Error::Rule);
        }
        match (p.act, decision) {
            (Act::Delegate, Undertaking::Accept) if first_step.is_some() => {
                let original = state.responsibilities.get_mut(speaker).ok_or(Error::Rule)?;
                original.first_job = Some(Box::new(Responsibility {
                    offer: first_step.ok_or(Error::Rule)?,
                    answer: line.into(),
                    audience: audience.clone(),
                    source,
                    continued_at: None,
                    first_job: None,
                }));
                dir.decision = format!("{} agreed to do this first: “{line}”", actor.name);
                dir.next = format!("The earlier promise is still open: “{}”", original.answer);
            }
            (Act::Delegate, Undertaking::Accept) => {
                if state
                    .responsibilities
                    .get(speaker)
                    .is_some_and(|d| d.continued_at.is_none() && d.offer != offer)
                {
                    return Err(Error::Rule);
                }
                state.responsibilities.insert(
                    speaker.into(),
                    Responsibility {
                        // A qualified acceptance assigns only the work the actor actually voiced.
                        // The earlier, possibly broader request remains reachable via the record.
                        offer: if prior_offer.is_some() {
                            line.into()
                        } else {
                            offer.clone()
                        },
                        answer: line.into(),
                        audience: audience.clone(),
                        source,
                        continued_at: None,
                        first_job: None,
                    },
                );
                dir.decision = format!("{} took responsibility: “{line}”", actor.name);
                dir.next = format!(
                    "You can leave this with {} or ask how they plan to do it.",
                    actor.name
                );
            }
            (Act::Delegate, Undertaking::Decline) => {
                dir.decision = format!("{} declined: “{line}”", actor.name);
            }
            (Act::Wait | Act::Withdraw, Undertaking::Continue) => {
                let duty = state
                    .responsibilities
                    .get_mut(speaker)
                    .and_then(Responsibility::active_mut)
                    .filter(|d| {
                        d.continued_at.is_none()
                            && audience.is_subset(&d.audience)
                            && d.source < source
                    })
                    .ok_or(Error::Rule)?;
                basis = Some(duty.source);
                duty.continued_at = Some(source);
                dir.decision = format!("{} continued the agreed job: “{line}”", actor.name);
                dir.next = format!("The job is with {}. Your next move is yours.", actor.name);
            }
            _ => return Err(Error::Rule),
        }
    }
    let record = if let Some(value) = &detail {
        format!("You introduced “{value}”. {}: {line}", actor.name)
    } else {
        format!("{}: {line}", actor.name)
    };
    if state.open_scenes.len() >= 32 {
        state.open_scenes.remove(0);
    }
    state.open_scenes.push(SceneBeat {
        source,
        act: p.act,
        speaker: speaker.into(),
        audience: audience.clone(),
        location: actor.location.clone(),
        line: line.into(),
        detail,
        purpose,
    });
    turn.record(kind, title, &record, source, basis);
    turn.reply = Some(line.into());
    Ok(turn)
}
