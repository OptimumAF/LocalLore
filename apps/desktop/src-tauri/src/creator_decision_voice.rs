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
    let (facts,direction,opening)=match decision {
        Offer{tool,site}=>(json!({"tool":tool,"place":site}),"Ask if I want you to sign this account of our check. Mention the tool or position. No decision yet.",
        "(Shall I|May I|Can I|Would you like me to|Do you want me to|Should I) (sign|put my name on)"),
        Signed{tool,site}=>(json!({"tool":tool,"place":site}),"You signed the account of this specific check. Name the position or tool. You only know your own view. Let others decide for themselves.",
        "(I signed|I've signed|My name is on|I put my name on)"),
        Private=>(json!({}),"Respect my decision. Keep our check private. Nobody is going to sign or pass it on. Tell me what stays between us without naming anyone else.",
        "(I('ll| will) keep|We('ll| will) keep|Let('s| us) keep|We can keep)"),
        Recall{answer,invitation}=>{
            let (instruction,start)=match answer {
                Some(true)=>("Recall my YES to your invitation. Name what I agreed to. Don't imply I already did the job.",
                    "(You (said yes|accepted|agreed|told me you would)|I remember you (saying yes|agreeing|accepting))"),
                Some(false)=>("Recall my NO to your invitation. Name what I declined. Respect my choice without pressure.",
                    "(You (said no|declined|turned down|chose not to)|I remember you (saying no|declining))"),
                None=>("I have not answered your invitation yet. Tell me what is still open. Don't assume an answer.",
                    "(I'm still waiting|I haven't heard|You haven't (answered|decided)|It's still up to you)"),
            };
            (json!({"invitation":invitation}),instruction,start)
        }
        Result{evidence,repeated}=>{
            if *repeated {
                (json!({"result":evidence}),"Remind me I already did this. Recall one detail of the result. This is not a second performance.",
                "(You already|We already|You('ve| have) already|I remember you|I remember how you)")
            } else {
                (json!({"result":evidence}),"React to the visible result as it happens. Speak to me about the change I just made. Use a specific image from the final action. Don't narrate instructions or scores.",
                "(Look|You|We|There|I (can see|saw|knew|love)|That|It|Now|The|Watch)")
            }
        }
    };
    let punctuation = if matches!(decision, Offer { .. }) {
        "[?]"
    } else {
        "[.!]"
    };
    let pattern = format!(r"^{opening} [^.!?\n]{{5,136}}{punctuation}$");
    let mut prompt=format!("Speak as {} to me, in one vivid, natural sentence. {} Facts for this exchange: {}. My words: {}. {} No stage directions, extra promises, invented results or role reversal. Give only your spoken line.", context.speaker(), context.example_voice_direction(""),facts,json!(context.player_words()),direction);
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
        if grounded(text, decision)
            && !context.addresses_self(text)
            && !super::spoken_question::echoes_player(context.player_words(), text)
        {
            return Ok(text.to_owned());
        }
        prompt.push_str(
            " Stay close to the exact decision and use one concrete detail from the facts.",
        );
    }
    Err(Fallback::WordingRejected)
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
                "signed", "public", "everyone", "unless", "except", " but ", "share it", "pass it",
            ])
        }
        Recall { answer, invitation } => {
            overlaps(&lower, invitation)
                && !has(&[
                    "changed your",
                    "finished",
                    "completed",
                    "you'll have to",
                    "you will have to",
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
            overlaps(&lower, evidence)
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
                    "you learned",
                    "you gained",
                ])
        }
    }
}
