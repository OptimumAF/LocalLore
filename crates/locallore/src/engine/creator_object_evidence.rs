//! A performed role and a transfer have different authorities. Inspect the
//! accepted gameplay event, never a claim, model response or current inventory.
//! In particular, a later private handback cannot revise an earlier witness.
use super::*;

const PLAYER: &str = "you";

fn item(label: &str) -> Option<String> {
    let label = label.trim().to_lowercase();
    let parts = label.split_whitespace().collect::<Vec<_>>();
    if !(1..=4).contains(&parts.len())
        || parts.iter().any(|part| {
            !part.chars().all(|c| c.is_alphanumeric() || c == '-')
                || matches!(
                    *part,
                    "and"
                        | "or"
                        | "to"
                        | "if"
                        | "then"
                        | "it"
                        | "them"
                        | "not"
                        | "with"
                        | "before"
                        | "after"
                        | "without"
                        | "unless"
                )
        })
    {
        return None;
    }
    Some(parts.join(" "))
}

fn action(verb: &str, actor: &str, object: &str) -> Option<(String, ObjectFact)> {
    let verb = match verb {
        "turn" | "rotate" => "turned",
        "inspect" | "examine" => "inspected",
        "repair" => "repaired",
        "move" => "moved",
        "open" => "opened",
        "close" => "closed",
        "lift" => "lifted",
        "hide" => "hid",
        "fold" => "folded",
        "drop" => "dropped",
        _ => return None,
    };
    Some((
        item(object)?,
        ObjectFact::Action {
            actor: actor.into(),
            verb: verb.into(),
        },
    ))
}

fn performed(task: &str, helper: &str) -> Option<(String, ObjectFact)> {
    if let Some(turn) = account_language::performance(task, helper) {
        return action("turn", helper, &turn.object);
    }
    let task = task.trim().trim_end_matches(['.', '!']).to_lowercase();
    let (verb, object) = task.split_once(' ')?;
    let object = object
        .strip_prefix("the ")
        .or_else(|| object.strip_prefix("a "))
        .or_else(|| object.strip_prefix("an "))
        .unwrap_or(object);
    action(verb, helper, object)
}

// These are the fixed record formats emitted by creator_gameplay::perform,
// returned and creator_cooperation. The kind alone also includes permission
// to relay a report, reserved shares and joint work with no change of hands.
fn recorded(
    kind: CreatorGameplayKind,
    title: &str,
    detail: &str,
    respondent: &str,
) -> Option<(String, ObjectFact)> {
    use CreatorGameplayKind as K;
    let transfer = |label: &str, from: &str, to: &str| {
        Some((
            item(label)?,
            ObjectFact::Transfer {
                from: from.into(),
                to: to.into(),
            },
        ))
    };
    match (kind, title) {
        (K::Entrusted, "Custody entrusted") => {
            let label = detail
                .strip_prefix(respondent)?
                .strip_prefix(" took custody of the ")?
                .strip_suffix('.')?;
            transfer(label, PLAYER, respondent)
        }
        (K::Returned, "Custody returned") => {
            let label = detail
                .strip_prefix(respondent)?
                .strip_prefix(" returned the reserved ")?
                .strip_suffix('.')?;
            transfer(label, respondent, PLAYER)
        }
        (K::Entrusted, "Support lent") => {
            let (_, rest) = detail
                .strip_prefix("You repaired the ")?
                .split_once(" while I was here. Take the ")?;
            let (label, _) = rest
                .strip_suffix(". Bring it back if you don't use it.")?
                .split_once(" for the ")?;
            transfer(label, respondent, PLAYER)
        }
        (K::Returned, "Loan repaid") => {
            let label = detail
                .strip_prefix("Thanks for bringing back the ")?
                .strip_suffix(". That settles the loan.")?;
            transfer(label, PLAYER, respondent)
        }
        (K::Performed, "Action witnessed") => {
            let (verb, object) = detail
                .strip_prefix(respondent)?
                .strip_prefix(" witnessed you ")?
                .strip_suffix('.')?
                .split_once(" the ")?;
            if verb == "pick up" {
                Some((item(object)?, ObjectFact::Holder(PLAYER.into())))
            } else {
                action(verb, PLAYER, object)
            }
        }
        _ => None,
    }
}

pub(super) fn witnessed(
    engine: &Engine,
    turn: &Receipt,
    speaker: &str,
    audience: &BTreeSet<String>,
) -> Vec<(u64, ObjectClaim)> {
    let mut out = Vec::new();
    let [first, middle, last] = turn.events() else {
        return out;
    };
    if !audience.contains(speaker)
        || !turn.events().iter().all(|e| {
            e.witnesses().contains(&engine.seed.player) && audience.is_subset(e.witnesses())
        })
    {
        return out;
    }
    let (Effect::Said(ask), Effect::CreatorDialogue(change), Effect::Said(reply)) =
        (first.outcome(), middle.outcome(), last.outcome())
    else {
        return out;
    };
    let source = middle.sequence();
    if ask.speaker != engine.seed.player
        || !audience.is_subset(&ask.audience)
        || !ask.audience.contains(&reply.speaker)
        || change.source != source
    {
        return out;
    }
    let name = |id: &str| {
        let who = &engine.state.actors.get(id)?.name;
        (!who.eq_ignore_ascii_case(PLAYER)
            && engine
                .state
                .actors
                .values()
                .filter(|a| a.name.eq_ignore_ascii_case(who))
                .count()
                == 1)
            .then_some(who)
    };
    let (Some(teller), Some(respondent)) = (name(speaker), name(&reply.speaker)) else {
        return out;
    };
    for step in change.gameplay.iter().filter(|g| g.source == source) {
        let result = if let Some(role) = &step.division {
            if step.kind != CreatorGameplayKind::Fulfilled
                || step.title != "Role carried out"
                || role.step != "perform"
                || role.speaker != role.helper
                || &role.helper != respondent
                || role.source != source
                || role.answer.is_empty()
            {
                continue;
            }
            performed(
                Engine::work_action_for_helper(&role.helper_task, respondent),
                respondent,
            )
        } else {
            recorded(step.kind, &step.title, &step.detail, respondent)
        };
        let Some((object, fact)) = result else {
            continue;
        };
        if let ObjectFact::Transfer { to, .. } = &fact {
            out.push((
                source,
                ObjectClaim {
                    teller: teller.clone(),
                    object: object.clone(),
                    fact: ObjectFact::Holder(to.clone()),
                },
            ));
        }
        out.push((
            source,
            ObjectClaim {
                teller: teller.clone(),
                object,
                fact,
            },
        ));
    }
    out
}

#[cfg(test)]
mod object_evidence_tests {
    use super::*;
    use CreatorGameplayKind as K;

    #[test]
    fn only_a_physical_handoff_establishes_a_recipient() {
        let detail = "Kai Reed took custody of the brass key.";
        let transfer = |from: &str, to: &str| {
            Some((
                "brass key".into(),
                ObjectFact::Transfer {
                    from: from.into(),
                    to: to.into(),
                },
            ))
        };
        assert_eq!(
            recorded(K::Entrusted, "Custody entrusted", detail, "Kai Reed"),
            transfer("you", "Kai Reed")
        );
        assert_eq!(
            recorded(
                K::Returned,
                "Custody returned",
                "Kai Reed returned the reserved brass key.",
                "Kai Reed"
            ),
            transfer("Kai Reed", "you")
        );
        for (kind, title) in [
            (K::Lead, "Custody entrusted"),
            (K::Entrusted, "Permission to report"),
            (K::Entrusted, "Instrument assigned"),
            (K::Entrusted, "Reserve entrusted"),
            (K::Returned, "Loan honored"),
        ] {
            assert!(recorded(kind, title, detail, "Kai Reed").is_none());
        }
        assert!(recorded(K::Entrusted, "Custody entrusted", detail, "Kai").is_none());
        assert!(recorded(
            K::Entrusted,
            "Custody entrusted",
            "Kai Reed took custody of the key. Jo took it.",
            "Kai Reed"
        )
        .is_none());
    }

    #[test]
    fn the_loan_and_its_return_run_in_opposite_directions() {
        let loan=recorded(K::Entrusted,"Support lent","You repaired the roof while I was here. Take the pole for the bridge. Bring it back if you don't use it.","Kai").unwrap();
        let returned = recorded(
            K::Returned,
            "Loan repaid",
            "Thanks for bringing back the pole. That settles the loan.",
            "Kai",
        )
        .unwrap();
        assert_eq!(
            loan,
            (
                "pole".into(),
                ObjectFact::Transfer {
                    from: "Kai".into(),
                    to: "you".into()
                }
            )
        );
        assert_eq!(
            returned,
            (
                "pole".into(),
                ObjectFact::Transfer {
                    from: "you".into(),
                    to: "Kai".into()
                }
            )
        );
    }

    #[test]
    fn inspecting_and_turning_never_establish_possession() {
        assert_eq!(
            recorded(
                K::Performed,
                "Action witnessed",
                "Kai witnessed you inspect the drawing.",
                "Kai"
            ),
            Some((
                "drawing".into(),
                ObjectFact::Action {
                    actor: "you".into(),
                    verb: "inspected".into()
                }
            ))
        );
        assert_eq!(
            performed("rotate the drawing left", "Mira"),
            Some((
                "drawing".into(),
                ObjectFact::Action {
                    actor: "Mira".into(),
                    verb: "turned".into()
                }
            ))
        );
        assert!(performed("give the drawing to Mira", "Kai").is_none());
        assert!(performed("fold the drawing and hide it", "Kai").is_none());
    }
    #[cfg(feature = "host")]
    #[test]
    fn witnessed_handoff_and_private_return_are_distinct_events() {
        use crate::contracts::{Intent, Request, Scope};
        use crate::story_authoring::{materialize, CreatorKindV1, InitialWorldOriginV1};
        use serde_json::{from_value, json};

        let input = from_value(json!({
            "version":1,"profile":"narrative_v1","premise":"A keeper shows you a glass garden.",
            "player_name":"You","player_description":"",
            "presentation":{"version":1,"tone":"plain","excluded_phrases":[]},
            "cast":[{"name":"Rhea","description":"A patient keeper of the garden."},
                    {"name":"Kai","description":"A visitor."}]
        }))
        .unwrap();
        let world=from_value(json!({
            "version":1,"player_location":0,"routes":[],"beliefs":[],
            "possessions":[{"name":"Key","description":"A brass key.","owner":0,"return_to":null}],
            "locations":[{"name":"Glass garden","description":"Come in before the glass doors close."}],
            "characters":[
                {"name":"Rhea","description":"A patient keeper of the garden.","location":0,"known_by":[0,1]},
                {"name":"Kai","description":"A visitor.","location":0,"known_by":[0,1,2]}
            ],
            "facts":[{"text":"The glass garden opens after dusk.","known_by":[0,1,2],"discoverable_at":null}]
        })).unwrap();
        let rules = from_value(json!({"keyword_book":[],"stats":[],"endings":[]})).unwrap();
        let origin = InitialWorldOriginV1::manual(
            &input,
            &world,
            "Dusk in the garden",
            Some(CreatorKindV1::Story),
            Some(rules),
        )
        .unwrap();
        let scope = Scope {
            story: "original-test".into(),
            branch: "main".into(),
        };
        let seed = materialize(&origin, scope.clone()).unwrap();
        let id = |name: &str| {
            seed.actors
                .iter()
                .find(|(_, a)| a.name == name)
                .unwrap()
                .0
                .clone()
        };
        let rhea = id("Rhea");
        let kai = id("Kai");
        let mut engine = Engine::new(seed).unwrap();
        let group = BTreeSet::from([rhea.clone(), kai.clone()]);
        let private = BTreeSet::from([rhea.clone()]);
        let mut speak = |intent| {
            let request = Request {
                version: 1,
                scope: scope.clone(),
                turn: format!("exchange-{}", engine.revision()),
                expected_revision: engine.revision(),
                intent,
            };
            let proposal = Engine::proposal(&request).unwrap();
            let preview = engine.preview(&request, &proposal).unwrap();
            engine
                .commit(&request, &proposal, preview.narration())
                .unwrap()
        };
        let sent = speak(Intent::GroupDialogue {
            text: "I entrust the key to you.".into(),
            speaker: rhea.clone(),
            audience: group.clone(),
            interpretation: None,
        });
        let back = speak(Intent::Dialogue {
            text: "Return the key.".into(),
            audience: private.clone(),
            interpretation: None,
        });
        // The private return changes actual custody but cannot change Kai's
        // earlier observation or grant him a view of the return.
        let seen = witnessed(&engine, &sent, &kai, &group);
        assert_eq!(seen.len(), 2);
        assert!(seen
            .iter()
            .all(|(id, c)| *id == 2 && c.teller == "Kai" && c.object == "key"));
        assert!(seen.iter().any(|(_, c)| c.fact
            == ObjectFact::Transfer {
                from: "you".into(),
                to: "Rhea".into()
            }));
        assert!(seen
            .iter()
            .any(|(_, c)| c.fact == ObjectFact::Holder("Rhea".into())));
        assert!(witnessed(&engine, &back, &rhea, &group).is_empty());
        assert!(witnessed(&engine, &back, &kai, &BTreeSet::from([kai.clone()])).is_empty());
        assert!(witnessed(&engine, &back, &rhea, &private)
            .iter()
            .any(|(id, c)| *id == 5
                && c.fact
                    == ObjectFact::Transfer {
                        from: "Rhea".into(),
                        to: "you".into()
                    }));

        let kai_only = BTreeSet::from([kai.clone()]);
        let reply = engine
            .account_comparison(&kai, &kai_only, "Rhea says I gave the key to Kai.")
            .unwrap();
        assert_eq!(reply.title, "Accounts differ");
        assert_eq!(reply.sources, [2]);
        assert!(reply
            .lines
            .iter()
            .all(|line| line.contains("you handed the key to Rhea")
                && line.contains("Rhea said you handed the key to me")));
        let seen = engine
            .account_comparison(&kai, &kai_only, "Who has the key?")
            .unwrap();
        assert_eq!(seen.sources, [2]);
        assert!(seen
            .lines
            .iter()
            .all(|line| line.contains("saw Rhea holding")));
        let returned = engine
            .account_comparison(&rhea, &private, "Who has the key?")
            .unwrap();
        assert_eq!(returned.sources, [5]);
        assert!(returned
            .lines
            .iter()
            .all(|line| line.contains("saw you holding")));
        assert!(engine
            .account_comparison(&rhea, &private, "Who owns the key?")
            .is_none());
        assert_eq!(engine.revision(), 6);
    }
}
