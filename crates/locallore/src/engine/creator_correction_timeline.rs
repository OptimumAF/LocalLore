//! A shared timeline is a report in its own right. Its listener gets the
//! shared original and this delivery, never the sender's private citations.
use super::*;

pub(super) struct Delivery {
    pub(super) id: u64,
    pub(super) original: Entry,
    pub(super) report: ObjectClaim,
    pub(super) kind: Amendment,
    pub(super) route: Vec<String>,
    pub(super) recipient: String,
}

pub(super) fn earlier(kind: Amendment) -> Option<&'static str> {
    match kind {
        Amendment::Withdrawal => Some("reinstatement"),
        Amendment::Reinstatement => Some("withdrawal"),
        Amendment::Correction => None,
    }
}

// Only a timeline command paired with the matching approved lead may
// introduce chronology. Ordinary notices never imply a date.
pub(super) fn decode(detail: &str, timeline: bool) -> Option<(&str, Option<Amendment>)> {
    if !timeline {
        return Some((detail, None));
    }
    for kind in [Amendment::Withdrawal, Amendment::Reinstatement] {
        let first = earlier(kind)?;
        if let Some(body) = detail.strip_suffix(&format!(" I was told the {first} came first.")) {
            return Some((body, Some(kind)));
        }
    }
    None
}

impl Delivery {
    pub(super) fn matches(&self, original: &Entry) -> bool {
        self.original.source == original.source && self.original.report == original.report
    }
    fn agrees(&self, rev: &Revision) -> bool {
        self.report == rev.amended.report
            && (self.kind == rev.kind
                || (rev.kind == Amendment::Correction && self.kind == Amendment::Reinstatement))
    }
    pub(super) fn attribution(&self) -> Option<String> {
        let (sender, via) = self.route.split_last()?;
        let first = earlier(self.kind)?;
        let mut line = format!("{sender} told me the {first} came first.");
        if !via.is_empty() {
            line.push_str(&format!(" They heard it from {}.", via.join(", via ")));
        }
        Some(line)
    }
}

impl Changes {
    pub(super) fn already_told(
        &self,
        rev: &Revision,
        sender: &str,
        to: &str,
        path: &[String],
    ) -> bool {
        let original = self.original(&rev.prior);
        self.timelines
            .iter()
            .rev()
            .find(|d| {
                d.matches(original)
                    && d.recipient == to
                    && d.route
                        .split_last()
                        .is_some_and(|(s, via)| s == sender && via == path)
            })
            .is_some_and(|d| d.kind == rev.kind && d.report == rev.amended.report)
    }

    fn received_timeline(&self, original: &Entry) -> Option<&Delivery> {
        self.timelines
            .iter()
            .rev()
            .find(|d| d.recipient == self.observer && d.matches(original))
    }

    pub(super) fn timeline_to_share(&self, h: &Accounts) -> Option<(&Revision, &[String])> {
        if let Some(rivals) = self.rival_timelines(h) {
            let selected = rivals.trusted()?;
            return Some((selected, &selected.route));
        }
        if let Some((_, turn, current)) = self.clarification(h) {
            if self
                .received_timeline(self.original(&current.prior))
                .is_some_and(|d| {
                    d.id > turn && (d.kind != current.kind || d.report != current.amended.report)
                })
            {
                return None;
            }
            return Some((current, &[]));
        }
        let current = self.current(h)?;
        let original = self.original(&current.prior);
        if self.direct_dates(h).is_some() {
            return Some((current, &[]));
        }
        let d = self.received_timeline(original)?;
        if let Some(known) = self.dated_notice(h, d) {
            return Some((known, &d.route));
        }
        if h.topics.get(h.focus.as_ref()?)?.len() != 1 {
            return None;
        }
        // A second messenger must credit the source that established
        // their current version. An agreeing route does not erase it.
        // A subsequent undated retelling cannot inherit that authority.
        let support = self.timelines.iter().find(|prior| {
            Some(prior.id) == current.amended.source
                && prior.recipient == self.observer
                && prior.matches(original)
        })?;
        d.agrees(current).then_some((current, &support.route))
    }

    pub(super) fn record_timeline(&mut self, leg: &mut [Entry], delivery: Delivery) {
        // Sent messages never change the sender’s private evidence. Preserve
        // firsthand changes and independent disputes on the receiving side.
        let sending = delivery.route.last() == Some(&self.observer);
        if sending && !self.shared_view {
            if let Some(rev) = self.history.iter_mut().rev().find(|rev| {
                rev.kind == delivery.kind
                    && rev.amended.report == delivery.report
                    && leg.iter().any(|entry| {
                        entry.source == rev.amended.source && entry.report == rev.amended.report
                    })
            }) {
                rev.deliveries
                    .push((delivery.id, delivery.recipient.clone()));
            }
        } else if (sending || self.observer == delivery.recipient) && leg.len() == 1 {
            // In the common view the speaker's private sources aren't
            // available. Their public delivery is itself a new statement.
            let prior = &leg[0];
            let replace = sending
                || self.revision(prior).is_none_or(|rev| {
                    !rev.route.is_empty()
                        && self
                            .timelines
                            .iter()
                            .find(|d| Some(d.id) == prior.source)
                            .map_or_else(
                                || {
                                    rev.kind != delivery.kind
                                        || rev.amended.report == delivery.report
                                },
                                |d| d.route == delivery.route,
                            )
                });
            if replace {
                let amended = Entry {
                    source: Some(delivery.id),
                    report: delivery.report.clone(),
                    via: delivery.route.last().cloned(),
                    direct: false,
                };
                let prior = std::mem::replace(&mut leg[0], amended.clone());
                self.history.push(Revision {
                    prior,
                    amended,
                    kind: delivery.kind,
                    request: None,
                    chose_teller: false,
                    route: delivery.route.clone(),
                    deliveries: vec![],
                });
            }
        }
        self.reconsider_timeline(&delivery);
        self.timelines.push(delivery);
    }

    pub(super) fn timeline_answer(
        &self,
        h: &Accounts,
        listener: &str,
        sources: Option<&[u64]>,
        source_only: bool,
    ) -> Option<AccountComparison> {
        if self.timelines.is_empty() {
            return None;
        }
        let current = self.current(h)?;
        let original = self.original(&current.prior);
        if self.shared_view && listener == self.observer {
            if let Some(sent) = self.timelines.iter().rev().find(|d| {
                Some(d.id) == current.amended.source
                    && d.route.last() == Some(&self.observer)
                    && d.matches(original)
            }) {
                let first = earlier(sent.kind)?;
                let to = &sent.recipient;
                let status = sent.kind.status()?;
                let detail = sent.report.statement(listener);
                return response(REPORT,vec![sent.id],[
                    format!("I told {to} the {first} came first. By that account, the correction was {status}. In that version, {detail}."),
                    format!("I told {to} the {first} came first. I said the correction was {status}. By that account, {detail}."),
                ]);
            }
        }
        if source_only && listener == self.observer {
            if let Some(history) = self.timeline_comparison(h) {
                return history.reply(listener, true);
            }
        }
        let d = self.received_timeline(original)?;
        // Never project this observer's private explanation as the words
        // of another speaker during audience-scoped replay.
        if listener != self.observer
            || self
                .clarification(h)
                .is_some_and(|(_, turn, _)| turn > d.id)
        {
            return None;
        }
        let id = current.amended.source?;
        if sources.is_some_and(|ids| !ids.contains(&id)) {
            return None;
        }
        if let Some(rivals) = self.rival_timelines(h) {
            return rivals.reply(listener, source_only);
        }
        if source_only {
            if let Some(answer) = self.matching_sources(h) {
                return Some(answer);
            }
        }
        let attribution = d.attribution()?;
        let status = d.kind.status()?;
        let detail = d.report.statement(listener);
        if !source_only {
            if id > d.id {
                return None;
            }
            if id != d.id && self.dated_notice(h, d).is_none() {
                let (mut ids, local, from) =
                    if let Some((ids, turn, latest)) = self.clarification(h) {
                        (vec![ids[0], ids[1], turn], latest, "you told me directly")
                    } else if let Some(ids) = self.direct_dates(h) {
                        (ids.to_vec(), current, "you told me directly")
                    } else if current.route.is_empty() {
                        (vec![id], current, "you told me directly")
                    } else {
                        (vec![id], current, "I heard earlier")
                    };
                if !d.agrees(local) {
                    ids.push(d.id);
                    let other = match local.kind.status() {
                        Some(previous) if previous != status => format!("it was {previous}"),
                        _ => local.amended.report.statement(listener),
                    };
                    return response(CONTRAST,ids,[
                        format!("{attribution} By that account, the correction was {status}. But {from} that {other}. Which account do you trust?"),
                        format!("{attribution} That means the correction was {status}, but {from} that {other}. Which version do you mean?"),
                    ]);
                }
                ids.push(d.id);
                return response(REPORT,ids,[
                    format!("{attribution} That fits what {from}. The correction was {status}. By that account, {detail}."),
                    format!("{attribution} That matches what {from}. The correction was {status}. In that version, {detail}."),
                ]);
            }
        }
        response(REPORT,vec![d.id],[
            format!("{attribution} By that account, the correction was {status}. I’m told {detail}."),
            format!("{attribution} I heard the correction was {status}. In that version, {detail}."),
        ])
    }
}
