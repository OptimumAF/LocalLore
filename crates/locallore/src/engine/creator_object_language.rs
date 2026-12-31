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

const GIVING: &[&str] = &[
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
];
const RECEIVING: &[&str] = &[" received ", " got ", " accepted ", " borrowed "];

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
        // The particle may precede the recipient or the item.
        fn without_particle(s: &str) -> &str {
            s.strip_prefix("on ")
                .or_else(|| s.strip_prefix("back "))
                .unwrap_or(s)
        }
        let rest = without_particle(rest);
        let (object, recipient) = if let Some((object, to)) = rest.split_once(" to ") {
            (object, self.participant(to)?)
        } else {
            // "gave Bo Wren the drawing" and "gave her the drawing".
            rest.rmatch_indices(' ')
                .find_map(|(n, _)| Some((&rest[n + 1..], self.participant(&rest[..n])?)))?
        };
        let object = without_particle(object);
        let object = object
            .strip_suffix(" back")
            .or_else(|| object.strip_suffix(" on"))
            .or_else(|| object.strip_suffix(" over"))
            .unwrap_or(object);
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
        for &verb in GIVING {
            if let Some((from, rest)) = text.split_once(verb) {
                return self.transfer(from, rest);
            }
        }
        // Reverse the grammatical subject for "Bo got the drawing from Cleo".
        // Taking something unilaterally is handled separately as an action.
        for &verb in RECEIVING {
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

// A witness claim by the player is still something the listener heard from
// the player. An actual witnessed action has a separate gameplay receipt.
fn player_transfer(clause: &str) -> Option<String> {
    if let Some(words) = clause.strip_prefix("i heard ") {
        return (!words.contains(" say "))
            .then(|| words.strip_prefix("that ").unwrap_or(words).to_owned());
    }
    let seen = clause.strip_prefix("i saw ")?;
    for (verb, past) in [
        (" give ", " gave "),
        (" hand ", " handed "),
        (" pass ", " passed "),
        (" lend ", " lent "),
        (" return ", " returned "),
        (" send ", " sent "),
        (" deliver ", " delivered "),
        (" transfer ", " transferred "),
    ] {
        if let Some((actor, rest)) = seen.split_once(verb) {
            return Some(format!("{actor}{past}{rest}"));
        }
    }
    None
}

fn leg(
    clause: &str,
    speaker: &str,
    names: &[&str],
    previous: Option<&ObjectClaim>,
    linked: bool,
    relative: bool,
) -> Option<ObjectClaim> {
    if !relative {
        if let Some(claim) = report(clause, speaker, names, previous) {
            return matches!(claim.fact, ObjectFact::Transfer { .. }).then_some(claim);
        }
    }
    // In an inherited clause the teller and the earlier giver may
    // be different people. Don't guess which one "back to him" means.
    if clause
        .split_whitespace()
        .any(|w| matches!(w, "him" | "her" | "them"))
        && matches!(previous, Some(ObjectClaim {fact: ObjectFact::Transfer {from,..}, teller, ..}) if from != teller)
    {
        return None;
    }
    let player = player_transfer(clause);
    let teller = if player.is_some() {
        "you"
    } else {
        if !linked {
            return None;
        }
        &previous?.teller
    };
    let context = Context {
        names,
        listener: speaker,
        teller: (teller != "you").then_some(teller),
        quoted: false,
        previous,
    };
    let subject;
    let text = if relative {
        let ObjectFact::Transfer { to, .. } = &previous?.fact else {
            return None;
        };
        let recipient = if to == "you" {
            "i".into()
        } else {
            to.to_lowercase()
        };
        subject = format!("{recipient} {clause}");
        subject.as_str()
    } else {
        let words = player.as_deref().unwrap_or(clause);
        // In a bare continuation the subject pronoun is unsafe whenever
        // the previous teller and recipient are different people.
        if ["he ", "she ", "they "]
            .iter()
            .any(|p| words.starts_with(p))
            && !matches!(&previous?.fact, ObjectFact::Transfer { to, .. } if to == teller)
        {
            return None;
        }
        words
    };
    let (object, fact) = context.fact(text)?;
    if !matches!(fact, ObjectFact::Transfer { .. }) {
        return None;
    }
    Some(ObjectClaim {
        teller: teller.into(),
        object,
        fact,
    })
}

fn chronological(words: &str) -> Option<&str> {
    [
        "after that",
        "afterwards",
        "and then",
        "and later",
        "and afterwards",
        "then",
        "later",
        "next",
        "finally",
    ]
    .iter()
    .find_map(|prefix| {
        let rest = words.strip_prefix(prefix)?;
        rest.strip_prefix(", ").or_else(|| rest.strip_prefix(' '))
    })
}

/// A leading “then” connects the opening report to the prior exchange.
/// “First” introduces a new account and supplies no such link.
pub(super) fn timed(text: &str) -> bool {
    normalize(text).is_some_and(|line| chronological(&line).is_some())
}

// A bare pair of competing reports still belongs to parse(). Only a time
// marker or a relative clause supplies the order of reported events. The
// caller can then check whether the recipient and next giver match.
pub(super) fn transfers(
    text: &str,
    speaker: &str,
    names: &[&str],
    previous: Option<&ObjectClaim>,
) -> Option<Vec<ObjectClaim>> {
    let line = normalize(text)?;
    let words = statements(&line, speaker, names)?;
    let start = words
        .strip_prefix("first, ")
        .or_else(|| words.strip_prefix("first "))
        .or_else(|| chronological(words));
    let mut tail = start.unwrap_or(words);
    let mut relative = false;
    let mut claims: Vec<ObjectClaim> = Vec::new();
    loop {
        // Split only at a sequencing word. Other commas can still be
        // part of an attribution such as “According to Bo, ...”.
        let next = tail.match_indices(' ').find_map(|(index, _)| {
            let rest = &tail[index + 1..];
            if let Some(relative) = rest.strip_prefix("who ") {
                return Some((
                    &tail[..index],
                    chronological(relative).unwrap_or(relative),
                    true,
                ));
            }
            Some((&tail[..index], chronological(rest)?, false))
        });
        let head = next
            .map_or(tail, |(first, _, _)| first)
            .trim_end_matches([',', ';', '.', '!']);
        let prior = claims.last().or(previous);
        let claim = leg(
            head,
            speaker,
            names,
            prior,
            start.is_some() || !claims.is_empty(),
            relative,
        )?;
        if claims
            .first()
            .is_some_and(|first| first.object != claim.object)
        {
            return None;
        }
        claims.push(claim);
        let Some((_, following, who)) = next else {
            break;
        };
        if claims.len() == 3 {
            return None;
        }
        relative = who;
        tail = following;
    }
    (start.is_some() || claims.len() > 1 || claims[0].teller == "you").then_some(claims)
}

// Questions and corrections must count the same way. The history checks
// the resulting zero-based index against the handoffs in this conversation.
pub(super) fn ordinal(term: &str) -> Option<usize> {
    const ORDINALS: &[&str] = &[
        "first",
        "second",
        "third",
        "fourth",
        "fifth",
        "sixth",
        "seventh",
        "eighth",
        "ninth",
        "tenth",
        "eleventh",
        "twelfth",
        "thirteenth",
        "fourteenth",
        "fifteenth",
        "sixteenth",
        "seventeenth",
        "eighteenth",
        "nineteenth",
        "twentieth",
    ];
    if let Some(index) = ORDINALS.iter().position(|word| *word == term) {
        return Some(index);
    }
    let digits = term.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    if digits.starts_with('0') || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse::<usize>().ok()?;
    let suffix = match (number % 100, number % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    (&term[digits.len()..] == suffix).then_some(number - 1)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CorrectionTarget {
    Selected,
    Index(usize),
    Last,
    FirstFrom(String),
    FirstTo(String),
    Between(String, String),
}

pub(super) struct Correction {
    pub(super) target: CorrectionTarget,
    pub(super) words: String,
}

pub(super) fn correction_target(label: &str) -> Option<CorrectionTarget> {
    use CorrectionTarget::*;
    let label = label.strip_prefix("the ").unwrap_or(label);
    for noun in ["handoff", "hand-off", "transfer", "one"] {
        if let Some(term) = label.strip_suffix(&format!(" {noun}")) {
            return match term {
                "last" | "latest" | "most recent" => Some(Last),
                _ => ordinal(term).map(Index),
            };
        }
        if let Some(rest) = label.strip_prefix(noun).and_then(|s| s.strip_prefix(' ')) {
            if let Some(who) = rest.strip_prefix("from ") {
                if let Some((from, to)) = who.split_once(" to ") {
                    return Some(Between(from.into(), to.into()));
                }
                return Some(FirstFrom(who.into()));
            }
            if let Some(who) = rest.strip_prefix("to ") {
                return Some(FirstTo(who.into()));
            }
            let number = rest.strip_prefix('#').unwrap_or(rest);
            if number.bytes().all(|b| b.is_ascii_digit()) && !number.starts_with('0') {
                return Some(Index(number.parse::<usize>().ok()?.checked_sub(1)?));
            }
        }
    }
    None
}

fn intended(words: &str) -> Option<&str> {
    words
        .strip_prefix("i meant ")
        .or_else(|| words.strip_prefix("i mean "))
}

fn contrast(words: &str) -> (&str, Option<&str>) {
    words
        .split_once(", not ")
        .or_else(|| words.split_once(" instead of "))
        .or_else(|| words.split_once(" not "))
        .map_or((words, None), |(new, old)| (new, Some(old)))
}

// A named or ordinal answer can also carry the new account. The trail
// resolves the whole selector in the actual list of visible options.
fn selector(words: &str) -> bool {
    let words = intended(words).unwrap_or(words);
    let words = words.strip_prefix("the ").unwrap_or(words);
    let Some(first) = words.split_whitespace().next() else {
        return false;
    };
    matches!(
        first,
        "one"
            | "handoff"
            | "hand-off"
            | "earlier"
            | "earliest"
            | "later"
            | "latter"
            | "former"
            | "middle"
            | "other"
            | "last"
            | "latest"
            | "most"
    ) || ordinal(first).is_some()
}

fn recipient(words: &str) -> Option<(&str, &str)> {
    if let Some(to) = words
        .strip_prefix("it was ")
        .or_else(|| words.strip_prefix("it went to "))
    {
        return Some((to, "it"));
    }
    let (to, object) = words
        .split_once(" got ")
        .or_else(|| words.split_once(" received "))?;
    (!object.contains(" from ")).then_some((to, object))
}

fn amendment_body(words: &str) -> bool {
    // The cast, item and denied recipient are validated by replacement().
    // Don't interrupt scene questions or speculation with a correction prompt.
    if selector(words)
        || words.split_whitespace().any(|word| {
            matches!(
                word,
                "if" | "unless"
                    | "maybe"
                    | "might"
                    | "would"
                    | "could"
                    | "perhaps"
                    | "probably"
                    | "should"
                    | "who"
                    | "what"
                    | "did"
                    | "does"
                    | "why"
                    | "when"
                    | "suppose"
                    | "imagine"
            )
        })
    {
        return false;
    }
    intended(words).is_some()
        || recipient(words).is_some()
        || GIVING
            .iter()
            .chain(RECEIVING)
            .any(|verb| words.contains(verb))
        || player_transfer(words).is_some()
}

pub(super) fn split_amendment(text: &str) -> Option<(String, String)> {
    let line = normalize(text)?;
    if line.contains('?') {
        return None;
    }
    let line = line.strip_prefix("no, ").unwrap_or(&line);
    let line = line.replace(" - ", " — ");
    let (label, body) = line.split_once(['—', '–', ':', '.', ','])?;
    let label = label.trim_end();
    if !selector(label) {
        return None;
    }
    let body = body.trim_start();
    let words = if let Some(edit) = correction(body) {
        if edit.target != CorrectionTarget::Selected {
            return None;
        }
        edit.words
    } else {
        body.to_string()
    };
    if !amendment_body(&words) {
        return None;
    }
    Some((label.to_owned(), format!("correction: {words}")))
}

// Parse the reference before filling in "it". A correction may point to
// a different handoff than the one most recently discussed.
pub(super) fn correction(text: &str) -> Option<Correction> {
    let line = normalize(text)?;
    let line = line.trim_end_matches(['.', '!']);
    if line.contains('?') {
        return None;
    }
    let lead = ["no, ", "sorry, ", "wait, "]
        .iter()
        .find_map(|p| line.strip_prefix(p));
    let line = lead.unwrap_or(line);
    let (target, words) = if let Some(rest) = line
        .strip_prefix("correction to ")
        .or_else(|| line.strip_prefix("correction for "))
        .or_else(|| line.strip_prefix("i was wrong about "))
    {
        let (label, body) = rest.split_once([':', '.', ','])?;
        (correction_target(label)?, body.trim_start())
    } else if let Some(rest) = line.strip_prefix("i got ") {
        let (label, body) = rest.split_once(" wrong")?;
        (
            if label == "it" {
                CorrectionTarget::Selected
            } else {
                correction_target(label)?
            },
            body.strip_prefix(['.', ',', ':'])?.trim_start(),
        )
    } else {
        let body = [
            "correction: ",
            "correction, ",
            "actually, ",
            "actually ",
            "i was wrong. ",
        ]
        .iter()
        .find_map(|prefix| line.strip_prefix(prefix))
        .or_else(|| intended(line).map(|_| line))
        .or_else(|| (lead.is_some() || contrast(line).1.is_some()).then_some(line))?;
        // “I meant the second one” answers a question about which step.
        // Let that exchange finish selecting a step before taking any edit.
        if !amendment_body(body) {
            return None;
        }
        (CorrectionTarget::Selected, body)
    };
    (!words.is_empty()).then(|| Correction {
        target,
        words: words.to_owned(),
    })
}

/// A bare name needs adjacency. Naming the recipient being replaced
/// gives a listener an independent check against their own account.
pub(super) fn contrasts_recipient(words: &str) -> bool {
    intended(words).is_some_and(|body| contrast(body).1.is_some())
}

/// Only amend a report about this transfer. The caller owns witness
/// protection and decides whether there is a unique report to amend.
pub(super) fn replacement(
    words: &str,
    speaker: &str,
    names: &[&str],
    previous: &ObjectClaim,
) -> Option<ObjectClaim> {
    let ObjectFact::Transfer { from, to } = &previous.fact else {
        return None;
    };
    let line = normalize(words)?;
    let words = line.trim_end_matches(['.', '!']);
    let meant = intended(words);
    let text = meant.unwrap_or(words);
    let (text, denied) = contrast(text);
    let context = Context {
        listener: speaker,
        names,
        teller: None,
        quoted: false,
        previous: Some(previous),
    };
    if let Some(old) = denied {
        if context.participant(old)? != *to {
            return None;
        }
    }
    let next = if let Some(report) = report(text, speaker, names, Some(previous)) {
        report
    } else if let Some(action) = player_transfer(text) {
        let (object, fact) = context.fact(&action)?;
        ObjectClaim {
            teller: "you".into(),
            object,
            fact,
        }
    } else {
        // A short recipient correction keeps the giver and the teller.
        // Unqualified third-person subjects need one clear antecedent.
        let (object, fact) = if let Some((who, what)) = recipient(text) {
            context.handoff(from.clone(), context.participant(who)?, what)?
        } else if let Some(name) = context
            .participant(text)
            .filter(|_| meant.is_some() || denied.is_some())
        {
            context.handoff(from.clone(), name, "it")?
        } else {
            let inherited = Context {
                teller: (previous.teller == *from && from != "you").then_some(from.as_str()),
                ..context
            };
            inherited.fact(text)?
        };
        ObjectClaim {
            teller: previous.teller.clone(),
            object,
            fact,
        }
    };
    let ObjectFact::Transfer {
        from: giver,
        to: revised,
    } = &next.fact
    else {
        return None;
    };
    ((denied.is_none() || (revised != to && giver == from))
        && next.teller == previous.teller
        && next.object == previous.object
        && next.fact != previous.fact)
        .then_some(next)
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

    fn chain(line: &str, previous: Option<&ObjectClaim>) -> Vec<ObjectClaim> {
        transfers(line, BO, NAMES, previous).unwrap_or_else(|| panic!("unparsed {line}"))
    }

    fn move_claim(teller: &str, from: &str, to: &str) -> ObjectClaim {
        ObjectClaim {
            teller: teller.into(),
            object: "drawing".into(),
            fact: Transfer {
                from: from.into(),
                to: to.into(),
            },
        }
    }

    #[test]
    fn corrections_address_the_requested_transfer() {
        use CorrectionTarget::*;
        for (text, target) in [
            ("Correction: Cleo gave the drawing to Bo.", Selected),
            ("Actually, she gave it to Bo.", Selected),
            ("No, I meant Bo, not Eli.", Selected),
            ("Sorry, I mean Bo.", Selected),
            ("I meant Bo instead of Eli.", Selected),
            ("Wait, it was Bo, not Eli.", Selected),
            ("Sorry, I meant Bo instead of Eli.", Selected),
            ("Actually, Bo got it, not Eli.", Selected),
            ("No, she gave it to Bo.", Selected),
            ("Cleo gave it to Bo, not Eli.", Selected),
            ("I got the first one wrong, it went to Bo.", Index(0)),
            (
                "Correction to the one from Cleo to Eli: it went to Bo.",
                Between("cleo".into(), "eli".into()),
            ),
            (
                "Correction to the first handoff: Cleo gave it to Bo.",
                Index(0),
            ),
            (
                "I got the second handoff wrong. Eli gave it to Cleo.",
                Index(1),
            ),
            ("Correction to the last one: Eli gave it to Cleo.", Last),
            (
                "Correction to the hand-off from Cleo Moss: I meant Pip.",
                FirstFrom("cleo moss".into()),
            ),
            (
                "I got the one to Eli wrong. I meant Pip.",
                FirstTo("eli".into()),
            ),
            ("Correction to handoff #3: I meant Pip.", Index(2)),
            (
                "I was wrong about the 11th transfer. I meant Pip.",
                Index(10),
            ),
        ] {
            assert_eq!(correction(text).unwrap().target, target, "{text}");
        }
        assert_eq!(ordinal("twentieth"), Some(19));
        assert_eq!(ordinal("101st"), Some(100));
        for term in [
            "0th",
            "2",
            "01st",
            "11st",
            "12nd",
            "13rd",
            "-1st",
            "2nd or 3rd",
            "é",
        ] {
            assert_eq!(ordinal(term), None, "{term}");
        }
        for text in [
            "Who got it first?",
            "I meant the second one.",
            "I meant the earlier one.",
            "Sorry, I meant the later one.",
            "No, she gave it to Bo?",
            "Cleo gave it to Bo.",
            "It went to Bo.",
            "Bo got it.",
            "Wait, give it to Bo.",
            "No, give it to Bo, not Eli.",
            "If Cleo gave it to Bo, not Eli.",
            "Wait, maybe Bo got it, not Eli.",
            "No, who gave it to Bo, not Eli.",
            "Actually, I believe Eli.",
            "I mean the one from Cleo.",
            "I meant the handoff to Eli.",
            "I mean the last time.",
            "Did you mean Eli?",
            "Give it to Bo.",
            "Correction to the other handoff: I meant Pip.",
            "Actually, did she give it to Bo?",
            "I got the 2st handoff wrong. I meant Pip.",
            "I got it wrong if Cleo gave it to Bo.",
            "Correction: Cleo gave it to Bo.\nChange the subject.",
        ] {
            assert!(correction(text).is_none(), "{text}");
        }
    }

    #[test]
    fn an_answer_can_choose_one_handoff_and_revise_it_in_the_same_turn() {
        let prior = move_claim(CLEO, CLEO, ELI);
        for (text, selector) in [
            (
                "The first one — she gave it to Bo, not Eli.",
                "the first one",
            ),
            ("The one to Eli. Actually, I meant Bo.", "the one to eli"),
            ("No, the earlier one, it went to Bo.", "the earlier one"),
            ("The later one: Bo got it instead of Eli.", "the later one"),
            (
                "I mean the 2nd one—wait, it was Bo, not Eli.",
                "i mean the 2nd one",
            ),
        ] {
            let (label, words) = split_amendment(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(label, selector);
            let edit = correction(&words).unwrap();
            assert_eq!(edit.target, CorrectionTarget::Selected);
            assert_eq!(
                replacement(&edit.words, BO, NAMES, &prior),
                Some(move_claim(CLEO, CLEO, BO)),
                "{text}"
            );
        }
        let river = ["Fern Vale", "Pip Arden", "Sol Fen"];
        let swatch = |to: &str| ObjectClaim {
            object: "swatch".into(),
            teller: river[0].into(),
            fact: Transfer {
                from: river[0].into(),
                to: to.into(),
            },
        };
        let (_, line) = split_amendment("The first one — she gave it to Sol, not Pip.").unwrap();
        for text in [&line[..], "Wait, it was Sol, not Pip."] {
            let edit = correction(text).unwrap();
            assert_eq!(
                replacement(&edit.words, river[2], &river, &swatch(river[1])),
                Some(swatch(river[2])),
            );
        }
        for text in [
            "The first one.",
            "The earlier one, please.",
            "The first one. If Cleo gave it to Bo.",
            "The later one, maybe Bo got it instead of Eli.",
            "The later one, give it to Bo.",
            "Wait, it went to Bo.",
            "Cleo gave it to Eli. Actually, it went to Bo.",
            "The one to Eli. Did it go to Bo?",
            "The last one, I meant the first one.",
            "The first one, correction to the second handoff: it went to Bo.",
            "The first one.\nIt went to Bo.",
        ] {
            assert!(split_amendment(text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_rewording_keeps_the_item_and_the_original_source() {
        let start = move_claim(CLEO, CLEO, ELI);
        for text in [
            "Correction: Cleo gave the drawing to Bo.",
            "Actually, she gave it to Bo.",
            "No, I meant Bo, not Eli.",
            "Sorry, I mean Bo.",
            "I got it wrong. It was Bo, not Eli.",
            "I meant Bo instead of Eli.",
            "Correction to the first handoff: Cleo gave it to Bo.",
            "Actually, Cleo says she gave it to Bo.",
            "Actually, Cleo said, “I handed it to Bo.”",
            "I meant Bo Wren, not Eli Fen.",
            "Actually, Bo received it from Cleo.",
            "Wait, it was Bo, not Eli.",
            "Sorry, I meant Bo instead of Eli.",
            "Actually, Bo got it, not Eli.",
            "No, she gave it to Bo.",
            "I got the first one wrong, it went to Bo.",
            "Cleo gave it to Bo, not Eli.",
            "Correction to the one from Cleo to Eli: it went to Bo.",
            "No, Bo received the drawing.",
        ] {
            let edit = correction(text).unwrap();
            assert_eq!(
                replacement(&edit.words, BO, NAMES, &start),
                Some(move_claim(CLEO, CLEO, BO)),
                "{text}"
            );
        }
        let second = move_claim(ELI, ELI, BO);
        let edit = correction("I got the second handoff wrong. Eli gave it to Cleo.").unwrap();
        assert_eq!(
            replacement(&edit.words, BO, NAMES, &second),
            Some(move_claim(ELI, ELI, CLEO))
        );
        let attributed = move_claim(ELI, CLEO, ELI);
        assert_eq!(
            replacement("Cleo passed it to Bo", BO, NAMES, &attributed),
            Some(move_claim(ELI, CLEO, BO))
        );
        let personal = move_claim("you", CLEO, ELI);
        assert_eq!(
            replacement("I saw Cleo give it to Bo", BO, NAMES, &personal),
            Some(move_claim("you", CLEO, BO))
        );
    }

    #[test]
    fn a_correction_needs_one_matching_consistent_report() {
        let prior = move_claim(CLEO, CLEO, ELI);
        for words in [
            "give it to Bo",
            "if Cleo gave it to Bo",
            "Cleo might give it to Bo",
            "Cleo didn't give it to Eli",
            "Cleo gave it to Cleo",
            "Cleo gave it to Eli",
            "Eli says Cleo gave it to Bo",
            "Cleo gave the book to Bo",
            "Bo owns it",
            "Cleo told me she handed it to Bo. Then Bo passed it to Pip.",
            "I saw Cleo hand it to Bo",
            "I meant Bo, not Pip",
            "Bo gave it to Eli, not Eli",
            "I meant Pip instead of Cleo",
            "I meant Bo and Pip",
            "I meant him",
            "Cleo passed it to Bo?",
            "Cleo gave it to Bo if he agreed",
            "I meant Bo instead of Eli or Pip",
            "Bo got the book, not Eli",
            "Bo got it, not Pip",
            "it went to Bo, not Cleo",
            "it went to Bo if Eli let go",
            "Bo got it from Pip, not Eli",
            "Cleo might have passed it to Bo, not Eli",
            "Bo got it, not Eli, then open the door",
            "he got it, not Eli",
        ] {
            assert!(replacement(words, BO, NAMES, &prior).is_none(), "{words}");
        }
        let rival = move_claim(ELI, CLEO, ELI);
        assert!(replacement("She passed it to Bo", BO, NAMES, &rival).is_none());
        assert!(replacement(
            "I meant Pip",
            BO,
            &[CLEO, ELI, BO, "Pip Blue", "Pip Green"],
            &prior
        )
        .is_none());
        let holder = &read("Cleo says she has the drawing.")[0];
        assert!(replacement("Cleo gave it to Bo", BO, NAMES, holder).is_none());
    }

    #[test]
    fn chronology_keeps_separate_reports_and_inherits_the_object() {
        let out = move_claim(CLEO, CLEO, ELI);
        let back = move_claim(ELI, ELI, CLEO);
        for line in [
            "Cleo says she gave the drawing to Eli. Then Eli says he gave it back to Cleo.",
            "Cleo says she gave the drawing to Eli, and then Eli says he returned it to Cleo.",
            "Cleo says she lent Eli the drawing; later, Eli told me he handed it back to Cleo.",
            "First, Cleo says she gave the drawing to Eli. After that Eli says he gave it back to Cleo.",
        ]{
            assert_eq!(chain(line,None),[out.clone(),back.clone()],"{line}");
        }
        assert_eq!(
            chain("Then Eli says he passed it to Bo.", Some(&out)),
            [move_claim(ELI, ELI, BO)]
        );
        assert_eq!(
            chain(
                "Later, Cleo told me Bo handed the drawing back to her.",
                Some(&out)
            ),
            [move_claim(CLEO, BO, CLEO)]
        );
        assert_eq!(
            chain(
                "Cleo says she gave the drawing to Eli, then Eli passed it to Bo.",
                None
            ),
            [out.clone(), move_claim(CLEO, ELI, BO)]
        );
        assert_eq!(
            chain(
                "Cleo says she handed the drawing to Eli, who passed it on to Bo.",
                None
            ),
            [out.clone(), move_claim(CLEO, ELI, BO)]
        );
        let detail = "Cleo says she gave the drawing to Eli, then Eli passed it to Bo, who returned it to Cleo.";
        assert_eq!(
            chain(detail, None),
            [
                out.clone(),
                move_claim(CLEO, ELI, BO),
                move_claim(CLEO, BO, CLEO)
            ]
        );
        assert_eq!(
            chain(
                "Cleo says she gave the drawing to Eli, who then passed it on to Bo.",
                None
            ),
            [out.clone(), move_claim(CLEO, ELI, BO)]
        );
        assert!(timed("After that, Eli gave it to Bo."));
        assert!(timed("Then he handed it to Bo."));
        assert!(!timed("First, Eli gave the drawing to Bo."));
        assert!(!timed(detail));
        assert_eq!(
            chain("Later, Cleo says Eli returned it to her.", Some(&out)),
            [move_claim(CLEO, ELI, CLEO)]
        );
        assert_eq!(
            chain(
                "Then he passed it on to Bo.",
                Some(&move_claim(ELI, CLEO, ELI))
            ),
            [move_claim(ELI, ELI, BO)]
        );
    }

    #[test]
    fn the_listener_knows_a_player_witness_only_by_report() {
        for line in [
            "I saw Cleo hand the drawing to Eli.",
            "I heard Cleo gave the drawing to Eli.",
            "I heard that Cleo passed the drawing to Eli.",
            "I saw Cleo pass Eli the drawing.",
        ] {
            assert_eq!(chain(line, None), [move_claim("you", CLEO, ELI)], "{line}");
        }
        assert_eq!(
            chain("I heard Eli passed the drawing to Bo.", None),
            [move_claim("you", ELI, BO)]
        );
        assert_eq!(
            chain(
                "I saw Cleo hand the drawing to Eli. Then I heard Eli gave it back to Cleo.",
                None
            ),
            [move_claim("you", CLEO, ELI), move_claim("you", ELI, CLEO)]
        );
        assert_eq!(
            chain(
                "I heard Cleo say she gave the drawing to Eli. Then Eli handed it to Pip.",
                None
            ),
            [move_claim(CLEO, CLEO, ELI), move_claim(CLEO, ELI, NAMES[3])]
        );
    }

    #[test]
    fn single_claims_and_disagreements_are_independent_of_chronology() {
        for line in [
            "Cleo says she returned the drawing to me.",
            "Cleo says she handed the drawing over to me.",
            "Cleo says she handed me back the drawing.",
            "Cleo says she gave me the drawing back.",
            "Cleo says she passed the drawing on to me.",
        ] {
            assert!(transfers(line, BO, NAMES, None).is_none());
            assert_eq!(read(line), [move_claim(CLEO, CLEO, "you")], "{line}");
        }
        let rhea = parse("Rhea says she returned the key to me.", BO, &["Rhea", BO]).unwrap();
        assert_eq!(
            rhea[0].fact,
            Transfer {
                from: "Rhea".into(),
                to: "you".into()
            }
        );
        let claim = &read("Cleo says Eli passed the drawing to Bo.")[0];
        assert_eq!(
            followup("Eli says he gave it back to Cleo.", BO, NAMES, claim),
            Some(move_claim(ELI, ELI, CLEO))
        );
        let rivals = "Cleo says she gave the drawing to Eli, but Eli says Cleo gave it to Bo.";
        assert!(transfers(rivals, BO, NAMES, None).is_none());
        assert_eq!(read(rivals).len(), 2);
    }

    #[test]
    fn uncertain_sequencing_and_unrelated_objects_do_not_bind() {
        let claim = &read("Cleo says she gave the drawing to Eli.")[0];
        for line in [
            "Cleo says Bo gave the drawing to Eli, who gave it back to him.",
            "Cleo says Bo gave the drawing to Eli, then Eli gave it back to him.",
            "Give the drawing to Eli, then hand it to Bo.",
            "Cleo says she gave the drawing to Eli. Then pass it to Bo.",
            "Cleo says she gave the drawing to Eli. Then he passed it to Bo.",
            "Cleo says she gave the drawing to Eli. Then Eli gave the book to Bo.",
            "Cleo says she gave the drawing to Eli. Then Eli might give it to Bo.",
            "Cleo says she gave the drawing to Eli, then Eli owned the drawing.",
            "Cleo says she gave the drawing to Eli, who might have given it to Bo.",
            "Cleo says she handed the drawing to Eli and Bo.",
            "Cleo says she gave the drawing to Eli, who passed it to Bo. Unlock the door.",
            "Then I heard she passed it to Bo.",
            "I saw someone hand the drawing to Bo.",
            "I saw Cleo hand the drawing to Eli?",
            "I saw Cleo draw the drawing then grab it.",
            "I heard Pip might give the drawing to Eli.",
            "I saw Cleo hand the drawing to Eli if he asked.",
            "I heard Cleo never gave the drawing to Eli.",
            "Later Eli told me he never returned it.",
            "Cleo says she gave the drawing to Eli. Then Eli gave it to Pip, then Pip gave it to Bo, then Bo gave it to Cleo.",
        ] {
            assert!(transfers(line, BO, NAMES, Some(claim)).is_none(), "{line}");
        }
        assert!(transfers(
            "I saw Cleo hand the drawing to Eli.",
            BO,
            &["Cleo Ace", "Cleo Bee", ELI, BO],
            None
        )
        .is_none());
        assert!(transfers("Then Eli gave it back to Cleo.", BO, NAMES, None).is_none());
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
