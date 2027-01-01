//! Dialogue about the focused amendment. Only a direct request to a single
//! named recipient is eligible for delivery. The caller resolves the name.
use super::{questions::label, Engine};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Query {
    Relay(String),
    Forward { from: String, to: String },
    PassWithdrawal { from: Option<String>, to: String },
    Withdrawn,
    WithdrawalAudience,
    HeardWithdrawal(String),
    PassReinstatement { from: Option<String>, to: String },
    Reinstated,
    ReinstatementAudience,
    HeardReinstatement(String),
    Order,
    PassTimeline(String),
    TimelineSource,
    ReopenTimelines,
    TimelineFrom(String),
    TrustTimeline(String),
    CurrentVersion,
    WithdrawalFirst,
    ReinstatementFirst,
    Origin,
    Chain,
    Versions,
    Via(String),
    Confidence,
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
            Query::Relay(name)
            | Query::Forward { to: name, .. }
            | Query::PassTimeline(name)
            | Query::PassWithdrawal { to: name, .. }
            | Query::PassReinstatement { to: name, .. } => Some(name),
            _ => None,
        }
    }

    /// Includes questions about people who needn't join the conversation.
    pub fn asks_about_correction_relay(draft: &str) -> bool {
        if parse(draft).is_some() || topic_return(draft).is_some() {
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
        // A name in an account or a declined choice is a subject of
        // conversation, even when the draft cannot select one messenger.
        let mentions_timeline = words
            .iter()
            .any(|word| matches!(*word, "timeline" | "timelines"))
            || words
                .windows(2)
                .any(|pair| matches!(pair, ["what" | "which", "order"]))
            || words
                .windows(3)
                .any(|phrase| matches!(phrase, ["order" | "sequence", "of", "events"]));
        let mentions_timing = words.windows(2).any(|pair| {
            matches!(
                pair,
                ["the" | "correct" | "right" | "real", "order"]
                    | ["came" | "happened", "first" | "last"]
            )
        });
        const DISCUSSION: &[&str] = &[
            "trust",
            "trusts",
            "believe",
            "believes",
            "choose",
            "chose",
            "rather",
            "compare",
            "agree",
            "disagree",
            "according",
            "say",
            "said",
            "difference",
            "ready",
            "weighing",
            "which",
            "what",
            "who",
            "either",
            "neither",
            "or",
            "versus",
            "going",
            "decide",
        ];
        if (mentions_timeline || mentions_timing)
            && words.iter().any(|word| DISCUSSION.contains(word))
        {
            return true;
        }
        let mentions_edit = words.iter().any(|w| {
            matches!(
                *w,
                "withdrawal"
                    | "withdrawn"
                    | "withdrew"
                    | "retraction"
                    | "retracted"
                    | "reinstatement"
                    | "reinstated"
                    | "reinstate"
            )
        }) || words
            .windows(3)
            .any(|w| matches!(w, ["took" | "take", "it" | "that", "back"]))
            || words.contains(&"correction")
            || words.contains(&"corrections")
            || words
                .windows(2)
                .any(|pair| pair == ["told", "you"] || pair == ["heard", "from"])
            || words.contains(&"corrected")
            || words.windows(3).any(|w| w == ["what", "i", "changed"])
            || words
                .windows(4)
                .any(|w| w == ["what", "i", "just", "changed"]);
        const DELIVERY_WORDS: &[&str] = &[
            "forward",
            "forwarded",
            "send",
            "sent",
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
        (mentions_edit || mentions_timeline || mentions_timing)
            && words.iter().any(|word| DELIVERY_WORDS.contains(word))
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

// The caller checks the focused exchange before applying a first-person edit.
// A description of a past withdrawal can be carried to someone else, but
// doesn't itself undo a second correction.
pub(super) fn implicit_withdrawal(text: &str) -> bool {
    matches!(
        text.trim_end_matches(['.', '!']),
        "i take it back" | "i take that back"
    )
}

pub(super) fn withdraws_correction(text: &str) -> bool {
    let Some(line) = normalize(text) else {
        return false;
    };
    let q = line.trim_end_matches(['.', '!']).trim_end();
    implicit_withdrawal(q)
        || matches!(
            q,
            "scratch that correction" | "undo my last correction" | "undo that correction"
        )
        || ["i take back ", "i withdraw ", "i retract ", "take back "]
            .iter()
            .any(|prefix| q.strip_prefix(prefix).is_some_and(correction))
        || q.strip_prefix("i ")
            .unwrap_or(q)
            .strip_prefix("take ")
            .and_then(|tail| tail.strip_suffix(" back"))
            .is_some_and(correction)
}

// A denial can be answered against the current handoff without undoing
// anything. Match the whole statement so a reported or conditional denial
// cannot change the conversation's audience.
pub(super) fn denies_withdrawal(text: &str) -> bool {
    let Some(line) = normalize(text) else {
        return false;
    };
    let q = line.trim_end_matches(['.', '!']).trim_end();
    let (rest, [take, withdraw, retract]) = if let Some(rest) = q
        .strip_prefix("i didn't ")
        .or_else(|| q.strip_prefix("i did not "))
    {
        (rest, ["take ", "withdraw ", "retract "])
    } else if let Some(rest) = q.strip_prefix("i never ") {
        (rest, ["took ", "withdrew ", "retracted "])
    } else if let Some(rest) = ["i haven't ", "i have not ", "i've never ", "i have never "]
        .iter()
        .find_map(|prefix| q.strip_prefix(prefix))
    {
        (rest, ["taken ", "withdrawn ", "retracted "])
    } else {
        return false;
    };
    if let Some(tail) = rest.strip_prefix(take) {
        return tail.strip_prefix("back ").is_some_and(correction)
            || tail
                .strip_suffix(" back")
                .is_some_and(|topic| matches!(topic, "it" | "that") || correction(topic));
    }
    [withdraw, retract]
        .iter()
        .any(|verb| rest.strip_prefix(verb).is_some_and(correction))
}

// A player can stand by a correction again without repeating the handoff.
// Only a complete, unqualified statement can change the speaker's account.
pub(super) fn reinstates_correction(text: &str) -> bool {
    let Some(line) = normalize(text) else {
        return false;
    };
    let statement = line.trim_end_matches(['.', '!']).trim_end();
    let change_of_mind = after_prefix(
        statement,
        &[
            "actually, ",
            "on second thought, ",
            "i changed my mind. ",
            "i changed my mind, ",
        ],
    );
    reinstates(change_of_mind.unwrap_or(statement))
}

// A refusal to restore an account is dialogue. Keep it out of the
// general intent picker, where “I don’t want to” can mean leaving a job.
pub(super) fn declines_reinstatement(text: &str) -> bool {
    normalize(text).is_some_and(|line| refuses(line.trim_end_matches(['.', '!']).trim_end()))
}

fn refuses(q: &str) -> bool {
    let Some(action) = after_prefix(
        q,
        &[
            "i don't want to ",
            "i do not want to ",
            "i won't ",
            "i will not ",
            "i don't ",
            "i do not ",
            "please don't ",
            "don't ",
            "do not ",
        ],
    ) else {
        return false;
    };
    matches!(
        action,
        "take back my withdrawal" | "undo my withdrawal" | "stand by my correction again"
    ) || ["reinstate ", "restore "]
        .iter()
        .any(|verb| action.strip_prefix(verb).is_some_and(correction))
}

fn reinstates(q: &str) -> bool {
    matches!(
        q,
        "i take back my withdrawal"
            | "i take my withdrawal back"
            | "i'm taking back my withdrawal"
            | "i withdraw my withdrawal"
            | "i take back my retraction"
            | "i take my retraction back"
            | "i retract my withdrawal"
            | "i withdraw my retraction"
            | "i undo my withdrawal"
            | "undo my withdrawal"
            | "i stand by my correction again"
            | "i stand by my correction after all"
            | "my correction was right after all"
            | "my correction stands after all"
            | "i was right about my correction after all"
            | "let's go back to my correction"
            | "go back to my corrected version"
            | "i stand by my corrected version again"
            | "i stand by that correction again"
            | "i'm standing by my correction again"
            | "i'm going with my correction again"
            | "i'm sticking with my correction again"
            | "my correction stands again"
            | "my correction is back on"
    ) || [
        "i reinstate ",
        "i'm reinstating ",
        "reinstate ",
        "i restore ",
        "restore ",
    ]
    .iter()
    .any(|verb| q.strip_prefix(verb).is_some_and(correction))
}

fn withdrawal(topic: &str) -> bool {
    let topic = ["the ", "that ", "this "]
        .iter()
        .find_map(|a| topic.strip_prefix(a))
        .unwrap_or(topic);
    matches!(topic, "withdrawal" | "retraction")
}

// The outer option rejects an unknown topic. Within a withdrawal request,
// distinguish a named source from an unqualified reference to the last one.
fn withdrawal_source(topic: &str) -> Option<Option<&str>> {
    let topic = topic.strip_prefix("that ").unwrap_or(topic);
    if withdrawal(topic) || topic == "the correction was withdrawn" {
        return Some(None);
    }
    if matches!(
        topic,
        "my withdrawal"
            | "my retraction"
            | "i took it back"
            | "i took that back"
            | "i withdrew it"
            | "i retracted it"
    ) || ["i withdrew ", "i retracted ", "i took back "]
        .iter()
        .any(|prefix| topic.strip_prefix(prefix).is_some_and(correction))
        || topic
            .strip_prefix("i took ")
            .and_then(|t| t.strip_suffix(" back"))
            .is_some_and(correction)
    {
        return Some(Some("you"));
    }
    let source = if let Some((who, noun)) = topic.split_once("'s ") {
        withdrawal(noun).then_some(who)?
    } else {
        let (noun, who) = topic.split_once(" from ")?;
        withdrawal(noun).then_some(who)?
    };
    recipient(source).map(Some)
}

// A request to describe a change never makes that change. Resolve the
// source separately so a named messenger can't be replaced by the speaker.
fn reinstatement_source(topic: &str) -> Option<Option<&str>> {
    let topic = topic.strip_prefix("that ").unwrap_or(topic);
    if matches!(
        topic,
        "reinstatement"
            | "the reinstatement"
            | "this reinstatement"
            | "the correction was reinstated"
            | "the correction stands again"
    ) {
        return Some(None);
    }
    if topic == "my reinstatement"
        || reinstates(topic)
        || matches!(
            topic,
            "i took back my withdrawal" | "i took back my retraction"
        )
        || [
            "i reinstated ",
            "i've reinstated ",
            "i have reinstated ",
            "i restored ",
        ]
        .iter()
        .any(|prefix| topic.strip_prefix(prefix).is_some_and(correction))
    {
        return Some(Some("you"));
    }
    let source = topic
        .strip_suffix("'s reinstatement")
        .or_else(|| topic.strip_prefix("the reinstatement from "))
        .or_else(|| topic.strip_prefix("reinstatement from "))?;
    recipient(source).map(Some)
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

// An explicit source limits which correction can leave the room. An
// unrecognized name or clause must never fall back to the latest edit.
fn messenger(topic: &str) -> Option<&str> {
    if let Some((edit, who)) = topic.split_once(" from ") {
        if correction(edit.strip_suffix(" you heard").unwrap_or(edit)) || edit == "what you heard" {
            return recipient(who);
        }
    }
    if let Some((who, edit)) = topic.split_once("'s ") {
        if correction(edit) {
            return recipient(who);
        }
    }
    let report = topic.strip_prefix("what ")?;
    let (who, rest) = report.split_once(" told you")?;
    if rest.is_empty() || rest.strip_prefix(" about ").is_some_and(correction) {
        return recipient(who);
    }
    None
}

// The timeline describes which change came first, not the order in which
// a messenger heard the two reports. Only deliver an explicit request for it.
fn timeline(topic: &str) -> bool {
    matches!(
        topic,
        "which came first"
            | "which one came first"
            | "which happened first"
            | "what happened first"
            | "what came first"
            | "which came last"
            | "which happened last"
            | "what happened last"
            | "the order of events"
            | "the order they happened in"
            | "the right order"
            | "the correct order"
            | "the real order"
            | "the timeline"
            | "that timeline"
            | "this timeline"
            | "the corrected timeline"
    )
}

// The caller checks for one matching messenger in the listener's own
// accounts. Keep pronouns, uncertainty and qualifications out of the name.
fn timeline_messenger(name: &str) -> Option<&str> {
    const PRONOUNS: &[&str] = &[
        "i", "my", "his", "their", "our", "your", "both", "either", "neither", "no", "no-one",
        "one", "none", "all", "nobody", "anybody", "somebody", "whoever",
    ];
    const QUALIFIERS: &[&str] = &[
        "perhaps",
        "might",
        "should",
        "still",
        "just",
        "almost",
        "probably",
        "supposedly",
        "says",
        "said",
        "except",
        "even",
        "over",
        "possibly",
        "yet",
        "else",
        "nor",
        "vs",
        "versus",
        "rather",
        "than",
        "plus",
        "along",
        "alongside",
    ];
    if name.split_whitespace().any(|word| {
        word.ends_with("n't")
            || word.ends_with("'s")
            || PRONOUNS.contains(&word)
            || QUALIFIERS.contains(&word)
    }) {
        return None;
    }
    recipient(name)
}

fn timeline_owner(topic: &str) -> Option<&str> {
    let (owner, account) = topic.rsplit_once("'s ").or_else(|| {
        let (owner, account) = topic.rsplit_once("' ")?;
        owner.ends_with('s').then_some((owner, account))
    })?;
    matches!(
        account,
        "timeline" | "order of events" | "version of the timeline" | "sequence of events"
    )
    .then_some(owner)
}

fn timeline_from(q: &str) -> Option<&str> {
    let who = if let Some(clause) = after_prefix(
        q,
        &["what order did ", "which order did ", "what timeline did "],
    ) {
        clause
            .strip_suffix(" give you")
            .or_else(|| clause.strip_suffix(" tell you"))
            .or_else(|| clause.strip_suffix(" pass on to you"))
            .or_else(|| clause.strip_suffix(" put them in"))
            .or_else(|| clause.strip_suffix(" put things in"))
            .or_else(|| clause.strip_suffix(" report"))
            .or_else(|| clause.strip_suffix(" say things happened in"))
            .or_else(|| clause.strip_suffix(" say they happened in"))
    } else if let Some(topic) = after_prefix(
        q,
        &[
            "what was ",
            "what is ",
            "what's ",
            "can i hear ",
            "remind me of ",
        ],
    ) {
        timeline_owner(topic)
    } else if let Some((topic, name)) = q.split_once(" according to ") {
        timeline(topic).then_some(name)
    } else if let Some(clause) = q.strip_prefix("according to ") {
        let (name, topic) = clause.split_once(", ")?;
        timeline(topic).then_some(name)
    } else if let Some(clause) = q.strip_prefix("what did ") {
        clause
            .strip_suffix(" say came first")
            .or_else(|| clause.strip_suffix(" say happened first"))
            .or_else(|| clause.strip_suffix(" tell you about the timeline"))
            .or_else(|| clause.strip_suffix(" tell you about the order of events"))
    } else if let Some(clause) = q.strip_prefix("which did ") {
        clause
            .strip_suffix(" say came first")
            .or_else(|| clause.strip_suffix(" say happened first"))
    } else {
        None
    }?;
    timeline_messenger(who)
}

// A complete first-person choice is distinct from asking for someone's
// account. Doubting one messenger never endorses the other by implication.
fn trust_timeline(q: &str) -> Option<Query> {
    let topic = after_prefix(
        q,
        &[
            "i trust ",
            "i believe ",
            "i choose ",
            "i'll go with ",
            "i will go with ",
            "i'm going with ",
            "i am going with ",
            "let's go with ",
            "i'll stick with ",
            "i'll trust ",
            "i'll take ",
        ],
    )?;
    let who = timeline_owner(topic)
        .or_else(|| topic.strip_prefix("the timeline from "))
        .or_else(|| topic.strip_prefix("the order of events from "))?;
    Some(Query::TrustTimeline(timeline_messenger(who)?.into()))
}

fn timeline_source(q: &str) -> bool {
    if matches!(
        q,
        "compare their timelines"
            | "compare the timelines"
            | "compare both timelines"
            | "compare the two timelines"
            | "compare those timelines"
            | "compare their timelines again"
            | "compare their timelines for me"
            | "can we compare their timelines"
            | "can you compare their timelines"
            | "how do their timelines differ"
            | "how do the timelines differ"
            | "where do their timelines disagree"
            | "why do their timelines disagree"
            | "where do their timelines differ"
            | "do their timelines agree"
            | "do their timelines match"
            | "who gave you which timeline"
            | "who told you which timeline"
            | "what are the two timelines"
            | "which timelines did you hear"
            | "which timeline should i trust"
            | "whose timeline should i trust"
            | "which timeline do you trust"
            | "whose timeline do you trust"
            | "what order did each of them give you"
            | "what order did they each give you"
            | "how do those timelines differ"
            | "which of their timelines do you trust"
            | "do the timelines agree"
            | "do the timelines match"
            | "why don't their timelines match"
            | "why do the timelines disagree"
            | "what's the difference between their timelines"
            | "why do they disagree about which came first"
            | "do they agree on which came first"
    ) {
        return true;
    }
    let topic = after_prefix(
        q,
        &[
            "who told you about ",
            "who told you ",
            "who gave you ",
            "who explained ",
            "who passed on ",
            "who shared ",
            "how do you know ",
            "how did you find out ",
            "where did you get ",
        ],
    )
    .or_else(|| {
        after_prefix(
            q,
            &[
                "who did you hear ",
                "who did you get ",
                "who did you learn ",
            ],
        )?
        .strip_suffix(" from")
    })
    .or_else(|| q.strip_prefix("who passed ")?.strip_suffix(" on to you"));
    topic.is_some_and(|rest| {
        let message = rest
            .strip_suffix(" to you")
            .or_else(|| rest.strip_suffix(" with you"))
            .unwrap_or(rest);
        timeline(message)
            || matches!(
                message,
                "each timeline" | "the two timelines" | "both timelines" | "those timelines"
            )
    }) || q == "who put those in order for you"
}

const REQUEST_PREFIXES: &[&str] = &["can you ", "could you ", "would you ", "will you "];

fn relay(q: &str) -> Option<Query> {
    let request = after_prefix(q, REQUEST_PREFIXES)
        .or_else(|| q.strip_prefix("i want you to "))
        .unwrap_or(q);
    let request = request.strip_prefix("please ").unwrap_or(request);
    let request = request
        .strip_suffix(", please")
        .or_else(|| request.strip_suffix(" please"))
        .unwrap_or(request);
    let held = ["don't ", "do not ", "never ", "not "]
        .iter()
        .find_map(|prefix| request.strip_prefix(prefix));
    let delivery = |name: &str, topic: &str| {
        // "Tell Eli I might reinstate my correction" has no valid message.
        // Don't reinterpret part of the clause as a longer character name.
        if name.split_whitespace().any(|word| {
            word.ends_with("n't")
                || matches!(
                    word,
                    "i" | "i'm" | "i've" | "reinstate" | "reinstated" | "restore" | "restored"
                )
        }) {
            return None;
        }
        let to = recipient(name)?;
        if timeline(topic) {
            return Some(if held.is_some() {
                Query::Hold
            } else {
                Query::PassTimeline(to.into())
            });
        }
        if let Some(from) = reinstatement_source(topic) {
            return Some(if held.is_some() {
                Query::Hold
            } else {
                Query::PassReinstatement {
                    from: from.map(str::to_owned),
                    to: to.into(),
                }
            });
        }
        if let Some(from) = withdrawal_source(topic) {
            return Some(if held.is_some() {
                Query::Hold
            } else {
                Query::PassWithdrawal {
                    from: from.map(str::to_owned),
                    to: to.into(),
                }
            });
        }
        let source = if correction(topic) {
            None
        } else {
            Some(messenger(topic)?)
        };
        if held.is_some() {
            Some(Query::Hold)
        } else if let Some(from) = source {
            Some(Query::Forward {
                from: from.into(),
                to: to.into(),
            })
        } else {
            Some(Query::Relay(to.into()))
        }
    };
    let request = held.unwrap_or(request);
    if let Some(rest) = request.strip_prefix("tell ") {
        for (index, _) in rest.match_indices(' ') {
            let topic = &rest[index + 1..];
            if let Some(query) = delivery(
                &rest[..index],
                topic.strip_prefix("about ").unwrap_or(topic),
            ) {
                return Some(query);
            }
        }
    }
    if let Some(rest) = request.strip_prefix("let ") {
        let (name, topic) = rest.split_once(" know ")?;
        return delivery(name, topic.strip_prefix("about ").unwrap_or(topic));
    }
    if let Some(rest) = request.strip_prefix("share ") {
        if let Some((topic, name)) = rest.split_once(" with ") {
            return delivery(name, topic);
        }
    }
    let (action, name) = request.rsplit_once(" to ")?;
    let topic = [
        "pass on ",
        "pass along ",
        "pass ",
        "relay ",
        "forward ",
        "send ",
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
    delivery(name, topic)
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
        Query::PassReinstatement { from, to }
            if from.as_deref().is_none_or(|name| name == "you") =>
        {
            Some(Query::HeardReinstatement(to))
        }
        Query::PassWithdrawal { from, to } if from.as_deref().is_none_or(|name| name == "you") => {
            Some(Query::HeardWithdrawal(to))
        }
        _ => None,
    }
}

fn provenance(q: &str) -> Option<Query> {
    // A question can refer to the last message by a pronoun. A command
    // always needs the correction or the name of the messenger.
    let about = |prefixes: &[&str], suffixes: &[&str]| {
        prefixes
            .iter()
            .filter_map(|start| q.strip_prefix(start))
            .any(|rest| {
                suffixes
                    .iter()
                    .filter_map(|end| rest.strip_suffix(end))
                    .any(|topic| correction(topic) || matches!(topic, "it" | "that" | "this"))
            })
    };
    if matches!(
        q,
        "who first corrected that"
            | "who first corrected it"
            | "who corrected it first"
            | "who made the first correction"
            | "who originally corrected it"
            | "who originally corrected that"
            | "who was the first to correct it"
            | "who did you hear it from originally"
    ) || about(
        &[
            "who first made ",
            "who originally made ",
            "who originally reported ",
            "who started ",
            "who was the original source of ",
            "who is the original source of ",
            "who made ",
            "who first shared ",
            "who first passed on ",
        ],
        &[""],
    ) || about(
        &["where did ", "where does "],
        &[" come from", " start", " originally come from"],
    ) || about(&["who did "], &[" start with", " come from originally"])
    {
        return Some(Query::Origin);
    }
    if matches!(
        q,
        "who told whom"
            | "who told who"
            | "who heard it from whom"
            | "who told them"
            | "who told them that"
            | "who told you and who told them"
            | "who was in the chain"
            | "how did word get to you"
    ) || about(
        &["how did "],
        &[
            " reach you",
            " get to you",
            " make it to you",
            " spread",
            " travel",
        ],
    ) || about(
        &[
            "who told whom about ",
            "who told who about ",
            "who else passed on ",
        ],
        &[""],
    ) || about(&["who passed ", "who else passed "], &[" along", " on"])
        || about(&["who heard "], &[" from whom", " from who"])
    {
        return Some(Query::Chain);
    }
    if matches!(
        q,
        "is that firsthand"
            | "is that secondhand"
            | "is that just hearsay"
            | "did you hear that yourself or did someone tell you"
    ) || about(
        &["did you hear ", "did you get "],
        &[
            " firsthand",
            " first hand",
            " directly",
            " secondhand",
            " second hand",
            " from me",
        ],
    ) || about(
        &[
            "how sure are you about ",
            "how confident are you about ",
            "can you trust ",
            "do you trust ",
            "are you sure about ",
        ],
        &[""],
    ) {
        return Some(Query::Confidence);
    }
    None
}

// A speaker can repeat one account without vouching for it. The caller
// resolves a name against the current cast and the sources this speaker heard.
fn versions(q: &str) -> Option<Query> {
    if matches!(
        q,
        "who said what"
            | "who told you what"
            | "who told you which version"
            | "who told you which story"
            | "who gave you which version"
            | "which versions did you hear"
            | "what versions did you hear"
            | "what are the two versions"
            | "what did each of them tell you"
            | "what did each person say"
            | "what did they each tell you"
            | "what did they each say"
            | "where do the accounts disagree"
    ) {
        return Some(Query::Versions);
    }
    let pair = q
        .strip_prefix("compare ")
        .or_else(|| q.strip_prefix("can you compare "))
        .or_else(|| q.strip_prefix("how do ")?.strip_suffix(" differ"));
    if let Some(topic) = pair {
        let noun = ["the two ", "the ", "these ", "those ", "both "]
            .iter()
            .find_map(|article| topic.strip_prefix(article))?;
        return matches!(noun, "corrections" | "versions" | "accounts").then_some(Query::Versions);
    }
    let who = if let Some(rest) = q.strip_prefix("what did ") {
        rest.strip_suffix(" tell you")
            .or_else(|| rest.strip_suffix(" say"))
            .or_else(|| rest.strip_prefix("you hear from "))
            .or_else(|| {
                let (who, about) = rest
                    .split_once(" tell you about ")
                    .or_else(|| rest.split_once(" say about "))?;
                correction(about).then_some(who)
            })?
    } else if let Some(rest) = q
        .strip_prefix("what was ")
        .or_else(|| q.strip_prefix("what's "))
    {
        let (who, noun) = rest.rsplit_once("'s ")?;
        if !matches!(noun, "version" | "account" | "correction") {
            return None;
        }
        who
    } else {
        let rest = q.strip_prefix("which ")?;
        let (what, who) = rest
            .split_once(" came from ")
            .or_else(|| rest.split_once(" did you hear from "))
            .or_else(|| rest.strip_suffix(" tell you")?.split_once(" did "))?;
        if !matches!(what, "version" | "account" | "correction" | "story" | "one") {
            return None;
        }
        who
    };
    let name = if matches!(who, "i" | "me") {
        "you"
    } else {
        recipient(who)?
    };
    Some(Query::Via(name.into()))
}

// Hearing a message first is different from saying its event happened
// first. Keep reports about delivery order out of the player's clarifications.
fn timing_question(q: &str) -> Option<Query> {
    match q {
        "which came first"
        | "which one came first"
        | "which came last"
        | "which happened first"
        | "which happened last"
        | "which was earlier"
        | "which came first, the withdrawal or the reinstatement"
        | "which came first, the reinstatement or the withdrawal"
        | "which did you hear first"
        | "which one did you hear first"
        | "which did you hear last"
        | "which reached you first"
        | "which reached you last"
        | "which message arrived first"
        | "what did you hear first"
        | "what did you hear last"
        | "what order did you hear them in"
        | "in what order did you hear them"
        | "did you hear them out of order"
        | "did the withdrawal come first"
        | "did the reinstatement come first"
        | "did the withdrawal reach you first"
        | "did the reinstatement reach you first"
        | "did you get them out of order"
        | "did those messages arrive out of order"
        | "did you hear that withdrawal late"
        | "did you hear that reinstatement late" => Some(Query::Order),
        "which version stands now"
        | "which version stands"
        | "which version still stands"
        | "what version are you going by"
        | "which one stands now"
        | "which version is current"
        | "which account stands now"
        | "where does my correction stand"
        | "does my correction still stand"
        | "does that correction still stand"
        | "is my correction still withdrawn"
        | "what's the latest on my correction"
        | "which version are you going by"
        | "which version are you going with now"
        | "which version do you have now"
        | "which version is up to date" => Some(Query::CurrentVersion),
        _ => None,
    }
}

// Recognize both clauses in full. A player can date two messages without
// taking back a correction again or sending a message to another listener.
fn clarification(q: &str) -> Option<Query> {
    use Query::{ReinstatementFirst, WithdrawalFirst};
    let q = after_prefix(q, &["actually, ", "to be clear, ", "no, "]).unwrap_or(q);
    let notice = |part: &str| match part {
        "the withdrawal"
        | "that withdrawal"
        | "my withdrawal"
        | "the retraction"
        | "i took it back"
        | "i took back my correction"
        | "i withdrew it"
        | "i withdrew my correction"
        | "i retracted my correction" => Some(WithdrawalFirst),
        "the reinstatement"
        | "that reinstatement"
        | "my reinstatement"
        | "i reinstated it"
        | "i reinstated my correction"
        | "i restored my correction"
        | "i stood by my correction again"
        | "i stood by it again" => Some(ReinstatementFirst),
        _ => None,
    };
    for ending in [
        " came first",
        " happened first",
        " was first",
        " was old news",
        " is old news",
        " was earlier",
    ] {
        if let Some(earlier) = q.strip_suffix(ending) {
            return notice(earlier);
        }
    }
    if let Some(later) = q
        .strip_suffix(" came later")
        .or_else(|| q.strip_suffix(" came last"))
    {
        return match notice(later)? {
            ReinstatementFirst => Some(WithdrawalFirst),
            WithdrawalFirst => Some(ReinstatementFirst),
            _ => None,
        };
    }
    let (earlier, later) = if let Some(clause) = q.strip_prefix("before ") {
        let (later, earlier) = clause.split_once(", ")?;
        (earlier, later)
    } else if let Some(clause) = q.strip_prefix("after ") {
        clause.split_once(", ")?
    } else if let Some((later, earlier)) = q.split_once(" after ") {
        (earlier, later.strip_suffix(" came").unwrap_or(later))
    } else if let Some((earlier, later)) = q.split_once(" before ") {
        (earlier.strip_suffix(" came").unwrap_or(earlier), later)
    } else {
        let (first, next) = q
            .split_once(", then ")
            .or_else(|| q.split_once(" and then "))
            .or_else(|| q.split_once(". then "))?;
        let first = first
            .strip_prefix("first ")
            .or_else(|| first.strip_suffix(" first"))
            .unwrap_or(first);
        (first, next)
    };
    let first = notice(earlier)?;
    (first != notice(later)?).then_some(first)
}

fn change_question(q: &str) -> Option<Query> {
    if [
        "who reinstated ",
        "who restored ",
        "did i reinstate ",
        "did i restore ",
    ]
    .iter()
    .any(|prefix| q.strip_prefix(prefix).is_some_and(correction))
        || q.strip_prefix("was ")
            .and_then(|rest| {
                rest.strip_suffix(" reinstated")
                    .or_else(|| rest.strip_suffix(" restored"))
            })
            .is_some_and(|item| correction(item) || matches!(item, "it" | "that"))
        || q.strip_prefix("does ")
            .and_then(|rest| rest.strip_suffix(" stand again"))
            .is_some_and(correction)
    {
        return Some(Query::Reinstated);
    }
    if matches!(
        q,
        "who took it back" | "who took that back" | "was it withdrawn" | "was that withdrawn"
    ) || ["who withdrew ", "who retracted ", "who took back "]
        .iter()
        .any(|prefix| q.strip_prefix(prefix).is_some_and(correction))
        || q.strip_prefix("was ")
            .and_then(|s| {
                s.strip_suffix(" withdrawn")
                    .or_else(|| s.strip_suffix(" retracted"))
            })
            .is_some_and(correction)
    {
        return Some(Query::Withdrawn);
    }
    let (who, topic) = if let Some(topic) = q
        .strip_prefix("who heard ")
        .or_else(|| q.strip_prefix("who knows "))
        .or_else(|| q.strip_prefix("who else heard "))
        .or_else(|| q.strip_prefix("who else knows "))
    {
        ("who", topic)
    } else if let Some(rest) = q.strip_prefix("has ").or_else(|| q.strip_prefix("have ")) {
        rest.split_once(" heard ")?
    } else {
        let rest = q.strip_prefix("did ")?;
        rest.split_once(" hear ")
            .or_else(|| rest.split_once(" find out "))?
    };
    let topic = topic.strip_prefix("about ").unwrap_or(topic);
    if matches!(reinstatement_source(topic), Some(None | Some("you"))) {
        return match who {
            "who" => Some(Query::ReinstatementAudience),
            "you" => Some(Query::Reinstated),
            _ => Some(Query::HeardReinstatement(recipient(who)?.into())),
        };
    }
    if !matches!(withdrawal_source(topic)?, None | Some("you")) {
        return None;
    }
    match who {
        "who" => Some(Query::WithdrawalAudience),
        "you" => Some(Query::Withdrawn),
        _ => Some(Query::HeardWithdrawal(recipient(who)?.into())),
    }
}

fn ask(q: &str) -> Option<Query> {
    if let Some(name) = timeline_from(q) {
        return Some(Query::TimelineFrom(name.into()));
    }
    if timeline_source(q) {
        return Some(Query::TimelineSource);
    }
    if let Some(query) = timing_question(q).or_else(|| change_question(q)) {
        return Some(query);
    }
    if matches!(
        q,
        "who told you that"
            | "who told you about it"
            | "who passed it on to you"
            | "who passed that on to you"
            | "who did you get that from"
            | "where did you hear it"
    ) || [
        "who told you ",
        "who passed on ",
        "who relayed ",
        "did you hear ",
    ]
    .iter()
    .any(|prefix| {
        q.strip_prefix(prefix)
            .is_some_and(|topic| correction(topic.strip_prefix("about ").unwrap_or(topic)))
    }) {
        return Some(Query::Source);
    }
    if [
        "who did you hear ",
        "who did you get ",
        "who did you learn ",
    ]
    .iter()
    .any(|prefix| {
        q.strip_prefix(prefix)
            .and_then(|tail| tail.strip_suffix(" from"))
            .is_some_and(|topic| correction(topic) || matches!(topic, "that" | "it"))
    }) {
        return Some(Query::Source);
    }
    provenance(q).or_else(|| versions(q))
}

fn normalize(text: &str) -> Option<String> {
    if text.len() > 512 || text.contains(['\n', '\r']) {
        return None;
    }
    Some(
        text.to_lowercase()
            .replace('’', "'")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn after_prefix<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|prefix| {
        text.get(..prefix.len())?
            .eq_ignore_ascii_case(prefix)
            .then(|| text[prefix.len()..].trim())
    })
}

// Return the actual item and question for both the live speaker and replay.
// A topic change can only introduce a question, never delivery or assent.
pub(in super::super) fn topic_return(text: &str) -> Option<(&str, &str)> {
    if text.len() > 512 || text.contains(['\n', '\r']) {
        return None;
    }
    let (topic, question) = text
        .split_once([',', ':', '—', '–'])
        .or_else(|| text.split_once(" - "))?;
    let item = after_prefix(
        topic.trim(),
        &["back to ", "going back to ", "about ", "as for ", "on "],
    )?;
    let item = after_prefix(item, &["the ", "a ", "an "]).unwrap_or(item);
    label(&item.to_lowercase())?;
    let question = question.trim();
    let line = normalize(question)?;
    ask(line.trim_end_matches(['?', '.', '!']).trim_end())?;
    Some((item, question))
}

pub(super) fn parse(text: &str) -> Option<Query> {
    let line = normalize(text)?;
    let q = line.trim_end_matches(['?', '.', '!']).trim_end();
    if !line.contains('?') {
        // Declining both accounts withdraws an earlier choice. Asking
        // for time to think only displays what the listener remembers.
        if matches!(
            q,
            "i trust neither timeline"
                | "i don't believe either timeline"
                | "i don't trust either timeline"
                | "i don't trust either of their timelines"
                | "i do not trust either timeline"
                | "i no longer trust either timeline"
                | "i don't trust either timeline anymore"
                | "i don't believe either of their timelines"
                | "i take back my timeline choice"
                | "forget my timeline choice"
                | "i withdraw my timeline choice"
        ) {
            return Some(Query::ReopenTimelines);
        }
        if let Some(query) = trust_timeline(q) {
            return Some(query);
        }
        if matches!(
            q,
            "i'm not ready to choose a timeline"
                | "i'm not ready to choose a timeline yet"
                | "i'm not ready to pick a timeline yet"
                | "i haven't picked a timeline yet"
                | "i'm not ready to choose between their timelines"
                | "i'm not ready to choose between their timelines yet"
                | "i'm undecided about the timeline"
                | "i haven't chosen a timeline yet"
                | "i haven't settled on a timeline"
                | "i'm not sure which timeline to trust"
                | "i don't know which timeline to trust"
                | "i don't know whose timeline to trust"
                | "i need more time to choose a timeline"
                | "i don't want to pick a timeline yet"
                | "i can't decide which timeline to trust"
                | "i can't tell which timeline to trust"
                | "i'm still weighing both timelines"
                | "keep both timelines open"
                | "let's keep both timelines open"
                | "their timelines don't match"
                | "their timelines disagree"
                | "those timelines don't match"
        ) {
            return Some(Query::TimelineSource);
        }
        if let Some(query) = clarification(q) {
            return Some(query);
        }
        if refuses(q) {
            return Some(Query::Hold);
        }
        if let Some(query) = updated_report(q) {
            return Some(query);
        }
    }
    if let Some(query) = old_report(q, line.contains('?')) {
        return Some(query);
    }
    let query = ask(q).or_else(|| past_delivery(q)).or_else(|| relay(q))?;
    if line.contains('?') {
        match query {
            Query::PassWithdrawal { .. } | Query::PassReinstatement { .. } => return None,
            // “Can you tell Cleo which came first?” requests delivery.
            // “Tell Cleo which came first?” needs confirmation.
            Query::PassTimeline(_)
                if after_prefix(q, REQUEST_PREFIXES).is_none()
                    || line
                        .strip_suffix('?')
                        .is_none_or(|request| request.trim_end() != q) =>
            {
                return None
            }
            _ => {}
        }
    }
    Some(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_a_timeline_choice_requires_an_explicit_private_statement() {
        for line in [
            "I trust neither timeline.",
            "I don’t trust either timeline.",
            "I don’t trust either of their timelines.",
            "I take back my timeline choice.",
            "I no longer trust either timeline.",
        ] {
            assert_eq!(parse(line), Some(Query::ReopenTimelines), "{line}");
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for line in [
            "I don’t trust either timeline?",
            "Cleo says I don’t trust either timeline.",
            "“I don’t trust either timeline.”",
            "If I don’t trust either timeline, what happens?",
            "I’m not ready to choose a timeline yet.",
        ] {
            assert_ne!(parse(line), Some(Query::ReopenTimelines), "{line}");
        }
    }

    #[test]
    fn hearing_a_messengers_order_keeps_their_name_out_of_the_audience() {
        for (draft, label) in [
            ("What order did Cleo give you?", "cleo"),
            ("What order did Cleo Moss give you?", "cleo moss"),
            ("What order did Cleo put them in?", "cleo"),
            ("What did Cleo tell you about the timeline?", "cleo"),
            ("Which came first according to Bo?", "bo"),
            ("According to Bo, what happened first?", "bo"),
            ("What was Val O’Neil’s timeline?", "val o'neil"),
            ("What’s Cleo Moss’ timeline?", "cleo moss"),
            ("Which did Bo say came first?", "bo"),
            ("What did Bo say happened first?", "bo"),
            ("What order did Bo say they happened in?", "bo"),
        ] {
            assert_eq!(
                parse(draft),
                Some(Query::TimelineFrom(label.into())),
                "{draft}"
            );
            assert!(Engine::asks_about_correction_relay(draft));
            assert_eq!(Engine::correction_relay_target(draft), None);
            let full = format!("Back to the swatch, {draft}");
            assert_eq!(topic_return(&full), Some(("swatch", draft)));
            assert!(Engine::asks_about_correction_relay(&full));
            assert_eq!(Engine::correction_relay_target(&full), None);
        }
        assert_eq!(
            parse("What did Cleo tell you?"),
            Some(Query::Via("cleo".into()))
        );
        assert_eq!(parse("What’s Bo’s version?"), Some(Query::Via("bo".into())));
    }

    #[test]
    fn a_timeline_choice_needs_one_named_messenger_and_a_complete_statement() {
        for (draft, name) in [
            ("I trust Cleo’s timeline.", "cleo"),
            ("I trust Cleo Moss's timeline!", "cleo moss"),
            ("I’ll go with Bo’s order of events.", "bo"),
            ("I trust the timeline from Bo.", "bo"),
            ("I'm going with Val O’Neil's timeline.", "val o'neil"),
            ("I believe Cleo’s version of the timeline.", "cleo"),
            ("I choose Cleo Moss’ timeline.", "cleo moss"),
        ] {
            assert_eq!(
                parse(draft),
                Some(Query::TrustTimeline(name.into())),
                "{draft}"
            );
            assert!(Engine::asks_about_correction_relay(draft));
            assert_eq!(Engine::correction_relay_target(draft), None);
            assert_eq!(topic_return(&format!("Back to the drawing, {draft}")), None);
        }
        for draft in [
            "I trust Cleo’s timeline?",
            "Should I trust Cleo’s timeline?",
            "I don’t trust Cleo’s timeline.",
            "I won't trust Bo's timeline.",
            "I trust neither Bo's nor Cleo's timeline.",
            "I trust her timeline.",
            "I trust Cleo or Bo’s timeline.",
            "I trust the timeline from Cleo rather than Bo.",
            "I trust Cleo versus Bo’s timeline.",
            "I trust the timeline from Bo rather than Cleo.",
            "I trust Cleo versus Bo’s timeline.",
            "I trust either Cleo’s or Bo’s timeline.",
            "I trust Cleo’s timeline and Bo’s timeline.",
            "I trust Cleo's timeline over Bo's.",
            "I trust the timeline from Sol or Cleo.",
            "I trust Cleo’s timeline if you can verify it.",
            "If I trust Cleo’s timeline, won’t she get the swatch?",
            "I might trust Cleo’s timeline.",
            "I trust maybe Cleo’s timeline.",
            "I trust Bo’s timeline. Tell Cleo the right order.",
            "I trust Bo’s timeline, but don't tell Cleo.",
            "Back to the drawing, I trust Bo’s timeline.",
            "She said “I trust Bo’s timeline.”",
            "“I trust Cleo’s timeline.”",
            "I trust Cleo's timeline
unless she changes her story.",
            "Cleo said she trusts Bo's timeline.",
            "What order did Bo and Cleo give you?",
            "What order did she give you?",
        ] {
            assert_eq!(parse(draft), None, "{draft}");
            assert_eq!(topic_return(draft), None, "{draft}");
            assert!(Engine::asks_about_correction_relay(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None, "{draft}");
        }
        assert_eq!(parse("I trust Cleo."), None);
        assert_eq!(parse("I trust Bo’s account."), None);
        assert_eq!(parse("I trust Cleo’s correction."), None);
        assert_eq!(
            parse("What order did you hear them in?"),
            Some(Query::Order)
        );
        assert_eq!(
            parse("Tell Bo which came first."),
            Some(Query::PassTimeline("bo".into()))
        );
        assert!(!Engine::asks_about_correction_relay(
            "Cleo orders the guests a drink."
        ));
    }

    #[test]
    fn comparing_and_deferring_never_picks_a_winner() {
        for line in [
            "Compare their timelines.",
            "Who told you which came first?",
            "Where do their timelines disagree?",
            "What order did they each give you?",
            "How do their timelines differ?",
            "Who gave you which timeline?",
            "Who did you hear both timelines from?",
            "Whose timeline should I trust?",
            "I'm not ready to choose a timeline yet.",
            "I can’t decide which timeline to trust.",
            "Let’s keep both timelines open.",
            "Their timelines don’t match.",
        ] {
            assert_eq!(parse(line), Some(Query::TimelineSource), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        assert_eq!(
            topic_return("Back to the drawing, compare their timelines."),
            Some(("drawing", "compare their timelines."))
        );
        assert_eq!(
            topic_return("Back to the drawing, I don’t trust either timeline."),
            None
        );
        assert_eq!(parse("Compare their accounts."), None);
        assert_eq!(parse("Compare the two accounts."), Some(Query::Versions));
        assert_eq!(parse("Compare their train schedules."), None);
        assert!(!Engine::asks_about_correction_relay(
            "Cleo, visit the timeline exhibit."
        ));
    }

    #[test]
    fn give_the_timeline_to_a_single_named_recipient_only_on_request() {
        for draft in [
            "Tell Cleo which came first.",
            "Tell Cleo the right order.",
            "Could you please tell Cleo what happened first?",
            "Can you tell Cleo which came first?",
            "Pass the timeline on to Cleo.",
            "Would you pass along the order of events to Cleo, please?",
            "Let Cleo know which one came first!",
            "Tell Cleo about the timeline.",
            "Please share the corrected timeline with Cleo.",
            "Explain which happened first to Cleo.",
            "Forward the correct order to Cleo.",
        ] {
            assert_eq!(
                parse(draft),
                Some(Query::PassTimeline("cleo".into())),
                "{draft}"
            );
            assert_eq!(
                Engine::correction_relay_target(draft).as_deref(),
                Some("cleo"),
                "{draft}"
            );
            assert!(Engine::asks_about_correction_relay(draft), "{draft}");
        }
        assert_eq!(
            parse("Pass the timeline on to Bo."),
            Some(Query::PassTimeline("bo".into()))
        );
        assert_eq!(
            parse("Tell Bo what happened first."),
            Some(Query::PassTimeline("bo".into()))
        );
        assert_eq!(
            parse("  TeLl  Val O’Neil  which came first!"),
            Some(Query::PassTimeline("val o'neil".into()))
        );
        assert_eq!(
            parse("Don’t tell Cleo which came first."),
            Some(Query::Hold)
        );
        assert_eq!(
            parse("Please do not pass the timeline on to Eli."),
            Some(Query::Hold)
        );
    }

    #[test]
    fn a_question_about_the_timeline_source_can_return_to_a_subject_privately() {
        for question in [
            "Who told you which came first?",
            "Who gave you that timeline?",
            "Who told you the right order?",
            "How do you know what happened first?",
            "Who shared the timeline with you?",
            "Who passed the timeline on to you?",
            "Who did you hear the order of events from?",
            "Who explained the correct order to you?",
        ] {
            assert_eq!(parse(question), Some(Query::TimelineSource), "{question}");
            assert!(Engine::asks_about_correction_relay(question));
            assert_eq!(Engine::correction_relay_target(question), None);
            let draft = format!("Back to the swatch, {question}");
            assert_eq!(topic_return(&draft), Some(("swatch", question)));
            assert!(Engine::asks_about_correction_relay(&draft));
            assert_eq!(Engine::correction_relay_target(&draft), None);
        }
        assert_eq!(parse("Who told you that?"), Some(Query::Source));
        assert_eq!(parse("Which did you hear first?"), Some(Query::Order));
        assert_eq!(parse("Who told you which version?"), Some(Query::Versions));
        assert_eq!(
            parse("Who told you what happened first on the train?"),
            None
        );
    }

    #[test]
    fn keep_an_uncertain_or_discussed_timeline_in_the_current_conversation() {
        for draft in [
            "Tell Cleo which came first?",
            "Did you tell Cleo which came first?",
            "Have you shared that timeline with Cleo?",
            "Should I tell Cleo which came first?",
            "Could you tell Cleo which came first? Or Bo?",
            "Can you tell Cleo which came first??",
            "Tell Cleo what you think happened first.",
            "Tell Cleo which came first if Bo agrees.",
            "Would you tell Cleo the right order unless Bo objects?",
            "If I trust Bo, tell Cleo what happened first.",
            "Tell Cleo or Bo which came first.",
            "Please share the timeline with Bo and Cleo.",
            "Pass the timeline on to them.",
            "Pass the timeline on to Bo then tell Cleo.",
            "Tell Cleo which came first. Pass the correction to Bo.",
            "“Tell Cleo which came first.”",
            "Cleo said, ‘Pass the timeline on to Bo.’",
            "Let Cleo know which came first but only if she asks.",
            "Back to the drawing, tell Cleo the right order.",
            "I don't want you to tell Cleo the right order.",
            "Please tell Cleo which came first.
Don't tell Bo.",
        ] {
            assert!(Engine::asks_about_correction_relay(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None, "{draft}");
            assert_eq!(parse(draft), None, "{draft}");
            assert_eq!(topic_return(draft), None, "{draft}");
        }
        assert!(!Engine::asks_about_correction_relay(
            "Tell Cleo the train is here."
        ));
        assert_eq!(parse("Tell Cleo which did you hear first."), None);
    }

    #[test]
    fn ordering_questions_are_private_even_after_a_topic_return() {
        for line in [
            "Which came first?",
            "Which did you hear first?",
            "Did the withdrawal come first?",
            "Which came first, the withdrawal or the reinstatement?",
            "In what order did you hear them?",
            "Did you hear them out of order?",
        ] {
            assert_eq!(parse(line), Some(Query::Order), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
            let draft = format!("Back to the drawing, {line}");
            assert_eq!(topic_return(&draft), Some(("drawing", line)));
            assert_eq!(Engine::correction_relay_target(&draft), None);
        }
        for line in [
            "Which version stands now?",
            "Which version are you going by?",
            "Where does my correction stand?",
            "What’s the latest on my correction?",
            "Does that correction still stand?",
        ] {
            assert_eq!(parse(line), Some(Query::CurrentVersion), "{line}");
            assert_eq!(Engine::correction_relay_target(line), None);
            assert_eq!(
                topic_return(&format!("About the swatch: {line}")),
                Some(("swatch", line))
            );
        }
    }

    #[test]
    fn dating_the_two_updates_does_not_repeat_either_of_them() {
        for line in [
            "The withdrawal came first.",
            "Actually, the reinstatement came later.",
            "I took it back before I reinstated it.",
            "I reinstated my correction after I withdrew it.",
            "I took it back first, then I stood by it again.",
            "That withdrawal was old news.",
            "The withdrawal came before the reinstatement.",
            "After I withdrew it, I reinstated it.",
            "First I took it back, then I reinstated it.",
        ] {
            assert_eq!(parse(line), Some(Query::WithdrawalFirst), "{line}");
            assert!(!withdraws_correction(line));
            assert!(!reinstates_correction(line));
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for line in [
            "The reinstatement came first.",
            "To be clear, the withdrawal came last.",
            "I took it back after I reinstated it.",
            "I reinstated it before I withdrew it.",
            "I reinstated my correction. Then I took it back.",
            "That reinstatement was old news.",
            "The withdrawal came after the reinstatement.",
            "Before I withdrew it, I reinstated it.",
        ] {
            assert_eq!(parse(line), Some(Query::ReinstatementFirst), "{line}");
            assert!(!withdraws_correction(line));
            assert!(!reinstates_correction(line));
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for line in [
            "The withdrawal came first?",
            "Did I take it back before I reinstated it?",
            "I heard the withdrawal first.",
            "You heard the reinstatement first.",
            "The withdrawal didn't come first.",
            "I never took it back before I reinstated it.",
            "I might have withdrawn it before I reinstated it.",
            "I took it back before I reinstated it if Bo’s right.",
            "I withdrew it before I retracted my correction.",
            "I took it back before I reinstated it. Then tell Bo.",
            "Cleo said “The withdrawal came first.”",
            "Tell Cleo the withdrawal came first.",
            "Pass the reinstatement on to Cleo before I take it back.",
            "Back to the box, the reinstatement came first.",
        ] {
            assert_eq!(parse(line), None, "{line}");
            assert_eq!(topic_return(line), None, "{line}");
            assert_eq!(Engine::correction_relay_target(line), None, "{line}");
        }
    }

    #[test]
    fn a_direct_withdrawal_is_local_and_requires_a_clear_statement() {
        for draft in [
            "I take back my correction.",
            "I take that correction back.",
            "Take that correction back.",
            "Undo that correction.",
            "Undo my last correction!",
            "Scratch that correction.",
            "I withdraw my correction.",
            "I retract that correction.",
            "I take it back.",
            "I take that back!",
        ] {
            assert!(withdraws_correction(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None);
        }
        for draft in [
            "I take it back?",
            "I take back my correction?",
            "I don't take it back.",
            "I take back my correction if she agrees.",
            "I took it back.",
            "She said I take it back.",
            "I take back my scarf.",
            "Tell Eli I took it back.",
        ] {
            assert!(!withdraws_correction(draft), "{draft}");
        }
    }

    #[test]
    fn a_denial_neither_undoes_nor_delivers_a_correction() {
        for draft in [
            "I didn’t take back my correction.",
            "I did not take my correction back.",
            "I didn't retract that correction.",
            "I never withdrew my correction.",
            "I haven't retracted the correction.",
            "I haven’t taken it back.",
            "I have never withdrawn my correction.",
            "I never took it back.",
            "I didn't take that back!",
        ] {
            assert!(denies_withdrawal(draft), "{draft}");
            assert!(!withdraws_correction(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None, "{draft}");
        }
        for draft in [
            "I didn't take back my correction?",
            "Didn't I take it back?",
            "I didn't not take it back.",
            "I never said I didn't withdraw my correction.",
            "I didn't take it back unless you asked.",
            "I didn't take back the scarf.",
            "I didn't withdraw my application.",
            "I didn't take my correction back. Tell Eli.",
            "Tell Eli I didn't take it back.",
            "Cleo didn't take back my correction.",
            "I never took it back and I never will.",
        ] {
            assert!(!denies_withdrawal(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None, "{draft}");
        }
    }

    #[test]
    fn only_a_direct_request_can_deliver_a_withdrawal() {
        for (draft, source) in [
            ("Tell Eli I took it back.", Some("you")),
            ("Let Eli know that I withdrew my correction.", Some("you")),
            ("Please tell Eli I took my correction back.", Some("you")),
            ("Share my retraction with Eli.", Some("you")),
            ("Pass Bo’s withdrawal on to Eli.", Some("bo")),
            (
                "Forward the retraction from Bo Wren to Eli.",
                Some("bo wren"),
            ),
            ("Tell Eli about Cleo’s withdrawal.", Some("cleo")),
            ("Pass along the withdrawal to Eli.", None),
        ] {
            assert_eq!(
                parse(draft),
                Some(Query::PassWithdrawal {
                    from: source.map(str::to_owned),
                    to: "eli".into(),
                }),
                "{draft}"
            );
            assert_eq!(
                Engine::correction_relay_target(draft).as_deref(),
                Some("eli")
            );
        }
        assert_eq!(parse("Don't tell Eli I took it back."), Some(Query::Hold));
        for draft in [
            "Tell Eli I took it back?",
            "Could you tell Eli I took it back?",
            "Did you tell Eli I took it back?",
            "If I ask, tell Eli I withdrew my correction.",
            "I heard ‘Tell Eli I took it back.’",
            "Tell Eli I took it back unless Cleo objects.",
            "Tell Eli and Bo I took it back.",
            "Tell Eli I never took it back.",
            "Pass Bo's withdrawal on to Eli or Cleo.",
            "Pass Bo's withdrawal on to Eli if he asks.",
            "Pass the withdrawal from Bo and Cleo to Eli.",
        ] {
            assert!(Engine::asks_about_correction_relay(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None, "{draft}");
        }
    }

    #[test]
    fn withdrawal_questions_keep_the_speaker_and_audience_separate() {
        for question in [
            "Was that correction withdrawn?",
            "Who took it back?",
            "Who retracted the correction?",
            "Did you hear I took it back?",
            "Did you hear about the withdrawal?",
        ] {
            assert_eq!(parse(question), Some(Query::Withdrawn), "{question}");
            assert_eq!(Engine::correction_relay_target(question), None);
        }
        for question in [
            "Who heard I took it back?",
            "Who heard that withdrawal?",
            "Who knows I withdrew it?",
            "Who heard about the withdrawal?",
            "Who else knows I took my correction back?",
        ] {
            assert_eq!(
                parse(question),
                Some(Query::WithdrawalAudience),
                "{question}"
            );
            assert_eq!(Engine::correction_relay_target(question), None);
        }
        for question in [
            "Did Eli hear I took it back?",
            "Did Eli hear about the withdrawal?",
            "Has Eli heard I withdrew my correction?",
            "Did Eli find out that I took it back?",
            "Did you tell Eli I took it back?",
            "Have you passed the withdrawal on to Eli?",
        ] {
            assert_eq!(
                parse(question),
                Some(Query::HeardWithdrawal("eli".into())),
                "{question}"
            );
            assert_eq!(Engine::correction_relay_target(question), None);
        }
        assert_eq!(
            topic_return("Back to the drawing, who took it back?"),
            Some(("drawing", "who took it back?"))
        );
        assert_eq!(
            topic_return("Back to the drawing, tell Eli I took it back."),
            None
        );
        assert_eq!(parse("Did Eli hear about the bank withdrawal?"), None);
        assert_eq!(parse("Did Eli hear I took the scarf back?"), None);
        assert_eq!(parse("Did you pass Bo’s withdrawal on to Eli?"), None);
    }

    #[test]
    fn a_reinstatement_needs_a_clear_statement_from_the_player() {
        for draft in [
            "I stand by my correction again.",
            "I stand by my correction after all.",
            "I take back my withdrawal!",
            "I’m reinstating my correction.",
            "I take my retraction back.",
            "I reinstate my correction.",
            "Reinstate that correction.",
            "I’m going with my correction again.",
            "My correction stands again.",
            "On second thought, my correction was right after all.",
            "I changed my mind. Let’s go back to my correction.",
            "Actually, I stand by my correction again!",
        ] {
            assert!(reinstates_correction(draft), "{draft}");
            assert!(!withdraws_correction(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None, "{draft}");
        }
        for draft in [
            "I stand by my correction again?",
            "I changed my mind.",
            "Actually, I might stand by my correction again.",
            "On second thought, my correction was right after all?",
            "I changed my mind. Tell Cleo my correction stands again.",
            "I didn't take it back.",
            "I never withdrew my correction.",
            "I might reinstate my correction.",
            "I don't stand by my correction again.",
            "I take back my withdrawal if Eli agrees.",
            "I take it back.",
            "I withdraw my correction.",
            "I reinstated my correction.",
            "Cleo said I reinstate my correction.",
            "I reinstate my membership.",
            "I reinstate my correction. Tell Eli.",
            "Tell Cleo my correction stands again.",
        ] {
            assert!(!reinstates_correction(draft), "{draft}");
        }
    }

    #[test]
    fn declining_a_reinstatement_is_a_conversation_not_a_job_change() {
        for line in [
            "I don’t want to reinstate my correction.",
            "I won't take back my withdrawal.",
            "Don't restore that correction!",
        ] {
            assert!(declines_reinstatement(line));
            assert_eq!(parse(line), Some(Query::Hold));
            assert_eq!(Engine::correction_relay_target(line), None);
            assert!(!reinstates_correction(line));
        }
        for line in [
            "I don't want to light the beacon.",
            "I won't restore my membership.",
            "Don't tell Bo my correction stands again.",
            "I don't want to reinstate my correction?",
        ] {
            assert!(!declines_reinstatement(line));
        }
    }

    #[test]
    fn a_request_to_pass_on_a_reinstatement_keeps_its_source() {
        for (draft, source) in [
            ("Tell Cleo my correction stands again.", Some("you")),
            ("Tell Cleo I stand by my correction again.", Some("you")),
            (
                "Let Cleo know that I reinstated my correction.",
                Some("you"),
            ),
            ("Share my reinstatement with Cleo.", Some("you")),
            ("Pass Bo’s reinstatement on to Cleo.", Some("bo")),
            (
                "Forward the reinstatement from Bo Wren to Cleo.",
                Some("bo wren"),
            ),
            ("Tell Cleo about the reinstatement.", None),
        ] {
            assert_eq!(
                parse(draft),
                Some(Query::PassReinstatement {
                    from: source.map(str::to_owned),
                    to: "cleo".into(),
                }),
                "{draft}"
            );
            assert_eq!(
                Engine::correction_relay_target(draft).as_deref(),
                Some("cleo")
            );
            assert!(!reinstates_correction(draft), "{draft}");
        }
        assert_eq!(
            parse("Pass Bo’s reinstatement on to Eli."),
            Some(Query::PassReinstatement {
                from: Some("bo".into()),
                to: "eli".into()
            })
        );
        assert_eq!(
            parse("Don’t tell Eli my correction stands again."),
            Some(Query::Hold)
        );
        for draft in [
            "Tell Eli I reinstate my correction?",
            "Could you tell Eli my correction stands again?",
            "Tell Eli I won’t reinstate my correction.",
            "Tell Eli I might reinstate my correction.",
            "Tell Eli don’t reinstate my correction.",
            "Tell Eli I’m unsure about that reinstatement.",
            "Tell Eli I never reinstated my correction.",
            "Tell Eli I didn't take back my withdrawal.",
            "Tell Eli I stand by my correction again if Bo agrees.",
            "If I decide, pass Bo’s reinstatement to Eli.",
            "She said “Pass Bo’s reinstatement to Eli.”",
            "Tell Eli and Cleo my correction stands again.",
            "Tell Eli my correction stands again. Then tell Cleo.",
            "Pass Bo’s reinstatement to Eli or Cleo.",
            "Pass Bo’s reinstatement to Eli unless I object.",
            "Pass the reinstatement from Bo and Cleo to Eli.",
        ] {
            assert!(Engine::asks_about_correction_relay(draft), "{draft}");
            assert_eq!(Engine::correction_relay_target(draft), None, "{draft}");
        }
    }

    #[test]
    fn reinstatement_questions_keep_the_audience_private() {
        for prompt in [
            "Was that correction reinstated?",
            "Who reinstated the correction?",
            "Did you hear I took back my withdrawal?",
            "Does my correction stand again?",
        ] {
            assert_eq!(parse(prompt), Some(Query::Reinstated), "{prompt}");
        }
        for prompt in [
            "Who heard that reinstatement?",
            "Who else heard my correction stands again?",
            "Who knows that I reinstated my correction?",
        ] {
            assert_eq!(
                parse(prompt),
                Some(Query::ReinstatementAudience),
                "{prompt}"
            );
        }
        for prompt in [
            "Did Eli hear that reinstatement?",
            "Has Eli heard that I stand by my correction again?",
            "Did you tell Eli my correction stands again?",
            "Have you passed that reinstatement on to Eli?",
        ] {
            assert_eq!(
                parse(prompt),
                Some(Query::HeardReinstatement("eli".into())),
                "{prompt}"
            );
            assert_eq!(Engine::correction_relay_target(prompt), None, "{prompt}");
        }
        assert_eq!(
            topic_return("Back to the map, who heard that reinstatement?"),
            Some(("map", "who heard that reinstatement?"))
        );
        assert_eq!(
            topic_return("Back to the map, reinstate my correction."),
            None
        );
        assert_eq!(
            parse("Did Eli hear about my membership reinstatement?"),
            None
        );
        assert_eq!(parse("Have you passed Bo’s reinstatement on to Eli?"), None);
    }

    #[test]
    fn comparing_routes_never_addresses_one_of_the_sources() {
        for line in [
            "Who told you what?",
            "Who said what?",
            "Who gave you which version?",
            "How do the two versions differ?",
            "Compare the corrections.",
            "What did they each tell you?",
        ] {
            assert_eq!(parse(line), Some(Query::Versions), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for (line, from) in [
            ("What did Bo tell you?", "bo"),
            ("What did I tell you?", "you"),
            (
                "What did Val O’Neil say about the correction?",
                "val o'neil",
            ),
            ("What did you hear from Bo?", "bo"),
            ("What was Cleo’s version?", "cleo"),
            ("Which version came from Cleo?", "cleo"),
            ("Which correction did Bo tell you?", "bo"),
            ("Which account did you hear from Bo Lane?", "bo lane"),
        ] {
            assert_eq!(parse(line), Some(Query::Via(from.into())), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for line in [
            "What did Bo tell you about my schedule?",
            "What did Bo and Cleo tell you?",
            "If I ask, what did Bo tell you?",
            "What did Bo tell you? Then go find Cleo.",
            "Which version came from Bo or Cleo?",
            "Compare the drawings.",
            "What was Bo's version of last night's music?",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }

    #[test]
    fn a_topic_return_only_scopes_an_account_question() {
        for (line, item, question) in [
            (
                "Back to the drawing, who told whom?",
                "drawing",
                "who told whom?",
            ),
            (
                "About a map: who told you what?",
                "map",
                "who told you what?",
            ),
            (
                "On the drawing – who told you that?",
                "drawing",
                "who told you that?",
            ),
            (
                "As for the Blue Box — what was Bo’s version?",
                "Blue Box",
                "what was Bo’s version?",
            ),
            (
                "Going back to the swatch - did you hear it firsthand?",
                "swatch",
                "did you hear it firsthand?",
            ),
        ] {
            assert_eq!(topic_return(line), Some((item, question)), "{line}");
            assert!(Engine::asks_about_correction_relay(line));
            assert_eq!(Engine::correction_relay_target(line), None);
        }
        for line in [
            "Back to the drawing, pass Bo’s correction to Cleo.",
            "Back to the drawing, Bo now trusts the correction.",
            "Back to the drawing, undo my last correction.",
            "Back to the drawing, did you tell Cleo about the correction?",
            "Back to the drawing, can you teach me to draw?",
            "Back to the map and the box, who said what?",
            "Back to the drawing, if Bo comes, who told you what?",
            "Back to the drawing,\nwho told you what?",
            "Bo, who told whom?",
        ] {
            assert_eq!(topic_return(line), None, "{line}");
            assert_eq!(Engine::correction_relay_target(line), None, "{line}");
        }
    }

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
    fn a_named_message_resolves_the_recipient_and_keeps_the_intermediary() {
        for line in [
            "Tell Cleo what Bo told you.",
            "Will you tell Cleo what Bo told you about my correction?",
            "Let Cleo know what you heard from Bo.",
            "Could you pass Bo’s correction on to Cleo, please?",
            "Pass along Bo's corrected account to Cleo.",
            "Share the correction from Bo with Cleo.",
            "Repeat what Bo told you about the correction to Cleo.",
            "Forward the correction you heard from Bo to Cleo.",
            "Please send Bo's corrected version to Cleo.",
        ] {
            assert_eq!(
                parse(line),
                Some(Query::Forward {
                    from: "bo".into(),
                    to: "cleo".into()
                }),
                "{line}"
            );
            assert_eq!(
                Engine::correction_relay_target(line).as_deref(),
                Some("cleo"),
                "{line}"
            );
        }
        assert_eq!(
            parse("Pass Val O’Neil’s correction along to Cleo Moss!"),
            Some(Query::Forward {
                from: "val o'neil".into(),
                to: "cleo moss".into()
            })
        );
        assert_eq!(
            parse("Pass that correction along to Cleo."),
            Some(Query::Relay("cleo".into()))
        );
    }

    #[test]
    fn tracing_a_report_keeps_the_conversation_private() {
        for (line, query) in [
            ("Who first corrected that?", Query::Origin),
            ("Who made the correction?", Query::Origin),
            (
                "Who was the original source of that correction?",
                Query::Origin,
            ),
            ("Where did that correction come from?", Query::Origin),
            ("Who told whom?", Query::Chain),
            ("Who told who about my correction?", Query::Chain),
            ("How did the correction get to you?", Query::Chain),
            ("How did that correction reach you?", Query::Chain),
            ("Who passed that correction along?", Query::Chain),
            ("Who told you and who told them?", Query::Chain),
            ("Did you hear the correction firsthand?", Query::Confidence),
            ("Did you hear that directly?", Query::Confidence),
            ("Did you hear it firsthand?", Query::Confidence),
            ("How sure are you about that correction?", Query::Confidence),
            ("Who told you that?", Query::Source),
            ("Who did you hear that correction from?", Query::Source),
        ] {
            assert_eq!(parse(line), Some(query), "{line}");
            assert!(Engine::asks_about_correction_relay(line), "{line}");
            assert_eq!(Engine::correction_relay_target(line), None, "{line}");
        }
        for line in [
            "Who told whom about the train?",
            "Who made the drawing?",
            "Did you hear about the sale firsthand?",
            "Who told you that the drawing was fake?",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }

    #[test]
    fn no_delivery_from_private_discussion_or_an_unclear_address() {
        for line in [
            "Don't tell Cleo what Bo told you.",
            "Do not pass Bo's correction along to Cleo.",
            "Could you not let Cleo know what you heard from Bo?",
        ] {
            assert_eq!(parse(line), Some(Query::Hold), "{line}");
        }
        for line in [
            "Would you pass Bo’s correction on to Cleo if she asks?",
            "Who told Cleo what Bo told you?",
            "Did you pass Bo’s correction on to Cleo?",
            "I heard 'Tell Cleo what Bo told you.'",
            "If I ask you to tell Cleo what Bo told you, will you?",
            "Tell Cleo and Eli what Bo told you.",
            "Share the correction from Eli and Bo with Cleo.",
            "Pass Bo’s correction to Cleo or Moss.",
            "Explain the correction from Bo to her.",
            "Tell Cleo what Bo told you and then tell Eli.",
            "Tell Cleo what Bo told you about the handoff.",
            "Let Cleo know what Bo told you unless someone else is here.",
            "Forward the correction to Cleo only if Bo agrees.",
            "Send the correction to Cleo without telling Bo.",
            "Repeat the correction from Bo to Cleo unless Eli says otherwise.",
            "Share the correction from Bo with Cleo and Eli.",
            "Could you tell Cleo what Bo told you? Don’t.",
            "Could you pass the correction to Cleo? Or Eli?",
            "Tell Cleo what Bo told you. Tell Eli what I corrected.",
            "Tell Cleo what someone told you.",
        ] {
            assert!(Engine::asks_about_correction_relay(line), "{line}");
            assert_eq!(Engine::correction_relay_target(line), None, "{line}");
        }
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
