//! Improv is speech. An invitation to take a line doesn't establish that
//! anyone performed a task, heard a private aside or accepted another role.
use super::*;

#[path = "creator_duet.rs"]
pub(in super::super) mod duet;

const OFFER: &str = "How about this line? “";

// Attribute a line to the participant who actually said it here. Never
// infer global authorship from a later repetition or from an opening fact.
pub(in super::super) fn credit(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = opening_question::question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    if let Some(answer) = recall_beat(scene, draft, &question, &mut generate) {
        return Some(answer);
    }
    if let Some(answer) = recall_cast(scene, draft, &question, &mut generate) {
        return Some(answer);
    }
    let topic = [
        "whose idea was it to ",
        "whose idea was ",
        "who came up with ",
        "who suggested ",
        "who proposed ",
        "who first mentioned ",
        "who thought of ",
    ]
    .into_iter()
    .find_map(|q| question.strip_prefix(q))?;
    let terms = |s: &str| {
        s.split(|c: char| !c.is_alphabetic())
            .filter(|w| {
                w.chars().count() > 2
                    && !matches!(
                        *w,
                        "the"
                            | "and"
                            | "for"
                            | "our"
                            | "with"
                            | "about"
                            | "was"
                            | "that"
                            | "this"
                            | "from"
                            | "idea"
                            | "into"
                            | "who"
                    )
            })
            .map(|w| {
                let stem = w.strip_suffix("ing").filter(|s| s.len() >= 4).unwrap_or(w);
                let mut chars = stem.chars().rev();
                if stem != w && chars.next() == chars.next() {
                    &stem[..stem.char_indices().last().unwrap().0]
                } else {
                    stem
                }
            })
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let anchors = terms(topic);
    if anchors.len() < 2 || topic.contains([',', ';']) {
        return None;
    }
    // The host supplies at most five shared prompt/performance pairs,
    // newest first. A player's setup precedes the character's invention.
    let (player, quote) = scene.shared_improv.iter().rev().find_map(|(input, line)| {
        let suggestion = line.strip_prefix(OFFER)?.strip_suffix('”')?;
        [(true, input.as_str()), (false, suggestion)]
            .into_iter()
            .find(|(_, s)| anchors.is_subset(&terms(&s.to_lowercase())))
    })?;
    if quote.len() > 260 || quote.contains(['“', '”', '"']) {
        return None;
    }
    let evidence = if player {
        "You brought it up when you said"
    } else {
        "I suggested"
    };
    let quote = quote.split_whitespace().collect::<Vec<_>>().join(" ");
    // A weak follow-up must never send a resolved credit question back
    // to generic opening recall. Retry with the storyteller in focus.
    for task in [
        "This is a line from a story you are making up together. Ask the other storyteller how they want the story to continue. No need to say who wrote it.",
        "Ask your partner whether they want to keep that part of the story. Keep the decision open.",
    ] {
        let Some(ask) = super::super::free_voice::follow(
            &scene.speaker, &scene.disposition, &quote, task, &mut generate,
        ) else { continue; };
        if scene.unsupported_object(&quote, &ask).is_none() && !ask.to_lowercase().contains("idea was") {
            return wire(draft, &format!("{evidence}, “{quote}” {ask}"));
        }
    }
    None
}

// Direction can refer to the character that spoke a line, even when
// that line only addresses the other character. Use the shared prompt,
// never the whole transcript, to resolve the imaginary speaker.
fn voiced_part(setup: &str) -> Option<&str> {
    let q = quoted_line(setup).unwrap_or(setup);
    let mut words = q.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("what")
        || !matches!(
            words.next()?.to_ascii_lowercase().as_str(),
            "should" | "would" | "could" | "does" | "can"
        )
    {
        return None;
    }
    let mut subject = words.next()?;
    if matches!(
        subject.to_ascii_lowercase().as_str(),
        "the" | "our" | "a" | "an" | "my" | "your"
    ) {
        subject = words.next()?;
    }
    for next in words.take(4) {
        if matches!(
            next,
            "say" | "tell" | "ask" | "sing" | "whisper" | "shout" | "call"
        ) {
            return Some(subject);
        }
        subject = next;
    }
    None
}

// Two short explicit casting directions are stronger guidance than a
// sampling hint. Bind their subjects in the output grammar and let the
// narrator fill the verbs and imagery. Anything more complex still gets
// the complete setup and direction through the free-form path.
fn recast_parts(setup: &str, previous: &str, draft: &str) -> Option<[String; 2]> {
    if draft.contains(['?', '"', '“', '”']) {
        return None;
    }
    let mut clauses = draft
        .split(['.', ',', ';', '!', '\n'])
        .flat_map(|s| s.split(" and "))
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let first = clauses.next()?;
    let second = clauses.next()?;
    if clauses.next().is_some() {
        return None;
    }
    let shared = named_parties::tokens(&format!("{setup} {previous}"));
    let part = |s: &str| {
        let text = s.to_lowercase();
        let words = text.split_whitespace().collect::<Vec<_>>();
        let (command, rest) = match words.as_slice() {
            [verb @ ("make" | "let" | "keep"), rest @ ..] => (Some(*verb), rest),
            rest => (None, rest),
        };
        let rest = match rest {
            ["the" | "a" | "an" | "our", rest @ ..] => rest,
            rest => rest,
        };
        let [subject, tail @ ..] = rest else {
            return None;
        };
        let subject = if *subject == "it" {
            voiced_part(setup)?.to_lowercase()
        } else {
            (*subject).to_owned()
        };
        if !shared.contains(&subject) {
            return None;
        }
        let tail = tail.strip_suffix(&["instead"]).unwrap_or(tail);
        let tail = match tail {
            ["should" | "must" | "can", "be", tail @ ..]
            | ["is" | "be" | "feels" | "seems" | "looks", tail @ ..] => tail,
            _ if matches!(command, Some("make" | "keep")) => tail,
            _ => return None,
        };
        let quality = match tail {
            ["the", word, "one"] | [word] => *word,
            _ => return None,
        };
        // These strings also become grammar literals. Never interpolate
        // punctuation or unbounded text supplied by the player.
        if ![subject.as_str(), quality]
            .iter()
            .all(|w| (2..=22).contains(&w.len()) && w.chars().all(char::is_alphabetic))
        {
            return None;
        }
        Some((subject, quality.to_owned()))
    };
    let [(a, x), (b, y)] = [part(first)?, part(second)?];
    if a == b || x == y {
        return None;
    }
    Some([format!("The {x} {a}"), format!("The {y} {b}")])
}

// A role assignment survives an intervening line of prose. Walk only
// performances the speaker and this audience actually shared, stopping
// where the player started a different piece.
fn assigned_parts(
    history: &[(String, String)],
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<[String; 2]> {
    let (setup, line) = history.first()?;
    if let Some(parts) = recast_parts(setup, line, draft) {
        return Some(parts);
    }
    let reversed = cast_from_history(history, true)?;
    if swap_request(draft) {
        return Some(reversed);
    }
    if !casting_question(draft) {
        return None;
    }
    // Only let the director choose between the two witnessed fictional
    // parts. A real delegation or a question about the cast can't do work.
    let roles = cast_from_history(history, false)?;
    let raw = generate(Generation {
        role: Role::Director,
        prompt: format!("In our made-up scene the two parts are {}. The player says {}. Do they want to try the characters in each other's parts? Choose swap if they suggest reversing these fictional roles. Choose other if they ask who played which role, change the subject, refuse a switch or assign real jobs.", json!(roles),json!(draft)),
        schema: Some(json!({"type":"object","properties":{"intent":{"enum":["swap","other"]}},"required":["intent"],"additionalProperties":false})),
        max_tokens: 18,
    }).ok()?;
    let intent: Value = serde_json::from_str(&raw).ok()?;
    (intent["intent"] == "swap").then_some(reversed)
}

fn casting_question(draft: &str) -> bool {
    let words = named_parties::tokens(draft);
    let has = |terms: &[&str]| words.iter().any(|s| terms.contains(&s.as_str()));
    has(&[
        "role",
        "roles",
        "part",
        "parts",
        "characters",
        "cast",
        "places",
    ]) && has(&[
        "other", "opposite", "switch", "trade", "reverse", "swap", "exchange", "each",
    ]) && !has(&[
        "not", "never", "don", "did", "who", "job", "jobs", "shift", "duty",
    ])
}

fn cast_from_history(history: &[(String, String)], reverse: bool) -> Option<[String; 2]> {
    for (direction, spoken) in history {
        if let Some(parts) = read_cast(direction, spoken, reverse) {
            return Some(parts);
        }
        if !continues_piece(direction) {
            break;
        }
    }
    None
}

fn continues_piece(direction: &str) -> bool {
    let words = named_parties::tokens(direction);
    !words
        .iter()
        .any(|w| matches!(w.as_str(), "start" | "begin" | "restart"))
        && !words.windows(2).any(|p| {
            matches!(p[0].as_str(), "new" | "different" | "another")
                && matches!(
                    p[1].as_str(),
                    "piece" | "scene" | "story" | "song" | "poem" | "tale"
                )
        })
        && !direction.contains(['“', '"'])
        && (creative_cue(direction, true) || direction.to_lowercase().starts_with("continue"))
}

fn swap_request(draft: &str) -> bool {
    let words = named_parties::tokens(draft);
    let cue = words.iter().map(String::as_str).collect::<Vec<_>>();
    let cue = match cue.as_slice() {
        ["can" | "could" | "would", "we" | "you", rest @ ..] | ["let", "s", rest @ ..] => rest,
        rest => rest,
    };
    let cue = cue.strip_prefix(&["please"]).unwrap_or(cue);
    let cue = cue.strip_suffix(&["please"]).unwrap_or(cue);
    matches!(
        cue,
        [
            "switch" | "swap" | "reverse" | "trade" | "exchange",
            "their" | "the",
            "roles" | "parts"
        ] | [
            "have" | "let",
            "them",
            "swap" | "switch" | "trade" | "exchange",
            "roles" | "parts"
        ]
    )
}

fn read_cast(setup: &str, previous: &str, reverse: bool) -> Option<[String; 2]> {
    let casting = named_parties::tokens(setup);
    let (first, second) = previous
        .strip_prefix(OFFER)?
        .strip_suffix('”')?
        .split_once(". ")?;
    let part = |line: &str| {
        let mut words = line.strip_prefix("The ")?.split_whitespace();
        let quality = words.next()?;
        let actor = words.next()?;
        if ![quality, actor]
            .iter()
            .all(|w| (2..=22).contains(&w.len()) && w.chars().all(char::is_alphabetic))
        {
            return None;
        }
        Some((quality.to_string(), actor.to_string()))
    };
    let (x, a) = part(first)?;
    let (y, b) = part(second)?;
    // Ordinary prose also starts with "The". Only lift qualities the
    // player explicitly assigned, or repeat a prior swap.
    if a == b
        || x == y
        || !(casting.contains(&x) && casting.contains(&y)
            || swap_request(setup)
            || casting_question(setup))
    {
        return None;
    }
    let (x, y) = if reverse { (y, x) } else { (x, y) };
    Some([format!("The {x} {a}"), format!("The {y} {b}")])
}

fn creative_cue(draft: &str, ongoing: bool) -> bool {
    let lower = draft.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|s| !s.is_empty())
        .collect();
    let has = |options: &[&str]| words.iter().any(|s| options.contains(s));
    let form = has(&[
        "song", "verse", "lyric", "lyrics", "rhyme", "poem", "lullaby", "tale", "story", "chorus",
        "fable", "joke", "couplet", "limerick", "parable", "ballad",
    ]) || lower.contains("once upon")
        || lower.contains("once there was");
    let prompt = has(&[
        "continue",
        "finish",
        "ending",
        "complete",
        "invent",
        "compose",
        "improvise",
        "sing",
        "write",
        "begin",
        "start",
        "rhyme",
        "pause",
        "add",
        "imagine",
    ]) || [
        "make up",
        "take it from",
        "your turn",
        "next line",
        "what happens",
        "pick up",
        "carry on",
        "goes like",
    ]
    .iter()
    .any(|p| lower.contains(p));
    (form && prompt)
        || (has(&["line", "lines"])
            && (has(&["write", "compose", "improvise", "invent"]) || lower.contains("make up")))
        || (ongoing
            && (has(&["rewrite", "improvise", "compose", "sing"])
                || [
                    "next line",
                    "pick up where",
                    "take it from",
                    "what happens",
                    "another line",
                    "your turn",
                    "change the ending",
                    "carry on",
                    "keep going",
                    "add a line",
                ]
                .iter()
                .any(|p| lower.contains(p))))
}

fn quoted_line(s: &str) -> Option<&str> {
    [('“', '”'), ('‘', '’'), ('"', '"')]
        .into_iter()
        .find_map(|(left, right)| {
            let (_, tail) = s.split_once(left)?;
            let (line, _) = tail.split_once(right)?;
            (line.split_whitespace().count() >= 3).then_some(line.trim())
        })
}

// A line reference without any shared text needs a cue rather than a
// guess. Don't record this clarification as the start of a new piece.
pub(in super::super) fn needs_cue(_scene: &WayfindingScene, draft: &str) -> bool {
    if !draft.trim().ends_with('?') {
        return false;
    }
    let lower = draft.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    matches!(words.last(), Some(&"line" | &"verse" | &"lyric"))
        && words.len() <= 7
        && words.iter().any(|w| {
            matches!(
                *w,
                "your" | "last" | "next" | "first" | "opening" | "previous"
            )
        })
        && words.iter().all(|w| {
            matches!(
                *w,
                "what"
                    | "where"
                    | "s"
                    | "was"
                    | "is"
                    | "that"
                    | "our"
                    | "the"
                    | "your"
                    | "my"
                    | "last"
                    | "next"
                    | "first"
                    | "opening"
                    | "previous"
                    | "line"
                    | "verse"
                    | "lyric"
            )
        })
}

pub(in super::super) fn rethinking(draft: &str) -> bool {
    let request = draft.trim().to_lowercase().replace('’', "'");
    let first = request
        .split(['.', '!', ',', ';', '\n'])
        .next()
        .unwrap_or("")
        .trim();
    matches!(
        first,
        "i changed my mind"
            | "i change my mind"
            | "i've changed my mind"
            | "change of plan"
            | "change of plans"
            | "on second thought"
            | "i've had second thoughts"
            | "i have a different idea"
            | "i have a better idea"
            | "let's rethink this"
    )
}

// Audition a prop from the shared opening or a character from the last
// performance. The director still decides whether this is make-believe.
fn staged_action<'a>(
    scene: &WayfindingScene,
    question: &'a str,
) -> Option<(&'a str, &'a str, Option<&'a str>)> {
    let action = ["what if we ", "how about we ", "what if i ", "could we "]
        .iter()
        .find_map(|p| question.strip_prefix(p))
        .and_then(|idea| {
            idea.strip_prefix("let ")
                .or_else(|| idea.rsplit_once(" let ").map(|(_, a)| a))
        });
    // After hearing an invented line the player can revise it directly,
    // without introducing the same character or performance again.
    let prior = scene.shared_improv.first().map(|(_, line)| line.as_str());
    let introduced = action.is_some();
    let action = action.or_else(|| {
        prior?;
        question
            .strip_prefix("what if ")
            .or_else(|| question.strip_prefix("suppose "))
    })?;
    let mut words = action.split_whitespace();
    let head = words.next()?;
    let subject = match head {
        "the" | "our" | "a" | "an" => words.next()?,
        _ => head,
    };
    let verb = words.next()?;
    if !(3..=30).contains(&subject.len())
        || !subject.chars().all(char::is_alphabetic)
        || matches!(
            subject,
            "you" | "she" | "him" | "her" | "they" | "them" | "someone" | "everyone"
        )
    {
        return None;
    }
    let mentioned = |s: &str| named_parties::tokens(s).iter().any(|w| w == subject);
    let known = prior.is_some_and(mentioned)
        || (introduced && scene.opening_evidence.as_deref().is_some_and(mentioned));
    let present = std::iter::once(&scene.speaker)
        .chain(scene.present_helpers.iter())
        .any(|who| mentioned(who));
    // A direct revision already has a conjugated action. Keep that beat
    // and let the model invent the response to it. After "let", the bare
    // infinitive still needs to be inflected by the performer.
    let fixed =
        (!introduced && (2..=24).contains(&verb.len()) && verb.chars().all(char::is_alphabetic))
            .then_some(verb);
    (known && !present).then_some((subject, action, fixed))
}

fn continue_beat(
    scene: &WayfindingScene,
    draft: &str,
    action: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let words = named_parties::tokens(action);
    if !(3..=22).contains(&words.len())
        || action.len() > 128
        || action.contains(['?', '"', ':', ';', '\n'])
        || words.iter().any(|s| {
            [
                "you", "we", "my", "i", "your", "me", "if", "actually", "already", "must", "should",
            ]
            .contains(&s.as_str())
        })
    {
        return None;
    }
    let evidence = scene.opening_evidence.as_deref()?;
    let known = named_parties::tokens(evidence);
    if !known.contains(&words[0])
        || scene
            .present_helpers
            .iter()
            .chain([&scene.speaker])
            .any(|person| {
                person
                    .split_whitespace()
                    .next()
                    .is_some_and(|n| words.contains(&n.to_lowercase()))
            })
    {
        return None;
    }
    let raw=generate(Generation {
        role:Role::Director, max_tokens:20,
        prompt:format!("Opening {}. Player {}. Is this an imagined performance with a story prop or puppet? Choose fiction for a creative beat, otherwise real for equipment, tests, people and facts.",json!(evidence),json!(draft)),
        schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":["real","fiction"]}},"required":["kind"]}))
    }).ok()?;
    if serde_json::from_str::<Value>(&raw).ok()?["kind"] != "fiction" {
        return None;
    }
    let raw=generate(Generation{
        role:Role::Narrator,max_tokens:65,
        prompt:format!("You are {} improvising the next movement. Player: {}. Complete this sentence with one playful detail, not a repetition: The {action}, ...",scene.speaker,json!(draft)),
        schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":"^(and |as |with |until |leaving |sending |making |like )[a-zA-Z, -]{7,55}[.!]$"}},"required":["reply"]}))
    }).ok()?;
    let tag = spoken_line(&raw, draft, scene)?;
    if scene.assigns_self_as_other(&tag) {
        return None;
    }
    wire(draft, &format!("{OFFER}The {action}, {tag}”"))
}

pub(in super::super) fn perform(
    scene: &WayfindingScene,
    draft: &str,
    line: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    choose_reply(
        scene,
        "Perform the agreed line in character.",
        draft,
        &[line, &format!("Here goes. {line}")],
        &mut generate,
    )
}

/// A performed movement can prompt an out-of-character question. Only the
/// shared observation is evidence. The response is a prediction, never a
/// report of another person's feelings or a new performance.
fn impression(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    // Put both the action and the explanation in the performer's voice.
    // Mixing "you did X" with "I wanted Y" makes small models swap roles.
    let motion = scene
        .last_shared_movement
        .as_deref()?
        .strip_prefix("you ")?;
    let movement = motion
        .split_whitespace()
        .map(|word| match word {
            "your" => "my",
            "yourself" => "myself",
            "you" => "me",
            _ => word,
        })
        .collect::<Vec<_>>()
        .join(" ");
    for prompt in [
        format!("I {movement}. {draft} Answer the question directly in one sentence. Give your own impression, with one physical reason, no story."),
        format!("In our rehearsal I {movement}. {draft} Give me your personal opinion in a sentence. Mention one visual detail that makes you think so."),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, prompt, max_tokens: 82,
            schema: Some(json!({
                "type":"object", "properties":{"text":{"type":"string","pattern":"^[A-Z][a-zA-Z ,’'—-]{9,150}[.!]$"}},
                "required":["text"],"additionalProperties":false
            })),
        }).ok()?;
        let data: Value = serde_json::from_str(&raw).ok()?;
        let line = data["text"].as_str()?.trim();
        let lower = line.to_lowercase().replace('’', "'");
        if line.chars().any(char::is_control)
            || spoken_question::echoes_player(draft, line)
            || ["i'll ", "we'll ", "i will ", "we will ", "they told", "they said",
                "they saw", "they felt", "they laughed", "they cried", "i heard ",
                "my gesture", "my hands", "my fingers", "i wanted ", "i tried ", "i promise"]
                .iter().any(|s|lower.contains(s))
        {
            continue;
        }
        return wire(draft, line);
    }
    None
}

/// Check the question separately from the explanation. With a shared
/// performance, a judgement about its effect is ordinary conversation.
/// It must not become the next line in the shared fiction history.
fn asks_for_feedback(scene: &WayfindingScene, draft: &str) -> bool {
    let Some(body) = draft.trim().strip_suffix('?') else {
        return false;
    };
    if scene.last_shared_movement.is_none()
        || body.contains('?')
        || quoted_line(draft).is_some()
        || chooses_time_passage(draft)
        || wayfinding::joint_question(body)
        || creative_cue(draft, !scene.shared_improv.is_empty())
        || opening_question::after_topic_change(draft).is_some()
    {
        return false;
    }
    let last = draft
        .trim()
        .rsplit(['.', '!', ';', '\n'])
        .next()
        .unwrap_or(draft)
        .trim();
    let Some(question) = opening_question::question_for_speaker(&scene.speaker, last) else {
        return false;
    };
    let lower = question.to_lowercase();
    let q = lower.as_str();
    // Keep requests for a job, memory, role or change on their own paths.
    if [
        "would you ",
        "could you ",
        "could we ",
        "would we ",
        "might you ",
        "would i ",
        "could i ",
    ]
    .iter()
    .any(|p| q.starts_with(p))
        || staged_action(scene, q).is_some()
        || q.split_whitespace().any(|w| {
            matches!(
                w,
                "invite"
                    | "sign"
                    | "ask"
                    | "lend"
                    | "promise"
                    | "offer"
                    | "tell"
                    | "perform"
                    | "say"
                    | "sing"
                    | "write"
                    | "speak"
                    | "remember"
            )
        })
    {
        return false;
    }
    let reflective = [
        "do you think ",
        "how do you think ",
        "what do you think ",
        "how might ",
        "how would ",
        "how does ",
        "would ",
        "might ",
        "could ",
        "does it ",
        "does that ",
        "is that ",
        "is it ",
        "is this ",
        "will that ",
    ]
    .iter()
    .any(|p| q.starts_with(p))
        || q.ends_with("don't you think")
        || q.ends_with("don’t you think");
    reflective
        && (last.len() < draft.trim().len()
            || q.contains(" or ")
            || q.split_whitespace().any(|w| {
                matches!(
                    w,
                    "that" | "this" | "it" | "feel" | "look" | "come" | "sound" | "seem" | "too"
                )
            }))
}

// Only the player's own words on the common thread are available here.
// A private change of audience breaks that thread on the host.
fn explained_cue(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = named_parties::tokens(draft.trim().strip_suffix('?')?);
    if !question
        .iter()
        .any(|w| matches!(w.as_str(), "mean" | "meant" | "means" | "meaning" | "stand"))
        || draft.contains(['.', ';', '!'])
    {
        return None;
    }
    for shared in &scene.shared_cue_context {
        let Some((setup, _)) = shared.split_once(['.', '!', ';', '\n']) else {
            continue;
        };
        let parts = named_parties::tokens(setup);
        let Some(at) = parts
            .iter()
            .position(|w| matches!(w.as_str(), "mean" | "means"))
        else {
            continue;
        };
        let (name, definition) = parts.split_at(at);
        if name.is_empty() || name.len() > 6 || !name.iter().all(|w| question.contains(w)) {
            continue;
        }
        if parts
            .iter()
            .any(|w| matches!(w.as_str(), "not" | "never" | "doesn" | "don" | "if"))
        {
            return None;
        }
        let raw=generate(Generation{
            role:Role::Narrator,max_tokens:72,
            prompt:format!("You heard your friend say {}. Later they ask {}. Answer using their explanation, in one plain sentence. No questions or extra instructions.",json!(setup),json!(draft)),
            schema:Some(json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let line = spoken_line_in_context(&raw, draft, scene, setup)?;
        let answer = named_parties::tokens(&line);
        if !line.ends_with('?')
            && name.iter().all(|word| answer.contains(word))
            && definition
                .iter()
                .skip(1)
                .filter(|word| {
                    word.len() > 3 && !matches!(word.as_str(), "some" | "need" | "needs" | "that")
                })
                .all(|word| answer.contains(word))
            && !answer.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "promised" | "agreed" | "will" | "already" | "never" | "not"
                )
            })
            && !scene.assigns_self_as_other(&line)
            && scene.unsupported_object(setup, &line).is_none()
        {
            return wire(draft, &line);
        }
        return None;
    }
    None
}

// Resolve a hypothetical against its setup before consulting an older
// preference. Only the speaker's idea is proposed, never the action.
pub(in super::super) fn response_to_plan(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    if let Some(answer) = explained_cue(scene, draft, &mut generate) {
        return Some(answer);
    }
    // Wrapping the question in the composer must not turn the punctuation
    // before it into part of the subject. Keep the original bytes for wire().
    let (before, tail) = draft
        .trim()
        .strip_suffix('?')?
        .rsplit_once(['.', '!', ';', '\n'])?;
    let setup = before
        .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '!' | ';'))
        .trim_start();
    let question = tail.trim();
    if setup.is_empty() || setup.contains(['?', '"', '“']) {
        return None;
    }
    let ask = named_parties::tokens(question);
    if !ask
        .first()
        .is_some_and(|s| matches!(s.as_str(), "what" | "how" | "where" | "which"))
        || !ask
            .windows(2)
            .any(|w| matches!(w[0].as_str(), "would" | "could" | "might") && w[1] == "you")
    {
        return None;
    }
    let request = format!("{setup}. {question}?");
    let decision=generate(Generation {
        role:Role::Director,max_tokens:20,
        prompt:format!("Read the whole message {}. Choose response when the visitor gives a situation or explains a plan and asks what YOU might do in that situation. Choose other for memory, a separate question, an action taken now, instructions to perform work or a decision between options.",json!(request)),
        schema:Some(json!({"type":"object","properties":{"intent":{"enum":["response","other"]}},"additionalProperties":false,"required":["intent"]})),
    }).ok()?;
    if serde_json::from_str::<Value>(&decision).ok()?["intent"] != "response" {
        return None;
    }
    // The topic of a question can be different from the visitor's offer.
    // Ask for a suggestion about that topic from the other side of the plan.
    let roles = locallore::engine::Engine::divided_offer(draft);
    if let Some((visitor, speaker)) = roles {
        let job = speaker.split_once(' ')?.1;
        let offered = visitor.split_whitespace().nth(
            if visitor.starts_with("I ") || visitor.starts_with("i ") {
                2
            } else {
                1
            },
        )?;
        let context = named_parties::tokens(job);
        let anchors = ask
            .iter()
            .chain(&context)
            .filter(|w| {
                w.len() > 3
                    && !matches!(
                        w.as_str(),
                        "what"
                            | "would"
                            | "could"
                            | "might"
                            | "which"
                            | "where"
                            | "that"
                            | "then"
                            | "with"
                            | "your"
                            | "from"
                            | "about"
                    )
            })
            .collect::<Vec<_>>();
        if !anchors.is_empty() {
            let method = ask[0] == "how";
            let perspective = match job.split_once(' ') {
                Some((_, object)) => format!("{question}? Suggest a gesture with {object}. Start with I could. Keep it short."),
                None => format!("{question}? How could you help as you {job}? Give one example."),
            };
            for prompt in [
                if method { perspective } else { format!("You are {}. {} Your part is to {}. A friend has offered to help with a separate job. They ask: {}? Give just your answer. Suggest a specific way you would handle their question, in one sentence.",scene.speaker,scene.own_persona,job,question) },
                format!("Your only job is to {job}. {question}? Give one example in your own words, in a single sentence using I could."),
                format!("Your role is to {job}. Your priority: {}. {question}? Answer directly with one idea of your own. Use a noun from the question. Start with I would.",scene.disposition),
            ] {
                let raw = generate(Generation {
                    role: Role::Narrator, prompt, max_tokens: 80,
                    schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false})),
                }).ok()?;
                let parsed: Value = serde_json::from_str(&raw).ok()?;
                let Some(first) = parsed["reply"].as_str()?.split_inclusive(['.', '!', '?']).next() else {continue;};
                let Some(line) = spoken_line(&json!({"reply":first}).to_string(), draft, scene) else {continue;};
                let answer = named_parties::tokens(&line);
                if method && !answer.iter().any(|w| w == "i") {
                    continue;
                }
                if anchors.iter().any(|w| answer.iter().any(|a| a.trim_end_matches('s') == w.trim_end_matches('s')))
                    && !answer.iter().any(|w| w.eq_ignore_ascii_case(offered))
                    && !scene.assigns_self_as_other(&line) && !spoken_question::echoes_player(draft, &line)
                    && scene.unsupported_object(draft, &line).is_none()
                {
                    return wire(draft, &line);
                }
            }
            return None;
        }
    }
    // When the player defines a relationship, focus the repair on the
    // consequence. An earlier signal is not necessarily the desired action.
    let meaning = setup
        .split_whitespace()
        .position(|w| matches!(w.to_ascii_lowercase().as_str(), "means" | "mean"))
        .map(|at| {
            setup
                .split_whitespace()
                .skip(at + 1)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|s| !s.is_empty());
    let subject = meaning
        .as_deref()
        .or(roles.map(|(_, job)| job))
        .unwrap_or(setup);
    let details = named_parties::tokens(subject);
    let cue = meaning.is_some();
    for prompt in [
        format!("As {}, {} A friend explains: {}. They ask: {}? Give one concrete action you might take in that situation. Refer to the person or object they named. One short sentence in your own voice.",scene.speaker,scene.own_persona,setup,question),
        if !cue {format!("Your friend asks: {request} Suggest your own answer, respecting the restriction. Say only what you could do personally.")} else {format!("A friend gives you a signal. What it means: {subject}. How would you respond? Say one practical thing you could do. Mention whom you're helping. Start with I would.")},
        format!("If {subject}, how can you help? Suggest one thing you would do or say. Use their words. Start with I could. One sentence only."),
        format!("My idea: {setup}. {question}? Reply to me with one physical action you could take in response to my suggestion. Use one of my nouns. No new items. Start with I could."),
    ]{
        let raw=generate(Generation{role:Role::Narrator,prompt,max_tokens:80,schema:Some(json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false}))}).ok()?;
        let payload: Value=serde_json::from_str(&raw).ok()?;
        let reply=payload["reply"].as_str()?.replace("**","");
        let first=reply.split_inclusive(['.', '!', '?']).next()?.trim();
        // Optional examples can assume an unestablished room or another helper.
        let first=first.split_once(", such as ").map_or_else(||first.to_owned(),|(clause,_)|format!("{clause}."));
        let Some(line)=spoken_line(&json!({"reply":first}).to_string(),draft,scene) else {continue};
        let words=named_parties::tokens(&line);
        if words.len()>19 || !words.windows(2).any(|w| w[0]=="i" && matches!(w[1].as_str(),"would"|"could"|"might"|"d")) ||
            !details.iter().any(|d|d.len()>3 && !matches!(d.as_str(),"that"|"this"|"would"|"could"|"mean"|"means"|"need"|"needs"|"want"|"have"|"with"|"some") && words.contains(d)) ||
            scene.assigns_self_as_other(&line) || scene.unsupported_object(draft,&line).is_some() ||
            spoken_question::echoes_player(draft,&line) || line.ends_with('?')
        {continue}
        return wire(draft,&line)
    }
    None
}

// A change of plans can end in a real question even during a
// performance. A reply must not recruit, move or complete a duty.
fn changed_plan(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (setup, question) = draft
        .trim()
        .strip_suffix('?')?
        .rsplit_once(['.', '!', ';', '\n'])?;
    if setup.contains(['?', '"', '“'])
        || question.trim().is_empty()
        || scene.shared_previous_reply.is_none()
        || creative_cue(draft, !scene.shared_improv.is_empty())
        || played_as(draft).is_some()
    {
        return None;
    }
    let kind = generate(Generation {
        role: Role::Director, max_tokens: 20,
        prompt: format!("A visitor says {} then asks {}. Classify: discussion = they are proposing an alternative or reconsidering a plan and asking for advice or information. other = any performed action, real request to do work, new evidence, imaginary dialogue or unrelated topic.", json!(setup),json!(question.trim())),
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"intent":{"enum":["discussion","other"]}},"required":["intent"]})),
    }).ok()?;
    if serde_json::from_str::<Value>(&kind).ok()?["intent"] != "discussion" && !rethinking(setup) {
        return None;
    }
    let kind = generate(Generation {
        role: Role::Director, max_tokens: 20,
        prompt: format!("Question: {}. Choose facts if they want known information. Choose alternative if they want your ideas or feedback on a plan.", json!(question.trim())),
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"intent":{"enum":["alternative","facts"]}},"required":["intent"]})),
    }).ok()?;
    let proposal = serde_json::from_str::<Value>(&kind).ok()?["intent"] == "alternative";
    let known = scene
        .opening_evidence
        .as_deref()
        .filter(|_| scene.opening_belongs_to_speaker)
        .or_else(|| scene.evidence.first().map(String::as_str));
    // Resolve references to another participant or to the last idea
    // against the complete revision, using only the shared exchange.
    let refers_back = question.split(|c: char| !c.is_alphabetic()).any(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "it" | "this"
                | "that"
                | "they"
                | "them"
                | "their"
                | "she"
                | "he"
                | "him"
                | "her"
                | "those"
                | "these"
        )
    });
    // Pull forward the prior shared action only when the revised
    // plan still names something from it. A new topic must stand alone.
    let previous = scene
        .shared_cue_context
        .first()
        .filter(|draft| scene.shared_attempts.iter().any(|(act, _)| act == *draft))
        .and_then(|s| s.split(['.', '!', '?']).next())
        .filter(|s| {
            named_parties::tokens(setup)
                .iter()
                .any(|w| w.len() > 3 && named_parties::tokens(s).contains(w))
        });
    // A suggestion can use the setup heard in that attempt. This is
    // grounding for speech only, never a new object or an accepted task.
    let context = match previous.filter(|_| proposal && refers_back) {
        Some(action) => format!("{action}. {draft}"),
        None => draft.to_owned(),
    };
    for pass in 0..2 {
        let prompt = if proposal && refers_back && pass == 0 {
            if let Some(action) = previous {
                format!("The situation: {action}. Now: {draft} In one short sentence, suggest one physical action they could take.")
            } else {
                format!("Your colleague asks: {}. Offer one concrete suggestion that fits their new plan. Use a detail of the plan. Be brief.",json!(draft))
            }
        } else if !proposal && refers_back && pass == 1 {
            format!("Your colleague asks: {}. Offer one concrete suggestion that fits their new plan. Use a detail of the plan. If the answer needs information you lack, say what is missing. Be brief.", json!(draft))
        } else if proposal && refers_back {
            format!("Someone proposes {}. They ask {}. Answer them with one practical suggestion that fits their idea. Keep other people's decisions open. One sentence.", json!(setup),json!(format!("{}?",question.trim())))
        } else if proposal && pass == 1 {
            format!("We are in the {}. My idea is “{}?” Suggest one way to do it. Start with We could. Use only a short line of dialogue.",scene.here,question.trim())
        } else if proposal {
            format!("My idea is “{}?” Suggest one way to do it. Start with We could. Use only a short line of dialogue.",question.trim())
        } else if pass == 0 {
            format!("You are {} at {}. You know {}. The visitor changes course: {}. Answer the last question directly, in your own voice. If it is a suggestion, give your opinion or a better idea. Facts only from the scene; admit what is unknown. One short spoken sentence.",
                scene.speaker,scene.here,json!(known),json!(draft))
        } else {
            format!("What you know: {}. In one sentence say what you personally know in answer to {}. Use first person.", json!(known),json!(question.trim()))
        };
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 74,
            schema: Some(
                json!({"type":"object","properties":{"reply":{"type":"string","maxLength":185}},
                "required":["reply"],"additionalProperties":false}),
            ),
        })
        .ok()?;
        let Some(line) = spoken_line(&raw, draft, scene) else {
            continue;
        };
        if !scene.assigns_self_as_other(&line)
            && scene.unsupported_object(&context, &line).is_none()
            && !line.ends_with('?')
            && !scene
                .speaker
                .split_whitespace()
                .next()
                .is_some_and(|first| line.split_whitespace().any(|w| w == first))
        {
            return wire(draft, &line);
        }
    }
    None
}

// A question can supply the subject and ask for a performance in
// one breath. Keep both clauses. A literal queue or a line on paper
// is not a song just because the player used the word "line".
pub(in super::super) fn musical_request(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let words = named_parties::tokens(draft);
    if !words
        .iter()
        .any(|w| matches!(w.as_str(), "line" | "song" | "verse" | "chorus" | "lullaby"))
        || words
            .iter()
            .any(|w| matches!(w.as_str(), "if" | "never" | "not" | "won" | "did"))
        || draft.contains(['“', '"'])
        || chooses_time_passage(draft)
    {
        return None;
    }
    let subject = locallore::engine::Engine::proposed_name(draft);
    let intent = if let Some((_, title)) = subject {
        let raw = generate(Generation {
            role: Role::Director, max_tokens: 16,
            prompt: format!("Read this request {}. Do they want you to compose an opening line, lyric or verse for {} now? Use creative for a writing request, other for discussion, a physical line, queue, or another task.",json!(draft),json!(title)),
            schema:Some(json!({"type":"object","additionalProperties":false,
                "properties":{"action":{"enum":["creative","other"]}},"required":["action"]})),
        }).ok()?;
        if serde_json::from_str::<Value>(&raw).ok()?["action"] != "creative" {
            return None;
        }
        None
    } else {
        Some(generate(wayfinding::meaning(draft)).ok()?.to_lowercase())
    };
    if intent.as_deref().is_some_and(|intent| {
        !named_parties::tokens(intent).iter().any(|w| {
            matches!(
                w.as_str(),
                "sing" | "song" | "melody" | "chorus" | "verse" | "poetic" | "poem" | "lullaby"
            )
        })
    }) {
        return None;
    }
    // Only a literal span of the player's own text may be used as
    // their subject. Don't adopt the director's invented name.
    let identify =
        |text: &str, generate: &mut dyn FnMut(Generation) -> Result<String, Fallback>| {
            let raw = generate(Generation {
            role: Role::Director,
            prompt: format!("Request: {}. What is the title of the requested song? Just the title, no verbs or pronouns.", json!(text)),
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"subject":{"type":"string","pattern":r"^[a-zA-Z '’-]{2,44}$"}},
                "required":["subject"]})),
            max_tokens: 39,
        }).ok()?;
            let parsed: Value = serde_json::from_str(&raw).ok()?;
            let title = parsed["subject"].as_str()?.trim();
            let name = named_parties::tokens(title);
            (name.len() <= 5
                && name.iter().any(|w| w.len() > 2)
                && named_parties::tokens(text)
                    .windows(name.len())
                    .any(|span| span == name)
                && !matches!(
                    title.to_lowercase().as_str(),
                    "first line" | "the first line" | "song" | "line"
                ))
            .then(|| title.to_owned())
        };
    let title = subject
        .map(|(_, name)| name.to_owned())
        .or_else(|| identify(draft, generate))
        .or_else(|| {
            // Short follow-ups can come after an interruption. Look back only
            // through consecutive utterances shared with the current audience.
            let earlier = scene
                .shared_cue_context
                .iter()
                .take(3)
                .find(|turn| creative_cue(turn, true))?;
            identify(earlier, generate)
        })?;
    for prompt in [
        format!("Compose a song about {title}. Give the very first line only. Use the title in a short lyrical image."),
        format!("Write one line of poetry beginning with {title}. No introduction. Ten words."),
        format!("Write a single vivid lyric for this request: {}. Sing about {title}. No introduction.",json!(draft)),
    ] {
        let raw = generate(Generation {role:Role::Narrator, prompt, max_tokens:85,
            schema:Some(json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","pattern":r"^[^?!.\n]{10,140}[.!]$"}},
                "required":["reply"]}))}).ok()?;
        let Some(line) = spoken_line(&raw, draft, scene) else { continue; };
        let sung = named_parties::tokens(&line);
        if line.chars().count() < 140 && !line.contains(['“', '”', '"', '*'])
            && !scene.assigns_self_as_other(&line)
            && named_parties::tokens(&title).iter().any(|t| t.len() > 2
                && sung.contains(t))
        {
            return wire(draft, &format!("“{line}”"));
        }
    }
    None
}

pub(in super::super) fn plan_reply(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (offer, choice) = locallore::engine::Engine::proposed_parts(draft)?;
    let reading = generate(Generation {
        role: Role::Director, max_tokens: 20,
        prompt: format!("Read the whole message {}. Is the visitor suggesting an arrangement for several people to consider? Use proposal for a shared idea with optional roles. Use other for a deed happening now, promise, request for someone to act now, report of a past event, travel or new objective.", json!(draft)),
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"intent":{"enum":["proposal","other"]}},"required":["intent"]})),
    }).ok()?;
    if serde_json::from_str::<Value>(&reading).ok()?["intent"] != "proposal" {
        return None;
    }
    // Separate perspective from direct quotation. Giving the visitor's
    // "I'll ..." to the actor verbatim invites a first-person role swap.
    let mut parts = offer.split_whitespace();
    if parts.next()?.eq_ignore_ascii_case("i") {
        parts.next()?;
    }
    let act = parts
        .map(|word| match word.to_ascii_lowercase().as_str() {
            "my" => "their",
            "me" => "them",
            "myself" => "themselves",
            _ => word,
        })
        .collect::<Vec<_>>()
        .join(" ");
    if act.is_empty() {
        return None;
    }
    for prompt in [
        format!("A friend is planning this: {}. Suggest a way to keep the timing right when they {act}. Mention what they use in the movement. Offer one short tip directly to them about that motion.",json!(draft)),
        format!("Your friend wants to {act} in front of an audience. Give them a tip for making the shape clear from far away. One sentence. Address them as you."),
        format!("A performer wants to {act}. What angle would make the movement clear to the audience? Give a short specific tip addressed to the performer. Mention their material."),
        format!("A visitor wants to {act}. Someone else gets a choice: {}. Give the visitor a short practical tip on their part of this scene. Address the visitor as you. One sentence.",json!(choice)),
        format!("How could someone {act}? Give one small practical tip about the movement. Address them directly in one sentence."),
    ] {
        let Some(line) = super::super::free_voice::spoken_reply(&scene.speaker,draft,prompt,generate) else {continue};
        let reply = named_parties::tokens(&line);
        let choice_words = named_parties::tokens(choice);
        let other_act = choice_words.get(2);
        if line.chars().count() <= 173 && !line.contains("their part") && !line.contains("your friend")
            && !reply.iter().any(|word| matches!(word.as_str(), "i" | "my" | "we" | "our"))
            && !other_act.is_some_and(|act| reply.contains(act) && !reply.contains(&choice_words[0]))
            && !scene.assigns_self_as_other(&line)
            && scene.unsupported_object(draft,&line).is_none()
            && !spoken_question::echoes_player(draft,&line)
            && named_parties::tokens(offer).iter().any(|word| word.len() >= 4 && reply.iter().any(|w| w.trim_end_matches('s') == word.trim_end_matches('s')))
        {
            return Some(line);
        }
    }
    None
}

pub(in super::super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    if let Some(line) = plan_reply(scene, draft, &mut generate) {
        return Some((wire(draft, &line)?, "Improvise together"));
    }
    if asks_for_feedback(scene, draft) {
        return impression(scene, draft, &mut generate)
            .map(|wire| (wire, "Discuss the performance"));
    }
    if let Some(line) = changed_plan(scene, draft, &mut generate) {
        return Some((line, "Discuss the change of plan"));
    }
    let label = if needs_cue(scene, draft) {
        "Ask for a cue"
    } else {
        "Improvise together"
    };
    improvise(scene, draft, generate).map(|wire| (wire, label))
}

// Casting a prop is not an observation about a real person. Keep the
// description bounded to the player's own words, including any adjectives.
pub(super) fn played_as(setup: &str) -> Option<&str> {
    let setup = setup.trim();
    let lower = setup.to_ascii_lowercase();
    let (_, role) = lower.strip_prefix("i play ")?.split_once(" as ")?;
    Some(&setup[setup.len() - role.len()..])
}

fn imagined_part(casting: &str) -> Option<&str> {
    played_as(casting)
        .or_else(|| casting.rsplit_once(" is ").map(|(_, role)| role))
        .filter(|role| {
            (1..=6).contains(&role.split_whitespace().count())
                && role
                    .chars()
                    .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '’' | '\''))
        })
}

// Recognize the subject of a previous performance, including a change
// to an existing prop. Only a spoken, shared performance can be a source.
fn casting_record<'a>(turn: &'a str, speech: &str) -> Option<(&'a str, &'a str)> {
    if speech.starts_with(OFFER) {
        let setup = turn.split_once(['.', '!', '\n'])?.0.trim();
        let part = imagined_part(setup)?;
        return Some((setup.strip_suffix(part)?, part));
    }
    let part = speech.strip_prefix("As ")?.split_once(": “")?.0;
    let (prop, _) = turn.rsplit_once(part)?;
    Some((prop, turn.get(prop.len()..prop.len() + part.len())?))
}

fn shared_prop<'a>(scene: &'a WayfindingScene, words: &[String]) -> Option<(String, &'a str)> {
    scene
        .shared_improv
        .iter()
        .filter_map(|(turn, speech)| casting_record(turn, speech))
        .find_map(|(prefix, role)| {
            let subject = named_parties::tokens(prefix)
                .into_iter()
                .rev()
                .find(|s| s.len() > 2 && !matches!(s.as_str(), "the" | "into" | "our" | "for"))?;
            words.contains(&subject).then_some((subject, role))
        })
}

// Keep stage directions in the shared fiction. An offstage change or
// another person's agreement must still go through ordinary validation.
pub(super) fn continue_part(
    scene: &WayfindingScene,
    draft: &str,
    lead: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let terms = named_parties::tokens(draft);
    let (subject, role) = scene.shared_improv.iter().find_map(|(turn, speech)| {
        let (prefix, part) = casting_record(turn, speech)?;
        let name = named_parties::tokens(part).pop()?;
        let subject = shared_prop(scene, &named_parties::tokens(prefix))?;
        (terms.contains(&name) && part == subject.1).then_some(subject)
    })?;
    let result = generate(Generation {
        role: Role::Director,
        prompt: format!("In our imaginary play the {subject} plays {role}. Line: {}. Is the player asking what happens next to this imaginary character? Choose story only for this, other for advice or real work.", json!(draft)),
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"topic":{"enum":["story","other"]}},"required":["topic"]})),
        max_tokens: 16,
    }).ok()?;
    if serde_json::from_str::<Value>(&result).ok()?["topic"] != "story" {
        return None;
    }
    let name = named_parties::tokens(role).pop()?;
    let ask = format!("Improvise the next beat for {role} in our little play. My action: {}. My question: {}? Answer with a specific new action by {role}, in third person, present tense. Name the character. Leave my next move to me. Under 22 words.", json!(lead), question.trim());
    for prompt in [ask, format!("Story about {role}. {}. {}? Describe what the {name} does next in one short third-person sentence. Focus only on the {name}.", lead, question.trim())] {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":158}},"required":["reply"]})),
            max_tokens: 75,
        }).ok()?;
        let Some(line) = spoken_line(&raw, draft, scene) else { continue; };
        let reply = named_parties::tokens(&line);
        if !reply.iter().any(|w| matches!(w.as_str(), "i" | "my" | "me"))
            && (reply.contains(&name) || reply.first().is_some_and(|w| w == "it")) {
            return wire(draft, &line);
        }
    }
    None
}

// The player can step out of character to discuss the physical prop. Use
// the performance only to resolve the reference, never to infer custody.
pub(in super::super) fn discuss_prop(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['?', '.', '!', ';', '\n']) {
        return None;
    }
    let words = named_parties::tokens(question);
    if !words.iter().take(3).any(|w| w == "i") {
        return None;
    }
    let (prop, _) = shared_prop(scene, &words)?;
    // Constrain the small model's noun choices to a spatial complement.
    // A recipient or new imaginary role isn't a storage location.
    let tail = words.get(words.iter().position(|w| w == &prop)? + 1..)?;
    let (relation, objects) = tail.split_first()?;
    if !matches!(
        relation.as_str(),
        "in" | "on" | "inside" | "under" | "behind" | "beside" | "near" | "by" | "above" | "below"
    ) || words
        .iter()
        .any(|w| matches!(w.as_str(), "and" | "or" | "while"))
    {
        return None;
    }
    let mut places = vec![String::from("none")];
    places.extend(
        objects
            .iter()
            .filter(|w| w.len() > 2 && w.as_str() != "the")
            .cloned(),
    );
    if !(2..=14).contains(&places.len()) {
        return None;
    }
    let decision = generate(Generation {
        role: Role::Director,
        prompt: format!("The player asks {}. Which physical place do they propose for the {prop}? Extract the place noun. Pick none for a transaction, performance or no proposed place.", json!(draft)),
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"place":{"enum":places}},"required":["place"]})),
        max_tokens: 18,
    }).ok()?;
    let choice: Value = serde_json::from_str(&decision).ok()?;
    let place = choice.get("place")?.as_str()?;
    if place == "none" || !places.iter().any(|p| p == place) {
        return None;
    }
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!("Your friend asks {}. Give practical advice to them about keeping the {prop} {relation} the {place}. Mention the {place} and how to prevent damage in under 17 words.", json!(draft)),
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":180}},"required":["reply"]})),
        max_tokens: 85,
    }).ok()?;
    let reply = spoken_line(&raw, draft, scene)?;
    if !named_parties::tokens(&reply).iter().any(|w| w == place) {
        return None;
    }
    wire(draft, &reply)
}

pub(in super::super) fn change_part(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (line, after) = draft
        .trim()
        .split_once(['.', '!', '?'])
        .unwrap_or((draft, ""));
    if line.contains([';', '"', '“', '\n']) {
        return None;
    }
    let words = named_parties::tokens(line);
    let negated = words
        .iter()
        .any(|w| matches!(w.as_str(), "not" | "never" | "don"));
    if !after.trim().is_empty() && !negated {
        return None;
    }
    let (prop, previous) = shared_prop(scene, &words)?;
    // Only present contiguous alternatives the player actually named. The
    // model decides if any is a recast, rather than a literal new task.
    let lower = line.to_ascii_lowercase();
    let start = lower.rfind(&prop)? + prop.len();
    let tail = line.get(start..)?.trim();
    let tail = tail.strip_suffix(" instead").unwrap_or(tail);
    let choices = tail
        .split_whitespace()
        .enumerate()
        .filter_map(|(index, word)| {
            if !matches!(word, "a" | "an" | "the") {
                return None;
            }
            // Only a grammatical role complement can be cast. A prop in a
            // container or next to scenery is still the original prop.
            let join = tail.split_whitespace().take(index).collect::<Vec<_>>();
            if !matches!(
                join.as_slice(),
                [] | ["be" | "as" | "into" | "is" | "become"]
            ) {
                return None;
            }
            let rest = tail.split_whitespace().skip(index).collect::<Vec<_>>();
            ((2..=6).contains(&rest.len())
                && rest
                    .iter()
                    .all(|w| w.chars().all(|c| c.is_alphabetic() || c == '-')))
            .then(|| rest.join(" "))
        })
        .filter(|s| draft.contains(s))
        .collect::<Vec<_>>();
    if choices.is_empty() {
        return None;
    }
    if negated {
        let raw = generate(Generation {
            role: Role::Director,
            prompt: format!("The prop plays {previous}. Direction: {}. Does the player want to keep that role unchanged? Choose keep only for that. Choose other for a request to do anything else.", json!(draft)),
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"choice":{"enum":["keep","other"]}},"required":["choice"]})),
            max_tokens: 16,
        }).ok()?;
        if serde_json::from_str::<Value>(&raw).ok()?["choice"] != "keep" {
            return None;
        }
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: format!("The {prop} is still {previous} in our play. In one brief spoken sentence agree to keep that role. Include the role's name."),
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":r#"^[^“”"*.!?\n]{8,100}[.!]$"#}},"required":["reply"]})),
            max_tokens: 55,
        }).ok()?;
        let reply = spoken_line(&raw, draft, scene)?;
        if !reply
            .to_lowercase()
            .contains(&previous.split_whitespace().last()?.to_lowercase())
        {
            return None;
        }
        return wire(draft, &reply);
    }
    let mut options = vec!["other".to_string()];
    options.extend(choices);
    let raw = generate(Generation {
        role: Role::Director,
        prompt: format!("In a play the {prop} portrayed {previous}. The director says {}. What new character should that same prop portray? Choose other for a real action, question about the past, scenery, invitation or refusal.", json!(draft)),
        schema: Some(json!({"type":"object","properties":{"character":{"enum":options}},"required":["character"],"additionalProperties":false})),
        max_tokens: 40,
    }).ok()?;
    let choice: Value = serde_json::from_str(&raw).ok()?;
    let part = choice["character"].as_str()?;
    if part == "other" || !options.iter().skip(1).any(|s| s == part) {
        return None;
    }
    for prompt in [
        format!("You are {part} in our make-believe scene. Your prop is a {prop}. Tell us in one sentence about a funny mishap with this prop. In first person."),
        format!("In a play, you are {part}. How did you get tangled up with a {prop}? Speak as yourself in one funny, vivid line."),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, prompt,
            schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","pattern":r#"^[^“”"*.!?\n]{8,112}[.!?]$"#}},"required":["reply"],"additionalProperties":false})),
            max_tokens: 65,
        });
        let Some(reply) = raw.ok().and_then(|raw| spoken_line(&raw, draft, scene)) else {continue;};
        if scene.assigns_self_as_other(&reply) || reply.contains('…') {continue;}
        if let Some(result) = wire(draft, &format!("As {part}: “{reply}”")) {return Some(result);}
    }
    None
}

/// The host supplies only performances shared by the current audience.
// The prop and its role aren't enough to answer "where did it go?".
// Recover only dialogue this speaker contributed to this audience.
fn recall_beat(
    scene: &WayfindingScene,
    draft: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let terms = named_parties::tokens(question);
    if !terms
        .iter()
        .any(|t| matches!(t.as_str(), "did" | "was" | "were" | "remember" | "happened"))
    {
        return None;
    }
    let (name, account) = scene.shared_attempts.iter().find_map(|(action, account)| {
        let setup = named_parties::tokens(action);
        let name = scene.shared_improv.iter().find_map(|(turn, line)| {
            let (_, part) = casting_record(turn, line)?;
            let noun = named_parties::tokens(part).pop()?;
            (terms.contains(&noun) && setup.contains(&noun)).then_some(noun)
        })?;
        Some((name, account))
    })?;
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!("In our play about the {name}, your exact answer was {}. They ask {}. Answer from this account alone in one short sentence. Keep the final outcome. If the requested detail is missing, acknowledge what you don't know.", json!(account), json!(draft)),
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":190}},"required":["reply"]})),
        max_tokens: 82,
    }).ok()?;
    let reply = spoken_line(&raw, draft, scene)?;
    let answer = named_parties::tokens(&reply);
    if !named_parties::tokens(account)
        .iter()
        .any(|w| w.len() > 3 && *w != name && answer.contains(w))
    {
        return None;
    }
    wire(draft, &reply)
}

/// A prop's part belongs to that fiction, not to physical state or consent.
fn recall_cast(
    scene: &WayfindingScene,
    draft: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let terms = named_parties::tokens(question);
    if !terms
        .iter()
        .any(|s| matches!(s.as_str(), "did" | "was" | "were" | "remember" | "played"))
    {
        return None;
    }
    for (turn, speech) in &scene.shared_improv {
        let Some((prop, part)) = casting_record(turn, speech) else {
            continue;
        };
        let Some(subject) = named_parties::tokens(prop).into_iter().rev().find(|word| {
            word.len() > 2
                && !matches!(
                    word.as_str(),
                    "the" | "our" | "play" | "pretend" | "imagine" | "into" | "for"
                )
                && terms.contains(word)
        }) else {
            continue;
        };
        // A revised direction is a question or request. Give the small
        // model its settled casting, not a question to repeat.
        let setup = if speech.starts_with(OFFER) {
            turn.split_once(['.', '!', '\n'])?.0.to_owned()
        } else {
            format!("The {subject} is {part}")
        };
        let raw = generate(Generation {
            role: Role::Director,
            prompt: format!("The player cast a prop in a make-believe scene: {}. Now: {}. Is this asking to recall the role in that scene? Choose role for that alone and other for a new part, a request, or real events.", json!(setup), json!(draft)),
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":["role","other"]}},"required":["kind"]})),
            max_tokens: 16,
        }).ok()?;
        if serde_json::from_str::<Value>(&raw).ok()?["kind"] != "role" {
            return None;
        }
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: format!("Your partner said {}. The imaginary part was {}. Answer {} with one brief sentence in past tense. Name the part exactly, as pretend play. Do not invent a result.", json!(setup), json!(part), json!(question)),
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":r#"^[^“”"*.!?\n]{8,112}[.!]$"#}},"required":["reply"]})),
            max_tokens: 55,
        }).ok()?;
        let line = spoken_line(&raw, draft, scene)?;
        // Allow "the" in a recollection of "a" role, but keep the
        // identifying description and never strengthen it into a new act.
        let description = part
            .split_once(' ')
            .filter(|(article, _)| {
                matches!(article.to_ascii_lowercase().as_str(), "a" | "an" | "the")
            })
            .map_or(part, |(_, rest)| rest);
        let lower = line.to_lowercase();
        if !lower.contains(&description.to_lowercase())
            || lower.contains(" not ")
            || scene.assigns_self_as_other(&line)
        {
            return None;
        }
        let mut letters = line.chars();
        let initial = letters.next()?.to_uppercase();
        return wire(draft, &format!("{initial}{}", letters.as_str()));
    }
    None
}

fn improvise(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prior = scene.shared_improv.first();
    if needs_cue(scene, draft) {
        let request = draft.to_lowercase();
        if let Some((_, last)) = prior.filter(|_| {
            !request.contains("next") && !request.contains("first") && !request.contains("opening")
        }) {
            if let Some(line) = last
                .strip_prefix(OFFER)
                .or_else(|| last.contains('…').then_some(last.as_str()))
            {
                let quote = line.trim_end_matches('”');
                return choose_reply(
                    scene,
                    "",
                    draft,
                    &[
                        &format!("My line was “{quote}”"),
                        &format!("I suggested “{quote}”"),
                    ],
                    &mut generate,
                );
            }
        }
        if prior.is_none() {
            return choose_reply(
                scene,
                "",
                draft,
                &[
                    "Which line do you mean? Give me a few words to start from.",
                    "Where should I pick up? I need a cue.",
                ],
                &mut generate,
            );
        }
    }
    if chooses_time_passage(draft) || opening_question::after_topic_change(draft).is_some() {
        return None;
    }

    // A player can start a scene by putting words in a prop's mouth or
    // playing a part. Don't require a named literary form or a command.
    let explicit = creative_cue(draft, prior.is_some());
    let mixed = draft.contains(['“', '"'])
        || draft
            .trim_end_matches(['?', '.', '!'])
            .contains(['?', '.', '!', ';', '\n']);
    let playful = draft
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|word| {
            matches!(
                word,
                "pretend"
                    | "imagine"
                    | "absurd"
                    | "ridiculous"
                    | "silly"
                    | "funny"
                    | "whimsical"
                    | "invent"
                    | "fantasy"
                    | "fictional"
                    | "imaginary"
                    | "magical"
                    | "impersonate"
            )
        });
    let lower = draft.to_lowercase();
    // A player can assign a role by acting it out, without saying "pretend".
    // This only invites the director to classify a mixed turn.
    let playful = playful || (mixed && played_as(draft).is_some());
    let last_clause = lower
        .trim_end_matches(['?', '.', '!'])
        .rsplit(['.', '!', ';', '\n'])
        .next()?
        .trim();
    let suggestion = draft
        .trim_end()
        .ends_with('?')
        .then(|| staged_action(scene, last_clause))
        .flatten();
    // A player can answer a practical question and then give an existing
    // story object a beat of its own. Preserve the entire proposed action,
    // including the trigger. The model can add a consequence to the fiction.
    if mixed && draft.trim().ends_with('?') && !explicit && suggestion.is_none() {
        if let Some(action) = last_clause
            .strip_prefix("what if the ")
            .or_else(|| last_clause.strip_prefix("suppose the "))
        {
            if let Some(line) = continue_beat(scene, draft, action, &mut generate) {
                return Some(line);
            }
        }
    }
    let parts = assigned_parts(&scene.shared_improv, draft, &mut generate);
    let revision = parts.is_some()
        || prior.is_some_and(|(setup, line)| {
            let story = named_parties::tokens(&format!("{setup} {line}"));
            named_parties::tokens(draft).iter().any(|w| {
                w.len() > 3
                    && !matches!(
                        w.as_str(),
                        "what" | "that" | "with" | "have" | "this" | "from" | "them" | "your"
                    )
                    && story.contains(w)
            }) || lower.contains("make it ")
                || lower.contains("change it ")
        }) && [
            "make ", "give ", "change ", "try ", "swap ", "keep ", "replace ", "another ", "let ",
        ]
        .iter()
        .any(|lead| last_clause.starts_with(lead));
    // Don't strip a practical question just because the player follows
    // it with an explanation on the same turn.
    let shared_question = lower
        .split_once('?')
        .is_some_and(|(request, _)| wayfinding::joint_question(request));
    // A vocative after an explanation still addresses the same person.
    // Remove only their name for routing, never from the model's input.
    let name = scene.speaker.to_lowercase();
    let addressed = [
        name.as_str(),
        name.split_whitespace().next().unwrap_or_default(),
    ]
    .into_iter()
    .filter(|n| !n.is_empty())
    .find_map(|n| {
        last_clause
            .strip_prefix(n)?
            .strip_prefix([',', ':', ' '])
            .map(str::trim_start)
    })
    .unwrap_or(last_clause);
    // A request to put a preference to another person is neither an
    // invented performance nor evidence that they heard or answered it.
    if !explicit && !playful && draft.trim_end().ends_with('?') && quoted_line(draft).is_none() {
        if let Some(topic) = [
            "could you ask ",
            "would you ask ",
            "can you ask ",
            "will you ask ",
        ]
        .iter()
        .find_map(|s| addressed.strip_prefix(s))
        {
            if let Some(line) = offer_question(scene, draft, topic, &mut generate) {
                return wire(draft, &line);
            }
        }
    }
    // Punctuation between consecutive questions is not a request for a
    // fictional line. Keep both clauses for the normal evidence/offer path,
    // including a speaker's name on either side of the first question.
    let paired_questions = draft.trim_end().ends_with('?')
        && draft.split_once('?').is_some_and(|(first, rest)| {
            !first.contains(['!', ';'])
                && rest.trim().len() > 1
                && first.split(|c: char| !c.is_alphabetic()).any(|word| {
                    matches!(
                        word.to_ascii_lowercase().as_str(),
                        "what"
                            | "where"
                            | "when"
                            | "who"
                            | "why"
                            | "how"
                            | "which"
                            | "can"
                            | "could"
                            | "would"
                            | "should"
                            | "do"
                            | "did"
                    )
                })
        });
    let real_question = shared_question
        || (paired_questions && quoted_line(draft).is_none())
        || [
            "can you ",
            "would you ",
            "could you ",
            "will you ",
            "who ",
            "which ",
            "where would ",
            "where do ",
            "did ",
            "what did ",
            "what was ",
            "where is ",
            "where did ",
            "do you remember ",
            "should i ",
            "do i ",
            "have you ",
        ]
        .iter()
        .any(|lead| addressed.starts_with(lead));
    // Earlier performances can be recalled after an interruption. They
    // don't turn an ordinary change of plans into a request for dialogue.
    if !explicit
        && quoted_line(draft).is_none()
        && (named_parties::disclosure_under_discussion(&named_parties::tokens(draft)).is_some()
            || rethinking(draft)
            || (!playful && scene.division.is_some() && !revision && !draft.contains('?')))
    {
        return None;
    }
    // A second sentence does not itself create a performance. In a
    // practical exchange the speaker can answer, including a playful
    // proposal, without having to invent a line of fictional dialogue.
    if !explicit
        && !playful
        && !revision
        && suggestion.is_none()
        && (!mixed || real_question || prior.is_none() && quoted_line(draft).is_none())
    {
        return None;
    }
    let excerpt = quoted_line(draft);
    let context = format!(
        "You are {}. Earlier make-believe shared with these listeners: {}. New player turn: {}.",
        json!(scene.speaker),
        json!(prior),
        json!(draft)
    );
    // A deliberate pause for another teller is not an invitation to speak
    // for them. Isolate the quoted fiction from surrounding stage directions.
    let yielding = [
        "pause for ",
        "leave room for ",
        "wait for ",
        "leave a gap",
        "leave the ending open",
    ]
    .iter()
    .any(|p| lower.contains(p));
    let cue = [
        "next line",
        "your line",
        "carry on",
        "pick up where",
        "your turn",
        "add a line",
        "make up",
        "what happens next",
    ]
    .iter()
    .any(|p| lower.contains(p));
    if let Some((subject, action, fixed)) = suggestion.filter(|_| parts.is_none() && !mixed) {
        let raw = generate(Generation {
            role: Role::Director,
            prompt: format!("Scene: {}. Proposal: {}. Does this give a fictional character, prop or puppet a new action for a performance? Choose play for imaginative staging. Choose other for practical work, real people, delegation, a check, a promise, equipment use or custody.", json!(scene.opening_evidence), json!(draft)),
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":["play","other"]}},"required":["kind"]})),
            max_tokens: 18,
        }).ok()?;
        let intent: Value = serde_json::from_str(&raw).ok()?;
        if intent["kind"] != "play" {
            return None;
        }
        let start = match fixed {
            Some(verb) => format!("The {subject} {verb}"),
            None => format!("The {subject}"),
        };
        for direction in ["Make it vivid.", "Make it funny."] {
            let raw = generate(Generation {
                role: Role::Narrator,
                prompt: format!("A new scene proposed by the player: {}. Play it out. Direction: {action}. {direction} Write one short sentence showing the next movement.",json!(draft)),
                schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":format!(r#"^{start} [a-zA-Z,'’ -]{{6,144}}[.]$"#)}},"required":["reply"]})),
                max_tokens: 95,
            }).ok()?;
            if let Some(line) = spoken_line(&raw, draft, scene).filter(|s| {
                s.chars().count() < start.chars().count() + 145
                    && s.len() <= 200
                    && !scene.assigns_self_as_other(s)
            }) {
                return wire(draft, &format!("{OFFER}{line}”"));
            }
        }
        return None;
    }
    let open = if parts.is_some() || (revision && !draft.contains('?') && !yielding) {
        false
    } else if explicit && yielding && excerpt.is_some() {
        true
    } else if explicit && cue && (excerpt.is_some() || prior.is_some()) {
        false
    } else {
        let schema = json!({"type":"object","additionalProperties":false,
            "properties":{"kind":{"enum":["other","listen","contribute"]}},"required":["kind"]});
        let kind = generate(Generation {
            role: Role::Director,
            prompt: format!("Classify the NEW request. Real question, instruction, decision, trial, report, advice, change of topic or memory = other. A pause so someone ELSE can speak = listen. Asking for a new imaginary event, a funny suggestion or words for a character or prop = contribute. Ignore previous play if this new turn is literal. {context} Which kind?"),
            schema: Some(schema), max_tokens: 22
        }).ok()?;
        let choice: Value = serde_json::from_str(&kind).ok()?;
        match choice["kind"].as_str()? {
            "listen" if explicit || yielding => true,
            "contribute" => false,
            _ => return None,
        }
    };
    // The floor is deliberately someone else's. Give the speaker a choice
    // of responses without generating a line on the missing teller's behalf.
    if open {
        return choose_reply(
            scene,
            &context,
            draft,
            &[
                "I like the pause. Let's see where they take it.",
                "I'll listen. I don't want to give away an ending.",
                "Should I hold the silence or offer them a hint?",
            ],
            &mut generate,
        );
    }
    // The previous speaker might have opted to listen. That response is
    // conversation about the fiction, not a line of the fiction itself.
    let seed = excerpt.filter(|s| !s.ends_with('?')).or_else(|| {
        prior.and_then(|(original, reply)| {
            reply
                .strip_prefix(OFFER)
                .map(|s| s.trim_end_matches('”'))
                .or_else(|| quoted_line(original))
        })
    });
    let direction = if excerpt.is_some() {
        ""
    } else {
        draft
            .split_once(',')
            .filter(|(name, _)| scene.speaker.starts_with(name.trim()))
            .map_or(draft, |(_, rest)| rest.trim())
    };
    // Don't hand the model a question as both the seed and the answer.
    // In particular, tiny models can copy an entire stage direction if it
    // appears twice. Keep the line to perform separate from the instruction.
    let question = excerpt.filter(|s| s.ends_with('?'));
    let request = question.unwrap_or_else(|| {
        draft
            .trim_end_matches(['.', '!', '?'])
            .rsplit(['.', '!', '?', '\n'])
            .next()
            .map(str::trim)
            .unwrap_or(draft)
    });
    // Keep a pronoun's antecedent in the same model request. Classification
    // already established that the player wants a contribution to the fiction.
    let staged = mixed && playful && excerpt.is_none() && draft.trim_end().ends_with('?');
    let casting = draft
        .trim_end()
        .strip_suffix('?')
        .and_then(|turn| turn.strip_suffix(request))
        .unwrap_or(draft)
        .trim_end_matches([' ', '.', '!', '\n']);
    let part = staged.then(|| imagined_part(casting)).flatten();
    // Determine whether the player wants any line, or gave the performer
    // further directions. Keep the complete cue if classification is uncertain.
    // An explicit addressee can change the meaning even when the
    // director thinks the content of the line is up to the actor.
    let addressed_line = request
        .split_whitespace()
        .any(|word| word.eq_ignore_ascii_case("to"));
    let free_line = part.is_some() && !addressed_line && generate(Generation {
        role: Role::Director,
        prompt: format!("This is a cue for an imaginary speaker: {}. Choose free if asked for any line in character. Choose specific if given a topic, an addressee, a question to answer or something to accomplish.", json!(request)),
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"cue":{"enum":["specific","free"]}},"required":["cue"]})),
        max_tokens: 20,
    }).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .is_some_and(|v| v["cue"] == "free");
    let giving_voice = staged
        || question.is_some()
        || (request.to_ascii_lowercase().starts_with("if ") && draft.trim_end().ends_with('?'));
    // A direction assigning a part to someone else benefits from a narrator.
    // Keep ordinary additions (a destination, a new line) in the performer’s voice.
    let recast = revision
        && !explicit
        && ["let ", "make ", "have "]
            .iter()
            .any(|s| last_clause.starts_with(s));
    let setup = prior.map(|(setup, _)| setup);
    let continuing_cast = if continues_piece(draft) {
        cast_from_history(&scene.shared_improv, false)
    } else {
        None
    };
    if let Some(actors) = &parts {
        // Keep retired directions out of the actor's prompt. A small model
        // can copy the old action even under a corrected subject. Hand the
        // second performer the new action, without the partner's adjective.
        let mut lines = Vec::new();
        let mut cue = String::new();
        for (index, subject) in actors.iter().enumerate() {
            let partner = actors[1 - index].split_whitespace().last()?;
            let actor = subject.split_whitespace().last()?;
            let quality = subject.split_whitespace().nth(1)?;
            for attempt in 0..if cue.is_empty() { 2 } else { 3 } {
                let prompt = if attempt == 2 || (attempt == 1 && cue.is_empty()) {
                    format!("{subject} is {quality}. Show this through one brief physical action. Write one simple sentence.")
                } else if attempt == 1 {
                    format!("In a fairy tale, what surprising thing does {subject} do to impress a {partner}? Give it a physical action. Start with {subject} and a movement verb.")
                } else {
                    format!("Tell a story about a {actor} and a {partner}. {cue}What does {subject} do that shows how {quality} it is? Write one vivid action in eight words. Start with {subject}.")
                };
                let pattern = format!(r#"^{subject} [a-zA-Z,'’ -]{{5,77}}[.]$"#);
                let result = generate(Generation {
                    role: Role::Narrator, prompt,
                    schema: Some(json!({"type":"object","additionalProperties":false,
                        "properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"]})),
                    max_tokens: 55,
                }).ok();
                let Some(line) = result.as_deref().and_then(|r| spoken_line(r, draft, scene))
                else {
                    continue;
                };
                let Some(action) = line.strip_prefix(subject) else {
                    continue;
                };
                // Retry without the cue if the second actor merely copied it.
                if action.chars().count() >= 79
                    || scene.assigns_self_as_other(&line)
                    || cue.trim_end().ends_with(action)
                {
                    continue;
                }
                cue = format!("The {actor}{action} ");
                lines.push(line);
                break;
            }
            if lines.len() <= index {
                break;
            }
        }
        let joined = lines.join(" ");
        if lines.len() == 2 && joined.len() <= 200 {
            return wire(draft, &format!("{OFFER}{joined}”"));
        }
        return choose_reply(
            scene,
            &context,
            draft,
            &[
                "I know the parts. Where should we set the scene?",
                "Could you give me a first word for my line?",
            ],
            &mut generate,
        );
    }
    let prompt = if staged {
        format!("Play the imaginary character in this scene: {}. Direction: {}. Speak as that character in first person. One surprising sentence of eight to fifteen words about your life. No stage directions.", json!(casting), json!(request))
    } else if giving_voice {
        // Give the worker the role without the player's lead-in. In a
        // quoted question the lead-in can be an action in the first person.
        format!("Question: {} First name the thing that gets to speak in role. Then in reply, BE that thing and answer the question with your own surprising line. Use an image from its world. Just dialogue.", json!(request))
    } else if recast {
        format!("Retell this moment in third person. Setup: {}. Old version: {}. The director changes it: {}. Write one NEW event showing the requested change. Put the character doing it first. Do not copy the direction or the previous line.", json!(setup), json!(seed), json!(draft))
    } else if !explicit {
        let setup = draft.split_once(request).map_or("", |(s, _)| s.trim());
        format!("Act out a scene. Prior line: {}. Setup: {}. Your new direction: {}. Answer the direction in dialogue with one concrete, unexpected image. Do not repeat the instructions.", json!(seed), json!(setup), json!(request))
    } else if seed.is_none() || seed == Some(draft) {
        // A new direction isn't a previous story passage. Repeating
        // it as both invites an echo or prose that runs into the cap.
        format!("An actor improvises a scene, prompted by {}. Write one new action in this scene in a dozen words. Make it lyrical. Output the sentence only.", json!(draft))
    } else {
        format!("Continue a piece of fiction. Text so far: {}. Direction for your next line: {}. Write only the next sentence of the story itself. Carry a concrete detail forward and add one new event. No comments about the writing, no stage directions.",json!(seed.unwrap_or(draft)),json!(direction))
    };
    // The opening can supply the protagonist before the player addresses
    // a storyteller. Keep that subject even if the final question says "it".
    let subject = explicit
        .then(|| {
            lower
                .strip_prefix("imagine ")?
                .split_once(" that ")?
                .0
                .split_once(' ')
        })
        .flatten()
        .filter(|(article, noun)| {
            matches!(*article, "a" | "an" | "the")
                && noun.len() <= 35
                && noun.split_whitespace().count() <= 3
                && noun.chars().all(|c| c.is_alphabetic() || c == ' ')
        });
    for retry in [false, true] {
        let fixed;
        let (prompt, pattern) = if let Some([a, b]) =
            continuing_cast.as_ref().filter(|_| !giving_voice)
        {
            // Keep the subject in the performance even on retry. A generic
            // punchline prompt can otherwise lose both the direction and cast.
            fixed = format!(r#"^({a}|{b}) [a-zA-Z,'’ -]{{6,100}}[.!?]$"#);
            let next = if retry {
                format!(
                    "After {}, have {b} make a surprising move. One short sentence.",
                    json!(seed)
                )
            } else {
                format!("A story about {a} and {b}. Last line: {}. {} Describe one NEW action in ten words.",json!(seed),json!(direction))
            };
            (next, fixed.as_str())
        } else if let Some((_, subject)) = subject.filter(|_| !giving_voice && !recast) {
            fixed = format!(
                r#"^(The|A|An|Once the|Even the|Then the) {subject} [^“”"*.!?\n]{{6,108}}[.!]$"#
            );
            (format!("{} Tell one short funny incident about the {}. Keep its unusual trait and show how it copes. Start with its action.",json!(draft),subject),fixed.as_str())
        } else if staged {
            let task = if let Some(role) = part {
                if free_line && !retry {
                    format!("You are {role}. Speak in first person. In one vivid sentence explain what you want most in life. Say eight to fifteen words.")
                } else if retry {
                    format!("You are {role}. Perform this direction: {}. Just your dialogue. Tell us what you need or fear with an image from your world.", json!(request))
                } else {
                    format!("Acting cue: {} You are {role}. Speak in first person. In one vivid sentence express what you want in this moment. Say eight to fifteen words.", json!(format!("{request}?")))
                }
            } else if retry {
                format!("What would this character say on stage? {} Speak one sentence directly from inside the part. Tell us what you want using one detail about yourself.", json!(draft))
            } else {
                prompt.clone()
            };
            (task, r#"^[^“”"*.!?\n]{6,112}[.!?]$"#)
        } else if !retry && giving_voice {
            (
                prompt.clone(),
                r#"^(I wish |I want |I hate |I've |I’ve |My |When |Every |Nobody |We need |Welcome |Look |Listen |Please |Don't |Let |Hey |Watch |Come |You can )[^“”"*.!?\n]{6,108}[.!]$"#,
            )
        } else if recast && !retry {
            (
                prompt.clone(),
                r#"^(The |A |An |They |He |She |It |Suddenly |As |Now |Then )[^“”"*.!?\n]{6,122}[.!]$"#,
            )
        } else if retry {
            // Use a different task on retry. Re-running the same instruction
            // with a low-temperature worker can produce the identical echo.
            if giving_voice {
                (format!("Act out a witty one-liner. {} Give the audience a startling fact about yourself. Only character dialogue.", json!(request)),
                 r#"^(I'm |I’m |My |Even |Every |If |Look |Tonight |Let |Just |Watch |Come |Here |Oops)[^“”"*.!?\n]{6,98}[.!]$"#)
            } else {
                (format!("Write the punchline. {} Use a surprising image or a funny mishap. Start directly with the new action. No names or instructions.", json!(draft)),
             r#"^(Suddenly |Instead |Then |My |Look |We |Even |Imagine |Right |The |Out |What |Welcome |Here |Oops)[^“”"*.!?\n]{6,94}[.!?]$"#)
            }
        } else {
            (prompt.clone(), r#"^[^“”"*.!?\n]{6,122}[.!?]$"#)
        };
        let schema = if giving_voice && !staged && !retry {
            // Binding the role first lets a small model answer in character.
            // Only the proposed speech ever reaches the transcript.
            json!({"type":"object","additionalProperties":false,
                "properties":{"role":{"type":"string","maxLength":32},
                "reply":{"type":"string","pattern":pattern}},"required":["role","reply"]})
        } else {
            json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"]})
        };
        let result = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(schema),
            max_tokens: 75,
        })
        .ok();
        let Some(line) = result.as_deref().and_then(|r| spoken_line(r, draft, scene)) else {
            continue;
        };
        if !explicit
            && (scene.assigns_self_as_other(&line)
                || line.to_ascii_lowercase().contains("speak as ")
                || line.to_ascii_lowercase().contains(" idea!")
                || line.to_ascii_lowercase().contains("great idea")
                || line.to_ascii_lowercase().contains("a fun idea")
                || line.to_ascii_lowercase().starts_with("let's imagine"))
        {
            continue;
        }
        let broken_word = super::broken_word(&line, scene, draft, seed);
        if broken_word
            || prior.is_some_and(|(_, reply)| reply.contains(&line))
            || seed.is_some_and(|s| s.contains(&line))
            || line.len() > 200
            || line.contains(['“', '”', '"'])
        {
            continue;
        }
        return wire(draft, &format!("{OFFER}{line}”"));
    }
    if !explicit && !playful && !revision {
        return None;
    }
    choose_reply(
        scene,
        &context,
        draft,
        &[
            "Could you give me a first word for my line?",
            "I'm stuck on the ending. Want to try a different turn?",
        ],
        &mut generate,
    )
}

// Keep the requested subject in a prospective question. The audience
// and any eventual reply still require a real encounter.
fn offer_question(
    scene: &WayfindingScene,
    draft: &str,
    topic: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let mut words = topic.split_whitespace();
    words.find(|s| matches!(*s, "which" | "what"))?;
    let noun = words.next()?;
    if !(2..=32).contains(&noun.len())
        || !noun.chars().all(char::is_alphabetic)
        || !words.any(|w| {
            matches!(
                w,
                "want" | "prefer" | "like" | "choose" | "pick" | "wanting"
            )
        })
    {
        return None;
    }
    let prompt=format!("You are {}. {} The player says {}. Suggest how you could ask about that preference. Offer ONE concrete question in their terms. They have not heard or answered you.",scene.speaker,scene.disposition,json!(draft));
    let pattern = format!(
        r"^I('d| could| would) ask, (which|what) {noun} (would you|do you|should we|would they|do they) [a-zA-Z' ,’-]{{3,60}}[?]$"
    );
    let raw=generate(Generation{
        role:Role::Narrator,prompt,max_tokens:75,
        schema:Some(json!({"type":"object","properties":{"reply":{"type":"string","pattern":pattern}},"required":["reply"],"additionalProperties":false})),
    }).ok()?;
    spoken_line(&raw, draft, scene)
}

pub(in super::super) fn discuss_terms(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let terms = scene.open_course_terms.as_deref()?;
    let advice = draft.contains('?');
    // The offer often contains a question of its own. Don't ask the
    // player the old question again. Focus on their proposed change.
    let prior = named_parties::tokens(terms);
    let words = named_parties::tokens(draft);
    let added = words
        .iter()
        .filter(|w| {
            w.len() >= 3
                && !prior.contains(w)
                && !matches!(
                    w.as_str(),
                    "for" | "that" | "the" | "can" | "will" | "take" | "with" | "and" | "you"
                )
        })
        .collect::<Vec<_>>();
    let (prompt, pattern) = if advice {
        (format!("Your priorities: {}. A pupil asks: {}. Speak as their teacher. Give one short reason for your advice and let them choose. One sentence under fifteen words.", scene.disposition, json!(draft)),
            "^(You|If|Try|Consider|It|One|Only|Take|Think|There|We|Your|Before|Have|Ask|Finish|Let|Keep)[a-zA-Z ,’'—-]{8,154}[.!]$")
    } else {
        (format!("Player: {}. Ask the player a simple follow-up question about {}. Use their words. Fewer than twelve words.", json!(draft), json!(added)),
            "^(Who|What|Which|When|Where|How|Would|Could|Can|Is|Are|Do|Does|Why|Will) [a-zA-Z ,’'—-]{7,148}[?]$")
    };
    for instruction in ["", " Make it shorter. Ask about the new detail itself."] {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: format!("{prompt}{instruction} Return JSON text."),
            schema: Some(json!({"type":"object","properties":{"text":{"type":"string","pattern":pattern}},"required":["text"],"additionalProperties":false})),
            max_tokens: 86,
        }).ok()?;
        let data: Value = serde_json::from_str(&raw).ok()?;
        let line = data["text"].as_str()?.trim();
        let reply = named_parties::tokens(line);
        if spoken_question::echoes_player(draft, line)
            || line.chars().any(char::is_control)
            || line.chars().count() >= 147
            || (!advice && !added.is_empty() && !added.iter().any(|w| reply.contains(w)))
        {
            continue;
        }
        return Some((wire(draft, line)?, "Discuss the invitation"));
    }
    None
}

fn wire(draft: &str, line: &str) -> Option<String> {
    let text = format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    );
    (text.len() <= locallore::contracts::MAX_TEXT_BYTES).then_some(text)
}

fn choose_reply(
    scene: &WayfindingScene,
    context: &str,
    draft: &str,
    options: &[&str],
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let raw = generate(Generation{
        role: Role::Narrator, max_tokens: 52,
        prompt:format!("{context} Choose the index of your spoken reaction as {}. Your priorities: {}. Options, counting from zero: {}",scene.speaker,scene.disposition,json!(options)),
        schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"integer","minimum":0,"maximum":options.len().checked_sub(1)?}},"required":["reply"]})),
    }).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    let choice = usize::try_from(parsed["reply"].as_u64()?).ok()?;
    wire(draft, options.get(choice)?)
}
