//! Two physical marks preserve a reference across a change of viewpoint.
//! A visible difference does not identify an author or settle a private account.
use super::*;
use crate::story_authoring::CreatorPracticalObjectV1;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Pair {
    object: String,
    place: String,
    helper: Option<String>,
    reference: Option<String>,
    informed: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Reading {
    pair: Pair,
    witnesses: BTreeSet<String>,
    source: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Notebook {
    plan: Option<Pair>,
    readings: Vec<Reading>,
}

fn mentions(input: &[String], name: &str) -> bool {
    let name: Vec<_> = words(name).collect();
    !name.is_empty() && input.windows(name.len()).any(|w| w == name)
}

fn marks(input: &[String]) -> bool {
    any(input, "mark marks marking write writing draw drawing sketch scribble chalk label labels stamp score slash cross symbol symbols")
}

fn two_views(input: &[String]) -> bool {
    any(input, "swap swapover switching switch exchange reverse opposite apart compare comparing distinguish check match matchback")
        && any(input, "both pair two each sides ends positions places seats apart marks symbols")
}

fn acts_now(text: &str, helper: Option<&str>) -> bool {
    let words_of_turn = words(text).collect::<Vec<_>>();
    if text.ends_with('?') || future_or_conditional(&words_of_turn)
        || any(&words_of_turn, "never not plan wonder imagine propose later tomorrow pretend promise refuse joke suggest thinking remember meant rehearse rehearsal")
    {
        return false;
    }
    text.split(['.', '!', ';', '\n']).any(|clause| {
        let line = clause
            .split_once(',')
            .filter(|(prefix, _)| {
                helper.is_some_and(|name| mentions(&words(name).collect::<Vec<_>>(), prefix.trim()))
            })
            .map_or(clause, |(_, tail)| tail);
        let tokens = words(line).collect::<Vec<_>>();
        let mut it = tokens.iter().map(String::as_str).peekable();
        while it.peek().is_some_and(|w| {
            matches!(
                *w,
                "i" | "we" | "let" | "s" | "us" | "please" | "now" | "then" | "each" | "both"
            )
        }) {
            it.next();
        }
        it.next().is_some_and(|verb| {
            matches!(
                verb,
                "mark"
                    | "write"
                    | "draw"
                    | "sketch"
                    | "chalk"
                    | "label"
                    | "stamp"
                    | "score"
                    | "compare"
                    | "switch"
                    | "swap"
                    | "trade"
                    | "exchange"
                    | "change"
                    | "check"
                    | "begin"
                    | "start"
                    | "try"
                    | "proceed"
                    | "repeat"
            )
        })
    })
}

fn reference(text: &str, input: &[String]) -> Option<String> {
    let positions = any(input, "opposite separate different near far either each")
        && any(
            input,
            "ends positions sides spots seats places desks corners",
        );
    let swap = any(input, "swap switch exchange trade reverse change")
        && any(input, "places positions ends sides seats desks viewpoints");
    let two = any(input, "two different distinct separate both each")
        && any(input, "symbols shapes marks signs strokes patterns");
    (positions || swap || two).then(|| text.trim().chars().take(240).collect())
}

fn can_mark(object: &CreatorPracticalObjectV1) -> bool {
    object
        .affordances
        .iter()
        .any(|a| marks(&words(a).collect::<Vec<_>>()))
}

pub(in super::super) fn resolve(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let t = text.trim();
    let input: Vec<_> = words(t).collect();
    if t.starts_with(['"', '“', '\'', '‘', '(']) || any(&input, "or") {
        return None;
    }
    let rules = engine.seed.initial_world.as_ref()?.creator_rules.as_ref()?;
    let objects = &rules.practical_objects;
    let name = |id: &str| engine.state.actors.get(id).map(|a| a.name.as_str());
    let place = &engine.state.actors.get(speaker)?.location;
    let mut turn = GameplayTurn::dialogue(text, &input, recipe);
    use CreatorGameplayKind as K;

    let book = &state.field_comparisons.marks;
    let question = t.ends_with('?');
    let recount = question
        && any(
            &input,
            "see saw notice noticed witness witnessed observed happened remember showed proved",
        )
        && marks(&input)
        && !any(&input, "could would should might if");
    if recount && !book.readings.is_empty() {
        if let Some(r) = book
            .readings
            .iter()
            .rev()
            .find(|r| r.witnesses.contains(speaker) && audience.is_subset(&r.witnesses))
        {
            let mut account = format!("I saw the two marks on the {}. We checked the pair from the other position. I can point to the same marks again. Their shapes alone cannot tell me who made them.",r.pair.object);
            if audience.is_subset(&r.pair.informed) {
                if let Some(reference) = &r.pair.reference {
                    account.push_str(&format!(" Our reference was “{}”.", reference));
                }
            }
            say(&mut turn, K::Lead, "The two marks", &account, source);
            turn.effects.last_mut()?.conduct = Some(conduct::Conduct {
                kind: conduct::ConductKind::AccountRecalled,
                observer: speaker.into(),
                basis: r.source,
                account: None,
                goal: None,
            });
        } else {
            say(
                &mut turn,
                K::Lead,
                "Firsthand account",
                "I can't give that group a firsthand account of the marks. What did you see?",
                source,
            );
        }
        return Some(turn);
    }
    let old = book.plan.as_ref().filter(|p| {
        &p.place == place && (p.informed.contains(speaker) || p.helper.as_deref() == Some(speaker))
    });
    if old.is_some()
        && !question
        && (starts(&input, &["forget", "it"])
            || starts(&input, &["call", "it", "off"])
            || starts(&input, &["i", "changed", "my", "mind"]))
    {
        state.field_comparisons.marks.plan = None;
        say(
            &mut turn,
            K::Declined,
            "Comparison set aside",
            "We'll leave the marks for another time.",
            source,
        );
        return Some(turn);
    }
    let group_action = marks(&input) && two_views(&input);
    let mentions_work = marks(&input)
        || two_views(&input)
        || input.len() <= 6 && any(&input, "begin proceed ahead start");
    if (!group_action && !(old.is_some() && mentions_work))
        || any(
            &input,
            "refuse decline never pretend yesterday joking joke cancel promise",
        )
        || input
            .windows(2)
            .any(|p| p[1] == "t" && matches!(p[0].as_str(), "don" | "can" | "won"))
    {
        return None;
    }
    let named: Vec<_> = objects
        .iter()
        .filter(|o| can_mark(o) && mentions(&input, &o.name))
        .collect();
    let object = match named.as_slice() {
        [object] => *object,
        [] => objects
            .iter()
            .find(|o| old.is_some_and(|p| p.object == o.name) && can_mark(o))?,
        _ => return None,
    };
    let local_plan = old.filter(|p| p.object == object.name);
    let helper = engine
        .state
        .actors
        .iter()
        .filter(|(id, a)| {
            **id != engine.seed.player
                && words(&a.name)
                    .next()
                    .is_some_and(|first| has(&input, &first))
        })
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    let mut plan = if let Some(p) = local_plan {
        p.clone()
    } else {
        Pair {
            object: object.name.clone(),
            place: place.clone(),
            helper: None,
            reference: None,
            informed: audience.clone(),
        }
    };
    match helper.as_slice() {
        [id] => plan.helper = Some(id.clone()),
        [] => {}
        _ => {
            say(
                &mut turn,
                K::Lead,
                "Choose a helper",
                "Who should make the other mark while the rest of us watch?",
                source,
            );
            return Some(turn);
        }
    }
    if let Some(pair) = reference(t, &input) {
        if plan.reference.is_none() || any(&input, "instead rather revise") {
            plan.reference = Some(pair);
        }
    }
    let origin = engine.seed.initial_world.as_ref()?;
    let room = place
        .rsplit('-')
        .next()?
        .parse::<usize>()
        .ok()
        .and_then(|i| origin.accepted.locations.get(i))?;
    let held = state
        .custody
        .iter()
        .find(|c| c.display_name.eq_ignore_ascii_case(&object.name) && c.quantity > 0);
    let held_here =
        held.is_some_and(|c| c.holder_id == engine.seed.player || audience.contains(&c.holder_id));
    let available = if held.is_some() {
        held_here
    } else {
        object.place.as_deref().map_or_else(
            || {
                mentions(&words(&room.description).collect::<Vec<_>>(), &object.name)
                    || origin
                        .accepted
                        .possessions
                        .iter()
                        .enumerate()
                        .any(|(i, item)| {
                            let id =
                                format!("i-{}-{i}", engine.seed.id.trim_start_matches("world-"));
                            item.name.eq_ignore_ascii_case(&object.name)
                                && engine.state.items.get(&id).is_some_and(|held| {
                                    held.owner == engine.seed.player && held.quantity > 0
                                })
                        })
            },
            |p| room.name.eq_ignore_ascii_case(p),
        )
    };
    if !available {
        say(
            &mut turn,
            K::Setback,
            "Writing surface needed",
            "You'll need a surface here that will actually hold the marks.",
            source,
        );
        return Some(turn);
    }
    let keeper = object
        .keeper
        .and_then(|r| origin.accepted.characters.get(r.index()));
    if let Some(k) = keeper.filter(|k| {
        name(speaker) != Some(k.name.as_str())
            && !held.is_some_and(|c| c.holder_id == engine.seed.player)
    }) {
        say(
            &mut turn,
            K::Setback,
            "Keeper's decision",
            &format!(
                "Ask {} to witness the comparison and approve the use of the {}.",
                k.name, object.name
            ),
            source,
        );
        return Some(turn);
    }
    let helper_name = plan.helper.as_deref().and_then(name);
    let missing = plan.helper.as_ref().and_then(|id| {
        let a=engine.state.actors.get(id)?;
        if !a.alive || &a.location!=place { Some(format!("{} isn't here to make the second mark. Who else can do it?",a.name)) }
        else if !audience.contains(id) { Some(format!("Bring {} into the conversation. I want both people to agree which marks we're going to compare.",a.name)) }
        else { None }
    });
    let attempting = acts_now(t, helper_name);
    if let Some(reason) = missing {
        say(
            &mut turn,
            K::Lead,
            "Bring in the second observer",
            &reason,
            source,
        );
    } else if plan.reference.is_none() {
        say(
            &mut turn,
            K::Lead,
            "Choose the comparison",
            "Where will you make the two marks, and how will we check them again?",
            source,
        );
    } else if !attempting {
        say(&mut turn,K::Proposed,"Paired marks",&format!("The {} can hold the marks. A mark alone won't prove who drew it. Let's make one each, then check the pair from the other position. Tell me when to begin.",object.name),source);
    } else if !audience.is_subset(&plan.informed) && !(marks(&input) || two_views(&input)) {
        say(
            &mut turn,
            K::Lead,
            "Bring the listeners in",
            "Which marks are we asking the others to compare?",
            source,
        );
    } else {
        if object
            .cost_stat
            .as_ref()
            .is_some_and(|cost| !state.stats.iter().any(|s| s.id == *cost && s.value > s.min))
        {
            say(
                &mut turn,
                K::Setback,
                "Supply exhausted",
                &format!(
                    "We haven't enough left for another use of the {}.",
                    object.name
                ),
                source,
            );
            return Some(turn);
        }
        let action = helper_name.map_or_else(
            || "You make the two marks".to_string(),
            |n| format!("You and {n} make one mark each"),
        );
        let line=format!("{action} on the {}. From the other position the same two strokes are still visible. We can check them independently now. The marks don't tell a stranger whose hand made either one.",object.name);
        say(
            &mut turn,
            K::Performed,
            "Paired marks checked",
            &line,
            source,
        );
        turn.input_kind = CreatorInputKind::Mixed;
        turn.sample_cost = object.cost_stat.clone();
        turn.evidence_object = Some(object.name.clone());
        let book = &mut state.field_comparisons.marks;
        book.readings.push(Reading {
            pair: plan,
            witnesses: audience.clone(),
            source,
        });
        book.plan = None;
        return Some(turn);
    }
    plan.informed.extend(audience.iter().cloned());
    state.field_comparisons.marks.plan = Some(plan);
    Some(turn)
}
