use super::creator_gameplay::{
    coordination::{CreatorPlacement, Focus},
    practice::CreatorPractice,
    CreatorAgreement, CreatorCustody, CreatorGameplayEffect, CreatorGoal, CreatorInputKind,
    CreatorWorkRecord, GameplayTurn,
};
use super::*;
use crate::story_authoring::{
    words, CreatorEndingConditionV1, CreatorEndingOperatorV1, CreatorRulesV1,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorState {
    pub turns: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<super::creator_gameplay::direction::Direction>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub open_scenes: Vec<super::creator_gameplay::open_episode::SceneBeat>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub responsibilities: BTreeMap<String, super::creator_gameplay::open_episode::Responsibility>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watch: Option<super::creator_gameplay::watch::Watch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow_on: Option<super::creator_gameplay::follow_on::FollowOn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advancement: Option<super::creator_gameplay::advancement::Advancement>,
    #[serde(skip)]
    pub(super) completed_actions: BTreeSet<String>,
    #[serde(skip)]
    pub(super) pending_actions: BTreeMap<u64, String>,
    #[serde(skip)]
    pub(super) studies: super::creator_gameplay::field_studies::FieldNotebook,
    #[serde(skip)]
    pub(super) field_comparisons: super::creator_gameplay::field_comparison::Notebook,
    #[serde(skip)]
    pub(super) comparisons: super::creator_gameplay::comparison::ComparisonNotebook,
    #[serde(skip)]
    pub(super) practical: super::creator_gameplay::practical::Notebook,
    pub stats: Vec<CreatorStatValue>,
    pub notes: Vec<CreatorNoteValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ending: Option<CreatorEndingValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agreements: Vec<CreatorAgreement>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custody: Vec<CreatorCustody>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<CreatorGoal>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<CreatorSceneValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub work: Vec<CreatorWorkRecord>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub placements: Vec<CreatorPlacement>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub practice: Vec<CreatorPractice>,
    #[serde(skip)]
    pub(super) focus: BTreeMap<String, Focus>,
    #[serde(skip)]
    pub(super) arrangements: Vec<super::creator_gameplay::arrangement::Arrangement>,
    #[serde(skip)]
    pub(super) correspondence: Option<super::creator_gameplay::correspondence::Exchange>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorStatValue {
    pub id: String,
    pub name: String,
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorEndingValue {
    pub id: String,
    pub title: String,
    pub epilogue: String,
    pub source: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorSceneValue {
    pub id: String,
    pub title: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_id: Option<String>,
    pub source: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorDialogueEffects {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub comparison: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub practical: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_action: Option<String>,
    pub source: u64,
    pub notes: Vec<CreatorNoteMatch>,
    pub stats: Vec<CreatorStatEffect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ending: Option<CreatorEndingValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_kind: Option<CreatorInputKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gameplay_version: Option<u16>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gameplay: Vec<CreatorGameplayEffect>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<CreatorSceneValue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorNoteValue {
    pub id: String,
    pub title: String,
    pub note: String,
    pub source: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorNoteMatch {
    pub id: String,
    pub title: String,
    pub phrase: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorStatEffect {
    pub id: String,
    pub name: String,
    pub previous: i32,
    pub value: i32,
    pub phrase: String,
}

impl CreatorState {
    pub(super) fn new(rules: Option<&CreatorRulesV1>) -> Self {
        Self {
            turns: 0,
            watch: None,
            follow_on: None,
            advancement: rules
                .and_then(|r| r.advancement.as_ref())
                .map(super::creator_gameplay::advancement::Advancement::new),
            direction: None,
            open_scenes: Vec::new(),
            responsibilities: BTreeMap::new(),
            completed_actions: BTreeSet::new(),
            pending_actions: BTreeMap::new(),
            studies: Default::default(),
            field_comparisons: Default::default(),
            comparisons: Default::default(),
            practical: Default::default(),
            stats: rules
                .into_iter()
                .flat_map(|rules| &rules.stats)
                .map(|stat| CreatorStatValue {
                    id: stat.id.clone(),
                    name: stat.name.clone(),
                    value: stat.initial,
                    min: stat.min,
                    max: stat.max,
                    unit: stat.unit.clone(),
                    source: None,
                })
                .collect(),
            notes: vec![],
            ending: None,
            agreements: vec![],
            custody: vec![],
            goal: None,
            scenes: vec![],
            work: vec![],
            placements: vec![],
            practice: vec![],
            focus: BTreeMap::new(),
            arrangements: vec![],
            correspondence: None,
        }
    }

    /// Called on a staged projection, after the engine has accepted the speaker,
    /// listener, and utterance. A retry reuses the original accepted receipt.
    pub(super) fn apply(
        &mut self,
        rules: Option<&CreatorRulesV1>,
        text: &str,
        source: u64,
        gameplay: Option<&GameplayTurn>,
        recipe: CreatorRecipe,
        opening_id: &str,
    ) -> Result<(CreatorDialogueEffects, Vec<String>), Error> {
        if self.ending.is_some() && gameplay.is_none() {
            return Err(Error::Rule);
        }
        self.turns = self.turns.checked_add(1).ok_or(Error::TooLarge)?;
        let input: Vec<_> = words(text).collect();
        let matches = |input: &[String], phrase: &str| {
            let pattern: Vec<_> = words(phrase).collect();
            !pattern.is_empty() && input.windows(pattern.len()).any(|window| window == pattern)
        };

        let mut effects = CreatorDialogueEffects {
            comparison: gameplay.is_some_and(|turn| turn.comparison),
            practical: gameplay.is_some_and(|turn| turn.practical),
            checked_action: gameplay.and_then(|turn| turn.checked_change.clone()),
            source,
            notes: vec![],
            stats: vec![],
            ending: None,
            input_kind: gameplay.map(|turn| turn.input_kind),
            gameplay_version: gameplay.and_then(|_| recipe.version()),
            gameplay: gameplay.map_or_else(Vec::new, |turn| turn.effects.clone()),
            scenes: vec![],
        };
        if let Some(id) = gameplay.and_then(|turn| turn.sample_cost.as_ref()) {
            let stat = self
                .stats
                .iter_mut()
                .find(|s| s.id == *id && s.value > s.min)
                .ok_or(Error::Rule)?;
            let previous = stat.value;
            stat.value -= 1;
            stat.source = Some(source);
            effects.stats.push(CreatorStatEffect {
                id: id.clone(),
                name: stat.name.clone(),
                previous,
                value: stat.value,
                phrase: if gameplay.is_some_and(|turn| turn.practical) {
                    "Practical use"
                } else {
                    "Comparison reading"
                }
                .into(),
            });
        }
        if let Some((id, delta, reason)) = gameplay.and_then(|t| t.course_delta.as_ref()) {
            let stat = self
                .stats
                .iter_mut()
                .find(|s| s.id == *id)
                .ok_or(Error::Rule)?;
            let previous = stat.value;
            stat.value = (stat.value + delta).clamp(stat.min, stat.max);
            stat.source = Some(source);
            effects.stats.push(CreatorStatEffect {
                id: id.clone(),
                name: stat.name.clone(),
                previous,
                value: stat.value,
                phrase: reason.clone(),
            });
        }
        let mut lines = vec![];
        let Some(rules) = rules else {
            return Ok((effects, lines));
        };
        for note in rules.keyword_book.iter().filter(|note| {
            note.applies_to(opening_id) && !gameplay.is_some_and(|turn| turn.read_only)
        }) {
            if let Some(phrase) = note.phrases.iter().find(|phrase| matches(&input, phrase)) {
                effects.notes.push(CreatorNoteMatch {
                    id: note.id.clone(),
                    title: note.title.clone(),
                    phrase: phrase.clone(),
                });
                lines.push(note.note.clone());
                if !self.notes.iter().any(|earned| earned.id == note.id) {
                    self.notes.push(CreatorNoteValue {
                        id: note.id.clone(),
                        title: note.title.clone(),
                        note: note.note.clone(),
                        source,
                    });
                }
                if lines.len() == 3 {
                    break;
                }
            }
        }
        let quiet_rules = gameplay.is_some_and(|turn| turn.quiet_rules);
        let accepted_action = gameplay
            .and_then(GameplayTurn::action_text)
            .map(|text| words(text).collect::<Vec<_>>());
        for (stat, definition) in self
            .stats
            .iter_mut()
            .zip(&rules.stats)
            .filter(|_| !quiet_rules)
        {
            if let Some(change) = definition.changes.iter().find(|change| {
                if change.action.is_some() {
                    return gameplay
                        .is_some_and(|turn| turn.checked_change.as_deref() == Some(&change.id));
                }
                if gameplay.is_some_and(|turn| turn.checked_change.is_some()) {
                    return false;
                }
                let action_phrase = super::creator_gameplay::action_trigger(&change.phrase, recipe);
                if recipe.first() {
                    matches(&input, &change.phrase)
                        && (gameplay.is_none_or(|turn| turn.ending_text.is_some())
                            || !action_phrase)
                } else if gameplay.is_some() && action_phrase {
                    accepted_action
                        .as_ref()
                        .is_some_and(|action| matches(action, &change.phrase))
                        || gameplay.is_some_and(|turn| turn.fulfills_ending_phrase(&change.phrase))
                } else {
                    matches(&input, &change.phrase)
                }
            }) {
                let value = (stat.value + change.delta).clamp(stat.min, stat.max);
                if value != stat.value {
                    effects.stats.push(CreatorStatEffect {
                        id: stat.id.clone(),
                        name: stat.name.clone(),
                        previous: stat.value,
                        value,
                        phrase: change.phrase.clone(),
                    });
                    if change.action.is_some() {
                        self.completed_actions.insert(change.id.clone());
                    }
                    stat.value = value;
                    stat.source = Some(source);
                }
            }
        }
        if gameplay.is_some() && !quiet_rules {
            for scene in &rules.scenes {
                if condition_met(&self.stats, &scene.condition)
                    && !self.scenes.iter().any(|seen| seen.id == scene.id)
                {
                    let value = CreatorSceneValue {
                        id: scene.id.clone(),
                        title: scene.title.clone(),
                        text: scene.text.clone(),
                        image_id: scene.image_id.clone(),
                        source,
                    };
                    effects.scenes.push(value.clone());
                    self.scenes.push(value);
                }
            }
        }
        let eligibility = match gameplay {
            Some(turn) => turn
                .ending_text
                .as_ref()
                .map(|text| words(text).collect::<Vec<_>>()),
            None => Some(input.clone()),
        };
        let ending = rules.endings.iter().find(|ending| {
            if self.ending.is_some()
                || self.turns < ending.min_turns
                || ending
                    .condition
                    .as_ref()
                    .is_some_and(|guard| !condition_met(&self.stats, guard))
            {
                return false;
            }
            if let Some(required) = ending.decision {
                // This is emitted only by the witness who actually disposed of an offered account.
                return gameplay.is_some_and(|turn| turn.ending_decision == Some(required));
            }
            // A threshold reached in a supervised assignment can stay true
            // through many later conversations. Don't treat incidental speech
            // as closing the course. Either order of the two decisions works.
            if recipe.course_closure() && ending.phrase.is_empty() {
                if let (Some(course), Some(condition)) = (&self.advancement, &ending.condition) {
                    if course.effort_stat == condition.stat && course.performance_source.is_some() {
                        let signed_off = course.invitation_answer.is_some()
                            && (course.performance_source == Some(source)
                                || course.invitation_source == Some(source));
                        let finish = !text.contains('?')
                            && eligibility.as_ref().is_some_and(|words| ends_course(words));
                        let new_cost = course.performance_source != Some(source)
                            && effects.stats.iter().any(|s| {
                                s.id == condition.stat && s.value != s.previous
                            });
                        return signed_off || finish || new_cost;
                    }
                }
            }
            eligibility.as_ref().is_some_and(|eligible| {
                ending.phrase.is_empty()
                    || matches(eligible, &ending.phrase)
                        && (gameplay.is_none()
                            || recipe.first()
                            || !super::creator_gameplay::action_trigger(&ending.phrase, recipe)
                            || accepted_action.is_some())
                    || gameplay.is_some_and(|turn| turn.fulfills_ending_phrase(&ending.phrase))
            })
        });
        if let Some(ending) = ending {
            let outcome = CreatorEndingValue {
                id: ending.id.clone(),
                title: ending.title.clone(),
                epilogue: ending.epilogue.clone(),
                source,
            };
            effects.ending = Some(outcome.clone());
            self.ending = Some(outcome);
        }
        Ok((effects, lines))
    }
}

pub(super) fn ends_course(eligible: &[String]) -> bool {
    let phrase = eligible.join(" ");
    let Some(object) = [
        "i end ",
        "i finish ",
        "i close ",
        "i wrap up ",
        "let s end ",
    ]
    .iter()
    .find_map(|verb| phrase.strip_prefix(verb)) else {
        return false;
    };
    let object = object
        .strip_suffix(" here")
        .or_else(|| object.strip_suffix(" now"))
        .unwrap_or(object);
    let object = object
        .strip_prefix("the ")
        .or_else(|| object.strip_prefix("this "))
        .unwrap_or(object);
    matches!(
        object,
        "show" | "performance" | "episode" | "story" | "term" | "session" | "assignment" | "course"
    )
}

pub(super) fn condition_met(
    stats: &[CreatorStatValue],
    condition: &CreatorEndingConditionV1,
) -> bool {
    stats.iter().any(|stat| {
        stat.id == condition.stat
            && match condition.operator {
                CreatorEndingOperatorV1::AtLeast => stat.value >= condition.value,
                CreatorEndingOperatorV1::AtMost => stat.value <= condition.value,
                CreatorEndingOperatorV1::Equals => stat.value == condition.value,
            }
    })
}
