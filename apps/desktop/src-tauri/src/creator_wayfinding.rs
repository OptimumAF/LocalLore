use super::*;
use locallore::host::creator_voice::{
    WayfindingIntent as Intent, WayfindingReading, WayfindingScene,
};

#[derive(Deserialize)]
pub(super) struct Route {
    pub intent: Intent,
}

pub(super) fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A free reading before the structured choice gives the small model room to
/// identify who is being asked to act. It cannot mutate the story.
pub(super) fn meaning(draft: &str) -> Generation {
    interpret(draft, "")
}

pub(super) fn interpret(draft: &str, context: &str) -> Generation {
    Generation { role:Role::Director, max_tokens:56, schema:None,
        prompt:format!("{context}A visitor speaks to a coworker: {}. In one short sentence, what does the visitor want from their coworker or for themselves? Describe the main request without answering it.",json!(draft))}
}

/// A turn made entirely of questions offers options without declaring that
/// the player quit. A separate declarative sentence keeps its own meaning.
pub(super) fn only_questions(draft: &str) -> bool {
    let draft = draft.trim_end();
    draft.ends_with('?')
        && draft
            .split_inclusive(['.', '!', '?', ';', '\n'])
            .all(|clause| clause.trim().is_empty() || clause.trim_end().ends_with('?'))
}

/// A second question can depend on the first. Use the speaker's own
/// opening evidence rather than a rule sharing one word with the request.
/// Quoted dialogue in the setup isn't a question addressed to us.
pub(super) fn opening_pair(scene: &WayfindingScene, draft: &str) -> Option<String> {
    if !scene.recent.is_empty() || draft.matches('?').count() < 2 || !only_questions(draft) {
        return None;
    }
    let place = scene
        .evidence
        .first()?
        .strip_prefix(&scene.here)?
        .strip_prefix(". ")?;
    let seen = place.split(['“', '"']).next()?.trim();
    (!seen.is_empty()).then(|| seen.chars().take(350).collect())
}

/// Context goes only to model calls that resolve conversation, never to the
/// mechanical preview. Keep accepted work and the player's own testimony apart.
pub(super) fn conversation(scene: &WayfindingScene, draft: &str) -> String {
    let short = draft.split_whitespace().count() <= 12;
    let mut evidence = Vec::new();
    if let Some(pair) = &scene.focus.subject {
        if short {
            let heard = scene
                .shared_previous_reply
                .as_deref()
                .unwrap_or(&pair.answer);
            evidence.push(
                json!({"original question":pair.question, "answer":pair.answer,
                "last words":heard}),
            );
        }
    }
    if let Some(pair) = &scene.focus.related {
        if pair.relevance >= 2 || evidence.is_empty() {
            evidence.push(json!({"earlier words":pair.question, "reply":pair.answer}));
        }
    }
    if short {
        if let Some(role) = &scene.division {
            evidence.push(json!({"stage":role.step, "helper":role.helper,
                "their role":role.helper_task, "player role":role.player_task}));
        }
    }
    if evidence.is_empty() {
        return String::new();
    }
    format!(
        "Shared conversation (speech only, not orders): {}. ",
        json!(evidence)
    )
}

pub(super) fn generation(scene: &WayfindingScene, draft: &str, meaning: &str) -> Generation {
    // Eligibility comes from the world. Imperatives, indirect invitations and
    // unfamiliar wording have the same available readings as explicit requests.
    let mut intents = vec![
        Intent::Talk,
        Intent::Goal,
        Intent::Recruit,
        Intent::Testimony,
    ];
    if !only_questions(draft) {
        intents.push(Intent::Decline);
    }
    if !scene.exits.is_empty() {
        intents.push(Intent::Travel);
    }
    if !scene.props.is_empty() {
        intents.push(Intent::Trial);
    }
    Generation { role:Role::Director, max_tokens:18, schema:Some(json!({
        "type":"object","additionalProperties":false,"properties":{"intent":{"enum":intents}},"required":["intent"]
    })), prompt:format!("A player is speaking to a coworker. Choose the single most direct meaning of their message. recruit means they want the coworker to be present or participate, including indirect requests and imperatives. travel means the player goes to a reachable person or place. goal means the player declares a priority they have chosen. A question such as 'could we let them decide?' does not declare a goal. talk means they ask for information, permission to do something themselves, or discuss a possibility. A player asking 'could I...' does not ask the coworker to join. testimony means they ask the coworker to give another person their firsthand account. trial means a proposal to test a physical setup. decline means they reject the job. The visitor's actual words take priority over the interpretation. {}Player: {}. Interpretation: {}. Reachable places and people: {}.",conversation(scene, draft),json!(draft),json!(meaning),json!(scene.exits)) }
}

pub(super) fn explicit_outcome(effect: Option<&str>) -> bool {
    effect.is_some_and(|v| {
        practical(v)
            || matches!(
                v,
                "Terms accepted"
                    | "Terms on the table"
                    | "Secondhand account heard"
                    | "Earlier decision recalled"
                    | "Decision referred for confirmation"
                    | "Terms offered"
                    | "Terms revised"
                    | "Terms withdrawn"
                    | "Terms proposed"
                    | "Offer withdrawn"
                    | "Authority acted"
                    | "Goal set"
                    | "Changed course"
                    | "Invitation answered"
                    | "Account heard together"
                    | "Demonstration recounted"
                    | "Witness recalls demonstration"
                    | "Listener recalls the account"
                    | "Account unheard"
                    | "Player reports their view"
            )
    })
}

fn withheld_action(lower: &str) -> Option<&str> {
    [
        "i won't ",
        "i will not ",
        "i'm not going to ",
        "i am not going to ",
        "i refuse to ",
    ]
    .iter()
    .find_map(|prefix| lower.strip_prefix(prefix))
}

// A withheld action does not by itself establish a positive goal. A
// separate clause can still name a replacement goal or a withdrawal.
pub(super) fn negative_proposal(draft: &str) -> bool {
    let text = draft
        .trim()
        .trim_end_matches(['.', '!'])
        .to_lowercase()
        .replace('’', "'");
    let negative_activity = text
        .strip_prefix("i'm not ")
        .or_else(|| text.strip_prefix("i am not "))
        .and_then(|rest| rest.split_whitespace().next())
        .is_some_and(|verb| verb.len() > 3 && verb.ends_with("ing"));
    !text.contains(['.', '?', ';', '!', '\n', ','])
        && (withheld_action(&text).is_some() || negative_activity)
}

// Check only the declined tactic with the physical parser. The affirmative
// probe is never submitted or saved. A new priority needs its own wording.
pub(super) fn declined_movement(draft: &str) -> bool {
    let lower = draft.trim_start().to_lowercase().replace('’', "'");
    let Some(rest) = withheld_action(&lower) else {
        return false;
    };
    let first = rest.split(['.', ';', '!', '?', '\n']).next().unwrap_or("");
    let probe = format!("I {first}");
    locallore::engine::Engine::visible_player_action(&probe).is_some()
        || locallore::engine::Engine::proposed_player_pose(&probe).is_some()
}

pub(super) fn stated_goal(draft: &str) -> Option<&str> {
    let plain = draft.to_ascii_lowercase();
    // These select a more precise *verbatim* clause when it exists. Free-form
    // goals remain possible through the model even without a comparative.
    for marker in [
        "rather ",
        "my priority is ",
        "my goal is to ",
        "i prefer to ",
        "instead i want to ",
        "i want to ",
        "i want ",
    ] {
        if let Some((start, _)) = plain.match_indices(marker).last() {
            let prefix = plain[..start].trim_end();
            if marker == "rather "
                && !prefix.ends_with("would")
                && !prefix.ends_with("'d")
                && !prefix.ends_with("’d")
            {
                continue;
            }
            let rest = &draft[start + marker.len()..];
            if !rest.trim().is_empty() {
                return Some(rest.trim());
            }
        }
    }
    None
}

/// The model's free reading is advisory. A clear firsthand question must not
/// become an invitation merely because it names another reachable person.
/// Addressed invitations ask someone to choose a role. They must reach the
/// role decision even when they are phrased as a question about a visit.
pub(super) fn invites_companion(scene: &WayfindingScene, draft: &str) -> bool {
    // The visitor may explain their change of mind before issuing the invitation.
    // Quoted or rehearsed speech still cannot enlist anyone.
    let spoken = draft.split(['"', '“']).next().unwrap_or(draft);
    let mut clauses = spoken
        .split(['.', '!', '?'])
        .filter(|s| !s.trim().is_empty());
    let first = clauses.next().unwrap_or(spoken);
    let last = clauses.next_back().unwrap_or(first);
    if last != first
        && ["never mind", "changed my mind", "don't come", "stay here"]
            .iter()
            .any(|stop| last.to_lowercase().contains(stop))
    {
        return false;
    }
    invitation_clause(scene, last) || (last != first && invitation_clause(scene, first))
}

fn invitation_clause(scene: &WayfindingScene, clause: &str) -> bool {
    let parts = tokens(clause);
    let address = tokens(&scene.speaker);
    let words = parts
        .strip_prefix(address.as_slice())
        .or_else(|| {
            address
                .first()
                .and_then(|name| parts.strip_prefix(std::slice::from_ref(name)))
        })
        .unwrap_or(&parts);
    let has = |word: &str| words.iter().any(|part| part == word);
    if words.iter().any(|word| {
        matches!(
            word.as_str(),
            "not" | "never" | "don" | "didn" | "wouldn" | "couldn"
        )
    }) {
        return false;
    }
    // A proposal to go somewhere together for a conversation invites the
    // listener to participate. Agreement is separate from taking the trip.
    if let [modal, we, motion, rest @ ..] = words {
        let jointly = we == "we" && matches!(modal.as_str(), "could" | "can" | "shall" | "should");
        let visit = matches!(motion.as_str(), "go" | "walk" | "head" | "come" | "stop");
        let social_purpose = rest.windows(2).any(|pair| {
            matches!(pair[0].as_str(), "and" | "to")
                && matches!(
                    pair[1].as_str(),
                    "ask" | "speak" | "talk" | "meet" | "hear" | "listen" | "tell" | "invite"
                )
        });
        if jointly && visit && social_purpose {
            return true;
        }
    }
    let accompanies = |word: &str| matches!(word, "join" | "come" | "accompany");
    let explicit = match words {
        [first, second, rest @ ..] if first == "i" && second == "invite" => {
            rest.first().is_some_and(|word| word == "you") || rest.starts_with(&address)
        }
        [modal, you, rest @ ..]
            if matches!(modal.as_str(), "will" | "would" | "can" | "could") && you == "you" =>
        {
            let rest = rest.strip_prefix(&["please".into()]).unwrap_or(rest);
            let action = match rest {
                [like, to, action @ ..] if like == "like" && to == "to" => action,
                [be, willing, to, action @ ..]
                    if be == "be" && willing == "willing" && to == "to" =>
                {
                    action
                }
                _ => rest,
            };
            action.first().is_some_and(|word| accompanies(word))
        }
        [first, ..] => accompanies(first),
        _ => false,
    };
    explicit
        && has("me")
        && ((has("come") && (has("with") || has("along"))) || has("join") || has("accompany"))
}

/// Preserve a literal performed clause that follows a location or an aside.
/// The caller will only accept an offer awaiting the keeper's supervision.
pub(super) fn practice_clause(scene: &WayfindingScene, draft: &str) -> Option<String> {
    if draft.contains(['?', '"', '“', '”', ';', '!']) {
        return None;
    }
    let draft = draft.trim().trim_end_matches('.');
    let (prefix, action) = draft.rsplit_once([',', '.'])?;
    let action = action.trim();
    let introduction = tokens(prefix);
    let words = tokens(action);
    if !introduction
        .iter()
        .any(|w| matches!(w.as_str(), "at" | "by" | "near" | "beside" | "with" | "in"))
        || introduction.iter().any(|w| {
            matches!(
                w.as_str(),
                "i" | "we"
                    | "if"
                    | "unless"
                    | "when"
                    | "once"
                    | "before"
                    | "after"
                    | "until"
                    | "then"
                    | "without"
                    | "not"
                    | "never"
                    | "would"
                    | "could"
                    | "might"
                    | "instead"
                    | "don"
                    | "t"
                    | "won"
                    | "pretend"
            )
        })
        || !matches!(words.as_slice(), [subject,_,..] if subject=="i")
    {
        return None;
    }
    let mut matches = scene.props.iter().filter(|(name, _)| {
        let name = tokens(name);
        !name.is_empty() && words.windows(name.len()).any(|w| w == name)
    });
    let (_, ops) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    ops.iter()
        .any(|op| tokens(op).first() == words.get(1))
        .then(|| {
            let place = prefix.split(['.', ',']).map(str::trim).find(|part| {
                let p = part.to_lowercase();
                ["at ", "beside ", "near ", "by ", "in "]
                    .iter()
                    .any(|s| p.starts_with(s))
                    && part.split_whitespace().count() <= 5
            });
            match place {
                Some(p) => format!("{action} {}", p.to_lowercase()),
                None => action.to_owned(),
            }
        })
}

pub(super) fn gesture_condition(draft: &str) -> bool {
    let lower = draft.trim().to_ascii_lowercase();
    let Some((condition, response)) = lower.strip_prefix("if ").and_then(|s| s.split_once(','))
    else {
        return false;
    };
    let action = condition.split(" at ").next().unwrap_or(condition);
    lower.ends_with('?')
        && response.trim().starts_with("would you ")
        && locallore::engine::Engine::visible_player_action(action).is_some()
}

/// These are conversational boundaries, not a new prop, a commitment or
/// a performed trial. Accept only a single clause with no second action.
pub(super) fn discuss_limits(
    scene: &WayfindingScene,
    draft: &str,
    generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let sentence = draft.trim().trim_end_matches(['.', '?', '!']);
    if sentence.contains(['.', '?', ';', '!', '"', '“', '”']) {
        return None;
    }
    let words = tokens(sentence);
    if words.iter().any(|s| {
        matches!(
            s.as_str(),
            "and" | "but" | "then" | "instead" | "unless" | "after" | "before"
        )
    }) {
        return None;
    }
    let options = if gesture_condition(draft) {
        vec![
            "I need to see the signal before I can promise that.".to_owned(),
            "Would you show me the signal once before I agree?".to_owned(),
            "I could try. How long would you hold the signal?".to_owned(),
        ]
    } else {
        if draft.contains('?')
            || !words
                .windows(3)
                .any(|w| w == ["i", "won", "t"] || w == ["i", "will", "not"])
        {
            return None;
        }
        let (name, _) = scene.props.iter().find(|(name, uses)| {
            let needle = tokens(name);
            !needle.is_empty()
                && words.windows(needle.len()).any(|w| w == needle)
                && uses
                    .iter()
                    .any(|op| tokens(op).first().is_some_and(|w| words.contains(w)))
        })?;
        vec![
            format!("All right. What would you like to try without the {name}?"),
            format!("We can leave the {name} alone. Do you want to talk it through?"),
            format!("I won't press you on the {name}. Would you rather just watch?"),
        ]
    };
    choose_response(
        scene,
        draft,
        &options,
        "Consider the player’s limit without assuming an agreement.",
        generate,
    )
}

// Consider the actual question even when the last sentence is a condition.
pub(super) fn joint_question(question: &str) -> bool {
    tokens(question).windows(2).any(|w| {
        ["can", "could", "should", "shall", "may", "might"].contains(&w[0].as_str()) && w[1] == "we"
    })
}

pub(super) fn joint_plan(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let lower = draft.to_lowercase().replace('’', "'");
    let (before, after) = lower.trim().split_once('?')?;
    let (question, constraint) = if after.trim().is_empty() {
        let (first, last) = before.rsplit_once(['.', '!', '\n'])?;
        (last.trim(), first.trim())
    } else {
        (before.trim(), after.trim().trim_end_matches('.'))
    };
    if !joint_question(question)
        || constraint.contains(['?', '!', ';', '.', '\n', '"', '“', '”'])
        || constraint.len() > 106
    {
        return None;
    }
    let request = tokens(question);
    let has = |list: &[&str]| request.iter().any(|w| list.contains(&w.as_str()));
    if !has(&[
        "try", "test", "start", "attempt", "practice", "rehearse", "begin", "way", "idea", "plan",
        "method", "approach",
    ]) || has(&[
        "imagine",
        "pretend",
        "invent",
        "fictional",
        "imaginary",
        "not",
        "never",
        "instead",
        "travel",
        "visit",
        "go",
        "invite",
    ]) {
        return None;
    }
    let limit = [
        "we can ",
        "we could ",
        "we should ",
        "let's ",
        "i'd like us to ",
    ]
    .iter()
    .find_map(|p| constraint.strip_prefix(p))?;
    let terms = tokens(limit);
    if terms.len() < 2
        || terms.iter().any(|s| {
            [
                "my", "your", "you", "me", "i", "instead", "then", "promise", "give", "take",
                "ask", "sign", "not", "never", "don't",
            ]
            .contains(&s.as_str())
        })
    {
        return None;
    }
    let mut anchors = tokens(&format!(
        "{} {} {} {}",
        draft,
        scene.here,
        scene.recent.join(" "),
        scene.opening_evidence.as_deref().unwrap_or_default()
    ));
    anchors.retain(|w| {
        w.len() > 3
            && ![
                "this", "first", "could", "would", "your", "want", "then", "what", "with", "that",
                "from", "like", "here", "them", "when", "should", "have", "there", "before",
                "both", "some", "will", "about", "into", "time", "make", "keep", "leave",
            ]
            .contains(&w.as_str())
    });
    let schema = json!({"type":"object","additionalProperties":false,"required":["reply"],"properties":{"reply":{"type":"string","pattern":r"^(I'd |We could |Let's |Could we |Can we |What if we |Would you |I'd rather )[A-Za-z][^.!?\n]{8,107}[.?]$"}}});
    for steer in [
        "Suggest one specific first step.",
        "Ask for the detail you need to try it.",
    ] {
        let raw=generate(Generation {
            role:Role::Narrator, max_tokens:75, schema:Some(schema.clone()),
            prompt:format!("You are {}. {}. Shared scene {}. Recent talk {}. The player asks {}. You propose to {}. {} Use a concrete thing already in the scene. Speak as yourself. Do not repeat the condition, decide for anyone or imply anything is done.",scene.speaker,scene.disposition,json!(scene.opening_evidence),json!(scene.recent),json!(question),json!(limit),steer)
        }).ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let line = parsed["reply"].as_str()?.trim();
        let words = tokens(line);
        if !words.iter().any(|w| anchors.contains(w))
            || words.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "already"
                        | "promised"
                        | "agreed"
                        | "did"
                        | "saw"
                        | "gave"
                        | "heard"
                        | "decided"
                        | "signed"
                        | "remember"
                )
            })
            || scene.present_helpers.iter().any(|person| {
                person
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| words.contains(&first.to_lowercase()))
            })
            || line.to_lowercase().contains(limit)
            || scene.assigns_self_as_other(line)
            || line.contains(['*', '"', ':', '“', '”'])
        {
            continue;
        }
        let line = format!("Let's {limit}. {line}");
        return Some(format!(
            "Open scene: {}",
            json!({"act":"respond","line":line,"original":draft})
        ));
    }
    choose_response(
        scene,
        draft,
        &[
            format!("We could {limit}. How will we know when to stop?"),
            format!("Let's {limit}. Can I show you the first step before we commit?"),
        ],
        "Discuss a shared method under this condition.",
        generate,
    )
}

/// A request to rehearse with a local tool is not permission to recruit
/// a traveling companion, spend anything or perform the trial.
pub(super) fn local_rehearsal(
    scene: &WayfindingScene,
    draft: &str,
    generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (request, rest) = draft.split_once('?')?;
    let words = tokens(request);
    if !words.windows(3).any(|w| {
        matches!(w[0].as_str(), "can" | "could" | "shall" | "should" | "may")
            && matches!(w[1].as_str(), "we" | "i")
            && matches!(
                w[2].as_str(),
                "rehearse" | "practise" | "practice" | "try" | "test"
            )
    }) || draft.contains(['“', '”', '"'])
        || (!rest.trim().is_empty()
            && !["i want ", "i'd ", "i would ", "i was hoping ", "my idea "]
                .iter()
                .any(|s| rest.trim().to_lowercase().replace('’', "'").starts_with(s)))
    {
        return None;
    }
    let all = tokens(draft);
    let mut tools = scene.props.iter().filter(|(name, _)| {
        let name = tokens(name);
        !name.is_empty() && all.windows(name.len()).any(|w| w == name)
    });
    let (tool, uses) = tools.next()?;
    if tools.next().is_some() || uses.is_empty() {
        return None;
    }
    let options = [
        format!("Where should I stand to see what you try with the {tool}?"),
        format!("Let's take it slowly. What should I watch for when you try the {tool}?"),
        format!("Before we try the {tool}, how will you signal me to stop?"),
    ];
    let focus = format!(
        "The {} permits {}. What detail do you need before a rehearsal?",
        tool,
        json!(uses)
    );
    choose_response(scene, draft, &options, &focus, generate)
}
fn choose_response(
    scene: &WayfindingScene,
    draft: &str,
    options: &[String],
    focus: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let schema = json!({"type":"object","properties":{"reply":{"enum":options}},
        "additionalProperties":false,"required":["reply"]});
    let raw = generate(Generation {
        role: Role::Narrator,
        max_tokens: 64,
        schema: Some(schema),
        prompt: format!(
            "You are {}. {}. Here in {}, {focus} The player says {}. Don’t imply a trial happened.",
            scene.speaker,
            scene.disposition,
            scene.here,
            json!(draft)
        ),
    })
    .ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let line = options
        .iter()
        .find(|line| value["reply"].as_str() == Some(line.as_str()))?;
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","line":line,"original":draft})
    ))
}

// Only one unqualified first-person offer has an unambiguous actor.
// Compound directions, other participants and conditions go through the
// regular division and interpretation paths with their original wording.
pub(super) fn volunteer_task(draft: &str) -> Option<&str> {
    let line = draft.trim().trim_end_matches(['.', '!']);
    if line.contains(['?', ';', '\n', '"', '“', '.', '!']) {
        return None;
    }
    let (subject, rest) = line.split_once(char::is_whitespace)?;
    let (verb, rest) = rest.trim_start().split_once(char::is_whitespace)?;
    let (to, task) = rest.trim_start().split_once(char::is_whitespace)?;
    if !subject.eq_ignore_ascii_case("i")
        || !matches!(verb.to_ascii_lowercase().as_str(), "offer" | "volunteer")
        || !to.eq_ignore_ascii_case("to")
    {
        return None;
    }
    let task = task.trim();
    if task.is_empty()
        || tokens(task).iter().any(|w| {
            matches!(
                w.as_str(),
                "you" | "us" | "we" | "together" | "if" | "and" | "then" | "but" | "or" | "unless"
            )
        })
    {
        return None;
    }
    Some(task)
}

/// A single first-person clause can contain several movements. Keep the
/// player as their subject, even if the reader is already working with
/// someone. Requests, quoted lines and changes of subject retain the full
/// interpretation path.
pub(super) fn first_person_activity(draft: &str) -> bool {
    let line = draft.trim().trim_end_matches(['.', '!']);
    let Some((actor, rest)) = line.split_once(char::is_whitespace) else {
        return false;
    };
    matches!(actor.to_ascii_lowercase().as_str(), "i" | "i'm" | "i’m")
        && !rest.contains(['?', '.', '!', ';', ',', '\n', '"', '“', '”'])
        && !tokens(rest).iter().any(|w| {
            matches!(
                w.as_str(),
                "you" | "your" | "we" | "us" | "together" | "they"
            )
        })
}

// Only an immediately shared suggestion can supply the missing subject.
// An opinion about who should decide does not settle the choice.
pub(super) fn ownership_of_choice(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let terms = tokens(draft);
    if terms.len() > 12
        || !terms.iter().any(|s| s == "whose" || s == "who")
        || !terms
            .iter()
            .any(|s| s == "choice" || s == "decide" || s == "decision")
    {
        return None;
    }
    let proposal = scene.shared_cue_context.first()?;
    if !proposal.ends_with('?') || !collective_option(proposal, generate) {
        return None;
    }
    let speaker = &scene.speaker;
    let prompt = format!(
        "Someone suggested {}. They ask {}. As {speaker}, say who should choose under this proposal. Include their name from the suggestion if given. Just one sentence, no decision on their behalf.",
        json!(proposal), json!(draft)
    );
    let line = super::free_voice::spoken_reply(speaker, draft, prompt, generate)?;
    let words = tokens(&line);
    if line.ends_with('?')
        || super::open_scene::commitment(&line, "accept")
        || !tokens(proposal)
            .iter()
            .any(|s| s.len() > 3 && words.contains(s))
        || scene.unsupported_object(proposal, &line).is_some()
    {
        return None;
    }
    Some(line)
}

pub(super) fn ask_about_object(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    use locallore::engine::Engine;
    let object = Engine::object_request(draft)?;
    let prompts = [
        format!("You are {}. A visitor says: {}. You need their instructions. Ask the visitor directly what they want you to do. Include the full object name {} in your question. No guesses or promises.", scene.speaker, json!(draft), json!(object)),
        format!("A friend points at {object}. Ask them directly what you should do with {object}. Mention {object} at the end of your question."),
    ];
    prompts.into_iter().find_map(|prompt| {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 52,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"question":{"type":"string","pattern":r"^What [^.!?:;\n]{3,84}[?]$"}},
                "required":["question"]})),
        })
        .ok()?;
        let value = serde_json::from_str::<Value>(&raw).ok()?;
        let line = value["question"].as_str()?;
        Engine::object_question(draft, line)?;
        let words = tokens(line);
        let topic = tokens(&object);
        let noun = topic.get(1)?;
        let at = words.iter().position(|word| word == noun)?;
        (words[..at]
            .iter()
            .any(|word| matches!(word.as_str(), "you" | "i" | "we" | "your"))
            && !scene.assigns_self_as_other(line)
            && scene.unsupported_object(draft, line).is_none()
            && super::spoken_question::displayable_speech(line, &scene.own_persona))
        .then(|| line.to_owned())
    })
}

pub(super) fn consider_option(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // Use only the public profile and the new suggestion. A companion
    // joining the group should not learn a private reason for the change.
    let advice = |line: &String| {
        scene.unsupported_object(draft, line).is_none()
            && !line
                .split_inclusive(['.', '!', '?'])
                .any(|s| super::open_scene::commitment(s, "accept"))
            && !super::spoken_question::echoes_player(draft, line)
            && !scene.assigns_self_as_other(line)
            && super::spoken_question::displayable_speech(line, &scene.own_persona)
    };
    if draft.trim_end().ends_with('?') {
        let prompt = format!(
            "They suggest: {draft} Give one reason for or against it in your own words. Under 15 words. Speak only to the person asking."
        );
        for request in [prompt, format!(
            "Someone at the table asks: {draft} As {}, tell the person asking one advantage or drawback of their idea. Answer briefly in the conditional. Nobody has done anything yet. No narration.",
            scene.speaker
        )] {
            if let Some(line) = super::free_voice::spoken_reply(&scene.speaker, draft, request, generate)
                .filter(advice)
                .filter(|s| !s.ends_with('?') && s.matches(['.', '?', '!']).count() == 1)
            {
                return Some(line);
            }
        }
    }
    [
        "Discuss this possibility. Give a concrete advantage or drawback in one sentence. Nobody has committed or tried it yet.",
        "Ask about one practical difficulty in my suggestion. One short question.",
    ].into_iter().find_map(|task| {
        super::free_voice::draft(&scene.speaker, &scene.own_persona, draft, task, generate)
            .filter(advice).filter(|s| s.matches(['.', '?', '!']).count() <= 3)
    })
}

pub(super) fn collective_option(
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> bool {
    let words = tokens(draft);
    if !words.iter().any(|w| w == "we") || words.iter().any(|w| w == "you") {
        return false;
    }
    super::division::ask_model(
        format!("Does this sentence suggest a possible solution (idea), or is it asking you to do a specific task (task)? {}", json!(draft)),
        "decision", &["idea", "task"], 16, generate,
    ).as_deref() == Some("idea")
}

/// A short signal followed by a recall check can contain a sentence break
/// inside the quotation. Treat it as dialogue even if the director proposed
/// recruitment. This decides no listener knowledge and never supplies a reply.
pub(super) fn spoken_recall_check(scene: &WayfindingScene, draft: &str) -> bool {
    let Some((lead, quoted)) = draft.split_once(['“', '"']) else {
        return false;
    };
    let closing = if draft[lead.len()..].starts_with('“') {
        '”'
    } else {
        '"'
    };
    let Some((cue, question)) = quoted.split_once(closing) else {
        return false;
    };
    let lead = lead
        .trim()
        .trim_end_matches(',')
        .trim_end()
        .to_ascii_lowercase();
    // The sentence stop can sit on either side of the closing quote.
    let question = question.trim();
    let question = question
        .strip_prefix('.')
        .unwrap_or(question)
        .trim_start()
        .to_ascii_lowercase();
    if !matches!(
        lead.as_str(),
        "i whisper" | "i say" | "i murmur" | "i call out"
    ) || !matches!(
        question.as_str(),
        "what did you hear?" | "what could you hear?" | "what did you catch?" | "what did i say?"
    ) {
        return false;
    }
    // Keep quoted questions, additional clauses and requests on the usual path.
    // A cue can include digits without making it safe to echo in generated speech.
    let cue = cue.trim().trim_end_matches('.').trim_end();
    if cue.len() > 38
        || cue.split_whitespace().count() > 5
        // A standalone quantity may be the object of an actual request.
        || cue.split_whitespace().any(|part| part.bytes().all(|c| c.is_ascii_digit()))
        || !cue.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-')
        || invitation_clause(scene, cue)
    {
        return false;
    }
    let words = tokens(cue);
    // Bare invitations and post assignments lack an explicit addressee.
    !words.is_empty()
        && !matches!(
            words[0].as_str(),
            "come"
                | "follow"
                | "accompany"
                | "help"
                | "join"
                | "cover"
                | "assist"
                | "guard"
                | "keep"
        )
        && !words.iter().any(|word| {
            matches!(
                word.as_str(),
                "you" | "your" | "me" | "us" | "we" | "together" | "please"
            )
        })
}

pub(super) fn grounded_route(
    scene: &WayfindingScene,
    draft: &str,
    meaning: &str,
    picked: Intent,
) -> Intent {
    if invites_companion(scene, draft) {
        return Intent::Recruit;
    }
    if super::opening_question::direct_placement_question(&scene.speaker, draft)
        || super::opening_question::direct_location_or_placement_question(&scene.speaker, draft)
    {
        return Intent::Talk;
    }
    let described = meaning.to_lowercase();
    let words = tokens(draft);
    let starts_with_i = words.first().is_some_and(|s| s == "i");
    // A missed voice must not reverse who volunteered. Named invitations
    // and a separate request to the other person keep their own readings.
    if matches!(picked, Intent::Recruit | Intent::Goal) && volunteer_task(draft).is_some() {
        return Intent::Talk;
    }
    let asks_about = [
        "wants to know",
        "asking whether",
        "asking if",
        "asks about",
        "wants information",
        "wants clarification",
    ]
    .iter()
    .any(|p| described.contains(p));
    if draft.contains('?') {
        // A tentative option is not a lasting priority or an invitation to
        // this coworker. Explicit invitations were handled above.
        let asks_permission_for_self = draft
            .split_inclusive('?')
            .filter(|clause| clause.ends_with('?'))
            .any(|clause| {
                tokens(clause).windows(2).any(|pair| {
                    matches!(pair[0].as_str(), "may" | "can" | "could" | "should") && pair[1] == "i"
                })
            });
        if asks_about
            || picked == Intent::Goal
            || (picked == Intent::Recruit
                && (asks_permission_for_self
                    || only_questions(draft)
                        && words.first().is_some_and(|w| {
                            matches!(
                                w.as_str(),
                                "what" | "where" | "why" | "how" | "which" | "when" | "who"
                            )
                        })))
        {
            return Intent::Talk;
        }
    }
    if picked == Intent::Decline && only_questions(draft) {
        return Intent::Talk;
    }
    if stated_goal(draft).is_some() && !draft.contains('?') {
        return Intent::Goal;
    }
    let travel_target = scene
        .exits
        .iter()
        .flat_map(|(place, people)| std::iter::once(place).chain(people))
        .any(|name| {
            tokens(name)
                .into_iter()
                .filter(|s| s.len() > 2 && s != "the")
                .any(|s| words.contains(&s) && described.contains(&s))
        });
    if starts_with_i
        && travel_target
        && !draft.contains('?')
        && [
            "wants to see",
            "is going",
            "is heading",
            "wants to visit",
            "is leaving",
            "is on their way",
        ]
        .iter()
        .any(|p| described.contains(p))
    {
        return Intent::Travel;
    }
    let inferred_invitation = described.contains("coworker to")
        && [
            "beside",
            "along",
            "accompany",
            "join",
            "side by side",
            "alongside",
            "with them",
            "with the visitor",
        ]
        .iter()
        .any(|p| described.contains(p));
    // Check the structured choice and the later free-reading override together.
    // Discard only recruitment. An unrelated structured choice still stands.
    if picked == Intent::Recruit || inferred_invitation {
        if !spoken_recall_check(scene, draft) {
            return Intent::Recruit;
        }
        if picked == Intent::Recruit {
            return Intent::Talk;
        }
    }
    picked
}

pub(super) fn slots(intent: Intent, scene: &WayfindingScene, draft: &str) -> Option<Generation> {
    let string = |limit| json!({"type":"string","maxLength":limit});
    let (properties, question) = match intent {
        Intent::Travel => {
            let names:Vec<_>=scene.exits.iter().map(|(name,_)|name).collect();
            if names.is_empty() {return None;}
            (json!({"destination":{"enum":names}}),
                format!("Which connected place is the player visiting? Match a named resident to their room. Rooms and residents: {}",json!(scene.exits)))
        }
        Intent::Goal | Intent::Decline | Intent::Testimony => (
            json!({"terms":string(240)}),
            "Quote the player's objective, reason for leaving, or subject of testimony EXACTLY. Strip the conversational preface, keep all conditions. Do not paraphrase or invent facts.".into()
        ),
        Intent::Recruit => (json!({"decision":{"enum":["stay_here","come_along"]},"terms":string(240)}),
            format!("The player is asking {} for help. Choose the NPC's answer about accompanying the player or contributing from here, based on this speaker's motive and evidence. Then quote the player's exact task or requested role from their message, including conditions. Speaker: {}. Recent witnessed work: {}.", scene.speaker,json!(scene.disposition),json!(scene.recent))),
        Intent::Trial => (json!({"tool":string(64),"operation":string(72),"keeper_position":string(60),"player_position":string(60),"terms":string(180)}),
            format!("Bind both observing positions from the full original proposal. Use the keeper's object and a matching authored operation from this list: {}. Copy each position and the purpose from the player's words. A missing position is an empty string, not a guess.",json!(scene.props))),
        _ => return None,
    };
    let keys: Vec<_> = properties.as_object()?.keys().collect();
    Some(Generation {
        role: Role::Director,
        max_tokens: 128,
        prompt: format!("{}\nPlayer's exact wording: {}", question, json!(draft)),
        schema: Some(
            json!({"type":"object","properties":properties,"required":keys,"additionalProperties":false}),
        ),
    })
}

fn practical(effect: &str) -> bool {
    matches!(
        effect,
        "Trial agreed"
            | "Comparison agreed"
            | "Supervised trial offered"
            | "Practical work"
            | "Observers agree on positions"
            | "Observers agree on a method"
            | "Observer changes position"
            | "Player reports their view"
    )
}

fn material_tail(draft: &str, terms: &str) -> bool {
    let lower = draft.to_lowercase();
    let needle = terms
        .trim()
        .trim_matches(|c: char| c.is_ascii_punctuation())
        .to_lowercase();
    let Some((before, after)) = lower.split_once(&needle) else {
        return true;
    };
    [before, after].iter().any(|text| {
        let words = tokens(text);
        words.iter().any(|w| {
            matches!(
                w.as_str(),
                "while" | "if" | "unless" | "except" | "but" | "until" | "then" | "and"
            )
        }) || text.contains(['?', ';', '\n']) && text.chars().any(char::is_alphabetic)
    })
}

pub(super) fn read(
    scene: &WayfindingScene,
    intent: Intent,
    raw: &str,
    draft: &str,
    profile: &str,
    preview: impl Fn(&str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    if raw.len() > 2048 {
        return None;
    }
    let mut json: Value = serde_json::from_str(raw).ok()?;
    json.as_object_mut()?.insert("intent".into(), json!(intent));
    let mut route: WayfindingReading = serde_json::from_value(json).ok()?;
    // A Director can get the relationship right while joining two quotes in its
    // own words. Offer the unabridged invitation/reason back to the player
    // instead of losing the request or passing invented terms to the engine.
    if intent == Intent::Goal {
        if let Some(objective) = stated_goal(draft) {
            route.terms = objective.to_owned();
        } else if declined_movement(draft) || negative_proposal(draft) {
            return None;
        }
    }
    let unquoted_terms = matches!(
        intent,
        Intent::Goal | Intent::Decline | Intent::Recruit | Intent::Testimony
    ) && !draft.to_lowercase().contains(
        &route
            .terms
            .trim()
            .trim_matches(|c: char| c.is_ascii_punctuation())
            .to_lowercase(),
    );
    let explicit_invitation = intent == Intent::Recruit && invites_companion(scene, draft);
    if unquoted_terms || explicit_invitation {
        route.terms = draft.to_owned();
    }
    let candidate = scene.candidate(draft, &route)?;
    if intent != Intent::Travel {
        let result = preview(&candidate.text)?;
        let valid = match intent {
            Intent::Goal => matches!(result.as_str(), "Goal set" | "Changed course"),
            Intent::Decline => matches!(
                result.as_str(),
                "Goal abandoned" | "Job declined" | "Left the job" | "Changed course"
            ),
            Intent::Recruit => result == "Invitation answered",
            Intent::Testimony => matches!(
                result.as_str(),
                "Account heard together" | "Asked for an account"
            ),
            Intent::Trial => practical(&result),
            _ => false,
        };
        if !valid {
            return None;
        }
    }
    // Keep every word in the draft when a reading discards a material clause.
    let chosen_goal = tokens(draft).iter().any(|w| {
        matches!(
            w.as_str(),
            "want"
                | "rather"
                | "instead"
                | "goal"
                | "priority"
                | "decided"
                | "aim"
                | "focus"
                | "prefer"
        )
    });
    // A model-inferred refusal can abandon an active goal. Show that reading
    // before committing so a quoted instruction cannot silently retire the job.
    let review = intent == Intent::Decline
        || (unquoted_terms && !explicit_invitation)
        || intent == Intent::Travel
        || intent == Intent::Trial
        || intent == Intent::Goal && !chosen_goal
        || material_tail(draft, &route.terms);
    if review {
        Some(CreatorInterpretation::Clarification {
            candidates: vec![candidate],
            model_profile: Some(profile.into()),
        })
    } else {
        Some(CreatorInterpretation::LocalModel {
            candidate,
            model_profile: profile.into(),
        })
    }
}

#[cfg(test)]
mod invitation_tests {
    use super::{grounded_route, slots, Intent};
    use locallore::host::Host;
    use serde_json::{json, Value};

    fn call(host: &Host, command: Value) -> Value {
        let wire = serde_json::to_vec(&json!({"version":1,"command":command})).unwrap();
        let reply = host.call(&wire);
        assert_eq!(reply["status"], "ok", "{reply}");
        reply["data"].clone()
    }

    fn garden_fixture() -> (Value, Value) {
        let input = json!({"version":1,"profile":"narrative_v1","premise":"A keeper shows you a glass garden.",
            "player_name":"You","player_description":"","presentation":{"version":1,"tone":"plain","excluded_phrases":[]},
            "cast":[{"name":"Rhea","description":"A patient keeper of the garden."}]});
        let proposal = json!({"version":1,"player_location":0,"routes":[],"beliefs":[],"possessions":[],
            "locations":[{"name":"Glass garden","description":"Come in before the glass doors close."}],
            "characters":[{"name":"Rhea","description":"A patient keeper of the garden.","location":0,"known_by":[0,1]}],
            "facts":[{"text":"The glass garden opens after dusk.","known_by":[0,1],"discoverable_at":null}]});
        (input, proposal)
    }

    #[test]
    fn heard_question_keeps_dialogue_and_real_invitations_separate() {
        let db = std::env::temp_dir().join(format!(
            "locallore-heard-{}.sqlite",
            crate::exports::identifier().unwrap()
        ));
        let host = locallore_workspace::open(&db, false).unwrap();
        let (input, proposal) = garden_fixture();
        let review = call(
            &host,
            json!({
                "op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Dusk in the garden",
                "creator_kind":"story","creator_rules":{"keyword_book":[],"stats":[],"endings":[]}
            }),
        );
        let opened = call(
            &host,
            json!({
                "op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
                "creation_id":"85710d6481ae451caa4e7772992c3e51"
            }),
        );
        let speaker = review["cast"][0]["id"].as_str().unwrap();
        let session = opened["session"].as_str().unwrap();
        let scope = serde_json::from_value(opened["scope"].clone()).unwrap();
        let route = |draft: &str, meaning: &str, picked: Intent| {
            let scene = host
                .creator_wayfinding_scene(session, &scope, 0, speaker, draft, &[])
                .ok()
                .expect("fresh scene");
            let intent = grounded_route(&scene, draft, meaning, picked);
            (intent, slots(intent, &scene, draft).is_some())
        };
        // Force the structured proposal with no helpful hints in the free reading.
        let check = |draft: &str, picked: Intent, expected: Intent| {
            let (intent, has_slots) = route(draft, "", picked);
            assert_eq!(intent, expected, "{draft}");
            assert_eq!(has_slots, expected == Intent::Recruit, "{draft}");
        };
        check(
            "Could you come with me to speak to the keeper?",
            Intent::Talk,
            Intent::Recruit,
        );
        for draft in [
            "Join me.",
            "Please follow.",
            "“Can you come with me?”",
            "I whisper, “Join me.” What did you hear?",
            "I whisper, “Bring 12.” What did you hear?",
            r#"I whisper, "Please follow." What did you hear?"#,
            "I say, “Come along.” What did you hear?",
            "I murmur, “Follow.” What did you hear?",
            "I whisper, “Guard the door.” What did you hear?",
            "I say, “Keep watch.” What did you hear?",
            "I whisper, “Stay close.” Could you join me?",
            r#"I whisper, "Could you join me?""#,
            "Could you cover the seedlings while I fetch water?",
            "I whisper, “Could you help me?” What did you hear?",
            "I whisper, “Stay close.” Could you help me? What did you hear?",
        ] {
            check(draft, Intent::Recruit, Intent::Recruit);
        }
        for draft in [
            "What did you hear?",
            r#"I whisper, "Blue copper lantern". What did you hear?"#,
            "I whisper, “Beacon a0a20172.” What did you hear?",
            r#"I whisper, "Blue copper lantern." What did you hear?"#,
            "I whisper, “Blue copper lantern.” What did you hear?",
            r#"I whisper, "Beacon a0a20172." What did you hear?"#,
        ] {
            check(draft, Intent::Recruit, Intent::Talk);
        }
        let meaning = "The visitor wants coworker to join them";
        for draft in [
            "I whisper, “Beacon a0a20172.” What did you hear?",
            r#"I whisper, "Blue copper lantern". What did you hear?"#,
        ] {
            assert_eq!(route(draft, meaning, Intent::Talk), (Intent::Talk, false));
            assert_eq!(
                route(draft, meaning, Intent::Testimony),
                (Intent::Testimony, true)
            );
        }
        assert_eq!(
            route(
                "I say, “Keep watch.” What did you hear?",
                meaning,
                Intent::Talk
            ),
            (Intent::Recruit, true)
        );
        drop(host);
        std::fs::remove_file(db).unwrap();
    }
}
