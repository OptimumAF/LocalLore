//! Rehearsal changes start from the last shared proposal. Copy only the
//! requested delta. A swapped part always goes back to its new owner.
use super::*;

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
        let (old, image) = request_parts(request, mine)?;
        (old == cue && same_picture(image, picture, who)).then_some((who, part))
    })?;
    let other = stage_name(scene, who)?;
    let text = draft.to_ascii_lowercase();
    let picture = [" when ", " as ", " while "]
        .iter()
        .find_map(|p| {
            let (_, tail) = text.split_once(p)?;
            let part = tail.split(['.', '?', '!']).next()?.trim();
            (part.split_whitespace().count() >= 3 && clean(scene, part)).then_some(part)
        })
        .unwrap_or_else(|| picture.trim_end_matches('.'));
    let options = [
        format!("I'll {pickup}. {other}, would you {cue} while {picture}?"),
        format!("I'll {pickup}. {other}, could you {cue} while {picture}? It's your call."),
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
    if has(&["swap", "switch", "trade", "exchange", "reverse", "opposite"])
        && !has(&["not", "ticketed", "seat", "seats", "items", "jobs"])
    {
        return swap(scene, draft, old, picture, generate);
    }
    if !has(&[
        "instead",
        "rather",
        "replace",
        "change",
        "keep",
        "try",
        "switch",
        "different",
        "actually",
        "how",
        "about",
        "what",
        "make",
    ]) {
        return None;
    }
    // Extract alternatives from the player's own words. Qwen chooses the
    // delivery, but cannot supply a replacement for an unmentioned part.
    let first = old.split_whitespace().next()?;
    let sounds = [
        "whistle", "hum", "sing", "clap", "tap", "drum", "snap", "chant", "whisper", "click",
        "hiss", "sigh", "laugh", "chime", "stomp", "dance", "mime", "speak", "narrate", "count",
    ];
    let parts: Vec<_> = words
        .iter()
        .enumerate()
        .filter_map(|(i, w)| {
            let verb = sounds.iter().find(|s| w == **s)?;
            if *verb == first
                || (i > 0 && ["keep", "not", "no", "of"].contains(&words[i - 1].as_str()))
            {
                return None;
            }
            let mut cue = verb.to_string();
            if let Some(n) = words
                .get(i + 1)
                .filter(|w| ["twice", "once", "softly", "quietly"].contains(&w.as_str()))
            {
                cue.push(' ');
                cue.push_str(n);
            }
            Some(cue)
        })
        .collect();
    if parts.len() > 1
        || scene.present_helpers.iter().any(|n| {
            n.split_whitespace()
                .next()
                .is_some_and(|x| words.contains(&x.to_lowercase()))
        })
    {
        return None;
    }
    if text.starts_with("keep ") && revision(scene, draft).is_some() {
        return None;
    }
    let new_image = new_picture(scene, &text)
        .filter(|_| has(&["instead", "keep", "change", "replace", "rather"]));
    if new_image.is_none() && parts.is_empty() {
        return None;
    }
    if !has(&[
        "instead", "rather", "replace", "change", "keep", "switch", "actually",
    ]) && !text.contains("what if")
        && !text.contains("how about")
    {
        return None;
    }
    let changed = new_image.map(|part| format!("Watch {part}."));
    ask_again(
        scene,
        draft,
        parts.first().map_or(prior, String::as_str),
        changed.as_deref().unwrap_or(picture),
        generate,
    )
}
