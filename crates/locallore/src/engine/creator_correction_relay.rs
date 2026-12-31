//! A message is a new witnessed statement. Its only citation is the shared
//! original, never the conversation in which the sender learned the change.
use super::*;
use relay_language::Query;

fn name<'a>(label: &str, speaker: &'a str, names: &[&'a str]) -> Option<&'a str> {
    if label == "you" {
        return Some(speaker);
    }
    let mut found = names.iter().copied().filter(|n| {
        let full = normalized(n);
        full == label || full.split_whitespace().next() == Some(label)
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn unavailable() -> Option<AccountComparison> {
    response(
        REPORT,
        vec![],
        [
            "Let’s make sure we’re talking about the same handoff first. Who gave what to whom?"
                .into(),
            "I need a handoff we both heard about. Can you tell us the original story together?"
                .into(),
        ],
    )
}

fn about(entry: &Entry, listener: &str, who: &str) -> String {
    let (from, to) = transfer(entry);
    if who == "you" || who == listener {
        return entry.report.statement(listener);
    }
    let giver = if from == who {
        "they"
    } else {
        subject(from, listener)
    };
    let recipient = if to == who {
        "them"
    } else {
        target(to, listener)
    };
    format!("{giver} handed the {} to {recipient}", entry.report.object)
}

fn address() -> Option<AccountComparison> {
    response(
        REPORT,
        vec![],
        [
            "Who should I tell? I need their full name and a chance to speak to them here.".into(),
            "I haven’t passed anything on. Can you bring them here and tell me their full name?"
                .into(),
        ],
    )
}

// The sender is talking to someone else, so “you” would no longer identify
// the player. Render both the old and new clauses in the sender's voice.
fn party<'a>(who: &'a str, speaker: &str, recipient: &str, subject: bool) -> &'a str {
    match who {
        "you" => "our friend here",
        n if n == recipient => "you",
        n if n == speaker && subject => "I",
        n if n == speaker => "me",
        _ => who,
    }
}

fn clause(entry: &Entry, speaker: &str, recipient: &str) -> String {
    let (from, to) = transfer(entry);
    format!(
        "{} handed the {} to {}",
        party(from, speaker, recipient, true),
        entry.report.object,
        party(to, speaker, recipient, false)
    )
}

fn restored(origin: &Entry, sender: &str, recipient: &str, undo: bool) -> [String; 2] {
    let old = clause(origin, sender, recipient);
    let news = if undo {
        "I heard the correction was withdrawn."
    } else {
        "I heard another correction."
    };
    [
        format!("{recipient}, {news} We’re back to the account where {old}."),
        format!("{recipient}, {news} The original version is the one I have now, where {old}."),
    ]
}

fn introductions(origin: &Entry, sender: &str, recipient: &str, undo: bool) -> [String; 2] {
    let old = clause(origin, sender, recipient);
    let intro = if undo {
        "I heard the correction was withdrawn. The account now is"
    } else {
        "The correction I heard was"
    };
    [
        format!("{recipient}, remember the story that {old}? {intro} that "),
        format!("{recipient}, I know you heard that {old}. {intro} that "),
    ]
}

// Decode only the exact, engine-approved gameplay Lead. No search through
// anyone else's private receipts, free-form model text or transcript.
fn delivered(
    origin: &Entry,
    sender: &str,
    recipient: &str,
    names: &[&str],
    detail: &str,
) -> Option<(ObjectClaim, bool)> {
    let person = |words: &str, subject| {
        let mut matches = names
            .iter()
            .copied()
            .chain(["you"])
            .filter(|n| party(n, sender, recipient, subject) == words);
        let found = matches.next()?;
        matches.next().is_none().then(|| found.to_owned())
    };
    for undo in [false, true] {
        if restored(origin, sender, recipient, undo)
            .iter()
            .any(|line| line == detail)
        {
            return Some((origin.report.clone(), undo));
        }
    }
    let detail = detail.strip_suffix('.')?;
    for undo in [false, true] {
        for start in introductions(origin, sender, recipient, undo) {
            let Some(body) = detail.strip_prefix(&start) else {
                continue;
            };
            let (from, to) =
                body.split_once(&format!(" handed the {} to ", origin.report.object))?;
            let from = person(from, true)?;
            let to = person(to, false)?;
            if from == to {
                return None;
            }
            let mut report = origin.report.clone();
            report.fact = Transfer { from, to };
            return (report != origin.report).then_some((report, undo));
        }
    }
    None
}

impl Changes {
    fn current<'a>(&'a self, h: &Accounts) -> Option<&'a Revision> {
        let key = h.focus.as_ref().filter(|k| k.0 == "handoff")?;
        let versions = h.topics.get(key)?;
        self.history.iter().rev().find(|r| {
            versions
                .iter()
                .any(|v| v.source == r.amended.source && v.report == r.amended.report)
        })
    }

    fn recipient<'a>(
        &self,
        label: &str,
        speaker: &'a str,
        names: &[&'a str],
        group: &BTreeSet<String>,
    ) -> Option<&'a str> {
        let target = name(label, speaker, names)?;
        let members: Vec<_> = group
            .iter()
            .filter_map(|id| self.cast.get(id).map(String::as_str))
            .collect();
        (target != speaker
            && members.len() == 2
            && members.contains(&speaker)
            && members.contains(&target))
        .then_some(target)
    }

    pub(in super::super) fn relay(
        &self,
        trail: &Trail,
        h: &Accounts,
        sender: &str,
        names: &[&str],
        label: &str,
        group: &BTreeSet<String>,
    ) -> Option<AccountComparison> {
        // Desktop keeps a failed or duplicate request in the private
        // conversation. Give the same explanation there without sending.
        let delivery = group.len() == 2;
        if !delivery && group.len() != 1 {
            return address();
        }
        let Some(proposed) = name(label, sender, names) else {
            return address();
        };
        let mut pair = group.clone();
        if !delivery {
            if let Some((id, _)) = self.cast.iter().find(|(_, n)| n.as_str() == proposed) {
                pair.insert(id.clone());
            }
        }
        let group = &pair;
        let Some(to) = self.recipient(label, sender, names, group) else {
            return address();
        };
        let Some(rev) = self.current(h) else {
            return unavailable();
        };
        let original = self.original(&rev.prior);
        if !self.shared(original, group)
            || original.direct
            || trail.pending()
            || self.pending.is_some()
        {
            return unavailable();
        }
        if rev.deliveries.iter().any(|(_, who)| who == to)
            || rev.amended.via.as_deref() == Some(to)
            || self.shared(&rev.amended, group)
                && rev.request.is_none_or(|id| {
                    self.audiences
                        .get(&id)
                        .is_some_and(|seen| group.is_subset(seen))
                })
        {
            return response(REPORT,vec![],[
                format!("{to} has already heard that correction. I don’t know whether they believe it."),
                format!("{to} heard that version too. You could ask what they think of it."),
            ]);
        }
        if !delivery {
            return address();
        }
        let new = clause(&rev.amended, sender, to);
        let lines = if rev.amended.report == original.report {
            restored(original, sender, to, rev.retracted)
        } else {
            introductions(original, sender, to, rev.retracted).map(|start| format!("{start}{new}."))
        };
        let Some(source) = original.source else {
            return unavailable();
        };
        // A compound sentence can describe multiple passes under one ID.
        // Do not send ambiguous wording or a name that cannot round-trip.
        let origins = trail
            .items
            .values()
            .flatten()
            .flatten()
            .map(|e| self.original(e))
            .filter(|e| {
                e.source == Some(source) && clause(e, sender, to) == clause(original, sender, to)
            })
            .count();
        if origins != 1
            || !lines.iter().all(|line| {
                delivered(original, sender, to, names, line)
                    .is_some_and(|(r, undo)| r == rev.amended.report && undo == rev.retracted)
            })
        {
            return unavailable();
        }
        response(REPORT, vec![source], lines).or_else(unavailable)
    }

    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn receive(
        &mut self,
        trail: &mut Trail,
        h: &mut Accounts,
        sender: &str,
        names: &[&str],
        label: &str,
        id: u64,
        source: u64,
        detail: &str,
    ) -> Option<()> {
        let group = self.audiences.get(&id)?;
        let to = self.recipient(label, sender, names, group)?;
        let mut found = vec![];
        for (item, legs) in &trail.items {
            for (i, leg) in legs.iter().enumerate() {
                for (j, entry) in leg.iter().enumerate() {
                    let old = self.original(entry);
                    if old.source != Some(source) || old.direct || !self.shared(old, group) {
                        continue;
                    }
                    if let Some((report, undo)) = delivered(old, sender, to, names, detail) {
                        found.push((item.clone(), i, j, report, undo));
                    }
                }
            }
        }
        if found.len() != 1 {
            return None;
        }
        let (item, i, j, report, retracted) = found.pop()?;
        let leg = &mut trail.items.get_mut(&item)?[i];
        let prior = &leg[j];
        // The sender's own projection keeps the private amendment and its
        // original audience. A listener who missed it gets a new source.
        if let Some(rev) = self.history.iter_mut().rev().find(|r| {
            r.amended.source == prior.source
                && r.amended.report == report
                && prior.report == report
                && r.retracted == retracted
        }) {
            rev.deliveries.push((id, to.to_owned()));
        } else {
            let amended = Entry {
                report,
                source: Some(id),
                direct: false,
                via: Some(sender.to_owned()),
            };
            let prior = leg.remove(j);
            leg.push(amended.clone());
            self.history.push(Revision {
                prior,
                amended,
                retracted,
                request: None,
                chose_teller: false,
                deliveries: vec![],
            });
        }
        let key = ("handoff".to_owned(), item.clone());
        h.topics.insert(key.clone(), leg.clone());
        h.focus = Some(key);
        self.pointed = true;
        trail.selected = Some((item, i));
        Some(())
    }

    fn holdout(
        &mut self,
        h: &Accounts,
        listener: &str,
        who: &str,
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        let Some(entry) = h
            .latest()
            .filter(|e| matches!(e.report.fact, Transfer { .. }) && h.pair().is_none())
        else {
            return unknown();
        };
        let origin = self.original(entry).clone();
        let id = origin.source?;
        if origin.direct || !linked(replay, &[id]) {
            return unknown();
        }
        let old = about(&origin, listener, who);
        let lines=match who {
            "you"=>[format!("You still believe the first account, where {old}. I’ll keep that separate from what changed."),
                format!("You’re sticking with the original account that {old}. What convinced you?")],
            n if n==listener=>[format!("That’s what you think I believe. I remember the story that {old}, but I’m keeping an open mind."),
                format!("I remember the account where {old}. I haven’t said I’m sure of it.")],
            _=>[format!("You say {who} still believes the account where {old}. I’d ask them what convinced them."),
                format!("So as far as you know, {who} still trusts the story that {old}. Did they tell you why?")],
        };
        let reply = response(REPORT, vec![id], lines)?;
        if let Some((turn, _)) = replay {
            self.holdouts.push((origin, who.to_owned(), turn));
        }
        Some(reply)
    }

    pub(super) fn relay_question(
        &mut self,
        h: &Accounts,
        text: &str,
        listener: &str,
        names: &[&str],
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        let query = relay_language::parse(text)?;
        let rev = self.current(h);
        match query {
            Query::Relay(_) => None,
            Query::Still(person) => {
                let who = if person == "i" {
                    Some("you")
                } else {
                    name(&person, listener, names)
                };
                if let Some(who) = who {
                    self.holdout(h, listener, who, replay)
                } else {
                    response(
                        REPORT,
                        vec![],
                        [
                            "Who do you mean? I need their full name.".into(),
                            "Whose version are you asking about?".into(),
                        ],
                    )
                }
            }
            Query::Hold => response(
                REPORT,
                vec![],
                [
                    "I’ll keep that to myself.".into(),
                    "All right. I won’t pass it on.".into(),
                ],
            ),
            Query::Source => {
                let q = normalized(text);
                let specific = q.contains("correct") || q.contains("changed");
                if !specific && rev.is_none_or(|r| r.amended.via.is_none()) {
                    return None;
                }
                let Some(r) = rev else {
                    if !specific || questions::parse(text).is_some() {
                        return None;
                    }
                    return response(
                        REPORT,
                        vec![],
                        [
                            "I haven’t heard a correction to that handoff.".into(),
                            "I don’t know of a correction. What changed?".into(),
                        ],
                    );
                };
                if r.amended.via.is_none() && questions::parse(text).is_some() {
                    return None;
                }
                let detail = r.amended.report.statement(listener);
                let via = r.amended.via.as_deref();
                let lines = match via {
                    Some(sender) if sender != listener => {
                        let which = if r.retracted {
                            "the correction was withdrawn"
                        } else {
                            "you’d corrected the account"
                        };
                        [
                            format!(
                                "{sender} told me {which}. The version I heard is that {detail}."
                            ),
                            format!("I heard from {sender} that {which}. They told me {detail}."),
                        ]
                    }
                    Some(_) => [
                        format!(
                            "I passed the correction on. The account I gave was that {detail}."
                        ),
                        format!("I shared the correction that {detail}."),
                    ],
                    None => [
                        format!("You told me yourself that {detail}."),
                        format!("I heard it from you. You said {detail}."),
                    ],
                };
                response(REPORT, vec![r.amended.source?], lines)
            }
            Query::Old(person) => {
                let named = if person == "i" {
                    Some("you")
                } else {
                    name(&person, listener, names)
                };
                let Some(who) = named else {
                    return response(
                        REPORT,
                        vec![],
                        [
                            "Who do you mean? Can you give me their full name?".into(),
                            "Whose account are you asking about?".into(),
                        ],
                    );
                };
                if let Some(entry) = h
                    .latest()
                    .filter(|e| matches!(e.report.fact, Transfer { .. }) && h.pair().is_none())
                {
                    let origin = self.original(entry);
                    if let Some((_, _, id)) = self.holdouts.iter().rev().find(|(o, n, _)| {
                        n == who && o.source == origin.source && o.report == origin.report
                    }) {
                        let mut ids = vec![origin.source?, *id];
                        let old = about(origin, listener, who);
                        let lead = if who == "you" {
                            format!(
                                "You said you still believed the original account, where {old}."
                            )
                        } else if who == listener {
                            format!("You thought I trusted the account where {old}.")
                        } else {
                            format!("You said {who} still believed the account where {old}.")
                        };
                        let after = if who == "you" {
                            "Is that still how you see it?".to_owned()
                        } else if who == listener {
                            "I’m keeping an open mind.".to_owned()
                        } else if let Some((delivery, _)) =
                            rev.and_then(|r| r.deliveries.iter().find(|(_, n)| n == who))
                        {
                            ids.push(*delivery);
                            format!("I passed on the correction to {who}. I don’t know if they changed their mind.")
                        } else if let Some(update) = rev.filter(|r| {
                            self.listeners(&[r.amended.source.unwrap_or(0)])
                                .contains(&who)
                                && r.request
                                    .is_none_or(|id| self.listeners(&[id]).contains(&who))
                        }) {
                            ids.push(update.amended.source?);
                            "They heard the correction. I’d ask what they think now.".to_owned()
                        } else {
                            "I haven’t heard that from them directly.".to_owned()
                        };
                        return response(
                            REPORT,
                            ids,
                            [format!("{lead} {after}"), format!("{after} {lead}")],
                        );
                    }
                }
                if who == "you" {
                    return response(
                        REPORT,
                        vec![],
                        [
                            "I don’t know where you stand on that version.".into(),
                            "I don’t remember you telling me that. What do you think?".into(),
                        ],
                    );
                }
                let Some(r) = rev else {
                    if who == listener {
                        if let Some(old) = h.latest().filter(|e| {
                            matches!(e.report.fact, Transfer { .. }) && h.pair().is_none()
                        }) {
                            let line = old.account(listener);
                            return response(
                                REPORT,
                                vec![old.source?],
                                [
                                    format!("{line} That’s all I have to go on. What changed?"),
                                    format!("{line} Have you heard something different?"),
                                ],
                            );
                        }
                    }
                    return response(
                        REPORT,
                        vec![],
                        [
                            "Which account do you mean? I’m not sure where that stands.".into(),
                            "Which handoff are you asking about?".into(),
                        ],
                    );
                };
                let mut ids = vec![r.amended.source?];
                let now = r.amended.report.statement(listener);
                let lines = if who == listener {
                    [
                        format!("I heard the correction that {now}. I’m keeping an open mind."),
                        format!("Now I’ve heard that {now}. I wouldn’t swear to either version."),
                    ]
                } else if let Some((id, _)) =
                    r.deliveries.iter().rev().find(|(_, target)| target == who)
                {
                    ids.push(*id);
                    [format!("I passed the correction on to {who}. You’d have to ask which version they believe."),format!("I told {who} what changed. I don’t know if it changed their mind.")]
                } else if self.listeners(&ids).contains(&who)
                    && r.request
                        .is_none_or(|id| self.listeners(&[id]).contains(&who))
                {
                    [
                        format!(
                            "{who} heard the correction. I can’t say which version they believe."
                        ),
                        format!(
                            "{who} heard that version too. You could ask what they make of it."
                        ),
                    ]
                } else {
                    let last = self
                        .history
                        .iter()
                        .rev()
                        .filter(|v| {
                            v.amended.source < r.amended.source
                                && self.original(&v.prior).source == self.original(&r.prior).source
                                && self.original(&v.prior).report == self.original(&r.prior).report
                        })
                        .find_map(|v| {
                            v.deliveries
                                .iter()
                                .find(|(_, n)| n == who)
                                .map(|(id, _)| (*id, &v.amended))
                                .or_else(|| {
                                    let id = v.amended.source?;
                                    (self.listeners(&[id]).contains(&who)
                                        && v.request
                                            .is_none_or(|n| self.listeners(&[n]).contains(&who)))
                                    .then_some((id, &v.amended))
                                })
                        });
                    let original = self.original(&r.prior);
                    let (id, entry) = last.unwrap_or((original.source?, original));
                    if !self.listeners(&[id]).contains(&who) {
                        return response(
                            REPORT,
                            vec![],
                            [
                                format!("I don’t know which account {who} heard."),
                                format!("I’d ask {who} what they’ve heard."),
                            ],
                        );
                    }
                    ids.insert(0, id);
                    let before = about(entry, listener, who);
                    [format!("{who} heard that {before}. They missed your correction here. I don’t know what they believe."),format!("I know {who} heard the version where {before}. They missed the full correction here. You could ask them.")]
                };
                response(REPORT, ids, lines)
            }
        }
    }
}
