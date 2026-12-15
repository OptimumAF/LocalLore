use super::*;

#[path = "social_accord/testimony.rs"]
mod testimony;

/// A decision belongs to the person entrusted with it by the creator. The
/// basis points to the witnessed exchange, never to a generated summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Invite,
    Release,
    Endorse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Discussed,
    Offered,
    Settled,
    Withdrawn,
    Reported,
    Recalled,
    Returned,
    Delegated,
    Passed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Safeguard {
    Discretion,
    Witness,
    Credit,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Accord {
    pub kind: Stage,
    pub decision: Decision,
    pub authority: String,
    pub issue: String,
    pub guest: Option<String>,
    pub terms: Option<String>,
    pub safeguard: Option<Safeguard>,
    pub basis: u64,
}

fn any(input: &[String], options: &[&str]) -> bool {
    input.iter().any(|w| options.contains(&w.as_str()))
}

fn terms(text: &str) -> Vec<String> {
    words(text).collect()
}

fn named(input: &[String], name: &str) -> bool {
    words(name).next().is_some_and(|first| has(input, &first))
}

fn begins(line: &str, choices: &[&str]) -> bool {
    choices.iter().any(|s| {
        line == *s
            || line
                .strip_prefix(s)
                .is_some_and(|tail| tail.starts_with([' ', ',', '.']))
    })
}

impl Decision {
    fn from_issue(text: &str) -> Option<Self> {
        let w = terms(text);
        if any(
            &w,
            &[
                "invitations",
                "invites",
                "invite",
                "invited",
                "admits",
                "admission",
                "admissions",
                "attendance",
                "attend",
                "guest",
                "guests",
                "guestlist",
                "attends",
            ],
        ) {
            Some(Self::Invite)
        } else if any(
            &w,
            &[
                "release",
                "releases",
                "released",
                "distribution",
                "publication",
                "publish",
                "published",
                "publishes",
            ],
        ) {
            Some(Self::Release)
        } else if any(
            &w,
            &[
                "accounts",
                "testimony",
                "testimonies",
                "endorsement",
                "endorse",
                "endorses",
                "accepted",
                "accepts",
                "credited",
                "accept",
                "credit",
            ],
        ) {
            Some(Self::Endorse)
        } else {
            None
        }
    }

    fn subject(self) -> &'static str {
        match self {
            Self::Invite => "invitation",
            Self::Release => "release",
            Self::Endorse => "account",
        }
    }
}

fn matches_issue(input: &[String], issue: &str) -> bool {
    let known = terms(issue);
    known.iter().any(|w| {
        w.len() > 2
            && ![
                "the", "for", "and", "who", "how", "may", "can", "our", "into", "gets", "whether",
                "which", "their", "controls", "only", "has", "last", "final", "say", "about",
                "will", "holds", "has", "with",
            ]
            .contains(&w.as_str())
            && input.iter().any(|a| noun_key(a) == noun_key(w))
    })
}

struct Authority {
    id: String,
    name: String,
    issue: String,
    decision: Decision,
    stake: Option<String>,
}

fn mandate(sentence: &str, name: &str) -> Option<(String, Decision)> {
    let w = terms(sentence);
    let n = terms(name);
    let after = w.strip_prefix(n.as_slice())?;
    let start = [
        &["has", "the", "final", "say", "on"][..],
        &["has", "final", "say", "on"],
        &["is", "responsible", "for"],
        &["has", "authority", "over"],
        &["has", "authority", "to"],
        &["is", "in", "charge", "of"],
        &["alone", "decides"],
        &["decides"],
        &["controls"],
        &["approves"],
        &["manages"],
        &["oversees"],
        &["can", "authorize"],
        &["authorizes"],
        &["issues"],
    ]
    .into_iter()
    .find_map(|prefix| {
        (after.len() > prefix.len() && after.iter().zip(prefix).all(|(a, b)| a == b))
            .then_some(prefix.len())
    })?;
    let issue = after[start..].join(" ");
    Some((issue.clone(), Decision::from_issue(&issue)?))
}

fn authorities(engine: &Engine, speaker: &str, audience: &BTreeSet<String>) -> Vec<Authority> {
    let Some(origin) = engine.seed.initial_world.as_ref() else {
        return vec![];
    };
    let Some(prefix) = engine.seed.id.strip_prefix("world-") else {
        return vec![];
    };
    let player = &engine.seed.player;
    let Ok(known) = engine.observed_facts(player, &engine.scope, engine.revision()) else {
        return vec![];
    };
    let observers = audience
        .iter()
        .map(String::as_str)
        .chain([speaker])
        .collect::<BTreeSet<_>>();
    let simultaneous = observers
        .iter()
        .filter_map(|who| {
            engine
                .observed_facts(who, &engine.scope, engine.revision())
                .ok()
        })
        .collect::<Vec<_>>();
    if simultaneous.len() != observers.len() {
        return vec![];
    }
    let shared = known.iter().filter(|(id, f)| {
        simultaneous.iter().all(|seen| {
            seen.get(*id)
                .is_some_and(|w| w.proposition == f.proposition)
        })
    });
    let sentences = shared
        .flat_map(|(_, fact)| fact.proposition.split(['.', '!', '?', ';', ':', '\n']))
        .collect::<Vec<_>>();
    let mut out = vec![];
    for (i, p) in origin.accepted.characters.iter().enumerate() {
        let id = format!("a-{prefix}-{}", i + 1);
        if let Some((issue, decision)) = sentences.iter().find_map(|s| mandate(s, &p.name)) {
            let agenda = origin
                .creator_rules
                .as_ref()
                .and_then(|r| r.speaker_agendas.as_ref())
                .and_then(|a| a.get(i));
            out.push(Authority {
                id,
                name: p.name.clone(),
                issue,
                decision,
                stake: agenda
                    .and_then(|a| a.want.as_ref().or(a.stakes.as_ref()))
                    .cloned(),
            });
        }
    }
    out
}

fn seen<'a>(
    e: &'a Engine,
    speaker: &'a str,
    audience: &'a BTreeSet<String>,
) -> impl Iterator<Item = (&'a CreatorGameplayEffect, &'a Accord)> {
    handoff::witnessed(e, speaker, audience)
        .flat_map(|fx| fx.gameplay.iter().rev())
        .filter_map(|g| Some((g, g.accord.as_ref()?)))
}

fn guest(engine: &Engine, input: &[String], owner: &str) -> Option<String> {
    let origin = engine.seed.initial_world.as_ref()?;
    let mut matches = origin
        .accepted
        .characters
        .iter()
        .filter(|p| p.known_by.contains(&0) && p.name != owner && named(input, &p.name));
    let first = matches.next()?;
    matches.next().is_none().then(|| first.name.clone())
}

fn topic(input: &[String], decision: Decision, issue: &str) -> bool {
    matches_issue(input, issue)
        || match decision {
            Decision::Invite => any(
                input,
                &[
                    "invite",
                    "inviting",
                    "admit",
                    "invitation",
                    "invited",
                    "invites",
                    "admission",
                    "seat",
                    "guest",
                    "guests",
                    "join",
                    "joining",
                    "attend",
                    "welcome",
                ],
            ),
            Decision::Release => any(
                input,
                &[
                    "release",
                    "releasing",
                    "released",
                    "publish",
                    "publishing",
                    "distribute",
                    "distribution",
                ],
            ),
            Decision::Endorse => any(
                input,
                &[
                    "account",
                    "endorse",
                    "testimony",
                    "endorsement",
                    "accept",
                    "credit",
                ],
            ),
        }
}

// A request to remember an exercised permission can use its ordinary present
// verb after "did". Require a past question before interpreting it as a receipt.
fn asks_decision_result(input: &[String], decision: Decision) -> bool {
    if prospective(input) || any(input, &["might", "should", "suppose"]) {
        return false;
    }
    let past = any(input, &["did", "was", "were", "had", "already", "earlier"])
        || input
            .first()
            .is_some_and(|w| matches!(w.as_str(), "has" | "have"));
    match decision {
        Decision::Invite => {
            let place = any(
                input,
                &["place", "seat", "spot", "invitation", "guest", "guests"],
            );
            (past && any(input, &["invite", "admit"]))
                || (place
                    && (any(input, &["reserved", "saved", "held", "issued"])
                        || past && any(input, &["reserve", "save", "hold", "issue"])))
        }
        Decision::Release => {
            past && any(
                input,
                &[
                    "release",
                    "released",
                    "publish",
                    "published",
                    "distribute",
                    "distributed",
                ],
            )
        }
        Decision::Endorse => {
            past && (any(input, &["endorse", "endorsed", "credit", "credited"])
                || has(input, "accept") && any(input, &["account", "testimony"]))
        }
    }
}

fn safeguard(input: &[String], line: &str) -> Option<Safeguard> {
    if any(
        input,
        &[
            "anonymity",
            "anonymous",
            "anonymously",
            "privately",
            "private",
            "confidential",
            "confidentiality",
            "pseudonym",
            "pseudonyms",
            "unnamed",
            "unlisted",
            "discreet",
            "initials",
            "offstage",
            "discretion",
            "uncredited",
        ],
    ) || [
        "without naming",
        "without a name",
        "without names",
        "off the record",
        "off the list",
        "between us",
        "no name",
        "omit the name",
        "omit her name",
        "omit his name",
        "don't name",
        "keep the name",
        "out of print",
        "off the notice",
        "leave out",
        "unnamed",
    ]
    .iter()
    .any(|s| line.contains(s))
    {
        Some(Safeguard::Discretion)
    } else if any(
        input,
        &[
            "witness",
            "witnesses",
            "witnessed",
            "countersign",
            "check",
            "reviewer",
            "supervision",
            "supervised",
            "verify",
            "countersignature",
            "observer",
            "corroborate",
            "corroboration",
        ],
    ) {
        Some(Safeguard::Witness)
    } else if any(
        input,
        &[
            "credit",
            "credited",
            "attribution",
            "public",
            "publicly",
            "byline",
            "signature",
            "named",
            "signed",
            "openly",
            "recorded",
            "acknowledgement",
            "acknowledgment",
        ],
    ) {
        Some(Safeguard::Credit)
    } else {
        None
    }
}

// A prospective witness is a condition of the offer, not evidence that
// anyone already checked the account.
fn proposed_review(input: &[String]) -> bool {
    let other_reader = input.windows(2).any(|p| {
        ["second", "another", "independent", "separate", "additional"].contains(&p[0].as_str())
            && [
                "reader",
                "reviewer",
                "witness",
                "observer",
                "signature",
                "pair",
                "opinion",
            ]
            .contains(&p[1].as_str())
    });
    let check = any(
        input,
        &[
            "checks",
            "checked",
            "checking",
            "review",
            "reviews",
            "reviewed",
            "reviewing",
            "corroborates",
            "verified",
            "verifies",
            "verifying",
            "countersigned",
        ],
    );
    let participant = any(
        input,
        &[
            "reader",
            "reviewer",
            "witness",
            "observer",
            "jointly",
            "independently",
            "together",
            "someone",
        ],
    );
    other_reader || check && participant
}

fn prospective(input: &[String]) -> bool {
    let stance = input.windows(2).any(|p| {
        matches!(
            (p[0].as_str(), p[1].as_str()),
            ("what", "if")
                | ("what", "about")
                | ("how", "about")
                | ("what", "would")
                | ("what", "could")
                | ("could", "we")
                | ("would", "you")
                | ("could", "you")
                | ("should", "we")
        )
    });
    let recalls = input.windows(2).any(|p| {
        matches!(
            (p[0].as_str(), p[1].as_str()),
            ("did", "you")
                | ("did", "we")
                | ("who", "was")
                | ("was", "there")
                | ("you", "remember")
                | ("you", "recall")
        )
    });
    !recalls
        && (stance
            || any(
                input,
                &[
                    "if",
                    "suppose",
                    "supposing",
                    "assuming",
                    "unless",
                    "provided",
                    "perhaps",
                ],
            ))
}

fn readback(text: &str, decision: Decision, recipe: CreatorRecipe) -> String {
    let terms = offered_terms(text);
    if recipe.new_group_reading() {
        let lower = terms.to_ascii_lowercase();
        for (n, _) in lower.match_indices(" and ") {
            let before = self::terms(&terms[..n]);
            let after = &terms[n + 5..];
            let w = self::terms(after);
            if Decision::from_issue(&terms[..n]) == Some(decision)
                && !before.is_empty()
                && (proposed_review(&w) || safeguard(&w, &after.to_ascii_lowercase()).is_some())
            {
                return after.to_owned();
            }
        }
    }
    terms
}

fn voiced_motive(raw: &str) -> String {
    let clean = raw.trim().trim_end_matches(['.', '!', '?']);
    let mut pieces = clean.split_whitespace();
    let Some(first) = pieces.next() else {
        return String::new();
    };
    let base = first.to_ascii_lowercase();
    if matches!(
        base.as_str(),
        "invite"
            | "tell"
            | "preserve"
            | "keep"
            | "find"
            | "have"
            | "get"
            | "protect"
            | "hear"
            | "record"
            | "recognize"
            | "hold"
            | "secure"
            | "establish"
            | "avoid"
            | "save"
            | "make"
            | "reach"
            | "offer"
            | "see"
            | "bring"
            | "ensure"
            | "leave"
            | "verify"
            | "share"
            | "decide"
            | "be"
            | "account"
            | "honor"
            | "give"
            | "learn"
            | "know"
            | "prevent"
            | "support"
    ) {
        let tail = pieces
            .collect::<Vec<_>>()
            .join(" ")
            .replace("her own", "my own")
            .replace("his own", "my own")
            .replace("their own part", "my own part");
        return format!(" I want to {}.", format!("{base} {tail}").trim_end());
    }
    format!(" {clean}.")
}

/// The transcript keeps the entire original turn. An obligation carries the
/// offered condition, without attributing the authority's part to the player.
fn offered_terms(text: &str) -> String {
    let raw = text.trim().trim_end_matches(['?', '!', '.']).trim();
    let lower = raw.to_ascii_lowercase();
    for join in [
        " on condition that ",
        " on the understanding that ",
        " provided that ",
        " as long as ",
        " so long as ",
        " provided ",
        " if ",
    ] {
        if let Some(offset) = lower.find(join) {
            let condition = raw[offset + join.len()..].trim();
            if !condition.is_empty() {
                return condition.to_owned();
            }
        }
    }
    if let Some(clause) = lower.strip_prefix("if ") {
        if let Some(index) = clause.find(',') {
            return raw[3..3 + index].trim().to_owned();
        }
    }
    let first = lower.trim_start_matches(
        ["what if ", "how about ", "what about "]
            .into_iter()
            .find(|p| lower.starts_with(p))
            .unwrap_or("\0"),
    );
    if first.len() < lower.len() {
        return raw[raw.len() - first.len()..].trim().to_owned();
    }
    raw.to_owned()
}

fn punctuated_quote(text: &str) -> String {
    let text = text.trim();
    if text.ends_with(['.', '!', '?']) {
        format!("“{text}”")
    } else {
        format!("“{text}.”")
    }
}

fn promise(line: &str) -> bool {
    begins(
        line,
        &[
            "i promise",
            "i give you my word",
            "i'll",
            "i will",
            "we'll",
            "we will",
            "i guarantee",
            "i undertake",
            "i agree to",
            "i commit to",
        ],
    )
}

/// A condition about *protecting* someone's identity is different from
/// offering to disclose it without that person's permission.
fn unauthorized_disclosure(line: &str) -> bool {
    let ws = terms(line);
    if !any(
        &ws,
        &[
            "names",
            "name",
            "identities",
            "identity",
            "sources",
            "source",
        ],
    ) {
        return false;
    }
    let unapproved = ws.iter().enumerate().any(|(i, word)| {
        word == "without"
            && ws[i + 1..].iter().take(4).any(|w| {
                matches!(
                    w.as_str(),
                    "asking" | "permission" | "approval" | "consent" | "telling"
                )
            })
    }) || line.contains("against their wishes")
        || line.contains("whether they agree");
    if !unapproved {
        return false;
    }
    ws.iter().enumerate().any(|(i, word)| {
        let shares = matches!(
            word.as_str(),
            "give"
                | "gave"
                | "giving"
                | "share"
                | "shared"
                | "sharing"
                | "publish"
                | "publishing"
                | "print"
                | "printed"
                | "printing"
                | "disclose"
                | "disclosed"
                | "announce"
                | "reveal"
                | "identify"
                | "list"
                | "read"
                | "send"
                | "sent"
                | "hand"
                | "broadcast"
        );
        shares
            && !ws[i.saturating_sub(5)..i]
                .iter()
                .any(|w| matches!(w.as_str(), "never" | "not" | "t" | "avoid" | "without"))
    })
}

fn accept(line: &str) -> bool {
    let line = line.trim_end_matches(['.', '!']).trim();
    [
        "yes",
        "agreed",
        "deal",
        "i agree",
        "i accept",
        "you have my word",
        "i promise",
        "that's fair",
        "that works",
        "we have a deal",
        "it's a deal",
        "go ahead",
        "please do",
        "let's do it",
        "let's do that",
        "let's go with that",
        "you can count on me",
        "those terms work",
        "count me in",
    ]
    .contains(&line)
        || begins(
            line,
            &[
                "i accept those terms",
                "i agree to those terms",
                "yes, i agree",
                "yes, agreed",
                "yes, go ahead",
                "i'll honor those terms",
                "we have an agreement",
            ],
        )
}

fn declines(line: &str) -> bool {
    begins(
        line,
        &[
            "i decline",
            "i refuse",
            "i won't agree",
            "no deal",
            "i walk away",
            "i won't promise",
            "i'm walking away",
            "let's leave it",
            "i withdraw",
            "no thanks",
            "no, thanks",
            "forget it",
            "let's drop it",
            "i'd rather not",
        ],
    )
}

fn emit(
    turn: &mut GameplayTurn,
    source: u64,
    kind: CreatorGameplayKind,
    title: &str,
    reply: String,
    record: Accord,
    agreement: Option<u64>,
) {
    turn.record(kind, title, &reply, source, agreement);
    let fx = turn.effects.last_mut().expect("recorded social exchange");
    if record.basis != source
        && matches!(
            record.kind,
            Stage::Recalled | Stage::Returned | Stage::Settled
        )
    {
        fx.conduct = Some(conduct::Conduct {
            kind: conduct::ConductKind::AccountRecalled,
            observer: record.authority.clone(),
            basis: record.basis,
            goal: None,
            account: None,
        });
    }
    fx.accord = Some(record);
    turn.reply = Some(reply);
}

fn outcome(a: &Accord) -> String {
    match (a.decision, a.guest.as_deref()) {
        (Decision::Invite, Some(guest)) => {
            format!("I reserve a place for {guest} and issue the invitation.")
        }
        (Decision::Release, _) => format!(
            "I authorize the release under our agreement about {}.",
            a.issue
        ),
        (Decision::Endorse, Some(guest)) => {
            format!("I'll accept {guest}'s account on those terms. I'm entering my decision now.")
        }
        (Decision::Endorse, None) => {
            "I accept the account on those terms. I'm entering my decision now.".into()
        }
        (Decision::Invite, None) => unreachable!("an invitation needs a guest"),
    }
}

pub(super) fn conversation(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let line = text.trim().to_lowercase().replace('’', "'");
    if line.starts_with(['"', '“', '(']) {
        return None;
    }
    if let Some(turn) = later_choice(engine, speaker, audience, &line, text, source, recipe) {
        return Some(turn);
    }
    let input = terms(&line);
    let mandates = authorities(engine, speaker, audience);
    let question = text.trim_end().ends_with('?');
    let past_decision =
        |decision| recipe.directed_scene() && question && asks_decision_result(&input, decision);
    let mut relevant = mandates.iter().filter(|m| {
        topic(&input, m.decision, &m.issue)
            || past_decision(m.decision)
            || recipe.scene_continuation()
                && !question
                && testimony::past_form(&input, m.decision)
                && testimony::attributed(&line, m, true)
    });
    let named_issue = relevant.next();
    if relevant.next().is_some() {
        return None;
    }
    let active = seen(engine, speaker, audience).find(|(_, r)| {
        r.authority == speaker
            && matches!(
                r.kind,
                Stage::Discussed | Stage::Offered | Stage::Settled | Stage::Withdrawn
            )
    });
    let open = active.filter(|(_, r)| matches!(r.kind, Stage::Discussed | Stage::Offered));
    let last_contact=engine.records.iter().rev().filter_map(CanonicalRecord::receipt).next()
        .is_some_and(|receipt|receipt.events().iter().any(|e|matches!(e.outcome(),Effect::CreatorDialogue(fx) if open.is_some_and(|(g,_)| g.source==fx.source))));
    let guarded = safeguard(&input, &line);
    let guarded = if recipe.new_group_reading()
        && guarded != Some(Safeguard::Discretion)
        && proposed_review(&input)
    {
        Some(Safeguard::Witness)
    } else {
        guarded
    };
    let references_offer = any(
        &input,
        &[
            "terms",
            "offer",
            "bargain",
            "conditions",
            "arrangement",
            "invitation",
            "proposal",
        ],
    ) && any(
        &input,
        &[
            "accept", "agreed", "agree", "agrees", "commit", "word", "honor", "honour", "decline",
            "withdraw",
        ],
    );
    let reading_result = named_issue.is_some_and(|m| past_decision(m.decision));
    let asks_confirmation =
        recipe.open_episode() && testimony::asks_for_confirmation(&input, question);
    let attributed = recipe.open_episode()
        && !question
        && named_issue
            .is_some_and(|m| testimony::attributed(&line, m, recipe.scene_continuation()));
    if has(&input, "or")
        && !reading_result
        && !attributed
        && !asks_confirmation
        && (open.is_some() || named_issue.is_some())
    {
        // The player is weighing terms. Neither party has chosen one.
        let mut turn = GameplayTurn::recall(text, recipe);
        turn.reply = Some(
            "We can discuss either arrangement. Which part would you like me to consider first?"
                .into(),
        );
        return Some(turn);
    }
    let negotiating = open.is_some()
        && (guarded.is_some()
            || promise(&line)
            || begins(
                &line,
                &[
                    "what if",
                    "how about",
                    "on condition",
                    "provided",
                    "suppose",
                    "instead",
                    "only if",
                    "we could",
                    "what about",
                    "on those terms",
                ],
            ));
    let answer = (last_contact || references_offer)
        && (accept(&line)
            || declines(&line)
            || ["no", "not now", "let's not", "i'll pass"]
                .contains(&line.trim_end_matches(['.', '!']))
            || references_offer
            || guest(engine, &input, &engine.state.actors.get(speaker)?.name).is_some());
    let asks_history = reading_result
        || question
            && !(recipe.new_group_reading() && prospective(&input))
            && any(
                &input,
                &[
                    "witness",
                    "witnessed",
                    "hear",
                    "heard",
                    "remember",
                    "recall",
                    "told",
                    "account",
                    "agreed",
                    "invited",
                    "issued",
                    "authorized",
                    "accepted",
                    "promised",
                    "promises",
                    "released",
                ],
            )
            && (any(
                &input,
                &[
                    "who", "what", "was", "were", "did", "actually", "really", "yourself",
                ],
            ) || has(&input, "remember"));
    let mandate = named_issue
        .or_else(|| {
            (negotiating
                || answer
                || asks_history && last_contact
                || last_contact
                    && question
                    && any(
                        &input,
                        &["why", "need", "terms", "convince", "worry", "worries"],
                    ))
            .then(|| mandates.iter().find(|m| m.id == speaker))
            .flatten()
        })
        .or_else(|| {
            (mandates.len() == 1
                && question
                && (guest(engine, &input, &mandates[0].name).is_some()
                    && (guarded.is_some() || has(&input, "permission"))
                    || any(
                        &input,
                        &[
                            "need",
                            "want",
                            "worry",
                            "afraid",
                            "fear",
                            "authority",
                            "convince",
                            "stakes",
                            "agree",
                            "object",
                            "worries",
                            "objection",
                        ],
                    ))
                && !any(&input, &["loan", "tool", "borrow", "repair"]))
            .then(|| mandates.first())
            .flatten()
        })?;
    let mut turn = GameplayTurn::recall(text, recipe);
    let reporting = begins(
        &line,
        &[
            "i tell you",
            "i tell",
            "i heard",
            "i was told",
            "i heard that",
            "i report",
            "i pass on",
            "let me tell you",
            "my understanding is",
            "word is",
            "here's what happened",
            "here's what i heard",
            "just so you know",
        ],
    );
    let record = Accord {
        kind: Stage::Discussed,
        decision: mandate.decision,
        authority: mandate.id.clone(),
        issue: mandate.issue.clone(),
        guest: None,
        terms: None,
        safeguard: None,
        basis: source,
    };
    if (reporting || attributed) && !question && named_issue.is_some() {
        let mut report = record;
        report.kind = Stage::Reported;
        if recipe.open_episode() {
            report.guest = guest(engine, &input, &mandate.name).or_else(|| {
                (mandate.decision == Decision::Invite
                    && has(&input, "you")
                    && speaker != mandate.id)
                    .then(|| engine.state.actors.get(speaker).map(|a| a.name.clone()))
                    .flatten()
            });
        }
        report.terms = Some(text.to_owned());
        emit(
            &mut turn,
            source,
            CreatorGameplayKind::Shared,
            "Secondhand account heard",
            format!(
                "That's your account. I'll remember what you told me. {}",
                punctuated_quote(text)
            ),
            report,
            None,
        );
        return Some(turn);
    }

    if asks_confirmation && named_issue.is_some() {
        testimony::confirmation(
            engine, speaker, audience, mandate, source, &input, &mut turn, &record,
        );
        return Some(turn);
    }
    if asks_history && named_issue.is_some() {
        let subject = guest(engine, &input, &mandate.name);
        let relevant_record = |r: &Accord| {
            r.authority == mandate.id
                && (!recipe.directed_scene()
                    || r.decision == mandate.decision
                        && r.issue == mandate.issue
                        && subject.as_ref().is_none_or(|person| {
                            if r.kind == Stage::Reported {
                                (recipe.open_episode() && r.guest.as_ref() == Some(person))
                                    || r.terms
                                        .as_ref()
                                        .is_some_and(|line| named(&terms(line), person))
                            } else {
                                r.guest.as_ref() == Some(person)
                            }
                        }))
        };
        let decision = seen(engine, speaker, audience).find(|(_, r)| {
            relevant_record(r) && matches!(r.kind, Stage::Settled | Stage::Withdrawn)
        });
        let report = seen(engine, speaker, audience)
            .find(|(_, r)| relevant_record(r) && r.kind == Stage::Reported);
        let history = if let Some((g, a)) = decision {
            let heard = if a.kind == Stage::Settled {
                let decider = if a.authority == speaker {
                    "I".to_string()
                } else {
                    mandate.name.clone()
                };
                let decision = match (a.decision, a.guest.as_deref()) {
                    (Decision::Invite, Some(guest)) => format!("issued {guest} an invitation"),
                    (Decision::Release, _) => "authorized the release".into(),
                    _ => "accepted the account".into(),
                };
                format!(
                    "{decider} {decision}. I heard the terms myself: “{}”",
                    a.terms.as_deref().unwrap_or("")
                )
            } else {
                "I heard the offer withdrawn. It didn't become an agreement.".into()
            };
            Some((g.source, heard))
        } else {
            report.map(|(g, r)| {
                (
                    g.source,
                    format!(
                        "I didn't witness that decision. Here's what you told me. {}",
                        punctuated_quote(r.terms.as_deref().unwrap_or(""))
                    ),
                )
            })
        };
        if let Some((basis, reply)) = history {
            let mut recalled = record;
            recalled.kind = Stage::Recalled;
            recalled.basis = basis;
            emit(
                &mut turn,
                source,
                CreatorGameplayKind::Lead,
                "Earlier decision recalled",
                reply,
                recalled,
                None,
            );
            return Some(turn);
        }
        if !has(&input, "would") && !has(&input, "could") && !has(&input, "should") {
            turn.reply = Some(format!(
                "I haven't heard an agreement about {} that I can speak to here.",
                mandate.issue
            ));
            return Some(turn);
        }
    }
    if speaker != mandate.id {
        if !(question
            || named_issue.is_some()
                && (negotiating || begins(&line, &["please", "i propose", "i'd like", "what if"])))
        {
            return None;
        }
        let origin = engine.seed.initial_world.as_ref()?;
        let prefix = engine.seed.id.strip_prefix("world-")?;
        let i = origin
            .accepted
            .characters
            .iter()
            .enumerate()
            .position(|(i, _)| speaker == format!("a-{prefix}-{}", i + 1))?;
        let agenda = origin
            .creator_rules
            .as_ref()
            .and_then(|r| r.speaker_agendas.as_ref())
            .and_then(|a| a.get(i));
        let motive = agenda
            .and_then(|a| a.want.as_deref().or(a.stakes.as_deref()))
            .map(voiced_motive)
            .unwrap_or_default();
        turn.reply = Some(format!(
            "{} decides about {}.{} What terms would you put to them?",
            mandate.name, mandate.issue, motive
        ));
        return Some(turn);
    }
    if open.is_some()
        && (declines(&line)
            || ["no", "not now", "let's not", "i'll pass"]
                .contains(&line.trim_end_matches(['.', '!'])))
        && !question
    {
        let (g, old) = open?;
        let mut withdrawn = old.clone();
        withdrawn.kind = Stage::Withdrawn;
        withdrawn.basis = g.source;
        emit(
            &mut turn,
            source,
            CreatorGameplayKind::Declined,
            "Offer withdrawn",
            "All right. I'll leave it open. Nobody has given their word.".into(),
            withdrawn,
            None,
        );
        return Some(turn);
    }
    // A goal change or an unrelated question must go through ordinary Send.
    // A topic noun alone never authorizes a social decision.
    if begins(
        &line,
        &[
            "my next goal",
            "my goal",
            "i want to work on",
            "let's move on",
            "i want to change goals",
        ],
    ) {
        return None;
    }
    let prior = open.map(|(_, r)| r).filter(|r| r.authority == mandate.id);
    let proposed_guest = guest(engine, &input, &mandate.name);
    let specific_guest = proposed_guest.or_else(|| prior.and_then(|r| r.guest.clone()));
    let conditional = any(
        &input,
        &[
            "if",
            "unless",
            "instead",
            "maybe",
            "perhaps",
            "provided",
            "suppose",
            "alternatively",
            "but",
            "except",
            "however",
        ],
    );
    let confirm = (last_contact || references_offer)
        && !question
        && !conditional
        && (accept(&line)
            || references_offer
                && begins(
                    &line,
                    &[
                        "i accept the terms",
                        "i accept your offer",
                        "i agree to the terms",
                        "i commit to those conditions",
                        "i'll honor the agreement",
                        "i'll honour the agreement",
                    ],
                )
            || promise(&line)
                && prior.is_some_and(|r| {
                    r.terms.as_deref() == Some(text)
                        || r.safeguard == guarded
                        || guarded.is_none() && any(&input, &["word", "terms", "agreement"])
                }));
    if confirm && prior.is_some_and(|r| r.kind == Stage::Offered) {
        let (g, r) = open?;
        if state.agreements.len() >= 64 {
            turn.reply = Some("I can't record another promise while the register is full.".into());
            return Some(turn);
        }
        let promise = r.terms.as_ref()?;
        let mut settled = r.clone();
        settled.kind = Stage::Settled;
        settled.basis = g.source;
        let desc = format!("{} — {}", r.issue, promise);
        state.agreements.push(CreatorAgreement {
            id: source,
            partner: mandate.name.clone(),
            terms: desc,
            status: CreatorAgreementStatus::Agreed,
            source,
            listener: speaker.into(),
            partner_id: Some(speaker.into()),
            promisor_id: Some(engine.seed.player.clone()),
            action: None,
            reserve: false,
        });
        let reply = format!(
            "Agreed. {} Here's what we're counting on. {}",
            outcome(&settled),
            punctuated_quote(promise)
        );
        emit(
            &mut turn,
            source,
            CreatorGameplayKind::Agreed,
            "Terms accepted",
            reply,
            settled,
            Some(source),
        );
        return Some(turn);
    }
    if active.is_some_and(|(_, a)| a.kind == Stage::Settled)
        && specific_guest.is_none()
        && named_issue.is_some()
    {
        return None;
    }
    let is_proposal = guarded.is_some()
        || conditional
        || promise(&line)
        || any(
            &input,
            &[
                "invite", "admit", "reserve", "offer", "bargain", "propose", "welcome", "release",
                "endorse",
            ],
        );
    let is_request = question
        && any(
            &input,
            &[
                "what", "why", "who", "which", "how", "where", "when", "could", "can", "would",
                "need", "want", "worry", "matter",
            ],
        );
    if !is_proposal && !is_request && !answer {
        return None;
    }
    let mut next = prior.cloned().unwrap_or(record);
    next.guest = specific_guest;
    let exposes_identity = any(
        &input,
        &[
            "publish",
            "print",
            "disclose",
            "announce",
            "reveal",
            "identify",
            "name",
            "list",
            "broadcast",
        ],
    ) && any(
        &input,
        &[
            "name",
            "names",
            "identity",
            "identities",
            "sources",
            "source",
        ],
    );
    let without_consent = [
        "without asking",
        "without permission",
        "without consent",
        "against their wishes",
        "whether they agree",
        "without telling",
    ]
    .iter()
    .any(|s| line.contains(s));
    let refuses = if recipe.consent_terms() {
        unauthorized_disclosure(&line)
    } else {
        exposes_identity && without_consent
    };
    if refuses {
        next.kind = Stage::Discussed;
        next.terms = None;
        next.safeguard = None;
        emit(&mut turn,source,CreatorGameplayKind::Proposed,"Consent still needed",format!("I can authorize the {}. I can't give permission to identify someone else against their wishes. Could we check the account another way, or ask them first?",mandate.decision.subject()),next,None);
        return Some(turn);
    }
    if next.decision == Decision::Invite && next.guest.is_none() {
        let motive = mandate
            .stake
            .as_deref()
            .map(voiced_motive)
            .unwrap_or_default();
        if guarded.is_some() || conditional && is_proposal {
            next.terms = Some(readback(text, next.decision, recipe));
            next.safeguard = guarded.or(Some(Safeguard::Other));
        }
        emit(
            &mut turn,
            source,
            CreatorGameplayKind::Proposed,
            "Decision still open",
            format!("The invitation is mine to issue.{motive} Whose place are we discussing?"),
            next,
            None,
        );
        return Some(turn);
    }
    let guest_label = next.guest.as_deref().unwrap_or("the person concerned");
    if !question
        || !any(&input, &["why", "who", "when", "where", "what", "how"])
        || conditional
        || begins(&line, &["how about", "what about"])
    {
        if guarded.is_some() || conditional && is_proposal || promise(&line) {
            next.terms = Some(readback(text, next.decision, recipe));
            next.safeguard = guarded.or(Some(Safeguard::Other));
        }
    }
    let (title, reply) = if let Some(ref condition) = next.terms {
        next.kind = Stage::Offered;
        ("Terms on the table", format!("I could authorize the {} with this condition. {} Can you stand by that, or would you change it?",mandate.decision.subject(),punctuated_quote(condition)))
    } else {
        next.kind = Stage::Discussed;
        let stake = mandate
            .stake
            .as_deref()
            .map(voiced_motive)
            .unwrap_or_default();
        ("Conditions requested",format!("I haven't authorized anything for {guest_label} yet.{stake} What could you offer to make that workable?"))
    };
    emit(
        &mut turn,
        source,
        CreatorGameplayKind::Proposed,
        title,
        reply,
        next,
        None,
    );
    Some(turn)
}

fn later_choice(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    line: &str,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    if text.trim_end().ends_with('?') || (!accept(line) && !declines(line)) {
        return None;
    }
    let (previous, a) = seen(engine, speaker, audience).find(|(_, r)| {
        r.authority == speaker
            && matches!(r.kind, Stage::Returned | Stage::Delegated | Stage::Passed)
    })?;
    if a.kind != Stage::Returned {
        return None;
    }
    let immediate = engine
        .records
        .iter()
        .rev()
        .filter_map(CanonicalRecord::receipt)
        .next()?
        .events()
        .iter()
        .any(|e| matches!(e.outcome(),Effect::CreatorDialogue(fx) if fx.source==previous.source));
    if !immediate {
        return None;
    }
    let mut turn = GameplayTurn::recall(text, recipe);
    let mut role = a.clone();
    role.basis = previous.source;
    let (kind, title, reply) = if declines(line) {
        role.kind = Stage::Passed;
        (
            CreatorGameplayKind::Declined,
            "Role passed",
            "Fair enough. I'll handle this decision myself.",
        )
    } else {
        role.kind = Stage::Delegated;
        (CreatorGameplayKind::Agreed,"Role assigned",match a.safeguard {
            Some(Safeguard::Discretion)=>"You have the private approach. Bring me the answer, and leave personal details with the person who gave them.",
            Some(Safeguard::Witness)=>"Then we'll take the account together. I'll be your second reader and put my own name beside what I witness.",
            Some(Safeguard::Credit)=>"You can present the account. I'll give you the floor to ask how each person wants their contribution credited.",
            _=>"Then sit in on the decision with me. I'll give you the floor before I decide.",
        })
    };
    emit(&mut turn, source, kind, title, reply.into(), role, None);
    Some(turn)
}

/// Initiatives attach to a later relevant job. An unrelated task alone never
/// upgrades general trust or grants access to other people's confidences.
pub(super) fn initiative(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) {
    let new_goal = turn
        .effects
        .iter()
        .find(|g| g.kind == CreatorGameplayKind::GoalStarted)
        .map(|g| g.detail.as_str());
    let spoken = terms(text);
    let greet = begins(
        &text.trim().to_lowercase(),
        &[
            "hello",
            "we're back",
            "we are back",
            "back together",
            "here we are",
            "good to see",
            "let's reconvene",
        ],
    );
    let reunion = !text.trim_end().ends_with('?')
        && any(
            &spoken,
            &[
                "back",
                "next",
                "tomorrow",
                "again",
                "reconvene",
                "reconvened",
                "reopened",
                "reopening",
                "another",
                "rejoin",
                "return",
                "returned",
            ],
        );
    if new_goal.is_none() && !((greet || reunion) && turn.effects.is_empty()) {
        return;
    }
    let context = new_goal
        .or_else(|| {
            greet
                .then(|| {
                    engine
                        .state
                        .creator
                        .as_ref()?
                        .goal
                        .as_ref()
                        .map(|g| g.title.as_str())
                })
                .flatten()
        })
        .unwrap_or(text);
    let words = terms(context);
    let private = BTreeSet::from([speaker.to_owned()]);
    let mut prior = seen(engine, speaker, &private);
    let Some((g, last)) = prior.find(|(_, a)| {
        a.authority == speaker
            && matches!(
                a.kind,
                Stage::Settled
                    | Stage::Withdrawn
                    | Stage::Returned
                    | Stage::Delegated
                    | Stage::Passed
            )
            && topic(&words, a.decision, &a.issue)
    }) else {
        return;
    };
    if !matches!(last.kind, Stage::Settled | Stage::Withdrawn) {
        return;
    }
    let mut after = engine
        .records
        .iter()
        .rev()
        .filter_map(CanonicalRecord::receipt)
        .flat_map(|r| r.events().iter().rev())
        .filter(|e| e.sequence() > g.source && e.witnesses().contains(&engine.seed.player))
        .filter_map(|e| match e.outcome() {
            Effect::CreatorDialogue(d) => Some(d),
            _ => None,
        });
    if !after.any(|d| {
        d.gameplay.iter().any(|fx| {
            matches!(
                fx.kind,
                CreatorGameplayKind::GoalStarted
                    | CreatorGameplayKind::GoalCompleted
                    | CreatorGameplayKind::Performed
            ) && !topic(&terms(&fx.detail), last.decision, &last.issue)
        })
    }) {
        return;
    }
    let everyone_knows =
        seen(engine, speaker, audience).any(|(earlier, _)| earlier.source == g.source);
    let (basis, offer) = if last.kind == Stage::Withdrawn {
        (
            "You left the last decision open.",
            "I'll keep the chair for now. You can sit in with me if you want a say in this one.",
        )
    } else {
        match last.safeguard {
        Some(Safeguard::Discretion)=>("We agreed to keep identifying details out of the public record.","I'd like you to approach the next person privately. Just bring back their answer. Would you take that part?"),
        Some(Safeguard::Witness)=>("You made room for someone to check the last decision.","I'd like to sit beside you as a second reader this time. Shall we take the next account together?"),
        Some(Safeguard::Credit)=>("You made sure the contribution could be credited.","I'd like you to take the floor and ask how people want to be credited this time. Will you do that?"),
        _=>("You gave me specific terms I could work with last time.","Will you sit in on this decision and speak before I close it?"),
    }
    };
    let reason = if everyone_knows {
        match last
            .terms
            .as_deref()
            .filter(|_| last.kind == Stage::Settled)
        {
            Some(terms) => format!(
                "{basis} I remember the condition. {}",
                punctuated_quote(terms)
            ),
            None => basis.into(),
        }
    } else {
        "I remember how we handled the earlier decision.".into()
    };
    // Only the invitation itself is shared with new listeners. The basis
    // remains a link for the player, and the private terms stay behind it.
    let mut a = last.clone();
    a.kind = Stage::Returned;
    a.basis = g.source;
    a.guest = None;
    a.terms = None;
    emit(
        turn,
        source,
        CreatorGameplayKind::Proposed,
        "A part in the next decision",
        format!("{reason} {offer}"),
        a,
        None,
    );
}
