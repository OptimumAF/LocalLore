//! A spoken performance can have several parts. A partner's part is an
//! invitation until they answer it. Never perform real work on their behalf.
use super::*;

#[path = "creator_recast.rs"]
mod recast;
pub(in super::super::super) use recast::{confirm, revise};

struct Duet<'a> {
    cue: &'a str,
    partner: Option<&'a str>,
    pickup: Option<&'a str>,
    image: &'a str,
}

fn offered(scene: &WayfindingScene) -> Option<(&str, &str)> {
    let (_, line) = scene.shared_improv.first()?;
    offer_parts(line)
}

fn offer_parts(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix(OFFER)?
        .strip_suffix('”')?
        .strip_prefix("I'll ")?
        .split_once(". ")
}

// Only a request for the actual performance can outrank an unfinished
// physical task. "Go ahead" by itself is not enough to choose this route.
pub(in super::super::super) fn performance(scene: &WayfindingScene, draft: &str) -> Option<String> {
    let (cue, picture) = offered(scene)?;
    let lower = draft.to_lowercase().replace('’', "'");
    let short = scene.speaker.split_whitespace().next()?.to_lowercase();
    let mut text = lower.trim().trim_end_matches(['.', '!', '?']);
    for prefix in ["go ahead", "please", short.as_str(), "please"] {
        if let Some(rest) = text
            .strip_prefix(prefix)
            .filter(|t| t.starts_with([' ', '.', ',', '!']))
        {
            text = rest.trim_start_matches([' ', '.', ',', '!']);
        }
    }
    if ![
        "let's hear it",
        "let me hear it",
        "let's hear that",
        "let's hear the line",
        "let's hear your line",
        "do the line",
        "say your line",
        "perform it",
        "give us the line",
        "try the line",
        "can we hear it",
        "let's hear you",
    ]
    .contains(&text)
    {
        return None;
    }
    Some(format!("{}… {picture}", sound(cue)))
}

fn sound(cue: &str) -> String {
    let quiet = cue.ends_with(", quietly at first");
    let cue = cue.strip_suffix(", quietly at first").unwrap_or(cue);
    let start = if let Some(number) = cue
        .strip_prefix("count down from ")
        .or_else(|| cue.strip_prefix("count to "))
    {
        let names = [
            "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        ];
        number
            .parse::<usize>()
            .ok()
            .or_else(|| names.iter().position(|n| *n == number).map(|i| i + 1))
            .filter(|n| (1..=10).contains(n))
            .map(|n| {
                let mut beats = names[..n].to_vec();
                if cue.starts_with("count down") {
                    beats.reverse();
                }
                upper_first(&beats.join(", "))
            })
    } else if cue == "whistle" || cue == "whistle twice" {
        Some(
            if cue.ends_with("twice") {
                "Whee-ee, whee-ee"
            } else {
                "Whee-ee"
            }
            .to_owned(),
        )
    } else if cue.starts_with("hum ") || cue == "hum" {
        Some(
            if quiet {
                "Mmm… softly, mmm"
            } else {
                "Mmm, mmm"
            }
            .to_owned(),
        )
    } else {
        None
    };
    start.unwrap_or_else(|| format!("I {cue}"))
}

fn revision<'a>(scene: &'a WayfindingScene, draft: &'a str) -> Option<Duet<'a>> {
    let (cue, _) = offered(scene)?;
    let lower = draft.to_ascii_lowercase();
    if !lower.starts_with("keep ") {
        return None;
    }
    let (i, join) = ["but have ", "but let ", "and have ", "and let "]
        .iter()
        .find_map(|j| lower.find(j).map(|i| (i, *j)))?;
    let kept = named_parties::tokens(&lower[5..i]);
    let words = named_parties::tokens(cue);
    if !kept
        .iter()
        .any(|w| w.len() > 2 && w != "the" && words.contains(w))
    {
        return None;
    }
    let rest = draft[i + join.len()..].trim_end_matches(['.', '!', '?']);
    let image = rest.strip_suffix(" instead").unwrap_or(rest);
    Some(Duet {
        cue,
        partner: None,
        pickup: None,
        image,
    })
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
    let (cue, partner, pickup, image) = if let Some(revised) = revision(scene, text) {
        (revised.cue, None, None, revised.image)
    } else {
        let (one, two) = if lower.starts_with("while ") {
            text[6..].split_once(',')?
        } else {
            [" while ", " as ", " and then ", " and let ", " and have "]
                .into_iter()
                .find_map(|join| {
                    lower
                        .find(join)
                        .map(|i| (&text[..i], &text[i + join.len()..]))
                })?
        };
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
        let (cue, image) = if lead(one).is_some() || strip(one, &["ask ", "invite "]).is_some() {
            (lead(one).unwrap_or(one), two)
        } else if let Some(cue) = lead(two) {
            (cue, one)
        } else {
            (lead(one).unwrap_or(one), two)
        };
        let cue = cue.trim_matches([',', ' ']);
        let cue = strip(cue, &["please "]).unwrap_or(cue);
        // A request can give the speaker their own part as well as
        // asking them to invite another person. Keep the two owners.
        let invitation = |s: &'a str| strip(s, &["ask ", "invite "]);
        let (pickup, cue) = if let Some((left, right)) = cue.split_once(" and ") {
            if invitation(right).is_some() {
                (Some(left.trim_end_matches(',')), right)
            } else if invitation(left).is_some() && lead(right).is_some() {
                (lead(right), left)
            } else {
                (None, cue)
            }
        } else {
            (None, cue)
        };
        let (partner, cue) = if let Some(request) = invitation(cue) {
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
        (cue, partner, pickup, image)
    };
    let mut words = named_parties::tokens(cue);
    if let Some(part) = pickup {
        if part.is_empty()
            || part.len() > 48
            || !part
                .chars()
                .all(|c| c.is_alphabetic() || c.is_ascii_digit() || c == ' ')
        {
            return None;
        }
        words.extend(named_parties::tokens(part));
    }
    let picture = named_parties::tokens(image);
    if cue.is_empty()
        || cue.len() > 65
        || image.len() > 100
        || picture.len() < 2
        || !cue
            .chars()
            .chain(image.chars())
            .all(|c| c.is_alphanumeric() || " -'’,".contains(c))
        || words.iter().chain(&picture).any(|w| {
            [
                "not", "don", "never", "stop", "without", "instead", "promise", "borrow", "give",
                "return", "lend", "spend", "sign", "take", "hand", "my", "me", "i", "we",
            ]
            .contains(&w.as_str())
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
    let fictional = [
        "story",
        "imagine",
        "imaginary",
        "pretend",
        "puppet",
        "scene",
        "make-believe",
    ]
    .iter()
    .any(|w| lower.split_whitespace().any(|s| s == *w));
    // Explicit fiction can introduce a completely new part. In an unmarked
    // practical scene require both a known subject and a performance cue.
    if !fictional
        && !(established
            && words.iter().any(|w| {
                [
                    "hum", "whistle", "count", "sing", "clap", "whisper", "narrate", "play",
                    "chant", "recite", "speak", "tap", "beat", "snap", "drum", "dance", "mime",
                    "voice",
                ]
                .contains(&w.as_str())
            }))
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
        pickup,
        image,
    })
}

// A pause retires the current cue for this audience. It is not evidence
// of an observation or withdrawal from a different, practical job.
fn pause(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (cue, _) = offered(scene)?;
    let normalized = draft.trim().to_lowercase().replace('’', "'");
    let start = normalized.split(['.', '!']).next()?.trim();
    let action = [
        "don't ",
        "do not ",
        "let's not ",
        "please don't ",
        "hold off on ",
        "wait before ",
    ]
    .iter()
    .find_map(|p| start.strip_prefix(p))?;
    if ![
        "perform",
        "perform it",
        "performing",
        "performing it",
        "say the line",
        "start the scene",
        "do the line",
        "try that line",
        "sing it",
        "perform that",
        "play it",
        "start yet",
        cue,
    ]
    .contains(&action)
        || normalized.contains('?')
        || normalized.contains(" instead")
        || normalized.contains(" but ")
    {
        return None;
    }
    let next = normalized
        .get(start.len()..)?
        .trim_matches(['.', '!', ' ', '\n']);
    if !next.is_empty() && !(next.ends_with(" for later") || next.ends_with(" can wait")) {
        return None;
    }
    choose_reply(
        scene,
        "The player paused your part. Leave the choice of what to do next open.",
        draft,
        &[
            "I'll hold off. You can bring the scene back whenever you like.",
            "All right. I'll leave that line for later.",
        ],
        generate,
    )
}

fn stage_name<'a>(scene: &WayfindingScene, who: &'a str) -> Option<&'a str> {
    let first = who.split_whitespace().next()?;
    let cast = scene.present_helpers.iter().chain([&scene.speaker]);
    if cast.clone().filter(|n| n.as_str() == who).count() != 1 {
        return None;
    }
    Some(
        if cast
            .filter(|n| n.split_whitespace().next() == Some(first))
            .count()
            > 1
        {
            who
        } else {
            first
        },
    )
}

fn plain_cue(cue: &str) -> &str {
    cue.strip_suffix(", quietly at first").unwrap_or(cue)
}

fn same_picture(picture: &str, setting: &str, speaker: &str) -> bool {
    let expected = picture
        .strip_prefix("I ")
        .map(|v| {
            format!(
                "let {} {v}",
                speaker.split_whitespace().next().unwrap_or(speaker)
            )
        })
        .unwrap_or_else(|| picture.to_owned());
    setting
        .trim_end_matches('.')
        .eq_ignore_ascii_case(&expected)
}

fn request_parts<'a>(line: &'a str, first: &str) -> Option<(&'a str, &'static str, &'a str)> {
    let request = line.strip_prefix(first)?.strip_prefix(", ")?;
    let question = request
        .strip_prefix("would you ")
        .or_else(|| request.strip_prefix("could you "))?;
    let body = question.split_once('?')?.0;
    [" while ", " when ", " as "]
        .into_iter()
        .filter_map(|sep| {
            body.split_once(sep)
                .map(|(part, scene)| (part, sep.trim(), scene))
        })
        .min_by_key(|(part, _, _)| part.len())
}

// Rehearse the pickup without accepting for the invited person. Both sides
// must have heard the request and the reply. Neither is a physical action.
fn count_in(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (who, response, revised) = scene.rehearsal.first()?;
    if !scene.co_listeners.contains(who) {
        return None;
    }
    let first = stage_name(scene, who)?;
    let (index, last) = scene
        .rehearsal
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, (actor, _, _))| actor == &scene.speaker)
        .map(|(idx, (_, line, _))| (idx, line))?;
    let pickup = last.strip_prefix("I'll ").and_then(|s| s.split_once(". "));
    let (original, link, picture) =
        request_parts(pickup.map_or(last.as_str(), |(_, line)| line), first)?;
    let (cue, accepted) = if let Some((part, image)) = offer_parts(response) {
        // A separate performance of the same sound is not an answer.
        // A revision must follow the listener's answer to this invitation.
        let part = plain_cue(part);
        let initial = if *revised {
            scene.rehearsal[1..index]
                .iter()
                .rev()
                .find(|(actor, _, _)| actor == who)?
                .1
                .as_str()
        } else {
            response
        };
        let (agreed, setting) = offer_parts(initial)?;
        if plain_cue(agreed) != original
            || !same_picture(picture, setting, &scene.speaker)
            || (*revised && part != original && image != setting)
        {
            return None;
        }
        (part, true)
    } else if response.starts_with("I'd rather listen first.")
        && response.ends_with(&format!("before I {original}?"))
    {
        (original, false)
    } else {
        return None;
    };
    let terms = named_parties::tokens(draft);
    let counting = pickup.is_some_and(|(part, _)| part.starts_with("count "))
        && (terms.ends_with(&["the".into(), "count".into()])
            || terms.ends_with(&["us".into(), "in".into()]) && terms.iter().any(|w| w == "count"));
    if !counting
        && !terms
            .iter()
            .any(|w| ["timing", "beat", "rhythm", "cue", "tempo"].contains(&w.as_str()))
        || !terms.iter().any(|w| {
            [
                "show",
                "give",
                "set",
                "demonstrate",
                "try",
                "offer",
                "play",
                "count",
                "start",
            ]
            .contains(&w.as_str())
        })
        || terms
            .iter()
            .any(|w| ["not", "don", "never", "stop", "instead"].contains(&w.as_str()))
    {
        return None;
    }
    let options = if accepted {
        let count = pickup.map_or_else(|| "One, two, three".to_owned(), |(part, _)| sound(part));
        [
            format!("{count}… {first}, that’s your cue to {cue}."),
            format!("Ready? {count}… {first}, over to you."),
        ]
    } else if let Some((part, _)) = pickup {
        let count = sound(part);
        [
            format!("{count}… {first}, would you {cue} {link} {picture}?"),
            format!("Slowly. {count}… {first}, could you {cue} {link} {picture}?"),
        ]
    } else {
        [
            format!("One, two, three… {first}, would you {cue} {link} {picture}?"),
            format!("Slowly. One… two… {first}, could you {cue} {link} {picture}?"),
        ]
    };
    choose_reply(
        scene,
        &format!(
            "Your partner asked: {}. Choose a tempo and try the pickup.",
            json!(response)
        ),
        draft,
        &[&options[0], &options[1]],
        generate,
    )
}

fn invited(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let first = stage_name(scene, &scene.speaker)?;
    let (who, line, timing, cue, image) = scene
        .rehearsal
        .iter()
        .take_while(|(name, _, _)| name != &scene.speaker)
        .find_map(|(who, line, _)| {
            let timing = line.rsplit_once("… ").map(|(_, s)| s);
            let proposal = line.strip_prefix("I'll ").and_then(|s| s.split_once(". "));
            let (cue, _, image) = request_parts(
                timing.or_else(|| proposal.map(|(_, s)| s)).unwrap_or(line),
                first,
            )?;
            Some((who, line, timing, cue, image))
        })?;
    let words = named_parties::tokens(draft);
    if !words.iter().any(|w| {
        [
            "part",
            "role",
            "join",
            "invitation",
            "offer",
            "sound",
            "cue",
            "try",
            "timing",
        ]
        .contains(&w.as_str())
            || cue.split_whitespace().any(|s| s == w)
    }) || words.iter().any(|w| {
        [
            "never", "don", "stop", "instead", "change", "without", "not",
        ]
        .contains(&w.as_str())
    }) {
        return None;
    }
    let name = stage_name(scene, who)?;
    let idea = image
        .strip_prefix("I ")
        .map(|v| format!("let {name} {v}"))
        .unwrap_or_else(|| image.to_owned());
    let options = [
        format!("{OFFER}I'll {cue}. {}.”", upper_first(&idea)),
        format!(
            "{OFFER}I'll {cue}, quietly at first. {}.”",
            upper_first(&idea)
        ),
        if timing.is_some() {
            format!("I hear the beat now. I'd rather sit this one out. Go on without me, {name}.")
        } else {
            format!("I'd rather listen first. Can {name} show me the timing before I {cue}?")
        },
    ];
    let raw=generate(Generation {
        role:Role::Director,
        prompt:format!("You are {}. {}. {} asked you: {} Player now says: {}. Is the player asking you about joining that act or your part? If so pick one reply as yourself. 0, 1, 2 = {}. Pick 3 for anything unrelated or a new direction.",scene.speaker,scene.disposition,who,json!(line),json!(draft),json!(options)),
        schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"enum":[0,1,2,3]}},"required":["reply"]})),max_tokens:18,
    }).ok()?;
    let pick = serde_json::from_str::<Value>(&raw).ok()?["reply"].as_u64()?;
    wire(draft, options.get(pick as usize)?)
}

pub(in super::super::super) fn play(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    if let Some(reply) = pause(scene, draft, generate)
        .or_else(|| count_in(scene, draft, generate))
        .or_else(|| invited(scene, draft, generate))
    {
        return Some(reply);
    }
    let Duet {
        cue,
        partner,
        pickup,
        image,
    } = direction(scene, draft)?;
    let name = partner.and_then(|p| stage_name(scene, p));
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
        let pickup = pickup
            .map(|part| format!("I'll {part}. "))
            .unwrap_or_default();
        let options = if partner.is_some_and(|p| scene.co_listeners.iter().any(|n| n == p)) {
            [
                format!("{pickup}{name}, would you {cue} while {part}?"),
                format!("{pickup}{name}, could you {cue} while {part}? It's your call."),
            ]
        } else {
            [
                format!("{pickup}{name} can't hear us. Shall we ask them to {cue} while {part}?"),
                format!("{pickup}I'd ask {name} to {cue} while {part}. Shall we bring them in?"),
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
    let start = if revision(scene, draft).is_some() {
        format!("I'll {cue}. Watch {image}")
    } else {
        format!("I'll {cue}. {}", upper_first(image))
    };
    // The two given beats are fixed. The performer supplies a new image
    // rather than regenerating the instructions and dropping one of them.
    for prompt in ["What happens next?", "Add a surprising sound or movement."] {
        let raw=generate(Generation{
            role:Role::Narrator,
            prompt:format!("You're {}. {}. You are improvising a short story. Your line so far is {}. {prompt} Finish the sentence with one fresh detail in six words. Do not repeat the setup.",scene.speaker,scene.disposition,json!(format!("{start}, "))),
            schema:Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":"^(and |as |with |until |leaving |sending |making |like )[a-zA-Z, -]{7,56}[.!]$"}},"required":["reply"]})),max_tokens:59
        }).ok()?;
        if let Some(line) = spoken_line(&raw, draft, scene).filter(|s| {
            s.chars().count() < 65
                && !scene.assigns_self_as_other(s)
                && !s.to_lowercase().contains(&cue)
        }) {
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
