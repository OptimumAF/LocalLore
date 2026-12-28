//! Voice a checked plan without granting permission, performing work or
//! supplying the other observer's reading.
use super::{CreatorVoiceContext, Fallback, Generation, Role};
use locallore::host::creator_voice::TrialVoice;
use serde_json::{json, Value};

/// A novel description can suggest a reversible movement, never a result.
/// Only the movement is inferred. Keep the object and contact point anchored
/// in the request, and let the host preview decide what can be offered.
pub(super) fn sound_request(
    tool: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    if draft.contains(['“', '"', ';']) || draft.len() > 320 {
        return None;
    }
    let lower = draft.to_lowercase();
    let words = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let has = |list: &str| list.split_whitespace().any(|s| words.contains(&s));
    if !has("hear ear sound listen listening noise echo scrape audible ring rattling")
        || lower.replace('’', "'").contains("n't")
        || has("if unless not no never cannot stop cancel pause wait later why remember heard imagine pretend already promise give transfer return break smash tear damage")
    {
        return None;
    }
    let name = tool.split_whitespace().last()?.to_lowercase();
    let object = words.iter().position(|w| *w == name)?;
    if object == 0 || !has("you we about please let try") {
        return None;
    }
    let (_, rest) = words.split_at(object + 1);
    let at = rest.iter().position(|w| {
        matches!(
            *w,
            "over" | "along" | "on" | "against" | "across" | "off" | "onto" | "down"
        )
    })?;
    let target = rest[at + 1..]
        .iter()
        .copied()
        .skip_while(|w| matches!(*w, "a" | "the" | "an"))
        .take_while(|w| {
            !matches!(
                *w,
                "so" | "while"
                    | "to"
                    | "for"
                    | "and"
                    | "i"
                    | "we"
                    | "then"
                    | "please"
                    | "instead"
                    | "once"
            )
        })
        .collect::<Vec<_>>();
    if !(1..=4).contains(&target.len())
        || !target.iter().all(|t| t.chars().all(char::is_alphabetic))
    {
        return None;
    }
    let surface = target.join(" ");
    let prompt=format!("You are interpreting a visitor's request about a {}. Which gentle motion best matches their intended sound experiment against the {}? Sliding or glancing contact means brush or slide. A brief impact means tap. A question about a past event, dangerous action or unrelated dialogue means other. Request: {}",tool,surface,json!(draft));
    let raw=generate(Generation{role:Role::Director,prompt,max_tokens:24,schema:Some(json!({"type":"object","properties":{"motion":{"type":"string","enum":["brush","slide","tap","rub","knock","drum","other"]}},"additionalProperties":false,"required":["motion"]}))}).ok()?;
    let item: Value = serde_json::from_str(&raw).ok()?;
    let verb = item["motion"].as_str()?;
    if !matches!(verb, "brush" | "slide" | "tap" | "rub" | "knock" | "drum") {
        return None;
    }
    Some(format!(
        "Could you {verb} the {tool} against the {surface} so I can hear it?"
    ))
}

/// Interpret a short answer to this operator's open method question. The
/// caller still has to preview a non-performing agreement on this exact turn.
pub(super) fn choose_method<'a>(
    choices: &'a [String],
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(&'a str, bool)> {
    // A line break inside a short answer is ordinary whitespace. Normalize
    // only the classifier input. Keep independent sentences and quoted
    // directions out of this shortcut and the original text in history.
    let compact = draft.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = compact.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if !(2..=3).contains(&choices.len())
        || words.is_empty()
        || words.len() > 15
        || compact.contains(['?', ';', '“', '"'])
        || compact.trim_end_matches(['.', '!']).contains(['.', '!'])
        || words.iter().any(|w| {
            "not never no don won instead or if stop wait pause hold cancel later both other leave forget rather why who what where when tell then promise imagine said ask before after aside drop abandon different"
                .split_whitespace().any(|skip|skip==*w)
        })
    {
        return None;
    }
    let order: Vec<_> = words
        .iter()
        .copied()
        .filter(|w| {
            !"the one option please let s try go with do choice for me i pick choose"
                .split_whitespace()
                .any(|v| v == *w)
        })
        .collect();
    match order.as_slice() {
        ["first" | "former"] => return Some((&choices[0], false)),
        ["second"] => return Some((&choices[1], false)),
        ["latter"] if choices.len() == 2 => return Some((&choices[1], false)),
        ["third"] if choices.len() == 3 => return Some((&choices[2], false)),
        _ => {}
    }
    if words.len() < 2 {
        return None;
    }
    let mut allowed = choices.to_vec();
    allowed.push("unrelated".to_string());
    let raw=generate(Generation{
        role:Role::Director,max_tokens:40,
        prompt:format!("The visitor was just asked to choose a method. Interpret their answer by intended effect, even in different words. Return the matching action verbatim. Use unrelated for a new idea, question, disagreement, or no clear match. Actions: {}. Reply: {}.", json!(choices),json!(compact)),
        schema:Some(json!({"type":"object","properties":{"choice":{"type":"string","enum":allowed}},"required":["choice"],"additionalProperties":false}))
    }).ok()?;
    let result: Value = serde_json::from_str(&raw).ok()?;
    let pick = result["choice"].as_str()?;
    choices
        .iter()
        .find(|s| s.as_str() == pick && pick != "unrelated")
        .map(|s| (s.as_str(), true))
}

// Positioning and selecting a method are separate decisions. Ask about
// the gap without reporting a result or speaking for the second observer.
fn ask_method(
    context: &CreatorVoiceContext,
    plan: &TrialVoice,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let site = plan
        .speaker_position
        .as_deref()
        .ok_or(Fallback::UnsupportedTurn)?;
    let view = plan
        .player_position
        .as_deref()
        .ok_or(Fallback::UnsupportedTurn)?;
    let tool = plan.tool.to_lowercase();
    let options = plan
        .choices
        .iter()
        .map(|s| s.to_lowercase())
        .collect::<Vec<_>>();
    let prompt = format!(
        "Speak as {}. {} You keep the {} at the {}. The visitor watches from the {}. They said {}. Acknowledge both places and ask which use they want. Options: {}. One statement and one question. No results, no cue yet.",
        context.speaker(),context.example_voice_direction(""),tool,site,view,json!(context.player_words()),json!(options)
    );
    let safe = |s: &str| {
        !s.is_empty()
            && s.len() <= 60
            && s.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\''))
    };
    // Keep both positions. The authored choices are examples, not a
    // requirement to list or choose one in order to propose a method.
    let role = if plan.listening || context.player_words().to_lowercase().contains("listen") {
        "listen"
    } else {
        "watch"
    };
    let setup = format!("I'll hold the {tool} at the {site} while you {role} from the {view}.");
    if let Some(ask) = super::free_voice::follow(
        context.speaker(),
        &context.speaking_style(),
        &setup,
        "You are waiting for directions. Ask the person in front of you what they would like you to try with it. Let them invent the method.",
        &mut generate,
    ) {
        let lower = ask.to_lowercase();
        if lower.split_whitespace().any(|w|matches!(w,"i"|"me"|"we"|"us"))
            && !["did ", "already", "give you", "hand you", "shall we start","start now"].iter().any(|s|lower.contains(s))
            && context.ungrounded_prop(&ask).is_none() && !context.addresses_self(&ask) {
            return Ok(format!("{setup} {ask}"));
        }
    }
    let repair = if safe(&tool)
        && safe(site)
        && safe(view)
        && options.len() <= 3
        && options.iter().all(|s| safe(s))
    {
        let choice = options.join(" or ");
        Some(format!(
            r"^I('ll| will| can) (hold|keep|place|set|use) the {tool} (at|by|near) the {site}[.] (While you (watch|observe|listen) from the {view}|With you at the {view}), (would you like me to|do you want me to|should I|shall I) {choice}[?]$"
        ))
    } else {
        None
    };
    for pattern in [
        Some(r"^I('ll| can| will) [^.!?\n]{8,105}[.] [^.!?\n]{8,128}[?]$".to_owned()),
        repair,
    ]
    .into_iter()
    .flatten()
    {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 110,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"text":{"type":"string","pattern":pattern}},"required":["text"],"additionalProperties":false}),
            ),
        })?;
        let Ok(item) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let line = item["text"].as_str().unwrap_or("").trim();
        let lower = line.to_lowercase();
        let Some((first, question)) = lower.split_once(". ") else {
            continue;
        };
        if first.contains(&tool)
            && first.contains(site)
            && (question.contains(view) || first.contains(&format!("you at the {view}")))
            && options.iter().all(|s| question.contains(s))
            && ![
                "you saw",
                "i saw",
                "already",
                "i found",
                "signal",
                "start now",
                "give you",
                "hand you",
                "you chose",
            ]
            .iter()
            .any(|s| lower.contains(s))
            && !line.chars().any(char::is_control)
            && !context.addresses_self(line)
        {
            return Ok(line.to_owned());
        }
    }
    Err(Fallback::WordingRejected)
}

/// Stopping this check authorizes no replacement action. Let the player
/// decide who takes the next step, even when they proposed an alternative.
pub(super) fn set_aside(
    context: &CreatorVoiceContext,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let prompt = format!("You're {}. {} They said {}. The joint check is off. You didn't run it or pass anything to anyone. Respect that. Ask a practical question about their new direction in your own voice. No results or new commitments.",context.speaker(),context.example_voice_direction(""),json!(context.player_words()));
    for start in [
        r"(How|What|Who|Where|Would you|Should we)",
        r"(How would you like|What would you like|Who should we ask|Where would you like)",
    ] {
        let pattern = format!(
            r"^(All right|Understood|Okay|Fair enough|Of course)[.] {start} [^.!?\n]{{5,89}}[?]$"
        );
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 76,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"text":{"type":"string","pattern":pattern}},"required":["text"],"additionalProperties":false}),
            ),
        })?;
        let line: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let text = line["text"].as_str().unwrap_or("").trim();
        let lower = text.to_lowercase();
        if text.ends_with('?')
            && !text.contains(['*', '[', ']', '<', '>', ':'])
            && !text.chars().any(char::is_control)
            && !context.addresses_self(text)
            && !super::spoken_question::echoes_player(context.player_words(), text)
            && ![
                "you saw",
                "you found",
                "we saw",
                "we found",
                "the result",
                "i'll",
                "i will",
                "i did",
                "our test",
                "signal me",
                "the trial",
            ]
            .iter()
            .any(|v| lower.contains(v))
        {
            return Ok(text.into());
        }
    }
    Err(Fallback::WordingRejected)
}

// The model gets the original request and the engine's counteroffer, not
// permission to conjure the missing prop, start the trial or answer for us.
fn counteroffer(
    context: &CreatorVoiceContext,
    plan: &TrialVoice,
    missing: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let site = plan
        .speaker_position
        .as_deref()
        .ok_or(Fallback::UnsupportedTurn)?;
    let verb = plan
        .operation
        .split_whitespace()
        .next()
        .ok_or(Fallback::UnsupportedTurn)?;
    let tool = plan.tool.to_lowercase();
    if [missing, site, verb, &tool].iter().any(|s| {
        s.is_empty()
            || s.len() > 64
            || !s
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '-'))
    }) {
        return Err(Fallback::UnsupportedTurn);
    }
    let prompt=format!("Speak as {}. {} The player asks {}. You cannot see the {} here. Offer to {} the {} against the {} instead, asking for permission. Keep the motion, change just the surface. You have not done it. No prediction of sound. One statement and one question.",context.speaker(),context.example_voice_direction(""),json!(context.player_words()),missing,verb,tool,site);
    let task = format!("Your hand holds the {tool}. The {missing} isn't in view. Ask the visitor whether YOU may {verb} the {tool} against the {site} instead. Make it a question about your own action. No sound has been made.");
    if let Some(ask) = super::free_voice::follow(
        context.speaker(),
        &context.speaking_style(),
        &format!("I have the {tool}. I can reach the {site}."),
        &task,
        &mut generate,
    ) {
        let lower = ask.to_lowercase().replace('’', "'");
        if lower.contains(site)
            && lower.contains(&tool)
            && !lower.contains(missing)
            && lower.split_whitespace().any(|w| w == verb)
            && [" i ", " me to ", " my "].iter().any(|s| lower.contains(s))
            && (!plan.operation.contains("its edge") || lower.contains("edge"))
            && ![
                "you hear",
                "you see",
                "you tried",
                "already",
                "break ",
                "give ",
                "take ",
            ]
            .iter()
            .any(|w| lower.contains(w))
            && !context.addresses_self(&ask)
            && context.ungrounded_prop(&ask).is_none()
        {
            return Ok(format!("I can't see the {missing}. {ask}"));
        }
    }
    let edge = if plan.operation.contains("its edge") {
        "the edge of "
    } else {
        ""
    };
    let repair = format!(
        r"^I (can't see|can't find|don't see|can't spot|can't make out) (a |an |the ){missing}( here| from here|)[.] (Could I|Should I|Can I|Shall I|Would you like me to) {verb} {edge}the {tool} (against|on|along) the {site} instead[?]$"
    );
    for pattern in [
        r"^I (can't see|can't find|don't see|can't spot) [^.!?\n]{3,74}[.] (Could I|Can I|Shall I|Would you like me to|Should I) [^.!?\n]{5,110}[?]$",
        repair.as_str(),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 108,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"text":{"type":"string","pattern":pattern}},"required":["text"],"additionalProperties":false}),
            ),
        })?;
        let Ok(item) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let text = item["text"].as_str().unwrap_or("").trim();
        let line = text.to_lowercase();
        let Some((limit, q)) = line.split_once(". ") else {
            continue;
        };
        if limit.contains(missing)
            && !q.contains(missing)
            && q.contains(site)
            && q.contains(&tool)
            && q.split_whitespace().any(|w| w == verb)
            && !context.addresses_self(text)
            && !line.contains(['*', '[', ']', '<', '>', ':'])
            && !line.chars().any(char::is_control)
            && ![
                "you heard",
                "you saw",
                "i tried",
                "i already",
                "i did",
                "i will",
                "i'll",
                "break ",
                "give ",
                "take ",
            ]
            .iter()
            .any(|s| line.contains(s))
        {
            return Ok(text.to_owned());
        }
    }
    Err(Fallback::WordingRejected)
}

fn contact_verb(method: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match method.split_whitespace().next() {
        Some("rub") => ("rub", "rubbed", "along"),
        Some("slide") => ("slide", "slid", "along"),
        Some("brush") => ("brush", "brushed", "against"),
        Some("tap") => ("tap", "tapped", "against"),
        Some("knock") => ("knock", "knocked", "against"),
        Some("drum") => ("drum", "drummed", "against"),
        _ => return None,
    })
}

pub(super) fn speak(
    context: &CreatorVoiceContext,
    plan: &TrialVoice,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    if let Some(missing) = plan.unavailable.as_deref() {
        return counteroffer(context, plan, missing, generate);
    }
    if !plan.choices.is_empty() {
        return ask_method(context, plan, generate);
    }
    let tool = plan.tool.to_lowercase();
    let site = plan.speaker_position.as_deref();
    let observer = plan.player_position.as_deref();
    let direction = match (plan.performed, site) {
        (true, _) => {
            "Report your action. Ask for my observation. Do not guess what happened at my end."
        }
        (false, None) => "Offer to help. Ask where to set up.",
        (false, _) => "Agree to my plan. Ask me for a cue to start. We're still waiting.",
    };
    let mut prompt = format!(
        "You are {}. {} I said {}. {} Your task: {} with the {}{}. {} Write two short sentences of dialogue, first about your part, then one question to me.",
        context.speaker(), context.example_voice_direction(""), json!(context.player_words()), direction,
        plan.operation.to_lowercase(), tool, site.map_or(String::new(),|s|format!(" at the {s}")),
        observer.map_or(String::new(),|s|format!("The other observer is at the {s}. Address them as you."))
    );
    if let Some(skill) = &plan.training {
        prompt = format!("You're {}. {} You just used the {} to {}. Your visitor earned a mark. Ask whether they'd like to train in {}. They have not learned it yet. Two short sentences of dialogue.",context.speaker(),context.example_voice_direction(""),tool,plan.operation.to_lowercase(),skill);
    }
    // A named signal is part of the proposal. A hold cancels permission
    // to proceed. Neither calls for a new question or runs the trial.
    let words = context
        .player_words()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let waiting = !plan.performed
        && site.is_some()
        && (plan.held
            || [
                "wait for ",
                "wait until ",
                "when i ",
                "until i ",
                "as soon as i ",
                "my signal",
                "my cue",
                "my nod",
                "my wave",
            ]
            .iter()
            .any(|part| words.contains(part)));
    if waiting {
        let instruction = if plan.held {
            "Acknowledge the pause. Let me decide when to resume. Wait for my go-ahead."
        } else {
            "Acknowledge the cue. I give it, you wait for it. Address me as you."
        };
        prompt = format!("You are {}. {} I said {}. {} The {} stays at the {}. You haven't started. One spoken sentence in the future tense. No question.",context.speaker(),context.example_voice_direction(""),json!(context.player_words()),instruction,tool,site.unwrap_or_default());
    }
    if plan.listening && plan.performed && plan.training.is_none() {
        prompt.push_str(" The visitor is listening. Ask if they heard anything. You only know you made the attempt.");
    }
    // The action and the two observers are fixed. Its phrasing isn't.
    if plan.listening && !waiting && !plan.recalling && !plan.limits && plan.training.is_none() {
        if let (Some(at), Some(view), Some((verb, past, _))) =
            (site, observer, contact_verb(&plan.operation))
        {
            let task = if plan.performed {
                format!("You just {past} the {tool} against the {at}. Tell me what you did, then ask what I could hear from the {view}. You cannot hear for me.")
            } else {
                format!("You are willing to {verb} the {tool} against the {at}. I am listening from the {view}. You have not begun. Ask me when to start.")
            };
            if let Some(text) = super::free_voice::draft(
                context.speaker(),
                &context.example_voice_direction(""),
                context.player_words(),
                &task,
                &mut generate,
            ) {
                let lower = text.to_lowercase();
                let action = if plan.performed { past } else { verb };
                if grounded(&text, plan, false)
                    && lower.split_once(". ").is_some_and(|(done, ask)| {
                        done.split_whitespace().any(|w| w == action)
                            && (!plan.performed || ask.contains("hear") || ask.contains("sound"))
                            && (!plan.operation.contains("its edge") || done.contains("edge"))
                            && ![
                                "didn't", "not ", "never", "couldn't", "wouldn't", "heard",
                                "sound", "nothing", "we ",
                            ]
                            .iter()
                            .any(|s| done.contains(s))
                    })
                    && !context.addresses_self(&text)
                    && context.ungrounded_prop(&text).is_none()
                {
                    return Ok(text);
                }
            }
        }
    }
    let opening = if plan.performed {
        "I (used|held|tried|kept|placed|set|put|worked with)"
    } else {
        "I('ll| will| can) (use|hold|try|keep|place|set|put|work with)"
    };
    let question = match (plan.performed,site) {
        (true,_) => "(What (did|could|can) you|How (did|was|does)|Did you|Could you)",
        (false,None) => "(Where|Which spot|Which position)",
        _ => "(When (should I|can I|will you|do you)|Are you ready|Can you signal|Will you signal|Could you signal|Shall I wait|Can you give me a cue|How will you signal)",
    };
    // Bound the anchors to literal author data. Keep schema syntax out of it.
    let literal = |s: &str| {
        s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\''))
            && s.len() <= 64
    };
    let anchor = if literal(&tool) && site.is_none_or(literal) {
        format!(
            " the {tool}{}",
            site.map_or(String::new(), |s| format!(" (at|by|near) the {s}"))
        )
    } else {
        String::new()
    };
    let question = if let (Some(skill), Some(view)) = (
        plan.training.as_deref().filter(|s| literal(s)),
        observer.filter(|s| literal(s)),
    ) {
        prompt.push_str(&format!(
            " The visitor is at the {view}. Address them there."
        ));
        format!(
            r"From the {view}, (would you|are you|shall we|do you) [^.!?\n]{{2,46}} {skill}[^.!?\n]{{0,15}}"
        )
    } else if let Some(skill) = plan.training.as_deref().filter(|s| literal(s)) {
        format!(
            r"(Would you|Are you|Shall we|When would you|Do you) [^.!?\n]{{2,53}} {skill}[^.!?\n]{{0,19}}"
        )
    } else if let Some(view) = observer.filter(|s| literal(s)) {
        if plan.performed && plan.listening {
            // The question can stand on its own. A compulsory suffix used to
            // invite a fictional second action after a completed sound test.
            format!(
                r"From the {view}, (what (did|could) you hear|could you hear (it|anything|the sound)|did you hear (anything|it)|how did it sound)"
            )
        } else {
            let start = if plan.performed {
                "(what (did|can|could) you|how (did|does)|did you notice)"
            } else {
                "(when (should I|can you|will you)|are you ready|can you signal|could you signal|what signal|how will you signal)"
            };
            format!(r"From the {view}, {start} [^.!?\n]{{2,60}}")
        }
    } else {
        format!(r"{question} [^.!?\n]{{2,68}}")
    };
    // Describe the purpose of a completed setup without adding a second
    // action or presenting the intended observation as a measured result.
    let connector = if plan.performed {
        "to|for"
    } else {
        "to|for|while|and|until|with"
    };
    let method = plan.operation.to_lowercase();
    let pattern = if plan.limits {
        let view = observer
            .filter(|s| literal(s))
            .ok_or(Fallback::UnsupportedTurn)?;
        if anchor.is_empty() {
            return Err(Fallback::UnsupportedTurn);
        }
        prompt=format!("{} The visitor asks about an unperformed sound check. You cannot predict whether sound carries to the {}. Answer and invite their cue.",context.speaker(),view);
        format!(
            r"^I (can't tell|don't know|can't say) (whether|if) (the sound|it) (will carry|will reach|can travel) to the {view}[.] (Should I|Shall I|Can I) (try|use|test){anchor} (when you signal|on your cue|when you're ready)[?]$"
        )
    } else if plan.recalling {
        if anchor.is_empty() || method.is_empty() || !literal(&method) {
            return Err(Fallback::UnsupportedTurn);
        }
        prompt=format!("You are {}. {} Recall only what you did at your position. You used the {} to {}. No verified measurement. Keep the other person's view separate.",context.speaker(),context.example_voice_direction(""),tool,method);
        format!(
            r"^{opening}{anchor} to {method}[.] (I (can only|can just) (answer for|speak for|vouch for)|I only saw) (that (side|end|position)|my (side|end)|my own (side|end|position))[.]$"
        )
    } else if waiting {
        format!(
            r"^I('ll| will| can) (keep|hold|leave){anchor} and (wait|watch|listen|look) (for your|for you to|until you|out for your) [^.!?\n]{{2,66}}[.]$"
        )
    } else if plan.listening && !anchor.is_empty() && site.is_some() {
        let (verb, past, prep) = contact_verb(&method).ok_or(Fallback::UnsupportedTurn)?;
        let start = if plan.performed {
            format!("I {past}")
        } else {
            format!("I('ll| will| can) {verb}")
        };
        let edge = if method.contains("its edge") {
            "the edge of "
        } else {
            ""
        };
        let site = site.unwrap_or_default();
        format!(
            r"^{start} {edge}the {tool} (lightly|gently|softly) {prep} the {site}[.] {question}[?]$"
        )
    } else if observer.is_some() && !anchor.is_empty() && literal(&method) && !method.is_empty() {
        format!(r"^{opening}{anchor} to {method}[.] {question}[?]$")
    } else {
        format!(r"^{opening}{anchor}( ({connector}) [^.!?\n]{{2,45}})?[.] {question}[?]$")
    };
    for _ in 0..2 {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 110,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"text":{"type":"string","pattern":pattern}},"required":["text"],"additionalProperties":false}),
            ),
        })?;
        let value: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let text = value["text"].as_str().unwrap_or("").trim();
        // Tool and site are required verbatim by the grammar. Compare the
        // free part of this acknowledgement for echoes without those anchors.
        let voice = if (waiting || observer.is_some()) && !anchor.is_empty() {
            text.replacen(&tool, "", 1)
                .replacen(site.unwrap_or_default(), "", 1)
                .replacen(observer.unwrap_or_default(), "", 1)
                .replacen(&method, "", 1)
        } else {
            text.to_owned()
        };
        if grounded(text, plan, waiting)
            && !context.addresses_self(text)
            && !super::spoken_question::echoes_player(context.player_words(), &voice)
        {
            return Ok(text.into());
        }
        if !waiting {
            prompt.push_str(
                " Address me directly. Mention my position in the question if you know it.",
            );
        }
    }
    Err(Fallback::WordingRejected)
}

fn grounded(text: &str, plan: &TrialVoice, waiting: bool) -> bool {
    if !(10..=225).contains(&text.chars().count())
        || !text.ends_with(['?', '.', '!'])
        || text.chars().any(char::is_control)
        || text.contains(['*', '<', '>', '[', ']', '`', ':'])
    {
        return false;
    }
    let line = text.to_lowercase().replace('’', "'");
    let has = |terms: &[&str]| terms.iter().any(|term| line.contains(term));
    let tool = plan.tool.to_lowercase();
    if !line.contains(&tool)
        || has(&[
            "you saw",
            "you've seen",
            "you noticed",
            "i refuse",
            "i won't help",
            "i signed",
            "i gave",
            "i handed",
            "i found",
            "i measured",
            "i learned",
            "what i saw",
            "what i heard",
            "my observation",
            "where we need to go",
            "we proved",
            "confirmed",
            "it worked",
            "results show",
        ])
    {
        return false;
    }
    if plan.limits {
        return plan
            .player_position
            .as_ref()
            .is_some_and(|view| line.contains(&view.to_lowercase()))
            && line.ends_with('?')
            && has(&["can't tell", "don't know", "can't say"]);
    }
    if plan.recalling {
        return line.starts_with("i ")
            && line.ends_with('.')
            && line.contains(&plan.operation.to_lowercase())
            && plan
                .speaker_position
                .as_ref()
                .is_some_and(|s| line.contains(&s.to_lowercase()));
    }
    if waiting {
        return line.ends_with('.')
            && !line.contains('?')
            && plan
                .speaker_position
                .as_ref()
                .is_some_and(|s| line.contains(&s.to_lowercase()))
            && has(&[" and wait ", " and watch ", " and listen ", " and look "]);
    }
    let Some((account, question)) = line.split_once(". ") else {
        return false;
    };
    if let Some(site) = &plan.speaker_position {
        if !account.contains(&site.to_lowercase()) {
            return false;
        }
        if let Some(other) = &plan.player_position {
            let view = other.to_lowercase();
            if account.split_whitespace().any(|w| w == view) || !question.contains(&view) {
                return false;
            }
        }
    }
    if let Some(skill) = &plan.training {
        return question.contains(&skill.to_lowercase()) && text.ends_with('?');
    }
    if !text.ends_with('?') || account.contains(" you ") || account.contains(" i ") {
        return false;
    }
    if plan.performed {
        return account.starts_with("i ") && !has(&["i will ", "i'll ", "i can "]);
    }
    if !account.starts_with("i'll ")
        && !account.starts_with("i can ")
        && !account.starts_with("i will ")
    {
        return false;
    }
    if plan.speaker_position.is_none() {
        has(&["where", "which position", "which spot"])
    } else {
        has(&[
            "cue",
            "signal",
            "ready",
            "give me",
            "let me know",
            "when should",
            "when will",
            "wait",
            "how will",
            "when can",
            "when do",
        ])
    }
}

pub(super) fn follow_up(
    context: &CreatorVoiceContext,
    evidence: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let raw = generate(Generation {
        role: Role::Narrator, max_tokens:60,
        prompt: format!("As {}, ask the player one short question about what to do next with this result: {}. {} Offer a choice, without claiming any new result or action.",context.speaker(),json!(evidence),context.example_voice_direction("")),
        schema:Some(json!({"type":"object","properties":{"question":{"type":"string","pattern":r"^(What (would|should|do)|Would you|Should (I|we)|How (should|would|can)) [^.!?\n]{4,96}[?]$"}},"required":["question"],"additionalProperties":false})),
    })?;
    let reply: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
    reply["question"]
        .as_str()
        .map(str::trim)
        .filter(|s| {
            s.ends_with('?')
                && s.len() <= 128
                && !s.chars().any(char::is_control)
                && context.ungrounded_prop(s).is_none()
                && !super::spoken_question::echoes_player(context.player_words(), s)
        })
        .map(str::to_owned)
        .ok_or(Fallback::WordingRejected)
}

// Only an explicit, present start direction can authorize the checked trial.
// A gesture alone, someone else's cue, or a conditional stays ordinary speech.
pub(super) fn directs_start(speaker: &str, draft: &str) -> bool {
    let line = draft
        .trim()
        .trim_end_matches(['.', '!'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if line.contains(|c: char| !(c.is_alphabetic() || c == ' ' || c == ',' || c == '-')) {
        return false;
    }
    let Some(action) = line.strip_prefix("i ") else {
        return false;
    };
    let Some((signal, task)) = action.rsplit_once(" to ") else {
        return false;
    };
    let mut task = task.split_whitespace();
    if !matches!(
        task.next(),
        Some("start" | "begin" | "proceed" | "go" | "run")
    ) {
        return false;
    }
    let tail = task.collect::<Vec<_>>();
    if !matches!(
        tail.as_slice(),
        [] | ["now"]
            | ["ahead"]
            | ["ahead", "now"]
            | ["the" | "our", "check" | "trial" | "test" | "experiment"]
            | [
                "the" | "our",
                "check" | "trial" | "test" | "experiment",
                "now"
            ]
    ) {
        return false;
    }
    let name = speaker.to_lowercase();
    let first = name.split_whitespace().next().unwrap_or("");
    let target = |s: &str| s == "you" || s == name || s == first;
    let directed = [" to ", " at ", " for "]
        .iter()
        .find_map(|sep| signal.split_once(sep));
    let gesture = match directed {
        Some((gesture, to)) if target(to) => gesture,
        Some(_) => return false,
        None => signal,
    };
    matches!(
        gesture,
        "nod"
            | "wave"
            | "point"
            | "raise my hand"
            | "raise my palm"
            | "lift my hand"
            | "lift my palm"
            | "give a nod"
            | "give the signal"
            | "give the cue"
            | "give a thumbs-up"
            | "give a thumbs up"
    ) || gesture
        .strip_prefix("give ")
        .and_then(|s| s.strip_suffix(" a nod"))
        .is_some_and(target)
}

pub(super) fn discuss_skill(
    context: &CreatorVoiceContext,
    skill: &str,
    place: &str,
    cost: &str,
    refused: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let task = if refused {
        "Respect their refusal. Ask what else they would prefer to try. No pressure."
    } else {
        "They are considering a technique. Ask what they would like to discover. Leave the decision open."
    };
    let ask = super::free_voice::follow(
        context.speaker(),
        &context.speaking_style(),
        &format!("The visitor is deciding whether they want to use {skill}. This is their choice. You are advising them."),
        task,
        &mut generate,
    )?;
    let lower = ask.to_lowercase();
    if lower
        .split(|c: char| !c.is_alphabetic())
        .any(|w| matches!(w, "i" | "my" | "mine"))
        || context.ungrounded_prop(&ask).is_some()
        || context.addresses_self(&ask)
        || super::spoken_question::echoes_player(context.player_words(), &ask)
        || ask.to_lowercase().contains(&cost.to_lowercase())
    {
        return None;
    }
    if refused {
        Some(ask)
    } else {
        Some(format!(
            "Using {skill} at {place} would cost one {cost}. {ask}"
        ))
    }
}

/// Split an explicit present action from an indirect question about its
/// purpose. Never strip a condition on whether to act. The caller must
/// preview the entire action again and require a named assignment receipt.
pub(super) fn applied_for_information(draft: &str) -> Option<&str> {
    let line = draft.trim().trim_end_matches(['.', '!']);
    if line.contains(['?', '.', ';', '\n', '"', '“', '”', ':']) {
        return None;
    }
    let lower = line.to_ascii_lowercase();
    if ![
        "i use ",
        "i apply ",
        "i invoke ",
        "i perform ",
        "i try ",
        "i test ",
    ]
    .iter()
    .any(|s| lower.starts_with(s))
    {
        return None;
    }
    let (at, _) = lower.match_indices(" to ").find(|(at, _)| {
        let rest = &lower[at + 4..];
        [
            "see ",
            "check ",
            "find ",
            "tell ",
            "determine ",
            "learn ",
            "discover ",
            "decide ",
            "figure out ",
        ]
        .iter()
        .any(|p| rest.starts_with(p))
    })?;
    let purpose: Vec<_> = lower[at + 4..]
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if !purpose.iter().any(|w| {
        matches!(
            *w,
            "which" | "what" | "whether" | "where" | "how" | "who" | "when" | "why"
        )
    }) || purpose.iter().any(|w| {
        matches!(
            *w,
            "if" | "unless"
                | "until"
                | "after"
                | "provided"
                | "once"
                | "later"
                | "instead"
                | "but"
                | "and"
                | "or"
                | "before"
                | "then"
        )
    }) {
        return None;
    }
    Some(line[..at].trim_end())
}

// Trim only an affirmative or a direct address, retaining the entire
// request including any qualifications for the ordinary engine preview.
pub(super) fn lesson_request<'a>(speaker: &str, draft: &'a str) -> Option<&'a str> {
    let name = speaker.split_whitespace().next()?;
    let mut rest = draft.trim();
    for _ in 0..2 {
        let Some((prefix, tail)) = rest.split_once([',', '.', '!']) else {
            break;
        };
        if ![
            name,
            speaker,
            "yes",
            "okay",
            "ok",
            "sure",
            "all right",
            "please",
        ]
        .iter()
        .any(|w| prefix.trim().eq_ignore_ascii_case(w))
        {
            break;
        }
        rest = tail.trim_start();
    }
    if rest == draft.trim() || rest.contains(['?', '“', '"']) {
        return None;
    }
    let lower = rest.to_lowercase();
    [
        "teach me ",
        "train me ",
        "coach me ",
        "let's learn ",
        "let’s learn ",
        "i want to learn ",
        "show me how to ",
    ]
    .iter()
    .any(|s| lower.starts_with(s))
    .then_some(rest)
}

// Keep the lesson mechanics and the creator's invitation in the record.
// The teacher supplies an in-scene tip rather than reciting the stat change.
pub(super) fn teach(
    context: &CreatorVoiceContext,
    skill: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let mut prompt = format!(
        "You are {}. {} The student says {}. You taught them {}. Respect the conditions the student chose. In one short sentence coach them on what to notice on their next attempt. Talk to them as you. No new objects, claims or scores.",
        context.speaker(), context.example_voice_direction(""), json!(context.player_words()), json!(skill)
    );
    for _ in 0..2 {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 75,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"tip":{"type":"string","pattern":r"^(Try |Keep |Let |Remember |When you |Next time|Start |Look |Feel |Take |Use |If you |Watch |Listen |Practice |Go |Focus |Give |Trust |Hold )[^.!?\n]{8,106}[.!]$"}},"required":["tip"],"additionalProperties":false}),
            ),
        })?;
        let reply: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let tip = reply["tip"].as_str().unwrap_or("").trim();
        if tip.ends_with(['.', '!'])
            && tip.len() <= 180
            && !tip.chars().any(|c| c.is_control() || c.is_numeric())
            && !tip.contains(['*', '[', ']', '<', '>'])
            && !tip.to_lowercase().contains(" i ")
            && context.ungrounded_prop(tip).is_none()
            && !super::spoken_question::echoes_player(context.player_words(), tip)
        {
            return Ok(tip.into());
        }
        prompt = format!("Give a beginner one piece of advice about practicing {}. Tell them how to make the same movement a second time. Use one very short sentence.",json!(skill));
    }
    Err(Fallback::WordingRejected)
}

// Attribution and the source quotation come from the observed turn.
// Only the reaction is generated. Never send hidden words to the narrator.
pub(super) fn respond_to_report(
    context: &CreatorVoiceContext,
    statement: &str,
    recalling: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let heard = !statement.is_empty();
    let report = statement.to_lowercase().replace('’', "'");
    let silence = [
        "heard nothing",
        "couldn't hear",
        "didn't hear",
        "could not hear",
        "did not hear",
        "no sound",
    ]
    .iter()
    .any(|s| report.contains(s));
    let (task, pattern) = if silence {
        ("The visitor reports no audible result. Ask if they would like to try another position, a different signal, or stop. No action yet. Do not turn silence into proof.",
        r"^(Would you like|Do you want|Should we|Shall we|Could we) (to |)(try|check|listen|move|use|change|stop|leave) [^.!?\n]{4,70}[?]$")
    } else if heard {
        ("This is the visitor's own report from another position. Ask what they want to do with it. Keep its meaning and further disclosure up to them.",
        r"^(What (would you|should we|do you)|Would you like|How (do you|should we|would you)|Should we) [^.!?\n]{4,80}[?]$")
    } else {
        (
            "You missed this report. Ask the visitor what they noticed from their own position. Do not guess or repeat their question.",
            r"^(Could you|Can you|Would you) (tell me|remind me|describe) what you (saw|heard|noticed|told|said) [^.!?\n]{3,55}[?]$",
        )
    };
    if heard && !recalling {
        let task = format!("{task} Respond with one practical question in character. Let them choose. No new action or observation.");
        if let Some(text) = super::free_voice::follow(
            context.speaker(),
            &context.speaking_style(),
            statement,
            &task,
            &mut generate,
        ) {
            let lower = text.to_lowercase().replace('’', "'");
            if super::free_voice::question(&text)
                && text.len() <= 125
                && ![
                    "i saw",
                    "i heard",
                    "you heard",
                    "we saw",
                    "i'll",
                    "i will",
                    "you saw",
                    "we found",
                    "didn't you",
                ]
                .iter()
                .any(|s| lower.contains(s))
                && (!silence
                    || [
                        "position",
                        "move",
                        "stop",
                        "closer",
                        "further",
                        "farther",
                        "different",
                        "another",
                        "again",
                        "signal",
                        "elsewhere",
                        "nearer",
                    ]
                    .iter()
                    .any(|s| lower.contains(s)))
                && !context.addresses_self(&text)
                && context.ungrounded_prop(&text).is_none()
            {
                return Ok(text);
            }
        }
    }
    let prompt = format!(
        "Speak as {}. {} {} {} Give just your spoken question to the visitor.",
        context.speaker(),
        context.example_voice_direction(""),
        task,
        json!(if heard {
            statement
        } else {
            context.player_words()
        })
    );
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 60,
        schema: Some(
            json!({"type":"object","required":["question"],"additionalProperties":false,"properties":{"question":{"type":"string","pattern":pattern}}}),
        ),
    })?;
    let value: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
    let question = value["question"].as_str().unwrap_or("").trim();
    if !question.ends_with('?')
        || question.chars().any(char::is_control)
        || question.contains(['*', '<', '>'])
        || question.len() > 125
        || ["i saw", "i heard", "we saw", "we found", "i will", "i'll"]
            .iter()
            .any(|w| question.to_lowercase().contains(w))
    {
        return Err(Fallback::WordingRejected);
    }
    if heard && recalling {
        let reply = format!("You said, “{statement}” {question}");
        if reply.len() > 580 || reply.chars().count() > 295 || reply.chars().any(char::is_control) {
            return Err(Fallback::WordingRejected);
        }
        Ok(reply)
    } else {
        Ok(question.into())
    }
}

// A short practical proposal may also look like a request to improvise
// dialogue. The caller requires a checked offer, never an attempted use.
pub(super) fn offers_setup(draft: &str) -> bool {
    let Some(q) = draft.trim().strip_suffix('?') else {
        return false;
    };
    if q.contains(['?', '.', '!', ';', '"', '“', '”']) {
        return false;
    }
    let words = super::named_parties::tokens(q);
    let mut words = words.iter().map(String::as_str);
    if !matches!(
        (words.next(), words.next()),
        (
            Some("could" | "would" | "can" | "shall" | "may"),
            Some("we" | "you")
        )
    ) {
        return false;
    }
    if !matches!(
        words.next(),
        Some(
            "try"
                | "test"
                | "check"
                | "keep"
                | "hold"
                | "set"
                | "put"
                | "move"
                | "use"
                | "place"
                | "run"
        )
    ) {
        return false;
    }
    !words.any(|w| {
        matches!(
            w,
            "not"
                | "if"
                | "whether"
                | "unless"
                | "instead"
                | "without"
                | "imagine"
                | "pretend"
                | "while"
                | "or"
                | "and"
                | "then"
                | "separately"
                | "tell"
                | "say"
                | "explain"
                | "i"
                | "my"
        )
    })
}

// Normalize a location only in an offer with a named tool. Preserve the
// original request and require another proposal-only preview. This keeps
// old receipts replayable without changing the historical place grammar.
pub(super) fn beside(
    scene: &locallore::host::creator_voice::WayfindingScene,
    draft: &str,
) -> Option<String> {
    let body = draft.trim().strip_suffix('?')?;
    let at = body.to_ascii_lowercase().rfind(" by the ")?;
    let site = &body[at + 8..];
    let terms = super::named_parties::tokens(site);
    if !(1..=4).contains(&terms.len())
        || terms.iter().any(|s| {
            matches!(
                s.as_str(),
                "time"
                    | "end"
                    | "start"
                    | "morning"
                    | "evening"
                    | "night"
                    | "afternoon"
                    | "deadline"
            )
        })
    {
        return None;
    }
    let nearby = |text: &str| {
        super::named_parties::tokens(text)
            .windows(terms.len())
            .any(|span| span == terms)
    };
    if !scene.opening_evidence.as_deref().is_some_and(nearby)
        && !scene.current_place.as_deref().is_some_and(nearby)
        && !scene.evidence.iter().any(|s| nearby(s))
    {
        return None;
    }
    let before = &body[..at];
    scene
        .props
        .iter()
        .any(|(tool, _)| before.to_lowercase().contains(&tool.to_lowercase()))
        .then(|| format!("{before} beside the {site}?"))
}

pub(super) fn acknowledge(
    context: &CreatorVoiceContext,
    accepted: bool,
    invitation: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Result<String, Fallback> {
    let (direction, start) = if accepted {
        ("They said yes. Welcome them. Say what you look forward to doing together, without claiming the work is done.",
         "(I('m| am) (glad|happy|looking forward|excited)|I('ll| will) (be glad|be happy|look forward|see you)|We('ll| can)|It('ll| will) be|Welcome)")
    } else {
        ("They said no. Respect their choice without pressure or plans for them. Their training stands.",
         "(I (understand|respect|appreciate)|I('m| am) grateful|Thank you|Thanks|That('s| is) (fine|okay|all right))")
    };
    let repair_prompt = format!("You are {}. {} You asked {}. The student's reply was {}. {} Give just your personal reaction, one short spoken sentence. No instructions, new terms, scores, promises or narration.",context.speaker(),context.example_voice_direction(""),json!(invitation),json!(context.player_words()),direction);
    // Describe the roles without replaying a first-person refusal as
    // the start of the teacher's own line.
    let prompt = format!("You are the host, {}. {} {} Reply warmly to your student in one short sentence. Do not narrate.",context.speaker(),context.speaking_style(),
        if accepted {"You invited them. They said yes! Welcome them to your group."}
        else {"You invited them and they said no. Thank them for being honest. Let them go without pressure."});
    let retry = if accepted {
        format!("You are {}. Your student accepted your invitation. Respond warmly in one short sentence. No instructions.",context.speaker())
    } else {
        format!("You are {}. Your student said no to an invitation from you. Thank them for being direct, in one short sentence. No future plans.",context.speaker())
    };
    // The decision is already committed. Ask for the reaction without
    // choosing its words, then narrow only a failed attempt.
    let repair = format!(r"^{start} [^.!?\n]{{5,96}}[.!]$");
    for (pattern, prompt) in [
        (r"^[^.!?\n]{8,118}[.!]$", &prompt),
        (repair.as_str(), &repair_prompt),
        (repair.as_str(), &retry),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator,
            max_tokens: 72,
            prompt: prompt.clone(),
            schema: Some(
                json!({"type":"object","properties":{"line":{"type":"string","pattern":pattern}},"required":["line"],"additionalProperties":false}),
            ),
        })?;
        let reply: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        let generated = reply["line"].as_str().unwrap_or("").trim();
        // A complete thank-you can be followed by an unsolicited plan.
        // Only keep it if it acknowledges candour, never attendance.
        // Run the same attribution and fact checks on the spoken clause.
        let thanks = (!accepted)
            .then(|| generated.split_once(", but "))
            .flatten()
            .map(|(first, _)| first.trim())
            .filter(|first| {
                let words = first.to_lowercase();
                ["thanks for ", "thank you for "]
                    .iter()
                    .any(|p| words.starts_with(p))
                    && words.split_whitespace().any(|w| {
                        matches!(
                            w,
                            "honest"
                                | "honesty"
                                | "candor"
                                | "candour"
                                | "direct"
                                | "frank"
                                | "straightforward"
                                | "clear"
                                | "openness"
                        )
                    })
                    && !words.contains([',', ';'])
                    && !words.split_whitespace().any(|w| {
                        matches!(
                            w,
                            "coming" | "accepting" | "attending" | "agreeing" | "not" | "helping"
                        )
                    })
            })
            .map(|first| format!("{first}."));
        let line = thanks.as_deref().unwrap_or(generated);
        let lower = line.to_lowercase().replace('’', "'");
        let has = |parts: &[&str]| parts.iter().any(|s| lower.contains(s));
        let contrary = if accepted {
            has(&[
                "declin",
                "refus",
                "not join",
                "can't",
                "won't",
                "didn't",
                "couldn't",
                "no longer",
            ])
        } else {
            has(&[
                "you'll",
                "you will",
                "you can",
                "see you",
                "join",
                "together",
                "come back",
                "change your",
                "welcome",
                " but ",
                "reconsider",
                "look forward",
                "your help",
                "having you",
                "glad you accepted",
                "wait for you",
                "you agreed",
                "you said yes",
            ])
        };
        if !contrary
            && !has(&[
                "i accept",
                "i decline",
                "my decision",
                "to accept",
                "i refuse",
                "your invitation",
                "i don't have time",
                "invite me",
                "inviting me",
            ])
            && (accepted
                || lower.contains("you")
                || lower.contains("thanks")
                || lower.contains("understand"))
            && !line.contains(['"', '“', '”'])
            && context.ungrounded_prop(line).is_none()
            && line.ends_with(['.', '!'])
            && !line.chars().any(|c| c.is_numeric() || c.is_control())
            && !has(&[
                "*",
                "<",
                ">",
                ":",
                "[",
                "]",
                "must ",
                "need to",
                "you should",
                "you have to",
                "completed",
                "finished",
                "earned",
                "lost ",
                "signed",
                "promise",
                "rank ",
                "level ",
            ])
            && !context.addresses_self(line)
            && !super::spoken_question::echoes_player(context.player_words(), line)
        {
            return Ok(line.into());
        }
    }
    Err(Fallback::WordingRejected)
}
