//! A messenger may change their story. The latest delivery on each exact
//! route is evidence, but arrival order does not decide whom to believe.
use super::*;
use timeline::Delivery;

pub(super) struct Choice {
    turn: u64,
    // A forwarding copy of the selected public message. It never replaces
    // a historical revision, physical handoff or the listener's own view.
    message: Revision,
}

pub(super) struct Rivals<'a> {
    messages: Vec<&'a Delivery>,
    choice: Option<&'a Choice>,
    firsthand: Vec<u64>,
    historical: bool,
}

fn same_version(a: &Delivery, b: &Delivery) -> bool {
    a.kind == b.kind && a.report == b.report
}

fn differs(messages: &[&Delivery]) -> bool {
    messages
        .split_first()
        .is_some_and(|(first, others)| others.iter().any(|d| !same_version(first, d)))
}

fn ids(messages: &[&Delivery]) -> Vec<u64> {
    messages.iter().map(|d| d.id).collect()
}

fn named_reply(
    d: &Delivery,
    listener: &str,
    sources: Vec<u64>,
    trust: bool,
) -> Option<AccountComparison> {
    let mut lead = d.attribution()?;
    if trust {
        let sender = d.route.last()?;
        lead = format!("You trust {sender}’s timeline. {lead}");
    }
    let status = d.kind.status()?;
    let account = d.report.statement(listener);
    response(
        REPORT,
        sources.clone(),
        [
            format!(
                "{lead} By that account, the correction was {status}. In that version, {account}."
            ),
            format!("{lead} I heard the correction was {status}. By that account, {account}."),
        ],
    )
    .or_else(|| {
        response(
            REPORT,
            sources,
            [
                format!("{lead} That leaves the correction {status}."),
                format!("{lead} In that version, the correction was {status}."),
            ],
        )
    })
}

impl<'a> Rivals<'a> {
    pub(super) fn trusted(&self) -> Option<&'a Revision> {
        self.choice.map(|c| &c.message)
    }

    fn prompt_sources(&self) -> Vec<u64> {
        let mut sources = ids(&self.messages);
        sources.extend_from_slice(&self.firsthand);
        sources
    }

    pub(super) fn reply(&self, listener: &str, compare: bool) -> Option<AccountComparison> {
        let mut sources = ids(&self.messages);
        let same_order = self
            .messages
            .iter()
            .all(|d| d.kind == self.messages[0].kind);
        let mut summary = self
            .messages
            .iter()
            .filter_map(|d| {
                let mut line = d.attribution()?;
                if same_order {
                    line.push_str(&format!(
                        " In that version, {}.",
                        d.report.statement(listener)
                    ));
                }
                Some(line)
            })
            .collect::<Vec<_>>()
            .join(" ");
        if self.historical {
            let ending = if let Some(choice) = self.choice {
                sources.push(choice.turn);
                let who = choice.message.route.last()?;
                format!("You trusted {who}’s timeline before the later correction.")
            } else {
                "Those were the reports before the later correction.".into()
            };
            return response(CONTRAST,sources.clone(),[format!("{summary} {ending}"),format!("{ending} {summary}")])
                .or_else(||response(CONTRAST,sources,[
                    "Those earlier timelines disagreed. Which messenger should I start with?".into(),
                    "They gave me different orders before the later correction. Whose should I explain?".into(),
                ]));
        }
        if !self.firsthand.is_empty() && (compare || self.choice.is_none()) {
            sources.extend_from_slice(&self.firsthand);
            summary.push_str(" I also remember what you told me directly.");
        }
        if let Some(choice) = self.choice {
            sources.push(choice.turn);
            let selected = self
                .messages
                .iter()
                .find(|d| d.route == choice.message.route)?;
            if compare {
                let who = selected.route.last()?;
                let line = format!("{summary} You trust {who}’s timeline.");
                if line.len() <= 320 {
                    return response(
                        REPORT,
                        sources,
                        [line, format!("You trust {who}’s timeline. {summary}")],
                    );
                }
            }
            return named_reply(selected, listener, sources, true);
        }
        let unique = self
            .messages
            .iter()
            .filter_map(|d| d.route.last())
            .collect::<BTreeSet<_>>();
        let question = if unique.len() == self.messages.len() {
            "Whose timeline do you trust?"
        } else {
            "I’ve heard different versions from the same messenger. Which source do you mean?"
        };
        let line = format!("{summary} {question}");
        let conflict = if same_order {
            "Those accounts disagree."
        } else {
            "Those orders disagree."
        };
        let longer = format!("{summary} {conflict} {question}");
        let other = if longer.len() <= 320 {
            longer
        } else {
            line.clone()
        };
        // Never fall through to a single favored account when a long
        // chain of names exceeds the dialogue limit.
        response(CONTRAST, sources.clone(), [line, other]).or_else(|| {
            response(
                CONTRAST,
                sources,
                [
                    "I heard conflicting timelines. Which messenger should we start with?".into(),
                    "The reports disagree. Whose account of the order do you want to hear?".into(),
                ],
            )
        })
    }
}

impl Changes {
    fn live_timelines(&self, h: &Accounts) -> Option<Vec<&Delivery>> {
        if self.shared_view || self.legacy_projection || self.timelines.is_empty() {
            return None;
        }
        let current = self.current(h)?;
        let original = self.original(&current.prior);
        let mut seen = BTreeSet::new();
        let mut reports: Vec<_> = self
            .timelines
            .iter()
            .rev()
            .filter(|d| {
                d.recipient == self.observer && d.matches(original) && seen.insert(&d.route)
            })
            .collect();
        reports.reverse();
        Some(reports)
    }

    pub(super) fn rival_timelines(&self, h: &Accounts) -> Option<Rivals<'_>> {
        self.timeline_comparison(h).filter(|r| !r.historical)
    }

    pub(super) fn timeline_comparison(&self, h: &Accounts) -> Option<Rivals<'_>> {
        let messages = self.live_timelines(h)?;
        if !differs(&messages) {
            return None;
        }
        let latest = messages.last()?;
        // A subsequent local amendment is a different version. Do not
        // revive a past dispute to answer or forward that new amendment.
        let historical = self.current(h)?.amended.source? > latest.id
            || self
                .clarification(h)
                .is_some_and(|(_, turn, _)| turn > latest.id);
        let firsthand = h
            .topics
            .get(h.focus.as_ref()?)?
            .iter()
            .filter_map(|entry| self.revision(entry))
            .filter(|r| r.route.is_empty() && latest.matches(self.original(&r.prior)))
            .filter_map(|r| r.amended.source)
            .collect();
        let choice = self
            .timeline_choices
            .iter()
            .find(|c| latest.matches(&c.message.prior));
        Some(Rivals {
            messages,
            choice,
            firsthand,
            historical,
        })
    }

    pub(super) fn reopen_timelines(
        &mut self,
        h: &Accounts,
        listener: &str,
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        if listener != self.observer || self.shared_view {
            return unknown();
        }
        let Some(mut dispute) = self.rival_timelines(h) else {
            return response(
                REPORT,
                vec![],
                [
                    "I don’t have a current choice between two timelines here.".into(),
                    "Which competing timelines do you mean?".into(),
                ],
            );
        };
        dispute.choice = None;
        let answer = dispute.reply(listener, true)?;
        if replay.is_some() && linked(replay, &answer.sources) {
            let original = dispute.messages.first()?.original.clone();
            self.timeline_choices.retain(|c| {
                c.message.prior.source != original.source
                    || c.message.prior.report != original.report
            });
        }
        Some(answer)
    }

    pub(super) fn matching_sources(&self, h: &Accounts) -> Option<AccountComparison> {
        let messages = self.live_timelines(h)?;
        if messages.len() < 2 || differs(&messages) {
            return None;
        }
        let summary = messages
            .iter()
            .filter_map(|d| d.attribution())
            .collect::<Vec<_>>()
            .join(" ");
        let status = messages[0].kind.status()?;
        response(
            REPORT,
            ids(&messages),
            [
                format!("{summary} They agree the correction was {status}."),
                format!("They agree the correction was {status}. {summary}"),
            ],
        )
    }

    pub(super) fn reconsider_timeline(&mut self, new: &Delivery) {
        if new.recipient != self.observer || self.timeline_choices.is_empty() {
            return;
        }
        let prior = self.timelines.iter().rev().find(|d| {
            d.recipient == new.recipient && new.matches(&d.original) && d.route == new.route
        });
        // A repetition neither renews trust in a superseded story nor
        // forces the player to judge the same evidence a second time.
        if !prior.is_some_and(|old| same_version(old, new)) {
            self.timeline_choices
                .retain(|c| !new.matches(&c.message.prior));
        }
    }

    // Reuse the ordinary explicit trust path, but only for the exact
    // private question that just offered these active messengers. A
    // general "I trust Cleo" elsewhere still belongs to ordinary dialogue.
    pub(in super::super) fn short_timeline_choice(
        &self,
        h: &Accounts,
        prompt: Option<&[u64]>,
        text: &str,
        names: &[&str],
    ) -> Option<String> {
        let links = prompt?;
        let rivals = self.rival_timelines(h)?;
        let sources = rivals.prompt_sources();
        if rivals.choice.is_some()
            || links.len() != sources.len()
            || !sources.iter().all(|id| links.contains(id))
        {
            return None;
        }
        let line = normalized(text.trim());
        let line = line.trim_end_matches(['.', '!']);
        let label = line.strip_prefix("i trust ").unwrap_or(line);
        let who = relay::name(label, &self.observer, names)?;
        if !rivals
            .messages
            .iter()
            .any(|d| d.route.last().is_some_and(|s| s == who))
        {
            return None;
        }
        Some(format!("I trust {who}’s timeline."))
    }

    pub(super) fn named_timeline(
        &mut self,
        h: &Accounts,
        listener: &str,
        who: Option<&str>,
        trust: bool,
        replay: Option<(u64, &[u64])>,
    ) -> Option<AccountComparison> {
        if self.observer != listener || self.shared_view {
            return unknown();
        }
        if self.legacy_projection {
            return None;
        }
        let messages = self.live_timelines(h).unwrap_or_default();
        let Some(person) = who else {
            return response(
                REPORT,
                vec![],
                [
                    "Who told me that? Give me the messenger’s full name.".into(),
                    "Which messenger do you mean? Can you give me their full name?".into(),
                ],
            );
        };
        // Only the immediate messenger counts. Bo can be the source of
        // Cleo’s account and still have spoken separately to the listener.
        let mut named = messages
            .iter()
            .copied()
            .filter(|d| d.route.last().is_some_and(|s| s == person));
        let Some(d) = named.next() else {
            return response(
                REPORT,
                vec![],
                [
                    format!("I haven’t heard the order directly from {person}. Who passed it on?"),
                    format!("{person} hasn’t told me which came first. Who told me about it?"),
                ],
            );
        };
        if named.next().is_some() {
            return response(
                REPORT,
                vec![],
                [
                    format!("{person} passed on more than one timeline. Which source do you mean?"),
                    format!(
                        "I heard different accounts through {person}. Who did they hear it from?"
                    ),
                ],
            );
        }
        if !trust || self.rival_timelines(h).is_none() {
            return named_reply(d, listener, vec![d.id], false);
        }
        let sources = ids(&messages);
        let answer = named_reply(d, listener, sources.clone(), true)?;
        if let Some((turn, _)) = replay.filter(|_| linked(replay, &sources)) {
            let message = Revision {
                prior: d.original.clone(),
                amended: Entry {
                    report: d.report.clone(),
                    source: Some(d.id),
                    direct: false,
                    via: Some(person.into()),
                },
                request: None,
                kind: d.kind,
                chose_teller: false,
                route: d.route.clone(),
                deliveries: vec![],
            };
            self.timeline_choices.retain(|c| {
                c.message.prior.source != message.prior.source
                    || c.message.prior.report != message.prior.report
            });
            self.timeline_choices.push(Choice { turn, message });
        }
        Some(answer)
    }
}
