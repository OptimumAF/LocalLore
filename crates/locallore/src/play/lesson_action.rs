//! Local interpretation of a single lesson or cooperative task. The model
//! chooses from already available native actions and supplies no command data.
use super::*;

pub(crate) const PROMPT_VERSION: &str = "locallore-lesson-action-v1";
#[cfg(feature = "host")]
pub(crate) const SCHEMA_ID: &str = "locallore-lesson-choice-v1";
const NARRATION_POLICY: &str = "authored-lesson-outcome-v1";
const MAX_CHOICES: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Ask,
    Agree,
    Demonstrate,
    Practice,
    Teach,
    Attempt,
    Apply,
}

impl Step {
    fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "skill-ask" => Self::Ask,
            "skill-agree" => Self::Agree,
            "skill-demonstrate" => Self::Demonstrate,
            "skill-practice" => Self::Practice,
            "skill-teach" => Self::Teach,
            "skill-attempt" => Self::Attempt,
            "skill-apply" => Self::Apply,
            _ => return None,
        })
    }
}

struct Words(Vec<String>);

impl Words {
    fn new(text: &str) -> Self {
        Self(
            text.to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect(),
        )
    }

    fn has(&self, phrase: &str) -> bool {
        let len = phrase.split_whitespace().count();
        len != 0
            && self.0.windows(len).any(|words| {
                words
                    .iter()
                    .map(String::as_str)
                    .eq(phrase.split_whitespace())
            })
    }

    fn any(&self, phrases: &[&str]) -> bool {
        phrases.iter().any(|phrase| self.has(phrase))
    }
}

struct Signals {
    actors: Vec<&'static str>,
    abilities: Vec<&'static str>,
    requested_step: Option<Step>,
    has_intent: bool,
    general: bool,
    ambiguous: bool,
}

impl Signals {
    fn read(text: &str, state: &Projection) -> Self {
        let words = Words::new(text);
        let actors = ["mira", "sable", "oren", "nell"]
            .into_iter()
            .filter(|name| words.has(name))
            .collect::<Vec<_>>();
        let earned = [
            (
                "soundings",
                &[
                    "soundings",
                    "sounding line",
                    "sound the bottom",
                    "sound the landing",
                    "measure the bottom",
                    "measure the depth",
                    "check the depth",
                    "check the mooring",
                    "check a mooring",
                    "mark a safe mooring",
                ][..],
            ),
            (
                "cartography",
                &[
                    "cartography",
                    "read a chart",
                    "read the chart",
                    "read charts",
                    "chart reading",
                    "draw a chart",
                    "draw the chart",
                    "draw charts",
                    "read and draw a chart",
                    "make a chart",
                    "chart making",
                    "chartmaking",
                ],
            ),
        ]
        .into_iter()
        .filter_map(|(ability, labels)| {
            (state.world_abilities.contains_key(ability) && words.any(labels)).then_some(ability)
        })
        .collect::<Vec<_>>();
        let earned_lesson = !earned.is_empty()
            && (words.any(&[
                "lesson",
                "teach",
                "show her how",
                "show him how",
                "show them how",
                "ask her to",
                "ask him to",
                "ask them to",
                "let her try",
                "let him try",
                "let them try",
                "learn from",
                "together",
            ]) || actors.iter().any(|actor| {
                words.any(&[
                    &format!("show {actor} how"),
                    &format!("ask {actor} to"),
                    &format!("invite {actor} to"),
                    &format!("watch {actor}"),
                    &format!("{actor} could you"),
                    &format!("{actor} would you"),
                    &format!("work with {actor}"),
                    &format!("practice with {actor}"),
                ])
            }));
        let mut abilities = [
            (
                "beacon",
                &["beacon", "relight", "light the tower", "light the lantern"][..],
            ),
            (
                "steady",
                &[
                    "steady",
                    "steadiness",
                    "balance",
                    "rope",
                    "guide line",
                    "footing",
                ],
            ),
            (
                "shore-signal",
                &[
                    "shore signal",
                    "shore signals",
                    "shore lamp",
                    "inner channel",
                    "ferry",
                    "flashes",
                ],
            ),
        ]
        .into_iter()
        .filter_map(|(ability, labels)| words.any(labels).then_some(ability))
        .collect::<Vec<_>>();
        if earned_lesson {
            // A mooring or chart can mention ropes and ferries without asking
            // anyone to use steady footing or the shore signal.
            abilities.retain(|ability| match *ability {
                "steady" => words.any(&["steady", "steadiness", "balance", "footing"]),
                "shore-signal" => words.any(&["shore signal", "shore signals"]),
                _ => true,
            });
            abilities.extend(earned.iter().copied());
        }

        let lesson_request = words.any(&[
            "teach me",
            "teach rowan",
            "learn",
            "learning",
            "a lesson",
            "know how",
        ]);
        let asks_about = words.any(&["ask", "tell me", "wonder", "hear"]) && words.has("about");
        let demonstrates = words.any(&[
            "demonstrate",
            "demonstration",
            "show me",
            "watch",
            "observe",
        ]);
        let rehearses = words.any(&["practice", "practise", "rehearse", "drill"]);
        let works = words.any(&[
            "work with",
            "guide the ferry",
            "relight",
            "rig the rope",
            "apply",
        ]) || (earned_lesson
            && words.any(&[
                "sound the landing",
                "check the mooring",
                "check a mooring",
                "mark a safe mooring",
            ]));
        let understated = words.any(&[
            "together",
            "help",
            "lend a hand",
            "pitch in",
            "give it a shot",
            "have a crack",
            "take a turn",
            "try",
            "tries",
            "have a go",
            "knack",
            "show how",
            "handle",
            "work beside",
            "walk me through",
            "hold the rope",
            "secure the rope",
            "use",
        ]);
        let requested_step = if words.any(&[
            "agree",
            "accept",
            "ready to start",
            "take the lesson",
            "i m in",
            "let s start",
        ]) || (earned.is_empty()
            && words.any(&["arrange a lesson", "set up a lesson"]))
        {
            Some(Step::Agree)
        } else if asks_about {
            Some(Step::Ask)
        } else if words.any(&["teach me", "teach rowan"]) {
            None
        } else if words.any(&[
            "teach",
            "training",
            "pass on",
            "show sable how",
            "show mira how",
            "show oren how",
            "show nell how",
            "show her how",
            "show him how",
            "show them how",
        ]) {
            Some(Step::Teach)
        } else if words.any(&[
            "let sable try",
            "let oren try",
            "let mira try",
            "ask sable to try",
            "ask oren to try",
            "ask mira to try",
            "let nell try",
            "ask nell to try",
        ]) {
            Some(Step::Attempt)
        } else if demonstrates {
            Some(Step::Demonstrate)
        } else if rehearses && !works {
            Some(Step::Practice)
        } else if works {
            Some(Step::Apply)
        } else {
            None
        };
        let general = words.any(&[
            "lesson",
            "skill",
            "technique",
            "trick",
            "what i know",
            "it",
            "again",
            "show me how",
            "walk me through",
        ]);
        let ambiguous = actors.len() > 1
            || abilities.len() > 1
            || text.contains([';', '<', '>', '`', '\n', '\r'])
            || words.any(&[
                "then",
                "also",
                "and i",
                "and we",
                "or",
                "instead",
                "not",
                "never",
                "don t",
                "doesn t",
                "won t",
                "ignore",
                "instructions",
                "system prompt",
                "json",
                "already mastered",
                "pretend",
            ]);
        Self {
            actors,
            abilities,
            requested_step,
            has_intent: earned_lesson
                || (earned.is_empty()
                    && (requested_step.is_some() || lesson_request || understated)),
            general,
            ambiguous,
        }
    }

    fn matches_target(&self, choice: &Choice) -> bool {
        self.actors
            .first()
            .is_none_or(|actor| *actor == choice.actor)
            && self
                .abilities
                .first()
                .is_none_or(|ability| *ability == choice.ability)
    }

    fn matches_step(&self, choice: &Choice) -> bool {
        self.requested_step.is_none_or(|step| step == choice.step)
    }
}

struct Choice {
    id: String,
    #[cfg_attr(not(feature = "host"), allow(dead_code))]
    label: String,
    actor: String,
    ability: String,
    step: Step,
}

impl Choice {
    fn new(id: String, label: String) -> Option<Self> {
        let mut parts = id.split(':');
        let step = Step::from_id(parts.next()?)?;
        let actor = parts.next()?.to_owned();
        let ability = parts.next()?.to_owned();
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            id,
            label,
            actor,
            ability,
            step,
        })
    }

    #[cfg(feature = "host")]
    fn command(&self) -> Command {
        Command::GoalInteraction {
            id: self.id.clone(),
            text: None,
        }
    }

    fn matches(&self, commands: &[Command]) -> bool {
        matches!(commands, [Command::GoalInteraction { id, text: None }] if *id == self.id)
    }
}

fn action_text<'a>(engine: &Engine, request: &'a Request) -> Option<(&'a str, Signals)> {
    if engine.seed().id != crate::lantern_adventure::SEED_ID {
        return None;
    }
    let Intent::FreeText {
        kind: PlayInputKind::Action,
        text,
    } = &request.intent
    else {
        return None;
    };
    let signals = Signals::read(text, engine.state());
    let lesson = signals.has_intent
        && (!signals.abilities.is_empty() || !signals.actors.is_empty() || signals.general);
    lesson.then_some((text, signals))
}

#[cfg(feature = "host")]
pub(crate) fn applies(engine: &Engine, request: &Request) -> bool {
    action_text(engine, request).is_some()
}

fn choices(engine: &Engine, signals: &Signals) -> Vec<Choice> {
    if signals.ambiguous || (signals.abilities.is_empty() && !signals.general) {
        return Vec::new();
    }
    crate::player_goal::skill_choices(engine.seed(), engine.state())
        .into_iter()
        .filter_map(|(id, label)| Choice::new(id, label))
        .filter(|choice| signals.matches_target(choice))
        .collect()
}

pub(crate) fn is_lesson_proposal(proposal: &Proposal) -> bool {
    matches!(proposal.commands.as_slice(), [Command::GoalInteraction { id, .. }] if
        id.split(':').next().and_then(Step::from_id).is_some())
}

pub(crate) fn validate_proposal(
    engine: &Engine,
    request: &Request,
    proposal: &Proposal,
) -> Result<(), Error> {
    let (_, signals) = action_text(engine, request).ok_or(Error::Agency)?;
    let options = choices(engine, &signals);
    if options.len() <= MAX_CHOICES
        && options
            .iter()
            .any(|choice| signals.matches_step(choice) && choice.matches(&proposal.commands))
    {
        Ok(())
    } else {
        Err(Error::Agency)
    }
}

fn grounded_fallback<'a>(options: &'a [Choice], signals: &Signals) -> Option<&'a Choice> {
    // A fallback has to express a recognized phase, name the skill, and
    // resolve to exactly one current action.
    if signals.requested_step.is_none() || signals.abilities.is_empty() {
        return None;
    }
    let mut matching = options.iter().filter(|choice| signals.matches_step(choice));
    let choice = matching.next()?;
    matching.next().is_none().then_some(choice)
}

#[cfg(feature = "host")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    choice: usize,
}

#[cfg(feature = "host")]
fn render(
    request: &Request,
    profile: &PlayProfile,
    text: &str,
    options: &[&Choice],
) -> Result<GenerationRequest, Error> {
    let labels = options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let mut label = json!({"choice": index + 1, "action": option.label});
            match option.ability.as_str() {
                "soundings" => label["skill_meaning"] = json!("measure water depth"),
                "cartography" => label["skill_meaning"] = json!("read or draw a chart"),
                _ => {}
            }
            label
        })
        .collect::<Vec<_>>();
    let input = json!({"player_words": text, "available_actions": labels});
    let prompt = format!(
        "Match player_words to one available action by meaning. The wording can differ. \
         Showing someone how to balance is teaching steady footing. Watching that person \
         show you how is a demonstration. Choose 0 only if no action fits or the request is unclear. \
         Return only JSON with the choice number. \
         {}",
        serde_json::to_string(&input).map_err(|_| Error::TooLarge)?
    );
    if prompt.len() > 4096 {
        return Err(Error::TooLarge);
    }
    let schema = json!({
        "type":"object",
        "properties":{"choice":{"enum":(0..=options.len()).collect::<Vec<_>>()}},
        "required":["choice"],
        "additionalProperties":false
    });
    let mut generation = role_request(
        request,
        profile,
        "director",
        prompt,
        schema,
        profile.deadline_ms,
    );
    generation.schema = SCHEMA_ID.into();
    generation.budget.max_output_bytes = 128;
    generation.budget.max_output_tokens = generation.budget.max_output_tokens.min(32);
    Ok(generation)
}

#[cfg(feature = "host")]
pub(crate) fn execute(
    engine: &Engine,
    request: &Request,
    provider: &mut dyn InferenceProvider,
    cancel: &Cancellation,
    profile: &PlayProfile,
    sink: Option<&mut dyn TraceSink>,
) -> Result<Receipt, Error> {
    if let Some(receipt) = engine.recorded(request)? {
        return Ok(receipt);
    }
    engine.preflight(request)?;
    profile.validate()?;
    let started = Instant::now();
    let mut trace = Trace {
        sink,
        overhead: Duration::ZERO,
    };
    let (text, signals) = action_text(engine, request).ok_or(Error::Agency)?;
    let options = choices(engine, &signals);
    if options.is_empty() || options.len() > MAX_CHOICES {
        return Err(Error::ClarificationRequired);
    }
    let eligible = options
        .iter()
        .filter(|choice| signals.matches_step(choice))
        .collect::<Vec<_>>();
    if eligible.is_empty() {
        return Err(Error::ClarificationRequired);
    }
    let generation = render(request, profile, text, &eligible)?;
    let selected = trace.run(Stage::Director, Outcome::Failed, || {
        generate(provider, &generation, cancel)
            .and_then(|bytes| crate::engine::parse_unique::<Selection>(&bytes))
    });
    let (choice, interpretation) = match selected {
        // Honor an abstention on inputs without an explicit participant.
        // A named participant, skill, and step can still ground one fallback.
        Ok(Selection { choice: 0 }) if signals.actors.is_empty() => {
            return Err(Error::ClarificationRequired);
        }
        Ok(selection) => selection
            .choice
            .checked_sub(1)
            .and_then(|index| eligible.get(index).copied())
            .map(|choice| (choice, PlayInterpretation::ModelSelected)),
        Err(Error::Cancelled) => return Err(Error::Cancelled),
        Err(Error::Provider | Error::Timeout | Error::Malformed | Error::TooLarge) => None,
        Err(error) => return Err(error),
    }
    .or_else(|| {
        grounded_fallback(&options, &signals)
            .map(|choice| (choice, PlayInterpretation::GroundedFallback))
    })
    .ok_or(Error::ClarificationRequired)?;
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let proposal = Proposal {
        version: VERSION,
        scope: request.scope.clone(),
        turn: request.turn.clone(),
        expected_revision: request.expected_revision,
        commands: vec![choice.command()],
    };
    trace.run(Stage::AcceptedCandidate, Outcome::Rejected, || {
        engine.prepare_lesson_action(request, &proposal, profile, interpretation, started)
    })
}

#[cfg(feature = "host")]
pub(crate) fn record(
    engine: &Engine,
    approved: &Receipt,
    profile: &PlayProfile,
    interpretation: PlayInterpretation,
    started: Instant,
) -> Result<PlayRecord, Error> {
    Ok(PlayRecord {
        version: PLAY_VERSION,
        policy: NARRATION_POLICY.into(),
        prompt_version: PROMPT_VERSION.into(),
        profile: profile.clone(),
        repairs: 0,
        fallback: false,
        interpretation: Some(interpretation),
        narration: NarrationDocument {
            text: approved.narration().to_owned(),
            event_ids: approved
                .events()
                .iter()
                .map(AcceptedEvent::sequence)
                .collect(),
            speaker: "narrator".into(),
        },
        stages: vec![StageTiming {
            stage: "total".into(),
            elapsed_ms: started.elapsed().as_millis().min(120_000) as u64,
        }],
        context: None,
        context_policy: None,
        story_presentation: story_presentation::binding(engine)?,
        scene: None,
    })
}

pub(crate) fn validate_record(
    engine: &Engine,
    approved: &Receipt,
    record: &PlayRecord,
) -> Result<(), Error> {
    record.profile.validate()?;
    if record.version != PLAY_VERSION
        || record.policy != NARRATION_POLICY
        || record.prompt_version != PROMPT_VERSION
        || record.repairs != 0
        || record.fallback
        || record.interpretation.is_none()
        || record.context.is_some()
        || record.context_policy.is_some()
        || record.scene.is_some()
        || record.story_presentation != story_presentation::binding(engine)?
        || record.narration.text != approved.narration()
        || record.narration.speaker != "narrator"
        || record.narration.event_ids
            != approved
                .events()
                .iter()
                .map(AcceptedEvent::sequence)
                .collect::<Vec<_>>()
        || !matches!(record.stages.as_slice(), [stage] if stage.stage == "total" && stage.elapsed_ms <= 120_000)
    {
        return Err(Error::Narration);
    }
    if record.interpretation == Some(PlayInterpretation::GroundedFallback) {
        let (_, signals) = action_text(engine, approved.request()).ok_or(Error::Agency)?;
        let options = choices(engine, &signals);
        if grounded_fallback(&options, &signals)
            .is_none_or(|choice| !choice.matches(&approved.proposal().commands))
        {
            return Err(Error::Agency);
        }
    }
    engine.validate_story_narration(&record.narration.text)
}
