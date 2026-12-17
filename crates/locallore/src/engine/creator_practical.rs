use super::*;

#[path = "creator_practical_declared.rs"]
mod declared;
#[path = "creator_practical_light.rs"]
mod light;
#[path = "creator_practical_motion.rs"]
mod motion;
#[path = "creator_unsigned_handoff.rs"]
mod unsigned;

/// A question about sharing testimony, as distinct from a request to disclose
/// a private fact now or to perform a new experiment.
fn report_about_work(input: &[String]) -> bool {
    any(input, "tell report describe explain confirm say")
        && (any(input, "personally firsthand honestly missed absent")
            || [
                "what can you",
                "what could you",
                "what would you",
                "what will you",
            ]
            .iter()
            .any(|phrase| contains(input, phrase)))
}

/// The verified attempt and its bounded result. Proposals, rehearsals, refusals
/// and offers never receive this mark in the event history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PracticalUse {
    pub tool: String,
    pub target: String,
    pub operation: String,
    pub limit: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub comparison: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observer: Option<PlayerView>,
}

/// A completed plan can only be quoted to the people who witnessed its
/// performance. The planned audience alone is insufficient for older saves.
fn trial_visible_to(
    engine: &Engine,
    past: &Completed,
    speaker: &str,
    audience: &BTreeSet<String>,
) -> bool {
    engine.receipts().iter().flat_map(|receipt| receipt.events()).any(|event| {
        event.sequence() == past.source && event.witnesses().contains(&engine.seed.player)
            && event.witnesses().contains(speaker) && audience.is_subset(event.witnesses())
            && matches!(event.outcome(), Effect::CreatorDialogue(turn) if turn.gameplay.iter()
                .any(|effect| effect.kind == CreatorGameplayKind::Performed && effect.practical.is_some()))
    })
}

fn observer_setup_report(tool: &str, site: &str, operation: &str) -> String {
    format!("I watched the {tool} being used at {site} to {}. I can vouch for that setup. I'd need a separate observation to speak for another position.", operation.to_lowercase())
}

fn shared_trial_account(past: &Completed, n: &Participants<'_>) -> bool {
    if n.recipe.practical_witness_readback() {
        trial_visible_to(n.social.engine, past, n.listener, n.social.audience)
    } else {
        past.plan.audience.contains(n.listener) && n.social.audience.is_subset(&past.plan.audience)
    }
}

fn trial_readback(past: &Completed, n: &Participants<'_>) -> String {
    if n.recipe.practical_witness_readback() && past.plan.operator != n.listener {
        return observer_setup_report(
            &past.plan.tool,
            &past.plan.subject,
            past.plan.declared.as_deref().unwrap_or("test the setup"),
        );
    }
    past.result.clone()
}

fn result_term(word: &str) -> bool {
    word.len() >= 4
        && !matches!(
            word,
            "about"
                | "after"
                | "before"
                | "check"
                | "could"
                | "from"
                | "have"
                | "here"
                | "know"
                | "only"
                | "please"
                | "really"
                | "result"
                | "test"
                | "than"
                | "that"
                | "them"
                | "then"
                | "there"
                | "they"
                | "this"
                | "trial"
                | "want"
                | "were"
                | "what"
                | "when"
                | "which"
                | "while"
                | "with"
                | "work"
                | "would"
                | "your"
        )
}

/// A previous setup establishes where the speaker observed, not whether
/// anyone else's view was identical. An explicit different viewpoint wins.
pub(super) fn sight_account(
    state: &CreatorState,
    n: &Participants<'_>,
    query: &[String],
) -> Option<(String, u64)> {
    let from = query.iter().position(|w| w == "from").map(|at| {
        let rest = &query[at + 1..];
        let end = rest
            .iter()
            .position(|word| {
                matches!(
                    word.as_str(),
                    "what" | "can" | "which" | "where" | "do" | "could"
                )
            })
            .unwrap_or(rest.len());
        &rest[..end]
    });
    let past = state.practical.finished.iter().rev().find(|past| {
        let plan = &past.plan;
        plan.method == Method::Declared
            && plan.location == n.location
            && plan.operator == n.listener
            && plan.audience.contains(n.listener)
            && n.social.audience.is_subset(&plan.audience)
            && (contains(from.unwrap_or(query), &plan.subject)
                || plan
                    .observer
                    .as_ref()
                    .is_some_and(|view| contains(from.unwrap_or(query), &view.position)))
    })?;
    Some((
        declared::observer_account(past, n).unwrap_or_else(|| past.result.clone()),
        past.source,
    ))
}

impl Engine {
    /// Old supervised trials did not put the work agreement ID on their
    /// performed event. Reconcile the recap only when the witnessed
    /// assessment and the old accepted role refer to the same arrangement.
    pub(crate) fn assessment_fulfills_practical_role(
        &self,
        work: &WorkDivisionView,
        observed: &BTreeSet<u64>,
    ) -> bool {
        if work.step != "accept"
            || work.recipient.is_some()
            || work.relay.is_some()
            || work.shift.is_some()
            || !observed.contains(&work.source)
        {
            return false;
        }
        let Some(creator) = self.state.creator.as_ref() else {
            return false;
        };
        let Some(assessment) = creator
            .advancement
            .as_ref()
            .and_then(|a| a.assessment_source)
            .filter(|source| *source > work.source && observed.contains(source))
        else {
            return false;
        };
        let proof = self
            .receipts()
            .iter()
            .flat_map(|receipt| receipt.events().iter())
            .find(|event| {
                event.sequence() == assessment && event.witnesses().contains(&self.seed.player)
            });
        let Some(proof) = proof else { return false };
        let Effect::CreatorDialogue(turn) = proof.outcome() else {
            return false;
        };
        let Some(mark) = turn
            .gameplay
            .iter()
            .filter(|effect| effect.kind == CreatorGameplayKind::Performed)
            .find_map(|effect| effect.practical.as_ref())
        else {
            return false;
        };
        let Some(supervisor) = mark
            .partner
            .as_ref()
            .filter(|actor| proof.witnesses().contains(*actor))
        else {
            return false;
        };
        if !contains(&tokens(&work.player_task), &mark.operation)
            || !contains(&tokens(&work.helper_task), &mark.target)
            || !contains(&tokens(&work.answer), &mark.tool)
        {
            return false;
        }
        self.receipts().iter().any(|receipt| {
            receipt.request().intent.addressed_dialogue().is_some_and(|(_, actor, _)| actor == supervisor)
                && receipt.events().iter().any(|event| event.sequence() == work.source
                    && event.witnesses().contains(&self.seed.player) && event.witnesses().contains(supervisor)
                    && matches!(event.outcome(), Effect::CreatorDialogue(turn)
                        if turn.gameplay.iter().any(|effect| effect.division.as_ref() == Some(work))))
        })
    }

    /// A question can refer to the proposed observable rather than repeating
    /// the instrument name. A witnessed setup is not a measured outcome.
    pub(in crate::engine) fn practical_result_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        input: &[String],
    ) -> Option<(Option<u64>, Vec<String>)> {
        if !input.first().is_some_and(|word| {
            matches!(
                word.as_str(),
                "did" | "does" | "was" | "were" | "has" | "have" | "what"
            )
        }) || any(
            input,
            "borrow lend loan promise pretend assume suppose if should invite told",
        ) {
            return None;
        }
        let comparison = any(input, "match matched equal equalled differ difference changed show prove establish confirm compare");
        let origin = self.seed.initial_world.as_ref()?;
        let trials = &self.state.creator.as_ref()?.practical.finished;
        let says_term = |term: &str| input.iter().any(|word| noun_key(word) == noun_key(term));
        let mut matching = trials.iter().rev().filter(|past| {
            let p = &past.plan;
            if p.method != Method::Declared || past.player_account.is_some() {
                return false;
            }
            let named = contains(input, &p.tool) || self.refers_to_trial_object(input, &p.tool);
            let authored_terms = origin
                .creator_rules
                .iter()
                .flat_map(|r| &r.practical_objects)
                .filter(|object| object.name.eq_ignore_ascii_case(&p.tool))
                .flat_map(|object| object.affordances.iter().flat_map(|use_| words(use_)));
            let uses_term = words(&p.tool)
                .chain(words(p.declared.as_deref().unwrap_or_default()))
                .chain(authored_terms)
                .any(|term| result_term(&term) && says_term(&term));
            let proposal_match = self
                .receipts()
                .iter()
                .find(|receipt| {
                    receipt
                        .events()
                        .iter()
                        .any(|event| event.sequence() == p.source)
                })
                .and_then(|receipt| receipt.request().intent.original_input())
                .is_some_and(|proposal| {
                    let proposal = tokens(proposal);
                    let Some(start) = proposal.windows(2).position(|pair| {
                        matches!(
                            pair[0].as_str(),
                            "see" | "check" | "test" | "learn" | "find"
                        ) && matches!(pair[1].as_str(), "if" | "whether")
                    }) else {
                        return false;
                    };
                    proposal[start + 2..]
                        .iter()
                        .filter(|term| result_term(term) && says_term(term))
                        .map(|term| noun_key(term))
                        .collect::<BTreeSet<_>>()
                        .len()
                        >= 2
                });
            (comparison && (named || uses_term)) || proposal_match
        });
        let past = matching.next()?;
        if matching.any(|other| {
            other.plan.tool != past.plan.tool || other.plan.subject != past.plan.subject
        }) {
            return None;
        }
        if !trial_visible_to(self, past, speaker, audience) {
            return Some((
                None,
                vec![
                    "I can't give a firsthand answer to that question here.".into(),
                    "I don't have shared evidence for that result.".into(),
                ],
            ));
        }
        let p = &past.plan;
        let action = if p.operator == speaker {
            "We tried"
        } else {
            "I watched you try"
        };
        Some((Some(past.source), vec![
            format!("{action} the {} at the {}. That tells me about the setup, but I don't have a reading that answers that.", p.tool, p.subject),
            format!("{action} the {} at the {}. I can vouch for how the trial was set up. The result is still open.", p.tool, p.subject),
        ]))
    }

    /// Resolve the latest relevant account before checking its listeners.
    /// Never substitute an older public observation for a newer private one.
    pub(crate) fn shared_view_report(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let body = draft.trim().strip_suffix('?')?;
        if body.contains(['.', '?', '!', ';', '\n', '"', '“']) {
            return None;
        }
        let input = tokens(body);
        if !any(&input, "what remember recall repeat remind")
            || any(
                &input,
                "if would could should instead unless imagine and then",
            )
        {
            return None;
        }
        let name_at = ["did i tell", "did i say to", "i told", "i reported to"]
            .iter()
            .find_map(|prefix| {
                let query = tokens(prefix);
                input
                    .windows(query.len())
                    .position(|w| w == query)
                    .map(|i| i + query.len())
            })?;
        let named = input.get(name_at)?;
        let work = self
            .state()
            .creator
            .as_ref()?
            .practical
            .finished
            .iter()
            .rev()
            .find(|past| {
                let Some(view) = past.plan.observer.as_ref() else {
                    return false;
                };
                if !contains(&input, &view.position)
                    && !any(&input, "saw noticed heard reading view")
                {
                    return false;
                }
                self.state()
                    .actors
                    .get(&past.plan.operator)
                    .is_some_and(|actor| {
                        named == "you" && past.plan.operator == speaker
                            || words(&actor.name).next().as_ref() == Some(named)
                                && self
                                    .state()
                                    .actors
                                    .values()
                                    .filter(|p| words(&p.name).next().as_ref() == Some(named))
                                    .count()
                                    == 1
                    })
            })?;
        let Some(account) = work.player_account.as_ref() else {
            return Some((None, String::new()));
        };
        if !account.listeners.contains(speaker)
            || !audience.is_subset(&account.listeners)
            || !trial_visible_to(self, work, speaker, audience)
        {
            return Some((None, String::new()));
        }
        let witnessed = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|r| r.events())
            .any(|event| {
                if event.sequence() != account.source
                    || !event.witnesses().contains(&self.seed().player)
                    || !event.witnesses().contains(speaker)
                    || !audience.is_subset(event.witnesses())
                {
                    return false;
                }
                let Effect::CreatorDialogue(turn) = event.outcome() else {
                    return false;
                };
                turn.gameplay
                    .iter()
                    .any(|g| g.title == "Player reports their view")
            });
        if !witnessed {
            return Some((None, String::new()));
        }
        Some((Some(account.source), account.statement.clone()))
    }

    /// Resolve a question about what someone could say about a finished
    /// experiment. A result is available only in an audience that saw it.
    /// This read does not submit a report, start another trial or grant a loan.
    pub fn firsthand_trial_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', '!', ';', '\n', '"', '“', '”']) {
            return None;
        }
        let input = tokens(question);
        if !report_about_work(&input)
            || !any(
                &input,
                "trial experiment test check measurement reading result",
            )
            || any(&input, "if suppose pretend borrow lend instead next")
        {
            return None;
        }
        let mut candidates = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| {
                receipt
                    .events()
                    .iter()
                    .rev()
                    .map(move |event| (receipt, event))
            })
            .filter(|(_, event)| event.witnesses().contains(&self.seed.player))
            .filter_map(|(receipt, event)| {
                let Effect::CreatorDialogue(effects) = event.outcome() else {
                    return None;
                };
                let work = effects
                    .gameplay
                    .iter()
                    .rev()
                    .filter(|effect| effect.kind == CreatorGameplayKind::Performed)
                    .find_map(|effect| effect.practical.as_ref())?;
                let names_tool =
                    contains(&input, &work.tool) || self.refers_to_trial_object(&input, &work.tool);
                let names_view = contains(&input, &work.target);
                let at = input
                    .iter()
                    .rposition(|word| matches!(word.as_str(), "at" | "from"));
                if !(names_tool || names_view)
                    || at.is_some_and(|at| {
                        let place = &input[at + 1..];
                        !place.is_empty() && !contains(place, &work.target)
                    })
                {
                    return None;
                }
                Some((receipt, event, work))
            });
        let (receipt, event, work) = candidates.next()?;
        if candidates.any(|(_, _, prior)| prior.tool != work.tool || prior.target != work.target) {
            return None;
        }
        if !event.witnesses().contains(speaker) || !audience.is_subset(event.witnesses()) {
            return Some((
                None,
                "I can't give this group a firsthand account of that check.".into(),
            ));
        }
        let speaker_led_trial = receipt
            .request()
            .intent
            .addressed_dialogue()
            .is_some_and(|(_, actor, _)| actor == speaker);
        let line = if speaker_led_trial {
            work.limit.clone()
        } else {
            observer_setup_report(&work.tool, &work.target, &work.operation)
        };
        Some((Some(event.sequence()), line))
    }

    /// Answer a question about an outstanding offer within its existing
    /// witness scope. Speaking about the offer leaves signing to the player.
    pub fn bounded_handoff_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(Option<u64>, String)> {
        let actor = self.state.actors.get(speaker)?;
        let question = draft.trim().strip_suffix('?')?;
        if question.contains(['?', '.', '!', ';', '\n', '"', '“', '”']) {
            return None;
        }
        let question = question
            .split_once(',')
            .filter(|(name, _)| {
                name.trim().eq_ignore_ascii_case(&actor.name)
                    || actor
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
            })
            .map_or(question, |(_, question)| question);
        let input = tokens(question);
        let privacy = input.first().is_some_and(|word| {
            matches!(
                word.as_str(),
                "what" | "how" | "would" | "could" | "will" | "if"
            )
        }) && [
            "keep it private",
            "keep the account private",
            "keep the report private",
            "keep it between us",
            "keep the account between us",
            "keep the report between us",
            "keeping it private",
            "keeping the account private",
        ]
        .iter()
        .any(|phrase| contains(&input, phrase));
        let mentions_account = if privacy {
            true
        } else {
            let [modal, you, rest @ ..] = input.as_slice() else {
                return None;
            };
            let rest = if rest.first().is_some_and(|word| word == "still") {
                &rest[1..]
            } else {
                rest
            };
            if !matches!(modal.as_str(), "will" | "would" | "could" | "can")
                || you != "you"
                || !(rest.first().is_some_and(|word| word == "sign")
                    || contains(rest, "put your name to")
                    || contains(rest, "put your name on"))
                || !any(rest, "note account report record findings check")
                || any(rest, "if suppose pretend rehearse not never")
            {
                return None;
            }
            any(rest, "trial test check account")
        };
        let state = self.state.creator.as_ref()?;
        let asked_position = input
            .iter()
            .rposition(|word| matches!(word.as_str(), "at" | "from"));
        let visible = |source| {
            self.receipts()
                .iter()
                .rev()
                .flat_map(|r| r.events().iter())
                .find(|event| event.sequence() == source)
                .is_some_and(|event| {
                    event.witnesses().contains(speaker)
                        && event.witnesses().contains(&self.seed.player)
                        && audience.is_subset(event.witnesses())
                })
        };
        let mut offers = state.practical.finished.iter().rev().filter(|work| {
            let plan = &work.plan;
            plan.method == Method::Declared
                && plan.operator == speaker
                && plan.location == actor.location
                && audience.is_subset(&plan.audience)
                && work.offered
                && !work.kept_private
                && work.signed.is_none()
                && visible(work.source)
                && work.offered_at.is_some_and(visible)
        });
        let not_available = || {
            Some((
                None,
                if privacy {
                    "I don't have an open handoff I can discuss with this group."
                } else {
                    "I can only sign for a check I made and can discuss with this group."
                }
                .into(),
            ))
        };
        let pick = |work: &&Completed| {
            let named_tool = contains(&input, &work.plan.tool)
                || self.refers_to_trial_object(&input, &work.plan.tool);
            let position_matches =
                asked_position.is_none_or(|at| contains(&input[at + 1..], &work.plan.subject));
            position_matches && (named_tool || contains(&input, &work.plan.subject))
        };
        let mut named = offers.clone().filter(pick);
        let work = if let Some(work) = named.next() {
            if named.any(|other| {
                other.plan.tool != work.plan.tool || other.plan.subject != work.plan.subject
            }) {
                return Some((
                    None,
                    "Which check do you mean? Name the setup you want me to vouch for.".into(),
                ));
            }
            work
        } else {
            if asked_position.is_some() || !mentions_account {
                return not_available();
            }
            let Some(work) = offers.next() else {
                return not_available();
            };
            if offers.next().is_some() {
                return Some((
                    None,
                    "Which check do you mean? Name the setup you want me to vouch for.".into(),
                ));
            }
            work
        };
        if privacy {
            return Some((work.offered_at,
                "If we keep it private, I won't sign or pass it on. The people who saw the check can still rely on what they saw. The choice is yours."
                    .into()));
        }
        Some((work.offered_at, format!(
            "I can sign for our use of the {} at the {}. The note can cover what I checked there. Tell me to go ahead when you're ready.",
            work.plan.tool, work.plan.subject,
        )))
    }

    pub fn practical_account_line(evidence: &str, emphasize_limit: bool) -> String {
        if emphasize_limit {
            format!("{evidence} I'd keep the report to that.")
        } else {
            evidence.to_owned()
        }
    }

    pub(super) fn witnessed_practical_credit(
        &self,
        observer: &str,
        tool_name: &str,
    ) -> Option<u64> {
        self.receipts()
            .iter()
            .rev()
            .flat_map(|r| r.events().iter().rev())
            .filter(|e| {
                e.witnesses().contains(observer) && e.witnesses().contains(&self.seed.player)
            })
            .find_map(|event| {
                let Effect::CreatorDialogue(effects) = event.outcome() else {
                    return None;
                };
                effects
                    .gameplay
                    .iter()
                    .rev()
                    .find(|g| {
                        g.kind == CreatorGameplayKind::Performed
                            && g.practical
                                .as_ref()
                                .is_some_and(|m| m.tool.eq_ignore_ascii_case(tool_name))
                    })
                    .map(|g| g.source)
            })
    }
}
use crate::story_authoring::{
    CreatorKeeperRoleV1 as Role, CreatorMeasurementModeV1 as Mode, InitialWorldOriginV1,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Inspect,
    Fasten,
    Crease,
    Flatten,
    Mark,
    Position,
    Illuminate,
    Declared,
}
impl Method {
    fn from(verb: &str) -> Option<Self> {
        match verb {
            "trace" | "inspect" | "examine" | "survey" | "view" | "look" | "follow" | "scan"
            | "outline" | "read" => Some(Self::Inspect),
            "stitch" | "sew" | "secure" | "fasten" | "tie" | "bind" | "lace" | "attach"
            | "lash" => Some(Self::Fasten),
            "crease" | "fold" => Some(Self::Crease),
            "flatten" | "smooth" => Some(Self::Flatten),
            "mark" | "stamp" | "label" => Some(Self::Mark),
            _ => None,
        }
    }
    fn for_recipe(verb: &str, recipe: CreatorRecipe) -> Option<Self> {
        Self::from(verb).or_else(|| {
            (recipe.open_cooperation() && motion::movement_verb(verb)).then_some(Self::Position)
        })
    }
    fn label(self) -> &'static str {
        match self {
            Self::Inspect => "inspection",
            Self::Fasten => "fastening",
            Self::Mark => "marking",
            Self::Position => "positioning",
            Self::Illuminate => "surface inspection",
            Self::Declared => "supervised trial",
            Self::Crease => "creasing",
            Self::Flatten => "flattening",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tool {
    name: String,
    operations: Vec<Method>,
    declared: Vec<String>,
    limit: Option<String>,
    keeper: Option<Role>,
    cost: Option<String>,
}
/// The player's separate vantage is a proposed part of a setup. Their own
/// account must be supplied after the trial; nobody gets a reading by proxy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlayerView {
    pub actor: String,
    pub position: String,
    pub purpose: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Plan {
    observer: Option<PlayerView>,
    tool: String,
    subject: String,
    destination: Option<String>,
    method: Method,
    location: String,
    operator: String,
    audience: BTreeSet<String>,
    approved: bool,
    revised: bool,
    source: u64,
    partner: Option<motion::Partner>,
    support: Option<String>,
    comparison: Option<declared::Comparison>,
    declared: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct PlayerAccount {
    statement: String,
    listeners: BTreeSet<String>,
    source: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Completed {
    plan: Plan,
    result: String,
    player_account: Option<PlayerAccount>,
    source: u64,
    offered: bool,
    offered_at: Option<u64>,
    // Projection-only sources for the offers and privacy decisions on this exact trial.
    handoff_sources: Vec<u64>,
    kept_private: bool,
    signed: Option<u64>,
}
// A counteroffer is scoped to the current witnessed setup. It never
// changes the place or method that a subsequent performance would use
// until the player accepts.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ContactOffer {
    source: u64,
    missing: String,
    site: String,
    motion: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct Notebook {
    offer: Option<ContactOffer>,
    pending: Option<Plan>,
    finished: Vec<Completed>,
}
fn tokens(text: &str) -> Vec<String> {
    words(text).collect()
}
pub(super) fn contains(txt: &[String], name: &str) -> bool {
    let term = tokens(name);
    !term.is_empty() && txt.windows(term.len()).any(|s| s == term)
}
pub(super) fn any(txt: &[String], terms: &str) -> bool {
    txt.iter().any(|w| terms.split_whitespace().any(|s| s == w))
}
fn clause(text: &str) -> &str {
    text.split(['.', '!', '?', '\n', ';'])
        .map(str::trim)
        .rfind(|s| !s.is_empty())
        .unwrap_or(text)
}
fn scene<'a>(
    origin: &'a InitialWorldOriginV1,
    here: &str,
) -> Option<&'a crate::story_authoring::InitialLocationV1> {
    here.rsplit('-')
        .next()?
        .parse::<usize>()
        .ok()
        .and_then(|idx| origin.accepted.locations.get(idx))
}
fn evidence<'a>(
    origin: &'a InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &'a SharedWorld<'a>,
) -> Vec<&'a str> {
    let mut sources: Vec<_> = scene(origin, n.location)
        .into_iter()
        .map(|l| l.description.as_str())
        .collect();
    if n.social.audience.len() == 1 {
        sources.extend(world.facts.iter().copied());
    } else if n.recipe.group_practical_scope() {
        // Use canonical fact audiences instead of deriving a shifted cast index.
        let seed = &n.social.engine.seed;
        if let Some(prefix) = seed.id.strip_prefix("world-") {
            sources.extend(
                origin
                    .accepted
                    .facts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, authored)| {
                        let fact = seed.facts.get(&format!("f-{prefix}-world-{i}"))?;
                        (fact.known_by.contains(n.player)
                            && n.social.audience.is_subset(&fact.known_by))
                        .then_some(authored.text.as_str())
                    }),
            );
        }
    } else {
        let ids = n
            .social
            .audience
            .iter()
            .filter_map(|id| id.rsplit('-').next()?.parse::<u16>().ok().map(|i| i + 1))
            .collect::<Vec<_>>();
        sources.extend(
            origin
                .accepted
                .facts
                .iter()
                .filter(|f| f.known_by.contains(&0) && ids.iter().all(|i| f.known_by.contains(i)))
                .map(|f| f.text.as_str()),
        );
    }
    sources.extend(world.items.iter().map(String::as_str));
    sources
}
fn mentioned(sources: &[&str], name: &str) -> bool {
    sources.iter().any(|s| contains(&tokens(s), name))
}
fn tools(
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    sources: &[&str],
    state: &CreatorState,
) -> Vec<Tool> {
    let mut tools = Vec::new();
    let here = scene(origin, n.location).map(|l| l.name.as_str());
    let available = |name: &str, place: Option<&str>| {
        if let Some(held) = state
            .custody
            .iter()
            .find(|c| c.display_name.eq_ignore_ascii_case(name) && c.quantity > 0)
        {
            return held.holder_id == n.player || held.holder_id == n.listener;
        }
        place.is_none_or(|p| here.is_some_and(|l| l.eq_ignore_ascii_case(p)))
            && (mentioned(sources, name)
                || (n.recipe.open_cooperation() || n.recipe.checked_title_tools())
                    && place.is_some())
    };
    if let Some(rules) = &origin.creator_rules {
        for obj in &rules.practical_objects {
            if available(&obj.name, obj.place.as_deref()) {
                tools.push(Tool {
                    name: obj.name.clone(),
                    declared: obj.affordances.clone(),
                    operations: obj
                        .affordances
                        .iter()
                        .flat_map(|v| words(v))
                        .filter_map(|v| Method::for_recipe(&v, n.recipe))
                        .collect(),
                    limit: None,
                    keeper: obj.keeper,
                    cost: obj.cost_stat.clone(),
                });
            }
        }
        for item in &rules.field_equipment {
            if !available(&item.name, item.place.as_deref())
                || tools
                    .iter()
                    .any(|t| t.name.eq_ignore_ascii_case(&item.name))
            {
                continue;
            }
            if matches!(item.mode, Mode::Visual | Mode::Sound | Mode::Count) {
                tools.push(Tool {
                    name: item.name.clone(),
                    declared: vec![],
                    operations: if n.recipe.deliberate_practical_use() && item.mode != Mode::Visual
                    {
                        vec![]
                    } else {
                        vec![Method::Inspect]
                    },
                    limit: Some(item.limit.clone()),
                    keeper: None,
                    cost: item.cost_stat.clone(),
                });
            }
        }
    }
    tools
}
fn note(
    turn: &mut GameplayTurn,
    kind: CreatorGameplayKind,
    title: &str,
    reply: String,
    source: u64,
) {
    turn.practical = true;
    turn.quiet_rules = true;
    turn.read_only = true;
    turn.ending_text = None;
    turn.record(kind, title, &reply, source, None);
    turn.reply = Some(reply);
}
fn object_name(parts: &[String], sources: &[&str], recipe: CreatorRecipe) -> Option<String> {
    let skip = |x: &str| {
        matches!(
            x,
            "the" | "a" | "an" | "our" | "my" | "its" | "this" | "that"
        )
    };
    let parts = parts
        .iter()
        .skip_while(|w| skip(w))
        .take_while(|w| {
            if !recipe.early_tool_history() && matches!(w.as_str(), "along" | "across" | "at") {
                return false;
            }
            !matches!(
                w.as_str(),
                "with"
                    | "using"
                    | "through"
                    | "around"
                    | "before"
                    | "after"
                    | "without"
                    | "so"
                    | "while"
                    | "until"
                    | "from"
                    | "against"
                    | "and"
            )
        })
        .cloned()
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return None;
    }
    let part = parts
        .iter()
        .rposition(|w| w == "of")
        .map(|i| &parts[i + 1..])
        .unwrap_or(&parts);
    let name = part
        .iter()
        .skip_while(|w| skip(w))
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    (!name.is_empty() && name.len() <= 70 && mentioned(sources, &name)).then_some(name)
}
fn limitation(p: &Plan, t: &Tool, src: &[&str]) -> String {
    match p.method{
        Method::Declared => "Choose a reference we can both observe here.".into(),
        Method::Position => motion::limitation(p),
        Method::Illuminate => light::limitation(p),
        Method::Inspect=>format!("{} A single view can't establish depth or clearance.",t.limit.as_deref().unwrap_or("Changing position alters the apparent outline. Hold a visible edge fixed.")),
        Method::Fasten=>{
            let dst=p.destination.as_deref().unwrap_or(&p.subject);
            if src.iter().any(|s|any(&tokens(s),"holes hole perforations punched slots eyelets")) {
                format!("A new puncture could damage the {dst}. Use existing holes or slots and keep the face clear before fastening the {}.",p.subject)
            }else{format!("A new puncture could damage the {dst}. Can you tie around an accessible edge without piercing its face?")}
        }
        Method::Crease => format!("A fold across the face could crack or hide its detail. Where on the {} can you make a crease without crossing the printed or marked area?",p.subject),
        Method::Flatten => format!("Rubbing across the face could transfer or smear its detail. How will you support the {} and apply pressure without dragging the tool over the face?",p.subject),
        Method::Mark=>format!("A mark across the face could hide the original detail. Choose an unused margin or a separate tag on the {}.",p.subject),
    }
}
fn revision(p: &Plan, input: &[String], sources: &[&str]) -> bool {
    match p.method {
        Method::Declared => false,
        Method::Illuminate => light::revision(p, input),
        Method::Position => false, // The partner or the supporting object must be checked in this scene.
        Method::Inspect => {
            any(
                input,
                "fixed fix lock hold steady same match keep brace constant",
            ) && any(
                input,
                "edge exposure framing angle frame reference position corner focus",
            )
        }
        Method::Fasten => {
            (any(input, "existing same sewn punched original old")
                && any(input, "holes hole slots perforations eyelets")
                && sources
                    .iter()
                    .any(|s| any(&tokens(s), "holes hole slots perforations eyelets")))
                || any(input, "around")
                    && any(input, "edge edges corner loop outside")
                    && any(input, "tie bind lace wrap")
        }
        Method::Crease => {
            any(input, "margin edge border")
                && any(input, "blank unprinted unused clear outside away")
        }
        Method::Flatten => {
            any(input, "support backed backing level flat board bench")
                && any(input, "press pressure gently gentle lift straight lightly")
        }
        Method::Mark => {
            any(input, "margin unused tag edge")
                && any(input, "only clear separate blank keep mark")
        }
    }
}
/// A stated intention can open a plan. Once the method is ready it still
/// needs the player's go-ahead before the engine moves or spends anything.
fn states_intention(input: &[String]) -> bool {
    let Some((speaker, tail)) = input.split_first() else {
        return false;
    };
    if !matches!(speaker.as_str(), "i" | "we") {
        return false;
    }
    let mut speech = tail
        .iter()
        .map(String::as_str)
        .skip_while(|s| matches!(*s, "just" | "still" | "only" | "really"));
    match speech.next() {
        Some("want" | "hope" | "wish" | "plan" | "intend" | "expect") => {
            speech.next() == Some("to")
        }
        Some("consider" | "contemplate" | "propose" | "suggest" | "wonder") => true,
        Some("m" | "am" | "re" | "are") => matches!(
            speech.next(),
            Some("thinking" | "planning" | "considering" | "hoping" | "wondering")
        ),
        _ => false,
    }
}

fn proposal(input: &[String], text: &str) -> bool {
    text.trim_end().ends_with('?')
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "could" | "would" | "can" | "suppose" | "what" | "may" | "should"
            )
        })
        || any(
            input,
            "propose suggest rehearse practice pretend might someday promise",
        )
        || contains(input, "i would")
}
fn finish(
    state: &mut CreatorState,
    n: &Participants<'_>,
    world: &[&str],
    t: &Tool,
    mut p: Plan,
    source: u64,
    turn: &mut GameplayTurn,
) {
    use CreatorGameplayKind as K;
    if !p.approved {
        note(
            turn,
            K::Setback,
            "Permission needed",
            "Ask the keeper to approve this use before doing the work.".into(),
            source,
        );
        return;
    }
    if p.method == Method::Position {
        if let Some(reason) = motion::barrier(state, n, &p) {
            note(turn, K::Setback, "Load still in place", reason, source);
            return;
        }
    }
    if !p.revised {
        note(
            turn,
            K::Setback,
            "Method needs revision",
            limitation(&p, t, world),
            source,
        );
        return;
    }
    if p.location != n.location || p.operator != n.listener {
        note(turn,K::Setback,"Witness needed","Return to the original working position with the person who agreed to witness this use.".into(),source);
        return;
    }
    if p.method != Method::Position && !n.social.audience.is_subset(&p.audience) {
        note(
            turn,
            K::Setback,
            "Witnesses changed",
            "Explain the revised method to everyone here before acting together.".into(),
            source,
        );
        return;
    }
    if t.cost
        .as_ref()
        .is_some_and(|id| !state.stats.iter().any(|s| s.id == *id && s.value > s.min))
    {
        note(
            turn,
            K::Setback,
            "Supply exhausted",
            format!("There isn't another unit available for the {}.", t.name),
            source,
        );
        return;
    }
    if n.recipe.group_practical_scope() && p.method == Method::Declared {
        // A listener can see the proposal and miss the demonstration. Record
        // the witnessed performance before checking whether it is a repeat.
        p.audience = n.social.audience.clone();
    }
    if !matches!(
        p.method,
        Method::Inspect | Method::Illuminate | Method::Position
    ) && state.practical.finished.iter().any(|f| {
        f.plan.location == p.location
            && f.plan.subject == p.subject
            && f.plan.destination == p.destination
            && f.plan.method == p.method
            && f.plan.declared == p.declared
            && f.plan.comparison == p.comparison
            && f.plan.observer.as_ref().map(|o| (&o.actor, &o.position))
                == p.observer.as_ref().map(|o| (&o.actor, &o.position))
            && (!(n.recipe.explicit_handoffs() || n.recipe.group_practical_scope())
                || p.method != Method::Declared
                || f.plan.tool == p.tool
                    && f.plan.operator == p.operator
                    && f.plan.audience == p.audience)
    }) {
        note(
            turn,
            K::Lead,
            "Work already recorded",
            format!("That work on the {} is already in place.", p.subject),
            source,
        );
        return;
    }
    let finding=match p.method{
        Method::Declared => declared::finding(&p, n),
        Method::Position => motion::finding(&p),
        Method::Illuminate => light::finding(&p,world),
        Method::Inspect=>{
            let observation=world.iter().flat_map(|s|s.split_inclusive(['.','!','?'])).map(|s|s.trim().trim_start_matches(['”','’','"']).trim())
                .filter(|s|contains(&tokens(s),&p.subject)).min_by_key(|s|s.len()).filter(|s|s.chars().count()<=220)
                .unwrap_or("The fixed reference stays in view.");
            if n.recipe.early_tool_history() || any(&tokens(observation),"trapped jammed obstructed stuck blocked clearance") {
                format!("{observation} From the {} we can trace the visible edge of the {}, but clearance beyond it remains unverified. Keep the mechanism still until someone can check on site.",p.tool,p.subject)
            } else {
                format!("{observation} The fixed reference on the {} lets us trace the visible outline of the {}. The far side remains unexamined.",p.tool,p.subject)
            }
        },
        Method::Fasten=>format!("The {} is now fastened to the {} with the {}. The chosen fastening leaves the face clear.",p.subject,p.destination.as_deref().unwrap_or(&p.subject),p.tool),
        Method::Crease=>format!("The {} now has a crease along the chosen margin. The {} kept the fold off the marked face.",p.subject,p.tool),
        Method::Flatten=>format!("The {} rests flat where the {} pressed against the supported surface. Its markings remain visible.",p.subject,p.tool),
        Method::Mark if p.destination.as_deref() == Some("separate tag") => format!("The separate tag for the {} carries the mark made with the {}. The original face is clear.",p.subject,p.tool),
        Method::Mark=>format!("The chosen margin of the {} now carries the mark made with the {}. The original face is clear.",p.subject,p.tool),
    };
    let cost = t
        .cost
        .as_ref()
        .and_then(|id| state.stats.iter().find(|s| s.id == *id))
        .map_or_else(
            || "No consumable spent.".into(),
            |s| {
                if n.recipe.early_tool_history() {
                    format!("One unit of {} spent. {} remain.", s.name, s.value - 1)
                } else {
                    format!("{} remaining after this use: {}.", s.name, s.value - 1)
                }
            },
        );
    note(
        turn,
        K::Performed,
        "Practical work",
        format!(
            "{finding} {} witnessed the {}. {cost}",
            n.speaker_name,
            p.method.label()
        ),
        source,
    );
    turn.effects.last_mut().unwrap().practical = Some(PracticalUse {
        tool: p.tool.clone(),
        target: p.subject.clone(),
        operation: p
            .declared
            .clone()
            .unwrap_or_else(|| p.method.label().into()),
        limit: finding.clone(),
        comparison: p.comparison.is_some() || p.observer.is_some(),
        observer: p.observer.clone(),
        partner: p
            .partner
            .as_ref()
            .map(|helper| helper.id.clone())
            .or_else(|| (p.method == Method::Declared).then(|| p.operator.clone())),
    });
    turn.input_kind = CreatorInputKind::Action;
    turn.sample_cost = t.cost.clone();
    if n.recipe.open_cooperation() {
        p.audience = n.social.audience.clone();
    }
    state.practical.finished.push(Completed {
        plan: p,
        result: finding,
        player_account: None,
        source,
        offered: false,
        offered_at: None,
        handoff_sources: Vec::new(),
        kept_private: false,
        signed: None,
    });
    state.practical.pending = None;
}
pub(super) fn compare(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let sources = evidence(origin, n, world);
    let available = tools(origin, n, &sources, state);
    if n.recipe.directed_scene()
        && declared::observer_trial(state, origin, n, &sources, &available, text, source, turn)
    {
        return true;
    }
    if !n.recipe.comparative_trials() {
        // Restore two-position trials without activating historical comparison rules.
        return false;
    }
    if declared::compare(state, n, &sources, &available, text, source, turn) {
        return true;
    }
    state.practical.pending.is_none()
        && declared::initial_comparison(&tokens(text), n.recipe).is_some()
        && declared::resolve(state, origin, n, &sources, &available, text, source, turn)
}

pub(super) fn declared_title_turn(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let sources = evidence(origin, n, world);
    let available = tools(origin, n, &sources, state);
    // A declared instrument normally wins over other scene actions. Resolve
    // both roles before its single-operator path can discard the second one.
    if n.recipe.shared_setup()
        && declared::observer_trial(state, origin, n, &sources, &available, text, source, turn)
    {
        return true;
    }
    declared::resolve(state, origin, n, &sources, &available, text, source, turn)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    world: &SharedWorld<'_>,
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    use CreatorGameplayKind as K;
    let sources = evidence(origin, n, world);
    let mut utterance = clause(text);
    // A following preservation instruction can qualify a proposed revision:
    // it supplies a constraint, rather than replacing the player's method.
    if n.recipe.controlled_trial() {
        if let Some(plan) = state
            .practical
            .pending
            .as_ref()
            .filter(|p| !p.revised && p_is_known(p, n))
        {
            let mut parts = text
                .split(['.', '!', '?', ';', '\n'])
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let (Some(first), Some(constraint), None) =
                (parts.next(), parts.next(), parts.next())
            {
                let proposal = tokens(first);
                let qualifier = tokens(constraint);
                if proposal.first().is_some_and(|w| {
                    matches!(
                        w.as_str(),
                        "use" | "keep" | "hold" | "place" | "choose" | "put"
                    )
                }) && qualifier.first().is_some_and(|w| {
                    matches!(w.as_str(), "keep" | "leave" | "preserve" | "protect")
                }) && any(
                    &qualifier,
                    "clear fixed untouched constant unchanged steady",
                ) && revision(plan, &tokens(text), &sources)
                {
                    utterance = text;
                }
            }
        }
    }
    let input = tokens(utterance);
    let line = input.join(" ");
    if input.is_empty() {
        return false;
    }
    let available = tools(origin, n, &sources, state);
    if n.recipe.declared_operations()
        && declared::resolve(state, origin, n, &sources, &available, text, source, turn)
    {
        return true;
    }
    let intention = n.recipe.open_cooperation() && states_intention(&input);
    if intention
        && state.practical.pending.as_ref().is_some_and(|p| {
            p.revised
                && p_is_known(p, n)
                && (contains(&input, &p.subject)
                    || contains(&input, &p.tool)
                    || any(&input, "it method pass lift raising move shift together"))
        })
    {
        note(
            turn,
            K::Lead,
            "Intention discussed",
            "Understood. I'll wait for your signal before we start.".into(),
            source,
        );
        return true;
    }
    let guarded = n.recipe.deliberate_practical_use();
    let crew_cue = n.recipe.open_cooperation()
        && motion::present_cue(&input)
        && state
            .practical
            .pending
            .as_ref()
            .is_some_and(|p| p.method == Method::Position);
    let deferred = super::future_or_conditional(&input) && !crew_cue
        || any(&input, "rehearse practice imagine pretend someday tomorrow");
    if guarded {
        let explicit_tool = available.iter().any(|t| contains(&input, &t.name));
        let refers_to_plan = state.practical.pending.as_ref().is_some_and(|p| {
            p_is_known(p, n)
                && (contains(&input, &p.subject)
                    || contains(&input, &p.tool)
                    || any(&input, "it method trace fastening creasing flattening"))
        });
        if explicit_tool || refers_to_plan {
            let negative = [
                "i won t",
                "i will not",
                "i don t",
                "i do not",
                "i never",
                "i refuse",
                "i decline",
                "do not",
                "don t",
                "let s not",
                "please don t",
                "please do not",
            ]
            .iter()
            .any(|phrase| line.starts_with(phrase));
            let discussed = (refers_to_plan && deferred && !text.trim_end().ends_with('?'))
                || any(&input, "rehearse practice pretend imagine")
                || [
                    "i discuss",
                    "i describe",
                    "i say",
                    "i said",
                    "i tell",
                    "i recall",
                    "i remember",
                    "i promise",
                ]
                .iter()
                .any(|phrase| line.starts_with(phrase));
            if negative || discussed {
                if negative
                    && n.recipe.open_cooperation()
                    && state
                        .practical
                        .pending
                        .as_ref()
                        .is_some_and(|p| p.method == Method::Position && p_is_known(p, n))
                {
                    state.practical.pending = None;
                }
                let receipt = if negative {
                    "Tool left alone"
                } else {
                    "Method discussed"
                };
                let reply = if negative {
                    "I'll leave it as it is."
                } else {
                    "We can talk through the method. I'll wait until you actually do the work before I sign for anything."
                };
                note(turn, K::Lead, receipt, reply.into(), source);
                return true;
            }
        }
    }
    if text.trim_end().ends_with('?')
        && any(&input, "tools instruments equipment")
        && (any(&input, "available present here have got choose use")
            || line.starts_with("which tools")
            || line.starts_with("what tools"))
    {
        let reply = if available.is_empty() {
            "I can't identify a usable tool at this position. Which item do you have in hand?"
                .into()
        } else {
            format!(
                "Here we can use {}. Which tool and target do you have in mind?",
                available
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        note(turn, K::Lead, "Tools here", reply, source);
        return true;
    }
    if n.recipe.open_cooperation()
        && motion::follow_up(
            state, origin, n, &sources, &available, text, &input, source, turn,
        )
    {
        return true;
    }
    let shift = any(&input, "next another else help assist attend guide offer")
        && any(
            &input,
            "job help inspection installation inspect survey check attend next filter crew task",
        );
    let accept = matches!(
        line.as_str(),
        "yes" | "please do" | "yes please" | "go ahead" | "i accept" | "please do that"
    ) || (line.starts_with("yes ") || line.starts_with("please "))
        && any(&input, "hold keep watch relay attend check");
    let addressed = if n.recipe.attestation() {
        utterance
            .split_once(',')
            .filter(|(name, _)| {
                let name = name.trim();
                name.eq_ignore_ascii_case(n.speaker_name)
                    || n.speaker_name
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| name.eq_ignore_ascii_case(first))
            })
            .map(|(_, question)| tokens(question))
    } else {
        None
    };
    let inquiry_input = addressed.as_deref().unwrap_or(&input);
    let inquiry = (n.recipe.explicit_play_intent() && text.trim_end().ends_with('?'))
        .then(|| {
            [
                "what did you witness",
                "what did you personally witness",
                "what did you see firsthand",
                "what did you personally see",
                "did you witness anything",
                "did you personally witness",
            ]
            .iter()
            .find_map(|prefix| {
                let count = prefix.split_whitespace().count();
                inquiry_input
                    .iter()
                    .take(count)
                    .map(String::as_str)
                    .eq(prefix.split_whitespace())
                    .then(|| &inquiry_input[count..])
            })
        })
        .flatten();
    let personal = inquiry.is_some();
    let subject_words = inquiry
        .map(|w| match w.split_first() {
            Some((preposition, tail))
                if matches!(
                    preposition.as_str(),
                    "on" | "at" | "about" | "around" | "concerning"
                ) =>
            {
                tail
            }
            _ => w,
        })
        .filter(|w| !w.is_empty());
    let subject = subject_words.and_then(|name| object_name(name, &sources, n.recipe));
    let remember = text.trim_end().ends_with('?')
        && [
            "what did we do",
            "what did you witness",
            "what did the inspection show",
            "what did we learn",
            "what is fastened",
            "where is",
            "is the",
            "who witnessed",
        ]
        .iter()
        .any(|p| line.starts_with(p));
    for past in state
        .practical
        .finished
        .iter_mut()
        .rev()
        .filter(|f| f.plan.location == n.location)
    {
        let p = &past.plan;
        let visible = p.audience.contains(n.listener) && n.social.audience.is_subset(&p.audience);
        let report = (remember || personal)
            && (contains(&input, &p.subject)
                || contains(&input, &p.tool)
                || line.contains("inspection show")
                || personal && subject_words.is_none()
                || !n.recipe.explicit_play_intent() && line.contains("did you witness"));
        if visible && report {
            note(
                turn,
                K::Lead,
                "Witnessed practical work",
                past.result.clone(),
                source,
            );
            return true;
        }
        if p.method == Method::Fasten
            && !text.trim_end().ends_with('?')
            && contains(&input, &p.subject)
            && (contains(&input, "pick up") || any(&input, "entrust carry take give deliver"))
        {
            note(turn,K::Setback,"Fastening holds",format!("The {} is attached to the {}. It can't move separately while the fastening holds.",p.subject,p.destination.as_deref().unwrap_or("mount")),source);
            return true;
        }
        if !visible || p.operator != n.listener || past.signed.is_some() {
            continue;
        }
        let guarded_report = n.recipe.explicit_handoffs() && p.method == Method::Declared;
        if guarded_report && past.kept_private {
            continue;
        }
        if accept && past.offered && !guarded_report {
            past.signed = Some(source);
            let reply = if p.method == Method::Inspect {
                format!("I'll take that part of the watch. I've held the {} on the same reference and entered the visible {} in my handoff. The next observer can check what the view couldn't settle.",p.tool,p.subject)
            } else if n.recipe.early_tool_history() {
                format!("I've checked the {} fastening myself and entered the witnessed work in our handoff. The next job can start with that check.",p.subject)
            } else {
                format!("I've checked the {} on the {} myself and entered my observations in our handoff.",p.method.label(),p.subject)
            };
            note(turn, K::Fulfilled, "Crew follow-through", reply, source);
            return true;
        }
        if shift {
            past.offered = true;
            past.offered_at = Some(source);
            past.handoff_sources.push(source);
            let reply = if p.method == Method::Inspect && n.recipe.portable_handoffs() {
                format!("I can keep the {} on the same reference and sign over what we saw of the {}. Do you want me to take that watch for the next job?", p.tool, p.subject)
            } else if p.method == Method::Inspect {
                format!("I saw the {} through the {} with you. I can hold that view for the next inspection and hand over what we actually saw. Want me to take that watch?",p.subject,p.tool)
            } else if n.recipe.early_tool_history() {
                format!("I saw what you did to the {}. I can check the fastening for the next job and put my name to what I saw. Shall I?",p.subject)
            } else {
                format!("I saw what you did to the {}. I can check the {} for the next job and put my name to what I saw. Shall I?",p.subject,p.method.label())
            };
            note(turn, K::Proposed, "Crew offers a hand", reply, source);
            return true;
        }
    }
    if personal {
        // Report only material this speaker actually witnessed. Do not consult
        // anyone else's private plan, observations, or knowledge to explain a gap.
        let record = subject.as_deref().and_then(|target| {
            n.social
                .engine
                .receipts()
                .iter()
                .rev()
                .flat_map(|r| r.events().iter().rev())
                .filter(|event| {
                    event.witnesses().contains(n.listener)
                        && n.social.audience.is_subset(event.witnesses())
                })
                .find_map(|event| {
                    let Effect::CreatorDialogue(effects) = event.outcome() else {
                        return None;
                    };
                    effects
                        .gameplay
                        .iter()
                        .rev()
                        .find(|g| {
                            matches!(
                                g.kind,
                                K::Performed | K::Fulfilled | K::Entrusted | K::Returned
                            ) && contains(&tokens(&g.detail), target)
                        })
                        .map(|g| g.detail.clone())
                })
        });
        let reply = record.unwrap_or_else(||subject.map_or_else(
            ||"I don't have a firsthand account of that.".to_owned(),
            |name|format!("I know which {name} you mean. I don't have a firsthand account of work on it.")));
        note(turn, K::Lead, "Personal account", reply, source);
        return true;
    }
    let current = state.practical.pending.clone();
    if n.recipe.open_cooperation()
        && light::resolve(state, origin, n, &sources, &available, text, source, turn)
    {
        return true;
    }
    let mut choices: Vec<_> = available
        .iter()
        .filter(|tool| contains(&input, &tool.name))
        .collect();
    let action = input.iter().enumerate().find_map(|(at, word)| {
        Method::for_recipe(word, n.recipe)
            .filter(|m| {
                !n.recipe.early_tool_history() || !matches!(m, Method::Crease | Method::Flatten)
            })
            .map(|kind| (at, kind))
    });
    let planning = proposal(&input, text) || intention || guarded && deferred;
    let execute = !planning
        && ([
            "i try the method",
            "i carry out the revised method",
            "i run the trace",
            "i make the trace",
            "i do it",
            "i proceed",
            "go ahead with the trace",
            "i perform the trace",
            "i try it",
            "i go ahead",
            "i carry out the inspection",
            "i finish the fastening",
        ]
        .contains(&line.as_str())
            || line.starts_with("i ")
                && any(&input, "perform complete run carry execute")
                && (any(&input, "inspection trace fastening method stitch outline")
                    || !n.recipe.early_tool_history() && any(&input, "fold crease flattening")));
    if let Some(mut plan) = current.filter(|p| {
        !matches!(
            p.method,
            Method::Position | Method::Illuminate | Method::Declared
        )
    }) {
        let refers = revision(&plan, &input, &sources);
        let witness = text.trim_end().ends_with('?')
            && any(&input, "witness watch observe")
            && any(&input, "you");
        let known = p_is_known(&plan, n);
        let repeated = action.is_some_and(|(_, m)| m == plan.method)
            && !planning
            && (contains(&input, &plan.subject)
                || contains(&input, &plan.tool)
                || any(&input, "it that this now revised trace"));
        if (refers || witness || execute || repeated)
            && known
            && (choices.is_empty() || choices.iter().any(|t| t.name == plan.tool))
        {
            let Some(tool) = available.iter().find(|t| t.name == plan.tool) else {
                note(
                    turn,
                    K::Setback,
                    "Tool unavailable",
                    "The original tool isn't available at this working position.".into(),
                    source,
                );
                return true;
            };
            if witness {
                note(
                    turn,
                    K::Agreed,
                    "Witness ready",
                    format!(
                        "I'll watch the {} with you and record only what this use of the {} shows.",
                        plan.subject, plan.tool
                    ),
                    source,
                );
                return true;
            }
            if refers {
                if n.recipe.controlled_trial() && plan.method == Method::Mark && any(&input, "tag")
                {
                    if !mentioned(&sources, "tag")
                        && !available.iter().any(|t| any(&tokens(&t.name), "tag"))
                    {
                        note(turn, K::Setback, "Marking surface needed", format!(
                            "A separate tag would keep the face clear. I don't see a tag here. Where would it come from, or which unused margin of the {} should we mark?", plan.subject), source);
                        return true;
                    }
                    plan.destination = Some("separate tag".to_owned());
                }
                plan.revised = true;
            }
            if execute || repeated {
                finish(state, n, &sources, tool, plan, source, turn);
                return true;
            }
            let reply = if plan.revised {
                format!("That addresses the physical limit. I'll witness the {} on the {}. Carry out the revised method when you're ready.",plan.method.label(),plan.subject)
            } else {
                limitation(&plan, tool, &sources)
            };
            state.practical.pending = Some(plan);
            note(turn, K::Agreed, "Revised practical method", reply, source);
            return true;
        }
    }
    let Some((at, method)) = action else {
        if n.recipe.early_tool_history() {
            return false;
        }
        if let [tool] = choices.as_slice() {
            let asks_for_use = contains(&input, &format!("use the {} to", tool.name))
                || tool.declared.iter().any(|a| contains(&input, a));
            if asks_for_use {
                note(turn,K::Setback,"Unverified use",format!("I can identify the {}, but I have no way to verify that operation or its effect here.",tool.name),source);
                return true;
            }
        }
        return false;
    };
    if any(&input, "never")
        || contains(&input, "i will not")
        || contains(&input, "i won t")
        || contains(&input, "i do not")
    {
        return false;
    }
    if choices.is_empty() {
        return false;
    }
    if !planning && !line.starts_with("i ") && !line.starts_with("please ") {
        return false;
    }
    if choices.len() != 1 {
        note(
            turn,
            K::Setback,
            "Choose a tool",
            "These tools would act on the piece differently. Which one should we use?".into(),
            source,
        );
        return true;
    }
    let tool = choices.remove(0);
    if !tool.operations.contains(&method) {
        let reply = if guarded
            && method == Method::Inspect
            && tool.operations.is_empty()
            && tool.limit.is_some()
        {
            format!("The {} gives readings. It doesn't give us a view of the target. We could compare its readings or use a visual instrument for the outline.",tool.name)
        } else {
            format!("I can't verify that the {} can do that to the target. Choose a tool suited to the job.",tool.name)
        };
        note(turn, K::Setback, "Tool limit", reply, source);
        return true;
    }
    if method == Method::Position {
        return motion::propose(
            state, origin, n, &sources, tool, &input, at, planning, source, turn,
        );
    }
    let after = &input[at + 1..];
    let cut = after
        .iter()
        .position(|w| matches!(w.as_str(), "into" | "onto" | "to"))
        .unwrap_or(after.len());
    let Some(subject) = object_name(&after[..cut], &sources, n.recipe) else {
        note(
            turn,
            K::Setback,
            "Target unavailable",
            format!(
                "I can place the {}, but not that target here. Which visible piece do you mean?",
                tool.name
            ),
            source,
        );
        return true;
    };
    let dest = if method == Method::Fasten {
        let Some(second) = after
            .get(cut + 1..)
            .and_then(|w| object_name(w, &sources, n.recipe))
        else {
            note(
                turn,
                K::Setback,
                "Attachment point needed",
                format!(
                    "I can identify the {}. What present object should it be attached to?",
                    subject
                ),
                source,
            );
            return true;
        };
        Some(second)
    } else {
        None
    };
    let keeper = tool
        .keeper
        .and_then(|role| origin.accepted.characters.get(role.index()))
        .map(|c| c.name.as_str());
    let held = state
        .custody
        .iter()
        .find(|c| c.display_name.eq_ignore_ascii_case(&tool.name) && c.quantity > 0);
    if let Some(owner) = keeper.filter(|keeper| {
        !keeper.eq_ignore_ascii_case(n.speaker_name) && held.is_none_or(|c| c.holder_id != n.player)
    }) {
        note(turn,K::Setback,"Keeper's decision",format!("Ask {owner} about using the {} for this job. I can't give it to you on their behalf.",tool.name),source);
        return true;
    }
    if let Some(held) = held.filter(|c| c.holder_id != n.player && c.holder_id != n.listener) {
        note(
            turn,
            K::Setback,
            "Tool in other hands",
            format!("{} has the {}.", held.holder, tool.name),
            source,
        );
        return true;
    }
    let mut plan = Plan {
        tool: tool.name.clone(),
        subject,
        destination: dest,
        method,
        location: n.location.into(),
        operator: n.listener.into(),
        audience: n.social.audience.clone(),
        approved: keeper.is_none() || planning || held.is_some_and(|c| c.holder_id == n.player),
        revised: false,
        source,
        partner: None,
        support: None,
        comparison: None,
        observer: None,
        declared: None,
    };
    plan.revised = revision(&plan, &input, &sources);
    if !planning && plan.approved && plan.revised {
        finish(state, n, &sources, tool, plan, source, turn);
        return true;
    }
    let limits = limitation(&plan, tool, &sources);
    let what = match method {
        Method::Position | Method::Illuminate | Method::Declared => {
            unreachable!("the material proposal has its own grounded roles")
        }
        Method::Inspect => format!(
            "We can follow the outline of the {} with the {}.",
            plan.subject, tool.name
        ),
        Method::Fasten => format!(
            "I'll allow the {} for joining the {} to the {} if we protect the material.",
            tool.name,
            plan.subject,
            plan.destination.as_deref().unwrap()
        ),
        Method::Crease => format!("We can crease the {} with the {}.", plan.subject, tool.name),
        Method::Flatten => format!(
            "We can flatten the {} with the {}.",
            plan.subject, tool.name
        ),
        Method::Mark => format!("We can mark the {} using the {}.", plan.subject, tool.name),
    };
    state.practical.pending = Some(plan);
    note(
        turn,
        K::Proposed,
        "Practical method proposed",
        format!("{what} {limits}"),
        source,
    );
    true
}
fn p_is_known(plan: &Plan, n: &Participants<'_>) -> bool {
    plan.location == n.location
        && plan.operator == n.listener
        && n.social.audience.is_subset(&plan.audience)
}

/// A description for presentation only. Unlike PracticalUse, this also
/// represents plans that have not been run and is never written to history.
pub(crate) struct TrialSetup<'a> {
    pub tool: &'a str,
    pub operation: Option<&'a str>,
    pub site: Option<&'a str>,
    pub observer: Option<&'a str>,
    pub performed: bool,
    pub listening: bool,
    pub unavailable: Option<&'a str>,
}

impl CreatorState {
    pub(crate) fn trial_setup(
        &self,
        effect: &CreatorGameplayEffect,
        location: &str,
        speaker: &str,
        player: &str,
        audience: &BTreeSet<String>,
    ) -> Option<TrialSetup<'_>> {
        use CreatorGameplayKind as K;
        let performed = effect.kind == K::Performed || effect.title == "Observer recalls position";
        let plan = match (effect.kind, effect.title.as_str()) {
            (K::Lead, "Observer recalls position") => {
                let basis = effect.conduct.as_ref()?.basis;
                &self
                    .practical
                    .finished
                    .iter()
                    .find(|w| w.source == basis)?
                    .plan
            }
            (K::Performed, _) if effect.practical.is_some() => {
                let work = self.practical.finished.last()?;
                if work.source != effect.source {
                    return None;
                }
                &work.plan
            }
            // A revision retains the original proposal's source. The current
            // witnessed effect establishes that it was amended on THIS turn.
            (
                K::Agreed,
                "Trial agreed"
                | "Observers agree on positions"
                | "Observers agree on a method"
                | "Observer changes position",
            )
            | (K::Proposed, "Supervised trial offered" | "Contact alternative")
            | (
                K::Lead,
                "Awaiting the cue"
                | "Observer ready"
                | "Trial held"
                | "Choose what to observe"
                | "Contact alternative declined"
                | "Listening check pending",
            ) => self.practical.pending.as_ref()?,
            _ => return None,
        };
        if plan.method != Method::Declared
            || !plan.approved
            || plan.operator != speaker
            || plan.location != location
            || !audience.is_subset(&plan.audience)
            || plan.comparison.is_some()
            || plan.observer.as_ref().is_some_and(|v| v.actor != player)
        {
            return None;
        }
        let offer = self.practical.offer.as_ref().filter(|o| {
            matches!(
                effect.title.as_str(),
                "Contact alternative" | "Listening check pending" | "Trial held"
            ) && o.source == plan.source
        });
        Some(TrialSetup {
            tool: &plan.tool,
            unavailable: offer
                .filter(|_| effect.title == "Contact alternative")
                .map(|o| o.missing.as_str()),
            operation: offer
                .map(|o| o.motion.as_str())
                .or(plan.declared.as_deref()),
            site: offer
                .map(|o| o.site.as_str())
                .or(plan.revised.then_some(&plan.subject)),
            observer: plan.observer.as_ref().map(|v| v.position.as_str()),
            performed,
            listening: plan.observer.is_some() && plan.destination.is_some(),
        })
    }

    pub(super) fn set_aside_practical_work(&mut self) {
        self.practical.pending = None;
    }

    pub(crate) fn undecided_instrument(
        &self,
        speaker: &str,
        here: &str,
        audience: &BTreeSet<String>,
    ) -> Option<&str> {
        let plan = self.practical.pending.as_ref()?;
        (self
            .practical
            .offer
            .as_ref()
            .is_none_or(|o| o.source != plan.source)
            && plan.operator == speaker
            && plan.location == here
            && plan.approved
            && plan.observer.is_some()
            && plan.declared.is_none()
            && audience.is_subset(&plan.audience))
        .then_some(plan.tool.as_str())
    }

    pub(crate) fn pending_trial_origin(&self) -> Option<(u64, &str)> {
        self.practical
            .pending
            .as_ref()
            .map(|plan| (plan.source, plan.operator.as_str()))
    }

    pub(crate) fn trial_handoff_sources(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.practical.finished.iter().flat_map(|work| {
            work.handoff_sources
                .iter()
                .copied()
                .chain(work.signed)
                .map(move |source| (source, work.source))
        })
    }
}

impl Notebook {
    pub(in super::super) fn has_signed_report(&self) -> bool {
        self.finished.iter().any(|past| past.signed.is_some())
    }

    pub(super) fn signed_report(
        &self,
        supplier: &str,
        work: Option<u64>,
    ) -> Option<(u64, u64, &str)> {
        self.finished.iter().rev().find_map(|past| {
            if past.plan.operator != supplier || work.is_some_and(|s| s != past.source) {
                return None;
            }
            Some((past.source, past.signed?, past.result.as_str()))
        })
    }
}
