use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConductKind {
    RoleOffered,
    RoleReserved,
    RoleTaken,
    RoleReleased,
    RolePerformed,
    AccountCorrected,
    AccountRecalled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Conduct {
    pub kind: ConductKind,
    pub observer: String,
    pub basis: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<u64>,
}

struct Context<'a> {
    engine: &'a Engine,
    speaker: &'a str,
    audience: &'a BTreeSet<String>,
}

impl<'a> Context<'a> {
    fn seen(&self) -> impl Iterator<Item = &'a CreatorGameplayEffect> {
        handoff::witnessed(self.engine, self.speaker, self.audience)
            .flat_map(|fx| fx.gameplay.iter().rev())
    }

    fn current_role(&self, goal: u64) -> Option<(&'a CreatorGameplayEffect, &'a Conduct)> {
        self.seen().find_map(|g| {
            let c = g.conduct.as_ref()?;
            (c.observer == self.speaker && c.goal == Some(goal)).then_some((g, c))
        })
    }

    fn account(&self, text: &str) -> Option<&'a handoff::Handoff> {
        let terms: BTreeSet<_> = words(text).collect();
        self.seen().filter_map(|g| g.handoff.as_ref()).find(|h| {
            h.recipient == self.speaker
                && !self.engine.state.actors.iter().any(|(id, a)| {
                    id != &h.supplier
                        && id != self.speaker
                        && id != &self.engine.seed.player
                        && a.name
                            .split_whitespace()
                            .next()
                            .is_some_and(|n| terms.contains(&n.to_lowercase()))
                })
        })
    }

    fn record(
        &self,
        turn: &mut GameplayTurn,
        source: u64,
        kind: CreatorGameplayKind,
        title: &str,
        line: &str,
        record: Conduct,
    ) {
        turn.record(kind, title, line, source, None);
        turn.effects.last_mut().expect("just recorded").conduct = Some(record);
    }

    fn link(
        &self,
        kind: ConductKind,
        basis: u64,
        account: Option<u64>,
        goal: Option<u64>,
    ) -> Conduct {
        Conduct {
            kind,
            observer: self.speaker.into(),
            basis,
            account,
            goal,
        }
    }

    fn heard_words(&self, at: u64) -> Option<&'a str> {
        let receipt = self
            .engine
            .records
            .iter()
            .rev()
            .filter_map(CanonicalRecord::receipt)
            .find(|r| r.events().iter().any(|e| e.sequence() == at))?;
        receipt.events().iter().find_map(|event| {
            let Effect::Said(claim) = event.outcome() else {
                return None;
            };
            (claim.speaker == self.engine.seed.player
                && event.witnesses().contains(self.speaker)
                && self.audience.is_subset(event.witnesses()))
            .then_some(claim.text.as_str())
        })
    }

    fn recall_check(&self, text: &str, source: u64, turn: &mut GameplayTurn) -> bool {
        let terms: BTreeSet<_> = words(text).collect();
        if !text.trim_end().ends_with('?')
            || !terms.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "did" | "checked" | "took" | "signed" | "finished"
                )
            })
            || terms
                .iter()
                .any(|w| matches!(w.as_str(), "could" | "would" | "should" | "if"))
        {
            return false;
        }
        let named_check =
            terms.contains("double") || terms.contains("independent") || terms.contains("second");
        if !terms
            .iter()
            .any(|w| matches!(w.as_str(), "check" | "checked" | "reading"))
        {
            return false;
        }
        let subjects: Vec<_> = terms
            .iter()
            .filter(|w| {
                !matches!(
                    w.as_str(),
                    "who"
                        | "what"
                        | "did"
                        | "you"
                        | "your"
                        | "independent"
                        | "second"
                        | "reading"
                        | "double"
                        | "checked"
                        | "check"
                        | "signed"
                        | "finished"
                        | "took"
                        | "the"
                        | "a"
                        | "on"
                        | "of"
                        | "in"
                        | "for"
                        | "to"
                        | "it"
                        | "that"
                        | "we"
                        | "i"
                        | "me"
                        | "my"
                        | "last"
                        | "time"
                        | "job"
                        | "work"
                        | "again"
                )
            })
            .collect();
        let performed = self.seen().find(|g| {
            g.conduct
                .as_ref()
                .is_some_and(|c| c.kind == ConductKind::RolePerformed)
                && subjects
                    .iter()
                    .all(|word| words(&g.detail).any(|w| noun_key(&w) == noun_key(word)))
        });
        let Some(work) = performed else {
            if named_check {
                turn.reply = Some(
                    "I haven't witnessed a completed second check that I can speak to here.".into(),
                );
            }
            return named_check;
        };
        if !named_check && !terms.contains("who") && !text.to_lowercase().contains("did you check")
        {
            return false;
        }
        let c = work.conduct.as_ref().expect("selected check");
        let person = &self.engine.state.actors[&c.observer].name;
        let line = if c.observer == self.speaker {
            format!("Yes. Here is the entry I signed. {}", work.detail)
        } else {
            format!("I saw {person} make the independent check. {}", work.detail)
        };
        self.record(
            turn,
            source,
            CreatorGameplayKind::Lead,
            "Independent check recalled",
            &line,
            self.link(ConductKind::AccountRecalled, work.source, None, None),
        );
        turn.reply = Some(line);
        true
    }

    fn comment_on_account(
        &self,
        state: &CreatorState,
        text: &str,
        source: u64,
        turn: &mut GameplayTurn,
    ) -> bool {
        use ConductKind::*;
        let input: Vec<_> = words(text).collect();
        let has = |ws: &[&str]| input.iter().any(|w| ws.contains(&w.as_str()));
        let line = text.trim().to_lowercase().replace('’', "'");
        let question = text.trim_end().ends_with('?');
        let recall = question
            && has(&[
                "correction",
                "clarification",
                "amendment",
                "corrected",
                "clarified",
            ])
            && has(&[
                "what", "which", "recall", "remember", "hear", "heard", "did",
            ]);
        let correction = !question
            && (line.starts_with("correction")
                || line.starts_with("let me clarify")
                || line.starts_with("i need to correct")
                || line.starts_with("let me correct")
                || line.starts_with("that's not what")
                || line.starts_with("what i meant was")
                || has(&["report", "handoff", "account"])
                    && (line.contains("doesn't establish")
                        || line.contains("didn't establish")
                        || line.contains("doesn't prove")
                        || line.contains("didn't prove")
                        || line.contains("only showed")
                        || line.contains("only shows")));
        let challenge = question
            && has(&[
                "actually",
                "really",
                "firsthand",
                "certain",
                "prove",
                "proves",
                "establish",
                "established",
            ])
            && has(&[
                "report",
                "handoff",
                "account",
                "see",
                "saw",
                "show",
                "showed",
                "witness",
                "witnessed",
                "observe",
                "observed",
            ]);
        if !(recall || correction || challenge) {
            return false;
        }
        let prior = self.seen().find_map(|g| {
            let c = g.conduct.as_ref()?;
            (c.kind == AccountCorrected).then_some((g, c))
        });
        // A recipient may hear the player's qualification in front of new listeners.
        // Keep the contents of a private signed observation out of that group.
        let alone = BTreeSet::from([self.speaker.to_owned()]);
        let private = Context {
            engine: self.engine,
            speaker: self.speaker,
            audience: &alone,
        };
        let known_here = self.account(text);
        let carried = known_here.or_else(|| correction.then(|| private.account(text)).flatten());
        let words_heard = prior.and_then(|(g, c)| Some((g, c, self.heard_words(g.source)?)));
        if recall {
            if let Some((g, c, words)) = words_heard {
                let line=format!("I heard you clarify it this way: “{words}” That's your account of what happened.");
                self.record(
                    turn,
                    source,
                    CreatorGameplayKind::Lead,
                    "Correction recalled",
                    &line,
                    self.link(AccountRecalled, g.source, c.account, None),
                );
                turn.reply = Some(line);
            } else {
                turn.reply =
                    Some("I haven't heard a correction from you. What should I know?".into());
            }
            return true;
        }
        let Some(report) = carried else {
            if !has(&["handoff", "report", "account"]) {
                return false;
            }
            if challenge {
                turn.reply = Some(
                    "I haven't received that account. Whose report are you referring to?".into(),
                );
                return true;
            }
            return false;
        };
        let Some((_, _, finding)) = state
            .practical
            .signed_report(&report.supplier, Some(report.work))
        else {
            return false;
        };
        let Some(supplier) = self.engine.state.actors.get(&report.supplier) else {
            return false;
        };
        if correction {
            let line = if known_here.is_some() {
                format!("I'll keep your clarification with my copy. {} signed for this observation: {finding}",supplier.name)
            } else {
                "I'll attach your clarification to my copy. We can discuss what you just told us here.".into()
            };
            self.record(
                turn,
                source,
                CreatorGameplayKind::Shared,
                "Correction heard",
                &line,
                self.link(AccountCorrected, report.delivered, Some(report.work), None),
            );
            turn.reply = Some(line);
        } else {
            let mut line = format!("I received this from {}. {finding}", supplier.name);
            if let Some((g, c, words)) =
                words_heard.filter(|(_, c, _)| c.account == Some(report.work))
            {
                line.push_str(&format!(" You later clarified: “{words}”"));
                self.record(
                    turn,
                    source,
                    CreatorGameplayKind::Lead,
                    "Account checked",
                    &line,
                    self.link(AccountRecalled, g.source, c.account, None),
                );
            } else {
                self.record(
                    turn,
                    source,
                    CreatorGameplayKind::Lead,
                    "Account checked",
                    &line,
                    self.link(AccountRecalled, report.delivered, Some(report.work), None),
                );
            }
            turn.reply = Some(line);
        }
        true
    }

    fn offer(&self, turn: &mut GameplayTurn, source: u64, goal: u64) {
        use ConductKind::*;
        let seen = || self.seen();
        let mut used = BTreeSet::new();
        for g in seen() {
            if let Some(c) = &g.conduct {
                if c.observer == self.speaker && matches!(c.kind, RoleOffered | RoleReserved) {
                    used.insert(c.basis);
                }
            }
            let role = match (&g.handoff,&g.practical) {
                (Some(h),_) if h.recipient==self.speaker && g.title=="Handoff used" => {
                    let witness=&self.engine.state.actors[&h.supplier].name;
                    Some((RoleOffered,format!("You brought {witness}'s report into the work on {}. I'll take the second reading on this job if you want it.",h.job)))
                }
                (Some(h),_) if h.recipient==self.speaker && g.title=="Relay declined" => {
                    Some((RoleReserved,format!("You wanted {} handled here without a relay. I'll keep this job between us, too. If you want me to double-check the work, tell me.",h.job)))
                }
                (_,Some(p)) if g.kind==CreatorGameplayKind::Performed => {
                    let worked_together=p.partner.is_some();
                    let line= if worked_together {
                        format!("You found a place for another pair of hands on the {}. I'll work alongside you again. Want me to take the second check?",p.target)
                    }else{
                        format!("I saw you work on the {} with the {}. I'll keep a separate reading this time, if you want another set of eyes.",p.target,p.tool)
                    };
                    Some((RoleOffered,line))
                }
                _ => match g.trust.as_ref().filter(|t| t.observer==self.speaker).map(|t|t.kind) {
                    Some(trust::TrustKind::PromiseBroken|trust::TrustKind::LoanDiverted|trust::TrustKind::ConfidenceDisclosed) =>
                        Some((RoleReserved,"Last time you changed what we agreed. I'll hold back until we settle who checks this job. You can ask me to do the second check.".into())),
                    Some(trust::TrustKind::LoanKept|trust::TrustKind::ConfidenceProtected) =>
                        Some((RoleOffered,"You kept our arrangement last time. Let me take the second check on this job, if that suits you.".into())),
                    _=>None
                }
            };
            if let Some((kind, line)) = role {
                if used.contains(&g.source) {
                    return;
                }
                let title = if kind == RoleOffered {
                    "Second check offered"
                } else {
                    "Witness holds back"
                };
                self.record(
                    turn,
                    source,
                    CreatorGameplayKind::Proposed,
                    title,
                    &line,
                    self.link(kind, g.source, None, Some(goal)),
                );
                turn.reply = Some(line);
                return;
            }
        }
    }
}

enum RoleReply {
    Take,
    Decline,
    Clarify,
}

fn names_check(w: &[String]) -> bool {
    let check = |word: &str| matches!(word, "check" | "reading" | "look" | "review");
    w.windows(2).any(|p| {
        matches!(
            p[0].as_str(),
            "second" | "double" | "independent" | "separate"
        ) && check(&p[1])
            || p[0] == "another" && matches!(p[1].as_str(), "reading" | "look" | "check")
    }) || has_role_phrase(w, "another set of eyes")
        || has_role_phrase(w, "check my work")
}

fn has_role_phrase(w: &[String], phrase: &str) -> bool {
    let pattern: Vec<_> = words(phrase).collect();
    w.windows(pattern.len()).any(|part| part == pattern)
}

/// Bind assent to the active witness and job. An intervening subject makes
/// “yes” ambiguous. Merely mentioning a previous offer is not an acceptance.
fn role_reply(text: &str, recent: bool) -> Option<RoleReply> {
    let input: Vec<_> = words(text).collect();
    let refers = names_check(&input);
    if !refers && !recent {
        return None;
    }
    let parts: Vec<_> = text
        .split(['.', ';', '!', '?', ',', '\n'])
        .map(|s| words(s).collect::<Vec<_>>())
        .collect();
    let mut role_in_scope = recent || refers;
    let mut yes = false;
    let mut no = false;
    let mut other = false;
    for w in parts
        .iter()
        .flat_map(|part| part.split(|w| matches!(w.as_str(), "but" | "and")))
        .filter(|w| !w.is_empty())
    {
        let role = names_check(w);
        let term = |list: &str| list.split_whitespace().any(|v| w.iter().any(|x| x == v));
        let phrase = |p: &str| has_role_phrase(&w, p);
        let document = term("sign signature endorse loan lend borrow give publish send return")
            || phrase("put your name");
        let negative = term("no never decline refuse")
            || phrase("not now")
            || phrase("i ll pass")
            || phrase("don t")
            || phrase("do not")
            || phrase("leave it with me")
            || phrase("without you");
        // A separate, explicitly withheld signature isn't a refusal of the job.
        // Positive requests for both acts need a choice before either runs.
        if document {
            if !negative {
                other = true;
            }
            role_in_scope = role;
            continue;
        }
        if role {
            role_in_scope = true;
        }
        if !role_in_scope {
            continue;
        }
        let pronoun = term("it that this one") || phrase("go ahead") || phrase("please do");
        let short = matches!(w, [w] if matches!(w.as_str(), "yes" | "yeah" | "absolutely" | "agreed" | "sure" | "no"))
            || matches!(w, [a,b] if matches!((a.as_str(),b.as_str()), ("yes","please") | ("please","do")
                | ("go","ahead") | ("i","accept") | ("no","thanks") | ("not","now")))
            || w.len() <= 3 && (phrase("i ll pass") || phrase("please go ahead"));
        let request = starts(&w, &["will", "you"])
            || starts(&w, &["could", "you"])
            || starts(&w, &["would", "you"])
            || starts(&w, &["can", "you"])
            || starts(&w, &["please"])
            || starts(&w, &["take"])
            || starts(&w, &["go", "ahead"])
            || starts(&w, &["i", "want", "you"])
            || starts(&w, &["yes"]);
        if negative && (role || pronoun || short) {
            no = true;
        } else if short
            || request && (role || pronoun) && term("take do handle check cover read ahead accept")
            || role && (phrase("i accept") || phrase("i agree") || phrase("please take"))
        {
            yes = true;
        }
    }
    if (yes || no)
        && (other
            || yes && no
            || input
                .iter()
                .any(|w| matches!(w.as_str(), "if" | "unless" | "maybe"))
            || text.trim_start().starts_with(['“', '"', '‘', '\'']))
    {
        return Some(RoleReply::Clarify);
    }
    if no {
        Some(RoleReply::Decline)
    } else if yes {
        Some(RoleReply::Take)
    } else if refers
        && (has_role_phrase(&input, "you offered") || has_role_phrase(&input, "your offer"))
    {
        Some(RoleReply::Clarify)
    } else {
        None
    }
}

pub(super) fn conversation(
    engine: &Engine,
    state: &CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let ctx = Context {
        engine,
        speaker,
        audience,
    };
    let mut turn = GameplayTurn::recall(text, recipe);
    if ctx.comment_on_account(state, text, source, &mut turn)
        || ctx.recall_check(text, source, &mut turn)
    {
        return Some(turn);
    }
    let goal = state
        .goal
        .as_ref()
        .filter(|g| g.status == CreatorGoalStatus::Active)?
        .source;
    let (g, previous) = ctx.current_role(goal)?;
    use ConductKind::*;
    if !matches!(
        previous.kind,
        RoleOffered | RoleReserved | RoleTaken | RoleReleased
    ) {
        return None;
    }
    let line = text
        .trim()
        .trim_end_matches(['.', '!'])
        .trim()
        .to_lowercase()
        .replace('’', "'");
    let line = line
        .strip_prefix("actually, ")
        .or_else(|| line.strip_prefix("on second thought, "))
        .unwrap_or(&line);
    let recent = engine
        .records
        .iter()
        .rev()
        .filter_map(CanonicalRecord::receipt)
        .next()
        .is_some_and(|r| {
            r.events()
                .iter()
                .any(|e| matches!(e.outcome(),Effect::CreatorDialogue(fx) if fx.source==g.source))
        });
    let refers = [
        "second check",
        "second reading",
        "double-check",
        "check my work",
        "double check",
        "another set of eyes",
    ]
    .iter()
    .any(|s| line.contains(s));
    let refers =
        refers || recipe.bound_role_assent() && names_check(&words(text).collect::<Vec<_>>());
    let bound = recipe
        .bound_role_assent()
        .then(|| role_reply(text, recent))
        .flatten();
    let already_set = match &bound {
        Some(RoleReply::Take) => previous.kind == RoleTaken,
        Some(RoleReply::Decline) => previous.kind == RoleReleased,
        _ => false,
    };
    if matches!(bound, Some(RoleReply::Clarify)) || already_set {
        let reply = if already_set && previous.kind == RoleTaken {
            "Yes, I already have the second check. I'll do it when we carry out the work together."
        } else if already_set {
            "You already called off my second check. I'll leave that job with you."
        } else {
            "Do you want me to take the second check on this job? That's the offer still between us."
        };
        turn.record(
            CreatorGameplayKind::Lead,
            "Checking the role",
            reply,
            source,
            None,
        );
        turn.reply = Some(reply.into());
        return Some(turn);
    }
    let allow = if recipe.bound_role_assent() {
        matches!(bound, Some(RoleReply::Take))
    } else {
        (recent
            && matches!(
                line,
                "yes"
                    | "yes please"
                    | "please do"
                    | "yes, please"
                    | "go ahead"
                    | "please go ahead"
                    | "i accept"
            ))
            || refers
                && (line.starts_with("please ")
                    || line.starts_with("yes")
                    || line.starts_with("go ahead")
                    || line.starts_with("can you ")
                    || line.starts_with("will you ")
                    || line.starts_with("could you ")
                    || line.starts_with("would you ")
                    || line.starts_with("i want you to "))
    };
    let refuse = if recipe.bound_role_assent() {
        matches!(bound, Some(RoleReply::Decline))
    } else {
        (recent
            && matches!(
                line,
                "no" | "no thanks" | "no, thanks" | "not now" | "i'll pass"
            ))
            || refers
                && (line.contains("without") || line.contains("don't") || line.starts_with("no"))
    };
    if (!allow && !refuse)
        || previous.kind == RoleReleased && (!refers || refuse)
        || allow
            && !refuse
            && (previous.kind == RoleTaken || previous.kind == RoleReserved && !refers)
    {
        return None;
    }
    let (kind, title, reply) = if refuse {
        (
            RoleReleased,
            "Second check declined",
            "I'll leave that with you. Tell me if you change course.",
        )
    } else {
        (
            RoleTaken,
            "Second check agreed",
            "I'll make an independent check when we carry out the work together.",
        )
    };
    ctx.record(
        &mut turn,
        source,
        if refuse {
            CreatorGameplayKind::Declined
        } else {
            CreatorGameplayKind::Agreed
        },
        title,
        reply,
        ctx.link(kind, g.source, None, Some(goal)),
    );
    turn.reply = Some(reply.into());
    Some(turn)
}

pub(super) fn act(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    source: u64,
    turn: &mut GameplayTurn,
) {
    let ctx = Context {
        engine,
        speaker,
        audience,
    };
    if turn
        .effects
        .iter()
        .any(|g| g.kind == CreatorGameplayKind::GoalStarted)
    {
        ctx.offer(turn, source, source);
        return;
    }
    if !turn
        .effects
        .iter()
        .any(|g| g.kind == CreatorGameplayKind::Performed)
    {
        return;
    }
    let Some(goal) = engine
        .state
        .creator
        .as_ref()
        .and_then(|s| s.goal.as_ref())
        .filter(|g| g.status == CreatorGoalStatus::Active)
    else {
        return;
    };
    let job = turn
        .effects
        .iter()
        .find(|g| g.kind == CreatorGameplayKind::Performed)
        .expect("performed work");
    let result = job
        .practical
        .as_ref()
        .map(|p| format!("the {} on the {}", p.operation, p.target))
        .unwrap_or_else(|| format!("the result of the job to {}", job.title));
    // The checker remembers taking the role privately. Their check is a new,
    // public observation for the people who can see the work being done now.
    for witness in audience {
        let personal = BTreeSet::from([witness.clone()]);
        let checker = Context {
            engine,
            speaker: witness,
            audience: &personal,
        };
        let Some((earlier, record)) = checker.current_role(goal.source) else {
            continue;
        };
        if record.kind != ConductKind::RoleTaken {
            continue;
        }
        let name = &engine.state.actors[witness].name;
        let entry = format!("{name} checked {result} and signed the work record.");
        ctx.record(
            turn,
            source,
            CreatorGameplayKind::Fulfilled,
            "Independent check completed",
            &entry,
            checker.link(
                ConductKind::RolePerformed,
                earlier.source,
                None,
                Some(goal.source),
            ),
        );
        let reaction = if witness == speaker {
            format!("I checked {result} alongside you. I'll sign for that.")
        } else {
            entry
        };
        if let Some(reply) = turn.follow_through.as_mut().or(turn.reply.as_mut()) {
            reply.push(' ');
            reply.push_str(&reaction);
        } else {
            turn.reply = Some(reaction)
        }
    }
}
