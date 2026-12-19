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

pub(super) fn focus(previous: &str, listener: &str, answer: &str) -> Option<String> {
    words_in(answer)
        .into_iter()
        .rev()
        .find(new_detail(previous, listener))
}

pub(super) fn prompt(answer: &str, subject: &str, repair: bool) -> String {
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
