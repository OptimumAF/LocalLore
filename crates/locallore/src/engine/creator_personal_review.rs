//! A speaker may agree to read someone else's work. Only a confidence they
//! personally saw honored or disclosed can change how they handle private notes.
use super::*;
use crate::story_authoring::CreatorSpeakerAgendaV1;

fn wants_review(input: &str) -> bool {
    let words: Vec<_> = words(input).collect();
    let addressed = [
        "could you ",
        "would you ",
        "can you ",
        "will you ",
        "would you mind ",
        "could i get ",
        "may i have ",
        "can i get ",
        "i'd like your ",
        "please ",
        "any chance you ",
        "would it be possible for you ",
        "could i ask you ",
    ]
    .iter()
    .any(|p| input.starts_with(p));
    addressed
        && words.iter().any(|w| {
            matches!(
                w.as_str(),
                "review" | "look" | "read" | "glance" | "check" | "opinion" | "eyes" | "feedback"
            )
        })
        && words.iter().any(|w| {
            matches!(
                w.as_str(),
                "notes"
                    | "pages"
                    | "draft"
                    | "account"
                    | "work"
                    | "report"
                    | "entry"
                    | "log"
                    | "writeup"
            )
        })
        && !words
            .iter()
            .any(|w| matches!(w.as_str(), "or" | "instead" | "if" | "never" | "not"))
}

fn agenda<'a>(engine: &'a Engine, who: &str) -> Option<&'a CreatorSpeakerAgendaV1> {
    let origin = engine.seed.initial_world.as_ref()?;
    let prefix = engine.seed.id.strip_prefix("world-")?;
    let index = who
        .strip_prefix(&format!("a-{prefix}-"))?
        .parse::<usize>()
        .ok()?
        .checked_sub(1)?;
    origin
        .creator_rules
        .as_ref()?
        .speaker_agendas
        .as_ref()?
        .get(index)
}

fn short_phrasing(agenda: Option<&CreatorSpeakerAgendaV1>) -> bool {
    let Some(agenda) = agenda else { return false };
    let sentences: Vec<_> = agenda
        .voice_examples
        .iter()
        .flat_map(|s| s.split(['.', '?', '!']))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    !sentences.is_empty()
        && sentences
            .iter()
            .map(|s| s.split_whitespace().count())
            .sum::<usize>()
            <= sentences.len() * 6
}

fn first_question(agenda: Option<&CreatorSpeakerAgendaV1>, short: bool) -> &'static str {
    let values: BTreeSet<_> = agenda
        .into_iter()
        .flat_map(|a| a.want.iter().chain(a.stakes.iter()))
        .flat_map(|s| words(s))
        .collect();
    if values.iter().any(|w| {
        matches!(
            w.as_str(),
            "names"
                | "privacy"
                | "confidence"
                | "confidences"
                | "permission"
                | "dignity"
                | "blame"
                | "credit"
        )
    }) {
        if short {
            "Whose words? Did they agree to be named?"
        } else {
            "Before we give anyone a name on the page, I'd like to know how they want their part told."
        }
    } else if values.iter().any(|word| {
        matches!(
            word.as_str(),
            "deadline" | "tide" | "depart" | "departs" | "urgent" | "hurry" | "delay" | "leaves"
        )
    }) {
        if short {
            "Which line do we need first? How long have we got?"
        } else {
            "Start with the line we need first. How much time have we got to check it?"
        }
    } else if short {
        "Which part did you see yourself?"
    } else {
        "Start with the part you saw for yourself, and we'll work out where another pair of eyes might help."
    }
}

fn personal_subject<'a>(
    state: &'a CreatorState,
    subject: &'a str,
    player: &str,
) -> Option<&'a str> {
    if !matches!(
        subject,
        "it" | "that" | "the confidence" | "the secret" | "what you told me"
    ) {
        return Some(subject);
    }
    let mut live = state
        .agreements
        .iter()
        .filter(|a| {
            a.status == CreatorAgreementStatus::Agreed && a.promisor_id.as_deref() == Some(player)
        })
        .filter_map(|a| a.terms.strip_prefix("Keep ")?.strip_suffix(" private."));
    let one = live.next()?;
    live.next().is_none().then_some(one)
}

// Resolve only an explicit commitment, refusal or disclosure. The player's
// original sentence remains in the receipt. Questions and conditional offers
// are still ordinary speech and never open or break an agreement here.
pub(super) fn confidence_reading(state: &CreatorState, player: &str, line: &str) -> Option<String> {
    if line.contains(['?', ';', '\n', '.'])
        || [" if ", " unless ", " or ", " but ", " and "]
            .iter()
            .any(|s| line.contains(s))
    {
        return None;
    }
    if let Some(rest) = following(
        line,
        &[
            "i'll keep ",
            "i will keep ",
            "i promise i'll keep ",
            "i promise to keep ",
        ],
    ) {
        let subject = [
            " between us",
            " to myself",
            " confidential",
            " private",
            " off the record",
        ]
        .iter()
        .find_map(|end| rest.strip_suffix(end))?
        .trim();
        if !subject.is_empty() {
            return Some(format!("i promise to keep {subject} private"));
        }
    }
    let withheld = following(
        line,
        &[
            "i won't share ",
            "i won't disclose ",
            "i won't reveal ",
            "i won't repeat ",
            "i will not share ",
            "i will not disclose ",
            "i'm not passing on ",
            "i'm keeping quiet about ",
        ],
    );
    let revealed = following(
        line,
        &[
            "i tell you about ",
            "i let you in on ",
            "i pass on ",
            "i repeat ",
        ],
    );
    let subject = personal_subject(state, withheld.or(revealed)?, player)?;
    Some(format!(
        "{} {subject}",
        if withheld.is_some() {
            "i refuse to share"
        } else {
            "i disclose"
        }
    ))
}

fn unquote(text: &str) -> Option<&str> {
    [('"', '"'), ('“', '”'), ('‘', '’'), ('\'', '\'')]
        .into_iter()
        .find_map(|(open, close)| text.strip_prefix(open)?.strip_suffix(close))
}

fn offered_line(text: &str) -> Option<(&str, bool)> {
    let text = text.trim();
    let (passage, bare) = if let Some(quote) = unquote(text) {
        (quote, true)
    } else {
        let lower = text.to_ascii_lowercase();
        let prefix = [
            "my note reads",
            "my notes read",
            "my note says",
            "my notes say",
            "my entry reads",
            "my line is",
            "the line reads",
            "the line is",
            "the first line is",
            "here's my line",
            "here’s my line",
            "here is my line",
            "here's what i wrote",
            "here’s what i wrote",
            "here is what i wrote",
            "this is what i wrote",
            "i wrote",
            "i read aloud",
            "i read you the line",
        ]
        .into_iter()
        .find(|p| {
            lower.strip_prefix(p).is_some_and(|rest| {
                rest.starts_with(|ch: char| {
                    ch.is_whitespace() || matches!(ch, ':' | ',' | '—' | '“' | '"')
                })
            })
        })?;
        let passage = text
            .get(prefix.len()..)?
            .trim_start_matches(|ch: char| ch.is_whitespace() || matches!(ch, ':' | ',' | '—'));
        (unquote(passage).unwrap_or(passage), false)
    };
    let passage = passage.trim();
    (!passage.is_empty()
        && passage.chars().count() <= 180
        && !passage.chars().any(char::is_control))
    .then_some((passage, bare))
}

impl Context<'_> {
    fn last_review<'a>(&'a self, who: &'a str) -> Option<&'a CreatorGameplayEffect> {
        self.witnessed(who).find(|g| {
            g.trust.as_ref().is_some_and(|t| {
                t.observer == who
                    && matches!(
                        t.kind,
                        TrustKind::ReviewOffered
                            | TrustKind::ReviewDeferred
                            | TrustKind::ReviewRead
                    )
            })
        })
    }

    pub(in crate::engine::creator_gameplay) fn read_offered_passage(
        &self,
        who: &str,
        text: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> Option<GameplayTurn> {
        let (passage, bare) = offered_line(text)?;
        let review = self.last_review(who)?;
        let kind = review.trust.as_ref()?.kind;
        if kind == TrustKind::ReviewRead {
            return None;
        }
        if bare
            && !self
                .engine
                .records
                .iter()
                .rev()
                .find_map(CanonicalRecord::receipt)?
                .events()
                .iter()
                .any(|e| e.sequence() == review.source)
        {
            return None;
        }
        let private = self.audience.len() == 1;
        let requires_witness =
            kind == TrustKind::ReviewDeferred || review.title == "Witnessed reading offered";
        let mut turn = GameplayTurn::recall(text, recipe);
        let (effect, status, title, answer) = if private && requires_witness {
            (
                CreatorGameplayKind::Setback,
                TrustKind::Recalled,
                "Waiting for another reader",
                "Hold that line until we have another reader here with us.".to_owned(),
            )
        } else if !private && review.title == "Private reading offered" {
            (CreatorGameplayKind::Setback,TrustKind::Recalled,"Private reading pending",
                "I offered to read this in private. Take me aside, or ask me to read it with the group.".to_owned())
        } else {
            let style = agenda(self.engine, who);
            let question = first_question(style, short_phrasing(style));
            let two_parts = passage.split_once(" and ").filter(|(_, b)| {
                words(b).any(|w| {
                    matches!(
                        w.as_str(),
                        "needs" | "need" | "ought" | "should" | "might" | "must" | "probably"
                    )
                })
            });
            let answer = if let Some((first, second)) = two_parts {
                format!("I heard “{}” and “{}”. I’d mark the second part as your judgment. What lets us check the first?",first.trim().trim_end_matches(','),second.trim().trim_end_matches('.'))
            } else {
                format!("I heard your line, “{passage}” {question}")
            };
            (
                CreatorGameplayKind::Shared,
                TrustKind::ReviewRead,
                "Line heard",
                answer,
            )
        };
        turn.social(
            effect,
            title,
            &answer,
            source,
            TrustRecord::at(status, who, Some(review.source), None),
        );
        turn.reply = Some(answer);
        Some(turn)
    }

    pub(super) fn personal_exchange(
        &self,
        state: &mut CreatorState,
        who: &str,
        line: &str,
        text: &str,
        source: u64,
        turn: &mut GameplayTurn,
    ) -> Option<()> {
        let history = || {
            self.witnessed(who).find(|fx| {
                fx.trust.as_ref().is_some_and(|t| {
                    t.observer == who
                        && matches!(
                            t.kind,
                            TrustKind::ConfidenceProtected | TrustKind::ConfidenceDisclosed
                        )
                })
            })
        };
        let style = agenda(self.engine, who);
        let short = short_phrasing(style);
        if wants_review(line) {
            let earlier = history();
            let with_others = self.audience.len() > 1;
            let (kind, title, opening) = match earlier
                .and_then(|g| g.trust.as_ref().map(|t| t.kind))
            {
                Some(TrustKind::ConfidenceDisclosed) if !with_others => (
                    TrustKind::ReviewDeferred,
                    "Another reader requested",
                    if short {
                        "A second reader this time. You repeated something I gave you in confidence. Bring someone who can hear us both."
                    } else {
                        "I'll read it with you when someone else can sit in. I remember asking for discretion and hearing the details repeated anyway."
                    },
                ),
                Some(TrustKind::ConfidenceProtected) if !with_others => (
                    TrustKind::ReviewOffered,
                    "Private reading offered",
                    if short {
                        "Just us, then. I saw you hold something back when you could have passed it on. Show me your line."
                    } else {
                        "You were careful with something I told you in confidence. Yes, I'll read it with you here, just the two of us."
                    },
                ),
                Some(TrustKind::ConfidenceDisclosed) => (
                    TrustKind::ReviewOffered,
                    "Witnessed reading offered",
                    "With another reader here, yes. Give us a line we can all hear.",
                ),
                _ => (
                    TrustKind::ReviewOffered,
                    "A reading offered",
                    if short {
                        "One line. Read it to me."
                    } else {
                        "Of course. Choose a line you'd like me to read with you."
                    },
                ),
            };
            let answer = if kind == TrustKind::ReviewDeferred {
                opening.into()
            } else {
                format!("{opening} {}", first_question(style, short))
            };
            turn.social(
                CreatorGameplayKind::Proposed,
                title,
                &answer,
                source,
                TrustRecord::at(kind, who, earlier.map(|g| g.source), None),
            );
            turn.reply = Some(answer);
            return Some(());
        }
        if let Some(passage) = following(
            text.trim(),
            &[
                "My note reads ",
                "My notes say ",
                "Here's my line: ",
                "Here’s my line: ",
                "I read aloud: ",
            ],
        ) {
            let review = self.last_review(who)?;
            if review.trust.as_ref()?.kind != TrustKind::ReviewOffered {
                return None;
            }
            // A condition granted in front of a second reader still applies if
            // the player switches back to private speech before sharing the line.
            if review.title == "Witnessed reading offered" && self.audience.len() == 1 {
                turn.reply =
                    Some("Let's wait for the other reader before we go over your line.".into());
                return Some(());
            }
            if review.title == "Private reading offered" && self.audience.len() > 1 {
                turn.reply = Some("I offered to read this in private. Take me aside first, or ask about a group reading.".into());
                return Some(());
            }
            let passage = passage.trim().trim_matches(['“', '”', '"']);
            if passage.is_empty() || passage.chars().count() > 180 {
                return None;
            }
            let answer = format!(
                "I heard your line, “{passage}” {}",
                first_question(style, short)
            );
            turn.social(
                CreatorGameplayKind::Shared,
                "Line heard",
                &answer,
                source,
                TrustRecord::at(TrustKind::ReviewRead, who, Some(review.source), None),
            );
            turn.reply = Some(answer);
            return Some(());
        }
        let query: BTreeSet<_> = words(line).collect();
        if text.trim_end().ends_with('?')
            && query
                .iter()
                .any(|w| matches!(w.as_str(), "confidence" | "secret" | "confidential"))
            && query.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "hear" | "heard" | "witness" | "remember" | "know"
                )
            })
        {
            let seen = self.witnessed(who).find(|g| {
                g.trust.as_ref().is_some_and(|t| {
                    matches!(
                        t.kind,
                        TrustKind::ConfidenceGiven
                            | TrustKind::ConfidenceDisclosed
                            | TrustKind::ConfidenceProtected
                    )
                })
            });
            // A report is something this actor heard, never retroactive evidence
            // that they were there. Quote it only back to people who already heard it.
            let report = self
                .engine
                .records
                .iter()
                .rev()
                .filter_map(CanonicalRecord::receipt)
                .flat_map(|r| r.events().iter().rev())
                .find_map(|e| {
                    let Effect::Said(claim) = e.outcome() else {
                        return None;
                    };
                    let line = claim.text.trim().to_lowercase();
                    (claim.speaker == self.engine.seed.player
                        && e.witnesses().contains(who)
                        && self.audience.is_subset(e.witnesses())
                        && claim.text.len() <= 240
                        && [
                            "i heard ",
                            "i was told ",
                            "i tell you ",
                            "here's what i heard",
                            "here’s what i heard",
                        ]
                        .iter()
                        .any(|p| line.starts_with(p))
                        && words(&line).any(|w| {
                            matches!(
                                w.as_str(),
                                "confidence" | "confidential" | "secret" | "privacy"
                            )
                        }))
                    .then_some((claim.text.as_str(), e.sequence()))
                });
            let response = match seen.and_then(|g|g.trust.as_ref()).map(|t|t.kind) {
                Some(TrustKind::ConfidenceGiven) => "I heard a promise to keep something private.",
                Some(TrustKind::ConfidenceProtected) => "I heard someone decline to pass it on. I can't tell you more from that exchange.",
                Some(TrustKind::ConfidenceDisclosed) => "I was there when the confidence was repeated.",
                _ => "I didn't witness that decision. I can only speak for what reaches me.",
            };
            let reported;
            let response = if seen.is_none() {
                if let Some((quote, _)) = report {
                    reported = format!(
                        "I didn't witness that exchange. What I heard was your account: “{quote}”"
                    );
                    &reported
                } else {
                    response
                }
            } else {
                response
            };
            turn.social(
                CreatorGameplayKind::Lead,
                "The speaker's account",
                response,
                source,
                TrustRecord::at(
                    TrustKind::Recalled,
                    who,
                    seen.map(|g| g.source).or_else(|| report.map(|(_, at)| at)),
                    None,
                ),
            );
            turn.reply = Some(response.into());
            return Some(());
        }
        if !text.trim_end().ends_with('?') {
            let normalized = confidence_reading(state, &self.engine.seed.player, line)?;
            return self.confidence(state, who, &normalized, source, turn);
        }
        None
    }
}
