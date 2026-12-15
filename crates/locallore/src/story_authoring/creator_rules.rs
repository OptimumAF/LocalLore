use super::{name, safe_text, sized, valid_id};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum CreatorKindV1 {
    Story,
    Character,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorPracticalObjectV1 {
    pub name: String,
    pub affordances: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeper: Option<CreatorKeeperRoleV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_stat: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorFieldInstrumentV1 {
    pub name: String,
    pub mode: CreatorMeasurementModeV1,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    pub limit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_stat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads_stat: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum CreatorMeasurementModeV1 {
    Visual,
    Sound,
    Contact,
    Count,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum CreatorComparisonGateV1 {
    Any,
    Unchanged,
    Inconclusive,
    Difference,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorAdvancementRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beneficiary: Option<CreatorKeeperRoleV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_objects: Vec<String>,
    pub assessment: String,
    pub evidence: String,
    pub instructor: CreatorKeeperRoleV1,
    pub award_stat: String,
    pub marks: i32,
    pub xp: u16,
    pub xp_per_level: u16,
    pub ability: String,
    pub effort_stat: String,
    pub assignment_place: String,
    pub result: String,
    pub invitation: String,
}

/// A later assignment builds on the ability earned in the original course.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorFollowOnRule {
    pub name: String,
    pub keeper: CreatorKeeperRoleV1,
    pub object: String,
    pub place: String,
    pub problem: String,
    pub evidence: String,
    pub limit: String,
    pub independent_result: String,
    pub supervised_result: String,
    pub xp: u16,
}

/// An assignment published after the keeper's commission. The authority and
/// crew can act on the previous disposition when the player reaches their room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorLaterAssignmentRule {
    pub name: String,
    pub crew: Vec<CreatorKeeperRoleV1>,
    pub authority: CreatorKeeperRoleV1,
    pub place: String,
    pub problem: String,
    pub evidence: String,
    pub limit: String,
    pub released_consequence: String,
    pub held_consequence: String,
    pub xp: u16,
}

/// A cast member arrives from their authored starting place at a story tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorTimedArrivalV1 {
    pub actor: CreatorKeeperRoleV1,
    pub at: u16,
    pub destination: String,
}

/// Local dialogue rules reviewed with an immutable manually authored origin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorRulesV1 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timed_arrival_v1: Option<CreatorTimedArrivalV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timed_arrival_v2: Option<CreatorTimedArrivalV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_on: Option<CreatorFollowOnRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub later_assignments: Vec<CreatorLaterAssignmentRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advancement: Option<CreatorAdvancementRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub practical_objects: Vec<CreatorPracticalObjectV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub field_equipment: Vec<CreatorFieldInstrumentV1>,
    pub keyword_book: Vec<CreatorKeywordV1>,
    pub stats: Vec<CreatorStatV1>,
    pub endings: Vec<CreatorEndingV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternate_openings: Vec<CreatorAlternateOpeningV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<CreatorSceneV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_agendas: Option<CreatorSpeakerAgendasV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeper_loan: Option<CreatorKeeperLoanV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorSpeakerAgendasV1 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<CreatorSpeakerAgendaV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supporting: Option<CreatorSpeakerAgendaV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub third: Option<CreatorSpeakerAgendaV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fourth: Option<CreatorSpeakerAgendaV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fifth: Option<CreatorSpeakerAgendaV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sixth: Option<CreatorSpeakerAgendaV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorSpeakerAgendaV1 {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voice_examples: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub want: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakes: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum CreatorKeeperRoleV1 {
    Lead,
    Supporting,
    Third,
    Fourth,
    Fifth,
    Sixth,
}

impl CreatorKeeperRoleV1 {
    pub const ALL: [Self; 6] = [
        Self::Lead,
        Self::Supporting,
        Self::Third,
        Self::Fourth,
        Self::Fifth,
        Self::Sixth,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
}

impl CreatorSpeakerAgendasV1 {
    pub fn get(&self, index: usize) -> Option<&CreatorSpeakerAgendaV1> {
        match index {
            0 => self.lead.as_ref(),
            1 => self.supporting.as_ref(),
            2 => self.third.as_ref(),
            3 => self.fourth.as_ref(),
            4 => self.fifth.as_ref(),
            5 => self.sixth.as_ref(),
            _ => None,
        }
    }
    fn iter(&self) -> impl Iterator<Item = &CreatorSpeakerAgendaV1> {
        CreatorKeeperRoleV1::ALL
            .into_iter()
            .filter_map(|role| self.get(role.index()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorKeeperLoanV1 {
    pub keeper: CreatorKeeperRoleV1,
    pub resource: String,
    pub repair: String,
    pub use_on: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorAlternateOpeningV1 {
    pub id: String,
    pub title: String,
    pub opening: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorSceneV1 {
    pub id: String,
    pub title: String,
    pub text: String,
    pub condition: CreatorEndingConditionV1,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorKeywordV1 {
    /// An empty ID selects the default opening. Unscoped notes apply to all openings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<String>,
    pub id: String,
    pub title: String,
    pub phrases: Vec<String>,
    pub note: String,
}

impl CreatorKeywordV1 {
    pub(crate) fn applies_to(&self, opening_id: &str) -> bool {
        self.opening_id.as_deref().is_none_or(|id| id == opening_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorStatV1 {
    pub id: String,
    pub name: String,
    #[cfg_attr(feature = "host", schemars(schema_with = "stat_number_schema"))]
    pub min: i32,
    #[cfg_attr(feature = "host", schemars(schema_with = "stat_number_schema"))]
    pub max: i32,
    #[cfg_attr(feature = "host", schemars(schema_with = "stat_number_schema"))]
    pub initial: i32,
    pub unit: String,
    pub changes: Vec<CreatorStatChangeV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorStatChangeV1 {
    pub id: String,
    pub phrase: String,
    #[cfg_attr(feature = "host", schemars(schema_with = "stat_number_schema"))]
    pub delta: i32,
    /// When present, only a committed, direct action can apply this change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<CreatorActionCheckV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorActionCheckV1 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_credit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust_witness: Option<CreatorKeeperRoleV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_study: Option<CreatorFieldStudyV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_finding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_comparison: Option<CreatorComparisonGateV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promise: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<CreatorKeeperRoleV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<CreatorEndingConditionV1>,
    pub success: String,
    pub refusal: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorFieldStudyV1 {
    /// Available medium for a voluntary response test, independent of the player's method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_channel: Option<String>,
    pub observable: String,
    pub limit: String,
    pub finding: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum CreatorEndingDecisionV1 {
    WitnessSigns,
    WitnessKeepsPrivate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorEndingV1 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<CreatorEndingDecisionV1>,
    pub id: String,
    pub title: String,
    pub epilogue: String,
    pub min_turns: u16,
    pub phrase: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<CreatorEndingConditionV1>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub struct CreatorEndingConditionV1 {
    pub stat: String,
    pub operator: CreatorEndingOperatorV1,
    #[cfg_attr(feature = "host", schemars(schema_with = "stat_number_schema"))]
    pub value: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "host", derive(schemars::JsonSchema))]
pub enum CreatorEndingOperatorV1 {
    AtLeast,
    AtMost,
    Equals,
}

#[cfg(feature = "host")]
fn stat_number_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "integer", "minimum": -99999, "maximum": 99999 })
}

pub(crate) fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

// In `the next watch` and `your watch`, watch names a shift or object.
// A modal or subject before `watch for` can still introduce an observation.
fn watch_used_as_noun(prefix: &[String]) -> bool {
    let introduces_noun = |word: &str| {
        matches!(
            word,
            "a" | "an"
                | "the"
                | "this"
                | "that"
                | "my"
                | "your"
                | "our"
                | "their"
                | "his"
                | "her"
                | "its"
                | "about"
                | "during"
                | "after"
                | "before"
        )
    };
    match prefix {
        [] => true,
        [.., before, modifier]
            if matches!(
                modifier.as_str(),
                "next"
                    | "last"
                    | "first"
                    | "second"
                    | "previous"
                    | "night"
                    | "day"
                    | "morning"
                    | "evening"
            ) =>
        {
            introduces_noun(before)
        }
        [.., before] => introduces_noun(before),
    }
}

/// A question about what someone looks or listens for may follow a setting clause.
pub(crate) fn asks_about_observation(query: &[String], include_possessives: bool) -> bool {
    query
        .iter()
        .position(|word| matches!(word.as_str(), "what" | "which"))
        .is_some_and(|at| {
            let question = &query[at + 1..];
            question
                .iter()
                .enumerate()
                .any(|(at, word)| match word.as_str() {
                    "watch" => !watch_used_as_noun(&question[..at]),
                    "look" | "notice" | "check" | "compare" | "measure" | "listen" | "examine"
                    | "try" | "test" => true,
                    _ => false,
                })
                && question.iter().any(|word| {
                    matches!(word.as_str(), "you" | "i" | "we")
                        || include_possessives && matches!(word.as_str(), "your" | "my" | "our")
                })
        })
}

pub(crate) fn creator_noun_key(word: &str) -> &str {
    if word.len() > 4 && !word.ends_with("ss") {
        word.strip_suffix('s').unwrap_or(word)
    } else {
        word
    }
}

fn phrase(value: &str) -> bool {
    safe_text(value, 100, 48, false) && words(value).next().is_some()
}

fn unique_ids<'a>(ids: impl IntoIterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    ids.into_iter()
        .all(|id| valid_id(id, 32) && seen.insert(id))
}

impl CreatorRulesV1 {
    pub(crate) fn timed_arrival(&self) -> Option<&CreatorTimedArrivalV1> {
        self.timed_arrival_v2
            .as_ref()
            .or(self.timed_arrival_v1.as_ref())
    }

    pub fn required_cast(&self) -> usize {
        self.stats
            .iter()
            .flat_map(|stat| &stat.changes)
            .flat_map(|change| {
                change
                    .action
                    .iter()
                    .flat_map(|action| [action.speaker, action.trust_witness].into_iter().flatten())
            })
            .chain(self.follow_on.iter().map(|a| a.keeper))
            .chain(
                self.later_assignments
                    .iter()
                    .flat_map(|a| a.crew.iter().copied()),
            )
            .chain(self.advancement.iter().map(|a| a.instructor))
            .chain(self.advancement.iter().filter_map(|a| a.beneficiary))
            .chain(self.keeper_loan.iter().map(|loan| loan.keeper))
            .chain(
                self.timed_arrival()
                    .into_iter()
                    .map(|arrival| arrival.actor),
            )
            .chain(self.practical_objects.iter().filter_map(|tool| tool.keeper))
            .chain(CreatorKeeperRoleV1::ALL.into_iter().filter(|role| {
                self.speaker_agendas
                    .as_ref()
                    .is_some_and(|agendas| agendas.get(role.index()).is_some())
            }))
            .map(|role| role.index() + 1)
            .max()
            .unwrap_or(1)
    }

    fn has_stat_threshold(&self, condition: &CreatorEndingConditionV1) -> bool {
        self.stats.iter().any(|stat| {
            stat.id == condition.stat && (stat.min..=stat.max).contains(&condition.value)
        })
    }

    pub fn image_ids(&self) -> impl Iterator<Item = &str> {
        self.alternate_openings
            .iter()
            .filter_map(|opening| opening.image_id.as_deref())
            .chain(
                self.scenes
                    .iter()
                    .filter_map(|scene| scene.image_id.as_deref()),
            )
    }

    pub fn validate(&self) -> Result<(), String> {
        self.check_rules(false)
    }

    /// Explain the same rejection to a creator without echoing story text.
    pub fn validate_for_creator(&self) -> Result<(), String> {
        self.check_rules(true)
    }

    fn check_rules(&self, explain: bool) -> Result<(), String> {
        let reject = |code: &str, issue: &str| {
            if explain {
                issue.to_owned()
            } else {
                code.to_owned()
            }
        };
        if self.timed_arrival_v1.is_some() && self.timed_arrival_v2.is_some() {
            return Err(reject(
                "InvalidTimedArrival",
                "Choose one timed cast arrival rule.",
            ));
        }
        if self
            .timed_arrival()
            .is_some_and(|arrival| arrival.at == 0 || !name(&arrival.destination))
        {
            return Err(reject(
                "InvalidTimedArrival",
                "A timed cast arrival requires a positive story tick and a destination name.",
            ));
        }
        if let Some(rule) = &self.follow_on {
            let short = [&rule.name, &rule.place, &rule.object];
            let long = [
                &rule.problem,
                &rule.evidence,
                &rule.limit,
                &rule.independent_result,
                &rule.supervised_result,
            ];
            if self.advancement.is_none()
                || !(1..=1000).contains(&rule.xp)
                || short.iter().any(|v| !safe_text(v, 240, 60, false))
                || long.iter().any(|v| !safe_text(v, 640, 200, false))
            {
                return Err(reject(
                    "InvalidFollowOnAssignment",
                    "follow_on requires advancement, 1–1000 XP and valid assignment fields.",
                ));
            }
        }
        if self.later_assignments.len() > 8
            || (!self.later_assignments.is_empty() && self.follow_on.is_none())
        {
            return Err(reject(
                "InvalidAssignmentSequence",
                "later_assignments requires follow_on and allows up to eight assignments.",
            ));
        }
        let mut names: BTreeSet<_> = self
            .follow_on
            .iter()
            .map(|a| a.name.to_lowercase())
            .collect();
        for job in &self.later_assignments {
            let roles: BTreeSet<_> = job.crew.iter().map(|role| role.index()).collect();
            if roles.len() != job.crew.len()
                || !job.crew.contains(&job.authority)
                || !names.insert(job.name.to_lowercase())
                || !(1..=1000).contains(&job.xp)
                || [&job.name, &job.place]
                    .iter()
                    .any(|s| !safe_text(s, 240, 60, false))
                || [
                    &job.problem,
                    &job.evidence,
                    &job.limit,
                    &job.released_consequence,
                    &job.held_consequence,
                ]
                .iter()
                .any(|s| !safe_text(s, 640, 200, false))
            {
                return Err(reject(
                    "InvalidLaterAssignment",
                    "later_assignments has an invalid authority, crew, name, XP or evidence field.",
                ));
            }
        }
        if let Some(a) = &self.advancement {
            let award = self.stats.iter().find(|s| s.id == a.award_stat);
            let effort = self.stats.iter().find(|s| s.id == a.effort_stat);
            let allowed: BTreeSet<_> = self
                .practical_objects
                .iter()
                .map(|t| &t.name)
                .chain(self.field_equipment.iter().map(|t| &t.name))
                .collect();
            if a.evidence_objects.len() > 14
                || a.evidence_objects.iter().collect::<BTreeSet<_>>().len()
                    != a.evidence_objects.len()
                || a.evidence_objects
                    .iter()
                    .any(|name| !allowed.contains(name))
                || a.beneficiary == Some(a.instructor)
                || ![&a.assessment, &a.ability, &a.assignment_place]
                    .iter()
                    .all(|text| safe_text(text, 240, 60, false))
                || ![&a.evidence, &a.result, &a.invitation]
                    .iter()
                    .all(|text| safe_text(text, 600, 200, false))
                || a.award_stat == a.effort_stat
                || !(1..=100).contains(&a.marks)
                || !(1..=1000).contains(&a.xp)
                || !(1..=1000).contains(&a.xp_per_level)
                || !award.is_some_and(|s| s.max.saturating_sub(s.initial) >= a.marks)
                || !effort.is_some_and(|s| s.initial > s.min)
            {
                return Err(reject("InvalidCreatorAdvancement", "advancement has invalid evidence, instructor, stat references or award bounds."));
            }
        }
        let examples = self
            .speaker_agendas
            .iter()
            .flat_map(|roles| roles.iter())
            .map(|role| &role.voice_examples);
        let mut extra = 0;
        for lines in examples {
            if lines.len() > 3 || lines.iter().any(|line| !safe_text(line, 320, 120, false)) {
                return Err(reject("InvalidCreatorRules", "speaker_agendas.voice_examples allows three lines per speaker and up to 120 characters / 320 bytes per line."));
            }
            if !lines.is_empty() {
                extra += serde_json::to_vec(lines)
                    .map_err(|_| "InvalidCreatorRules")?
                    .len()
                    + 18;
            }
        }
        let studies = self
            .stats
            .iter()
            .flat_map(|stat| &stat.changes)
            .filter(|change| {
                change
                    .action
                    .as_ref()
                    .is_some_and(|action| action.field_study.is_some())
            })
            .count();
        if studies > 6
            || sized(
                self,
                8192 + extra
                    + (self.follow_on.iter().count() + self.later_assignments.len()) * 4096
                    + 768 * studies
                    + 720 * self.field_equipment.len()
                    + 680 * self.practical_objects.len(),
            )
            .is_err()
            || self.keyword_book.len() > 12
            || self.stats.len() > 7
            || self.endings.len() > 6
            || self.alternate_openings.len() > 4
            || self.scenes.len() > 6
            || !unique_ids(
                self.keyword_book
                    .iter()
                    .map(|note| note.id.as_str())
                    .chain(self.stats.iter().map(|stat| stat.id.as_str()))
                    .chain(self.endings.iter().map(|ending| ending.id.as_str()))
                    .chain(
                        self.alternate_openings
                            .iter()
                            .map(|opening| opening.id.as_str()),
                    )
                    .chain(self.scenes.iter().map(|scene| scene.id.as_str()))
                    .chain(
                        self.stats
                            .iter()
                            .flat_map(|stat| stat.changes.iter().map(|change| change.id.as_str())),
                    ),
            )
            || !self.image_ids().all(|id| valid_id(id, 32))
        {
            return Err(reject("InvalidCreatorRules", "creator_rules exceeds its size or collection limits, repeats an ID, or references an invalid image ID."));
        }
        for (index, note) in self.keyword_book.iter().enumerate() {
            if !safe_text(&note.note, 240, 240, false) {
                return Err(reject("InvalidCreatorRules", &format!("keyword_book[{index}].note must be a nonempty single line up to 240 characters and 240 bytes.")));
            }
            if note.opening_id.as_deref().is_some_and(|id| {
                !id.is_empty()
                    && !self
                        .alternate_openings
                        .iter()
                        .any(|opening| opening.id == id)
            }) || !safe_text(&note.title, 120, 40, false)
                || !(1..=4).contains(&note.phrases.len())
                || !note.phrases.iter().all(|value| phrase(value))
            {
                return Err(reject("InvalidCreatorRules", "keyword_book requires a title of 1–40 characters, a note of 1–240 bytes and 1–4 valid phrases; check its opening reference."));
            }
        }
        let mut object_names = BTreeSet::new();
        if self.practical_objects.len() > 8
            || self.practical_objects.iter().any(|tool| {
                let mut capabilities = BTreeSet::new();
                !safe_text(&tool.name, 80, 48, false)
                    || !(1..=6).contains(&words(&tool.name).count())
                    || !object_names.insert(words(&tool.name).collect::<Vec<_>>())
                    || !(1..=6).contains(&tool.affordances.len())
                    || tool.affordances.iter().any(|use_| {
                        !safe_text(use_, 80, 32, false)
                            || !(1..=4).contains(&words(use_).count())
                            || !capabilities.insert(words(use_).collect::<Vec<_>>())
                    })
                    || tool
                        .place
                        .as_ref()
                        .is_some_and(|p| !safe_text(p, 256, 64, false))
                    || tool
                        .cost_stat
                        .as_ref()
                        .is_some_and(|id| !self.stats.iter().any(|s| &s.id == id))
            })
        {
            return Err(reject("InvalidCreatorRules", "practical_objects allows eight tools; each needs a unique name and 1–6 unique affordances of 1–4 words / 32 characters / 80 bytes. Check its place and cost stat."));
        }
        let mut instruments = BTreeSet::new();
        if self.field_equipment.len() > 6
            || self.field_equipment.iter().any(|tool| {
                !safe_text(&tool.name, 80, 48, false)
                    || !(1..=6).contains(&words(&tool.name).count())
                    || !instruments.insert(words(&tool.name).collect::<Vec<_>>())
                    || !safe_text(&tool.limit, 280, 160, false)
                    || tool
                        .place
                        .as_ref()
                        .is_some_and(|place| !safe_text(place, 256, 64, false))
                    || tool.reads_stat.as_ref().is_some_and(|id| {
                        tool.mode != CreatorMeasurementModeV1::Count
                            || !self.stats.iter().any(|s| s.id == *id)
                    })
                    || tool
                        .cost_stat
                        .as_ref()
                        .is_some_and(|id| !self.stats.iter().any(|s| s.id == *id))
            })
        {
            return Err(reject("InvalidCreatorRules", "field_equipment requires a unique instrument name, limit and valid cost/reading stat; at most six instruments."));
        }
        let mut names = BTreeSet::new();
        let mut action_phrases = BTreeSet::new();
        let mut observables = BTreeSet::new();
        for (index, stat) in self.stats.iter().enumerate() {
            if !safe_text(&stat.name, 80, 20, false) {
                return Err(reject("InvalidCreatorRules", &format!("stats[{index}].name must be a nonempty single line up to 20 characters and 80 bytes.")));
            }
            if !names.insert(stat.name.to_lowercase())
                || !safe_text(&stat.unit, 24, 6, true)
                || stat.min < -99_999
                || stat.max > 99_999
                || stat.min >= stat.max
                || !(stat.min..=stat.max).contains(&stat.initial)
                || stat.changes.len() > 6
            {
                return Err(reject("InvalidCreatorRules", "stats requires unique names of 1–20 characters, a unit up to six characters, an initial value within bounds and up to six changes."));
            }
            let mut triggers = BTreeSet::new();
            for change in &stat.changes {
                if let Some(action) = &change.action {
                    if action.required_credit.as_deref().is_some_and(|credit| {
                        if credit == "work:any" {
                            return false;
                        }
                        action.speaker.is_none()
                            || !(self.stats.iter().flat_map(|s| &s.changes).any(|c| {
                                c.id == credit.strip_prefix("named:").unwrap_or(credit)
                                    && c.id != change.id
                                    && c.action.is_some()
                            }) || credit.strip_prefix("object:").is_some_and(|name| {
                                self.practical_objects.iter().any(|t| t.name == name)
                            }) || (credit == "loan:return" && self.keeper_loan.is_some()))
                    }) {
                        return Err(reject("InvalidCreatorRules", "stats.changes.action.required_credit must refer to an existing and distinct action, object or valid loan."));
                    }
                    if action.trust_witness.is_some()
                        && (action.speaker.is_none() || action.trust_witness == action.speaker)
                    {
                        return Err(reject(
                            "InvalidCreatorRules",
                            "stats.changes.action.trust_witness must differ from the speaker.",
                        ));
                    }
                    if !action_phrases.insert(
                        words(&change.phrase)
                            .filter(|word| !matches!(word.as_str(), "the" | "a" | "an"))
                            .collect::<Vec<_>>(),
                    ) || action
                        .promise
                        .as_deref()
                        .is_some_and(|text| !safe_text(text, 320, 200, false))
                        || action.field_study.as_ref().is_some_and(|study| {
                            !safe_text(&study.observable, 80, 50, false)
                                || study.response_channel.as_ref().is_some_and(|channel| {
                                    !safe_text(channel, 80, 50, false)
                                        || !(1..=6).contains(&words(channel).count())
                                })
                                || !observables.insert(words(&study.observable).collect::<Vec<_>>())
                                || !(1..=6).contains(&words(&study.observable).count())
                                || !safe_text(&study.limit, 320, 180, false)
                                || !safe_text(&study.finding, 320, 180, false)
                        })
                        || action.required_finding.as_ref().is_some_and(|id| {
                            *id == change.id
                                || !self.stats.iter().flat_map(|s| &s.changes).any(|c| {
                                    &c.id == id
                                        && c.action
                                            .as_ref()
                                            .is_some_and(|a| a.field_study.is_some())
                                })
                        })
                        || !safe_text(&action.success, 360, 240, false)
                        || !safe_text(&action.refusal, 360, 240, false)
                        || action
                            .condition
                            .as_ref()
                            .is_some_and(|c| !self.has_stat_threshold(c))
                    {
                        return Err(reject("InvalidCreatorRules", "stats.changes.action has an invalid or repeated action phrase, evidence field, study or promise."));
                    }
                }
                if !phrase(&change.phrase)
                    || !triggers.insert(words(&change.phrase).collect::<Vec<_>>())
                    || change.delta == 0
                        && change
                            .action
                            .as_ref()
                            .is_none_or(|check| check.field_study.is_none())
                    || !(-99_999..=99_999).contains(&change.delta)
                {
                    return Err(reject("InvalidCreatorRules", "stats.changes needs a unique phrase, valid change and a reachable threshold."));
                }
            }
        }
        for (index, ending) in self.endings.iter().enumerate() {
            if !safe_text(&ending.epilogue, 512, 400, false) {
                return Err(reject(
                    "InvalidCreatorRules",
                    &format!(
                        "endings[{index}].epilogue allows 1–400 characters and up to 512 bytes."
                    ),
                ));
            }
            if ending
                .hint
                .as_ref()
                .is_some_and(|hint| !safe_text(hint, 320, 160, false))
            {
                return Err(reject(
                    "InvalidCreatorRules",
                    &format!("endings[{index}].hint allows 1–160 characters and up to 320 bytes."),
                ));
            }
            if let Some(condition) = &ending.condition {
                let Some(stat) = self.stats.iter().find(|stat| stat.id == condition.stat) else {
                    let field = format!("endings[{index}].condition.stat");
                    let missing = if valid_id(&condition.stat, 32) {
                        format!(" refers to missing stat '{}'.", condition.stat)
                    } else {
                        " must refer to a stat ID defined in this title.".to_owned()
                    };
                    let guidance = if self.stats.is_empty() {
                        "Create a stat in Studio first or remove this condition.".to_owned()
                    } else {
                        let choices = self
                            .stats
                            .iter()
                            .map(|stat| format!("{} ({})", stat.name, stat.id))
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("Choose an existing stat: {choices}.")
                    };
                    return Err(reject(
                        "InvalidCreatorRules",
                        &format!("{field}{missing} {guidance}"),
                    ));
                };
                if !(stat.min..=stat.max).contains(&condition.value) {
                    return Err(reject("InvalidCreatorRules", &format!(
                        "endings[{index}].condition.value is {}. Choose a value from {} to {} for {} ({}).",
                        condition.value, stat.min, stat.max, stat.name, stat.id
                    )));
                }
            }
            if !safe_text(&ending.title, 120, 40, false)
                || !(1..=100).contains(&ending.min_turns)
                || !(phrase(&ending.phrase)
                    || ending.phrase.is_empty()
                        && (ending.condition.is_some() || ending.decision.is_some()))
                || (ending.decision.is_some() && !ending.phrase.is_empty())
            {
                return Err(reject("InvalidCreatorRules", "endings requires a title up to 40 characters, an epilogue up to 400 characters / 512 bytes, a hint up to 160 characters / 320 bytes and a valid trigger."));
            }
        }
        if self.alternate_openings.iter().any(|opening| {
            !safe_text(&opening.title, 120, 40, false)
                || !safe_text(&opening.opening, 512, 400, false)
        }) || self.scenes.iter().any(|scene| {
            !safe_text(&scene.title, 120, 40, false)
                || !safe_text(&scene.text, 512, 400, false)
                || !self.has_stat_threshold(&scene.condition)
        }) {
            return Err(reject("InvalidCreatorRules", "alternate_openings or scenes has an invalid title, opening text or stat threshold."));
        }
        if let Some(agendas) = &self.speaker_agendas {
            if agendas.iter().next().is_none()
                || agendas.iter().any(|agenda| {
                    (agenda.want.is_none()
                        && agenda.stakes.is_none()
                        && agenda.voice_examples.is_empty())
                        || agenda
                            .want
                            .iter()
                            .chain(&agenda.stakes)
                            .any(|text| !safe_text(text, 320, 160, false))
                })
            {
                return Err(reject("InvalidCreatorRules", "speaker_agendas needs at least one motive, stake or voice example for each declared role. Motives and stakes allow up to 160 characters / 320 bytes."));
            }
        }
        if let Some(loan) = &self.keeper_loan {
            let subject = |name: &str| {
                words(name)
                    .last()
                    .map(|word| creator_noun_key(&word).to_owned())
            };
            if [&loan.resource, &loan.repair, &loan.use_on]
                .iter()
                .any(|label| !phrase(label))
            {
                return Err(reject(
                    "InvalidCreatorRules",
                    "keeper_loan needs a short phrase for the resource, repair and target.",
                ));
            }
            let resource = subject(&loan.resource);
            if resource == subject(&loan.repair) || resource == subject(&loan.use_on) {
                return Err(reject("InvalidCreatorRules", "keeper_loan.resource must refer to a different object from the repair and target."));
            }
        }
        Ok(())
    }
}
