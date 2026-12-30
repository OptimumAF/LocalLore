//! An object can change hands more than once. Keep distinct transfers in
//! order, with alternative accounts attached to the particular transfer.
//! The caller projects the branch and audience *before* adding anything.
use super::*;

type Leg = Vec<Entry>;

#[derive(Default)]
pub(super) struct Trail {
    items: BTreeMap<String, Vec<Leg>>,
    // An ordinal follow-up refers to the last transfer discussed, even if
    // that was not the most recent one. This is rebuilt from spoken turns.
    selected: Option<(String, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    All,
    Index(usize),
    Last,
    Now,
    Next,
    Previous,
    Giver,
    Recipient,
    After,
    Before,
    Source,
}

fn transfer(entry: &Entry) -> (&str, &str) {
    match &entry.report.fact {
        Transfer { from, to } => (from, to),
        _ => unreachable!("only transfer claims enter a handoff trail"),
    }
}

fn question(text: &str) -> String {
    let q = normalized(text.trim());
    let q = q.trim_end_matches(['?', '!', '.']);
    let q = q
        .strip_prefix("so, ")
        .or_else(|| q.strip_prefix("so "))
        .unwrap_or(q);
    q.replace("hand-offs", "handoffs")
        .replace("hand-off", "handoff")
        .replace("actually ", "")
        .replace("really ", "")
}

// Match complete questions. In particular, do not turn an instruction to
// pass an item on, or an assertion embedded in a question, into a transfer.
fn query(
    q: &str,
    item: &str,
    implicit: bool,
    listener: &str,
    names: &[&str],
) -> Option<(Pick, Option<String>)> {
    let person = |s: &str| match s {
        "me" | "i" => Some("you".to_string()),
        _ => account_language::person(s, listener, names).map(str::to_string),
    };
    let plain = |p| Some((p, None));
    if implicit {
        match q {
            "who got it next"
            | "who had it next"
            | "and then"
            | "what happened next"
            | "who got it after that"
            | "who received it next"
            | "what happened after that"
            | "what about the next handoff" => return plain(Pick::Next),
            "who had it before that"
            | "who had it just before that"
            | "what about the previous handoff"
            | "who got it before that" => return plain(Pick::Previous),
            "who gave it to whom"
            | "who gave what to whom"
            | "walk me through the handoffs"
            | "what was the order"
            | "how did it change hands"
            | "who passed it to whom"
            | "who had it in order"
            | "can you trace it"
            | "can you walk me through it" => return plain(Pick::All),
            "did you see that handoff"
            | "did you see that one"
            | "how do you know"
            | "how do you know that"
            | "did you see that yourself"
            | "were you there"
            | "did you see that"
            | "did you see it yourself"
            | "did you see it"
            | "who told you that"
            | "who told you" => return plain(Pick::Source),
            _ => {}
        }
    }
    for (term, pick) in [
        ("first", Pick::Index(0)),
        ("second", Pick::Index(1)),
        ("third", Pick::Index(2)),
        ("fourth", Pick::Index(3)),
        ("last", Pick::Last),
        ("latest", Pick::Last),
        ("most recent", Pick::Last),
    ] {
        let handoff = format!("the {term} handoff");
        for prefix in [
            "did you see",
            "did you witness",
            "were you there for",
            "who made",
            "who received",
            "what happened at",
            "tell me about",
            "what about",
            "who told you about",
            "how do you know about",
            "who witnessed",
        ] {
            let phrase = format!("{prefix} {handoff}");
            if (implicit && q == phrase)
                || q == format!("{phrase} of the {item}")
                || q == format!("{prefix} the {term} {item} handoff")
            {
                return plain(pick);
            }
        }
    }
    for noun in [Some(format!("the {item}")), implicit.then(|| "it".into())]
        .into_iter()
        .flatten()
    {
        for verb in ["gave", "handed", "passed"] {
            if let Some(name) = q
                .strip_prefix(&format!("who {verb} {noun} to "))
                .and_then(person)
            {
                return Some((Pick::Recipient, Some(name)));
            }
        }
        for verb in ["give", "hand", "pass"] {
            if let Some(name) = q
                .strip_prefix("who did ")
                .and_then(|r| r.strip_suffix(&format!(" {verb} {noun} to")))
                .and_then(person)
            {
                return Some((Pick::Giver, Some(name)));
            }
        }
        for prefix in [
            "who got",
            "who received",
            "who had",
            "who held",
            "who passed",
            "who handed over",
            "who was given",
        ] {
            if let Some(tail) = q.strip_prefix(&format!("{prefix} {noun} ")) {
                match tail {
                    "first" | "originally" | "at first" => return plain(Pick::Index(0)),
                    "second" => return plain(Pick::Index(1)),
                    "third" => return plain(Pick::Index(2)),
                    "fourth" => return plain(Pick::Index(3)),
                    "last" | "most recently" => return plain(Pick::Last),
                    "next" if implicit => return plain(Pick::Next),
                    _ => {}
                }
                for (pre, which) in [("after ", Pick::After), ("before ", Pick::Before)] {
                    if let Some(name) = tail.strip_prefix(pre).and_then(person) {
                        return Some((which, Some(name)));
                    }
                }
            }
        }
        if [
            "who has",
            "who's got",
            "who is holding",
            "who's holding",
            "who ended up with",
            "where is",
            "who do you think has",
        ]
        .iter()
        .any(|prefix| q == format!("{prefix} {noun} now") || q == format!("{prefix} {noun}"))
        {
            return plain(Pick::Now);
        }
        if [
            "walk me through the handoffs of",
            "trace the handoffs of",
            "can you trace the handoffs of",
            "trace the path of",
            "who handled",
            "who passed around",
        ]
        .iter()
        .any(|p| q == format!("{p} {noun}"))
            || q == format!("how did {noun} change hands")
            || q == format!("who gave {noun} to whom")
            || q == format!("who had {noun} in order")
            || q == format!("who passed {noun} to whom")
            || q == format!("who has had {noun}")
        {
            return plain(Pick::All);
        }
    }
    None
}

fn sources(entries: impl IntoIterator<Item = Option<u64>>) -> Vec<u64> {
    let mut ids = Vec::new();
    for id in entries.into_iter().flatten() {
        if !ids.contains(&id) {
            ids.push(id)
        }
    }
    ids
}

fn wording(entry: &Entry, listener: &str, noun: &str) -> String {
    let (from, to) = transfer(entry);
    let actor = subject(from, listener);
    let recipient = target(to, listener);
    let teller = &entry.report.teller;
    if entry.direct {
        if from == listener {
            return format!("I handed {noun} to {recipient}.");
        }
        if to == listener {
            return format!("I received {noun} from {}.", target(from, listener));
        }
        return format!("I saw {actor} hand {noun} to {recipient}.");
    }
    if teller == "you" {
        return format!("You said {actor} handed {noun} to {recipient}.");
    }
    if teller == listener {
        return format!("You remember me saying {actor} handed {noun} to {recipient}.");
    }
    format!("You told me {}", reported_step(entry, listener, noun))
}

fn reported_step(entry: &Entry, listener: &str, noun: &str) -> String {
    let (from, to) = transfer(entry);
    let actor = subject(from, listener);
    let recipient = target(to, listener);
    let teller = &entry.report.teller;
    if teller == from {
        return format!("{teller} says they passed {noun} to {recipient}.");
    }
    if teller == to {
        return format!(
            "{teller} says they got {noun} from {}.",
            target(from, listener)
        );
    }
    format!("{teller} says {actor} handed {noun} to {recipient}.")
}

// Keep the attribution across a recap. A witnessed event starts a new perspective.
fn following(prior: &Entry, entry: &Entry, listener: &str) -> String {
    let teller = &entry.report.teller;
    if prior.direct || entry.direct || teller == "you" || teller == listener {
        return wording(entry, listener, "it");
    }
    if prior.report.teller == *teller {
        let (from, to) = transfer(entry);
        return format!(
            "In that account, {} then handed it to {}.",
            subject(from, listener),
            target(to, listener)
        );
    }
    reported_step(entry, listener, "it")
}

fn gap(a: &Entry, b: &Entry) -> bool {
    transfer(a).1 != transfer(b).0
}

fn best(leg: &Leg) -> Option<&Entry> {
    let latest = leg.last()?;
    if leg.iter().any(|a| a.report.fact != latest.report.fact) {
        return None;
    }
    Some(leg.iter().find(|a| a.direct).unwrap_or(latest))
}

impl Trail {
    /// A directly observed transfer is a new event even if the parties repeat.
    /// Without timing words, only an onward pass from the previous recipient
    /// implies a sequence. Two recipients for the same pass remain alternatives.
    pub(super) fn add(
        &mut self,
        h: &mut Accounts,
        claim: ObjectClaim,
        id: Option<u64>,
        direct: bool,
        ordered: bool,
    ) -> bool {
        let Transfer { from, to } = &claim.fact else {
            h.add(claim, id, direct);
            return false;
        };
        let key = claim.topic();
        let legs = self.items.entry(claim.object.clone()).or_default();
        // An unqualified retelling supports the existing step. Another
        // occurrence of the same pass requires timing or direct evidence.
        let repeated = legs
            .iter()
            .rposition(|leg| leg.iter().any(|a| a.report.fact == claim.fact));
        let onward = legs
            .last()
            .is_some_and(|leg| leg.iter().any(|a| transfer(a).1 == from));
        let advances = direct || ordered || (onward && repeated.is_none());
        // A later report can account for a single missing link between
        // two known transfers. Never fill it from the endpoints alone.
        let mut bridges = legs.windows(2).enumerate().filter_map(|(i, pair)| {
            let left = best(&pair[0])?;
            let right = best(&pair[1])?;
            (transfer(left).1 == from && transfer(right).0 == to).then_some(i + 1)
        });
        let index = if legs.is_empty() || advances {
            legs.push(Vec::new());
            legs.len() - 1
        } else if let Some(i) = repeated {
            i
        } else if let Some(i) = bridges.next().filter(|_| bridges.next().is_none()) {
            legs.insert(i, Vec::new());
            i
        } else {
            legs.len() - 1
        };
        let leg = &mut legs[index];
        // Reuse the existing per-teller correction and witness precedence
        // inside a single step. Other steps retain their original receipts.
        h.topics.insert(key.clone(), std::mem::take(leg));
        h.add(claim, id, direct);
        *leg = h.topics[&key].clone();
        self.selected = Some((key.1.clone(), index));
        h.focus = Some(key);
        (advances && index > 0) || (repeated.is_none() && index + 1 < legs.len())
    }

    pub(super) fn recap(&self, listener: &str) -> Option<AccountComparison> {
        let (item, _) = self.selected.as_ref()?;
        walk(self.items.get(item)?, item, listener)
    }

    pub(super) fn updated(&self, listener: &str) -> Option<AccountComparison> {
        let (item, i) = self.selected.as_ref()?;
        let legs = self.items.get(item)?;
        if *i + 1 < legs.len() {
            return walk(&legs[i.saturating_sub(1)..=i + 1], item, listener);
        }
        let latest = best(legs.get(*i)?)?;
        let line = wording(latest, listener, &format!("the {item}"));
        let Some(prior) = i.checked_sub(1).and_then(|j| legs.get(j)).and_then(best) else {
            return response(
                REPORT,
                vec![],
                [
                    format!("{line} What happened next?"),
                    format!("{line} Who had it after that?"),
                ],
            );
        };
        let first = wording(prior, listener, &format!("the {item}"));
        let next = following(prior, latest, listener);
        let links = sources([prior.source, latest.source]);
        if gap(prior, latest) {
            return response(
                REPORT,
                links,
                [
                    format!("{first} {next} I can’t account for the step in between."),
                    format!(
                        "{first} {next} How did it get from {} to {}?",
                        target(transfer(prior).1, listener),
                        target(transfer(latest).0, listener)
                    ),
                ],
            );
        }
        response(
            REPORT,
            links,
            [
                format!(
                    "{first} {next} That would put it with {} next.",
                    target(transfer(latest).1, listener)
                ),
                format!("{first} {next} Those accounts fit together."),
            ],
        )
    }

    // Replaying a question restores its focus, so "what happened next?"
    // means the same thing after a cold resume or a branch fork.
    pub(super) fn ask(
        &mut self,
        h: &mut Accounts,
        text: &str,
        adjacent: bool,
        listener: &str,
        names: &[&str],
    ) -> Option<AccountComparison> {
        let q = question(text);
        let mut hits = self.items.keys().filter_map(|item| {
            let implicit = adjacent && h.focus.as_ref().is_some_and(|k| k.1 == *item);
            let (pick, name) = query(&q, item, implicit, listener, names)?;
            Some((item.clone(), pick, name))
        });
        let Some((item, pick, name)) = hits.next() else {
            // Never confirm an unseen event on the strength of the question.
            // Limit this to unmistakable handoff questions, leaving ordinary
            // scene and inventory questions to their own handlers.
            let explicit = q
                .split_once("handoff of the ")
                .or_else(|| q.split_once("handoffs of the "))
                .is_some_and(|(_, item)| {
                    !item.is_empty() && query(&q, item, false, listener, names).is_some()
                });
            if explicit
                || (["who got the ", "who received the "]
                    .iter()
                    .any(|p| q.starts_with(p))
                    && [" first", " second", " third", " last"]
                        .iter()
                        .any(|p| q.ends_with(p)))
            {
                return response(
                    REPORT,
                    vec![],
                    [
                        "I don’t know of a handoff like that. What did you hear?".into(),
                        "I can’t place that handoff. Who told you about it?".into(),
                    ],
                );
            }
            return None;
        };
        if hits.next().is_some() {
            return None;
        }
        let legs = self.items.get(&item)?;
        let last = legs.len().checked_sub(1)?;
        let selected = self
            .selected
            .as_ref()
            .filter(|(key, _)| key == &item)
            .map_or(last, |(_, i)| *i);
        let handoff = ("handoff".into(), item.clone());
        if pick == Pick::Source && (h.focus.as_ref() != Some(&handoff) || h.pair().is_some()) {
            return None;
        }
        if pick == Pick::Now {
            // A newer explicit sighting can update custody independently.
            let holder = h
                .topics
                .get(&("possession".to_string(), item.clone()))
                .and_then(|entries| entries.last());
            let latest = legs[last].last()?;
            if latest.direct || holder.is_some_and(|a| a.source >= latest.source) {
                let key = ("possession".to_string(), item.clone());
                if !h.topics.contains_key(&key) {
                    return None;
                }
                h.focus = Some(key);
                return answer(h, listener, None, None, false, true);
            }
        }
        let index = match pick {
            Pick::Index(i) => Some(i),
            Pick::All | Pick::Now | Pick::Last => Some(last),
            Pick::Next => selected.checked_add(1),
            Pick::Previous => selected.checked_sub(1),
            Pick::Source => Some(selected),
            Pick::Before | Pick::After | Pick::Giver | Pick::Recipient => {
                let who = name.as_deref()?;
                let mut positions = legs.iter().enumerate().filter_map(|(i, leg)| {
                    leg.iter()
                        .any(|entry| {
                            let (from, to) = transfer(entry);
                            if pick == Pick::Giver {
                                from == who
                            } else {
                                to == who
                            }
                        })
                        .then_some(i)
                });
                let found = positions.next();
                if pick == Pick::After
                    && found.is_none()
                    && legs[0].iter().any(|a| transfer(a).0 == who)
                {
                    // The first giver need not be a recipient in this history.
                    Some(0)
                } else {
                    if positions.next().is_some() {
                        return response(
                            REPORT,
                            vec![],
                            [
                                format!(
                                "Which handoff of the {item} do you mean? There was more than one."
                            ),
                                format!(
                                "I know of several handoffs of the {item}. Which one do you mean?"
                            ),
                            ],
                        );
                    }
                    // The giver in this very exchange is the person before the
                    // named recipient. Never infer a transfer across a gap.
                    if pick != Pick::After {
                        found
                    } else {
                        found.and_then(|i| i.checked_add(1))
                    }
                }
            }
        };
        let Some(i) = index.filter(|i| *i <= last) else {
            return response(
                REPORT,
                vec![],
                [
                    format!("I don’t know of a handoff of the {item} that fits that."),
                    format!("I can’t place that handoff of the {item}. What did you hear?"),
                ],
            );
        };
        self.selected = Some((item.clone(), i));
        h.topics.insert(handoff.clone(), legs[i].clone());
        h.focus = Some(handoff);
        if pick == Pick::All {
            return walk(legs, &item, listener);
        }
        let Some(entry) = best(&legs[i]) else {
            // Let the player revisit an earlier disagreement on its own merits.
            return answer(h, listener, None, None, false, true);
        };
        let line = wording(entry, listener, &format!("the {item}"));
        let ids = entry.source.into_iter().collect::<Vec<_>>();
        if pick == Pick::Now {
            return response(
                REPORT,
                ids,
                [
                    format!(
                        "{line} That’s the latest account I have. I can’t confirm who has it now."
                    ),
                    format!("{line} I can’t tell whether it’s changed hands since."),
                ],
            );
        }
        if matches!(pick, Pick::After | Pick::Next) && i > 0 {
            if let Some(prior) = best(&legs[i - 1]).filter(|prior| gap(prior, entry)) {
                let from = target(transfer(prior).1, listener);
                let to = target(transfer(entry).0, listener);
                return response(
                    REPORT,
                    sources([prior.source, entry.source]),
                    [
                        format!("I don’t know how it got from {from} to {to}. {line}"),
                        format!("{line} I’m missing the part between {from} and {to}."),
                    ],
                );
            }
        }
        let source = pick == Pick::Source
            || q.starts_with("did you")
            || q.starts_with("how do you")
            || q.starts_with("were you")
            || q.starts_with("who told")
            || q.starts_with("who witnessed");
        let lines = if source && !entry.direct {
            [
                format!("I only know that handoff through you. {line}"),
                format!("{line} I can’t confirm it firsthand."),
            ]
        } else if source {
            [
                format!("{line} I was there."),
                format!("I was there. {line}"),
            ]
        } else if pick == Pick::Last {
            [
                format!("{line} That’s the last handoff I know of."),
                format!("Here’s the latest I know. {line}"),
            ]
        } else if pick == Pick::Index(0) {
            [
                format!("{line} That’s the first handoff I know of."),
                format!("Here’s where I can start. {line}"),
            ]
        } else {
            [
                line.clone(),
                format!("{line} That’s the part I know about."),
            ]
        };
        response(REPORT, ids, lines)
    }
}

fn walk(legs: &[Leg], item: &str, listener: &str) -> Option<AccountComparison> {
    // Keep the reply and evidence links bounded. Older events remain
    // individually addressable instead of being merged into later ones.
    let mut start = legs.len().saturating_sub(3);
    while start < legs.len() {
        let mut lines = Vec::new();
        let mut links = Vec::new();
        let mut previous = None;
        for (index, leg) in legs.iter().enumerate().skip(start) {
            if let Some(entry) = best(leg) {
                if previous.is_some_and(|p| gap(p, entry)) {
                    lines.push("There’s a gap here.".to_string());
                }
                let line = if let Some(prior) = previous {
                    following(prior, entry, listener)
                } else {
                    wording(entry, listener, &format!("the {item}"))
                };
                lines.push(line);
                links.push(entry.source);
                previous = Some(entry);
            } else {
                lines.push(format!(
                    "The accounts differ on handoff {} of the {item}.",
                    index + 1
                ));
                let latest = leg.last()?;
                let other = leg
                    .iter()
                    .rev()
                    .find(|a| a.report.fact != latest.report.fact)?;
                links.extend([other.source, latest.source]);
                previous = None;
            }
        }
        let body = lines.join(" ");
        let pre = if start > 0 {
            "Here are the latest handoffs I know."
        } else {
            "Here’s what I know."
        };
        let alt = if start > 0 {
            "These are the latest steps I know."
        } else {
            "Here’s how I know it."
        };
        if let Some(reply) = response(
            REPORT,
            sources(links),
            [format!("{pre} {body}"), format!("{alt} {body}")],
        ) {
            return Some(reply);
        }
        start += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    const CAST: &[&str] = &["Mira Day", "Jo Vale", "Kai Hall", "Tess Reed"];
    fn claim(teller: usize, from: usize, to: usize) -> ObjectClaim {
        ObjectClaim {
            teller: CAST[teller].into(),
            object: "map".into(),
            fact: Transfer {
                from: CAST[from].into(),
                to: CAST[to].into(),
            },
        }
    }

    fn ask(t: &mut Trail, h: &mut Accounts, q: &str) -> AccountComparison {
        t.ask(h, q, true, CAST[3], CAST)
            .unwrap_or_else(|| panic!("missing answer for {q}"))
    }

    #[test]
    fn earlier_steps_remain_addressable_after_returns_and_repeated_parties() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        for (i, (from, to)) in [(0, 1), (1, 2), (2, 0), (0, 1), (1, 3)]
            .into_iter()
            .enumerate()
        {
            t.add(
                &mut h,
                claim(from, from, to),
                Some(1 + i as u64),
                false,
                i == 3, // Explicitly timed repetition after the return.
            );
        }
        assert_eq!(
            ask(&mut t, &mut h, "How did the map change hands?").sources,
            [3, 4, 5]
        );
        assert_eq!(ask(&mut t, &mut h, "Who got it first?").sources, [1]);
        assert_eq!(ask(&mut t, &mut h, "And then?").sources, [2]);
        assert_eq!(ask(&mut t, &mut h, "Who did Kai pass it to?").sources, [3]);
        assert_eq!(
            ask(&mut t, &mut h, "Who handed the map to Kai?").sources,
            [2]
        );
        let ambiguous = ask(&mut t, &mut h, "Who gave it to Jo?");
        assert!(ambiguous.sources.is_empty());
        assert!(ambiguous.lines.iter().all(|l| l.contains("Which")));
        let current = ask(&mut t, &mut h, "Who has it now?");
        assert_eq!(current.sources, [5]);
        assert!(current.lines.iter().all(|l| l.contains("can’t")));
    }

    #[test]
    fn alternative_recipients_are_one_disputed_step_and_a_later_report_does_not_settle_it() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        t.add(&mut h, claim(0, 0, 1), Some(1), false, false);
        t.add(&mut h, claim(1, 0, 2), Some(4), false, false);
        assert!(ask(&mut t, &mut h, "Who got it second?").sources.is_empty());
        t.add(&mut h, claim(2, 2, 3), Some(7), false, false);
        let first = ask(&mut t, &mut h, "Who did Mira give it to?");
        assert_eq!(first.title, CONTRAST);
        assert_eq!(first.sources, [1, 4]);
        assert_eq!(ask(&mut t, &mut h, "Who got it next?").sources, [7]);
        let mut other = claim(2, 2, 3);
        other.object = "key".into();
        t.add(&mut h, other, Some(10), false, false);
        assert_eq!(ask(&mut t, &mut h, "Who got the map last?").sources, [7]);
    }

    #[test]
    fn retelling_an_earlier_handoff_keeps_the_next_one_intact() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        t.add(&mut h, claim(0, 0, 1), Some(1), false, false);
        assert_eq!(ask(&mut t, &mut h, "Who got it after Mira?").sources, [1]);
        t.add(&mut h, claim(1, 1, 0), Some(4), false, false);
        assert!(!t.add(&mut h, claim(2, 0, 1), Some(7), false, false));
        assert!(h.agreement().is_some());
        assert_eq!(ask(&mut t, &mut h, "Who got it last?").sources, [4]);
        assert!(ask(&mut t, &mut h, "Who got it third?").sources.is_empty());
        assert!(t.add(&mut h, claim(0, 0, 1), Some(10), false, true));
        assert_eq!(ask(&mut t, &mut h, "Who got it third?").sources, [10]);
    }

    #[test]
    fn a_late_report_can_fill_a_unique_gap_without_changing_the_latest_recipient() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        t.add(&mut h, claim(3, 0, 1), Some(2), true, true);
        t.add(&mut h, claim(3, 2, 0), Some(8), true, true);
        assert!(t.add(&mut h, claim(1, 1, 2), Some(10), false, false));
        let recap = ask(&mut t, &mut h, "How did the map change hands?");
        assert_eq!(recap.sources, [2, 10, 8]);
        assert!(recap
            .lines
            .iter()
            .all(|s| !s.contains("gap") && s.contains("You told me")));
        let middle = ask(&mut t, &mut h, "Did you see the second handoff?");
        assert_eq!(middle.sources, [10]);
        assert!(middle.lines.iter().all(|s| !s.contains("I was there")));
        assert_eq!(ask(&mut t, &mut h, "Who got the map last?").sources, [8]);
        assert!(t
            .ask(
                &mut h,
                "Cancel the handoff of the map.",
                true,
                CAST[3],
                CAST
            )
            .is_none());
    }

    #[test]
    fn a_secondhand_gap_has_no_invented_bridge_and_a_retelling_is_not_a_witness() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        assert!(ask(&mut t, &mut h, "Who got the map first?")
            .sources
            .is_empty());
        t.add(&mut h, claim(3, 0, 1), Some(2), true, true);
        t.add(&mut h, claim(1, 2, 3), Some(4), false, true);
        t.add(&mut h, claim(1, 3, 0), Some(4), false, true);
        let recap = ask(&mut t, &mut h, "Who gave it to whom?");
        assert_eq!(recap.sources, [2, 4]);
        assert!(recap
            .lines
            .iter()
            .all(|l| l.contains("I saw") && l.contains("gap")));
        let gap = ask(&mut t, &mut h, "Who got it after Jo?");
        assert_eq!(gap.sources, [2, 4]);
        assert!(gap
            .lines
            .iter()
            .all(|l| l.contains("Jo Vale") && l.contains("Kai Hall")));
        let hearsay = ask(&mut t, &mut h, "Did you see that yourself?");
        assert_eq!(hearsay.sources, [4]);
        assert!(hearsay
            .lines
            .iter()
            .all(|l| !l.contains("I saw") && l.contains("You told me")));
        let witness = ask(&mut t, &mut h, "Did you see the first handoff?");
        assert_eq!(witness.sources, [2]);
        assert!(witness.lines.iter().all(|l| l.contains("I was there")));
    }
}
