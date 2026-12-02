use super::*;

#[path = "creator_relay_terms.rs"]
mod relay_terms;

/// Provenance of a bounded report explicitly carried between two people.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Handoff {
    pub supplier: String,
    pub recipient: String,
    pub work: u64,
    pub signed: u64,
    pub delivered: u64,
    pub job: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
}

fn job_words(text: &str) -> BTreeSet<String> {
    words(text)
        .filter(|word| {
            !matches!(
                word.as_str(),
                "i" | "the"
                    | "a"
                    | "an"
                    | "of"
                    | "for"
                    | "to"
                    | "on"
                    | "my"
                    | "our"
                    | "two"
                    | "some"
                    | "job"
                    | "work"
            )
        })
        .map(|w| {
            if let Some(stem) = w.strip_suffix("ation") {
                return stem.to_owned();
            }
            if w.len() > 4 && !w.ends_with("ss") {
                return w.trim_end_matches('s').to_owned();
            }
            w
        })
        .collect()
}

fn checked_job(engine: &Engine, speaker: &str, job: &str) -> Option<String> {
    let origin = engine.seed.initial_world.as_ref()?;
    let rules = origin.creator_rules.as_ref()?;
    let name = &engine.state.actors.get(speaker)?.name;
    let terms = job_words(job);
    let mut matches: Vec<_> = rules
        .stats
        .iter()
        .flat_map(|s| &s.changes)
        .filter_map(|change| {
            let action = change.action.as_ref()?;
            if action.speaker.is_some_and(|r| {
                origin
                    .accepted
                    .characters
                    .get(r.index())
                    .is_none_or(|a| a.name != *name)
            }) {
                return None;
            }
            let shared = job_words(&change.phrase).intersection(&terms).count();
            (shared > 0).then_some((shared, &change.id))
        })
        .collect();
    matches.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let best = matches.first()?;
    matches
        .get(1)
        .is_none_or(|second| second.0 < best.0)
        .then(|| best.1.clone())
}

pub(super) fn witnessed<'a>(
    engine: &'a Engine,
    speaker: &'a str,
    audience: &'a BTreeSet<String>,
) -> impl Iterator<Item = &'a CreatorDialogueEffects> {
    engine
        .records
        .iter()
        .rev()
        .filter_map(CanonicalRecord::receipt)
        .flat_map(|r| r.events().iter().rev())
        .filter(move |e| {
            e.witnesses().contains(&engine.seed.player)
                && e.witnesses().contains(speaker)
                && audience.is_subset(e.witnesses())
        })
        .filter_map(|e| match e.outcome() {
            Effect::CreatorDialogue(fx) => Some(fx),
            _ => None,
        })
}

fn note(
    turn: &mut GameplayTurn,
    kind: CreatorGameplayKind,
    title: &str,
    detail: String,
    source: u64,
    report: Option<Handoff>,
) {
    turn.practical = true;
    turn.quiet_rules = true;
    turn.ending_text = None;
    turn.read_only = true;
    turn.record(kind, title, &detail, source, None);
    turn.effects.last_mut().expect("recorded report").handoff = report;
    turn.reply = Some(detail);
}

fn send_to(line: &str) -> Option<(&str, &str)> {
    let clause = [
        "i give you ",
        "i hand you ",
        "i pass you ",
        "i share ",
        "i bring you ",
    ]
    .iter()
    .find_map(|p| line.strip_prefix(p))?;
    [
        "'s handoff for ",
        "'s report for ",
        "'s handoff with you for ",
        "'s report with you for ",
    ]
    .iter()
    .find_map(|p| clause.split_once(p))
}

pub(in super::super) fn asks_report(text: &str) -> bool {
    let tokens: Vec<_> = words(text).collect();
    let mentions = |set: &[&str]| tokens.iter().any(|w| set.contains(&w.as_str()));
    text.trim_end().ends_with('?')
        && mentions(&["handoff", "report", "relay", "relay's", "reporting"])
        && mentions(&[
            "what", "who", "did", "does", "have", "can", "could", "whose", "where", "which",
        ])
}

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
    if recipe.open_cooperation() {
        if let Some(turn) =
            relay_terms::conversation(engine, state, speaker, audience, text, source, recipe)
        {
            return Some(turn);
        }
    }
    let raw = text.trim();
    let line = raw
        .trim_end_matches(['.', '!', '?'])
        .to_lowercase()
        .replace('’', "'");
    if line.contains([';', '"', '“', '”', '\n']) {
        return None;
    }
    let mut turn = GameplayTurn::recall(text, recipe);
    if !raw.ends_with('?') {
        if let Some((from, job)) = send_to(&line) {
            let mut matches = engine.state.actors.iter().filter(|(id, a)| {
                *id != &engine.seed.player
                    && (a.name.eq_ignore_ascii_case(from)
                        || a.name
                            .split_whitespace()
                            .next()
                            .is_some_and(|first| first.eq_ignore_ascii_case(from)))
            });
            let mut send = || -> Option<(String, Handoff)> {
                let (id, actor) = matches.next()?;
                if matches.next().is_some()
                    || id == speaker
                    || job.is_empty()
                    || job.chars().count() > 80
                    || job.contains(['.', '?', '!'])
                {
                    return None;
                }
                let (work, signed, finding) = state.practical.signed_report(id, None)?;
                let report = Handoff {
                    supplier: id.clone(),
                    recipient: speaker.into(),
                    work,
                    signed,
                    delivered: source,
                    job: job.into(),
                    action: checked_job(engine, speaker, job),
                    condition: None,
                };
                let message=format!("I have {}'s signed handoff for {}. {} I can request a relay from {} while we work. Shall I arrange it?",actor.name,job,finding,actor.name);
                Some((message, report))
            };
            if let Some((message, report)) = send() {
                note(
                    &mut turn,
                    K::Shared,
                    "Report handed over",
                    message,
                    source,
                    Some(report),
                );
            } else {
                note(&mut turn,K::Setback,"Report unavailable","I need a report signed by the person who witnessed the work. Whose signed handoff are you bringing, and for which job?".into(),source,None);
            }
            return Some(turn);
        }
    }
    let words: Vec<_> = words(&line).collect();
    let mentions = |set: &[&str]| words.iter().any(|w| set.contains(&w.as_str()));
    let asks_report = asks_report(text);
    let affirmative = matches!(
        line.as_str(),
        "yes" | "please do" | "yes please" | "please do that"
    );
    let request = mentions(&["relay", "watch", "handoff"])
        && (line.starts_with("please ")
            || line.starts_with("yes")
            || line.starts_with("i ask ")
            || line.starts_with("arrange ")
            || line.starts_with("request ")
            || line.starts_with("can you ask ")
            || line.starts_with("could you ask "));
    let refuse = recipe.open_cooperation()
        && !raw.ends_with('?')
        && !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "if" | "maybe" | "unless" | "said" | "told" | "suggested" | "could" | "might"
            )
        })
        && ([
            "without the relay",
            "without a relay",
            "no relay",
            "no need for a relay",
            "no need for the relay",
            "skip the relay",
            "cancel the relay",
            "decline the relay",
            "don't arrange the relay",
            "do not arrange the relay",
        ]
        .iter()
        .any(|clause| line.contains(clause)))
        && ![
            "don't want to skip",
            "do not want to skip",
            "don't skip",
            "don't cancel",
            "do not cancel",
            "don't go without",
            "can't do it without",
            "cannot do it without",
        ]
        .iter()
        .any(|clause| line.contains(clause));
    if !state.practical.has_signed_report() || !(asks_report || request || affirmative || refuse) {
        return None;
    }
    let mut exchanges = witnessed(engine, speaker, audience);
    let last = exchanges.next();
    if affirmative
        && last.is_none_or(|fx| {
            !fx.gameplay.iter().any(|g| {
                g.title == "Report handed over"
                    && g.handoff.as_ref().is_some_and(|h| h.recipient == speaker)
            })
        })
    {
        return None;
    }
    let history = last
        .into_iter()
        .chain(exchanges)
        .flat_map(|fx| fx.gameplay.iter().rev())
        .filter(|g| g.handoff.as_ref().is_some_and(|h| h.recipient == speaker));
    // If the player names a crew member, answer only for that person's report.
    let matches_supplier = |h: &Handoff| {
        !engine.state.actors.iter().any(|(id, a)| {
            id != &h.supplier
                && id != speaker
                && id != &engine.seed.player
                && a.name
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| words.iter().any(|w| w.eq_ignore_ascii_case(first)))
        })
    };
    let existing = history
        .filter(|g| matches_supplier(g.handoff.as_ref().unwrap()))
        .find(|g| {
            matches!(
                g.title.as_str(),
                "Report handed over" | "Relay arranged" | "Handoff used" | "Relay declined"
            )
        });
    let Some((prior, report)) = existing.and_then(|g| Some((g, g.handoff.as_ref()?))) else {
        if affirmative {
            return None;
        }
        note(&mut turn,K::Lead,"No shared report","I haven’t received a signed report I can discuss here. Bring me the witness’s handoff for the job.".into(),source,None);
        return Some(turn);
    };
    let supplier = &engine.state.actors.get(&report.supplier)?.name;
    if refuse {
        if prior.title == "Handoff used" {
            note(
                &mut turn,
                K::Lead,
                "Relay completed",
                format!("We've already used that relay for {}.", report.job),
                source,
                None,
            );
        } else {
            note(&mut turn, K::Declined, "Relay declined", format!("I'll keep {supplier}'s signed finding here. I'll leave the channel quiet while we handle {} ourselves.", report.job), source, Some(report.clone()));
        }
    } else if affirmative || request {
        if matches!(prior.title.as_str(), "Relay arranged" | "Handoff used") {
            note(
                &mut turn,
                K::Lead,
                "Relay already requested",
                format!(
                    "My request to {supplier} for {} is already on the job sheet.",
                    report.job
                ),
                source,
                None,
            );
        } else {
            note(&mut turn,K::Agreed,"Relay arranged",format!("I’ll put a request to {supplier} on the job sheet for {}. We still need to do our own work here.",report.job),source,Some(report.clone()));
        }
    } else {
        let (_, _, finding) = state
            .practical
            .signed_report(&report.supplier, Some(report.work))?;
        note(
            &mut turn,
            K::Lead,
            "Report recalled",
            format!(
                "{supplier} signed the handoff for {}. {finding}",
                report.job
            ),
            source,
            Some(report.clone()),
        );
    }
    Some(turn)
}

pub(super) fn apply(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    source: u64,
    turn: &mut GameplayTurn,
) {
    let Some(id) = turn.checked_change.as_deref() else {
        return;
    };
    if turn.follow_through.is_none()
        && !turn
            .effects
            .iter()
            .any(|g| g.kind == CreatorGameplayKind::Performed)
    {
        return;
    }
    let source_report = witnessed(engine, speaker, audience)
        .flat_map(|fx| fx.gameplay.iter().rev())
        .find(|g| {
            matches!(
                g.title.as_str(),
                "Relay arranged" | "Handoff used" | "Relay declined"
            ) && g
                .handoff
                .as_ref()
                .is_some_and(|h| h.recipient == speaker && h.action.as_deref() == Some(id))
        });
    let Some(link) = source_report
        .filter(|g| g.title == "Relay arranged")
        .and_then(|g| g.handoff.as_ref())
    else {
        return;
    };
    let Some(actor) = engine.state.actors.get(&link.supplier) else {
        return;
    };
    let detail = format!(
        "I’m keeping {}’s handoff beside the work record for {}.",
        actor.name, link.job
    );
    let detail = match &link.condition {
        Some(condition) => format!("{detail} The agreed instruction stays with it: “{condition}”"),
        None => detail,
    };
    turn.record(
        CreatorGameplayKind::Applied,
        "Handoff used",
        &detail,
        source,
        None,
    );
    turn.effects.last_mut().expect("recorded use").handoff = Some(link.clone());
    if let Some(reply) = turn.follow_through.as_mut().or(turn.reply.as_mut()) {
        *reply = format!("{detail} {reply}");
    }
}
