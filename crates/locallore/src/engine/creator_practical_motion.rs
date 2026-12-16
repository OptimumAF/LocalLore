use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Partner {
    pub(super) id: String,
    name: String,
    agreement_heard_by: BTreeSet<String>,
}

pub(super) fn movement_verb(word: &str) -> bool {
    matches!(
        word,
        "lift"
            | "raise"
            | "lower"
            | "lever"
            | "pry"
            | "move"
            | "slide"
            | "ease"
            | "settle"
            | "shift"
            | "transfer"
            | "push"
            | "roll"
            | "guide"
            | "hoist"
            | "swing"
            | "tilt"
            | "heave"
            | "carry"
            | "walk"
            | "wheel"
            | "haul"
            | "bring"
            | "place"
    )
}

// Only a local, named piece may become a physical target. A fact about another
// room can inform a conversation but cannot supply an object for this attempt.
fn named_piece(input: &[String], scene: &[&str]) -> Option<String> {
    let input: Vec<_> = input
        .iter()
        .skip_while(|s| {
            matches!(
                s.as_str(),
                "a" | "an" | "the" | "this" | "that" | "one" | "end" | "edge" | "of" | "our"
            )
        })
        .take_while(|s| {
            !matches!(
                s.as_str(),
                "with"
                    | "using"
                    | "without"
                    | "before"
                    | "while"
                    | "until"
                    | "so"
                    | "and"
                    | "by"
                    | "from"
                    | "over"
            )
        })
        .take(9)
        .cloned()
        .collect();
    // Leave the player's nouns intact. Do not salvage a remotely similar noun
    // from a description when the actual proposed object is unknown.
    let name = input.join(" ");
    (!name.is_empty() && name.len() <= 70 && mentioned(scene, &name)).then_some(name)
}

fn support(input: &[String], scene: &[&str]) -> Option<String> {
    if !any(
        input,
        "on around under underneath against across using use as with beneath wedge pivot roll",
    ) {
        return None;
    }
    [
        "fulcrum", "roller", "rollers", "jack", "wedge", "cribbing", "block",
    ]
    .into_iter()
    .find(|item| contains(input, item) && mentioned(scene, item))
    .map(str::to_owned)
}

pub(super) fn limitation(plan: &Plan) -> String {
    format!(
        "If one end of the {} rises first, the far end can slip. I need someone on that end, or a support we can actually put underneath it. How do you want to get it onto the {}?",
        plan.subject,
        plan.destination.as_deref().unwrap_or("support")
    )
}

pub(super) fn barrier(state: &CreatorState, n: &Participants<'_>, plan: &Plan) -> Option<String> {
    if let Some(helper) = &plan.partner {
        if !n.social.audience.contains(&helper.id) {
            let reply = if n.social.audience.is_subset(&helper.agreement_heard_by) {
                format!(
                    "{} agreed to steady the far end. Bring them into the lift so they can take their part.",
                    helper.name
                )
            } else {
                format!(
                    "Who's taking the far end of the {}? Bring them into the lift so we can work together.",
                    plan.subject
                )
            };
            return Some(reply);
        }
    }
    if let Some(held) = state.custody.iter().find(|c| {
        c.quantity > 0
            && c.display_name.eq_ignore_ascii_case(&plan.subject)
            && c.holder_id != n.player
    }) {
        return Some(format!(
            "{} still holds the {}. Settle its custody with them before moving it.",
            held.holder, plan.subject
        ));
    }
    let mut same_resting_place = false;
    let mut saw_latest_move = false;
    for old in state
        .practical
        .finished
        .iter()
        .rev()
        .filter(|w| w.plan.location == plan.location && w.plan.subject == plan.subject)
    {
        if old.plan.method == Method::Fasten {
            return Some(format!(
                "The {} is still fastened to the {}. It can't move separately while the fastening holds.",
                plan.subject,
                old.plan.destination.as_deref().unwrap_or("mount")
            ));
        }
        if old.plan.method == Method::Position && !saw_latest_move {
            saw_latest_move = true;
            same_resting_place = old.plan.destination == plan.destination;
        }
    }
    if same_resting_place {
        return Some(format!(
            "The {} is already resting on the {}.",
            plan.subject,
            plan.destination.as_deref().unwrap_or("support")
        ));
    }
    None
}

pub(super) fn finding(plan: &Plan) -> String {
    let dest = plan
        .destination
        .as_deref()
        .expect("a positioning plan has a grounded destination");
    let contact = if let Some(helper) = &plan.partner {
        format!(
            "{} takes the far end. On your count the two ends rise together.",
            helper.name
        )
    } else if let Some(foot) = &plan.support {
        format!("The {foot} bears the far end as you shift the weight.")
    } else {
        format!("The {} takes the weight.", plan.tool)
    };
    format!(
        "{contact} The {} settles onto the {dest}. You ease the {} free. The {} stays on the {dest}.",
        plan.subject, plan.tool, plan.subject
    )
}

pub(super) fn present_cue(input: &[String]) -> bool {
    contains(input, "we ll")
        && any(input, "now three count")
        && !any(
            input,
            "if unless would could should might maybe intend later tomorrow someday",
        )
}

fn request_partner(input: &[String], question: bool) -> bool {
    let asks = [
        "can you",
        "could you",
        "would you",
        "will you",
        "are you willing",
        "would anyone",
        "can anyone",
        "could we",
        "how about you",
    ]
    .iter()
    .any(|p| contains(input, p))
        || input.first().is_some_and(|s| s == "please")
        || question && contains(input, "give me a hand");
    let job = any(
        input,
        "steady stabilize catch brace balance support hold spot lift help take mind handle share",
    ) && any(
        input,
        "end side weight load edge other together this it me lift piece part",
    );
    asks && job
        && !states_intention(input)
        && !any(input, "pretend imagine rehearse refuse decline never not t")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn follow_up(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    sources: &[&str],
    available: &[Tool],
    text: &str,
    input: &[String],
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    use CreatorGameplayKind as K;
    let ask = text.trim_end().ends_with('?');
    // People can see where a piece now rests without knowing who moved it.
    if ask
        && (contains(input, "where is")
            || contains(input, "where does")
            || contains(input, "where did"))
    {
        if let Some(old) = state.practical.finished.iter().rev().find(|w| {
            w.plan.location == n.location
                && w.plan.method == Method::Position
                && contains(input, &w.plan.subject)
        }) {
            let knows = old.plan.audience.contains(n.listener)
                && n.social.audience.is_subset(&old.plan.audience);
            let answer = if knows {
                old.result.clone()
            } else if old.plan.audience.contains(n.listener) {
                format!(
                    "You can see the {} resting on the {}.",
                    old.plan.subject,
                    old.plan.destination.as_deref().unwrap_or("support")
                )
            } else {
                format!(
                    "I can see the {} resting on the {}. I didn't see how it got there.",
                    old.plan.subject,
                    old.plan.destination.as_deref().unwrap_or("support")
                )
            };
            note(turn, K::Lead, "Resting place", answer, source);
            return true;
        }
    }
    let Some(mut plan) = state
        .practical
        .pending
        .clone()
        .filter(|p| p.method == Method::Position && p.location == n.location)
    else {
        return false;
    };
    let known = plan.audience.contains(n.listener) && n.social.audience.is_subset(&plan.audience);
    let names_subject = contains(input, &plan.subject);
    let withdraw = !ask
        && [
            "i changed my mind",
            "let s leave it",
            "call it off",
            "i call it off",
            "leave it where it is",
            "i d rather leave",
            "forget the lift",
            "cancel the lift",
        ]
        .iter()
        .any(|p| contains(input, p));
    if known && withdraw {
        state.practical.pending = None;
        note(
            turn,
            K::Lead,
            "Lift called off",
            format!(
                "We'll leave the {} where it is. The {} is free for another plan.",
                plan.subject, plan.tool
            ),
            source,
        );
        return true;
    }
    let question = request_partner(input, ask);
    if question && (known || names_subject) {
        if !plan.approved {
            note(
                turn,
                K::Setback,
                "Permission needed",
                "The keeper needs to clear the tool before we can take our positions.".into(),
                source,
            );
            return true;
        }
        plan.partner = Some(Partner {
            id: n.listener.into(),
            name: n.speaker_name.into(),
            agreement_heard_by: n.social.audience.clone(),
        });
        plan.audience.extend(n.social.audience.iter().cloned());
        plan.revised = true;
        let answer = format!(
            "I'll take the far end of the {} and keep it level. Give me the count when you're ready to lift together.",
            plan.subject
        );
        state.practical.pending = Some(plan);
        note(turn, K::Agreed, "Partner takes a position", answer, source);
        return true;
    }
    if n.listener != plan.operator {
        return false;
    }
    let local = scene(origin, n.location)
        .map(|s| s.description.as_str())
        .into_iter()
        .collect::<Vec<_>>();
    if let Some(foot) = support(input, &local) {
        if known
            && !states_intention(input)
            && !ask
            && !super::super::future_or_conditional(input)
            && !any(input, "not t never forget practice pretend imagine")
        {
            plan.support = Some(foot.clone());
            plan.partner = None;
            plan.revised = true;
            let answer = format!(
                "With the {foot} bearing the far end, you can shift the {} a little at a time. Tell me when you're ready.",
                plan.subject
            );
            state.practical.pending = Some(plan);
            note(turn, K::Agreed, "Support in position", answer, source);
            return true;
        }
    }
    let joint = input
        .first()
        .is_some_and(|s| s == "we" || s == "i" || s == "together" || s == "on" || s == "let")
        && any(
            input,
            "lift raise carry move shift settle lower slide ease count signal",
        );
    let perform = joint && (names_subject || any(input, "together count now three ends it"))
        || [
            "i do it",
            "i proceed",
            "i go ahead",
            "i try it",
            "i carry out the revised method",
        ]
        .iter()
        .any(|s| input.iter().map(String::as_str).eq(s.split_whitespace()));
    // "We'll go on three" can give a present crew its cue; a future
    // promise, conditional, or suggestion never carries the load.
    if perform
        && !states_intention(input)
        && !ask
        && (!super::super::future_or_conditional(input) || present_cue(input))
        && !any(input, "promise pretend rehearse imagine not t never")
    {
        if let Some(tool) = available.iter().find(|t| t.name == plan.tool) {
            finish(state, n, sources, tool, plan, source, turn);
        } else {
            note(
                turn,
                K::Setback,
                "Tool unavailable",
                "The original tool isn't here for this attempt.".into(),
                source,
            );
        }
        return true;
    }
    false
}

fn proposed_partner<'a>(n: &'a Participants<'_>, input: &[String]) -> Option<&'a str> {
    let mut names = n
        .social
        .engine
        .state()
        .actors
        .iter()
        .filter(|(id, actor)| {
            id.as_str() != n.listener && id.as_str() != n.player && actor.location == n.location
        })
        .filter_map(|(_, actor)| {
            let first = actor.name.split_whitespace().next()?;
            let name = if contains(input, &actor.name) {
                actor.name.as_str()
            } else {
                first
            };
            // Read the role in its clause. Naming a person in a different part of
            // the proposal does not recruit them or expose their personal history.
            let who = tokens(name);
            let at = input.windows(who.len()).position(|p| p == who.as_slice())?;
            let after = &input[at + who.len()..];
            let says_what = after.iter().take(5).any(|t| {
                matches!(
                    t.as_str(),
                    "take"
                        | "taking"
                        | "hold"
                        | "holding"
                        | "steady"
                        | "steadying"
                        | "brace"
                        | "bracing"
                        | "help"
                        | "helping"
                        | "catch"
                        | "catching"
                )
            });
            says_what.then_some(name)
        });
    let first = names.next()?;
    names.next().is_none().then_some(first)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn propose(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    sources: &[&str],
    tool: &Tool,
    input: &[String],
    verb_at: usize,
    planning: bool,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    use CreatorGameplayKind as K;
    let here = scene(origin, n.location).map(|s| s.description.as_str());
    let mut scene: Vec<&str> = here.into_iter().collect();
    scene.extend(
        state
            .custody
            .iter()
            .filter(|c| c.quantity > 0 && (c.holder_id == n.listener || c.holder_id == n.player))
            .map(|c| c.display_name.as_str()),
    );
    let after: Vec<_> = input[verb_at + 1..]
        .iter()
        .take_while(|s| s.as_str() != "with" && s.as_str() != "using")
        .cloned()
        .collect();
    let mut pieces = None;
    for (i, w) in after.iter().enumerate().rev() {
        if !matches!(
            w.as_str(),
            "to" | "onto" | "into" | "on" | "against" | "over"
        ) {
            continue;
        }
        if let Some((from, to)) =
            named_piece(&after[..i], &scene).zip(named_piece(&after[i + 1..], &scene))
        {
            pieces = Some((from, to));
            break;
        }
    }
    let Some((target, destination)) = pieces.filter(|(a, b)| a != b) else {
        note(
            turn,
            K::Setback,
            "Locate the load and support",
            format!(
                "I can see the {}. Which piece are you moving, and where should its weight come to rest?",
                tool.name
            ),
            source,
        );
        return true;
    };
    if origin.accepted.characters.iter().any(|person| {
        person.name.eq_ignore_ascii_case(&target) || person.name.eq_ignore_ascii_case(&destination)
    }) {
        note(
            turn,
            K::Setback,
            "A person decides",
            "We need to talk to them about where they want to go.".into(),
            source,
        );
        return true;
    }
    let held = state.custody.iter().any(|c| {
        c.quantity > 0 && c.display_name.eq_ignore_ascii_case(&tool.name) && c.holder_id == n.player
    });
    if let Some(keeper) = tool
        .keeper
        .and_then(|role| origin.accepted.characters.get(role.index()))
        .filter(|c| !held && !c.name.eq_ignore_ascii_case(n.speaker_name))
    {
        note(
            turn,
            K::Setback,
            "Keeper's decision",
            format!(
                "{} controls the {}. Ask them before we put a load on it.",
                keeper.name, tool.name
            ),
            source,
        );
        return true;
    }
    let awkward = sources.iter().flat_map(|s|s.split(['.','!','?',';'])).any(|s| {
        let t = tokens(s);
        contains(&t, &target)
            && any(&t, "heavy long awkward uneven unstable fragile tilted tilt tilts tipping tips slipping slippery unbalanced wet delicate loaded")
    });
    let plan = Plan {
        tool: tool.name.clone(),
        subject: target,
        destination: Some(destination),
        method: Method::Position,
        location: n.location.into(),
        operator: n.listener.into(),
        audience: n.social.audience.clone(),
        approved: true,
        revised: !awkward,
        source,
        partner: None,
        support: None,
        comparison: None,
        observer: None,
        declared: None,
    };
    let limited = barrier(state, n, &plan);
    if let Some(reason) = limited {
        note(turn, K::Setback, "Load still in place", reason, source);
        return true;
    }
    // The keeper can grant a conditional use here. A first attempt never doubles as a loan.
    if !planning && !awkward && (held || tool.keeper.is_none()) {
        finish(state, n, sources, tool, plan, source, turn);
        return true;
    }
    let reply = if let Some(partner) = proposed_partner(n, input).filter(|_| awkward) {
        format!(
            "We can use the {}. If one end of the {} rises first, the far end can slip. Ask {partner} whether they'll steady that end while you guide it onto the {}. A support under the far end could also carry the weight.",
            tool.name,
            plan.subject,
            plan.destination.as_deref().unwrap()
        )
    } else if awkward {
        format!("We can use the {}. {}", tool.name, limitation(&plan))
    } else {
        format!(
            "The {} is here, and you can use the {} to put it on the {}. I'll watch the landing.",
            plan.subject,
            tool.name,
            plan.destination.as_deref().unwrap()
        )
    };
    state.practical.pending = Some(plan);
    note(
        turn,
        K::Proposed,
        "Practical method proposed",
        reply,
        source,
    );
    true
}
