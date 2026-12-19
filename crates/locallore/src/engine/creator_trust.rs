use super::*;
use crate::story_authoring::{CreatorKeeperRoleV1, CreatorStatChangeV1};

#[path = "creator_personal_review.rs"]
mod personal_review;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrustKind {
    PromiseBroken,
    TermsRevised,
    ConfidenceGiven,
    ConfidenceDisclosed,
    LoanDiverted,
    LoanKept,
    LoanRedirectAgreed,
    LoanTerms,
    ConfidenceProtected,
    ReviewOffered,
    ReviewDeferred,
    ReviewRead,
    Recalled,
    WitnessAgreed,
    WitnessDeclined,
    WitnessRequired,
    WitnessPresent,
    Trusted,
    CreditAssigned,
    CreditRequired,
    CreditAccepted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrustRecord {
    pub kind: TrustKind,
    pub observer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub basis: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
}

pub(super) struct Context<'a> {
    pub engine: &'a Engine,
    pub audience: &'a BTreeSet<String>,
}

impl GameplayTurn {
    fn social(
        &mut self,
        kind: CreatorGameplayKind,
        title: &str,
        text: &str,
        source: u64,
        trust: TrustRecord,
    ) {
        self.record(kind, title, text, source, None);
        self.effects.last_mut().expect("just recorded").trust = Some(trust);
    }
}

impl TrustRecord {
    /// First-person context for a later check-in by the same witness.
    pub(crate) fn voice_stance(&self) -> Option<(&'static str, &'static str)> {
        use TrustKind::*;
        Some(match self.kind {
            ConfidenceProtected => ("relieved that the person asking kept your confidence", "I feel easier talking to you after you kept that between us."),
            ConfidenceDisclosed => ("guarded about personal information because the person asking shared your confidence", "I feel exposed after that conversation traveled. I need a little room."),
            LoanKept => ("pleased that the person asking kept the bargain about the borrowed item", "I feel easier about sharing the work after you kept our bargain."),
            LoanDiverted => ("uneasy because the person asking changed the use of the borrowed item", "I'm still uneasy about where our loan ended up."),
            PromiseBroken => ("wary after the person asking broke their promise to you", "I'm still wary about relying on that promise."),
            TermsRevised => ("more at ease because the person asking discussed changing your agreement", "I appreciate that you brought the change to me."),
            _ => return None,
        })
    }

    fn at(kind: TrustKind, observer: &str, basis: Option<u64>, subject: Option<&str>) -> Self {
        Self {
            kind,
            observer: observer.into(),
            basis,
            subject: subject.map(str::to_owned),
        }
    }
}

// Actions are compared as complete phrases so a hypothetical, negation, or extra
// alternative cannot silently break a promise. Gerunds are accepted for witness requests.
fn action_terms(text: &str) -> Vec<String> {
    let input = words(text).collect::<Vec<_>>();
    direct_tokens(&input)
        .iter()
        .filter(|w| !matches!(w.as_str(), "the" | "a" | "an"))
        .cloned()
        .collect()
}

fn same_action(actual: &str, authored: &str) -> bool {
    let a = action_terms(actual);
    let b = action_terms(authored);
    let (Some((verb, rest)), Some((base, target))) = (a.split_first(), b.split_first()) else {
        return false;
    };
    rest == target
        && (verb == base
            || verb.strip_suffix("ing").is_some_and(|stem| {
                stem == base
                    || stem == base.trim_end_matches('e')
                    || stem.strip_suffix(stem.chars().last().unwrap_or(' ')) == Some(base)
            }))
}

fn following<'a>(text: &'a str, starts: &[&str]) -> Option<&'a str> {
    starts
        .iter()
        .find_map(|start| text.strip_prefix(start))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

#[derive(Clone, Copy)]
enum History {
    Kept,
    Changed,
    Broken,
}

impl Context<'_> {
    fn origin(&self) -> Option<&crate::story_authoring::InitialWorldOriginV1> {
        self.engine.seed.initial_world.as_ref()
    }

    fn actor(&self, role: CreatorKeeperRoleV1) -> Option<(&str, &str)> {
        let person = self.origin()?.accepted.characters.get(role.index())?;
        self.engine
            .state
            .actors
            .iter()
            .find(|(id, a)| *id != &self.engine.seed.player && a.name == person.name)
            .map(|(id, a)| (id.as_str(), a.name.as_str()))
    }

    fn witnessed<'a>(&'a self, who: &'a str) -> impl Iterator<Item = &'a CreatorGameplayEffect> {
        self.engine
            .records
            .iter()
            .rev()
            .filter_map(CanonicalRecord::receipt)
            .flat_map(|r| r.events().iter().rev())
            .filter(move |e| {
                e.witnesses().contains(who) && e.witnesses().contains(&self.engine.seed.player)
            })
            .filter_map(|e| match e.outcome() {
                Effect::CreatorDialogue(fx) => Some(&fx.gameplay),
                _ => None,
            })
            .flat_map(|effects| effects.iter().rev())
    }

    fn history(&self, who: &str, state: &CreatorState) -> Option<(History, u64)> {
        for effect in self.witnessed(who) {
            if let Some(record) = effect
                .trust
                .as_ref()
                .filter(|record| record.observer == who)
            {
                let value = match record.kind {
                    TrustKind::PromiseBroken
                    | TrustKind::ConfidenceDisclosed
                    | TrustKind::LoanDiverted => History::Broken,
                    TrustKind::TermsRevised | TrustKind::LoanRedirectAgreed => History::Changed,
                    TrustKind::LoanKept | TrustKind::ConfidenceProtected => History::Kept,
                    _ => continue,
                };
                return Some((value, effect.source));
            }
            if effect.kind == CreatorGameplayKind::Fulfilled
                && effect.agreement.is_some_and(|id| {
                    state.agreements.iter().any(|a| {
                        a.id == id
                            && a.listener == who
                            && a.promisor_id.as_ref() == Some(&self.engine.seed.player)
                    })
                })
            {
                return Some((History::Kept, effect.source));
            }
            if effect.kind == CreatorGameplayKind::Returned
                && effect.title == "Loan repaid"
                && state.custody.iter().any(|item| {
                    item.supplier_id == who
                        && !item.subject.is_empty()
                        && effect
                            .detail
                            .to_lowercase()
                            .contains(&item.display_name.to_lowercase())
                })
            {
                return Some((History::Kept, effect.source));
            }
        }
        None
    }

    fn consent(&self, witness: &str, action: &str) -> Option<u64> {
        self.witnessed(witness)
            .find_map(|e| {
                let t = e.trust.as_ref()?;
                (t.observer == witness
                    && t.subject.as_deref() == Some(action)
                    && matches!(
                        t.kind,
                        TrustKind::WitnessAgreed | TrustKind::WitnessDeclined
                    ))
                .then_some((t.kind, e.source))
            })
            .and_then(|(kind, source)| (kind == TrustKind::WitnessAgreed).then_some(source))
    }

    fn checked_work(&self, who: &str, change: &CreatorStatChangeV1) -> Option<u64> {
        self.engine
            .records
            .iter()
            .rev()
            .filter_map(CanonicalRecord::receipt)
            .flat_map(|r| r.events().iter().rev())
            .filter(|e| {
                e.witnesses().contains(who) && e.witnesses().contains(&self.engine.seed.player)
            })
            .find_map(|e| {
                let Effect::CreatorDialogue(fx) = e.outcome() else {
                    return None;
                };
                if fx.checked_action.as_deref() != Some(&change.id) {
                    return None;
                }
                fx.gameplay
                    .iter()
                    .find(|g| g.kind == CreatorGameplayKind::Performed && g.title == change.phrase)
                    .map(|g| g.source)
            })
    }

    fn assigned_credit<'a>(
        &'a self,
        witness: &'a str,
        id: &str,
    ) -> Option<&'a CreatorGameplayEffect> {
        self.witnessed(witness).find(|g| {
            g.trust.as_ref().is_some_and(|t| {
                t.kind == TrustKind::CreditAssigned && t.subject.as_deref() == Some(id)
            })
        })
    }

    fn assign_credit(
        &self,
        who: &str,
        input: &str,
        source: u64,
        turn: &mut GameplayTurn,
    ) -> Option<()> {
        let (recipient, task) =
            following(input, &["i give credit to ", "i credit "])?.split_once(" for ")?;
        let rules = self.origin()?.creator_rules.as_ref()?;
        let work = rules
            .stats
            .iter()
            .flat_map(|s| &s.changes)
            .find(|c| c.action.is_some() && same_action(task, &c.phrase));
        let actor = self.engine.state.actors.get(who)?;
        let present = actor.name.eq_ignore_ascii_case(recipient)
            || recipient == "you"
            || actor
                .name
                .split_whitespace()
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case(recipient));
        let detail = if !present {
            "Ask the person you're crediting to sign for their part.".to_owned()
        } else if let Some(work) = work {
            if let Some(existing) = self.assigned_credit(&self.engine.seed.player, &work.id) {
                if existing.trust.as_ref().is_some_and(|t| t.observer == who) {
                    "My name is already on that work.".into()
                } else if self.assigned_credit(who, &work.id).is_some() {
                    "I witnessed the original signature. I won’t put a different name on it.".into()
                } else {
                    "I won’t sign for that work.".into()
                }
            } else if let Some(basis) = self.checked_work(who, work) {
                let detail = format!(
                    "I'll sign for my part. Put {} on the record for that work.",
                    actor.name
                );
                turn.social(
                    CreatorGameplayKind::Agreed,
                    "Work credited",
                    &detail,
                    source,
                    TrustRecord::at(TrustKind::CreditAssigned, who, Some(basis), Some(&work.id)),
                );
                turn.reply = Some(detail);
                return Some(());
            } else {
                "I can only sign for work I saw completed.".into()
            }
        } else {
            "Which completed job do you want me to sign for?".into()
        };
        turn.setback(&detail, source);
        Some(())
    }

    fn witnessed_work_here(&self, speaker: &str) -> Option<u64> {
        let player = &self.engine.seed.player;
        let here = &self.engine.state.actors.get(player)?.location;
        let mut place = here;
        for event in self
            .engine
            .records
            .iter()
            .rev()
            .filter_map(CanonicalRecord::receipt)
            .flat_map(|r| r.events().iter().rev())
        {
            match event.outcome() {
                Effect::Moved { actor, from, .. } if actor == player => place = from,
                Effect::CreatorDialogue(effects)
                    if place == here
                        && event.witnesses().contains(player)
                        && event.witnesses().contains(speaker) =>
                {
                    if let Some(work) =
                        effects.gameplay.iter().rev().find(|g| {
                            g.kind == CreatorGameplayKind::Performed && g.practical.is_some()
                        })
                    {
                        return Some(work.source);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn permits_credit(
        &self,
        speaker: &str,
        source: u64,
        change: &CreatorStatChangeV1,
        credit: &str,
        turn: &mut GameplayTurn,
    ) -> bool {
        let rules = self
            .origin()
            .and_then(|o| o.creator_rules.as_ref())
            .expect("checked action has creator rules");
        let named = credit.strip_prefix("named:");
        let work = rules
            .stats
            .iter()
            .flat_map(|s| &s.changes)
            .find(|c| c.id == named.unwrap_or(credit));
        let (basis, reason, confirmation) = if credit == "work:any" {
            (
                self.witnessed_work_here(speaker),
                "Let me see you put a practical method to work here first.".to_owned(),
                "I saw the work you did here. I can sign off on this.".to_owned(),
            )
        } else if let Some(tool) = credit.strip_prefix("object:") {
            (
                self.engine.witnessed_practical_credit(speaker, tool),
                format!("Let me see you use the {tool} for the job first."),
                format!("I saw what you did with the {tool}."),
            )
        } else if credit == "loan:return" {
            let loan = self.witnessed(speaker).find(|g| {
                g.trust
                    .as_ref()
                    .is_some_and(|t| t.kind == TrustKind::LoanKept)
            });
            let item = rules
                .keeper_loan
                .as_ref()
                .map_or("loan", |l| l.resource.as_str());
            (
                loan.map(|g| g.source),
                format!(
                    "Let me see the {item} returned or handed over on the lender's terms first."
                ),
                format!("I saw you honor the terms for the {item}."),
            )
        } else if let Some(w) = work {
            let label = w.phrase.trim_end_matches(['.', '!']);
            if named.is_some() {
                (self.assigned_credit(speaker, &w.id).filter(|g| g.trust.as_ref().is_some_and(|t| t.observer == speaker)).map(|g| g.source),
                    format!("I need my own signed credit for that job before I can approve this. The work to sign for was “{label}”."), "My name is on the work. I can sign off on this.".to_owned())
            } else {
                (self.checked_work(speaker, w),
                    format!("I have to see that earlier job through myself. The work I need to witness is “{label}”."), "I saw you complete the earlier job. I can sign off on this.".to_owned())
            }
        } else {
            return false;
        };
        let breach = self
            .witnessed(speaker)
            .find(|g| {
                g.trust
                    .as_ref()
                    .is_some_and(|t| t.observer == speaker && t.kind == TrustKind::LoanDiverted)
            })
            .map(|g| g.source)
            .filter(|s| credit != "work:any" && basis.is_some_and(|b| *s > b));
        if let Some(basis) = basis.filter(|_| breach.is_none()) {
            turn.social(
                CreatorGameplayKind::Lead,
                "Earlier work accepted",
                &confirmation,
                source,
                TrustRecord::at(
                    TrustKind::CreditAccepted,
                    speaker,
                    Some(basis),
                    Some(&change.id),
                ),
            );
            true
        } else {
            let detail = if breach.is_some() {
                "I saw our loan change hands after that work. I can't release this under those terms."
            } else {
                &reason
            };
            turn.setback(detail, source);
            turn.effects.last_mut().expect("recorded refusal").trust = Some(TrustRecord::at(
                TrustKind::CreditRequired,
                speaker,
                breach,
                Some(&change.id),
            ));
            false
        }
    }

    pub(super) fn permits(
        &self,
        state: &CreatorState,
        speaker: &str,
        source: u64,
        change: &CreatorStatChangeV1,
        turn: &mut GameplayTurn,
    ) -> bool {
        if turn.recipe.job_credit()
            && change
                .action
                .as_ref()
                .and_then(|check| check.required_credit.as_deref())
                .is_some_and(|credit| !self.permits_credit(speaker, source, change, credit, turn))
        {
            return false;
        }
        let Some(role) = change.action.as_ref().and_then(|check| check.trust_witness) else {
            return true;
        };
        let Some((witness, name)) = self.actor(role) else {
            turn.setback("The named witness is unavailable.", source);
            return false;
        };
        let history = self.history(speaker, state);
        let basis = history.map(|(_, source)| source);
        if matches!(history, Some((History::Kept, _))) {
            turn.social(
                CreatorGameplayKind::Lead,
                "Personal clearance",
                "You kept your word. I can authorize this with just the two of us.",
                source,
                TrustRecord::at(TrustKind::Trusted, speaker, basis, Some(&change.id)),
            );
            return true;
        }
        let consent = self.consent(witness, &change.id);
        let last_witness_objection = self
            .history(witness, state)
            .filter(|(value, _)| matches!(value, History::Broken));
        if let Some(accepted) = consent.filter(|at| {
            self.audience.contains(witness)
                && last_witness_objection.is_none_or(|(_, objection)| objection < *at)
        }) {
            let detail = format!("{name} stands witness as agreed. We can do this together.");
            turn.social(
                CreatorGameplayKind::Performed,
                "Witness countersigned",
                &detail,
                source,
                TrustRecord::at(
                    TrustKind::WitnessPresent,
                    witness,
                    Some(accepted),
                    Some(&change.id),
                ),
            );
            return true;
        }
        let reason = match history {
            Some((History::Broken, _)) => "An earlier agreement didn’t hold.",
            Some((History::Changed, _)) => "We changed the terms of our agreement.",
            _ => "We haven’t done this together before.",
        };
        let detail = if consent.is_some() && last_witness_objection.is_none() {
            format!("{reason} Bring {name} into this conversation, then we can go ahead.")
        } else {
            format!(
                "{reason} Ask {name} to witness this, then include them when you come back to me."
            )
        };
        turn.setback(&detail, source);
        turn.effects.last_mut().unwrap().trust = Some(TrustRecord::at(
            TrustKind::WitnessRequired,
            speaker,
            basis,
            Some(&change.id),
        ));
        false
    }

    pub(super) fn record_loan_outcome(
        &self,
        state: &CreatorState,
        who: &str,
        turn: &mut GameplayTurn,
        source: u64,
    ) {
        let Some(before) = self.engine.state.creator.as_ref() else {
            return;
        };
        for original in &before.custody {
            if original.holder_id != self.engine.seed.player
                || !original.allocation.starts_with("On loan from ")
            {
                continue;
            }
            let Some(after) = state.custody.iter().find(|item| {
                item.subject == original.subject
                    && item.source == source
                    && item.holder_id != original.holder_id
            }) else {
                continue;
            };
            let kept = after.holder_id == original.supplier_id;
            let kind = if kept {
                TrustKind::LoanKept
            } else {
                TrustKind::LoanDiverted
            };
            let detail = if kept {
                format!("You returned the {} to its lender.", original.display_name)
            } else {
                format!(
                    "The {} changed hands before its lender got it back.",
                    original.display_name
                )
            };
            turn.social(
                if kept {
                    CreatorGameplayKind::Returned
                } else {
                    CreatorGameplayKind::Entrusted
                },
                if kept {
                    "Loan honored"
                } else {
                    "Loan passed on"
                },
                &detail,
                source,
                TrustRecord::at(
                    kind,
                    &original.supplier_id,
                    Some(original.source),
                    Some(&original.subject),
                ),
            );
            if !kept && self.audience.contains(&original.supplier_id) && who != original.supplier_id
            {
                if let Some(reply) = &mut turn.reply {
                    reply.push_str(" Its lender saw the handoff.");
                }
            }
        }
    }

    fn loan_handoff(
        &self,
        state: &mut CreatorState,
        who: &str,
        input: &str,
        question: bool,
        source: u64,
        turn: &mut GameplayTurn,
    ) -> Option<()> {
        let permission = following(input, &["may i ", "can i ", "will you let me "]);
        let breach = following(
            input,
            &[
                "i break the loan terms and ",
                "i go against the loan terms and ",
            ],
        );
        if permission.is_none() && question {
            return None;
        }
        let action = permission.or(breach).or_else(|| input.strip_prefix("i "))?;
        let (item, to) =
            following(action, &["give ", "pass ", "hand ", "lend "])?.split_once(" to ")?;
        let people: Vec<_> = self
            .engine
            .state
            .actors
            .iter()
            .filter(|(id, a)| {
                *id != &self.engine.seed.player
                    && a.alive
                    && (a.name.eq_ignore_ascii_case(to)
                        || a.name
                            .split_whitespace()
                            .next()
                            .is_some_and(|first| first.eq_ignore_ascii_case(to)))
            })
            .collect();
        let [(recipient, receiver)] = people.as_slice() else {
            return None;
        };
        let index = state.custody.iter().position(|asset| {
            asset.holder_id == self.engine.seed.player
                && asset.allocation.starts_with("On loan from ")
                && action_terms(
                    item.trim_start_matches("the borrowed ")
                        .trim_start_matches("borrowed "),
                ) == action_terms(&asset.display_name)
        })?;
        let old = &state.custody[index];
        let lender = old.supplier_id.clone();
        if *recipient == &lender {
            return None;
        }
        let lender_name = &self.engine.state.actors.get(&lender)?.name;
        let loan_source = old.source;
        let mut basis = loan_source;
        let (kind, label, answer) = if permission.is_some() {
            if who != lender {
                (
                    TrustKind::LoanTerms,
                    "Lender's permission needed",
                    format!("Ask {lender_name} about changing the loan."),
                )
            } else if matches!(self.history(who, state), Some((History::Broken, _))) {
                (
                    TrustKind::LoanTerms,
                    "Original loan stands",
                    format!(
                        "Keep our original terms. Return the {} to me.",
                        old.display_name
                    ),
                )
            } else {
                (TrustKind::LoanRedirectAgreed, "Loan terms changed", format!("Yes. Hand the {} to {} while I'm there. I'll witness the change of custody.", old.display_name, receiver.name))
            }
        } else {
            let consent = self.witnessed(&lender).find(|e| {
                e.trust.as_ref().is_some_and(|t| {
                    t.kind == TrustKind::LoanRedirectAgreed
                        && t.observer == lender
                        && t.basis == Some(loan_source)
                        && t.subject.as_deref() == Some(recipient.as_str())
                })
            });
            let allowed = consent.is_some();
            if who != recipient.as_str() {
                (
                    TrustKind::LoanTerms,
                    "Handoff still open",
                    format!(
                        "Address {} to put the {} in their hands.",
                        receiver.name, old.display_name
                    ),
                )
            } else if breach.is_none() && (!allowed || !self.audience.contains(&lender)) {
                let message = if allowed {
                    format!("{lender_name} agreed to see the handoff. Include them here first.")
                } else {
                    format!(
                        "The {} is still on loan from {lender_name}. Ask them if I can hold it.",
                        old.display_name
                    )
                };
                (TrustKind::LoanTerms, "Loan terms apply", message)
            } else {
                let name = old.display_name.clone();
                let asset = &mut state.custody[index];
                asset.holder_id = (*recipient).clone();
                asset.holder = receiver.name.clone();
                asset.source = source;
                asset.witness = who.into();
                asset.witness_id = Some(who.into());
                let approved = allowed && self.audience.contains(&lender);
                asset.allocation = if approved {
                    format!("Held with {lender_name}'s permission")
                } else {
                    format!("Transferred outside the loan from {lender_name}")
                };
                turn.input_kind = CreatorInputKind::Action;
                if let Some(approval) = consent.filter(|_| approved) {
                    basis = approval.source;
                    (
                        TrustKind::LoanKept,
                        "Agreed handoff",
                        format!("I have the {name}. {lender_name} saw it change hands."),
                    )
                } else {
                    (
                        TrustKind::LoanDiverted,
                        "Loan terms broken",
                        format!("I have the {name} now. That changes who is holding it."),
                    )
                }
            }
        };
        let effect = match kind {
            TrustKind::LoanRedirectAgreed => CreatorGameplayKind::Agreed,
            TrustKind::LoanKept | TrustKind::LoanDiverted => CreatorGameplayKind::Entrusted,
            _ => CreatorGameplayKind::Setback,
        };
        turn.social(
            effect,
            label,
            &answer,
            source,
            TrustRecord::at(kind, &lender, Some(basis), Some(recipient)),
        );
        turn.reply = Some(answer);
        Some(())
    }

    pub(super) fn conversation(
        &self,
        state: &mut CreatorState,
        who: &str,
        text: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> Option<GameplayTurn> {
        let input = text
            .trim()
            .trim_end_matches(['.', '!', '?'])
            .to_lowercase()
            .replace('’', "'");
        let mut turn = GameplayTurn::recall(text, recipe);
        if recipe.academy_term()
            && self
                .personal_exchange(state, who, &input, text, source, &mut turn)
                .is_some()
        {
            return Some(turn);
        }
        if input.contains(['\n', ';', '"', '“', '”']) {
            return None;
        }
        if recipe.spoken_confidences() {
            if input.contains(['.', '?', '!'])
                || text.trim_end().ends_with('?')
                || input.split_whitespace().any(|word| matches!(word, "if" | "unless" | "or" | "but" | "and"))
            {
                return None;
            }
            let normalized = personal_review::confidence_reading(state, &self.engine.seed.player, &input);
            self.confidence(state, who, normalized.as_deref().unwrap_or(&input), source, &mut turn)?;
            return Some(turn);
        }
        let origin = self.origin()?;
        if recipe.job_credit()
            && !text.trim_end().ends_with('?')
            && self.assign_credit(who, &input, source, &mut turn).is_some()
        {
            return Some(turn);
        }
        if recipe.loan_terms()
            && self
                .loan_handoff(
                    state,
                    who,
                    &input,
                    text.trim_end().ends_with('?'),
                    source,
                    &mut turn,
                )
                .is_some()
        {
            return Some(turn);
        }
        if recipe.job_credit()
            && matches!(
                input.as_str(),
                "what did i credit you for"
                    | "what did you sign for"
                    | "did i give you credit"
                    | "what did i give you credit for"
            )
        {
            let signed = self.witnessed(who).find(|g| {
                g.trust
                    .as_ref()
                    .is_some_and(|t| t.kind == TrustKind::CreditAssigned && t.observer == who)
            });
            let job = signed
                .and_then(|g| g.trust.as_ref()?.subject.as_ref())
                .and_then(|id| {
                    origin
                        .creator_rules
                        .as_ref()?
                        .stats
                        .iter()
                        .flat_map(|s| &s.changes)
                        .find(|c| c.id == *id)
                });
            let detail = job.map_or_else(
                || "I haven’t signed for a job with you.".to_owned(),
                |c| {
                    format!(
                        "You gave me credit for the job we recorded as “{}”.",
                        c.phrase.trim_end_matches(['.', '!'])
                    )
                },
            );
            turn.social(
                CreatorGameplayKind::Lead,
                "Signed work",
                &detail,
                source,
                TrustRecord::at(
                    TrustKind::Recalled,
                    who,
                    signed.map(|g| g.source),
                    job.map(|c| c.id.as_str()),
                ),
            );
            turn.reply = Some(detail);
            return Some(turn);
        }
        if input.starts_with("what would convince you")
            || input.starts_with("what would it take")
            || input == "why not"
        {
            if recipe.job_credit() {
                let last = self.witnessed(who).find(|e| {
                    e.trust.as_ref().is_some_and(|t| {
                        t.observer == who
                            && matches!(
                                t.kind,
                                TrustKind::CreditRequired
                                    | TrustKind::WitnessRequired
                                    | TrustKind::CreditAccepted
                                    | TrustKind::CreditAssigned
                                    | TrustKind::Trusted
                            )
                    })
                });
                if let Some(prior) = last.filter(|e| {
                    e.trust
                        .as_ref()
                        .is_some_and(|t| t.kind == TrustKind::CreditRequired)
                }) {
                    turn.social(
                        CreatorGameplayKind::Lead,
                        "Work needed for clearance",
                        &prior.detail,
                        source,
                        TrustRecord::at(
                            TrustKind::Recalled,
                            who,
                            Some(prior.source),
                            prior.trust.as_ref()?.subject.as_deref(),
                        ),
                    );
                    turn.reply = Some(prior.detail.clone());
                    return Some(turn);
                }
            }
            if let Some(refusal) = self.witnessed(who).find(|effect| {
                effect.trust.as_ref().is_some_and(|trust| {
                    trust.observer == who && trust.kind == TrustKind::WitnessRequired
                })
            }) {
                let id = refusal.trust.as_ref()?.subject.as_deref()?;
                let rules = origin.creator_rules.as_ref()?;
                let action = rules
                    .stats
                    .iter()
                    .flat_map(|stat| &stat.changes)
                    .find(|c| c.id == id)?;
                let (_, name) = self.actor(action.action.as_ref()?.trust_witness?)?;
                let detail=format!("Ask {name} to witness the action, then bring them here. If you want to work alone, keep a promise you made to me while I can see it through.");
                turn.social(
                    CreatorGameplayKind::Lead,
                    "Terms for proceeding",
                    &detail,
                    source,
                    TrustRecord::at(TrustKind::Recalled, who, Some(refusal.source), Some(id)),
                );
                turn.reply = Some(detail);
                return Some(turn);
            }
        }
        if input.starts_with("why ") && (input.contains("witness") || input.contains("trust")) {
            let history = self.history(who, state);
            let detail = match history {
                Some((History::Kept, _)) => {
                    "You followed through when it counted. I can rely on that."
                }
                Some((History::Changed, _)) => {
                    "We agreed to change the terms. I want someone with us for the next handoff."
                }
                Some((History::Broken, _)) => {
                    "I saw an agreement break down. I need someone else here for the next handoff."
                }
                None => "We haven't had an agreement between us yet.",
            };
            turn.social(
                CreatorGameplayKind::Lead,
                "Reason for trust",
                detail,
                source,
                TrustRecord::at(TrustKind::Recalled, who, history.map(|(_, s)| s), None),
            );
            turn.reply = Some(detail.into());
            return Some(turn);
        }
        if input.starts_with("what did i promise") || input.starts_with("what have i promised") {
            if let Some(a) = state.agreements.iter().rev().find(|a| {
                a.listener == who && a.promisor_id.as_ref() == Some(&self.engine.seed.player)
            }) {
                if a.status == CreatorAgreementStatus::Broken {
                    let seen = self.witnessed(who).any(|e| e.source == a.source);
                    let detail = if seen {
                        format!("We had an agreement. {} You didn't keep it.", a.terms)
                    } else {
                        format!("Our agreement was: {}", a.terms)
                    };
                    turn.social(
                        CreatorGameplayKind::Lead,
                        "Remembered agreement",
                        &detail,
                        source,
                        TrustRecord::at(
                            TrustKind::Recalled,
                            who,
                            Some(if seen { a.source } else { a.id }),
                            None,
                        ),
                    );
                    turn.reply = Some(detail);
                    return Some(turn);
                }
            }
        }
        if let Some(subject) = following(
            &input,
            &[
                "will you witness me ",
                "will you witness ",
                "would you witness me ",
                "would you witness ",
                "will you stand witness for ",
                "please witness me ",
                "please witness ",
            ],
        ) {
            let rules = origin.creator_rules.as_ref()?;
            let change = rules.stats.iter().flat_map(|s| &s.changes).find(|c| {
                c.action.as_ref().and_then(|a| a.trust_witness).is_some()
                    && same_action(subject, &c.phrase)
            })?;
            let role = change.action.as_ref()?.trust_witness?;
            let (witness, name) = self.actor(role)?;
            if witness != who {
                turn.setback(
                    &format!("{name} is the witness you need. Ask them directly."),
                    source,
                );
                return Some(turn);
            }
            let stance = self.history(who, state);
            let objection = matches!(stance, Some((History::Broken, _)));
            let motive = rules
                .speaker_agendas
                .as_ref()
                .and_then(|roles| roles.get(role.index()))
                .and_then(|a| a.want.as_deref())
                .unwrap_or("I need to see this for myself.");
            let detail = if objection {
                format!("{motive} I won't stand witness after what happened between us. Keep a commitment to me first.")
            } else {
                format!(
                    "{motive} I can witness that. Bring me into the conversation when you do it."
                )
            };
            turn.social(
                if objection {
                    CreatorGameplayKind::Declined
                } else {
                    CreatorGameplayKind::Agreed
                },
                if objection {
                    "Witness declined"
                } else {
                    "Witness agreed"
                },
                &detail,
                source,
                TrustRecord::at(
                    if objection {
                        TrustKind::WitnessDeclined
                    } else {
                        TrustKind::WitnessAgreed
                    },
                    who,
                    stance.map(|(_, s)| s),
                    Some(&change.id),
                ),
            );
            turn.reply = Some(detail);
            return Some(turn);
        }
        let revise = following(
            &input,
            &[
                "i need more time to ",
                "i need an extension to ",
                "i renegotiate my promise to ",
            ],
        );
        let withdraw = following(
            &input,
            &[
                "i withdraw my promise to ",
                "i take back my promise to ",
                "i break my promise to ",
                "i won't keep my promise to ",
                "i can't keep my promise to ",
            ],
        );
        if let Some(task) = revise.or(withdraw) {
            if text.trim_end().ends_with('?') {
                return None;
            }
            let rules = origin.creator_rules.as_ref()?;
            let rule = rules
                .stats
                .iter()
                .flat_map(|s| &s.changes)
                .find(|c| same_action(task, &c.phrase))?;
            let pending = state.agreements.iter_mut().find(|a| {
                a.listener == who
                    && a.promisor_id.as_ref() == Some(&self.engine.seed.player)
                    && a.status == CreatorAgreementStatus::Agreed
                    && state.pending_actions.get(&a.id) == Some(&rule.id)
            });
            let Some(pending) = pending else {
                turn.setback("There isn't an open promise like that between us.", source);
                return Some(turn);
            };
            let kind = if revise.is_some() {
                TrustKind::TermsRevised
            } else {
                TrustKind::PromiseBroken
            };
            let (label, detail) = if revise.is_some() {
                if !pending.terms.ends_with("We agreed on more time.") {
                    pending.terms.push_str(" We agreed on more time.");
                }
                (
                    "Terms revised",
                    "All right. I’ll give you more time. The work is still yours to finish.",
                )
            } else {
                pending.status = CreatorAgreementStatus::Broken;
                state.pending_actions.remove(&pending.id);
                ("Promise withdrawn","Then I’ll stop counting on that promise. Bring someone to witness the next sensitive handoff.")
            };
            pending.source = source;
            turn.social(
                if revise.is_some() {
                    CreatorGameplayKind::Agreed
                } else {
                    CreatorGameplayKind::Declined
                },
                label,
                detail,
                source,
                TrustRecord::at(kind, who, Some(pending.id), Some(&rule.id)),
            );
            turn.reply = Some(detail.into());
            return Some(turn);
        }
        if text.trim_end().ends_with('?') {
            return None;
        }
        self.confidence(state, who, &input, source, &mut turn)?;
        Some(turn)
    }

    fn confidence(
        &self,
        state: &mut CreatorState,
        who: &str,
        input: &str,
        source: u64,
        turn: &mut GameplayTurn,
    ) -> Option<()> {
        if let Some(subject) = input
            .strip_prefix("i promise to keep ")
            .and_then(|s| {
                s.strip_suffix(" private")
                    .or_else(|| s.strip_suffix(" confidential"))
            })
            .filter(|s| !s.is_empty() && s.len() <= 140)
        {
            if self.audience.len() != 1 {
                turn.setback(
                    "Speak with me privately before promising to hold a confidence.",
                    source,
                );
                if turn.recipe.spoken_confidences() {
                    turn.effects.last_mut()?.title = "Private conversation needed".into();
                }
                return Some(());
            }
            if state.agreements.len() >= 24 {
                turn.setback(
                    "There are too many commitments to record another one.",
                    source,
                );
                return Some(());
            }
            if state.agreements.iter().any(|a| {
                a.listener == who
                    && a.status == CreatorAgreementStatus::Agreed
                    && a.terms == format!("Keep {subject} private.")
            }) {
                turn.reply = Some("That's still between us.".into());
                return Some(());
            }
            state.agreements.push(CreatorAgreement {
                id: source,
                partner: self.engine.state.actors.get(who)?.name.clone(),
                terms: format!("Keep {subject} private."),
                status: CreatorAgreementStatus::Agreed,
                source,
                listener: who.into(),
                partner_id: Some(who.into()),
                promisor_id: Some(self.engine.seed.player.clone()),
                action: None,
                reserve: false,
            });
            let detail = "I’m trusting you to keep that between us.";
            turn.social(
                CreatorGameplayKind::Agreed,
                "Confidence entrusted",
                detail,
                source,
                TrustRecord::at(TrustKind::ConfidenceGiven, who, Some(source), Some(subject)),
            );
            turn.reply = Some(detail.into());
            return Some(());
        }
        let refused = following(
            input,
            &[
                "i refuse to disclose ",
                "i decline to share ",
                "i refuse to share ",
            ],
        );
        if let Some(subject) = refused {
            let a = state.agreements.iter().find(|a| {
                a.status == CreatorAgreementStatus::Agreed
                    && a.promisor_id.as_ref() == Some(&self.engine.seed.player)
                    && (self.audience.len() > 1 || a.listener != who)
                    && a.terms
                        .strip_prefix("Keep ")
                        .and_then(|s| s.strip_suffix(" private."))
                        .is_some_and(|s| action_terms(s) == action_terms(subject))
            })?;
            let detail = "You declined to pass the private information on.";
            turn.social(
                CreatorGameplayKind::Fulfilled,
                "Confidence protected",
                detail,
                source,
                TrustRecord::at(
                    TrustKind::ConfidenceProtected,
                    &a.listener,
                    Some(a.id),
                    None,
                ),
            );
            turn.reply = Some(
                if who == a.listener {
                    "Thank you. You kept the details out of this conversation."
                } else {
                    "All right. Those details aren’t ours to ask for."
                }
                .into(),
            );
            return Some(());
        }
        let disclosure = following(
            input,
            &["i disclose ", "i share ", "i reveal ", "i announce "],
        )?;
        if let Some((_, addressed)) = disclosure.split_once(" with ") {
            if !self.audience.iter().any(|id| {
                self.engine.state.actors.get(id).is_some_and(|a| {
                    a.name.to_lowercase() == addressed
                        || a.name
                            .split_whitespace()
                            .next()
                            .is_some_and(|n| n.eq_ignore_ascii_case(addressed))
                })
            }) {
                turn.setback(
                    "Bring the person you intend to tell into this conversation first.",
                    source,
                );
                return Some(());
            }
        }
        let mut matches = state
            .agreements
            .iter_mut()
            .filter(|a| {
                a.status == CreatorAgreementStatus::Agreed
                    && (a.listener != who || self.audience.len() > 1)
                    && a.promisor_id.as_ref() == Some(&self.engine.seed.player)
            })
            .filter(|a| {
                a.terms
                    .strip_prefix("Keep ")
                    .and_then(|s| s.strip_suffix(" private."))
                    .is_some_and(|subject| {
                        let spoken = disclosure.split(" with ").next().unwrap_or(disclosure);
                        action_terms(spoken) == action_terms(subject)
                    })
            });
        let agreement = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        agreement.status = CreatorAgreementStatus::Broken;
        agreement.source = source;
        let detail = "You repeated the confidence in this conversation.";
        turn.social(
            CreatorGameplayKind::Shared,
            "Confidence disclosed",
            detail,
            source,
            TrustRecord::at(
                TrustKind::ConfidenceDisclosed,
                &agreement.listener,
                Some(agreement.id),
                None,
            ),
        );
        turn.reply = Some(
            if who == agreement.listener {
                "That was supposed to stay between us. I heard you share it."
            } else {
                "I've heard what you chose to share."
            }
            .into(),
        );
        Some(())
    }
}

pub(super) fn voice_clearance(turn: &mut GameplayTurn) {
    let Some(clearance) = turn.effects.iter().find(|e| {
        e.trust.as_ref().is_some_and(|t| {
            matches!(
                t.kind,
                TrustKind::Trusted | TrustKind::WitnessPresent | TrustKind::CreditAccepted
            )
        })
    }) else {
        return;
    };
    let response = turn.follow_through.as_mut().or(turn.reply.as_mut());
    if let Some(reply) = response {
        *reply = format!("{} {}", clearance.detail, reply);
    }
}
