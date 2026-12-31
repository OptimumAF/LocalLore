//! Recognize questions about the audience of a report or its correction.
//! The caller resolves names, visibility and evidence from committed turns.
use super::object_language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Revision {
    /// Follow the current correction, even after looking back.
    Latest,
    /// Explicitly return to the most recent visible correction.
    Newest,
    Previous,
    Index(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Handoff {
    Index(usize),
    Last,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Query {
    pub(super) person: Option<String>,
    pub(super) item: Option<String>,
    pub(super) revision: Revision,
    pub(super) handoff: Option<Handoff>,
    pub(super) original: bool,
    pub(super) else_only: bool,
    pub(super) teller: Option<String>,
}

fn audience(q: &str) -> Option<(Option<&str>, bool, &str)> {
    for (prefix, others) in [
        ("who heard ", false),
        ("who else heard ", true),
        ("who all heard ", false),
        ("who did i tell ", false),
        ("who else did i tell ", true),
        ("who was there for ", false),
        ("who else was there for ", true),
    ] {
        if let Some(topic) = q.strip_prefix(prefix) {
            return Some((None, others, topic.strip_prefix("about ").unwrap_or(topic)));
        }
    }
    let (name, topic) = if let Some(rest) = q.strip_prefix("did i tell ") {
        rest.split_once(" about ")?
    } else if let Some(rest) = q.strip_prefix("was ").or_else(|| q.strip_prefix("were ")) {
        rest.split_once(" there for ")?
    } else {
        let (name, topic) = q.strip_prefix("did ")?.split_once(" hear ")?;
        (name, topic.strip_prefix("about ").unwrap_or(topic))
    };
    Some((Some(label(name)?), false, topic))
}

// Keep full names intact for the cast's unique-name check. Reject a second
// request, a qualified answer, or a clause disguised as an item.
pub(super) fn label(s: &str) -> Option<&str> {
    if s.is_empty() || s.split_whitespace().count() > 4 {
        return None;
    }
    for word in s.split_whitespace() {
        const BOUNDARIES: &[&str] = &[
            "if",
            "or",
            "and",
            "then",
            "but",
            "unless",
            "because",
            "after",
            "before",
            "when",
            "while",
            "except",
            "without",
            "only",
            "instead",
            "not",
            "did",
            "do",
            "would",
            "could",
            "really",
            "also",
            "actually",
            "already",
            "ever",
            "to",
            "about",
            "for",
            "of",
            "on",
            "in",
            "with",
            "from",
            "yesterday",
            "today",
            "again",
            "later",
        ];
        if !word.starts_with(char::is_alphabetic)
            || !word
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '\''))
            || BOUNDARIES.contains(&word)
        {
            return None;
        }
    }
    Some(s)
}

fn possessive(s: &str) -> Option<&str> {
    match s {
        "your" => Some("you"),
        "my" => Some("me"),
        _ => label(
            s.strip_suffix("'s")
                .or_else(|| s.strip_suffix('\'').filter(|n| n.ends_with('s')))?,
        ),
    }
}

fn revision(topic: &str) -> Option<(Revision, bool)> {
    use Revision::*;
    let rest = ["my ", "that ", "the ", "this "]
        .iter()
        .find_map(|prefix| topic.strip_prefix(prefix))
        .unwrap_or(topic);
    let number = match rest {
        "correction"
        | "edit"
        | "change"
        | "what i changed"
        | "what i corrected"
        | "when i corrected it"
        | "when i changed it"
        | "what i changed it to"
        | "what i meant"
        | "me correct it"
        | "me change it"
        | "me correct myself" => Latest,
        "what i just corrected" | "what i just changed" => Newest,
        "original account"
        | "original version"
        | "original story"
        | "original report"
        | "original handoff"
        | "what i said originally"
        | "what i originally said"
        | "what i said first"
        | "what i said before i corrected it"
        | "what i said before the correction" => return Some((Latest, true)),
        "correction before that"
        | "one before that"
        | "previous correction"
        | "previous edit"
        | "previous change" => Previous,
        _ => {
            let ordinal = [" correction", " edit", " change"]
                .iter()
                .find_map(|suffix| rest.strip_suffix(suffix))?;
            match ordinal {
                "last" | "latest" | "most recent" => Newest,
                "original" | "earliest" => Index(0),
                _ => Index(object_language::ordinal(ordinal)?),
            }
        }
    };
    Some((number, false))
}

fn handoff(target: &str) -> Option<Handoff> {
    let target = target.strip_prefix("the ").unwrap_or(target);
    if let Some(number) = target.strip_prefix("handoff ") {
        let number = number.strip_prefix('#').unwrap_or(number);
        if !number.starts_with('0') && number.bytes().all(|b| b.is_ascii_digit()) {
            return Some(Handoff::Index(
                number.parse::<usize>().ok()?.checked_sub(1)?,
            ));
        }
        return None;
    }
    let term = [" handoff", " transfer", " exchange", " one"]
        .iter()
        .find_map(|suffix| target.strip_suffix(suffix))?;
    match term {
        "last" | "latest" | "most recent" => Some(Handoff::Last),
        _ => object_language::ordinal(term).map(Handoff::Index),
    }
}

pub(super) fn parse(text: &str) -> Option<Query> {
    if text.len() > 512 || text.contains(['\n', '\r']) {
        return None;
    }
    let line = text
        .to_lowercase()
        .replace('’', "'")
        .replace("hand-off", "handoff");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let q = line.trim_end_matches(['?', '.', '!']).trim_end();
    let (person, else_only, topic) = audience(q)?;
    // A nested scope such as "the first correction to the second handoff
    // of the swatch" must preserve both ordinals independently.
    let mut head = topic;
    let mut item = None;
    let mut step = None;
    let mut teller = None;
    while let Some((base, relation, target)) = split_scope(head) {
        if let Some(index) = handoff(target) {
            if step.replace(index).is_some() {
                return None;
            }
        } else if let Some(source) = [" account", " version", " report", " story"]
            .iter()
            .find_map(|suffix| target.strip_suffix(suffix))
        {
            if teller.replace(possessive(source)?.to_string()).is_some() {
                return None;
            }
        } else {
            let name = target.strip_prefix("the ").unwrap_or(target);
            if !(matches!(relation, "about" | "for" | "of" | "on")
                || relation == "to" && target.starts_with("the "))
                || name
                    .split_whitespace()
                    .any(|word| matches!(word, "handoff" | "transfer" | "exchange" | "one"))
                || item.replace(label(name)?.to_string()).is_some()
            {
                return None;
            }
        }
        head = base;
    }
    let (revision, original) = revision(head)?;
    Some(Query {
        person: person.map(str::to_string),
        item,
        revision,
        handoff: step,
        original,
        else_only,
        teller,
    })
}

fn split_scope(text: &str) -> Option<(&str, &str, &str)> {
    [" to ", " of ", " for ", " in ", " about ", " on "]
        .iter()
        .filter_map(|prep| {
            text.rsplit_once(prep)
                .map(|(head, target)| (head, prep.trim(), target))
        })
        .max_by_key(|(head, ..)| head.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_questions_distinguish_a_listener_from_the_audience() {
        let all = parse("Who heard that correction?").unwrap();
        assert_eq!(
            all,
            Query {
                person: None,
                item: None,
                revision: Revision::Latest,
                handoff: None,
                original: false,
                else_only: false,
                teller: None,
            }
        );
        assert_eq!(parse("Who did I tell about the correction?").unwrap(), all);
        assert_eq!(parse("Who heard me correct myself?").unwrap(), all);
        assert_eq!(
            parse("Who else heard what I changed?").unwrap(),
            Query {
                else_only: true,
                ..all
            }
        );
        let cleo = parse("Did Cleo hear that correction?").unwrap();
        assert_eq!(cleo.person.as_deref(), Some("cleo"));
        let fern =
            parse("Did I tell Fern Vale about my correction to the second handoff?").unwrap();
        assert_eq!(fern.person.as_deref(), Some("fern vale"));
        assert_eq!(fern.revision, Revision::Latest);
        assert_eq!(fern.handoff, Some(Handoff::Index(1)));
    }

    #[test]
    fn distinguish_versions_of_a_report_from_the_order_of_the_exchanges() {
        for (q, revision) in [
            ("Who heard my first correction?", Revision::Index(0)),
            ("Who heard my 3rd correction?", Revision::Index(2)),
            ("Who heard my second correction?", Revision::Index(1)),
            ("Who else heard the latest correction?", Revision::Newest),
            ("Who heard my last correction?", Revision::Newest),
            ("Who heard my most recent correction?", Revision::Newest),
            (
                "Who did I tell about my previous correction?",
                Revision::Previous,
            ),
            ("Who heard the correction before that?", Revision::Previous),
        ] {
            let query = parse(q).unwrap();
            assert_eq!(query.revision, revision, "{q}");
            assert!(!query.original && query.handoff.is_none(), "{q}");
        }
        let original = parse("Did you hear what I originally said?").unwrap();
        assert!(original.original);
        assert_eq!(original.person.as_deref(), Some("you"));
        let edit =
            parse("Who heard my second correction to the first handoff of the drawing?").unwrap();
        assert_eq!(edit.revision, Revision::Index(1));
        assert_eq!(edit.handoff, Some(Handoff::Index(0)));
        assert_eq!(edit.item.as_deref(), Some("drawing"));
        assert!(!edit.original);
    }

    #[test]
    fn preserve_listener_teller_and_item_across_natural_phrasing() {
        let edit = parse("Did Cleo hear my correction about the drawing?").unwrap();
        assert_eq!(edit.item.as_deref(), Some("drawing"));
        assert_eq!(
            edit,
            parse("Was Cleo there for my correction to the drawing?").unwrap()
        );
        assert_eq!(
            edit,
            parse("Did Cleo hear about that correction about the drawing?").unwrap()
        );
        assert_eq!(
            edit,
            parse("  DID CLEO hear that correction about the drawing ? ").unwrap()
        );
        let q =
            parse("Did Cleo Moss hear my correction to Eli Fen’s account about the old drawing?")
                .unwrap();
        assert_eq!(q.person.as_deref(), Some("cleo moss"));
        assert_eq!(q.teller.as_deref(), Some("eli fen"));
        assert_eq!(q.item.as_deref(), Some("old drawing"));
        let q = parse("Who heard my last correction to James’ version of the second hand-off?")
            .unwrap();
        assert_eq!(q.teller.as_deref(), Some("james"));
        assert_eq!(q.handoff, Some(Handoff::Index(1)));
        assert_eq!(
            parse("Who heard the correction to your account?")
                .unwrap()
                .teller
                .as_deref(),
            Some("you")
        );
    }

    #[test]
    fn reject_speculation_embedded_commands_and_missing_or_ambiguous_targets() {
        for q in [
            "Who heard the first handoff?",
            "Who heard Cleo’s correction?",
            "Did Cleo hear that correction or not?",
            "Did Cleo and Eli hear my correction?",
            "Who heard that correction? Then give it to Eli.",
            "Who heard my correction about the drawing and the key?",
            "Who heard my correction to the first handoff to the second handoff?",
            "Who heard my correction to the zeroth handoff?",
            "Who heard the 11st correction?",
            "Who heard my correction to handoff #0?",
            "Who heard my correction about the drawing if I tell you?",
            "Who heard my correction\nabout the drawing?",
            "I think Cleo heard that correction.",
            "Who heard my correction about the drawing yesterday, before the show?",
            "Who heard my correction about the drawing about the key?",
            "Did anyone hear that correction? I’ll make another.",
            "Who heard my correction to the handoff from Eli to Bo?",
        ] {
            assert_eq!(parse(q), None, "{q}");
        }
    }
}
