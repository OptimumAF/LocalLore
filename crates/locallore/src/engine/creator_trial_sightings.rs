//! Player reports and actual trial evidence remain separate records.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialSighting {
    pub source: Option<u64>,
    pub title: &'static str,
    pub answers: [String; 2],
    report: Option<String>,
}

struct ComparedReadings<'a> {
    baseline: &'a CreatorGameplayEffect,
    intervention: &'a CreatorGameplayEffect,
    reference: &'a TrialReference,
    role: &'a WorkDivisionView,
}

const NEW_REPORT: &str = "Player reports trial sighting";

fn asks_about_cause(question: &[String]) -> bool {
    let starts_question = question.first().is_some_and(|word| {
        matches!(
            word.as_str(),
            "if" | "would" | "could" | "can" | "did" | "does" | "do" | "what" | "how" | "why"
        )
    });
    let asks_for_proof = question.iter().any(|word| {
        matches!(
            word.as_str(),
            "prove" | "show" | "establish" | "tell" | "know" | "mean" | "why"
        )
    });
    let names_causation = question.iter().any(|word| {
        matches!(
            word.as_str(),
            "because" | "cause" | "caused" | "causing" | "made" | "responsible"
        )
    }) || question
        .windows(2)
        .any(|part| part == ["due", "to"] || part == ["come", "from"]);
    starts_question
        && names_causation
        && !question.windows(3).any(|part| {
            part == ["did", "i", "say"]
                || part == ["did", "i", "tell"]
                || part == ["did", "i", "report"]
        })
        && (asks_for_proof
            || question
                .first()
                .is_some_and(|word| word == "did" || word == "does"))
}

fn causal_answers(
    question: &[String],
    reference: &TrialReference,
    role: &WorkDivisionView,
    shared: bool,
) -> [String; 2] {
    let task = work_terms(&role.player_task);
    let action = task.first().map_or("", String::as_str);
    let action_in_question = match action {
        "draw" => ["draw", "drew", "drawing"],
        "pull" => ["pull", "pulled", "pulling"],
        "tug" => ["tug", "tugged", "tugging"],
        "tilt" => ["tilt", "tilted", "tilting"],
        "press" => ["press", "pressed", "pressing"],
        "turn" => ["turn", "turned", "turning"],
        _ => ["", "", ""],
    };
    let names_the_intervention = |terms: &[String]| {
        terms.iter().any(|term| {
            term.trim_end_matches('s') == reference.target
                || action_in_question.contains(&term.as_str())
        })
    };
    let suspected = question
        .iter()
        .position(|word| word == "because")
        .and_then(|at| question.get(at + 1..))
        .filter(|terms| !terms.iter().any(|word| word == &reference.surface))
        .is_some_and(names_the_intervention)
        || question
            .iter()
            .position(|word| matches!(word.as_str(), "caused" | "made"))
            .is_some_and(|at| names_the_intervention(&question[at.saturating_sub(3)..at]));
    if shared
        && suspected
        && !action.is_empty()
        && !question
            .iter()
            .any(|word| matches!(word.as_str(), "or" | "instead" | "without"))
    {
        let surface = &reference.surface;
        let target = &reference.target;
        [
            format!("That would show movement against the {surface}. Watch once with the {target} untouched. Then {action} it once and compare from the same spot with the rest of the setup unchanged."),
            format!("A sighting alone wouldn’t establish cause. Use the {surface} to watch once without moving the {target}, then {action} it once with everything else kept the same."),
        ]
    } else {
        [
            "That would show a change. To find its cause, compare two checks where only the suspected cause changes.".into(),
            "A sighting alone wouldn’t establish cause. Take a reading before the suspected change, then make just that change and compare from the same place.".into(),
        ]
    }
}

fn report_clause(draft: &str) -> Option<(&str, Option<Vec<String>>)> {
    let text = draft.trim();
    if text.contains(['"', '“', '”', '!', ';']) {
        return None;
    }
    let mut cause_question = None;
    let first = if let Some((first, suffix)) = text.split_once(['.', '\n']) {
        let after = suffix.trim_start_matches('.').trim();
        if !after.is_empty() {
            let ask = normalized(after.strip_suffix('?')?);
            let terms = words(&ask).collect::<Vec<_>>();
            if ask.contains(['.', '?', '\n'])
                || terms
                    .iter()
                    .any(|word| matches!(word.as_str(), "and" | "then" | "afterward"))
            {
                return None;
            }
            if asks_about_cause(&terms) {
                cause_question = Some(terms);
            } else if ![
                "did you see the same",
                "did you see that too",
                "did it look that way to you",
                "could you see the same",
                "was that visible from",
                "what did you see",
            ]
            .iter()
            .any(|lead| ask.starts_with(lead))
            {
                return None;
            }
        }
        first.trim()
    } else {
        text
    };
    if first.contains('?') {
        return None;
    }
    let lower = normalized(first);
    let prefix = [
        "i saw ",
        "i noticed ",
        "i could see ",
        "i observed ",
        "from my angle,",
        "from where i stood,",
    ]
    .iter()
    .find(|lead| lower.starts_with(**lead))?;
    let description = first.get(prefix.len()..)?.trim();
    let words = words(description).collect::<Vec<_>>();
    if first.len() > 150
        || words.iter().any(|word| {
            matches!(
                word.as_str(),
                "if" | "would" | "might" | "pretend" | "suppose" | "because" | "proved"
            )
        })
        || !words.iter().any(|word| {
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
                    | "swayed"
                    | "swing"
                    | "swung"
                    | "cross"
                    | "crossed"
                    | "rise"
                    | "rose"
                    | "fall"
                    | "fell"
                    | "tilt"
                    | "tilted"
            )
        })
        || ![
            " against ",
            " relative to ",
            " compared with ",
            " in relation to ",
        ]
        .iter()
        .any(|relation| lower.contains(relation))
    {
        return None;
    }
    Some((first, cause_question))
}

impl TrialSighting {
    pub(super) fn record(
        self,
        original: &str,
        reply: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> GameplayTurn {
        let mut turn = GameplayTurn::recall(original, recipe);
        turn.social_reply = true;
        let kind = if self.report.is_some() {
            CreatorGameplayKind::Shared
        } else {
            CreatorGameplayKind::Lead
        };
        turn.record(
            kind,
            self.title,
            self.report.as_deref().unwrap_or(reply),
            source,
            self.source,
        );
        turn.reply = Some(reply.to_owned());
        turn
    }

    fn recalled(report: &str, source: u64) -> Self {
        Self {
            source: Some(source),
            title: "Recalls the player’s trial sighting",
            answers: [
                format!(
                    "You told me, “{report}.” I don’t have a separate reading to confirm yours."
                ),
                format!("You said, “{report}.” That’s your view of the trial."),
            ],
            report: None,
        }
    }
}

impl Engine {
    fn latest_coordinated_trial(
        &self,
    ) -> Option<(&AcceptedEvent, &CreatorGameplayEffect, &WorkDivisionView)> {
        self.receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .find_map(|event| {
                if !event.witnesses().contains(&self.seed.player) {
                    return None;
                }
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                let attempt = effect
                    .gameplay
                    .iter()
                    .find(|step| step.title == "Coordinated attempt")?;
                let role = effect
                    .gameplay
                    .iter()
                    .find_map(|step| step.division.as_ref())?;
                Some((event, attempt, role))
            })
    }

    /// Keep both reports scoped to listeners who can know the comparison.
    fn compared_readings(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<ComparedReadings<'_>> {
        let (trial, attempt, role) = self.latest_coordinated_trial()?;
        let reference = role.trial_reference.as_ref()?;
        if sets_aside_reference(&work_terms(&attempt.detail))
            || !trial.witnesses().contains(speaker)
            || !audience.is_subset(trial.witnesses())
        {
            return None;
        }

        let current_scene = || {
            self.receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
                .take_while(|event| {
                    !matches!(event.outcome(), Effect::Moved { actor, .. }
                if actor == &self.seed.player || actor == speaker)
                })
        };
        let shared = |event: &AcceptedEvent| {
            event.witnesses().contains(speaker) && audience.is_subset(event.witnesses())
        };

        let control = current_scene()
            .filter(|event| event.sequence() < trial.sequence())
            .find_map(|event| {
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
                let view = effect
                    .gameplay
                    .iter()
                    .find_map(|entry| entry.division.as_ref())?;
                let (subject, _) = Self::observer_target(&view.player_task, true)?;
                (view.helper == role.helper
                    && view.helper_task == role.helper_task
                    && view.trial_reference.as_ref() == Some(reference))
                .then_some((event, subject))
            })?;
        if !shared(control.0) {
            return None;
        }

        let read = |source, title, before| {
            current_scene()
                .filter(|event| event.sequence() > source && event.sequence() < before)
                .find_map(|event| {
                    let Effect::CreatorDialogue(effect) = event.outcome() else {
                        return None;
                    };
                    let reading = effect
                        .gameplay
                        .iter()
                        .find(|entry| entry.title == title && entry.agreement == Some(source))?;
                    Some((event, reading))
                })
                .filter(|(event, _)| shared(event))
        };
        let (_, no_change) = read(
            control.0.sequence(),
            "Player reports comparison",
            trial.sequence(),
        )?;
        let (_, changed) = read(trial.sequence(), NEW_REPORT, u64::MAX)?;
        let subject = work_terms(control.1);
        let reported = work_terms(&changed.detail);
        if subject.is_empty() || !reported.windows(subject.len()).any(|part| part == subject) {
            return None;
        }

        Some(ComparedReadings {
            baseline: no_change,
            intervention: changed,
            reference,
            role,
        })
    }

    pub(in crate::engine) fn paired_trial_inquiry(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
    ) -> Option<(u64, u64, Vec<String>)> {
        if !asks_about_cause(question)
            || question
                .iter()
                .any(|word| matches!(word.as_str(), "if" | "suppose"))
        {
            return None;
        }
        let ComparedReadings {
            baseline,
            intervention,
            reference,
            role,
        } = self.compared_readings(speaker, audience)?;
        if !question.iter().any(|term| {
            term == &reference.surface
                || term == &reference.target
                || matches!(
                    term.as_str(),
                    "readings" | "sightings" | "checks" | "comparison"
                )
        }) {
            return None;
        }
        let task = work_terms(&role.player_task);
        let verb = task.first()?;
        let readings = format!(
            "Without the {}: “{}.” After you did it: “{}.”",
            verb,
            baseline.detail.trim_end_matches('.'),
            intervention
                .detail
                .strip_prefix("I saw ")
                .unwrap_or(&intervention.detail)
                .trim_end_matches('.')
        );
        Some((baseline.source, intervention.source, vec![
            format!("{readings} That lets us compare what you saw. We'd need to rule out other changes before naming the cause."),
            format!("{readings} Those are your readings. I can’t tell whether that was the only thing that changed."),
        ]))
    }

    /// Discuss what could be passed on without adding a listener, agreeing
    /// to give an account, or recording any new knowledge for the recipient.
    pub(in crate::engine) fn trial_disclosure_advice(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        recipient: &str,
        topic: &[String],
    ) -> Option<(Option<u64>, Option<u64>, Vec<String>)> {
        let recipient = self
            .state
            .actors
            .get(recipient)?
            .name
            .split_whitespace()
            .next()?;
        let trial_topic = topic.iter().any(|word| {
            matches!(
                word.as_str(),
                "check"
                    | "checks"
                    | "trial"
                    | "comparison"
                    | "reading"
                    | "readings"
                    | "sighting"
                    | "findings"
            )
        });
        let readings = self.compared_readings(speaker, audience).filter(|pair| {
            trial_topic
                || topic
                    .iter()
                    .any(|word| word == &pair.reference.surface || word == &pair.reference.target)
                || topic == ["this"]
                || topic == ["that"]
        });
        let Some(ComparedReadings {
            baseline,
            intervention,
            role,
            ..
        }) = readings
        else {
            return trial_topic.then(|| (None, None, vec![
                format!("Before you tell {recipient}, which check do you mean? I can only speak to what I know here."),
                format!("Which reading would you share with {recipient}? I don’t have an account I can vouch for here."),
            ]));
        };
        let name = &self.state.actors.get(speaker)?.name;
        let work = if name == &role.helper {
            Engine::work_completion_line(&role.helper_task, name)
        } else {
            "I was there for the comparison.".into()
        };
        Some((Some(baseline.source), Some(intervention.source), vec![
            format!("Tell {recipient} what you saw in each check and say the readings are yours. {work} We still don’t know what caused the movement."),
            format!("{work} {recipient} can hear the two readings as your account. I’d leave the cause open."),
        ]))
    }

    pub(in crate::engine) fn trial_causal_inquiry(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        question: &[String],
    ) -> Option<(Option<u64>, Vec<String>)> {
        if !asks_about_cause(question) {
            return None;
        }
        let (event, attempt, role) = self.latest_coordinated_trial()?;
        let reference = role.trial_reference.as_ref()?;
        if sets_aside_reference(&work_terms(&attempt.detail)) {
            return None;
        }
        let contemporaneous = !self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|later| later.sequence() > event.sequence())
            .any(|later| {
                matches!(later.outcome(), Effect::Moved { actor, .. }
                if actor == &self.seed.player || actor == speaker)
            });
        let says_subject = question.iter().any(|term| {
            term == &reference.surface || term.trim_end_matches('s') == reference.target
        });
        let visible = event.witnesses().contains(speaker) && audience.is_subset(event.witnesses());
        let report = self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|later| later.sequence() > event.sequence())
            .find(|later| later.witnesses().contains(speaker) && audience.is_subset(later.witnesses())
                && matches!(later.outcome(), Effect::CreatorDialogue(effect) if effect.gameplay.iter()
                    .any(|step| step.title == NEW_REPORT && step.agreement == Some(event.sequence()))));
        let recalls_report = question
            .iter()
            .any(|word| matches!(word.as_str(), "saw" | "sighting" | "report"));
        if !(says_subject || recalls_report && report.is_some()) {
            return None;
        }
        let shared = visible
            && contemporaneous
            && self.fixture_in_current_scene(speaker, std::slice::from_ref(&reference.surface));
        let source = shared.then(|| {
            if recalls_report
                && !question
                    .iter()
                    .any(|word| word == "if" || word == "suppose")
            {
                report.map_or(event.sequence(), AcceptedEvent::sequence)
            } else {
                event.sequence()
            }
        });
        Some((
            source,
            causal_answers(question, reference, role, shared).to_vec(),
        ))
    }

    pub fn trial_sighting(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<TrialSighting> {
        self.checked_trial_sighting(speaker, audience, draft, true, true)
    }

    pub(super) fn checked_trial_sighting(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        name_work: bool,
        require_current_trial: bool,
    ) -> Option<TrialSighting> {
        let actor = self.state.actors.get(speaker)?;
        let player = self.state.actors.get(&self.seed.player)?;
        if !actor.alive
            || !player.alive
            || actor.location != player.location
            || !audience.contains(speaker)
        {
            return None;
        }
        let events = || {
            self.receipts()
                .iter()
                .rev()
                .flat_map(|receipt| receipt.events().iter().rev())
        };
        let reports = || {
            events().filter_map(|event| {
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                let report = effect
                    .gameplay
                    .iter()
                    .find(|step| step.title == NEW_REPORT)?;
                Some((event, report))
            })
        };
        let question = normalized(draft.trim());
        if question.ends_with('?')
            && !question[..question.len() - 1].contains(['.', '?', '!', ';', '\n'])
            && [
                "what did i say i saw",
                "what did i tell you i saw",
                "what did i report seeing",
            ]
            .iter()
            .any(|lead| question.contains(lead))
        {
            let Some((event, report)) = reports().next() else {
                return None;
            };
            if event.witnesses().contains(speaker) && audience.is_subset(event.witnesses()) {
                return Some(TrialSighting::recalled(&report.detail, event.sequence()));
            }
            return Some(TrialSighting {
                source: None,
                title: "Sighting account unavailable",
                answers: [
                    "I don’t have a sighting I can recount to this group.".into(),
                    "Could you tell us what you actually saw?".into(),
                ],
                report: None,
            });
        }

        let (report, cause_question) = report_clause(draft)?;
        // Select the latest attempt before testing the wording, so an old
        // reference cannot be silently retrieved after the player set it aside.
        let (trial, attempt, role) = self.latest_coordinated_trial()?;
        let reference = role.trial_reference.as_ref()?;
        if sets_aside_reference(&work_terms(&attempt.detail))
            || events().take_while(|event| event.sequence() > trial.sequence())
                .any(|event| matches!(event.outcome(), Effect::Moved { actor, .. } if actor == &self.seed.player))
        {
            return None;
        }
        let terms = work_terms(report);
        let names = |label: &str| {
            let label = work_terms(label);
            !label.is_empty() && terms.windows(label.len()).any(|span| span == label)
        };
        let planned_subject = events()
            .find(|event| event.sequence() == reference.proposed_at)
            .and_then(|event| {
                let Effect::CreatorDialogue(effect) = event.outcome() else {
                    return None;
                };
                let earlier = effect
                    .gameplay
                    .iter()
                    .find_map(|step| step.division.as_ref())?;
                let (target, _) = Self::observer_target(&earlier.player_task, true)?;
                Some(target)
            });
        if !names(&reference.surface)
            || !(names(&reference.target) || planned_subject.is_some_and(names))
        {
            return None;
        }
        if require_current_trial
            && self
                .division_for(speaker, audience, true, true)
                .is_some_and(|later| {
                    later.source > trial.sequence()
                        && later.trial_reference.as_ref().is_some_and(|new_reference| {
                            new_reference.surface == reference.surface
                                && new_reference.target == reference.target
                        })
                })
        {
            return Some(TrialSighting {
                source: None,
                title: "Trial sighting needs a source",
                answers: [
                    "Do you mean the earlier attempt or the newer comparison?".into(),
                    "Which check was that from? I don’t want to put your sighting with the wrong trial.".into(),
                ],
                report: None,
            });
        }
        let shared_trial =
            trial.witnesses().contains(speaker) && audience.is_subset(trial.witnesses());
        let source = shared_trial.then_some(trial.sequence());
        let duplicate = reports()
            .take_while(|(event, _)| event.sequence() > trial.sequence())
            .find(|(event, prior)| {
                prior.agreement == source
                    && event.witnesses().contains(speaker)
                    && audience.is_subset(event.witnesses())
                    && prior.detail.eq_ignore_ascii_case(report)
            });
        if let Some(question) = &cause_question {
            let control = shared_trial
                && self.fixture_in_current_scene(speaker, std::slice::from_ref(&reference.surface));
            let answers = causal_answers(question, reference, role, control)
                .map(|line| format!("I'll keep that as your account. {line}"));
            return Some(TrialSighting {
                source: duplicate.map(|(event, _)| event.sequence()).or(source),
                title: if duplicate.is_some() {
                    "What the trial can show"
                } else {
                    NEW_REPORT
                },
                answers,
                report: duplicate.is_none().then(|| report.to_owned()),
            });
        }
        if let Some((event, prior)) = duplicate {
            return Some(TrialSighting::recalled(&prior.detail, event.sequence()));
        }
        let limit = if !trial.witnesses().contains(speaker) {
            "I wasn’t there for the attempt, so I can’t confirm it."
        } else if !shared_trial {
            "I can’t say we share the same reading here."
        } else {
            "I don’t have a separate reading that confirms yours."
        };
        let own_part = if shared_trial && actor.name == role.helper {
            let work = if name_work {
                // The first sentence of this checked attempt is the
                // helper’s performed part. The sentence after it proposes
                // a reference or explains what is still uncertain.
                role.answer.split_inclusive('.').next()?.to_owned()
            } else {
                Self::work_completion_line(&role.helper_task, &role.helper)
            };
            let limit = if name_work { 100 } else { 80 };
            if work.len() <= limit {
                format!("{work} ")
            } else {
                "I can speak for the part I did. ".into()
            }
        } else {
            String::new()
        };
        let acknowledge = if name_work {
            format!(
                "I’ll keep that as your view against the {}.",
                reference.surface
            )
        } else {
            "I hear your account.".into()
        };
        Some(TrialSighting {
            source,
            title: NEW_REPORT,
            answers: [
                format!("You said, “{report}.” {own_part}{limit}"),
                format!("{acknowledge} {own_part}{limit}"),
            ],
            report: Some(report.into()),
        })
    }
}
