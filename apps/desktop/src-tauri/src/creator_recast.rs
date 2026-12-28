//! Rehearsal changes start from the last shared proposal. Copy only the
//! requested delta. A swapped part always goes back to its new owner.
use super::*;

// A renewed invitation can follow an accepted offer, even after a
// partner has given the count. Leave the actual offer available to play.
pub(in super::super::super::super) fn confirm(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (part, picture) = offered(scene)?;
    let (actor, last, _) = scene
        .rehearsal
        .iter()
        .find(|(who, _, _)| who == &scene.speaker)?;
    if offer_parts(last)? != (part, picture) {
        return None;
    }
    let words = named_parties::tokens(draft);
    let has = |v: &[&str]| words.iter().any(|s| v.contains(&s.as_str()));
    let implicit = has(&["you", "your"])
        && has(&["it", "that", "this", "in", "part", "role"])
        && has(&["still", "up", "feel", "want", "like", "are", "interested"]);
    if words.len() > 15
        || has(&[
            "leave", "visit", "walk", "bring", "meet", "travel", "ask", "tell", "go", "help",
            "talk", "speak", "sign", "lend", "inspect", "check",
        ])
        || has(&[
            "not", "never", "don", "instead", "where", "when", "why", "who", "what", "how",
        ])
        || !(implicit || has(&["join", "ready", "game", "willing", "along"]))
    {
        return None;
    }
    let cue = plain_cue(part);
    let raw = generate(Generation {
        role:Role::Director,
        prompt:format!("You are {actor}. {}. You already offered {} in a make-believe rehearsal. Player now says {}. A short question about your willingness or interest refers to the proposed part. For that, choose ready or timing. Choose other for a different activity, new directions, negation or unrelated questions.",scene.disposition,json!(last),json!(draft)),
        schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"choice":{"enum":["ready","timing","other"]}},"required":["choice"]})),max_tokens:18,
    }).ok()?;
    let reply = match serde_json::from_str::<Value>(&raw).ok()?["choice"].as_str()? {
        "ready" => format!("I'm in. Give me the cue and I'll {cue}."),
        "timing" => format!("Yes, I'll {cue}. Do you want me to come in now?"),
        _ => return None,
    };
    wire(draft, &reply)
}

fn ask_again(
    scene: &WayfindingScene,
    draft: &str,
    cue: &str,
    picture: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let line = format!("{OFFER}I'll {cue}. {picture}”");
    let quiet = format!("{OFFER}I'll {cue}, quietly at first. {picture}”");
    choose_reply(
        scene,
        &format!(
            "You're revising your own part. Player: {}. Choose how you would play it.",
            json!(draft)
        ),
        draft,
        &[&line, &quiet],
        generate,
    )
}

fn swap(
    scene: &WayfindingScene,
    draft: &str,
    cue: &str,
    picture: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let mine = stage_name(scene, &scene.speaker)?;
    let (who, pickup) = scene.rehearsal.iter().skip(1).find_map(|(who, line, _)| {
        if !scene.co_listeners.contains(who) {
            return None;
        }
        let (part, request) = line.strip_prefix("I'll ")?.split_once(". ")?;
        let (old, _, image) = request_parts(request, mine)?;
        (old == cue && same_picture(image, picture, who)).then_some((who, part))
    })?;
    let other = stage_name(scene, who)?;
    let text = draft.to_ascii_lowercase();
    let (link, picture) = [" when ", " as ", " while "]
        .iter()
        .find_map(|p| {
            let (_, tail) = text.split_once(p)?;
            let part = tail.split(['.', '?', '!']).next()?.trim();
            (part.split_whitespace().count() >= 3 && clean(scene, part)).then_some((p.trim(), part))
        })
        .unwrap_or_else(|| ("while", picture.trim_end_matches('.')));
    let picture = picture.to_lowercase();
    let options = [
        format!("I'll {pickup}. {other}, would you {cue} {link} {picture}?"),
        format!("I'll {pickup}. {other}, could you {cue} {link} {picture}? It's your call."),
    ];
    choose_reply(scene,&format!("The player wants to trade parts. Your new cue is {}. Invite the other actor, who gets to decide.",json!(pickup)),draft,&[&options[0],&options[1]],generate)
}

fn clean(scene: &WayfindingScene, s: &str) -> bool {
    let words = named_parties::tokens(s);
    (3..=105).contains(&s.len())
        && s.chars().all(|c| c.is_alphanumeric() || " -'’".contains(c))
        && !scene
            .present_helpers
            .iter()
            .chain([&scene.speaker])
            .any(|n| {
                n.split_whitespace()
                    .next()
                    .is_some_and(|x| words.contains(&x.to_lowercase()))
            })
        && !words.iter().any(|w| {
            [
                "i", "you", "me", "we", "my", "your", "not", "never", "hand", "give", "lend",
                "test", "promise",
            ]
            .contains(&w.as_str())
        })
}

fn new_picture<'a>(scene: &WayfindingScene, text: &'a str) -> Option<&'a str> {
    ["have ", "let ", "imagine ", "picture "]
        .iter()
        .find_map(|prefix| {
            let (_, tail) = text.split_once(prefix)?;
            let part = tail.split(['.', ',', '?', '!']).next()?.trim();
            let part = part.strip_suffix(" instead").unwrap_or(part);
            (part.split_whitespace().count() >= 3 && clean(scene, part)).then_some(part)
        })
}

pub(in super::super::super::super) fn revise(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (prior, picture) = offered(scene)?;
    let old = plain_cue(prior);
    let text = draft.to_lowercase().replace('’', "'");
    let words = named_parties::tokens(&text);
    let has = |candidates: &[&str]| words.iter().any(|w| candidates.contains(&w.as_str()));
    if has(&[
        "stop", "without", "never", "don", "cancel", "forget", "borrow", "sign", "spend",
    ]) {
        return None;
    }
    let trade = words.iter().enumerate().any(|(i, w)| {
        ["swap", "switch", "trade", "exchange", "reverse"].contains(&w.as_str())
            && (words.get(i + 1).is_none_or(|s| {
                ["parts", "jobs", "lines", "roles", "places", "cues", "now"].contains(&s.as_str())
            }) || has(&["parts", "roles", "cues"])
                || text.contains(&format!("{w}.")))
    });
    if trade && !has(&["not", "seat", "seats", "items"]) {
        return swap(scene, draft, old, picture, generate);
    }
    if text.starts_with("keep ") && revision(scene, draft).is_some() {
        return None;
    }
    if !has(&[
        "instead", "rather", "replace", "change", "keep", "switch", "actually", "swap",
    ]) && !["what if", "how about", "make it "]
        .iter()
        .any(|s| text.contains(s))
    {
        return None;
    }
    // Do not take an instruction to someone else as our own revision.
    if scene.present_helpers.iter().any(|n| {
        n.split_whitespace()
            .next()
            .is_some_and(|x| words.contains(&x.to_lowercase()))
    }) {
        return None;
    }
    let image = new_picture(scene, &text).map(|s| format!("Watch {s}."));
    let part = alternative(scene, &text, old);
    if part.is_none() && image.is_none() {
        return None;
    }
    let cue = part.as_deref().unwrap_or(prior);
    let picture = image.as_deref().unwrap_or(picture);
    let raw=generate(Generation {
        role:Role::Director,
        prompt:format!("You are {} rehearsing a pretend scene. Original part: {}. Player says {}. Is the player revising this performance? Choose edit if you should now {} in this scene: {}. Choose other for real jobs, questions about facts, negations of the new part or a different subject.",scene.speaker,json!(prior),json!(draft),json!(cue),json!(picture)),
        schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":["edit","other"]}},"required":["kind"]})),max_tokens:16
    }).ok()?;
    if serde_json::from_str::<Value>(&raw).ok()?["kind"] != "edit" {
        return None;
    }
    ask_again(scene, draft, cue, picture, generate)
}

// Keep the requested phrase (including its object, tempo and modifiers)
// intact. The old cue following "instead of" is not the new direction.
fn alternative(scene: &WayfindingScene, text: &str, old: &str) -> Option<String> {
    let phrase = text.split(['.', '!', '?', ',']).find_map(|clause| {
        let clause = clause.trim();
        let (start, tail) = [
            "switch to ",
            "change to ",
            "make it ",
            "how about ",
            "could you ",
            "can you ",
            "would you ",
            "will you ",
            "what if you ",
            "try ",
            "please ",
            "let's ",
        ]
        .into_iter()
        .find_map(|lead| {
            clause
                .strip_prefix(lead)
                .or_else(|| clause.split_once(&format!(" {lead}")).map(|(_, s)| s))
                .map(|s| (lead, s))
        })
        .or_else(|| clause.ends_with(" instead").then_some(("", clause)))?;
        let end = [
            " instead",
            " rather than ",
            " in place of ",
            " while ",
            " and keep ",
            " but ",
        ]
        .iter()
        .filter_map(|s| tail.find(s))
        .min()
        .unwrap_or(tail.len());
        let part = tail[..end].trim();
        if part.is_empty()
            || part.starts_with("let ")
            || part.starts_with("have ")
            || part.starts_with("keep ")
            || part.starts_with("instead ")
            || part.starts_with("not ")
        {
            return None;
        }
        Some((start, part))
    })?;
    let (start, part) = phrase;
    if part.len() > 65 || !clean(scene, &part.replace("your ", "the ")) {
        return None;
    }
    let mut words = part.split_whitespace();
    let first = words.next()?;
    let noun = start == "make it " || start == "how about ";
    let verb = match first {
        "snapping" => "snap",
        "clapping" => "clap",
        "tapping" => "tap",
        "humming" => "hum",
        "whistling" => "whistle",
        "knocking" => "knock",
        "singing" => "sing",
        "clicking" => "click",
        "drumming" => "drum",
        other if other.ends_with("ing") => "try",
        _ if noun => "try",
        other => other,
    };
    if [
        "a", "an", "the", "our", "their", "another", "go", "move", "ask", "invite", "look",
        "perform", "counting", "tell", "do", "leave", "check", "inspect", "use", "start", "wait",
        "be", "get", "bring", "return", "open", "close",
    ]
    .contains(&verb)
    {
        return None;
    }
    let mut cue = if verb == "try" {
        format!("try {part}")
    } else {
        format!("{verb}{}", &part[first.len()..])
    };
    cue = cue.replace("your ", "my ");
    (cue != old).then_some(cue)
}
