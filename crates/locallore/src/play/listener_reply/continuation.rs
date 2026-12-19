//! A direct answer is speech. Neither the player's plans nor the listener's
//! follow-up constitute an agreement, disbursement or witnessed action.
use super::{connective, words_in};
use serde_json::json;

// Questions need an anchor from the new answer. Repeating the speaker's
// name or recycling the original subject does not advance the conversation.
fn new_detail(previous: &str, listener: &str) -> impl Fn(&String) -> bool {
    let prior = words_in(previous);
    let name = words_in(listener);
    move |word| {
        word.len() > 2
            && !connective(word)
            && !auxiliary(word)
            && !prior.contains(word)
            && !name.contains(word)
    }
}

// A trailing purpose or deadline is context for a placement, not
// necessarily the part the speaker needs to follow through on.
fn placement(words: &[String]) -> Option<&String> {
    let split = words
        .iter()
        .position(|w| matches!(w.as_str(), "so" | "before" | "until" | "while" | "after"))?;
    let head = &words[..split];
    head.windows(3).rev().find_map(|part| {
        (matches!(
            part[0].as_str(),
            "in" | "on" | "under" | "inside" | "beside" | "behind" | "above" | "around"
        ) && matches!(part[1].as_str(), "a" | "an" | "the" | "my" | "your"))
        .then(|| head.last())
        .flatten()
    })
}

pub(super) fn focus(previous: &str, listener: &str, answer: &str) -> Option<String> {
    let words = words_in(answer);
    let fresh = new_detail(previous, listener);
    if let Some(subject) = placement(&words).filter(|s| fresh(s)) {
        return Some(subject.clone());
    }
    words.into_iter().rev().find(fresh)
}

pub(super) fn prompt(answer: &str, subject: &str, repair: bool) -> String {
    if repair && placement(&words_in(answer)).is_some_and(|s| s == subject) {
        return format!("A visitor suggests: {answer} Ask for one detail needed for the suggested action. Use the word {subject}, start with Where. One question only.");
    }
    let answer = json!(answer);
    let subject = json!(subject);
    if repair {
        return format!("Your friend's idea: {answer}. You need a detail about {subject}. Use their words to ask one practical question starting with Which.");
    }
    format!(
        "They explain: {answer}. Ask them how. Use the word {subject}. Keep it to one brief question using their own words. Return JSON with reply."
    )
}

fn auxiliary(word: &str) -> bool {
    matches!(
        word,
        "can" | "could" | "will" | "should" | "does" | "i" | "help" | "think" | "important"
    )
}

pub(super) fn grammatical(word: &str, topic: &[String]) -> bool {
    auxiliary(word)
        || word
            .strip_suffix("ing")
            .is_some_and(|base| base.len() >= 4 && topic.iter().any(|w| w == base))
}

pub(super) fn advances(
    previous: &str,
    listener: &str,
    answer: &[String],
    generated: &[String],
) -> bool {
    let fresh = new_detail(previous, listener);
    generated
        .iter()
        .any(|word| fresh(word) && answer.contains(word))
}
