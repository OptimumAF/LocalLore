use super::*;
use crate::story_authoring::words;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Inquiry {
    Fairness,
    Choice,
    Decision,
    Risk,
    Alternatives,
    Where,
    Who,
    When,
    Method,
    Why,
    Open,
}

#[derive(Clone, Copy, Default)]
enum Voice {
    #[default]
    Plain,
    Warm,
    Careful,
}

fn has(words: &[String], candidates: &[&str]) -> bool {
    words.iter().any(|word| candidates.contains(&word.as_str()))
}

fn starts(words: &[String], prefix: &[&str]) -> bool {
    words.len() >= prefix.len() && words.iter().zip(prefix).all(|(word, term)| word == term)
}

impl Inquiry {
    fn from_question(query: &[String], recipe: CreatorRecipe) -> Self {
        if has(
            query,
            &[
                "fair",
                "fairness",
                "equitable",
                "divide",
                "distribute",
                "allocate",
                "split",
            ],
        ) || (has(query, &["share", "give", "choose"])
            && has(query, &["both", "last", "only", "enough", "between"]))
        {
            Self::Fairness
        } else if !recipe.first()
            && has(query, &["or"])
            && (has(
                query,
                &["should", "choose", "rather", "better", "instead", "wait"],
            ) || starts(query, &["which"])
                || starts(query, &["do", "you", "think"]))
        {
            Self::Choice
        } else if has(
            query,
            &[
                "risk",
                "danger",
                "safe",
                "safely",
                "prepare",
                "preparation",
                "precautions",
            ],
        ) || starts(query, &["what", "could", "go", "wrong"])
        {
            Self::Risk
        } else if has(
            query,
            &["alternative", "alternatives", "instead", "else", "options"],
        ) || starts(query, &["what", "if"])
        {
            Self::Alternatives
        } else if starts(query, &["where"]) {
            Self::Where
        } else if has(&query[..query.len().min(1)], &["who", "whom", "whose"]) {
            Self::Who
        } else if starts(query, &["when"]) {
            Self::When
        } else if has(
            query,
            &[
                "decide", "decision", "choose", "choice", "prefer", "priority", "best",
            ],
        ) || starts(query, &["what", "should"])
            || starts(query, &["should"])
            || (!recipe.first()
                && has(query, &["should"])
                && starts(query, &["do", "you", "think"]))
        {
            Self::Decision
        } else if has(query, &["how"]) {
            Self::Method
        } else if has(query, &["why"]) {
            Self::Why
        } else {
            Self::Open
        }
    }

    fn accepts_fact(self) -> bool {
        matches!(
            self,
            Self::Where | Self::Who | Self::When | Self::Why | Self::Open
        )
    }

    fn answer(self, voice: Voice, query: &[String]) -> &'static str {
        match self {
            Self::Fairness if has(query, &["both", "each", "last", "only", "between", "enough"]) => {
                "I'd hear each request and check whose need is more urgent and who has another option. If their needs are equal, we could split what's available if it can be divided, or agree on a tie-breaker before choosing."
            }
            Self::Fairness => {
                "I'd agree on the rule with the people affected before applying it. We could weigh need, what each person already has, and whether an equal share is possible."
            }
            Self::Choice => {
                "I'd compare what each option needs to work and what we could still change afterward. Which difference matters most for the outcome you want?"
            }
            Self::Decision => match voice {
                Voice::Warm => "I'd hear what matters most to everyone affected. Then we could compare the choices on that point and start with the one we can still change.",
                Voice::Careful => "Before picking a side, I'd check which choice we can undo and what we'd lose if we guessed wrong. What would settle that for you?",
                Voice::Plain => "I'd decide what we need the choice to accomplish, then compare the options by cost and what happens if they fail. Which outcome matters most to you?",
            },
            Self::Risk if has(query, &["bring", "pack", "carry", "supplies", "tools", "need"]) => {
                "I'd separate what we need to get started from what we'd need if something went wrong. What do we already have on hand, and what would we be unable to replace?"
            }
            Self::Risk => {
                "I'd identify the first thing that could go wrong and how we'd notice it. Then we could agree on when to stop and make sure we have a way back before starting."
            }
            Self::Alternatives => {
                "We could try a small, reversible version first, or pause and check what would make the original plan work. Which part of it were you hoping to change?"
            }
            Self::Where => {
                "I'd start from a place we can both identify and ask someone who's actually been there. What landmark or direction do you already have?"
            }
            Self::Who => {
                "I'd ask whoever saw it first for what happened, then find out who can make the decision. Is there someone you've already spoken with?"
            }
            Self::When => {
                "I'd check what needs to happen first and whether there's a deadline. Is there an event or a time we can plan around?"
            }
            Self::Method => {
                "I'd check what's needed before the first step, then try the smallest step that shows whether the approach works. What part is giving you trouble?"
            }
            Self::Why => {
                "I'd start with what we actually saw and look for another explanation that would fit it. What changed just before it happened?"
            }
            Self::Open => match voice {
                Voice::Warm => "We can work through it together. Is there a detail you want to confirm, or a choice you're trying to make?",
                Voice::Careful => "I'd want to know what we can verify first. Is there something you saw that we can check together?",
                Voice::Plain => "Is there a detail you want to confirm, or a choice you're trying to make?",
            },
        }
    }
}

fn is_question(input: &str, query: &[String]) -> bool {
    input.contains('?')
        || query.first().is_some_and(|word| {
            [
                "how", "what", "why", "who", "whom", "whose", "where", "when", "which", "should",
                "could", "would",
            ]
            .contains(&word.as_str())
        })
}

fn subject_words(text: &str) -> BTreeSet<String> {
    words(text)
        .filter(|word| {
            word.chars().count() >= 3
                && ![
                    "about", "actually", "again", "are", "been", "before", "both", "can", "could",
                    "did", "does", "else", "for", "from", "had", "has", "have", "how", "here",
                    "into", "just", "know", "like", "more", "need", "our", "please", "should",
                    "some", "tell", "that", "the", "them", "then", "there", "they", "this", "want",
                    "was", "were", "what", "when", "where", "which", "who", "why", "will", "with",
                    "would", "you", "your",
                ]
                .contains(&word.as_str())
        })
        .map(|word| {
            if let Some(stem) = word.strip_suffix("ies").filter(|stem| stem.len() > 2) {
                format!("{stem}y")
            } else if word.len() > 4 && word.ends_with('s') && !word.ends_with("ss") {
                word[..word.len() - 1].to_owned()
            } else {
                word
            }
        })
        .collect()
}

fn topical_overlap(subject: &BTreeSet<String>, text: &str) -> usize {
    subject_words(text).intersection(subject).count()
}

fn quotation(text: &str) -> Option<String> {
    let first_line = text.lines().next()?.trim();
    let quoted: String = first_line.chars().take(120).collect();
    if quoted.is_empty() || quoted.contains(['“', '”', '"']) {
        return None;
    }
    Some(if quoted.len() == first_line.len() {
        format!("“{quoted}”")
    } else {
        format!("“{quoted}…”")
    })
}

fn hypothetical(input: &str) -> Option<String> {
    let input = input.trim().trim_end_matches(['?', '.', '!']);
    let lowercase = input.to_ascii_lowercase();
    let position = if lowercase.starts_with("if ") {
        3
    } else {
        lowercase.find(" if ")? + 4
    };
    let clause = input[position..]
        .split([',', ';', '?', '!', '.'])
        .next()?
        .trim();
    let clause_words: Vec<_> = words(clause).collect();
    if !(3..=19).contains(&clause.split_whitespace().count())
        || clause.chars().count() > 120
        || clause.contains(['“', '”', '"'])
        || clause.chars().any(char::is_control)
        || has(
            &clause_words,
            &["i", "me", "my", "our", "us", "we", "you", "your"],
        )
    {
        return None;
    }
    Some(format!("If {clause}, "))
}

fn compare_options(input: &str) -> Option<String> {
    let statement = input.trim().trim_end_matches(['?', '.', '!']);
    let lowercase = statement.to_ascii_lowercase();
    let split = lowercase.find(" or ")?;
    let (left, right) = (&statement[..split], &statement[split + 4..]);
    let left = [
        "do you think we should ",
        "do you think i should ",
        "would it be better to ",
        "should we ",
        "should i ",
        "could we ",
    ]
    .iter()
    .find(|prefix| lowercase.starts_with(**prefix))
    .map_or(left, |prefix| &left[prefix.len()..]);
    let left = left.trim_end_matches([',', ';', ':']).trim();
    let right = right
        .trim_start_matches("should we ")
        .trim_start_matches("should I ")
        .trim();
    let waiting = [left, right].iter().any(|option| {
        words(option).any(|word| ["wait", "delay", "postpone", "pause"].contains(&word.as_str()))
    });
    let (left, right) = (quotation(left)?, quotation(right)?);
    let advice = if waiting {
        "Acting now makes sense if the conditions are already right. Waiting is worth it if it gives us a better chance or prevents a mistake we can't undo. What would be different by then?"
    } else {
        "I'd compare what each option costs, what could go wrong, and whether we could change course. Is there one we can try without committing to the whole plan?"
    };
    Some(format!("We can weigh {left} against {right}. {advice}"))
}

impl Engine {
    pub(super) fn creator_inquiry(
        &self,
        speaker: &str,
        input: &str,
        recipe: CreatorRecipe,
    ) -> Result<Option<String>, Error> {
        let query: Vec<_> = words(input).collect();
        if !is_question(input, &query) {
            return Ok(None);
        }

        let player = &self.seed.player;
        let listener = self
            .state
            .actors
            .get(speaker)
            .ok_or(Error::UnknownReference)?;
        let revision = self.revision();
        let player_facts = self.observed_facts(player, &self.scope, revision)?;
        let speaker_facts = self.observed_facts(speaker, &self.scope, revision)?;
        let shared = speaker_facts.values().filter(|fact| {
            player_facts
                .get(&fact.fact)
                .is_some_and(|seen| seen.proposition == fact.proposition)
        });

        let persona_prefix = format!("Character {}: ", listener.name);
        let voice = shared
            .clone()
            .filter(|fact| fact.fact.contains("-character-"))
            .find_map(|fact| fact.proposition.strip_prefix(&persona_prefix))
            .map(|description| {
                let traits: Vec<_> = words(description).collect();
                if has(&traits, &["cautious", "careful", "wary", "meticulous"]) {
                    Voice::Careful
                } else if has(&traits, &["warm", "patient", "kind", "gentle"]) {
                    Voice::Warm
                } else {
                    Voice::Plain
                }
            })
            .unwrap_or_default();

        let subject = subject_words(input);
        let inquiry = Inquiry::from_question(&query, recipe);
        let relevant = (inquiry.accepts_fact() || inquiry == Inquiry::Choice)
            .then(|| {
                shared
                    .filter(|fact| fact.fact.contains("-world-"))
                    .filter(|fact| {
                        inquiry != Inquiry::Why
                            || words(&fact.proposition).any(|word| word == "because")
                    })
                    .map(|fact| (topical_overlap(&subject, &fact.proposition), fact))
                    .filter(|(overlap, _)| *overlap >= subject.len().clamp(1, 2))
                    .max_by_key(|(overlap, fact)| (*overlap, std::cmp::Reverse(fact.fact.as_str())))
            })
            .flatten()
            .map(|(_, fact)| &fact.proposition);
        if inquiry.accepts_fact() {
            if let Some(fact) = relevant {
                if self.validate_story_narration(fact).is_ok() {
                    return Ok(Some(fact.clone()));
                }
            }
        }
        if inquiry == Inquiry::Choice {
            if let Some(answer) = compare_options(input) {
                let with_fact = relevant.map(|fact| format!("{fact} {answer}"));
                let selected = with_fact
                    .into_iter()
                    .chain([answer])
                    .find(|answer| self.validate_story_narration(answer).is_ok());
                if selected.is_some() {
                    return Ok(selected);
                }
            }
        }

        if inquiry == Inquiry::Who
            && (starts(&query, &["who", "are", "you"])
                || starts(&query, &["who", "are", "we", "talking", "to"]))
        {
            let answer = format!("I'm {}.", listener.name);
            return Ok(self
                .validate_story_narration(&answer)
                .is_ok()
                .then_some(answer));
        }

        let indirect_reference = has(&query, &["it", "that", "them", "then", "they"]);
        let follow_up = if recipe.guidance() {
            (query.len() <= 5 || starts(&query, &["what", "if"])) && indirect_reference
        } else {
            starts(&query, &["what", "if"])
                || starts(&query, &["what", "about"])
                || query.len() <= 3
                || (recipe.first() && has(&query, &["that", "them", "then", "they"]))
        };
        let prior = self
            .records
            .iter()
            .rev()
            .filter_map(CanonicalRecord::receipt)
            .flat_map(|receipt| receipt.events().iter().rev())
            .filter(|event| {
                self.actor_event_eligible(player, &self.scope, revision, event)
                    && self.actor_event_eligible(speaker, &self.scope, revision, event)
            })
            .filter_map(|event| match event.outcome() {
                Effect::Said(claim)
                    if claim.speaker == *player && claim.audience.contains(speaker) =>
                {
                    Some(claim)
                }
                _ => None,
            })
            .take(4)
            .find(|claim| follow_up || topical_overlap(&subject, &claim.text) > 0);

        let prior_inquiry = prior.map(|claim| {
            let previous: Vec<_> = words(&claim.text).collect();
            Inquiry::from_question(&previous, recipe)
        });
        let answer = match (inquiry, prior_inquiry) {
            (Inquiry::Why, Some(Inquiry::Fairness)) => {
                "Agreeing on how to weigh the claims before picking a winner gives each person a chance to explain their needs. If there’s still a tie, a decision everyone can inspect is easier to explain."
            }
            (Inquiry::Alternatives, Some(Inquiry::Fairness)) => {
                "If both claims still carry the same weight, we could split what we have, take turns if another share will become available, or agree on a neutral tie-breaker. Which of those can we actually do?"
            }
            _ => inquiry.answer(voice, &query),
        };
        let connected = if answer.starts_with("I'd")
            && matches!(
                inquiry,
                Inquiry::Fairness | Inquiry::Decision | Inquiry::Risk
            ) {
            hypothetical(input).map(|setup| format!("{setup}{answer}"))
        } else if follow_up {
            prior
                .and_then(|claim| quotation(&claim.text))
                .map(|previous| {
                    format!("That connects to what you said earlier. {previous} {answer}")
                })
        } else {
            None
        };
        Ok(connected
            .into_iter()
            .chain([answer.to_owned()])
            .find(|answer| self.validate_story_narration(answer).is_ok()))
    }
}
