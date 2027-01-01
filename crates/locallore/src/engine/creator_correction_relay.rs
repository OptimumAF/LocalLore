//! A message is a new witnessed statement. Its only citation is the shared
//! original, never the conversation in which the sender learned the change.
use super::*;
use relay_language::Query;

// A change of mind belongs to one person's account of one specific handoff.
// Keep the version they endorsed so a later edit cannot move that endorsement.
pub(super) struct BeliefReport {
    original: Entry,
    person: String,
    turn: u64,
    corrected: Option<Entry>,
}

pub(super) fn name<'a>(label: &str, speaker: &'a str, names: &[&'a str]) -> Option<&'a str> {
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

fn restored(origin: &Entry, sender: &str, recipient: &str, kind: Amendment) -> [String; 2] {
    let old = clause(origin, sender, recipient);
    let news = match kind {
        Amendment::Withdrawal => "I heard the correction was withdrawn.",
        Amendment::Reinstatement => "I heard the correction was reinstated.",
        Amendment::Correction => "I heard another correction.",
    };
    [
        format!("{recipient}, {news} We’re back to the account where {old}."),
        format!("{recipient}, {news} The original version is the one I have now, where {old}."),
    ]
}

fn introductions(origin: &Entry, sender: &str, recipient: &str, kind: Amendment) -> [String; 2] {
    let old = clause(origin, sender, recipient);
    let intro = match kind {
        Amendment::Withdrawal => "I heard the correction was withdrawn. The account now is",
        Amendment::Reinstatement => "I heard the correction was reinstated. The account now is",
        Amendment::Correction => "The correction I heard was",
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
) -> Option<(ObjectClaim, Amendment)> {
    let person = |words: &str, subject| {
        let mut matches = names
            .iter()
            .copied()
            .chain(["you"])
            .filter(|n| party(n, sender, recipient, subject) == words);
        let found = matches.next()?;
        matches.next().is_none().then(|| found.to_owned())
    };
    for kind in Amendment::ALL {
        if restored(origin, sender, recipient, kind)
            .iter()
            .any(|line| line == detail)
        {
            return Some((origin.report.clone(), kind));
        }
    }
    let detail = detail.strip_suffix('.')?;
    for kind in Amendment::ALL {
        for start in introductions(origin, sender, recipient, kind) {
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
            return (report != origin.report).then_some((report, kind));
        }
    }
    None
}

// Ordinary messages still carry only the correction. An explicit “tell
// Eli what Bo told you” also authorizes naming the source. The message
// itself is the recipient’s entire evidence for the earlier links.
fn read_route<'a>(
    detail: &'a str,
    sender: &str,
    to: &str,
    names: &[&str],
) -> Option<(&'a str, Vec<String>)> {
    let Some((body, path)) = detail.rsplit_once(" I heard this from ") else {
        return Some((detail, vec![]));
    };
    let mut route = vec![];
    for part in path.strip_suffix('.')?.split(", via ") {
        if part == sender
            || part == to
            || route.iter().any(|n| n == part)
            || names.iter().filter(|n| **n == part).count() != 1
        {
            return None;
        }
        route.push(part.to_owned());
    }
    Some((body, route))
}

// A general relay can carry any current version. Naming a withdrawal or
// reinstatement asks for that exact kind of message, never creates one.
fn request(draft: &str) -> Option<(String, Option<String>, Option<Amendment>)> {
    match relay_language::parse(draft)? {
        Query::Relay(to) | Query::PassTimeline(to) => Some((to, None, None)),
        Query::Forward { from, to } => Some((to, Some(from), None)),
        Query::PassWithdrawal { from, to } => Some((to, from, Some(Amendment::Withdrawal))),
        Query::PassReinstatement { from, to } => Some((to, from, Some(Amendment::Reinstatement))),
        _ => None,
    }
}

impl Revision {
    pub(super) fn path(&self, listener: &str) -> String {
        match self.route.split_last() {
            None => "You told me directly.".to_owned(),
            Some((last, _)) if last == listener => "I passed the correction on.".to_owned(),
            Some((last, [])) => format!("{last} told me."),
            Some((last, prior)) => format!("{last} told me it came from {}.", prior.join(", via ")),
        }
    }
    // Describe the statement actually heard, including any named upstream
    // messenger. Neither the handoff nor the earlier conversation was seen.
    fn retelling(&self, listener: &str) -> String {
        let detail = self.amended.report.statement(listener);
        if let Some(status) = self.kind.status() {
            return format!(
                "{} That correction was {status}. The account now is that {detail}.",
                self.path(listener)
            );
        }
        match self.route.as_slice() {
            [] => format!("You told me directly that {detail}."),
            [sender] if sender != listener => format!("{sender} told me that {detail}."),
            _ => format!("{} In that version, {detail}.", self.path(listener)),
        }
    }
}

impl Changes {
    // A matching retelling adds a source. It doesn't erase hearing the
    // edit directly, even if more than one messenger repeats it. Stop at
    // a different version, including a retraction with the same wording.
    pub(super) fn direct_confirmation(&self, r: &Revision) -> Option<u64> {
        let mut prior = &r.prior;
        for earlier in self.history.iter().rev() {
            if earlier.amended.source != prior.source || earlier.amended.report != prior.report {
                continue;
            }
            if earlier.amended.report != r.amended.report || earlier.kind != r.kind {
                return None;
            }
            if earlier.amended.via.is_none() {
                return earlier.amended.source;
            }
            prior = &earlier.prior;
        }
        None
    }

    pub(super) fn current<'a>(&'a self, h: &Accounts) -> Option<&'a Revision> {
        let key = h.focus.as_ref().filter(|k| k.0 == "handoff")?;
        let versions = h.topics.get(key)?;
        self.history.iter().rev().find(|r| {
            versions
                .iter()
                .any(|v| v.source == r.amended.source && v.report == r.amended.report)
        })
    }

    // Only compare rival amendments of one and the same original
    // exchange. The same object can have more than one disputed handoff.
    fn rivals<'a>(&'a self, h: &Accounts) -> Option<[&'a Revision; 2]> {
        let [a, b] = h.pair()?.0;
        let first = self.revision(a)?;
        let second = self.revision(b)?;
        let old = self.original(&first.prior);
        let other = self.original(&second.prior);
        (old.source == other.source && old.report == other.report).then_some([first, second])
    }

    fn compare_routes(
        &self,
        h: &Accounts,
        listener: &str,
        query: &Query,
    ) -> Option<AccountComparison> {
        let [a, b] = self.rivals(h)?;
        let ids = vec![a.amended.source?, b.amended.source?];
        let summary = format!("{} {}", a.retelling(listener), b.retelling(listener));
        let end = match query {
            Query::Confidence => [
                "I can’t verify the handoff.",
                "I can’t say which account is true.",
            ],
            Query::Origin => [
                "I can’t trace it any further.",
                "That’s as far back as I can trace it.",
            ],
            _ => [
                "Which account do you trust?",
                "I can’t say which version is right.",
            ],
        };
        response(CONTRAST, ids.clone(), end.map(|q| format!("{summary} {q}")))
            .or_else(|| {
                response(
                    CONTRAST,
                    ids,
                    [
                        format!(
                            "{} {} Which version should we look at?",
                            a.path(listener),
                            b.path(listener)
                        ),
                        format!(
                            "{} {} Whose version do you want to hear?",
                            a.path(listener),
                            b.path(listener)
                        ),
                    ],
                )
            })
            .or_else(unknown)
    }

    fn via(
        &self,
        h: &Accounts,
        listener: &str,
        names: &[&str],
        label: &str,
    ) -> Option<AccountComparison> {
        let who = if label == "you" {
            "you"
        } else {
            let Some(person) = name(label, listener, names) else {
                return response(
                    REPORT,
                    vec![],
                    [
                        "Who do you mean? Can you give me their full name?".into(),
                        "Which person do you mean? What’s their full name?".into(),
                    ],
                );
            };
            person
        };
        let versions = h.topics.get(h.focus.as_ref()?)?;
        let mut matching = versions.iter().filter_map(|entry| {
            let rev = self.revision(entry)?;
            if who == "you" {
                if rev.route.is_empty() {
                    return Some(rev);
                }
                let direct = self.direct_confirmation(rev)?;
                return self
                    .history
                    .iter()
                    .find(|r| r.amended.source == Some(direct));
            }
            rev.route.iter().any(|n| n == who).then_some(rev)
        });
        let Some(r) = matching.next() else {
            return response(
                REPORT,
                vec![],
                [
                    "I can’t link the current correction to that person. Who passed it on?".into(),
                    "I can’t trace that correction to that source. Who told whom?".into(),
                ],
            );
        };
        if matching.next().is_some() {
            return self
                .compare_routes(h, listener, &Query::Versions)
                .or_else(unknown);
        }
        let summary = r.retelling(listener);
        let ids = vec![r.amended.source?];
        response(
            REPORT,
            ids.clone(),
            [summary.clone(), format!("{summary} That’s what I heard.")],
        )
        .or_else(|| {
            response(
                REPORT,
                ids,
                [
                    r.path(listener),
                    format!("{} That’s as far back as I can trace it.", r.path(listener)),
                ],
            )
        })
        .or_else(unknown)
    }

    // Explicit recency wins over an older handoff brought back into focus.
    // Ask privately instead of delivering the wrong version to a new listener.
    pub(in super::super) fn check_recent(
        &self,
        h: &Accounts,
        draft: &str,
        recent_topic: bool,
    ) -> Option<AccountComparison> {
        // After an unrelated conversation, ask which handoff instead of
        // sending the last reinstatement to somebody by mistake.
        if !recent_topic
            && (matches!(
                relay_language::parse(draft),
                Some(Query::PassReinstatement { .. } | Query::PassTimeline(_))
            ) || self
                .current(h)
                .is_some_and(|r| r.kind == Amendment::Reinstatement))
        {
            return unknown();
        }
        if !draft
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case("just"))
        {
            return None;
        }
        if let Some(current) = self.current(h) {
            if self
                .history
                .last()
                .is_some_and(|last| std::ptr::eq(last, current))
                && current.amended.via.is_none()
            {
                return None;
            }
            return response(
                REPORT,
                vec![],
                [
                    "I haven’t passed that on. Which handoff did you just correct?".into(),
                    "Before I tell anyone, which handoff did you mean?".into(),
                ],
            );
        }
        None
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
        draft: &str,
        group: &BTreeSet<String>,
    ) -> Option<AccountComparison> {
        let (label, from, requested) = request(draft)?;
        let label = label.as_str();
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
        let Some(mut rev) = self.current(h) else {
            return unavailable();
        };
        let timeline = matches!(relay_language::parse(draft), Some(Query::PassTimeline(_)));
        let disputed = self.rivals(h).is_some();
        let timelines = self.rival_timelines(h);
        if let Some(rivals) = &timelines {
            if rivals.trusted().is_none() {
                return response(
                    REPORT,
                    vec![],
                    [
                        "I haven’t passed anything on. Whose timeline do you trust?".into(),
                        "Those timelines disagree. Which messenger should I go by?".into(),
                    ],
                );
            }
            if !timeline {
                return response(
                    REPORT,
                    vec![],
                    [
                        "The order matters here. Should I tell them which came first?".into(),
                        "I don’t want to leave out the source. Should I pass the timeline on?"
                            .into(),
                    ],
                );
            }
        }
        let mut path = &[][..];
        if timeline {
            let Some((chosen, route)) = self.timeline_to_share(h) else {
                return response(REPORT,vec![],[
                    "I haven’t passed anything on. Which change came first?".into(),
                    "I don’t know the order yet. Did the withdrawal or the reinstatement come first?".into(),
                ]);
            };
            rev = chosen;
            path = route;
        } else if let Some(kind) = requested {
            let mut candidates =
                h.topics
                    .get(h.focus.as_ref()?)?
                    .iter()
                    .filter_map(|entry| self.revision(entry))
                    .filter(|r| {
                        r.kind == kind
                            && match from.as_deref() {
                                None => true,
                                Some("you") => r.route.is_empty(),
                                Some(label) => r.route.last().is_some_and(|s| {
                                    name(label, sender, names) == Some(s.as_str())
                                }),
                            }
                    });
            let Some(chosen) = candidates.next() else {
                if kind == Amendment::Reinstatement {
                    return response(REPORT, vec![], [
                        "I haven’t passed anything on. Which correction stands again?".into(),
                        "I haven’t heard that the correction was reinstated. What should I know?".into(),
                    ]);
                }
                return response(
                    REPORT,
                    vec![],
                    [
                        "I haven’t passed anything on. Which correction did you take back?".into(),
                        "I don’t know of a withdrawal I can pass on. Which correction do you mean?"
                            .into(),
                    ],
                );
            };
            if candidates.next().is_some() || (disputed && from.is_none()) {
                let news = kind.noun();
                return response(
                    REPORT,
                    vec![],
                    [
                        format!("Whose {news} should I pass on? I’ve heard different accounts."),
                        "Which version do you mean? Tell me who passed it on.".into(),
                    ],
                );
            }
            rev = chosen;
        } else if let Some(label) = from.as_deref() {
            let Some(person) = name(label, sender, names) else {
                return address();
            };
            // Asking what came *through* an upstream source is fine. Passing
            // it on requires the immediate messenger and one live version.
            let mut candidates = h
                .topics
                .get(h.focus.as_ref()?)?
                .iter()
                .filter_map(|entry| self.revision(entry))
                .filter(|r| r.route.last().is_some_and(|s| s == person));
            let Some(chosen) = candidates.next() else {
                return response(REPORT,vec![],[
                    "That’s not who I heard this version from. Which correction do you mean?".into(),
                    "I can’t credit them with that correction. Which handoff should I ask about?".into(),
                ]);
            };
            if candidates.next().is_some() {
                return response(REPORT, vec![], [
                    format!("I’ve heard more than one version from {person}. Which one do you mean?"),
                    format!("{person} gave me different versions. What should I tell them?"),
                ]);
            }
            rev = chosen;
        } else if disputed {
            return response(
                REPORT,
                vec![],
                [
                    "I have two different corrections. Which one should I pass on?".into(),
                    "Those accounts disagree. Whose version should I pass on?".into(),
                ],
            );
        }
        if !timeline
            && self
                .timeline_to_share(h)
                .is_some_and(|(active, via)| !via.is_empty() && active.kind != rev.kind)
        {
            return response(REPORT,vec![],[
                "I heard that came first. Do you want me to pass on the later news?".into(),
                "That’s the older version according to the order I heard. Should I share the newer one?".into(),
            ]);
        }
        // A private choice names a specific delivered message. It need
        // not be the revision selected by the last notice question.
        if timelines.is_none() && self.superseded(h, rev) {
            return response(
                REPORT,
                vec![],
                [
                    "You said that came first. Do you want me to pass on the later news instead?"
                        .into(),
                    "You told me that was the earlier message. Should I share the newer one?"
                        .into(),
                ],
            );
        }
        if rev.kind == Amendment::Reinstatement
            && (trail.selected.is_none()
                || timelines.is_none()
                    && self
                        .hearing
                        .is_some_and(|i| !std::ptr::eq(rev, &self.history[i])))
        {
            return unknown();
        }
        let original = self.original(&rev.prior);
        if !self.shared(original, group)
            || original.direct
            || trail.pending()
            || self.pending.is_some()
        {
            return unavailable();
        }
        if timeline {
            if self.already_told(rev, sender, to, path) || path.iter().any(|n| n == to) {
                return response(
                    REPORT,
                    vec![],
                    [
                        format!("{to} already heard that order. I don’t know whether they agree."),
                        format!("I haven’t repeated it. {to} already knows that version."),
                    ],
                );
            }
        } else if rev.deliveries.iter().any(|(_, who)| who == to)
            || rev.route.iter().any(|n| n == to)
            || self.shared(&rev.amended, group)
                && rev.request.is_none_or(|id| {
                    self.audiences
                        .get(&id)
                        .is_some_and(|seen| group.is_subset(seen))
                })
        {
            if rev.kind == Amendment::Reinstatement {
                return response(REPORT, vec![], [
                    format!("{to} already heard that the correction was reinstated."),
                    format!("{to} already knows about the reinstatement. You could ask what they think."),
                ]);
            }
            if requested == Some(Amendment::Withdrawal) {
                return response(REPORT, vec![], [
                    format!("{to} already heard that the correction was withdrawn."),
                    format!("{to} already knows about the withdrawal. You could ask what they think."),
                ]);
            }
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
            restored(original, sender, to, rev.kind)
        } else {
            introductions(original, sender, to, rev.kind).map(|start| format!("{start}{new}."))
        };
        let lines = if timeline {
            let first = timeline::earlier(rev.kind)?;
            lines.map(|line| format!("{line} I was told the {first} came first."))
        } else {
            lines
        };
        let route = if timeline {
            path
        } else if from.is_some() {
            rev.route.as_slice()
        } else {
            &[]
        };
        let lines = if route.is_empty() {
            lines
        } else {
            lines.map(|line| format!("{line} I heard this from {}.", route.join(", via ")))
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
            .filter(|leg| {
                leg.iter().any(|entry| {
                    let e = self.original(entry);
                    e.source == Some(source)
                        && clause(e, sender, to) == clause(original, sender, to)
                })
            })
            .count();
        if origins != 1
            || !lines.iter().all(|line| {
                let Some((body, path)) = read_route(line, sender, to, names) else {
                    return false;
                };
                let Some((body, expected)) = timeline::decode(body, timeline) else {
                    return false;
                };
                path == route
                    && expected.is_none_or(|kind| kind == rev.kind)
                    && delivered(original, sender, to, names, body)
                        .is_some_and(|(r, kind)| r == rev.amended.report && kind == rev.kind)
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
        draft: &str,
        id: u64,
        source: u64,
        detail: &str,
    ) -> Option<()> {
        let group = self.audiences.get(&id)?;
        let (label, from, requested) = request(draft)?;
        let to = self.recipient(&label, sender, names, group)?;
        let (detail, mut route) = read_route(detail, sender, to, names)?;
        let timeline = matches!(relay_language::parse(draft), Some(Query::PassTimeline(_)));
        let (detail, expected) = timeline::decode(detail, timeline)?;
        let requested = expected.or(requested);
        match from {
            None if timeline => (),
            Some(label) if requested.is_some() && label == "you" && route.is_empty() => (),
            Some(label) if name(&label, sender, names)? == route.last()? => (),
            None if route.is_empty() => (),
            _ => return None,
        }
        route.push(sender.to_owned());
        // Multiple *versions* of one original share a citation. A new
        // delivery advances the branch this messenger knows, never a
        // different private revision. Distinct original exchanges with
        // matching wording remain ambiguous and fail closed.
        let mut found = vec![];
        for (item, legs) in &trail.items {
            for (i, leg) in legs.iter().enumerate() {
                for (j, entry) in leg.iter().enumerate() {
                    let old = self.original(entry);
                    if old.source != Some(source)
                        || old.direct
                        || !self.shared(old, group)
                        || self.version_for(entry, Some(group)).is_none()
                    {
                        continue;
                    }
                    if let Some((report, kind)) = delivered(old, sender, to, names, detail) {
                        if requested.is_some_and(|expected| expected != kind) {
                            return None;
                        }
                        let known = self.listeners(&[entry.source?]).contains(&sender);
                        let exact = known
                            && entry.report == report
                            && self.revision(entry).is_some_and(|r| {
                                r.kind == kind
                                    && (route.len() == 1 || r.route == route[..route.len() - 1])
                            });
                        let same_path = self.revision(entry).is_some_and(|r| r.route == route);
                        found.push((item.clone(), i, j, report, kind, (exact, same_path, known)));
                    }
                }
            }
        }
        let (item, i, j, ..) = found.first()?;
        let origin = self.original(&trail.items[item][*i][*j]);
        if found.iter().any(|(k, n, pos, ..)| {
            k != item || n != i || self.original(&trail.items[k][*n][*pos]).report != origin.report
        }) {
            return None;
        }
        let (item, i, j, report, kind, score) = found.iter().max_by_key(|v| v.5)?.clone();
        if timeline {
            let message = timeline::Delivery {
                id,
                original: origin.clone(),
                report,
                kind,
                route,
                recipient: to.to_owned(),
            };
            let leg = &mut trail.items.get_mut(&item)?[i];
            self.record_timeline(leg, message);
            let key = ("handoff".to_string(), item.clone());
            h.topics.insert(key.clone(), leg.clone());
            h.focus = Some(key);
            self.pointed = true;
            trail.selected = Some((item, i));
            return Some(());
        }
        if score.2 && found.iter().filter(|v| v.5 == score).count() > 1 {
            return None;
        }
        let leg = &mut trail.items.get_mut(&item)?[i];
        let prior = &leg[j];
        // A messenger who missed a private revision cannot supersede it.
        // Anchor their retelling to the last version they both heard. If
        // that revision was shared, it is a normal update, not a dispute.
        // A common intermediary may explicitly credit different sources.
        // Their second delivery need not retract the first. An update naming
        // the same path replaces only that path.
        let new_path = route.len() > 1
            && self.revision(prior).is_some_and(|r| {
                r.route.len() > 1 && r.route.last() == route.last() && r.route != route
            });
        let independent = new_path || !score.2;
        // Only the sender can remember delivering this message. The
        // recipient may already know identical words, even firsthand,
        // without having heard an intervening change of mind.
        let outgoing = if self.legacy_projection {
            !(kind == Amendment::Reinstatement && prior.via.as_deref() == Some(sender))
        } else {
            self.observer == sender
        };
        if let Some(rev) = self.history.iter_mut().rev().find(|r| {
            outgoing
                && !independent
                && r.amended.source == prior.source
                && r.amended.report == report
                && prior.report == report
                && r.kind == kind
        }) {
            rev.deliveries.push((id, to.to_owned()));
        } else {
            let amended = Entry {
                report,
                source: Some(id),
                direct: false,
                via: Some(sender.to_owned()),
            };
            let prior = if new_path {
                self.original(prior).clone()
            } else if independent
                && (prior.report != amended.report
                    || self.revision(prior).is_some_and(|old| old.kind != kind))
            {
                // A live report can agree with the version restored on
                // another path. Agreement does not withdraw both edits.
                self.version_for(prior, Some(group))?.clone()
            } else {
                leg.remove(j)
            };
            leg.push(amended.clone());
            self.history.push(Revision {
                prior,
                amended,
                kind,
                request: None,
                chose_teller: false,
                route,
                deliveries: vec![],
            });
            self.index_paths(leg);
        }
        let key = ("handoff".to_owned(), item.clone());
        h.topics.insert(key.clone(), leg.clone());
        h.focus = Some(key);
        self.pointed = true;
        trail.selected = Some((item, i));
        Some(())
    }

    fn report_belief(
        &mut self,
        h: &Accounts,
        listener: &str,
        who: &str,
        updated: bool,
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        let Some(entry) = h
            .latest()
            .filter(|e| matches!(e.report.fact, Transfer { .. }) && h.pair().is_none())
        else {
            return unknown();
        };
        let origin = self.original(entry).clone();
        let corrected = if updated {
            let Some(revision) = self.current(h).filter(|r| {
                r.kind != Amendment::Withdrawal
                    && r.amended.source == entry.source
                    && r.amended.report == entry.report
                    && entry.report != origin.report
            }) else {
                return response(
                    REPORT,
                    vec![],
                    [
                        "Which correction do you mean? What changed about the handoff?".into(),
                        "What’s the corrected version? I don’t have that part yet.".into(),
                    ],
                );
            };
            Some(revision.amended.clone())
        } else {
            None
        };
        let id = corrected.as_ref().unwrap_or(&origin).source?;
        if origin.direct || !linked(replay, &[id]) {
            return unknown();
        }
        let lines = if let Some(version) = &corrected {
            let detail = about(version, listener, who);
            match who {
                "you" => [
                    format!("So now you believe the correction that {detail}. What changed your mind?"),
                    format!("You’re going with the corrected story that {detail}. What convinced you?"),
                ],
                n if n == listener => [
                    format!("That’s how you read me. I heard that {detail}, but I’m still weighing it."),
                    format!("I’ve heard the correction that {detail}. I haven’t said I’m sure."),
                ],
                _ => [
                    format!("You say {who} now believes the correction that {detail}. Did they say why?"),
                    format!("So you think {who} now trusts the corrected account that {detail}."),
                ],
            }
        } else {
            let old = about(&origin, listener, who);
            match who {
                "you" => [
                    format!("You still believe the first account, where {old}. I’ll remember that."),
                    format!("You’re sticking with the original account that {old}. What convinced you?"),
                ],
                n if n == listener => [
                    format!("That’s what you think I believe. I remember the story that {old}, but I’m keeping an open mind."),
                    format!("I remember the account where {old}. I haven’t said I’m sure of it."),
                ],
                _ => [
                    format!("You say {who} still believes the account where {old}. I’d ask them what convinced them."),
                    format!("So as far as you know, {who} still trusts the story that {old}. Did they tell you why?"),
                ],
            }
        };
        let reply = response(REPORT, vec![id], lines)?;
        if let Some((turn, _)) = replay {
            self.beliefs.push(BeliefReport {
                original: origin,
                person: who.to_owned(),
                turn,
                corrected,
            });
        }
        Some(reply)
    }

    pub(super) fn disputed_withdrawal(
        &self,
        h: &Accounts,
        listener: &str,
    ) -> Option<AccountComparison> {
        let mut prior = h
            .topics
            .get(h.focus.as_ref()?)?
            .iter()
            .filter_map(|entry| self.revision(entry))
            .filter(|r| r.kind == Amendment::Withdrawal);
        let r = prior.next()?;
        if prior.next().is_some() {
            return self
                .compare_routes(h, listener, &Query::Versions)
                .or_else(unknown);
        }
        let heard = if r.route.is_empty() {
            "I remember you taking that correction back.".to_owned()
        } else {
            format!("{} I heard the correction was withdrawn.", r.path(listener))
        };
        response(REPORT, vec![r.amended.source?], [
            format!("{heard} You’re saying you didn’t. Which version should I go with?"),
            format!("{heard} That’s different from what you’re telling me now. Can you clear it up?"),
        ]).or_else(unknown)
    }

    // An explicit question about the current notice ends an earlier
    // audience lookup. Keep that lookup if the answer actually concerns
    // an older notice or the speaker needs more detail.
    fn focus_status(
        &mut self,
        h: &Accounts,
        listener: &str,
        query: &Query,
        target: Option<&str>,
    ) -> Option<AccountComparison> {
        let answer = self.revision_status(h, listener, query, target)?;
        if !self.legacy_projection
            && self.hearing.is_some()
            && answer.title == REPORT
            && self.current(h).is_some_and(|r| {
                r.amended
                    .source
                    .is_some_and(|id| answer.sources.contains(&id))
                    || r.deliveries
                        .iter()
                        .any(|(id, _)| answer.sources.contains(id))
            })
        {
            self.hearing = None;
        }
        Some(answer)
    }

    // A downstream listener can only cite the message they heard. In
    // particular, a question about someone taking it back is not evidence
    // that the withdrawal happened, nor that anyone else heard it.
    fn revision_status(
        &self,
        h: &Accounts,
        listener: &str,
        query: &Query,
        target: Option<&str>,
    ) -> Option<AccountComparison> {
        if matches!(query, Query::Withdrawn | Query::Reinstated) {
            if let Some(answer) = self.ordered_summary(h, listener, None) {
                return Some(answer);
            }
        }
        let kind = match query {
            Query::Reinstated | Query::ReinstatementAudience | Query::HeardReinstatement(_) => {
                Amendment::Reinstatement
            }
            _ => Amendment::Withdrawal,
        };
        let audience = matches!(
            query,
            Query::WithdrawalAudience | Query::ReinstatementAudience
        );
        let Some(latest) = self.current(h) else {
            return response(
                REPORT,
                vec![],
                [
                    format!(
                        "I haven’t heard of a {}. Which correction do you mean?",
                        kind.noun()
                    ),
                    "I don’t know which correction you mean. Who handed what to whom?".into(),
                ],
            );
        };
        let mut notices = h
            .topics
            .get(h.focus.as_ref()?)?
            .iter()
            .filter_map(|entry| self.revision(entry))
            .filter(|r| r.kind == kind);
        let r = notices.next().unwrap_or(latest);
        if notices.next().is_some() || (r.kind != kind && self.rivals(h).is_some()) {
            return self
                .compare_routes(h, listener, &Query::Versions)
                .or_else(unknown);
        }
        let id = r.amended.source?;
        let detail = r.amended.report.statement(listener);
        let path = r.path(listener);
        if r.kind != kind {
            // The audience of the previous notice did not hear this one
            // automatically. Preserve it when a player asks about that step.
            if let Some(prior) = self
                .revision(&r.prior)
                .filter(|p| p.kind == kind && r.kind != Amendment::Correction)
            {
                if audience {
                    return self.notice_audience(prior, listener);
                }
                if let Some(who) = target {
                    return self.heard_notice(prior, who, listener);
                }
                if let Some(now) = r.kind.status() {
                    let then = kind.status()?;
                    return response(REPORT, vec![prior.amended.source?, id], [
                        format!("I heard it was {then}, then {now}. {path} The latest account is that {detail}."),
                        format!("It was {then}, but I’ve since heard it was {now}. {path} Now I have it that {detail}."),
                    ]).or_else(unknown);
                }
            }
            if r.kind == Amendment::Reinstatement {
                // Hearing a reinstatement doesn't prove who withdrew it,
                // or who else witnessed the earlier withdrawal.
                return response(REPORT, vec![id], [
                    format!("{path} I heard it was reinstated. I can’t place the earlier withdrawal."),
                    format!("I heard the correction was reinstated. {path} I can’t say who heard the withdrawal."),
                ]).or_else(unknown);
            }
            let status = kind.status()?;
            let earlier = r.kind.noun();
            if let Some(who) = target {
                let sent = r.deliveries.iter().find(|(_, name)| name == who);
                let source = sent.map_or(id, |(event, _)| *event);
                let known = if sent.is_some() {
                    format!("I told {who} about the {earlier}.")
                } else if self.previous_listener {
                    format!("I don’t know what {who} heard.")
                } else if r.route.last().is_some_and(|sender| sender == who) {
                    format!("{who} told me about the {earlier}.")
                } else if r.route.iter().any(|name| name == who) {
                    r.path(listener)
                } else if self.listeners(&[id]).contains(&who)
                    && r.request
                        .is_none_or(|ask| self.listeners(&[ask]).contains(&who))
                {
                    format!("{who} heard the {earlier} with me.")
                } else {
                    format!("I don’t know what {who} heard.")
                };
                return response(
                    REPORT,
                    vec![source],
                    [
                        if r.kind == Amendment::Withdrawal {
                            format!("{known} I haven’t heard that the correction was reinstated.")
                        } else {
                            format!("{known} I haven’t heard that it was {status}.")
                        },
                        format!("I haven’t heard that the correction was {status}. {known}"),
                    ],
                )
                .or_else(unknown);
            }
            if r.kind == Amendment::Withdrawal {
                return response(REPORT, vec![id], [
                    format!("{path} I heard the correction was withdrawn. I haven’t heard it was reinstated."),
                    format!("I haven’t heard that the correction was reinstated. {path} I heard it was withdrawn."),
                ]).or_else(unknown);
            }
            return response(REPORT, vec![id], [
                format!("I haven’t heard that it was {status}. {path} The version I have is that {detail}."),
                format!("{path} I heard that {detail}. I haven’t heard that the correction was {status}."),
            ]).or_else(unknown);
        }
        if audience {
            return self.notice_audience(r, listener);
        }
        let Some(who) = target else {
            let path = match r.route.as_slice() {
                [] => "You told me directly.".to_owned(),
                [.., sender] if sender == listener => format!("I passed on the {}.", kind.noun()),
                _ => path,
            };
            let action = kind.status()?;
            let status = if r.route.is_empty() {
                format!("You told me yourself that you’d {action} the correction.")
            } else if kind == Amendment::Reinstatement {
                format!("{path} I heard the correction was reinstated, but I can’t say who reinstated it.")
            } else {
                format!("{path} I heard the correction was withdrawn, but I can’t say who took it back.")
            };
            return response(
                REPORT,
                vec![id],
                [
                    format!("{status} The version I have now is that {detail}."),
                    format!("{status} That leaves the account where {detail}."),
                ],
            )
            .or_else(|| {
                response(
                    REPORT,
                    vec![id],
                    [
                        format!("{path} The correction was {action}."),
                        format!("I heard the correction was {action}. {path}"),
                    ],
                )
            })
            .or_else(unknown);
        };
        self.heard_notice(r, who, listener)
    }

    fn notice_audience(&self, r: &Revision, listener: &str) -> Option<AccountComparison> {
        let id = r.amended.source?;
        let status = r.kind.status()?;
        let notice = r.kind.noun();
        // Earlier names in a relayed account are reported sources, not
        // witnesses of this exchange. Only count the people present.
        let present = self
            .listeners(&[id])
            .into_iter()
            .filter(|n| *n != listener)
            .collect::<Vec<_>>()
            .join(", ");
        let heard = match r.route.last() {
            Some(sender) if sender != listener && r.route.len() > 1 => format!(
                "{} That’s how I heard about the {notice}.",
                r.path(listener)
            ),
            Some(sender) if sender != listener => {
                format!("{sender} told me the correction was {status}.")
            }
            Some(_) => format!("I told {present} the correction was {status}."),
            None if r.kind == Amendment::Reinstatement && present.is_empty() => {
                "You reinstated that correction in private with me.".into()
            }
            None if r.kind == Amendment::Reinstatement => {
                format!("{present} and I heard you reinstate that correction.")
            }
            None if present.is_empty() => {
                "You took that correction back in private with me.".into()
            }
            None => format!("{present} and I heard you take that correction back."),
        };
        let mut links = vec![id];
        let later = r
            .deliveries
            .iter()
            .map(|(event, name)| {
                links.push(*event);
                name.as_str()
            })
            .collect::<Vec<_>>()
            .join(", ");
        let next = if later.is_empty() {
            "I don’t know who else has heard.".to_owned()
        } else {
            format!("I passed the {notice} on to {later} afterward.")
        };
        response(
            REPORT,
            links,
            [
                format!("{heard} {next}"),
                format!("{heard} {next} You can ask about someone by name."),
            ],
        )
        .or_else(|| {
            response(
                REPORT,
                vec![id],
                [
                    format!("I heard the correction was {status}. Whose name should I check?"),
                    format!("I heard about the {notice}. Can you ask about one person at a time?"),
                ],
            )
        })
    }

    fn heard_notice(&self, r: &Revision, who: &str, listener: &str) -> Option<AccountComparison> {
        let id = r.amended.source?;
        let status = r.kind.status()?;
        let notice = r.kind.noun();
        if let Some((event, _)) = r.deliveries.iter().find(|(_, name)| name == who) {
            return response(
                REPORT,
                vec![*event],
                [
                    format!(
                        "I told {who} the correction was {status}. I don’t know what they believe."
                    ),
                    format!("Yes, I passed the {notice} on to {who}. You can ask what they think."),
                ],
            );
        }
        if self.listeners(&[id]).contains(&who) {
            let lead = if r.route.last().is_some_and(|n| n == who) {
                format!("{who} told me the correction was {status}.")
            } else {
                format!("{who} was there when I heard the correction was {status}.")
            };
            return response(
                REPORT,
                vec![id],
                [
                    format!("{lead} You could ask what they think."),
                    format!("{lead} I can’t speak for them."),
                ],
            );
        }
        if r.route.iter().any(|n| n == who) {
            let path = r.path(listener);
            return response(
                REPORT,
                vec![id],
                [
                    format!("{path} That’s how I heard about the {notice}."),
                    format!("{path} I only heard about the {notice} secondhand."),
                ],
            )
            .or_else(unknown);
        }
        // Only use the preceding version on this path. A different
        // account of this handoff has its own audience.
        let earlier = self.revision(&r.prior).and_then(|old| {
            let event = old
                .deliveries
                .iter()
                .find(|(_, person)| person == who)
                .map(|(event, _)| *event)
                .or_else(|| {
                    old.amended.source.filter(|source| {
                        self.listeners(&[*source]).contains(&who)
                            && old
                                .request
                                .is_none_or(|ask| self.listeners(&[ask]).contains(&who))
                    })
                })?;
            Some((event, old.kind.noun()))
        });
        if let Some((event, earlier)) = earlier {
            if r.kind == Amendment::Reinstatement {
                return response(REPORT, vec![event, id], [
                    format!("{who} heard about the {earlier}. I don’t know if they heard the correction was reinstated."),
                    format!("I know {who} heard about the {earlier}. I’m not sure they’ve heard about the reinstatement."),
                ]);
            }
            return response(REPORT, vec![event, id], [
                format!("{who} heard the earlier correction. I don’t know if they heard it was {status}."),
                format!("I know {who} heard the correction. I’m not sure they’ve heard about the {notice}."),
            ]);
        }
        response(
            REPORT,
            vec![id],
            [
                format!("I heard the correction was {status}. I don’t know if {who} heard."),
                format!("I can’t say if {who} heard about the {notice}. You could ask them."),
            ],
        )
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
        if matches!(
            &query,
            Query::Source | Query::Chain | Query::Versions | Query::Origin
        ) && listener == self.observer
        {
            if let Some(rivals) = self.rival_timelines(h) {
                return rivals.reply(listener, true);
            }
        }
        if matches!(
            &query,
            Query::TimelineSource
                | Query::Order
                | Query::CurrentVersion
                | Query::Reinstated
                | Query::Withdrawn
        ) {
            if let Some(answer) =
                self.timeline_answer(h, listener, None, matches!(&query, Query::TimelineSource))
            {
                return Some(answer);
            }
        }
        if matches!(
            &query,
            Query::Versions | Query::Source | Query::Chain | Query::Confidence | Query::Origin
        ) || matches!(&query,Query::Old(who) if who=="you")
        {
            if let Some(answer) = self.compare_routes(h, listener, &query) {
                return Some(answer);
            }
        }
        match query {
            Query::ReopenTimelines => self.reopen_timelines(h, listener, replay),
            Query::TrustTimeline(ref label) | Query::TimelineFrom(ref label) => self
                .named_timeline(
                    h,
                    listener,
                    name(label, listener, names),
                    matches!(query, Query::TrustTimeline(_)),
                    replay,
                ),
            Query::TimelineSource => {
                if let Some((_, turn, _)) = self.clarification(h) {
                    return response(
                        REPORT,
                        vec![turn],
                        [
                            "You told me which change came first.".into(),
                            "I heard the order from you.".into(),
                        ],
                    );
                }
                if let Some(ids) = self.direct_dates(h) {
                    return response(
                        REPORT,
                        ids.to_vec(),
                        [
                            "You told me directly both times.".into(),
                            "I heard both changes from you.".into(),
                        ],
                    );
                }
                response(
                    REPORT,
                    vec![],
                    [
                        "I haven’t heard the order of those changes.".into(),
                        "Nobody’s told me which came first.".into(),
                    ],
                )
            }
            Query::Order
            | Query::CurrentVersion
            | Query::WithdrawalFirst
            | Query::ReinstatementFirst => self.order_answer(h, listener, &query, replay),
            Query::Relay(_)
            | Query::PassTimeline(_)
            | Query::Forward { .. }
            | Query::PassWithdrawal { .. }
            | Query::PassReinstatement { .. } => None,
            Query::WithdrawalAudience
            | Query::Withdrawn
            | Query::ReinstatementAudience
            | Query::Reinstated => self.focus_status(h, listener, &query, None),
            Query::HeardWithdrawal(ref label) | Query::HeardReinstatement(ref label) => {
                let Some(who) = name(label, listener, names) else {
                    return response(
                        REPORT,
                        vec![],
                        [
                            "Who do you mean? Can you give me their full name?".into(),
                            "Whose name should I look for?".into(),
                        ],
                    );
                };
                self.focus_status(h, listener, &query, (who != listener).then_some(who))
            }
            Query::Via(label) => {
                if rev.is_none() {
                    return normalized(text).contains("correct").then(unknown).flatten();
                }
                self.via(h, listener, names, &label)
            }
            Query::Versions => {
                let Some(r) = rev else {
                    return normalized(text).contains("correct").then(unknown).flatten();
                };
                let summary = r.retelling(listener);
                response(
                    REPORT,
                    vec![r.amended.source?],
                    [
                        format!("{summary} I only have one current version of that correction."),
                        format!("I’ve heard one version of that correction. {summary}"),
                    ],
                )
                .or_else(unknown)
            }
            Query::Chain | Query::Origin | Query::Confidence => {
                let Some(r) = rev else {
                    if !normalized(text).contains("correct") {
                        return None;
                    }
                    return response(
                        REPORT,
                        vec![],
                        [
                            "I haven’t heard a correction to that handoff. What changed?".into(),
                            "Which correction do you mean? I don’t have one for that handoff."
                                .into(),
                        ],
                    );
                };
                let detail = r.amended.report.statement(listener);
                let how = r.path(listener);
                if let (Some(sender), Some(id)) = (
                    r.amended.via.as_deref().filter(|n| *n != listener),
                    self.direct_confirmation(r),
                ) {
                    let later = if r.route.len() == 1 {
                        format!("{sender} passed the same account on to me later.")
                    } else {
                        how
                    };
                    let first = if matches!(query, Query::Confidence) {
                        "You told me firsthand. I can’t verify the handoff itself."
                    } else {
                        "You told me directly before I heard it from anyone else."
                    };
                    return response(
                        REPORT,
                        vec![id, r.amended.source?],
                        [format!("{first} {later}"), format!("{later} {first}")],
                    );
                }
                let status = match query {
                    Query::Confidence if r.route.is_empty() => {
                        "I heard the correction firsthand. I can’t verify the handoff."
                    }
                    Query::Confidence => "That’s secondhand. I can’t verify the handoff.",
                    Query::Origin if !r.route.is_empty() => {
                        "I can’t say who first made the correction."
                    }
                    Query::Chain if r.route.len() == 1 => {
                        "I don’t know who told them. You could ask them directly."
                    }
                    _ if r.route.is_empty() => "There was no one in between.",
                    _ => "That’s as far back as I can trace it.",
                };
                let account = if let Some(status) = r.kind.status() {
                    format!("The correction was {status}. The account now is that {detail}.")
                } else {
                    format!("The correction was that {detail}.")
                };
                response(
                    REPORT,
                    vec![r.amended.source?],
                    [
                        format!("{how} {status} {account}"),
                        format!("{how} {account} {status}"),
                    ],
                )
                .or_else(|| {
                    response(
                        REPORT,
                        vec![r.amended.source?],
                        [format!("{how} {status}"), format!("{status} {how}")],
                    )
                })
            }
            Query::Delivered(person) => {
                let Some(target) = name(&person, listener, names).filter(|n| *n != listener) else {
                    return response(
                        REPORT,
                        vec![],
                        [
                            "Who do you mean? Can you give me their full name?".into(),
                            "Whose name should I look for?".into(),
                        ],
                    );
                };
                if let Some((id, _)) =
                    rev.and_then(|r| r.deliveries.iter().find(|(_, n)| n == target))
                {
                    return response(REPORT, vec![*id], [
                        format!("Yes, I told {target} what changed. You can ask what they think."),
                        format!("I passed that correction on to {target}. I don’t know whether they agree."),
                    ]);
                }
                response(
                    REPORT,
                    vec![],
                    [
                        format!("I don’t remember passing that correction on to {target}."),
                        format!("I can’t recall telling {target} about that change."),
                    ],
                )
            }
            Query::Still(ref person) | Query::Updated(ref person) => {
                let who = if person == "i" {
                    Some("you")
                } else {
                    name(&person, listener, names)
                };
                if let Some(who) = who {
                    self.report_belief(h, listener, who, matches!(query, Query::Updated(_)), replay)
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
            Query::Hold if relay_language::declines_reinstatement(text) => response(
                REPORT,
                vec![],
                [
                    "I’ll leave your account as it is.".into(),
                    "All right. I won’t change anything.".into(),
                ],
            ),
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
                if let (Some(sender), Some(id)) =
                    (via.filter(|n| *n != listener), self.direct_confirmation(r))
                {
                    return response(REPORT,vec![id,r.amended.source?],[
                        format!("You told me that {detail}. {sender} passed on the same correction later."),
                        format!("I heard that {detail} from you first, and then from {sender}."),
                    ]);
                }
                let lines = match via {
                    Some(sender)
                        if sender != listener
                            && r.route.len() > 1
                            && r.kind == Amendment::Correction =>
                    {
                        [
                            format!(
                                "{sender} told me about the correction. I heard that {detail}."
                            ),
                            format!(
                            "I heard it from {sender}. They said the correction was that {detail}."
                        ),
                        ]
                    }
                    Some(sender) if sender != listener => {
                        let which = match r.kind {
                            Amendment::Withdrawal => "the correction was withdrawn",
                            Amendment::Reinstatement => "the correction was reinstated",
                            Amendment::Correction => "you’d corrected the account",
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
                    if let Some(belief) = self.beliefs.iter().rev().find(|report| {
                        report.person == who
                            && report.original.source == origin.source
                            && report.original.report == origin.report
                    }) {
                        if let Some(version) = &belief.corrected {
                            let detail = about(version, listener, who);
                            let lead = if who == "you" {
                                format!("You said you believed the correction that {detail}.")
                            } else if who == listener {
                                format!("You thought I believed the correction that {detail}.")
                            } else {
                                format!("You said {who} believed the correction that {detail}.")
                            };
                            let after = if entry.source != version.source {
                                "The story changed again after that."
                            } else if who == "you" {
                                "Is that still how you see it?"
                            } else if who == listener {
                                "I’m still weighing it."
                            } else {
                                "I haven’t heard that from them directly."
                            };
                            return response(
                                REPORT,
                                vec![version.source?, belief.turn],
                                [format!("{lead} {after}"), format!("{after} {lead}")],
                            );
                        }
                        let mut ids = vec![origin.source?, belief.turn];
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
                } else if r.route.len() > 1 && r.route.iter().any(|n| n == who) {
                    let path = r.path(listener);
                    [
                        format!("{path} I don’t know which version {who} believes."),
                        format!("{path} You could ask {who} what they think."),
                    ]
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
                                .map(|(id, _)| (*id, &v.amended, None))
                                .or_else(|| {
                                    let id = v.amended.source?;
                                    if self.listeners(&[id]).contains(&who)
                                        && v.request
                                            .is_none_or(|n| self.listeners(&[n]).contains(&who))
                                    {
                                        return Some((id, &v.amended, None));
                                    }
                                    v.route.iter().any(|n| n == who).then_some((
                                        id,
                                        &v.amended,
                                        Some(v),
                                    ))
                                })
                        });
                    let original = self.original(&r.prior);
                    let (id, entry, reported) = last.unwrap_or((original.source?, original, None));
                    if let Some(previous) = reported {
                        ids.insert(0, id);
                        let path = previous.path(listener);
                        return response(REPORT,ids,[
                            format!("{path} That was the earlier version. I don’t know if {who} heard the latest change or what they believe."),
                            format!("{path} That only tells me about the earlier version. You could ask {who} what they believe now."),
                        ]);
                    }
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
