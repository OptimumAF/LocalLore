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

pub(super) fn subject_words(text: &str) -> BTreeSet<String> {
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

const EARLIER_READING: &str = "Player’s earlier reading";

/// Keep advice about a choice or an instrument separate from a performed act.
pub(crate) struct ScopedInquiry {
    pub lines: Vec<String>,
    title: &'static str,
    agreement: Option<u64>,
    control_report: Option<u64>,
    record_detail: Option<String>,
}

impl ScopedInquiry {
    /// An earlier pair of fixed readbacks remains replayable. A fresh
    /// paraphrase must be grounded in the same witnessed hold receipt,
    /// never the player's assignment from the other point of view.
    pub(super) fn accepts_pause(&self, engine: &Engine, line: &str) -> bool {
        if self.title != "Duty pause recalled" { return false; }
        let Some(source) = self.agreement else { return false };
        engine.receipts().last().is_some_and(|receipt| receipt.events().iter().any(|event| {
            event.sequence() == source && matches!(event.outcome(), Effect::CreatorDialogue(turn)
                if turn.gameplay.iter().any(|step| step.title == "Duty on hold"
                    && Engine::preserves_wait_reason(&step.detail, line)))
        }))
    }

    /// The preview used to validate a selected response returns the last effect.
    pub(crate) fn validated_title(&self) -> &'static str {
        self.control_report.map_or(self.title, |_| EARLIER_READING)
    }

    pub(super) fn record(
        &self,
        draft: &str,
        line: &str,
        source: u64,
        recipe: CreatorRecipe,
    ) -> super::creator_gameplay::GameplayTurn {
        let mut turn = super::creator_gameplay::GameplayTurn::recall(draft, recipe);
        turn.social_reply = true;
        turn.practical = self.title == "Trial result still open";
        turn.record(
            CreatorGameplayKind::Lead,
            self.title,
            self.record_detail.as_deref().unwrap_or(line),
            source,
            self.agreement,
        );
        if let Some(control) = self.control_report {
            turn.record(
                CreatorGameplayKind::Lead,
                EARLIER_READING,
                "Your account before the change.",
                source,
                Some(control),
            );
        }
        turn.reply = Some(line.to_owned());
        turn
    }
}

fn scoped_question(draft: &str, speaker: &str) -> Option<Vec<String>> {
    let text = draft.trim().strip_suffix('?')?.trim();
    if text.contains(['.', '?', '!', ';', '\n', '"', '“', '”']) {
        return None;
    }
    let names_speaker = |name: &str| {
        name.trim().eq_ignore_ascii_case(speaker)
            || speaker
                .split_whitespace()
                .next()
                .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
    };
    let text = text
        .split_once(',')
        .filter(|(name, _)| names_speaker(name))
        .map_or(text, |(_, rest)| rest.trim());
    Some(words(text).collect())
}

/// The name after "tell" is the proposed listener. Only an explicit
/// question about sharing belongs here. A statement or a delivery stays in
/// the dialogue and report paths.
fn disclosure_question(expected_speaker: &str, draft: &str) -> Option<Vec<String>> {
    let (question, after) = draft.trim().split_once('?')?;
    if question.contains(['.', '!', ';', '\n', '"', '“', '”']) {
        return None;
    }
    let after = after.trim().trim_end_matches('.');
    if after.contains(['.', '?', '!', ';', '\n', '"', '“', '”']) {
        return None;
    }
    let after = words(after).collect::<Vec<_>>();
    let states_intention = after.starts_with(&["i".into(), "want".into(), "to".into()])
        && has(&after, &["separate", "mine", "credit", "attributed"])
        && !has(&after, &["then", "actually", "now", "afterward"]);
    if !after.is_empty() && !states_intention {
        return None;
    }
    let question = question
        .split_once(',')
        .filter(|(name, _)| {
            name.trim().eq_ignore_ascii_case(expected_speaker)
                || expected_speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
        })
        .map_or(question, |(_, rest)| rest);
    let words = words(question).collect::<Vec<_>>();
    if has(&words, &["not", "never", "unless", "pretend"]) {
        return None;
    }
    match words.as_slice() {
        [what, modal, owner, remainder @ ..]
            if what == "what"
                && matches!(modal.as_str(), "can" | "could" | "should" | "may")
                && matches!(owner.as_str(), "i" | "we") =>
        {
            Some(remainder.to_vec())
        }
        [condition, owner, remainder @ ..]
            if condition == "if"
                && matches!(owner.as_str(), "i" | "we")
                && words.iter().any(|word| word == "what")
                && has(&words, &["saw", "witnessed", "vouch", "firsthand"]) =>
        {
            Some(remainder.to_vec())
        }
        _ => None,
    }
}

fn named_chooser<'a>(engine: &'a Engine, speaker: &str, input: &[String]) -> Option<&'a str> {
    let (remaining, permission) = match input {
        [modal, you, verb, rest @ ..]
            if matches!(modal.as_str(), "can" | "could" | "would" | "will")
                && you == "you"
                && matches!(verb.as_str(), "let" | "allow") =>
        {
            (rest, true)
        }
        [modal, rest @ ..] if matches!(modal.as_str(), "can" | "could" | "would" | "may") => {
            (rest, false)
        }
        _ => return None,
    };
    let mut candidates = engine.state.actors.iter().filter_map(|(id, actor)| {
        if id == speaker || id == &engine.seed.player || !actor.alive {
            return None;
        }
        let first = actor.name.split_whitespace().next()?;
        let full = words(&actor.name).collect::<Vec<_>>();
        let act = remaining.strip_prefix(full.as_slice()).or_else(|| {
            remaining
                .first()
                .filter(|word| word.eq_ignore_ascii_case(first))
                .map(|_| &remaining[1..])
        })?;
        let choosing = act
            .first()
            .is_some_and(|word| matches!(word.as_str(), "choose" | "pick" | "decide" | "select"))
            || act.windows(3).any(|phrase| phrase == ["have", "a", "say"]);
        let for_themselves = has(act, &["herself", "himself", "themself", "themselves"]);
        (choosing || permission && for_themselves).then_some(first)
    });
    candidates.next().filter(|_| candidates.next().is_none())
}

impl Engine {
    /// An incomplete comparison on a scene fixture is a request to establish
    /// access, not a movement or an invitation inferred from the draft.
    fn unarranged_fixture_trial(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<ScopedInquiry> {
        let motion = draft.trim().trim_end_matches(['.', '!']);
        if motion.contains(['.', '?', '!', ';', ',', '\n', '"', '“', '”']) {
            return None;
        }
        let input = words(motion).collect::<Vec<_>>();
        let [player, verb, selection @ ..] = input.as_slice() else {
            return None;
        };
        if player != "i"
            || !matches!(verb.as_str(), "pull" | "tug" | "move" | "shift" | "nudge")
            || has(
                selection,
                &["not", "never", "if", "would", "or", "and", "then", "until"],
            )
            || self
                .coordinated_comparison(speaker, audience, draft)
                .is_some()
        {
            return None;
        }
        let selected = selection
            .strip_prefix(&["one".into(), "of".into(), "the".into()])
            .or_else(|| selection.strip_prefix(&["one".into(), "of".into()]))
            .or_else(|| selection.strip_prefix(&["one".into()]))?;
        let selected = selected
            .strip_suffix(&["a".into(), "little".into()])
            .or_else(|| selected.strip_suffix(&["slightly".into()]))
            .unwrap_or(selected);
        if selected.len() > 4 {
            return None;
        }
        use crate::story_authoring::creator_noun_key as noun;
        let target = noun(selected.last()?);
        let mut plural = selected.to_vec();
        *plural.last_mut()? = format!("{target}s");
        let fixture = if self.fixture_in_current_scene(speaker, selected) {
            selected
        } else if recipe.singular_fixture_trials()
            && self.fixture_in_current_scene(speaker, &plural)
        {
            &plural
        } else {
            return None;
        };
        let rules = self.seed.initial_world.as_ref()?.creator_rules.as_ref();
        if rules.is_none() && !recipe.sparse_fixture_trials()
            || rules.is_some_and(|rules| {
                rules
                    .practical_objects
                    .iter()
                    .any(|tool| words(&tool.name).any(|part| noun(&part) == target))
            })
            || self
                .state
                .items
                .keys()
                .any(|item| words(item).any(|part| noun(&part) == target))
        {
            return None;
        }
        let prefix = format!("f-{}-world-", self.seed.id.strip_prefix("world-")?);
        let player = self
            .observed_facts(&self.seed.player, self.scope(), self.revision())
            .ok()?;
        let listeners = audience
            .iter()
            .map(|id| self.observed_facts(id, self.scope(), self.revision()).ok())
            .collect::<Option<Vec<_>>>()?;
        let fact = player
            .iter()
            .filter(|(id, known)| {
                id.starts_with(&prefix)
                    && listeners.iter().all(|facts| {
                        facts
                            .get(*id)
                            .is_some_and(|prior| prior.proposition == known.proposition)
                    })
            })
            .flat_map(|(_, known)| known.proposition.split_inclusive('.'))
            .map(str::trim)
            .find(|line| {
                let terms = words(line).collect::<Vec<_>>();
                starts(&terms, &["two"])
                    && terms.windows(fixture.len()).any(|part| {
                        part == fixture
                            || recipe.singular_fixture_trials()
                                && part.split_last().zip(fixture.split_last()).is_some_and(
                                    |((left, prefix), (right, label))| {
                                        prefix == label && noun(left) == noun(right)
                                    },
                                )
                    })
                    && terms
                        .windows(2)
                        .any(|part| part == ["opposite", "directions"])
                    && line.len() <= 120
            })?;
        let lines = vec![
            format!("Hold on. {fact} Which one do you want to try, and what should I keep still?"),
            format!("{fact} Let’s agree what stays fixed before you move one. Which one are you reaching for?"),
        ];
        Some(ScopedInquiry {
            lines,
            title: "Fixture comparison needs an arrangement",
            agreement: None,
            control_report: None,
            record_detail: None,
        })
    }

    fn comparison_disclosure(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        name: &str,
    ) -> Option<ScopedInquiry> {
        let input = disclosure_question(name, draft)?;
        let (action, rest) = input.split_first()?;
        let (to_whom, before_listener) = match action.as_str() {
            "tell" | "brief" => (rest, &[][..]),
            "report" | "share" | "describe" | "pass" => {
                let at = rest
                    .iter()
                    .position(|word| matches!(word.as_str(), "to" | "with"))?;
                (&rest[at + 1..], &rest[..at])
            }
            _ => return None,
        };
        let mut named = self.state.actors.iter().filter_map(|(id, person)| {
            if id == speaker || id == &self.seed.player || !person.alive {
                return None;
            }
            let full = words(&person.name).collect::<Vec<_>>();
            let first = full.first()?;
            let remaining = to_whom.strip_prefix(full.as_slice()).or_else(|| {
                to_whom
                    .first()
                    .filter(|name| *name == first)
                    .map(|_| &to_whom[1..])
            })?;
            Some((id, remaining))
        });
        let (recipient, after_listener) = named.next().filter(|_| named.next().is_none())?;
        let after_listener = match after_listener {
            [intro, subject @ ..] if matches!(intro.as_str(), "about" | "on" | "regarding") => {
                subject
            }
            _ => &[],
        };
        // A question may put the subject of "share" before the recipient.
        // When asking hypothetically, discard the separate follow-up clause.
        let end = after_listener
            .iter()
            .position(|word| word == "what")
            .unwrap_or(after_listener.len());
        let topic = if before_listener.is_empty() {
            &after_listener[..end]
        } else {
            before_listener
        };
        if topic.is_empty() {
            return None;
        }
        let (control_report, agreement, lines) =
            self.trial_disclosure_advice(speaker, audience, recipient, topic)?;
        Some(ScopedInquiry {
            lines,
            title: "What to share about the comparison",
            agreement,
            control_report,
            record_detail: None,
        })
    }

    pub(crate) fn creator_scoped_inquiry(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<ScopedInquiry> {
        self.scoped_inquiry(
            speaker,
            audience,
            draft,
            CreatorRecipe::for_seed(&self.seed),
        )
    }

    pub(super) fn scoped_inquiry(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<ScopedInquiry> {
        if !recipe.scoped_inquiries() || !audience.contains(speaker) {
            return None;
        }
        let actor = self.state.actors.get(speaker).filter(|actor| actor.alive)?;
        if recipe.direct_duty_deferral() {
            if let Some((source, condition, lines)) =
                self.pending_duty_deferral(speaker, audience, draft, recipe)
            {
                let title = if condition.is_some() {
                    DUTY_EVENT
                } else {
                    "Duty on hold"
                };
                return Some(ScopedInquiry {
                    lines,
                    title,
                    agreement: Some(source),
                    control_report: None,
                    record_detail: condition,
                });
            }
        }
        if recipe.conditioned_duty_deferral() {
            if let Some((agreement, title, lines)) =
                self.duty_event_dialogue(speaker, audience, draft, recipe)
            {
                return Some(ScopedInquiry {
                    lines,
                    title,
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.coordinated_inspection_readback() {
            if let Some((source, lines)) =
                self.coordinated_inspection_status(speaker, audience, draft, recipe)
            {
                return Some(ScopedInquiry {
                    lines,
                    title: "Agreed inspection status",
                    agreement: Some(source),
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.comparison_disclosure_questions() {
            if let Some(advice) = self.comparison_disclosure(speaker, audience, draft, &actor.name)
            {
                return Some(advice);
            }
        }
        if recipe.own_suggestion_recall() {
            if let Some(trial) = self.unarranged_fixture_trial(speaker, audience, draft, recipe) {
                return Some(trial);
            }
        }
        if recipe.pending_work_choices() {
            // Strip the vocative at either end without accepting a second
            // clause or addressing a participant other than the speaker.
            let work_draft = draft.trim().strip_suffix('?').and_then(|text| {
                let (body, name) = text.rsplit_once(',')?;
                (name.trim().eq_ignore_ascii_case(&actor.name)
                    || actor
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|first| name.trim().eq_ignore_ascii_case(first)))
                .then(|| format!("{}?", body.trim_end()))
            });
            if let Some(input) =
                scoped_question(work_draft.as_deref().unwrap_or(draft), &actor.name)
            {
                if let Some((agreement, lines)) =
                    self.pending_work_choice(speaker, audience, &input)
                {
                    return Some(ScopedInquiry {
                        lines,
                        title: "Helper’s next choice",
                        agreement,
                        control_report: None,
                        record_detail: None,
                    });
                }
            }
        }
        let input = scoped_question(draft, &actor.name)?;
        if recipe.observer_report_recall() {
            let last_report = self.receipts().last().and_then(|receipt| {
                receipt.events().iter().find_map(|event| {
                    let Effect::CreatorDialogue(effect) = event.outcome() else {
                        return None;
                    };
                    effect
                        .gameplay
                        .iter()
                        .find(|entry| entry.title == "Player reports their view")
                        .map(|entry| entry.source)
                })
            });
            if let Some((agreement, lines)) =
                self.state.creator.as_ref().and_then(|state| {
                    state.player_view_recall(speaker, audience, &input, last_report)
                })
            {
                return Some(ScopedInquiry {
                    lines,
                    title: "Recalls the player’s view",
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.inspection_without_assumed_role() {
            if let Some((agreement, lines)) =
                self.inspection_setup_question(speaker, audience, &input)
            {
                let title = if agreement.is_some() {
                    "Agreed inspection status"
                } else {
                    "Inspection details requested"
                };
                return Some(ScopedInquiry {
                    lines,
                    title,
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.bounded_compound_inspections() {
            if let Some((source, line)) = self.compound_check_account(speaker, audience, &input) {
                return Some(ScopedInquiry {
                    lines: vec![line],
                    title: "Agreed inspection status",
                    agreement: Some(source),
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.pending_sightline_questions() {
            if let Some((source, lines)) =
                self.pending_sightline_question(speaker, audience, &input)
            {
                return Some(ScopedInquiry {
                    lines,
                    title: "Pending sightline discussed",
                    agreement: Some(source),
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.discusses_duty_deferral() {
            if let Some((source, title, lines)) =
                self.duty_timing_question(speaker, audience, &input, recipe)
            {
                return Some(ScopedInquiry {
                    lines,
                    title,
                    agreement: Some(source),
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.helper_view_recall() {
            if let Some((agreement, lines)) = self.helper_view_account(speaker, audience, &input) {
                return Some(ScopedInquiry {
                    lines,
                    title: "Observer recalls their own check",
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.named_duty_observations() {
            if let Some((agreement, lines)) = self.named_duty_observation(speaker, audience, &input)
            {
                return Some(ScopedInquiry {
                    lines,
                    title: "What the duty established",
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.trial_comparisons() {
            if let Some((control, changed, lines)) =
                self.paired_trial_inquiry(speaker, audience, &input)
            {
                return Some(ScopedInquiry {
                    lines,
                    title: "What the trial can show",
                    agreement: Some(changed),
                    control_report: Some(control),
                    record_detail: None,
                });
            }
        }
        if recipe.trial_causal_questions() {
            if let Some((agreement, lines)) = self.trial_causal_inquiry(speaker, audience, &input) {
                return Some(ScopedInquiry {
                    lines,
                    title: "What the trial can show",
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        if recipe.practical_witness_readback() {
            if let Some((agreement, lines)) =
                self.practical_result_question(speaker, audience, &input)
            {
                return Some(ScopedInquiry {
                    lines,
                    title: "Trial result still open",
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        let asks_owner =
            starts(&input, &["who"])
                && (input.windows(3).any(|part| {
                    part == ["gets", "to", "decide"] || part == ["has", "the", "choice"]
                }) || has(
                    &input[..input.len().min(4)],
                    &["decides", "chooses", "picks"],
                ) || input.windows(2).any(|part| {
                    (matches!(part[0].as_str(), "can" | "may")
                        || recipe.inquiry_followups() && part[0] == "should")
                        && matches!(part[1].as_str(), "choose" | "decide" | "pick")
                }));
        let named = named_chooser(self, speaker, &input);
        if named.is_some() || asks_owner {
            // An indirect follow-up can use the immediately preceding shared
            // question. An unrelated private exchange cannot supply its subject.
            let recent = asks_owner
                .then(|| self.receipts().last())
                .flatten()
                .filter(|receipt| {
                    receipt
                        .events()
                        .iter()
                        .all(|event| audience.is_subset(event.witnesses()))
                })
                .filter(|receipt| {
                    receipt
                        .request()
                        .intent
                        .addressed_dialogue()
                        .is_some_and(|(_, who, _)| who.as_str() == speaker)
                })
                .and_then(|receipt| {
                    let intent = &receipt.request().intent;
                    if recipe.inquiry_followups() {
                        intent.original_input()
                    } else {
                        intent.addressed_dialogue().map(|(stored, _, _)| stored)
                    }
                })
                .and_then(|text| scoped_question(text, &actor.name))
                .and_then(|words| named_chooser(self, speaker, &words));
            let lines = if let Some(name) = named.or(recent) {
                vec![
                    format!("Ask {name} what they’d like. I’ll leave their choice to them."),
                    format!(
                        "I can give you my view, but {name} should get to say what works for them."
                    ),
                ]
            } else {
                vec![
                    "I’d ask the person who’ll have to live with the choice. Who do you have in mind?".into(),
                    "Whose choice do you mean? I can tell you my part and leave theirs open.".into(),
                ]
            };
            return Some(ScopedInquiry {
                lines,
                title: "Choice remains open",
                agreement: None,
                control_report: None,
                record_detail: None,
            });
        }

        if recipe.scene_status_readback() {
            if let Some((agreement, lines)) = self.scene_status_question(speaker, audience, &input)
            {
                return Some(ScopedInquiry {
                    lines,
                    title: super::creator_scene_status::TITLE,
                    agreement,
                    control_report: None,
                    record_detail: None,
                });
            }
        }
        let direct_question = has(&input[..input.len().min(1)], &["what", "which", "how"]);
        let request_for_explanation = matches!(input.as_slice(),
            [modal, you, tell, me, question, ..] if matches!(modal.as_str(), "can" | "could" | "would")
                && you == "you" && tell == "tell" && me == "me" && matches!(question.as_str(), "what" | "how" | "whether"));
        if !(direct_question || recipe.inquiry_followups() && request_for_explanation)
            || !has(&input, &["can", "could", "does", "would"])
            || !has(
                &input,
                &["tell", "show", "establish", "reveal", "measure", "prove"],
            )
            || starts(&input, &["what", "if"])
            || has(&input, &["please", "suggest", "propose"])
        {
            return None;
        }
        use crate::story_authoring::creator_noun_key as noun;
        let origin = self.seed.initial_world.as_ref()?;
        let rules = origin.creator_rules.as_ref()?;
        let mut tools = rules.practical_objects.iter().filter_map(|tool| {
            let tail = words(&tool.name).last()?;
            input
                .iter()
                .any(|word| noun(word) == noun(&tail))
                .then_some((tool, tail))
        });
        let (tool, tail) = tools.next().filter(|_| tools.next().is_none())?;
        let player_facts = self
            .observed_facts(&self.seed.player, self.scope(), self.revision())
            .ok()?;
        let witnesses = audience
            .iter()
            .map(|id| self.observed_facts(id, self.scope(), self.revision()).ok())
            .collect::<Option<Vec<_>>>()?;
        let prefix = format!("f-{}-world-", self.seed.id.strip_prefix("world-")?);
        let shared = player_facts.iter().filter(|(id, fact)| {
            id.starts_with(&prefix)
                && witnesses.iter().all(|facts| {
                    facts
                        .get(*id)
                        .is_some_and(|prior| prior.proposition == fact.proposition)
                })
        });
        // A public answer uses the fact everyone in the exchange can inspect.
        // A named tool alone is insufficient to establish its capabilities.
        let grounded = shared
            .flat_map(|(_, fact)| fact.proposition.split_inclusive(['.', '!', '?']))
            .map(str::trim)
            .find(|line| {
                line.ends_with('.')
                    && line.len() <= 225
                    && words(line).any(|word| noun(&word) == noun(&tail))
                    && has(
                        &words(line).collect::<Vec<_>>(),
                        &["cannot", "only", "measures", "limits", "indicates", "shows"],
                    )
            })?;
        let lines = vec![
            grounded.to_owned(),
            format!("Here’s what I know about the {}. {grounded}", tool.name),
        ];
        Some(ScopedInquiry {
            lines,
            title: "Available evidence",
            agreement: None,
            control_report: None,
            record_detail: None,
        })
    }
}
