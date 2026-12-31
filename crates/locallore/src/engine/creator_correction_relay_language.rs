//! Dialogue about the focused amendment. Only a direct request to a single
//! named recipient is eligible for delivery. The caller resolves the name.
use super::{questions::label, Engine};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Query {
    Relay(String),
    Delivered(String),
    Old(String),
    Still(String),
    Updated(String),
    Source,
    Hold,
}

impl Engine {
    /// Keep the player's wording and resolve this name against the cast.
    pub fn correction_relay_target(draft: &str) -> Option<String> {
        match parse(draft)? {
            Query::Relay(name) => Some(name),
            _ => None,
        }
    }

    /// Includes questions about people who needn't join the conversation.
    pub fn asks_about_correction_relay(draft: &str) -> bool {
        if parse(draft).is_some() {
            return true;
        }
        // Even a quoted, conditional or declined request must stay in the
        // current conversation. Letting the general address picker handle it
        // could reveal the draft to the person the player is discussing.
        let line = draft.to_lowercase();
        let words = line
            .split(|c: char| !c.is_alphabetic())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>();
        let mentions_edit = words.contains(&"correction")
            || words.contains(&"corrected")
            || words.windows(3).any(|w| w == ["what", "i", "changed"])
            || words
                .windows(4)
                .any(|w| w == ["what", "i", "just", "changed"]);
        const DELIVERY_WORDS: &[&str] = &[
            "tell",
            "told",
            "let",
            "pass",
            "passed",
            "share",
            "shared",
            "relay",
            "relayed",
            "repeat",
            "repeated",
            "explain",
            "explained",
            "give",
            "gave",
            "given",
            "show",
            "showed",
            "shown",
            "describe",
            "described",
            "report",
            "reported",
            "recount",
            "recounted",
        ];
        mentions_edit && words.iter().any(|word| DELIVERY_WORDS.contains(word))
    }
}

fn correction(topic: &str) -> bool {
    let head = ["my ", "the ", "that ", "this "]
        .iter()
        .find_map(|prefix| topic.strip_prefix(prefix))
        .unwrap_or(topic);
    matches!(
        head,
        "correction" | "corrected version" | "corrected account"
    ) || matches!(
        topic,
        "what i corrected" | "what i changed" | "what i just corrected" | "what i just changed"
    )
}

fn recipient(name: &str) -> Option<&str> {
    if name.split_whitespace().any(|word| {
        matches!(
            word,
            "me" | "you"
                | "who"
                | "she"
                | "he"
                | "they"
                | "her"
                | "him"
                | "them"
                | "us"
                | "everyone"
                | "anyone"
                | "nobody"
                | "someone"
                | "never"
                | "unless"
                | "please"
                | "then"
                | "maybe"
                | "now"
                | "when"
                | "too"
                | "first"
                | "next"
        )
    }) {
        return None;
    }
    label(name)
}

fn relay(q: &str) -> Option<Query> {
    let request = [
        "can you ",
        "could you ",
        "would you ",
        "will you ",
        "i want you to ",
    ]
    .iter()
    .find_map(|prefix| q.strip_prefix(prefix))
    .unwrap_or(q);
    let request = request.strip_prefix("please ").unwrap_or(request);
    let request = request
        .strip_suffix(", please")
        .or_else(|| request.strip_suffix(" please"))
        .unwrap_or(request);
    let held = ["don't ", "do not ", "never ", "not "]
        .iter()
        .find_map(|prefix| request.strip_prefix(prefix));
    let delivery = |name| {
        recipient(name).map(|name| {
            if held.is_some() {
                Query::Hold
            } else {
                Query::Relay(name.to_owned())
            }
        })
    };
    let request = held.unwrap_or(request);
    if let Some(rest) = request.strip_prefix("tell ") {
        for (index, _) in rest.match_indices(' ') {
            let topic = &rest[index + 1..];
            if correction(topic.strip_prefix("about ").unwrap_or(topic)) {
                return delivery(&rest[..index]);
            }
        }
    }
    if let Some(rest) = request.strip_prefix("let ") {
        let (name, topic) = rest.split_once(" know ")?;
        if correction(topic.strip_prefix("about ").unwrap_or(topic)) {
            return delivery(name);
        }
    }
    if let Some(rest) = request.strip_prefix("share ") {
        if let Some((topic, name)) = rest.split_once(" with ") {
            return correction(topic).then(|| delivery(name))?;
        }
    }
    let (action, name) = request.rsplit_once(" to ")?;
    let topic = [
        "pass on ",
        "pass along ",
        "pass ",
        "relay ",
        "share ",
        "repeat ",
        "explain ",
    ]
    .iter()
    .find_map(|prefix| action.strip_prefix(prefix))?;
    let topic = if action.starts_with("pass ") {
        topic
            .strip_suffix(" on")
            .or_else(|| topic.strip_suffix(" along"))
            .unwrap_or(topic)
    } else {
        topic
    };
    if correction(topic) {
        return delivery(name);
    }
    None
}

fn old_account(text: &str) -> bool {
    if matches!(
        text,
        "what i said before"
            | "what i said originally"
            | "what i first said"
            | "what i originally said"
    ) {
        return true;
    }
    let Some(version) = ["the ", "my ", "that ", "your "]
        .iter()
        .find_map(|prefix| text.strip_prefix(prefix))
    else {
        return false;
    };
    let Some((age, kind)) = version.split_once(' ') else {
        return false;
    };
    matches!(age, "old" | "original" | "earlier" | "first" | "previous")
        && matches!(kind, "story" | "account" | "version" | "report")
}

fn old_report(q: &str, question: bool) -> Option<Query> {
    let (subject, rest) = q.split_once(" still ")?;
    let asking = ["does ", "do ", "is ", "are "]
        .iter()
        .find_map(|prefix| subject.strip_prefix(prefix));
    let name = asking.unwrap_or(subject);
    if !matches!(name, "i" | "you") {
        recipient(name)?;
    }
    let topic = [
        "believe ",
        "believes ",
        "trust ",
        "trusts ",
        "buy ",
        "buys ",
        "going by ",
    ]
    .iter()
    .find_map(|prefix| rest.strip_prefix(prefix))?;
    if !old_account(topic) {
        return None;
    }
    if asking.is_some() || question {
        return Some(Query::Old(name.to_owned()));
    }
    Some(Query::Still(name.to_owned()))
}

// The player must explicitly attribute the change of mind. Hearing a
// correction, asking about it or wondering what might happen isn't assent.
fn updated_report(q: &str) -> Option<Query> {
    let (subject, topic) = [
        " believes ",
        " believe ",
        " trusts ",
        " trust ",
        " accepts ",
        " accept ",
    ]
    .iter()
    .find_map(|verb| q.split_once(verb))?;
    let (name, topic) = if let Some(name) = subject.strip_suffix(" now") {
        (name, topic)
    } else {
        (subject, topic.strip_suffix(" now")?)
    };
    if !correction(topic)
        || name.split_whitespace().any(|word| {
            word.ends_with("n't")
                || matches!(
                    word,
                    "does"
                        | "is"
                        | "are"
                        | "can"
                        | "will"
                        | "might"
                        | "may"
                        | "should"
                        | "no"
                        | "whether"
                        | "suppose"
                        | "perhaps"
                        | "still"
                        | "think"
                        | "guess"
                )
        })
    {
        return None;
    }
    Some(Query::Updated(recipient(name)?.to_owned()))
}

// A question about an earlier message must never be an instruction to send it.
fn past_delivery(q: &str) -> Option<Query> {
    let rest = q
        .strip_prefix("did you ")
        .or_else(|| q.strip_prefix("have you "))?;
    let (action, detail) = rest.split_once(' ')?;
    let request = match action {
        "tell" | "told" | "give" | "given" | "show" | "shown" => format!("tell {detail}"),
        "share" | "shared" => format!("share {detail}"),
        "pass" | "passed" | "describe" | "described" | "report" | "reported" | "recount"
        | "recounted" | "relay" | "relayed" => format!("pass {detail}"),
        _ => return None,
    };
    match relay(&request)? {
        Query::Relay(who) => Some(Query::Delivered(who)),
        _ => None,
    }
}

pub(super) fn parse(text: &str) -> Option<Query> {
    if text.len() > 512 || text.contains(['\n', '\r']) {
        return None;
    }
    let line = text
        .to_lowercase()
        .replace('’', "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let q = line.trim_end_matches(['?', '.', '!']).trim_end();
    if !line.contains('?') {
        if let Some(query) = updated_report(q) {
            return Some(query);
        }
    }
    if let Some(query) = old_report(q, line.contains('?')) {
        return Some(query);
    }
    if matches!(q, "who told you that" | "who passed it on to you")
        || [
            "who told you ",
            "who passed on ",
            "who relayed ",
            "did you hear ",
        ]
        .iter()
        .any(|prefix| {
            q.strip_prefix(prefix)
                .is_some_and(|topic| correction(topic.strip_prefix("about ").unwrap_or(topic)))
        })
    {
        return Some(Query::Source);
    }
    past_delivery(q).or_else(|| relay(q))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_delivery_request_returns_the_single_recipient() {
        for line in [
            "Tell Cleo what I corrected.",
            "Tell Cleo about my correction.",
            "Can you pass that correction on to Cleo?",
            "Could you please let Cleo know about the correction?",
            "Please pass along my correction to Cleo.",
            "Will you tell Cleo what I just changed, please?",
            "Share the corrected account with Cleo.",
            "Relay the corrected version to Cleo.",
        ] {
            assert_eq!(
                Engine::correction_relay_target(line).as_deref(),
                Some("cleo"),
                "{line}"
            );
            assert!(Engine::asks_about_correction_relay(line));
        }
        assert_eq!(
            Engine::correction_relay_target("  TELL  Val O’Neil what I corrected ! ").as_deref(),
            Some("val o'neil")
        );
    }

    #[test]
    fn asking_about_an_older_report_or_its_source_does_not_relay_it() {
        for (line, person) in [
            ("Does Cleo still believe the old story?", "cleo"),
            ("Does Fern Vale still trust my first account?", "fern vale"),
            ("Do you still believe the original version?", "you"),
            ("Do I still believe the old story?", "i"),
            ("Cleo still believes the old account?", "cleo"),
            ("Is Sol still going by what I said before?", "sol"),
        ] {
            assert_eq!(parse(line), Some(Query::Old(person.into())), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for line in [
            "Who told you about the correction?",
            "Who told you that?",
            "Did you hear my correction?",
            "Who passed on that correction?",
        ] {
            assert_eq!(parse(line), Some(Query::Source), "{line}");
            assert_eq!(Engine::correction_relay_target(line), None);
        }
    }

    #[test]
    fn a_report_of_an_old_belief_is_distinct_from_asking_about_it() {
        for (line, person) in [
            ("Cleo still believes the old story.", "cleo"),
            ("I still believe the original version.", "i"),
            ("Cleo Moss still trusts the first account.", "cleo moss"),
        ] {
            assert_eq!(parse(line), Some(Query::Still(person.into())), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
    }

    #[test]
    fn taking_the_correction_requires_explicit_and_unqualified_assent() {
        for (line, person) in [
            ("Cleo believes the correction now.", "cleo"),
            ("Cleo now believes the corrected version.", "cleo"),
            ("I believe the corrected version now.", "i"),
            ("I believe the correction now.", "i"),
            ("Cleo Moss now trusts the corrected account.", "cleo moss"),
            ("I now accept what I corrected.", "i"),
        ] {
            assert_eq!(parse(line), Some(Query::Updated(person.into())), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for line in [
            "Cleo believes the correction now?",
            "Cleo now believes the corrected version?!",
            "Does Cleo now believe the corrected version?",
            "Does Cleo believe the correction now",
            "I don't believe the correction now.",
            "Cleo doesn’t believe the correction now.",
            "Cleo never trusts the corrected account now.",
            "Cleo would believe the correction now.",
            "If Cleo now believes the corrected version.",
            "Cleo believes the correction now if Bo confirms it.",
            "Cleo heard the correction now.",
            "Cleo believes the correction to the second handoff now.",
            "Cleo now believes the corrected version and Bo agrees.",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }

    #[test]
    fn asking_about_past_delivery_keeps_the_recipient_out_of_the_draft() {
        for line in [
            "Did you give Cleo the corrected account?",
            "Did you show Cleo what I corrected?",
            "Did you describe the correction to Cleo?",
            "Did you report that correction to Cleo?",
            "Did you recount the corrected version to Cleo?",
            "Have you given Cleo the corrected account?",
            "Have you shown Cleo what I just changed?",
            "Have you described my correction to Cleo?",
            "Have you reported the correction to Cleo?",
            "Have you recounted the corrected version to Cleo?",
            "Did you pass my correction on to Cleo?",
            "Have you told Cleo about the correction?",
        ] {
            assert_eq!(parse(line), Some(Query::Delivered("cleo".into())), "{line}");
            assert!(Engine::asks_about_correction_relay(line), "{line}");
            assert_eq!(Engine::correction_relay_target(line), None, "{line}");
        }
        assert!(!Engine::asks_about_correction_relay(
            "Did you give Cleo the drawing?"
        ));
    }

    #[test]
    fn hold_back_drafts_even_when_a_delivery_verb_names_the_listener() {
        for line in [
            "Don't tell Cleo what I corrected.",
            "Could you not tell Cleo what I corrected?",
            "Please don’t pass my correction on to Cleo.",
        ] {
            assert_eq!(parse(line), Some(Query::Hold), "{line}");
        }
        assert!(!Engine::asks_about_correction_relay(
            "Tell Cleo I changed my mind."
        ));
        for line in [
            "Bo, tell Cleo what I corrected.",
            "Did you tell Cleo about my correction?",
            "She said “Tell Cleo what I corrected.”",
            "Could you tell Cleo what I changed if I agree?",
            "Should I pass the correction on to Cleo?",
            "Don't tell Cleo what I corrected.",
        ] {
            assert!(Engine::asks_about_correction_relay(line), "{line}");
            assert_eq!(Engine::correction_relay_target(line), None);
        }
    }

    #[test]
    fn keep_discussion_qualifications_and_compound_drafts_out_of_delivery() {
        for line in [
            "If I tell Cleo what I corrected, will that help?",
            "Should I tell Cleo about the correction?",
            "Tell Cleo and Bo what I corrected.",
            "Tell Cleo about the correction only if Bo is there.",
            "Pass my correction to Cleo unless Bo is nearby.",
            "Tell Cleo what I corrected, but keep the rest private.",
            "Tell Cleo about the first correction.",
            "Tell Cleo about the correction to the second handoff.",
            "Tell Cleo what I corrected. Give Bo the drawing.",
            "Tell Cleo\nwhat I corrected.",
            "Tell her about my correction.",
            "Share the drawing with Cleo.",
            "Does Cleo still believe the old story or the new one?",
            "Cleo no longer believes the first story.",
            "If Cleo still believes the old account.",
            "Cleo and Bo still believe the original report.",
            "Cleo still believes the original story unless I tell her.",
            "Who told you about the drawing?",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }
}
