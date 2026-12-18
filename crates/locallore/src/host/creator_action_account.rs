//! Attribute a remembered physical action to the player's witnessed words.
//! This is evidence of their account, never proof of a new physical state.
use super::{noun_key, voice_keyword, words};

fn action(word: &str) -> Option<&'static str> {
    Some(match word {
        "put" | "puts" | "place" | "placed" | "lay" | "laid" | "rest" | "rested"
        | "set" => "place",
        "fold" | "folded" => "fold",
        "lift" | "lifted" | "raise" | "raised" => "lift",
        "lower" | "lowered" => "lower",
        "hold" | "held" => "hold",
        "turn" | "turned" => "turn",
        "move" | "moved" => "move",
        "slide" | "slid" => "slide",
        "arrange" | "arranged" => "arrange",
        "draw" | "drew" => "draw",
        "write" | "wrote" => "write",
        "pick" | "picked" => "pick",
        "carry" | "carried" => "carry",
        "take" | "took" => "take",
        "make" | "made" => "make",
        _ => return None,
    })
}

pub(super) struct ActionQuestion {
    verb: Option<&'static str>,
    anchors: Vec<String>,
}

impl ActionQuestion {
    pub(super) fn parse(input: &str) -> Option<Self> {
        let line = input.trim().strip_suffix('?')?;
        if line.contains(['?', '.', '!', ';', '"', '“', '”']) {
            return None;
        }
        let terms: Vec<_> = words(line).collect();
        let (verb, tail) = match terms.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
            ["what", "did", "i", verb, tail @ ..] => (Some(action(verb)?), tail.to_vec()),
            ["what", "did", "you", "see", "me", "do", tail @ ..] => (None, tail.to_vec()),
            _ => return None,
        };
        let anchors: Vec<_> = tail.into_iter()
            .filter(|word| voice_keyword(word) && action(word).is_none())
            .map(str::to_owned).collect();
        (!anchors.is_empty()).then_some(Self { verb, anchors })
    }

    pub(super) fn clause<'a>(&self, text: &'a str) -> Option<&'a str> {
        text.split_inclusive(['.', '!', '?']).map(str::trim).find(|clause| {
            if clause.is_empty() || clause.ends_with('?') || clause.chars().count() > 230
                || clause.contains(['"', '“', '”', ';']) {
                return false;
            }
            let terms: Vec<_> = words(clause).collect();
            let [actor, verb, ..] = terms.as_slice() else { return false; };
            actor == "i" && action(verb).is_some()
                && !terms.iter().any(|word| matches!(word.as_str(),
                    "if" | "would" | "could" | "might" | "will" | "not" | "never"
                    | "pretend" | "imagine" | "wish" | "hope" | "planned" | "plan"))
                && self.verb.is_none_or(|verb| terms.iter().any(|word| action(word) == Some(verb)))
                && self.anchors.iter().all(|anchor| terms.iter().any(|word| noun_key(word) == noun_key(anchor)))
        })
    }
}

pub(super) fn supports(source: &str, answer: &str) -> bool {
    let line = answer.to_lowercase();
    let Some(account) = [
        "you said ", "you told me ", "you described ", "you mentioned ",
        "i heard you say ", "i remember you saying ", "i remember you telling me ",
    ].into_iter().find_map(|prefix| line.strip_prefix(prefix)) else { return false; };
    if !answer.ends_with('.') || !account.starts_with("you ")
        || words(account).any(|word| matches!(word.as_str(), "i" | "me" | "my" | "we" | "our")) {
        return false;
    }
    let source: Vec<_> = words(source).collect();
    let answer: Vec<_> = words(answer).collect();
    // Permit tense and person changes, but no added object, actor or new deed.
    let common = "i you your my it the a an into on to with and in at of me heard remember saying said say told telling described describe mentioned that was were had have";
    let grounded = |word: &str| source.iter().any(|term| noun_key(term) == noun_key(word)
        || action(term).is_some_and(|verb| action(word) == Some(verb)));
    answer.iter().all(|word| common.split_whitespace().any(|known| known == word) || grounded(word))
        && answer.iter().any(|word| action(word).is_some() && grounded(word))
        && answer.iter().filter(|word| voice_keyword(word) && action(word).is_none() && grounded(word))
            .map(|word| noun_key(word)).collect::<std::collections::BTreeSet<_>>().len() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    const CLAIM: &str = "I fold my programme into a little star and rest it on the ticket. Shall we let the child choose where it goes?";
    #[test]
    fn retrospective_action_uses_only_the_player_clause() {
        for query in ["What did I lay on the ticket?", "What did you see me do with my programme?"] {
            let question = ActionQuestion::parse(query).unwrap();
            assert_eq!(question.clause(CLAIM), Some("I fold my programme into a little star and rest it on the ticket."));
            assert!(question.clause("I could put a sticker on the ticket.").is_none());
            assert!(question.clause("I told you to fold your programme.").is_none());
        }
        assert!(ActionQuestion::parse("What did you see on the ticket?").is_none());
        assert!(supports(CLAIM.split('.').next().unwrap(), "You said you folded your programme into a little star and placed it on the ticket."));
        assert!(!supports(CLAIM, "I placed a sticker on the ticket."));
        assert!(!supports(CLAIM, "You said I placed a star on the ticket."));
        assert!(!supports(CLAIM, "You said you placed a gift on the ticket."));
    }
}
