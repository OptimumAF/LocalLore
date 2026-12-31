//! An object can change hands more than once. Keep distinct transfers in
//! order, with alternative accounts attached to the particular transfer.
//! The caller projects the branch and audience *before* adding anything.
use super::*;

pub(super) type Leg = Vec<Entry>;

// Absolute indices into this audience's history, ordered as presented. A
// reply like “the second one” is relative to the choices, not the full trail.
struct Clarification {
    item: String,
    indices: Vec<usize>,
    // “Who got it after Jo?” first identifies when Jo received it, then
    // answers about the next transfer.
    after: Option<String>,
}

#[derive(Default)]
pub(super) struct Trail {
    pub(super) items: BTreeMap<String, Vec<Leg>>,
    // An ordinal follow-up refers to the last transfer discussed, even if
    // that was not the most recent one. This is rebuilt from spoken turns.
    pub(super) selected: Option<(String, usize)>,
    pending: Option<Clarification>,
    // Keep the offered position separate from the answer. For "after Jo"
    // the answer is one step beyond the position the player selected.
    recent: Option<(Clarification, usize)>,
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

pub(super) fn transfer(entry: &Entry) -> (&str, &str) {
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

fn ordinal(term: &str) -> Option<Pick> {
    match term {
        "last" | "latest" | "most recent" | "most recently" => Some(Pick::Last),
        _ => object_language::ordinal(term).map(Pick::Index),
    }
}

fn person(s: &str, listener: &str, names: &[&str]) -> Option<String> {
    match s {
        "me" | "i" => Some("you".to_string()),
        _ => account_language::person(s, listener, names).map(str::to_string),
    }
}

enum Selection<'a> {
    Other,
    Absolute(Pick),
    Position(Rank),
    Matching(Filter<'a>, Option<Rank>),
}

enum Filter<'a> {
    With(&'a str),
    BeforeReturn,
    AfterReturn,
    Parties(Option<&'a str>, Option<&'a str>),
}

#[derive(Clone, Copy)]
enum Rank {
    Index(usize),
    Last,
    Middle,
}

impl Rank {
    fn parse(term: &str) -> Option<Self> {
        match term {
            "earlier" | "earliest" | "former" => Some(Self::Index(0)),
            "later" | "latter" | "last" | "latest" | "most recent" | "most recently" => {
                Some(Self::Last)
            }
            "middle" => Some(Self::Middle),
            _ => object_language::ordinal(term).map(Self::Index),
        }
    }
    fn choose(self, options: &[usize]) -> Vec<usize> {
        let index = match self {
            Self::Index(i) => options.get(i),
            Self::Last => options.last(),
            Self::Middle if options.len() % 2 == 1 => options.get(options.len() / 2),
            Self::Middle => None,
        };
        index.copied().into_iter().collect()
    }
}

fn selection(q: &str) -> Option<Selection<'_>> {
    let q = q.trim_matches([' ', ',', '…', '.', '!', '?']);
    let q = [
        "no, ",
        "no — ",
        "no - ",
        "no ",
        "nope, ",
        "nope ",
        "sorry, ",
        "actually, ",
        "no—",
    ]
    .into_iter()
    .find_map(|prefix| q.strip_prefix(prefix))
    .unwrap_or(q)
    .trim_start();
    let q = q.strip_suffix(" please").unwrap_or(q).trim_end_matches(',');
    let q = [
        "i mean ",
        "i meant ",
        "i'm asking about ",
        "i was asking about ",
        "what about ",
        "tell me about ",
    ]
    .iter()
    .find_map(|p| q.strip_prefix(p))
    .unwrap_or(q);
    let q = q.strip_prefix("the ").unwrap_or(q);
    if matches!(q, "other" | "other one" | "other time" | "other handoff") {
        return Some(Selection::Other);
    }
    if let Some(term) = q.strip_suffix(" handoff") {
        return Some(match term {
            "earlier" | "earliest" | "later" | "middle" => Selection::Position(Rank::parse(term)?),
            _ => Selection::Absolute(ordinal(term)?),
        });
    }
    let term = [" one", " time", " of those", " of the two"]
        .iter()
        .find_map(|suffix| q.strip_suffix(suffix))
        .unwrap_or(q);
    if let Some(pick) = Rank::parse(term) {
        return Some(Selection::Position(pick));
    }
    // "Second one to Jo" counts only the offered transfers to Jo.
    // "Second handoff" above still counts the entire visible history.
    let rank = q
        .strip_prefix("most recent ")
        .map(|rest| (Rank::Last, rest))
        .or_else(|| {
            q.split_once(' ')
                .and_then(|(term, rest)| Some((Rank::parse(term)?, rest)))
        });
    let (rank, q) = rank.map_or((None, q), |(rank, rest)| (Some(rank), rest));
    let relative_clause = q.starts_with("one ") || q.starts_with("time ");
    let q = q
        .strip_prefix("one ")
        .or_else(|| q.strip_prefix("handoff "))
        .or_else(|| q.strip_prefix("time "))
        .unwrap_or(q);
    let matching = |filter| Some(Selection::Matching(filter, rank));
    if matches!(
        q,
        "before it came back" | "before it was returned" | "before it went back"
    ) {
        return matching(Filter::BeforeReturn);
    }
    if matches!(
        q,
        "after it came back" | "after it was returned" | "after it went back"
    ) {
        return matching(Filter::AfterReturn);
    }
    if let Some(who) = q.strip_prefix("with ") {
        return matching(Filter::With(fragment(who)?));
    }
    if let Some(who) = q.strip_prefix("to ") {
        return matching(Filter::Parties(None, Some(fragment(who)?)));
    }
    if let Some(from) = q.strip_prefix("from ") {
        let (from, to) = match from.split_once(" to ") {
            Some((from, to)) => (from, Some(fragment(to)?)),
            None => (from, None),
        };
        return matching(Filter::Parties(Some(fragment(from)?), to));
    }
    if let Some(clause) = q
        .strip_prefix("where ")
        .or_else(|| q.strip_prefix("when "))
        .or_else(|| relative_clause.then_some(q))
    {
        if let Some(to) = clause.strip_prefix("it went to ") {
            return matching(Filter::Parties(None, Some(fragment(to)?)));
        }
        if let Some(to) = clause
            .strip_suffix(" got it")
            .or_else(|| clause.strip_suffix(" received it"))
        {
            return matching(Filter::Parties(None, Some(fragment(to)?)));
        }
        let (from, to) = [
            " gave it to ",
            " passed it to ",
            " handed it to ",
            " gave to ",
            " passed to ",
            " handed to ",
        ]
        .iter()
        .find_map(|verb| clause.split_once(verb))?;
        return matching(Filter::Parties(Some(fragment(from)?), Some(fragment(to)?)));
    }
    None
}

// Reject extra instructions before claiming a turn as a short selection.
// A name still has to resolve uniquely against the listener's cast.
fn fragment(text: &str) -> Option<&str> {
    (!text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '\''))
        && !text
            .split_whitespace()
            .any(|s| matches!(s, "and" | "then" | "or" | "but")))
    .then_some(text)
}

// Cheap guard for the caller's branch scan. Actual resolution requires a
// live, audience-scoped clarification or an explicit handoff ordinal.
pub(super) fn followup(text: &str) -> bool {
    selection(&question(text)).is_some()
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
    let person = |s: &str| person(s, listener, names);
    let plain = |p| Some((p, None));
    if implicit {
        if let Some(Selection::Absolute(pick)) = selection(q) {
            return plain(pick);
        }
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
    if q.contains("handoff") {
        for prefix in [
            "the ",
            "i mean the ",
            "i meant the ",
            "did you see the ",
            "did you witness the ",
            "were you there for the ",
            "who made the ",
            "who received the ",
            "who got the ",
            "who was involved in the ",
            "what happened at the ",
            "what happened during the ",
            "tell me about the ",
            "what about the ",
            "who told you about the ",
            "how do you know about the ",
            "who witnessed the ",
        ] {
            if let Some(rest) = q.strip_prefix(prefix) {
                let term = rest
                    .strip_suffix(&format!(" handoff of the {item}"))
                    .or_else(|| rest.strip_suffix(&format!(" {item} handoff")))
                    .or_else(|| rest.strip_suffix(" handoff").filter(|_| implicit));
                if let Some(pick) = term.and_then(ordinal) {
                    return plain(pick);
                }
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
                if let Some(pick) = ordinal(tail) {
                    return plain(pick);
                }
                match tail {
                    "originally" | "at first" => return plain(Pick::Index(0)),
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

pub(super) fn wording(entry: &Entry, listener: &str, noun: &str) -> String {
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
    if entry.via.is_some() {
        return entry.account(listener);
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
    if prior.direct || entry.direct || entry.via.is_some() || teller == "you" || teller == listener
    {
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

pub(super) fn best(leg: &Leg) -> Option<&Entry> {
    let latest = leg.last()?;
    if leg.iter().any(|a| a.report.fact != latest.report.fact) {
        return None;
    }
    Some(leg.iter().find(|a| a.direct).unwrap_or(latest))
}

impl Clarification {
    // Never choose a teller just to label a disputed option.
    fn prompt(&self, legs: &[Leg], listener: &str) -> Option<AccountComparison> {
        let count = self.indices.len();
        let mut ids = Vec::new();
        let mut label = |i: usize| {
            let leg = &legs[self.indices[i]];
            if let Some(entry) = best(leg) {
                ids.push(entry.source);
                let (from, to) = transfer(entry);
                format!(
                    "from {} to {}",
                    target(from, listener),
                    target(to, listener)
                )
            } else {
                // Cite opposing versions, as in a full replay, even if
                // additional tellers agree with the newest speaker.
                if let Some(latest) = leg.last() {
                    ids.extend(
                        leg.iter()
                            .rev()
                            .find(|a| a.report.fact != latest.report.fact)
                            .map(|a| a.source),
                    );
                    ids.push(latest.source);
                }
                "with conflicting accounts".to_string()
            }
        };
        let item = &self.item;
        let detail = match count {
            2 => format!(
                "The earlier one {} or the later one {}?",
                label(0),
                label(1)
            ),
            3 => format!(
                "The first one {}, the second {}, or the third {}?",
                label(0),
                label(1),
                label(2)
            ),
            _ => format!(
                "I know of {count}. The first was {}, the last {}. You can name someone or tell me the order.",
                label(0),
                label(count - 1)
            ),
        };
        let links = sources(ids);
        let lines = [
            format!("Which handoff of the {item} do you mean? {detail}"),
            format!("I know of more than one handoff of the {item}. Which did you mean? {detail}"),
        ];
        // Extremely long cast names can exceed the wire budget. Preserve
        // the links and match count, without chopping up anyone's name.
        response(REPORT, links.clone(), lines).or_else(|| response(REPORT, links, [
            format!("Which of the {count} handoffs of the {item} do you mean? You can tell me the order."),
            format!("I know of {count} handoffs of the {item} like that. Which one did you mean?"),
        ]))
    }

    fn narrow(
        &self,
        pick: Selection<'_>,
        legs: &[Leg],
        listener: &str,
        names: &[&str],
    ) -> (Vec<usize>, Option<Rank>) {
        match pick {
            Selection::Position(rank) => (rank.choose(&self.indices), None),
            Selection::Matching(filter, rank) => {
                (self.matching(filter, legs, listener, names), rank)
            }
            _ => (Vec::new(), None),
        }
    }

    fn matching(
        &self,
        filter: Filter<'_>,
        legs: &[Leg],
        listener: &str,
        names: &[&str],
    ) -> Vec<usize> {
        match filter {
            Filter::With(who) => {
                let Some(name) = person(who, listener, names) else {
                    return vec![];
                };
                self.indices
                    .iter()
                    .copied()
                    .filter(|&i| {
                        legs[i].iter().any(|entry| {
                            let (a, b) = transfer(entry);
                            name == a || name == b
                        })
                    })
                    .collect()
            }
            Filter::BeforeReturn | Filter::AfterReturn => self
                .indices
                .iter()
                .copied()
                .filter(|&i| {
                    // Require a visible, undisputed round trip. A gap in what
                    // this listener knows cannot establish a return.
                    let after = matches!(filter, Filter::AfterReturn);
                    let Some(start) = i.checked_sub(if after { 2 } else { 0 }) else {
                        return false;
                    };
                    best(&legs[start])
                        .zip(legs.get(start + 1).and_then(best))
                        .is_some_and(|(out, back)| {
                            let (a, b) = transfer(out);
                            a != b
                                && transfer(back) == (b, a)
                                && (!after
                                    || best(&legs[i]).is_some_and(|next| transfer(next).0 == a))
                        })
                })
                .collect(),
            Filter::Parties(from, to) => {
                let giver = from.and_then(|s| {
                    if matches!(s, "she" | "he" | "they") {
                        let mut givers = self
                            .indices
                            .iter()
                            .flat_map(|&i| &legs[i])
                            .map(|e| transfer(e).0);
                        let first = givers.next()?;
                        givers.all(|g| g == first).then(|| first.to_owned())
                    } else {
                        person(s, listener, names)
                    }
                });
                let recipient = to.and_then(|s| person(s, listener, names));
                if from.is_some() != giver.is_some() || to.is_some() != recipient.is_some() {
                    return vec![];
                }
                self.indices
                    .iter()
                    .copied()
                    .filter(|&i| {
                        legs[i].iter().any(|entry| {
                            let (a, b) = transfer(entry);
                            giver.as_deref().is_none_or(|name| name == a)
                                && recipient.as_deref().is_none_or(|name| name == b)
                        })
                    })
                    .collect()
            }
        }
    }
}

impl Trail {
    // Carry an edit through one more question only if the description
    // really matched several options. "The one with an unknown name"
    // must not attach an edit to whichever choice comes next.
    pub(super) fn prepare_edit(
        &mut self,
        label: &str,
        listener: &str,
        names: &[&str],
    ) -> Option<Vec<usize>> {
        // "After Eli" would normally advance one step for the answer.
        // An edit names the offered exchange itself, even if it was last.
        let pending = self
            .pending
            .as_mut()
            .or_else(|| self.recent.as_mut().map(|(options, _)| options))?;
        pending.after = None;
        let (matches, rank) = pending.narrow(
            selection(label)?,
            self.items.get(&pending.item)?,
            listener,
            names,
        );
        (rank.is_none() && matches.len() > 1).then_some(matches)
    }

    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn clear_pending(&mut self) {
        self.pending = None;
        self.recent = None;
    }

    pub(super) fn clarify(
        &mut self,
        item: &str,
        mut indices: Vec<usize>,
        listener: &str,
    ) -> Option<AccountComparison> {
        let legs = self.items.get(item)?;
        indices.sort_unstable();
        indices.dedup();
        if indices.len() < 2 || *indices.last()? >= legs.len() {
            return None;
        }
        let choices = Clarification {
            item: item.into(),
            indices,
            after: None,
        };
        let reply = choices.prompt(legs, listener)?;
        self.recent = None;
        self.selected = None;
        self.pending = Some(choices);
        Some(reply)
    }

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
        self.clear_pending();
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

    // A listener replaying a group question in private can know extra
    // exchanges. Ask against the group's list, then convert the resulting
    // selection and alternatives back to the listener's indices.
    pub(super) fn scoped<T>(
        &mut self,
        visible: impl Fn(&Entry) -> Option<Entry>,
        action: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let mut positions = BTreeMap::new();
        let mut items = BTreeMap::new();
        for (item, legs) in &self.items {
            let mut map = Vec::new();
            let mut filtered = Vec::new();
            for (i, leg) in legs.iter().enumerate() {
                let versions: Leg = leg.iter().filter_map(&visible).collect();
                if !versions.is_empty() {
                    map.push(i);
                    filtered.push(versions);
                }
            }
            if !map.is_empty() {
                positions.insert(item.clone(), map);
                items.insert(item.clone(), filtered);
            }
        }
        let original = std::mem::replace(&mut self.items, items);
        self.remap(|k, i| positions.get(k)?.binary_search(&i).ok());
        let result = action(self);
        self.items = original;
        self.remap(|k, i| positions.get(k)?.get(i).copied());
        result
    }

    fn remap(&mut self, index: impl Fn(&str, usize) -> Option<usize>) {
        let choices = |mut options: Clarification| {
            options.indices = options
                .indices
                .iter()
                .map(|&i| index(&options.item, i))
                .collect::<Option<_>>()?;
            Some(options)
        };
        self.selected = self
            .selected
            .take()
            .and_then(|(k, i)| Some((k.clone(), index(&k, i)?)));
        self.pending = self.pending.take().and_then(&choices);
        self.recent = self.recent.take().and_then(|(opts, i)| {
            let mapped = index(&opts.item, i)?;
            Some((choices(opts)?, mapped))
        });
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
        let mut chosen = None;
        let recent = self.recent.take();
        let mut selector = selection(&q);
        // A player can immediately refine or replace an answer without
        // asking the character to repeat the whole list.
        if let Some((options, previous)) = recent.filter(|_| {
            adjacent
                && self.pending.is_none()
                && matches!(
                    selector,
                    Some(Selection::Other | Selection::Position(_) | Selection::Matching(..))
                )
        }) {
            if matches!(selector, Some(Selection::Other)) && options.indices.len() == 2 {
                let other = options.indices.iter().position(|&i| i != previous)?;
                selector = Some(Selection::Position(Rank::Index(other)));
            }
            self.selected = None;
            self.pending = Some(options);
        }
        if let Some(mut options) = self.pending.take().filter(|_| adjacent) {
            let legs = self.items.get(&options.item)?;
            match selector {
                // An explicit handoff number always counts from the start
                // of the object's history, even while comparing two passes.
                Some(Selection::Absolute(pick)) => {
                    chosen = Some((options.item.clone(), pick, None));
                    let index = match pick {
                        Pick::Index(i) => Some(i),
                        Pick::Last => legs.len().checked_sub(1),
                        _ => None,
                    };
                    if let Some(i) = index.filter(|i| options.indices.contains(i)) {
                        self.recent = Some((options, i));
                    }
                }
                Some(selector) => {
                    let (matches, rank) = options.narrow(selector, legs, listener, names);
                    let narrowed = if let Some(rank) = rank {
                        let chosen = rank.choose(&matches);
                        // On a ranked reply, "the other one" refers to the
                        // matching pair. Never accept an out-of-range rank.
                        if matches.len() > 1 {
                            options.indices = matches;
                        }
                        chosen
                    } else {
                        matches
                    };
                    if let [i] = narrowed.as_slice() {
                        let pick = if options.after.as_deref().is_some_and(|who| {
                            best(&legs[*i]).is_some_and(|entry| transfer(entry).1 == who)
                        }) {
                            self.selected = Some((options.item.clone(), *i));
                            Pick::Next
                        } else {
                            Pick::Index(*i)
                        };
                        chosen = Some((options.item.clone(), pick, None));
                        self.recent = Some((options, *i));
                    } else {
                        if !narrowed.is_empty() {
                            options.indices = narrowed;
                        }
                        let reply = options.prompt(legs, listener)?;
                        self.pending = Some(options);
                        return Some(reply);
                    }
                }
                None if source_question(&q)
                    || matches!(
                        query(&q, &options.item, true, listener, names),
                        Some((Pick::Source | Pick::Next | Pick::Previous, _))
                    ) =>
                {
                    let reply = options.prompt(legs, listener)?;
                    self.pending = Some(options);
                    return Some(reply);
                }
                None => {}
            }
        }
        let mut hits = self.items.keys().filter_map(|item| {
            let implicit = adjacent && h.focus.as_ref().is_some_and(|k| k.1 == *item);
            let (pick, name) = query(&q, item, implicit, listener, names)?;
            Some((item.clone(), pick, name))
        });
        let matched = if chosen.is_some() {
            chosen
        } else {
            let first = hits.next();
            if hits.next().is_some() {
                return None;
            }
            first
        };
        let Some((item, pick, name)) = matched else {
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
                    && q.rsplit_once(' ')
                        .is_some_and(|(_, term)| ordinal(term).is_some()))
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
                let positions: Vec<_> = legs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, leg)| {
                        // A giver may have held the item before the first
                        // known exchange or after a missing link. Count that
                        // occasion too, without counting an onward pass twice.
                        let unrecorded_arrival = pick == Pick::After
                            && !i
                                .checked_sub(1)
                                .is_some_and(|p| legs[p].iter().any(|a| transfer(a).1 == who));
                        leg.iter()
                            .any(|entry| {
                                let (from, to) = transfer(entry);
                                if pick == Pick::Giver {
                                    from == who
                                } else {
                                    to == who || (unrecorded_arrival && from == who)
                                }
                            })
                            .then_some(i)
                    })
                    .collect();
                if positions.len() > 1 {
                    let reply = self.clarify(&item, positions, listener)?;
                    if pick == Pick::After {
                        self.pending.as_mut()?.after = name;
                    }
                    return Some(reply);
                }
                let found = positions.first().copied();
                // Don't treat a disputed receipt as a settled starting point.
                found.map(|i| {
                    if pick == Pick::After && best(&legs[i]).is_some_and(|a| transfer(a).1 == who) {
                        i + 1
                    } else {
                        i
                    }
                })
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
            // A recap doesn't single out the last step for an amendment.
            self.selected = None;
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
        let lines = if source && entry.via.is_some() {
            [
                format!("{line} I can’t confirm it firsthand."),
                format!("I’m going on what I heard. {line}"),
            ]
        } else if source && !entry.direct {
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
    fn choices_count_the_matching_handoffs_and_an_explicit_ordinal_counts_all() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        for (i, (from, to)) in [(0, 1), (1, 0), (0, 2)].into_iter().enumerate() {
            t.add(
                &mut h,
                claim(from, from, to),
                Some(1 + i as u64 * 3),
                false,
                false,
            );
        }
        for (selection, source) in [
            ("The first one.", 1),
            ("I meant the earlier time.", 1),
            ("The later handoff.", 7),
            ("The second one.", 7),
            ("I mean the last one.", 7),
            ("I mean the one to Jo.", 1),
            ("The one from Mira Day to Kai.", 7),
            ("The one where Mira gave it to Jo.", 1),
            ("The one she gave to Jo.", 1),
            ("The one with Jo, please.", 1),
            ("No, when she gave it to Kai!", 7),
            ("The one where Kai got it.", 7),
            ("Before it came back...", 1),
            ("Sorry, the one before it went back.", 1),
            ("The one after it came back.", 7),
            ("The second handoff.", 4),
        ] {
            assert!(followup(selection));
            let prompt = ask(&mut t, &mut h, "Who did Mira give the map to?");
            assert_eq!(prompt.title, REPORT);
            assert_eq!(prompt.sources, [1, 7]);
            assert!(prompt
                .lines
                .iter()
                .all(|line| line.contains("from Mira Day to Jo Vale")
                    && line.contains("from Mira Day to Kai Hall")
                    && !line.contains("I saw")));
            assert_eq!(
                ask(&mut t, &mut h, selection).sources,
                [source],
                "{selection}"
            );
            assert!(!t.pending());
            assert_eq!(
                ask(&mut t, &mut h, "Did you see it yourself?").sources,
                [source]
            );
        }
        assert_eq!(
            ask(&mut t, &mut h, "Who got it after Mira?").sources,
            [1, 4]
        );
        assert_eq!(ask(&mut t, &mut h, "The later one.").sources, [7]);
        assert_eq!(ask(&mut t, &mut h, "No, the other one!").sources, [1]);
    }

    #[test]
    fn changing_a_choice_requires_two_recent_options_and_no_intervening_turn() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        for (i, (from, to)) in [(0, 1), (1, 0), (0, 2)].into_iter().enumerate() {
            t.add(
                &mut h,
                claim(from, from, to),
                Some(i as u64 + 1),
                false,
                true,
            );
        }
        let prompt = "Who did Mira give the map to?";
        ask(&mut t, &mut h, prompt);
        assert_eq!(ask(&mut t, &mut h, "The other one").sources, [1, 3]);
        assert!(t.pending() && t.selected.is_none());
        assert_eq!(ask(&mut t, &mut h, "The one with Jo").sources, [1]);
        assert_eq!(ask(&mut t, &mut h, "No—the other one.").sources, [3]);
        assert_eq!(ask(&mut t, &mut h, "Did you see it?").sources, [3]);
        assert!(t
            .ask(&mut h, "the other one", true, CAST[3], CAST)
            .is_none());
        for adjacent in [true, false] {
            ask(&mut t, &mut h, prompt);
            ask(&mut t, &mut h, "The first one");
            if adjacent {
                t.clear_pending();
            }
            assert!(t
                .ask(&mut h, "No, the other one", adjacent, CAST[3], CAST)
                .is_none());
        }
        for instruction in [
            "the one with Jo and give it to Kai",
            "when she gave it to Jo, go home",
            "the other one then pass it to Jo",
        ] {
            assert!(!followup(instruction));
        }
    }

    #[test]
    fn narrowing_uses_only_the_offered_set_and_never_guesses_an_answer() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        for (i, (from, to)) in [(0, 1), (1, 2), (2, 1), (1, 0), (0, 1)]
            .into_iter()
            .enumerate()
        {
            t.add(
                &mut h,
                claim(from, from, to),
                Some(1 + i as u64 * 3),
                false,
                true,
            );
        }
        let prompt = ask(&mut t, &mut h, "Who handed it to Jo?");
        assert_eq!(prompt.sources, [1, 7, 13]);
        assert_eq!(
            ask(&mut t, &mut h, "When she gave it to Jo").sources,
            [1, 7, 13]
        );
        assert_eq!(ask(&mut t, &mut h, "The one with Kai").sources, [7]);
        assert_eq!(ask(&mut t, &mut h, "No, the other one").sources, [1, 7, 13]);
        assert!(t.pending() && t.selected.is_none());
        assert_eq!(ask(&mut t, &mut h, "The one with Mira").sources, [1, 13]);
        let narrower = ask(&mut t, &mut h, "The one from Mira.");
        assert_eq!(narrower.sources, [1, 13]);
        for words in ["The third one.", "The one from Kai.", "Did you see that?"] {
            assert_eq!(ask(&mut t, &mut h, words).sources, [1, 13]);
            assert!(t.pending() && t.selected.is_none());
        }
        assert_eq!(ask(&mut t, &mut h, "The last time.").sources, [13]);
        assert_eq!(ask(&mut t, &mut h, "Who got the map fifth?").sources, [13]);
        assert_eq!(
            ask(
                &mut t,
                &mut h,
                "Did you witness the 5th handoff of the map?"
            )
            .sources,
            [13]
        );
        assert_eq!(
            ask(&mut t, &mut h, "Who had the map after Jo?").sources,
            [1, 7, 13]
        );
        assert_eq!(
            ask(&mut t, &mut h, "I mean the one from Kai.").sources,
            [10]
        );
    }

    #[test]
    fn repeated_parties_are_counted_within_the_offered_options() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        for (i, (from, to)) in [(0, 1), (1, 0), (0, 2), (2, 0), (0, 1), (1, 0), (0, 3)]
            .into_iter()
            .enumerate()
        {
            t.add(
                &mut h,
                claim(from, from, to),
                Some(1 + i as u64 * 3),
                false,
                true,
            );
        }
        let question = "Who did Mira give the map to?";
        for choice in [
            "The second one to Jo.",
            "The second handoff from Mira to Jo.",
            "The last one with Jo Vale.",
            "The second time she gave it to Jo.",
            "The second time it went to Jo.",
            "No, the second one Mira handed to Jo.",
        ] {
            let prompt = ask(&mut t, &mut h, question);
            assert!(prompt.lines.iter().all(|s| s.contains("I know of 4.")));
            assert_eq!(prompt.sources, [1, 19]);
            assert!(followup(choice), "{choice}");
            assert_eq!(ask(&mut t, &mut h, choice).sources, [13], "{choice}");
            assert_eq!(ask(&mut t, &mut h, "No, the other one.").sources, [1]);
        }
        ask(&mut t, &mut h, question);
        assert_eq!(ask(&mut t, &mut h, "The middle one.").sources, [1, 19]);
        assert!(t.pending() && t.selected.is_none());
        assert_eq!(ask(&mut t, &mut h, "The second one.").sources, [7]);
        assert_eq!(
            ask(&mut t, &mut h, "No, the last one with Jo.").sources,
            [13]
        );
        assert_eq!(ask(&mut t, &mut h, "The second handoff.").sources, [4]);
        ask(&mut t, &mut h, question);
        assert_eq!(ask(&mut t, &mut h, "The third one to Jo.").sources, [1, 13]);
        assert!(t.pending() && t.selected.is_none());
        assert_eq!(ask(&mut t, &mut h, "The last one.").sources, [13]);
        assert!(t
            .ask(&mut h, "the first one to Jo", false, CAST[3], CAST)
            .is_none());
        assert!(t
            .ask(&mut h, "the first one to Jo", true, CAST[3], CAST)
            .is_none());
        for command in [
            "the second one to Jo and move it",
            "the last time she gave it to Jo, leave",
            "the middle one then give it to Jo",
        ] {
            assert!(!followup(command));
        }
    }

    #[test]
    fn after_a_return_needs_an_undisputed_round_trip_and_matching_next_giver() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        for (i, (from, to)) in [(0, 1), (1, 0), (0, 2), (2, 0), (0, 1)]
            .into_iter()
            .enumerate()
        {
            t.add(
                &mut h,
                claim(from, from, to),
                Some(1 + i as u64 * 3),
                false,
                true,
            );
        }
        let question = "Who did Mira give it to?";
        ask(&mut t, &mut h, question);
        assert_eq!(ask(&mut t, &mut h, "The middle one.").sources, [7]);
        ask(&mut t, &mut h, question);
        assert_eq!(
            ask(&mut t, &mut h, "The one after it came back.").sources,
            [7, 13]
        );
        assert!(t.pending());
        assert_eq!(ask(&mut t, &mut h, "The earlier one.").sources, [7]);
        // An alternative report disputes the first return.
        let disputed = Entry {
            report: claim(3, 1, 2),
            source: Some(16),
            direct: false,
            via: None,
        };
        t.items.get_mut("map").unwrap()[1].push(disputed);
        ask(&mut t, &mut h, question);
        assert_eq!(ask(&mut t, &mut h, "After it came back.").sources, [13]);
        t.add(&mut h, claim(1, 1, 0), Some(19), false, true);
        t.add(&mut h, claim(2, 2, 3), Some(22), false, true);
        t.clarify("map", vec![2, 6], CAST[3]).unwrap();
        assert_eq!(
            ask(&mut t, &mut h, "After it was returned.").sources,
            [7, 22]
        );
        assert!(t.pending() && t.selected.is_none());
    }

    #[test]
    fn corrections_share_the_chooser_and_stale_or_private_options_cannot_be_selected() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        t.add(&mut h, claim(0, 0, 1), Some(1), false, false);
        t.add(&mut h, claim(1, 1, 2), Some(4), false, false);
        assert!(t.clarify("map", vec![0, 2], CAST[3]).is_none());
        assert_eq!(
            t.clarify("map", vec![1, 0, 1], CAST[3]).unwrap().sources,
            [1, 4]
        );
        assert!(t
            .ask(&mut h, "The first one.", false, CAST[3], CAST)
            .is_none());
        assert!(!t.pending());
        t.clarify("map", vec![0, 1], CAST[3]).unwrap();
        t.add(&mut h, claim(2, 2, 3), Some(7), false, false);
        assert!(!t.pending());
        assert!(t
            .ask(&mut h, "The second one.", true, CAST[3], CAST)
            .is_none());
        assert!(!followup("Give the first one to Mira."));
        assert!(!followup("The second one, then move the map."));
        assert_eq!(
            t.clarify("map", vec![0, 2], CAST[3]).unwrap().sources,
            [1, 7]
        );
        assert_eq!(ask(&mut t, &mut h, "The one to you.").sources, [7]);
        assert_eq!(t.selected, Some(("map".into(), 2)));
    }

    #[test]
    fn disputed_options_do_not_choose_a_version_and_shared_sources_are_deduplicated() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        t.add(&mut h, claim(0, 0, 1), Some(1), false, false);
        t.add(&mut h, claim(2, 0, 2), Some(4), false, false);
        t.add(&mut h, claim(0, 0, 3), Some(4), false, true);
        let prompt = ask(&mut t, &mut h, "Who did Mira give it to?");
        assert_eq!(prompt.sources, [1, 4]);
        assert!(prompt
            .lines
            .iter()
            .all(|line| line.contains("conflicting accounts") && !line.contains("Jo Vale")));
        let answer = ask(&mut t, &mut h, "The one to Jo.");
        assert_eq!(answer.title, CONTRAST);
        assert_eq!(answer.sources, [1, 4]);
    }

    #[test]
    fn long_options_fit_the_wire_without_truncating_names_or_losing_the_choice() {
        let (mut t, mut h) = (Trail::default(), Accounts::default());
        for i in 0..5 {
            let mut report = claim(0, 0, 1);
            report.fact = Transfer {
                from: "M".repeat(85),
                to: "J".repeat(85),
            };
            t.add(&mut h, report, Some(i + 1), false, true);
        }
        let prompt = t.clarify("map", vec![0, 1, 2, 3, 4], CAST[3]).unwrap();
        assert_eq!(prompt.sources, [1, 5]);
        assert!(prompt
            .lines
            .iter()
            .all(|line| line.len() <= 320 && line.contains("5 handoffs") && !line.contains("MMM")));
        assert_eq!(ask(&mut t, &mut h, "The fourth one.").sources, [4]);
        assert_eq!(
            ask(&mut t, &mut h, "The fifth handoff of the map.").sources,
            [5]
        );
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
        assert_eq!(ambiguous.sources, [1, 4]);
        assert!(t.pending() && t.selected.is_none());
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
