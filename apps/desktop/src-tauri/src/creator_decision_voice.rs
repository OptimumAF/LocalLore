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
            json!({"decision":"restricted to the original witnesses"}),
            "Reassure the visitor that the account stays private. Leave their options open. Don't describe any new action.",
            "(I('ll| will) keep|We('ll| will) keep|Let('s| us) keep|We can keep)",
        ),
        Recall{answer,invitation}=>{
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
        Result{evidence,repeated}=>{
            let (instruction, start) = if *repeated {
                ("Remind the visitor how their earlier effort turned out. This is a memory. Nothing happened twice.",
                "(You already|You('ve| have) already|I remember seeing|I remember when you|I still remember)")
            } else {
                ("React with delight to the change you see right now. Keep the subject and action of the witnessed outcome.",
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
        Signed{site,..}|Offer{site,..} if literal(site) => {
            let finish=if matches!(decision,Offer{..}){"[?]"}else{r"[.][ ](I|We|That|This|Let|It|My|No|Only|Just|Now|Nobody|One) [^.!?\n]{5,85}[.!]"};
            format!(r"(the|my|our|this) (report|record|account|statement|note)( (of|for|on|about) (our|my|the|that) (view|check|test|trial|observation|reading))? (at|from|by|near|on) the {}{finish}",site.to_lowercase())
        }
        Offer{..}=>r"[^.!?\n]{6,115}[?]".into(),
        Private=>r"(the|this|that|our|my) (check|report|account|test|record|finding|observation|notes) (private|between us|to ourselves|confidential|to myself)[.][ ](I|We|That|This|Let|It|My|No|Only|Just|Now|Nobody|One) [^.!?\n]{5,85}[.!]".into(),
        Recall{answer,invitation}=>{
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
        format!(
            " Your motivation, not an event: {}. The visitor said {}.",
            json!(context.speaker_motive()),
            json!(context.player_words())
        )
    } else {
        String::new()
    };
    let mut prompt = format!(
        "Speak as {} directly to the visitor. {} {} {}{} Evidence: {}. Say only what you know. No stage directions, new promises or scores.",
        context.speaker(), context.example_voice_direction(""), instruction, style, motivation, facts
    );
    for _ in 0..2 {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 90,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"line":{"type":"string","pattern":pattern}},"required":["line"],"additionalProperties":false}),
            ),
        })?;
        let item: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let text = item["line"].as_str().unwrap_or("").trim();
        // The opening names the required decision. A request to keep the
        // account between us will naturally overlap that confirmation. Check
        // the freely spoken closing beat for parroting the player.
        let response = if close {
            text.split_once(". ").map_or(text, |(_, last)| last)
        } else {
            text
        };
        if grounded(text, decision)
            && !context.addresses_self(text)
            && !super::spoken_question::echoes_player(context.player_words(), response)
        {
            return Ok(text.to_owned());
        }
        prompt.push_str(
            " Stay close to the exact decision and use one concrete detail from the facts.",
        );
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
    evidence
        .rsplit(['.', '!', '?', ',', ';'])
        .map(str::trim)
        .find(|s| s.split_whitespace().count() >= 4)
        .unwrap_or(evidence)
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
    match decision {
        Offer { tool, site } | Signed { tool, site } => {
            text.ends_with('?') == matches!(decision, Offer { .. })
                && !has(&[
                    "didn't",
                    "haven't",
                    "unsigned",
                    "every seat",
                    "all seats",
                    "sent it",
                    "you signed",
                    "you've signed",
                ])
                && (overlaps(&lower, tool) || overlaps(&lower, site))
        }
        Private => {
            has(&[
                "private",
                "between us",
                "to ourselves",
                "just for us",
                "confidential",
                "quiet",
                "to myself",
            ]) && !has(&[
                "i signed",
                "i've signed",
                "i will sign",
                "i'll sign",
                "public",
                "unless",
                "except",
                "share it",
                "pass it",
                "i'll print",
                "i will print",
            ])
        }
        Recall { answer, invitation } => {
            overlaps(&lower, invitation)
                && !has(&[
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
                ])
                && match answer {
                    Some(true) => !has(&[
                        "declin",
                        "said no",
                        "not to",
                        "won't",
                        "turned down",
                        "refused",
                        "didn't",
                        "cancel",
                        "wouldn't",
                    ]),
                    Some(false) => !has(&[
                        "said yes",
                        "accept",
                        "agreed",
                        "you'll",
                        "reconsider",
                        "changed my",
                        "welcome",
                        "join us anyway",
                    ]),
                    None => !has(&["accepted", "declin", "agreed", "said yes", "said no"]),
                }
        }
        Result { evidence, .. } => {
            overlaps(&lower, final_image(evidence))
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
