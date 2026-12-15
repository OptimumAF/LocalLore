//! A keeper can delegate a duty; amending a different crew's record needs its own authority.
use super::*;
#[path = "watch_conversation.rs"]
mod conversation;
use crate::story_authoring::{CreatorKeeperRoleV1, CreatorLaterAssignmentRule, CreatorRulesV1};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Offered,
    Declined,
    Assigned,
    Proposed,
    Approved,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Watch {
    pub index: usize,
    pub name: String,
    pub stage: Stage,
    pub authority: String,
    pub keeper: String,
    pub responsibility: String,
    pub prior_condition: String,
    pub responsibility_source: u64,
    pub finding_source: u64,
    pub offer_source: u64,
    pub source: u64,
    pub next: String,
    pub waiting: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worker: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_reader: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_by: Option<String>,
    #[serde(skip)]
    invitation: Option<ArrivalInvitation>,
    #[serde(skip)]
    worker_id: Option<String>,
    #[serde(skip)]
    report_source: Option<u64>,
    #[serde(skip)]
    worker_read_instruction: Option<u64>,
    #[serde(skip)]
    shared_with: BTreeSet<String>,
    #[serde(skip)]
    briefed: BTreeSet<String>,
    #[serde(skip)]
    authority_read_proposal: bool,
    #[serde(skip)]
    authority_read_check: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ArrivalInvitation {
    location: String,
    voices: Vec<(String, String)>,
}

pub(crate) fn arrival(state: &mut Projection, player: &str, to: &str) -> Option<(String, String)> {
    let watch = state.creator.as_mut()?.watch.as_mut()?;
    let invitation = watch.invitation.as_ref()?;
    if watch.stage != Stage::Assigned || invitation.location != to {
        return None;
    }
    let voice = invitation
        .voices
        .iter()
        .find(|(id, _)| {
            id != player
                && state
                    .actors
                    .get(id)
                    .is_some_and(|a| a.alive && a.location == to)
        })?
        .clone();
    watch.invitation = None;
    Some(voice)
}

// Treat a named person as the reader only when the sentence assigns that person
// the work. A beneficiary, possessor, or author of a previous entry is different.
fn requested_reader(
    text: &str,
    engine: &Engine,
    crew: &[String],
    authority: &str,
    negotiated: bool,
) -> Option<String> {
    let action = |s: &str| {
        matches!(
            s,
            "read"
                | "reads"
                | "reading"
                | "reader"
                | "witness"
                | "witnesses"
                | "countersign"
                | "countersigns"
                | "check"
                | "checks"
                | "compare"
                | "compares"
                | "inspect"
                | "inspects"
                | "initial"
                | "initials"
                | "audit"
                | "verify"
        )
    };
    let mut found = BTreeSet::new();
    for clause in text.split([';', '.', '!', '?', ',', '\n']) {
        let input: Vec<_> = words(clause).collect();
        for id in crew.iter().filter(|id| id.as_str() != authority) {
            let name = &engine.state.actors.get(id)?.name;
            let parts: Vec<_> = words(name).collect();
            for (i, _) in input
                .iter()
                .enumerate()
                .filter(|(_, w)| Some(*w) == parts.first())
            {
                let full = input[i..].starts_with(&parts);
                let rest = &input[i + if full { parts.len() } else { 1 }..];
                let before = &input[..i];
                let active = rest
                    .iter()
                    .find(|t| {
                        !matches!(
                            t.as_str(),
                            "will"
                                | "could"
                                | "can"
                                | "should"
                                | "would"
                                | "to"
                                | "as"
                                | "the"
                                | "our"
                                | "my"
                                | "a"
                                | "second"
                                | "independent"
                                | "please"
                                | "and"
                        ) && !(negotiated
                            && matches!(
                                t.as_str(),
                                "be" | "become"
                                    | "becomes"
                                    | "serve"
                                    | "act"
                                    | "only"
                                    | "sole"
                                    | "designated"
                                    | "named"
                                    | "person"
                                    | "one"
                                    | "do"
                                    | "own"
                                    | "the"
                            ))
                    })
                    .is_some_and(|t| action(t));
                let assigned = before
                    .last()
                    .is_some_and(|t| matches!(t.as_str(), "by" | "is" | "with"))
                    && before
                        .iter()
                        .rev()
                        .skip(1)
                        .take(4)
                        .any(|t| action(t) || t == "readback");
                if active || assigned {
                    found.insert(id.clone());
                }
            }
        }
    }
    (found.len() == 1)
        .then(|| found.into_iter().next())
        .flatten()
}

fn local_voice(
    engine: &Engine,
    rule: &CreatorLaterAssignmentRule,
    rules: &CreatorRulesV1,
    role: CreatorKeeperRoleV1,
    held: bool,
) -> Option<String> {
    let id = role_id(engine, role)?;
    let name = &engine.state.actors.get(&id)?.name;
    let short = name.split_whitespace().next()?;
    let agenda = rules
        .speaker_agendas
        .as_ref()
        .and_then(|a| a.get(role.index()));
    let opener = agenda
        .and_then(|a| a.voice_examples.first())
        .and_then(|s| s.split(['.', '!', '?']).next())
        .filter(|s| !s.is_empty() && s.split_whitespace().count() <= 10)
        .map(|s| format!("{s}. "));
    let local = rule
        .evidence
        .split([',', ';', '.'])
        .map(|s| s.trim().trim_start_matches("and "))
        .find_map(|s| {
            let predicate = s
                .strip_prefix(name)
                .or_else(|| s.strip_prefix(short))?
                .strip_prefix(' ')?;
            let (verb, object) = predicate.split_once(' ')?;
            let first_person = match verb {
                "has" => "have",
                "keeps" => "keep",
                "holds" => "hold",
                "can" => "can",
                "carries" => "carry",
                "needs" => "need",
                "wants" => "want",
                _ => return None,
            };
            Some(format!("I {first_person} {object}. "))
        })
        .unwrap_or_default();
    let disposition = if held {
        "The entry is still open on my copy. Before anyone moves, who will give it a separate reading?"
    } else {
        "There's already a signed place on my copy. How do we fit the next person in without crossing that name out?"
    };
    Some(format!(
        "{}{local}{disposition}",
        opener.unwrap_or_default()
    ))
}

fn invitation(
    engine: &Engine,
    rule: &CreatorLaterAssignmentRule,
    rules: &CreatorRulesV1,
    held: bool,
) -> Option<ArrivalInvitation> {
    let world = engine.seed.initial_world.as_ref()?;
    let mut roles: Vec<_> = rule
        .crew
        .iter()
        .copied()
        .filter(|r| *r != rule.authority)
        .collect();
    if held {
        roles.reverse();
    }
    roles.push(rule.authority);
    let mut voices = vec![];
    let mut location = None;
    for role in roles {
        let id = role_id(engine, role)?;
        let actor = engine.state.actors.get(&id)?;
        let index = actor.location.rsplit_once('-')?.1.parse::<usize>().ok()?;
        if !world
            .accepted
            .locations
            .get(index)
            .is_some_and(|p| p.name.eq_ignore_ascii_case(&rule.place))
        {
            continue;
        }
        location = Some(actor.location.clone());
        voices.push((id, local_voice(engine, rule, rules, role, held)?));
    }
    Some(ArrivalInvitation {
        location: location?,
        voices,
    })
}

fn has_any(words: &[String], terms: &str) -> bool {
    terms.split_whitespace().any(|word| has(words, word))
}
fn contains_text(words: &[String], text: &str) -> bool {
    let keys: Vec<_> = crate::story_authoring::words(text).collect();
    !keys.is_empty() && words.windows(keys.len()).any(|part| part == keys)
}
fn role_id(engine: &Engine, role: CreatorKeeperRoleV1) -> Option<String> {
    Some(format!(
        "a-{}-{}",
        engine.seed.id.strip_prefix("world-")?,
        role.index() + 1
    ))
}
fn seen(engine: &Engine, who: &str, source: u64) -> bool {
    engine.receipts().iter().any(|receipt| {
        receipt
            .events()
            .iter()
            .any(|e| e.sequence() == source && e.witnesses().contains(who))
    })
}
fn say(
    turn: &mut GameplayTurn,
    kind: CreatorGameplayKind,
    title: &str,
    line: String,
    source: u64,
    actor: &str,
    basis: Option<u64>,
) {
    turn.record(kind, title, &line, source, None);
    if let (Some(effect), Some(basis)) = (turn.effects.last_mut(), basis) {
        effect.conduct = Some(conduct::Conduct {
            kind: conduct::ConductKind::AccountRecalled,
            observer: actor.into(),
            basis,
            account: None,
            goal: None,
        });
    }
    turn.reply = Some(line);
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
    use CreatorGameplayKind as K;
    let rules = engine.seed.initial_world.as_ref()?.creator_rules.as_ref()?;
    let old = state.follow_on.as_ref().filter(|job| job.completed)?;
    let prior = rules.follow_on.as_ref()?;
    let keeper = role_id(engine, prior.keeper)?;
    let input: Vec<_> = words(text).collect();
    if input.is_empty() || text.trim_start().starts_with(['"', '“', '‘', '\'', '(']) {
        return None;
    }
    let term = |keys: &str| has_any(&input, keys);
    let phrase = |target: &str| contains_text(&input, target);
    let ask = text.trim_end().ends_with('?')
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "who"
                    | "where"
                    | "what"
                    | "how"
                    | "why"
                    | "may"
                    | "could"
                    | "can"
                    | "would"
                    | "should"
            )
        });
    let job = term("watch roster shift posting position responsibility assignment job relief duty crew role tomorrow next");
    let at_keeper = speaker == keeper;
    let active = state.watch.as_ref();
    let past_end = active.is_some_and(|job| job.stage == Stage::Completed);
    let next_index = active.map_or(0, |job| job.index + usize::from(past_end));
    let start = active.is_none()
        || (past_end
            && at_keeper
            && job
            && next_index
                < rules
                    .later_assignments
                    .len()
                    .min(recipe.later_assignment_count()));
    if start && (!at_keeper || !job) {
        return None;
    }
    let index = if start { next_index } else { active?.index };
    if index >= recipe.later_assignment_count() {
        return None;
    }
    let rule = rules.later_assignments.get(index)?;
    let authority = role_id(engine, rule.authority)?;
    let authority_name = engine.state.actors.get(&authority)?.name.as_str();
    let actor = engine.state.actors.get(speaker)?;
    let location = &engine.state.actors.get(&engine.seed.player)?.location;
    if !actor.alive || actor.location != *location {
        return None;
    }
    let at_place = location
        .rsplit_once('-')
        .and_then(|(_, s)| s.parse::<usize>().ok())
        .and_then(|i| {
            engine
                .seed
                .initial_world
                .as_ref()?
                .accepted
                .locations
                .get(i)
        })
        .is_some_and(|p| p.name.eq_ignore_ascii_case(&rule.place));
    let crew: Vec<_> = rule
        .crew
        .iter()
        .filter_map(|r| role_id(engine, *r))
        .collect();
    let on_crew = at_place && crew.iter().any(|id| id == speaker);
    if !at_keeper && !on_crew {
        return None;
    }
    let mut turn = GameplayTurn::recall(text, recipe);
    turn.social_reply = true;
    let f = if start {
        let supervised = old.supervised_finding()?;
        let history = old.keeper_reliability();
        let basis = history
            .map(|(_, source)| source)
            .unwrap_or(old.finding_source?);
        let responsibility = if history.is_some_and(|(kept, _)| kept) {
            String::from(
                "You have the first watch. I heard you call the change; I can give you the lead.",
            )
        } else {
            format!(
                "We'll keep a joint watch. I have the {} and I'll witness the handoff myself.",
                old.object
            )
        };
        let prior_condition = if supervised {
            &rule.held_consequence
        } else {
            &rule.released_consequence
        };
        let next = format!(
            "Accept the duty, suggest different terms to {}, or turn it down.",
            old.keeper
        );
        let reply = format!("{responsibility} The {} stays with me. The previous finding is on my signed handoff: {prior_condition} {} needs a decision from {authority_name} at {}. {}", old.object,rule.name,rule.place,rule.problem);
        say(
            &mut turn,
            K::Proposed,
            "Next watch offered",
            reply,
            source,
            speaker,
            Some(basis),
        );
        Watch {
            index,
            name: rule.name.clone(),
            stage: Stage::Offered,
            authority: authority_name.into(),
            keeper: old.keeper.clone(),
            responsibility,
            prior_condition: prior_condition.clone(),
            responsibility_source: basis,
            finding_source: old.finding_source?,
            offer_source: source,
            source,
            next,
            waiting: old.keeper.clone(),
            proposed: None,
            proposal_source: None,
            approval_source: None,
            outcome: None,
            worker: None,
            check_source: None,
            required_reader: None,
            checked_by: None,
            invitation: None,
            terms: None,
            terms_source: None,
            worker_id: None,
            report_source: None,
            worker_read_instruction: None,
            shared_with: BTreeSet::new(),
            briefed: BTreeSet::new(),
            authority_read_proposal: false,
            authority_read_check: false,
        }
    } else {
        let mut f = active?.clone();
        let directed = recipe.contextual_signal_tools();
        let duties = recipe.witnessed_duties();
        let refusal = !ask
            && (term("decline refuse withdraw postpone")
                || phrase("step down")
                || phrase("pass on")
                || phrase("count me out"));
        let accept = !refusal
            && !ask
            && !negated(&input, recipe)
            && !term("if maybe might")
            && (term("accept yes agreed deal")
                || phrase("count me in")
                || phrase("i ll take")
                || phrase("i will take")
                || phrase("i take the")
                || phrase("i m in"));
        let counter = term("instead rather provided unless suggest propose")
            || phrase("what if")
            || phrase("how about")
            || phrase("only if");
        let permission_topic =
            term("approve authorize authorise permission signoff endorse sign ratify clear")
                || phrase("go ahead")
                || phrase("work for you")
                || phrase("agree to")
                || phrase("accept the plan");
        let approval = permission_topic
            && (!directed
                || !term("why who where when what if unless never not instead")
                    && (term("you please your")
                        || input.first().is_some_and(|w| {
                            matches!(
                                w.as_str(),
                                "sign" | "approve" | "authorize" | "authorise" | "endorse"
                            )
                        })
                        || phrase("go ahead")));
        // A question after a handoff need not undo the action just described.
        // Inspect the document and the transfer verb in the same asserted clause.
        let negotiated = recipe.negotiated_watch();
        let delivery = negotiated
            .then(|| conversation::delivery(text, recipe, &actor.name, engine))
            .flatten();
        let followup = delivery
            .as_ref()
            .map(|d| d.question.as_slice())
            .unwrap_or_default();
        let handoff_clause = if negotiated {
            delivery.as_ref().map(|d| d.document.clone())
        } else if recipe.witnessed_duties() {
            text.split_inclusive(['.', '!', '?', '\n']).find_map(|clause| {
                let w: Vec<_> = words(clause).collect();
                let addressed_question = clause.trim_end().ends_with('?')
                    || w.first().is_some_and(|first| matches!(first.as_str(), "would" | "could" | "should" | "can" | "did" | "will" | "why" | "who"));
                (!addressed_question && !future_or_conditional(&w) && !negated(&w, recipe)
                    && has_any(&w, "show bring hand give read pass unfold present relay share deliver carry lay slide")
                    && has_any(&w, "handoff report note account terms finding evidence signed countersign permission approval instruction order plan proposal initials initialled initialed check"))
                    .then_some(w)
            })
        } else {
            None
        };
        let sharing = if recipe.witnessed_duties() {
            handoff_clause.is_some()
        } else if directed {
            !ask && !future_or_conditional(&input) && !negated(&input,recipe) &&
            term("show bring hand give read pass unfold present relay share deliver carry lay slide") &&
            term("handoff report note account terms finding evidence signed countersign permission approval instruction order plan proposal initials initialled initialed check")
        } else {
            term("show bring hand give read pass unfold present relay share deliver carry") && term("handoff report note account terms finding evidence signed countersign permission approval instruction order plan")
        };
        let document = |names: &str| {
            handoff_clause
                .as_ref()
                .map_or_else(|| term(names), |w| has_any(w, names))
        };
        let attributed_to = |name: &str, type_words: &str| {
            !negotiated
                || handoff_clause.as_ref().is_some_and(|doc| {
                    conversation::compatible_source(engine, doc, name, type_words)
                })
        };
        let shares_proposal = if recipe.declared_operations() {
            handoff_clause
                .as_deref()
                .is_some_and(conversation::proposal_copy)
        } else {
            sharing
        };
        let shows_check = sharing
            && document("initials initialled initialed check countersign")
            && f.checked_by
                .as_ref()
                .is_none_or(|name| attributed_to(name, "initials check countersign"));
        let shows_handoff = sharing
            && attributed_to(&old.keeper, "handoff report finding terms")
            && (!directed
                || document("handoff report finding")
                || words(&old.keeper)
                    .next()
                    .is_some_and(|w| input.contains(&w))
                    && document("signed note account terms"));
        let shows_instruction = sharing
            && if negotiated {
                document("instruction approval permission order authorization directive")
                    && attributed_to(
                        authority_name,
                        "instruction approval permission order authorization directive",
                    )
            } else {
                !directed || document("instruction approval permission order signed countersign")
            };
        let asks_about_work = job || directed && permission_topic || term("status help advice evidence recommend decide decision ready happen happened waiting problem need needs now check volunteer suggest ideas news stand minute");
        let grounded = words(&rule.problem)
            .chain(words(&rule.evidence))
            .chain(words(&f.prior_condition))
            .any(|w| {
                w.len() > 3
                    && !matches!(
                        w.as_str(),
                        "with"
                            | "that"
                            | "when"
                            | "what"
                            | "have"
                            | "from"
                            | "this"
                            | "they"
                            | "each"
                            | "before"
                            | "after"
                            | "would"
                            | "could"
                            | "there"
                            | "their"
                            | "must"
                            | "only"
                            | "will"
                            | "cannot"
                    )
                    && input.iter().any(|t| noun_key(t) == noun_key(&w))
            });
        let voiced_proposal = input.len()>=5 && (counter || term("could should propose suggest recommend try let split swap trade compare check alternate exchange invite choose divide verify") || phrase("my plan") || phrase("why don t") || grounded && input[0]=="i" && !ask);
        let held = old.supervised_finding()?;
        let responsive = recipe.comparative_trials();
        let reader_id = if responsive {
            f.required_reader
                .as_ref()
                .and_then(|name| {
                    crew.iter().find(|id| {
                        engine
                            .state
                            .actors
                            .get(*id)
                            .is_some_and(|a| &a.name == name)
                    })
                })
                .cloned()
        } else if duties {
            f.terms
                .as_deref()
                // A newer parser cannot silently add a reader to an earlier agreement.
                .filter(|_| !negotiated || f.required_reader.is_some())
                .and_then(|terms| requested_reader(terms, engine, &crew, &authority, negotiated))
        } else {
            None
        };
        let reader = reader_id
            .as_ref()
            .and_then(|id| engine.state.actors.get(id));
        let reader_name = reader.map(|a| a.name.as_str());
        if duties {
            f.required_reader = reader_name.map(str::to_owned);
        }
        let second_reader = duties
            && f.terms.as_ref().is_some_and(|terms| {
                let t: Vec<_> = words(terms).collect();
                has_any(&t, "second independent")
                    && has_any(&t, "reader witness reading inspection")
                    || reader_id.is_some()
            });
        let needs_check = held || second_reader;
        let reader_unavailable =
            reader.is_some_and(|a| !a.alive || a.location != *location) && on_crew;
        let signature = f.approval_source;
        let at_authority = on_crew && speaker == authority;
        let crew_names = crew
            .iter()
            .filter(|id| *id != &authority)
            .filter_map(|id| engine.state.actors.get(id).map(|a| a.name.as_str()))
            .collect::<Vec<_>>()
            .join(" or ");
        let known_handoff = f.shared_with.contains(speaker);
        let replacement = responsive
            .then(|| conversation::replacement_reader(&input, engine, &crew, &authority))
            .flatten();
        let requesting_change = replacement.is_some()
            && (!ask
                || phrase("would you")
                || phrase("could you")
                || phrase("can we")
                || phrase("what if")
                || phrase("how about"));
        let named_in_turn = replacement.or_else(|| {
            negotiated
                .then(|| requested_reader(text, engine, &crew, &authority, negotiated))
                .flatten()
        });
        let possible_absence = negotiated && conversation::availability(&input);
        let previous_terms =
            responsive && ask && conversation::previous_reader_exchange(engine, speaker);
        let substitution =
            responsive && ask && conversation::asks_about_substitution(&input, previous_terms);
        let proposing_reader = named_in_turn.is_some()
            && !possible_absence
            && !negated(&input, recipe)
            && !term("or")
            && (requesting_change
                || counter
                || term("agree accept appoint amend willing designate")
                || phrase("i want")
                || phrase("i d like")
                || phrase("i name")
                || phrase("i need")
                || phrase("i request")
                || term("let") && !ask
                || !ask && term("should must shall"));
        let terms_question = negotiated
            && !proposing_reader
            && !sharing
            && (substitution
                || conversation::asks_reader(&input, ask)
                || possible_absence && (term("if unless suppose") || ask));
        let reading_source = |watch: &Watch| {
            conversation::witnessed_handoff(
                engine,
                speaker,
                watch.terms_source.unwrap_or(watch.offer_source),
            )
        };
        let old_source = f.source;
        let mut basis = None;
        let (kind, title, line) = if terms_question
            && matches!(
                f.stage,
                Stage::Offered | Stage::Assigned | Stage::Proposed | Stage::Approved
            ) {
            if at_keeper || known_handoff {
                basis = if at_keeper {
                    f.terms_source.or(Some(f.offer_source))
                } else {
                    f.report_source
                };
                if responsive && !at_keeper {
                    basis = reading_source(&f);
                }
                let answer = substitution
                    .then(|| {
                        conversation::reader_remit(
                            reader_name,
                            &actor.name,
                            &f.keeper,
                            authority_name,
                        )
                    })
                    .flatten()
                    .unwrap_or_else(|| {
                        conversation::reader_answer(
                            reader_name,
                            &crew_names,
                            &f.keeper,
                            authority_name,
                            reader_unavailable,
                            possible_absence,
                        )
                    });
                (K::Lead, "Reader terms explained", answer)
            } else {
                (K::Lead, "Reader terms not witnessed", format!("I wasn't party to the handoff. Show me {}'s signed terms so I can tell you whose reading counts.", f.keeper))
            }
        } else if at_keeper && matches!(f.stage, Stage::Offered | Stage::Declined) {
            if refusal {
                f.stage = Stage::Declined;
                f.waiting = old.keeper.clone();
                f.next = format!(
                    "{} is keeping the duty. You can reopen the offer.",
                    old.keeper
                );
                (
                    K::Declined,
                    "Watch declined",
                    format!(
                        "I'll cover it. The {} stays where it is. You can still come back to me.",
                        old.object
                    ),
                )
            } else if directed
                && counter
                && (term("alone solo unsupervised") || phrase("on my own"))
                && old.keeper_reliability().is_none_or(|(kept, _)| !kept)
            {
                basis = Some(f.responsibility_source);
                (K::Declined,"Keeper retains the watch",format!("I had to take the last call. You can carry my written finding, but I won't call it an independent watch. Would a second reader at {} work for you?",rule.place))
            } else if directed
                && (proposing_reader
                    || counter
                        && (term("witness second jointly together partner clerk read written")
                            || term("return report") && term("back after before")))
            {
                f.stage = Stage::Offered;
                f.terms = Some(text.into());
                f.terms_source = Some(source);
                if duties {
                    f.required_reader = if responsive {
                        named_in_turn.clone()
                    } else {
                        requested_reader(text, engine, &crew, &authority, negotiated)
                    }
                    .and_then(|id| Some(engine.state.actors.get(&id)?.name.clone()));
                }
                f.next = format!(
                    "Accept the revised handoff with {}, suggest another, or decline.",
                    old.keeper
                );
                basis = Some(f.offer_source);
                (K::Proposed,"Handoff revised",format!("I'll attach your condition to the handoff in your own words: “{text}” My signature covers my watch. {authority_name} must still sign any change. Will you take that copy?"))
            } else if counter {
                f.stage = Stage::Offered;
                f.next =
                    format!("Decide whether you can take the revised duty to {authority_name}.");
                basis = Some(f.offer_source);
                (K::Proposed,"Watch terms discussed",format!("I can hear another way of doing it. You said “{text}” My part is the watch; {authority_name} decides what gets signed. I'll make that boundary clear on the handoff. Can you take it on those terms?"))
            } else if accept {
                f.stage = Stage::Assigned;
                f.waiting = authority_name.into();
                f.report_source = Some(source);
                if duties {
                    f.invitation = invitation(engine, rule, rules, held);
                }
                f.next=format!("Visit {} at {} and show the keeper's signed handoff, or ask the crew what they need.",authority_name,rule.place);
                basis = Some(f.offer_source);
                (K::Agreed,"Watch accepted",format!("Take my signed handoff to {authority_name} in {}. {} The {} stays in my hand. You can speak for the watch; their decision is theirs.",rule.place,f.responsibility,old.object))
            } else if job || ask && term("terms condition mean trust expected") {
                basis = Some(f.offer_source);
                (
                    K::Lead,
                    "Watch terms",
                    format!(
                        "{} {} will need the handoff before changing the record. {}",
                        f.responsibility, authority_name, f.next
                    ),
                )
            } else {
                return None;
            }
        } else if duties
            && at_keeper
            && matches!(f.stage, Stage::Assigned | Stage::Proposed)
            && (proposing_reader
                || counter && term("read check witness inspect compare reader reading instead"))
        {
            let substitute = if responsive {
                named_in_turn.clone()
            } else {
                requested_reader(text, engine, &crew, &authority, negotiated)
            };
            if let Some((id, candidate)) = substitute
                .as_ref()
                .and_then(|id| Some((id, engine.state.actors.get(id)?)))
                .filter(|(_, a)| a.alive)
            {
                f.terms = Some(text.into());
                f.terms_source = Some(source);
                f.required_reader = Some(candidate.name.clone());
                f.check_source = None;
                f.checked_by = None;
                if f.proposed.is_some() {
                    f.worker = Some(candidate.name.clone());
                    f.worker_id = Some(id.clone());
                }
                f.shared_with.clear();
                if negotiated {
                    f.shared_with.extend(audience.iter().cloned());
                    f.shared_with.insert(speaker.into());
                }
                f.authority_read_check = false;
                f.report_source = Some(source);
                f.waiting = candidate.name.clone();
                f.next = format!(
                    "Take the amended handoff to {} and {} at {}.",
                    candidate.name, authority_name, rule.place
                );
                let line = if negotiated {
                    format!("I'll put {} on the handoff. I'll take their initials for this reading. If they can't do it, leave the entry open and bring the change back to me. {}", candidate.name, f.next)
                } else {
                    format!("I'll sign that change. {} can give the second reading. The previous reader's initials can't cover the revision. {}", candidate.name, f.next)
                };
                (K::Agreed, "Reader changed", line)
            } else {
                (K::Lead,"Choose a replacement reader",format!("Name a replacement who can inspect the entry. You could ask {crew_names} to read it; {authority_name} still has to authorize the result."))
            }
        } else if at_keeper && !on_crew && (job || approval || sharing) {
            basis = Some(f.offer_source);
            (K::Lead,"Keeper's remit",format!("The {} is here with me. My signed handoff covers the original check. {} decides the new question at {}.",old.object,authority_name,rule.place))
        } else if !on_crew || f.stage == Stage::Offered || f.stage == Stage::Declined {
            return None;
        } else if f.stage == Stage::Completed {
            if !asks_about_work && !approval {
                return None;
            }
            let own = seen(engine, speaker, old_source);
            if own {
                basis = Some(old_source);
            }
            (
                K::Lead,
                "Watch record",
                if own {
                    f.outcome.clone()?
                } else {
                    format!(
                        "I wasn't there for the last exchange. {} has the signed decision.",
                        authority_name
                    )
                },
            )
        } else if refusal && (job || term("plan proposal") || f.stage == Stage::Proposed) {
            if f.stage == Stage::Approved {
                return None;
            }
            f.stage = Stage::Assigned;
            f.proposed = None;
            f.proposal_source = None;
            f.worker = None;
            f.worker_id = None;
            f.waiting = authority_name.into();
            f.next="The original record stands. Suggest a different arrangement or leave the question open.".into();
            (K::Declined, "Proposal withdrawn", f.next.clone())
        } else if f.stage == Stage::Approved && f.worker_id.as_deref() == Some(speaker) {
            let heard = signature.is_some_and(|s| seen(engine, speaker, s));
            let aware = heard || f.worker_read_instruction.is_some();
            let deliberate = recipe.explicit_handoffs();
            if deliberate && shows_instruction {
                f.worker_read_instruction = Some(source);
            }
            if deliberate && conversation::hold_execution(text, recipe) {
                basis = f
                    .worker_read_instruction
                    .filter(|s| *s != source)
                    .or(signature.filter(|_| heard));
                let response = if shows_instruction {
                    "I've read the signed instruction. I'll wait. The entry hasn't changed."
                } else {
                    "I'll wait. The entry hasn't changed."
                };
                (K::Lead, "Entry held", response.to_owned())
            } else if !aware && !shows_instruction {
                (K::Lead,"Signature requested",format!("I didn't hear {authority_name} give permission. Show me their signed instruction before I act."))
            } else if deliberate && !shows_instruction && !conversation::commit_cue(text) {
                if !ask && !asks_about_work && !term("signed instruction approval") {
                    return None;
                }
                basis = f.worker_read_instruction.or(signature.filter(|_| heard));
                (K::Lead,"Instruction awaiting action",format!("I've seen {authority_name}'s authority. The entry is still open; tell me to enter the arrangement when you're ready."))
            } else {
                basis = if deliberate && !heard && !shows_instruction {
                    f.worker_read_instruction
                } else {
                    signature
                };
                let method = f.proposed.as_ref()?;
                let action = if held {
                    "attaches the independent check to the held entry and clears it against the signed instruction"
                } else {
                    "enters a separate arrangement on the working copy and initials it, leaving the existing signed entry in place"
                };
                let outcome = format!(
                    "{} countersigned the arrangement “{method}”. {} {action}. {}",
                    authority_name, actor.name, rule.limit
                );
                let course = state.advancement.as_mut()?;
                course.xp = course.xp.checked_add(rule.xp)?;
                course.level = 1 + course.xp / course.xp_per_level;
                course.last_source = Some(source);
                course.last_change = Some(format!(
                    "{} · {} XP for the countersigned arrangement.",
                    rule.name, rule.xp
                ));
                f.outcome = Some(outcome.clone());
                f.stage = Stage::Completed;
                f.waiting.clear();
                f.next = format!(
                    "{} has the completed record. You can ask about the outcome.",
                    authority_name
                );
                (K::Fulfilled,"Crew carries out the arrangement",format!("Leave that copy with me. I'll enter the agreed change and put my initials beside it. {outcome}"))
            }
        } else if f.stage == Stage::Approved {
            if !asks_about_work && !approval && !sharing {
                return None;
            }
            if directed
                && !shows_instruction
                && !signature.is_some_and(|s| seen(engine, speaker, s))
            {
                say(&mut turn,K::Lead,"Decision not witnessed",format!("I didn't hear the decision. {authority_name} holds the signed instruction; show me their copy if you want me to read it."),source,speaker,None);
                return Some(turn);
            }
            (
                K::Lead,
                "Signed instruction",
                format!("{} has signed. {}", authority_name, f.next),
            )
        } else if shows_handoff && (responsive || !known_handoff || !f.briefed.contains(speaker)) {
            f.shared_with.extend(audience.iter().cloned());
            f.shared_with.insert(speaker.into());
            f.briefed.insert(speaker.into());
            basis = f.report_source;
            (
                K::Shared,
                "Signed handoff read",
                format!(
                    "I can read {}'s signed account. {} Here's our present difficulty: {} {} {}",
                    old.keeper, f.prior_condition, rule.problem, rule.evidence, rule.limit
                ),
            )
        } else if needs_check
            && f.stage == Stage::Proposed
            && speaker != authority
            && f.check_source.is_none()
            && (asks_about_work
                || sharing
                || responsive && conversation::requests_reading(&input)
                || term("hi hello morning evening look read compare witness investigate second"))
        {
            if responsive && reader_id.is_some() && !known_handoff {
                (K::Lead, "Reader terms not witnessed", format!("Show me {}'s handoff first. I can check what the keeper actually agreed to before I put my initials anywhere.",f.keeper))
            } else if reader_id.as_deref().is_some_and(|id| id != speaker) {
                let name = reader_name?;
                let message = if !known_handoff {
                    "I haven't read your handoff. Who did the keeper name to check it? Show me the signed copy if you want me to read the terms.".into()
                } else if reader_unavailable {
                    format!("{name} isn't here. Bring the handoff back to {} and name a replacement reader, or wait for {name}.",f.keeper)
                } else {
                    format!("The signed condition names {name}, so my initials can't stand in. Let {name} inspect the proposal, or take a new reader back to {}.",f.keeper)
                };
                if responsive {
                    basis = reading_source(&f);
                }
                (K::Lead, "Named reader needed", message)
            } else if !seen(engine, speaker, f.proposal_source?) && !shares_proposal {
                (K::Lead,"Independent reader needs the terms","I can give a separate reading. Show me the proposed arrangement so I can check the right entry.".into())
            } else {
                f.check_source = Some(source);
                if duties {
                    f.checked_by = Some(actor.name.clone());
                }
                f.authority_read_check = audience.contains(&authority);
                f.worker = Some(actor.name.clone());
                f.worker_id = Some(speaker.into());
                f.waiting = authority_name.into();
                f.next = format!(
                    "Take {}'s initialled check to {authority_name} for a decision.",
                    actor.name
                );
                basis = f.proposal_source;
                (K::Performed,"Independent check entered",format!("I'll take the second reading. I compare your proposal with the entry on our copy and initial the matching line. {} That tells {authority_name} exactly what I checked. {}",rule.evidence,rule.limit))
            }
        } else if f.stage == Stage::Proposed && approval && !counter {
            if !at_authority {
                (
                    K::Setback,
                    "Decision belongs to the clerk",
                    format!("I can witness this. Only {authority_name} can sign it into effect."),
                )
            } else if !known_handoff {
                (
                    K::Setback,
                    "Signed handoff needed",
                    format!(
                        "I need {}'s signed account beside the proposal before I approve a change.",
                        old.keeper
                    ),
                )
            } else if needs_check && f.check_source.is_none() {
                let readers = reader_name.unwrap_or(&crew_names);
                f.waiting = readers.to_owned();
                f.next =
                    format!("Take the proposed arrangement to {readers} for an independent check.");
                if reader_unavailable {
                    f.next = format!(
                        "{readers} is away. Ask {} to agree to a replacement reader or wait.",
                        f.keeper
                    );
                }
                if second_reader {
                    basis = f.terms_source;
                    (K::Setback,"Handoff requires a second reading",format!("I have the signed handoff; it requires a separate reading. {readers} must check the proposal before I change this line. {}",f.next))
                } else {
                    (K::Setback,"Independent check needed",format!("{} I need a second set of initials before I can change the record. {crew_names} can check the entry.",f.prior_condition))
                }
            } else if directed && needs_check && !f.authority_read_check && !shows_check {
                (K::Lead,"Initialled check requested","I haven't seen the second reading. Show me the initialled check, then I can compare the entries.".into())
            } else if !seen(engine, speaker, f.proposal_source?)
                && !shares_proposal
                && !f.authority_read_proposal
            {
                (K::Lead,"Proposal requested","I didn't hear the terms you worked out. Bring me the written proposal so I can read exactly what you meant.".into())
            } else {
                let method = f.proposed.as_ref()?;
                basis = f.proposal_source;
                f.approval_source = Some(source);
                f.stage = Stage::Approved;
                let worker = f.worker.as_ref()?;
                f.waiting = worker.clone();
                f.next=format!("Find {worker} at {}. If they missed the decision, show them the signed instruction.",rule.place);
                (K::Agreed,"Authority signs the plan",format!("I'll put my name to this arrangement: “{method}” {worker} may now enter it against my signature. {}",rule.limit))
            }
        } else if sharing && f.stage == Stage::Proposed && at_authority {
            if shows_check && f.check_source.is_some() {
                f.authority_read_check = true;
            }
            f.authority_read_proposal = true;
            basis = f.proposal_source;
            (K::Shared,"Written proposal read",format!("I have the proposal here: “{}” I'll hear a revision, or you can ask me to sign these terms.",f.proposed.as_ref()?))
        } else if (!f.briefed.contains(speaker)
            && asks_about_work
            && (!voiced_proposal || ask && !counter && !term("could should let")))
            || ask && !counter && term("what who why where") && !approval
        {
            f.briefed.insert(speaker.into());
            let account = if known_handoff {
                format!("The handoff says: {} ", f.prior_condition)
            } else {
                format!(
                    "I have the local record. If {} sent a finding, let me read it. ",
                    f.keeper
                )
            };
            let offer = if duties && !at_authority {
                let role = *rule
                    .crew
                    .iter()
                    .find(|r| role_id(engine, **r).as_deref() == Some(speaker))?;
                local_voice(engine, rule, rules, role, held)?
            } else if at_authority {
                format!("I can sign a change; {crew_names} can make the independent entry.")
            } else {
                format!(
                    "I can take a second reading if {} authorizes the change.",
                    authority_name
                )
            };
            (
                K::Lead,
                "Crew opens the roster",
                format!(
                    "{account}{} {} {offer} {}",
                    rule.problem, rule.evidence, rule.limit
                ),
            )
        } else if voiced_proposal && !approval && !sharing && !term("apologize sorry joke") {
            let named = crew
                .iter()
                .filter(|id| *id != &authority)
                .filter_map(|id| Some((id, engine.state.actors.get(id)?)))
                .find(|(_, a)| {
                    a.name
                        .split_whitespace()
                        .next()
                        .is_some_and(|part| contains_text(&input, part))
                });
            let crew_options: Vec<_> = crew
                .iter()
                .filter(|id| *id != &authority)
                .filter_map(|id| Some((id, engine.state.actors.get(id)?)))
                .collect();
            let default = crew_options
                .iter()
                .copied()
                .find(|(id, _)| id.as_str() == speaker)
                .or_else(|| {
                    if held {
                        crew_options.last().copied()
                    } else {
                        crew_options.first().copied()
                    }
                });
            let stipulated = reader_id
                .as_ref()
                .and_then(|wanted| crew_options.iter().copied().find(|(id, _)| *id == wanted));
            let assigned = if duties {
                requested_reader(text, engine, &crew, &authority, negotiated)
                    .and_then(|wanted| crew_options.iter().copied().find(|(id, _)| **id == wanted))
            } else {
                named
            };
            let (id, worker) = stipulated.or(assigned).or(default)?;
            if (!worker.alive || worker.location != *location) && !reader_unavailable {
                return None;
            }
            let previous = f.proposed.replace(text.into());
            f.proposal_source = Some(source);
            f.worker = Some(worker.name.clone());
            f.worker_id = Some(id.clone());
            f.check_source = None;
            f.checked_by = None;
            f.authority_read_proposal = false;
            f.authority_read_check = false;
            f.waiting = authority_name.into();
            f.stage = Stage::Proposed;
            f.next=format!("Show {authority_name} the keeper's handoff and your proposal. Ask for a signature or change your terms.");
            if second_reader {
                f.waiting = reader_name.unwrap_or(&crew_names).into();
                f.next = if reader_unavailable {
                    format!(
                        "Ask {} about substituting a reader for {}.",
                        f.keeper, f.waiting
                    )
                } else {
                    format!("Show the proposal to {} for a separate reading, then take the initials to {authority_name}.",f.waiting)
                };
            }
            let independent = if known_handoff {
                format!("{} ", f.prior_condition)
            } else {
                String::new()
            };
            (K::Proposed,if previous.is_some() {"Proposal revised"} else {"Crew proposal recorded"},format!("{independent}Let me put that in your words: “{text}” {} can make a separate entry, subject to {}'s signature. {}",worker.name,authority_name,rule.limit))
        } else if asks_about_work || approval {
            (K::Lead, "Decision still open", f.next.clone())
        } else {
            return None;
        };
        // The source of a finished arrangement stays on its implementation even after a recap.
        if !past_end {
            f.source = source;
        }
        let line = if matches!(title, "Watch accepted" | "Signed handoff read") {
            f.terms
                .as_ref()
                .map(|terms| format!("{line} The handoff includes your condition: “{terms}”"))
                .unwrap_or(line)
        } else {
            line
        };
        let mut line = line;
        if !followup.is_empty()
            && matches!(kind, K::Fulfilled | K::Shared | K::Agreed | K::Performed)
        {
            // The question is answered from the delivered document and this recipient's
            // action. The reply is part of the same receipt as that action.
            let ask = |labels: &str| has_any(followup, labels);
            let asks_substitution = responsive
                && conversation::asks_about_substitution(followup, shows_handoff || previous_terms);
            let knows_terms =
                at_keeper || known_handoff || shows_handoff || (!responsive && shows_instruction);
            let answer = if asks_substitution && knows_terms && reader_name.is_some() {
                conversation::reader_remit(reader_name, &actor.name, &f.keeper, authority_name)
            } else if conversation::asks_reader(followup, true) && knows_terms {
                Some(conversation::reader_answer(reader_name, &crew_names, &f.keeper, authority_name, reader_unavailable, conversation::availability(followup)))
            } else if ask("prove proves proof establish settles mean guarantee certain know certify actually tell")
                || words(&rule.limit).any(|w| w.len() > 4 && has(followup, &w)) {
                // Put the limit directly in the answer, in place of its recital at the end of the action.
                if let Some(body) = line.strip_suffix(&rule.limit) { line = body.trim_end().into(); }
                Some(format!("Here's what you can tell the crew. {}", rule.limit))
            } else if ask("who whose") && ask("signed authorize decide authorizes permission") && (at_authority || shows_instruction) {
                Some(format!("{authority_name} authorizes the change. My part is to enter what was checked."))
            } else if ask("next now remains left waiting") {
                Some(f.next.clone())
            } else { None };
            if let Some(answer) = answer {
                if !line.ends_with(&answer) {
                    line.push(' ');
                    line.push_str(&answer);
                }
            }
        }
        say(&mut turn, kind, title, line, source, speaker, basis);
        f
    };
    state.watch = Some(f);
    Some(turn)
}
