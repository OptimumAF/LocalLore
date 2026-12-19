//! A witnessed handover is the event. Only the recipient's immediate
//! response is model prose. No inventory, promise or follow-up authority
//! can come from the generated question.
use super::*;
use crate::engine::staged_play::StagedPlayV25;

pub const PROMPT_VERSION: &str = "locallore-recipient-reply-v1";

pub fn command(engine: &Engine, request: &Request) -> Option<Command> {
    let Intent::FreeText {
        kind: PlayInputKind::Action,
        text,
    } = &request.intent
    else {
        return None;
    };
    if engine.domain_version() != 2 || engine.seed().presentation.is_some() {
        return None;
    }
    let command = crate::intent_guard::compile_action(engine, text).ok()?;
    matches!(&command, Command::Give { quantity: 1, .. }).then_some(command)
}

struct Handoff<'a> {
    recipient: &'a str,
    item: String,
    event: u64,
}

fn handoff<'a>(engine: &'a Engine, stage: &'a StagedPlayV25) -> Result<Handoff<'a>, Error> {
    let receipt = stage.approved();
    let [event] = receipt.events() else {
        return Err(Error::Agency);
    };
    let Effect::Given {
        from,
        to,
        item,
        quantity: 1,
    } = event.outcome()
    else {
        return Err(Error::Agency);
    };
    let expected = command(engine, receipt.request()).ok_or(Error::Agency)?;
    if receipt.proposal().commands != [expected]
        || from != &engine.seed().player
        || from == to
        || !event.witnesses().contains(from)
        || !event.witnesses().contains(to)
    {
        return Err(Error::Agency);
    }
    Ok(Handoff {
        recipient: to,
        item: item.replace(['-', '_'], " "),
        event: event.sequence(),
    })
}

// A question about the next step is voluntary. Keep any new undertaking,
// grant, use, disposition or explanation of where the item came from out
// of this one-event receipt.
fn proposes_next(line: &str, item: &str) -> bool {
    let Some(body) = line.strip_suffix('?') else {
        return false;
    };
    if line.len() > 220
        || line.trim() != line
        || body
            .chars()
            .any(|c| !c.is_alphanumeric() && !matches!(c, ' ' | '-' | '\'' | '’' | ','))
    {
        return false;
    }
    let words = prose_words(body);
    let name = prose_words(item);
    !name.is_empty()
        && words.windows(name.len()).any(|phrase| phrase == name)
        && words.first().is_some_and(|s| {
            matches!(
                s.as_str(),
                "how"
                    | "what"
                    | "when"
                    | "where"
                    | "which"
                    | "would"
                    | "could"
                    | "may"
                    | "shall"
                    | "should"
                    | "can"
                    | "do"
            )
        })
        && words
            .iter()
            .any(|w| matches!(w.as_str(), "i" | "me" | "we" | "you"))
        && !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "gave"
                    | "found"
                    | "handed"
                    | "returned"
                    | "used"
                    | "took"
                    | "drank"
                    | "signed"
                    | "agreed"
                    | "promised"
                    | "decided"
                    | "already"
                    | "did"
                    | "was"
                    | "were"
                    | "paid"
                    | "borrowed"
                    | "fulfilled"
            )
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    reply: String,
}

#[cfg(feature = "host")]
pub(crate) fn prepare(
    engine: &Engine,
    request: &Request,
    provider: &mut (impl InferenceProvider + ?Sized),
    cancel: &Cancellation,
    profile: &PlayProfile,
    sink: Option<&mut dyn TraceSink>,
) -> Result<Receipt, Error> {
    if let Some(saved) = engine.recorded(request)? {
        return Ok(saved);
    }
    profile.validate()?;
    let proposal = Proposal {
        version: VERSION,
        scope: request.scope.clone(),
        turn: request.turn.clone(),
        expected_revision: request.expected_revision,
        commands: vec![command(engine, request).ok_or(Error::Agency)?],
    };
    let stage = engine.stage_play_v25(request, &proposal, &|| cancel.is_cancelled())?;
    let fact = handoff(engine, &stage)?;
    let mut trace = Trace {
        sink,
        overhead: Duration::ZERO,
    };
    let started = trace.clock();
    let mut repairs = 0;
    let voice = loop {
        let overhead = trace.overhead;
        let pass = if repairs == 0 {
            Stage::Director
        } else {
            Stage::Repair
        };
        let (bytes, _) = trace.generate(pass, provider, cancel, || {
            // Use the approved object and direction only. A person's name
            // in the prompt can make a small model address them as the giver.
            let subject = &fact.item;
            let prompt = if repairs == 0 {
                format!("The {subject} is now in your hands. Ask a brief question about what to do with the {subject}. Use its full name. Speak in first person. JSON reply.")
            } else {
                format!("You have the {subject}. Ask your friend how they want you to use it. Ask one question beginning with What, use the words {subject}. JSON reply.")
            };
            let schema = json!({
                "type":"object","properties":{"reply":{"type":"string","maxLength":200}},
                "required":["reply"],"additionalProperties":false
            });
            let mut call = role_request(request, profile, "director", prompt, schema,
                remaining(started, overhead, profile.deadline_ms)?);
            call.schema = PROMPT_VERSION.into();
            call.budget.max_output_tokens = call.budget.max_output_tokens.min(96);
            call.budget.max_output_bytes = 1600;
            Ok(call)
        })?;
        trace.capture(crate::turn_capture::Artifact::DirectorOutput(&bytes));
        let parsed: Result<Answer, Error> = trace.run(Stage::Parsing, Outcome::Rejected, || {
            crate::engine::parse_unique(&bytes)
        });
        match parsed {
            Ok(a)
                if proposes_next(&a.reply, &fact.item)
                    && engine.validate_story_narration(&a.reply).is_ok() =>
            {
                break Some(a.reply)
            }
            _ if repairs < profile.repair_limit.min(1) => repairs += 1,
            _ => break None,
        }
    };
    let fallback = voice.is_none();
    let text = voice.unwrap_or_else(|| stage.approved().narration().to_owned());
    let record = PlayRecord {
        version: PLAY_VERSION,
        prompt_version: PROMPT_VERSION.into(),
        policy: stage.recipient_binding(&text)?,
        profile: profile.clone(),
        repairs,
        fallback,
        interpretation: None,
        narration: NarrationDocument {
            speaker: if fallback { "narrator" } else { fact.recipient }.into(),
            event_ids: vec![fact.event],
            text,
        },
        stages: vec![StageTiming {
            stage: "total".into(),
            elapsed_ms: trace.elapsed(started).as_millis().min(120_000) as u64,
        }],
        context: None,
        context_policy: None,
        story_presentation: None,
        scene: None,
    };
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    trace.run(Stage::Validation, Outcome::Rejected, || {
        validated_receipt(engine, &stage, &record)
    })
}

pub(crate) fn validated_receipt(
    engine: &Engine,
    stage: &StagedPlayV25,
    record: &PlayRecord,
) -> Result<Receipt, Error> {
    record.profile.validate()?;
    let fact = handoff(engine, stage)?;
    let line = &record.narration;
    let supported = if record.fallback {
        line.speaker == "narrator" && line.text == stage.approved().narration()
    } else {
        line.speaker == fact.recipient && proposes_next(&line.text, &fact.item)
    };
    if !supported
        || record.version != PLAY_VERSION
        || record.prompt_version != PROMPT_VERSION
        || record.policy != stage.recipient_binding(&line.text)?
        || record.repairs > record.profile.repair_limit.min(1)
        || record.interpretation.is_some()
        || record.scene.is_some()
        || record.story_presentation.is_some()
        || record.context.is_some()
        || record.context_policy.is_some()
        || !matches!(record.stages.as_slice(),[s] if s.stage=="total" && s.elapsed_ms<=120_000)
        || line.event_ids != [fact.event]
    {
        return Err(Error::Narration);
    }
    engine.validate_story_narration(&line.text)?;
    let mut receipt = stage.approved().clone();
    receipt.narration = line.text.clone();
    receipt.play = Some(record.clone());
    Ok(receipt)
}
