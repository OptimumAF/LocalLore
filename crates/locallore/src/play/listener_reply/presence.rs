//! Joint presence is separate from the recent exchange window. A question
//! about the current scene is not a request to recite a past handover.
use super::{words_in, Engine, ListenerQuestionV1};

pub(super) struct Here {
    place: String,
    view: bool,
}

/// Call only on the exact staged direct exchange, including at replay. The
/// history digest binds the head. Reveal no bystanders, exits or place lore.
pub(super) fn current(
    engine: &Engine,
    listener: &str,
    question: &ListenerQuestionV1<'_>,
) -> Option<Here> {
    if question.reply_to.is_some() {
        return None;
    }
    let topic = words_in(question.player_words());
    let has = |word: &str| topic.iter().any(|w| w == word);
    let view = has("here") && has("see") && has("you") && (has("what") || has("who"));
    let location = has("where") && has("are") && has("we");
    // A named object, a future plan or a second clause needs its own evidence.
    let name = words_in(question.listener_name());
    let plain = "what who can do you see here from around right now where are we standing exactly";
    if !(view || location)
        || topic
            .iter()
            .any(|w| !name.contains(w) && !plain.split_ascii_whitespace().any(|s| s == w))
    {
        return None;
    }
    let actors = &engine.state().actors;
    let player = actors.get(&engine.seed().player)?;
    let speaker = actors.get(listener)?;
    if !player.alive || !speaker.alive || player.location != speaker.location {
        return None;
    }
    let place = player.location.replace(['-', '_'], " ");
    (!place.is_empty() && place.chars().all(|c| c.is_alphanumeric() || c == ' '))
        .then_some(Here { place, view })
}

impl Here {
    pub(super) fn prompt(&self, question: &str, repair: bool) -> String {
        let place = &self.place;
        if self.view && !repair {
            format!("A visitor asks {}. Describe what is visible now. Location: the {place}. Observer: I. Visible person: you. Use see and the location in one short sentence. No other details. Return JSON with reply.", serde_json::json!(question))
        } else {
            format!("State where we are together. Location: the {place}. One short sentence starting with We. No details.")
        }
    }

    pub(super) fn supports(&self, line: &str) -> bool {
        let Some(body) = line.strip_suffix('.') else {
            return false;
        };
        if line.len() > 240
            || body.trim() != body
            || body
                .chars()
                .any(|c| !c.is_alphanumeric() && !matches!(c, ' ' | '\'' | '’' | '-'))
        {
            return false;
        }
        let words = words_in(body);
        let place = words_in(&self.place);
        if place.is_empty() {
            return false;
        }
        // One observation, never an exhaustive claim about who is present.
        let sight = |subject: &[&str]| {
            self.view && matches!(subject, ["i", "can", "see", "you"] | ["i", "see", "you"])
        };
        let Some(prefix) = words.strip_suffix(place.as_slice()) else {
            let parts: Vec<_> = words.iter().map(String::as_str).collect();
            return sight(match parts.as_slice() {
                [subject @ .., "around" | "right", "here"] | [subject @ .., "here"] => subject,
                subject => subject,
            });
        };
        let parts: Vec<_> = prefix.iter().map(String::as_str).collect();
        let parts = parts.strip_suffix(&["the"]).unwrap_or(&parts);
        let Some((preposition, subject)) = parts.split_last() else {
            return false;
        };
        if !matches!(*preposition, "at" | "on" | "in") {
            return false;
        }
        let subject = subject.strip_suffix(&["here"]).unwrap_or(subject);
        let subject = subject.strip_suffix(&["together"]).unwrap_or(subject);
        matches!(
            subject,
            ["we", "are"] | ["we're"] | ["we’re"] | ["you", "and", "i", "are"]
        ) || sight(subject)
    }
}
