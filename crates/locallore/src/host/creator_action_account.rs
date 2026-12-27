//! Attribute a remembered physical action to the player's witnessed words.
//! This is evidence of their account, never proof of a new physical state.
use super::{noun_key, voice_keyword, words};

// Match ordinary tense changes in recalled words without maintaining a
// dictionary of permitted physical actions.
fn related(a: &str, b: &str) -> bool {
    let stem = |s: &str| s.trim_end_matches("ed").trim_end_matches('e').to_owned();
    let placement = |s: &str| {
        matches!(
            s,
            "rest" | "rested" | "place" | "placed" | "put" | "lay" | "laid" | "set"
        )
    };
    let doubled = |base: &str, past: &str| {
        base.len() >= 3
            && base.is_ascii()
            && past
                .strip_suffix("ed")
                .and_then(|word| word.strip_prefix(base))
                .is_some_and(|extra| extra.len() == 1 && base.ends_with(extra))
    };
    noun_key(a) == noun_key(b)
        || matches!((a, b), ("make", "made") | ("made", "make") | ("wind", "wound") | ("wound", "wind") | ("run", "ran") | ("ran", "run"))
        || doubled(a, b)
        || doubled(b, a)
        || (placement(a) && placement(b))
        || (a.len().min(b.len()) > 3 && stem(a) == stem(b))
}

// An improvised role may have been named only in the speaker's
// suggestion. Require a distinctive overlap with the follow-through,
// including a subject also introduced by the player's question.
pub(super) fn continues_idea(question: &str, suggestion: &str, action: &str) -> bool {
    if !question.trim_end().ends_with('?') || !suggestion.trim_end().ends_with(['.', '!'])
        || !words(suggestion).any(|term| matches!(term.as_str(), "could" | "might" | "would"))
    {
        return false;
    }
    let terms = |line: &str| words(line)
        .filter(|word| voice_keyword(word))
        .map(|word| noun_key(&word).to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    let (topic, idea, step) = (terms(question), terms(suggestion), terms(action));
    // A short answer may name only the intended effect. The materials
    // can come from the question. Require a common topic on all three.
    step.intersection(&idea).any(|word| topic.contains(word))
        && step.iter().filter(|word| topic.contains(*word) || idea.contains(*word)).count() >= 2
}

pub(super) struct ActionQuestion {
    action: Option<String>,
    // A reference supplied only by the new question may guide an
    // uninformed speaker. Never use it as a witnessed search term.
    prompted_subject: Option<String>,
    anchors: Vec<String>,
    asks_means: bool,
    asks_material: bool,
    asks_result: bool,
    asks_method: bool,
}

impl ActionQuestion {
    pub(super) fn addressed(input: &str, speaker: &str) -> Option<Self> {
        let names = |address: &str| address.trim().eq_ignore_ascii_case(speaker)
            || speaker.split_whitespace().next().is_some_and(|first| address.trim().eq_ignore_ascii_case(first));
        let text = input.split_once(',').filter(|(who, _)| names(who))
            .map_or(input, |(_, rest)| rest.trim());
        // The addressee may follow the question. It is not a subject
        // that has to occur in the witnessed event.
        if let Some((body, name)) = text.strip_suffix('?').and_then(|s| s.rsplit_once(',')) {
            if names(name) {
                return Self::parse(&format!("{}?", body.trim()));
            }
        }
        Self::parse(text)
    }

    pub(super) fn parse(input: &str) -> Option<Self> {
        let line = input.trim().strip_suffix('?')?;
        if line.contains(['?', '.', '!', ';', '"', '“', '”']) {
            return None;
        }
        let terms: Vec<_> = words(line).collect();
        let mut action = None;
        let mut prompted_subject = None;
        let mut asks_means = false;
        let mut asks_material = false;
        let mut immediate = false;
        let mut asks_result = false;
        let mut asks_method = false;
        let tail = match terms
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["what", "did", "i", "do", "with", subject @ ..]
            | ["can" | "could" | "would", "you", "remind", "me", "what", "i", "did", "with", subject @ ..] => subject.to_vec(),
            // The question names the purpose of a prop. The account can
            // express this relationship from either end ("used X as Y",
            // "folded X into Y", "made Y with X"). Preserve the account
            // verb and materials, never the question's suggested facts.
            ["what", "did", "i", "use", "as" | "for", role @ ..]
            | ["what", "did", "i", "turn", "into", role @ ..]
            | ["do", "you", "remember", "what", "i", "used", "as" | "for", role @ ..] => {
                asks_material = true;
                role.iter().copied().take_while(|w| *w != "for").collect()
            }
            ["what", "did", "i", "use", "to", _, object @ ..] => {
                asks_means = true;
                object.to_vec()
            }
            // A question about means can name the effect rather than the
            // player's gesture. Use its subject to locate their account.
            // Neither the effect nor the suggested verb is evidence.
            ["how", "did", "i", verb, tail @ ..]
                if matches!(tail.first(), Some(&("the" | "my" | "that" | "this" | "a" | "an"))) =>
            {
                asks_method = true;
                asks_result = matches!(*verb, "make" | "get");
                action = Some((*verb).to_owned());
                tail.to_vec()
            }
            ["where", "did", "i", verb, tail @ ..]
            | ["what", "did", "i", verb, tail @ ..]
                // The relation can be expressed many ways. Match the
                // verb in the witnessed clause instead of requiring a
                // particular preposition in the player's question.
                if !tail.is_empty() && !matches!(
                    *verb,
                    "tell" | "say" | "ask" | "promise" | "learn" | "think" | "mean"
                ) =>
            {
                action = Some((*verb).to_owned());
                tail.to_vec()
            }
            // With no object, the preceding player action is the only
            // possible spoken source. Do not turn an empty topic into
            // a wildcard search over old claims or completed work.
            ["what", "did", "you", "see" | "watch" | "notice", "me", "do"]
            | ["what", "did", "you", "just", "see" | "watch", "me", "do"]
            | ["do", "you", "remember", "what", "i", "just", "did"] => {
                immediate = true;
                Vec::new()
            }
            // "What did you see me put there?" asks about the
            // player's movement. Use the witnessed verb, never certify
            // the question's suggested location or an external result.
            ["what", "did", "you", "see" | "watch" | "notice", "me", verb, detail @ ..]
                if !matches!(*verb, "do" | "tell" | "say" | "ask" | "promise" | "learn" | "think" | "mean") =>
            {
                immediate = true;
                prompted_subject = detail.iter().rev().find(|s| voice_keyword(s)).map(|s| (*s).to_owned());
                action = Some((*verb).to_owned());
                Vec::new()
            }
            ["what", "did", "you", "see" | "watch", "me", "do", tail @ ..]
            | ["do", "you", "remember", "what", "i", "did", "with", tail @ ..] => tail.to_vec(),
            _ => return None,
        };
        let anchors: Vec<_> = tail
            .into_iter()
            .filter(|word| {
                voice_keyword(word)
                    || (word.len() == 3
                        && !matches!(
                            *word,
                            "the" | "you" | "her" | "his" | "our" | "for" | "and" | "was" | "did"
                        ))
            })
            .map(str::to_owned)
            .collect();
        (immediate || !anchors.is_empty()).then_some(Self { action, prompted_subject, anchors, asks_means, asks_material, asks_result, asks_method })
    }

    pub(super) fn immediate(&self) -> bool {
        self.anchors.is_empty()
    }

    pub(super) fn matches_subject(&self, text: &str) -> bool {
        let terms = words(text).collect::<Vec<_>>();
        self.anchors.iter().all(|anchor| terms.iter().any(|word| noun_key(word) == noun_key(anchor)))
    }

    pub(super) fn missing_topic(&self) -> Option<String> {
        self.prompted_subject.clone().or_else(|| (!self.immediate()).then(|| self.subject()))
    }

    pub(super) fn subject(&self) -> String {
        // Keep spatial relationships for matching but don't render a
        // preposition as part of a noun in a missing-witness answer.
        self.anchors.iter()
            .filter(|word| !matches!(word.as_str(), "between" | "beside" | "against" | "under" | "onto" | "over" | "from" | "into"))
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }

    // A previous suggestion can identify an account, never add deeds to
    // it. Require the normal checks against an actual first-person span.
    pub(super) fn tried_suggestion<'a>(
        &self,
        text: &'a str,
        previous: &str,
        suggestion: &str,
    ) -> Option<&'a str> {
        if !self.asks_method || !self.matches_subject(suggestion) {
            return None;
        }
        let performed = Self {
            action: None, prompted_subject: None, anchors: Vec::new(), asks_means: false,
            asks_result: false, asks_method: false, asks_material: false,
        }.clause(text)?;
        continues_idea(previous, suggestion, performed).then_some(performed)
    }

    // Use the subject of the adjacent exchange to *locate* the player's
    // statement. Keep the exact statement as evidence, even on a retry.
    pub(super) fn indirect_clause<'a>(
        &self,
        text: &'a str,
        previous: &str,
        response: &str,
    ) -> Option<&'a str> {
        let end = text.find(['.', '!', '?'])?;
        let clause = text[..=end].trim();
        if !clause.ends_with(" it.") || self.action.is_none() {
            return None;
        }
        let subject = words(&self.subject())
            .filter(|term| !words(clause).any(|word| &word == term))
            .collect::<Vec<_>>()
            .join(" ");
        if subject.is_empty()
            || !words(&subject).all(|word| {
                words(previous).any(|w| w == word) && words(response).any(|w| w == word)
            })
        {
            return None;
        }
        // The reply also needs to mention the player's contribution.
        if !words(clause).skip(2).any(|word| {
            voice_keyword(&word) && !words(previous).any(|w| w == word)
                && words(response).any(|w| w == word)
        }) {
            return None;
        }
        let stem = clause.strip_suffix(" it.")?.replace(" next to", " beside");
        self.clause(&format!("{stem} the {subject}."))?;
        Some(clause)
    }

    // A second way to identify the player's account is its final
    // spatial relation. "What did I ... around the ...?" can use
    // different wording. Retrieve the clause, never the queried verb.
    fn same_placement(&self, terms: &[String]) -> bool {
        let [relation, target, ..] = self.anchors.as_slice() else { return false; };
        if !matches!(relation.as_str(), "around" | "across" | "against" | "beside" | "under" | "onto" | "between" | "along") {
            return false;
        }
        let Some(at) = terms.iter().position(|word| word == relation) else { return false; };
        at >= 3 && !terms[..at].iter().any(|w| matches!(w.as_str(), "to" | "from" | "and"))
            && terms[at + 1..].iter().any(|w| noun_key(w) == noun_key(target))
    }

    // Only use the alternate reading for a causative question with a
    // subject and predicate. A compound noun can still match the direct
    // verb and full object instead. No proposed consequence is recorded.
    fn result_clause(&self, terms: &[String]) -> bool {
        let [subject @ .., _] = self.anchors.as_slice() else { return false; };
        self.asks_result && !subject.is_empty() && terms.iter().enumerate().any(|(at, word)| {
            at >= 3 && matches!(word.as_str(), "until" | "so")
                && terms[at + 1..].windows(subject.len() + 1).any(|span| {
                    subject.iter().zip(span).all(|(a, w)| noun_key(w) == noun_key(a))
                })
        })
    }

    fn material_relation(&self, terms: &[String]) -> bool {
        let Some(body) = terms.get(2..) else { return false; };
        body.iter().enumerate().any(|(i, relation)| {
            let (left, right) = (&body[..i], &body[i + 1..]);
            let (material, role) = match relation.as_str() {
                "as" | "into" | "for" => (left, right),
                "with" | "from" => (right, left),
                _ => return false,
            };
            material.iter().any(|w| w.len() >= 3 && !matches!(w.as_str(), "the" | "and" | "its" | "for"))
                && self.anchors.iter().all(|a| role.iter().any(|w| noun_key(w) == noun_key(a)))
        })
    }

    pub(super) fn clause<'a>(&self, text: &'a str) -> Option<&'a str> {
        text.split_inclusive(['.', '!', '?'])
            .map(str::trim)
            .map(|line| {
                // A transition before the actor changes the plan, not
                // the actor. Keep only the verbatim first-person span.
                let Some((lead, tail)) = line.split_once(char::is_whitespace) else { return line; };
                match lead.trim_end_matches(',').to_ascii_lowercase().as_str() {
                    "instead" | "then" | "next" | "now" => tail.trim_start(),
                    _ => line,
                }
            })
            .find(|clause| {
                if clause.is_empty()
                    || clause.ends_with('?')
                    || clause.chars().count() > 230
                    || clause.contains(['"', '“', '”', ';'])
                {
                    return false;
                }
                let terms: Vec<_> = words(clause).collect();
                let [actor, verb, ..] = terms.as_slice() else {
                    return false;
                };
                // Contractions such as I'll or I'd are intentions. A
                // statement about an attempt is not a statement of success.
                actor == "i" && clause.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("i"))
                    && verb.len() > 1 && !clause.replace('’', "'").to_lowercase().contains("n't ")
                    && !matches!(
                        verb.as_str(),
                        "said"
                            | "told"
                            | "ask"
                            | "asked"
                            | "think"
                            | "say"
                            | "promise"
                            | "am"
                            | "want"
                            | "can"
                            | "try" | "tried" | "intend" | "expect" | "consider"
                            | "should"
                    )
                    && !terms.iter().any(|word| {
                        matches!(
                            word.as_str(),
                            "if" | "would"
                                | "could"
                                | "might"
                                | "will"
                                | "not"
                                | "never"
                                | "pretend"
                                | "imagine"
                                | "wish"
                                | "hope"
                                | "planned"
                                | "plan"
                        )
                    })
                    // A purpose or an attempt ("I try to ...") is not
                    // the action itself. Keep coordinated player actions.
                    && (self.result_clause(&terms) || self.matches_subject(clause) && self.action.as_ref().is_none_or(|v| {
                        related(v, verb) || self.same_placement(&terms) || terms.windows(2).any(|pair| {
                            pair[0] == "and" && related(v, &pair[1])
                        })
                    }))
                    && (!self.asks_material || self.material_relation(&terms))
                    && (!self.asks_means || clause.rsplit_once(" to ").is_some_and(|(act, purpose)| {
                        words(act).count() >= 4 && self.matches_subject(purpose)
                    }))
            })
    }
}

pub(super) fn supports(source: &str, answer: &str) -> bool {
    let line = answer.to_lowercase();
    // A reported activity can be phrased as a gerund, including when
    // the past tense is irregular. Compare the verb only in its original
    // position and retain the whole complement, including spatial relations.
    // This is an account of speech, never a firsthand demonstration.
    if let Some(phrase) = line.strip_prefix("you described ")
        .or_else(|| line.strip_prefix("you mentioned "))
        .or_else(|| line.strip_prefix("i remember you describing "))
        .filter(|s| !s.starts_with("you "))
    {
        let Some(phrase) = phrase.strip_suffix('.') else { return false };
        if phrase.contains(['?', '!', '.', ';', '\n']) { return false; }
        let mut original = words(source);
        if original.next().as_deref() != Some("i") { return false; }
        let mut heard = words(phrase);
        let Some(base) = original.next() else { return false };
        let Some(action) = heard.next() else { return false };
        let Some(stem) = action.strip_suffix("ing") else { return false };
        if base.len() < 2 || !(stem == base
            || base.strip_suffix('e') == Some(stem)
            || stem.strip_prefix(&base).is_some_and(|last| last.len() == 1 && base.ends_with(last)))
        {
            return false;
        }
        let rest: Vec<_> = original.map(|w| if w == "my" { "your".to_owned() } else { w }).collect();
        return rest.iter().any(|w| voice_keyword(w)) && heard.eq(rest);
    }
    let Some(account) = [
        "you said ",
        "you told me ",
        "you described ",
        "you mentioned ",
        "i heard you say ",
        "i remember you saying ",
        "i remember you telling me ",
    ]
    .into_iter()
    .find_map(|prefix| line.strip_prefix(prefix)) else {
        return false;
    };
    if !answer.ends_with('.')
        || !account.starts_with("you ")
        || words(account).any(|word| matches!(word.as_str(), "i" | "me" | "my" | "we" | "our"))
    {
        return false;
    }
    let source: Vec<_> = words(source).collect();
    // Compare verb positions only. Do not let a noun elsewhere in a
    // statement license a new deed. The spoken source and witnesses are
    // still required regardless of inflection in the generated account.
    let mut answer: Vec<_> = words(account).collect();
    for i in 1..answer.len() {
        if i != 1 && answer[i - 1] != "and" {
            continue;
        }
        if let Some((_, base)) = source.iter().enumerate().find(|(at, word)| {
            (*at == 1 || *at > 1 && source[*at - 1] == "and")
                && crate::intent_guard::reported_past(&answer[i], word)
        }) {
            answer[i] = base.clone();
        }
    }
    // A question can locate a statement by the spatial relation.
    // It cannot substitute a different action for the one reported.
    if !source.get(1).is_some_and(|verb| answer.iter().any(|w| related(verb, w))) {
        return false;
    }
    // Retain the object a part belongs to. Dropping it after a
    // possessive can make the part sound like part of the player.
    if source.windows(3).any(|part| {
        part[0] == "of" && part[1] == "my" && !answer.iter().any(|w| related(&part[2], w))
    }) {
        return false;
    }
    // Permit tense and person changes, but no added object, actor or new deed.
    let common = "i you your my it the a an into on to with and in at of me heard remember saying said say told telling described describe mentioned that was were had have";
    let grounded = |word: &str| source.iter().any(|term| related(term, word));
    let evidence: Vec<_> = answer
        .iter()
        .filter(|word| !common.split_whitespace().any(|known| known == *word))
        .collect();
    evidence.iter().all(|word| grounded(word))
        && evidence
            .iter()
            .filter(|word| voice_keyword(word))
            .map(|word| noun_key(word))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            >= 2
}
