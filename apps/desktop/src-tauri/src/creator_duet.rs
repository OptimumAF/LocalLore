//! A spoken performance can have several parts. A partner's part is an
//! invitation until they answer it. Never perform real work on their behalf.
use super::*;

struct Duet<'a> {
    cue: &'a str,
    partner: Option<&'a str>,
    image: &'a str,
}

fn direction<'a>(scene: &'a WayfindingScene, draft: &'a str) -> Option<Duet<'a>> {
    let speaker = scene.speaker.split_whitespace().next()?;
    let text = draft
        .split_once(',')
        .filter(|(name, _)| {
            name.trim().eq_ignore_ascii_case(speaker)
                || name.trim().eq_ignore_ascii_case(&scene.speaker)
        })
        .map_or(draft, |(_, tail)| tail.trim());
    let text = text.trim_end_matches(['?', '!', '.']);
    let text = text
        .split_once(". ")
        .filter(|(_, tail)| {
            matches!(
                tail.to_lowercase().as_str(),
                "can we try that" | "could we try that" | "how about it" | "what do you think"
            )
        })
        .map_or(text, |(first, _)| first);
    if text.contains(['?', '!', '.', ';', '"', '“', '”']) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let (one, two) = [" while ", " as ", " and then ", " and let ", " and have "]
        .into_iter()
        .find_map(|join| {
            lower
                .find(join)
                .map(|i| (&text[..i], &text[i + join.len()..]))
        })?;
    let strip = |s: &'a str, prefixes: &[&str]| {
        prefixes.iter().find_map(|p| {
            s.get(..p.len())
                .filter(|v| v.eq_ignore_ascii_case(p))
                .map(|_| s[p.len()..].trim())
        })
    };
    let lead = |clause: &'a str| {
        strip(
            clause.trim_matches([',', ' ']),
            &[
                "could you ",
                "would you ",
                "can you ",
                "will you ",
                "please ",
                "you ",
            ],
        )
    };
    let (cue, image) = if let Some(cue) = lead(two) {
        (cue, one)
    } else {
        (lead(one).unwrap_or(one), two)
    };
    let cue = cue.trim_matches([',', ' ']);
    let (partner, cue) = if let Some(request) = strip(cue, &["ask ", "invite "]) {
        let (who, action) = request.split_once(" to ")?;
        let mut matches = scene.present_helpers.iter().filter(|name| {
            name.eq_ignore_ascii_case(who)
                || name
                    .split_whitespace()
                    .next()
                    .is_some_and(|n| n.eq_ignore_ascii_case(who))
        });
        let name = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        (Some(name.as_str()), action)
    } else {
        (None, cue)
    };
    let image = image.trim_matches([',', ' ']);
    let image = strip(image, &["let ", "imagine ", "pretend "]).unwrap_or(image);
    let image = [
        " in our story",
        " in the story",
        " in our scene",
        " in the scene",
    ]
    .iter()
    .find_map(|tail| image.strip_suffix(tail))
    .unwrap_or(image);
    let words = named_parties::tokens(cue);
    let picture = named_parties::tokens(image);
    if cue.is_empty()
        || cue.len() > 65
        || image.len() > 100
        || picture.len() < 2
        || !cue
            .chars()
            .chain(image.chars())
            .all(|c| c.is_alphanumeric() || " -'’,".contains(c))
        || !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "hum"
                    | "whistle"
                    | "count"
                    | "sing"
                    | "clap"
                    | "whisper"
                    | "narrate"
                    | "play"
                    | "chant"
                    | "recite"
                    | "speak"
                    | "tap"
                    | "beat"
                    | "snap"
                    | "drum"
                    | "dance"
                    | "mime"
                    | "voice"
            )
        })
        || words.iter().chain(&picture).any(|w| {
            matches!(
                w.as_str(),
                "not"
                    | "don"
                    | "never"
                    | "stop"
                    | "without"
                    | "instead"
                    | "promise"
                    | "borrow"
                    | "give"
                    | "return"
                    | "lend"
                    | "spend"
                    | "sign"
                    | "take"
                    | "hand"
                    | "my"
                    | "me"
                    | "i"
                    | "we"
            )
        })
    {
        return None;
    }
    // Bind imaginary actions to objects shared by this audience or to
    // an explicitly invented scene. Never cast another resident by proxy.
    let established = scene
        .opening_evidence
        .iter()
        .map(String::as_str)
        .chain(scene.shared_improv.first().map(|(_, line)| line.as_str()))
        .any(|s| {
            named_parties::tokens(s).iter().any(|w| {
                w.len() > 2
                    && picture.contains(w)
                    && !matches!(
                        w.as_str(),
                        "the" | "and" | "you" | "our" | "her" | "his" | "its"
                    )
            })
        });
    if !established
        && ![
            "story",
            "imagine",
            "imaginary",
            "pretend",
            "puppet",
            "scene",
            "make-believe",
        ]
        .iter()
        .any(|w| lower.contains(w))
    {
        return None;
    }
    if scene
        .present_helpers
        .iter()
        .chain([&scene.speaker])
        .any(|n| {
            n.split_whitespace().next().is_some_and(|name| {
                picture.contains(&name.to_lowercase()) || words.contains(&name.to_lowercase())
            })
        })
    {
        return None;
    }
    Some(Duet {
        cue,
        partner,
        image,
    })
}

pub(super) fn play(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let Duet {
        cue,
        partner,
        image,
    } = direction(scene, draft)?;
    let name = partner.and_then(|p| p.split_whitespace().next());
    let role = partner.unwrap_or(&scene.speaker);
    let raw=generate(Generation{
        role:Role::Director,
        prompt:format!("Player: {}. Is this a proposed creative performance? {} supplies the sound or role {}. The staged image is {}. Pick play for acting, music or an invented story. Pick other for ordinary work, instructions about real people, past events, changes of location or inspection.",json!(draft),role,json!(cue),json!(image)),
        schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":["play","other"]}},"required":["kind"]})),max_tokens:18,
    }).ok()?;
    if serde_json::from_str::<Value>(&raw).ok()?["kind"] != "play" {
        return None;
    }
    let context = format!(
        "Player: {}. Discuss this performance as yourself. Do not decide for anyone else.",
        json!(draft)
    );
    if let Some(name) = name {
        let part = image
            .strip_prefix("you ")
            .map(|s| format!("I {s}"))
            .unwrap_or_else(|| image.to_owned());
        let options = if partner.is_some_and(|p| scene.co_listeners.iter().any(|n| n == p)) {
            [
                format!("{name}, would you {cue} while {part}?"),
                format!("{name}, could you {cue} while {part}? It's your call."),
            ]
        } else {
            [
                format!("{name} can't hear us. Shall we ask them to {cue} while {part}?"),
                format!("I'd ask {name} to {cue} while {part}. Shall we bring them in?"),
            ]
        };
        return choose_reply(
            scene,
            &context,
            draft,
            &[&options[0], &options[1]],
            generate,
        );
    }
    if image.starts_with("you ") {
        return None;
    }
    let cue = cue.to_lowercase();
    let start = format!("I'll {cue}. {}", upper_first(image));
    // The two given beats are fixed. The performer supplies a new image
    // rather than regenerating the instructions and dropping one of them.
    for prompt in ["What happens next?", "Add a surprising sound or movement."] {
        let raw=generate(Generation{
            role:Role::Narrator,
            prompt:format!("You're {}. {}. You are improvising a short story. Your line so far is {}. {prompt} Finish the sentence with one fresh detail in six words. Do not repeat the setup.",scene.speaker,scene.disposition,json!(format!("{start}, "))),
            schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":"^(and |as |with |until |leaving |sending |making |like )[a-zA-Z,'’ -]{7,66}[.!]$"}},"required":["reply"]})),max_tokens:59
        }).ok()?;
        if let Some(line) = spoken_line(&raw, draft, scene)
            .filter(|s| s.chars().count() < 70 && !scene.assigns_self_as_other(s))
        {
            let take = format!("{start}, {line}");
            if take.len() <= 235 {
                return wire(draft, &format!("{OFFER}{take}”"));
            }
        }
    }
    choose_reply(
        scene,
        &context,
        draft,
        &[
            &format!("{OFFER}{start}.”"),
            &format!("I could {cue} while {image}. When should I come in?"),
        ],
        generate,
    )
}

fn upper_first(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().unwrap().to_uppercase().chain(chars).collect()
}
