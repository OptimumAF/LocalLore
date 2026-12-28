//! A player can ask permission to carry someone's account. The teller's
//! permission, the player's delivery and the hearer's next decision have
//! separate sources and audiences. A report never changes the observed world.
use super::*;
#[path = "creator_inspection.rs"]
mod inspection;
#[path = "creator_place_offer.rs"]
mod places;
pub use places::PlaceOfferView;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RelayView {
    pub issuer: String,
    pub recipient: String,
    pub subject: String,
    pub report: String,
    pub report_source: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permission: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_task: Option<String>,
    #[serde(skip)]
    task_place: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inspection_part: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delivery: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_offer: Option<PlaceOfferView>,
}
fn has(text: &str, terms: &[&str]) -> bool {
    terms.iter().any(|s| has_name(text, s))
}
fn says(text: &str, terms: &[&str]) -> bool {
    terms.iter().any(|s| text.contains(s))
}
fn query(text: &str) -> bool {
    text.contains('?') || text.starts_with("tell me ")
}
fn permission(text: &str) -> bool {
    has(
        text,
        &[
            "quote", "relay", "repeat", "tell", "pass", "share", "report", "carry", "give", "take",
        ],
    ) && (says(
        text,
        &[
            "may i ",
            "can i ",
            "could i ",
            "would you mind if i ",
            "would you let me ",
            "can we ",
            "may we ",
            "all right if i",
            "okay if i",
            "ok if i",
            "permission to",
            "do you mind if i",
            "all right to",
            "okay to",
            "let me quote",
            "may i quote",
        ],
    ) || query(text)
        && says(
            text,
            &["with your permission", "your permission", "your blessing"],
        ))
}
fn advice(text: &str) -> bool {
    query(text)
        && has(
            text,
            &[
                "say", "tell", "carry", "quote", "share", "pass", "report", "explain", "decision",
                "decide",
            ],
        )
        && says(
            text,
            &[
                "what should",
                "what could",
                "what can",
                "how should",
                "how could",
                "how can",
                "what would",
                "how would",
                "which part",
            ],
        )
}
fn audience_names(e: &Engine, issuer: &str, text: &str) -> Option<String> {
    let mut recipients = e.state.actors.iter().filter(|(id, a)| {
        id.as_str() != issuer && **id != e.seed.player && a.alive && has_name(text, &a.name)
    });
    let first = recipients.next()?.1.name.clone();
    recipients.next().is_none().then_some(first)
}
fn recount(text: &str, relay: &RelayView) -> bool {
    has_name(text, &relay.issuer)
        && !says(
            text,
            &[
                "if i told",
                "if i tell",
                "shall i tell",
                "should i tell",
                "may i tell",
                "would i tell",
                "i might tell",
                "i will tell",
                "i'll tell",
                "i won't tell",
                "didn't tell me",
                "did not tell me",
                "what if",
            ],
        )
        && (has(
            text,
            &[
                "said",
                "says",
                "told",
                "reported",
                "checked",
                "saw",
                "found",
                "witnessed",
                "asked me",
                "sent me",
                "gave me",
                "message",
                "account",
                "report",
                "quote",
                "words",
            ],
        ) || has_name(text, &relay.subject)
            && has(text, &["her hand", "his hand", "their hand"]))
}
fn accepted_limit(text: &str, r: &RelayView) -> bool {
    // An honest retelling can quote the speaker or describe the same bounded
    // observation in the third person. It must not turn a glimpse into a
    // certification of the whole interval or of another event.
    if overstates(text, r) {
        return false;
    }
    let report = normalized(&r.report);
    let quote = has_name(text, &report);
    let item = has_name(text, &r.subject);
    let observed = has(
        text,
        &[
            "checked",
            "check",
            "saw",
            "found",
            "looked",
            "moment",
            "once",
            "when",
            "at that point",
            "at the time",
        ],
    );
    let relation = if r.subject == "post" {
        has(text, &["post", "watch", "station"])
    } else {
        has(text, &["held", "holding", "hand", "hands", "grip"])
    };
    quote || item && observed && relation
}
fn overstates(text: &str, r: &RelayView) -> bool {
    let parts = text
        .split_inclusive(['.', '!', '?', ';'])
        .filter(|sentence| {
            let question = sentence.trim_start().trim_start_matches(['“', '"']);
            // The player can carry an account and ask what somebody else will
            // do about an unrelated, unresolved job in the same message.
            !(sentence.ends_with('?')
                && [
                    "will you ",
                    "would you ",
                    "can you ",
                    "could you ",
                    "how will you ",
                    "what will you ",
                    "are you willing ",
                    "can we ",
                ]
                .iter()
                .any(|start| question.starts_with(start)))
        })
        .flat_map(|p| p.split([',', ';']))
        .flat_map(|p| p.split(" but "))
        .flat_map(|p| p.split(" and "))
        .map(str::trim);
    parts.into_iter().any(|p| {
        if p.is_empty() || (!r.report.is_empty() && normalized(&r.report).contains(p)) {
            return false;
        }
        // Explicitly marking something as unknown is compatible with an account.
        if says(
            p,
            &[
                "that doesn't tell",
                "it doesn't tell",
                "didn't establish",
                "doesn't establish",
                "cannot vouch",
                "don't claim",
                "i won't claim",
                "hasn't established",
                "can't say",
                "cannot say",
                "can't tell",
                "cannot tell",
                "doesn't mean",
                "does not mean",
                "doesn't show",
                "doesn't prove",
                "does not prove",
                "won't say",
                "no proof",
                "no evidence",
                "couldn't say",
                "don't know",
                "doesn't know",
                "couldn't tell",
                "says nothing",
                "didn't say",
                "not saying",
                "can't vouch",
                "not proof",
                "wasn't proof",
                "no guarantee",
                "isn't proof",
            ],
        ) {
            return false;
        }
        (has(p, &["not", "never", "no longer"]) || says(p, &["wasn't", "hadn't", "didn't hold"]))
            && has(
                p,
                &[
                    "holding",
                    "held",
                    "in hand",
                    "in her hand",
                    "in his hand",
                    "in their hand",
                    "stay",
                    "post",
                ],
            )
            || has(
                p,
                &[
                    "never",
                    "always",
                    "throughout",
                    "guarantee",
                    "proves",
                    "proved",
                    "definitely",
                    "everyone",
                    "nobody",
                    "every moment",
                    "whole time",
                    "whole shift",
                    "whole watch",
                    "entire time",
                    "entire shift",
                    "all night",
                    "all day",
                    "all the time",
                    "nothing happened",
                    "stayed quiet",
                    "stayed silent",
                    "rang",
                    "didn't ring",
                    "did not ring",
                    "did not sound",
                    "ready",
                    "finished",
                    "completed",
                    "closed",
                ],
            )
    })
}
fn inspection_target(e: &Engine, speaker: &str, line: &str, confirmed: bool) -> Option<String> {
    let actor = e.state.actors.get(speaker)?;
    // Resolve a promised inspection against the existing scene and what the
    // inspector has actually mentioned to the player. A new noun supplied by
    // a model line alone never creates a physical object.
    let original = normalized(line);
    let text = if confirmed {
        let mut clean = original;
        if clean.contains(['“', '”', '"'])
            || has(
                &clean,
                &[
                    "if", "unless", "might", "maybe", "perhaps", "not", "never", "instead",
                    "rather",
                ],
            )
        {
            return None;
        }
        for modifier in [
            "personally",
            "myself",
            "firsthand",
            "carefully",
            "directly",
            "independently",
        ] {
            clean = clean
                .split_whitespace()
                .filter(|word| word.trim_matches([',', '.']) != modifier)
                .collect::<Vec<_>>()
                .join(" ");
        }
        clean
    } else {
        original
    };
    let at = [
        "i'll check ",
        "i will check ",
        "i'll inspect ",
        "i will inspect ",
        "i'll examine ",
        "i will examine ",
        "i need to check ",
        "i'll look at ",
    ]
    .iter()
    .filter_map(|p| text.find(p).map(|i| i + p.len()))
    .min()?;
    let term = text[at..].split(['.', '?', '!', ',', ';']).next()?;
    let mut pieces = words(term)
        .skip_while(|w| {
            matches!(
                w.as_str(),
                "my" | "the" | "own" | "on" | "our" | "that" | "this" | "a" | "an"
            )
        })
        .take_while(|w| {
            !matches!(
                w.as_str(),
                "to" | "for"
                    | "before"
                    | "after"
                    | "with"
                    | "until"
                    | "and"
                    | "myself"
                    | "here"
                    | "now"
                    | "when"
                    | "again"
                    | "firsthand"
            )
        })
        .collect::<Vec<_>>();
    if pieces.len() > 1 && pieces.last().is_some_and(|w| w == "first") {
        pieces.pop();
    }
    if pieces.is_empty()
        || pieces.len() > 5
        || pieces.iter().any(|w| {
            matches!(
                w.as_str(),
                "if" | "whether"
                    | "your"
                    | "you"
                    | "me"
                    | "this"
                    | "that"
                    | "it"
                    | "them"
                    | "hers"
                    | "his"
                    | "theirs"
                    | "us"
                    | "something"
                    | "time"
            )
        })
    {
        return None;
    }
    let subject = pieces.join(" ");
    let seed_places = e
        .seed
        .initial_world
        .as_ref()?
        .accepted
        .locations
        .iter()
        .enumerate()
        .find(|(i, _)| {
            e.seed
                .id
                .strip_prefix("world-")
                .is_some_and(|key| actor.location == format!("l-{key}-{i}"))
        })?;
    let local = &seed_places.1.description;
    let known = has_name(local, &subject)
        || e.state.claims.iter().any(|claim| {
            claim.speaker == speaker
                && claim.audience.contains(&e.seed.player)
                && has_name(&claim.text, &subject)
        });
    known.then_some(subject)
}
fn begin(text: &str, target: &str) -> bool {
    !says(
        text,
        &[
            "if ",
            "hypothetical",
            "would have",
            "maybe",
            "might",
            "pretend",
            "don't",
            "do not",
            "not yet",
            "later",
            "tomorrow",
            "you said",
            "he said",
            "she said",
            "rather than",
            "instead",
            "stop",
            "cancel",
        ],
    ) && !text.contains(['“', '”', '"'])
        && (has(
            text,
            &[
                "go ahead",
                "please do",
                "start now",
                "over to you",
                "get started",
                "your turn",
                "go for it",
                "take a look",
                "let's see",
                "give it a go",
                "let's do that",
                "check it now",
            ],
        ) || has_name(text, target)
            && has(
                text,
                &["start", "begin", "inspect", "look", "check", "examine"],
            )
            && !says(
                text,
                &[
                    "did you",
                    "what did",
                    "have you",
                    "why",
                    "whether",
                    "tell me",
                    "what would",
                ],
            ))
}
fn decision(text: &str) -> bool {
    has(text, &["you", "your", "we"])
        && (query(text)
            || has(
                text,
                &["choose", "decide", "your call", "up to you", "your choice"],
            ))
        && has(
            text,
            &[
                "choose",
                "decide",
                "trust",
                "rely",
                "use",
                "take",
                "handle",
                "promise",
                "check",
                "do",
                "change",
                "responsibility",
                "own",
                "up to you",
                "your call",
                "your choice",
                "willing",
                "enough",
            ],
        )
}
fn recall(text: &str) -> bool {
    query(text)
        && (says(
            text,
            &[
                "how do you know",
                "who told you",
                "where did you hear",
                "what did i tell",
                "what did you hear",
                "were you there",
                "did you see",
                "did you hear",
                "what do you know",
                "whose account",
                "what did she say",
                "what did he say",
                "what was the report",
                "what did they say",
            ],
        ) || has(
            text,
            &["firsthand", "secondhand", "source", "personally", "witness"],
        ))
}

impl Engine {
    pub fn relay_conversation(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<WorkDivisionView> {
        self.relay_conversation_version(
            speaker,
            audience,
            draft,
            CreatorRecipe::for_seed(&self.seed),
        )
    }
    pub(in crate::engine) fn relay_conversation_version(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<WorkDivisionView> {
        let confirmed = recipe.confirmed_inspection();
        let a = self.state.actors.get(speaker).filter(|a| a.alive)?;
        if self
            .state
            .actors
            .get(&self.seed.player)
            .is_none_or(|p| p.location != a.location)
            || !audience.contains(speaker)
        {
            return None;
        }
        let text = normalized(draft);
        if recipe.lived_consequences() {
            if let Some(view) = places::conversation(self, speaker, audience, &text, recipe) {
                return Some(view);
            }
        }
        if permission(&text) || advice(&text) {
            let (report, _) = self.division_history().find(|(v, w)| {
                v.step == "reported"
                    && v.shift.as_ref().is_some_and(|s| s.checkpoint.is_some())
                    && v.speaker == a.name
                    && w.contains(speaker)
                    && w.contains(&self.seed.player)
                    && audience.is_subset(w)
            })?;
            let watch = report.shift.as_ref()?;
            let target = audience_names(self, speaker, &text);
            let mut out = report.clone();
            out.relay_intent = Some(
                if permission(&text) {
                    "permission"
                } else {
                    "advice"
                }
                .into(),
            );
            out.relay = Some(RelayView {
                issuer: a.name.clone(),
                recipient: target.unwrap_or_default(),
                subject: watch.subject.clone(),
                report: report.answer.clone(),
                report_source: report.source,
                permission: None,
                delivery: None,
                place_offer: None,
                next_task: None,
                task_place: None,
                started: None,
                inspection_part: None,
                finding: None,
            });
            out.shift = None;
            out.cover_line = None;
            return Some(out);
        }
        // Only a player who actually heard permission can bring it here.
        // Only a person who actually received the account can use it later.
        let (prior, heard) = self.division_history().find(|(v, w)| {
            v.relay.as_ref().is_some_and(|r| {
                r.recipient == a.name
                    && w.contains(&self.seed.player)
                    && (matches!(v.step.as_str(), "permit_relay" | "decline_relay")
                        || matches!(
                            v.step.as_str(),
                            "deliver_relay"
                                | "act_on_relay"
                                | "begin_relay"
                                | "inspect_relay"
                                | "decide_relay"
                                | "reinspect_relay"
                        ) && w.contains(speaker)
                            && audience.is_subset(w))
            })
        })?;
        let mut prior = prior.clone();
        let r = prior.relay.as_mut()?;
        if confirmed && prior.step == "act_on_relay" && r.next_task.is_none() {
            // Old receipts retain the original words. A new cue can recover the
            // accepted target only if its inspector is still at the agreed site.
            let moved = self
                .receipts()
                .iter()
                .flat_map(|receipt| receipt.events())
                .any(|event| {
                    event.sequence() > prior.source
                        && matches!(event.outcome(),Effect::Moved{actor,..} if actor==speaker)
                });
            if !moved {
                r.next_task = inspection_target(self, speaker, &prior.answer, true);
                r.task_place = r.next_task.as_ref().map(|_| a.location.clone());
            }
        }
        let single = audience
            .iter()
            .all(|x| x == speaker || x == &self.seed.player);
        if recipe.detailed_inspection() && r.task_place.as_ref() == Some(&a.location) {
            // Bare assent refers only to an offer actually spoken in the immediately
            // preceding exchange, with exactly the same people still in earshot.
            let answering_offer = recipe.offered_look()
                && prior.step == "inspect_relay"
                && heard
                    .iter()
                    .all(|who| who == &self.seed.player || audience.contains(who))
                && self.receipts().last().is_some_and(|turn| {
                    turn.events().iter().any(|event| {
                        event.sequence() == prior.source
                            && matches!(event.outcome(), Effect::CreatorDialogue(_))
                    })
                });
            if let Some(intent) = inspection::intent(
                self,
                speaker,
                &text,
                &prior.step,
                prior.choice.as_deref(),
                &prior.answer,
                r,
                recipe.second_look(),
                answering_offer,
            ) {
                prior.relay_intent = Some(intent.0.into());
                prior.choice = intent.1;
                return Some(prior);
            }
        }
        let intent = match prior.step.as_str() {
            "permit_relay" if single && recount(&text, r) => {
                if accepted_limit(&text, r) {
                    "delivery"
                } else {
                    "challenge"
                }
            }
            "deliver_relay" | "act_on_relay" | "begin_relay" if recall(&text) => "recall",
            "act_on_relay"
                if r.started.is_none()
                    && r.task_place.as_ref() == Some(&a.location)
                    && r.next_task.as_deref().is_some_and(|t| {
                        if confirmed {
                            explicit_begin(&text, t)
                        } else {
                            begin(&text, t)
                        }
                    }) =>
            {
                "begin"
            }
            "deliver_relay" if decision(&text) => "decision",
            _ => return None,
        };
        let mut out = prior.clone();
        out.player_task.clear();
        out.trial_reference = None;
        out.helper_task.clear();
        out.condition = None;
        out.shift = None;
        out.cover_line = None;
        out.relay_intent = Some(intent.into());
        Some(out)
    }
}
fn player_account(r: &RelayView) -> String {
    if r.subject == "post" {
        format!("{} checked their post.", r.issuer)
    } else {
        format!(
            "{} checked the {} and was still holding it at that moment.",
            r.issuer, r.subject
        )
    }
}
fn bounded_permission(line: &str, r: &RelayView) -> bool {
    let text = normalized(line);
    let recipient = normalized(&r.recipient);
    let vocative = text.split(['.', '!', '?', ';']).any(|clause| {
        clause.trim_start().starts_with(&format!("{recipient},"))
            || clause.trim_end().ends_with(&format!(", {recipient}"))
    });
    !vocative
        && !has(
            &text,
            &[
                "if",
                "unless",
                "during",
                "until",
                "before",
                "after",
                "provided",
                "whenever",
                "while",
                "promise",
                "as long as",
                "on condition",
                "only when",
                "only at",
            ],
        )
}
fn explicit_begin(text: &str, target: &str) -> bool {
    if text.contains(['“', '”', '"'])
        || has(
            text,
            &[
                "if", "unless", "perhaps", "might", "only if", "cancel", "stop", "instead",
                "later", "tomorrow",
            ],
        )
        || says(
            text,
            &[
                "don't", "do not", "not yet", "did you", "have you", "what did", "you said",
                "pretend", "imagine",
            ],
        )
    {
        return false;
    }
    // An unqualified cue refers to the accepted task. Naming a second object
    // in the imperative changes that cue; a later mention of the first object
    // does not silently switch it back.
    for clause in text.split(['.', '!', '?', ';', ',']) {
        let c = clause.trim();
        if c.is_empty() {
            continue;
        }
        for verb in ["take a look", "look at", "check", "inspect", "examine"] {
            let Some(pos) = c.find(verb) else {
                continue;
            };
            let lead = c[..pos].trim();
            if !lead.is_empty()
                && ![
                    "please",
                    "please do",
                    "can you",
                    "could you",
                    "would you",
                    "go ahead and",
                    "please go ahead and",
                    "let's",
                    "you can",
                    "start by",
                    "go on and",
                ]
                .contains(&lead)
            {
                continue;
            }
            let after = c[pos + verb.len()..].trim_start();
            let content = words(after)
                .filter(|w| {
                    !matches!(
                        w.as_str(),
                        "now"
                            | "please"
                            | "at"
                            | "the"
                            | "a"
                            | "an"
                            | "your"
                            | "own"
                            | "it"
                            | "that"
                            | "this"
                            | "here"
                            | "again"
                            | "closely"
                            | "yourself"
                            | "firsthand"
                    )
                })
                .collect::<Vec<_>>();
            if content.is_empty() {
                return true;
            }
            let named = content.join(" ");
            return named == target || target.split_whitespace().last() == Some(named.as_str());
        }
    }
    begin(text, target)
}
fn validates(step: &str, line: &str, r: &RelayView, recipe: CreatorRecipe) -> bool {
    let lower = normalized(line);
    let l = lower.as_str();
    if line.is_empty() || line.len() > 320 || line.chars().any(char::is_control) {
        return false;
    }
    if places::is_step(step) {
        return places::valid_line(step, line, r, recipe);
    }
    if matches!(step, "inspect_relay" | "decide_relay" | "reinspect_relay") {
        return inspection::valid_line(step, line, r);
    }
    if overstates(l, r) {
        return false;
    }
    match step {
        "advise_relay" => {
            !says(
                l,
                &["i'll tell", "i will tell", "i'll quote", "i will quote"],
            ) && has(
                l,
                &[
                    "tell", "say", "ask", "quote", "report", "share", "leave", "let",
                ],
            ) && has(
                l,
                &[
                    "you", "what i", "decision", "them", "heard", "only", "check",
                ],
            )
        }
        "permit_relay" => {
            !r.recipient.is_empty()
                && !says(
                    l,
                    &[
                        "i will",
                        "i'll",
                        "not allow",
                        "don't quote",
                        "do not quote",
                        "can't quote",
                        "cannot quote",
                        "don't tell",
                        "do not tell",
                    ],
                )
                && (says(
                    l,
                    &[
                        "you may",
                        "you can",
                        "you have my",
                        "you have permission",
                        "feel free",
                        "go ahead",
                        "yes",
                        "that's fine",
                        "that is fine",
                        "i'm okay with",
                        "i'm fine with",
                        "please tell",
                        "tell ",
                    ],
                ) && has(
                    l,
                    &[
                        "quote",
                        "tell",
                        "share",
                        "repeat",
                        "pass",
                        "relay",
                        "say",
                        "give",
                        "account",
                        "words",
                        "permission",
                    ],
                ))
                && !says(
                    l,
                    &[
                        "tell everyone",
                        "tell anyone",
                        "tell all",
                        "quote me to anyone",
                        "tell whoever",
                    ],
                )
        }
        "decline_relay" => says(
            l,
            &[
                "don't",
                "do not",
                "no,",
                "rather not",
                "keep it",
                "prefer",
                "stay between",
                "not yet",
                "won't",
                "cannot",
                "can't",
                "myself",
            ],
        ),
        "deliver_relay" => {
            !says(
                l,
                &[
                    "i was there",
                    "i saw",
                    "i checked",
                    "i witnessed",
                    "i personally",
                    "i watched",
                    "i held",
                ],
            ) && (has(
                l,
                &[
                    "you", "from", "account", "said", "heard", "message", "word", "told", "report",
                    "hearing",
                ],
            ) && (has_name(l, &r.issuer)
                || has(
                    l,
                    &["her", "him", "their", "your", "you", "account", "report"],
                )))
                && !line.ends_with('?')
        }
        "challenge_relay" => {
            line.contains('?')
                || has(
                    l,
                    &["can't", "cannot", "verify", "unsure", "ask", "confirmation"],
                )
        }
        "recall_relay" => {
            has_name(l, &r.issuer)
                && has(
                    l,
                    &["you", "told", "heard", "secondhand", "said", "according"],
                )
                && !says(
                    l,
                    &["i was there", "i saw it", "i checked the", "i witnessed"],
                )
        }
        "begin_relay" => r.next_task.as_ref().is_some_and(|t| {
            let phrases = [
                format!("I'm checking the {t} now."),
                format!("I'm checking the {t}."),
                format!("I'll start by checking the {t} now."),
                format!("I start checking the {t}."),
                format!("I'm taking a look at the {t}."),
                format!("I am checking the {t} now."),
                format!("I'm looking at the {t}."),
                format!("Let me check the {t}. I'm starting now."),
            ];
            phrases.iter().any(|p| words(p).eq(words(line)))
        }),
        "act_on_relay" => {
            !line.ends_with('?')
                && !says(
                    l,
                    &[
                        "i saw",
                        "i witnessed",
                        "i checked the",
                        "i already",
                        "it is ready",
                        "it's ready",
                        "it was ready",
                        "is done",
                        "is finished",
                    ],
                )
                && (says(
                    l,
                    &[
                        "i will",
                        "i'll",
                        "i won't",
                        "i can take",
                        "i accept",
                        "i'll take",
                        "i'll wait",
                        "i'm taking",
                        "i'll decide",
                        "i need to",
                        "i choose",
                        "i will not",
                        "i'm keeping",
                        "i'm leaving",
                        "i cannot",
                        "i can't",
                        "i'll make",
                    ],
                ) && has(
                    l,
                    &[
                        "check",
                        "myself",
                        "own",
                        "responsibility",
                        "take",
                        "confirm",
                        "wait",
                        "vouch",
                        "decide",
                        "ask",
                        "handle",
                        "choose",
                        "accept",
                        "tell",
                        "say",
                        "pass",
                        "trust",
                        "use",
                        "speak",
                        "report",
                    ],
                ))
        }
        _ => false,
    }
}
fn checked_step(view: &WorkDivisionView, step: &str) -> bool {
    if places::is_step(step) {
        return places::matched_step(view, step);
    }
    matches!(
        (view.relay_intent.as_deref(), step),
        (Some("permission"), "permit_relay" | "decline_relay")
            | (Some("advice"), "advise_relay")
            | (Some("delivery"), "deliver_relay")
            | (Some("challenge"), "challenge_relay")
            | (Some("recall"), "recall_relay")
            | (Some("decision"), "act_on_relay")
            | (Some("begin"), "begin_relay")
            | (Some("inspect"), "inspect_relay")
            | (Some("decide"), "decide_relay")
            | (Some("reinspect"), "reinspect_relay")
    )
}
#[allow(
    clippy::too_many_arguments,
    reason = "Pass the witness and source inputs explicitly when building the record."
)]
fn record(
    e: &Engine,
    speaker: &str,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
    mut v: WorkDivisionView,
    step: &str,
) -> Result<GameplayTurn, Error> {
    use CreatorGameplayKind as K;
    let previous = v.source;
    let name = &e.state.actors.get(speaker).ok_or(Error::Rule)?.name;
    let r = v.relay.as_mut().ok_or(Error::Rule)?;
    if recipe.confirmed_inspection() && step == "permit_relay" && !bounded_permission(line, r) {
        return Err(Error::Rule);
    }
    if !validates(step, line, r, recipe) {
        return Err(Error::Rule);
    }
    if places::is_step(step) {
        return places::record(e, speaker, original, line, source, recipe, v, step);
    }
    let (kind, title, save) = match step {
        "advise_relay" => (K::Lead, "Advice about the account", false),
        "permit_relay" => {
            r.permission = Some(source);
            (K::Entrusted, "Permission to report", true)
        }
        "decline_relay" => {
            r.permission = None;
            (K::Declined, "Report kept private", true)
        }
        "deliver_relay" => {
            r.delivery = Some(source);
            r.report = player_account(r);
            (K::Shared, "Account delivered", true)
        }
        "act_on_relay" => {
            r.next_task = inspection_target(e, speaker, line, recipe.confirmed_inspection());
            r.task_place = r
                .next_task
                .as_ref()
                .and_then(|_| e.state.actors.get(speaker))
                .map(|a| a.location.clone());
            (K::Agreed, "Acted on the account", true)
        }
        "begin_relay" => {
            r.started = Some(source);
            (K::Performed, "Next task begun", true)
        }
        "inspect_relay" => {
            r.started.get_or_insert(source);
            (K::Performed, "Inspection finding", true)
        }
        "reinspect_relay" => (K::Performed, "Inspection revisited", true),
        "decide_relay" => {
            let counter = recipe.second_look()
                && v.choice.as_deref() == Some("better_view")
                && line == inspection::counter(r).as_deref().unwrap_or("");
            if recipe.second_look()
                && !counter
                && v.choice.as_deref() == Some("better_view")
                && !inspection::declines(line)
                && !inspection::local_view_terms(line, r)
            {
                return Err(Error::Rule);
            }
            if !counter && !inspection::decision_matches(v.choice.as_deref(), line) {
                return Err(Error::Rule);
            }
            (
                if counter {
                    K::Proposed
                } else if inspection::declines(line) {
                    K::Declined
                } else {
                    K::Agreed
                },
                "Decision after inspection",
                true,
            )
        }
        "challenge_relay" => (K::Setback, "Account needs checking", false),
        "recall_relay" => (K::Lead, "Attributed account", false),
        _ => return Err(Error::Rule),
    };
    let mut turn = GameplayTurn::recall(original, recipe);
    let detail = format!("{name}: “{line}”");
    turn.record(kind, title, &detail, source, Some(previous));
    turn.social_reply = true;
    turn.reply = Some(line.to_owned());
    if save {
        v.relay_intent = None;
        v.source = source;
        v.origin = r.report_source;
        v.step = step.into();
        v.answer = line.into();
        v.speaker = name.clone();
        v.helper = r.issuer.clone();
        v.helper_task.clear();
        v.player_task.clear();
        v.trial_reference = None;
        v.recipient = Some(r.recipient.clone());
        v.condition = None;
        if step != "decide_relay" {
            v.choice = None;
        }
        v.recipient_here = name == &r.recipient;
        v.recipient_location = None;
        v.cover_line = None;
        v.shift = None;
        turn.effects.last_mut().ok_or(Error::Rule)?.division = Some(v);
    }
    Ok(turn)
}
#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn checked(
    e: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    r: &Reading,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<Result<GameplayTurn, Error>> {
    let view = e.relay_conversation_version(speaker, audience, original, recipe);
    if !r.step.ends_with("_relay") {
        // Asking permission for one's own action cannot become the keeper's
        // new job. Advice likewise cannot turn into a bare account of the past.
        return view.as_ref().and_then(|_| {
            matches!(r.step.as_str(), "accept" | "perform" | "recall" | "cover")
                .then_some(Err(Error::Rule))
        });
    }
    Some(view.ok_or(Error::Rule).and_then(|v| {
        if r.source != Some(v.source)
            || !checked_step(&v, &r.step)
            || r.helper_task.is_some()
            || r.player_task.is_some()
            || r.choice.is_some()
            || r.recipient.is_some()
        {
            return Err(Error::Rule);
        }
        record(e, speaker, original, line, source, recipe, v, &r.step)
    }))
}
fn open_choice(
    original: &str,
    line: &str,
    title: &str,
    source: u64,
    prior: u64,
    recipe: CreatorRecipe,
) -> GameplayTurn {
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.social_reply = true;
    turn.record(
        CreatorGameplayKind::Proposed,
        title,
        line,
        source,
        Some(prior),
    );
    turn.reply = Some(line.into());
    turn
}
pub(super) fn raw(
    e: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    original: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let v = e.relay_conversation_version(speaker, audience, original, recipe)?;
    if let Some(turn) = places::raw(e, speaker, original, source, recipe, &v) {
        return Some(turn);
    }
    let r = v.relay.as_ref()?;
    let (step, line) = match v.relay_intent.as_deref()? {
        "advice" => (
            "advise_relay",
            format!(
                "Ask what they need to decide. {} One check only tells you about that moment.",
                r.report
            ),
        ),
        "permission" => {
            let line = if r.recipient.is_empty() {
                "Who would hear my words? I haven't agreed to pass them on yet.".into()
            } else {
                format!(
                    "You're asking to pass my words to {}. I haven't agreed to that yet.",
                    r.recipient
                )
            };
            return Some(open_choice(
                original,
                &line,
                "Permission still open",
                source,
                v.source,
                recipe,
            ));
        }
        "inspect" => ("inspect_relay", r.finding.clone()?),
        "reinspect" => ("reinspect_relay", r.finding.clone()?),
        "decide" if recipe.second_look() && v.choice.as_deref() == Some("better_view") => {
            ("decide_relay", inspection::counter(r)?)
        }
        "decide" => {
            return Some(open_choice(
                original,
                "I haven't committed to that next step yet.",
                "Inspection decision open",
                source,
                v.source,
                recipe,
            ))
        }
        "begin" => (
            "begin_relay",
            format!("I'm checking the {} now.", r.next_task.as_ref()?),
        ),
        "delivery" => (
            "deliver_relay",
            format!(
                "I hear what {} told you. That's one check I can take into account.",
                r.issuer
            ),
        ),
        "challenge" => (
            "challenge_relay",
            format!(
                "Which part did {} actually check? I need to know where that account ends.",
                r.issuer
            ),
        ),
        "recall" => (
            "recall_relay",
            format!(
                "You told me what {} reported. I heard it from you.",
                r.issuer
            ),
        ),
        "decision" => {
            return Some(open_choice(
                original,
                "I have your account. I haven't decided what to do about my own work yet.",
                "Decision still open",
                source,
                v.source,
                recipe,
            ))
        }
        _ => return None,
    };
    record(e, speaker, original, &line, source, recipe, v, step).ok()
}
