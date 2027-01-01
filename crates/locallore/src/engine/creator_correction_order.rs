//! Arrival order only dates what this listener heard. Two messengers
//! can deliver the same exchange's updates in either order.
use super::*;
use relay_language::Query;

pub(super) fn question(text: &str) -> bool {
    matches!(
        relay_language::parse(text),
        Some(
            Query::TimelineSource
                | Query::ReopenTimelines
                | Query::TimelineFrom(_)
                | Query::TrustTimeline(_)
                | Query::Order
                | Query::CurrentVersion
                | Query::WithdrawalFirst
                | Query::ReinstatementFirst
        )
    )
}

struct Notices<'a> {
    first: &'a Revision,
    last: &'a Revision,
    ids: [u64; 2],
    separate: bool,
}

impl Notices<'_> {
    fn shared_source(&self) -> bool {
        self.first.route.is_empty()
            || self.last.route.is_empty()
            || self.first.route.first() == self.last.route.first()
    }

    fn heard(&self) -> String {
        fn via(r: &Revision) -> &str {
            r.route.last().map_or("you", String::as_str)
        }
        format!(
            "I heard about the {} first from {}, then the {} from {}.",
            self.first.kind.noun(),
            via(self.first),
            self.last.kind.noun(),
            via(self.last)
        )
    }

    fn result(&self, earlier: Amendment, listener: &str) -> String {
        let latest = if self.first.kind == earlier {
            self.last
        } else {
            self.first
        };
        let status = latest.kind.status().expect("paired notices");
        let account = latest.amended.report.statement(listener);
        format!("That leaves the correction {status}. By that account, {account}.")
    }

    fn recall(
        &self,
        listener: &str,
        (turn, earlier): (u64, Amendment),
    ) -> Option<AccountComparison> {
        let heard = self.heard();
        let change = earlier.noun();
        let result = self.result(earlier, listener);
        response(
            REPORT,
            vec![self.ids[0], self.ids[1], turn],
            [
                format!("{heard} You said the {change} came first. {result}"),
                format!("You told me the {change} came first. {result} {heard}"),
            ],
        )
    }
}

impl Changes {
    fn notices<'a>(&'a self, h: &Accounts) -> Option<Notices<'a>> {
        let key = h.focus.as_ref().filter(|k| k.0 == "handoff")?;
        let entries = h.topics.get(key)?;
        // Refuse to date an arbitrary pair in a larger dispute. Even
        // transfers reported together must share the exact same origin.
        let (a, b) = match entries.as_slice() {
            [a, b] => (self.revision(a)?, self.revision(b)?),
            [b] => {
                let last = self.revision(b)?;
                (self.revision(&last.prior)?, last)
            }
            _ => return None,
        };
        let old = self.original(&a.prior);
        let other = self.original(&b.prior);
        if old.source != other.source
            || old.report != other.report
            || a.kind.status().is_none()
            || b.kind.status().is_none()
            || a.kind == b.kind
        {
            return None;
        }
        let (first, last) = if a.amended.source < b.amended.source {
            (a, b)
        } else {
            (b, a)
        };
        let ids = [first.amended.source?, last.amended.source?];
        (ids[0] != ids[1]).then_some(Notices {
            first,
            last,
            ids,
            separate: entries.len() == 2,
        })
    }

    // An outgoing timeline must identify the same two live notices the
    // player dated. Never infer a date from neighboring event IDs.
    pub(super) fn clarification(&self, h: &Accounts) -> Option<([u64; 2], u64, &Revision)> {
        let pair = self
            .notices(h)
            .filter(|p| p.separate && p.shared_source())?;
        let &(turn, earlier) = self.orders.get(&pair.ids)?;
        let current = if pair.first.kind == earlier {
            pair.last
        } else {
            pair.first
        };
        Some((pair.ids, turn, current))
    }

    // The listener heard the very same two changes but did not know
    // their order. A dated relay can explain that pair without replacing
    // either witness or overriding an independent private clarification.
    pub(super) fn dated_notice(&self, h: &Accounts, d: &timeline::Delivery) -> Option<&Revision> {
        let p = self.notices(h)?;
        if !p.separate
            || !p.shared_source()
            || p.first.route.is_empty()
            || p.last.route.is_empty()
            || self.orders.contains_key(&p.ids)
            || d.id <= p.ids[1]
        {
            return None;
        }
        [p.first, p.last]
            .into_iter()
            .find(|r| r.kind == d.kind && r.amended.report == d.report)
    }

    pub(super) fn direct_dates(&self, h: &Accounts) -> Option<[u64; 2]> {
        let pair = self.notices(h)?;
        (pair.first.route.is_empty() && pair.last.route.is_empty()).then_some(pair.ids)
    }

    pub(super) fn ordered_summary(
        &self,
        h: &Accounts,
        listener: &str,
        sources: Option<&[u64]>,
    ) -> Option<AccountComparison> {
        if self.orders.is_empty() {
            return None;
        }
        let pair = self
            .notices(h)
            .filter(|p| p.separate && p.shared_source())?;
        if sources.is_some_and(|ids| ids.len() != 2 || !pair.ids.iter().all(|id| ids.contains(id)))
        {
            return None;
        }
        pair.recall(listener, *self.orders.get(&pair.ids)?)
    }

    pub(super) fn superseded(&self, h: &Accounts, rev: &Revision) -> bool {
        self.notices(h)
            .filter(|p| p.separate && p.shared_source())
            .is_some_and(|p| {
                self.orders
                    .get(&p.ids)
                    .is_some_and(|(_, earlier)| *earlier == rev.kind)
            })
    }

    pub(super) fn order_answer(
        &mut self,
        h: &Accounts,
        listener: &str,
        query: &Query,
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        let Some(pair) = self.notices(h) else {
            let Some([entry]) = h
                .focus
                .as_ref()
                .filter(|k| k.0 == "handoff")
                .and_then(|k| h.topics.get(k))
                .map(Vec::as_slice)
            else {
                return unknown();
            };
            let Some(rev) = self.revision(entry) else {
                return unknown();
            };
            let change = rev.kind.noun();
            let detail = entry.report.statement(listener);
            return response(REPORT, vec![entry.source?], [
                format!("I only know about the {change}. The account I have is that {detail}."),
                format!("I’ve heard about the {change}. I’m told {detail}. Was there another change?"),
            ]);
        };
        let ids = pair.ids;
        if pair.first.route.is_empty() && pair.last.route.is_empty() {
            let result = pair.result(pair.first.kind, listener);
            let first = pair.first.kind.noun();
            let last = pair.last.kind.noun();
            return response(
                REPORT,
                ids.to_vec(),
                [
                    format!("You told me about the {first} first, then the {last}. {result}"),
                    format!("I heard both from you. The {first} came before the {last}. {result}"),
                ],
            );
        }
        let heard = pair.heard();
        if !pair.shared_source() {
            return response(REPORT, vec![], [
                "I can’t tell whether those updates came from the same source. Who told each of them?".into(),
                "I’m not sure those accounts go back to the same source. Who passed each one along?".into(),
            ]);
        }
        // A single live account has already been updated along its own
        // path. The prior report is history, not a second relay option.
        if !pair.separate {
            let status = pair.last.kind.status()?;
            let detail = pair.last.amended.report.statement(listener);
            return response(REPORT, ids.to_vec(), [
                format!("{heard} I can’t date the changes themselves. The latest report says the correction was {status}. By that account, {detail}."),
                format!("{heard} That’s the order I heard them in. The latest report says the correction was {status}. By that account, {detail}."),
            ]);
        }
        let earlier = match query {
            Query::WithdrawalFirst => Amendment::Withdrawal,
            Query::ReinstatementFirst => Amendment::Reinstatement,
            _ => {
                if let Some(&report) = self.orders.get(&ids) {
                    return pair.recall(listener, report);
                }
                let answers = [
                    format!("{heard} I don’t know when each happened. Which happened first?"),
                    format!("{heard} That’s just the order I heard them in. Which happened first?"),
                ];
                return response(CONTRAST, ids.to_vec(), answers);
            }
        };
        let result = pair.result(earlier, listener);
        let change = earlier.noun();
        let answer = response(
            REPORT,
            ids.to_vec(),
            [
                format!("So the {change} came first. {result}"),
                format!("You’re saying the {change} came first. {result}"),
            ],
        )?;
        // Only a saved, private clarification citing exactly this pair
        // can persist. It changes neither testimony nor custody.
        if let Some((id, _)) = replay.filter(|_| linked(replay, &ids)) {
            self.orders.insert(ids, (id, earlier));
        }
        Some(answer)
    }
}
