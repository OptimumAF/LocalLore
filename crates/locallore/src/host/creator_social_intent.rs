//! Candidate wording for an explicit request or a present demonstration.
//! The worker can select a candidate, but cannot supply its arguments or effects.
use super::{creator_effects, preview_dialogue, CreatorActionCandidate, Engine};
use crate::{engine::CreatorGameplayKind, story_authoring::words};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Learn,
    Demonstrate,
    Teach,
}

pub(super) enum SocialDraft {
    Candidate(CreatorActionCandidate),
    Unclear,
}

pub(super) fn grounded_reading(engine: &Engine, speaker: &str, draft: &str) -> Option<SocialDraft> {
    let draft = draft.trim();
    let question = draft.ends_with('?');
    let body = draft.strip_suffix(['.', '!', '?']).unwrap_or(draft);
    let input = words(body).collect::<Vec<_>>();
    // No reading of a disjunction may select one of its clauses on the
    // player's behalf. Preserve the draft when the first names a practice.
    if !body.starts_with(['"', '\'', '`', '\u{201c}', '\u{2018}', '(']) {
        if let Some(split) = input.iter().position(|word| word == "or") {
            let (reading, title) = parse(&input[..split], false)?;
            return (explicit_practice(&title) || available(engine, speaker, reading, &title))
                .then_some(SocialDraft::Unclear);
        }
    }
    if !body
        .chars()
        .all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '\u{2010}' | '\u{2011}'))
    {
        return None;
    }

    let (reading, title) = parse(&input, question)?;
    if !available(engine, speaker, reading, &title) {
        return (reading == Reading::Demonstrate || explicit_practice(&title))
            .then_some(SocialDraft::Unclear);
    }
    let text = render(reading, &title);
    Some(SocialDraft::Candidate(CreatorActionCandidate {
        label: text.clone(),
        text,
    }))
}

fn explicit_practice(title: &str) -> bool {
    title
        .split_whitespace()
        .any(|word| matches!(word, "technique" | "method" | "practice" | "drill"))
}

fn starts(input: &[String], prefix: &[&str]) -> bool {
    input.len() >= prefix.len()
        && input
            .iter()
            .zip(prefix)
            .all(|(word, prefix)| word == prefix)
}

fn parse(input: &[String], question: bool) -> Option<(Reading, String)> {
    let request = matches!(input.first()?.as_str(), "can" | "could" | "will" | "would")
        && starts(&input[1..], &["you"]);
    let polite = starts(input, &["please"]);
    let (reading, subject) = if request || polite {
        let command = if request { &input[2..] } else { &input[1..] };
        let prefix = [
            &["walk", "me", "through"][..],
            &["run", "me", "through"],
            &["take", "me", "through"],
            &["guide", "me", "through"],
        ]
        .into_iter()
        .find(|prefix| starts(command, prefix))?;
        (Reading::Learn, &command[prefix.len()..])
    } else if !question && starts(input, &["watch", "me", "demonstrate"]) {
        (Reading::Demonstrate, &input[3..])
    } else if !question && starts(input, &["i", "give", "you", "a", "demonstration", "of"]) {
        (Reading::Demonstrate, &input[6..])
    } else if !question && starts(input, &["i", "walk", "you", "through"]) {
        (Reading::Teach, &input[4..])
    } else {
        return None;
    };

    let subject = if starts(subject, &["the"]) {
        &subject[1..]
    } else {
        subject
    };
    if !(1..=8).contains(&subject.len())
        || subject.iter().any(|word| {
            matches!(
                word.as_str(),
                "a" | "an"
                    | "and"
                    | "or"
                    | "not"
                    | "never"
                    | "either"
                    | "then"
                    | "before"
                    | "after"
                    | "if"
                    | "unless"
                    | "could"
                    | "would"
                    | "should"
                    | "might"
                    | "will"
                    | "already"
                    | "previously"
                    | "yesterday"
                    | "instead"
                    | "too"
                    | "next"
                    | "only"
                    | "again"
                    | "but"
                    | "because"
                    | "while"
                    | "for"
                    | "to"
                    | "with"
                    | "you"
                    | "me"
                    | "i"
            )
        })
    {
        return None;
    }
    let title = subject.join(" ");
    (title.len() <= 100).then_some((reading, title))
}

fn render(reading: Reading, title: &str) -> String {
    match reading {
        Reading::Learn => format!("Teach me the {title}."),
        Reading::Demonstrate => format!("I demonstrate the {title} to you."),
        Reading::Teach => format!("I teach you the {title}."),
    }
}

fn available(engine: &Engine, speaker: &str, reading: Reading, title: &str) -> bool {
    let Some(actor) = engine.state().actors.get(speaker) else {
        return false;
    };
    let Some(preview) = preview_dialogue(engine, speaker, &render(reading, title)) else {
        return false;
    };
    if creator_effects(&preview).any(|event| {
        event.ending.is_some()
            || !event.notes.is_empty()
            || !event.stats.is_empty()
            || !event.scenes.is_empty()
    }) {
        return false;
    }
    let effects = creator_effects(&preview).flat_map(|event| &event.gameplay);
    let mut observed = false;
    for effect in effects {
        match effect.kind {
            CreatorGameplayKind::Learned if reading == Reading::Learn => {
                observed |= effect.detail == format!("Learned {title} from {}.", actor.name);
            }
            CreatorGameplayKind::Applied if reading == Reading::Demonstrate => {
                observed |= effect.detail.starts_with(&format!("Used {title} for "));
            }
            CreatorGameplayKind::Shared if reading == Reading::Teach => {
                observed |= effect
                    .detail
                    .starts_with(&format!("Showed {} how to use {title} for ", actor.name));
            }
            CreatorGameplayKind::GoalCompleted => {}
            // No incidental arrangement, legitimacy, or physical change may
            // come along with the rewording of a practice turn.
            _ => return false,
        }
    }
    observed
}

/// Offer only changes the engine could resolve at this branch head. A private
/// message is named by its witnessed author; the worker never supplies its contents.
pub(super) fn scene_choices(
    engine: &Engine,
    speaker: &str,
    draft: &str,
    input: &[String],
) -> Option<Vec<CreatorActionCandidate>> {
    let has = |terms: &[&str]| input.iter().any(|word| terms.contains(&word.as_str()));
    if draft.contains('?')
        || draft
            .trim_start()
            .starts_with(['"', '\'', '\u{201c}', '\u{2018}', '`', '('])
        || has(&[
            "if",
            "unless",
            "maybe",
            "might",
            "could",
            "would",
            "should",
            "tomorrow",
            "later",
            "will",
            "intend",
            "never",
            "not",
            "don't",
            "don",
            "didn",
            "won",
            "sign",
            "signed",
            "signature",
            "post",
            "public",
            "broadcast",
            "announce",
            "both",
            "instead",
            "without",
            "pretend",
            "imagine",
            "yesterday",
        ])
    {
        return None;
    }
    let slot = super::character_slot(engine, speaker)?;
    let counterpart = match slot {
        1 => 2,
        2 => 1,
        _ => return None,
    };
    let prefix = engine.seed().id.strip_prefix("world-")?;
    let other = &engine
        .state()
        .actors
        .get(&format!("a-{prefix}-{counterpart}"))?
        .name;
    let name_words: Vec<_> = words(other).collect();
    let names_other = !name_words.is_empty()
        && input
            .windows(name_words.len())
            .any(|span| span == name_words);
    let message = has(&[
        "message",
        "note",
        "words",
        "position",
        "answer",
        "reply",
        "response",
        "concerns",
        "side",
        "account",
        "letter",
        "statement",
        "version",
        "argument",
        "explained",
        "confided",
        "whispered",
        "asked",
        "wants",
        "argues",
    ]);
    let directive = input.first().is_some_and(|word| {
        [
            "please", "let", "let's", "time", "start", "take", "bring", "round", "gather", "walk",
            "lead", "get", "usher", "shepherd", "send", "go", "welcome", "show", "invite", "bring",
            "give", "you",
        ]
        .contains(&word.as_str())
    });
    let mut choices = Vec::new();
    let mut offer = |text: String, label: String, titles: &[&str]| {
        let Some(preview) = preview_dialogue(engine, speaker, &text) else {
            return;
        };
        let mut found = false;
        for event in creator_effects(&preview) {
            if event.ending.is_some()
                || !event.stats.is_empty()
                || !event.scenes.is_empty()
                || !event.notes.is_empty()
            {
                return;
            }
            for effect in &event.gameplay {
                if titles.contains(&effect.title.as_str()) {
                    found = true;
                } else if effect.kind != CreatorGameplayKind::GoalCompleted {
                    return;
                }
            }
        }
        if found {
            choices.push(CreatorActionCandidate { label, text });
        }
    };
    if message && (names_other || has(&["her", "his", "their"])) {
        offer(
            format!("I relay {other}'s message privately."),
            format!("Pass on {other}'s private message"),
            &["Position heard", "Private exchange completed"],
        );
    }
    if names_other
        && has(&[
            "okay", "ok", "fine", "happy", "willing", "blessing", "green", "yes", "agreed",
            "approved",
        ])
    {
        offer(
            format!("{other} approved the visit on the agreed terms."),
            format!("Relay {other}'s approval with the original conditions"),
            &["Visit agreed"],
        );
    }
    if directive
        && has(&[
            "group", "groups", "people", "visitors", "them", "waiting", "guests", "crowd",
            "everyone",
        ])
    {
        offer(
            "Please escort them now.".into(),
            "Start the escorted visit under the agreed conditions".into(),
            &["Visitors escorted", "Visit completed"],
        );
    }
    (!choices.is_empty()).then_some(choices)
}
