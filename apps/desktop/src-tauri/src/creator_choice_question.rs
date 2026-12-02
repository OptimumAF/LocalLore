//! Two ordinary questions need different evidence. A resident owns their
//! next preference. A limitation on observation comes from shared scene facts.
use super::*;
use locallore::host::creator_voice::WayfindingScene;

/// A relayed preference and a practical question have different speakers. Keep
/// the source attribution while answering the question as the receiving character.
fn answer_after_report(
    scene: &WayfindingScene,
    claim: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!(
        "You are {} at {}. Your role: {}. The visitor reports this other person's preference: {}. \
         NOW the visitor asks YOU: {}. Answer ONLY that second question. Say what you can do, \
         what you would suggest, or ask for one piece of information that changes your decision. \
         Mention the thing being decided. You have not made the change. Don't repeat the report.",
        scene.speaker, scene.here, scene.own_persona, json!(claim), json!(question)
    );
    let response = generate(Generation {
        role: Role::Narrator, prompt, max_tokens: 95,
        schema: Some(json!({
            "type":"object","additionalProperties":false,"required":["text"],
            "properties":{"text":{"type":"string","pattern":r"^(I (can |could |would |need |don't |wouldn't )|I'd (like |want |need |rather )|We (can |could |should )|Do (they |we |you )|Would (they |you ))[A-Za-z][^.!?\n]{5,110}[.!?]$"}}
        })),
    }).ok();
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2).map(str::to_lowercase).collect::<Vec<_>>();
    // When a proposal is qualified, that condition is the part whose
    // feasibility the player is testing, rather than the general activity.
    let lower = question.to_lowercase();
    let condition = ["without ", "provided ", "as long as ", "instead of "].iter()
        .filter_map(|prefix| lower.match_indices(prefix).find(|(i, _)|
            *i == 0 || lower[..*i].ends_with(char::is_whitespace)).map(|(i, _)| i))
        .min().and_then(|i| lower.get(i..))
        .map(|part| part.trim_end_matches(['?', '.', '!']).trim())
        .filter(|part| part.len() < 95);
    let topic: Vec<_> = words(condition.unwrap_or(question)).into_iter().filter(|w|
        !matches!(w.as_str(), "can" | "the" | "you" | "our" | "may" | "this" | "that" |
            "could" | "what" | "which" | "who" | "how" | "are" | "have" | "should" | "would" |
            "with" | "without" | "when" | "will" | "they" | "their" | "for" | "and" | "about")
    ).collect();
    if let Some(line) = response.as_deref().and_then(|raw|
        spoken_question::spoken_reply(raw, question, &scene.speaker)) {
        let reply = words(&line);
        // Matching the name of a restricted object does not show that an
        // answer respected the restriction ("without showing her drawing").
        // If the generated line drops that condition, ask the speaker to
        // choose whether to agree or to seek permission below.
        let honors_condition = condition.is_none_or(|part| {
            !part.starts_with("without ") || reply.iter().any(|w|
                matches!(w.as_str(), "without" | "instead" | "only" | "just" |
                    "never" | "private" | "permission" | "consent" | "before" | "not"))
        });
        if honors_condition && topic.iter().any(|w| reply.contains(w)) &&
            spoken_question::displayable_speech(&line, &scene.own_persona) &&
            !line.to_lowercase().contains("i saw") {
            return Some(line);
        }
    }
    // Ask about the unresolved part of the question. Bind the topic to the
    // visitor's own words so a recovery cannot invent a new reservation,
    // person, or requirement. The character can defer or offer to check.
    if let Some(condition) = condition {
        let who = claim.split_whitespace().next()?;
        let communication = lower.split_whitespace().any(|w| matches!(w, "tell" | "explain" | "repeat" | "relay" | "quote" | "share"));
        let alternatives = [
            format!("Did {who} also ask for that part, “{condition}”? I'd want to check before I decide."),
            if communication {
                format!("I can pass on your account {condition}. I'll say who told me.")
            } else {
                format!("I'm willing to consider it {condition}. I'd want to hear from {who} before we change anything.")
            },
        ];
        let raw = generate(Generation {
            role: Role::Narrator, max_tokens: 32,
            prompt: format!("{}: {}. The player asks {}. Do you want to check whether {} asked for that condition, or would you consider it subject to their choice?", scene.speaker, scene.own_persona, json!(question), who),
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"answer":{"enum":["check","consider"]}},"required":["answer"]})),
        }).ok()?;
        let result: Value = serde_json::from_str(&raw).ok()?;
        return match result["answer"].as_str()? {
            "check" => Some(alternatives[0].clone()),
            "consider" => Some(alternatives[1].clone()),
            _ => None,
        };
    }
    let raw = generate(Generation {
        role: Role::Narrator, max_tokens: 65,
        prompt: format!("The visitor asks {}. Copy one short noun phrase from the question naming the thing being decided, including its article if present. Choose whether you want the affected person's preference or need to check authority.", json!(question)),
        schema: Some(json!({"type":"object","additionalProperties":false,"required":["subject","need"],
            "properties":{"subject":{"type":"string","pattern":"^[A-Za-z][A-Za-z '-]{1,39}$"},
            "need":{"enum":["preference","authority"]}}})),
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let subject = parsed["subject"].as_str()?.trim();
    let subject_words = words(subject);
    if subject.split_whitespace().count() > 6 || !topic.iter().any(|w| subject_words.contains(w))
        || !question.to_lowercase().contains(&subject.to_lowercase()) { return None; }
    match parsed["need"].as_str()? {
        "preference" => Some(format!("Before I decide about {subject}, did they tell you what they'd like me to do?")),
        "authority" => Some(format!("Before we make a decision about {subject}, who has the final say?")),
        _ => None,
    }
}

pub(super) fn account(
    scene: &WayfindingScene, draft: &str, profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String,Fallback>,
    checked: impl Fn(&str,&str)->Option<String>,
) -> Option<CreatorInterpretation> {
    if let Some(report) = &scene.report_reply {
        let options: Vec<_> = report.options.iter().map(|(_, line)| line).collect();
        let prompt = format!("As {} at {}, choose your reply. Your outlook is {}. The visitor asks {}. You can relay only what was told to you, or keep the account private. Respond with your chosen wording.", scene.speaker, scene.here, scene.own_persona, json!(draft));
        let raw = generate(Generation { role: Role::Narrator, prompt, max_tokens: 125,
            schema: Some(json!({"type":"object","additionalProperties":false,"required":["reply"],
                "properties":{"reply":{"enum":options}}})),
        }).ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let line = parsed["reply"].as_str()?;
        let (label, _) = report.options.iter().find(|(_, text)| text == line)?;
        let wire = format!("Open scene: {}",json!({"act":"respond","original":draft,"relayed_source":report.source,"line":line}));
        if checked(&wire,label).as_deref() != Some(*label) { return None; }
        return Some(CreatorInterpretation::LocalModel {candidate: CreatorActionCandidate {text:wire,label:(*label).into()},model_profile:profile.into()});
    }
    let (source,claim,recall)=scene.reported_preference.as_ref()?;
    let question = draft.split_inclusive(['.', '!', '?', ';', '\n'])
        .map(str::trim).find(|part| part.ends_with('?'))
        .map(|part| locallore::play::report_and_question(part).map_or(part, |(_, question)| question));
    let reaction = if let Some(question) = question.filter(|_| !recall) {
        answer_after_report(scene, claim, question, &mut generate)?
    } else {
        report_reaction(scene, draft, claim, &mut generate)?
    };
    let line=format!("You told me, “{claim}.” {reaction}");
    let wire=format!("Open scene: {}",json!({"act":"respond","original":draft,"report_source":source,"line":line}));
    let expected=if *recall {"Source of the account"} else {"Heard the player's account"};
    if checked(&wire,expected).as_deref()!=Some(expected) {return None;}
    Some(CreatorInterpretation::LocalModel{candidate:CreatorActionCandidate{text:wire,label:expected.into()},model_profile:profile.into()})
}

fn report_reaction(
    scene: &WayfindingScene, draft: &str, claim: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt=format!("You are {}. You learned this only through the visitor's report: {}. Their whole turn: {}. Give one short response about their concrete request, as your own opinion. You did not witness the absent person's choice; never attribute the words directly to them. Names are already in the report. No new visit, booking, or completed action. If asked for the source, explain that you heard the visitor's account. Output only your response.",scene.speaker,json!(claim),json!(draft));
    let raw=generate(Generation{role:Role::Narrator,prompt,max_tokens:78,schema:Some(json!({
        "type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":r"^(I (can |could |would |think |only |wasn't |didn't |haven't )|I'd (rather |like to )|We (can |could ))[A-Za-z][^.!?\n]{3,85}[.!?]$"}},"required":["reply"]
    }))}).ok()?;
    let v:Value=serde_json::from_str(&raw).ok()?;
    let reaction=v["reply"].as_str()?.trim();
    let first_person= reaction.starts_with("I ")||reaction.starts_with("I'd ")||reaction.starts_with("We ");
    let invents_person=reaction.split_whitespace().skip(1).any(|w| {
        let w=w.trim_matches(|c:char|!c.is_alphanumeric());
        w.len()>1 && w.chars().next().is_some_and(char::is_uppercase) && !matches!(w,"I'm"|"I'd"|"I've"|"I'll")
    });
    let claims_witness=reaction.to_lowercase().contains("i saw")||reaction.to_lowercase().contains("i can hear")||reaction.to_lowercase().contains("i could hear");
    let reaction=if first_person && !invents_person && !claims_witness && spoken_question::displayable_speech(reaction,&scene.own_persona) && !spoken_question::echoes_player(draft,reaction) {
        reaction.to_owned()
    } else {
        let options=["I didn't hear the choice firsthand.", "I'd like to leave that decision open.", "I can work with that for now."];
        let raw=generate(Generation{role:Role::Narrator,prompt:format!("You are {} at {}. The visitor told you {}. Their question: {}. Pick your response based on what YOU heard and are willing to do.",scene.speaker,scene.here,json!(claim),json!(draft)),max_tokens:36,
            schema:Some(json!({"type":"object","properties":{"reply":{"enum":options}},"required":["reply"],"additionalProperties":false}))}).ok()?;
        let v:Value=serde_json::from_str(&raw).ok()?;
        let selected=v["reply"].as_str()?;
        if !options.contains(&selected) {return None;}
        selected.to_owned()
    };
    Some(reaction)
}

/// Isolate the invitation from any earlier decision stated in the same turn.
fn alternatives(draft: &str) -> Option<(&str, &str)> {
    let question = draft.trim_end().strip_suffix('?')?
        .rsplit(['.', '!', '?', '\n', ';']).next()?.trim();
    let lower = question.to_ascii_lowercase();
    let (left, right) = lower.split_once(" or ")?;
    let leads = ["would you like ", "would you rather ", "would you prefer ", "do you prefer ",
        "do you want ", "would you choose ", "should i ", "shall i ", "may i "];
    let start = leads.iter().filter_map(|lead| left.match_indices(lead).find(|(i, _)|
        *i == 0 || left[..*i].trim_end().ends_with(',')).map(|(i, _)| (i, *lead))).min()?;
    let after = if start.1.ends_with("i ") { start.0 + start.1.len() - 2 } else { start.0 + start.1.len() };
    let first = question[after..left.len()].trim_end_matches([',', ' ']);
    let offset = leads.iter().find(|lead| right.starts_with(**lead)).map_or(0, |lead|
        if lead.ends_with("i ") { lead.len()-2 } else { lead.len() });
    let second = question[left.len()+4+offset..].trim();
    (!first.is_empty() && !second.is_empty() && !second.to_ascii_lowercase().contains(" or ")).then_some((first, second))
}

/// Reflect the visitor's offer back from the speaker's point of view.
fn as_preference(offer: &str) -> String {
    let mut words = Vec::new();
    for (i, word) in offer.split_whitespace().enumerate() {
        words.push(match word.to_ascii_lowercase().as_str() {
            "i" if i == 0 => "you to",
            "i" | "me" => "you", "my" => "your", "mine" => "yours", "myself" => "yourself",
            "yourself" => "myself",
            "you" if i == 0 => "to", "you" => "me", "your" => "my", "yours" => "mine",
            _ => word,
        });
    }
    words.join(" ")
}

/// When the choice is who should speak, keep the roles attached to the
/// offered work. Neither alternative is an instruction to deliver it now.
fn role_alternatives(first: &str, second: &str) -> Option<[String; 2]> {
    fn visitor_action(offer: &str) -> Option<&str> {
        let lower = offer.to_ascii_lowercase();
        ["have me ", "let me ", "ask me to ", "me to ", "i "].iter()
            .find(|prefix| lower.starts_with(**prefix)).map(|prefix| offer[prefix.len()..].trim())
    }
    let (own, theirs, reverse) = match (visitor_action(first), visitor_action(second)) {
        (None, Some(theirs)) => (first, theirs, false),
        (Some(theirs), None) => (second, theirs, true),
        _ => return None,
    };
    let normalized = own.to_ascii_lowercase();
    let own = own.strip_prefix("to ").unwrap_or(own);
    if !["ask ", "tell ", "speak ", "talk ", "explain ", "invite ", "take ", "carry ", "pass ", "read ", "show ", "send "]
        .iter().any(|verb| own.to_ascii_lowercase().starts_with(verb))
        || normalized.starts_with("me ") || theirs.is_empty() { return None; }
    let i_speak = format!("I'd rather {}.", as_preference(own));
    let you_speak = format!("I'd like you to {}.", as_preference(theirs));
    Some(if reverse { [you_speak, i_speak] } else { [i_speak, you_speak] })
}

pub(super) fn offered_preference(
    scene: &WayfindingScene, draft: &str, profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (first, second) = alternatives(draft)?;
    if let Some([first_line, second_line]) = role_alternatives(first, second) {
        let choices = [first_line, second_line, "I'd rather leave that question here for now.".into(),
            "I'd like to decide who asks a little later.".into()];
        let raw = generate(Generation {role:Role::Narrator, max_tokens:88,
            prompt:format!("You are {} at {}. Your outlook is {}. Your recent conversation: {}. The visitor asks {}. Choose who YOU would prefer to speak, or defer. The conversation has not been delivered. Choose your reply exactly.", scene.speaker, scene.here, scene.own_persona, json!(scene.recent.iter().rev().take(2).collect::<Vec<_>>()), json!(draft)),
            schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"enum":choices}},"required":["reply"]}))}).ok()?;
        let picked:Value=serde_json::from_str(&raw).ok()?;
        let line=choices.iter().find(|line|Some(line.as_str())==picked["reply"].as_str())?;
        return record_preference(draft,line,profile,checked);
    }
    let options = [as_preference(first), as_preference(second)];
    let prompt = format!(
        "You are {} at {}. Your motives: {}. The visitor asks {}. Choose only YOUR preference on this new decision. \
         The visitor offered two possibilities, written here FROM YOUR perspective: A {}, B {}. \
         You can choose A, B, neither, or time to decide. Nobody has carried it out. Other people decide separately. \
         Say your choice in one brief first-person sentence that names the concrete difference.",
        scene.speaker, scene.here, scene.own_persona, json!(draft), json!(options[0]), json!(options[1])
    );
    let raw = generate(Generation { role: Role::Narrator, prompt, max_tokens: 100, schema: Some(json!({
        "type":"object","additionalProperties":false,"required":["choice","text"],"properties":{
            "choice":{"enum":["A","B","neither","later"]},
            "text":{"type":"string","pattern":r"^(I prefer |I'd prefer |I'd rather |I'd like |I want |I'd choose |I need |I don't want )[A-Za-z][^.!?\n]{2,104}[.!]$"}
        }
    })) }).ok()?;
    let response: Value = serde_json::from_str(&raw).ok()?;
    let choice = response["choice"].as_str()?;
    let proposed = spoken_question::spoken_reply(&raw, draft, &scene.speaker)
        .filter(|line| spoken_question::displayable_speech(line, &scene.own_persona));
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len()>2)
        .map(str::to_lowercase).filter(|w| !matches!(w.as_str(), "you"|"your"|"yours"|"the"|"and"|"with"|
            "that"|"would"|"there"|"want"|"prefer"|"rather"|"like"|"between"|"one"|"they"|"them")).collect::<Vec<_>>();
    let line = match choice {
        "A" | "B" => {
            let chosen = usize::from(choice=="B");
            let other = words(&options[1-chosen]);
            let selected = words(&options[chosen]);
            proposed.filter(|line| {
                let reply = words(line);
                // Repeating the verb is insufficient when someone else would perform it.
                // "I want to wait outside" cannot select "you to wait outside".
                let actor = options[chosen].split_once(" to ").map(|(actor, _)| actor.trim());
                let voiced = line.to_lowercase();
                let honors_actor = actor.is_none_or(|actor| {
                    let actor = actor.to_lowercase();
                    ["prefer ", "prefer for ", "like ", "want ", "rather ", "choose "].iter()
                        .any(|lead| voiced.contains(&format!("{lead}{actor} ")))
                });
                honors_actor && selected.iter().any(|w| !other.contains(w) && reply.contains(w)) &&
                    !other.iter().any(|w| !selected.contains(w) && reply.contains(w)) &&
                    !line.to_ascii_lowercase().contains("not ") && !line.to_ascii_lowercase().contains("don't ")
            }).unwrap_or_else(|| format!("I'd prefer {}.", options[chosen]))
        }
        "neither" => "I'd rather we didn't do either of those.".into(),
        "later" => "I'd like a little longer to decide between those two.".into(),
        _ => return None,
    };
    record_preference(draft,&line,profile,checked)
}

fn record_preference(draft: &str, line: &str, profile: &str,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let text = format!("Open scene: {}", json!({"act":"respond","original":draft,"line":line,"personal_words":{"answering":null}}));
    let label = "Give them the choice";
    if checked(&text,label).as_deref() != Some("In their own words") { return None; }
    Some(CreatorInterpretation::LocalModel {candidate:CreatorActionCandidate{text,label:label.into()},model_profile:profile.into()})
}

pub(super) fn answer(
    scene: &WayfindingScene, draft: &str, profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let lower = draft.to_lowercase();
    let tokens: Vec<_> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w|!w.is_empty()).collect();
    let has = |word: &str| tokens.contains(&word);
    let question = draft.trim_end().ends_with('?');
    let normalized = draft.split_whitespace().collect::<Vec<_>>().join(" ");
    let offered_alternatives = normalized.to_lowercase().contains(" or ") &&
        ["would you like", "do you want", "would you choose", "do you prefer", "would suit you"]
            .iter().any(|question|lower.contains(question));
    let preference = question && (has("you") || has("your")) && (offered_alternatives || has("prefer") || has("rather") ||
        (has("where") || has("which") || has("how"))
            && (has("would") || has("want") || has("choose") || has("pick") || has("like")))
        && !["should i", "can i", "would you help", "would you mind if", "where should", "how would i", "what would convince", "why would", "how would you know"]
            .iter().any(|s|lower.contains(s))
        && !(has("me") && (has("tell") || has("show") || has("stand")));
    let perception = question && ["see", "hear", "visible", "spot", "sight", "view", "make out"].iter()
        .any(|s|tokens.contains(s) || lower.contains("make out") || has("sightline") || has("viewpoint"))
        && !has("prefer") && !has("rather") && !lower.contains("would you like");
    let (line, label, target, basis) = if perception {
        let facts = &scene.perception_limits;
        if facts.is_empty() { return None; }
        let mut statements: Vec<_> = facts.iter().map(|s|s.to_string()).collect();
        let scoped_view = has("from") && (has("where") || has("controls") || has("position") || has("stand") || has("stood"))
            || has("sightline") || has("viewpoint");
        if facts.len() != 1 || !scoped_view {
            statements.push("Different question".into());
        }
        let prompt = format!("You are {}. The visitor asks {}. Which of these known physical limitations directly answers them? Pick the actual sentence, or Different question. Say what can be established from this viewpoint. A fact about one viewpoint does not establish what people at another position saw. {}",scene.speaker,json!(draft),json!(facts));
        let line = generate(Generation { role: Role::Narrator, prompt, max_tokens: 80, schema:Some(json!({
            "type":"object","properties":{"answer":{"enum":statements}},"required":["answer"],"additionalProperties":false
        })) }).ok().and_then(|r|serde_json::from_str::<Value>(&r).ok())?["answer"].as_str()?.to_owned();
        if !facts.contains(&line) { return None; }
        (line.clone(), "Answer from this viewpoint", "Scene conversation", Some(line))
    } else if preference {
        let alternatives = normalized.split_once(" or ").map(|(first, second)| {
            let first = first.rsplit(['.', '!', '?']).next().unwrap_or(first).trim();
            (first, second.trim().trim_end_matches('?'))
        });
        let focus = if let Some((first, second)) = alternatives {
            format!("The two options just offered are {} and {}. State which you would prefer, or decline both. Center your answer on THAT difference. Your earlier preference may concern something else.", json!(first), json!(second))
        } else {
            "Answer what you would like to do, and say where or how if asked. You can defer or explain what you need before choosing.".to_owned()
        };
        let prompt = format!("You are {} at {}. Your outlook: {}. Visitor asks: {}. {} No one has acted yet. In your own first person, one complete sentence.", scene.speaker,scene.here,scene.own_persona,json!(draft),focus);
        let raw = generate(Generation{role:Role::Narrator,prompt,max_tokens:82,schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"text":{"type":"string","pattern":r"^(I'd (rather |like to |try |choose |pick |stay |go )|I (want to |would |prefer |haven't |need |can't decide |want a |think I'd ))[A-Za-z][^.!?\n]{3,105}[.!?]$"}},"required":["text"]}))}).ok();
        let line = raw.as_deref().and_then(|r|spoken_question::spoken_reply(r,draft,&scene.speaker))
            .filter(|line|spoken_question::displayable_speech(line,&scene.own_persona))
            .filter(|line|alternatives.is_none() || {
                let lower=line.to_lowercase();
                let ordinal=["the first", "the second", "option one", "option two", "first option", "second option"]
                    .iter().any(|which| lower.contains(which));
                !ordinal && scene.personal_words.as_ref().is_none_or(|(_,owner,prior)|
                    owner!=&scene.speaker || !line.eq_ignore_ascii_case(prior))
            });
        let line = if let Some(line)=line { line } else {
            let (first,second) = alternatives?;
            let prompt = format!("You are {}. {} Choose between the actual offers or ask the visitor to let you decide later. First: {} Second: {} What would YOU like?",scene.speaker,scene.own_persona,json!(first),json!(second));
            let first_option = first.trim_end_matches([',', ' ']);
            let first_option = first_option.split_once(',')
                .map_or(first_option, |(_, offer)| offer.trim());
            let first_option = ["would you like ", "do you want ", "would you choose ", "do you prefer "]
                .iter().find_map(|lead| first_option.to_ascii_lowercase().strip_prefix(lead)
                    .map(|tail| &first_option[first_option.len()-tail.len()..])).unwrap_or(first_option);
            let opts = [format!("I'd choose “{first_option}.”"), format!("I'd choose “{second}.”"),
                format!("I'd like more time before I choose between “{first_option}” and “{second}.”")];
            let raw=generate(Generation{role:Role::Narrator,prompt,max_tokens:38,schema:Some(json!({"type":"object","properties":{"answer":{"enum":opts}},"required":["answer"],"additionalProperties":false}))}).ok()?;
            let v:Value=serde_json::from_str(&raw).ok()?;
            let picked=v["answer"].as_str()?;
            if !opts.iter().any(|s| s == picked){return None;}
            picked.to_owned()
        };
        (line, "Give them the choice", "In their own words", None)
    } else { return None; };
    let wire = if let Some(source) = basis {
        json!({"act":"respond","original":draft,"line":line,"basis":source})
    } else {json!({"act":"respond","original":draft,"line":line,"personal_words":{"answering":null}})};
    let text = format!("Open scene: {wire}");
    if checked(&text,label).as_deref() != Some(target) { return None; }
    Some(CreatorInterpretation::LocalModel { candidate: CreatorActionCandidate{text,label:label.into()}, model_profile:profile.into() })
}

