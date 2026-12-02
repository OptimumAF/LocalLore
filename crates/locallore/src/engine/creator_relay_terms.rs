use super::*;

// The player's condition is a proposed instruction. Only the earlier observation
// supplies evidence; accepting the terms does not assert that the signal occurred.
pub(super) fn conversation(
    engine: &Engine,
    state: &CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    use CreatorGameplayKind as K;
    let text = text.trim();
    if text.chars().count() > 800 {
        return None;
    }
    let line = text.to_lowercase().replace('’', "'");
    let has = |terms: &[&str]| words(&line).any(|w| terms.contains(&w.as_str()));
    let mut history = witnessed(engine, speaker, audience)
        .flat_map(|turn| turn.gameplay.iter().rev())
        .filter(|effect| {
            effect
                .handoff
                .as_ref()
                .is_some_and(|h| h.recipient == speaker)
        });
    let last = history.find(|e| {
        matches!(
            e.title.as_str(),
            "Report handed over"
                | "Relay terms proposed"
                | "Relay terms revised"
                | "Relay arranged"
                | "Relay declined"
                | "Handoff used"
        )
    })?;
    if matches!(
        last.title.as_str(),
        "Handoff used" | "Relay arranged" | "Relay declined"
    ) {
        return None;
    }
    let report = last.handoff.as_ref()?;
    let supplier = &engine.state.actors.get(&report.supplier)?.name;
    let refers_to_watch = has(&["relay", "channel", "watch", "line", "signal", "observer"])
        || supplier
            .split_whitespace()
            .next()
            .is_some_and(|s| words(&line).any(|w| w.eq_ignore_ascii_case(s)));
    let is_limited = has(&[
        "only", "unless", "except", "quiet", "limit", "silent", "privacy",
    ]);
    let pending = matches!(
        last.title.as_str(),
        "Relay terms proposed" | "Relay terms revised"
    );
    let question = text.ends_with('?');
    let (_, _, finding) = state
        .practical
        .signed_report(&report.supplier, Some(report.work))?;
    let refusal = [
        "without the relay",
        "no relay",
        "don't arrange",
        "do not arrange",
        "call it off",
        "rather not",
        "don't want",
        "do not want",
    ]
    .iter()
    .any(|s| line.contains(s));
    if refusal {
        return None;
    }
    // Accept an answer to our pending question. A quotation, a rehearsal, or
    // a reference to someone else's answer is not consent to dispatch a relay.
    let answer = line.trim_end_matches(['.', '!']).trim();
    let confirmation = [
        "yes",
        "yes please",
        "yes, please",
        "agreed",
        "go ahead",
        "do that",
        "set it up",
        "arrange it",
        "call on those terms",
        "use those terms",
        "yes, set it up",
        "please arrange it",
        "let's do that",
        "that works",
    ]
    .contains(&answer);
    let named_elsewhere = engine.state.actors.iter().any(|(id, a)| {
        id != speaker
            && id != &report.supplier
            && id != &engine.seed.player
            && a.name
                .split_whitespace()
                .next()
                .is_some_and(|s| words(&line).any(|w| w.eq_ignore_ascii_case(s)))
    });
    if named_elsewhere {
        return None;
    }
    let evidence = job_words(finding.split(['.', '!', '?']).next().unwrap_or(finding));
    let matched = job_words(text).intersection(&evidence).any(|word| {
        word.len() >= 3
            && ![
                "that", "with", "from", "check", "view", "someone", "still", "visible", "the",
                "can", "was",
            ]
            .contains(&word.as_str())
    });
    let observable = has(&[
        "moves",
        "move",
        "shifts",
        "shift",
        "changes",
        "change",
        "drops",
        "drop",
        "rises",
        "rise",
        "vanishes",
        "disappears",
        "breaks",
        "slips",
        "falls",
        "stops",
        "appears",
        "dims",
        "brightens",
        "widens",
        "narrows",
        "wider",
        "closer",
        "farther",
        "fainter",
        "louder",
        "quieter",
        "brighter",
        "flickers",
        "twice",
    ]);
    let immediate = witnessed(engine, speaker, audience)
        .next()
        .is_some_and(|turn| turn.gameplay.iter().any(|g| g.source == last.source));
    let mut terms_record = report.clone();
    let (kind, title, message) = if last.title == "Relay terms revised" && immediate && confirmation
    {
        let terms = report.condition.as_deref()?;
        (K::Agreed,"Relay arranged",format!("I’ll ask {supplier} to call on those terms for {}: “{terms}” Until that signal, we make our own checks here.",report.job))
    } else if pending
        && !question
        && ((immediate && observable && matched)
            || (has(&["if", "when", "unless", "until"])
                && (immediate || refers_to_watch || is_limited)))
    {
        if !matched || !observable || text.contains(['“', '”']) {
            (K::Setback,"Relay terms proposed",format!("{supplier} can only report a change in something the witness could actually observe. {finding} What change should trigger the call?"))
        } else {
            terms_record.condition = Some(text.to_owned());
            (K::Proposed,"Relay terms revised",format!("I can ask for that: “{text}” It gives us a signal to pause our own work. Shall I arrange it on those terms?"))
        }
    } else if refers_to_watch && is_limited && matched && observable {
        (K::Proposed, "Relay terms proposed", format!("I hear the limit you want. {supplier} could call out movement, but a change in a reading can have another cause. {finding} What should stay fixed so we can tell the difference?"))
    } else if refers_to_watch && is_limited {
        (K::Proposed,"Relay terms proposed",format!("We can keep the channel quiet. {supplier} has a limited view. {finding} Which visible change should prompt a call?"))
    } else if refers_to_watch
        && question
        && (line.contains("what do you need")
            || line.contains("what would")
            || line.contains("what can")
            || line.contains("what could")
            || line.contains("can see")
            || line.contains("sees behind"))
    {
        (K::Lead,"Scope of the watch",format!("Here’s what {supplier} could establish: {finding} For {}, someone can watch for a change and tell us to pause. What would you want them to call out?", report.job))
    } else {
        return None;
    };
    let mut turn = GameplayTurn::recall(text, recipe);
    note(&mut turn, kind, title, message, source, Some(terms_record));
    Some(turn)
}
