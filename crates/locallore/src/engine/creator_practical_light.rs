use super::*;

// A grazing-light examination needs an inspecting light, a surface the
// participants can identify, and one independent variable between views.
fn illuminates(t: &Tool) -> bool {
    let name = tokens(&t.name);
    let emits = any(&name, "lamp lantern flashlight torch spotlight light")
        || t.declared
            .iter()
            .any(|a| any(&tokens(a), "illuminate shine light"));
    emits
        && (t.operations.contains(&Method::Inspect)
            || t.declared
                .iter()
                .any(|a| any(&tokens(a), "illuminate shine")))
}

pub(super) fn limitation(plan: &Plan) -> String {
    format!(
        "A shadow moves when the light moves. If the {} shifts as well, we can't tell a raised edge from a change of angle. What will you keep in the same view while you change the light?",
        plan.subject
    )
}

pub(super) fn revision(plan: &Plan, words: &[String]) -> bool {
    let fixed = any(
        words,
        "same fixed still steady stationary leave keep lock untouched constant",
    ) && (contains(words, &plan.subject)
        || any(
            words,
            "patch surface edge view frame spot reference place position",
        ));
    let light = (contains(words, &plan.tool) || any(words, "light beam lamp lantern angle"))
        && any(
            words,
            "sweep move change shift turn angle low graze skim only side sideways vary",
        );
    fixed && light
}

pub(super) fn finding(plan: &Plan, sources: &[&str]) -> String {
    let sentences = sources
        .iter()
        .flat_map(|s| s.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 210 && !s.ends_with('?'));
    let face = sentences
        .clone()
        .filter(|s| contains(&tokens(s), &plan.subject))
        .min_by_key(|s| s.len())
        .unwrap_or("The exposed face stays in view.");
    let limit = sentences
        .filter(|s| {
            contains(&tokens(s), &plan.tool)
                && any(
                    &tokens(s),
                    "only cannot can't beneath depth surface relief texture hidden underside",
                )
        })
        .min_by_key(|s| s.len())
        .unwrap_or("This angle reveals only the exposed surface.");
    format!(
        "The {} stays in place as the light sweeps across it. {face} {limit} We have a surface reading without touching it. The covered side remains unchecked.",
        plan.subject
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    sources: &[&str],
    available: &[Tool],
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    use CreatorGameplayKind as K;
    let input = tokens(text);
    let asks = text.trim_end().ends_with('?');
    let withheld = any(
        &input,
        "rehearse pretend imagine promise refuse decline never",
    ) || ["do not", "don t", "won t", "will not", "i didn t"]
        .iter()
        .any(|s| contains(&input, s));
    if withheld {
        return false;
    }
    let lights: Vec<_> = available
        .iter()
        .filter(|t| illuminates(t) && contains(&input, &t.name))
        .collect();
    if let Some(mut p) = state
        .practical
        .pending
        .clone()
        .filter(|p| p.method == Method::Illuminate && p_is_known(p, n))
    {
        let revised = revision(&p, &input);
        let go = !states_intention(&input)
            && input.first().is_some_and(|s| s == "i" || s == "we")
            && any(
                &input,
                "make run take sweep try perform start carry do examine",
            )
            && (any(&input, "pass now reading sweep inspection it method")
                || contains(&input, &p.subject));
        if !asks && !super::super::future_or_conditional(&input) && (revised || go) {
            if revised {
                p.revised = true;
            }
            if go {
                if let Some(t) = available.iter().find(|t| t.name == p.tool) {
                    finish(state, n, sources, t, p, source, turn);
                } else {
                    note(
                        turn,
                        K::Setback,
                        "Light unavailable",
                        "The light is no longer available here.".into(),
                        source,
                    );
                }
            } else {
                let reply = format!(
                    "Keep that patch of the {} in view. We can change the angle of the {} without touching the surface. Make the pass when you're ready.",
                    p.subject, p.tool
                );
                state.practical.pending = Some(p);
                note(turn, K::Agreed, "Revised practical method", reply, source);
            }
            return true;
        }
    }
    let [light] = lights.as_slice() else {
        return false;
    };
    let directs = any(
        &input,
        "sweep skim graze angle rake shine cast wash illuminate direct beam",
    ) && any(
        &input,
        "across along over onto on at low light side surface shadow",
    );
    if !directs {
        return false;
    }
    if !(asks
        || input
            .first()
            .is_some_and(|s| s == "i" || s == "we" || s == "let" || s == "please"))
    {
        return false;
    }
    let subject = input
        .iter()
        .enumerate()
        .filter(|(_, w)| {
            matches!(
                w.as_str(),
                "across" | "along" | "over" | "onto" | "on" | "at" | "illuminate" | "examine"
            )
        })
        .find_map(|(i, _)| {
            object_name(&input[i + 1..], sources, n.recipe)
                .filter(|name| !name.eq_ignore_ascii_case(&light.name))
        });
    let Some(subject) = subject else {
        note(
            turn,
            K::Setback,
            "Choose a visible surface",
            format!(
                "What surface do you want the {} to pass across?",
                light.name
            ),
            source,
        );
        return true;
    };
    let held = state.custody.iter().any(|c| {
        c.quantity > 0
            && c.display_name.eq_ignore_ascii_case(&light.name)
            && c.holder_id == n.player
    });
    if let Some(keeper) = light
        .keeper
        .and_then(|role| origin.accepted.characters.get(role.index()))
        .filter(|c| !held && !c.name.eq_ignore_ascii_case(n.speaker_name))
    {
        note(
            turn,
            K::Setback,
            "Keeper's decision",
            format!(
                "{} controls the {}. Ask them before we set the light for this reading.",
                keeper.name, light.name
            ),
            source,
        );
        return true;
    }
    let mut plan = Plan {
        tool: light.name.clone(),
        subject,
        method: Method::Illuminate,
        destination: None,
        location: n.location.into(),
        operator: n.listener.into(),
        audience: n.social.audience.clone(),
        approved: true,
        revised: false,
        source,
        partner: None,
        support: None,
        comparison: None,
        observer: None,
        declared: None,
    };
    plan.revised = revision(&plan, &input);
    if !asks
        && !states_intention(&input)
        && !super::super::future_or_conditional(&input)
        && plan.revised
        && (held || light.keeper.is_none())
    {
        finish(state, n, sources, light, plan, source, turn);
    } else {
        let reply = if plan.revised {
            format!(
                "That's a fixed reference. We can use the {} on the {} and leave the face untouched. Go ahead when you're ready.",
                plan.tool, plan.subject
            )
        } else {
            format!(
                "We can bring the {} low across the {}. {}",
                plan.tool,
                plan.subject,
                limitation(&plan)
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
    }
    true
}
