use super::*;

/// A listener can keep a player's attributed claim without endorsing its truth.
/// Require an indicative account of an authored decision, not a question, a
/// future instruction, or an invitation made by the player.
pub(super) fn attributed(line: &str, mandate: &Authority, continuation: bool) -> bool {
    for clause in line.split_terminator(['.', '!', '?', ';']) {
        let w = terms(clause);
        if w.is_empty()
            || !(topic(&w, mandate.decision, &mandate.issue)
                || continuation && past_form(&w, mandate.decision))
        {
            continue;
        }
        let name = terms(&mandate.name);
        let Some(person) = w.iter().position(|word| name.first() == Some(word)) else {
            continue;
        };
        let speech = w.iter().position(|word| {
            matches!(
                word.as_str(),
                "said" | "says" | "told" | "wrote" | "reported" | "confirmed"
            )
        });
        let completed = w.iter().position(|word| {
            matches!(
                word.as_str(),
                "invited"
                    | "admitted"
                    | "reserved"
                    | "released"
                    | "withdrew"
                    | "approved"
                    | "endorsed"
                    | "issued"
                    | "signed"
                    | "accepted"
                    | "declined"
            )
        });
        let says = speech.is_some_and(|at| person < at && at - person <= name.len() + 1);
        let decided = completed.is_some_and(|at| person < at && at - person <= name.len() + 2);
        if (says || decided)
            && !any(
                &w[..person],
                &[
                    "if", "whether", "suppose", "imagine", "wish", "think", "hope", "wonder",
                    "pretend",
                ],
            )
            && !any(
                &w[person..speech.or(completed).unwrap_or(person).max(person)],
                &["might", "maybe", "would", "could"],
            )
        {
            return true;
        }
    }
    false
}

/// Retellings use the past participle even when the original proposal used
/// the bare verb ("could publish" becomes "can be published").
pub(super) fn past_form(words: &[String], decision: Decision) -> bool {
    let forms: &[&str] = match decision {
        Decision::Invite => &["invited", "admitted", "reserved"],
        Decision::Release => &["released", "distributed", "published"],
        Decision::Endorse => &["endorsed", "credited"],
    };
    any(words, forms)
}

/// A character can put their name to the decision they heard. Someone who
/// learned it later can direct the player to its issuer instead.
pub(super) fn asks_for_confirmation(w: &[String], question: bool) -> bool {
    let addressed = has(w, "you")
        || w.first().is_some_and(|word| {
            matches!(
                word.as_str(),
                "please" | "confirm" | "vouch" | "certify" | "verify"
            )
        });
    addressed
        && (question || !has(w, "i"))
        && any(
            w,
            &[
                "confirm",
                "vouch",
                "certify",
                "verify",
                "attest",
                "corroborate",
            ],
        )
}

#[allow(
    clippy::too_many_arguments,
    reason = "Pass the witness and source inputs explicitly when building the record."
)]
pub(super) fn confirmation(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    mandate: &Authority,
    source: u64,
    input: &[String],
    turn: &mut GameplayTurn,
    record: &Accord,
) {
    let subject = guest(engine, input, &mandate.name);
    let relevant = |r: &Accord| {
        r.authority == mandate.id
            && r.issue == mandate.issue
            && subject.as_ref().is_none_or(|guest| {
                r.guest.as_ref() == Some(guest)
                    || r.kind == Stage::Reported
                        && r.terms
                            .as_deref()
                            .is_some_and(|line| named(&terms(line), guest))
            })
    };
    let firsthand = seen(engine, speaker, audience)
        .find(|(_, r)| relevant(r) && matches!(r.kind, Stage::Settled | Stage::Withdrawn));
    let report =
        seen(engine, speaker, audience).find(|(_, r)| relevant(r) && r.kind == Stage::Reported);
    let (basis, kind, reply) = if let Some((effect, decision)) = firsthand {
        let reply = if decision.kind == Stage::Withdrawn {
            "I was there when the offer was withdrawn. That's what I'll put my name to.".into()
        } else {
            format!(
                "I'll put my name to what I heard agreed: {}",
                punctuated_quote(decision.terms.as_deref().unwrap_or(""))
            )
        };
        (effect.source, CreatorGameplayKind::Shared, reply)
    } else if let Some((effect, _)) = report {
        (effect.source, CreatorGameplayKind::Declined, format!("I have your account, but I didn't hear the decision. I'm leaving my name off it until {} confirms it.", mandate.name))
    } else {
        turn.reply = Some(format!(
            "I haven't heard a decision about {}. I'll leave my name off it.",
            mandate.issue
        ));
        return;
    };
    let mut readback = record.clone();
    readback.kind = Stage::Recalled;
    readback.basis = basis;
    emit(
        turn,
        source,
        kind,
        "Decision referred for confirmation",
        reply,
        readback,
        None,
    );
}
