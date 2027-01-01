//! A correction amends the player's report of one exchange. Reconstruct
//! it from the same visible receipts as the original conversation. Never
//! rewrite an action, its witnesses, the conversation, or custody.
use super::*;
use handoffs::{transfer, Trail};
use object_language::CorrectionTarget;

#[path = "creator_correction_audience.rs"]
mod audience;
#[path = "creator_correction_order.rs"]
mod order;
#[path = "creator_correction_relay.rs"]
mod relay;
#[path = "creator_correction_relay_language.rs"]
mod relay_language;
#[path = "creator_correction_timeline.rs"]
mod timeline;
#[path = "creator_timeline_rivals.rs"]
mod timeline_rivals;
pub(super) use relay_language::topic_return;

impl Engine {
    /// A named listener or teller in a question about an earlier correction
    /// is a subject of conversation, not a request to change the audience.
    pub fn asks_about_correction_audience(draft: &str) -> bool {
        questions::parse(draft).is_some()
    }
}
#[path = "creator_correction_questions.rs"]
mod questions;

// A reinstatement and an ordinary correction can have identical words
// without being the same news. Only the former undoes a withdrawal.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Amendment {
    Correction,
    Withdrawal,
    Reinstatement,
}

impl Amendment {
    const ALL: [Self; 3] = [Self::Correction, Self::Withdrawal, Self::Reinstatement];

    fn noun(self) -> &'static str {
        match self {
            Self::Correction => "correction",
            Self::Withdrawal => "withdrawal",
            Self::Reinstatement => "reinstatement",
        }
    }

    fn status(self) -> Option<&'static str> {
        match self {
            Self::Correction => None,
            Self::Withdrawal => Some("withdrawn"),
            Self::Reinstatement => Some("reinstated"),
        }
    }
}

struct Revision {
    prior: Entry,
    amended: Entry,
    request: Option<u64>,
    kind: Amendment,
    chose_teller: bool,
    // The names disclosed by this version's messenger, in order, ending
    // with that messenger. Never import their private event IDs.
    route: Vec<String>,
    // A recipient learns the correction later, never retroactively.
    deliveries: Vec<(u64, String)>,
}

#[derive(Default)]
pub(super) struct Changes {
    // Each observer reconstructs a distinct account from the same receipts.
    observer: String,
    shared_view: bool,
    // Only exact validation of a persisted receipt may use the earlier projection.
    legacy_projection: bool,
    // Only validation of already-spoken lines may request the old phrasing.
    previous_denial: bool,
    previous_listener: bool,
    history: Vec<Revision>,
    timelines: Vec<timeline::Delivery>,
    timeline_choices: Vec<timeline_rivals::Choice>,
    // Local delivery IDs, not the sender's private sequence of events.
    orders: BTreeMap<[u64; 2], (u64, Amendment)>,
    // A recipient can have a private amendment and a different shared
    // retelling of the same original. Keep both in their private view.
    competing: BTreeMap<u64, Vec<u64>>,
    // A player's report of a belief is not the character's own testimony.
    beliefs: Vec<relay::BeliefReport>,
    // Keep the numbering the player used in the original group, even
    // when the listener knows more handoffs in private.
    audiences: BTreeMap<u64, BTreeSet<String>>,
    cast: BTreeMap<String, String>,
    // The particular revision just asked about, including superseded edits.
    hearing: Option<usize>,
    // Keep an unfinished amendment only for a direct answer to our question.
    pending: Option<(String, u64, Vec<usize>)>,
    pointed: bool,
}

fn recall(q: &str) -> bool {
    matches!(
        q.trim_end_matches(['?', '.', '!']).trim(),
        "what did i correct"
            | "what did i change"
            | "what was my correction"
            | "what did i say before"
            | "what was the original version"
            | "what did i say before the correction"
            | "what did i say originally"
            | "what did i say the first time"
            | "what did i get wrong"
            | "what was the correction"
            | "what did i say before i corrected it"
            | "what was my original account"
            | "what did i change it to"
    )
}

fn named_recall(text: &str) -> Option<&str> {
    let (question, item) = text
        .trim_end_matches(['?', '.', '!'])
        .split_once(" about the ")?;
    matches!(
        question,
        "what did i correct" | "what did i change" | "what was my correction"
    )
    .then_some(item)
}

pub(super) fn withdraws_correction(text: &str) -> bool {
    relay_language::withdraws_correction(text)
}

fn revision_followup(text: &str) -> bool {
    withdraws_correction(text)
        || relay_language::denies_withdrawal(text)
        || relay_language::reinstates_correction(text)
}

pub(super) fn named_teller<'a>(q: &str, listener: &'a str, names: &[&'a str]) -> Option<&'a str> {
    let label = q.trim_end_matches(['.', '!']);
    let label = label
        .strip_suffix(" account")
        .or_else(|| label.strip_suffix(" version"))
        .unwrap_or(label);
    match label {
        "mine" | "my" => Some("you"),
        "yours" | "your" => Some(listener),
        _ => account_language::person(
            label
                .strip_suffix("'s")
                .or_else(|| label.strip_suffix("’s"))
                .unwrap_or(label),
            listener,
            names,
        ),
    }
}

// A bare “who told you that?” can refer to a just-delivered message
// even when the player switches from its sender to its recipient. It
// shouldn't resurrect the last handoff after a change of subject.
pub(super) fn needs_recent_message(text: &str) -> bool {
    use relay_language::Query;
    if order::question(text) {
        return true;
    }
    !text.contains("correct")
        && !text.contains("changed")
        && matches!(
            relay_language::parse(text),
            Some(
                Query::Source
                    | Query::Chain
                    | Query::Confidence
                    | Query::Origin
                    | Query::Versions
                    | Query::Via(_)
                    | Query::Withdrawn
                    | Query::WithdrawalAudience
                    | Query::HeardWithdrawal(_)
                    | Query::Reinstated
                    | Query::ReinstatementAudience
                    | Query::HeardReinstatement(_)
            )
        )
}

// Only these existing questions used to receive a generic contrast.
pub(super) fn earlier_contrast(text: &str) -> bool {
    use relay_language::Query;
    match relay_language::parse(text) {
        Some(Query::Source | Query::Chain | Query::Confidence | Query::Origin) => true,
        Some(Query::Old(label)) => label == "you",
        _ => false,
    }
}

pub(super) fn relevant(text: &str) -> bool {
    recall(text)
        || questions::parse(text).is_some()
        || relay_language::parse(text).is_some()
        || named_recall(text).is_some()
        || revision_followup(text)
        || handoffs::followup(text)
        || object_language::split_amendment(text).is_some()
        || object_language::correction(text).is_some()
}

fn missing_withdrawal() -> Option<AccountComparison> {
    response(
        REPORT,
        vec![],
        [
            "Which correction do you want to bring back? Tell me what changed.".into(),
            "I need the correction you took back. Which handoff do you mean?".into(),
        ],
    )
}

fn unknown() -> Option<AccountComparison> {
    response(
        REPORT,
        vec![],
        [
            "Which handoff do you mean? Tell me who gave what to whom.".into(),
            "Help me place that. Who passed it on, and who received it?".into(),
        ],
    )
}

// For a saved turn the evidence must still identify exactly these sources.
// For example a private first pass can change the numbering in a group.
fn linked(replay: Option<(u64, &[u64])>, ids: &[u64]) -> bool {
    replay.is_none_or(|(_, links)| {
        links.len() == ids.len() && ids.iter().all(|id| links.contains(id))
    })
}

impl Changes {
    // A private aside the listener missed breaks speaker adjacency, but
    // an explicit numbered handoff still identifies a step of the recent
    // shared report. Never resume a pending choice or a bare "first one".
    pub(super) fn resumes_revision(&self, trail: &Trail, h: &Accounts, text: &str) -> bool {
        if revision_followup(text) {
            return true;
        }
        if !h.focus.as_ref().is_some_and(|k| k.0 == "handoff")
            || trail.items.len() != 1
            || trail.pending()
            || self.pending.is_some()
            || h.pair().is_some()
        {
            return false;
        }
        let Some(edit) = object_language::correction(text) else {
            return false;
        };
        matches!(edit.target, CorrectionTarget::Index(_))
            && normalized(text)
                .split_once([':', '.', ','])
                .is_some_and(|(label, _)| {
                    label
                        .split_whitespace()
                        .any(|w| matches!(w, "handoff" | "hand-off" | "transfer"))
                })
    }

    pub(super) fn corrected(&self, leg: &[Entry]) -> bool {
        leg.iter().any(|entry| self.revision(entry).is_some())
    }

    fn revision(&self, entry: &Entry) -> Option<&Revision> {
        self.history
            .iter()
            .rev()
            .find(|r| r.amended.source == entry.source && r.amended.report == entry.report)
    }

    fn shared(&self, a: &Entry, group: &BTreeSet<String>) -> bool {
        a.source
            .and_then(|id| self.audiences.get(&id))
            .is_some_and(|seen| group.is_subset(seen))
    }

    // Re-index only the live branches of this exchange after each
    // change. A replaced receipt must not keep hiding its successor.
    fn index_paths(&mut self, leg: &[Entry]) {
        if leg.len() < 2 {
            return;
        }
        for entry in leg {
            let Some(id) = entry.source else {
                continue;
            };
            if self.revision(entry).is_none() {
                continue;
            }
            let origin = self.original(entry);
            let others = leg
                .iter()
                .filter(|other| other.source != Some(id))
                .filter(|other| {
                    let old = self.original(other);
                    old.source == origin.source && old.report == origin.report
                })
                .filter_map(|other| other.source)
                .collect::<Vec<_>>();
            if !others.is_empty() {
                self.competing.insert(id, others);
            }
        }
    }

    // In a group the player can amend a shared report even if one of its
    // listeners has already heard a different revision in private.
    fn version_for<'a>(
        &'a self,
        mut entry: &'a Entry,
        audience: Option<&BTreeSet<String>>,
    ) -> Option<&'a Entry> {
        let Some(group) = audience else {
            return Some(entry);
        };
        if self.shared(entry, group) {
            return Some(entry);
        }
        // The other leg entry already supplies the shared version. Do not
        // also reconstruct the common ancestor as a second group account.
        if entry
            .source
            .and_then(|id| self.competing.get(&id))
            .is_some_and(|others| {
                others.iter().any(|id| {
                    self.audiences
                        .get(id)
                        .is_some_and(|seen| group.is_subset(seen))
                })
            })
        {
            return None;
        }
        for earlier in self.history.iter().rev() {
            if earlier.amended.source == entry.source && earlier.amended.report == entry.report {
                entry = &earlier.prior;
                if self.shared(entry, group) {
                    return Some(entry);
                }
            }
        }
        None
    }

    fn replay_scope(&self, replay: Option<(u64, &[u64])>) -> Option<&BTreeSet<String>> {
        let audience = self.audiences.get(&replay?.0)?;
        self.audiences
            .values()
            .any(|seen| !audience.is_subset(seen))
            .then_some(audience)
    }

    fn ask(
        &self,
        trail: &mut Trail,
        h: &mut Accounts,
        text: &str,
        adjacent: bool,
        listener: &str,
        names: &[&str],
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        let Some(group) = self.replay_scope(replay) else {
            let reply = trail.ask(h, text, adjacent, listener, names)?;
            if matches!(reply.title, REPORT | CONTRAST) && !self.timelines.is_empty() {
                if let Some(answer) = self.timeline_answer(h, listener, Some(&reply.sources), false)
                {
                    return Some(answer);
                }
            }
            if reply.title == CONTRAST && !self.orders.is_empty() {
                if let Some(summary) = self.ordered_summary(h, listener, Some(&reply.sources)) {
                    return Some(summary);
                }
            }
            return Some(reply);
        };
        let reply = trail.scoped(
            |entry| self.version_for(entry, Some(group)).cloned(),
            |view| view.ask(h, text, adjacent, listener, names),
        );
        if let Some((key, i)) = &trail.selected {
            if let Some(leg) = trail.items.get(key).and_then(|legs| legs.get(*i)) {
                h.topics
                    .insert(("handoff".into(), key.clone()), leg.clone());
            }
        }
        reply
    }
    pub(super) fn for_engine(
        engine: &Engine,
        listener: &str,
        submitted: Option<&str>,
        shared_view: bool,
    ) -> Self {
        let cast = engine
            .state
            .actors
            .iter()
            .filter(|(id, _)| *id != &engine.seed.player)
            .map(|(id, actor)| (id.clone(), actor.name.clone()))
            .collect();
        Self {
            cast,
            observer: listener.to_owned(),
            shared_view,
            legacy_projection: engine.legacy_account_projection,
            previous_denial: submitted.is_some_and(|s| DENIAL.contains(&s)),
            previous_listener: submitted
                .is_some_and(|s| s.contains("I don’t know what ") && s.contains(" heard.")),
            ..Self::default()
        }
    }

    // The summary knows who passed a version on. Only its linked revision
    // distinguishes a withdrawal or reinstatement from an ordinary change.
    // Keep the exact regenerated legacy line valid when opening an old save.
    pub(super) fn describe_revisions(
        &self,
        mut reply: AccountComparison,
        listener: &str,
        submitted: Option<&str>,
    ) -> AccountComparison {
        if !matches!(reply.title, REPORT | CONTRAST)
            || reply
                .lines
                .iter()
                .any(|line| Some(line.as_str()) == submitted)
        {
            return reply;
        }
        for revision in &self.history {
            let Some(status) = revision.kind.status() else {
                continue;
            };
            let entry = &revision.amended;
            let Some(via) = entry.via.as_deref() else {
                continue;
            };
            if !entry.source.is_some_and(|id| reply.sources.contains(&id)) {
                continue;
            }
            let old = entry.account(listener);
            let speaker = if via == listener { "I" } else { via };
            let detail = entry.report.statement(listener);
            let new = format!(
                "{speaker} said the correction was {status}. The account now is that {detail}."
            );
            for line in &mut reply.lines {
                if line.contains(&old) {
                    let revised = line.replacen(&old, &new, 1);
                    if revised.len() <= 320 {
                        *line = revised;
                    }
                }
            }
        }
        reply
    }

    pub(super) fn heard(&mut self, source: u64, witnesses: &BTreeSet<String>) {
        self.audiences.insert(source, witnesses.clone());
    }
    pub(super) fn reset(&mut self, trail: &mut Trail) {
        self.pending = None;
        self.pointed = false;
        self.hearing = None;
        trail.clear_pending();
    }

    fn remember(
        &self,
        trail: &mut Trail,
        h: &mut Accounts,
        listener: &str,
        any_step: bool,
        original: bool,
    ) -> Option<AccountComparison> {
        let visible = h.topics.get(h.focus.as_ref()?)?;
        let revision = self.history.iter().rev().find(|rev| {
            if any_step {
                return visible
                    .last()
                    .is_some_and(|a| a.report.object == rev.amended.report.object);
            }
            visible
                .iter()
                .any(|a| a.source == rev.amended.source && a.report == rev.amended.report)
        });
        let Some(rev) = revision else {
            return response(
                REPORT,
                vec![],
                [
                    "I haven’t heard a correction to that handoff.".into(),
                    "I don’t know of a correction to that exchange.".into(),
                ],
            );
        };
        // Anchor follow-ups to the corrected exchange, even if the player
        // was asking about the latest holder just before the recall.
        let key = h.focus.clone()?;
        if let Some((index, leg)) = trail
            .items
            .get(&key.1)?
            .iter()
            .enumerate()
            .find(|(_, leg)| {
                leg.iter()
                    .any(|a| a.source == rev.amended.source && a.report == rev.amended.report)
            })
        {
            h.topics.insert(key.clone(), leg.clone());
            trail.selected = Some((key.1, index));
        }
        let mut prior = &rev.prior;
        if original {
            for earlier in self.history.iter().rev() {
                if earlier.amended.source == prior.source && earlier.amended.report == prior.report
                {
                    prior = &earlier.prior;
                }
            }
        }
        let mut ids = vec![prior.source?];
        ids.extend(rev.request);
        ids.push(rev.amended.source?);
        let old = prior.report.statement(listener);
        let new = rev.amended.report.statement(listener);
        if rev.amended.via.is_some() {
            let line = rev.amended.account(listener);
            return response(
                REPORT,
                ids,
                [
                    format!("I’d heard that {old}. {line}"),
                    format!("{line} Before that, the version I knew was that {old}."),
                ],
            );
        }
        if rev.kind == Amendment::Reinstatement {
            let when = if original { "first" } else { "previously" };
            return response(REPORT, ids, [
                format!("You {when} said {old}. Then you reinstated the correction that {new}."),
                format!("You {when} told me that {old}. Now you stand by your correction that {new}."),
            ]);
        }
        if rev.kind == Amendment::Withdrawal && original {
            return response(REPORT,ids,[
                format!("You first said {old}. After you took back that correction, I have it that {new}."),
                format!("Your original account was that {old}. You’ve since taken back your last correction.")
            ]);
        }
        if rev.kind == Amendment::Withdrawal {
            return response(
                REPORT,
                ids,
                [
                    format!(
                        "You took back the correction that {old}. You went back to saying {new}."
                    ),
                    format!(
                        "You’d changed it to say {old}. Then you took that back and said {new}."
                    ),
                ],
            );
        }
        let teller = &rev.amended.report.teller;
        let lead = if teller == "you" {
            "In your account".into()
        } else if teller == listener {
            "As you remember my account".into()
        } else {
            format!("In your retelling of {teller}’s account")
        };
        response(
            REPORT,
            ids,
            [
                format!("{lead}, you said {old}. You corrected that to say {new}."),
                format!("You’d said {old}. Your correction was that {new}."),
            ],
        )
    }

    /// Run the same selection and amendment logic on the current input and
    /// on committed dialogue. A narrowing answer can complete a pending edit.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn discuss(
        &mut self,
        trail: &mut Trail,
        h: &mut Accounts,
        text: &str,
        adjacent: bool,
        listener: &str,
        names: &[&str],
        group: bool,
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        if order::question(text) {
            // "Which came first?" can concern anything in the scene. Only
            // intercept it when this listener is discussing an amended leg.
            if !h
                .focus
                .as_ref()
                .filter(|key| key.0 == "handoff")
                .and_then(|key| h.topics.get(key))
                .is_some_and(|leg| self.corrected(leg))
            {
                return None;
            }
            if group || trail.pending() || self.pending.is_some() {
                return unknown();
            }
        }
        if !adjacent {
            self.reset(trail);
        }
        let q = normalized(text.trim());
        let in_focus = adjacent && h.focus.as_ref().is_some_and(|k| k.0 == "handoff");
        if in_focus && relay_language::denies_withdrawal(text) {
            self.reset(trail);
            if !self.previous_denial {
                if let Some(dispute) = self.disputed_withdrawal(h, listener) {
                    return Some(dispute);
                }
            }
            return response(REPORT, vec![], DENIAL.map(str::to_owned));
        }
        if let Some(reply) = self.relay_question(h, text, listener, names, replay) {
            return Some(reply);
        }
        if let Some(query) = questions::parse(&q) {
            self.pending = None;
            trail.clear_pending();
            return self.audience_reply(query, trail, h, listener, names, replay);
        }
        let reinstate = relay_language::reinstates_correction(text);
        if reinstate {
            // A relay tells us only the account after the withdrawal.
            // Never guess what the player meant to restore from an older
            // or competing version, even if the wording looks familiar.
            if !in_focus
                || trail.pending()
                || self.pending.is_some()
                || trail
                    .selected
                    .as_ref()
                    .is_none_or(|(item, _)| Some(item) != h.focus.as_ref().map(|k| &k.1))
            {
                return missing_withdrawal();
            }
            self.pointed = true;
        }
        let selected_revision = self.hearing.take();
        if let Some(item) = named_recall(&q) {
            self.reset(trail);
            let key = ("handoff".to_string(), item.to_string());
            if !h.topics.contains_key(&key) {
                return unknown();
            }
            h.focus = Some(key);
            self.pointed = true;
            return self.remember(trail, h, listener, true, false);
        }
        if in_focus && recall(&q) {
            self.reset(trail);
            self.pointed = true;
            return self.remember(
                trail,
                h,
                listener,
                matches!(
                    q.trim_end_matches('?'),
                    "what did i correct" | "what did i change" | "what was my correction"
                ),
                matches!(
                    q.trim_end_matches('?'),
                    "what did i say originally"
                        | "what was the original version"
                        | "what did i say the first time"
                        | "what was my original account"
                ),
            );
        }
        let withdrawal = withdraws_correction(&q);
        let undo = in_focus && withdrawal;
        // A bare “I take it back” can also refer to something else.
        if withdrawal
            && (!undo || !self.pointed || h.pair().is_some())
            && relay_language::implicit_withdrawal(
                &q.split_whitespace().collect::<Vec<_>>().join(" "),
            )
        {
            return None;
        }
        let mut request = None;
        let mut teller = None;
        let named = named_teller(&q, listener, names);
        let second_person = |s: &str| {
            group
                && s.split(|c: char| !c.is_alphabetic())
                    .any(|w| matches!(w, "you" | "your" | "yours"))
        };
        let mut correction = if let (Some(who), Some((words, id, [index]))) = (
            named,
            self.pending
                .as_ref()
                .map(|(w, id, v)| (w, *id, v.as_slice())),
        ) {
            if !in_focus || second_person(&q) {
                return unknown();
            }
            teller = Some(who);
            request = Some(id);
            trail.selected = Some((h.focus.as_ref()?.1.clone(), *index));
            self.pointed = true;
            Some(object_language::Correction {
                target: CorrectionTarget::Selected,
                words: words.clone(),
            })
        } else if undo || reinstate {
            if !self.pointed || trail.pending() {
                return unknown();
            }
            Some(object_language::Correction {
                target: CorrectionTarget::Selected,
                words: String::new(),
            })
        } else if let Some((selector, words)) =
            object_language::split_amendment(text).filter(|_| in_focus)
        {
            // A choice and its correction can arrive in the same message.
            // Resolve the reference before interpreting pronouns in the edit.
            if second_person(&q) {
                return unknown();
            }
            let mut edit = object_language::correction(&words)?;
            self.pending = None;
            // Absolute numbers count the steps visible to the audience of
            // the original edit. Only "one" counts the offered choices.
            if let Some(target) = object_language::correction_target(&selector).filter(|_| {
                !trail.pending()
                    || selector.ends_with(" handoff")
                    || selector.ends_with(" transfer")
            }) {
                edit.target = target;
            } else {
                if !handoffs::followup(&selector) {
                    return unknown();
                }
                let matches = trail.prepare_edit(&selector, listener, names);
                let reply = self.ask(trail, h, &selector, true, listener, names, replay)?;
                self.pointed =
                    !reply.sources.is_empty() && !trail.pending() && trail.selected.is_some();
                if !self.pointed {
                    if !linked(replay, &reply.sources) {
                        self.reset(trail);
                        h.focus = None;
                        trail.selected = None;
                    } else if let (Some((id, _)), Some(indices)) = (replay, matches) {
                        self.pending = Some((edit.words, id, indices));
                    }
                    return Some(reply);
                }
            }
            Some(edit)
        } else if handoffs::followup(&q) {
            if second_person(&q) {
                return unknown();
            }
            None
        } else {
            object_language::correction(text)
        };
        if correction.is_none() {
            let resolving = adjacent && trail.pending() && handoffs::followup(&q);
            let reply = self.ask(trail, h, text, adjacent, listener, names, replay);
            self.pointed = reply.as_ref().is_some_and(|r| !r.sources.is_empty())
                && !trail.pending()
                && trail.selected.is_some();
            if !resolving {
                self.pending = None;
            }
            if !self.pointed || !resolving || self.pending.is_none() {
                if reply.as_ref().is_some_and(|r| !linked(replay, &r.sources)) {
                    self.reset(trail);
                    trail.selected = None;
                    h.focus = None;
                }
                return reply;
            }
            let (words, id, indices) = self.pending.take()?;
            if !trail
                .selected
                .as_ref()
                .is_some_and(|(_, index)| indices.contains(index))
            {
                return reply;
            }
            request = Some(id);
            correction = Some(object_language::Correction {
                target: CorrectionTarget::Selected,
                words,
            });
        }
        let edit = correction?;
        // After a speaker switch, a listener can still recognize an explicit
        // “I meant me, not Eli” against a single handoff they heard. Never
        // inherit another listener’s selection, an unfinished edit or a pronoun.
        if !in_focus {
            if !matches!(edit.target, CorrectionTarget::Selected)
                || !object_language::contrasts_recipient(&edit.words)
                || !h.focus.as_ref().is_some_and(|key| key.0 == "handoff")
            {
                return None;
            }
            if trail.items.len() != 1
                || trail.items.values().next()?.len() != 1
                || h.pair().is_some()
            {
                return unknown();
            }
        }
        let key = h.focus.clone()?;
        let item = &key.1;
        let legs = trail.items.get(item)?;
        if second_person(&q) || second_person(&edit.words) {
            return unknown();
        }
        let resolve = |s: &str| match s {
            "i" | "me" => Some("you"),
            _ => account_language::person(s, listener, names),
        };
        let selected = trail
            .selected
            .as_ref()
            .filter(|(name, _)| name == item)
            .map(|(_, i)| *i);
        let mut choices = Vec::new();
        let mut direct = None;
        let audience = replay.and_then(|(id, _)| self.audiences.get(&id));
        let shared = |a: &Entry| audience.is_none_or(|group| self.shared(a, group));
        let visible: Vec<_> = legs
            .iter()
            .enumerate()
            .filter_map(|(i, leg)| {
                let reports: Vec<_> = leg
                    .iter()
                    .enumerate()
                    .filter_map(|(pos, a)| self.version_for(a, audience).map(|v| (pos, v)))
                    .collect();
                (!reports.is_empty()).then_some((i, reports))
            })
            .collect();
        for (ordinal, &(i, ref leg)) in visible.iter().enumerate() {
            for &(j, entry) in leg {
                if teller.is_some_and(|who| entry.report.teller != who) {
                    continue;
                }
                let (from, to) = transfer(entry);
                let include = match &edit.target {
                    CorrectionTarget::Selected => !self.pointed || selected == Some(i),
                    CorrectionTarget::Index(n) => *n == ordinal,
                    CorrectionTarget::Last => ordinal + 1 == visible.len(),
                    CorrectionTarget::FirstFrom(s) => resolve(s) == Some(from),
                    CorrectionTarget::FirstTo(s) => resolve(s) == Some(to),
                    CorrectionTarget::Between(left, right) => {
                        resolve(left) == Some(from) && resolve(right) == Some(to)
                    }
                };
                if !include {
                    continue;
                }
                if entry.direct {
                    direct = Some(entry);
                    continue;
                }
                if reinstate {
                    if let Some(last) = self.revision(entry).filter(|rev| {
                        rev.kind == Amendment::Withdrawal
                            && rev.route.is_empty()
                            && shared(&rev.prior)
                            && selected_revision
                                .is_none_or(|i| std::ptr::eq(*rev, &self.history[i]))
                    }) {
                        choices.push((i, j, last.prior.report.clone()));
                    }
                    continue;
                }
                if undo {
                    // Retraction is itself a new report, never a destructive
                    // rewrite or a search backwards for some other edit.
                    if let Some(last) = self
                        .history
                        .iter()
                        .rev()
                        .find(|rev| shared(&rev.amended))
                        .filter(|rev| {
                            rev.kind != Amendment::Withdrawal
                                && rev.amended.via.is_none()
                                && rev.amended.source == entry.source
                                && rev.amended.report == entry.report
                        })
                    {
                        choices.push((i, j, last.prior.report.clone()));
                    }
                    continue;
                }
                if let Some(new) =
                    object_language::replacement(&edit.words, listener, names, &entry.report)
                {
                    if matches!(edit.target, CorrectionTarget::Selected)
                        && !self.pointed
                        && visible.len() > 1
                        && !matches!(&new.fact, Transfer{from: giver,..} if giver == from)
                    {
                        continue;
                    }
                    choices.push((i, j, new));
                }
            }
        }
        if reinstate && choices.len() != 1 {
            if choices.is_empty() && h.pair().is_none() {
                if let Some(rev) = h
                    .latest()
                    .and_then(|entry| self.revision(entry))
                    .filter(|r| r.kind == Amendment::Reinstatement && r.route.is_empty())
                {
                    return response(REPORT, vec![rev.amended.source?], [
                        "You’ve already reinstated that correction. I haven’t passed anything on this time.".into(),
                        "I remember you standing by that correction again. I’ve left it as it was.".into(),
                    ]);
                }
            }
            return missing_withdrawal();
        }
        if choices.is_empty() {
            if let Some(seen) = direct.filter(|_| {
                self.pointed
                    || legs.len() == 1
                    || !matches!(edit.target, CorrectionTarget::Selected)
            }) {
                let line = handoffs::wording(seen, listener, &format!("the {item}"));
                return response(
                    REPORT,
                    seen.source.into_iter().collect(),
                    [
                        format!("{line} That’s what I remember. Whose account are you correcting?"),
                        format!("I was there. {line} Did you mean another handoff?"),
                    ],
                );
            }
            return unknown();
        }
        if choices.len() > 1 {
            let mut indices = choices.iter().map(|(i, _, _)| *i).collect::<Vec<_>>();
            indices.dedup();
            if indices.len() == 1 {
                trail.clear_pending();
                self.pointed = false;
                self.pending = replay
                    .filter(|_| linked(replay, &[]))
                    .map(|(id, _)| (edit.words, id, indices));
                return response(REPORT,vec![],[
                    format!("Whose account of the {item} do you want to correct?"),
                    format!("I’ve heard several versions. Whose words about the {item} are you changing?")
                ]);
            }
            let reply = trail.clarify(item, indices.clone(), listener)?;
            self.pointed = false;
            self.pending = replay
                .filter(|_| linked(replay, &reply.sources))
                .map(|(id, _)| (edit.words, id, indices));
            if self.pending.is_none() && replay.is_some() {
                trail.clear_pending();
            }
            return Some(reply);
        }
        let (index, position, report) = choices.pop()?;
        let prior = self.version_for(&legs[index][position], audience)?.clone();
        let mut links = vec![prior.source?];
        links.extend(request);
        if !linked(replay, &links) {
            self.reset(trail);
            h.focus = None;
            trail.selected = None;
            return unknown();
        }
        let old = prior.report.statement(listener);
        let new = report.statement(listener);
        let chose_teller = teller.is_some();
        let teller = &report.teller;
        let name = if teller == "you" {
            "your account".to_owned()
        } else if teller == listener {
            "your version of what I said".to_owned()
        } else {
            format!("your version of {teller}’s account")
        };
        let lines = match &report.fact {
            _ if reinstate => [
                format!("I’ll remember that you reinstated your correction. You’re saying {new}."),
                format!("You’ve reinstated your correction. So your account is that {new}.")
            ],
            _ if undo => [
                format!("I’ll set that correction aside. Before that, you said {new}."),
                format!("All right, back to the previous version of {name}. You said {new}.")
            ],
            Transfer {from,to} if from == transfer(&prior).0 => {
                let earlier = target(transfer(&prior).1,listener);
                let now = target(to,listener);
                [
                    if !in_focus && now == "you" {
                        if earlier == "me" {
                            format!("So you’re saying {new}. I thought you meant me.")
                        } else {
                            format!("So you’re saying {new}. I had {earlier} down as the recipient.")
                        }
                    } else {
                        format!("So you meant {now} instead of {earlier}. I’ll remember that change to {name}.")
                    },
                    format!("Got it. You first said {old}. Now you say {new}.")
                ]
            }
            _ => [
                format!("I’ll remember the correction to {name}. You said {old}. Now you’re saying {new}."),
                format!("You’re correcting {name}. I had it that {old}. Now you say {new}.")
            ]
        };
        let reply = response(REPORT, links, lines)?;
        let amended = Entry {
            report,
            source: replay.map(|(id, _)| id),
            direct: false,
            via: None,
        };
        let leg = &mut trail.items.get_mut(item)?[index];
        leg.remove(position);
        leg.push(amended.clone());
        h.topics.insert(key.clone(), leg.clone());
        self.history.push(Revision {
            prior,
            amended,
            request,
            kind: if undo {
                Amendment::Withdrawal
            } else if reinstate {
                Amendment::Reinstatement
            } else {
                Amendment::Correction
            },
            chose_teller,
            route: vec![],
            deliveries: vec![],
        });
        self.index_paths(leg);
        self.reset(trail);
        self.pointed = true;
        trail.selected = Some((item.clone(), index));
        Some(reply)
    }
}

const DENIAL: [&str; 2] = [
    "Understood. I won’t take that as a withdrawal.",
    "All right. I’ll leave the account as it was.",
];

#[cfg(test)]
mod tests {
    use super::*;
    const NAMES: &[&str] = &["Cleo Moss", "Eli Fen", "Bo Wren"];
    const FIRST: &str = "Who got the drawing first?";
    const LAST: &str = "Who got the drawing last?";
    const EDIT: &str = "No, I meant Bo, not Eli.";
    const RECALL: &str = "What did I correct?";

    #[derive(Default)]
    struct Scene {
        trail: Trail,
        accounts: Accounts,
        changes: Changes,
    }
    impl Scene {
        fn give(&mut self, id: u64, from: usize, to: usize, direct: bool) {
            self.trail.add(
                &mut self.accounts,
                ObjectClaim {
                    teller: NAMES[if direct { 2 } else { from }].into(),
                    object: "drawing".into(),
                    fact: Transfer {
                        from: NAMES[from].into(),
                        to: NAMES[to].into(),
                    },
                },
                Some(id),
                direct,
                true,
            );
        }
        fn say(&mut self, text: &str, replay: Option<(u64, &[u64])>) -> AccountComparison {
            self.changes
                .discuss(
                    &mut self.trail,
                    &mut self.accounts,
                    text,
                    true,
                    NAMES[2],
                    NAMES,
                    false,
                    replay,
                )
                .unwrap_or_else(|| panic!("{text}"))
        }
        fn repeated() -> Self {
            let mut scene = Self::default();
            scene.changes.observer = NAMES[2].into();
            scene.give(1, 0, 1, false);
            scene.give(4, 1, 0, false);
            scene.give(7, 0, 1, false);
            scene
        }
        fn audience(&mut self, id: u64, shared: bool) {
            self.changes.cast = BTreeMap::from([
                ("bo".into(), NAMES[2].into()),
                ("cleo".into(), NAMES[0].into()),
            ]);
            let mut witnesses = BTreeSet::from(["bo".into(), "player".into()]);
            if shared {
                witnesses.insert("cleo".into());
            }
            self.changes.heard(id, &witnesses);
        }
    }

    const FORWARD: &str = "Pass Bo’s correction on to Eli.";
    const SEND: &str = "Can you pass that correction on to Cleo?";
    const SOURCE: &str = "Who told you about the correction?";
    const OLD: &str = "Does Cleo still believe the old story?";

    impl Scene {
        fn shared(observer: usize) -> Self {
            let mut s = Self::default();
            s.changes.observer = CAST[observer].into();
            s.give(1, 0, 1, false);
            s.audience(1, true);
            s
        }

        fn relay(&self) -> AccountComparison {
            self.changes
                .relay(
                    &self.trail,
                    &self.accounts,
                    NAMES[2],
                    NAMES,
                    SEND,
                    &BTreeSet::from(["cleo".to_owned(), "bo".to_owned()]),
                )
                .unwrap()
        }

        fn deliver(&mut self, id: u64, source: u64, detail: &str) -> Option<()> {
            self.audience(id, true);
            self.changes.receive(
                &mut self.trail,
                &mut self.accounts,
                NAMES[2],
                NAMES,
                SEND,
                id,
                source,
                detail,
            )
        }

        fn ask_cleo(&mut self, text: &str) -> AccountComparison {
            self.changes
                .discuss(
                    &mut self.trail,
                    &mut self.accounts,
                    text,
                    true,
                    NAMES[0],
                    NAMES,
                    false,
                    None,
                )
                .unwrap()
        }
    }

    #[test]
    fn pass_only_the_shared_handoff_and_keep_the_two_audiences_distinct() {
        for variant in 0..2 {
            let mut bo = Scene::shared(2);
            let mut cleo = Scene::shared(0);
            bo.audience(4, false);
            bo.say(EDIT, Some((4, &[1])));
            let stale = bo.say(OLD, None);
            assert_eq!(stale.sources, [1, 4]);
            assert!(stale.lines.iter().all(|line| line.contains("Eli Fen")));
            let old = cleo.ask_cleo("Do you still believe the original version?");
            assert_eq!(old.sources, [1]);
            assert!(old
                .lines
                .iter()
                .all(|s| !s.contains("Bo") && !s.contains("correct")));
            assert!(cleo.ask_cleo(SOURCE).sources.is_empty());
            let relay = bo.relay();
            assert_eq!(relay.sources, [1]);
            let line = &relay.lines[variant];
            assert!(line.contains("you handed the drawing to me"));
            bo.deliver(7, 1, line).unwrap();
            cleo.deliver(7, 1, line).unwrap();
            let after = bo.say(OLD, None);
            assert_eq!(after.sources, [4, 7]);
            assert_eq!(bo.say("Who heard the correction?", None).sources, [4, 7]);
            assert_eq!(cleo.ask_cleo("Who heard the correction?").sources, [7]);
            assert_eq!(
                cleo.ask_cleo("Who heard the original account?").sources,
                [1]
            );
            assert_eq!(cleo.ask_cleo(FIRST).sources, [7]);
            let source = cleo.ask_cleo(SOURCE);
            assert_eq!(source.sources, [7]);
            assert!(source.lines.iter().all(|l| l.contains("Bo Wren")));
            assert!(bo.relay().sources.is_empty());
            bo.audience(10, false);
            bo.say("I meant Eli instead of Bo.", Some((10, &[4])));
            assert_eq!(bo.say(OLD, None).sources, [7, 10]);
            assert_eq!(cleo.ask_cleo(FIRST).sources, [7]);
            let next = bo.relay();
            assert_eq!(next.sources, [1]);
            cleo.deliver(13, 1, &next.lines[variant]).unwrap();
            assert_eq!(cleo.ask_cleo(SOURCE).sources, [13]);
            assert!(cleo
                .ask_cleo(FIRST)
                .lines
                .iter()
                .all(|l| l.contains("Eli Fen")));
        }
    }

    #[test]
    fn holdout_is_a_player_report_and_does_not_revoke_an_amendment() {
        let mut s = Scene::shared(2);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        s.say("Cleo still believes the old story.", Some((7, &[1])));
        let relay = s.relay();
        s.deliver(10, 1, &relay.lines[0]).unwrap();
        let belief = s.say(OLD, None);
        assert_eq!(belief.sources, [1, 7, 10]);
        assert!(belief
            .lines
            .iter()
            .all(|l| l.contains("You said") && l.contains("Cleo") && l.contains("correction")));
        s.say("I still believe the original version.", Some((13, &[1])));
        assert_eq!(
            s.say("Do I still believe the old story?", None).sources,
            [1, 13]
        );
        assert_eq!(s.say(FIRST, None).sources, [4]);
        assert_eq!(s.say(OLD, None).sources, [1, 7, 10]);
        assert!(s
            .say("Don’t tell Cleo about the correction.", None)
            .sources
            .is_empty());
    }

    #[test]
    fn a_request_for_the_just_changed_handoff_cannot_quote_an_older_focus() {
        let mut s = Scene::shared(2);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        let request = "Tell Cleo what I just changed.";
        assert!(s.changes.check_recent(&s.accounts, request, true).is_none());
        let older = s.accounts.focus.clone();
        let mut other = s.changes.history[0].amended.report.clone();
        other.object = "key".into();
        s.trail.add(&mut s.accounts, other, Some(7), false, true);
        s.audience(7, true);
        s.audience(10, false);
        s.say("I meant Eli instead of Bo.", Some((10, &[7])));
        assert_eq!(s.changes.history.len(), 2);
        s.accounts.focus = older;
        let question = s.changes.check_recent(&s.accounts, request, true).unwrap();
        assert!(question.sources.is_empty());
        assert!(s.changes.check_recent(&s.accounts, SEND, true).is_none());
    }

    #[test]
    fn asking_about_a_relay_neither_delivers_nor_cites_the_private_edit() {
        let mut s = Scene::shared(2);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        let query = "Did you give Cleo the corrected account?";
        assert!(s.say(query, None).sources.is_empty());
        let relay = s.relay();
        s.deliver(7, 1, &relay.lines[0]).unwrap();
        let answer = s.say(query, None);
        assert_eq!(answer.sources, [7]);
        assert!(answer.lines.iter().all(|line| line.contains("Cleo Moss")));
    }

    #[test]
    fn explicit_recipient_contrast_survives_a_switch_to_an_original_listener() {
        let mut s = Scene::shared(2);
        let ask = |s: &mut Scene, text: &str| {
            s.changes.discuss(
                &mut s.trail,
                &mut s.accounts,
                text,
                false,
                NAMES[0],
                NAMES,
                false,
                None,
            )
        };
        assert!(ask(&mut s, "No, I meant me.").is_none());
        assert!(ask(&mut s, "No, I meant me, not Bo.")
            .unwrap()
            .sources
            .is_empty());
        let corrected = ask(&mut s, "No, I meant me, not Eli.").unwrap();
        assert_eq!(corrected.sources, [1]);
        assert!(corrected
            .lines
            .iter()
            .all(|line| line.contains("you") && line.contains("Eli")));
        let mut several = Scene::shared(2);
        several.give(7, 1, 2, false);
        assert!(ask(&mut several, "I meant me instead of Eli.")
            .unwrap()
            .sources
            .is_empty());
    }

    #[test]
    fn changing_a_mind_is_scoped_to_one_report_and_one_version() {
        let mut s = Scene::shared(2);
        let update = "Cleo believes the correction now.";
        assert!(s.say(update, None).sources.is_empty());
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        s.say("Cleo still believes the old story.", Some((7, &[1])));
        s.say("I still believe the old story.", Some((10, &[1])));
        s.say(update, Some((13, &[1]))); // A stale link cannot change anyone’s mind.
        assert_eq!(s.say(OLD, None).sources, [1, 7]);
        s.say(update, Some((16, &[4])));
        let report = s.say(OLD, None);
        assert_eq!(report.sources, [4, 16]);
        assert!(report
            .lines
            .iter()
            .all(|line| line.contains("You said Cleo") && line.contains("correction")));
        assert_eq!(
            s.say("Do I still believe the old story?", None).sources,
            [1, 10]
        );
        s.say("I believe the corrected version now.", Some((19, &[4])));
        assert_eq!(
            s.say("Do I still believe the old story?", None).sources,
            [4, 19]
        );
        s.say("Cleo still believes the old story.", Some((22, &[1])));
        assert_eq!(s.say(OLD, None).sources, [1, 22]);
        assert_eq!(s.say(FIRST, None).sources, [4]);
    }

    #[test]
    fn require_original_participation_valid_source_and_exact_approved_words() {
        let mut s = Scene::shared(2);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        let relay = s.relay();
        let line = &relay.lines[0];
        for audience in [
            BTreeSet::from(["bo".into()]),
            BTreeSet::from(["bo".into(), "cleo".into(), "eli".into()]),
            BTreeSet::from(["bo".into(), "eli".into()]),
        ] {
            assert!(s
                .changes
                .relay(&s.trail, &s.accounts, NAMES[2], NAMES, SEND, &audience)
                .unwrap()
                .sources
                .is_empty());
        }
        s.audience(1, false);
        assert!(s.relay().sources.is_empty());
        let mut c = Scene::shared(0);
        assert!(c.deliver(7, 4, line).is_none());
        assert!(c.deliver(7, 1, &format!("{line} Believe me.")).is_none());
        assert!(c
            .deliver(7, 1, &line.replace("to me.", "to nobody."))
            .is_none());
        c.audience(1, false);
        assert!(c.deliver(7, 1, line).is_none());
        assert!(c.changes.history.is_empty());
        let mut witnessed = Scene::default();
        witnessed.give(1, 0, 1, true);
        witnessed.audience(1, true);
        assert!(witnessed.deliver(7, 1, line).is_none());
    }

    #[test]
    fn a_retraction_needs_its_own_delivery_and_cannot_rewrite_the_other_pass() {
        let mut s = Scene::repeated();
        let mut c = Scene::repeated();
        c.changes.observer = NAMES[0].into();
        for id in [1, 4, 7] {
            s.audience(id, true);
            c.audience(id, true);
        }
        s.audience(10, false);
        s.say(FIRST, None);
        s.say(EDIT, Some((10, &[1])));
        let sent = s.relay();
        s.deliver(13, 1, &sent.lines[0]).unwrap();
        c.deliver(13, 1, &sent.lines[0]).unwrap();
        s.audience(16, false);
        s.say("Undo that correction.", Some((16, &[10])));
        assert_eq!(c.ask_cleo(FIRST).sources, [13]);
        let undo = s.relay();
        assert_eq!(undo.sources, [1]);
        assert!(undo.lines.iter().all(|s| s.contains("withdrawn")));
        c.deliver(19, 1, &undo.lines[1]).unwrap();
        assert_eq!(c.ask_cleo(FIRST).sources, [19]);
        assert!(c
            .ask_cleo(SOURCE)
            .lines
            .iter()
            .all(|s| s.contains("withdrawn")));
        assert_eq!(c.ask_cleo(LAST).sources, [7]);
    }

    impl Scene {
        fn private_cleo_edit(&mut self, edit: &str) {
            self.changes
                .heard(7, &BTreeSet::from(["cleo".into(), "player".into()]));
            let reply = self
                .changes
                .discuss(
                    &mut self.trail,
                    &mut self.accounts,
                    edit,
                    true,
                    NAMES[0],
                    NAMES,
                    false,
                    Some((7, &[1])),
                )
                .unwrap();
            assert_eq!(reply.sources, [1]);
        }
    }

    #[test]
    fn independent_corrections_coexist_until_the_player_decides() {
        let mut s = Scene::shared(2);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        let mut c = Scene::shared(0);
        c.private_cleo_edit("No, I meant me, not Eli.");
        let relay = s.relay();
        s.deliver(10, 1, &relay.lines[0]).unwrap();
        c.deliver(10, 1, &relay.lines[0]).unwrap();
        for q in [
            FIRST,
            SOURCE,
            "Who told whom?",
            "Do you still believe the original story?",
        ] {
            let competing = c.ask_cleo(q);
            assert_eq!(competing.title, CONTRAST);
            assert_eq!(competing.sources, [7, 10]);
            assert!(competing
                .lines
                .iter()
                .all(|l| l.contains("Bo Wren") && l.contains("to you")));
        }
        let held = c
            .changes
            .relay(
                &c.trail,
                &c.accounts,
                NAMES[0],
                NAMES,
                "Pass that correction on to Bo.",
                &BTreeSet::from(["cleo".into(), "bo".into()]),
            )
            .unwrap();
        assert!(held.sources.is_empty() && held.lines[0].contains("two different"));
        let stance = parse("I believe Bo.", NAMES[0], NAMES);
        let choice = c
            .accounts
            .stance(stance.as_ref(), "I believe Bo.", NAMES[0], NAMES)
            .unwrap();
        let reply = answer(
            &c.accounts,
            NAMES[0],
            stance.as_ref(),
            Some(choice),
            false,
            false,
        )
        .unwrap();
        assert_eq!(reply.sources, [7, 10]);
        assert!(reply.lines.iter().all(|s| s.contains("Bo Wren")));
        // Replaying a joint question includes only the relay, not the
        // private correction nor the stale common original.
        c.audience(13, true);
        let shared = c.say(FIRST, Some((13, &[10])));
        assert_eq!(shared.sources, [10]);
        assert_eq!(c.ask_cleo(FIRST).sources, [7, 10]);
        s.audience(16, false);
        s.say("I meant Eli instead of Bo.", Some((16, &[4])));
        let again = s.relay();
        c.deliver(19, 1, &again.lines[1]).unwrap();
        assert_eq!(c.ask_cleo(FIRST).sources, [7, 19]);
    }

    #[test]
    fn matching_private_revisions_are_not_a_delivery_to_oneself() {
        let mut s = Scene::shared(2);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        let mut c = Scene::shared(0);
        c.private_cleo_edit(EDIT);
        c.deliver(10, 1, &s.relay().lines[1]).unwrap();
        for q in [
            "Did you hear it firsthand?",
            "Who first corrected that?",
            "Who told whom?",
        ] {
            let answer = c.ask_cleo(q);
            assert_eq!(answer.sources, [7, 10]);
            assert!(answer.lines.iter().all(|l| l.contains("You told me")
                && l.contains("Bo Wren")
                && !l.contains("secondhand")
                && !l.contains("can’t say")));
        }
        for q in [SOURCE, "Who heard the correction?"] {
            let heard = c.ask_cleo(q);
            assert_eq!(heard.sources, [7, 10]);
            assert!(heard
                .lines
                .iter()
                .all(|l| l.contains("Bo Wren") && !l.contains("to Cleo Moss")));
        }
        assert_eq!(c.ask_cleo(FIRST).sources, [10]);
    }

    #[test]
    fn an_update_to_a_shared_revision_advances_both_views() {
        let mut s = Scene::shared(2);
        let mut c = Scene::shared(0);
        for view in [&mut s, &mut c] {
            view.audience(4, true);
            view.say(EDIT, Some((4, &[1])));
        }
        s.audience(7, false);
        s.say("I meant Eli instead of Bo.", Some((7, &[4])));
        let relay = s.relay();
        c.deliver(10, 1, &relay.lines[0]).unwrap();
        assert_eq!(c.ask_cleo(FIRST).sources, [10]);
        assert_eq!(c.ask_cleo(SOURCE).sources, [10]);
        assert_eq!(c.ask_cleo("Who heard my first correction?").sources, [4]);
    }

    #[test]
    fn a_recipient_can_pass_the_correction_on_without_exposing_the_first_relay() {
        let mut s = Scene::shared(2);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        let mut c = Scene::shared(0);
        c.deliver(7, 1, &s.relay().lines[1]).unwrap();
        c.changes.cast.insert("eli".into(), NAMES[1].into());
        c.changes
            .audiences
            .get_mut(&1)
            .unwrap()
            .insert("eli".into());
        let group = BTreeSet::from(["cleo".to_owned(), "eli".to_owned()]);
        let second = c
            .changes
            .relay(&c.trail, &c.accounts, NAMES[0], NAMES, FORWARD, &group)
            .unwrap();
        assert_eq!(second.sources, [1]);
        let mut witnessed = group;
        witnessed.insert("player".into());
        c.changes.heard(10, &witnessed);
        c.changes
            .receive(
                &mut c.trail,
                &mut c.accounts,
                NAMES[0],
                NAMES,
                FORWARD,
                10,
                1,
                &second.lines[0],
            )
            .unwrap();
        for q in ["Who heard that correction?", "Did Eli hear my correction?"] {
            let reply = c.ask_cleo(q);
            assert_eq!(reply.sources, [7, 10]);
            assert!(reply
                .lines
                .iter()
                .all(|line| line.contains("Bo Wren") && line.contains("Eli Fen")));
        }
        let mut eli = Scene::shared(1);
        eli.changes.cast = c.changes.cast.clone();
        eli.changes.heard(1, &witnessed);
        eli.changes.heard(10, &witnessed);
        eli.changes
            .receive(
                &mut eli.trail,
                &mut eli.accounts,
                NAMES[0],
                NAMES,
                FORWARD,
                10,
                1,
                &second.lines[0],
            )
            .unwrap();
        let report = eli
            .changes
            .discuss(
                &mut eli.trail,
                &mut eli.accounts,
                SOURCE,
                true,
                NAMES[1],
                NAMES,
                false,
                None,
            )
            .unwrap();
        assert_eq!(report.sources, [10]);
        assert!(report.lines.iter().all(|line| line.contains("Cleo Moss")));
    }

    const CAST: &[&str] = &["Cleo Moss", "Eli Fen", "Bo Wren", "Ada West"];
    const ANON: &str = "Pass that correction on to Eli.";

    impl Scene {
        fn group_story(observer: usize) -> Self {
            let mut s = Self::shared(observer);
            for (id, who) in [("eli", CAST[1]), ("ada", CAST[3])] {
                s.changes.cast.insert(id.into(), who.into());
                s.changes.audiences.get_mut(&1).unwrap().insert(id.into());
            }
            s
        }
        fn send_to(&self, from: usize, to: usize, text: &str) -> AccountComparison {
            let group = [from, to].map(actor_id).into_iter().collect();
            self.changes
                .relay(&self.trail, &self.accounts, CAST[from], CAST, text, &group)
                .unwrap()
        }
        fn message(
            &mut self,
            from: usize,
            to: usize,
            id: u64,
            draft: &str,
            detail: &str,
        ) -> Option<()> {
            self.changes.heard(
                id,
                &BTreeSet::from(["player".into(), actor_id(from), actor_id(to)]),
            );
            self.changes.receive(
                &mut self.trail,
                &mut self.accounts,
                CAST[from],
                CAST,
                draft,
                id,
                1,
                detail,
            )
        }
        fn trace(&mut self, listener: usize, question: &str) -> AccountComparison {
            self.changes
                .discuss(
                    &mut self.trail,
                    &mut self.accounts,
                    question,
                    true,
                    CAST[listener],
                    CAST,
                    false,
                    None,
                )
                .unwrap_or_else(|| panic!("{question}"))
        }
    }
    fn actor_id(i: usize) -> String {
        CAST[i].split_whitespace().next().unwrap().to_lowercase()
    }
    #[test]
    fn broad_questions_require_current_context_but_named_corrections_can_be_recalled() {
        for query in [
            "Who told you that?",
            "Did you hear it firsthand?",
            "Who told whom?",
        ] {
            assert!(needs_recent_message(&normalized(query)));
        }
        for query in [
            FORWARD,
            "Who told you about that correction?",
            "Who first corrected that?",
        ] {
            assert!(!needs_recent_message(&normalized(query)));
        }
    }

    #[test]
    fn only_named_routes_disclose_earlier_links_and_never_their_private_sources() {
        let mut bo = Scene::shared(2);
        bo.audience(4, false);
        bo.say(EDIT, Some((4, &[1])));
        let direct = bo.trace(2, "Did you hear it firsthand?");
        assert_eq!(direct.sources, [4]);
        assert!(direct.lines.iter().all(|line| line.contains("firsthand")));
        let mut cleo = Scene::group_story(0);
        cleo.message(2, 0, 7, SEND, &bo.relay().lines[0]).unwrap();
        let wrong = cleo.send_to(0, 1, "Tell Eli what Ada told you.");
        assert!(wrong.sources.is_empty());
        let named = cleo.send_to(0, 1, FORWARD);
        let plain = cleo.send_to(0, 1, ANON);
        assert_eq!(plain.sources, [1]);
        assert_eq!(named.sources, [1]);
        for variant in 0..2 {
            let mut eli = Scene::group_story(1);
            assert!(eli.message(0, 1, 10, ANON, &named.lines[variant]).is_none());
            assert!(eli
                .message(0, 1, 10, FORWARD, &plain.lines[variant])
                .is_none());
            assert!(eli
                .message(
                    0,
                    1,
                    10,
                    FORWARD,
                    &format!(
                        "{}, via Bo Wren.",
                        named.lines[variant].trim_end_matches('.')
                    )
                )
                .is_none());
            eli.message(0, 1, 10, ANON, &plain.lines[variant]).unwrap();
            let anonymous = eli.trace(1, "Who told whom?");
            assert_eq!(anonymous.sources, [10]);
            assert!(anonymous
                .lines
                .iter()
                .all(|l| l.contains("I don’t know who told them") && !l.contains("from Bo Wren")));
            let mut eli = Scene::group_story(1);
            eli.message(0, 1, 10, FORWARD, &named.lines[variant])
                .unwrap();
            let immediate = eli.trace(1, "Who told you that?");
            assert_eq!(immediate.sources, [10]);
            assert!(immediate
                .lines
                .iter()
                .all(|line| line.contains("Cleo Moss") && !line.contains("you’d corrected")));
            for question in [
                "Who told whom?",
                "Who first corrected that?",
                "Did you hear it firsthand?",
                "Did Bo hear the correction?",
                "Does Bo still believe the old story?",
            ] {
                let reply = eli.trace(1, question);
                assert_eq!(reply.sources, [10], "{question}");
                assert!(
                    reply
                        .lines
                        .iter()
                        .all(|l| l.contains("Cleo Moss") && l.contains("from Bo Wren")),
                    "{question}: {:?}",
                    reply.lines
                );
            }
            assert!(eli
                .send_to(1, 2, "Tell Bo what Cleo told you.")
                .sources
                .is_empty());
            let third = "Tell Ada what Cleo told you.";
            let sent = eli.send_to(1, 3, third);
            assert_eq!(sent.sources, [1]);
            let mut ada = Scene::group_story(3);
            ada.message(1, 3, 13, third, &sent.lines[variant]).unwrap();
            let answer = ada.trace(3, "How did that correction reach you?");
            assert_eq!(answer.sources, [13]);
            assert!(answer
                .lines
                .iter()
                .all(|l| l.contains("Eli Fen") && l.contains("Bo Wren, via Cleo Moss")));
            assert!(ada
                .send_to(3, 2, "Tell Bo what Eli told you.")
                .sources
                .is_empty());
        }
    }

    #[test]
    fn a_named_relay_and_a_private_edit_keep_their_own_sources() {
        let mut bo = Scene::group_story(2);
        bo.changes
            .heard(4, &BTreeSet::from(["bo".into(), "player".into()]));
        bo.say(EDIT, Some((4, &[1])));
        let mut cleo = Scene::group_story(0);
        cleo.message(2, 0, 7, SEND, &bo.relay().lines[0]).unwrap();
        let delivery = cleo.send_to(0, 1, FORWARD);
        for line in delivery.lines {
            let mut eli = Scene::group_story(1);
            eli.changes
                .heard(10, &BTreeSet::from(["eli".into(), "player".into()]));
            let mine = eli
                .changes
                .discuss(
                    &mut eli.trail,
                    &mut eli.accounts,
                    "No, I meant me, not Eli.",
                    false,
                    CAST[1],
                    CAST,
                    false,
                    Some((10, &[1])),
                )
                .unwrap();
            assert_eq!(mine.sources, [1]);
            eli.message(0, 1, 13, FORWARD, &line).unwrap();
            for q in [
                "Who said what?",
                "Who told whom?",
                SOURCE,
                "Compare the corrections.",
                "Did you hear it firsthand?",
            ] {
                let both = eli.trace(1, q);
                assert_eq!(both.title, CONTRAST, "{q}");
                assert_eq!(both.sources, [10, 13]);
                assert!(
                    both.lines.iter().all(|s| s.contains("You told me directly")
                        && s.contains("to you")
                        && s.contains("Cleo Moss told me it came from Bo Wren")
                        && s.contains("to Bo Wren")),
                    "{q} {:?}",
                    both.lines
                );
            }
            let direct = eli.trace(1, "What did I tell you?");
            assert_eq!(direct.sources, [10]);
            assert!(direct
                .lines
                .iter()
                .all(|s| s.contains("to you") && !s.contains("Bo Wren")));
            for q in ["Which version came from Bo?", "What did Cleo tell you?"] {
                let via = eli.trace(1, q);
                assert_eq!(via.sources, [13]);
                assert!(via
                    .lines
                    .iter()
                    .all(|s| s.contains("from Bo Wren") && !s.contains("to you")));
            }
            assert!(eli.trace(1, "What did Ada tell you?").sources.is_empty());
            let held = eli.send_to(1, 3, "Pass that correction on to Ada.");
            assert!(held.sources.is_empty());
            let named = "Tell Ada what Cleo told you.";
            let passed = eli.send_to(1, 3, named);
            assert_eq!(passed.sources, [1], "{:?}", passed.lines);
            let mut ada = Scene::group_story(3);
            for participant in [&mut eli, &mut ada] {
                participant
                    .message(1, 3, 16, named, &passed.lines[0])
                    .unwrap();
            }
            assert!(eli.send_to(1, 3, named).sources.is_empty());
            assert_eq!(eli.trace(1, "Who told whom?").sources, [10, 13]);
            let last = ada.trace(3, "Which version came from Bo?");
            assert_eq!(last.sources, [16]);
            assert!(last
                .lines
                .iter()
                .all(|s| s.contains("Bo Wren, via Cleo Moss") && !s.contains("to you")));
        }
    }

    #[test]
    fn independent_routes_from_one_named_source_do_not_settle_the_disagreement() {
        let mut bo = Scene::group_story(2);
        bo.changes
            .heard(4, &BTreeSet::from(["bo".into(), "player".into()]));
        bo.say(EDIT, Some((4, &[1])));
        let mut cleo = Scene::group_story(0);
        cleo.message(2, 0, 7, SEND, &bo.relay().lines[0]).unwrap();
        let mut eli = Scene::group_story(1);
        eli.message(0, 1, 10, FORWARD, &cleo.send_to(0, 1, FORWARD).lines[0])
            .unwrap();
        bo.changes
            .heard(13, &BTreeSet::from(["bo".into(), "player".into()]));
        bo.say("I meant Eli instead of Bo.", Some((13, &[4])));
        let mut ada = Scene::group_story(3);
        let request = "Pass that correction on to Ada.";
        ada.message(2, 3, 16, request, &bo.send_to(2, 3, request).lines[0])
            .unwrap();
        let second = ada.send_to(3, 1, FORWARD);
        eli.message(3, 1, 19, FORWARD, &second.lines[1]).unwrap();
        for q in [
            "Which version came from Bo?",
            "Who said what?",
            "How did that correction reach you?",
        ] {
            let both = eli.trace(1, q);
            assert_eq!(both.sources, [10, 19], "{q} {:?}", both.lines);
            assert_eq!(both.title, CONTRAST);
            assert!(both
                .lines
                .iter()
                .all(|s| s.contains("Cleo Moss told me it came from Bo Wren")
                    && s.contains("Ada West told me it came from Bo Wren")));
        }
        assert_eq!(eli.trace(1, "What did Cleo tell you?").sources, [10]);
        assert_eq!(eli.trace(1, "What did Ada tell you?").sources, [19]);
        assert!(eli.trace(1, "What did I tell you?").sources.is_empty());
        assert!(eli
            .send_to(1, 2, "Tell Bo what Ada told you.")
            .sources
            .is_empty());
        // A later update to the first route must not cite the other path or
        // the superseded version. Now the messengers agree.
        cleo.message(2, 0, 22, SEND, &bo.relay().lines[1]).unwrap();
        let update = cleo.send_to(0, 1, FORWARD);
        eli.message(0, 1, 25, FORWARD, &update.lines[1]).unwrap();
        assert_eq!(eli.trace(1, "What did Cleo tell you?").sources, [25]);
        assert_eq!(eli.trace(1, "What did Ada tell you?").sources, [19]);
        assert!(eli.accounts.pair().is_none());
    }

    #[test]
    fn one_messenger_can_credit_two_rivals_without_replacing_either() {
        let mut bo = Scene::group_story(2);
        bo.changes
            .heard(4, &BTreeSet::from(["bo".into(), "player".into()]));
        bo.say(EDIT, Some((4, &[1])));
        let mut ada = Scene::group_story(3);
        ada.changes
            .heard(7, &BTreeSet::from(["ada".into(), "player".into()]));
        ada.changes
            .discuss(
                &mut ada.trail,
                &mut ada.accounts,
                "No, I meant me, not Eli.",
                true,
                CAST[3],
                CAST,
                false,
                Some((7, &[1])),
            )
            .unwrap();
        let mut cleo = Scene::group_story(0);
        cleo.message(2, 0, 10, SEND, &bo.relay().lines[0]).unwrap();
        cleo.message(3, 0, 13, SEND, &ada.send_to(3, 0, SEND).lines[0])
            .unwrap();
        let mut eli = Scene::group_story(1);
        let via_ada = "Tell Eli what Ada told you.";
        for (id, query) in [(16, FORWARD), (19, via_ada)] {
            let sent = cleo.send_to(0, 1, query);
            assert_eq!(sent.sources, [1], "{:?}", sent.lines);
            for view in [&mut cleo, &mut eli] {
                view.message(0, 1, id, query, &sent.lines[0]).unwrap();
            }
        }
        assert_eq!(cleo.trace(0, "Who said what?").sources, [10, 13]);
        assert_eq!(eli.trace(1, "What did Bo tell you?").sources, [16]);
        assert_eq!(eli.trace(1, "What did Ada tell you?").sources, [19]);
        let both = eli.trace(1, "What did Cleo tell you?");
        assert_eq!(both.title, CONTRAST);
        assert_eq!(both.sources, [16, 19]);
        assert!(both
            .lines
            .iter()
            .all(|s| s.contains("from Bo Wren") && s.contains("from Ada West")));
        assert!(eli
            .send_to(1, 2, "Tell Bo what Cleo told you.")
            .sources
            .is_empty());

        bo.changes
            .heard(22, &BTreeSet::from(["bo".into(), "player".into()]));
        bo.say("I meant Eli instead of Bo.", Some((22, &[4])));
        cleo.message(2, 0, 25, SEND, &bo.relay().lines[1]).unwrap();
        let newer = cleo.send_to(0, 1, FORWARD);
        eli.message(0, 1, 28, FORWARD, &newer.lines[0]).unwrap();
        assert_eq!(eli.trace(1, "What did Bo tell you?").sources, [28]);
        assert_eq!(eli.trace(1, "What did Ada tell you?").sources, [19]);
    }

    #[test]
    fn an_undo_travels_one_link_at_a_time_and_stale_sources_are_not_reused() {
        let mut bo = Scene::shared(2);
        bo.audience(4, false);
        bo.say(EDIT, Some((4, &[1])));
        let mut cleo = Scene::group_story(0);
        let mut eli = Scene::group_story(1);
        let sent = bo.relay();
        bo.deliver(7, 1, &sent.lines[0]).unwrap();
        cleo.message(2, 0, 7, SEND, &sent.lines[0]).unwrap();
        let pass = cleo.send_to(0, 1, FORWARD);
        cleo.message(0, 1, 10, FORWARD, &pass.lines[0]).unwrap();
        eli.message(0, 1, 10, FORWARD, &pass.lines[0]).unwrap();
        assert!(cleo.send_to(0, 1, FORWARD).sources.is_empty());
        bo.audience(13, false);
        bo.say("Undo that correction.", Some((13, &[4])));
        cleo.message(2, 0, 16, SEND, &bo.relay().lines[1]).unwrap();
        assert_eq!(eli.trace(1, "Who told whom?").sources, [10]);
        let private = cleo.send_to(0, 1, ANON);
        let mut other = Scene::group_story(1);
        other.message(0, 1, 10, FORWARD, &pass.lines[0]).unwrap();
        other.message(0, 1, 19, ANON, &private.lines[1]).unwrap();
        let before = other.trace(1, "Does Bo still believe the old story?");
        assert_eq!(before.sources, [10, 19]);
        assert!(before
            .lines
            .iter()
            .all(|l| l.contains("from Bo Wren") && !l.contains("missed") && l.contains("earlier")));
        for q in ["Who told whom?", "Did Bo hear the correction?", SOURCE] {
            let current = other.trace(1, q);
            assert_eq!(current.sources, [19]);
            assert!(current
                .lines
                .iter()
                .all(|l| !l.contains("Bo Wren") && l.contains("Cleo Moss")));
        }
        let prior = other.trace(1, "Who heard my first correction?");
        assert_eq!(prior.sources, [10]);
        assert!(prior.lines.iter().all(|l| l.contains("from Bo Wren")));
        let undo = cleo.send_to(0, 1, FORWARD);
        assert_eq!(undo.sources, [1]);
        eli.message(0, 1, 19, FORWARD, &undo.lines[1]).unwrap();
        let answer = eli.trace(1, "Who told whom?");
        assert_eq!(answer.sources, [19]);
        assert!(answer
            .lines
            .iter()
            .all(|l| l.contains("withdrawn") && l.contains("from Bo Wren")));
    }

    #[test]
    fn a_named_teller_or_past_listener_is_not_a_delivery_request() {
        for text in [
            "Who heard my correction to Cleo’s account?",
            "Did I tell Fern about my correction?",
            "Did Bo hear my correction to the first handoff?",
        ] {
            assert!(Engine::asks_about_correction_audience(text), "{text}");
        }
        for text in [
            "Tell Cleo what I said.",
            "Did you hear the bell?",
            "Cleo, did you hear it?",
        ] {
            assert!(!Engine::asks_about_correction_audience(text), "{text}");
        }
    }

    #[test]
    fn who_heard_each_version_is_independent_of_the_original_and_current_audience() {
        let mut s = Scene::default();
        s.give(1, 0, 1, false);
        for (id, shared) in [(1, true), (4, true), (7, false)] {
            s.audience(id, shared);
        }
        s.say(EDIT, Some((4, &[1])));
        s.say("I meant Eli instead of Bo.", Some((7, &[4])));
        let shared = s.say("Who heard my first correction?", Some((10, &[4])));
        assert_eq!(shared.sources, [4]);
        assert!(shared.lines.iter().all(|l| l.contains("Cleo Moss")));
        assert_eq!(s.say("Did Cleo hear that correction?", None).sources, [4]);
        let private = s.say("Who heard my latest correction?", None);
        assert_eq!(private.sources, [7]);
        assert!(private.lines.iter().all(|l| !l.contains("Cleo")));
        assert!(s
            .say("Did Cleo hear that correction?", None)
            .lines
            .iter()
            .all(|l| l.contains("wasn’t")));
        assert_eq!(s.say("Who heard the original account?", None).sources, [1]);
        assert_eq!(s.say("Who heard my second correction?", None).sources, [7]);
        assert_eq!(
            s.say("Who heard my previous correction?", None).sources,
            [4]
        );
        assert!(s
            .say("Who heard my third correction?", None)
            .sources
            .is_empty());
    }

    #[test]
    fn a_private_clarification_is_only_partly_heard_by_the_group() {
        let mut s = Scene::repeated();
        for id in [1, 4, 7, 10] {
            s.audience(id, true);
        }
        s.audience(13, false);
        s.say(EDIT, Some((10, &[1, 7])));
        s.say("The earlier one.", Some((13, &[1, 10])));
        let partial = s.say("Did Cleo hear my correction?", None);
        assert_eq!(partial.sources, [10, 13]);
        assert!(partial
            .lines
            .iter()
            .all(|l| l.contains("Cleo") && l.contains("handoff")));
        let everyone = s.say("Who heard that correction?", None);
        assert!(everyone
            .lines
            .iter()
            .all(|l| l.contains("Only I") && l.contains("Cleo")));
        assert_eq!(
            s.say("Who heard the correction to the first handoff?", None)
                .sources,
            [10, 13]
        );
        assert!(s
            .say("Who heard the correction to the last handoff?", None)
            .sources
            .is_empty());
    }

    #[test]
    fn a_shared_edit_can_supersede_a_private_one_without_losing_either_audience() {
        let mut s = Scene::default();
        s.give(1, 0, 1, false);
        s.audience(1, true);
        s.audience(4, false);
        for id in [7, 10, 13] {
            s.audience(id, true);
        }
        s.say(EDIT, Some((4, &[1])));
        assert_eq!(s.say(FIRST, Some((7, &[1]))).sources, [1]);
        assert!(s.accounts.focus.is_some());
        s.say(
            "The first handoff - it went to Bo, not Eli.",
            Some((10, &[1])),
        );
        assert_eq!(
            s.say("Who heard my first correction?", Some((13, &[10])))
                .sources,
            [10]
        );
        assert_eq!(s.say("Did Cleo hear that correction?", None).sources, [10]);
        assert_eq!(s.say(FIRST, None).sources, [10]);
        assert_eq!(s.say("Who heard my first correction?", None).sources, [4]);
        assert_eq!(s.say("Who heard my second correction?", None).sources, [10]);
        assert_eq!(s.say("Who heard my original account?", None).sources, [1]);
    }

    #[test]
    fn audience_questions_cannot_move_a_pending_edit_to_a_different_object() {
        let mut s = Scene::default();
        s.give(1, 0, 1, false);
        s.audience(1, true);
        s.audience(4, false);
        s.say(EDIT, Some((4, &[1])));
        for i in 0..2 {
            s.trail.add(
                &mut s.accounts,
                ObjectClaim {
                    teller: NAMES[i].into(),
                    object: "key".into(),
                    fact: Transfer {
                        from: NAMES[0].into(),
                        to: NAMES[1].into(),
                    },
                },
                Some(7 + 3 * i as u64),
                false,
                false,
            );
        }
        s.say(EDIT, Some((13, &[])));
        assert!(s.changes.pending.is_some());
        assert_eq!(
            s.say(
                "Who heard my correction about the drawing?",
                Some((16, &[4]))
            )
            .sources,
            [4]
        );
        assert!(s.changes.pending.is_none());
        assert_eq!(s.say(FIRST, None).sources, [4]);
    }

    #[test]
    fn after_questions_edit_the_offered_exchange_not_the_next_one() {
        let mut s = Scene::repeated();
        assert_eq!(
            s.say("Who got it after Eli?", Some((10, &[1, 7]))).sources,
            [1, 7]
        );
        let edit = s.say(
            "The earlier one - she gave it to Bo, not Eli.",
            Some((13, &[1])),
        );
        assert_eq!(edit.sources, [1]);
        assert_eq!(s.say(FIRST, None).sources, [13]);
        assert_eq!(s.say("Who got it second?", None).sources, [4]);
        assert_eq!(s.say(LAST, None).sources, [7]);
    }

    #[test]
    fn a_group_edit_uses_the_original_audiences_numbering() {
        let mut s = Scene::default();
        s.give(1, 0, 1, false);
        s.give(4, 1, 0, false);
        let shared = BTreeSet::from(["bo".to_string(), "cleo".to_string()]);
        s.changes.heard(1, &BTreeSet::from(["bo".to_string()]));
        s.changes.heard(4, &shared);
        s.changes.heard(7, &shared);
        s.say(
            "The first handoff - it went to Bo, not Cleo.",
            Some((7, &[4])),
        );
        assert_eq!(s.say(FIRST, None).sources, [1]);
        assert_eq!(s.say(LAST, None).sources, [7]);
    }

    #[test]
    fn a_name_finishes_an_edit_when_two_tellers_agreed() {
        let mut s = Scene::default();
        s.give(1, 0, 1, false);
        s.trail.add(
            &mut s.accounts,
            ObjectClaim {
                teller: NAMES[1].into(),
                object: "drawing".into(),
                fact: Transfer {
                    from: NAMES[0].into(),
                    to: NAMES[1].into(),
                },
            },
            Some(4),
            false,
            false,
        );
        let prompt = s.say("Actually, it went to Bo.", Some((7, &[])));
        assert!(prompt.lines[0].contains("Whose account"));
        assert_eq!(s.say("Cleo’s.", Some((10, &[1, 7]))).sources, [1, 7]);
        assert_eq!(s.say(RECALL, None).sources, [1, 7, 10]);
        assert_eq!(s.say(FIRST, None).sources, [4, 10]);
    }

    #[test]
    fn select_amend_and_retract_only_the_named_exchange() {
        let mut s = Scene::repeated();
        s.say("Who did Cleo give it to?", Some((10, &[1, 7])));
        let edit = s.say(
            "The first one — she gave it to Bo, not Eli.",
            Some((13, &[1])),
        );
        assert_eq!(edit.sources, [1]);
        assert_eq!(s.say(LAST, None).sources, [7]);
        assert!(s.say("Undo that correction.", None).sources.is_empty());
        s.accounts.focus = None;
        let recall = s
            .changes
            .discuss(
                &mut s.trail,
                &mut s.accounts,
                "What did I correct about the drawing?",
                false,
                NAMES[2],
                NAMES,
                false,
                None,
            )
            .unwrap();
        assert_eq!(recall.sources, [1, 13]);
        assert_eq!(
            s.say("Undo that correction.", Some((16, &[13]))).sources,
            [13]
        );
        assert!(s.say("Undo that correction.", None).sources.is_empty());
        assert_eq!(s.say(RECALL, None).sources, [13, 16]);
        assert!(s
            .say("What did I say originally?", None)
            .lines
            .iter()
            .all(|l| l.contains("Eli") && !l.contains("corrected that to say")));
        assert_eq!(s.say(FIRST, None).sources, [16]);
        assert_eq!(s.say(LAST, None).sources, [7]);
    }

    #[test]
    fn keep_the_edit_when_a_name_matches_both_offered_exchanges() {
        let mut s = Scene::repeated();
        s.say("Who did Cleo give it to?", Some((10, &[1, 7])));
        assert_eq!(
            s.say(
                "The one with Eli. Actually, I meant Bo.",
                Some((13, &[1, 7]))
            )
            .sources,
            [1, 7]
        );
        assert!(s.trail.pending());
        assert_eq!(
            s.say("The later one.", Some((16, &[7, 13]))).sources,
            [7, 13]
        );
        assert_eq!(s.say(RECALL, None).sources, [7, 13, 16]);
        assert_eq!(s.say(FIRST, None).sources, [1]);
        assert_eq!(s.say(LAST, None).sources, [16]);
    }

    #[test]
    fn an_unmatched_description_never_queues_an_edit() {
        let mut s = Scene::repeated();
        s.say("Who did Cleo give it to?", Some((10, &[1, 7])));
        s.say(
            "The one with Bo. Actually, I meant Bo.",
            Some((13, &[1, 7])),
        );
        assert_eq!(s.say("The earlier one.", Some((16, &[1]))).sources, [1]);
        assert!(s.say(RECALL, None).sources.is_empty());
    }

    #[test]
    fn answer_to_a_pending_amendment_changes_only_the_named_pass() {
        let mut s = Scene::repeated();
        assert_eq!(s.say(EDIT, Some((10, &[7, 1]))).sources, [1, 7]);
        assert!(s.trail.pending());
        assert_eq!(
            s.say("The earlier one.", Some((13, &[10, 1]))).sources,
            [1, 10]
        );
        assert_eq!(s.say(FIRST, None).sources, [13]);
        assert_eq!(s.say(LAST, None).sources, [7]);
        let recall = s.say(RECALL, None);
        assert_eq!(recall.sources, [1, 10, 13]);
        assert!(recall
            .lines
            .iter()
            .all(|l| l.contains("Eli Fen") && l.contains("to me")));
        let source = s.say("Did you see that yourself?", None);
        assert_eq!(source.sources, [13]);
        assert!(source.lines.iter().all(|l| !l.contains("I was there")));
    }

    #[test]
    fn only_absolute_handoff_numbers_resume_an_edit_after_a_private_gap() {
        let mut s = Scene::group_story(0);
        let edit = "Correction to the first handoff: Cleo gave it to Bo.";
        assert!(s.changes.resumes_revision(&s.trail, &s.accounts, edit));
        for ambiguous in [
            "Correction to the first one: Cleo gave it to Bo.",
            "Correction to the last handoff: Cleo gave it to Bo.",
            "I meant Bo.",
            "The first one.",
        ] {
            assert!(!s.changes.resumes_revision(&s.trail, &s.accounts, ambiguous));
        }
        s.accounts.focus = Some(("ownership".into(), "drawing".into()));
        assert!(!s.changes.resumes_revision(&s.trail, &s.accounts, edit));
    }

    #[test]
    fn mismatched_original_links_cannot_retarget_a_correction_on_replay() {
        let mut s = Scene::repeated();
        s.say(
            "Correction to the first handoff: Cleo gave it to Bo.",
            Some((10, &[7])),
        );
        assert_eq!(s.say(FIRST, None).sources, [1]);
        assert_eq!(s.say(LAST, None).sources, [7]);
        assert!(s.say(RECALL, None).sources.is_empty());
    }

    #[test]
    fn a_direct_observation_is_never_amended_by_a_retelling() {
        let mut s = Scene::default();
        s.give(2, 0, 1, true);
        let seen = s.say(EDIT, Some((4, &[2])));
        assert_eq!(seen.sources, [2]);
        assert!(seen.lines.iter().all(|l| l.contains("I saw")));
        assert_eq!(s.say(FIRST, None).sources, [2]);
        assert!(s.say(RECALL, None).sources.is_empty());
    }

    #[test]
    fn group_numbering_survives_a_private_step_and_a_compound_source() {
        let mut s = Scene::default();
        s.give(1, 2, 0, false);
        s.give(4, 0, 1, false);
        s.give(4, 1, 2, false);
        let private = BTreeSet::from(["bo".to_string()]);
        let shared = BTreeSet::from(["bo".to_string(), "cleo".to_string()]);
        s.changes.heard(1, &private);
        s.changes.heard(4, &shared);
        s.changes.heard(7, &shared);
        s.say(
            "Correction to the second handoff: I meant Cleo.",
            Some((7, &[4])),
        );
        assert_eq!(s.say("Who got it second?", None).sources, [4]);
        assert_eq!(s.say(LAST, None).sources, [7]);
        let recap = s.say("Who gave the drawing to whom?", None);
        assert_eq!(recap.sources, [1, 4, 7]);
        assert!(!s.changes.pointed);
    }

    #[test]
    fn a_second_correction_cites_the_version_it_actually_changed() {
        let mut s = Scene::repeated();
        s.say(
            "I got the second handoff wrong. Eli gave it to Bo.",
            Some((10, &[4])),
        );
        s.say("I meant Cleo instead of Bo.", Some((13, &[10])));
        assert_eq!(s.say(RECALL, None).sources, [10, 13]);
        assert_eq!(s.say("What did I say originally?", None).sources, [4, 13]);
        assert_eq!(s.say("Who got it second?", None).sources, [13]);
        assert_eq!(s.say(FIRST, None).sources, [1]);
        assert_eq!(s.say(LAST, None).sources, [7]);
    }

    const TELL_CLEO: &str = "Tell Cleo I took it back.";
    const TELL_ELI: &str = "Pass Bo’s withdrawal on to Eli.";
    const ELI_HEARD: &str = "Did Eli hear I took it back?";
    const WITHDRAWN: &str = "Was that correction withdrawn?";

    fn bo_and_cleo_after_the_first_delivery() -> (Scene, Scene) {
        let mut bo = Scene::group_story(2);
        let mut cleo = Scene::group_story(0);
        bo.audience(4, false);
        bo.say(EDIT, Some((4, &[1])));
        let first = bo.send_to(2, 0, SEND);
        for view in [&mut bo, &mut cleo] {
            view.message(2, 0, 7, SEND, &first.lines[0]).unwrap();
        }
        (bo, cleo)
    }

    #[test]
    fn a_denial_does_not_silently_restore_an_edit_or_erase_a_witness() {
        let mut bo = Scene::group_story(2);
        bo.changes.heard(
            4,
            &BTreeSet::from(["player".into(), "bo".into(), "eli".into()]),
        );
        assert_eq!(bo.say(EDIT, Some((4, &[1]))).sources, [1]);
        let answer = bo.trace(2, ELI_HEARD);
        assert_eq!(answer.sources, [4]);
        assert!(answer
            .lines
            .iter()
            .all(|s| s.contains("Eli Fen heard the correction with me")));
        bo.changes
            .heard(7, &BTreeSet::from(["player".into(), "bo".into()]));
        assert_eq!(
            bo.say("I take back my correction.", Some((7, &[4])))
                .sources,
            [4]
        );
        let denial = bo.trace(2, "I haven’t taken it back.");
        assert_eq!(denial.sources, [7]);
        assert!(denial
            .lines
            .iter()
            .all(|s| s.contains("I remember you") && s.ends_with('?')));
        assert_eq!(bo.trace(2, WITHDRAWN).sources, [7]);
        let (_, mut cleo) = bo_and_cleo_after_the_first_delivery();
        let heard = cleo.trace(0, "Did Bo hear I took it back?");
        assert_eq!(heard.sources, [7]);
        assert!(heard
            .lines
            .iter()
            .all(|s| s.contains("Bo Wren told me about the correction")));
    }

    #[test]
    fn the_next_listener_only_learns_of_a_withdrawal_when_it_reaches_them() {
        let (mut bo, mut cleo) = bo_and_cleo_after_the_first_delivery();
        let mut eli = Scene::group_story(1);
        let correction = cleo.send_to(0, 1, FORWARD);
        for view in [&mut cleo, &mut eli] {
            view.message(0, 1, 10, FORWARD, &correction.lines[0])
                .unwrap();
        }
        assert!(cleo.send_to(0, 1, TELL_ELI).sources.is_empty());
        assert_eq!(cleo.trace(0, ELI_HEARD).sources, [10]);
        for draft in [
            "Don’t tell Cleo I took it back.",
            "Did you tell Cleo I took it back?",
            "Pass Bo’s withdrawal on to Eli or Ada.",
        ] {
            assert!(Engine::correction_relay_target(draft).is_none(), "{draft}");
        }
        assert!(!withdraws_correction("I didn’t take back my correction."));
        bo.audience(13, false);
        assert_eq!(
            bo.say("I take back my correction.", Some((13, &[4])))
                .sources,
            [4]
        );
        const AUDIENCE: &str = "Who heard that withdrawal?";
        assert_eq!(bo.trace(2, AUDIENCE).sources, [13]);
        let notice = bo.send_to(2, 0, TELL_CLEO);
        assert_eq!(notice.sources, [1]);
        for view in [&mut bo, &mut cleo] {
            view.message(2, 0, 16, TELL_CLEO, &notice.lines[1]).unwrap();
        }
        // Cleo can cite what she sent and what she learned later. Eli can
        // still only cite her first message, even when prompted about an undo.
        assert_eq!(cleo.trace(0, ELI_HEARD).sources, [10, 16]);
        assert_eq!(bo.trace(2, AUDIENCE).sources, [13, 16]);
        assert_eq!(cleo.trace(0, AUDIENCE).sources, [16]);
        assert_eq!(eli.trace(1, WITHDRAWN).sources, [10]);
        assert_eq!(eli.trace(1, FIRST).sources, [10]);
        assert!(cleo
            .send_to(0, 1, "Pass Ada’s withdrawal on to Eli.")
            .sources
            .is_empty());
        assert!(eli
            .message(0, 1, 19, TELL_ELI, &correction.lines[0])
            .is_none());
        assert_eq!(eli.trace(1, SOURCE).sources, [10]);

        let update = cleo.send_to(0, 1, TELL_ELI);
        assert_eq!(update.sources, [1]);
        for view in [&mut cleo, &mut eli] {
            view.message(0, 1, 22, TELL_ELI, &update.lines[0]).unwrap();
        }
        assert_eq!(cleo.trace(0, ELI_HEARD).sources, [22]);
        assert_eq!(bo.trace(2, AUDIENCE).sources, [13, 16]);
        assert_eq!(cleo.trace(0, AUDIENCE).sources, [16, 22]);
        assert_eq!(eli.trace(1, AUDIENCE).sources, [22]);
        assert!(cleo.send_to(0, 1, TELL_ELI).sources.is_empty());
        for question in [WITHDRAWN, "Who took it back?", "Who told whom?"] {
            let answer = eli.trace(1, question);
            assert_eq!(answer.sources, [22], "{question}");
            assert!(
                answer.lines.iter().all(|line| line.contains("withdrawn")
                    && line.contains("Cleo Moss")
                    && line.contains("Bo Wren")),
                "{question}: {:?}",
                answer.lines
            );
        }
        assert_eq!(eli.trace(1, "Who heard my first correction?").sources, [10]);
        let summary = eli.trace(1, FIRST);
        assert_eq!(summary.sources, [22]);
        let current = eli
            .changes
            .describe_revisions(summary.clone(), CAST[1], None);
        assert!(current
            .lines
            .iter()
            .all(|l| l.contains("withdrawn") && l.contains("Cleo Moss")));
        assert_eq!(
            eli.changes
                .describe_revisions(summary.clone(), CAST[1], Some(&summary.lines[0])),
            summary
        );
    }

    const REINSTATE: &str = "I stand by my correction again.";
    const TELL_CLEO_AGAIN: &str = "Tell Cleo my correction stands again.";
    const TELL_ELI_AGAIN: &str = "Pass Bo’s reinstatement on to Eli.";
    const REINSTATED: &str = "Was that correction reinstated?";
    const WHO_HEARD: &str = "Who heard that reinstatement?";

    #[test]
    fn reinstatement_reaches_each_listener_separately_and_preserves_the_withdrawal() {
        for variant in 0..2 {
            let (mut bo, mut cleo) = bo_and_cleo_after_the_first_delivery();
            let mut eli = Scene::group_story(1);
            let correction = cleo.send_to(0, 1, FORWARD);
            for view in [&mut cleo, &mut eli] {
                view.message(0, 1, 10, FORWARD, &correction.lines[variant])
                    .unwrap();
            }
            bo.audience(13, false);
            bo.say("I take back my correction.", Some((13, &[4])));
            let take_back = bo.send_to(2, 0, TELL_CLEO);
            for view in [&mut bo, &mut cleo] {
                view.message(2, 0, 16, TELL_CLEO, &take_back.lines[variant])
                    .unwrap();
            }
            let forwarded = cleo.send_to(0, 1, TELL_ELI);
            for view in [&mut cleo, &mut eli] {
                view.message(0, 1, 19, TELL_ELI, &forwarded.lines[variant])
                    .unwrap();
            }
            // Neither a relay request nor a recipient guessing at what the
            // player took back can put the correction back in force.
            assert!(bo.send_to(2, 0, TELL_CLEO_AGAIN).sources.is_empty());
            assert!(cleo.trace(0, REINSTATE).sources.is_empty());
            assert!(cleo.send_to(0, 1, TELL_ELI_AGAIN).sources.is_empty());
            bo.audience(22, false);
            let answer = bo.say(REINSTATE, Some((22, &[13])));
            assert_eq!(answer.sources, [13]);
            assert!(answer
                .lines
                .iter()
                .all(|l| l.contains("reinstated") && l.contains("to me")));
            assert_eq!(bo.trace(2, WHO_HEARD).sources, [22]);
            assert!(bo
                .changes
                .check_recent(&bo.accounts, TELL_CLEO_AGAIN, false)
                .unwrap()
                .sources
                .is_empty());
            assert!(bo
                .changes
                .check_recent(&bo.accounts, TELL_CLEO_AGAIN, true)
                .is_none());
            assert_eq!(bo.trace(2, "Who heard that withdrawal?").sources, [13, 16]);
            assert_eq!(
                bo.trace(2, "Did Cleo hear that reinstatement?").sources,
                [16, 22]
            );
            assert_eq!(bo.trace(2, WITHDRAWN).sources, [13, 22]);
            assert!(bo.send_to(2, 0, TELL_CLEO).sources.is_empty());
            assert_eq!(cleo.trace(0, REINSTATED).sources, [16]);
            assert_eq!(eli.trace(1, FIRST).sources, [19]);
            let notice = bo.send_to(2, 0, TELL_CLEO_AGAIN);
            assert_eq!(notice.sources, [1]);
            assert!(notice.lines.iter().all(|l| l.contains("reinstated")));
            assert!(cleo
                .message(2, 0, 25, TELL_CLEO_AGAIN, &take_back.lines[variant])
                .is_none());
            assert!(cleo
                .message(2, 0, 25, TELL_CLEO, &notice.lines[variant])
                .is_none());
            for view in [&mut bo, &mut cleo] {
                view.message(2, 0, 25, TELL_CLEO_AGAIN, &notice.lines[variant])
                    .unwrap();
            }
            assert!(bo.send_to(2, 0, TELL_CLEO_AGAIN).sources.is_empty());
            assert_eq!(bo.trace(2, WHO_HEARD).sources, [22, 25]);
            assert_eq!(cleo.trace(0, WHO_HEARD).sources, [25]);
            let pending = cleo.trace(0, "Did Eli hear that reinstatement?");
            assert_eq!(pending.sources, [19, 25]);
            assert!(pending.lines.iter().all(|l| l.contains("withdrawal")));
            assert!(cleo
                .send_to(0, 1, "Pass Ada’s reinstatement on to Eli.")
                .sources
                .is_empty());
            assert!(cleo.send_to(0, 1, TELL_ELI).sources.is_empty());
            assert_eq!(eli.trace(1, REINSTATED).sources, [19]);
            let next = cleo.send_to(0, 1, TELL_ELI_AGAIN);
            assert_eq!(next.sources, [1]);
            for view in [&mut cleo, &mut eli] {
                view.message(0, 1, 28, TELL_ELI_AGAIN, &next.lines[variant])
                    .unwrap();
            }
            assert!(cleo.send_to(0, 1, TELL_ELI_AGAIN).sources.is_empty());
            assert_eq!(bo.trace(2, WHO_HEARD).sources, [22, 25]);
            assert_eq!(cleo.trace(0, WHO_HEARD).sources, [25, 28]);
            assert_eq!(eli.trace(1, WHO_HEARD).sources, [28]);
            assert_eq!(eli.trace(1, "Who heard that withdrawal?").sources, [19]);
            assert_eq!(eli.trace(1, FIRST).sources, [28]);
            for q in [REINSTATED, "Who told whom?", "What did Bo tell you?"] {
                let latest = eli.trace(1, q);
                assert_eq!(latest.sources, [28]);
                assert!(
                    latest.lines.iter().all(|l| l.contains("reinstated")
                        && l.contains("Cleo Moss")
                        && l.contains("Bo Wren")),
                    "{:?}",
                    latest.lines
                );
            }
        }
    }

    #[test]
    fn hearing_only_the_reinstatement_does_not_make_someone_a_withdrawal_witness() {
        let mut bo = Scene::group_story(2);
        for (id, words) in [(4, EDIT), (7, "Undo that correction."), (10, REINSTATE)] {
            bo.audience(id, false);
            assert_eq!(bo.say(words, Some((id, &[id - 3]))).sources, [id - 3]);
        }
        let mut cleo = Scene::group_story(0);
        let notice = bo.send_to(2, 0, TELL_CLEO_AGAIN);
        cleo.message(2, 0, 13, TELL_CLEO_AGAIN, &notice.lines[0])
            .unwrap();
        assert_eq!(cleo.trace(0, REINSTATED).sources, [13]);
        let earlier = cleo.trace(0, "Who heard that withdrawal?");
        assert_eq!(earlier.sources, [13]);
        assert!(earlier.lines.iter().all(|line| line.contains("can’t")));
        let private = cleo.send_to(0, 1, ANON);
        assert!(private
            .lines
            .iter()
            .all(|line| line.contains("reinstated") && !line.contains("from Bo Wren")));
        let mut eli = Scene::group_story(1);
        eli.message(0, 1, 16, ANON, &private.lines[1]).unwrap();
        let account = eli.trace(1, REINSTATED);
        assert_eq!(account.sources, [16]);
        assert!(account
            .lines
            .iter()
            .all(|line| line.contains("Cleo Moss") && !line.contains("from Bo Wren")));
        assert!(eli
            .send_to(1, 3, "Pass Bo’s reinstatement on to Ada.")
            .sources
            .is_empty());
    }

    fn late_notice(withdrawal_late: bool) -> Scene {
        late_notice_cast(withdrawal_late).2
    }

    fn late_notice_cast(withdrawal_late: bool) -> (Scene, Scene, Scene) {
        let (mut bo, mut cleo) = bo_and_cleo_after_the_first_delivery();
        let mut eli = Scene::group_story(1);
        bo.audience(10, false);
        bo.say("Undo that correction.", Some((10, &[4])));
        let (old, new, forwarded) = if withdrawal_late {
            (TELL_CLEO, "Tell Eli my correction stands again.", TELL_ELI)
        } else {
            bo.audience(13, false);
            bo.say(REINSTATE, Some((13, &[10])));
            (TELL_CLEO_AGAIN, "Tell Eli I took it back.", TELL_ELI_AGAIN)
        };
        let older = bo.send_to(2, 0, old);
        for view in [&mut bo, &mut cleo] {
            view.message(2, 0, 16, old, &older.lines[0]).unwrap();
        }
        bo.audience(19, false);
        if withdrawal_late {
            bo.say(REINSTATE, Some((19, &[10])));
        } else {
            bo.say("Undo that correction.", Some((19, &[13])));
        }
        bo.changes.cast.insert(actor_id(1), CAST[1].into());
        let latest = bo.send_to(2, 1, new);
        eli.message(2, 1, 22, new, &latest.lines[0])
            .unwrap_or_else(|| panic!("{latest:?}"));
        assert_eq!(eli.trace(1, "Which came first?").sources, [22]);
        let delayed = cleo.send_to(0, 1, forwarded);
        for scene in [&mut cleo, &mut eli] {
            scene
                .message(0, 1, 25, forwarded, &delayed.lines[1])
                .unwrap();
        }
        (bo, cleo, eli)
    }

    const SEND_ORDER: &str = "Tell Cleo which came first.";
    const DATE_SOURCE: &str = "Who told you which came first?";
    const CURRENT: &str = "Which version stands now?";

    fn date_pair(eli: &mut Scene, turn: u64, words: &str) {
        eli.changes
            .heard(turn, &BTreeSet::from([actor_id(1), "player".into()]));
        let reply = eli
            .changes
            .discuss(
                &mut eli.trail,
                &mut eli.accounts,
                words,
                true,
                CAST[1],
                CAST,
                false,
                Some((turn, &[22, 25])),
            )
            .unwrap();
        assert_eq!(reply.sources, [22, 25]);
    }

    #[test]
    fn only_explicit_timeline_deliveries_update_the_other_listener() {
        for variant in 0..2 {
            let (mut bo, mut cleo, mut eli) = late_notice_cast(true);
            assert!(eli.send_to(1, 0, SEND_ORDER).sources.is_empty());
            assert!(cleo.trace(0, DATE_SOURCE).sources.is_empty());
            assert_eq!(cleo.trace(0, CURRENT).sources, [16]);
            date_pair(&mut eli, 28, "The withdrawal came first.");
            assert!(eli
                .changes
                .check_recent(&eli.accounts, SEND_ORDER, false)
                .unwrap()
                .sources
                .is_empty());
            assert!(eli.send_to(1, 3, SEND_ORDER).sources.is_empty());
            let sent = eli.send_to(1, 0, SEND_ORDER);
            assert_eq!(sent.sources, [1], "{sent:?}");
            assert!(sent
                .lines
                .iter()
                .all(|line| line.ends_with("I was told the withdrawal came first.")));
            assert!(cleo
                .message(
                    1,
                    0,
                    31,
                    SEND_ORDER,
                    &sent.lines[variant]
                        .replace("withdrawal came first", "reinstatement came first")
                )
                .is_none());
            assert!(cleo
                .message(
                    1,
                    0,
                    31,
                    "Pass that correction on to Cleo.",
                    &sent.lines[variant]
                )
                .is_none());
            for scene in [&mut eli, &mut cleo] {
                scene
                    .message(1, 0, 31, SEND_ORDER, &sent.lines[variant])
                    .unwrap();
            }
            assert!(eli.send_to(1, 0, SEND_ORDER).sources.is_empty());
            assert_eq!(eli.trace(1, CURRENT).sources, [22, 25, 28]);
            assert_eq!(
                eli.trace(1, "Who heard that reinstatement?").sources,
                [22, 31]
            );
            for query in [CURRENT, DATE_SOURCE, FIRST, "Which came first?"] {
                let heard = cleo.trace(0, query);
                assert_eq!(heard.sources, [31], "{heard:?}");
                assert!(heard.lines.iter().all(|line| line
                    .contains("Eli Fen told me the withdrawal came first.")
                    && line.contains("reinstated")));
            }
            assert!(cleo
                .send_to(0, 1, "Tell Eli which came first.")
                .sources
                .is_empty());
            let pass = "Pass the timeline on to Ada.";
            let sent = cleo.send_to(0, 3, pass);
            assert_eq!(sent.sources, [1], "{sent:?}");
            let mut ada = Scene::group_story(3);
            ada.message(0, 3, 32, pass, &sent.lines[variant]).unwrap();
            let heard = ada.trace(3, DATE_SOURCE);
            assert_eq!(heard.sources, [32]);
            assert!(heard
                .lines
                .iter()
                .all(|line| line.contains("Cleo Moss") && line.contains("Eli Fen")));
            date_pair(&mut eli, 34, "The reinstatement came first.");
            assert_eq!(cleo.trace(0, CURRENT).sources, [31]);
            let changed = eli.send_to(1, 0, SEND_ORDER);
            assert_eq!(changed.sources, [1], "{changed:?}");
            for scene in [&mut eli, &mut cleo] {
                scene
                    .message(1, 0, 37, SEND_ORDER, &changed.lines[variant])
                    .unwrap();
            }
            assert!(eli.send_to(1, 0, SEND_ORDER).sources.is_empty());
            for query in [CURRENT, DATE_SOURCE, FIRST] {
                let heard = cleo.trace(0, query);
                assert_eq!(heard.sources, [37], "{heard:?}");
                assert!(heard
                    .lines
                    .iter()
                    .all(|line| line.contains("reinstatement came first")
                        && line.contains("withdrawn")));
            }
            assert_eq!(ada.trace(3, CURRENT).sources, [32]);
            let pass = "Pass the timeline on to Bo.";
            let disputed = eli.send_to(1, 2, pass);
            assert_eq!(disputed.sources, [1], "{disputed:?}");
            bo.message(1, 2, 40, pass, &disputed.lines[variant])
                .unwrap();
            assert_eq!(bo.trace(2, DATE_SOURCE).sources, [40]);
            for query in [CURRENT, FIRST] {
                let answer = bo.trace(2, query);
                assert_eq!(answer.title, CONTRAST, "{answer:?}");
                assert_eq!(answer.sources, [10, 19, 40]);
                assert!(answer
                    .lines
                    .iter()
                    .all(|line| line.contains("you told me directly") && line.contains("Eli Fen")));
            }
        }
    }

    #[test]
    fn same_group_sender_cites_only_the_public_order_over_a_stale_notice() {
        let (_, _, mut eli) = late_notice_cast(true);
        date_pair(&mut eli, 28, "The withdrawal came first.");
        let mut shared = Scene::group_story(1);
        shared.changes.shared_view = true;
        // The group knows the original and the older relay, not Eli’s
        // private exchange with Bo or the player's clarification.
        let (mut bo, mut prior) = bo_and_cleo_after_the_first_delivery();
        bo.audience(10, false);
        bo.say("Undo that correction.", Some((10, &[4])));
        let withdrawal = bo.send_to(2, 0, TELL_CLEO);
        prior
            .message(2, 0, 16, TELL_CLEO, &withdrawal.lines[0])
            .unwrap();
        let stale = prior.send_to(0, 1, TELL_ELI);
        shared.message(0, 1, 25, TELL_ELI, &stale.lines[0]).unwrap();
        let shared_order = eli.send_to(1, 0, SEND_ORDER);
        shared
            .message(1, 0, 31, SEND_ORDER, &shared_order.lines[0])
            .unwrap();
        for question in [FIRST, REINSTATED] {
            let answer = shared.trace(1, question);
            assert_eq!(answer.sources, [31]);
            assert!(answer
                .lines
                .iter()
                .all(|s| s.contains("I told Cleo Moss") && s.contains("reinstated")));
        }
        assert_eq!(eli.trace(1, CURRENT).sources, [22, 25, 28]);
    }

    #[test]
    fn a_firsthand_order_explains_two_late_notices_and_can_be_credited_onward() {
        for withdrawal_late in [true, false] {
            let (bo, _, mut eli) = late_notice_cast(withdrawal_late);
            let to_eli = "Tell Eli which came first.";
            let message = bo.send_to(2, 1, to_eli);
            assert_eq!(message.sources, [1], "{message:?}");
            assert!(message
                .lines
                .iter()
                .all(|s| !s.contains("I heard this from")));
            eli.message(2, 1, 28, to_eli, &message.lines[0]).unwrap();
            for question in [FIRST, CURRENT, DATE_SOURCE] {
                let answer = eli.trace(1, question);
                assert_eq!(answer.title, REPORT, "{answer:?}");
                assert_eq!(answer.sources, [28]);
                assert!(answer.lines.iter().all(|s| s.contains("Bo Wren told me")));
            }
            let stale = if withdrawal_late {
                "Pass Cleo’s withdrawal on to Ada."
            } else {
                "Pass Cleo’s reinstatement on to Ada."
            };
            assert!(eli.send_to(1, 3, stale).sources.is_empty());
            let forward = eli.send_to(1, 0, SEND_ORDER);
            assert_eq!(forward.sources, [1], "{forward:?}");
            assert!(forward
                .lines
                .iter()
                .all(|s| s.ends_with("I heard this from Bo Wren.")));
            assert!(eli
                .send_to(1, 2, "Tell Bo which came first.")
                .sources
                .is_empty());
            // A different source for the second notice breaks the pair.
            eli.changes.history.last_mut().unwrap().route[0] = CAST[3].into();
            assert!(eli.send_to(1, 0, SEND_ORDER).sources.is_empty());
        }
    }

    #[test]
    fn agreeing_routes_and_an_agreeing_private_edit_are_not_conflicts() {
        let (_, mut cleo, mut eli) = late_notice_cast(true);
        date_pair(&mut eli, 28, "The withdrawal came first.");
        let first = eli.send_to(1, 0, SEND_ORDER);
        cleo.message(1, 0, 31, SEND_ORDER, &first.lines[0]).unwrap();
        let mut ada = Scene::group_story(3);
        let to_ada = "Tell Ada which came first.";
        let other = eli.send_to(1, 3, to_ada);
        ada.message(1, 3, 34, to_ada, &other.lines[0]).unwrap();
        let via = ada.send_to(3, 0, SEND_ORDER);
        cleo.message(3, 0, 37, SEND_ORDER, &via.lines[0]).unwrap();
        let onward = cleo.send_to(0, 2, "Tell Bo which came first.");
        assert_eq!(onward.sources, [1], "{onward:?}");
        assert!(onward
            .lines
            .iter()
            .all(|s| s.ends_with("I heard this from Eli Fen.")));

        let mut private = Scene::group_story(0);
        private
            .changes
            .heard(4, &BTreeSet::from(["player".into(), actor_id(0)]));
        private
            .changes
            .discuss(
                &mut private.trail,
                &mut private.accounts,
                EDIT,
                true,
                CAST[0],
                CAST,
                false,
                Some((4, &[1])),
            )
            .unwrap();
        private
            .message(1, 0, 31, SEND_ORDER, &first.lines[0])
            .unwrap();
        let answer = private.trace(0, CURRENT);
        assert_eq!(answer.title, REPORT, "{answer:?}");
        assert_eq!(answer.sources, [4, 31]);
        assert!(answer
            .lines
            .iter()
            .all(|s| s.contains("reinstated") && s.contains("you told me directly")));
    }

    #[test]
    fn a_conflicting_relay_does_not_erase_a_private_order() {
        let mut eli = late_notice(true);
        date_pair(&mut eli, 28, "The withdrawal came first.");
        let original = eli.changes.original(&eli.changes.history[0].prior).clone();
        let key = eli.accounts.focus.clone().unwrap();
        let leg = eli.accounts.topics.get_mut(&key).unwrap();
        eli.changes.record_timeline(
            leg,
            timeline::Delivery {
                id: 31,
                report: original.report.clone(),
                original,
                kind: Amendment::Withdrawal,
                route: vec![CAST[3].to_string()],
                recipient: CAST[1].to_string(),
            },
        );
        let conflict = eli.trace(1, CURRENT);
        assert_eq!(conflict.title, CONTRAST);
        assert_eq!(conflict.sources, [22, 25, 28, 31]);
        assert!(conflict
            .lines
            .iter()
            .all(|s| s.contains("Ada West") && s.contains("reinstated")));
        assert!(eli.send_to(1, 0, SEND_ORDER).sources.is_empty());
        date_pair(&mut eli, 34, "The withdrawal came first.");
        assert_eq!(eli.trace(1, CURRENT).sources, [22, 25, 34]);
        assert_eq!(eli.trace(1, DATE_SOURCE).sources, [34]);
        assert_eq!(eli.send_to(1, 0, SEND_ORDER).sources, [1]);
    }

    const TRUST_BO: &str = "I trust Bo’s timeline.";
    const TRUST_CLEO: &str = "I trust Cleo’s timeline.";
    const TELL_ELI_ORDER: &str = "Tell Eli which came first.";

    fn direct_change(bo: &mut Scene, id: u64, words: &str, prior: u64) {
        bo.changes
            .heard(id, &BTreeSet::from(["player".into(), actor_id(2)]));
        assert_eq!(bo.say(words, Some((id, &[prior]))).sources, [prior]);
    }

    fn announce(
        sender: &mut Scene,
        to: &mut Scene,
        from: usize,
        target: usize,
        id: u64,
        text: &str,
    ) {
        let message = sender.send_to(from, target, text);
        assert_eq!(message.sources, [1], "{message:?}");
        for participant in [sender, to] {
            participant
                .message(from, target, id, text, &message.lines[id as usize % 2])
                .unwrap();
        }
    }

    fn opposing_orders() -> (Scene, Scene, Scene) {
        let mut bo = Scene::group_story(2);
        let mut cleo = Scene::group_story(0);
        let mut eli = Scene::group_story(1);
        direct_change(&mut bo, 4, EDIT, 1);
        direct_change(&mut bo, 7, "Undo that correction.", 4);
        direct_change(&mut bo, 10, REINSTATE, 7);
        announce(&mut bo, &mut cleo, 2, 0, 13, SEND_ORDER);
        announce(&mut cleo, &mut eli, 0, 1, 16, TELL_ELI_ORDER);
        direct_change(&mut bo, 19, "Undo that correction.", 10);
        announce(&mut bo, &mut eli, 2, 1, 22, TELL_ELI_ORDER);
        (bo, cleo, eli)
    }

    #[test]
    fn opposing_timelines_require_an_explicit_linked_preference_for_the_messenger() {
        let (_, _, mut eli) = opposing_orders();
        for q in [
            DATE_SOURCE,
            FIRST,
            CURRENT,
            "Compare their timelines.",
            "I’m not ready to choose a timeline yet.",
        ] {
            let answer = eli.trace(1, q);
            assert_eq!(answer.title, CONTRAST, "{answer:?}");
            assert_eq!(answer.sources, [16, 22]);
            assert!(answer.lines.iter().all(|s| s.contains(
                "Cleo Moss told me the withdrawal came first. They heard it from Bo Wren."
            ) && s
                .contains("Bo Wren told me the reinstatement came first.")
                && s.ends_with("Whose timeline do you trust?")));
        }
        assert_eq!(eli.trace(1, "What order did Bo give you?").sources, [22]);
        assert_eq!(eli.trace(1, "What order did Cleo give you?").sources, [16]);
        assert!(eli
            .trace(1, "What order did Ada give you?")
            .sources
            .is_empty());
        assert!(eli.trace(1, "I trust Ada’s timeline.").sources.is_empty());
        assert_eq!(eli.trace(1, TRUST_BO).sources, [16, 22]);
        for (group, links) in [(true, [16, 22]), (false, [13, 22])] {
            eli.changes
                .discuss(
                    &mut eli.trail,
                    &mut eli.accounts,
                    TRUST_BO,
                    true,
                    CAST[1],
                    CAST,
                    group,
                    Some((25, &links)),
                )
                .unwrap();
            assert_eq!(eli.trace(1, CURRENT).title, CONTRAST);
        }
        for text in [SEND_ORDER, "Pass that correction on to Cleo."] {
            let held = eli.send_to(1, 0, text);
            assert!(held.sources.is_empty());
            assert!(held.lines.iter().all(|s| !s.contains("Bo Wren")));
        }
        for (turn, choice, who) in [(25, TRUST_BO, "Bo Wren"), (28, TRUST_CLEO, "Cleo Moss")] {
            eli.changes
                .discuss(
                    &mut eli.trail,
                    &mut eli.accounts,
                    choice,
                    true,
                    CAST[1],
                    CAST,
                    false,
                    Some((turn, &[22, 16])),
                )
                .unwrap();
            let answer = eli.trace(1, CURRENT);
            assert_eq!(answer.sources, [16, 22, turn]);
            assert!(answer
                .lines
                .iter()
                .all(|s| s.starts_with(&format!("You trust {who}’s timeline."))));
            let route = eli.send_to(1, 3, "Tell Ada which came first.");
            assert_eq!(route.sources, [1], "{route:?}");
            assert!(route
                .lines
                .iter()
                .all(|s| s.contains("I heard this from Bo Wren")
                    && s.contains("via Cleo Moss") == (who == "Cleo Moss")
                    && !s.contains("trust")));
            assert!(eli
                .send_to(1, 2, "Tell Bo which came first.")
                .sources
                .is_empty());
        }
        assert!(eli.send_to(1, 0, SEND_ORDER).sources.is_empty());
    }

    #[test]
    fn separate_chains_keep_their_own_dates_and_one_name_cannot_choose_two_routes() {
        let (mut bo, mut cleo, _) = opposing_orders();
        let mut ada = Scene::group_story(3);
        let mut eli = Scene::group_story(1);
        announce(&mut bo, &mut ada, 2, 3, 25, "Tell Ada which came first.");
        // Reconstruct the other listener's earlier delivery, plus a new
        // order passed through a different messenger from the same source.
        let mut earlier = Scene::group_story(0);
        let mut original = Scene::group_story(2);
        direct_change(&mut original, 4, EDIT, 1);
        direct_change(&mut original, 7, "Undo that correction.", 4);
        direct_change(&mut original, 10, REINSTATE, 7);
        announce(&mut original, &mut earlier, 2, 0, 13, SEND_ORDER);
        announce(&mut earlier, &mut eli, 0, 1, 16, TELL_ELI_ORDER);
        announce(&mut ada, &mut eli, 3, 1, 28, TELL_ELI_ORDER);
        let both = eli.trace(1, DATE_SOURCE);
        assert_eq!(both.sources, [16, 28]);
        assert_eq!(both.title, CONTRAST);
        assert!(both.lines.iter().all(|s| s.contains("Cleo Moss")
            && s.contains("Ada West")
            && s.matches("Bo Wren").count() == 2));
        assert!(eli.trace(1, TRUST_BO).sources.is_empty());
        announce(&mut ada, &mut cleo, 3, 0, 31, SEND_ORDER);
        let pick = "I trust Ada’s timeline.";
        cleo.changes
            .discuss(
                &mut cleo.trail,
                &mut cleo.accounts,
                pick,
                true,
                CAST[0],
                CAST,
                false,
                Some((34, &[13, 31])),
            )
            .unwrap();
        announce(&mut cleo, &mut eli, 0, 1, 37, TELL_ELI_ORDER);
        let ambiguous = eli.trace(1, TRUST_CLEO);
        assert!(ambiguous.sources.is_empty());
        assert!(ambiguous.lines[0].contains("more than one timeline"));
        assert_eq!(eli.trace(1, DATE_SOURCE).sources, [16, 28, 37]);
    }

    #[test]
    fn a_choice_is_private_and_does_not_rewrite_a_firsthand_account() {
        let (mut bo, mut cleo, _) = opposing_orders();
        let mut ada = Scene::group_story(3);
        for (id, words, prior) in [
            (25, EDIT, 1),
            (28, "Undo that correction.", 25),
            (31, REINSTATE, 28),
        ] {
            ada.changes
                .heard(id, &BTreeSet::from([actor_id(3), "player".into()]));
            let change = ada
                .changes
                .discuss(
                    &mut ada.trail,
                    &mut ada.accounts,
                    words,
                    true,
                    CAST[3],
                    CAST,
                    false,
                    Some((id, &[prior])),
                )
                .unwrap();
            assert_eq!(change.sources, [prior]);
        }
        let tell = "Tell Ada which came first.";
        announce(&mut cleo, &mut ada, 0, 3, 34, tell);
        announce(&mut bo, &mut ada, 2, 3, 37, tell);
        assert_eq!(ada.trace(3, CURRENT).sources, [34, 37, 31]);
        assert!(ada
            .trace(3, CURRENT)
            .lines
            .iter()
            .all(|s| s.contains("you told me directly")));
        ada.changes
            .discuss(
                &mut ada.trail,
                &mut ada.accounts,
                TRUST_BO,
                true,
                CAST[3],
                CAST,
                false,
                Some((40, &[34, 37])),
            )
            .unwrap();
        assert_eq!(ada.trace(3, CURRENT).sources, [34, 37, 40]);
        assert_eq!(ada.changes.direct_dates(&ada.accounts), Some([28, 31]));
        assert!(ada.changes.current(&ada.accounts).unwrap().kind == Amendment::Reinstatement);
        let selected = ada.send_to(3, 1, TELL_ELI_ORDER);
        assert_eq!(selected.sources, [1]);
        assert!(selected.lines.iter().all(|line| line.contains("withdrawn")
            && line.ends_with("I heard this from Bo Wren.")
            && !line.contains("trust")));
    }

    #[test]
    fn rejecting_both_orders_clears_only_a_linked_private_choice() {
        let (_, _, mut eli) = opposing_orders();
        let reject = "I don’t trust either timeline.";
        eli.changes
            .discuss(
                &mut eli.trail,
                &mut eli.accounts,
                TRUST_BO,
                true,
                CAST[1],
                CAST,
                false,
                Some((25, &[16, 22])),
            )
            .unwrap();
        assert_eq!(
            eli.trace(1, "I’m not ready to choose a timeline yet.")
                .sources,
            [16, 22, 25]
        );
        let preview = eli.trace(1, reject);
        assert_eq!(preview.title, CONTRAST);
        assert_eq!(preview.sources, [16, 22]);
        for (group, links) in [(true, [16, 22]), (false, [16, 13]), (false, [16, 22])] {
            assert_eq!(eli.trace(1, CURRENT).sources, [16, 22, 25]);
            eli.changes
                .discuss(
                    &mut eli.trail,
                    &mut eli.accounts,
                    reject,
                    true,
                    CAST[1],
                    CAST,
                    group,
                    Some((28, &links)),
                )
                .unwrap();
        }
        assert_eq!(eli.trace(1, CURRENT).title, CONTRAST);
        assert!(eli
            .send_to(1, 3, "Tell Ada which came first.")
            .sources
            .is_empty());
    }

    #[test]
    fn later_amendments_leave_both_historical_routes_available_for_comparison() {
        for choose in [false, true] {
            let (_, _, mut eli) = opposing_orders();
            if choose {
                eli.changes
                    .discuss(
                        &mut eli.trail,
                        &mut eli.accounts,
                        TRUST_CLEO,
                        true,
                        CAST[1],
                        CAST,
                        false,
                        Some((25, &[16, 22])),
                    )
                    .unwrap();
            }
            eli.changes
                .heard(28, &BTreeSet::from(["player".into(), actor_id(1)]));
            eli.changes
                .discuss(
                    &mut eli.trail,
                    &mut eli.accounts,
                    "I meant Eli instead of Bo.",
                    true,
                    CAST[1],
                    CAST,
                    false,
                    Some((28, &[16])),
                )
                .unwrap();
            assert_eq!(eli.trace(1, FIRST).sources, [28]);
            let history = eli.trace(1, "Compare their timelines.");
            assert_eq!(
                history.sources,
                if choose {
                    vec![16, 22, 25]
                } else {
                    vec![16, 22]
                }
            );
            assert!(history.lines.iter().all(|s| s.contains("Cleo Moss")
                && s.contains("Bo Wren")
                && !s.contains("Whose timeline do you trust?")));
            assert!(eli
                .send_to(1, 3, "Tell Ada which came first.")
                .sources
                .is_empty());
        }
    }

    #[test]
    fn an_intervening_ordinary_relay_does_not_hide_live_firsthand_evidence() {
        let (mut bo, mut cleo, mut eli) = late_notice_cast(true);
        let mut ada = Scene::group_story(3);
        ada.changes
            .heard(4, &BTreeSet::from(["player".into(), actor_id(3)]));
        ada.changes
            .discuss(
                &mut ada.trail,
                &mut ada.accounts,
                EDIT,
                true,
                CAST[3],
                CAST,
                false,
                Some((4, &[1])),
            )
            .unwrap();
        date_pair(&mut eli, 28, "The reinstatement came first.");
        announce(
            &mut cleo,
            &mut ada,
            0,
            3,
            31,
            "Pass Bo’s withdrawal on to Ada.",
        );
        let tell = "Tell Ada which came first.";
        bo.changes.cast.insert(actor_id(3), CAST[3].into());
        announce(&mut bo, &mut ada, 2, 3, 34, tell);
        announce(&mut eli, &mut ada, 1, 3, 37, tell);
        let dispute = ada.trace(3, DATE_SOURCE);
        assert_eq!(dispute.title, CONTRAST, "{dispute:?}");
        assert_eq!(dispute.sources, [34, 37, 4], "{dispute:?}");
        assert!(dispute
            .lines
            .iter()
            .all(|s| s.contains("you told me directly")));
    }

    #[test]
    fn short_answers_are_only_for_the_messengers_and_deliveries_just_offered() {
        let (_, _, eli) = opposing_orders();
        let short = |text, links| {
            eli.changes
                .short_timeline_choice(&eli.accounts, links, text, CAST)
        };
        for words in ["Cleo.", "I trust Cleo.", "Cleo Moss"] {
            assert_eq!(
                short(words, Some(&[22, 16])).as_deref(),
                Some("I trust Cleo Moss’s timeline.")
            );
            assert!(short(words, None).is_none());
            assert!(short(words, Some(&[13, 22])).is_none());
        }
        for text in [
            "Cleo?",
            "I trust Ada.",
            "I don’t trust Cleo.",
            "She said ‘Cleo.’",
            "If I trust Bo.",
            "I trust Cleo about the map.",
        ] {
            assert!(short(text, Some(&[16, 22])).is_none(), "{text}");
        }
    }

    #[test]
    fn replacing_a_route_reopens_the_dispute_even_when_the_old_story_returns() {
        let (mut bo, _, mut eli) = opposing_orders();
        eli.changes
            .discuss(
                &mut eli.trail,
                &mut eli.accounts,
                TRUST_BO,
                true,
                CAST[1],
                CAST,
                false,
                Some((25, &[16, 22])),
            )
            .unwrap();
        direct_change(&mut bo, 28, REINSTATE, 19);
        announce(&mut bo, &mut eli, 2, 1, 31, TELL_ELI_ORDER);
        let agreement = eli.trace(1, CURRENT);
        assert_eq!(agreement.title, REPORT);
        assert_eq!(agreement.sources, [16, 31]);
        direct_change(&mut bo, 34, "Undo that correction.", 28);
        announce(&mut bo, &mut eli, 2, 1, 37, TELL_ELI_ORDER);
        assert_eq!(eli.trace(1, "What order did Bo give you?").sources, [37]);
        let current = eli.trace(1, FIRST);
        assert_eq!(current.sources, [16, 37]);
        assert_eq!(current.title, CONTRAST);
        assert!(eli.send_to(1, 0, SEND_ORDER).sources.is_empty());
    }

    #[test]
    fn late_updates_are_dated_by_the_listener_only_after_a_linked_clarification() {
        for (withdrawal_late, first, status, stale) in [
            (
                true,
                "The withdrawal came first.",
                "reinstated",
                "Pass Cleo’s withdrawal on to Ada.",
            ),
            (
                false,
                "The reinstatement came first.",
                "withdrawn",
                "Pass Cleo’s reinstatement on to Ada.",
            ),
        ] {
            let mut eli = late_notice(withdrawal_late);
            let question = "Which version stands now?";
            for ask in ["Which came first?", question] {
                let reply = eli.trace(1, ask);
                assert_eq!(reply.sources, [22, 25], "{reply:?}");
                assert_eq!(reply.title, CONTRAST);
                let heard = if withdrawal_late {
                    "reinstatement"
                } else {
                    "withdrawal"
                };
                assert!(reply.lines.iter().all(|s| s
                    .starts_with(&format!("I heard about the {heard} first from Bo Wren"))
                    && s.ends_with("Which happened first?")));
            }
            assert_eq!(eli.trace(1, first).sources, [22, 25]);
            assert_eq!(eli.trace(1, question).title, CONTRAST);
            for (group, links) in [(true, [22, 25]), (false, [16, 25]), (false, [25, 22])] {
                eli.changes
                    .discuss(
                        &mut eli.trail,
                        &mut eli.accounts,
                        first,
                        true,
                        CAST[1],
                        CAST,
                        group,
                        Some((28, &links)),
                    )
                    .unwrap();
                if group || links[0] == 16 {
                    assert_eq!(eli.trace(1, question).title, CONTRAST);
                }
            }
            eli.changes.reset(&mut eli.trail);
            for ask in [question, FIRST] {
                let reply = eli.trace(1, ask);
                assert_eq!(reply.sources, [22, 25, 28], "{reply:?}");
                assert!(reply.lines.iter().all(|s| s.contains(status)));
            }
            let held = eli.send_to(1, 3, stale);
            assert!(held.sources.is_empty());
            assert!(held.lines[0].contains("came first"), "{held:?}");
            // Source questions retain both rival routes. The player can
            // revise the dates without creating any new handoff or notice.
            assert_eq!(eli.trace(1, SOURCE).sources, [22, 25]);
            for query in [WITHDRAWN, REINSTATED] {
                assert_eq!(eli.trace(1, query).sources, [22, 25, 28]);
            }
            let revised = if withdrawal_late {
                "The reinstatement came first."
            } else {
                "The withdrawal came first."
            };
            eli.changes
                .discuss(
                    &mut eli.trail,
                    &mut eli.accounts,
                    revised,
                    true,
                    CAST[1],
                    CAST,
                    false,
                    Some((31, &[22, 25])),
                )
                .unwrap();
            let changed = eli.trace(1, question);
            assert_eq!(changed.sources, [22, 25, 31]);
            assert!(changed.lines.iter().all(|s| !s.contains(status)));
            // A second conversation and a different route have no such report.
            assert_eq!(
                late_notice(withdrawal_late).trace(1, question).title,
                CONTRAST
            );
            eli.changes.history.last_mut().unwrap().route[0] = CAST[3].into();
            let unrelated = eli.trace(1, question);
            assert!(unrelated.sources.is_empty());
            assert!(unrelated.lines.iter().all(|s| s.contains("same source")));
        }
    }

    #[test]
    fn generic_timing_questions_do_not_claim_unrelated_dialogue() {
        let mut s = Scene::group_story(1);
        for topic in ["handoff", "ownership", "possession"] {
            if topic != "handoff" {
                // Keep a real correction in history while another topic owns focus.
                s = late_notice(true);
                for (id, teller) in [(28, CAST[0]), (31, CAST[2])] {
                    let fact = if topic == "ownership" {
                        Owner(teller.into())
                    } else {
                        Holder(teller.into())
                    };
                    s.accounts.add(
                        ObjectClaim {
                            teller: teller.into(),
                            object: "map".into(),
                            fact,
                        },
                        Some(id),
                        false,
                    );
                }
                assert!(s.accounts.pair().is_some());
            }
            for group in [false, true] {
                for question in ["Which came first?", "Which happened first?"] {
                    assert!(s
                        .changes
                        .discuss(
                            &mut s.trail,
                            &mut s.accounts,
                            question,
                            true,
                            CAST[1],
                            CAST,
                            group,
                            None
                        )
                        .is_none());
                }
            }
        }
    }

    #[test]
    fn one_messenger_updates_a_single_report_without_inviting_a_rewrite() {
        let (mut bo, mut cleo) = bo_and_cleo_after_the_first_delivery();
        for (id, edit, request) in [
            (10, "Undo that correction.", TELL_CLEO),
            (16, REINSTATE, TELL_CLEO_AGAIN),
        ] {
            bo.audience(id, false);
            bo.say(edit, Some((id, &[id - 6])));
            let notice = bo.send_to(2, 0, request);
            for view in [&mut bo, &mut cleo] {
                view.message(2, 0, id + 3, request, &notice.lines[0])
                    .unwrap();
            }
        }
        for question in [
            "Which came first?",
            "The reinstatement came first.",
            "Which version stands now?",
        ] {
            let reply = cleo
                .changes
                .discuss(
                    &mut cleo.trail,
                    &mut cleo.accounts,
                    question,
                    true,
                    CAST[0],
                    CAST,
                    false,
                    Some((22, &[13, 19])),
                )
                .unwrap();
            assert_eq!(reply.title, REPORT);
            assert_eq!(reply.sources, [13, 19]);
            assert!(reply.lines.iter().all(|s| s.contains("latest report")
                && s.contains("reinstated")
                && !s.contains("Which happened first?")));
        }
        assert!(cleo.changes.orders.is_empty());
        assert_eq!(cleo.trace(0, FIRST).sources, [19]);
        assert!(cleo.send_to(0, 1, TELL_ELI).sources.is_empty());
        assert_eq!(cleo.send_to(0, 1, TELL_ELI_AGAIN).sources, [1]);
    }

    #[test]
    fn a_late_relay_does_not_erase_a_private_reinstatement() {
        let mut bo = Scene::group_story(2);
        let mut cleo = Scene::group_story(0);
        for (scene, who, start) in [(&mut bo, 2, 4), (&mut cleo, 0, 10)] {
            for (id, text, source) in [
                (start, EDIT, 1),
                (start + 3, "Undo that correction.", start),
            ] {
                scene
                    .changes
                    .heard(id, &BTreeSet::from([actor_id(who), "player".into()]));
                scene
                    .changes
                    .discuss(
                        &mut scene.trail,
                        &mut scene.accounts,
                        text,
                        true,
                        CAST[who],
                        CAST,
                        false,
                        Some((id, &[source])),
                    )
                    .unwrap();
            }
        }
        // Bo gives Cleo his version later. Cleo heard the player
        // directly in the meantime, without Bo being present.
        cleo.changes
            .heard(16, &BTreeSet::from(["cleo".into(), "player".into()]));
        cleo.changes
            .discuss(
                &mut cleo.trail,
                &mut cleo.accounts,
                REINSTATE,
                true,
                CAST[0],
                CAST,
                false,
                Some((16, &[13])),
            )
            .unwrap();
        let notice = bo.send_to(2, 0, TELL_CLEO);
        cleo.message(2, 0, 19, TELL_CLEO, &notice.lines[0]).unwrap();
        let response = cleo.trace(0, "Which came first?");
        assert_eq!(response.sources, [16, 19], "{response:?}");
        assert_eq!(response.title, CONTRAST);
    }

    #[test]
    fn firsthand_order_cannot_be_rewritten_by_a_timing_claim() {
        let (mut bo, _) = bo_and_cleo_after_the_first_delivery();
        bo.audience(10, false);
        bo.say("Undo that correction.", Some((10, &[4])));
        bo.audience(13, false);
        bo.say(REINSTATE, Some((13, &[10])));
        bo.say("The reinstatement came first.", Some((16, &[10, 13])));
        let known = bo.trace(2, "Which came first?");
        assert_eq!(known.sources, [10, 13]);
        assert!(known.lines.iter().all(|s| s.contains("reinstated")));
        assert!(bo.changes.orders.is_empty());
    }

    #[test]
    fn a_listener_who_missed_a_second_withdrawal_hears_fresh_news_not_a_self_delivery() {
        let (mut bo, mut cleo) = bo_and_cleo_after_the_first_delivery();
        let mut previous = 4;
        for id in [10, 19] {
            bo.audience(id, false);
            bo.say("Undo that correction.", Some((id, &[previous])));
            bo.audience(id + 3, false);
            bo.say(REINSTATE, Some((id + 3, &[id])));
            previous = id + 3;
            let notice = bo.send_to(2, 0, TELL_CLEO_AGAIN);
            for view in [&mut bo, &mut cleo] {
                view.message(2, 0, id + 6, TELL_CLEO_AGAIN, &notice.lines[0])
                    .unwrap();
            }
            assert_eq!(bo.trace(2, WHO_HEARD).sources, [id + 3, id + 6]);
            let heard = cleo.trace(0, WHO_HEARD);
            assert_eq!(heard.sources, [id + 6]);
            assert!(heard
                .lines
                .iter()
                .all(|line| !line.contains("on to Cleo Moss")));
        }
    }

    #[test]
    fn a_second_withdrawal_is_new_to_a_listener_who_missed_the_reinstatement() {
        let (mut bo, mut cleo) = bo_and_cleo_after_the_first_delivery();
        for (withdrawal, source) in [(10, 4), (22, 19)] {
            bo.audience(withdrawal, false);
            bo.say("Undo that correction.", Some((withdrawal, &[source])));
            let notice = bo.send_to(2, 0, TELL_CLEO);
            let received = withdrawal + 3;
            for view in [&mut bo, &mut cleo] {
                view.message(2, 0, received, TELL_CLEO, &notice.lines[0])
                    .unwrap();
            }
            assert_eq!(cleo.trace(0, WITHDRAWN).sources, [received]);
            let audience = cleo.trace(0, "Who heard that withdrawal?");
            assert_eq!(audience.sources, [received]);
            assert!(audience
                .lines
                .iter()
                .all(|s| !s.contains("on to Cleo Moss")));
            let forward = cleo.send_to(0, 1, TELL_ELI);
            assert_eq!(forward.sources, [1]);
            cleo.message(0, 1, received + 3, TELL_ELI, &forward.lines[0])
                .unwrap();
            assert!(cleo.send_to(0, 1, TELL_ELI).sources.is_empty());
            if withdrawal == 10 {
                bo.audience(19, false);
                bo.say(REINSTATE, Some((19, &[10])));
            }
        }
    }

    #[test]
    fn a_shared_reinstatement_does_not_turn_a_later_relay_into_a_self_delivery() {
        let mut bo = Scene::group_story(2);
        let mut cleo = Scene::group_story(0);
        for view in [&mut bo, &mut cleo] {
            for (id, words) in [(4, EDIT), (7, "Undo that correction."), (10, REINSTATE)] {
                view.changes.heard(
                    id,
                    &BTreeSet::from(["player".into(), "bo".into(), "cleo".into()]),
                );
                view.say(words, Some((id, &[id - 3])));
            }
        }
        for (id, words) in [(13, "Undo that correction."), (16, REINSTATE)] {
            bo.audience(id, false);
            bo.say(words, Some((id, &[id - 3])));
        }
        let notice = bo.send_to(2, 0, TELL_CLEO_AGAIN);
        for view in [&mut bo, &mut cleo] {
            view.message(2, 0, 19, TELL_CLEO_AGAIN, &notice.lines[0])
                .unwrap();
        }
        assert_eq!(bo.trace(2, WHO_HEARD).sources, [16, 19]);
        assert_eq!(cleo.trace(0, WHO_HEARD).sources, [19]);
        assert_eq!(cleo.trace(0, REINSTATED).sources, [19]);
        assert_eq!(
            cleo.trace(0, "Did you hear it firsthand?").sources,
            [10, 19]
        );
        assert_eq!(cleo.send_to(0, 1, TELL_ELI_AGAIN).sources, [1]);
    }

    #[test]
    fn a_current_status_question_leaves_an_earlier_audience_behind() {
        let (mut bo, _) = bo_and_cleo_after_the_first_delivery();
        bo.audience(10, false);
        bo.say("Undo that correction.", Some((10, &[4])));
        let first = "Who heard my first correction?";
        assert_eq!(bo.trace(2, first).sources, [4, 7]);
        assert_eq!(bo.trace(2, WITHDRAWN).sources, [10]);
        bo.audience(13, false);
        assert_eq!(bo.say(REINSTATE, Some((13, &[10]))).sources, [10]);
        assert_eq!(bo.trace(2, first).sources, [4, 7]);
        assert!(bo.send_to(2, 0, TELL_CLEO_AGAIN).sources.is_empty());
        assert_eq!(bo.trace(2, REINSTATED).sources, [13]);
        assert_eq!(bo.send_to(2, 0, TELL_CLEO_AGAIN).sources, [1]);
    }

    #[test]
    fn only_the_selected_withdrawal_can_be_reinstated_once() {
        let mut s = Scene::repeated();
        assert!(s.say(REINSTATE, None).sources.is_empty());
        s.say(FIRST, None);
        s.say(EDIT, Some((10, &[1])));
        assert!(s.say(REINSTATE, None).sources.is_empty());
        s.say("Undo that correction.", Some((13, &[10])));
        s.say(LAST, None);
        assert!(s.say(REINSTATE, None).sources.is_empty());
        s.say(FIRST, None);
        assert!(s.say(REINSTATE, Some((16, &[10]))).sources.is_empty());
        assert_eq!(s.say(FIRST, None).sources, [13]);
        assert_eq!(
            s.say("I reinstate my correction.", Some((19, &[13])))
                .sources,
            [13]
        );
        assert_eq!(s.say(REINSTATE, Some((20, &[19]))).sources, [19]);
        assert_eq!(s.say(FIRST, None).sources, [19]);
        assert_eq!(
            s.say("Undo that correction.", Some((22, &[19]))).sources,
            [19]
        );
        assert_eq!(
            s.say("I take back my withdrawal.", Some((25, &[22])))
                .sources,
            [22]
        );
        assert_eq!(s.say(RECALL, None).sources, [22, 25]);
        assert_eq!(s.say(LAST, None).sources, [7]);
    }

    #[test]
    fn withdrawing_one_of_two_accounts_from_the_same_messenger_preserves_the_other() {
        let (mut bo, mut cleo) = bo_and_cleo_after_the_first_delivery();
        let mut ada = Scene::group_story(3);
        ada.changes
            .heard(10, &BTreeSet::from(["ada".into(), "player".into()]));
        ada.changes
            .discuss(
                &mut ada.trail,
                &mut ada.accounts,
                "No, I meant me, not Eli.",
                true,
                CAST[3],
                CAST,
                false,
                Some((10, &[1])),
            )
            .unwrap();
        cleo.message(3, 0, 13, SEND, &ada.send_to(3, 0, SEND).lines[0])
            .unwrap();
        let mut eli = Scene::group_story(1);
        for (id, draft) in [(16, FORWARD), (19, "Tell Eli what Ada told you.")] {
            let account = cleo.send_to(0, 1, draft);
            for view in [&mut cleo, &mut eli] {
                view.message(0, 1, id, draft, &account.lines[1]).unwrap();
            }
        }
        bo.audience(22, false);
        bo.say("Undo that correction.", Some((22, &[4])));
        let notice = bo.send_to(2, 0, TELL_CLEO);
        cleo.message(2, 0, 25, TELL_CLEO, &notice.lines[0]).unwrap();
        assert!(cleo
            .send_to(0, 1, "Pass Ada’s withdrawal on to Eli.")
            .sources
            .is_empty());
        assert_eq!(eli.trace(1, "Who said what?").sources, [16, 19]);
        let forwarded = cleo.send_to(0, 1, TELL_ELI);
        assert_eq!(forwarded.sources, [1]);
        eli.message(0, 1, 28, TELL_ELI, &forwarded.lines[1])
            .unwrap();
        assert_eq!(eli.trace(1, WITHDRAWN).sources, [28]);
        let bo_version = eli.trace(1, "What did Bo tell you?");
        assert_eq!(bo_version.sources, [28]);
        assert!(bo_version
            .lines
            .iter()
            .all(|line| line.contains("withdrawn") && !line.contains("Ada West")));
        let ada_version = eli.trace(1, "What did Ada tell you?");
        assert_eq!(ada_version.sources, [19]);
        assert!(ada_version
            .lines
            .iter()
            .all(|line| !line.contains("withdrawn")));
        let both = eli.trace(1, "Who said what?");
        assert_eq!(both.title, CONTRAST);
        assert_eq!(both.sources, [19, 28]);

        bo.audience(31, false);
        assert_eq!(bo.say(REINSTATE, Some((31, &[22]))).sources, [22]);
        let again = bo.send_to(2, 0, TELL_CLEO_AGAIN);
        cleo.message(2, 0, 34, TELL_CLEO_AGAIN, &again.lines[0])
            .unwrap();
        assert!(cleo
            .send_to(0, 1, "Pass the reinstatement to Eli.")
            .sources
            .is_empty());
        let onward = cleo.send_to(0, 1, TELL_ELI_AGAIN);
        eli.message(0, 1, 37, TELL_ELI_AGAIN, &onward.lines[0])
            .unwrap();
        assert_eq!(eli.trace(1, "What did Ada tell you?").sources, [19]);
        assert_eq!(eli.trace(1, "What did Bo tell you?").sources, [37]);
        assert_eq!(eli.trace(1, "Who said what?").sources, [19, 37]);
    }
}
