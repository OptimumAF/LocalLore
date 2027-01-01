//! Separate what changed hands, who held it, who owned it, and who acted.
//! None of the words below authorize an inventory or scene operation.
use super::*;
#[path = "creator_handoff_corrections.rs"]
mod corrections;
#[path = "creator_handoff_history.rs"]
mod handoffs;
use ObjectFact::{Action, Holder, Owner, Transfer};

impl Version for ObjectClaim {
    fn teller(&self) -> &str {
        &self.teller
    }
    fn topic(&self) -> (String, String) {
        let kind = match &self.fact {
            Transfer { .. } => "handoff",
            Owner(_) => "ownership",
            Holder(_) => "possession",
            Action { verb, .. } => verb,
        };
        (kind.into(), self.object.clone())
    }
    fn conflicts(&self, other: &Self) -> bool {
        self.topic() == other.topic() && self.fact != other.fact
    }
    fn agrees(&self, other: &Self) -> bool {
        self.object == other.object && self.fact == other.fact
    }
}

type Accounts = History<ObjectClaim>;
type Entry = Account<ObjectClaim>;

fn subject<'a>(person: &'a str, listener: &str) -> &'a str {
    if person == listener {
        "I"
    } else {
        person
    }
}
fn target<'a>(person: &'a str, listener: &str) -> &'a str {
    if person == listener {
        "me"
    } else {
        person
    }
}

impl ObjectClaim {
    fn statement(&self, listener: &str) -> String {
        let item = &self.object;
        match &self.fact {
            Transfer { from, to } => format!(
                "{} handed the {item} to {}",
                subject(from, listener),
                target(to, listener)
            ),
            Owner(who) => format!("the {item} belongs to {}", target(who, listener)),
            Holder(who) => format!("{} had the {item}", subject(who, listener)),
            Action { actor, verb } => format!("{} {verb} the {item}", subject(actor, listener)),
        }
    }
    // Indirect speech keeps the teller explicit without repeating their
    // name as the subject of the very next clause.
    fn attributed(&self, listener: &str) -> String {
        let who = &self.teller;
        let item = &self.object;
        let detail = match &self.fact {
            Transfer { from, to } if from == who => {
                format!("they handed the {item} to {}", target(to, listener))
            }
            Transfer { from, to } if to == who => {
                format!("they got the {item} from {}", target(from, listener))
            }
            Owner(owner) if owner == who => {
                return format!("{who} claimed the {item} as their own")
            }
            Holder(holder) if holder == who => format!("they had the {item}"),
            Action { actor, verb } if actor == who => format!("they {verb} the {item}"),
            _ => self.statement(listener),
        };
        format!("{who} said {detail}")
    }

    fn check(&self) -> &'static str {
        match &self.fact {
            Transfer { .. } => "Who was there when it changed hands?",
            Owner(_) => "Having it doesn’t settle who owns it.",
            Holder(_) => "Who last had it in their hands?",
            Action { .. } => "Where was each of them standing?",
        }
    }
}

impl Entry {
    fn account(&self, listener: &str) -> String {
        let claim = &self.report;
        let what = claim.statement(listener);
        if self.direct {
            if let Holder(who) = &claim.fact {
                let who = target(who, listener);
                if who == "me" {
                    format!("I had the {} then.", claim.object)
                } else {
                    format!("I saw {who} holding the {} then.", claim.object)
                }
            } else if what.starts_with("I ") {
                format!("{what}.")
            } else {
                format!("I saw that {what}.")
            }
        } else if let Some(via) = self.via.as_deref() {
            if via == listener {
                format!("I passed on the correction that {what}.")
            } else {
                format!("{via} passed on the correction that {what}.")
            }
        } else if claim.teller == "you" {
            format!("You said {what}.")
        } else if claim.teller == listener {
            format!("You remember me saying {what}.")
        } else {
            format!("I heard you say {}.", claim.attributed(listener))
        }
    }
}

fn contrast(pair: &Pair<'_, ObjectClaim>, listener: &str) -> String {
    let [a, b] = pair.0;
    if a.direct
        || b.direct
        || a.via.is_some()
        || b.via.is_some()
        || a.report.teller == listener
        || b.report.teller == listener
        || a.report.teller == "you"
        || b.report.teller == "you"
    {
        return format!("{} {}", a.account(listener), b.account(listener));
    }
    let one = &a.report.teller;
    let two = &b.report.teller;
    let item = &a.report.object;
    match (&a.report.fact,&b.report.fact) {
        (Owner(x),Owner(y)) if x==one && y==two =>
            return format!("You said {one} and {two} each claim the {item} as their own."),
        (Action {actor:x,verb},Action {actor:y,..}) if x==two && y==one =>
            return format!("As you heard it, {one} and {two} each say the other {verb} the {item}."),
        (Transfer{from,to},Transfer{from:other,to:receiver}) if from==other && from==one && receiver==two =>
            return format!("As you tell it, {one} says they handed the {item} to {}. But {two} claims to have received it from {one}.",target(to,listener)),
        _=>{}
    }
    format!(
        "From what you said, {}. {}.",
        a.report.attributed(listener),
        b.report.attributed(listener)
    )
}

fn topic_question(text: &str, kind: &str, item: &str, adjacent: bool) -> bool {
    let noun = format!("the {item}");
    let q = text.trim_end_matches(['?', '.', '!']).trim();
    let q = q
        .strip_prefix("so, ")
        .or_else(|| q.strip_prefix("so "))
        .unwrap_or(q);
    let q = q.replace(" actually ", " ").replace(" really ", " ");
    let q = q.as_str();
    let asks = |phrase: &str| {
        q == phrase.replace("{}", &noun) || (adjacent && q == phrase.replace("{}", "it"))
    };
    match kind {
        "ownership" => {
            asks("who owns {}")
                || asks("who does {} belong to")
                || q == format!("whose {item} is it")
                || adjacent && q == "whose is it"
        }
        "possession" => {
            asks("who has {}")
                || asks("who had {}")
                || asks("who is holding {}")
                || asks("who's holding {}")
                || asks("who was holding {}")
        }
        "handoff" => {
            asks("who handed {} over")
                || asks("who passed {}")
                || asks("who handed over {}")
                || asks("who got {}")
                || asks("who received {}")
                || asks("who gave {} to whom")
                || asks("who gave {} to who")
                || q == "who gave what to whom" && adjacent
        }
        verb => asks(&format!("who {verb} {{}}")),
    }
}

fn source_question(text: &str) -> bool {
    matches!(
        text.trim_end_matches(['?', '.', '!']).trim(),
        "how do you know"
            | "how do you know that"
            | "did you see it"
            | "did you see that"
            | "did you see it yourself"
            | "did you see that yourself"
            | "were you there"
            | "did you actually see that"
            | "what did you see"
            | "who told you"
            | "who told you that"
            | "who did what"
            | "what did they say"
            | "where did you hear that"
    )
}

impl Accounts {
    fn latest(&self) -> Option<&Entry> {
        self.topics.get(self.focus.as_ref()?)?.last()
    }

    fn select(&mut self, words: &str, adjacent: bool) -> bool {
        let text = normalized(words.trim());
        let mut matches = self.topics.keys().filter(|key| {
            let focused = adjacent && self.focus.as_ref().is_some_and(|focus| focus.1 == key.1);
            topic_question(&text, &key.0, &key.1, focused)
        });
        let Some(key) = matches.next() else {
            return false;
        };
        if matches.next().is_some() {
            return false;
        }
        self.focus = Some(key.clone());
        true
    }

    // A report attributed to a person is not proof they witnessed the act.
    // Cite that report alone when the player singles out a source.
    fn ask_about_source(
        &self,
        words: &str,
        listener: &str,
        names: &[&str],
    ) -> Option<AccountComparison> {
        let text = words.trim_end_matches(['?', '.', '!']).trim();
        let (who, saw) = if let Some(rest) = text.strip_prefix("what did ") {
            (rest.strip_suffix(" say")?, false)
        } else {
            let rest = text.strip_prefix("did ")?;
            (
                rest.strip_suffix(" see it")
                    .or_else(|| rest.strip_suffix(" see that"))
                    .or_else(|| rest.strip_suffix(" see it firsthand"))?,
                true,
            )
        };
        let name = account_language::person(who, listener, names)?;
        let entries = self.topics.get(self.focus.as_ref()?)?;
        let entry = entries.iter().find(|e| e.report.teller == name)?;
        let line = entry.account(listener);
        let ids = vec![entry.source?];
        if entry.direct {
            return response(REPORT, ids, [line.clone(), format!("{line} I was there.")]);
        }
        let note = if entry.via.is_some() {
            "I can’t tell you who saw it happen.".into()
        } else if saw && name != listener {
            format!("I don’t know whether {name} saw it happen.")
        } else {
            "I only know that version through you.".into()
        };
        response(
            REPORT,
            ids,
            [format!("{note} {line}"), format!("{line} {note}")],
        )
    }

    fn stance(
        &self,
        intent: Option<&Intent>,
        words: &str,
        listener: &str,
        names: &[&str],
    ) -> Option<Judgment> {
        let pair = self.pair()?;
        let name = match intent {
            Some(Intent::Decide(None)) => return Some(Judgment::Wait),
            Some(Intent::RejectBoth) => return Some(Judgment::Neither),
            Some(Intent::Decide(Some(name))) => name,
            Some(Intent::Prefer(name, rival)) if name != rival && pair.by(rival).is_some() => name,
            None => {
                let fact =
                    object_language::preference(words, listener, names, &self.latest()?.report)?;
                let chosen = pair.0.into_iter().find(|a| a.report.fact == fact)?;
                return Some(Judgment::ByContent(pair.attributed_to(chosen).to_owned()));
            }
            _ => return None,
        };
        pair.by(name)?;
        Some(Judgment::preference(name.clone(), words))
    }
}

fn attribution(
    text: &str,
    listener: &str,
    names: &[&str],
    previous: Option<&ObjectClaim>,
    group: bool,
) -> Option<Vec<ObjectClaim>> {
    if group
        && normalized(text).split_whitespace().any(|w| {
            matches!(
                w.trim_matches(|c: char| !c.is_alphabetic()),
                "you" | "your" | "yours"
            )
        })
    {
        return None;
    }
    let claims = object_language::parse(text, listener, names).or_else(|| {
        Some(vec![object_language::followup(
            text, listener, names, previous?,
        )?])
    })?;
    let first = claims.first()?;
    if claims
        .iter()
        .skip(1)
        .any(|c| c.topic() != first.topic() || first.teller == c.teller)
    {
        return None;
    }
    Some(claims)
}

fn possessive(who: &str, listener: &str) -> String {
    match who {
        "you" => "your".into(),
        _ if who == listener => "my".into(),
        _ => format!("{who}’s"),
    }
}

fn reflect(choice: &Judgment, pair: &Pair<'_, ObjectClaim>, listener: &str) -> Option<String> {
    let item = &pair.0[0].report.object;
    Some(match choice {
        Judgment::Neither => format!("You didn’t believe either account about the {item}."),
        Judgment::Wait => format!("You left the question about the {item} open."),
        Judgment::ByContent(who) => {
            let what = pair.by(who)?.report.statement(listener);
            let whose = possessive(who, listener);
            format!("You thought {what}. That matches {whose} account.")
        }
        Judgment::Lean(who) | Judgment::Back(who) => {
            let side = if matches!(choice, Judgment::Lean(_)) {
                "were leaning toward"
            } else {
                "believed"
            };
            let name = target(who, listener);
            let detail = pair.by(who)?.report.statement(listener);
            format!("You {side} {name}. In that version, {detail}.")
        }
    })
}

fn answer(
    h: &Accounts,
    listener: &str,
    intent: Option<&Intent>,
    choice: Option<Judgment>,
    reported: bool,
    asking: bool,
) -> Option<AccountComparison> {
    let latest = h.latest()?;
    let item = &latest.report.object;
    let Some(pair) = h.pair() else {
        if choice.is_some() {
            return None;
        }
        if let Some(same) = h.agreement() {
            let entries = h.topics.get(h.focus.as_ref()?)?;
            if let Some(witness) = entries.iter().find(|a| a.direct) {
                let line = witness.account(listener);
                let mut sources = same.sources();
                if let Some(id) = witness.source.filter(|id| !sources.contains(id)) {
                    sources.insert(0, id);
                }
                if let Some(indirect) = same.0.iter().find(|e| e.via.is_some()) {
                    let relayed = indirect.account(listener);
                    return response(
                        REPORT,
                        sources,
                        [
                            format!("{line} {relayed} That matches what I saw."),
                            format!("{relayed} I saw the same thing. {line}"),
                        ],
                    );
                }
                return response(
                    REPORT,
                    sources,
                    [
                        format!("{line} That matches what you told me."),
                        format!("That fits what I saw. {line}"),
                    ],
                );
            }
            if let Some(indirect) = same.0.iter().find(|e| e.via.is_some()) {
                let relayed = indirect.account(listener);
                return response(
                    REPORT,
                    same.sources(),
                    [
                        format!("{relayed} Both accounts agree."),
                        format!("Both versions match. {relayed}"),
                    ],
                );
            }
            let what = latest.report.statement(listener);
            return response(
                REPORT,
                same.sources(),
                [
                    format!("The two versions agree that {what}."),
                    format!("Both say {what}. That’s what I know from you."),
                ],
            );
        }
        let line = latest.account(listener);
        let title = if matches!(intent, Some(Intent::Recall)) {
            MEMORY
        } else {
            REPORT
        };
        let hint = if latest.direct {
            "That’s what I can vouch for."
        } else if matches!(intent, Some(Intent::Recall)) {
            "That’s the only account I have here."
        } else if latest.via.is_some() {
            "I can’t confirm it firsthand."
        } else if asking {
            "I only know that version through you."
        } else {
            latest.report.check()
        };
        return response(
            title,
            latest.source.into_iter().collect(),
            [
                format!("{line} {hint}"),
                format!(
                    "{line} {}",
                    if reported {
                        "Did anyone else see it?"
                    } else {
                        hint
                    }
                ),
            ],
        );
    };
    let mut sources = pair.sources();
    let prior = h.choices.get(&sources);
    if let Some(choice) = choice {
        let lines = match &choice {
            Judgment::ByContent(who) => {
                let what = pair.by(who)?.report.statement(listener);
                let whose = possessive(who, listener);
                [
                    format!("So you think {what}. That fits {whose} account."),
                    format!("That matches {whose} version. You think {what}."),
                ]
            }
            Judgment::Neither => [
                format!(
                    "Neither story about the {item} convinces you. What do you think happened?"
                ),
                "You don’t buy either version. What are they both missing?".into(),
            ],
            Judgment::Wait => [
                format!(
                    "We can leave that question about the {item} open. What would help you decide?"
                ),
                "Take your time. Which part would you like to check?".into(),
            ],
            Judgment::Lean(who) | Judgment::Back(who) => {
                let name = target(who, listener);
                let detail = pair.by(who)?.report.statement(listener);
                if matches!(choice, Judgment::Lean(_)) {
                    [
                        format!("You’re leaning toward {name}. In that version, {detail}."),
                        format!(
                            "So far you’re leaning toward {name}. What might change your mind?"
                        ),
                    ]
                } else if let Some(former) = prior
                    .and_then(|(_, j)| match j {
                        Judgment::Back(name) | Judgment::Lean(name) => Some(name.as_str()),
                        _ => None,
                    })
                    .filter(|old| *old != who)
                {
                    let old = target(former, listener);
                    [
                        format!(
                            "You mentioned {old} earlier. You’re saying you believe {name} now."
                        ),
                        format!(
                            "You mentioned {old} earlier. Now you believe {name} about the {item}."
                        ),
                    ]
                } else {
                    [
                        format!("You believe {name}. So you think {detail}."),
                        format!(
                            "You’re siding with {name} on the {item}. In that account, {detail}."
                        ),
                    ]
                }
            }
        };
        return response(DECISION, sources, lines);
    }
    if matches!(intent, Some(Intent::Recall)) {
        if let Some((id, judgment)) = prior {
            sources.push(*id);
            let memory = reflect(judgment, &pair, listener)?;
            return response(
                MEMORY,
                sources,
                [memory.clone(), format!("{memory} Has that changed?")],
            );
        }
        return response(
            MEMORY,
            sources,
            [
                format!(
                    "I’ve heard both versions about the {item}. I haven’t heard you take a side."
                ),
                format!("I don’t know which account you trust about the {item}."),
            ],
        );
    }
    let summary = contrast(&pair, listener);
    let hint = match &latest.report.fact {
        Transfer { .. } if pair.0.iter().any(|a| a.via.is_some()) => "Which account do you trust?",
        Action { .. } if !pair.0.iter().any(|a| a.direct) => {
            "I can’t tell who did it from those accounts alone."
        }
        Action { .. } | Transfer { .. } | Holder(_) => {
            "They could be talking about different moments."
        }
        Owner(_) if reported => "I’d ask each of them what makes it theirs.",
        Owner(_) => "Those claims alone don’t establish who owns it.",
    };
    let end = if reported && !asking {
        "What do you make of that?"
    } else {
        hint
    };
    if !asking && !reported {
        if let Some((id, judgment)) = prior {
            sources.push(*id);
            let after = match judgment {
                Judgment::Neither => "You rejected both accounts.".into(),
                Judgment::Wait => "You left it open.".into(),
                Judgment::ByContent(who) => {
                    format!("You thought {}.", pair.by(who)?.report.statement(listener))
                }
                Judgment::Lean(who) => {
                    format!("You were leaning toward {}.", target(who, listener))
                }
                Judgment::Back(who) => format!("You believed {}.", target(who, listener)),
            };
            return response(
                CONTRAST,
                sources,
                [
                    format!("{summary} {after}"),
                    format!("{summary} {after} Has that changed?"),
                ],
            );
        }
    }
    let other = if asking || !reported {
        match &latest.report.fact {
            Owner(_) if reported => "What proof could each of them show you?",
            Owner(_) => "Having it doesn’t settle who owns it.",
            Holder(_) => "Someone else might own it.",
            Transfer { .. } => "I’d check with the person who received it.",
            Action { .. } => "Did either of them have a clear view?",
        }
    } else {
        "Could both accounts fit?"
    };
    response(
        CONTRAST,
        sources,
        [format!("{summary} {end}"), format!("{summary} {other}")],
    )
}

// Only words heard by the entire group can supply an omitted referent.
// A player reporting a sighting does not make the listener an eyewitness.
fn transfers(
    text: &str,
    listener: &str,
    names: &[&str],
    prior: Option<&ObjectClaim>,
    group: bool,
) -> Option<Vec<ObjectClaim>> {
    if group
        && normalized(text).split_whitespace().any(|w| {
            matches!(
                w.trim_matches(|c: char| !c.is_alphabetic()),
                "you" | "your" | "yours"
            )
        })
    {
        return None;
    }
    object_language::transfers(text, listener, names, prior)
}

// A private conversation elsewhere cannot interrupt this speaker's train
// of thought. Only a visible change of subject ends a short follow-up.
// A withdrawal may refer to the last visible correction. Selecting another
// handoff or supplying a new recipient still requires an adjacent answer.
fn keep_topic<'a>(
    active: bool,
    speaker: &str,
    mut audiences: impl Iterator<Item = &'a BTreeSet<String>>,
) -> bool {
    active && !audiences.any(|seen| seen.contains(speaker))
}

// Topic returns are read-only questions. Project the new focus from this
// audience's current versions, never from the last object mentioned or a
// messenger's private view. A dispute is one handoff with several accounts.
#[allow(clippy::too_many_arguments)]
fn resume_topic(
    h: &mut Accounts,
    trail: &mut handoffs::Trail,
    changes: &mut corrections::Changes,
    (item, question): (&str, &str),
    listener: &str,
    names: &[&str],
    group: bool,
    replay: Option<(u64, &[u64])>,
) -> Option<AccountComparison> {
    changes.reset(trail);
    h.focus = None;
    trail.selected = None;
    let item = normalized(&item.split_whitespace().collect::<Vec<_>>().join(" "));
    let matches = trail
        .items
        .get(&item)
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, leg)| changes.corrected(leg).then_some(i))
        .collect::<Vec<_>>();
    let answer = match matches.as_slice() {
        [] => response(
            REPORT,
            vec![],
            [
                format!("I haven’t heard a correction about the {item}. What did you hear?"),
                format!("I don’t know of a correction about the {item}. Can you fill me in?"),
            ],
        ),
        [i] => {
            let key = ("handoff".to_owned(), item.clone());
            h.topics.insert(key.clone(), trail.items[&item][*i].clone());
            h.focus = Some(key);
            trail.selected = Some((item, *i));
            // Bare “who told you that?” normally also covers uncorrected
            // reports. Here the player explicitly returned to a correction.
            changes
                .discuss(trail, h, question, true, listener, names, group, replay)
                .or_else(|| {
                    if !source_question(&normalized(question)) {
                        return None;
                    }
                    changes.discuss(
                        trail,
                        h,
                        "Who told you about the correction?",
                        true,
                        listener,
                        names,
                        group,
                        replay,
                    )
                })
        }
        _ => trail.clarify(&item, matches, listener),
    };
    // A group may have seen fewer revisions than its members. Do not let
    // replay reinterpret that group's question as a private selection.
    if let Some((_, links)) = replay {
        if !answer.as_ref().is_some_and(|reply| {
            reply.sources.len() == links.len() && reply.sources.iter().all(|s| links.contains(s))
        }) {
            changes.reset(trail);
            h.focus = None;
            trail.selected = None;
            return None;
        }
    }
    answer
}

fn asks_preference(words: &str) -> bool {
    let text = normalized(words);
    [
        "what do you like about ",
        "what do you dislike about ",
        "how do you feel about ",
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
}

fn asks_source(words: &str) -> bool {
    matches!(
        normalized(words).trim_end_matches(['?', '.', '!']),
        "who told you that" | "who told you" | "where did you hear that"
    )
}

// A previously accepted comparison can have older wording. Regenerate
// only the same audience's contrast for the same two linked exchanges.
// New previews always use the route-aware wording.
fn account_wording(
    mut reply: AccountComparison,
    h: &Accounts,
    listener: &str,
    submitted: Option<&str>,
) -> AccountComparison {
    let Some(line) = submitted else { return reply };
    if reply.lines.iter().any(|s| s == line) {
        return reply;
    }
    if reply.title == CONTRAST {
        if let Some(pair) = h.pair().filter(|p| p.sources() == reply.sources) {
            let summary = contrast(&pair, listener);
            let old = [
                format!("{summary} Which account do you trust?"),
                format!("{summary} I can’t say which version is right."),
            ];
            if old.iter().all(|s| s.len() <= 320) && old.iter().any(|s| s == line) {
                reply.lines = old;
            }
        }
    } else if reply.title == REPORT {
        if let Some(prefix) = reply.lines[0].strip_suffix(" I thought you meant me.") {
            let old = format!("{prefix} I had me down as the recipient.");
            if old == line && old.len() <= 320 {
                reply.lines[0] = old;
            }
        }
    }
    reply
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    draft: &str,
    listener: &str,
    names: &[&str],
    intent: Option<&Intent>,
    submitted: Option<&str>,
) -> Option<AccountComparison> {
    if draft.len() > 512 || draft.contains(['\n', '\r']) {
        return None;
    }
    let text = normalized(draft.trim());
    let returning = corrections::topic_return(draft);
    let full = attribution(draft, listener, names, None, audience.len() > 1);
    let timed = transfers(draft, listener, names, None, audience.len() > 1);
    // Ordinary scene commands should not cause another scan of the branch.
    if returning.is_none()
        && full.is_none()
        && timed.is_none()
        && intent.is_none()
        && !corrections::relevant(&text)
        && corrections::named_teller(&text, listener, names).is_none()
        && !source_question(&text)
        && !text.contains("handoff")
        && !text.contains("hand-off")
        && !text.contains("change hands")
        && !text.starts_with("trace ")
        && !text.starts_with("what happened")
        && !text.starts_with("where is ")
        && !text.starts_with("walk me ")
        && !text.starts_with("can you ")
        && !text.starts_with("and then")
        && !text.starts_with("what was the order")
        && !text.contains(" it")
        && !text.contains("it ")
        && !text.starts_with("who")
        && !text.starts_with("what did ")
        && !text.starts_with("so ")
        && !text.starts_with("i ")
        && !text.starts_with("i'm ")
    {
        return None;
    }
    // Only an explicit command can ask a speaker to draw on their own
    // account. Never use this private projection for an ordinary group reply.
    let relay = Engine::correction_relay_target(draft);
    let recipients = audience;
    let private;
    let audience = if relay.is_some() {
        private = BTreeSet::from([speaker.to_owned()]);
        &private
    } else {
        audience
    };
    let mut h = Accounts::default();
    let mut trail = handoffs::Trail::default();
    let mut changes =
        corrections::Changes::for_engine(engine, listener, submitted, audience.len() > 1);
    let mut prior_speaker = None;
    let mut recent_topic = false;
    let mut preference = None;
    let mut timeline_prompt = None;
    let follow_up = corrections::needs_recent_message(&text);
    for turn in engine.receipts() {
        let previous_prompt = timeline_prompt.take();
        let previous_topic = recent_topic;
        recent_topic = keep_topic(
            recent_topic,
            speaker,
            turn.events().iter().map(|e| e.witnesses()),
        );
        // Unheard turns cannot displace a private conversation. A visible
        // change of subject ends the reference even in a different group.
        let prior_preference = if preference.is_some()
            && turn
                .events()
                .iter()
                .any(|e| e.witnesses().contains(speaker))
        {
            preference.take()
        } else {
            None
        };
        let previous = prior_speaker.take();
        h.continuing = false;
        for (id, direct) in object_evidence::witnessed(engine, turn, speaker, audience) {
            if matches!(direct.fact, Transfer { .. }) {
                changes.reset(&mut trail);
                changes.heard(id, turn.events()[0].witnesses());
                trail.add(&mut h, direct, Some(id), true, true);
                recent_topic = true;
                prior_speaker = Some(speaker);
                h.continuing = true;
            } else {
                h.add(direct, Some(id), true);
            }
        }
        let Some((id, words, respondent, change)) =
            engine.shared_duty_exchange(turn, audience).filter(|_| {
                turn.events()
                    .iter()
                    .all(|e| audience.is_subset(e.witnesses()))
            })
        else {
            continue;
        };
        let Some(last) = change.gameplay.last() else {
            continue;
        };
        let Some(actor) = engine.state.actors.get(respondent) else {
            continue;
        };
        if last.title == "In their own words"
            && respondent == speaker
            && last.kind == CreatorGameplayKind::Shared
            && last.source == turn.events()[1].sequence()
            && asks_preference(words)
        {
            preference = Some(last.source);
            continue;
        }
        if prior_preference.is_some()
            && last.title == REPORT
            && last.agreement == prior_preference
            && asks_source(words)
        {
            continue;
        }
        let scoped = matches!(last.title.as_str(), REPORT | CONTRAST | DECISION | MEMORY);
        if !scoped && !matches!(last.title.as_str(), "Player claim" | "Player report") {
            continue;
        }
        let adjacent = previous == Some(respondent);
        let prior = if adjacent {
            h.latest().map(|a| &a.report)
        } else {
            None
        };
        let group = turn.events()[0].witnesses().len() > 2;
        changes.heard(id, turn.events()[0].witnesses());
        if !group
            && respondent == speaker
            && last.title == CONTRAST
            && last.kind == CreatorGameplayKind::Lead
            && last.detail.ends_with("Whose timeline do you trust?")
            && matches!(turn.events().get(2).map(|e| e.outcome()),Some(Effect::Said(answer)) if answer.text==last.detail)
        {
            timeline_prompt = Some(
                change
                    .gameplay
                    .iter()
                    .filter_map(|g| g.agreement)
                    .collect::<Vec<_>>(),
            );
        }
        if let Some(topic) = corrections::topic_return(words) {
            if !matches!(last.title.as_str(), REPORT | CONTRAST) {
                continue;
            }
            let links = change
                .gameplay
                .iter()
                .filter_map(|g| g.agreement)
                .collect::<Vec<_>>();
            resume_topic(
                &mut h,
                &mut trail,
                &mut changes,
                topic,
                &actor.name,
                names,
                group,
                Some((id, &links)),
            );
            // A clarification is open for a selection, but does not yet
            // authorize a source question about either of its choices.
            recent_topic = h.latest().is_some();
            if recent_topic || trail.pending() {
                prior_speaker = Some(respondent);
                h.continuing = speaker == respondent;
            }
            continue;
        }
        if Engine::correction_relay_target(words).is_some() {
            changes.reset(&mut trail);
            let events = turn.events();
            let heard = events[0].witnesses();
            if last.title == REPORT
                && change.gameplay.len() == 1
                && last.kind == CreatorGameplayKind::Lead
                && last.source == events[1].sequence()
                && heard.len() == 3
                && heard.contains(&engine.seed.player)
                && events.iter().all(|event| event.witnesses() == heard)
                && matches!(events[2].outcome(), Effect::Said(answer) if answer.text==last.detail)
            {
                if let Some(source) = last.agreement.filter(|s| *s < id) {
                    changes.receive(
                        &mut trail,
                        &mut h,
                        &actor.name,
                        names,
                        words,
                        id,
                        source,
                        &last.detail,
                    );
                }
            }
        } else if let Some(claims) = transfers(words, &actor.name, names, prior, group) {
            changes.reset(&mut trail);
            for (i, report) in claims.into_iter().enumerate() {
                let ordered = i > 0 || object_language::timed(words);
                trail.add(&mut h, report, Some(id), false, ordered);
            }
        } else if let Some(claims) = attribution(words, &actor.name, names, prior, group) {
            changes.reset(&mut trail);
            for report in claims {
                trail.add(&mut h, report, Some(id), false, false);
            }
        } else if matches!(parse(words, &actor.name, names), Some(Intent::Reports(_))) {
            // A different subject now owns unqualified questions and choices.
            h.focus = None;
            continue;
        } else if last.title == DECISION {
            changes.reset(&mut trail);
            let parsed = parse(words, &actor.name, names);
            if let Some(choice) = h.stance(parsed.as_ref(), words, &actor.name, names) {
                let links = change
                    .gameplay
                    .iter()
                    .filter_map(|g| g.agreement)
                    .collect::<Vec<_>>();
                h.remember(id, choice, &links);
            }
        } else if scoped {
            let links = change
                .gameplay
                .iter()
                .filter_map(|g| g.agreement)
                .collect::<Vec<_>>();
            let choice = if !group && respondent == speaker && last.title == REPORT {
                changes.short_timeline_choice(&h, previous_prompt.as_deref(), words, names)
            } else {
                None
            };
            let words = choice.as_deref().unwrap_or(words);
            // An unheard aside cannot break an exchange for the other
            // witnesses. discuss still checks the exact links and audience.
            let continuing = adjacent
                || (previous_topic
                    && (respondent == speaker || !engine.legacy_account_projection)
                    && changes.resumes_revision(&trail, &h, words));
            if changes
                .discuss(
                    &mut trail,
                    &mut h,
                    words,
                    continuing,
                    &actor.name,
                    names,
                    group,
                    Some((id, &links)),
                )
                .is_none()
            {
                h.select(words, adjacent);
            }
        }
        if scoped && h.latest().is_some() {
            recent_topic = true;
            prior_speaker = Some(respondent);
            h.continuing = speaker == respondent;
        }
    }
    if let Some(topic) = returning {
        return resume_topic(
            &mut h,
            &mut trail,
            &mut changes,
            topic,
            listener,
            names,
            audience.len() > 1,
            None,
        );
    }
    if relay.is_some() {
        return changes
            .check_recent(&h, draft, recent_topic)
            .or_else(|| changes.relay(&trail, &h, listener, names, draft, recipients));
    }
    if let Some(id) = preference.filter(|_| asks_source(draft)) {
        return response(
            REPORT,
            vec![id],
            [
                "That was my own opinion. I was speaking for myself.".into(),
                "That’s how I feel about it. I wasn’t quoting anyone.".into(),
            ],
        );
    }
    if follow_up && !recent_topic {
        return None;
    }
    let adjacent = h.continuing;
    let timed = timed.or_else(|| {
        if !adjacent {
            return None;
        }
        transfers(
            draft,
            listener,
            names,
            Some(&h.latest()?.report),
            audience.len() > 1,
        )
    });
    if let Some(claims) = timed {
        let recap = claims.len() > 2;
        let mut advanced = false;
        for (i, claim) in claims.into_iter().enumerate() {
            advanced = trail.add(
                &mut h,
                claim,
                None,
                false,
                i > 0 || object_language::timed(draft),
            );
        }
        if recap {
            return trail.recap(listener);
        }
        if advanced || h.pair().is_none() {
            return trail.updated(listener);
        }
        return answer(&h, listener, None, None, true, text.ends_with('?'));
    }
    let reports = full.or_else(|| {
        if !adjacent {
            return None;
        }
        attribution(
            draft,
            listener,
            names,
            Some(&h.latest()?.report),
            audience.len() > 1,
        )
    });
    if let Some(reports) = reports {
        let mut advanced = false;
        for report in reports {
            advanced = trail.add(&mut h, report, None, false, false);
        }
        if advanced {
            return trail.updated(listener);
        }
        return answer(&h, listener, None, None, true, text.ends_with('?'));
    }
    // A change of mind about whom to trust doesn't amend the event.
    if adjacent && text.starts_with("actually") {
        if let Some(choice) = h.stance(intent, draft, listener, names) {
            return answer(&h, listener, intent, Some(choice), false, false);
        }
    }
    let choice = changes.short_timeline_choice(&h, timeline_prompt.as_deref(), draft, names);
    let draft = choice.as_deref().unwrap_or(draft);
    let continuing = adjacent || (recent_topic && changes.resumes_revision(&trail, &h, draft));
    if let Some(reply) = changes.discuss(
        &mut trail,
        &mut h,
        draft,
        continuing,
        listener,
        names,
        audience.len() > 1,
        None,
    ) {
        let reply = changes.describe_revisions(reply, listener, submitted);
        if reply.title == CONTRAST && !corrections::earlier_contrast(draft) {
            return Some(reply);
        }
        return Some(account_wording(reply, &h, listener, submitted));
    }
    // Possession is historical evidence. Even direct observation that a
    // person held an object cannot answer an ownership question.
    if adjacent {
        if let Some(answer) = h.ask_about_source(&text, listener, names) {
            return Some(answer);
        }
        let entry = h.latest()?;
        if source_question(&text)
            && !matches!(
                text.trim_end_matches('?'),
                "who did what" | "what did they say"
            )
        {
            if let Some(pair) = h.pair() {
                let [a, b] = pair.0;
                let lines = if a.via.is_some() || b.via.is_some() {
                    let versions = contrast(&pair, listener);
                    [
                        format!("{versions} Which account do you trust?"),
                        format!("{versions} I’d keep the two accounts separate."),
                    ]
                } else if a.direct || b.direct {
                    let (direct, other) = if a.direct { (a, b) } else { (b, a) };
                    let seen = direct.account(listener);
                    let name = &other.report.teller;
                    [
                        format!("{seen} For {name}’s version, I’m going by what you said."),
                        format!("{seen} You’re the one I heard {name}’s account from."),
                    ]
                } else {
                    let item = &entry.report.object;
                    let versions = contrast(&pair, listener);
                    [
                        format!("I know both versions about the {item} through you."),
                        format!("I’m relying on what you said. {versions}"),
                    ]
                };
                return response(CONTRAST, pair.sources(), lines);
            }
        }
        if !entry.direct
            && h.pair().is_none()
            && h.agreement().is_none()
            && matches!(
                text.trim_end_matches('?'),
                "did you see it"
                    | "did you see that"
                    | "did you see it yourself"
                    | "did you see that yourself"
                    | "did you actually see that"
                    | "were you there"
            )
        {
            let line = entry.account(listener);
            return response(
                REPORT,
                entry.source.into_iter().collect(),
                [
                    format!("I can’t confirm it firsthand. {line}"),
                    format!("{line} I can’t vouch for it firsthand."),
                ],
            );
        }
        if let Some(missing) = ["ownership", "possession", "handoff"]
            .into_iter()
            .find(|kind| {
                // Physical custody supplies a referent for "it", but is
                // never itself an ownership account. Leave those questions
                // to the scene's own ownership evidence.
                !(entry.direct && *kind == "ownership")
                    && topic_question(&text, kind, &entry.report.object, true)
                    && !h
                        .topics
                        .contains_key(&(kind.to_string(), entry.report.object.clone()))
            })
        {
            let item = &entry.report.object;
            let limit = match missing {
                "ownership" => format!("I can’t tell who owns the {item} from that."),
                "possession" => format!("That doesn’t tell me who has the {item} now."),
                _ => format!("That doesn’t tell me who handed over the {item}."),
            };
            let line = entry.account(listener);
            let (line, ids) = if let Some(pair) = h.pair() {
                (contrast(&pair, listener), pair.sources())
            } else {
                (line, entry.source.into_iter().collect())
            };
            return response(
                REPORT,
                ids,
                [format!("{limit} {line}"), format!("{line} {limit}")],
            );
        }
    }
    let question = h.select(&text, adjacent) || adjacent && source_question(&text);
    if question {
        return answer(&h, listener, None, None, false, true);
    }
    if matches!(intent, Some(Intent::Compare | Intent::Recall)) {
        if !adjacent
            && !text.split_whitespace().any(|w| {
                matches!(
                    w.trim_end_matches('?'),
                    "believe" | "trust" | "side" | "accounts" | "versions" | "stories"
                )
            })
        {
            return None;
        }
        return answer(&h, listener, intent, None, false, false);
    }
    if !adjacent {
        return None;
    }
    let choice = h.stance(intent, draft, listener, names)?;
    answer(&h, listener, intent, Some(choice), false, false)
}

#[cfg(test)]
mod object_account_tests {
    use super::*;

    const CAST: &[&str] = &["Mira Day", "Jo Vale", "Kai Hall"];
    const LISTENER: &str = "Jo Vale";

    fn claim(teller: usize, fact: ObjectFact) -> ObjectClaim {
        ObjectClaim {
            teller: CAST[teller].into(),
            object: "map".into(),
            fact,
        }
    }

    #[cfg(feature = "host")]
    mod receipts {
        use super::*;
        use crate::contracts::{DialogueInterpretation, Intent as Say, Request, Scope};
        use crate::story_authoring::{materialize, CreatorKindV1, InitialWorldOriginV1};
        use serde_json::{from_value, json};

        struct Conversation {
            engine: Engine,
            bo: String,
            cleo: String,
            eli: String,
        }

        impl Conversation {
            fn new() -> Self {
                Self::opening(false)
            }

            fn opening(include_eli: bool) -> Self {
                let cast = json!([
                    {"name":"Bo","description":"A gallery keeper."},
                    {"name":"Cleo","description":"An artist."},
                    {"name":"Eli","description":"A visitor."}
                ]);
                let input = from_value(json!({
                    "version":1,"profile":"narrative_v1","premise":"An artist shows you a drawing.",
                    "player_name":"You","player_description":"",
                    "presentation":{"version":1,"tone":"plain","excluded_phrases":[]},"cast":cast
                }))
                .unwrap();
                let mut people = cast;
                for person in people.as_array_mut().unwrap() {
                    person["location"] = json!(0);
                    person["known_by"] = json!([0, 1, 2, 3]);
                }
                let world = from_value(json!({
                    "version":1,"player_location":0,"routes":[],"beliefs":[],"possessions":[],
                    "locations":[{"name":"Gallery","description":"An exhibition is about to close."}],
                    "characters":people,
                    "facts":[{"text":"The gallery closes at dusk.","known_by":[0,1,2,3],"discoverable_at":null}]
                })).unwrap();
                let rules = from_value(json!({"keyword_book":[],"stats":[],"endings":[]})).unwrap();
                let origin = InitialWorldOriginV1::manual(
                    &input,
                    &world,
                    "Drawing at dusk",
                    Some(CreatorKindV1::Story),
                    Some(rules),
                )
                .unwrap();
                let scope = Scope {
                    story: "account-test".into(),
                    branch: "main".into(),
                };
                let seed = materialize(&origin, scope).unwrap();
                let actor = |name: &str| {
                    seed.actors
                        .iter()
                        .find(|(_, a)| a.name == name)
                        .unwrap()
                        .0
                        .clone()
                };
                let (bo, cleo, eli) = (actor("Bo"), actor("Cleo"), actor("Eli"));
                let mut scene = Self {
                    engine: Engine::new(seed).unwrap(),
                    bo,
                    cleo,
                    eli,
                };
                let mut audience = BTreeSet::from([scene.bo.clone(), scene.cleo.clone()]);
                if include_eli {
                    audience.insert(scene.eli.clone());
                }
                scene.say(
                    scene.bo.clone(),
                    audience,
                    "Cleo says she gave the drawing to Eli.",
                );
                scene
            }

            fn together(&mut self, words: &str) -> u64 {
                self.say(
                    self.bo.clone(),
                    BTreeSet::from([self.bo.clone(), self.cleo.clone()]),
                    words,
                )
            }

            fn privately(&mut self, who: String, words: &str) -> u64 {
                self.say(who.clone(), BTreeSet::from([who]), words)
            }

            fn say(&mut self, speaker: String, audience: BTreeSet<String>, words: &str) -> u64 {
                let reply = self
                    .engine
                    .account_comparison(&speaker, &audience, words)
                    .unwrap_or_else(|| panic!("unrecognized dialogue: {words}"));
                let wire = json!({"act":"respond","original":words,"line":reply.lines[0],
                    "division":{"step":"compare_accounts","source":reply.sources.first()}});
                let text = format!("Open scene: {wire}");
                let interpretation = Some(DialogueInterpretation {
                    original: words.into(),
                    label: "Discuss the accounts".into(),
                    model_profile: Some("deterministic-fake-v1".into()),
                });
                let intent = if audience.len() == 1 {
                    Say::Dialogue {
                        text,
                        audience,
                        interpretation,
                    }
                } else {
                    Say::GroupDialogue {
                        text,
                        speaker,
                        audience,
                        interpretation,
                    }
                };
                let request = Request {
                    version: 1,
                    scope: self.engine.scope().clone(),
                    turn: format!("report-{}", self.engine.revision()),
                    expected_revision: self.engine.revision(),
                    intent,
                };
                let proposal = Engine::proposal(&request).unwrap();
                let preview = self
                    .engine
                    .preview(&request, &proposal)
                    .unwrap_or_else(|e| panic!("could not preview {words}: {e:?}"));
                self.engine
                    .commit(&request, &proposal, preview.narration())
                    .unwrap()
                    .events()[0]
                    .sequence()
            }

            fn ask_cleo(&self, words: &str) -> AccountComparison {
                self.engine
                    .account_comparison(&self.cleo, &BTreeSet::from([self.cleo.clone()]), words)
                    .unwrap()
            }
        }

        #[test]
        fn a_changed_timeline_reaches_the_listener_only_on_redelivery_after_replay() {
            let mut scene = Conversation::opening(true);
            let (bo, cleo, eli) = (scene.bo.clone(), scene.cleo.clone(), scene.eli.clone());
            let pair = BTreeSet::from([cleo.clone(), eli.clone()]);
            scene.privately(bo.clone(), "No, I meant Bo, not Eli.");
            scene.together("Pass that correction on to Cleo.");
            scene.privately(bo.clone(), "Undo that correction.");
            scene.together("Tell Cleo I took it back.");
            scene.privately(bo.clone(), "I stand by my correction again.");
            scene.say(
                bo.clone(),
                BTreeSet::from([bo, eli.clone()]),
                "Tell Eli my correction stands again.",
            );
            scene.say(cleo, pair.clone(), "Pass Bo’s withdrawal on to Eli.");
            scene.privately(eli.clone(), "The withdrawal came first.");
            let share = "Tell Cleo which came first.";
            let first = scene.say(eli.clone(), pair.clone(), share);
            for question in [
                "Was that correction reinstated?",
                "Who got the drawing first?",
            ] {
                let answer = scene
                    .engine
                    .account_comparison(&eli, &pair, question)
                    .unwrap();
                assert_eq!(answer.sources, [first]);
                assert!(answer
                    .lines
                    .iter()
                    .all(|s| s.contains("I told Cleo") && s.contains("reinstated")));
            }
            scene.privately(eli.clone(), "The reinstatement came first.");
            scene.engine =
                Engine::replay(scene.engine.seed.clone(), scene.engine.receipts()).unwrap();
            let current = "Which version stands now?";
            assert_eq!(scene.ask_cleo(current).sources, [first]);
            assert!(scene.ask_cleo(current).lines[0].contains("reinstated"));
            let second = scene.say(eli, pair, share);
            scene.engine =
                Engine::replay(scene.engine.seed.clone(), scene.engine.receipts()).unwrap();
            for question in [
                current,
                "Who told you which came first?",
                "Who got the drawing first?",
            ] {
                let answer = scene.ask_cleo(question);
                assert_eq!(answer.sources, [second]);
                assert!(answer
                    .lines
                    .iter()
                    .all(|s| s.contains("Eli told me") && s.contains("withdrawn")));
            }
        }

        #[test]
        fn a_private_timeline_choice_survives_a_topic_change_and_replay_without_being_sent() {
            let mut scene = Conversation::opening(true);
            let (bo, cleo, eli) = (scene.bo.clone(), scene.cleo.clone(), scene.eli.clone());
            let pair = BTreeSet::from([cleo.clone(), eli.clone()]);
            scene.privately(bo.clone(), "No, I meant Bo, not Eli.");
            scene.privately(bo.clone(), "Undo that correction.");
            scene.privately(bo.clone(), "I stand by my correction again.");
            scene.together("Tell Cleo which came first.");
            let via = scene.say(cleo.clone(), pair.clone(), "Tell Eli which came first.");
            scene.privately(bo.clone(), "Undo that correction.");
            let direct = scene.say(
                bo.clone(),
                BTreeSet::from([bo, eli.clone()]),
                "Tell Eli which came first.",
            );
            let personal = BTreeSet::from([eli.clone()]);
            assert!(scene
                .engine
                .account_comparison(&eli, &personal, "I trust Bo.")
                .is_none_or(|r| !r.lines[0].contains("Bo’s timeline.")));
            scene.privately(eli.clone(), "Compare their timelines.");
            for short in ["Bo.", "I trust Bo.", "Cleo."] {
                let answer = scene
                    .engine
                    .account_comparison(&eli, &BTreeSet::from([eli.clone()]), short)
                    .unwrap();
                assert_eq!(answer.sources, [via, direct]);
                assert!(answer.lines[0].starts_with("You trust "));
            }
            scene.privately(eli.clone(), "What order did Cleo give you?");
            assert!(scene
                .engine
                .account_comparison(&eli, &personal, "Bo.")
                .is_none_or(|r| !r.lines[0].contains("Bo’s timeline.")));
            scene.privately(eli.clone(), "Compare their timelines.");
            let choice = scene.privately(eli.clone(), "I trust Bo.");
            scene.privately(eli.clone(), "Bo says he owns the map.");
            scene.engine =
                Engine::replay(scene.engine.seed.clone(), scene.engine.receipts()).unwrap();
            let resume = "Back to the drawing, which version stands now?";
            let answer = scene
                .engine
                .account_comparison(&eli, &BTreeSet::from([eli.clone()]), resume)
                .unwrap();
            assert_eq!(answer.sources, [via, direct, choice]);
            assert!(answer
                .lines
                .iter()
                .all(|line| line.starts_with("You trust Bo’s timeline.")));
            scene.privately(eli.clone(), resume);
            let public = scene.say(eli, pair, "Tell Cleo which came first.");
            scene.engine =
                Engine::replay(scene.engine.seed.clone(), scene.engine.receipts()).unwrap();
            let forwarded = scene.ask_cleo("What order did Eli give you?");
            assert_eq!(forwarded.sources, [public]);
            assert!(forwarded
                .lines
                .iter()
                .all(|s| s.contains("They heard it from Bo.") && !s.contains("trust")));
            scene.privately(scene.eli.clone(), "I don’t trust either timeline.");
            scene.engine =
                Engine::replay(scene.engine.seed.clone(), scene.engine.receipts()).unwrap();
            let reopened = scene
                .engine
                .account_comparison(&scene.eli, &personal, "Which version stands now?")
                .unwrap();
            assert_eq!(reopened.title, CONTRAST);
            assert_eq!(reopened.sources, [via, direct]);
            let short = scene
                .engine
                .account_comparison(&scene.eli, &personal, "Cleo.")
                .unwrap();
            assert!(short.lines[0].starts_with("You trust Cleo’s timeline."));
        }

        #[test]
        fn numbered_edit_resumes_only_the_report_this_listener_heard() {
            let mut scene = Conversation::new();
            let edit = "Correction to the first handoff: Cleo gave it to Bo.";
            let shared = scene.engine.receipts()[0].events()[0].sequence();
            scene.privately(scene.bo.clone(), edit);
            scene.privately(scene.bo.clone(), "I take back my correction.");
            assert!(scene
                .engine
                .account_comparison(
                    &scene.cleo,
                    &BTreeSet::from([scene.cleo.clone()]),
                    "Correction to the first one: Cleo gave it to Bo."
                )
                .is_none());
            assert_eq!(scene.ask_cleo(edit).sources, [shared]);
            let local = scene.privately(scene.cleo.clone(), edit);
            let first = "Who got the drawing first?";
            assert_eq!(scene.ask_cleo(first).sources, [local]);
            scene.engine =
                Engine::replay(scene.engine.seed.clone(), scene.engine.receipts()).unwrap();
            assert_eq!(scene.ask_cleo(first).sources, [local]);
            let withdrawn = scene.privately(scene.cleo.clone(), "I take back my correction.");
            assert_eq!(scene.ask_cleo(first).sources, [withdrawn]);
        }

        #[test]
        fn witnesses_keep_group_revisions_across_an_unheard_aside() {
            let mut scene = Conversation::new();
            scene.together("No, I meant Bo, not Eli.");
            for (revision, question) in [
                ("Undo that correction.", "Was that correction withdrawn?"),
                (
                    "I stand by my correction again.",
                    "Was that correction reinstated?",
                ),
            ] {
                scene.privately(scene.eli.clone(), "Cleo says she gave the scarf to Bo.");
                let id = scene.together(revision);
                assert_eq!(scene.ask_cleo(question).sources, [id], "{revision}");
                scene.engine =
                    Engine::replay(scene.engine.seed.clone(), scene.engine.receipts()).unwrap();
                assert_eq!(scene.ask_cleo(question).sources, [id], "{revision}");
            }
        }

        #[test]
        fn a_saved_duplicate_notice_replays_exactly_but_new_turns_use_the_latest_message() {
            let mut scene = Conversation::new();
            let mut send = || {
                scene.privately(scene.bo.clone(), "No, I meant Bo, not Eli.");
                scene.privately(scene.bo.clone(), "Undo that correction.");
                scene.together("Tell Cleo I took it back.")
            };
            let first = send();
            let second = send();
            let question = "Was that correction withdrawn?";
            assert_eq!(scene.ask_cleo(question).sources, [second]);
            let current = scene.engine.clone();
            // Reproduce the old accepted line and primary citation. A
            // fresh proposal with the very same wording must be rejected.
            scene.engine.legacy_account_projection = true;
            assert_eq!(scene.ask_cleo(question).sources, [first]);
            scene.privately(scene.cleo.clone(), question);
            let past = scene.engine.receipts().last().unwrap();
            assert!(current.preview(past.request(), past.proposal()).is_err());
            let records = scene
                .engine
                .canonical_records()
                .iter()
                .map(|record| serde_json::to_string(record).unwrap())
                .collect::<Vec<_>>();
            let seed = current.seed.clone();
            scene.engine = Engine::restore(seed.clone(), &records).unwrap();
            assert!(!scene.engine.legacy_account_projection);
            assert_eq!(scene.ask_cleo(question).sources, [second]);

            let mut invalid = records;
            let last = invalid.last_mut().unwrap();
            let mut record: serde_json::Value = serde_json::from_str(last).unwrap();
            let receipt = if record.get("receipt").is_some() {
                &mut record["receipt"]
            } else {
                &mut record
            };
            receipt["narration"] = json!("A different result.");
            *last = serde_json::to_string(&record).unwrap();
            assert!(Engine::restore(seed, &invalid).is_err());
        }
    }

    #[test]
    fn returning_to_a_named_item_restores_only_that_correction() {
        let mut h = Accounts::default();
        let mut trail = handoffs::Trail::default();
        let mut changes = corrections::Changes::default();
        for (id, item) in [(1, "map"), (7, "scarf")] {
            let mut report = claim(
                0,
                Transfer {
                    from: CAST[0].into(),
                    to: CAST[2].into(),
                },
            );
            report.object = item.into();
            trail.add(&mut h, report, Some(id), false, true);
            let answer = changes
                .discuss(
                    &mut trail,
                    &mut h,
                    "No, I meant Jo, not Kai.",
                    true,
                    LISTENER,
                    CAST,
                    false,
                    Some((id + 3, &[id])),
                )
                .unwrap();
            assert_eq!(answer.sources, [id]);
        }
        let topic = corrections::topic_return("Back to the Map, who told whom?").unwrap();
        let reply = resume_topic(
            &mut h,
            &mut trail,
            &mut changes,
            topic,
            LISTENER,
            CAST,
            false,
            None,
        )
        .unwrap();
        assert_eq!(reply.sources, [4]);
        assert!(reply
            .lines
            .iter()
            .all(|line| line.contains("map") && !line.contains("scarf")));
        assert_eq!(trail.selected, Some(("map".into(), 0)));
        // Replaying the question must select the same exchange, even
        // after another object was in focus before the player returned.
        h.focus = Some(("handoff".into(), "scarf".into()));
        resume_topic(
            &mut h,
            &mut trail,
            &mut changes,
            topic,
            LISTENER,
            CAST,
            false,
            Some((13, &[4])),
        )
        .unwrap();
        let follow = changes
            .discuss(
                &mut trail,
                &mut h,
                "Did you hear it firsthand?",
                true,
                LISTENER,
                CAST,
                false,
                None,
            )
            .unwrap();
        assert_eq!(follow.sources, [4]);
        assert!(follow.lines.iter().all(|line| line.contains("firsthand")));
        // A group reference to another correction cannot authorize a private link.
        assert!(resume_topic(
            &mut h,
            &mut trail,
            &mut changes,
            topic,
            LISTENER,
            CAST,
            true,
            Some((16, &[10]))
        )
        .is_none());
        assert!(h.focus.is_none() && trail.selected.is_none());
        let other = corrections::topic_return("About the star map, who told you that?").unwrap();
        let unknown = resume_topic(
            &mut h,
            &mut trail,
            &mut changes,
            other,
            LISTENER,
            CAST,
            false,
            None,
        )
        .unwrap();
        assert!(unknown.sources.is_empty());
        assert!(h.focus.is_none() && trail.selected.is_none());
    }

    #[test]
    fn a_topic_return_reinstates_the_selected_item_without_rewriting_the_other() {
        let mut h = Accounts::default();
        let mut trail = handoffs::Trail::default();
        let mut changes = corrections::Changes::default();
        for (id, item) in [(1, "map"), (10, "scarf")] {
            let mut report = claim(
                0,
                Transfer {
                    from: CAST[0].into(),
                    to: CAST[2].into(),
                },
            );
            report.object = item.into();
            trail.add(&mut h, report, Some(id), false, true);
            for (event, words) in [
                (id + 3, "No, I meant Jo, not Kai."),
                (id + 6, "I take back my correction."),
            ] {
                let response = changes
                    .discuss(
                        &mut trail,
                        &mut h,
                        words,
                        true,
                        LISTENER,
                        CAST,
                        false,
                        Some((event, &[event - 3])),
                    )
                    .unwrap();
                assert_eq!(response.sources, [event - 3]);
            }
        }
        // Leaving the conversation invalidates an unqualified edit.
        let stale = changes
            .discuss(
                &mut trail,
                &mut h,
                "My correction stands again.",
                false,
                LISTENER,
                CAST,
                false,
                None,
            )
            .unwrap();
        assert!(stale.sources.is_empty());
        let question =
            corrections::topic_return("Back to the map, was that correction withdrawn?").unwrap();
        let answer = resume_topic(
            &mut h,
            &mut trail,
            &mut changes,
            question,
            LISTENER,
            CAST,
            false,
            Some((19, &[7])),
        )
        .unwrap();
        assert_eq!(answer.sources, [7]);
        let restored = changes
            .discuss(
                &mut trail,
                &mut h,
                "My correction stands again.",
                true,
                LISTENER,
                CAST,
                false,
                Some((22, &[7])),
            )
            .unwrap();
        assert_eq!(restored.sources, [7]);
        assert!(restored
            .lines
            .iter()
            .all(|line| line.contains("map") && line.contains("to me")));
        for (item, source) in [("map", 22), ("scarf", 16)] {
            let result = resume_topic(
                &mut h,
                &mut trail,
                &mut changes,
                (item, "Was that correction reinstated?"),
                LISTENER,
                CAST,
                false,
                None,
            )
            .unwrap();
            assert_eq!(result.sources, [source]);
            assert!(result
                .lines
                .iter()
                .all(|line| line.contains("haven’t heard") == (item == "scarf")));
        }
    }

    #[test]
    fn a_return_to_two_revised_handoffs_asks_which_and_preserves_the_choice() {
        let mut h = Accounts::default();
        let mut trail = handoffs::Trail::default();
        let mut changes = corrections::Changes::default();
        for (id, from, order) in [(1, 0, "first"), (7, 1, "second")] {
            let report = claim(
                from,
                Transfer {
                    from: CAST[from].into(),
                    to: CAST[2].into(),
                },
            );
            trail.add(&mut h, report, Some(id), false, true);
            let recipient = if from == 0 { "Jo" } else { "Mira" };
            let words = format!(
                "Correction to the {order} handoff: {} gave it to {recipient}.",
                CAST[from]
            );
            let answer = changes
                .discuss(
                    &mut trail,
                    &mut h,
                    &words,
                    true,
                    LISTENER,
                    CAST,
                    false,
                    Some((id + 3, &[id])),
                )
                .unwrap();
            assert_eq!(answer.sources, [id], "{:?}", answer.lines);
        }
        let topic = corrections::topic_return("Back to the map, who told whom?").unwrap();
        let reply = resume_topic(
            &mut h,
            &mut trail,
            &mut changes,
            topic,
            LISTENER,
            CAST,
            false,
            Some((13, &[4, 10])),
        )
        .unwrap();
        assert_eq!(reply.sources, [4, 10]);
        assert!(trail.pending() && h.focus.is_none());
        let pick = changes
            .discuss(
                &mut trail,
                &mut h,
                "The earlier one.",
                true,
                LISTENER,
                CAST,
                false,
                Some((16, &[4])),
            )
            .unwrap();
        assert_eq!(pick.sources, [4], "{:?}", pick.lines);
        let follow = changes
            .discuss(
                &mut trail,
                &mut h,
                "Who told whom?",
                true,
                LISTENER,
                CAST,
                false,
                None,
            )
            .unwrap();
        assert_eq!(follow.sources, [4]);
    }

    #[test]
    fn older_comparisons_require_the_same_pair_and_exact_words() {
        let mut h = Accounts::default();
        h.add(claim(0, Owner(CAST[0].into())), Some(1), false);
        h.add(claim(2, Owner(CAST[2].into())), Some(4), false);
        let pair = h.pair().unwrap();
        assert!(corrections::earlier_contrast("Who told whom?"));
        assert!(!corrections::earlier_contrast("Who said what?"));
        let old = format!("{} Which account do you trust?", contrast(&pair, LISTENER));
        let current =
            response(CONTRAST, pair.sources(), ["First".into(), "Second".into()]).unwrap();
        let restored = account_wording(current.clone(), &h, LISTENER, Some(&old));
        assert_eq!(restored.lines[0], old);
        assert_eq!(restored.sources, [1, 4]);
        assert_eq!(
            account_wording(current.clone(), &h, LISTENER, None),
            current
        );
        assert_eq!(
            account_wording(
                current.clone(),
                &h,
                LISTENER,
                Some("Which account do you trust?")
            ),
            current
        );
        let mut different = current;
        different.sources = vec![4, 7];
        assert_eq!(
            account_wording(different.clone(), &h, LISTENER, Some(&old)),
            different
        );
        let old = "So you’re saying Jo received it. I had me down as the recipient.";
        let amended = response(
            REPORT,
            vec![1],
            [
                "So you’re saying Jo received it. I thought you meant me.".into(),
                "Other".into(),
            ],
        )
        .unwrap();
        assert_eq!(
            account_wording(amended, &h, LISTENER, Some(old)).lines[0],
            old
        );
    }

    #[test]
    fn an_unheard_aside_does_not_interrupt_who_told_whom() {
        assert!(corrections::needs_recent_message("who told whom"));
        let aside = BTreeSet::from(["sol".to_owned(), "player".to_owned()]);
        let heard = BTreeSet::from(["pip".to_owned(), "player".to_owned()]);
        assert!(keep_topic(true, "pip", [&aside].into_iter()));
        assert!(!keep_topic(false, "pip", [&aside].into_iter()));
        assert!(!keep_topic(true, "pip", [&aside, &heard].into_iter()));
    }

    #[test]
    fn picking_the_players_account_uses_the_same_possessive_on_recall() {
        let mut h = Accounts::default();
        let report = |to: &str| {
            claim(
                0,
                Transfer {
                    from: CAST[0].into(),
                    to: to.into(),
                },
            )
        };
        h.add(report("you"), Some(4), false);
        let key = h.focus.clone().unwrap();
        h.topics.get_mut(&key).unwrap().push(Account {
            report: report(CAST[2]),
            source: Some(10),
            direct: false,
            via: Some(CAST[0].into()),
        });
        let choice = Judgment::ByContent("you".into());
        let decision = answer(&h, LISTENER, None, Some(choice), false, false).unwrap();
        assert!(decision
            .lines
            .iter()
            .all(|s| s.contains(" your ") && !s.contains("you’s")));
        h.remember(13, Judgment::ByContent("you".into()), &decision.sources);
        let recall = answer(&h, LISTENER, Some(&Intent::Recall), None, false, false).unwrap();
        assert!(recall
            .lines
            .iter()
            .all(|s| s.contains("your account") && !s.contains("you’s")));
        assert_eq!(recall.sources, [4, 10, 13]);
    }

    #[test]
    fn self_claims_name_both_people_and_leave_ownership_unsettled() {
        let mut h = Accounts::default();
        h.add(claim(0, Owner(CAST[0].into())), Some(1), false);
        h.add(claim(2, Owner(CAST[2].into())), Some(4), false);
        let reply = answer(&h, LISTENER, None, None, false, true).unwrap();
        assert!(reply.lines.iter().all(|line| line
            .contains("Mira Day and Kai Hall each claim the map as their own")
            && !line.contains("belongs to them")));
    }

    #[test]
    fn holder_owner_recipient_and_actor_are_independent() {
        let mut h = Accounts::default();
        h.add(
            claim(
                1,
                Transfer {
                    from: "you".into(),
                    to: LISTENER.into(),
                },
            ),
            Some(2),
            true,
        );
        h.add(claim(1, Holder(LISTENER.into())), Some(2), true);
        h.add(claim(0, Owner(CAST[0].into())), Some(4), false);
        assert!(h.pair().is_none());
        h.add(claim(2, Owner(CAST[2].into())), Some(7), false);
        assert_eq!(h.pair().unwrap().sources(), [4, 7]);
        h.remember(10, Judgment::Back(CAST[0].into()), &[7, 4]);
        assert!(h.select("Who has the map?", false));
        let held = answer(&h, LISTENER, None, None, false, true).unwrap();
        assert_eq!(held.sources, [2]);
        assert!(held
            .lines
            .iter()
            .all(|l| l.contains("I had the map then") && !l.contains("owns")));
        h.add(
            claim(
                2,
                Transfer {
                    from: "you".into(),
                    to: CAST[2].into(),
                },
            ),
            Some(13),
            false,
        );
        let pair = h.pair().unwrap();
        assert_eq!(pair.sources(), [2, 13]);
        let reply = contrast(&pair, LISTENER);
        assert!(
            reply.contains("you handed the map to me")
                && reply.contains("I heard you say Kai Hall")
        );
        assert!(h.select("Who owns it?", true));
        assert!(h.select("Who actually owns the map?", false));
        let recalled = answer(&h, LISTENER, Some(&Intent::Recall), None, false, false).unwrap();
        assert_eq!(recalled.sources, [4, 7, 10]);
        assert!(recalled
            .lines
            .iter()
            .all(|line| line.contains("believed Mira Day")));
    }

    #[test]
    fn choose_by_content_then_correct_the_record_without_inheriting_the_choice() {
        let mut h = Accounts::default();
        for (n, who) in [(1, 0), (4, 2)] {
            h.add(
                claim(
                    who,
                    Action {
                        actor: CAST[who].into(),
                        verb: "hid".into(),
                    },
                ),
                Some(n),
                false,
            );
        }
        let side = h
            .stance(None, "I think Kai hid it.", LISTENER, CAST)
            .unwrap();
        assert_eq!(side, Judgment::ByContent(CAST[2].into()));
        let source = h
            .ask_about_source("did kai see it?", LISTENER, CAST)
            .unwrap();
        assert_eq!(source.sources, [4]);
        assert!(source
            .lines
            .iter()
            .all(|s| s.contains("don’t know whether Kai Hall saw it") && !s.contains("Mira")));
        assert!(h
            .ask_about_source("did jo see it?", LISTENER, CAST)
            .is_none());
        h.remember(7, side, &[4, 1]);
        let remembered = answer(&h, LISTENER, Some(&Intent::Recall), None, false, false).unwrap();
        assert!(remembered
            .lines
            .iter()
            .all(|l| l.contains("thought Kai Hall hid the map") && !l.contains("believed Kai")));
        assert!(h
            .stance(None, "I think Jo hid it.", LISTENER, CAST)
            .is_none());
        h.add(
            claim(
                0,
                Action {
                    actor: CAST[2].into(),
                    verb: "hid".into(),
                },
            ),
            Some(10),
            false,
        );
        assert!(h.pair().is_none());
        assert_eq!(h.agreement().unwrap().sources(), [4, 10]);
        h.add(
            claim(
                0,
                Action {
                    actor: CAST[0].into(),
                    verb: "hid".into(),
                },
            ),
            Some(13),
            false,
        );
        let recalled = answer(&h, LISTENER, Some(&Intent::Recall), None, false, false).unwrap();
        assert_eq!(recalled.sources, [4, 13]);
        assert!(recalled.lines.iter().all(|s| !s.contains("Kai Hall")));
    }

    #[test]
    fn named_reports_need_a_shared_referent_and_do_not_change_the_verb() {
        let first = claim(0, Owner(CAST[0].into()));
        let later = "Kai says it belongs to him.";
        assert!(attribution(later, LISTENER, CAST, None, false).is_none());
        assert!(attribution(later, LISTENER, CAST, Some(&first), false).is_some());
        assert!(attribution("Kai says you took the map.", LISTENER, CAST, None, true).is_none());
        assert!(attribution(
            "Mira says Jo owns the map, but Kai says Jo hid it.",
            LISTENER,
            CAST,
            None,
            false
        )
        .is_none());
        let mut h = Accounts::default();
        h.add(
            claim(
                0,
                Action {
                    actor: CAST[0].into(),
                    verb: "hid".into(),
                },
            ),
            Some(1),
            false,
        );
        h.add(
            claim(
                2,
                Action {
                    actor: CAST[2].into(),
                    verb: "moved".into(),
                },
            ),
            Some(4),
            false,
        );
        assert!(h.pair().is_none());
        assert!(h.select("Who hid the map?", false));
        assert!(!h.select("Who moved it?", false));
        assert_eq!(h.latest().unwrap().source, Some(1));
    }
}
