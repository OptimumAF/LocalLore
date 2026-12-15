//! A later commission uses the character's earned qualification and its own
//! witnessed result. The keeper's offer, possession and the actual measurement
//! are separate acts. A proposed method remains the player's account.
use super::*;
use crate::story_authoring::{CreatorAdvancementRule, CreatorFollowOnRule};
use CreatorGameplayKind as K;
#[path = "creator_signal.rs"]
mod signal;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FollowOn {
    pub name: String,
    pub object: String,
    pub keeper: String,
    pub holder: String,
    pub next: String,
    pub source: u64,
    pub completed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obligation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finding_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approach: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal: Option<signal::Signal>,
    #[serde(skip)]
    supervised: Option<bool>,
    #[serde(skip)]
    duty: Option<u64>,
    #[serde(skip)]
    reliable: Option<bool>,
    #[serde(skip)]
    loan: Loan,
    #[serde(skip)]
    agreement: Option<u64>,
    #[serde(skip)]
    proposed_terms: Option<String>,
    #[serde(skip)]
    see_off: Option<u64>,
    #[serde(skip)]
    breach: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Loan {
    #[default]
    Awaiting,
    Offered,
    Carried,
    Together,
    Returned,
}
impl FollowOn {
    pub(super) fn returning_to_keeper(&self, text: &str, speaker_name: &str) -> bool {
        if self.loan != Loan::Carried || self.keeper != speaker_name || text.contains('?') {
            return false;
        }
        let input = words(text).collect::<Vec<_>>();
        if !affirmative(&input)
            || reported_speech(&input)
            || !starts(&input, &["i"])
            || !input.get(1).is_some_and(|v| {
                matches!(v.as_str(), "give" | "hand" | "return" | "pass" | "bring")
            })
            || !has_object(&input, &self.object)
        {
            return false;
        }
        // An explicit destination must be the keeper, not a place to take the object.
        if let Some(to) = input.iter().position(|word| word == "to") {
            return input.get(to + 1).is_some_and(|target| {
                target == "you" || words(&self.keeper).next().as_ref() == Some(target)
            });
        }
        input[1] == "return" || any(&input, "you back")
    }
    pub(super) fn keeper_reliability(&self) -> Option<(bool, u64)> {
        Some((self.reliable?, self.history_source?))
    }
    pub(super) fn supervised_finding(&self) -> Option<bool> {
        self.supervised
    }
    fn new(rule: &CreatorFollowOnRule, name: &str, source: u64) -> Self {
        Self {
            name: rule.name.clone(),
            object: rule.object.clone(),
            keeper: name.into(),
            holder: name.into(),
            next: format!("Ask {name} what the crew needs before departure."),
            source,
            completed: false,
            obligation: None,
            terms_source: None,
            finding: None,
            finding_source: None,
            approach: None,
            history_source: None,
            signal: None,
            supervised: None,
            duty: None,
            reliable: None,
            loan: Loan::Awaiting,
            agreement: None,
            proposed_terms: None,
            see_off: None,
            breach: None,
        }
    }
}
fn any(input: &[String], choices: &str) -> bool {
    choices.split_whitespace().any(|c| has(input, c))
}
fn phrase(input: &[String], name: &str) -> bool {
    let parts = words(name).collect::<Vec<_>>();
    !parts.is_empty() && input.windows(parts.len()).any(|w| w == parts)
}
fn has_object(input: &[String], name: &str) -> bool {
    phrase(input, name)
        || input
            .iter()
            .any(|w| w.len() >= 5 && words(name).any(|n| n.ends_with(w.as_str())))
}
fn returns_instrument(input: &[String], name: &str, performing: bool) -> bool {
    // “I turn the glass and return the stub” returns the stub. Only the
    // object of the transfer verb can satisfy the keeper's agreement.
    for (index, word) in input.iter().enumerate() {
        if !matches!(
            word.as_str(),
            "return" | "give" | "hand" | "pass" | "put" | "restore"
        ) {
            continue;
        }
        let tail = &input[index + 1..];
        let target = tail
            .iter()
            .take_while(|token| {
                !matches!(
                    token.as_str(),
                    "and"
                        | "then"
                        | "before"
                        | "while"
                        | "after"
                        | "when"
                        | "using"
                        | "with"
                        | "for"
                        | "beside"
                        | "under"
                        | "as"
                )
            })
            .take(6)
            .cloned()
            .collect::<Vec<_>>();
        if has_object(&target, name)
            || !performing
                && (target.first().is_some_and(|w| w == "it") || phrase(&target, "your instrument"))
        {
            return true;
        }
    }
    false
}
fn assents_to_loan(text: &str, keeper: &str, object: &str) -> bool {
    let first_name = words(keeper).next().unwrap_or_default();
    text.split(['.', '!', ';', '\n']).any(|clause| {
        if clause.contains(['?', '"', '“', '”']) {
            return false;
        }
        let tokens = words(clause).collect::<Vec<_>>();
        let mut reply = tokens.as_slice();
        if reply.first() == Some(&first_name) {
            reply = &reply[1..];
        }
        let line = reply.join(" ");
        if matches!(
            line.as_str(),
            "yes"
                | "yeah"
                | "sure"
                | "okay"
                | "agreed"
                | "deal"
                | "i agree"
                | "i accept"
                | "we agree"
                | "we accept"
                | "count me in"
                | "count us in"
                | "count on me"
                | "that works"
                | "that works for me"
                | "that works for us"
                | "you have a deal"
                | "we have a deal"
        ) {
            return true;
        }
        if matches!(
            reply.first().map(String::as_str),
            Some("yes" | "yeah" | "okay" | "sure" | "please")
        ) {
            reply = &reply[1..];
        }
        let line = reply.join(" ");
        if [
            "i accept your terms",
            "i accept those terms",
            "i accept the terms",
            "i accept the offer",
            "i accept your offer",
            "i agree to that",
            "i agree to the terms",
            "i agree to your terms",
            "come with me",
            "stay with me",
            "let s work together",
            "we ll work together",
        ]
        .iter()
        .any(|p| line == *p || line.starts_with(&format!("{p} ")))
        {
            return true;
        }
        [
            "hand me",
            "pass me",
            "give me",
            "lend me",
            "i take",
            "i ll take",
            "i borrow",
            "i ll borrow",
            "you keep",
            "you hold",
            "keep",
            "hold",
        ]
        .iter()
        .any(|prefix| {
            let Some(tail) = line.strip_prefix(prefix).and_then(|t| t.strip_prefix(' ')) else {
                return false;
            };
            let target = words(tail)
                .take_while(|w| {
                    !matches!(
                        w.as_str(),
                        "and" | "then" | "before" | "when" | "while" | "for" | "in" | "to"
                    )
                })
                .take(4)
                .collect::<Vec<_>>();
            matches!(target.as_slice(), [pronoun] if pronoun == "it") || has_object(&target, object)
        })
    })
}
fn affirmative(input: &[String]) -> bool {
    !any(
        input,
        "never not refuse deny pretend imagine might maybe if unless",
    ) && !input
        .windows(2)
        .any(|w| matches!(w[0].as_str(), "can" | "won" | "didn" | "don" | "isn") && w[1] == "t")
}
fn first_person(input: &[String]) -> bool {
    input
        .first()
        .is_some_and(|w| matches!(w.as_str(), "i" | "we" | "let" | "please"))
}
fn hypothetical(input: &[String], text: &str) -> bool {
    text.trim_end().ends_with('?')
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "could"
                    | "would"
                    | "can"
                    | "may"
                    | "what"
                    | "how"
                    | "which"
                    | "who"
                    | "why"
                    | "when"
                    | "if"
                    | "suppose"
            )
        })
}
fn reported_speech(input: &[String]) -> bool {
    input.windows(2).any(|pair| {
        matches!(pair[0].as_str(), "i" | "we")
            && matches!(
                pair[1].as_str(),
                "ask"
                    | "describe"
                    | "discuss"
                    | "explain"
                    | "imagine"
                    | "mention"
                    | "recall"
                    | "remember"
                    | "rehearse"
                    | "say"
                    | "tell"
                    | "wonder"
            )
    })
}
fn holder_line(f: &FollowOn) -> String {
    let verb = if f.loan == Loan::Carried {
        "hold"
    } else {
        "holds"
    };
    format!("{} {verb} the {}.", f.holder, f.object)
}
fn active(input: &[String], text: &str) -> bool {
    first_person(input)
        && !reported_speech(input)
        && affirmative(input)
        && !hypothetical(input, text)
        && !any(
            input,
            "promise later tomorrow someday planning intend wonder suggest propose will ll",
        )
}
fn method_is_measurable(text: &str) -> bool {
    let t = words(text).collect::<Vec<_>>();
    let interval = any(&t,"before after until between while when during start begins ends first last empty empties grain grains turn turns half halfway runs finishes finish edge drop falls flip invert falling elapsed interval")
        && any(&t,"time timing timed interval flow glass grains grain turn turns duration timer sand drops falling empty empties start finish expires flip invert runoff seconds minutes cycle rings bell");
    let trace = any(&t,"receipt receipts counterfoil slip slips copies copy note notes message reply replies answer answers mark marks initial initials signature tally tag ticket tickets token tokens number name word words stamp seal sealed halves signature stub stubs tally")
        && any(&t,"return returning returned returns back reaches received receiver receiving get gets sign signed match matched matching compare compare paired crosses crossing hand handoff handovers exchange swap count separate count countersign read reading check checkable echo stamp collect registers");
    interval && trace
}
fn has_spoken_return(t: &[String]) -> bool {
    any(t, "word words phrase phrases name names code reply answer password countersign")
        && any(t, "voice aloud hear heard hearing call calls called calling speak speaks spoken shout shoutback echo echoes repeat repeats readback reply")
        && any(t, "return returning returns returned back match matches matched matching compare comparing echo echoes repeat repeats")
}
fn can_measure(text: &str, recipe: CreatorRecipe) -> bool {
    if method_is_measurable(text) {
        return true;
    }
    let input = words(text).collect::<Vec<_>>();
    recipe.negotiated_instrument()
        && (has_spoken_return(&input) || any(&input, "docket dockets counterfoils chits chit"))
        && any(&input, "before after until between when while during times timed started ends elapsed")
        && any(&input, "sandglass timer time times timed grains grain interval count cycle seconds minutes")
        && any(&input, "match matches matched matching compare compared comparing returning return returns back")
}
fn spoken_observation(f: &FollowOn, method: &str, supervised: bool) -> Option<String> {
    let input = words(method).collect::<Vec<_>>();
    if !has_spoken_return(&input) {
        return None;
    }
    let reference = if any(&input, "docket dockets") {
        "the word on the outgoing docket"
    } else if any(&input, "code password countersign") {
        "the code you sent"
    } else if any(&input, "name names") {
        "the name you sent"
    } else {
        "the words you sent"
    };
    let start = if supervised {
        format!("{} starts the {} and listens with you.", f.keeper, f.object)
    } else {
        format!("You start the {} and listen.", f.object)
    };
    Some(format!("{start} A voice calls back before the time runs out. You compare what you heard with {reference}. They match. That puts an answering voice inside the interval."))
}
fn trace_name(method: &str) -> &str {
    let input = words(method).collect::<Vec<_>>();
    for (labels, name) in [
        ("halves half", "half"),
        ("counterfoil stubs stub", "stub"),
        ("tokens token", "token"),
        ("tag tags", "tag"),
        ("slip slips", "slip"),
        ("tickets ticket", "ticket"),
        ("copy copies", "copy"),
        ("note notes", "note"),
    ] {
        if any(&input, labels) {
            return name;
        }
    }
    "receipt"
}
fn linked(turn: &mut GameplayTurn, keeper: &str, basis: Option<u64>) {
    if let (Some(effect), Some(basis)) = (turn.effects.last_mut(), basis) {
        effect.conduct = Some(conduct::Conduct {
            kind: conduct::ConductKind::AccountRecalled,
            observer: keeper.into(),
            basis,
            account: None,
            goal: None,
        });
    }
}
fn receipt(
    turn: &mut GameplayTurn,
    kind: K,
    title: &str,
    detail: &str,
    source: u64,
    agreement: Option<u64>,
) {
    turn.record(kind, title, detail, source, agreement);
    turn.reply = Some(detail.into());
}
fn custody(state: &mut CreatorState, f: &FollowOn, id: &str, player: &str, source: u64) {
    let held = f.loan == Loan::Carried;
    let holder_id = if held { player } else { id };
    let subject = words(&f.object).collect::<Vec<_>>().join(" ");
    let item = CreatorCustody {
        name: f.object.clone(),
        holder: f.holder.clone(),
        allocation: if held {
            "On loan"
        } else if f.loan == Loan::Together {
            "Keeper accompanies you"
        } else {
            "In hand"
        }
        .into(),
        source,
        witness_id: Some(id.into()),
        witness: id.into(),
        subject: subject.clone(),
        display_name: f.object.clone(),
        holder_id: holder_id.into(),
        supplier_id: id.into(),
        quantity: 1,
    };
    if let Some(row) = state.custody.iter_mut().find(|c| c.subject == subject) {
        *row = item;
    } else {
        state.custody.push(item);
    }
}
fn pledge(
    state: &mut CreatorState,
    f: &mut FollowOn,
    id: &str,
    player: &str,
    text: &str,
    source: u64,
) {
    state.agreements.push(CreatorAgreement {
        id: source,
        partner: f.keeper.clone(),
        terms: text.into(),
        status: CreatorAgreementStatus::Agreed,
        source,
        listener: id.into(),
        partner_id: Some(id.into()),
        promisor_id: Some(player.into()),
        action: None,
        reserve: false,
    });
    f.obligation = Some(text.into());
}
fn close_pledge(
    state: &mut CreatorState,
    id: Option<u64>,
    source: u64,
    status: CreatorAgreementStatus,
) {
    if let Some(a) = id.and_then(|id| state.agreements.iter_mut().find(|a| a.id == id)) {
        a.status = status;
        a.source = source;
    }
}
struct Meeting<'a> {
    engine: &'a Engine,
    rule: &'a CreatorFollowOnRule,
    course: &'a CreatorAdvancementRule,
    keeper: String,
    present: bool,
    audience: &'a BTreeSet<String>,
    speaker: &'a str,
    source: u64,
    recipe: CreatorRecipe,
}
impl Meeting<'_> {
    fn record_finding(
        &self,
        state: &mut CreatorState,
        f: &mut FollowOn,
        turn: &mut GameplayTurn,
        finding: String,
        title: &str,
    ) -> Option<()> {
        let resource = state
            .stats
            .iter()
            .find(|s| s.id == self.course.effort_stat && s.value > s.min)?;
        let effort_name = resource.name.clone();
        let effort_id = resource.id.clone();
        f.finding = Some(finding.clone());
        f.finding_source = Some(self.source);
        f.supervised = Some(f.loan == Loan::Together);
        let a = state.advancement.as_mut()?;
        a.xp = a.xp.checked_add(self.rule.xp)?;
        a.level = 1 + a.xp / a.xp_per_level;
        let reason = format!(
            "{}: {} XP. {} −1. Character level {}.",
            self.rule.name, self.rule.xp, effort_name, a.level
        );
        a.last_change = Some(reason.clone());
        a.last_source = Some(self.source);
        turn.course_delta = Some((effort_id, -1, reason.clone()));
        f.next = if f.loan == Loan::Carried {
            format!(
                "Return the {} to {} under your bargain.",
                f.object, f.keeper
            )
        } else {
            format!("Close the joint watch with {}.", f.keeper)
        };
        let reply = format!("{finding} You spend one {}. {reason}", effort_name);
        receipt(turn, K::Applied, title, &reply, self.source, f.agreement);
        if let (Some(effect), Some(method)) = (turn.effects.last_mut(), f.approach.as_deref()) {
            effect.detail = format!("Method: “{method}” {finding} {reason}");
        }
        Some(())
    }
    fn basis(&self, id: Option<u64>) -> Option<u64> {
        id.filter(|id| {
            self.engine.receipts().iter().any(|r| {
                r.events()
                    .iter()
                    .any(|e| e.sequence() == *id && self.audience.is_subset(e.witnesses()))
            })
        })
    }
    fn update(
        &self,
        state: &mut CreatorState,
        f: &mut FollowOn,
        text: &str,
        turn: &mut GameplayTurn,
    ) -> Option<()> {
        let rule = self.rule;
        let player = self.engine.seed.player.as_str();
        let id = self.keeper.as_str();
        let source = self.source;
        let input = words(text).collect::<Vec<_>>();
        let has = |v: &str| any(&input, v);
        let object = has_object(&input, &rule.object);
        let at_keeper = self.speaker == id && self.present;
        let keeper_hears = self.present && self.audience.contains(id);
        let asking = hypothetical(&input, text);
        let measures_in_later_clause = self.recipe.negotiated_instrument()
            && !hypothetical(&input, text)
            && !reported_speech(&input)
            && !text.contains(['"', '“', '”'])
            && text.split(['.', '!', ';', '\n']).skip(1).any(|clause| {
                let tokens = words(clause).collect::<Vec<_>>();
                active(&tokens, clause) && phrase(&tokens, &self.course.ability)
            });
        let doing = active(&input, text) || measures_in_later_clause;
        let ability = phrase(&input, &self.course.ability);
        let conditions=has("comfortable convince convince proof reassure need conditions terms trust requirement willing risk");
        let borrowing_word = has("borrow borrowing lend lending loan loans");
        let borrow = borrowing_word && (object || has("it yours"))
            || object && has("spare permission take carry handover have use hold");
        let topic = object
            || ability
            || has("assignment commission shift job departure departing duty headcount")
            || phrase(&input, "next crossing");
        let carried = f.loan == Loan::Carried;
        let together = f.loan == Loan::Together;
        let offered = f.loan == Loan::Offered;
        let watching = has("call announce signal check read watch count")
            && has(
                "change time turn falls empties last runs grain grains readout tick flip interval",
            );
        let promise = has("promise pledge will ll") || phrase(&input, "count on me");
        let withdraw = has("withdraw abandon leave quit break refuse")
            || phrase(&input, "can t keep")
            || phrase(&input, "won t")
            || phrase(&input, "someone else");
        let return_it = (object || has("it back yours instrument") || phrase(&input, "your hands"))
            && (has("return handback restore give hand pass put")
                && (has("return back handback restore") || phrase(&input, "to you")));
        let legacy_accept = has("accept agree yes deal count")
            || phrase(&input, "hand me")
            || phrase(&input, "lend it")
            || phrase(&input, "take it")
            || phrase(&input, "come with")
            || phrase(&input, "stay with")
            || phrase(&input, "keep the glass")
            || phrase(&input, "you hold")
            || phrase(&input, "you keep");
        let accept = if self.recipe.explicit_loan_assent() {
            assents_to_loan(text, &f.keeper, &f.object)
        } else {
            legacy_accept
        };
        // While negotiating a specific instrument, a conditional change of hand,
        // place or deadline refers to that live offer. A new object is separate.
        let live_handoff = self.recipe.negotiated_instrument()
            && at_keeper
            && (offered || together || carried)
            && asking
            && (object
                || [
                    "take it",
                    "carry it",
                    "borrow it",
                    "bring it",
                    "have it",
                    "hold it",
                    "use it",
                    "return it",
                    "you hold",
                    "you keep",
                ]
                .iter()
                .any(|p| phrase(&input, p)));
        let new_terms = live_handoff
            && (promise
                || has(
                    "if provided unless just until instead rather only beside together alongside",
                )
                || phrase(&input, "right back"));
        let alternative = new_terms
            || has("instead rather")
            || phrase(&input, "change the terms")
            || phrase(&input, "what if")
            || phrase(&input, "how about")
            || phrase(&input, "provided that");
        let planning = has("propose suggest plan idea try compare") && !doing
            || asking && (ability || (object && !borrow));
        let performing = (ability
            || f.approach.is_some()
                && (phrase(&input, "run it")
                    || phrase(&input, "do it")
                    || phrase(&input, "run the")
                    || phrase(&input, "try it")))
            && (doing
                || input.first().is_some_and(|w| w == "use") && affirmative(&input) && !asking);
        let report_question = asking
            && has("who where whose holding holder custody has")
            && object
            && !has("lend borrow could would");
        let completed_note = at_keeper
            && !asking
            && has("finished done completed closed")
            && has("notes note review reviewing");
        if completed_note {
            let goal = state.goal.as_ref().filter(|g| {
                g.status == CreatorGoalStatus::Active
                    && words(&g.title).any(|t| matches!(t.as_str(), "notes" | "note" | "review"))
            })?;
            let reviewed = handoff::witnessed(self.engine, id, self.audience)
                .flat_map(|fx| fx.gameplay.iter().rev())
                .find(|e| {
                    e.source >= goal.source
                        && e.trust.as_ref().is_some_and(|t| {
                            t.kind == trust::TrustKind::ReviewRead && t.observer == id
                        })
                });
            if let Some(review) = reviewed {
                let g = state.goal.as_mut()?;
                g.status = CreatorGoalStatus::Completed;
                g.source = source;
                receipt(
                    turn,
                    K::GoalCompleted,
                    "Review closed",
                    &format!("I read your line. We can put ‘{}’ away now.", g.title),
                    source,
                    None,
                );
                linked(turn, id, Some(review.source));
            } else {
                receipt(
                    turn,
                    K::Lead,
                    "Review still open",
                    "Bring me the note first. I can only sign for a line I've heard.",
                    source,
                    None,
                );
            }
        } else if report_question && !at_keeper {
            let source_known = state
                .custody
                .iter()
                .find(|row| row.name == f.object)
                .and_then(|row| self.basis(Some(row.source)));
            let answer = if source_known.is_some() {
                format!(
                    "I saw who held the {} at the handoff: {}.",
                    f.object, f.holder
                )
            } else {
                format!(
                    "I didn't see where the {} last changed hands. Ask {}.",
                    f.object, f.keeper
                )
            };
            receipt(
                turn,
                K::Lead,
                "Last witnessed handoff",
                &answer,
                source,
                None,
            );
            linked(turn, self.speaker, source_known);
        } else if report_question && at_keeper {
            receipt(
                turn,
                K::Lead,
                "Instrument in hand",
                &format!("{} {}", holder_line(f), f.next),
                source,
                None,
            );
        } else if (!at_keeper && borrow && asking)
            || (!keeper_hears && (return_it || performing) && !carried)
        {
            receipt(
                turn,
                K::Setback,
                "Keeper needed",
                &format!(
                    "You need {} at {} for the {}. Ask them there.",
                    f.keeper, rule.place, f.object
                ),
                source,
                None,
            );
        } else if !self.present && (return_it || performing) && carried {
            receipt(
                turn,
                K::Setback,
                "Return to the assignment",
                &format!(
                    "The {} is still with you. The agreed check takes place at {}.",
                    f.object, rule.place
                ),
                source,
                None,
            );
        } else if at_keeper
            && f.duty.is_some()
            && f.reliable.is_none()
            && !asking
            && (withdraw || watching && doing)
        {
            let kept = !withdraw;
            close_pledge(
                state,
                f.duty,
                source,
                if kept {
                    CreatorAgreementStatus::Fulfilled
                } else {
                    CreatorAgreementStatus::Broken
                },
            );
            f.reliable = Some(kept);
            f.history_source = Some(source);
            f.obligation = None;
            f.next = format!("Ask {} whether you may take the {}.", f.keeper, f.object);
            receipt(
                turn,
                if kept { K::Fulfilled } else { K::Declined },
                if kept { "Watch kept" } else { "Watch released" },
                if kept {
                    "There. You called the change where I could hear it. I can leave that watch with you."
                } else {
                    "Right. I'll call the change myself. Next time I'll keep the instrument in reach."
                },
                source,
                f.duty,
            );
        } else if at_keeper
            && watching
            && promise
            && !asking
            && affirmative(&input)
            && !carried
            && !together
            && f.duty.is_none()
        {
            if state.agreements.len() >= 64 {
                return None;
            }
            pledge(state, f, id, player, text, source);
            f.duty = Some(source);
            f.next = "Call the change where the keeper can hear, or renegotiate the watch.".into();
            receipt(turn,K::Agreed,"Watch promised","I'll listen for you. Call the change as you see it; I'll stay here for this first one.",source,Some(source));
        } else if at_keeper && (borrow || topic) && conditions && asking {
            let reply = if f.reliable == Some(true) {
                format!("You called the change in front of me. I'll lend you the {} for a run if you bring it straight back. What return can you stand by?",f.object)
            } else if f.reliable == Some(false) {
                format!("I took over the change when you stood down. I'll keep the {} in my hand this time. Make your check beside me.",f.object)
            } else {
                format!("I've got the {} here. I need someone who'll call the change before departure. Take the first watch with me so I can hear your call, or work alongside me while I hold it.",f.object)
            };
            if f.loan == Loan::Awaiting && f.duty.is_none() {
                f.next = format!(
                    "Take the first watch with {}, or ask to work beside them.",
                    f.keeper
                );
            }
            receipt(turn, K::Lead, "Keeper's conditions", &reply, source, None);
            linked(turn, id, self.basis(f.history_source));
        } else if f.completed
            && at_keeper
            && (topic
                || has("next help trust ready tomorrow later offer thanks thank again bargain"))
            && !performing
            && !return_it
        {
            let reply = if f.breach.is_some() {
                format!("I've got the {} again. You kept it past the handoff we agreed. I'll hold it myself on the next run; you're welcome to work beside me.",f.object)
            } else if f.reliable == Some(true) {
                format!("Back where you said it'd be. I'll set the {} aside for you on the next run; you can take the first watch.",f.object)
            } else {
                format!("We finished that one side by side. I'll take the first watch with you again; the {} stays with me.",f.object)
            };
            receipt(
                turn,
                K::Lead,
                "Keeper takes the next watch",
                &reply,
                source,
                None,
            );
            linked(turn, id, self.basis(f.breach.or(f.see_off)));
        } else if carried
            && at_keeper
            && !asking
            && f.breach.is_none()
            && (return_it && (withdraw || !affirmative(&input))
                || (object || has("it")) && has("keeping keep") && has("past beyond overnight"))
        {
            close_pledge(state, f.agreement, source, CreatorAgreementStatus::Broken);
            f.reliable = Some(false);
            f.history_source = Some(source);
            f.breach = Some(source);
            f.next = format!(
                "Bring the {} back to {} before asking for another run.",
                f.object, f.keeper
            );
            f.obligation = Some(format!("Return the overdue {} to {}.", f.object, f.keeper));
            receipt(turn,K::Setback,"Handoff missed",&format!("You said you would bring the {} back. It's still with you. I need it in my hands before I'll agree to another run.",f.object),source,f.agreement);
            linked(turn, id, self.basis(f.terms_source));
        } else if carried && f.breach.is_some() && (performing || borrow && asking) {
            receipt(
                turn,
                K::Setback,
                "Handoff overdue",
                &format!(
                    "The {} is still with you, but the keeper has withdrawn permission. {}",
                    f.object, f.next
                ),
                source,
                f.agreement,
            );
            linked(turn, id, self.basis(f.breach));
        } else if at_keeper && borrow && asking && !alternative && !planning {
            if carried || together {
                receipt(
                    turn,
                    K::Lead,
                    "Instrument already held",
                    &format!("{} has the {} for this run. {}", f.holder, f.object, f.next),
                    source,
                    None,
                );
            } else {
                let solo = f.reliable == Some(true);
                let terms = if solo {
                    format!("You called the last change with me. Yes, take the {} for one run and bring it back before departure. Does that work?",f.object)
                } else if f.reliable == Some(false) {
                    format!("I had to take over that call. The {} stays in my hand. I'll work beside you if you make the check here before departure.",f.object)
                } else {
                    format!("I'd rather see a run first. Use the {} with me here, or take the first watch and let me hear you call the change.",f.object)
                };
                f.loan = Loan::Offered;
                f.terms_source = Some(source);
                f.proposed_terms = Some(if solo {
                    format!(
                        "Bring the {} back to {} before departure.",
                        f.object, f.keeper
                    )
                } else {
                    format!(
                        "Work with {} at {}; {} retains the {}.",
                        f.keeper, rule.place, f.keeper, f.object
                    )
                });
                f.next=format!("Accept {}'s terms, suggest a different handoff, or leave the instrument with them.",f.keeper);
                receipt(
                    turn,
                    K::Proposed,
                    "Loan terms offered",
                    &terms,
                    source,
                    None,
                );
                linked(turn, id, self.basis(f.history_source));
            }
        } else if new_terms && (together || carried) {
            let reply = if together {
                format!("I'm holding the {} for this watch. I'll help you make the check here at {}. Can we do it side by side?",f.object,rule.place)
            } else {
                format!("You already have the {} for one run. Bring it back to me before departure. If the handoff needs to change, let's settle that before starting another run.",f.object)
            };
            receipt(
                turn,
                K::Lead,
                "Current loan terms",
                &reply,
                source,
                f.agreement,
            );
            linked(turn, id, self.basis(f.terms_source));
        } else if at_keeper && offered && (alternative || promise && return_it) && !performing {
            if f.reliable != Some(true) && !has("together beside alongside stay keep hold witness")
            {
                let reply = if new_terms {
                    format!("Even for that short a run I'd have to let the {} out of my sight. I'll keep it until departure. Show me where you want the reading; we can check together here at {}.", f.object, rule.place)
                } else {
                    format!("A different deadline won't settle who's watching. Leave the {} with me; we can check your result together.",f.object)
                };
                receipt(
                    turn,
                    K::Setback,
                    "Keeper's counteroffer",
                    &reply,
                    source,
                    None,
                );
                if new_terms {
                    linked(turn, id, self.basis(f.history_source.or(f.terms_source)));
                }
            } else {
                let supervised = f.reliable != Some(true) || has("beside alongside together");
                let terms = if supervised {
                    format!(
                        "{} keeps the {} and witnesses this run. Your terms: “{}”",
                        f.keeper, f.object, text
                    )
                } else {
                    format!(
                        "Return the {} to {}. Your terms: “{}”",
                        f.object, f.keeper, text
                    )
                };
                f.proposed_terms = Some(terms);
                f.terms_source = Some(source);
                receipt(
                    turn,
                    K::Proposed,
                    "Revised loan terms",
                    &format!("That will do. “{text}” Is that what we're agreeing to?"),
                    source,
                    None,
                );
            }
        } else if at_keeper && offered && !asking && !withdraw && accept && affirmative(&input) {
            if state.agreements.len() >= 64 {
                return None;
            }
            let supervised = f.reliable != Some(true)
                || has("beside together alongside")
                || phrase(&input, "you keep")
                || phrase(&input, "you hold")
                || f.proposed_terms
                    .as_deref()
                    .is_some_and(|t| t.contains("witnesses this run"));
            let terms = f.proposed_terms.clone()?;
            f.breach = None;
            f.loan = if supervised {
                Loan::Together
            } else {
                Loan::Carried
            };
            f.holder = if supervised {
                f.keeper.clone()
            } else {
                "You".into()
            };
            f.agreement = Some(source);
            f.next = format!(
                "Decide what to measure with the {} and {}.",
                f.object, self.course.ability
            );
            pledge(state, f, id, player, &terms, source);
            custody(state, f, id, player, source);
            let reply = if supervised {
                format!("I'll hold the {} where we both can see. You handle the proof. What would you compare?",f.object)
            } else {
                format!("Here. I put the {} in your hands. What will you measure before you bring it back?",f.object)
            };
            receipt(
                turn,
                K::Entrusted,
                "Instrument assigned",
                &reply,
                source,
                Some(source),
            );
            linked(turn, id, self.basis(f.terms_source));
        } else if at_keeper && offered && !asking && withdraw {
            f.loan = Loan::Awaiting;
            f.proposed_terms = None;
            f.next = "Choose another method or return to the keeper to propose new terms.".into();
            receipt(
                turn,
                K::Declined,
                "Loan declined",
                "Your call. I'll keep it here while you decide.",
                source,
                None,
            );
        } else if at_keeper
            && !asking
            && !promise
            && (return_it
                && affirmative(&input)
                && !reported_speech(&input)
                && returns_instrument(&input, &f.object, performing)
                || together
                    && (phrase(&input, "close the watch") || phrase(&input, "end the watch")))
            && (carried || together)
        {
            let observed = f.finding.is_some();
            let old = f.agreement;
            if f.breach.is_none() {
                close_pledge(state, old, source, CreatorAgreementStatus::Fulfilled);
            }
            f.obligation = None;
            f.loan = if observed {
                Loan::Returned
            } else {
                Loan::Awaiting
            };
            f.completed = observed;
            f.see_off = Some(source);
            f.holder = f.keeper.clone();
            custody(state, f, id, player, source);
            f.next = if observed {
                format!("Ask {} what they will do on the next run.", f.keeper)
            } else {
                format!("The {} is back with {}. Arrange another attempt if you want to finish the check.",f.object,f.keeper)
            };
            receipt(
                turn,
                K::Returned,
                if observed {
                    "Watch closed"
                } else {
                    "Instrument returned"
                },
                &format!(
                    "{} The {} is back under my watch. {}",
                    if carried {
                        "I take it back from you."
                    } else {
                        "I close out our joint watch."
                    },
                    f.object,
                    if observed {
                        "I can pass the finding to the crew."
                    } else {
                        "We have no reading to pass on yet."
                    }
                ),
                source,
                old,
            );
            linked(turn, id, self.basis(old));
        } else if self.recipe.observed_signals() && signal::resolve(self, f, state, text, turn) {
            // The physical run or its discussion has a separate witnessed receipt.
        } else if ability && reported_speech(&input) && !performing && !planning {
            let effort = state
                .stats
                .iter()
                .find(|row| row.id == self.course.effort_stat)?;
            receipt(
                turn,
                K::Lead,
                "Technique discussed",
                &format!(
                    "{} costs one {} when you make the check. {} {}",
                    self.course.ability,
                    effort.name,
                    holder_line(f),
                    f.next
                ),
                source,
                None,
            );
        } else if performing && f.finding_source.is_some() {
            receipt(
                turn,
                K::Lead,
                "Assignment already measured",
                &format!(
                    "That run is already recorded. {} {}",
                    f.finding.as_deref().unwrap_or(""),
                    f.next
                ),
                source,
                None,
            );
        } else if (performing
            || planning && (topic || f.approach.is_some() || offered || carried || together))
            && (keeper_hears || carried && self.present)
        {
            if !performing {
                f.approach = Some(text.into());
                let response = if can_measure(text, self.recipe) {
                    "Which interval and which returning mark you check are clear. Put it into practice when you're ready."
                } else {
                    "Give me two things I can check: what starts and ends the interval, and what comes back from the receiver."
                };
                receipt(turn, K::Proposed, "Method proposed", response, source, None);
            } else if !carried && !together {
                receipt(turn,K::Setback,"Instrument permission needed",&format!("I still have the {}. Ask me about borrowing it or using it beside me before you begin.",f.object),source,None);
            } else {
                let method = if can_measure(text, self.recipe) {
                    Some(text)
                } else {
                    f.approach
                        .as_deref()
                        .filter(|p| can_measure(p, self.recipe))
                };
                if let Some(method) = method {
                    let resource = state
                        .stats
                        .iter()
                        .find(|s| s.id == self.course.effort_stat)?;
                    if resource.value <= resource.min {
                        receipt(
                            turn,
                            K::Setback,
                            "More effort needed",
                            &format!(
                                "You need one available {} to finish this check.",
                                resource.name
                            ),
                            source,
                            None,
                        );
                    } else {
                        let trace = trace_name(method);
                        let spoken = self
                            .recipe
                            .negotiated_instrument()
                            .then(|| spoken_observation(f, method, together))
                            .flatten();
                        let observation = if let Some(observation) = spoken {
                            observation
                        } else if together {
                            format!("{} marks the start of the interval on the {} and calls its end. Between the two calls you receive the {} back and countercheck its mark. Both of you can point to the same return.", f.keeper, f.object, trace)
                        } else {
                            format!("You start the {} and put your mark on the outgoing {}. Its mate comes back marked before the interval ends. You set the two side by side; the marks correspond. The keeper can inspect the pair afterward.", f.object, trace)
                        };
                        let measured = format!("{observation} {}", rule.limit);
                        f.approach = Some(method.to_owned());
                        let consequence = if together {
                            &rule.supervised_result
                        } else {
                            &rule.independent_result
                        };
                        let finding = format!("{measured} {consequence}");
                        self.record_finding(state, f, turn, finding, "Assignment finding")?;
                    }
                } else {
                    receipt(turn,K::Lead,"Evidence still needed","Which two moments will you time, and which returned mark can someone else check? Tell me how you would use them together.",source,None);
                }
            }
        } else if at_keeper
            && (topic && asking
                || (phrase(&input, "what next")
                    || phrase(&input, "what now")
                    || phrase(&input, "next job")))
        {
            receipt(
                turn,
                K::Lead,
                "Assignment briefing",
                &format!(
                    "{} {} {} {}",
                    rule.problem,
                    holder_line(f),
                    rule.evidence,
                    f.next
                ),
                source,
                None,
            );
        } else if object
            && doing
            && !performing
            && carried
            && has("give hand transfer pass drop leave sell place set")
        {
            receipt(turn,K::Setback,"Loan still in your hands",&format!("The {} is on loan to you. Bring it back to {} or ask them to change the handoff.",f.object,f.keeper),source,f.agreement);
        } else if object && doing && !performing && !carried {
            receipt(
                turn,
                K::Setback,
                "Keeper holds the instrument",
                &format!(
                    "I've still got the {} in my hand. Ask about the handoff before moving it.",
                    f.object
                ),
                source,
                None,
            );
        } else {
            return None;
        }
        f.source = source;
        Some(())
    }
}
pub(super) fn resolve(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let rules = engine.seed.initial_world.as_ref()?.creator_rules.as_ref()?;
    let rule = rules.follow_on.as_ref()?;
    let course = rules.advancement.as_ref()?;
    let previous = state.advancement.as_ref()?;
    if previous.performance_source.is_none()
        || previous.invitation_answer.is_none()
        || previous.rank < 2
        || text.trim_start().starts_with(['"', '“', '‘'])
    {
        return None;
    }
    let index = rule.keeper.index();
    let id = format!("a-{}-{}", engine.seed.id.strip_prefix("world-")?, index + 1);
    let actor = engine.state.actors.get(&id)?;
    let player = engine.state.actors.get(&engine.seed.player)?;
    let at_site = player
        .location
        .rsplit_once('-')
        .and_then(|(_, n)| n.parse::<usize>().ok())
        .and_then(|index| {
            engine
                .seed
                .initial_world
                .as_ref()?
                .accepted
                .locations
                .get(index)
        })
        .is_some_and(|l| l.name.eq_ignore_ascii_case(&rule.place));
    let present = actor.location == player.location && at_site && actor.alive;
    let initial = state.follow_on.is_none();
    if initial && (!present || speaker != id) {
        return None;
    }
    let mut f = state
        .follow_on
        .clone()
        .unwrap_or_else(|| FollowOn::new(rule, &actor.name, source));
    let mut turn = GameplayTurn::recall(text, recipe);
    turn.social_reply = true;
    let meeting = Meeting {
        engine,
        rule,
        course,
        keeper: id.clone(),
        present,
        audience,
        speaker,
        source,
        recipe,
    };
    meeting.update(state, &mut f, text, &mut turn)?;
    let offered = turn.effects.iter().any(|e| e.title == "Loan terms offered");
    if offered {
        if let Some(effect) = turn.effects.last_mut() {
            if let Some(c) = effect.conduct.as_mut() {
                c.kind = conduct::ConductKind::RoleOffered;
            }
        }
    }
    if offered
        || turn
            .effects
            .iter()
            .any(|e| e.title == "Keeper's conditions")
    {
        if let Some(opener) = rules
            .speaker_agendas
            .as_ref()
            .and_then(|a| a.get(index))
            .and_then(|agenda| agenda.voice_examples.first())
            .and_then(|line| line.split_once('.'))
            .map(|(line, _)| line.trim())
            .filter(|line| !line.is_empty() && line.split_whitespace().count() <= 6)
        {
            turn.reply = turn.reply.map(|answer| format!("{opener}. {answer}"));
        }
    }
    if initial {
        custody(state, &f, &id, &engine.seed.player, source);
        if !turn
            .reply
            .as_deref()
            .is_some_and(|r| r.starts_with(&rule.problem))
        {
            turn.reply = turn
                .reply
                .map(|reply| format!("{} {}\n\n{reply}", rule.problem, rule.evidence));
        }
    }
    state.follow_on = Some(f);
    Some(turn)
}
