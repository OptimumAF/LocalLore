//! Ask for the missing detail when a player follows up on a private lead.
//! The speaker knows their own advice and what the player says now. They do
//! not get the player's discoveries, travel history or other conversations.
use super::*;

pub(crate) const VERSION: &str = "locallore-returning-lead-v1";
const ACTION_QUESTION: &str = "private-action-question-v1";
const POLICY_ID: &str = "returning-lead-question-v1";

#[derive(Clone, Copy, PartialEq)]
enum View {
    Report,
    Sketch,
    NewSketch,
    Comparison,
    RecallSketch,
    Unavailable,
    ProposedComparison,
    AskPurpose,
    Sightline,
}

struct Lead<'a> {
    view: View,
    speaker: &'a str,
    topic: String,
    #[cfg(feature = "host")]
    described: bool,
    #[cfg(feature = "host")]
    prior: String,
    #[cfg(feature = "host")]
    words: &'a str,
}

fn drawing_subject(action: &str, speaker: &str) -> Option<String> {
    if action.len() > 190
        || action
            .trim_end_matches('.')
            .contains(['?', ';', '.', '!', '"', '“', '\n'])
    {
        return None;
    }
    let parts = prose_words(action);
    if parts.first()?.as_str() != "i"
        || !matches!(
            parts.get(1)?.as_str(),
            "draw" | "sketch" | "trace" | "illustrate"
        )
        || parts.iter().skip(2).any(|w| {
            matches!(
                w.as_str(),
                "and" | "then" | "if" | "unless" | "while" | "not" | "never"
            )
        })
    {
        return None;
    }
    let subject = parts
        .iter()
        .skip(2)
        .take_while(|w| {
            !matches!(
                w.as_str(),
                "on" | "in" | "for" | "with" | "at" | "to" | "onto"
            )
        })
        .filter(|w| w.len() >= 3 && !matches!(w.as_str(), "the" | "this" | "that" | "your" | "our"))
        .last()?;
    if parts.windows(2).any(|w| w[0] == "for" && w[1] != speaker) {
        return None;
    }
    Some(subject.clone())
}

// "Draw" alone doesn't prove an illustration. If the previous report
// doesn't anchor the object, don't invent a picture or take custody of
// anything. Keep the question on the direct object, not its source.
fn uncertain_object(lead: &Lead<'_>, request: &Request) -> Option<String> {
    if !matches!(lead.view, View::NewSketch | View::Sketch) {
        return None;
    }
    let (text, speaker, _) = addressed_speech(&request.intent)?;
    let action = addressed_body(text, speaker).unwrap_or(text);
    let words = prose_words(action);
    if words.get(1)?.as_str() != "draw" {
        return None;
    }
    let object = &words[2..];
    let end = object.iter().position(|w| matches!(w.as_str(),
        "from" | "out" | "against" | "on" | "in" | "at" | "onto" | "with" | "for" | "to" | "into"
    )).unwrap_or(object.len());
    let source = object.get(end).is_some_and(|w| matches!(w.as_str(), "from" | "out" | "against"));
    if !source && (lead.view == View::Sketch
        || object.iter().any(|w| matches!(w.as_str(), "on" | "onto" | "in" | "sketch" | "picture" | "diagram")))
    {
        return None;
    }
    object[..end].iter().rev().find(|w| w.len() >= 3
        && !matches!(w.as_str(), "the" | "this" | "that" | "your" | "our")).cloned()
}

fn inquiry(lead: &mut Lead<'_>, request: &Request) -> Option<()> {
    lead.topic = uncertain_object(lead, request)?;
    lead.view = View::AskPurpose;
    Some(())
}

// A later question can cross a visit or an interruption. Only consult
// validated private sketches for this pair, never an adjacent report or
// the subject of another listener's conversation.
fn recalled_drawing(engine: &Engine, speaker: &str) -> (View, String) {
    for turn in engine.receipts().iter().rev().take(64) {
        let Some(play) = turn.play() else {
            continue;
        };
        if play.policy != POLICY_ID || play.narration.speaker != speaker {
            continue;
        }
        let [event] = turn.events() else {
            continue;
        };
        if !event.witnesses().contains(speaker) {
            continue;
        }
        let Effect::Said(claim) = event.outcome() else {
            continue;
        };
        if claim.speaker != engine.seed().player
            || claim.audience.len() != 1
            || !claim.audience.contains(speaker)
        {
            continue;
        }
        if let Some(subject) = drawing_subject(
            addressed_body(&claim.text, speaker).unwrap_or(&claim.text),
            speaker,
        ) {
            return (View::RecallSketch, subject);
        }
    }
    (View::Unavailable, String::new())
}

// A drawing is a representation of the visitor's account, not evidence
// that the listener was present at the original discovery. Reconstruct the
// topic only from this listener's adjacent, witnessed dialogue.
fn sketch_topic(engine: &Engine, speaker: &str, draft: &str) -> Option<(View, String)> {
    let query = prose_words(draft);
    if draft.ends_with('?')
        && matches!(query.as_slice(),
        [what,did,i,action,..] if what=="what" && did=="did" && i=="i" &&
        matches!(action.as_str(),"show"|"draw"|"trace"|"sketch"|"illustrate") &&
        query[4..].iter().all(|word|matches!(word.as_str(),"you"|"here"|"earlier"|"before"|"again")))
    {
        return Some(recalled_drawing(engine, speaker));
    }
    if draft.ends_with('?')
        && query.first()?.as_str() == "if"
        && query.iter().any(|w| w == "compare")
    {
        let (plan, _) = draft.split_once(',')?;
        let subject = drawing_subject(plan.split_once(' ')?.1, speaker)?;
        return Some((View::ProposedComparison, subject));
    }
    let comparison = !draft.contains(['?', ';', '!', '"', '“', '\n'])
        && query.len() >= 3
        && matches!(query.first()?.as_str(), "the" | "that" | "it" | "this");
    let mut report = None;
    for turn in engine.receipts().iter().rev().take(4) {
        let play = turn.play()?;
        let [event] = turn.events() else {
            return None;
        };
        let Effect::Said(claim) = event.outcome() else {
            return None;
        };
        if claim.speaker != engine.seed().player
            || claim.audience.len() != 1
            || !claim.audience.contains(speaker)
            || !event.witnesses().contains(speaker)
            || play.narration.speaker != speaker
        {
            return None;
        }
        if play.policy == REPORTED_ACCOUNT_POLICY || play.policy == ACTION_QUESTION {
            continue;
        }
        if play.policy != POLICY_ID {
            return None;
        }
        let text = addressed_body(&claim.text, speaker).unwrap_or(&claim.text);
        let words = prose_words(text);
        if words.first().is_none_or(|w| w != "i") {
            return None;
        }
        if words.get(1).is_some_and(|w| observation_word(w)) {
            report = Some(words);
            break;
        }
        if !comparison {
            return None;
        }
        // The witness can discuss a detail in a player-supplied
        // drawing without either party having seen the original.
        drawing_subject(text, speaker)?;
        let at = query.iter().rposition(|w| w == "the").unwrap_or(0);
        let detail = query
            .get(at + 1)
            .filter(|w| w.len() >= 3 && w.chars().all(char::is_alphabetic))?;
        return Some((View::Comparison, detail.clone()));
    }
    if comparison {
        return None;
    }
    let subject = drawing_subject(draft, speaker)?;
    let familiar = report?
        .iter()
        .skip(2)
        .any(|v| v.trim_end_matches('s') == subject.trim_end_matches('s'));
    Some((
        if familiar {
            View::Sketch
        } else {
            View::NewSketch
        },
        subject,
    ))
}

fn context<'a>(engine: &Engine, request: &'a Request) -> Option<Lead<'a>> {
    let (text, speaker, ReplyKind::Dialogue) = addressed_speech(&request.intent)? else {
        return None;
    };
    let player_text = addressed_body(text, speaker).unwrap_or(text);
    // The player can show a new drawing before anyone asks for it.
    // Prior testimony is needed to compare it with an original, never
    // to notice the sketch itself. Keep ambiguous draws as inquiries.
    let sketch = sketch_topic(engine, speaker, player_text).or_else(|| {
        let subject = drawing_subject(player_text, speaker)?;
        let action = prose_words(player_text);
        if action[1] == "trace" && !action.iter().any(|w| matches!(w.as_str(), "on" | "onto" | "in")) {
            return None;
        }
        Some((View::NewSketch, subject))
    });
    if let Some((view, topic)) = sketch {
        return Some(Lead {
            speaker,
            topic,
            view,
            #[cfg(feature = "host")]
            described: true,
            #[cfg(feature = "host")]
            prior: String::new(),
            #[cfg(feature = "host")]
            words: text,
        });
    }
    if let Some(previous) = engine.receipts().last() {
        if let Some(reply) = previous
            .play()
            .filter(|p| p.prompt_version == VERSION && p.narration.speaker == speaker)
        {
            let words = prose_words(player_text);
            if !text.contains('?')
                && words.first().is_some_and(|w| w == "i")
                && words.get(1).is_some_and(|word| observation_word(word))
                && reply.policy == POLICY_ID
            {
                let (invitation, same, ReplyKind::Dialogue) =
                    addressed_speech(&previous.request().intent)?
                else {
                    return None;
                };
                let topic = report_topic(invitation)?;
                if same == speaker
                    && previous
                        .events()
                        .iter()
                        .any(|event| event.witnesses().contains(speaker))
                {
                    return Some(Lead {
                        view: View::Report,
                        speaker,
                        topic,
                        #[cfg(feature = "host")]
                        described: true,
                        #[cfg(feature = "host")]
                        prior: previous.narration().to_owned(),
                        #[cfg(feature = "host")]
                        words: text,
                    });
                }
            }
        }
    }
    if let Some(view) = super::super::quay_narration::view_here(engine, speaker) {
        if local_view(engine, player_text) {
            return Some(Lead {
                view: View::Sightline,
                speaker,
                // Use the same addressed question we validated. Repeating
                // the greeting in the speaker's prompt can draw a third-person
                // stage direction. The request retains the original text.
                topic: view,
                #[cfg(feature = "host")]
                described: false,
                #[cfg(feature = "host")]
                prior: String::new(),
                #[cfg(feature = "host")]
                words: player_text,
            });
        }
    }
    let noun = report_topic(text)?;
    find_lead(engine, speaker, text, noun)
}

// Only an open question about the present surroundings. Never turn a
// question about a particular object, another place or the past into a sighting.
fn local_view(engine: &Engine, text: &str) -> bool {
    let Some(actor) = engine.state().actors.get(&engine.seed().player) else {
        return false;
    };
    let Some(body) = text.trim().strip_suffix('?') else { return false };
    let words = prose_words(body);
    let terms = words.iter().map(String::as_str).collect::<Vec<_>>();
    let rest = match terms.as_slice() {
        ["what", "can" | "do", "you", "see" | "notice", tail @ ..]
        | ["what", "is", "visible", tail @ ..] => tail,
        _ => return false,
    };
    match rest {
        [] | ["here"] | ["around", "you"] => true,
        ["at" | "from", site @ ..] => {
            let site = site.strip_prefix(&["the"]).unwrap_or(site);
            site == ["here"] || site.join("-") == actor.location
        }
        _ => false,
    }
}

fn visible_answer(text: &str, props: &str) -> bool {
    let tokens = prose_words(text);
    let landmarks = prose_words(props);
    // A compound landmark is a single claim. Seeing a stair does not
    // establish a view of the building it leads to.
    let whole = props.split(", ").all(|prop| {
        let name = prose_words(prop);
        name.len() < 2 || !name.iter().any(|part| tokens.contains(part))
            || tokens.windows(name.len()).any(|span| span == name)
    });
    whole && tokens.len() <= 24 && text.ends_with('.')
        && text.chars().all(|c| c.is_ascii_alphabetic() || " ,.".contains(c))
        && text.matches('.').count() == 1
        && tokens.iter().any(|t| landmarks.contains(t))
        && tokens.iter().all(|t| landmarks.contains(t) || matches!(t.as_str(),
            "i" | "can" | "see" | "notice" | "make" | "out" | "here" | "from" |
            "the" | "a" | "an" | "and" | "also" | "there" | "is" | "are" | "visible"))
}

fn report_topic(text: &str) -> Option<String> {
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
    Some(noun.clone())
}

fn find_lead<'a>(
    engine: &Engine,
    speaker: &'a str,
    _text: &'a str,
    noun: String,
) -> Option<Lead<'a>> {
    engine.receipts().iter().rev().find_map(|turn| {
        let record = turn.play()?;
        if record.policy != POLICY
            || record.narration.speaker != speaker
            || !prose_words(turn.narration()).contains(&noun)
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
            view: View::Report,
            speaker,
            topic: noun.clone(),
            #[cfg(feature = "host")]
            described: false,
            #[cfg(feature = "host")]
            prior: turn.narration().to_owned(),
            #[cfg(feature = "host")]
            words: _text,
        })
    })
}

#[cfg(feature = "host")]
pub(crate) fn applies(engine: &Engine, request: &Request) -> bool {
    let Some(lead) = context(engine, request) else {
        return false;
    };
    // A creator story may already supply the witness's reply and evidence.
    // Only route a lone private utterance through this optional voice.
    Engine::proposal(request)
        .and_then(|proposal| engine.preview(request, &proposal))
        .is_ok_and(|receipt| {
            private_say(engine, &receipt, lead.speaker, ReplyKind::Dialogue).is_ok()
        })
}

// A question can request more evidence. It cannot establish a measurement,
// grant permission, claim a transfer, or put a decision in the player's mouth.
fn grounded(text: &str, lead: &Lead<'_>) -> bool {
    if lead.view == View::Sightline {
        return visible_answer(text, &lead.topic);
    }
    if lead.view == View::AskPurpose && prose_words(text).iter().any(|w| {
        matches!(w.as_str(), "picture" | "sketch" | "drawing" | "illustration")
    }) {
        return false;
    }
    if lead.view == View::Unavailable {
        let terms = prose_words(text);
        return text.ends_with('?')
            && terms.len() <= 16
            && terms.iter().any(|w| w == "show")
            && terms.iter().all(|w| {
                matches!(
                    w.as_str(),
                    "can"
                        | "could"
                        | "would"
                        | "please"
                        | "you"
                        | "show"
                        | "me"
                        | "what"
                        | "mean"
                        | "it"
                        | "again"
                        | "the"
                        | "one"
                        | "more"
                        | "time"
                )
            });
    }
    if lead.view == View::ProposedComparison {
        let terms = prose_words(text);
        return text.ends_with('?')
            && terms.len() <= 20
            && terms.contains(&lead.topic)
            && terms.iter().any(|w| w == "sketch")
            && terms.iter().any(|w| w == "original")
            && terms.iter().all(|w| {
                w == &lead.topic
                    || matches!(
                        w.as_str(),
                        "could"
                            | "you"
                            | "would"
                            | "can"
                            | "how"
                            | "show"
                            | "me"
                            | "your"
                            | "sketch"
                            | "and"
                            | "the"
                            | "original"
                            | "compare"
                            | "it"
                            | "with"
                            | "to"
                            | "please"
                            | "beside"
                            | "a"
                            | "side"
                            | "by"
                            | "both"
                    )
            });
    }
    if lead.view == View::RecallSketch {
        let words = prose_words(text);
        return words.len() <= 16
            && text.ends_with('.')
            && words.starts_with(&["you".to_owned(), "showed".to_owned(), "me".to_owned()])
            && words.contains(&lead.topic)
            && words.iter().any(|w| w == "sketch")
            && words.iter().all(|w| {
                w == &lead.topic
                    || matches!(
                        w.as_str(),
                        "you" | "showed" | "me" | "a" | "your" | "the" | "sketch" | "of" | "only"
                    )
            });
    }
    if lead.view == View::NewSketch {
        let terms = prose_words(text);
        if !terms.iter().any(|w| w == "sketch") || terms.iter().any(|w| w == "original") {
            return false;
        }
    }
    if lead.view == View::Sketch && !prose_words(text).iter().any(|w| w == "sketch") {
        return false;
    }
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
        // A witness can ask how to verify a detail without claiming
        // to have verified it or making a commitment for the player.
        && (!words.iter().any(|w| matches!(w.as_str(), "i" | "we"))
            || (lead.view == View::Comparison
                && matches!(words.as_slice(), [how, modal, who, ..]
                    if how == "how" && matches!(modal.as_str(), "can" | "could")
                    && matches!(who.as_str(), "i" | "we"))
                && !words.iter().skip(3).any(|w| matches!(w.as_str(),
                    "i" | "we" | "my" | "our" | "did" | "saw" | "found" | "confirmed"))))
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
    let mut lead = context(engine, request).ok_or(Error::Agency)?;
    let _ = inquiry(&mut lead, request);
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
            let prompt=if lead.view == View::Sightline && repairs > 0 {
                format!("Answer {} in JSON reply. One simple sentence beginning with I see, ending with a period. Choose one exact landmark from {}. No adjectives.", json!(lead.words),lead.topic)
            } else if lead.view == View::Sightline {
                format!("Speak as {}. They ask {}. Visible landmarks here: {}. Answer in one short first person sentence naming one or two of those landmarks exactly. Just what you see. No new details. End with a period. JSON reply.",lead.speaker,json!(lead.words),lead.topic)
            } else if lead.view == View::AskPurpose {
                if repairs == 0 {
                    format!("Visitor: {}. You are {}. Ask what they plan to do with the {}. Use the word {}. One short question about their purpose. Assume nothing changed.", json!(lead.words), lead.speaker, lead.topic, lead.topic)
                } else {
                    format!("In one short question starting What, ask about their plans for the {}. Use the word {}.", lead.topic, lead.topic)
                }
            } else if lead.view == View::Unavailable {
                "The visitor asks what they showed you. You don't know. Ask them to show you what they mean. Begin with Could you.".into()
            } else if lead.view == View::ProposedComparison {
                format!("If a visitor makes a sketch of a {}, could you compare it? Ask to see the sketch beside the original {}. Ask a single question starting with Could.",lead.topic,lead.topic)
            } else if lead.view == View::RecallSketch {
                format!("Respond to your friend. They showed you their sketch of the {}. What did they show you? Use the word sketch and the word {}. Start with You showed me. Keep it short.",lead.topic,lead.topic)
            } else if lead.view == View::Comparison && repairs==0 {
                format!("You have seen a drawing. You cannot see the original. A friend says: {} Ask how to verify the {}. Use a short question and the word {}.",lead.words,lead.topic,lead.topic)
            } else if lead.view == View::Comparison {
                format!("Ask your friend how they could check the {}. Use the word {}. One short question beginning How.",lead.topic,lead.topic)
            } else if lead.view == View::NewSketch {
                format!("A visitor shows you a sketch of {}. Ask about the sketch and the {} in one short question. Use both words. Start with {}.",lead.topic,lead.topic,if repairs==0 {"What"} else {"How"})
            } else if lead.view == View::Sketch && repairs==0 {
                format!("A visitor says {}. You can only see their sketch. Ask how it compares with the original {}. Use sketch and {}. One short question.",json!(lead.words),lead.topic,lead.topic)
            } else if lead.view == View::Sketch {
                format!("You only see the visitor's sketch of the {}. Suggest how to compare it with the original {}. One short question mentioning the sketch and the {}. Start with How.",lead.topic,lead.topic,lead.topic)
            } else if repairs!=0 && lead.described {
                format!("You need help seeing a reported {}. Ask the visitor if they could show you the {}. Use Could. Stop after the first question mark.",lead.topic,lead.topic)
            } else if lead.described {
                format!("You asked {}. Visitor's report: {}. You haven't seen the {}. Ask them to demonstrate it to you or suggest how you might compare it together. Mention the {}. Ask only one brief question. JSON reply.",json!(lead.prior),json!(lead.words),lead.topic,lead.topic)
            } else if repairs==0 {
                format!("You are {}. You told the visitor {}. They came back and asked {}. You did not go with them. Ask them to describe the {} so you can help. Use that noun. Write one short question only in JSON reply.",lead.speaker,json!(lead.prior),json!(lead.words),lead.topic)
            } else {
                format!("You are speaking to a person who found a {}. Ask them which details of the {} they noticed. Start your short question with What or Which. Use {}. JSON reply.",lead.topic,lead.topic,lead.topic)
            };
            let schema=json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false});
            let mut call=role_request(request,profile,"director",prompt,schema,remaining(started,overhead,profile.deadline_ms)?);
            call.schema=VERSION.into();
            call.budget.max_output_tokens=call.budget.max_output_tokens.min(80);
            Ok(call)
        })?;
        let parsed = crate::engine::parse_unique::<Answer>(&bytes);
        if let Ok(line) = parsed {
            let end = line.reply.find('?').map_or(line.reply.len(), |i| i + 1);
            let question = line.reply[..end].trim();
            if grounded(question, &lead) {
                break question.to_owned();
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
        policy: if lead.view == View::AskPurpose { ACTION_QUESTION } else { POLICY_ID }.into(),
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
    let mut lead = context(engine, approved.request()).ok_or(Error::Agency)?;
    // Validate earlier records with the meaning recorded at the time.
    // An inquiry is never eligible as a sketch in subsequent recall.
    match record.policy.as_str() {
        POLICY_ID => (),
        ACTION_QUESTION => inquiry(&mut lead, approved.request()).ok_or(Error::Agency)?,
        _ => return Err(Error::Narration),
    };
    record.profile.validate()?;
    if record.version != PLAY_VERSION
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

#[cfg(all(test, feature = "host"))]
mod tests {
    use super::*;

    fn quay() -> Engine {
        let mut seed: Seed =
            serde_json::from_str(include_str!("../../../../../fixtures/lantern_quay.json"))
                .unwrap();
        // Oren is in the same room but outside Mira's private conversation.
        seed.actors.get_mut("oren").unwrap().location = "quay".into();
        Engine::new(seed).unwrap()
    }

    // Submit candidate lines through the same scoped validation used on replay.
    // The engine supplies the speech event and decides who witnessed it.
    fn reply(engine: &mut Engine, speaker: &str, text: &str, line: &str) -> Result<Receipt, Error> {
        let request = engine.request(
            &format!("lead-{}", engine.revision()),
            Intent::Dialogue {
                text: text.into(),
                audience: [speaker.to_owned()].into(),
                interpretation: None,
            },
        );
        assert!(
            applies(engine, &request),
            "expected a private lead for {text}"
        );
        let proposal = Engine::proposal(&request)?;
        let preview = engine.preview(&request, &proposal)?;
        let record = PlayRecord {
            version: PLAY_VERSION,
            policy: POLICY_ID.into(),
            prompt_version: VERSION.into(),
            profile: PlayProfile {
                id: "private-sketch".into(),
                model_sha256: "a".repeat(64),
                runtime_revision: "b".repeat(40),
                template_sha256: "c".repeat(64),
                worker_sha256: "d".repeat(64),
                profile_manifest_sha256: "e".repeat(64),
                context_tokens: 4096,
                director_tokens: 350,
                narrator_tokens: 350,
                deadline_ms: 5000,
                repair_limit: 0,
            },
            repairs: 0,
            fallback: false,
            interpretation: None,
            narration: NarrationDocument {
                text: line.into(),
                speaker: speaker.into(),
                event_ids: preview
                    .events()
                    .iter()
                    .map(AcceptedEvent::sequence)
                    .collect(),
            },
            stages: vec![StageTiming {
                stage: "total".into(),
                elapsed_ms: 0,
            }],
            context: None,
            context_policy: None,
            story_presentation: None,
            scene: None,
        };
        engine.commit_play(&request, &proposal, &record)
    }

    const RECALL: &str = "What did I show you?";
    const SHOW_AGAIN: &str = "Could you show me again?";
    const LANTERN: &str = "You showed me a sketch of the lantern.";

    #[test]
    fn proposed_comparison_does_not_create_a_memory() {
        let mut engine = quay();
        let plan = "If I sketch a lantern, could you compare it?";
        let (view, topic) = sketch_topic(&engine, "mira", plan).unwrap();
        assert!(view == View::ProposedComparison);
        assert_eq!(topic, "lantern");
        reply(
            &mut engine,
            "mira",
            plan,
            "Could you show me the sketch and the original lantern?",
        )
        .unwrap();
        assert!(matches!(
            reply(&mut engine, "mira", RECALL, LANTERN),
            Err(Error::Narration)
        ));
        assert_eq!(engine.receipts().len(), 1);
        reply(&mut engine, "mira", RECALL, SHOW_AGAIN).unwrap();
    }

    #[test]
    fn private_sketch_recall_survives_replay_without_teaching_a_bystander() {
        let mut engine = quay();
        reply(
            &mut engine,
            "mira",
            "I sketch a lantern.",
            "What does the sketch show about the lantern?",
        )
        .unwrap();
        assert!(matches!(
            reply(&mut engine, "oren", RECALL, LANTERN),
            Err(Error::Narration)
        ));
        reply(&mut engine, "oren", RECALL, SHOW_AGAIN).unwrap();

        let mut resumed = Engine::replay(engine.seed().clone(), engine.receipts()).unwrap();
        let (view, topic) = recalled_drawing(&resumed, "oren");
        assert!(view == View::Unavailable);
        assert!(topic.is_empty());
        let (view, topic) = recalled_drawing(&resumed, "mira");
        assert!(view == View::RecallSketch);
        assert_eq!(topic, "lantern");
        assert!(matches!(
            reply(
                &mut resumed,
                "mira",
                RECALL,
                "You showed me a sketch of the tower."
            ),
            Err(Error::Narration)
        ));
        reply(&mut resumed, "mira", RECALL, LANTERN).unwrap();
    }
}
