//! Two positions in one working scene, with separate accounts of the same trial.
use super::*;

fn position(clause: &[String]) -> Option<String> {
    let prep = clause.iter().position(|s| {
        matches!(
            s.as_str(),
            "at" | "from" | "beside" | "near" | "by" | "on" | "behind" | "under" | "in" | "to"
        )
    })?;
    let words: Vec<_> = clause[prep + 1..]
        .iter()
        .skip_while(|w| matches!(w.as_str(), "the" | "a" | "an" | "my" | "your"))
        .take_while(|w| {
            !matches!(
                w.as_str(),
                "with"
                    | "while"
                    | "and"
                    | "as"
                    | "so"
                    | "using"
                    | "instead"
                    | "then"
                    | "before"
                    | "until"
                    | "i"
                    | "you"
                    | "we"
                    | "to"
            )
        })
        .collect();
    if words.is_empty() || words.len() > 6 {
        return None;
    }
    Some(
        words
            .into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn observing(words: &[String]) -> bool {
    any(
        words,
        "stay stand sit watch observe listen wait remain move look work",
    )
}

fn operator_has_tool(
    state: &CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    tool: &Tool,
) -> bool {
    if let Some(held) = state
        .custody
        .iter()
        .find(|c| c.display_name.eq_ignore_ascii_case(&tool.name))
    {
        return held.quantity > 0 && held.holder_id == n.listener;
    }
    tool.keeper.is_none_or(|role| {
        origin
            .accepted
            .characters
            .get(role.index())
            .is_some_and(|keeper| keeper.name == n.speaker_name)
    })
}

fn other_scene(origin: &InitialWorldOriginV1, n: &Participants<'_>, position: &str) -> bool {
    origin
        .accepted
        .locations
        .iter()
        .enumerate()
        .any(|(i, room)| {
            !n.location.ends_with(&format!("-{i}")) && contains(&tokens(position), &room.name)
        })
}

fn ask_for_relay(turn: &mut GameplayTurn, source: u64) {
    note(turn, CreatorGameplayKind::Lead, "Observers in different scenes",
        "If we split up that far, we need someone to carry the signal. Which position here should we use, or would you like to move first?".into(), source);
}

fn agreement(p: &Plan, view: &PlayerView) -> String {
    let purpose = view
        .purpose
        .as_ref()
        .map_or_else(String::new, |reason| format!(" {reason}"));
    let Some(action) = p.declared.as_ref() else {
        return format!("I can take the {} to the {} while you stay at the {}.{purpose} What would you like me to check with it there?", p.tool, p.subject, view.position);
    };
    let action = action.to_lowercase();
    format!(
        "I'll {action} with the {} at the {}. You watch from the {}.{purpose} When you're in place we can try it. I can tell you what happens here; you'll have to tell me about your end.",
        p.tool, p.subject, view.position
    )
}

impl CreatorState {
    /// Asking the operator to recall the other end is not a new sighting.
    /// Bind to the latest matching trial before checking its listeners. An
    /// older public quote must not stand in for a newer private reading.
    pub(crate) fn player_view_recall(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        input: &[String],
        last_report: Option<u64>,
    ) -> Option<(Option<u64>, Vec<String>)> {
        if !any(input, "what recall remember remind repeat")
            || any(input, "would should if instead promise")
        {
            return None;
        }
        let core = input
            .iter()
            .filter(|w| !matches!(w.as_str(), "just" | "exactly" | "please" | "again"))
            .cloned()
            .collect::<Vec<_>>();
        let referent = [
            "did i report",
            "did i tell you",
            "did i say",
            "i reported",
            "i told you",
            "i said",
            "my report",
            "my reading",
            "my account",
        ]
        .iter()
        .find(|phrase| contains(&core, phrase))?;
        // A bare "remember what I told you?" can point back one exchange.
        // Don't inherit the topic across another turn or an explicit qualifier.
        let bare = core.ends_with(&tokens(referent)) && !any(&core, "about regarding concerning");
        let (trial, view) = self.practical.finished.iter().rev().find_map(|trial| {
            let view = trial.plan.observer.as_ref()?;
            let adjacent = bare
                && trial
                    .player_account
                    .as_ref()
                    .is_some_and(|r| Some(r.source) == last_report);
            (adjacent || contains(input, &view.position) || contains(input, "my end"))
                .then_some((trial, view))
        })?;
        let unavailable = || {
            let line = "I can't give that account to this group. Let's check with the people who heard it.";
            Some((None, vec![line.into()]))
        };
        if trial.plan.operator != speaker || !trial.plan.audience.contains(speaker) {
            return None;
        }
        if !audience.is_subset(&trial.plan.audience) {
            return unavailable();
        }
        let Some(report) = &trial.player_account else {
            return Some((
                Some(trial.source),
                vec![format!(
                    "I watched from the {}. I still need your account from the {}.",
                    trial.plan.subject, view.position
                )],
            ));
        };
        if !report.listeners.contains(speaker) || !audience.is_subset(&report.listeners) {
            return unavailable();
        }
        Some((
            Some(report.source),
            vec![
                format!(
                    "From the {} you told me, “{}” I didn't see that end myself.",
                    view.position, report.statement
                ),
                format!(
                    "You said, “{}” That's your reading from the {}. I was at the {}.",
                    report.statement, view.position, trial.plan.subject
                ),
            ],
        ))
    }

    /// Only the operator and people present for the report can use it as shared
    /// context. The player's observation always remains attributed testimony.
    pub(crate) fn observer_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        topic: &str,
    ) -> Option<(String, u64)> {
        let words = tokens(topic);
        let personal = [
            "my account",
            "what i saw",
            "what i heard",
            "my reading",
            "my end",
        ]
        .iter()
        .any(|term| contains(&words, term));
        for past in self.practical.finished.iter().rev() {
            let Some(view) = &past.plan.observer else {
                continue;
            };
            if past.plan.operator != speaker
                || !past.plan.audience.contains(speaker)
                || !audience.is_subset(&past.plan.audience)
            {
                continue;
            }
            let mine = contains(&words, &view.position);
            let theirs = contains(&words, &past.plan.subject);
            if !mine && !theirs && !personal {
                continue;
            }
            let op = past.plan.declared.as_deref()?.to_lowercase();
            let own = format!(
                "I used the {} to {op} at the {}. I can speak for that position.",
                past.plan.tool, past.plan.subject
            );
            if !mine && !personal {
                return Some((own, past.source));
            }
            if let Some(report) = past
                .player_account
                .as_ref()
                .filter(|r| r.listeners.contains(speaker) && audience.is_subset(&r.listeners))
            {
                return Some((
                    format!(
                        "{own} From the {} you told me, “{}” That's your account of it.",
                        view.position, report.statement
                    ),
                    report.source,
                ));
            }
            return Some((
                format!(
                    "{own} You watched from the {}. You can speak for that end.",
                    view.position
                ),
                past.source,
            ));
        }
        None
    }
}

pub(in super::super) fn account(past: &Completed, n: &Participants<'_>) -> Option<String> {
    let view = past.plan.observer.as_ref()?;
    let op = past.plan.declared.as_deref()?.to_lowercase();
    let other = match &past.player_account {
        Some(report) if n.social.audience.is_subset(&report.listeners) => format!(
            "You reported from the {}: “{}” I didn't see that end myself.",
            view.position, report.statement
        ),
        _ => format!(
            "You watched from the {}. I'd need your account before I could say what it looked like there.",
            view.position
        ),
    };
    Some(format!(
        "I used the {} to {op} at the {}. I can speak for that position. {other}",
        past.plan.tool, past.plan.subject
    ))
}

/// An invited answer is the player's attributed testimony. It can report a
/// miss, and need not repeat the position immediately after the witness asks.
fn receive_report(
    state: &mut CreatorState,
    n: &Participants<'_>,
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    let Some(past) = state
        .practical
        .finished
        .iter_mut()
        .rev()
        .find(|trial| trial.plan.observer.is_some() && p_is_known(&trial.plan, n))
    else {
        return false;
    };
    let view = past
        .plan
        .observer
        .as_ref()
        .expect("filtered observer trial");
    // A question after firsthand testimony is not itself an observation.
    let mut parts = clauses(text).map(str::trim).filter(|s| !s.is_empty());
    let first = parts.next().unwrap_or(text);
    let follow_up = n
        .recipe
        .attributed_report_questions()
        .then(|| parts.next())
        .flatten()
        .filter(|q| !first.ends_with('?') && q.ends_with('?') && parts.next().is_none());
    let statement = if follow_up.is_some() { first } else { text };
    let words = tokens(statement);
    if statement.contains('?')
        || text.contains('“')
        || text.contains('"')
        || any(&words, "pretend imagine promise")
        || ![
            "i saw",
            "i could see",
            "i can see",
            "i heard",
            "i noticed",
            "i could hear",
            "i couldn t see",
            "i couldn t hear",
            "i did not see",
            "i couldn t make out",
            "i didn t see",
            "i could make out",
        ]
        .iter()
        .any(|p| contains(&words, p))
    {
        return false;
    }
    let immediately_after = n.social.engine.receipts().last().is_some_and(|receipt| {
        receipt.events().iter().any(|event| match event.outcome() {
            Effect::CreatorDialogue(fx) => fx
                .gameplay
                .iter()
                .any(|g| g.source == past.source && g.practical.is_some()),
            _ => false,
        })
    });
    let current_view = immediately_after && !any(&words, "yesterday earlier before");
    if !contains(&words, &view.position) && !current_view {
        return false;
    }
    let mut reply = format!(
        "That's your reading from the {}, then. I'll credit it to you and keep my observation from the {} separate.",
        view.position, past.plan.subject
    );
    if let Some(question) = follow_up {
        let asking = tokens(question);
        if any(
            &asking,
            "compare comparison match matched comparing same align",
        ) {
            reply.push_str(&format!(" For a fair comparison, choose one detail you can identify from the {}. I'll check that same detail from the {} before I say it matches.", view.position, past.plan.subject));
        } else if any(&asking, "see saw notice heard hear observed") {
            reply.push_str(&format!(
                " I used the {} to {} at the {}. I can only speak for that position.",
                past.plan.tool,
                past.plan
                    .declared
                    .as_deref()
                    .unwrap_or("make the observation")
                    .to_lowercase(),
                past.plan.subject
            ));
        } else {
            reply.push_str(&format!(" I can't settle that from my position alone. What would you like me to check from the {}?", past.plan.subject));
        }
    }
    past.player_account = Some(PlayerAccount {
        statement: statement.trim().chars().take(320).collect(),
        listeners: n.social.audience.clone(),
        source,
    });
    note(
        turn,
        CreatorGameplayKind::Lead,
        "Player reports their view",
        reply,
        source,
    );
    true
}

fn offered_positions(
    state: &CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    sources: &[&str],
    available: &[Tool],
    input: &[String],
) -> Option<(Plan, String)> {
    let plan = state.practical.pending.as_ref()?;
    if !p_is_known(plan, n)
        || plan.method != Method::Declared
        || plan.declared.is_some()
        || plan.observer.is_some()
        || plan.comparison.is_some()
        || !plan.approved
    {
        return None;
    }
    let tool = available.iter().find(|t| t.name == plan.tool)?;
    if !operator_has_tool(state, origin, n, tool)
        || available
            .iter()
            .any(|t| t.name != tool.name && tool_named(input, t))
    {
        return None;
    }
    let (theirs, mine) = input.split_at(input.iter().position(|w| w == "i")?);
    if !observing(mine) || mine.iter().any(|w| w == "not") {
        return None;
    }
    let op = operation(theirs, tool)?;
    let without_articles = |words: &[String]| {
        words
            .iter()
            .filter(|word| !matches!(word.as_str(), "the" | "a" | "an" | "please"))
            .cloned()
            .collect::<Vec<_>>()
    };
    let method = without_articles(&tokens(op));
    if method.is_empty() || !without_articles(theirs).starts_with(&method) {
        return None;
    }
    let subject = reference(theirs, tool, sources, n.recipe)?;
    let position = position(mine)?;
    if position == subject || other_scene(origin, n, &position) || other_scene(origin, n, &subject)
    {
        return None;
    }
    let view = PlayerView {
        actor: n.player.into(),
        position,
        purpose: None,
    };
    let agreed = Plan {
        subject,
        declared: Some(op.into()),
        revised: true,
        observer: Some(view.clone()),
        ..plan.clone()
    };
    let reply = agreement(&agreed, &view);
    Some((agreed, reply))
}

fn fixture(word: &str) -> bool {
    matches!(
        word,
        "rail"
            | "wall"
            | "floor"
            | "door"
            | "frame"
            | "counter"
            | "desk"
            | "table"
            | "workbench"
            | "bench"
            | "screen"
            | "sill"
            | "post"
            | "board"
            | "window"
            | "pane"
            | "step"
            | "plank"
            | "ledge"
            | "gate"
            | "bar"
    )
}

// Prefer an established surface next to the instrument, then the operator's
// current fixture. A new name supplied by the player is not room evidence.
fn alternative(here: &str, plan: &Plan, tool: &Tool) -> Option<String> {
    let room = tokens(here);
    let view = &plan.observer.as_ref()?.position;
    let mut candidates = Vec::new();
    for sentence in here.split(['.', '?', '!']) {
        let words = tokens(sentence);
        for word in words.iter().filter(|w| fixture(w)) {
            if contains(&tokens(view), word) || contains(&tokens(&tool.name), word) {
                continue;
            }
            let name = if contains(&tokens(&plan.subject), word) && contains(&room, &plan.subject) {
                plan.subject.clone()
            } else {
                word.clone()
            };
            candidates.push((tool_named(&words, tool), name == plan.subject, name));
        }
    }
    candidates
        .into_iter()
        .max_by_key(|(by_tool, current, _)| (*by_tool, *current))
        .map(|(_, _, name)| name)
}

struct ContactRequest {
    site: String,
    motion: String,
    missing: Option<String>,
}

// A reversible contact check needs both the instrument's operator and
// a fixture from this opening. Never infer a reading from the request.
fn contact_setup(
    n: &Participants<'_>,
    w: &[String],
    tool: &Tool,
    p: &Plan,
) -> Option<ContactRequest> {
    if !any(w, "sound noise ear hear listen audible listening echo")
        || any(
            w,
            "if unless whether maybe or break tear cut burn damage smash hit hard force",
        )
        || any(w, "give hand lend return")
    {
        return None;
    }
    let (index, verb) = w.iter().enumerate().find(|(_, v)| {
        matches!(
            v.as_str(),
            "rub" | "brush" | "tap" | "drum" | "knock" | "slide"
        )
    })?;
    let lead = &w[..index];
    if ![
        "could you",
        "would you",
        "can you",
        "will you",
        "please",
        "let s",
    ]
    .iter()
    .any(|s| contains(lead, s))
    {
        return None;
    }
    let prep = w[index + 1..]
        .iter()
        .position(|s| matches!(s.as_str(), "on" | "against" | "across" | "along" | "over"))?
        + index
        + 1;
    if !tool_named(&w[index + 1..prep], tool)
        || !w[index + 1..prep].iter().all(|s| {
            contains(&tokens(&tool.name), s)
                || matches!(
                    s.as_str(),
                    "the"
                        | "a"
                        | "an"
                        | "edge"
                        | "of"
                        | "your"
                        | "its"
                        | "gently"
                        | "lightly"
                        | "softly"
                        | "once"
                )
        })
    {
        return None;
    }
    let mut surface = Vec::new();
    for word in w[prep + 1..]
        .iter()
        .skip_while(|s| matches!(s.as_str(), "a" | "the" | "an"))
    {
        if !word.chars().all(char::is_alphabetic) {
            return None;
        }
        if n.recipe.contact_offers()
            && matches!(
                word.as_str(),
                "so" | "while" | "to" | "and" | "until" | "for" | "please" | "then" | "once"
            )
        {
            break;
        }
        if surface.len() == 4 {
            return None;
        }
        surface.push(word.as_str());
        if fixture(word) {
            break;
        }
    }
    let recognized = fixture(surface.last()?);
    let requested = surface.join(" ");
    if requested.len() > 50 || requested == p.observer.as_ref()?.position {
        return None;
    }
    let here = n.social.engine.current_fixture_scene(n.listener)?;
    let (site, missing) = if recognized && contains(&tokens(here), &requested) {
        (requested, None)
    } else if n.recipe.contact_offers() && !contains(&tokens(here), &requested) {
        (alternative(here, p, tool)?, Some(requested))
    } else {
        return None;
    };
    let motion = if contains(w, "edge") {
        format!("{verb} its edge lightly")
    } else {
        format!("{verb} lightly")
    };
    Some(ContactRequest {
        site,
        motion,
        missing,
    })
}

fn choice_of_surface(w: &[String], offer: &ContactOffer) -> bool {
    let last = offer.site.split_whitespace().last().unwrap_or("");
    let affirmative = contains(w, last)
        || any(w, "yes okay ok sure fine agreed")
        || [
            "that works",
            "try it",
            "go ahead",
            "sounds good",
            "let s do it",
        ]
        .iter()
        .any(|s| contains(w, s));
    // Only a short standalone decision. A fresh instruction or qualification
    // must not be discarded because it contains a word of assent.
    affirmative && w.iter().all(|word|contains(&tokens(&offer.site),word) ||
        "the on it that yes please okay ok sure fine works agreed try is use go ahead instead then let s do there with now sounds good will and i m ready".split_whitespace().any(|part|part==word))
}

#[allow(clippy::too_many_arguments)]
pub(in super::super) fn observer_trial(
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
    if receive_report(state, n, text, source, turn) {
        return true;
    }
    let w = tokens(text);
    if n.recipe.contact_offers() && !text.contains(['“', '"']) {
        if let Some((p, o)) = state
            .practical
            .pending
            .as_ref()
            .zip(state.practical.offer.as_ref())
            .filter(|(p, o)| p.source == o.source && p_is_known(p, n))
        {
            let site = &o.site;
            if text.trim_end().ends_with('?')
                && any(&w, "sound hear noise audible carry echo")
                && any(&w, "what will would could can do might")
                && !any(&w, "against along instead")
            {
                let view = &p.observer.as_ref().expect("contact offer").position;
                note(turn,K::Lead,"Listening check pending",format!("I can't know whether it will carry from the {site} to the {view}. Do you want to try it?"),source);
                return true;
            }
            let decline = starts(&w, &["no"])
                || contains(&w, "leave it alone")
                || (contains(&w, site) && (negated(&w, n.recipe) || contains(&w, "alone")));
            if decline
                && !text.contains('?')
                && !any(
                    &w,
                    "if unless instead later yet wait until before while after",
                )
            {
                state.practical.offer = None;
                note(
                    turn,
                    K::Lead,
                    "Contact alternative declined",
                    "I'll leave that surface alone. What else would you like to try?".into(),
                    source,
                );
                return true;
            }
        }
    }
    if n.recipe.shared_setup()
        && !text.contains('?')
        && !text.trim_start().starts_with(['“', '"', '‘', '\'', '('])
        && !negated(&w, n.recipe)
        && !any(&w, "if would could should unless until when")
        && any(&w, "put set leave")
        && [
            "it aside",
            "this aside",
            "that aside",
            "experiment aside",
            "trial aside",
            "test aside",
            "plan aside",
        ]
        .iter()
        .any(|part| contains(&w, part))
        && state
            .practical
            .pending
            .as_ref()
            .is_some_and(|p| p.observer.is_some() && p_is_known(p, n))
    {
        state.set_aside_practical_work();
        note(
            turn,
            K::Declined,
            "Trial set aside",
            "We haven't run that check. I'll leave it there.".into(),
            source,
        );
        return true;
    }
    if n.recipe.shared_setup()
        && !text.contains('?')
        && !text.trim_start().starts_with(['“', '"', '‘', '\'', '('])
        && (contains(&w, "hold on")
            || contains(&w, "not yet")
            || starts(&w, &["wait"])
            || starts(&w, &["pause"]))
        && !any(&w, "if could would cancel instead abandon")
        && state
            .practical
            .pending
            .as_ref()
            .is_some_and(|p| p.observer.is_some() && p_is_known(p, n))
    {
        note(
            turn,
            K::Lead,
            "Trial held",
            "I'll wait for a fresh cue.".into(),
            source,
        );
        return true;
    }
    if text.trim_start().starts_with(['“', '"', '‘', '\'', '('])
        || negated(&w, n.recipe)
        || any(&w, "pretend imagine rehearse promise cancel abandon")
    {
        return false;
    }
    // A listener can propose a second pass from a different vantage.
    // A report belongs to its original trial, never to the repeat.
    if n.recipe.contact_offers()
        && state.practical.pending.is_none()
        && any(&w, "again another repeat retry instead different")
        && !any(&w, "if unless might would pretend or")
    {
        let listener = clauses(text)
            .map(tokens)
            .find(|part| any(part, "i") && any(part, "listen") && !any(part, "you"));
        if let (Some(new_place), Some(past)) = (
            listener.as_deref().and_then(position),
            state.practical.finished.last(),
        ) {
            let prior = &past.plan;
            if p_is_known(prior, n)
                && prior.destination.is_some()
                && prior
                    .observer
                    .as_ref()
                    .is_some_and(|v| v.position != new_place)
                && past
                    .player_account
                    .as_ref()
                    .is_some_and(|a| n.social.audience.is_subset(&a.listeners))
                && new_place != prior.subject
                && !other_scene(origin, n, &new_place)
                && n.social
                    .engine
                    .current_fixture_scene(n.listener)
                    .is_some_and(|scene| contains(&tokens(scene), &new_place))
                && available.iter().any(|tool| {
                    tool.name == prior.tool && operator_has_tool(state, origin, n, tool)
                })
            {
                let mut next = prior.clone();
                next.audience = n.social.audience.clone();
                next.source = source;
                let view = next.observer.as_mut().expect("listener above");
                view.position = new_place;
                let reply = agreement(&next, next.observer.as_ref().unwrap());
                state.practical.pending = Some(next);
                note(turn, K::Agreed, "Observer changes position", reply, source);
                return true;
            }
        }
    }
    // Answering the keeper's menu can introduce a second observer. The
    // selected method and both positions form a proposal, never the result.
    if n.recipe.offered_method() && !text.contains('?') && !any(&w, "if unless or instead") {
        if let Some((agreed, reply)) = offered_positions(state, origin, n, sources, available, &w) {
            state.practical.pending = Some(Plan { source, ..agreed });
            note(
                turn,
                K::Agreed,
                "Observers agree on positions",
                reply,
                source,
            );
            return true;
        }
    }
    let said: Vec<_> = clauses(text)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    // A reporting/purpose clause must never turn a fresh proposed use into
    // testimony about a previous trial. Resolve both roles in the proposal.
    for (idx, sentence) in said.iter().enumerate() {
        let words = tokens(sentence);
        let Some(me) = words.iter().position(|w| w == "i") else {
            continue;
        };
        let (request, mine) = words.split_at(me);
        if !contains(request, "could you")
            && !contains(request, "can you")
            && !contains(request, "would you")
            && !contains(request, "will you")
            && !any(request, "please")
        {
            continue;
        }
        if !observing(mine) || any(request, "if unless") {
            continue;
        }
        let tools: Vec<_> = available
            .iter()
            .filter(|t| tool_named(request, t))
            .collect();
        let [tool] = tools.as_slice() else { continue };
        let op = operation(request, tool);
        let carrying = n.recipe.observer_setup()
            && any(request, "take carry bring")
            && request.iter().any(|w| w == "to")
            && !tool.declared.is_empty();
        // Positioning a tool is useful even before the visitor chooses a
        // method. Keep the two viewpoints together without inferring a use.
        let staging = n.recipe.shared_setup()
            && any(
                request,
                "hold keep put set place position steady rest balance station",
            )
            && !any(request, "give lend borrow pass hand")
            && !tool.declared.is_empty();
        if op.is_none() && !carrying && !staging {
            continue;
        }
        if !operator_has_tool(state, origin, n, tool) {
            note(
                turn,
                K::Setback,
                "Keeper needed",
                format!(
                    "I don't have the {} to try that. Shall we bring the keeper into this?",
                    tool.name
                ),
                source,
            );
            return true;
        }
        let destination = (carrying || staging)
            .then(|| position(request))
            .flatten()
            .filter(|place| sources.iter().any(|s| contains(&tokens(s), place)));
        let Some(site) = destination.or_else(|| reference(request, tool, sources, n.recipe)) else {
            note(
                turn,
                K::Lead,
                "Choose the operator's position",
                format!(
                    "Where here should I take the {} for my half of the comparison?",
                    tool.name
                ),
                source,
            );
            return true;
        };
        let Some(player_site) = position(mine) else {
            note(
                turn,
                K::Lead,
                "Choose your position",
                "Where will you be observing from while I try my side?".into(),
                source,
            );
            return true;
        };
        if other_scene(origin, n, &player_site) {
            ask_for_relay(turn, source);
            return true;
        }
        let prior_goal = || {
            if !n.recipe.shared_setup() {
                return None;
            }
            let before = said.get(idx.checked_sub(1)?)?;
            let w = tokens(before);
            (starts(&w, &["i", "want"]) && !before.ends_with('?')).then(|| {
                format!(
                    "You said, “{}”",
                    before.chars().take(210).collect::<String>()
                )
            })
        };
        let purpose = said
            .get(idx + 1)
            .and_then(|part| {
                let w = tokens(part);
                let reason: String = part.chars().take(210).collect();
                if part.ends_with('?') {
                    return None;
                }
                if contains(&w, "we can") || contains(&w, "so we") || contains(&w, "so that") {
                    Some(reason)
                } else if n.recipe.observer_setup() && starts(&w, &["i", "want"]) {
                    Some(format!("You said, “{reason}”"))
                } else {
                    None
                }
            })
            .or_else(prior_goal);
        let view = PlayerView {
            actor: n.player.into(),
            position: player_site,
            purpose,
        };
        let plan = Plan {
            tool: tool.name.clone(),
            subject: site,
            destination: None,
            method: Method::Declared,
            location: n.location.into(),
            operator: n.listener.into(),
            audience: n.social.audience.clone(),
            approved: true,
            revised: true,
            source,
            partner: None,
            support: None,
            comparison: None,
            declared: op.map(str::to_owned),
            observer: Some(view.clone()),
        };
        let reply = agreement(&plan, &view);
        state.practical.pending = Some(plan);
        note(
            turn,
            K::Agreed,
            "Observers agree on positions",
            reply,
            source,
        );
        return true;
    }
    if let Some(p) = state
        .practical
        .pending
        .as_ref()
        .filter(|p| p.observer.is_some() && p_is_known(p, n))
    {
        let Some(tool) = available.iter().find(|t| t.name == p.tool) else {
            return false;
        };
        let view = p.observer.as_ref().expect("filtered observer plan");
        let question = text.trim_end().ends_with('?');
        if n.recipe.contact_trials() {
            let offer = state
                .practical
                .offer
                .as_ref()
                .filter(|o| o.source == p.source);
            let pausing = !question
                && offer.is_some()
                && [
                    "give me a second",
                    "give me a moment",
                    "give me a minute",
                    "one moment",
                    "just a moment",
                ]
                .iter()
                .any(|s| contains(&w, s));
            let accepting = offer.filter(|o| {
                !question
                    && (choice_of_surface(&w, o)
                        || pausing && (contains(&w, "i like") || any(&w, "yes okay sure")))
            });
            if let Some(ContactRequest {
                site,
                motion,
                missing,
            }) = contact_setup(n, &w, tool, p).or_else(|| {
                accepting.map(|o| ContactRequest {
                    site: o.site.clone(),
                    motion: o.motion.clone(),
                    missing: None,
                })
            }) {
                if !operator_has_tool(state, origin, n, tool) {
                    return false;
                }
                let mut plan = p.clone();
                if n.recipe.contact_offers() {
                    plan.audience = n.social.audience.clone();
                }
                if let Some(missing) = missing {
                    let reply=format!("I can't place the {missing} here. Could I {motion} with the {} at the {site} instead?",tool.name);
                    plan.source = source;
                    plan.declared = None;
                    plan.destination = None;
                    state.practical.offer = Some(ContactOffer {
                        source,
                        missing,
                        site,
                        motion,
                    });
                    state.practical.pending = Some(plan);
                    note(turn, K::Proposed, "Contact alternative", reply, source);
                    return true;
                }
                plan.destination = Some(site.clone());
                plan.subject = site;
                plan.declared = Some(motion);
                plan.source = source;
                if accepting.is_some() && pausing {
                    state.practical.pending = Some(plan);
                    note(
                        turn,
                        K::Lead,
                        "Trial held",
                        "I'll wait for you to signal.".into(),
                        source,
                    );
                    return true;
                }
                if accepting.is_some() && (contains(&w, "go ahead") || any(&w, "now")) {
                    finish(state, n, sources, tool, plan, source, turn);
                    return true;
                }
                let reply = agreement(&plan, view);
                state.practical.pending = Some(plan);
                note(
                    turn,
                    K::Agreed,
                    "Observers agree on a method",
                    reply,
                    source,
                );
                return true;
            }
            if pausing {
                note(
                    turn,
                    K::Lead,
                    "Trial held",
                    "I'll wait for you to decide.".into(),
                    source,
                );
                return true;
            }
            if p.destination.is_some()
                && question
                && any(&w, "hear sound audible noise")
                && any(&w, "what if would could will")
            {
                let limits = format!("I haven't tried it at the {} yet. Only you can tell me whether the sound carries to the {}.",p.subject,view.position);
                note(turn, K::Lead, "Listening check pending", limits, source);
                return true;
            }
        }
        let selecting = n.recipe.shared_setup()
            && !any(&w, "if unless maybe whether or imagine later")
            && (contains(&w, "could you") || contains(&w, "would you") || contains(&w, "can we"));
        let discuss =
            n.recipe.shared_setup() && any(&w, "if unless whether imagine suppose maybe later");
        let revising = n.recipe.shared_setup()
            && (selecting
                || any(&w, "instead rather actually change switch")
                || contains(&w, "let s"));
        if (p.declared.is_none() || revising)
            && n.recipe.observer_setup()
            && (!question || selecting)
            && !discuss
        {
            if let Some(action) =
                operation(&w, tool).filter(|action| Some(*action) != p.declared.as_deref())
            {
                let mut agreed = p.clone();
                agreed.declared = Some(action.into());
                if n.recipe.contact_trials() {
                    agreed.destination = None;
                }
                agreed.source = source;
                let reply = agreement(&agreed, view);
                state.practical.pending = Some(agreed);
                note(
                    turn,
                    K::Agreed,
                    "Observers agree on a method",
                    reply,
                    source,
                );
                return true;
            }
        }
        if !question {
            let player_clause = w
                .iter()
                .position(|s| s == "i" || s == "me")
                .map(|i| &w[i..]);
            let changed = player_clause
                .filter(|c| observing(c))
                .and_then(position)
                .filter(|site| {
                    if n.recipe.contact_offers()
                        && any(
                            &tokens(site),
                            "listen watch hear see check think try wait start decide",
                        )
                    {
                        return false;
                    }
                    !n.recipe.contact_trials()
                        || !matches!(
                            site.as_str(),
                            "here" | "there" | "my end" | "this end" | "this spot"
                        )
                });
            if let Some(new_place) = changed.filter(|place| place != &view.position) {
                if other_scene(origin, n, &new_place) {
                    ask_for_relay(turn, source);
                    return true;
                }
                let mut revised = p.clone();
                let fresh = PlayerView {
                    position: new_place,
                    ..view.clone()
                };
                let reply = agreement(&revised, &fresh);
                revised.observer = Some(fresh);
                revised.source = source;
                state.practical.pending = Some(revised);
                note(turn, K::Agreed, "Observer changes position", reply, source);
                return true;
            }
            // Stepping into the agreed position, signalling that one is ready,
            // or beginning the observation are deeds in a two-person plan.
            let in_position = contains(&w, "in position")
                || contains(&w, "in place")
                || contains(&w, &view.position) && any(&w, "take settle watch ready reach");
            let ready = n.recipe.shared_setup() && contains(&w, "go ahead");
            let blocked = n.recipe.shared_setup()
                && (future_or_conditional(&w)
                    || any(
                        &w,
                        "wait stop pause later when until after before or unless",
                    ));
            if !blocked
                && (present_cue(text, p, tool, n)
                    || !future_or_conditional(&w)
                        && !states_intention(&w)
                        && (ready
                            || any(&w, "ready") && any(&w, "i we")
                            || in_position && any(&w, "i we")
                            || contains(&w, "let s do it")
                            || contains(&w, "let s try it")))
            {
                if p.declared.is_none() && n.recipe.observer_setup() {
                    note(
                        turn,
                        K::Lead,
                        "Choose what to observe",
                        agreement(p, view),
                        source,
                    );
                    return true;
                }
                if !operator_has_tool(state, origin, n, tool) {
                    note(
                        turn,
                        K::Setback,
                        "Custody changed",
                        format!("I'll need the {} back before we can try it.", tool.name),
                        source,
                    );
                    return true;
                }
                finish(state, n, sources, tool, p.clone(), source, turn);
                return true;
            }
        }
        if question && !any(&w, "where who what how why") && any(&w, "ready begin start") {
            note(turn, K::Lead, "Observer ready", agreement(p, view), source);
            return true;
        }
    }
    let Some(past) = state
        .practical
        .finished
        .iter_mut()
        .rev()
        .find(|past| past.plan.observer.is_some() && p_is_known(&past.plan, n))
    else {
        return false;
    };
    let view = past.plan.observer.as_ref().expect("filtered observer plan");
    // Resolve a deictic question against this operator's latest witnessed
    // setup. A question about the player's end is not a new observation.
    let own_end = n.recipe.shared_setup()
        && text.contains('?')
        && any(&w, "see saw hear heard observe observed notice noticed")
        && !any(&w, "if unless would might")
        && ["your end", "your side", "your position", "your spot"]
            .iter()
            .any(|part| contains(&w, part));
    if own_end
        || report_about_work(&w)
        || text.contains('?')
            && any(&w, "see saw hear heard observe observed")
            && (contains(&w, &past.plan.subject) || contains(&w, &view.position))
    {
        if let Some(reply) = account(past, n) {
            note(
                turn,
                K::Lead,
                if own_end {
                    "Observer recalls position"
                } else {
                    "Firsthand trial account"
                },
                reply,
                source,
            );
            turn.effects.last_mut().unwrap().conduct = Some(conduct::Conduct {
                kind: conduct::ConductKind::AccountRecalled,
                observer: n.listener.into(),
                basis: past.source,
                account: None,
                goal: None,
            });
            return true;
        }
    }
    false
}
