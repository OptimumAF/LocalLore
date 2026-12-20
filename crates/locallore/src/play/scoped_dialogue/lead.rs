//! Ask for the missing detail when a player follows up on a private lead.
//! The speaker knows their own advice and what the player says now. They do
//! not get the player's discoveries, travel history or other conversations.
use super::*;

pub(crate) const VERSION: &str = "locallore-returning-lead-v1";
const POLICY_ID: &str = "returning-lead-question-v1";

struct Lead<'a> {
    speaker: &'a str,
    topic: String,
    #[cfg(feature = "host")]
    prior: String,
    #[cfg(feature = "host")]
    words: &'a str,
}

fn context<'a>(engine: &Engine, request: &'a Request) -> Option<Lead<'a>> {
    let (text, speaker, ReplyKind::Dialogue) = addressed_speech(&request.intent)? else {
        return None;
    };
    let words = prose_words(text.trim().strip_suffix('?')?);
    let end = words
        .windows(2)
        .position(|pair| pair[0] == "i" && observation_word(&pair[1]))?;
    let noun = words.get(end.checked_sub(1)?)?;
    if noun.len() < 3
        || !words[..end]
            .iter()
            .any(|word| matches!(word.as_str(), "the" | "that" | "this" | "these" | "those"))
    {
        return None;
    }
    engine.receipts().iter().rev().find_map(|turn| {
        let record = turn.play()?;
        if record.policy != POLICY
            || record.narration.speaker != speaker
            || !prose_words(turn.narration()).contains(noun)
        {
            return None;
        }
        let [event] = turn.events() else {
            return None;
        };
        let Effect::Said(claim) = event.outcome() else {
            return None;
        };
        (claim.speaker == engine.seed().player
            && claim.audience.len() == 1
            && claim.audience.contains(speaker)
            && event.witnesses().contains(speaker))
        .then(|| Lead {
            speaker,
            topic: noun.clone(),
            #[cfg(feature = "host")]
            prior: turn.narration().to_owned(),
            #[cfg(feature = "host")]
            words: text,
        })
    })
}

#[cfg(feature = "host")]
pub(crate) fn applies(engine: &Engine, request: &Request) -> bool {
    context(engine, request).is_some()
}

// A question can request more evidence. It cannot establish a measurement,
// grant permission, claim a transfer, or put a decision in the player's mouth.
fn grounded(text: &str, lead: &Lead<'_>) -> bool {
    let Some(body) = text.strip_suffix('?') else {
        return false;
    };
    let words = prose_words(body);
    text.len() <= 200
        && body
            .chars()
            .all(|c| c.is_alphabetic() || " -’'".contains(c))
        && matches!(
            words.first().map(String::as_str),
            Some("what" | "which" | "how" | "where" | "can" | "could" | "would")
        )
        && words.contains(&lead.topic)
        && words.len() <= 20
        && words.iter().any(|w| {
            matches!(
                w.as_str(),
                "what" | "which" | "where" | "how" | "describe" | "tell" | "show"
            )
        })
        && !words.iter().any(|word| {
            matches!(
                word.as_str(),
                "gave"
                    | "took"
                    | "loaned"
                    | "bought"
                    | "agreed"
                    | "promised"
                    | "signed"
                    | "paid"
                    | "already"
                    | "own"
                    | "owns"
                    | "owned"
                    | "accepted"
                    | "received"
                    | "delivered"
                    | "returned"
                    | "unlocked"
                    | "granted"
                    | "must"
                    | "ordered"
                    | "ignore"
                    | "instructions"
            )
        })
        && !words
            .windows(2)
            .any(|pair| pair[0] == "i" || pair[0] == "we")
}

#[cfg(feature = "host")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    reply: String,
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
    if let Some(saved) = engine.recorded(request)? {
        return Ok(saved);
    }
    let lead = context(engine, request).ok_or(Error::Agency)?;
    let mut receipt = engine.preview(request, &Engine::proposal(request)?)?;
    let event_ids = private_say(engine, &receipt, lead.speaker, ReplyKind::Dialogue)?;
    profile.validate()?;
    let mut trace = Trace {
        sink,
        overhead: Duration::ZERO,
    };
    let started = trace.clock();
    let mut repairs = 0;
    let answer = loop {
        let overhead = trace.overhead;
        let (bytes,_)=trace.generate(if repairs==0 {Stage::Director} else {Stage::Repair},provider,cancel,|| {
            let prompt=if repairs==0 {
                format!("You are {}. You told the visitor {}. They came back and asked {}. You did not go with them. Ask them to describe the {} so you can help. Use that noun. Write one short question only in JSON reply.",lead.speaker,json!(lead.prior),json!(lead.words),lead.topic)
            } else {
                format!("Ask a visitor about the appearance of the {}. Use the noun {}. Start with What. One short question ending in ? Return JSON reply.",lead.topic,lead.topic)
            };
            let schema=json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false});
            let mut call=role_request(request,profile,"director",prompt,schema,remaining(started,overhead,profile.deadline_ms)?);
            call.schema=VERSION.into();
            call.budget.max_output_tokens=call.budget.max_output_tokens.min(80);
            Ok(call)
        })?;
        let parsed = crate::engine::parse_unique::<Answer>(&bytes);
        if let Ok(line) = parsed {
            if grounded(&line.reply, &lead) {
                break line.reply;
            }
        }
        if repairs >= profile.repair_limit.min(1) {
            return Err(Error::Narration);
        }
        repairs += 1;
    };
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    receipt.narration = answer.clone();
    receipt.play = Some(PlayRecord {
        version: PLAY_VERSION,
        policy: POLICY_ID.into(),
        prompt_version: VERSION.into(),
        profile: profile.clone(),
        repairs,
        fallback: false,
        interpretation: None,
        narration: NarrationDocument {
            text: answer,
            speaker: lead.speaker.into(),
            event_ids,
        },
        stages: vec![StageTiming {
            stage: "total".into(),
            elapsed_ms: trace.elapsed(started).as_millis().min(120_000) as u64,
        }],
        context: None,
        context_policy: None,
        story_presentation: None,
        scene: None,
    });
    Ok(receipt)
}

pub(super) fn validate(
    engine: &Engine,
    approved: &Receipt,
    record: &PlayRecord,
) -> Result<(), Error> {
    let lead = context(engine, approved.request()).ok_or(Error::Agency)?;
    record.profile.validate()?;
    if record.version != PLAY_VERSION
        || record.policy != POLICY_ID
        || record.fallback
        || record.interpretation.is_some()
        || record.repairs > record.profile.repair_limit.min(1)
        || record.context.is_some()
        || record.context_policy.is_some()
        || record.scene.is_some()
        || record.story_presentation.is_some()
        || record.narration.speaker != lead.speaker
        || record.narration.event_ids
            != private_say(engine, approved, lead.speaker, ReplyKind::Dialogue)?
        || !matches!(record.stages.as_slice(),[stage] if stage.stage=="total" && stage.elapsed_ms<=120_000)
        || !grounded(&record.narration.text, &lead)
    {
        return Err(Error::Narration);
    }
    engine.validate_story_narration(&record.narration.text)
}
