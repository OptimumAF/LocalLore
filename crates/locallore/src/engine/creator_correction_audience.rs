//! A retelling's listeners need not be the listeners of the amendment.
//! Only use entries already projected for everyone in this conversation.
use super::*;
use questions::{Handoff, Query, Revision as Which};

fn not_heard() -> Option<AccountComparison> {
    response(
        REPORT,
        vec![],
        [
            "I can’t place that correction. Which handoff do you mean?".into(),
            "I don’t have a correction I can point to here. Which exchange was it?".into(),
        ],
    )
}

fn same(a: &Entry, b: &Entry) -> bool {
    a.source == b.source && a.report == b.report
}

impl Changes {
    // Source alone is not unique. One sentence may report two transfers.
    pub(super) fn original<'a>(&'a self, mut entry: &'a Entry) -> &'a Entry {
        for edit in self.history.iter().rev() {
            if same(&edit.amended, entry) {
                entry = &edit.prior;
            }
        }
        entry
    }

    pub(super) fn listeners(&self, ids: &[u64]) -> Vec<&str> {
        self.cast
            .iter()
            .filter(|(id, _)| {
                ids.iter().all(|source| {
                    self.audiences
                        .get(source)
                        .is_some_and(|heard| heard.contains(*id))
                })
            })
            .map(|(_, name)| name.as_str())
            .collect()
    }

    pub(super) fn audience_reply(
        &mut self,
        query: Query,
        trail: &mut Trail,
        h: &mut Accounts,
        listener: &str,
        names: &[&str],
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        let focus = h
            .focus
            .as_ref()
            .filter(|k| k.0 == "handoff")
            .map(|k| k.1.as_str());
        let Some(item) = query.item.as_deref().or(focus) else {
            return not_heard();
        };
        let Some(legs) = trail.items.get(item) else {
            return not_heard();
        };
        let teller = query.teller.as_deref().and_then(|who| match who {
            "me" => Some("you"),
            _ => named_teller(who, listener, names),
        });
        if query.teller.is_some() && teller.is_none() {
            return not_heard();
        }
        let implicit = query.item.is_none()
            && query.handoff.is_none()
            && query.teller.is_none()
            && matches!(query.revision, Which::Latest);
        let group = self.replay_scope(replay);
        let mut visible = legs.iter().enumerate().filter_map(|(i, leg)| {
            leg.iter()
                .any(|entry| self.version_for(entry, group).is_some())
                .then_some(i)
        });
        let index = match query.handoff {
            Some(Handoff::Index(i)) => visible.nth(i),
            Some(Handoff::Last) => visible.next_back(),
            None if implicit && self.pointed => trail
                .selected
                .as_ref()
                .filter(|(k, _)| k == item)
                .map(|(_, i)| *i),
            None => None,
        };
        if query.handoff.is_some() && index.is_none() {
            return not_heard();
        }
        let origins: Vec<_> = index
            .and_then(|i| legs.get(i))
            .into_iter()
            .flatten()
            .map(|a| self.original(a))
            .collect();
        let mut matches = self.history.iter().enumerate().filter(|(_, rev)| {
            rev.amended.report.object == item
                && group.is_none_or(|people| self.shared(&rev.amended, people))
                && teller.is_none_or(|who| rev.amended.report.teller == who)
                && (index.is_none() || origins.iter().any(|a| same(a, self.original(&rev.prior))))
        });
        let found = match query.revision {
            Which::Latest if implicit && self.hearing.is_some() => {
                matches.find(|(i, _)| Some(*i) == self.hearing)
            }
            Which::Latest | Which::Newest => matches.next_back(),
            Which::Previous => matches.rev().nth(1),
            Which::Index(n) => matches.nth(n),
        };
        let Some((number, rev)) = found else {
            // The speaker may know the original words and no amendment at all.
            if query.original {
                let entries: Vec<_> = index
                    .or_else(|| {
                        trail
                            .selected
                            .as_ref()
                            .filter(|(k, _)| k == item)
                            .map(|(_, i)| *i)
                    })
                    .and_then(|i| legs.get(i))
                    .into_iter()
                    .flatten()
                    .filter(|a| !a.direct && teller.is_none_or(|t| a.report.teller == t))
                    .collect();
                if let [entry] = entries.as_slice() {
                    return self.describe(
                        &query,
                        listener,
                        names,
                        vec![self.original(entry).source?],
                        "your original account",
                        false,
                    );
                }
            }
            return not_heard();
        };
        let (links, what) = if query.original {
            (
                vec![self.original(&rev.prior).source?],
                "your original account",
            )
        } else {
            // If the edit needed clarification, only listeners of both parts
            // heard which pass the change actually referred to.
            let mut ids: Vec<_> = rev.request.into_iter().collect();
            ids.push(rev.amended.source?);
            (
                ids,
                if rev.retracted {
                    "you take that correction back"
                } else {
                    "your correction"
                },
            )
        };
        let mut links = links;
        let mut relay = None;
        if !query.original {
            let requested = query
                .person
                .as_deref()
                .and_then(|p| account_language::person(p, listener, names));
            let direct = links.len();
            let mut later = Vec::new();
            for (id, to) in &rev.deliveries {
                if requested.is_none_or(|n| n == to) && !later.contains(&to.as_str()) {
                    links.push(*id);
                    later.push(to.as_str());
                }
            }
            if let Some(via) = rev.amended.via.as_deref() {
                let recipients = self.listeners(&links[..direct]);
                let to = recipients.iter().find(|&&n| n != via)?;
                let detail = if via == listener {
                    format!("I passed it on to {to}.")
                } else if rev.route.len() > 1 {
                    rev.path(listener)
                } else {
                    format!("{via} passed the correction on to me.")
                };
                let limit = if !later.is_empty() {
                    format!("I passed it on to {} afterward.", later.join(", "))
                } else if requested
                    .is_some_and(|p| !recipients.contains(&p) && !rev.route.iter().any(|n| n == p))
                {
                    "I don’t know if they heard it elsewhere.".to_owned()
                } else if rev.amended.report == rev.prior.report
                    && rev.prior.via.is_none()
                    && self.history.iter().any(|r| same(&r.amended, &rev.prior))
                {
                    links.insert(0, rev.prior.source?);
                    "You’d already told me the same thing.".to_owned()
                } else {
                    "That was a separate conversation.".to_owned()
                };
                relay = Some([format!("{detail} {limit}"), format!("{limit} {detail}")]);
            } else if !later.is_empty() {
                let later = later.join(", ");
                let first = self
                    .listeners(&links[..direct])
                    .into_iter()
                    .filter(|&p| p != listener)
                    .collect::<Vec<_>>();
                let heard = if first.is_empty() {
                    "Only I".to_owned()
                } else {
                    format!("{} and I", first.join(", "))
                };
                relay = Some([
                    format!("{heard} heard {what}. I passed it on to {later} later."),
                    format!("{heard} heard {what} at the time. I told {later} afterward."),
                ]);
            }
        }
        if !linked(replay, &links) {
            self.hearing = None;
            return not_heard();
        }
        let reply = if let Some(lines) = relay {
            response(REPORT, links, lines)?
        } else {
            self.describe(&query, listener, names, links, what, rev.chose_teller)?
        };
        let original = self.original(&rev.prior);
        if let Some((i, leg)) = legs
            .iter()
            .enumerate()
            .find(|(_, leg)| leg.iter().any(|entry| same(self.original(entry), original)))
        {
            let key = ("handoff".to_owned(), item.to_owned());
            h.topics.insert(key.clone(), leg.clone());
            trail.selected = Some((item.to_owned(), i));
            h.focus = Some(key);
            self.pointed = true;
        }
        self.hearing = Some(number);
        Some(reply)
    }

    fn describe(
        &self,
        query: &Query,
        listener: &str,
        names: &[&str],
        links: Vec<u64>,
        what: &str,
        chose_teller: bool,
    ) -> Option<AccountComparison> {
        let heard = self.listeners(&links);
        if !heard.contains(&listener) {
            return not_heard();
        }
        // The player can finish an ambiguous group correction in private.
        // Separate people who heard the request from those who heard the answer.
        let partial: Vec<_> = if links.len() == 2 {
            self.listeners(&links[..1])
                .into_iter()
                .filter(|n| !heard.contains(n))
                .collect()
        } else {
            Vec::new()
        };
        let detail = if chose_teller {
            "whose account you meant"
        } else {
            "which handoff you meant"
        };
        let lines = if let Some(person) = query.person.as_deref() {
            let Some(name) = account_language::person(person, listener, names) else {
                return response(
                    REPORT,
                    vec![],
                    [
                        "Who do you mean? Can you give me their full name?".into(),
                        "I’m not sure who you mean. What’s their name?".into(),
                    ],
                );
            };
            if name == listener {
                [
                    format!("Yes, I heard {what}."),
                    format!("Yes. I was listening when you said that. I heard {what}."),
                ]
            } else if partial.contains(&name) {
                [
                    format!("{name} heard you start the correction, but missed {detail}."),
                    format!(
                        "{name} heard the first part. You told me {detail} later, without them."
                    ),
                ]
            } else if heard.contains(&name) {
                [
                    format!("Yes. {name} and I both heard {what}."),
                    format!("Yes, {name} was with me when I heard {what}."),
                ]
            } else {
                [
                    format!(
                        "{name} wasn’t in that conversation. I don’t know what they heard later."
                    ),
                    format!("I heard {what}, but {name} wasn’t with us then."),
                ]
            }
        } else {
            let others: Vec<_> = heard.into_iter().filter(|&n| n != listener).collect();
            match others.as_slice() {
                [] if !partial.is_empty() => {
                    let part = partial.join(", ");
                    [
                        format!("Only I heard the whole correction. {part} heard the first part."),
                        format!("{part} heard you start the correction. Only I heard {detail}."),
                    ]
                }
                [] if query.else_only => [
                    format!("No one else. I heard {what} in private."),
                    format!("No one else was with us when I heard {what}."),
                ],
                [one] if query.else_only => [
                    format!("{one} heard {what} too."),
                    format!("{one} was with me when I heard {what}."),
                ],
                [] => [
                    format!("Just me. I heard {what} in private."),
                    format!("It was just you and me when I heard {what}."),
                ],
                [one] => [
                    format!("{one} and I both heard {what}."),
                    format!("I heard {what}. {one} heard it too."),
                ],
                _ => {
                    let list = others.join(", ");
                    [
                        format!("{list} and I heard {what}."),
                        format!("I heard {what}, along with {list}."),
                    ]
                }
            }
        };
        response(REPORT, links.clone(), lines).or_else(|| {
            response(
                REPORT,
                links,
                [
                    format!("I heard {what}. Can you ask me about one person at a time?"),
                    format!("I heard {what}. Whose name did you have in mind?"),
                ],
            )
        })
    }
}
