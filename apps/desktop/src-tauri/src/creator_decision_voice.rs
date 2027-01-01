//! Voice a decision after commit. The saved ruling and the player's own
//! words are separate from this optional performance.
use super::{CreatorVoiceContext, Fallback, Generation, Role};
use locallore::host::creator_voice::DecisionVoice;
use serde_json::{json, Value};

pub(super) fn speak(
    context: &CreatorVoiceContext,
    decision: &DecisionVoice,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    use DecisionVoice::*;
    let (facts, instruction, start) = match decision {
        AskInPrivate => (
            json!({"others listening":true}),
            "You're in a crowd. Someone wants to make you a private promise. Speak directly to that person and ask to be alone with them first. One sentence, state why you need privacy.",
            "(Let's|Can we|Could we|I'd like to|I would rather|Please)",
        ),
        HeardDisclosure => (
            json!({"just heard":"a personal account"}),
            "A visitor just told you something personal. Speak directly to them. Thank them for what they shared or express a hesitation. One short sentence. No new details or promises.",
            "(I appreciate|Thank you|Thanks|I'm glad|I hear)",
        ),
        RespectSilence => (
            json!({"visitor":"chose silence"}),
            "Someone chooses not to share a secret. Why is their privacy important to you? Reply to them in one short sentence. No promises.",
            "(I understand|I respect|I appreciate|Thanks|That's|We can)",
        ),
        Confidence { subject } => (
            json!({"private subject":subject}),
            "The visitor has promised you discretion. React in your own voice, naming the subject. Say why you welcome their discretion. They have only just given their word. No one else knows about this conversation.",
            "(I trust you|Thank you|Thanks|I'm glad|I appreciate|It matters|It means a lot|I'm relieved)",
        ),
        Offer { tool, site } => (
            json!({"tool":tool,"position":site}),
            "Ask permission to sign a report of the test. Include its position. You have not signed.",
            "(Shall I|May I|Can I|Would you like me to|Do you want me to|Should I) (sign|put my name on)",
        ),
        Signed { tool, site } => (
            json!({"tool":tool,"position":site}),
            "Tell the visitor you signed your report of this test. Make clear it covers only the position you checked.",
            "(I signed|I've signed|My name is on|I put my name on)",
        ),
        Private => (
            json!({"decision":"no one else is to hear about the test"}),
            "Respect their privacy. Finish with a personal thought on trust. No further action or disclosure.",
            "(I('ll| will) keep|We('ll| will) keep|Let('s| us) keep|We can keep)",
        ),
        Recall { answer, invitation, .. } => {
            let (instruction,start)=match answer {
                Some(true)=>(
                    "Recall the visitor's YES. Name the event they accepted. The work is still to come.",
                    "(You (said yes to|accepted|agreed to)|I remember you (saying yes to|agreeing to|accepting))",
                ),
                Some(false)=>(
                    "Recall the visitor's NO. Name what they declined. Respect their choice.",
                    "(You (said no to|declined|turned down|chose not to)|I remember you (saying no to|declining))",
                ),
                None=>(
                    "The visitor has not answered. Say which invitation is still open. Don't take their place.",
                    "(I'm still waiting for your|I haven't heard your|You haven't (answered|decided about)|It's still up to you whether)",
                ),
            };
            (json!({"original invitation":invitation}),instruction,start)
        }
        Result { evidence, repeated } => {
            let (instruction, start) = if *repeated {
                ("Recall the witnessed outcome as a memory. Describe the image itself. Don't say what the visitor did.",
                "(I remember|I still remember|I can still see|I saw)")
            } else {
                ("React to the change you see right now. Use your own voice. Keep the subject and action of the witnessed outcome.",
                "(Look|There|I (can see|saw|knew|love)|That|It|Now|The|Watch)")
            };
            (json!({"witnessed outcome":final_image(evidence)}),instruction,start)
        }
    };
    // Only simple names may enter a grammar. Leave the performance to
    // the model but keep the scope of a signature in the sentence.
    let literal = |s: &str| {
        !s.is_empty()
            && s.len() <= 55
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '\''))
    };
    let tail = match decision {
        RespectSilence => r"[^.!?\n]{0,46}(privacy|private|silence|discretion|boundary|boundaries)[^.!?\n]{0,47}[.]".into(),
        AskInPrivate => r"(speak|talk|meet|discuss this) (alone|privately|in private)[^.!?\n]{0,56}[.?]".into(),
        Confidence { subject } if literal(subject) => {
            format!(r"[^.!?\n]{{0,38}}{} (private|confidential|secret|between us|to yourself)[^.!?\n]{{0,44}}[.!]", subject)
        }
        Signed{site,..}|Offer{site,..} if literal(site) => {
            let finish=if matches!(decision,Offer{..}){"[?]"}else{r"[.][ ](I|We|That|This|Let|It|My|No|Only|Just|Now|Nobody|One) [^.!?\n]{5,85}[.!]"};
            format!(r"(the|my|our|this) (report|record|account|statement|note)( (of|for|on|about) (our|my|the|that) (view|check|test|trial|observation|reading))? (at|from|by|near|on) the {}{finish}",site.to_lowercase())
        }
        Offer{..}=>r"[^.!?\n]{6,115}[?]".into(),
        Private=>r"(the|this|that|our|my) (check|report|account|test|record|finding|observation|notes) (private|between us|to ourselves|confidential|to myself)[.][ ](I (respect|value|trust|appreciate|know|think|understand)|That|It|Your|We|No) [^.!?\n]{5,85}[.!]".into(),
        Recall{answer,invitation,..}=>{
            // An ordinal distinguishes one event from another. Bind the
            // named event, not just whichever noun the model repeats.
            if let Some(event)=numbered_event(invitation).filter(|s|literal(s)) {
                let prefix=match answer {
                    Some(true)=>"(You (said yes to|accepted|agreed to take|agreed to join)|I remember you (saying yes to|agreeing to take|accepting)) (the|our|that)",
                    Some(false)=>"(You (said no to|declined|turned down|chose not to take)|I remember you (saying no to|declining)) (the|our|that)",
                    None=>"(I'm still waiting for your (reply|decision|answer) (about|on)|You haven't (answered about|decided about)|It's still up to you whether to take) the",
                };
                format!(r"^{prefix} {event}[^.!?\n]{{0,65}}[.!]$")
            } else {r"[^.!?\n]{5,125}[.!]".into()}
        }
        Result {evidence,repeated} => {
            let image=final_image(evidence);
            let words=image.split_whitespace().take(2).collect::<Vec<_>>();
            if let [article,noun] = words.as_slice() {
                if matches!(article.to_ascii_lowercase().as_str(),"the"|"a"|"an") && literal(noun) {
                    let opening=if *repeated {"(I remember|I still remember|I can still see|I saw) (how |seeing |when )?the"} else {"(The|Look, the|There, the|I (see|saw|love how|can see) the)"};
                    format!(r"^{opening} {} [^.!?\n]{{5,88}}[.!]$", noun)
                } else {r"[^.!?\n]{5,125}[.!]".into()}
            } else {r"[^.!?\n]{5,125}[.!]".into()}
        }
        _=>r"[^.!?\n]{5,125}[.!]".into(),
    };
    let pattern = if tail.starts_with('^') {
        tail
    } else {
        format!(r"^{start} {tail}$")
    };
    let close = matches!(decision, Signed { .. } | Private);
    let style = if close {
        "Say what you did. End with a personal line on why this matters to you. Two short sentences. Don't predict others' actions."
    } else {
        "One short sentence."
    };
    let motivation = if close {
        format!(" The visitor said {}.", json!(context.player_words()))
    } else {
        String::new()
    };
    let prompt = format!(
        "Speak as {} directly to the visitor. {} {} {}{} Evidence: {}. Say only what you know. No stage directions, new promises or scores.",
        context.speaker(), context.example_voice_direction(""), instruction, style, motivation, facts
    );
    // Give the actor a free first take. Use the narrower grammar only
    // for a repair if that take misses a required fact or changes the deal.
    for take in 0..2 {
        let grammar = if take == 0 {
            match decision {
                Offer { .. } => r"^[^.!?\n]{8,120}[?]$",
                Private | Signed { .. } => r"^[^.!?\n]{6,80}[.][ ][^.!?\n]{6,85}[.!]$",
                AskInPrivate => r"^[^.!?\n]{7,116}[.?]$",
                _ => r"^[^.!?\n]{7,132}[.!]$",
            }
        } else {
            pattern.as_str()
        };
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 90,
            prompt: match decision {
                AskInPrivate | RespectSilence | HeardDisclosure => instruction.to_owned(),
                Confidence { subject } if take == 0 => {
                    format!("Your friend just gave their word to keep {} private. Tell them why their discretion matters to you. Name the subject. Speak directly to them in one short sentence.",json!(subject))
                }
                Confidence { subject } => {
                    format!("A friend offered to keep {} private. In a single short sentence, thank them for keeping it private. Mention the subject by name.",json!(subject))
                }
                _ => prompt.clone(),
            },
            schema: Some(
                json!({"type":"object","properties":{"line":{"type":"string","pattern":grammar}},"required":["line"],"additionalProperties":false}),
            ),
        })?;
        let Ok(item) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let text = item["line"].as_str().unwrap_or("").trim();
        // The opening names the required decision. A request to keep the
        // account between us will naturally overlap that confirmation. Check
        // the freely spoken closing beat for parroting the player.
        let response = if close {
            text.split_once(". ").map_or(text, |(_, last)| last)
        } else {
            text
        };
        if !text
            .to_lowercase()
            .starts_with(&context.speaker().to_lowercase())
            && grounded(text, decision)
            && !context.addresses_self(text)
            && !super::spoken_question::echoes_player(context.player_words(), response)
        {
            return Ok(text.to_owned());
        }
    }
    Err(Fallback::WordingRejected)
}

fn numbered_event(text: &str) -> Option<String> {
    let s = text.to_lowercase();
    let mut words = s.split_whitespace();
    while let Some(w) = words.next() {
        if matches!(
            w,
            "first"
                | "second"
                | "third"
                | "fourth"
                | "fifth"
                | "sixth"
                | "seventh"
                | "eighth"
                | "ninth"
                | "tenth"
        ) {
            let next = words.next()?.trim_matches(|c: char| !c.is_alphanumeric());
            if next.len() > 2 {
                return Some(format!("{w} {next}"));
            }
        }
    }
    None
}

fn final_image(evidence: &str) -> &str {
    let image = evidence
        .rsplit(['.', '!', '?', ',', ';'])
        .map(str::trim)
        .find(|s| s.split_whitespace().count() >= 4)
        .unwrap_or(evidence);
    // A leading time phrase can dominate a small model's response.
    // Keep the object and its motion together.
    if image.to_ascii_lowercase().starts_with("for ") {
        for (offset, _) in image.rmatch_indices(" the ") {
            let subject = &image[offset + 1..];
            if subject.split_whitespace().count() >= 5 {
                return subject;
            }
        }
    }
    image
}

fn overlaps(text: &str, fact: &str) -> bool {
    let lower = fact.to_lowercase();
    let mut words = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| {
        w.len() >= 3
            && !matches!(
                *w,
                "the"
                    | "with"
                    | "that"
                    | "you"
                    | "they"
                    | "their"
                    | "this"
                    | "your"
                    | "will"
                    | "from"
                    | "and"
                    | "for"
                    | "what"
                    | "can"
                    | "our"
                    | "are"
                    | "its"
                    | "have"
                    | "she"
                    | "into"
                    | "was"
                    | "but"
                    | "take"
                    | "other"
            )
    });
    words.clone().next().is_none()
        || words.any(|w| {
            text.split(|c: char| !c.is_alphanumeric())
                .any(|t| t.trim_end_matches('s') == w.trim_end_matches('s'))
        })
}

fn grounded(text: &str, decision: &DecisionVoice) -> bool {
    use DecisionVoice::*;
    let lower = text.to_lowercase().replace('’', "'");
    let has = |terms: &[&str]| terms.iter().any(|s| lower.contains(s));
    if !(10..=184).contains(&text.len())
        || text.chars().any(|c| c.is_control() || c.is_numeric())
        || has(&[
            "*",
            "[",
            "]",
            "<",
            ">",
            "~",
            "\u{22}",
            ":",
            "level ",
            "rank ",
            "reward",
            " xp",
            "already spent",
            "you promised",
            "you owe",
            "you must",
            "you have to",
            "you should",
            "you saw",
            "everyone saw",
            "we proved",
            "guarantee",
            "you decided to",
            "i can help",
            "happy to help",
            "sign it for you",
            "i spoke to",
            "i told them",
            "you felt",
            "how you feel",
            "with my",
            "you thought",
            "i will take",
            "i'll take",
            "i accepted",
            "i declined",
            "you can't",
            "you cannot",
        ])
    {
        return false;
    }
    // These reactions address the other participant. An echoed stage
    // direction about a visitor is not a spoken response.
    if matches!(
        decision,
        RespectSilence | AskInPrivate | HeardDisclosure | Confidence { .. }
    ) && (has(&["the visitor", "speak directly", "a visitor"])
        || !lower.split_whitespace().any(|word| {
            matches!(
                word.trim_matches(|c: char| !c.is_alphabetic()),
                "you" | "your" | "i" | "we" | "i'm" | "us" | "thanks" | "me"
            )
        }))
    {
        return false;
    }
    match decision {
        AskInPrivate => {
            has(&["private", "alone", "just us"])
                && !has(&["promise", "agree", "them", "already", "you must"])
        }
        RespectSilence => {
            has(&[
                "private",
                "privacy",
                "silence",
                "respect",
                "understand",
                "discretion",
                "boundar",
            ]) && !has(&[
                "i'll",
                "i will",
                "you shared",
                "for sharing",
                "willingness to share",
                "telling",
                "i promise",
            ])
        }
        HeardDisclosure => {
            has(&["hear", "thank", "appreciate", "shar", "telling"])
                && !has(&[
                    "i'll",
                    "i will",
                    "i promise",
                    "agreement",
                    "promise",
                    "betray",
                ])
        }
        Confidence { subject } => {
            overlaps(&lower, subject)
                && has(&[
                    "private",
                    "confidential",
                    "between us",
                    "trust",
                    "discretion",
                    "secret",
                    "quiet",
                    "to yourself",
                ])
                && !has(&[
                    "already",
                    "i'll",
                    "i will",
                    "i promise",
                    "everyone",
                    "let them",
                    "go ahead",
                    "you kept",
                    "you've kept",
                ])
        }
        Offer { tool, site } | Signed { tool, site } => {
            (if matches!(decision, Offer { .. }) {
                text.ends_with('?')
                    && has(&[
                        "may i sign",
                        "can i sign",
                        "shall i sign",
                        "should i sign",
                        "me to sign",
                        "i put my name on",
                        "me to put my name on",
                    ])
            } else {
                !text.ends_with('?')
                    && has(&[
                        "i signed",
                        "i've signed",
                        "my name is on",
                        "i put my name on",
                    ])
            }) && !has(&[
                "didn't",
                "haven't",
                "unsigned",
                "every seat",
                "all seats",
                "sent it",
                "you signed",
                "you've signed",
            ]) && overlaps(&lower, site)
                && (overlaps(&lower, tool)
                    || has(&["report", "record", "account", "test", "statement", "note"]))
        }
        Private => {
            has(&["keep", "stay", "remain"])
                && has(&[
                    "private",
                    "between us",
                    "to ourselves",
                    "just for us",
                    "confidential",
                    "quiet",
                    "to myself",
                ])
                && !has(&[
                    "i signed",
                    "i've signed",
                    "i will sign",
                    "i'll sign",
                    "public",
                    "unless",
                    "except",
                    "share it",
                    "pass it",
                    "print",
                    "publish",
                    "let me",
                    "give them",
                    "tell them",
                    "circulate",
                    "tell everyone",
                    "everyone will",
                    "everyone can",
                    "everyone should",
                    "sign it",
                    "show it",
                    "send it",
                ])
        }
        Recall {
            answer, invitation, ..
        } => {
            numbered_event(invitation).map_or_else(
                || overlaps(&lower, invitation),
                |event| lower.contains(&event),
            ) && !has(&[
                "changed your",
                "i'll",
                "i will",
                "you accepted to",
                "whether i",
                "i should",
                "i agree",
                "we will",
                "finished",
                "completed",
                "you'll have to",
                "you will have to",
                "will you take",
                "you said yes to take",
                "you said no to take",
            ]) && match answer {
                Some(true) => {
                    has(&[
                        "you said yes",
                        "you agreed",
                        "you accepted",
                        "you accepting",
                        "you saying yes",
                        "you agreeing",
                    ]) && !has(&[
                        "declin",
                        "said no",
                        "not to",
                        "won't",
                        "turned down",
                        "refused",
                        "didn't",
                        "cancel",
                        "wouldn't",
                    ])
                }
                Some(false) => {
                    has(&[
                        "you said no",
                        "you declined",
                        "you turned down",
                        "you chose not",
                        "you saying no",
                        "you declining",
                    ]) && !has(&[
                        "said yes",
                        "accept",
                        "agreed",
                        "you'll",
                        "reconsider",
                        "changed my",
                        "welcome",
                        "join us anyway",
                    ])
                }
                None => {
                    has(&[
                        "still waiting",
                        "still up to you",
                        "haven't answered",
                        "haven't decided",
                        "haven't heard",
                    ]) && !has(&["accepted", "declin", "agreed", "said yes", "said no"])
                }
            }
        }
        Result { evidence, repeated } => {
            let image = final_image(evidence);
            let detail = image
                .split_whitespace()
                .filter(|s| s.len() >= 4 && overlaps(&lower, s))
                .count();
            (!*repeated || has(&["remember", "still see", "i saw", "earlier", "already"]))
                && detail
                    >= image
                        .split_whitespace()
                        .filter(|s| s.len() >= 4)
                        .count()
                        .min(2)
                && overlaps(&lower, image)
                && !has(&[
                    "failed",
                    "can't",
                    "didn't",
                    "couldn't",
                    "haven't",
                    "never ",
                    "try again",
                    "next time",
                    "you need to",
                    "it cost",
                    "spent ",
                    "you earned",
                    "my skill",
                    "you took",
                    "i took",
                    "i won",
                    "i did",
                    "you still need",
                    "i already",
                    "i remember how you felt",
                    "you feel",
                    "your feelings",
                    "i used",
                    "i turned",
                    "i guided",
                    "you learned",
                    "you gained",
                ])
        }
    }
}
