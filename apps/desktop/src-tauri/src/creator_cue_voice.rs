//! The witness owns the opinion and any improvised verse. Never ask
//! generation to reconstruct a witnessed action or an earlier quotation.
use super::{free_voice, Fallback, Generation, Role};
use locallore::engine::{CueReply, ExpressiveCue};
use serde_json::{json, Value};

pub(super) fn speak(
    field: &str,
    prompt: String,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // Bound a practical suggestion to one spoken sentence. A long list can
    // otherwise hit the token limit before the model closes its object.
    let pattern = match field {
        "suggestion" | "comparison" => r"^[A-Za-z][a-zA-Z ,’'-]{12,164}[.!]$",
        _ => r"^[^?\n]{7,192}[.!]$",
    };
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 84,
        schema: Some(json!({
            "type":"object","properties":{(field):{"type":"string","pattern":pattern}},
            "required":[field],"additionalProperties":false
        })),
    })
    .ok()?;
    let data: Value = serde_json::from_str(&raw).ok()?;
    let line = data[field]
        .as_str()?
        .trim()
        .split_inclusive(['.', '!'])
        .next()?
        .trim();
    let lower = line.to_lowercase().replace('’', "'");
    if line.chars().count() > 138
        || line.trim_end_matches(['.', '!']).ends_with([' ', ',', '-'])
        || line.chars().any(char::is_control)
        || line.contains(['*', '[', ']', '<', '>', '"', ':', '?'])
        || [
            "i saw you",
            "the audience ",
            "the partner",
            "her partner",
            "his partner",
            "i see you",
            "you decided",
            "you must",
            "your turn",
            "the performer",
            "the visitor",
            "i tapped",
            "you have to",
            "i remember you",
            "you meant",
            "you wanted",
            "i heard ",
            "we agreed",
            "we proved",
            "you were trying",
            "i didn't see",
            "i couldn't see",
        ]
        .iter()
        .any(|w| lower.contains(w))
    {
        return None;
    }
    Some(line.into())
}

// Request an actual utterance rather than a description of making one.
// Sound effects can be much shorter than a sentence of dialogue.
fn voice_effect(
    invitation: &str,
    image: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let hum = invitation
        .split(|c: char| !c.is_alphabetic())
        .any(|w| w.eq_ignore_ascii_case("hum"));
    let pattern = if hum {
        r"^[HhMm][MmNnHh ,.~!-]{3,25}$"
    } else {
        r"^[A-Za-z][a-zA-Z! ,.~'-]{2,54}$"
    };
    let prompt = if hum {
        format!("Hum a little wordless tune for {image}. Spell the melody in short and long humming sounds with pauses.")
    } else if invitation.to_lowercase().contains("of your own") {
        format!("Write a little rhythmic pattern in sound words for {image}. Spell out at least two beats. Just the sounds, no explanation.")
    } else {
        format!("For a live performance about {image}, your partner asks {}. Perform ONE sound effect out loud. Spell out the noises with rhythmic syllables. No description, just the sounds.",json!(invitation))
    };
    let raw=generate(Generation{role:Role::Narrator,prompt,max_tokens:64,
        schema:Some(json!({"type":"object","properties":{"sound":{"type":"string","pattern":pattern}},"required":["sound"],"additionalProperties":false}))}).ok()?;
    let data: Value = serde_json::from_str(&raw).ok()?;
    let sound = data["sound"]
        .as_str()?
        .trim()
        .trim_end_matches([',', '-', ' ']);
    if !sound.is_ascii() {
        return None;
    }
    let lower = sound.to_lowercase();
    if hum && lower.chars().filter(|c| *c == 'm').count() < 2 {
        return None;
    }
    if sound.len() < 3
        || sound.len() > 48
        || lower.split_whitespace().any(|word| {
            matches!(
                word,
                "i" | "say"
                    | "the"
                    | "this"
                    | "my"
                    | "a"
                    | "your"
                    | "you"
                    | "of"
                    | "and"
                    | "with"
                    | "sound"
                    | "it"
                    | "is"
                    | "to"
                    | "an"
                    | "for"
            )
        })
    {
        return None;
    }
    let sound = format!("{}{}", sound.get(..1)?.to_ascii_uppercase(), &lower[1..]);
    Some(if sound.ends_with(['!', '.', '~']) {
        sound.to_owned()
    } else {
        format!("{sound}!")
    })
}

// Only resolve a spoken preference. A reply here never performs the
// requested action, allocates equipment or binds either participant.
fn preference(
    speaker: &str,
    motion: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = question.trim_end_matches('?');
    let lower = question.to_ascii_lowercase();
    let (left, right) = lower.split_once(" or ")?;
    let alternatives = left
        .strip_prefix("would you ")
        .or_else(|| left.strip_prefix("should i "))
        .or_else(|| left.rsplit_once(" as ").map(|(_, s)| s))
        .or_else(|| left.strip_prefix("would that feel "))
        .or_else(|| left.strip_prefix("is it "))?;
    if [alternatives, right]
        .iter()
        .any(|s| s.trim().is_empty() || s.len() > 55 || s.contains(['"', ':', '?', '*']))
        || right.contains(" or ")
    {
        return None;
    }
    let a = alternatives.replace(" my ", " your ");
    let b = right.replace(" my ", " your ");
    let prompt=format!("You're {speaker}. Your friend just performed this gesture: {motion}. Your friend asks: {}. Pick your preference.",json!(question));
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 55,
        schema: Some(json!({
            "type":"object","properties":{"choice":{"type":"string","enum":[a,b]}},
            "required":["choice"],"additionalProperties":false
        })),
    })
    .ok()?;
    let data: Value = serde_json::from_str(&raw).ok()?;
    let selected = data["choice"].as_str()?;
    if selected != a && selected != b {
        return None;
    }
    let pick = if lower.starts_with("would you ") {
        format!("I'd {selected}")
    } else {
        let mut letters = selected.chars();
        format!("{}{}", letters.next()?.to_uppercase(), letters.as_str())
    };
    // A reason is optional. The voice may explain its opinion, never narrate
    // the next action or swap the speaker and the performer.
    let prompt = format!(
        "My movement: I {}. My question: {}. Your answer: {pick}. Explain to me why in one short sentence. Speak directly to me. No names or stage directions.",
        motion.replace("your ", "my "), json!(question)
    );
    let reason = speak("reason", prompt, generate).filter(|line| {
        let lower = line.to_lowercase();
        !line.eq_ignore_ascii_case(&format!("{pick}."))
            && !speaker.split_whitespace().any(|name| {
                lower
                    .split_whitespace()
                    .any(|w| w.eq_ignore_ascii_case(name))
            })
            && !lower.split_whitespace().any(|w| {
                matches!(
                    w,
                    "he" | "she" | "his" | "her" | "friend" | "they" | "their"
                )
            })
            && !lower.contains("i'm ")
            && !lower.contains("my ")
            && !lower.starts_with("i ")
    });
    Some(match reason {
        Some(line) => format!("{pick}. {line}"),
        None => format!("{pick}."),
    })
}

// Keep a hypothetical prediction separate from a reaction to a witnessed attempt.
fn rehearsal_voice(
    speaker: &str,
    style: &str,
    room: &str,
    cue: &ExpressiveCue,
    question: &str,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let motion = &cue.motion;
    let considering = cue.reply == CueReply::Explore;
    let question = if question.is_empty() {
        draft.trim()
    } else {
        question
    };
    if question.contains(" or ") {
        if let Some(line) =
            preference(speaker, motion, question, generate).filter(|s| s.chars().count() >= 3)
        {
            return Some(line);
        }
    }
    let practical = [
        "look for",
        "missing",
        "tell which",
        "compare",
        "measure",
        "check",
        "watch for",
    ]
    .iter()
    .any(|s| draft.to_lowercase().contains(s));
    let previous = match &cue.reply {
        CueReply::Attempt(_, previous) => previous.as_str(),
        _ => "",
    };
    if !considering && !previous.is_empty() && !question.contains('?') && !practical {
        // A short go-ahead has a new purpose. The player made the
        // movement. Respond to it rather than predicting it again.
        let fact =
            format!("Earlier idea: {previous}. Now the visitor actually does this: {motion}.");
        let direction = "Ask if they could adjust one visible detail to help you compare. Mention the body part or object, use you for the visitor, and leave the choice to them.";
        if let Some(line) = free_voice::follow(speaker, style, &fact, direction, generate) {
            let words = super::named_parties::tokens(&line);
            if !words
                .iter()
                .any(|w| matches!(w.as_str(), "my" | "their" | "visitor"))
                && super::named_parties::tokens(motion)
                    .iter()
                    .any(|w| w.len() > 3 && w != "your" && words.contains(w))
            {
                return Some(line);
            }
        }
    }
    if practical {
        let context = if previous.is_empty() { draft } else { previous };
        let facts = format!("{draft} {motion} {previous} {room}").to_lowercase();
        let prompt = if !considering {
            format!("You are watching this demonstration: {motion}. The original aim was {}. Your partner asks {}. Suggest one visible difference to look for in twelve words. Begin with Watch.",json!(previous),json!(draft))
        } else {
            format!("My question: {}. My method: I {}. Tell me one thing to compare with and without it. Say exactly what to look for, in ten words. Begin with Compare.",json!(context),motion.replace("your ","my "))
        };
        let grounded = |line: &String| {
            let l = line.to_lowercase();
            !l.contains("my ")
                && l.split(|c: char| !c.is_alphabetic()).any(|w| {
                    w.len() > 3
                        && !matches!(
                            w,
                            "what"
                                | "with"
                                | "your"
                                | "that"
                                | "this"
                                | "could"
                                | "would"
                                | "when"
                                | "look"
                                | "should"
                                | "have"
                        )
                        && facts.contains(w)
                })
        };
        if let Some(line) = speak("suggestion",prompt,generate).filter(grounded)
                .or_else(||speak("comparison",format!("A friend asks {}. They propose: {motion}. What difference could they notice? Give a concrete suggestion in twelve words.",json!(context)),generate).filter(grounded)) {
                return Some(line);
            }
    }
    let owns_action = |line: &str| {
        let l = line.to_lowercase().replace('’', "'");
        !l.contains("my ")
            && !l.starts_with("i ")
            && !l.starts_with("i'm ")
            && !l.contains("your friend")
            && !l.contains("my friend")
            && !l.contains("could could")
            && !l.contains("might might")
    };
    if !considering {
        let prompt=format!("The earlier question was {}. Now your friend does this: {motion}. They ask: {}. Tell them what the change makes you think of in ten words. Refer to a concrete detail of this movement. Address them directly.",json!(previous),json!(question));
        if let Some(line) = speak("impression", prompt, generate).filter(|l| owns_action(l)) {
            return Some(line);
        }
    }
    let condition = if considering {
        "This is only an idea. Predict one specific effect of this movement. What might it suggest to a viewer? Use might or could."
    } else {
        "Your friend just did it. Interpret what their movement might convey. Answer the question with one visible detail."
    };
    let prompt=format!("You are {speaker} at {room}. Movement under discussion: {motion}. Your friend's words: {}. {condition} Speak directly to them in under 16 words.",json!(question));
    let useful = |line: &String| {
        let l = line.to_lowercase();
        owns_action(line)
            && !l.starts_with("what if")
            && !l.starts_with("could you")
            && !l.contains("of life")
            && !l.contains(motion)
            && !l.contains("i saw")
            && !l.contains("i watched")
            && !l.contains("my friend")
            && (!considering
                || ["could", "might", "would", "perhaps", "maybe"]
                    .iter()
                    .any(|w| l.contains(w)))
    };
    // When the idea has a physical target, preserve what the player
    // wants to try. Don't ask the model for symbolism first. An incidental
    // flourish is fine as long as there's something here to act on.
    if considering {
        if let Some((setup, _)) = motion.split_once(" with your ") {
            if let Some((_, subject)) = setup.split_once(' ') {
                let target = super::named_parties::tokens(subject);
                let anchored = |text: &str| {
                    let words = super::named_parties::tokens(text);
                    target.iter().any(|t| {
                        t.len() >= 3
                            && !matches!(t.as_str(), "the" | "your" | "our" | "this" | "that")
                            && words
                                .iter()
                                .any(|w| w.trim_end_matches('s') == t.trim_end_matches('s'))
                    })
                };
                let practical = format!(
                    "You are {speaker} in {room}. {style} The visitor asks {}. If they {}, what would change about {subject}? Mention {subject}. Offer one specific advantage or drawback to check. Speak directly to the visitor in one short sentence using might or could.",
                    json!(draft), motion.replace("your ", "their ")
                );
                if let Some(answer) = free_voice::spoken_reply(speaker, draft, practical, generate)
                    .filter(|s| useful(s) && anchored(s) && !s.contains("their "))
                {
                    return Some(answer);
                }
                // Keep the fallback question focused even if style context
                // makes a smaller model change the subject.
                let purpose = format!("A friend asks if they could {}. Ask a short question to find out what they hope to change about {subject}. Use the word {}.",
                    motion.replace("your ", "their "), target.last()?);
                if let Some(line) = free_voice::spoken_reply(speaker, draft, purpose, generate)
                    .filter(|s| free_voice::question(s) && anchored(s) && owns_action(s))
                {
                    return Some(line);
                }
                let direction = format!("Ask what they want to change about {subject}. Mention {subject} in the question. Address them as you.");
                if let Some(line) = free_voice::follow(speaker, style, draft, &direction, generate)
                    .filter(|s| anchored(s) && owns_action(s))
                {
                    return Some(line);
                }
            }
        }
    }
    speak("possibility", prompt, generate)
        .filter(useful)
        .or_else(|| {
            speak("impression", format!("If you {motion}, what could it suggest? Give a specific visual impression. Start with It could. Ten words."),generate)
                .filter(useful)
        })
        .or_else(|| {
            let image = format!(
                "Imagine this movement: {motion}. Give a concrete comparison based on its speed, shape or sound in one sentence. Begin with It might resemble.",
            );
            speak("impression", image, generate).filter(useful)
        })
        .or_else(|| free_voice::follow(speaker,style,motion,"Ask which part of the proposed gesture matters most.",generate).filter(|s|{
           let words=s.to_lowercase();
           motion.split_whitespace().any(|w|w.len()>3 && w!="your" && words.contains(w.trim_end_matches('s')))
        }))
        .or_else(|| {
            // Don't lose a valid pending idea because one rendering of
            // the question failed a word-overlap check.
            let task=format!("Your friend might {}. Ask what effect they want that action to have.",motion.replace("your ", "their "));
            free_voice::follow(speaker,"",motion,&task,generate)
        })
}

// Give the model a concrete conversational task instead of treating an
// unfamiliar action as a writing prompt. The witnessed part is not sampled.
fn react_to_move(
    scene: &locallore::host::creator_voice::WayfindingScene,
    cue: &ExpressiveCue,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let speaker = scene.speaker.as_str();
    let room = scene.here.as_str();
    let prior = scene.last_shared_movement.as_deref();
    let style = scene.disposition.as_str();
    let motion = &cue.motion;
    let evidence = format!("I saw you {motion}.");
    let question = draft.rsplit(['.', '!', ';', '\n']).next()?.trim();
    let question = question
        .split_once(',')
        .filter(|(name, _)| {
            speaker
                .split_whitespace()
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(name.trim()))
        })
        .map_or(question, |(_, q)| q.trim());
    let stage = cue.stage.as_ref().map_or("", |(s, _)| s.as_str());
    if cue.reply == CueReply::Remember {
        let prompt=format!("You're {speaker}. {evidence} Ask your friend a question about this specific gesture, such as what it meant to them. Only ask about the gesture.");
        let follow = free_voice::follow(speaker, "", motion, &prompt, generate).filter(|s| {
            let lower = s.to_lowercase();
            !lower.contains("when i ") && !lower.contains("to me") && !lower.contains("my ")
        });
        return Some(follow.map_or_else(|| evidence.clone(), |line| format!("{evidence} {line}")));
    }
    let choice = question.contains(" or ");
    if matches!(cue.reply, CueReply::Explore | CueReply::Attempt(..)) {
        return rehearsal_voice(speaker, style, room, cue, question, draft, generate);
    }
    if choice {
        if let Some(opinion) = preference(speaker, motion, question, generate) {
            return Some(format!("{stage} {opinion}").trim().into());
        }
    }
    let practical = question
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|w| {
            matches!(
                w,
                "tell"
                    | "reveal"
                    | "prove"
                    | "establish"
                    | "learn"
                    | "test"
                    | "compare"
                    | "demonstrate"
                    | "comparison"
                    | "difference"
                    | "different"
                    | "check"
            )
        });
    let task = if choice {
        "Choose between those options with a concrete reason. Start with I'd and include because."
    } else if practical {
        "Explain what could be different between attempts. Name the specific thing to compare. Suggest a simple test without reporting an outcome."
    } else if question.to_lowercase().contains("next") {
        "Invent a DIFFERENT movement in response to what they did. Describe the next action you'd like to try, starting with I'd."
    } else {
        "What could this gesture reveal or suggest? Give a specific possible interpretation in direct reply."
    };
    let words = |s: &str| {
        s.to_lowercase()
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| {
                w.len() >= 3
                    && ![
                        "the", "and", "you", "your", "with", "that", "this", "what", "which",
                        "then", "would", "just", "could", "should", "before", "about", "more",
                        "think", "when", "have", "make", "there", "next", "into", "from", "one",
                        "let", "how",
                    ]
                    .contains(w)
            })
            .map(|w| w.trim_end_matches('s').to_owned())
            .collect::<Vec<_>>()
    };
    // A joint suggestion can follow a movement. The movement is already
    // narrated in the stage line. Answer the decision rather than inviting
    // the speaker to guess why the visitor made the gesture.
    let earlier = prior.filter(|_| practical).unwrap_or("");
    let anchors = words(&format!("{motion} {stage} {earlier} {question}"));
    let movement = words(motion);
    let relevant = |reply: &String| {
        let lower = reply.to_lowercase().replace('’', "'");
        let terms = words(reply);
        ![
            "how about this line",
            "as an ai",
            "the player",
            "the character",
            "i can't see",
            "i cannot see",
            "i didn't see",
            "i suggest you rephrase",
            "i'm not sure if i should",
            "my movement",
            "your intention is",
            "you're trying",
            "you were trying",
            "as a language",
            "my gesture",
            "communicate effectively",
            "i'm looking",
            "your own perspective",
            "i see through",
            "i just saw",
            "could that",
            "does that",
            "the visitor",
        ]
        .iter()
        .any(|p| lower.contains(p))
            && reply.split_whitespace().count() >= 5
            && reply.chars().count() <= 148
            && (!choice
                || lower.contains("because")
                || lower.contains("so ")
                || lower.contains(" to "))
            && !movement.windows(4).any(|part| terms.starts_with(part))
            && (terms.iter().any(|w| anchors.contains(w))
                || choice && lower.starts_with("i'd")
                || (question.contains("next") && lower.starts_with("i'd")))
    };
    let prompt=format!("{speaker}, you are watching a friend at {room}. {stage} They {}. Their question to you is {}. {task} Give one specific spoken answer in under 18 words.",motion.replace("your ","their "),json!(question));
    let plan = (question.ends_with('?') && !choice && earlier.is_empty()).then(|| {
        let subject = words(question);
        if subject.is_empty() {
            return None;
        }
        let intent = generate(Generation {
            role: Role::Director,
            prompt: format!("Classify the question: {} Answer new if the speaker suggests a plan or asks how to proceed, past if they ask what happened earlier, other for meaning or appearance.", json!(question)),
            schema: Some(json!({
                "type":"object","properties":{"kind":{"enum":["new","past","other"]}},
                "required":["kind"],"additionalProperties":false
            })),
            max_tokens: 15,
        }).ok()?;
        if serde_json::from_str::<Value>(&intent).ok()?["kind"] != "new" {
            return None;
        }
        // The gesture is the prop. Keep a line break in the turn record
        // without letting it separate the question from the demonstration
        // in the performance prompt. Even a retry needs the means at hand.
        let gesture = draft.split_whitespace().collect::<Vec<_>>().join(" ");
        let mime = movement.iter().any(|w| matches!(w.as_str(), "mime" | "miming" | "pretend" | "imitate"));
        // "Into" can signal either a shape or an actual container.
        // Keep both available to the speaker, without assuming an extra
        // prop or putting a performed action into the speaker's mouth.
        if mime || motion.split_whitespace().any(|w| w == "into") {
            let shown = gesture.split_once(' ').filter(|(who, _)| who.eq_ignore_ascii_case("i"))
                .map(|(_, action)| action);
            let direction = if mime {
                format!("A friend pretends to be something: {gesture} What can they do with that gesture to make the effect clearer? Give one short direction, mentioning a body part.")
            } else {
                format!("I show you a movement: {gesture} Answer my question with direct advice. Use only what you see in that gesture, and keep it to a single direction.")
            };
            let adjustment = shown.map(|text| format!("I am showing you how I {text} Give me a direction using only what is in my hands or the shape of my hands. One short practical sentence."));
            let advice = format!("Your friend asks this while showing you a gesture: {gesture} Directly answer them with advice in twelve words using only what they just showed you.");
            let mut relevant_tip = None;
            let focus = question.split_once(char::is_whitespace)
                .filter(|(first, _)| matches!(first.to_ascii_lowercase().as_str(),
                    "will" | "can" | "may" | "does" | "did" | "are" | "was"))
                .map_or(question, |(_, rest)| rest);
            let new_subject = words(focus);
            for attempt in std::iter::once(direction).chain(adjustment).chain([advice]) {
                if let Some(line) = speak("suggestion", attempt, generate).filter(|s| {
                    relevant(s) && !super::spoken_question::echoes_player(question, s)
                        && !s.split_whitespace().any(|w| w == "I")
                        && !s.starts_with("My ")
                }) {
                    // Prefer a tip that answers the question as well as
                    // referring to the gesture. A shared noun like "hand"
                    // on its own doesn't necessarily cover the new topic.
                    if mime || words(&line).iter().any(|w| new_subject.contains(w) && !movement.contains(w)) {
                        return Some(line);
                    }
                    relevant_tip.get_or_insert(line);
                }
            }
            return relevant_tip;
        }
        let reaction = format!(
            "You are {speaker} at {room}. You watch your friend {}. They ask you: {} Give them one practical suggestion for their idea using what is here. Reply directly in under 18 words.",
            motion.replace("your ", "their "), json!(question)
        );
        let alternative = format!(
            "A friend asks: {} You have just seen them {}. Tell them one change you would suggest or what you would be concerned about. One brief spoken sentence.",
            json!(question), motion.replace("your ", "their ")
        );
        let method = format!(
            "A colleague asks {} What could they try with what they are holding? Give one specific suggestion. Use one short sentence.",
            json!(draft)
        );
        [reaction, method, alternative].into_iter().find_map(|prompt| {
            speak("suggestion", prompt, generate).filter(|s| {
                let terms = words(s);
                relevant(s) && !super::spoken_question::echoes_player(question, s)
                    && scene.unsupported_object(draft, s).is_none()
                    && terms.iter().any(|word| subject.contains(word))
                    && terms.iter().any(|word| !subject.contains(word))
            })
        })
    }).flatten();
    let line = if plan.is_some() {
        plan
    } else if practical && !earlier.is_empty() {
        // Use the prior demonstration visible to this audience. A proposal
        // for a comparison is neither a finding nor another performed move.
        let prompt = format!(
            "First you did this: {earlier}. This time you {motion}. You ask me: {}. Suggest how to compare these two attempts in sequence. Start with Try. Fewer than fourteen words.",
            json!(question)
        );
        speak("suggestion", prompt, generate)
            .filter(relevant)
            .or_else(|| {
                let prompt = format!(
                    "Answer {}. First {earlier}, then you {motion}. What could change? One sentence. Begin with Look for.",
                    json!(question)
                );
                speak("comparison", prompt, generate).filter(relevant)
            })
    } else if choice || practical {
        speak(
            "opinion",
            format!(
                "{} I ask: {}. {task} Answer me in one short sentence.",
                draft.split(['.', '!']).next()?,
                json!(question)
            ),
            generate,
        )
        .filter(relevant)
    } else {
        None
    }
    .or_else(|| speak("answer", prompt, generate).filter(relevant))
    .or_else(|| {
        speak(
            "reply",
            format!(
                "{} My question: {}. {task} Respond to me with one concrete idea in 12 words.",
                draft.split(['.', '!']).next()?,
                json!(question)
            ),
            generate,
        )
        .filter(relevant)
    })
    .or_else(|| {
        free_voice::draft(
            speaker,
            &evidence,
            question,
            &format!("{task} Start with a detail about what you saw. One sentence."),
            generate,
        )
        .filter(relevant)
    })
    .or_else(|| {
        free_voice::follow(
            speaker,
            style,
            &evidence,
            "Ask what they hoped to learn about a specific detail of the movement.",
            generate,
        )
    })?;
    Some(format!("{stage} {line}").trim().into())
}

pub(super) fn respond(
    scene: &locallore::host::creator_voice::WayfindingScene,
    cue: &ExpressiveCue,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let speaker = scene.speaker.as_str();
    let style = scene.disposition.as_str();
    let respond = |line: &str| {
        format!(
            "Open scene: {}",
            json!({"act":"respond","rehearsal":true,"interrupted":true,"expressive_cue":cue.motion,"original":draft,"line":line})
        )
    };
    if cue.reply == CueReply::Explore {
        if let Some(line) = super::open_scene::improv::plan_reply(scene, draft, &mut generate) {
            return Some(respond(&line));
        }
    }
    let stage = cue.stage.as_ref().map_or("", |(s, _)| s.as_str());
    let image = &cue.image;
    if image.is_empty()
        && matches!(
            cue.reply,
            CueReply::React | CueReply::Remember | CueReply::Explore | CueReply::Attempt(..)
        )
    {
        if matches!(cue.reply, CueReply::React) {
            if let Some(line) = super::opening_question::assess_change(scene, draft, &mut generate)
            {
                return Some(respond(&line));
            }
            if let Some((_, question)) = draft.trim().rsplit_once(['.', '!', ';', '\n']) {
                if let Some(line) =
                    super::spoken_question::unverified_count(scene, draft, question, &mut generate)
                {
                    return Some(respond(&line));
                }
                if let Some(line) =
                    super::open_scene::recommend(scene, draft, question, &mut generate)
                {
                    return Some(respond(format!("{stage} {line}").trim()));
                }
            }
            if let Some(line) =
                super::spoken_question::check_perception(scene, draft, &cue.motion, &mut generate)
            {
                return Some(respond(&line));
            }
        }
        return react_to_move(scene, cue, draft, &mut generate).map(|s| respond(&s));
    }
    if let Some(invitation) = cue.invitation(draft) {
        // Addressing someone by name shouldn't make them sing their own
        // name back. Keep the exact address in the interpreted turn.
        let name = speaker.split_whitespace().next()?;
        let invitation = invitation
            .split_once(',')
            .filter(|(who, _)| {
                who.trim().eq_ignore_ascii_case(name) || who.trim().eq_ignore_ascii_case(speaker)
            })
            .map_or(invitation, |(_, words)| words.trim_start());
        let lyrics = invitation.split_whitespace().any(|w| {
            matches!(
                w.trim_matches(|c: char| !c.is_alphabetic())
                    .to_ascii_lowercase()
                    .as_str(),
                "sing" | "lyrics" | "verse" | "rhyme" | "line"
            )
        });
        let contribution=(!lyrics).then(||voice_effect(invitation,image,&mut generate)).flatten().or_else(||{
            let prompt=format!("Your duet partner just suggested {image} with a gesture and asks: {}. As {speaker}, perform your contribution now in your own voice. Write ONLY what we hear: a playful sound in syllables or a sung line. No explanation. Eight words at most.",json!(invitation));
            speak("performance",prompt,&mut generate)
                .filter(|s| !s.contains(name) && !s.to_lowercase().starts_with("i can"))
                .or_else(||speak("verse",format!("Write one short playful line of an original song about {image}."),&mut generate))
        });
        if let Some(words) = contribution {
            let line = format!("{stage} {words}").trim().to_owned();
            return Some(format!(
                "Open scene: {}",
                json!({"act":"respond","rehearsal":true,"duet":true,"expressive_cue":cue.motion,"original":draft,"line":line})
            ));
        }
    }
    let part = match &cue.reply {
        CueReply::Quote(prior) => {
            let after = free_voice::follow(
                speaker,
                style,
                prior,
                "Ask whether they'd like to add a sound or change the rhythm.",
                &mut generate,
            )?;
            return Some(respond(&format!("I said, “{prior}” {after}")));
        }
        CueReply::Improvise(previous) => {
            let prompt = format!(
                "Your partner says {}. Sing a line about {image}. Just the lyrics, eight words.",
                json!(draft)
            );
            return speak("lyric", prompt, &mut generate)
                .filter(|l| !previous.contains(l) && !l.starts_with("I will"))
                .or_else(|| {
                    speak(
                        "verse",
                        format!("Give me an eight word verse about {image}."),
                        &mut generate,
                    )
                })
                .map(|s| respond(&s));
        }
        CueReply::Remember => {
            let observation = format!("I saw you {}. It reminded me of {image}.", cue.motion);
            let prompt=format!("You're {speaker}. {style} Your partner made you think of {image}. Name one feeling that gives you in six words. Start with I.");
            if let Some(feeling) = speak("feeling", prompt, &mut generate) {
                return Some(respond(&format!("{observation} {feeling}")));
            }
            let question = free_voice::follow(
                speaker,
                style,
                image,
                "Ask about adding another sound.",
                &mut generate,
            )?;
            return Some(respond(&format!("{observation} {question}")));
        }
        CueReply::RecalledDiscussion => {
            if !image.is_empty() {
                let prompts = [
                    format!("You are {speaker}. {style} Your friend asks {}. You discussed an idea but didn't see them do it. Use the words {} and speak directly to them. Say what you didn't see in one sentence.", json!(draft), json!(image)),
                    format!("Change this sentence into its negative. Keep every detail. I saw you {image}."),
                ];
                for prompt in prompts {
                    if let Some(line) =
                        free_voice::spoken_reply(speaker, draft, prompt, &mut generate)
                            .filter(|s| cue.denies_seeing_proposal(s))
                    {
                        return Some(respond(&line));
                    }
                }
            }
            let question = free_voice::follow(
                speaker,
                style,
                "We only talked about the performance.",
                "Ask what to do instead.",
                &mut generate,
            )?;
            return Some(respond(&format!("We only talked about it. {question}")));
        }
        CueReply::Explore | CueReply::Attempt(..) => return None,
        CueReply::Reflect => {
            let prompt=format!("You're {speaker}. Your friend is describing an idea, not performing it. They say {}. React to their image with a possible interpretation in twelve words.", json!(draft));
            speak("possibility", prompt, &mut generate)?
        }
        CueReply::Discuss if image.is_empty() => {
            let prompt = format!("An idea we dropped: {}. We won't do that. As {speaker}, suggest one different gesture. Start with We could. No need to explain.", cue.motion);
            speak("alternative", prompt, &mut generate)
                .filter(|s| !s.to_lowercase().contains(&cue.motion))
                .or_else(|| {
                    free_voice::follow(
                        speaker,
                        style,
                        draft,
                        "Ask what to try instead.",
                        &mut generate,
                    )
                })?
        }
        CueReply::Discuss => {
            let prompt=format!("You are {speaker}. Your partner says {}. No gesture happened. Respect their choice. Suggest a different way to suggest {image} in ten words.",json!(draft));
            speak("reply", prompt, &mut generate).or_else(|| {
                free_voice::follow(
                    speaker,
                    style,
                    draft,
                    "Ask about an alternative.",
                    &mut generate,
                )
            })?
        }
        CueReply::React => {
            let tail = draft.rsplit_once(image.as_str()).map_or("", |(_, s)| s);
            let terms = tail.to_lowercase().replace('’', "'");
            let has = |words: &[&str]| {
                terms
                    .split(|c: char| !c.is_alphabetic())
                    .any(|w| words.contains(&w))
            };
            if (has(&["don", "not", "no", "wait", "without"])
                && has(&["sound", "sing", "add", "noise", "join", "hum"]))
                || (has(&["stay", "keep", "remain"]) && has(&["quiet", "silent"]))
            {
                let answer = speak("reply", format!(
                    "Your partner says {}. In your own words, agree to watch quietly without joining in. Start with I. One short line.",
                    json!(tail)), &mut generate)
                    .filter(|s| {
                        let lower=s.to_lowercase();
                        lower.starts_with('i') && ["quiet","watch","listen","turn","silent","wait","hold","stay","out","alone"].iter().any(|w|lower.contains(w))
                    })
                    .or_else(|| free_voice::follow(speaker,style,tail,"Ask when it will be your turn to join in.",&mut generate))?;
                return Some(respond(format!("{stage} {answer}").trim()));
            }
            let task = if draft.contains('?') {
                "Answer their question with your opinion and a reason. Speak to them directly."
            } else {
                "Offer to add one specific sound of your own."
            };
            let prompt=format!("Your partner says {}. You are {speaker}. {task} Give one short spoken line about {image} in eight words.",json!(draft));
            let own_voice = |line: &String| {
                let lower = line.to_lowercase();
                !cue.motion
                    .split_whitespace()
                    .zip(cue.motion.split_whitespace().skip(1))
                    .any(|(a, b)| a == "your" && lower.contains(&format!("my {b}")))
            };
            speak("reply", prompt, &mut generate)
                .filter(own_voice)
                .or_else(|| {
                    speak(
                        "suggestion",
                        format!("Suggest a sound to go with {image}. Ten words or less."),
                        &mut generate,
                    )
                    .filter(own_voice)
                })
                .or_else(|| {
                    free_voice::follow(
                        speaker,
                        style,
                        image,
                        "Ask about a new sound to accompany the movement.",
                        &mut generate,
                    )
                })?
        }
    };
    Some(respond(format!("{stage} {part}").trim()))
}
