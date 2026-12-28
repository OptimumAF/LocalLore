//! Optional private listener voice for Domain2 Play. The generated words are
//! presentation only. The player's original Say is the only approved action.
use super::*;
use crate::engine::staged_play::{ListenerQuestionV1, StagedPlayV25};

mod continuation;
mod presence;

pub const PROMPT_VERSION: &str = "locallore-direct-listener-v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    reply: String,
}

/// Select the candidate lane without calling a provider. Preparation rechecks
/// the addressee and witness boundary against the exact staged event.
pub fn addressed_listener(engine: &Engine, request: &Request) -> Result<Option<String>, Error> {
    let Intent::FreeText {
        kind: PlayInputKind::Dialogue,
        text,
    } = &request.intent
    else {
        return Ok(None);
    };
    if engine.domain_version() != 2 {
        return Ok(None);
    }
    let listener = director_budget::named_dialogue_listener(engine, text)?
        .or_else(|| conversational_listener(engine, text));
    Ok(listener.filter(|id| {
        is_question(text)
            || engine
                .previous_listener_question(id)
                .is_some_and(|previous| {
                    engine.state().actors.get(id).is_some_and(|actor| {
                        continuation::focus(previous, &actor.name, text).is_some()
                    })
                })
    }))
}

// A second-person question may continue the private exchange. Other
// addressees, group requests and indirect quotations need their own plan.
fn conversational_listener(engine: &Engine, text: &str) -> Option<String> {
    let question = text.trim().strip_suffix('?')?;
    if engine.seed().presentation.is_some()
        || question.contains(['?', '.', ';', '!', ',', ':', '\n', '"', '“', '”'])
    {
        return None;
    }
    let words = words_in(question);
    let index = words.iter().position(|word| word == "you")?;
    if !(1..=3).contains(&index)
        || words
            .iter()
            .any(|word| matches!(word.as_str(), "both" | "everyone" | "all" | "anyone"))
    {
        return None;
    }
    let speaker = engine.continuing_listener()?;
    // A reference to another named actor may be a new addressee.
    if engine.state().actors.iter().any(|(id, actor)| {
        id != speaker
            && id != &engine.seed().player
            && words_in(&actor.name)
                .iter()
                .any(|part| words.contains(part))
    }) {
        return None;
    }
    Some(speaker.to_owned())
}

/// Opt-in routing for direct questions. Leave unaddressed questions to
/// normal Play rather than selecting a listener by proximity. A saved reply
/// wins before checking current location or invoking the provider.
pub fn prepare_addressed(
    engine: &Engine,
    request: &Request,
    provider: &mut (impl InferenceProvider + ?Sized),
    cancel: &Cancellation,
    profile: &PlayProfile,
    sink: Option<&mut dyn TraceSink>,
) -> Result<Option<Receipt>, Error> {
    if let Some(saved) = engine.recorded(request)? {
        return Ok(saved
            .play()
            .is_some_and(|p| p.prompt_version == PROMPT_VERSION)
            .then_some(saved));
    }
    let Some(listener) = addressed_listener(engine, request)? else {
        return Ok(None);
    };
    prepare(engine, request, &listener, provider, cancel, profile, sink)
}

/// Prepare a non-mutating candidate for an explicitly selected addressee.
/// The caller must obtain that ID from the player's selection or the validated
/// Director proposal, never a guess at who might have been nearby. None leaves
/// ineligible input to normal Play. A rejected answer leaves the draft intact.
pub fn prepare(
    engine: &Engine,
    request: &Request,
    listener: &str,
    provider: &mut (impl InferenceProvider + ?Sized),
    cancel: &Cancellation,
    profile: &PlayProfile,
    sink: Option<&mut dyn TraceSink>,
) -> Result<Option<Receipt>, Error> {
    if let Some(saved) = engine.recorded(request)? {
        return if saved
            .play()
            .is_some_and(|p| p.prompt_version == PROMPT_VERSION && p.narration.speaker == listener)
        {
            Ok(Some(saved))
        } else {
            Err(Error::RetryMismatch)
        };
    }
    let Intent::FreeText {
        kind: PlayInputKind::Dialogue,
        text,
    } = &request.intent
    else {
        return Ok(None);
    };
    if engine.domain_version() != 2
        || (!is_question(text) && addressed_listener(engine, request)?.as_deref() != Some(listener))
    {
        return Ok(None);
    }
    let proposal = Proposal {
        version: VERSION,
        scope: request.scope.clone(),
        turn: request.turn.clone(),
        expected_revision: request.expected_revision,
        commands: vec![Command::Say {
            text: text.clone(),
            audience: [listener.into()].into(),
        }],
    };
    let cancelled = || cancel.is_cancelled();
    let stage = engine.stage_play_v25(request, &proposal, &cancelled)?;
    let Some(question) = engine.listener_input(&stage, listener, true, &cancelled)? else {
        return Ok(None);
    };
    let mut question = question.accounts();
    let prospective = is_prospective(question.player_words());
    let (promise_focus, received) = if prospective {
        (false, None)
    } else {
        let promise_focus = engine.focus_direct_promise(&mut question, listener, &cancelled)?;
        let received = if promise_focus {
            None
        } else {
            engine.focus_direct_receipt(&mut question, listener, &cancelled)?
        };
        (promise_focus, received)
    };
    let loan = shared_loan_word(engine, listener, &question);
    let here = presence::current(engine, listener, &question);
    profile.validate()?;
    let mut trace = Trace {
        sink,
        overhead: Duration::ZERO,
    };
    let started = trace.clock();
    let mut repairs = 0;
    let answer = loop {
        let overhead = trace.overhead;
        let (bytes, _) = trace.generate(if repairs == 0 { Stage::Director } else { Stage::Repair }, provider, cancel, || {
            let instruction = if question.only_promise() {
                "The player made a promise to the listener. If asked about it, briefly remind them exactly what they promised. Address the player as You and yourself as me. Keep the original terms, no claims about whether they acted. Otherwise ask a practical question about their current subject instead. Do not add facts. Return JSON with reply."
            } else {
                "Write one line of dialogue as the listener speaking to the player. The player is YOU in this reply. The listener is I. Echo no instructions. For a memory question, answer from earlier exchanges only. Attribute earlier player speech and promises to the player by beginning with You. If you received an item, say who gave what to whom. If the answer is missing, ask the player a concrete question about their idea. Start that question with What or How. Do not invent actions or facts. Return only JSON with reply."
            };
            let data = serde_json::to_string(&question).map_err(|_| Error::TooLarge)?;
            // A completed account is a candidate for recall, not an
            // instruction to quote it on every later subject. Reserve the
            // repair for a new practical question if recall did not fit.
            let has_words = !prospective && question.heard_words().next().is_some();
            let prompt = if let Some(place) = &here {
                place.prompt(question.player_words(), repairs > 0)
            } else if let Some(previous) = question.reply_to {
                let focus = continuation::focus(previous, question.listener_name(), question.player_words())
                    .ok_or(Error::Agency)?;
                continuation::prompt(question.player_words(), &focus, repairs > 0)
            } else if repairs == 0 && has_words && !question.has_transaction() {
                let earlier: Vec<_> = question.heard_words().collect();
                format!("Their earlier words: {}. A visitor asks: {}. Copy their earlier words verbatim in quotation marks if this answers their question. Otherwise, ask a short relevant question.",
                    if earlier.len() == 1 { json!(earlier[0]) } else { json!(earlier) }, json!(question.player_words()))
            } else if let Some(item) = received.filter(|_| repairs > 0) {
                // Keep the sender and recipient in the listener's point of view.
                let label = item.replace(['-', '_'], " ");
                format!("Summarize a past transfer. Giver: You. Recipient: me. Object: {label}. Use one short sentence in the active voice. Return only JSON with reply.")
            } else if promise_focus && question.only_promise() && repairs > 0 {
                let terms = question.promised_terms().next().ok_or(Error::Agency)?;
                format!("The player's original promise to you was {}. Briefly repeat those terms beginning You promised me to. Do not claim the player completed it. Return only JSON with reply.", json!(terms))
            } else if let Some(noun) = loan.as_ref().filter(|_| repairs > 0 || prospective) {
                format!("Someone asks {} You have not decided. Ask when they can return the {noun}. Use their noun. One short question starting with When. No extra details.", json!(question.player_words()))
            } else if repairs > 0 && !has_words {
                // A rejected line never enters the repair prompt. Ask about the
                // player's reason, not about another person's facts or decisions.
                format!("Your friend asks: {}. Ask about their purpose. Mention their object. Use at most eight words beginning with What or How. Return JSON with reply.", json!(question.player_words()))
            } else if repairs == 0 && question.has_account() && !prospective {
                format!("{instruction}\n{data}")
            } else {
                format!("Someone asks {} You lack the facts. Ask what they need the object for. Use their noun. One short question starting with What. No extra details.", json!(question.player_words()))
            };
            crate::engine::check_json_budget(&prompt, MAX_ROLE_INPUT_BYTES)?;
            let schema = json!({"type":"object","properties":{"reply":{"type":"string","maxLength":240}},"required":["reply"],"additionalProperties":false});
            let mut call = role_request(request, profile, "director", prompt, schema, remaining(started, overhead, profile.deadline_ms)?);
            call.schema = PROMPT_VERSION.into();
            call.budget.max_output_bytes = 1600;
            call.budget.max_output_tokens = call.budget.max_output_tokens.min(100);
            Ok(call)
        })?;
        trace.capture(crate::turn_capture::Artifact::DirectorOutput(&bytes));
        let answer: Result<Answer, Error> = trace.run(Stage::Parsing, Outcome::Rejected, || {
            crate::engine::parse_unique(&bytes)
        });
        match answer {
            Ok(a) if here.as_ref().is_some_and(|place| place.supports(&a.reply)) => break a,
            // A small model can reverse I/you when paraphrasing the player.
            // Bind a verbatim selection to exactly one of this listener's
            // heard statements and keep the quotation visible on replay.
            Ok(a) if here.is_none() && exact_quote(&question, &a.reply).is_some() => {
                let quoted = exact_quote(&question, &a.reply).ok_or(Error::Narration)?;
                break Answer {
                    reply: format!("“{quoted}”"),
                };
            }
            Ok(a) if here.is_none() && supported(&question, &a.reply, loan.as_deref()) => break a,
            _ if repairs == 0 && repairs < profile.repair_limit => repairs += 1,
            Ok(_) => return Err(Error::Narration),
            Err(err) => return Err(err),
        }
    };
    let record = PlayRecord {
        version: PLAY_VERSION,
        prompt_version: PROMPT_VERSION.into(),
        policy: stage.listener_policy(&question, &answer.reply)?,
        profile: profile.clone(),
        repairs,
        fallback: false,
        interpretation: None,
        narration: NarrationDocument {
            speaker: listener.to_owned(),
            event_ids: stage
                .approved()
                .events()
                .iter()
                .map(AcceptedEvent::sequence)
                .collect(),
            text: answer.reply,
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
    let receipt = trace.run(Stage::Validation, Outcome::Rejected, || {
        validated_receipt(engine, &stage, &record)
    })?;
    if cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(Some(receipt))
}

pub(crate) fn validated_receipt(
    engine: &Engine,
    staged: &StagedPlayV25,
    record: &PlayRecord,
) -> Result<Receipt, Error> {
    record.profile.validate()?;
    let mut question = engine
        .listener_input(staged, &record.narration.speaker, true, &|| false)?
        .ok_or(Error::Agency)?
        .accounts();
    let mut approved = staged.approved().clone();
    let text = &record.narration.text;
    // Reopen pre-retrieval histories against the exact original projection.
    // A newer selection must also reproduce its own history-bound digest.
    if !is_prospective(question.player_words())
        && record.policy != staged.listener_policy(&question, text)?
    {
        engine.focus_direct_receipt(&mut question, &record.narration.speaker, &|| false)?;
        if record.policy != staged.listener_policy(&question, text)? {
            engine.focus_direct_promise(&mut question, &record.narration.speaker, &|| false)?;
        }
    }
    if record.version != PLAY_VERSION
        || record.prompt_version != PROMPT_VERSION
        || record.policy != staged.listener_policy(&question, text)?
        || record.fallback
        || record.repairs > record.profile.repair_limit.min(1)
        || record.interpretation.is_some()
        || record.scene.is_some()
        || record.story_presentation.is_some()
        || record.context.is_some()
        || record.context_policy.is_some()
        || !matches!(record.stages.as_slice(), [timing] if timing.stage == "total" && timing.elapsed_ms <= 120_000)
        || record.narration.event_ids != [approved.events()[0].sequence()]
        || !(supported(
            &question,
            text,
            shared_loan_word(engine, &record.narration.speaker, &question).as_deref(),
        ) || presence::current(engine, &record.narration.speaker, &question)
            .is_some_and(|place| place.supports(text)))
    {
        return Err(Error::Narration);
    }
    engine.validate_story_narration(text)?;
    approved.narration = text.clone();
    approved.play = Some(record.clone());
    Ok(approved)
}

fn is_prospective(text: &str) -> bool {
    // Don't prime a forward-looking question with a transcript quote.
    // Modal + subject distinguishes a request for permission or a
    // hypothetical from an invitation to recall the earlier account.
    words_in(text).windows(2).any(|pair| {
        matches!(
            pair[0].as_str(),
            "may" | "can" | "could" | "should" | "would" | "might"
        ) && (matches!(pair[1].as_str(), "i" | "we") || pair[0] == "would" && pair[1] == "you")
    })
}

pub(crate) fn is_question(text: &str) -> bool {
    text.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '”'))
        .ends_with(['?', '？'])
}

// Preserve possessives and contractions when attributing exact words.
fn words_in(text: &str) -> Vec<String> {
    text.split(prose_word_boundary)
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn connective(word: &str) -> bool {
    "a an the of for and to on from in is are this that you your using use length long stay you're asking reason current situation part do would like me want need mean what which when how where why"
        .split_ascii_whitespace()
        .any(|w| w == word)
}

fn exact_quote<'a>(question: &'a ListenerQuestionV1<'_>, line: &str) -> Option<&'a str> {
    let content = line
        .strip_prefix('“')
        .and_then(|s| s.strip_suffix('”'))
        .or_else(|| line.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
        .unwrap_or(line);
    question.heard_words().find(|s| {
        *s == content
            && s.len() <= 234
            && !s.contains(['“', '”'])
            && !s.chars().any(char::is_control)
    })
}

// Use only the item word the player has already used in both turns.
// An open loan to the listener grounds a question, never permission,
// a new deadline, a completed return or a grant of inventory knowledge.
fn shared_loan_word(
    engine: &Engine,
    listener: &str,
    question: &ListenerQuestionV1<'_>,
) -> Option<String> {
    if question.reply_to.is_some() || question.has_transaction() {
        return None;
    }
    let topic = words_in(question.player_words());
    let earlier: Vec<_> = question.heard_words().flat_map(words_in).collect();
    if earlier.is_empty() {
        return None;
    }
    let mut matches = engine.state().items.iter().filter_map(|(id, item)| {
        if item.quantity == 0
            || item.owner != engine.seed().player
            || item.return_to.as_deref() != Some(listener)
        {
            return None;
        }
        let noun = id.rsplit(['-', '_']).next()?.to_lowercase();
        (noun.len() > 2 && !connective(&noun) && topic.contains(&noun) && earlier.contains(&noun))
            .then_some(noun)
    });
    let word = matches.next()?;
    matches.next().is_none().then_some(word)
}

// A narrow evidence check for this opt-in English voice. An open question
// cannot assign a promise or transfer. Statements must attribute a complete
// witnessed account to the player or describe the exact received item.
fn supported(question: &ListenerQuestionV1<'_>, text: &str, loan: Option<&str>) -> bool {
    if text.len() > 240 || text.trim() != text || text.chars().any(char::is_control) {
        return false;
    }
    if text.starts_with('“') && text.ends_with('”') && exact_quote(question, text).is_some() {
        return true;
    }
    let Some(body) = text.strip_suffix(['?', '.']) else {
        return false;
    };
    if body
        .chars()
        .any(|c| !c.is_alphanumeric() && !matches!(c, ' ' | '-' | '\'' | '’'))
    {
        return false;
    }
    let words = words_in(body);
    let Some((first, rest)) = words.split_first() else {
        return false;
    };
    if text.ends_with('?') {
        let topic = words_in(question.player_words());
        let asks_return = loan.is_some_and(|noun| {
            matches!(first.as_str(), "when" | "where" | "how")
                && rest.iter().any(|w| w == noun)
                && rest.iter().any(|w| w == "return")
                && rest.iter().any(|w| w == "you")
        });
        return matches!(
            first.as_str(),
            "what" | "where" | "which" | "how" | "when" | "why"
        ) && words != topic
            && question.reply_to.is_none_or(|previous| {
                continuation::advances(previous, question.listener_name(), &topic, rest)
            })
            && rest
                .iter()
                .any(|w| w.len() > 2 && topic.contains(w) && !connective(w))
            && rest.iter().all(|w| {
                topic.contains(w)
                    || connective(w)
                    || asks_return && matches!(w.as_str(), "can" | "return")
                    || question.reply_to.is_some() && continuation::grammatical(w, &topic)
            });
    }
    if first != "you" {
        return false;
    }
    let Some((verb, account)) = rest.split_first() else {
        return false;
    };
    match verb.as_str() {
        "said" | "told" => question.heard_words().any(|heard| {
            let mut original = words_in(heard);
            if original.first().map(String::as_str) == Some("i") {
                original[0] = "you".into();
            }
            let claim = if verb == "told" {
                account.strip_prefix(&["me".into()]).unwrap_or_default()
            } else {
                account
            };
            !claim.is_empty() && claim == original && heard.trim_end().ends_with('.')
        }),
        "gave" | "handed" => question.received_single_items().any(|item| {
            let Some((me, tail)) = account.split_first() else {
                return false;
            };
            let object = match tail {
                [article, rest @ ..] if matches!(article.as_str(), "a" | "an" | "the") => rest,
                _ => tail,
            };
            me == "me"
                && !object.is_empty()
                && object.join("-") == item.to_lowercase().replace(' ', "-")
        }),
        "promised" => question.promised_terms().any(|terms| {
            let terms = words_in(terms);
            !terms.is_empty()
                && account
                    .strip_prefix(&["me".into()])
                    .unwrap_or(account)
                    .strip_prefix(&["to".into()])
                    == Some(terms.as_slice())
        }),
        _ => false,
    }
}
