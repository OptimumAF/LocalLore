//! Attributed statements about an item. Reporting a handoff is dialogue.
//! The source of a claim can differ from everyone involved in the action.
use super::account_language::{self, person};
use super::{ObjectClaim, ObjectFact};

fn normalize(text: &str) -> Option<String> {
    if text.len() > 512 || text.contains(['\n', '\r']) {
        return None;
    }
    let lower = text
        .to_lowercase()
        .replace('’', "'")
        .replace(['“', '”'], "\"");
    Some(lower.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn item(words: &str, previous: Option<&ObjectClaim>) -> Option<String> {
    if words == "it" {
        return Some(previous?.object.clone());
    }
    let object = ["the ", "a ", "an "]
        .iter()
        .find_map(|article| words.strip_prefix(article))
        .unwrap_or(words);
    if object.is_empty() || object.split_whitespace().count() > 4 {
        return None;
    }
    // A second instruction or a qualification must never become part of a noun.
    const BOUNDARIES: &[&str] = &[
        "a",
        "an",
        "the",
        "no",
        "it",
        "that",
        "this",
        "all",
        "some",
        "one",
        "she",
        "he",
        "him",
        "her",
        "hers",
        "his",
        "they",
        "them",
        "their",
        "ours",
        "we",
        "you",
        "me",
        "i",
        "my",
        "your",
        "mine",
        "us",
        "to",
        "from",
        "at",
        "by",
        "for",
        "in",
        "with",
        "on",
        "of",
        "back",
        "but",
        "and",
        "or",
        "then",
        "if",
        "unless",
        "maybe",
        "probably",
        "yet",
        "is",
        "was",
        "had",
        "has",
        "might",
        "could",
        "will",
        "would",
        "did",
        "before",
        "after",
        "when",
        "never",
        "not",
        "instead",
        "again",
        "too",
        "now",
        "yesterday",
        "today",
        "first",
        "later",
        "already",
        "please",
        "give",
        "gave",
        "pass",
        "hand",
        "says",
        "said",
        "do",
        "take",
        "turn",
        "left",
        "right",
        "clockwise",
        "counterclockwise",
        "toward",
        "towards",
        "away",
        "here",
        "there",
        "while",
        "where",
        "who",
        "which",
        "because",
        "since",
        "until",
        "whether",
        "without",
        "only",
        "also",
        "just",
        "open",
        "close",
        "rotate",
        "get",
        "go",
        "so",
        "somebody",
        "someone",
    ];
    for word in object.split_whitespace() {
        if !word.chars().next()?.is_alphabetic()
            || !word.chars().all(|c| c.is_alphanumeric() || c == '-')
            || BOUNDARIES.contains(&word)
        {
            return None;
        }
    }
    Some(object.to_owned())
}

// First person shifts only inside an explicit direct quote. A third-person
// pronoun in an indirect report refers to the named source. In a preference
// there is no attributed speaker to supply that referent.
struct Context<'a> {
    listener: &'a str,
    names: &'a [&'a str],
    teller: Option<&'a str>,
    quoted: bool,
    previous: Option<&'a ObjectClaim>,
}

impl Context<'_> {
    fn participant(&self, text: &str) -> Option<String> {
        let name = match text {
            "i" | "me" | "my" | "mine" if self.quoted => self.teller?,
            "i" | "me" | "my" | "mine" => "you",
            "you" | "your" | "yours" if self.quoted => return None,
            "you" | "your" | "yours" => self.listener,
            "she" | "he" | "they" | "him" | "her" | "them" | "his" | "hers" | "theirs"
            | "their"
                if !self.quoted =>
            {
                self.teller?
            }
            _ => person(
                text.strip_suffix("'s").unwrap_or(text),
                self.listener,
                self.names,
            )?,
        };
        Some(name.to_owned())
    }

    fn transfer(&self, from: &str, rest: &str) -> Option<(String, ObjectFact)> {
        let (object, recipient) = if let Some((object, to)) = rest.split_once(" to ") {
            (object, self.participant(to)?)
        } else {
            // "gave Bo Wren the drawing" and "gave her the drawing".
            rest.rmatch_indices(' ')
                .find_map(|(n, _)| Some((&rest[n + 1..], self.participant(&rest[..n])?)))?
        };
        self.handoff(self.participant(from)?, recipient, object)
    }

    fn handoff(&self, from: String, to: String, object: &str) -> Option<(String, ObjectFact)> {
        if from == to {
            return None;
        }
        Some((
            item(object, self.previous)?,
            ObjectFact::Transfer { from, to },
        ))
    }

    fn fact(&self, text: &str) -> Option<(String, ObjectFact)> {
        for verb in [
            " gave ",
            " handed over ",
            " handed ",
            " passed ",
            " lent ",
            " loaned ",
            " returned ",
            " sent ",
            " delivered ",
            " transferred ",
        ] {
            if let Some((from, rest)) = text.split_once(verb) {
                return self.transfer(from, rest);
            }
        }
        // Reverse the grammatical subject for "Bo got the drawing from Cleo".
        // Taking something unilaterally is handled separately as an action.
        for verb in [" received ", " got ", " accepted ", " borrowed "] {
            if let Some((to, rest)) = text.split_once(verb) {
                let (object, from) = rest.split_once(" from ")?;
                return self.handoff(self.participant(from)?, self.participant(to)?, object);
            }
        }
        if let Some((what, owner)) = text.split_once(" belongs to ") {
            return Some((
                item(what, self.previous)?,
                ObjectFact::Owner(self.participant(owner)?),
            ));
        }
        if let Some((what, owner)) = text.split_once(" is ").or_else(|| text.split_once("'s ")) {
            if matches!(owner, "mine" | "yours" | "hers" | "his" | "theirs")
                || owner.ends_with("'s")
            {
                return Some((
                    item(what, self.previous)?,
                    ObjectFact::Owner(self.participant(owner)?),
                ));
            }
            if let Some(holder) = owner.strip_prefix("with ") {
                return Some((
                    item(what, self.previous)?,
                    ObjectFact::Holder(self.participant(holder)?),
                ));
            }
        }
        for (verb, kind) in [
            (" owns ", ObjectFact::Owner as fn(String) -> ObjectFact),
            (" own ", ObjectFact::Owner),
            (" has ", ObjectFact::Holder),
            (" have ", ObjectFact::Holder),
            (" holds ", ObjectFact::Holder),
            (" is holding ", ObjectFact::Holder),
            (" is carrying ", ObjectFact::Holder),
            (" is keeping ", ObjectFact::Holder),
            (" is the owner of ", ObjectFact::Owner),
        ] {
            if let Some((who, what)) = text.split_once(verb) {
                return Some((item(what, self.previous)?, kind(self.participant(who)?)));
            }
        }
        let (who, verb, what) = text.match_indices(' ').find_map(|(n, _)| {
            let action = &text[n + 1..];
            let (verb, what) = action.split_once(' ')?;
            let (verb, what) = match verb {
                "picked" => ("picked up", what.strip_prefix("up ")?),
                "put" => ("put down", what.strip_prefix("down ")?),
                "rotated" => ("turned", what),
                "examined" => ("inspected", what),
                "fixed" => ("repaired", what),
                "hid" | "moved" | "took" | "made" | "dropped" | "opened" | "closed" | "stole"
                | "found" | "lost" | "broke" | "tore" | "drew" | "wrote" | "signed" | "swapped"
                | "damaged" | "cut" | "created" | "copied" | "painted" | "grabbed" | "removed"
                | "folded" | "turned" | "inspected" | "lifted" | "repaired" => (verb, what),
                _ => return None,
            };
            Some((&text[..n], verb, what))
        })?;
        Some((
            item(what, self.previous)?,
            ObjectFact::Action {
                actor: self.participant(who)?,
                verb: verb.into(),
            },
        ))
    }
}

fn attribution(text: &str) -> Option<(&str, &str)> {
    if let Some(rest) = text.strip_prefix("according to ") {
        return rest.split_once(", ");
    }
    if let Some(rest) = text.strip_prefix("i heard ") {
        return rest.split_once(" say ");
    }
    [
        " told me ",
        " says ",
        " said ",
        " claims ",
        " claimed ",
        " insists ",
        " insisted ",
        " reports ",
        " reported ",
        " swears ",
        " swore ",
        " told us ",
    ]
    .iter()
    .find_map(|verb| {
        let (who, what) = text.split_once(verb.trim_end())?;
        Some((
            who,
            what.strip_prefix(", ").or_else(|| what.strip_prefix(' '))?,
        ))
    })
}

fn report(
    text: &str,
    speaker: &str,
    names: &[&str],
    previous: Option<&ObjectClaim>,
) -> Option<ObjectClaim> {
    let (source, words) = attribution(text.trim_end_matches([',', ';', '.', '!']))?;
    let teller = person(source, speaker, names)?;
    let words = words.strip_prefix("that ").unwrap_or(words);
    let quotation = words
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| words.strip_prefix('\'')?.strip_suffix('\''));
    let context = Context {
        listener: speaker,
        names,
        teller: Some(teller),
        quoted: quotation.is_some(),
        previous,
    };
    let (object, fact) =
        context.fact(quotation.unwrap_or(words).trim_end_matches(['.', '!', ',']))?;
    Some(ObjectClaim {
        teller: teller.into(),
        object,
        fact,
    })
}

fn statements<'a>(body: &'a str, speaker: &str, names: &[&str]) -> Option<&'a str> {
    let mut words = body.trim_end_matches(['.', '!']);
    if let Some((address, tail)) = words.split_once(", ") {
        if person(address, speaker, names) == Some(speaker) {
            words = tail;
        }
    }
    if words.ends_with('?') {
        let (reports, _) = [". ", "; ", ", ", " — "]
            .iter()
            .filter_map(|sep| words.rsplit_once(sep))
            .chain(
                words
                    .find("\" ")
                    .map(|n| (&words[..n + 1], &words[n + 2..])),
            )
            .find(|(_, ask)| {
                matches!(
                    account_language::parse(ask, speaker, names),
                    Some(account_language::Intent::Compare)
                )
            })?;
        words = reports;
    }
    (!words.contains('?')).then_some(words)
}

pub(super) fn parse(text: &str, speaker: &str, names: &[&str]) -> Option<Vec<ObjectClaim>> {
    let line = normalize(text)?;
    let words = statements(&line, speaker, names)?;
    let pair = [
        " but ",
        " whereas ",
        " while ",
        " and ",
        "; ",
        ". ",
        ", ",
        " — ",
    ]
    .iter()
    .filter_map(|sep| words.split_once(sep))
    .chain(
        words
            .find("\" ")
            .map(|n| (&words[..n + 1], &words[n + 2..])),
    )
    .find_map(|(a, b)| {
        let first = report(a, speaker, names, None)?;
        let second = report(b, speaker, names, Some(&first))?;
        Some(vec![first, second])
    });
    pair.or_else(|| Some(vec![report(words, speaker, names, None)?]))
}

pub(super) fn followup(
    text: &str,
    speaker: &str,
    names: &[&str],
    previous: &ObjectClaim,
) -> Option<ObjectClaim> {
    let line = normalize(text)?;
    let words = statements(&line, speaker, names)?;
    if report(words, speaker, names, None).is_some() {
        return None;
    }
    report(words, speaker, names, Some(previous))
}

pub(super) fn preference(
    text: &str,
    speaker: &str,
    names: &[&str],
    previous: &ObjectClaim,
) -> Option<ObjectFact> {
    let line = normalize(text)?;
    let words = line.trim_end_matches(['.', '!']);
    let choice = [
        "i think ",
        "i believe ",
        "i reckon ",
        "i'm convinced ",
        "i'm pretty sure ",
        "i am convinced ",
        "i'm sure ",
    ]
    .iter()
    .find_map(|lead| words.strip_prefix(lead))?;
    let context = Context {
        listener: speaker,
        names,
        teller: None,
        quoted: false,
        previous: Some(previous),
    };
    let (object, fact) = context.fact(choice.strip_prefix("that ").unwrap_or(choice))?;
    (object == previous.object).then_some(fact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ObjectFact::*;

    const NAMES: &[&str] = &["Cleo Moss", "Bo Wren", "Eli Fen", "Pip Arden"];
    const CLEO: &str = "Cleo Moss";
    const BO: &str = "Bo Wren";
    const ELI: &str = "Eli Fen";

    fn read(line: &str) -> Vec<ObjectClaim> {
        parse(line, BO, NAMES).unwrap_or_else(|| panic!("unparsed {line}"))
    }

    #[test]
    fn transfer_preserves_teller_and_both_participants() {
        let claims=read("Cleo says she handed the drawing to Bo, but Eli says Cleo gave it to him. Who should I believe?");
        assert_eq!(claims.len(), 2);
        assert_eq!(claims[0].teller, CLEO);
        assert_eq!(
            claims[0].fact,
            Transfer {
                from: CLEO.into(),
                to: BO.into()
            }
        );
        assert_eq!(claims[1].teller, ELI);
        assert_eq!(
            claims[1].fact,
            Transfer {
                from: CLEO.into(),
                to: ELI.into()
            }
        );
        assert_eq!(claims[1].object, "drawing");
        for text in [
            "Cleo told me Bo gave her the drawing.",
            "Cleo said, “Bo handed me the drawing.”",
            "According to Cleo, you gave Cleo Moss the drawing.",
            "Cleo says she received the drawing from Bo.",
            "Cleo says she borrowed the drawing from Bo Wren.",
        ] {
            assert_eq!(
                read(text)[0].fact,
                Transfer {
                    from: BO.into(),
                    to: CLEO.into()
                },
                "{text}"
            );
        }
    }

    #[test]
    fn quoted_first_person_is_distinct_from_player() {
        assert_eq!(
            read("Cleo says I gave the drawing to Eli.")[0].fact,
            Transfer {
                from: "you".into(),
                to: ELI.into()
            }
        );
        assert_eq!(
            read("Cleo says “I gave the drawing to Eli.”")[0].fact,
            Transfer {
                from: CLEO.into(),
                to: ELI.into()
            }
        );
    }

    #[test]
    fn ownership_and_physical_possession_are_different() {
        let claims = read("Cleo says the drawing belongs to her, but Eli says it belongs to him.");
        assert_eq!(claims[0].fact, Owner(CLEO.into()));
        assert_eq!(claims[1].fact, Owner(ELI.into()));
        for text in [
            "Cleo says she owns the drawing.",
            "Cleo says the drawing is hers.",
            "Cleo claims the drawing is Cleo Moss’s.",
        ] {
            assert_eq!(read(text)[0].fact, Owner(CLEO.into()));
        }
        for text in [
            "Eli says he has the drawing.",
            "Eli claims the drawing is with him.",
            "Eli says he is holding the drawing.",
        ] {
            assert_eq!(read(text)[0].fact, Holder(ELI.into()));
        }
    }

    #[test]
    fn witnessed_actions_share_canonical_verbs() {
        for (text, verb) in [
            ("Cleo says Bo rotated the drawing.", "turned"),
            ("Eli says Bo examined the ticket.", "inspected"),
            ("Cleo says Bo hid the drawing.", "hid"),
            ("Eli says Bo moved the swatch.", "moved"),
            ("Eli says Bo repaired the swatch.", "repaired"),
        ] {
            assert_eq!(
                read(text)[0].fact,
                Action {
                    actor: BO.into(),
                    verb: verb.into()
                }
            );
        }
    }

    #[test]
    fn followups_require_a_prior_object_and_preference_names_the_party() {
        let claim = &read("Cleo says Bo hid the drawing.")[0];
        assert!(parse("Eli says Cleo handed it to him.", BO, NAMES).is_none());
        assert_eq!(
            followup("Eli says Cleo handed it to him.", BO, NAMES, claim)
                .unwrap()
                .fact,
            Transfer {
                from: CLEO.into(),
                to: ELI.into()
            }
        );
        assert!(followup("Eli says Cleo handed the ticket to him.", BO, NAMES, claim).is_none());
        assert_eq!(
            preference("I think Bo hid it.", BO, NAMES, claim),
            Some(claim.fact.clone())
        );
        assert_eq!(
            preference("I think the drawing belongs to Cleo.", BO, NAMES, claim),
            Some(Owner(CLEO.into()))
        );
        assert_eq!(
            preference("I believe Cleo gave it to Eli.", BO, NAMES, claim),
            Some(Transfer {
                from: CLEO.into(),
                to: ELI.into()
            })
        );
        for text in [
            "I think he hid it.",
            "I think Bo hid the ticket.",
            "I think Bo hid it?",
            "Give it to Bo.",
            "Cleo hid the drawing.",
            "I think he owns it.",
        ] {
            assert!(preference(text, BO, NAMES, claim).is_none(), "{text}");
        }
    }

    #[test]
    fn a_command_or_an_ambiguous_report_never_supplies_an_action() {
        for text in [
            "Cleo says she could have handed the drawing to Bo.",
            "Cleo says she gave Bo the drawing and open the door.",
            "Cleo says she never hid the drawing.",
            "Cleo says she hid the drawing if you agree.",
            "Cleo says she turned the drawing right.",
            "Did Cleo say Bo hid the drawing?",
            "Cleo says she owns the drawing?",
            "Cleo says she hid the drawing. Do it now.",
            "Cleo says she gave the drawing to a stranger.",
            "Cleo says she handed it to Bo.",
            "Cleo says she gave the drawing to herself.",
            "Cleo said, “You gave the drawing to Bo.”",
            "Cleo says she has to give Bo the drawing.",
            "Cleo says she received the drawing from Bo or Eli.",
            "Cleo says she received the drawing from Bo. Wait here.",
            "Cleo says she gave Bo the drawing? Who should I believe?",
        ] {
            assert!(parse(text, BO, NAMES).is_none(), "{text}");
        }
        assert!(parse(
            "Cleo says she hid the drawing.",
            BO,
            &["Cleo Moss", "Cleo Fern", BO]
        )
        .is_none());
    }
}
