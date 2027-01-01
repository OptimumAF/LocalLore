use super::Fallback;
use locallore::host::creator_voice::WayfindingScene;
use locallore_local_runtime::{Generation, Role};
use serde_json::{json, Value};

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

fn connective(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "at"
            | "in"
            | "on"
            | "of"
            | "to"
            | "is"
            | "are"
            | "was"
            | "were"
            | "has"
            | "had"
            | "did"
            | "already"
            | "still"
    )
}

// An opening is a snapshot. It may include somebody else's dialogue, which
// cannot be retold as the resident's observation. Only unquoted, complete
// sentences from the already visibility-scoped place are candidates here.
pub(super) fn opening_sentences(place: &str) -> impl Iterator<Item = &str> {
    place
        .split(['"', '“', '”'])
        .step_by(2)
        // Single-quoted dialogue may end just before an independent
        // observation. Don't split at an apostrophe inside a contraction.
        .flat_map(|part| {
            let mut chunks = part.split('‘');
            let first = chunks.next().unwrap_or_default();
            std::iter::once(first).chain(chunks.filter_map(|quote| {
                quote.match_indices('’').find_map(|(i, _)| {
                    let after = &quote[i + '’'.len_utf8()..];
                    (quote[..i].ends_with(['.', '?', '!'])
                        && after.starts_with(char::is_whitespace))
                    .then_some(after)
                })
            }))
        })
        .flat_map(|part| part.split_inclusive(['.', '!', '?']))
        .map(str::trim)
        .filter(|line| line.ends_with('.') && line.len() <= 180)
}

/// The model can identify a short noun phrase from the part of a single
/// statement before the predicate in the question. A quoted reply, or a new
/// actor supplied by the model, cannot become a fresh first-person account.
fn subject_in<'a>(sentence: &'a str, anchors: &[&str]) -> Option<&'a str> {
    let mut words = tokens(sentence);
    let mut subject_words = Vec::new();
    loop {
        let word = words.next()?;
        if word.eq_ignore_ascii_case(anchors[0]) {
            break;
        }
        subject_words.push(word);
    }
    for anchor in &anchors[1..] {
        words.find(|word| word.eq_ignore_ascii_case(anchor))?;
    }
    while let Some(word) = subject_words.last() {
        if !["is", "are", "was", "were", "has", "had", "already", "still"]
            .contains(&word.to_lowercase().as_str())
        {
            break;
        }
        subject_words.pop();
    }
    let first = subject_words.first()?.to_lowercase();
    if [
        "i", "you", "she", "he", "it", "we", "they", "if", "when", "beyond", "behind", "beside",
    ]
    .contains(&first.as_str())
    {
        return None;
    }
    if subject_words.len() > 7
        || subject_words.iter().any(|word| {
            [
                "in", "at", "to", "if", "may", "might", "could", "would", "will", "not", "never",
                "says", "thinks", "heard",
            ]
            .contains(&word.to_lowercase().as_str())
        })
    {
        return None;
    }
    let end = subject_words.last()?;
    let length = end.as_ptr() as usize - sentence.as_ptr() as usize + end.len();
    let subject = sentence.get(..length)?.trim();
    (!subject.contains([',', ':', ';']) && !subject.chars().any(char::is_control))
        .then_some(subject)
}

/// A read or sightline question may refer to the surface in front of this
/// character. Leave other locations and hypothetical positions to the reader.
fn viewed_surface(question: &str) -> Option<&str> {
    let indirect_detail = [
        "can you make out what ",
        "could you make out what ",
        "can you see what ",
        "could you see what ",
        "can you read what ",
    ]
    .iter()
    .find_map(|lead| question.strip_prefix(lead))
    .and_then(|detail| {
        let (clause, medium) = detail.split_once(" on ")?;
        let subject_and_verb = tokens(clause).collect::<Vec<_>>();
        if !(2..=4).contains(&subject_and_verb.len())
            || !subject_and_verb.last().is_some_and(|word| {
                matches!(
                    *word,
                    "drew" | "wrote" | "sketched" | "painted" | "stamped" | "inscribed"
                )
            })
            || subject_and_verb
                .iter()
                .any(|word| matches!(*word, "never" | "not" | "if" | "might" | "would" | "nobody"))
        {
            return None;
        }
        Some(medium)
    });
    let surface = indirect_detail.or_else(|| {
        [
            "what is on ",
            "what’s on ",
            "what's on ",
            "what can you read on ",
            "what can you see on ",
            "what do you see on ",
            "what can you make out on ",
            "what can you read from ",
            "what's visible on ",
            "what is visible on ",
        ]
        .iter()
        .find_map(|lead| question.strip_prefix(lead))
    })?;
    let (surface, origin) = surface.split_once(" from ").unwrap_or((surface, "here"));
    if ![
        "here",
        "where you are",
        "where you're standing",
        "where you’re standing",
        "where you stand",
        "this spot",
        "this seat",
    ]
    .contains(&origin)
    {
        return None;
    }
    let medium = ["the ", "this ", "that ", "her ", "his ", "their ", "its "]
        .iter()
        .find_map(|article| surface.strip_prefix(article))?;
    let words = tokens(medium).collect::<Vec<_>>();
    (!words.is_empty()
        && words.len() <= 5
        && !words
            .iter()
            .any(|word| matches!(*word, "if" | "anything" | "or" | "and" | "behind")))
    .then_some(medium)
}

fn depiction_forms(noun: &str) -> Option<&'static [&'static str]> {
    Some(match noun {
        "drawing" => &["drew", "drawn", "draws"],
        "sketch" => &["sketched", "sketches"],
        "painting" => &["painted", "paints"],
        "illustration" | "picture" => &["drew", "drawn", "sketched", "painted", "depicts", "shows"],
        "inscription" | "writing" => &["wrote", "written", "writes", "inscribed"],
        _ => return None,
    })
}

fn knowledge_of_depiction(question: &str) -> Option<(&'static [&'static str], Option<&str>)> {
    let topic = ["what do you know about ", "what can you tell me about "]
        .iter()
        .find_map(|prefix| question.strip_prefix(prefix))?;
    // The timing of the conversation does not supply a second observation
    // or ask the speaker to perform the action in the subordinate clause.
    let topic = [" before you ", " before we "]
        .iter()
        .find_map(|cue| topic.split_once(cue).map(|(topic, _)| topic))
        .unwrap_or(topic);
    let (noun, medium) = topic
        .split_once(" on ")
        .map_or((topic, None), |(noun, medium)| {
            (noun, Some(medium.strip_prefix("the ").unwrap_or(medium)))
        });
    let noun = ["the ", "this ", "that "]
        .iter()
        .find_map(|article| noun.strip_prefix(article))?;
    Some((depiction_forms(noun)?, medium))
}

/// A literal opening detail can answer a question about what was depicted or
/// written. The shared snapshot identifies the object; it does not identify
/// an author when the prose leaves that person unnamed.
fn opening_object<'a>(opening: &'a str, question: &str) -> Option<(&'a str, &'a str)> {
    let visible_medium = viewed_surface(question);
    let knowledge = knowledge_of_depiction(question);
    let depicted_on = ["what do ", "what does "]
        .iter()
        .find_map(|prefix| question.strip_prefix(prefix))
        .and_then(|clause| {
            clause
                .split_once(" on ")
                .or_else(|| clause.split_once(" in "))
        })
        .and_then(|(subject, object)| {
            let subject = tokens(subject).last()?;
            let medium = [" show", " depict"]
                .iter()
                .find_map(|verb| object.strip_suffix(verb))?;
            let medium = medium.strip_prefix("the ").unwrap_or(medium);
            (matches!(
                subject,
                "lines" | "marks" | "drawing" | "sketch" | "picture" | "illustration"
            ) && !medium.is_empty())
            .then_some(medium)
        })
        .or(visible_medium)
        .or(knowledge.and_then(|(_, medium)| medium));
    let side = depicted_on.and_then(|medium| {
        let (face, rest) = medium.split_once(" of ")?;
        matches!(face, "front" | "back")
            .then_some((face, rest.strip_prefix("the ").unwrap_or(rest)))
    });
    let depicted_on = side.map(|(_, medium)| medium).or(depicted_on);
    let forms: &[&str] = if let Some((forms, _)) = knowledge {
        forms
    } else if visible_medium.is_some() {
        &[
            "drew",
            "drawn",
            "draws",
            "sketched",
            "painted",
            "depicts",
            "shows",
            "reads",
            "wrote",
            "written",
            "stamped",
            "inscribed",
        ]
    } else if depicted_on.is_some() {
        &[
            "drew", "drawn", "draws", "sketched", "painted", "depicts", "shows",
        ]
    } else if let Some(prompt) = [
        "what did ",
        "what shape did ",
        "what picture did ",
        "what words did ",
    ]
    .iter()
    .find_map(|prefix| question.strip_prefix(prefix))
    {
        let clause = prompt
            .split_once(" on ")
            .map_or(prompt, |(clause, _)| clause);
        match tokens(clause).last()? {
            "draw" => &["drew", "drawn", "draws"],
            "sketch" => &["sketched", "sketches"],
            "paint" => &["painted", "paints"],
            "write" => &["wrote", "written", "writes"],
            "inscribe" => &["inscribed", "inscribes"],
            _ => return None,
        }
    } else {
        let medium = [
            "what shape do you see ",
            "what picture do you see ",
            "what do you see ",
        ]
        .iter()
        .find_map(|prefix| question.strip_prefix(prefix))?
        .strip_prefix("on ")
        .or_else(|| {
            question
                .split_once(" you see in ")
                .map(|(_, medium)| medium)
        })?;
        depiction_forms(tokens(medium).last()?)?
    };
    let mut previous = None;
    let mut matches = opening_sentences(opening).filter_map(|line| {
        let before = previous.replace(line);
        if let Some(medium) = depicted_on {
            if let Some((face, _)) = side {
                let lower = line.to_lowercase();
                if ![format!("on the {face} "), format!("on its {face} ")]
                    .iter()
                    .any(|p| lower.contains(p))
                {
                    return None;
                }
            }
            let names_medium = |text: &str| {
                let parts = tokens(medium).collect::<Vec<_>>();
                !parts.is_empty()
                    && tokens(&text.to_lowercase())
                        .collect::<Vec<_>>()
                        .windows(parts.len())
                        .any(|words| words == parts.as_slice())
            };
            let on_its_surface = ["on the back ", "on the front ", "on its surface "]
                .iter()
                .any(|lead| line.to_lowercase().starts_with(lead));
            if !(names_medium(line) || on_its_surface && before.is_some_and(names_medium)) {
                return None;
            }
        }
        let mut words = tokens(line);
        let mut negated = false;
        let verb = words.find(|word| {
            negated |= matches!(
                word.to_ascii_lowercase().as_str(),
                "never" | "not" | "didn" | "hadn"
            );
            forms.iter().any(|f| word.eq_ignore_ascii_case(f))
        })?;
        let start = verb.as_ptr() as usize - line.as_ptr() as usize + verb.len();
        let object = line.get(start..)?.trim().trim_end_matches('.');
        let first = tokens(object).next()?.to_ascii_lowercase();
        (!negated
            && !matches!(first.as_str(), "it" | "them" | "on" | "at" | "in" | "over")
            && object.len() <= 125)
            .then_some((line, object))
    });
    matches.next().filter(|_| matches.next().is_none())
}

const OPENING_LOOKBACK: &[&str] = &[
    "when we arrived",
    "when we got here",
    "at the start",
    "at the beginning",
    "when i arrived",
    "when i came in",
];

fn sound_source_question(question: &str) -> Option<(&'static str, &'static str, Vec<&str>)> {
    let question = OPENING_LOOKBACK
        .iter()
        .find_map(|cue| {
            question
                .strip_suffix(cue)
                .filter(|head| head.ends_with(char::is_whitespace))
                .or_else(|| {
                    question
                        .strip_prefix(cue)
                        .and_then(|tail| tail.trim_start().strip_prefix(','))
                })
        })
        .unwrap_or(question);
    let mut words = tokens(question);
    if words.next()? != "who" {
        return None;
    }
    let verb = match words.next()? {
        "was" | "were" => words.next()?,
        verb => verb,
    };
    let (present, past) = match verb {
        "clapped" | "clapping" => ("claps", "clapped"),
        "applauded" | "applauding" => ("applauds", "applauded"),
        "knocked" | "knocking" => ("knocks", "knocked"),
        "laughed" | "laughing" => ("laughs", "laughed"),
        "cried" | "crying" => ("cries", "cried"),
        "shouted" | "shouting" => ("shouts", "shouted"),
        "whistled" | "whistling" => ("whistles", "whistled"),
        "rang" | "ringing" => ("rings", "rang"),
        "sang" | "singing" => ("sings", "sang"),
        _ => return None,
    };
    let qualifier: Vec<_> = words
        .skip_while(|word| matches!(*word, "the" | "a" | "an"))
        .collect();
    (!qualifier.iter().any(|word| {
        matches!(
            *word,
            "now" | "later" | "if" | "would" | "might" | "again" | "after" | "before" | "today"
        )
    }))
    .then_some((present, past, qualifier))
}

pub(super) fn explicitly_recalls_opening_sound(draft: &str) -> bool {
    let lower = draft.to_lowercase();
    let question = lower.trim_end().strip_suffix('?');
    question.is_some_and(|question| {
        OPENING_LOOKBACK.iter().any(|cue| question.contains(cue))
            && (tokens(question).any(|word| matches!(word, "hear" | "heard" | "hearing"))
                || sound_source_question(question.rsplit(',').next().unwrap_or(question)).is_some())
    })
}

/// The opening identifies only what its unquoted shared account establishes.
/// The action can be placed in the past without inventing who witnessed it.
fn opening_sound_source<'a>(opening: &'a str, question: &str) -> Option<OpeningAnswer<'a>> {
    let (present, past, qualifier) = sound_source_question(question)?;
    let mut candidates = opening_sentences(opening).filter_map(|fact| {
        let lower = fact.to_lowercase();
        let fact_words: Vec<_> = tokens(&lower).collect();
        if fact_words.iter().any(|word| {
            matches!(
                *word,
                "not"
                    | "never"
                    | "might"
                    | "could"
                    | "would"
                    | "if"
                    | "hears"
                    | "heard"
                    | "says"
                    | "said"
            )
        }) || !qualifier.is_empty()
            && !fact_words
                .windows(qualifier.len())
                .any(|terms| terms == qualifier.as_slice())
        {
            return None;
        }
        let verb = tokens(fact)
            .find(|word| word.eq_ignore_ascii_case(present) || word.eq_ignore_ascii_case(past))?;
        let start = verb.as_ptr() as usize - fact.as_ptr() as usize;
        let subject = tokens(&fact[..start]).last()?.to_ascii_lowercase();
        let spoken = format!("{}{}{}", &fact[..start], past, &fact[start + verb.len()..]);
        let opening = format!("At the start: {spoken}");
        let options = if matches!(
            subject.as_str(),
            "someone" | "somebody" | "something" | "bell" | "chime"
        ) {
            [
                format!("{opening} I don't know who it was."),
                format!("I don't know who it was. {opening}"),
            ]
        } else {
            [opening, format!("{spoken} That was at the start.")]
        };
        Some(OpeningAnswer { fact, options })
    });
    candidates.next().filter(|_| candidates.next().is_none())
}

/// A question about other sounds asks for the limit of the account. An
/// authored reaction establishes that cue, never the silence of everyone else.
fn opening_sound<'a>(opening: &'a str, question: &str) -> Option<(&'a str, bool)> {
    let phrasing = tokens(question).collect::<Vec<_>>();
    let hears = phrasing
        .iter()
        .any(|word| matches!(*word, "hear" | "heard" | "hearing"));
    let describes_sound = phrasing.iter().any(|word| {
        matches!(
            *word,
            "sound"
                | "sounds"
                | "noise"
                | "noises"
                | "reaction"
                | "voice"
                | "clap"
                | "whistle"
                | "knock"
        )
    }) || question.starts_with("what did you hear")
        && !phrasing.contains(&"about");
    let direct = describes_sound
        && matches!(phrasing.first(), Some(&"what" | &"which" | &"whose"))
        && (hears || question.contains("came through") || question.contains("just sound"))
        && !phrasing.iter().any(|word| {
            matches!(
                *word,
                "say" | "said" | "told" | "tell" | "if" | "would" | "might"
            )
        });
    let asks_exclusivity = phrasing.contains(&"only")
        && phrasing
            .iter()
            .any(|word| matches!(*word, "person" | "sound" | "voice" | "noise" | "reaction"))
        && !phrasing
            .iter()
            .any(|word| matches!(*word, "say" | "said" | "told" | "tell"));
    let asks_beyond = phrasing
        .iter()
        .any(|word| matches!(*word, "besides" | "else" | "other"))
        || question.contains(" apart from ")
        || asks_exclusivity;
    if !(hears && asks_beyond || direct) {
        return None;
    }
    let named = [" besides ", " apart from ", " other than "]
        .iter()
        .find_map(|qualifier| question.split_once(qualifier).map(|(_, rest)| rest))
        .or_else(|| asks_exclusivity.then_some(question));
    let query = named.unwrap_or(question);
    let mut candidates = opening_sentences(opening).filter(|fact| {
        let lower = fact.to_lowercase();
        let words: Vec<_> = tokens(&lower).collect();
        const SOUND: &[&str] = &[
            "clap",
            "claps",
            "clapped",
            "applauds",
            "applauded",
            "laughs",
            "laughed",
            "cries",
            "cried",
            "shouts",
            "shouted",
            "whispers",
            "whispered",
            "rings",
            "rang",
            "rattles",
            "rattled",
            "creaks",
            "creaked",
            "hums",
            "hummed",
            "sings",
            "sang",
            "knocks",
            "knocked",
            "whistles",
            "whistled",
        ];
        !words
            .iter()
            .any(|word| matches!(*word, "not" | "never" | "might" | "could" | "would"))
            && words.iter().any(|word| SOUND.contains(word))
            && (named.is_none()
                || tokens(query)
                    .filter(|word| word.len() >= 3 && !connective(word))
                    .any(|word| words.contains(&word)))
    });
    candidates
        .next()
        .filter(|_| candidates.next().is_none())
        .map(|fact| (fact, asks_beyond))
}

fn opening_comparison<'a>(opening: &'a str, question: &str) -> Option<OpeningAnswer<'a>> {
    let (comparison, other) = question.split_once(" or ")?;
    let comparison = comparison
        .trim_end_matches([',', ' '])
        .rsplit(',')
        .next()?
        .trim();
    let subject = ["did either ", "did both ", "were both ", "was either "]
        .into_iter()
        .find_map(|prefix| comparison.strip_prefix(prefix))?;
    let noun = tokens(subject).next()?;
    if matches!(noun, "of" | "one" | "you" | "they") {
        return None;
    }
    let named = |text: &str| {
        tokens(text).any(|word| {
            word.to_ascii_lowercase().trim_end_matches('s') == noun.trim_end_matches('s')
        })
    };
    let mut facts = opening_sentences(opening).filter(|fact| named(fact));
    let fact = facts.next()?;
    if facts.next().is_some() {
        return None;
    }
    let fact_terms = tokens(fact)
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    // If the prose already uses a term from either answer, the comparison
    // may have a known answer. Leave that to the direct grounded routes.
    if tokens(comparison).chain(tokens(other)).any(|word| {
        word.len() >= 4
            && !named(word)
            && !matches!(
                word,
                "both" | "either" | "your" | "against" | "when" | "just"
            )
            && fact_terms.iter().any(|fact_term| fact_term == word)
    }) {
        return None;
    }
    Some(OpeningAnswer {
        fact,
        options: [
            "I couldn’t tell which happened. We can check both before we go on.".into(),
            format!(
                "I can’t say which it was. Let’s check the {noun} before we assume either answer."
            ),
        ],
    })
}

/// Answer how an object arrived from a unique, visible movement of the
/// named object itself. A person's motive or ownership needs other evidence.
// An operator may be addressed by name as well as "you". Keep the
// verb, object and optional location in the same witnessed clause.
fn own_opening_object<'a>(opening: &'a str, speaker: &str, q: &str) -> Option<OpeningAnswer<'a>> {
    let clause = q.strip_prefix("what did ")?;
    let name = speaker.to_lowercase();
    let first = name.split_whitespace().next()?;
    let action = ["you", name.as_str(), first]
        .into_iter()
        .find_map(|who| clause.strip_prefix(who)?.strip_prefix(' '))?;
    let mut request = tokens(action);
    let verb = request.next()?;
    if !matches!(
        verb,
        "hold"
            | "catch"
            | "pick"
            | "carry"
            | "lift"
            | "put"
            | "set"
            | "place"
            | "drop"
            | "raise"
            | "lower"
            | "open"
            | "close"
            | "touch"
    ) {
        return None;
    }
    let mut terms = request.peekable();
    if verb == "pick" {
        terms.next_if_eq(&"up")?;
    }
    let terms: Vec<_> = terms.collect();
    if !terms.is_empty()
        && (!matches!(
            terms[0],
            "in" | "on" | "with" | "by" | "at" | "from" | "under"
        ) || terms.len() < 2)
    {
        return None;
    }
    let mut found = opening_sentences(opening).filter_map(|fact| {
        let rest = [speaker, speaker.split_whitespace().next()?]
            .into_iter()
            .find_map(|who| fact.strip_prefix(who)?.strip_prefix(' '))?;
        let (predicate, object) = rest.split_once(' ')?;
        let present = match verb {
            "carry" => "carries".into(),
            "catch" | "touch" => format!("{verb}es"),
            _ => format!("{verb}s"),
        };
        if predicate != present {
            return None;
        }
        let object = if verb == "pick" {
            object.strip_prefix("up ")?
        } else {
            object
        };
        let at = [
            " in ", " with ", " under ", " by ", " from ", " on ", " at ",
        ]
        .iter()
        .filter_map(|p| object.find(p))
        .min()
        .unwrap_or(object.len());
        let (item, location) = object.split_at(at);
        let mut words = tokens(location);
        let placed = terms.is_empty()
            || (words.next() == Some(terms[0])
                && terms[1..]
                    .iter()
                    .filter(|w| !matches!(**w, "one" | "the" | "your" | "a" | "an"))
                    .all(|w| words.any(|word| word.eq_ignore_ascii_case(w))));
        let item = item.trim_end_matches('.');
        if item.is_empty()
            || item.len() > 70
            || item.contains([',', ';'])
            || tokens(item).any(|w| {
                matches!(
                    w,
                    "if" | "not" | "and" | "or" | "his" | "her" | "their" | "my"
                )
            })
        {
            return None;
        }
        let mut chars = item.chars();
        let response = format!("{}{}.", chars.next()?.to_uppercase(), chars.as_str());
        if !placed {
            if location.is_empty()
                || tokens(location)
                    .any(|w| matches!(w, "her" | "his" | "their" | "and" | "but" | "while" | "if"))
            {
                return None;
            }
            let observed = object.trim_end_matches('.');
            return Some(OpeningAnswer {
                fact,
                options: [
                    format!("I can only vouch for {observed}."),
                    format!("What I remember is {observed}."),
                ],
            });
        }
        Some(OpeningAnswer {
            fact,
            options: [response, format!("I remember {item}.")],
        })
    });
    let answer = found.next()?;
    found.next().is_none().then_some(answer)
}

fn past_arrival(verb: &str) -> Option<&'static str> {
    Some(match verb.to_ascii_lowercase().as_str() {
        "slides" | "slid" => "slid",
        "rolls" | "rolled" => "rolled",
        "drifts" | "drifted" => "drifted",
        "floats" | "floated" => "floated",
        "falls" | "fell" => "fell",
        "drops" | "dropped" => "dropped",
        "comes" | "came" => "came",
        _ => return None,
    })
}

fn visible_arrival<'a>(fact: &'a str, verb: &'a str) -> Option<(&'static str, &'a str)> {
    let past = past_arrival(verb)?;
    let start = verb.as_ptr() as usize - fact.as_ptr() as usize + verb.len();
    let path = fact.get(start..)?.trim().strip_suffix('.')?;
    let mut route = tokens(path);
    if !matches!(
        route.next()?,
        "under"
            | "through"
            | "from"
            | "out"
            | "down"
            | "into"
            | "across"
            | "off"
            | "over"
            | "along"
            | "past"
    ) || path.len() > 90
        || path.contains([',', ':', ';'])
        || route.any(|word| {
            matches!(
                word,
                "and" | "or" | "then" | "if" | "not" | "never" | "maybe"
            )
        })
    {
        return None;
    }

    Some((past, path))
}

// The arrival of an object doesn't identify its sender. Only use a
// unique unquoted arrival in the speaker's visible opening. A later turn
// may have supplied a better source, so this is first-turn evidence only.
fn sender_question(q: &str) -> bool {
    let mut words = tokens(q);
    if matches!(
        (words.next(), words.next()),
        (Some("what"), Some("did" | "has" | "have"))
    ) {
        return words.take(6).any(|w| {
            matches!(
                w,
                "leave"
                    | "left"
                    | "send"
                    | "sent"
                    | "deliver"
                    | "delivered"
                    | "bring"
                    | "brought"
                    | "drop"
                    | "dropped"
            )
        });
    }
    let q = ["do we know ", "do you know ", "can you tell "]
        .iter()
        .find_map(|p| q.strip_prefix(p))
        .unwrap_or(q);
    matches!(
        tokens(q).collect::<Vec<_>>().as_slice(),
        [
            "who",
            "sent" | "left" | "delivered" | "brought" | "dropped" | "slipped" | "slid",
            ..
        ]
    )
}

// A short reference can omit an adjective while retaining the path and
// destination. Every stated word must still occur in order.
fn names_route(question: &str, evidence: &str) -> bool {
    let Some((_, route)) = question.split_once(" it ") else {
        return false;
    };
    let mut seen = tokens(evidence);
    tokens(route).count() >= 2
        && tokens(route).last().is_some_and(|last| {
            tokens(evidence)
                .last()
                .is_some_and(|end| end.eq_ignore_ascii_case(last))
        })
        && tokens(route).all(|term| seen.any(|word| word.eq_ignore_ascii_case(term)))
}

fn attributed_arrival<'a>(opening: &'a str, question: &str) -> Option<OpeningAnswer<'a>> {
    if !sender_question(question)
        || tokens(question).any(|w| {
            matches!(
                w,
                "or" | "and" | "if" | "why" | "before" | "after" | "instead"
            )
        })
        || tokens(opening).any(|w| {
            matches!(
                w.to_lowercase().as_str(),
                "sent" | "left" | "delivered" | "brought" | "dropped" | "sender" | "signed"
            )
        })
    {
        return None;
    }
    let mut arrivals = opening_sentences(opening).filter_map(|fact| {
        let mut subject = Vec::new();
        let mut words = tokens(fact).take(6);
        let verb = words.find(|word| {
            if past_arrival(word).is_some() {
                return true;
            }
            subject.push(word.to_lowercase());
            false
        })?;
        if !matches!(subject.first()?.as_str(), "a" | "an" | "the") || subject.len() < 2 {
            return None;
        }
        let (past, path) = visible_arrival(fact, verb)?;
        if tokens(path).any(|w| matches!(w, "from" | "by")) {
            return None;
        }
        let offset = verb.as_ptr() as usize - fact.as_ptr() as usize;
        let item = fact.get(..offset)?.trim();
        let visible = format!("{item} {past} {path}.");
        Some((
            OpeningAnswer {
                fact,
                options: [visible, format!("It {past} {path}.")],
            },
            subject.pop()?,
            path,
        ))
    });
    let (answer, object, path) = arrivals.next()?;
    if arrivals.next().is_some() {
        return None;
    }
    if question.contains("who ")
        && !tokens(question).any(|word| word == object)
        && !question.ends_with(" it")
        && !names_route(question, path)
    {
        return None;
    }
    Some(answer)
}

fn opening_arrival<'a>(opening: &'a str, question: &str) -> Option<OpeningAnswer<'a>> {
    let rest = question.strip_prefix("how did ")?;
    let object = [" reach you", " get to you", " get here", " arrive here"]
        .into_iter()
        .find_map(|suffix| rest.strip_suffix(suffix))?;
    let article = |word: &str| matches!(word, "a" | "an" | "the" | "this" | "that");
    let name: Vec<_> = tokens(object).skip_while(|word| article(word)).collect();
    if !(1..=5).contains(&name.len())
        || name.iter().any(|word| matches!(*word, "it" | "or" | "and"))
    {
        return None;
    }
    let mut arrivals = opening_sentences(opening).filter_map(|fact| {
        let mut words = tokens(fact).peekable();
        if words
            .peek()
            .is_some_and(|word| article(&word.to_ascii_lowercase()))
        {
            words.next();
        }
        for part in &name {
            if !words.next()?.eq_ignore_ascii_case(part) {
                return None;
            }
        }
        let verb = words.next()?;
        let (past, path) = visible_arrival(fact, verb)?;
        Some(OpeningAnswer {
            fact,
            options: [
                format!("It {past} {path}."),
                format!("As far as I can tell, it {past} {path}."),
            ],
        })
    });
    arrivals.next().filter(|_| arrivals.next().is_none())
}

pub(super) struct OpeningAnswer<'a> {
    fact: &'a str,
    options: [String; 2],
}

impl OpeningAnswer<'_> {
    pub(super) fn grounded_line(&self) -> &str {
        &self.options[0]
    }

    pub(super) fn speak(
        &self,
        speaker: &str,
        draft: &str,
        mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    ) -> Result<String, Fallback> {
        let source = question_for_speaker(speaker, draft)
            .and_then(|q| attributed_arrival(self.fact, &q.to_lowercase()));
        if source.is_some_and(|answer| answer.options[0] == self.options[0]) {
            let visible = &self.options[0];
            let raw = generate(Generation {
                role: Role::Narrator,
                prompt:format!("Someone asks {}. You only saw this: {}. In your own words, express uncertainty about who sent it. A short first-person sentence, no names, no extra evidence. JSON text.",json!(draft),json!(visible)),
                max_tokens:66,
                schema:Some(json!({"type":"object","properties":{"text":{"type":"string","pattern":"^I [a-zA-Z ,’'-]{8,98}[.]$"}},"required":["text"],"additionalProperties":false})),
            })?;
            let value: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
            let line = value["text"].as_str().ok_or(Fallback::WordingRejected)?;
            let lower = line.to_lowercase().replace('’', "'");
            if ![
                "don't know",
                "do not know",
                "not sure",
                "can't tell",
                "couldn't tell",
                "didn't see",
                "not certain",
                "no idea",
                "cannot tell",
                "unsure",
            ]
            .iter()
            .any(|w| lower.contains(w))
                || !tokens(&lower).any(|w| matches!(w, "who" | "sender" | "whose" | "source"))
                || lower.contains([',', ';'])
                || tokens(&lower).any(|word| {
                    matches!(word, "but" | "although" | "because" | "probably" | "maybe")
                })
                || tokens(line).skip(1).any(|word| {
                    word.chars().next().is_some_and(char::is_uppercase)
                        && !tokens(visible).any(|seen| seen.eq_ignore_ascii_case(word))
                })
            {
                return Err(Fallback::WordingRejected);
            }
            return Ok(format!("{visible} {line}"));
        }
        if question_for_speaker(speaker, draft)
            .is_some_and(|q| placement_and_evidence(&q.to_lowercase()).is_some())
        {
            if let Some(question) = super::free_voice::follow(
                speaker,
                "",
                self.fact,
                "Ask what the visitor would like to test next. No results yet.",
                &mut generate,
            ) {
                return Ok(format!("{} {question}", self.options[0]));
            }
        }
        if draft.matches('?').count() == 2 && visible_cue(self.fact, speaker, draft).is_some() {
            // The observation is verbatim opening evidence. Only generate a
            // prospective reply to the proposal. No cue has been given yet.
            let prompt = format!(
                "Speak as {speaker}. The visitor asks {}. Your observation is {}. Follow it with one practical question inviting them to try their proposed cue. Respect their constraints. Do not claim it works or say anyone saw it.",
                json!(draft), json!(self.fact)
            );
            // Anchor the proposed action, including any modifier such as
            // a hand count. Only narrow the form for a short literal phrase.
            let proposal = draft
                .split_once('?')
                .and_then(|(_, p)| question_for_speaker(speaker, p))
                .unwrap_or_default()
                .to_lowercase();
            let anchor = proposal
                .split_whitespace()
                .skip(2)
                .collect::<Vec<_>>()
                .join(" ");
            if let Some(ask) = super::free_voice::follow(
                speaker, "", &format!("Your partner offers to {anchor}."),
                &format!("Ask your partner directly to show you how they would {anchor}. Include the details, but use your own words."), &mut generate
            ) {
                let lower=ask.to_lowercase();
                let keeps_constraint=tokens(&anchor)
                    .filter(|w| !matches!(*w, "use"|"try"|"a"|"the"|"with"|"give"|"make"|"signal"|"cue"))
                    .all(|w| tokens(&lower).any(|word|word==w));
                if keeps_constraint && tokens(&lower).any(|w|matches!(w,"hand"|"signal"|"cue"|"gesture"|"wave"))
                    && !lower.contains("why did") {
                    return Ok(format!("{} {ask}",self.fact));
                }
            }
            let pattern = if !anchor.is_empty()
                && anchor.len() <= 54
                && anchor
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '-')
            {
                format!(
                    r"^(Could you|Can you|Would you|Shall we|Could we|Can we) {anchor}( first| now| once| so I can check| so I can see it|)[?]$"
                )
            } else {
                r"^(Could you|Can you|Would you|Shall we|Could we|Can we) (try|show|test|give|use|demonstrate|practice) [^.!?\n]{3,82}[?]$".into()
            };
            let raw = generate(Generation {
                role: Role::Narrator,
                prompt,
                max_tokens: 76,
                schema: Some(json!({
                    "type":"object","properties":{"question":{"type":"string",
                        "pattern":pattern}},
                    "required":["question"],"additionalProperties":false
                })),
            })?;
            let response: Value =
                serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
            if let Some(question) = response["question"].as_str() {
                let lower = question.to_lowercase();
                if tokens(&lower)
                    .any(|w| matches!(w, "cue" | "gesture" | "wave" | "signal" | "hand"))
                    && !question.contains(['"', '“', '[', '<', '*', '\n'])
                {
                    return Ok(format!("{} {question}", self.fact));
                }
            }
        }
        let prompt = format!("You are {speaker}. The scene opened with this shared visible fact: {}. The visitor asks {}. Decide how to answer within that evidence. Choose first for {} or second for {}.",
            json!(self.fact), json!(draft), json!(self.options[0]), json!(self.options[1]));
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 22,
            schema: Some(json!({
                "type":"object","properties":{"answer":{"enum":["first", "second"]}},
                "required":["answer"],"additionalProperties":false
            })),
        })?;
        let response: Value = serde_json::from_str(&raw).map_err(|_| Fallback::WordingRejected)?;
        match response["answer"].as_str() {
            Some("first") => Ok(self.options[0].clone()),
            Some("second") => Ok(self.options[1].clone()),
            _ => Err(Fallback::WordingRejected),
        }
    }
}

/// Use the attributed movement verbatim. The player decides what it meant.
pub(super) fn witnessed_gesture<'a>(
    motion: &'a str,
    speaker: &str,
    draft: &str,
) -> Option<OpeningAnswer<'a>> {
    let question = question_for_speaker(speaker, draft)?.to_lowercase();
    let subject = [
        "do you remember ",
        "can you recall ",
        "can you remind me ",
        "could you remind me ",
        "would you remind me ",
        "did you see ",
        "do you recall ",
        "did you notice ",
    ]
    .iter()
    .find_map(|p| question.strip_prefix(p))?;
    if !motion.starts_with("you ")
        || motion.len() > 140
        || !tokens(subject).any(|w| w == "i" || w == "my")
        || tokens(subject).any(|w| {
            matches!(
                w,
                "not" | "if" | "instead" | "but" | "why" | "when" | "where"
            )
        })
        || !tokens(subject).any(|w| {
            w.len() >= 3
                && !matches!(w, "the" | "your" | "you" | "with" | "was" | "that")
                && tokens(motion).any(|m| m.eq_ignore_ascii_case(w))
        })
    {
        return None;
    }
    Some(OpeningAnswer {
        fact: motion,
        options: [
            format!("I remember what I saw: {motion}. What did you mean by it?"),
            format!("I saw that {motion}. Should I watch for it again?"),
        ],
    })
}

pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    line_for(scene_choices(scene, draft)?, scene, draft, generate)
}

pub(super) fn line_for(
    answer: OpeningAnswer<'_>,
    scene: &WayfindingScene,
    draft: &str,
    generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let line = answer.speak(&scene.speaker, draft, generate).ok()?;
    let wire = json!({"act":"respond","basis":answer.fact,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Ask about the opening"))
}

// Only use the cast the reader can see. A person named in a proposal or a
// relayed story may be reachable without having joined the conversation.
fn visible_presence(
    question: &str,
    speaker: &str,
    here: &[String],
    exits: &[(String, Vec<String>)],
) -> Option<[String; 2]> {
    let ask = question.strip_prefix("is ")?;
    let target = [
        " here with us",
        " here",
        " with us",
        " in the room",
        " around",
    ]
    .into_iter()
    .find_map(|suffix| ask.strip_suffix(suffix))?
    .trim_end_matches(" still")
    .trim_end_matches(" already");
    let matches = |name: &str| {
        name.to_lowercase() == target
            || name
                .split_whitespace()
                .next()
                .is_some_and(|first| first.to_lowercase() == target)
    };
    // A full helper list can be truncated, leaving a namesake out of view.
    if here.len() >= 6 || target.is_empty() || matches(speaker) {
        return None;
    }
    let mut people = here
        .iter()
        .map(|name| (name, true))
        .chain(
            exits
                .iter()
                .flat_map(|(_, names)| names.iter().map(|name| (name, false))),
        )
        .filter(|(name, _)| matches(name));
    let (name, present) = people.next()?;
    if people.next().is_some() {
        return None;
    }
    Some(if present {
        [
            format!("Yes, {name} is here."),
            format!("{name} is here with us."),
        ]
    } else {
        [
            format!("I don’t see {name} here."),
            format!("No, {name} isn’t here with us."),
        ]
    })
}

// Rehearsing an offer doesn't deliver it or assume it is wanted.
fn before_offering(question: &str) -> Option<[String; 2]> {
    let rest = question
        .strip_prefix("what should i ask ")
        .or_else(|| question.strip_prefix("what could i ask "))?;
    let (recipient, offer) = rest.split_once(" before i offer ")?;
    let item = ["them the ", "him the ", "her the "]
        .into_iter()
        .find_map(|prefix| offer.strip_prefix(prefix))?;
    let simple = |phrase: &str| {
        (1..=5).contains(&phrase.split_whitespace().count())
            && phrase
                .chars()
                .all(|c| c.is_alphabetic() || c == ' ' || c == '-')
            && !phrase
                .split_whitespace()
                .any(|w| matches!(w, "and" | "or" | "unless" | "if" | "but" | "then" | "to"))
    };
    if !simple(recipient) || !simple(item) || item.len() > 48 {
        return None;
    }
    Some([
        format!("I’d ask, “Would the {item} work for you, or would you prefer something else?”"),
        format!("Try asking, “What would you need for the {item} to work for you?”"),
    ])
}

// An optional, prospective preface can accompany a request for wording.
// Don't strip a performed action, a quote or a question directed elsewhere.
fn offer_question<'a>(speaker: &str, draft: &'a str) -> Option<&'a str> {
    if let Some(single) = question_for_speaker(speaker, draft) {
        return Some(single);
    }
    let (lead, question) = draft.trim().split_once('.')?;
    let plan = if let Some((name, rest)) = lead.split_once(',') {
        let short = speaker.split_whitespace().next()?;
        if ![short, speaker]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(name.trim()))
        {
            return None;
        }
        rest.trim()
    } else {
        lead.trim()
    };
    let plan = plan.to_lowercase();
    let words = plan.strip_prefix("i can ")?;
    if !words.chars().all(|c| c.is_alphabetic() || c == ' ')
        || words
            .split_whitespace()
            .any(|w| matches!(w, "and" | "but" | "then" | "if"))
    {
        return None;
    }
    question_for_speaker(speaker, question.trim())
}

pub(super) fn rehearse_offer(
    scene: &WayfindingScene,
    draft: &str,
    generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = offer_question(&scene.speaker, draft)?.to_lowercase();
    let options = before_offering(&question)?;
    let answer = OpeningAnswer {
        fact: &scene.here,
        options,
    };
    let line = answer.speak(&scene.speaker, draft, generate).ok()?;
    let wire = json!({"act":"respond","original":draft,"line":line});
    Some(format!("Open scene: {wire}"))
}

// Direct orientation questions can arrive in the middle of a rehearsal.
// Answer from the current room or a single count in its shared opening,
// never by treating a previous motion as the answer or claiming inventory.
pub(super) fn orientation<'a>(
    scene: &'a WayfindingScene,
    draft: &str,
) -> Option<OpeningAnswer<'a>> {
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let place = question
        .trim_end_matches(" right now")
        .trim_end_matches(" now");
    if let Some(options) =
        visible_presence(place, &scene.speaker, &scene.present_helpers, &scene.exits)
    {
        return Some(OpeningAnswer {
            fact: &scene.here,
            options,
        });
    }
    if matches!(
        place,
        "where are we" | "where am i" | "what room are we in" | "where are we standing"
    ) {
        return Some(OpeningAnswer {
            fact: &scene.here,
            options: [
                format!("{}.", scene.here),
                format!("Right here — {}.", scene.here),
            ],
        });
    }
    if let Some(opening) = scene.opening_evidence.as_deref() {
        // Speak only about the explicitly named side of an observed object.
        // Do not turn an unknown front into a description of the back.
        if viewed_surface(&question).is_some_and(|surface| {
            surface.starts_with("back of ") || surface.starts_with("front of ")
        }) {
            if let Some((fact, object)) = opening_object(opening, &question) {
                return Some(OpeningAnswer {
                    fact,
                    options: [format!("It shows {object}."), format!("{object}.")],
                });
            }
            let (side, item) = viewed_surface(&question)?.split_once(" of ")?;
            let other = if side == "front" { "back" } else { "front" };
            // If both sides occur in the source, a failed match is ambiguous.
            if tokens(opening).any(|w| w.eq_ignore_ascii_case(side)) {
                return None;
            }
            let opposite = format!("what can you see on the {other} of {item}");
            let (fact, object) = opening_object(opening, &opposite)?;
            return Some(OpeningAnswer {
                fact,
                options: [
                    format!("I can only speak for the {other}. It shows {object}."),
                    format!("I saw {object} on the {other}. I can't tell you about the {side}."),
                ],
            });
        }
        if !scene.recent.is_empty() && sender_question(&question) {
            let answer = attributed_arrival(opening, &question)?;
            // A bare pronoun only resolves within a shared exchange.
            // A named path also identifies the original arrival after a restart.
            let linked = scene.recent.iter().any(|line| {
                let line = line.split_once(": ").map_or(line.as_str(), |(_, s)| s);
                sender_question(&line.to_lowercase())
            });
            if linked || names_route(&question, answer.fact) {
                return Some(answer);
            }
        }
    }
    let quantity = question.strip_prefix("how many ")?;
    let object = [
        " do we have",
        " are there",
        " were there",
        " can you see",
        " did we start with",
    ]
    .iter()
    .find_map(|suffix| quantity.strip_suffix(suffix))?;
    let noun = tokens(object).last()?;
    if noun.len() < 3 || tokens(object).count() > 3 {
        return None;
    }
    let mut matches = opening_sentences(scene.opening_evidence.as_deref()?).filter_map(|line| {
        let lower = line.to_lowercase();
        let words = tokens(&lower).collect::<Vec<_>>();
        let pos = words.iter().position(|w| *w == noun)?;
        let mut counts = words.iter().enumerate().filter(|(_, w)| {
            matches!(
                **w,
                "one"
                    | "two"
                    | "three"
                    | "four"
                    | "five"
                    | "six"
                    | "seven"
                    | "eight"
                    | "nine"
                    | "ten"
                    | "eleven"
                    | "twelve"
            ) || w.parse::<u16>().is_ok()
        });
        let (start, _) = counts.next()?;
        if counts.next().is_some()
            || start >= pos
            || pos - start > 3
            || !tokens(object).all(|w| words[start + 1..=pos].contains(&w))
            || words[start + 1..pos].iter().any(|w| {
                connective(w) || matches!(*w, "and" | "or" | "with" | "from" | "for" | "without")
            })
            || words.iter().any(|w| {
                matches!(
                    *w,
                    "no" | "not"
                        | "never"
                        | "if"
                        | "only"
                        | "maybe"
                        | "about"
                        | "than"
                        | "least"
                        | "almost"
                )
            })
        {
            return None;
        }
        Some((line, words[start..=pos].join(" ")))
    });
    let (fact, count) = matches.next()?;
    matches.next().is_none().then(|| OpeningAnswer {
        fact,
        options: [
            format!("We started with {count}."),
            format!("At the start, there were {count}."),
        ],
    })
}

// Pointing disambiguates an object. It does not transfer it or prove
// that a speaker who touched it owns it. Use the same opening and
// placement scopes as a direct question about the actor.
pub(super) fn pointed_possession(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let lower = draft.trim().to_lowercase();
    // A short answer can finish a question without restating the verb
    // and location. Only public opening evidence supplies the actor.
    if let Some(question) = &scene.object_question {
        let original = question.trim().to_lowercase();
        let (target, repeated) = lower.split_once('.').unwrap_or((&lower, ""));
        let target = target.trim();
        if bounded_location_target(target)
            && (repeated.trim().is_empty() || repeated.trim() == original)
        {
            let (verb, place) = original
                .strip_prefix("who ")?
                .strip_suffix('?')?
                .split_once(" it ")?;
            let mut sources =
                opening_sentences(scene.opening_evidence.as_deref()?).filter_map(|s| {
                    let (actor, past, _) =
                        named_opening_placement(s.strip_suffix('.')?, target, Some(place))?;
                    (verb == past).then_some((actor, s))
                });
            let (actor, source) = sources.next()?;
            if sources.next().is_some() || placement_actor_matches(&scene.speaker, actor) {
                return None;
            }
            let prompt = format!(
                "Source: {}. Who {} {} {}? Reply with the name alone.",
                json!(source),
                verb,
                target,
                place
            );
            let line = super::division::utter_with_minimum(prompt, 1, &mut generate)?;
            if line.trim_end_matches('.').eq_ignore_ascii_case(actor) {
                return Some(format!(
                    "Open scene: {}",
                    json!({"act":"respond","original":draft,"line":line})
                ));
            }
            return None;
        }
    }
    // The last shared pointing action can also bind a subsequent "it".
    // Require its matching reply and a single matching opening placement.
    if let Some((verb, location)) = lower
        .strip_prefix("who ")
        .and_then(|q| q.strip_suffix('?'))
        .and_then(|q| q.split_once(" it "))
    {
        let (point, reply) = scene.shared_observation.as_ref()?;
        let phrase = point.split_once('.')?.0.to_lowercase();
        let pointed = phrase
            .strip_prefix("i point ")?
            .split_once(' ')
            .filter(|(word, _)| matches!(*word, "to" | "at"))?
            .1;
        if !bounded_location_target(pointed) || reply.is_empty() {
            return None;
        }
        let mut candidates =
            opening_sentences(scene.opening_evidence.as_deref()?).filter_map(|line| {
                let (actor, past, _) =
                    named_opening_placement(line.strip_suffix('.')?, pointed, Some(location))?;
                (past == verb).then_some((actor, line))
            });
        let (actor, source) = candidates.next()?;
        if candidates.next().is_some() || placement_actor_matches(&scene.speaker, actor) {
            return None;
        }
        // The latest action is selected before the receipt is checked
        // against the audience. An older public observation must not win
        // just because a later one was private, or after changing rooms.
        if scene.observed_action != scene.shared_observation {
            // Never put the hidden item, speaker or action in this prompt.
            let prompt = "You see several objects. Your friend says it. Ask your friend which one they mean. Use the word object. One short question.".to_string();
            let schema = json!({"type":"object","properties":{"reply":{
                "type":"string","pattern":r"^(Which|What|Could|Can) [a-z ,']{6,73}[?]$"
            }},"required":["reply"],"additionalProperties":false});
            let raw = generate(Generation {
                role: Role::Narrator,
                prompt,
                schema: Some(schema),
                max_tokens: 48,
            })
            .ok()?;
            let result = serde_json::from_str::<Value>(&raw).ok()?;
            let line = result["reply"].as_str()?.trim();
            let plain = line.to_lowercase();
            if line.ends_with('?')
                && line.len() <= 100
                && !line.contains(['.', '!', ':', ';'])
                && tokens(&plain)
                    .any(|w| matches!(w, "mean" | "object" | "item" | "referring" | "one"))
            {
                return Some(format!(
                    "Open scene: {}",
                    json!({"act":"respond","original":draft,"line":line})
                ));
            }
            return None;
        }
        // A name alone is enough in the previous response only when
        // that same name is independently established by this placement.
        let answer = reply.to_lowercase().replace('’', "'");
        if !answer.contains(without_determiner(pointed))
            && !answer
                .trim_end_matches('.')
                .trim_end_matches("'s")
                .eq_ignore_ascii_case(actor)
        {
            return None;
        }
        // A possessive answer can identify the person, but only the
        // independent event above proves who actually placed the item.
        let prompt = format!(
            "Source: {}. Question: {}. Reply with the name alone.",
            json!(source),
            json!(draft)
        );
        let line = super::division::utter_with_minimum(prompt, 1, &mut generate)?;
        let named = reply
            .split_once("'s ")
            .or_else(|| reply.split_once("’s "))
            .map(|(name, _)| name);
        let answer = if line.trim_end_matches('.').eq_ignore_ascii_case(actor) {
            line.trim_end_matches('.')
        } else {
            named.filter(|name| name.eq_ignore_ascii_case(actor))?
        };
        if !answer.is_empty() {
            return Some(format!(
                "Open scene: {}",
                json!({"act":"respond","original":draft,"line":answer})
            ));
        }
        return None;
    }
    let (motion, question) = lower.strip_suffix('?')?.split_once('.')?;
    let (_, target) = motion
        .strip_prefix("i point ")?
        .split_once(' ')
        .filter(|(p, _)| matches!(*p, "at" | "to"))?;
    let object = without_determiner(target);
    let item = object
        .split_whitespace()
        .take_while(|w| !PLACEMENT_RELATIONS.contains(w))
        .collect::<Vec<_>>()
        .join(" ");
    let query = tokens(question).collect::<Vec<_>>();
    if !matches!(
        query.as_slice(),
        ["is" | "was", "that" | "this" | "it", "yours" | "mine"]
    ) || !bounded_location_target(target)
        || item.is_empty()
        || scene.report_reply.is_some()
        || scene.inquiry.is_some()
    {
        return None;
    }
    let place = scene.opening_evidence.as_deref()?;
    let topic = tokens(&item).collect::<Vec<_>>();
    if topic.is_empty() {
        return None;
    }
    let mut mentions = opening_sentences(place).filter(|s| {
        tokens(&s.to_lowercase())
            .collect::<Vec<_>>()
            .windows(topic.len())
            .any(|p| p == topic)
    });
    let sentence = mentions.next()?;
    if mentions.next().is_some() {
        return None;
    }
    let placement = placement_parts(sentence.strip_suffix('.')?, Some(&item), None).filter(
        |(_, _, object, _)| {
            matches!(
                object.split_whitespace().next(),
                Some("his" | "her" | "their")
            )
        },
    );
    let association = placement.filter(|(name, ..)| !placement_actor_matches(&scene.speaker, name));
    if let Some((actor, _, description, _)) = association {
        let name = actor.to_lowercase();
        let object = description.split_once(' ')?.1.to_lowercase();
        let prompt = format!(
            "Source: {}. Whose {}? Reply with the possessive form of the name and the object.",
            json!(sentence),
            item
        );
        let reply = super::division::utter_with_minimum(prompt, 2, &mut generate)?;
        // Small narrators sometimes surround their actual answer with
        // an explanation. Keep only a complete phrase they generated.
        for words in [&item, &object] {
            let phrase = format!("{name}'s {words}");
            let width = phrase.split_whitespace().count();
            for group in reply.split_whitespace().collect::<Vec<_>>().windows(width) {
                let generated = group.join(" ");
                let line = generated.trim_matches(['"', '“', '”', '‘', '’', '\'', '.']);
                if line.replace('’', "'").eq_ignore_ascii_case(&phrase) {
                    return Some(format!(
                        "Open scene: {}",
                        json!({"act":"observe","original":draft,"basis":draft,"line":line})
                    ));
                }
            }
        }
        let prompt = format!(
            "Source: {}. Whose {}? Reply with the name alone.",
            json!(sentence),
            item
        );
        let line = super::division::utter_with_minimum(prompt, 1, &mut generate)?;
        let named = line.trim_end_matches('.').to_lowercase().replace('’', "'");
        if named.trim_end_matches("'s") == name {
            return Some(format!(
                "Open scene: {}",
                json!({"act":"observe","original":draft,"basis":draft,"line":line})
            ));
        }
        return None;
    }
    if tokens(&sentence.to_lowercase()).any(|w| {
        matches!(
            w,
            "own" | "owns" | "belongs" | "his" | "her" | "their" | "my" | "your"
        )
    }) {
        return None;
    }
    let prompt = format!("You are {}. A friend points at the {} and asks whose it is. You lack evidence of ownership. Briefly say you don't know who owns the {}. Mention the item. One short sentence.",scene.speaker,item,item);
    let generated = super::division::utter_with_minimum(prompt, 3, &mut generate)?;
    // Never accept an unsupported follow-on claim just because the
    // preceding sentence admits uncertainty about the same object.
    let line = generated.split_inclusive('.').next()?.trim();
    let plain = line.to_lowercase().replace('’', "'");
    let said = tokens(&plain).collect::<Vec<_>>();
    if !said.windows(topic.len()).any(|p| p == topic)
        || line.contains(['?', ';', ':', '!'])
        || scene.unsupported_object(draft, line).is_some()
        || said.len() > 15
    {
        return None;
    }
    if ![
        "don't know",
        "cannot tell",
        "can't tell",
        "not sure",
        "unsure",
    ]
    .iter()
    .any(|p| plain.contains(p))
        || !said
            .iter()
            .any(|w| matches!(*w, "owns" | "whose" | "belongs" | "owner"))
    {
        return None;
    }
    let wire = json!({"act":"observe","original":draft,"basis":draft,"line":line});
    Some(format!("Open scene: {wire}"))
}

pub(super) fn scene_choices<'a>(
    scene: &'a WayfindingScene,
    draft: &str,
) -> Option<OpeningAnswer<'a>> {
    let opening = scene.opening_evidence.as_deref()?;
    // The location label is not a second observation about a named object.
    let prose = opening
        .strip_prefix(&scene.here)
        .and_then(|rest| rest.strip_prefix(". "))
        .unwrap_or(opening);
    choices(
        prose,
        &scene.speaker,
        draft,
        scene.recent.is_empty(),
        scene.opening_belongs_to_speaker,
    )
}

// A discourse marker can precede a question when the player comes out of
// character. Leave commands and first-person action clauses untouched.
pub(super) fn after_topic_change(draft: &str) -> Option<&str> {
    let (aside, question) = draft.trim().split_once(['.', '!'])?;
    let aside = aside.trim().to_ascii_lowercase();
    // Opting out of a fictional recast is an aside, not a request to
    // negotiate real jobs. Keep the full line in the player's receipt.
    let normalized = aside.replace('’', "'");
    let declined_cast = [
        "i don't want ",
        "i do not want ",
        "i'd rather not ",
        "let's not ",
        "don't ",
    ]
    .iter()
    .find_map(|prefix| normalized.strip_prefix(prefix))
    .is_some_and(|tail| {
        let tail = tail.strip_prefix("them ").unwrap_or(tail);
        let tail = tail.strip_prefix("to ").unwrap_or(tail);
        let words = tail.split_whitespace().collect::<Vec<_>>();
        matches!(
            words.as_slice(),
            [
                "switch" | "swap" | "exchange" | "reverse" | "trade",
                "roles" | "parts"
            ] | [
                "switch" | "swap" | "exchange" | "reverse" | "trade",
                "the" | "their",
                "roles" | "parts"
            ]
        )
    });
    (declined_cast
        || matches!(
            aside.as_str(),
            "enough pretending"
                | "out of character"
                | "back to reality"
                | "seriously"
                | "new subject"
                | "in real life"
        )
        || (aside.starts_with("back to ")
            && aside.split_whitespace().count() <= 6
            && !aside.contains([',', ';', '?', '\n'])))
    .then(|| question.trim())
    .filter(|q| q.ends_with('?'))
}

/// Answer from a witnessed action, even if the same message ended
/// with a question. Only the completed first sentence can supply a
/// detail, and the speaker must have mentioned it on that same turn.
pub(super) fn observed_detail(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (player, observation) = scene.observed_action.as_ref()?;
    let q = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let words: Vec<_> = tokens(&q).collect();
    if !matches!(words.first()?, &"what" | &"which")
        || !words.contains(&"did")
        || !words.iter().any(|w| matches!(*w, "i" | "me"))
        || words
            .iter()
            .any(|w| matches!(*w, "or" | "if" | "and" | "not" | "never"))
        || !scene.perception_limits.is_empty()
        || scene.report_reply.is_some()
        || scene.contact_report.is_some()
        || scene.reported_action.as_ref().is_some_and(|source| {
            player
                .split_once('.')
                .is_none_or(|(clause, _)| clause.trim() != source.trim_end_matches('.').trim())
        })
    {
        return None;
    }
    let (action, _) = player.trim().split_once('.')?;
    let lower = action.to_lowercase();
    if !lower.starts_with("i ")
        || action.contains(['?', '!', '"', '“', '”', ';'])
        || tokens(&lower).any(|w| {
            matches!(
                w,
                "not"
                    | "never"
                    | "if"
                    | "would"
                    | "might"
                    | "could"
                    | "will"
                    | "want"
                    | "plan"
                    | "try"
                    | "imagine"
                    | "pretend"
                    | "ask"
                    | "say"
            )
        })
    {
        return None;
    }
    let witnessed = observation.to_lowercase();
    // A practical objection can cite the applicable rule without
    // parroting the material. The action itself remains witnessed.
    let addressed_rule = shared_requirement(scene, &tokens(&lower).collect::<Vec<_>>(), false)
        .is_some_and(|rule| {
            let lower = rule.to_lowercase();
            witnessed.contains(&lower)
                || witnessed.ends_with('?')
                    && tokens(&witnessed)
                        .any(|w| w.len() > 3 && !connective(w) && tokens(&lower).any(|t| t == w))
        });
    let evidence = tokens(&lower).collect::<Vec<_>>();
    let salient = |w: &str| {
        w.len() >= 3
            && !connective(w)
            && !matches!(
                w,
                "and" | "with" | "from" | "your" | "our" | "this" | "that" | "them"
            )
    };
    if !addressed_rule && !tokens(&witnessed).any(|w| salient(w) && evidence.contains(&w)) {
        return None;
    }
    // A valid object from another job would still be a false answer.
    // Require a purpose supplied in the question to have a referent in
    // this action, the witness's words, or an audience-visible rule.
    // The item can be prepared in one clause and placed by pronoun
    // in the next. Require the very same relation and destination. A
    // different verb or a different location cannot borrow this evidence.
    fn canonical(word: &str) -> &str {
        match word {
            "beneath" | "underneath" => "under",
            w => w,
        }
    }
    let target = |w: &&str| !matches!(*w, "the" | "a" | "an");
    let placement = match words.as_slice() {
        ["what", "did", "i", verb, relation, rest @ ..]
            if matches!(
                canonical(relation),
                "under" | "on" | "in" | "beside" | "behind" | "by" | "near"
            ) && !rest.is_empty() =>
        {
            let place = rest.iter().copied().filter(target).collect::<Vec<_>>();
            !place.is_empty()
                && evidence.windows(2).enumerate().any(|(i, pair)| {
                    matches!(pair[0], "i" | "and")
                        && pair[1] == *verb
                        && evidence[i + 2..].split_first().is_some_and(|(_, tail)| {
                            tail.iter().enumerate().any(|(at, w)| {
                                canonical(w) == canonical(relation)
                                    && tail[at + 1..]
                                        .iter()
                                        .copied()
                                        .filter(target)
                                        .eq(place.iter().copied())
                            })
                        })
                })
        }
        _ => false,
    };
    if !(placement
        || words.iter().any(|w| matches!(*w, "use" | "using"))
        || (matches!(words.last(), Some(&"with" | &"from"))
            && words.iter().any(|w| salient(w) && evidence.contains(w))))
    {
        return None;
    }
    let purpose = words
        .windows(2)
        .position(|p| matches!(p, ["use" | "using", "to" | "for"]));
    if let Some(index) = purpose {
        let related = |term: &str| {
            let root = term.trim_end_matches('s');
            let derived = root.strip_suffix("ing").filter(|s| s.len() >= 3);
            let matches = |w: &str| {
                let w = w.trim_end_matches('s');
                w == root
                    || derived.is_some_and(|base| {
                        base == w
                            || base
                                .strip_prefix(w)
                                .is_some_and(|extra| extra.len() == 1 && w.ends_with(extra))
                    })
            };
            tokens(&lower).any(matches)
                || tokens(&witnessed).any(matches)
                || scene
                    .evidence
                    .iter()
                    .any(|e| tokens(&e.to_lowercase()).any(matches))
        };
        if !words[index + 2..].iter().any(|t| salient(t) && related(t)) {
            return None;
        }
    }
    // A placed piece and the raw material it came from are distinct.
    // For "I ... X from Y and ... them under Z", resolve the pronoun
    // against X. The answer may still include the source material.
    let prepared = placement
        .then(|| {
            let put = evidence
                .windows(3)
                .position(|s| s[0] == "and" && s[1] == words[3] && matches!(s[2], "it" | "them"))?;
            let from = evidence[..put].iter().position(|w| *w == "from")?;
            (from > 2).then(|| &evidence[2..from])
        })
        .flatten();
    let question = if let Some(piece) = prepared {
        format!("Action: {}. Question: {}. The item placed was {}. Name that item first, then what it was made from. Use the original words in order. One brief sentence addressed to the visitor.", json!(action), json!(draft), json!(piece.join(" ")))
    } else {
        format!("Someone asks {}. Here is their action: {}. Your reaction: {}. Identify the object they used, including what it was made from if relevant. Answer them directly in one brief sentence beginning You used. Do not name the destination as the object.",json!(draft),json!(action),json!(observation))
    };
    let line = [
        question,
        format!("A visitor asks {}. They did this: {}. Start with You used. Identify just the item from their action. One short sentence.",json!(draft),json!(action)),
        format!("The visitor did this: {}. You reacted: {}. They ask {}. Address them in second person. Name the actual material or object they used. Short answer, no advice or invented result.",json!(action),json!(observation),json!(draft)),
        format!("Question: {}. Evidence: {}. What object answers this question? Reply with just a noun phrase copied from the evidence or unknown if unsupported.",json!(draft),json!(action)),
    ].into_iter().find_map(|prompt| {
        let line = super::division::utter_with_minimum(prompt, 1, &mut generate)?;
        let reply = line.to_lowercase();
        let terms = tokens(&reply).collect::<Vec<_>>();
        if terms.is_empty() || line.contains(['?', '!', ';', ':'])
            || !terms.iter().any(|w| salient(w) && evidence.contains(w)
                && prepared.map_or_else(|| addressed_rule || tokens(&witnessed).any(|t| t == *w), |p| p.contains(w)))
        {
            return None;
        }
        // Keep an answer in the second person only if the words after
        // "you used" or "you" are consecutive words from the action.
        let item = terms.strip_prefix(&["you", "used"])
            .or_else(|| if placement { terms.strip_prefix(&["you", words[3]]) } else { None })
            .or_else(|| terms.strip_prefix(&["you"]))
            .unwrap_or(&terms);
        let detail = item.strip_prefix(&["your"])
            .or_else(|| item.strip_prefix(&["a"]))
            .or_else(|| item.strip_prefix(&["the"]))
            .unwrap_or(item);
        if detail.is_empty() || !evidence.windows(detail.len()).any(|part| part == detail)
            || item.starts_with(&["your"]) && !evidence.windows(2).any(|s| s == ["my", detail[0]])
        {
            return None;
        }
        // A short extraction is a usable answer if the model cannot
        // turn it into a sentence without changing the item.
        if !terms.starts_with(&["you"]) {
            let prompt = format!("Write one short sentence about the item. Subject: You. Verb: used. Item: {}. Keep the item unchanged.",json!(line));
            if let Some(sentence) = super::division::utter_with_minimum(prompt, 3, &mut generate) {
                let plain = sentence.to_lowercase();
                let answer = tokens(&plain).collect::<Vec<_>>();
                if answer.strip_prefix(&["you", "used"]).is_some_and(|phrase| {
                    phrase == terms || phrase.strip_prefix(&["a"]) == Some(terms.as_slice())
                        || phrase.strip_prefix(&["the"]) == Some(terms.as_slice())
                }) && !sentence.contains(['?', '!', ';', ':']) {
                    return Some(sentence);
                }
            }
        }
        Some(line)
    })?;
    Some(format!(
        "Open scene: {}",
        json!({"act":"respond","original":draft,"line":line})
    ))
}

fn shared_requirement<'a>(
    scene: &'a WayfindingScene,
    words: &[&str],
    allow_pronoun: bool,
) -> Option<&'a str> {
    let topic = |w: &str| {
        w.len() > 3
            && !connective(w)
            && !matches!(
                w,
                "whose"
                    | "what"
                    | "which"
                    | "before"
                    | "must"
                    | "need"
                    | "with"
                    | "that"
                    | "they"
                    | "would"
                    | "could"
                    | "required"
            )
    };
    let opening = scene
        .opening_evidence
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    let anaphora = words
        .iter()
        .any(|w| matches!(*w, "it" | "this" | "them" | "that"))
        && !scene.recent.is_empty()
        && allow_pronoun;
    let mut facts = scene
        .evidence
        .iter()
        .flat_map(|entry| opening_sentences(entry))
        .filter(|s| {
            let lower = s.to_lowercase();
            let evidence: Vec<_> = tokens(&lower).collect();
            if !evidence.contains(&"must")
                || s.contains([':', ';', '\n'])
                || evidence
                    .iter()
                    .any(|w| matches!(*w, "i" | "you" | "we" | "my"))
            {
                return false;
            }
            evidence.iter().any(|w| {
                topic(w)
                    && (words.iter().any(|q| {
                        *q == *w
                            || q.strip_suffix('s') == Some(*w)
                            || w.strip_suffix('s') == Some(*q)
                    }) || anaphora && tokens(&opening).any(|o| o == *w))
            })
        });
    let fact = facts.next()?;
    if facts.any(|s| s != fact) {
        return None;
    }
    Some(fact)
}

fn voice_requirement(
    scene: &WayfindingScene,
    draft: &str,
    fact: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let plain = fact.to_lowercase();
    let original: Vec<_> = tokens(&plain).collect();
    // The model sometimes prefaces a correct requirement with an echo or
    // an unsupported reason. Keep only a complete grounded sentence. Do
    // not drop the actor, scope, negation or condition from the rule.
    let line = [
        format!(
            "You are {}. Setting: {}. Last exchange: {}. They ask {}. Rule: {}. If relevant, repeat the applicable rule in full and exactly as written. Use must. If unrelated say unknown. Never say it has been done.",
            scene.speaker, json!(scene.here), json!(scene.recent.last()), json!(draft),json!(fact)
        ),
        format!("A colleague asks {}. Give them a reminder using this rule: {}. State it in full as one sentence, keeping every word in order. If irrelevant say unknown.",json!(draft),json!(fact)),
    ].into_iter().find_map(|prompt| {
        let reply=super::division::utter_with_minimum(prompt,4,&mut generate)?;
        let answer = opening_sentences(&reply).find(|sentence| {
            let lower=sentence.to_lowercase();
            let response: Vec<_>=tokens(&lower).collect();
            let response = response.strip_suffix(&["it"]).filter(|s|*s==original).unwrap_or(&response);
            response.strip_suffix(original.as_slice()).is_some_and(|preface| {
                preface.is_empty() || matches!(preface, ["remember"|"well"|"here"|"first"])
            })
        })?;
        Some(answer.to_owned())
    })?;
    Some(line)
}

/// Keep the player's proposed fix distinct from the condition it is meant
/// to satisfy. A suggestion is never a finding, a promise or a grant.
fn method_check(
    scene: &WayfindingScene,
    draft: &str,
    method: &str,
    fact: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let rule = fact.to_lowercase();
    let change = method.to_lowercase();
    let important = |w: &str| {
        w.len() > 3
            && !connective(w)
            && !matches!(
                w,
                "what"
                    | "they"
                    | "must"
                    | "that"
                    | "with"
                    | "from"
                    | "before"
                    | "after"
                    | "each"
                    | "every"
                    | "when"
                    | "this"
                    | "their"
            )
    };
    let topic = |w: &str| {
        important(w) && !tokens(&rule).any(|r| r.trim_end_matches('s') == w.trim_end_matches('s'))
    };
    let details = tokens(&change).filter(|w| topic(w)).collect::<Vec<_>>();
    if details.is_empty() {
        return None;
    }
    let setting = format!(
        "You are {}. Requirement: {}. My method: {}. I ask {}. Suggest one concrete check I can do next. Mention a detail of my method, not just the rule. No assurance or claim of permission.",
        scene.speaker, json!(fact), json!(method), json!(draft)
    );
    for extra in ["", " Address the reason behind the requirement. Explain what to look for in my changed method."] {
        let request = Generation {
            role: Role::Narrator,
            max_tokens: 72,
            prompt: format!("{setting}{extra} Short spoken advice."),
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","pattern":r"^(Check |Make sure |Look |Try |Test |Ask |See |Confirm |Find out |Verify )[^.!?:;\n]{10,145}[.]$"}},
                "required":["reply"]})),
        };
        let Some(line) = generate(request).ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|value| value["reply"].as_str().map(str::to_owned))
        else { continue };
        // A model can append an unwarranted finding after a complete
        // suggestion. Keep only the advice when both are independent.
        let line = match line.split_once(['—', '–']) {
            Some((advice, tail))
                if matches!(tail.split_whitespace().next(), Some("this" | "that" | "it"))
                    && advice.split_whitespace().count() >= 5
                    && advice.trim_end().ends_with(char::is_alphanumeric) =>
            {
                format!("{}.", advice.trim_end())
            }
            _ => line,
        };
        let lower = line.to_lowercase();
        let words = tokens(&lower).collect::<Vec<_>>();
        let refers = |term: &str| words.iter().any(|w| w.trim_end_matches('s') == term.trim_end_matches('s'));
        if !line.contains(['—', '–']) && details.iter().any(|w| refers(w))
            && tokens(&rule).skip_while(|w| *w != "must").any(|w| important(w) && refers(w))
            && !words.iter().any(|w| matches!(*w, "already" | "guaranteed" | "guarantees" | "ensures" | "definitely" | "ignore" | "skip"))
            && !scene.assigns_self_as_other(&line)
            && !super::spoken_question::echoes_player(draft, &line)
            && scene.unsupported_object(method, &line).is_none()
        {
            return Some(line);
        }
    }
    None
}

/// A bare assessment after a visible change has no meaningful nouns
/// of its own. Match the action against a unique shared requirement,
/// leaving the action and witnesses to the original resolver.
pub(super) fn assess_change(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (performed, question) = draft.trim().split_once(['.', '?'])?;
    let question = question.trim().strip_suffix('?')?.to_lowercase();
    let q = tokens(&question).collect::<Vec<_>>();
    if !matches!(
        q.as_slice(),
        [
            "is" | "was" | "would" | "will" | "does",
            "that" | "it" | "this",
            _,
            ..
        ]
    ) || q.len() > 5
        || question.contains(['?', '.', '!', ','])
        || q.iter().any(|w| {
            matches!(
                *w,
                "or" | "and"
                    | "who"
                    | "you"
                    | "me"
                    | "mine"
                    | "yours"
                    | "his"
                    | "hers"
                    | "ours"
                    | "theirs"
            )
        })
    {
        return None;
    }
    let lower = performed.to_lowercase();
    let action = tokens(&lower).collect::<Vec<_>>();
    let action = action.strip_prefix(&["what", "if"]).unwrap_or(&action);
    if action.first()? != &"i" {
        return None;
    }
    let fact = shared_requirement(scene, action, false)?;
    let rule = fact.to_lowercase();
    let terms = tokens(&rule).collect::<Vec<_>>();
    let condition = &terms[terms.iter().position(|w| *w == "must")? + 1..];
    // Topic overlap by itself does not make an ownership or perception
    // question a request to judge the attempted solution.
    let intent = super::division::ask_model(
        format!("Classify the final question in {}. Choose assessment if they ask whether their method will work or is good enough, other for identity, ownership, observation or another request.", json!(draft)),
        "intent", &["assessment", "other"], 18, &mut generate,
    )?;
    if intent != "assessment" {
        return None;
    }
    if let Some(advice) = method_check(scene, draft, performed, fact, &mut generate) {
        return Some(advice);
    }
    // A concrete question can move the play forward even when the
    // change might satisfy the rule. Include the player's method and
    // ask about what still needs to be checked, without certifying it.
    let prompts = [
        format!("A friend shows you: {}. You are responsible for this rule: {}. Ask how they will ensure it. Use the words of the rule. One short question.",json!(performed),json!(fact)),
        format!("As {}, respond to {}. What would you still need to check? Your concern is {}. Include those words. Ask me directly in fewer than fifteen words.",scene.speaker,json!(draft),json!(condition.join(" "))),
    ];
    for prompt in prompts {
        let request = Generation {
            role: Role::Narrator,
            max_tokens: 76,
            prompt,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","pattern":r"^(How |Can |Will |What |Where |Have |Are )[^.!?:;\n]{10,145}[?]$"}},
                "required":["reply"]})),
        };
        let Some(line) = generate(request)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|value| value["reply"].as_str().map(str::to_owned))
        else {
            continue;
        };
        let reply = line.to_lowercase();
        let words = tokens(&reply).collect::<Vec<_>>();
        let key = |w: &&str| {
            w.len() > 3 && !connective(w) && !matches!(*w, "before" | "after" | "when" | "with")
        };
        if words.iter().any(|w| key(w) && condition.contains(w))
            && !words
                .windows(2)
                .any(|pair| pair[0].trim_end_matches('s') == pair[1].trim_end_matches('s'))
            && !words
                .iter()
                .any(|w| matches!(*w, "not" | "without" | "already" | "did"))
            && !scene.assigns_self_as_other(&line)
            && !super::spoken_question::echoes_player(draft, &line)
            && scene.unsupported_object(draft, &line).is_none()
        {
            return Some(line);
        }
    }
    voice_requirement(scene, draft, fact, generate)
}

/// A requirement in shared world information can answer a practical
/// question even when the visitor points back to a thing by pronoun.
/// This is advice only. Do not turn it into permission or performance.
pub(super) fn requirement(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let words: Vec<_> = tokens(&question).collect();
    // Only the last turn shared by this audience can supply the missing
    // method for a follow-up. A change of listener must not reveal it.
    if matches!(words.first()?, &"what" | &"how" | &"which")
        && words.contains(&"i")
        && words
            .iter()
            .any(|w| matches!(*w, "check" | "test" | "verify"))
        && !words
            .iter()
            .any(|w| matches!(*w, "did" | "have" | "already" | "not" | "who"))
        && scene.division.is_none()
        && scene.inquiry.is_none()
        && scene.report_reply.is_none()
    {
        if let Some((method, assessment)) = scene
            .shared_cue_context
            .first()
            .and_then(|s| s.split_once('.'))
            .filter(|(m, q)| m.starts_with("I ") && q.trim().ends_with('?'))
        {
            let lower = method.to_lowercase();
            let method_terms = tokens(&lower).collect::<Vec<_>>();
            if let Some(fact) = shared_requirement(scene, &method_terms, false) {
                let prompt = format!("Earlier: {} Now: {}. Does the new question request a way to verify this same method? Choose same or other.", json!((method, assessment)), json!(draft));
                if super::division::ask_model(
                    prompt,
                    "topic",
                    &["same", "other"],
                    14,
                    &mut generate,
                )
                .as_deref()
                    == Some("same")
                {
                    if let Some(line) = method_check(scene, draft, method, fact, &mut generate) {
                        let wire =
                            json!({"act":"respond","basis":fact,"original":draft,"line":line});
                        return Some((format!("Open scene: {wire}"), "Suggest a check"));
                    }
                }
            }
        }
    }
    if !matches!(words.first()?, &"what" | &"whose" | &"which" | &"who")
        || !words
            .iter()
            .any(|w| matches!(*w, "need" | "needed" | "required" | "requires" | "must"))
        || words
            .iter()
            .any(|w| matches!(*w, "and" | "or" | "not" | "already"))
        || scene.report_reply.is_some()
        || scene.division.is_some()
        || scene.surface_contact.is_some()
        || scene.inquiry.is_some()
    {
        return None;
    }
    let fact = shared_requirement(scene, &words, true)?;
    let line = voice_requirement(scene, draft, fact, &mut generate)?;
    let wire = json!({"act":"respond","basis":fact,"original":draft,"line":line});
    Some((
        format!("Open scene: {wire}"),
        "Explain a shared requirement",
    ))
}

/// A paraphrase may identify one shared action without establishing all
/// the question's premises. Let the speaker describe just their own part
/// rather than agreeing with the player's verb or guessing another actor.
pub(super) fn own_event(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    if !scene.perception_limits.is_empty() || scene.report_reply.is_some() {
        return None;
    }
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    if question.contains([',', ':', '"', '“', '”']) {
        return None;
    }
    // A current handling question can be answered with a witnessed
    // action, but it is not evidence that custody has stayed unchanged.
    let holding = ["who is holding ", "who's holding ", "who’s holding "]
        .iter()
        .find_map(|p| question.strip_prefix(p));
    let words: Vec<_> = tokens(&question).collect();
    let ["who", action, rest @ ..] = words.as_slice() else {
        return None;
    };
    if connective(action) && holding.is_none()
        || rest.len() > 13
        || rest.iter().any(|w| {
            matches!(
                *w,
                "and" | "if" | "or" | "not" | "never" | "would" | "will" | "should"
            )
        })
    {
        return None;
    }
    let name = scene.speaker.split_whitespace().next()?;
    if scene
        .present_helpers
        .iter()
        .any(|s| s != &scene.speaker && s.split_whitespace().next() == Some(name))
    {
        return None;
    }
    let key = |w: &str| {
        w.len() >= 3
            && !connective(w)
            && !matches!(
                w,
                "with" | "from" | "for" | "one" | "their" | "his" | "her" | "your"
            )
    };
    // The speaker may have watched the player do something else with
    // the same object since the opening. A matching later event gets
    // first refusal; never let a failed retelling fall back to me.
    if let Some((input, observation)) = &scene.shared_observation {
        let plain = input.to_lowercase();
        let said = observation.to_lowercase();
        let stem = action.strip_suffix("ed").filter(|w| w.len() >= 3);
        let overlap =
            |w: &&str| key(w) && tokens(&plain).any(|t| t == *w) && tokens(&said).any(|t| t == *w);
        let anchors = rest
            .iter()
            .copied()
            .filter(overlap)
            .collect::<std::collections::BTreeSet<_>>();
        if anchors.len() >= 2 && stem.is_some() {
            let stem = stem?;
            if !plain.starts_with("i ")
                || plain.contains(['?', '"', '“', '”', ';'])
                || tokens(&plain).any(|w| {
                    matches!(
                        w,
                        "might"
                            | "not"
                            | "never"
                            | "if"
                            | "or"
                            | "would"
                            | "could"
                            | "will"
                            | "may"
                            | "want"
                            | "plan"
                            | "try"
                            | "pretend"
                            | "imagine"
                    )
                })
                || !tokens(&said).any(|w| w == "you" || w == "your")
                || !tokens(&plain)
                    .collect::<Vec<_>>()
                    .windows(2)
                    .any(|w| matches!(w[0], "i" | "and") && (w[1] == stem || w[1] == *action))
                || !tokens(&said).any(|w| {
                    w.strip_prefix(stem)
                        .is_some_and(|suffix| matches!(suffix, "" | "ing" | "ed" | "s"))
                })
                || rest.iter().any(|w| key(w) && !anchors.contains(w))
                || rest.iter().any(|w| {
                    !connective(w) && !anchors.contains(w) && !matches!(*w, "with" | "a" | "the")
                })
            {
                return None;
            }
            let subject = rest.join(" ");
            let line = [
                format!("You saw a visitor {stem} something. They ask {}. Describe only that action, starting with I saw you, then the verb {stem} and the details. Your memory: {}.",json!(draft),json!(observation)),
                format!("Use this information in order to report an action you witnessed. Start: I saw you. Verb: {stem}. Details: {subject}. Use one sentence with no further comment."),
            ].into_iter().find_map(|prompt| {
                let line = super::division::utter_with_minimum(prompt, 5, &mut generate)?;
                let lower = line.to_lowercase();
                let reply: Vec<_> = tokens(&lower).collect();
                let detail = reply.strip_prefix(&["i","saw","you",stem])
                    .or_else(||reply.strip_prefix(&["i","watched","you",stem]))?;
                (!line.contains(['?', ':', ';', '!'])
                    && detail.iter().all(|w| rest.contains(w) || *w=="your" && said.split_whitespace().any(|s| s=="your"))
                    && anchors.iter().all(|w| detail.contains(w)))
                    .then_some(line)
            })?;
            let wire = json!({"act":"respond","original":draft,"line":line});
            return Some((format!("Open scene: {wire}"), "Recall the player's part"));
        }
    }
    let mut facts = opening_sentences(scene.opening_evidence.as_deref()?).filter(|fact| {
        let plain = fact.to_lowercase();
        let anchors: std::collections::BTreeSet<_> = tokens(&plain)
            .skip(2)
            .filter(|w| key(w) && rest.contains(w))
            .collect();
        // One object word is sufficient when the action also matches
        // and the noun belongs to the direct object, not the surroundings.
        let mut clause = tokens(&plain).skip(1);
        let predicate = clause.next().unwrap_or_default();
        let handles = matches!(predicate, "holds" | "catches" | "lifts" | "carries");
        let relevant = match holding {
            Some(_) => handles,
            None => {
                predicate == "catches" && *action == "caught"
                    || predicate == "holds" && *action == "held"
                    || predicate
                        .strip_suffix('s')
                        .zip(action.strip_suffix("ed"))
                        .is_some_and(|(a, b)| a == b)
            }
        };
        let head = clause
            .take_while(|w| {
                (!connective(w) || matches!(*w, "a" | "an" | "the"))
                    && !matches!(*w, "from" | "with" | "for" | "into" | "beside")
            })
            .last();
        let object_matches = head.is_some_and(|w| anchors.contains(w))
            && rest
                .iter()
                .filter(|w| key(w) && **w != "holding")
                .all(|w| anchors.contains(w));
        if holding.is_some() {
            relevant && object_matches
        } else {
            anchors.len() >= 2 || relevant && object_matches
        }
    });
    let fact = facts.next()?;
    if facts.next().is_some() || fact.contains([',', ':', ';', '\n']) {
        return None;
    }
    let (verb, detail) = fact
        .strip_prefix(name)?
        .strip_prefix(' ')?
        .split_once(' ')?;
    let verb = verb.to_lowercase();
    let past = match verb.as_str() {
        "catches" => "caught".to_string(),
        "holds" => "held".to_string(),
        "carries" => "carried".to_string(),
        "puts" | "sets" => verb.strip_suffix('s')?.to_owned(),
        _ if verb.ends_with("ed") => verb,
        _ => {
            let stem = verb.strip_suffix('s')?;
            if stem.len() < 3 {
                return None;
            }
            format!("{stem}{}", if stem.ends_with('e') { "d" } else { "ed" })
        }
    };
    let plain = detail.to_lowercase();
    let object: Vec<_> = tokens(&plain)
        .map(|w| match w {
            "her" | "his" | "their" => "my",
            other => other,
        })
        .collect();
    if object.iter().any(|word| {
        matches!(
            *word,
            "if" | "not" | "never" | "or" | "and" | "but" | "might"
        )
    }) {
        return None;
    }
    let role = object.join(" ");
    let line = [
        format!("Speak as {name}. An observer describes you: {}. Retell what you did in the first person, past tense. Begin with I, use the verb {past} and include {role}. Give just your account.",json!(fact)),
        format!("Use simple past tense. Subject: I. Verb: {past}. Object and details: {role}. Write one complete spoken sentence using all of that information in order."),
    ].into_iter().find_map(|prompt| {
        let line = super::division::utter_with_minimum(prompt, 3, &mut generate)?;
        if line.contains(['?', '!', ';', ':', '\n']) {return None;}
        let lower = line.to_lowercase();
        let candidate: Vec<_> = tokens(&lower).collect();
        let (subject, predicate) = candidate.split_first()?;
        let predicate = predicate.strip_prefix(&["only"]).unwrap_or(predicate);
        let (said, complement) = predicate.split_first()?;
        (*subject == "i" && *said == past && complement == object).then_some(line)
    })?;
    let wire = json!({"act":"respond","basis":fact,"original":draft,"line":line});
    Some((
        format!("Open scene: {wire}"),
        "Recall my part in the opening",
    ))
}

/// Resolve an action or event using a single shared opening sentence. The
/// model speaks for the witness, but a person named in the question cannot
/// supply the subject of the answer, and an estimate is never a clock time.
pub(super) fn opening_event(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    if !scene.perception_limits.is_empty() || scene.report_reply.is_some() {
        return None;
    }
    let q = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    if q.contains([',', ';', '"', '“', '”']) {
        return None;
    }
    let words: Vec<_> = tokens(&q).collect();
    let (actor, target) = match words.as_slice() {
        ["who", action, object @ ..] if action.ends_with("ed") && !object.is_empty() => {
            (true, &words[1..])
        }
        ["when", "does" | "did" | "will", event @ ..]
        | ["what", "time", "does" | "is", event @ ..] => (false, event),
        _ => return None,
    };
    let key = |w: &str| !connective(w) && w.len() >= 3;
    let anchors: Vec<_> = target.iter().copied().filter(|w| key(w)).collect();
    if !(1..=5).contains(&anchors.len()) {
        return None;
    }
    let inflected = |w: &str, base: &str| {
        w == base
            || w.strip_suffix('s') == Some(base)
            || base
                .strip_suffix("ed")
                .is_some_and(|v| w.strip_suffix('s') == Some(v))
    };
    let mut matches = opening_sentences(scene.opening_evidence.as_deref()?).filter_map(|fact| {
        let plain = fact.to_lowercase();
        let seen: Vec<_> = tokens(&plain).collect();
        if fact.contains([',', ';', ':', '\n'])
            || seen.iter().any(|w| {
                matches!(
                    *w,
                    "if" | "not" | "never" | "might" | "perhaps" | "or" | "and" | "would" | "could"
                )
            })
            || !anchors.iter().all(|a| seen.iter().any(|w| inflected(w, a)))
        {
            return None;
        }
        let answer = if actor {
            let name = tokens(fact).next()?;
            let mut cast = scene
                .present_helpers
                .iter()
                .chain(std::iter::once(&scene.speaker))
                .filter(|who| who.split_whitespace().next() == Some(name));
            if cast.next()? == &scene.speaker
                || cast.next().is_some()
                || !inflected(seen.get(1)?, target[0])
            {
                return None;
            }
            name.to_lowercase()
        } else {
            let [.., "at", hour] = seen.as_slice() else {
                return None;
            };
            if !matches!(
                *hour,
                "one"
                    | "two"
                    | "three"
                    | "four"
                    | "five"
                    | "six"
                    | "seven"
                    | "eight"
                    | "nine"
                    | "ten"
                    | "eleven"
                    | "twelve"
                    | "noon"
                    | "midnight"
            ) && !hour.parse::<u8>().is_ok_and(|n| n < 24)
            {
                return None;
            }
            hour.to_string()
        };
        Some((fact, answer))
    });
    let (fact, answer) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let line = [
        "Answer in one short sentence. Keep the exact name or hour and the subject. No guesses, extra times or extra events.",
        "Restate the observation in one plain sentence. Preserve every word of the name, action and object. Start directly with the subject.",
    ].into_iter().find_map(|instruction| {
        let prompt = format!(
            "You are {}. Someone asks {}. The only evidence is {}. {instruction}",
            scene.speaker,json!(draft),json!(fact)
        );
    let line = super::division::utter_with_minimum(prompt, 1, &mut generate)?;
    let plain = fact.to_lowercase();
    let lower = line.to_lowercase();
    let reply: Vec<_> = tokens(&lower).collect();
    if !reply.contains(&answer.as_str())
        || line.contains(['?', ':', ';'])
        || actor && reply.first() != Some(&answer.as_str())
        || !actor && !reply.ends_with(&["at", answer.as_str()])
        || !(actor && reply.len() == 1 || anchors
            .iter()
            .any(|a| reply.iter().any(|w| inflected(w, a))))
        || reply.iter().any(|w| {
            !connective(w) && !tokens(&plain).any(|v| v == *w) && !anchors.iter().any(|a| w == a)
        })
    {
        return None;
    }
    Some(line)
    })?;
    let wire = json!({"act":"respond","basis":fact,"original":draft,"line":line});
    Some((format!("Open scene: {wire}"), "Recall the opening event"))
}

/// A player can describe a visible condition in different words from
/// the creator. Let the model connect the terms, then check its answer
/// against the unquoted observations this audience actually shares.
pub(super) fn visible_state(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    if !scene.perception_limits.is_empty()
        || scene.report_reply.is_some()
        || scene.surface_contact.is_some()
        || scene.contact_report.is_some()
    {
        return None;
    }
    let q = question_for_speaker(&scene.speaker, draft)?
        .to_lowercase()
        .replace('’', "'");
    let rest = q
        .strip_prefix("what's ")
        .or_else(|| q.strip_prefix("what is "))
        .or_else(|| {
            q.strip_prefix("which ")?
                .split_once(" is ")
                .map(|(_, state)| state)
        })?;
    let state = tokens(rest).next()?;
    if state.len() < 4
        || !["ed", "ing", "en", "y"]
            .iter()
            .any(|suffix| state.ends_with(suffix))
        || q.contains([',', ':', '"'])
        || tokens(&q).count() > 10
        || tokens(&q).any(|w| matches!(w, "you" | "we" | "i" | "if" | "should" | "not" | "agreed"))
    {
        return None;
    }
    let opening = scene.opening_evidence.as_deref()?;
    let facts = opening_sentences(opening)
        .filter(|s| !s.contains(['\n', ':']))
        .take(8)
        .collect::<Vec<_>>();
    if facts.is_empty() {
        return None;
    }
    let grounded = [
        "Answer with the concrete object and the detail you can see. They may have used a synonym.",
        "Retell the single relevant observation as closely as possible. Keep the entire detail.",
    ]
    .into_iter()
    .find_map(|task| {
        let prompt = format!(
            "You are {}. Visible evidence: {}. Visitor asks {}. {task} If unsupported say you \
         can't tell. One short spoken sentence, no backstory or speculation.",
            scene.speaker,
            json!(facts),
            json!(draft)
        );
        let line = super::division::utter_with_minimum(prompt, 3, &mut generate)?;
        let line = line.split_inclusive(['.', '?', '!']).next()?.trim();
        let lower = line.to_lowercase();
        let reply: Vec<_> = tokens(&lower).collect();
        if line.contains('?')
            || scene.assigns_self_as_other(line)
            || super::spoken_question::names_another_place(scene, draft, line)
            || reply.iter().any(|w| {
                matches!(
                    *w,
                    "never" | "not" | "will" | "might" | "must" | "you" | "we"
                )
            })
        {
            return None;
        }
        let basis = facts.iter().copied().find(|fact| {
            let fact = fact.to_lowercase();
            let seen: Vec<_> = tokens(&fact).collect();
            let mut overlap = std::collections::BTreeSet::new();
            for &word in &reply {
                if connective(word)
                    || matches!(
                        word,
                        "it" | "from" | "with" | "i" | "see" | "there" | "s" | "part" | "where"
                    )
                {
                    continue;
                }
                if seen.contains(&word) {
                    overlap.insert(word);
                } else if !tokens(&q).any(|w| w == word) {
                    return false;
                }
            }
            overlap.len() >= 2 && (seen.contains(&state) || overlap.len() >= 3)
        })?;
        Some((basis, line.to_owned()))
    });
    // Word overlap alone would allow an unrelated sentence copied from
    // the scene. When the condition is implicit, require a semantic link.
    let relevant = grounded.filter(|(basis, _)| {
        let observation = basis.to_lowercase();
        // Keep a noun and its adjective together even when the spelling
        // doubles the final consonant.
        if let Some(root) = state.strip_suffix('y') {
            if tokens(&observation).any(|word| {
                word.len() >= 3 && (root == word || root.strip_prefix(word)
                    .is_some_and(|rest| rest.len() == 1 && word.ends_with(rest)))
            }) {
                return true;
            }
        }
        if tokens(&q).any(|term| term.len() > 3 && !matches!(term, "what" | "which" | "from" | "here")
            && tokens(&observation).any(|word| word == term)) {
            return true;
        }
        let prompt = format!(
            "In the sentence {}, which single word is closest in meaning to {}? Reply with just the word copied from the sentence, or NONE if nothing has that meaning.",
            json!(basis), json!(state)
        );
        let Some(word) = super::division::utter_with_minimum(prompt, 1, &mut generate) else {
            return false;
        };
        let word = word.trim_end_matches('.').to_lowercase();
        word.len() > 2 && !connective(&word) && tokens(&observation).any(|w| w == word)
    });
    let (wire, kind) = if let Some((basis, line)) = relevant {
        (
            json!({"act":"respond","basis":basis,"original":draft,"line":line}),
            "Describe a visible detail",
        )
    } else {
        // A question can assume a condition that the opening never established.
        // Only voice the gap, without turning that condition into evidence.
        if tokens(&q).count() > 4
            || facts
                .iter()
                .any(|s| tokens(&s.to_lowercase()).any(|w| w == state))
        {
            return None;
        }
        let prompt = format!(
            "Someone asks {}. You lack evidence of anything {}. Tell them briefly that you cannot tell whether anything is {}. One sentence, no guesses.",
            json!(draft), state, state
        );
        let line = super::division::utter_with_minimum(prompt, 3, &mut generate)?;
        let lower = line.to_lowercase().replace('’', "'");
        if !tokens(&lower).any(|w| w == state)
            || ![
                "can't tell",
                "cannot tell",
                "don't know",
                "not sure",
                "unsure",
                "can't say",
                "cannot determine",
                "can't determine",
            ]
            .iter()
            .any(|s| lower.contains(s))
            || line.contains(['?', ',', ';', ':'])
            || tokens(&lower).count() > 13
        {
            return None;
        }
        (
            json!({"act":"respond","original":draft,"line":line}),
            "Uncertain observation",
        )
    };
    Some((format!("Open scene: {wire}"), kind))
}

/// The shared opening can itself ask a question. Repeating the
/// question back as evidence would turn an unknown into a fact.
pub(super) fn unresolved_intent(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let terms: Vec<_> = tokens(&question).collect();
    if !matches!(terms.first()?, &"where" | &"which")
        || !terms
            .iter()
            .any(|w| matches!(*w, "meant" | "supposed" | "intended"))
    {
        return None;
    }
    let opening = scene.opening_evidence.as_deref()?;
    let mut unresolved = opening
        .split(['.', '!', '“', '”', '"', '\n'])
        .flat_map(|s| s.split_inclusive('?'))
        .filter(|s| s.ends_with('?'))
        .filter_map(|s| {
            let lower = s.to_lowercase();
            let mut shared = tokens(&lower).filter(|w| {
                w.len() >= 3
                    && terms.contains(w)
                    && !connective(w)
                    && !matches!(
                        *w,
                        "where" | "which" | "what" | "this" | "could" | "you" | "our"
                    )
            });
            let first = shared.next()?;
            let other = shared.find(|w| *w != first)?;
            let topic = shared
                .chain([other, first])
                .find(|w| !matches!(*w, "meant" | "intended" | "supposed" | "time"))?;
            Some((s.trim(), topic.to_owned()))
        });
    let (open, topic) = unresolved.next()?;
    if unresolved.next().is_some() {
        return None;
    }
    let before = opening.split_once(open)?.0;
    let name = scene.speaker.split_whitespace().next()?;
    let beat = opening_sentences(before).last()?;
    // A visible action by the speaker supplies a possible prop, never
    // permission to move it or a reason to claim a result.
    let mut words = beat
        .strip_prefix(name)?
        .strip_prefix(' ')?
        .split_whitespace();
    if !words.next()?.ends_with('s') {
        return None;
    }
    let object = words
        .take_while(|w| !matches!(*w, "in" | "on" | "by" | "under" | "with" | "from" | "at"))
        .collect::<Vec<_>>()
        .join(" ");
    let material = object.to_lowercase();
    let anchor = tokens(&material).last()?.trim_end_matches('s');
    if anchor.len() < 3 || connective(anchor) {
        return None;
    }
    let line = [
        "Pick one side or position to try.",
        "Suggest a physical test using the material.",
    ].into_iter().find_map(|task| {
        let prompt = format!(
            "You are {}. Shared puzzle: {}. Visitor asks {}. You have {}. {} \
             Make a suggestion about where we could put {} using {}. Mention both in a short sentence.",
            scene.speaker, json!(open), json!(draft), object, task, topic, object
        );
        let line = super::division::utter_with_minimum(prompt, 4, &mut generate)?;
        // Keep the proposed experiment. A narrator sometimes appends
        // a second sentence asserting the outcome in advance.
        let line = line.split_inclusive(['.', '?', '!']).next()?.trim();
        let lower = line.to_lowercase();
        (!scene.assigns_self_as_other(line) && !line.contains(name)
            && tokens(&lower).any(|w| w.trim_end_matches('s') == anchor)
            && tokens(&lower).any(|w| w == topic)
            && tokens(&lower).any(|w| matches!(w, "might" | "can" | "could" | "maybe" | "perhaps" | "would"))
            && !super::spoken_question::names_another_place(scene, draft, line))
            .then(|| line.to_owned())
    })?;
    let wire = json!({"act":"respond","original":draft,"line":line});
    Some((format!("Open scene: {wire}"), "Discuss an open question"))
}

/// A question about a person at a fixture can point back to an
/// opening action. That evidence does not establish where they are now.
pub(super) fn nearby_actor(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    if question.contains([',', ':', '"', '“', '”']) {
        return None;
    }
    let words: Vec<_> = tokens(&question).collect();
    let ["who", "is" | "was", "by" | "at" | "near" | "beside", place @ ..] = words.as_slice()
    else {
        return None;
    };
    let place = place.strip_prefix(&["the"]).unwrap_or(place);
    if !(1..=4).contains(&place.len()) || place.iter().any(|w| connective(w)) {
        return None;
    }
    let opening = scene.opening_evidence.as_deref()?;
    let anchor = *place.last()?;
    // A new account of this spot takes priority over the opening. An
    // unrelated conversation should not displace the shared evidence.
    if scene
        .recent
        .iter()
        .any(|s| tokens(&s.to_lowercase()).any(|w| w == anchor))
    {
        return None;
    }
    let mut matches = opening_sentences(opening).filter(|fact| {
        let fact = fact.to_lowercase();
        let terms: Vec<_> = tokens(&fact).collect();
        terms.ends_with(place)
    });
    let fact = matches.next()?;
    if matches.next().is_some()
        || tokens(fact).any(|word| {
            matches!(
                word,
                "not" | "never" | "away" | "from" | "left" | "if" | "might" | "or"
            )
        })
    {
        return None;
    }
    let mut cast = scene
        .present_helpers
        .iter()
        .chain(std::iter::once(&scene.speaker))
        .filter_map(|name| name.split_whitespace().next())
        .filter(|name| tokens(fact).any(|word| word == *name));
    let name = cast.next();
    if cast.next().is_some()
        || name.is_some_and(|n| {
            Some(n) != tokens(fact).next() || scene.speaker.split_whitespace().next() == Some(n)
        })
    {
        return None;
    }
    let prompt = if name.is_some() {
        format!("You are {}. Asked {}. Your sole evidence at the start: {}. Answer with the person's name and their action at that spot in past tense. One short sentence. No current whereabouts.", scene.speaker, json!(draft), json!(fact))
    } else {
        format!("As {}, answer {}. You cannot identify that person. Speak in first person and mention the place. One short sentence without names.", scene.speaker, json!(draft))
    };
    let line = super::division::utter_with_minimum(prompt, 4, &mut generate)?;
    let lower = line.to_lowercase();
    let reply: Vec<_> = tokens(&lower).collect();
    if !reply.contains(&anchor)
        || scene.assigns_self_as_other(&line)
        || super::spoken_question::names_another_place(scene, draft, &line)
    {
        return None;
    }
    if let Some(name) = name {
        if !tokens(&line).any(|w| w == name)
            || reply
                .iter()
                .any(|w| matches!(*w, "now" | "currently" | "still" | "is" | "will"))
        {
            return None;
        }
    } else if scene.present_helpers.iter().any(|n| {
        n.split_whitespace()
            .next()
            .is_some_and(|name| tokens(&line).any(|word| word == name))
    }) || !reply
        .iter()
        .any(|w| matches!(*w, "not" | "no" | "unsure" | "uncertain"))
        && !reply.windows(2).any(|p| matches!(p, ["don" | "can", "t"]))
    {
        return None;
    }
    let wire = json!({"act":"respond","original":draft,"line":line});
    Some((format!("Open scene: {wire}"), "Ask who was there"))
}

// Never promote a reminder to a new clock reading or an inspection.
// Supply the source and the most recent wording separately.
pub(super) fn review_answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let subject = scene.focus.subject.as_ref()?;
    let ask = &subject.question;
    let reply = &subject.answer;
    let known = match subject.interpretation.as_str() {
        "Recall the posted time"
            if opening_sentences(scene.opening_evidence.as_deref()?).any(|fact| fact == reply) =>
        {
            "schedule"
        }
        "Recall a spoken claim" => "reported",
        "Recall a time estimate" => "estimate",
        "Ask about time remaining" => "unknown",
        _ => return None,
    };
    let text = draft.trim().trim_end_matches(['.', '!', '?']);
    let lower = text.to_lowercase();
    let words: Vec<_> = tokens(&lower).collect();
    if words.is_empty()
        || words.len() > 10
        || text.contains([',', ';', '.', '?', '"', '\n'])
        || words
            .iter()
            .any(|w| matches!(*w, "and" | "instead" | "then" | "not" | "if" | "while"))
        || words.windows(2).any(|w| w == ["don", "t"])
    {
        return None;
    }

    let context = super::wayfinding::conversation(scene, draft);
    let request = words.strip_suffix(&["for", "me"]).unwrap_or(&words);
    if let Some(pos) = request.iter().position(|w| *w == "check") {
        if !request[..pos].iter().all(|w| {
            matches!(
                *w,
                "could" | "would" | "can" | "will" | "you" | "please" | "double"
            )
        }) || !locallore::engine::Engine::missing_inspection_target(&request[pos..].join(" "))
        {
            return None;
        }
    } else {
        // Give a named object, fresh question or new action its normal route.
        if !draft.trim_end().ends_with('?')
            || words
                .iter()
                .any(|w| matches!(*w, "a" | "an" | "the" | "your" | "my" | "we" | "i" | "they"))
            || locallore::engine::Engine::individual_inspection(draft).is_some()
        {
            return None;
        }
        let tag = super::division::ask_model(format!(
            "{context} Your last answer: {:?}. Decide what the visitor means by {}. source: asking how you know, what is still needed, or whether you are certain about that answer. other: changing the topic or giving a new direction.",
            scene.shared_previous_reply, json!(draft)), "intent", &["other", "source"], 18, &mut generate)?;
        if tag != "source" {
            return None;
        }
    }
    if known == "reported" {
        return spoken_source(scene, ask, draft, &mut generate).map(|(text, _)| text);
    }
    let previous = scene.shared_previous_reply.as_deref().unwrap_or(reply);
    let followup = subject.distance > 0;
    let (direction, anchor) = match known {
        "schedule" => (
            if followup {
                "Explain how you know: it is the scheduled opening time. Use first person and cite the schedule."
            } else {
                "Remind the visitor of the scheduled time. Mention the schedule."
            },
            reply.trim_end_matches('.').rsplit_once(" at ")?.1,
        ),
        "estimate" => (
            if followup {
                "You need the current time to update your estimate. Tell the visitor why in a statement."
            } else {
                "Ask the visitor what time it is now so you can update your estimate."
            },
            "time",
        ),
        _ => (
            "Ask who knows the start time. You have no confirmed time.",
            "start time",
        ),
    };
    let prompts = [
        if known == "estimate" && !followup {
            format!("You are {}. Ask the visitor for the current time before you update your estimate. Ask one direct question, without numbers.",scene.speaker)
        } else if known == "estimate" && subject.distance > 1 {
            format!("You are {}. The visitor asks {}. You still need to know what time it is now. Explain what you lack in a few words. No numbers.", scene.speaker,json!(draft))
        } else if known == "estimate" {
            format!("You are {}. You need the time to update your estimate. Tell the visitor what you need in one short sentence. Start with I. No numbers.",scene.speaker)
        } else if known == "schedule" {
            format!("The schedule says: {}. {} Answer in one sentence. Use the word schedule and the time {}.",json!(reply),direction,json!(anchor))
        } else {
            format!(
                "You are {}. The visitor asks {}. {} Include {}. One short sentence.",
                scene.speaker,
                json!(draft),
                direction,
                json!(anchor)
            )
        },
        if known == "estimate" && subject.distance > 1 {
            format!("You are {}. You need the time to update your estimate. Tell the visitor what you need in one short sentence. Start with I. No numbers.",scene.speaker)
        } else {
            format!(
                "{context} You are {}. {} The visitor says {}. {} Use one short sentence with {}.",
                scene.speaker,
                scene.disposition,
                json!(draft),
                direction,
                json!(anchor)
            )
        },
        format!(
            "{} Fact: {}. {} Reply in ten words or fewer. Include {}.",
            scene.speaker,
            json!(reply),
            direction,
            json!(anchor)
        ),
        format!(
            "{} Use your own words and include {}. Answer in one short sentence.",
            direction,
            json!(anchor)
        ),
        format!(
            "{}: {}. {} Only a spoken line. Include the {}.",
            scene.speaker,
            json!(reply),
            direction,
            if known == "schedule" {
                "scheduled time"
            } else {
                "missing information"
            }
        ),
    ];
    let mut repeated = None;
    for prompt in prompts {
        let Some(line) = super::division::utter_with_minimum(prompt, 3, &mut generate) else {
            continue;
        };
        // Keep a complete answer if the narrator then starts proposing
        // extra work. Never splice clauses or materialize the suggestion.
        let line = line.trim();
        let end = line
            .find(". ")
            .or_else(|| line.find("? "))
            .or_else(|| line.find("! "));
        let line = end.map_or(line, |pos| &line[..=pos]);
        let low = line.to_lowercase();
        let terms: Vec<_> = tokens(&low).collect();
        if line.eq_ignore_ascii_case(ask)
            || terms.len() > 21
            || scene.assigns_self_as_other(line)
            || super::spoken_question::names_another_place(scene, draft, line)
            || scene.unsupported_object(draft, line).is_some()
            || terms.iter().any(|w| {
                matches!(
                    *w,
                    "timeline"
                        | "confirmed"
                        | "checked"
                        | "ll"
                        | "promised"
                        | "sign"
                        | "posted"
                        | "read"
                        | "seen"
                        | "saw"
                )
            })
        {
            continue;
        }
        // Future tense is appropriate for a schedule, but never make
        // the speaker or someone else promise to carry out an action.
        if terms.contains(&"will") {
            let Some((event, _)) = reply.rsplit_once(" at ") else {
                continue;
            };
            let lower_event = event.to_lowercase();
            let name: Vec<_> = tokens(&lower_event).filter(|w| !connective(w)).collect();
            if known != "schedule"
                || name.len() < 2
                || !name[..name.len() - 1]
                    .iter()
                    .all(|word| terms.contains(word))
                || !terms
                    .windows(2)
                    .any(|p| p[0] == "will" && name.last().unwrap().trim_end_matches('s') == p[1])
            {
                continue;
            }
        }
        // A second request can never improve an estimate by itself.
        let numbers = |w: &str| {
            w.chars().any(char::is_numeric)
                || matches!(
                    w,
                    "one"
                        | "two"
                        | "three"
                        | "four"
                        | "five"
                        | "six"
                        | "seven"
                        | "eight"
                        | "nine"
                        | "ten"
                        | "eleven"
                        | "twelve"
                        | "noon"
                        | "midnight"
                )
        };
        let relevant = if known == "schedule" {
            terms.iter().any(|w| matches!(*w, "schedule" | "scheduled"))
                && !line.ends_with('?')
                && !low.contains("check")
                && {
                    let parts: Vec<_> = tokens(anchor).collect();
                    !parts.is_empty() && terms.windows(parts.len()).any(|s| s == parts)
                }
                && !terms.iter().any(|w| {
                    matches!(
                        *w,
                        "not"
                            | "unknown"
                            | "unsure"
                            | "t"
                            | "no"
                            | "pm"
                            | "am"
                            | "morning"
                            | "evening"
                    ) || numbers(w) && !tokens(anchor).any(|source| source == *w)
                })
        } else {
            (!followup || !line.ends_with('?'))
                && !terms.iter().any(|w| numbers(w))
                && terms.iter().any(|w| {
                    matches!(
                        *w,
                        "time" | "timing" | "estimate" | "estimated" | "clock" | "when"
                    )
                })
                && (line.ends_with('?')
                    || terms.iter().any(|w| {
                        matches!(
                            *w,
                            "need"
                                | "cannot"
                                | "unsure"
                                | "without"
                                | "not"
                                | "t"
                                | "missing"
                                | "require"
                                | "unknown"
                                | "only"
                        )
                    }))
        };
        if relevant {
            let wire = json!({"act":"respond","original":draft,"line":line});
            let response = format!("Open scene: {wire}");
            if !previous.eq_ignore_ascii_case(line) {
                return Some(response);
            }
            // A repeated question can warrant the same verified answer.
            // Prefer a fresh rendering if available, never an unrelated one.
            repeated = Some(response);
        }
    }
    repeated
}

/// A timing digression asks for information, not permission to advance
/// the clock. A shared opening can supply an earlier estimate, never a live
/// countdown. Keep this answer independent of a previous role or gesture.
pub(super) fn interval_question(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let words: Vec<_> = tokens(&question).collect();
    let unit = |w: &str| {
        matches!(
            w.trim_end_matches('s'),
            "minute" | "second" | "hour" | "day"
        )
    };
    // Ask about an event indirectly, without having to repeat its
    // authored name. The model can connect the question to a shared
    // notice, never supply a clock value or a permission on its own.
    let asks_when = (words.first() == Some(&"when") || words.starts_with(&["what", "time"]))
        && !words
            .iter()
            .any(|w| matches!(*w, "if" | "and" | "or" | "instead" | "should" | "would"))
        && !question.contains([',', ':', '"']);
    let mut relevant = |note: &str| -> Option<bool> {
        // The same event may have two distinct boundaries. Shared nouns
        // don't make the opening time evidence for the closing time.
        let edge = |s: &str| {
            tokens(s).find_map(|w| match w {
                "open" | "opens" | "opening" | "start" | "starts" | "begin" | "begins" => {
                    Some(true)
                }
                "close" | "closes" | "end" | "ends" | "finish" | "finishes" => Some(false),
                _ => None,
            })
        };
        if edge(&question)
            .zip(edge(&note.to_lowercase()))
            .is_some_and(|(a, b)| a != b)
        {
            return Some(false);
        }
        // For opening notices classify the question on its own. Showing
        // the model the only available answer here can bias it toward
        // treating unrelated activities as another way of asking for entry.
        if edge(&note.to_lowercase()) == Some(true) {
            let raw = generate(Generation {
                role: Role::Narrator,
                prompt: format!("Classify the timing question by the activity whose time is requested. access means the venue opens or visitors are allowed inside. start means an event itself begins. other means a separate activity, a personal arrangement, finishing or anything else. Which activity is this person asking about? {}", json!(draft)),
                schema: Some(json!({"type":"object","additionalProperties":false,
                    "properties":{"activity":{"enum":["other","access","start"]}},"required":["activity"]})),
                max_tokens: 18,
            }).ok()?;
            let parsed = serde_json::from_str::<Value>(&raw).ok()?;
            let activity = parsed["activity"].as_str()?;
            let opening =
                tokens(&note.to_lowercase()).any(|w| matches!(w, "opens" | "open" | "opening"));
            if opening
                && activity != "access"
                && matches!(words.last().copied(), Some("in" | "inside"))
            {
                // An arrival can be described from the visitor's side rather
                // than as a venue opening. Do not show the classifier a
                // clock value or any part of the outstanding assignment.
                // Only reconsider a directional complement. An unconstrained
                // yes/no check also assigned entry times to unrelated breaks.
                let arrival = generate(Generation {
                    role: Role::Narrator,
                    prompt: format!("Is the speaker asking when people can enter a place? A break or activity inside is unrelated. Choose entering only for physical entry. Question: {}", json!(draft)),
                    schema: Some(json!({"type":"object","additionalProperties":false,
                        "properties":{"topic":{"enum":["unrelated","entering"]}},"required":["topic"]})),
                    max_tokens: 18,
                }).ok()?;
                let intent = serde_json::from_str::<Value>(&arrival).ok()?;
                return Some(intent["topic"] == "entering");
            }
            return Some(activity == if opening { "access" } else { "start" });
        }
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: format!("The visitor asks: {}. The only time notice is: {}. Is the visitor asking about the event on that notice, even indirectly? An opening tells us when guests may enter, never when it closes or when unrelated things happen. Choose same event or different event.", json!(draft), json!(note)),
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"event":{"enum":["different event","same event"]}},"required":["event"]})),
            max_tokens: 18,
        }).ok()?;
        Some(serde_json::from_str::<Value>(&raw).ok()?["event"] == "same event")
    };
    let mut unrelated_notice = false;
    let mut related_boundary = None;
    if asks_when {
        let mut notices = opening_sentences(scene.opening_evidence.as_deref()?).filter(|fact| {
            let Some((event, time)) = fact.trim_end_matches('.').rsplit_once(" at ") else {
                return false;
            };
            // Recognize the clock component without dropping its day. The
            // entire source sentence, including the qualifier, remains bound.
            let time = match time.split_once(' ') {
                None => time,
                Some((clock, "today" | "tonight" | "tomorrow")) => clock,
                Some(_) => return false,
            };
            event.split_whitespace().count() >= 2
                && !fact.contains([',', ';'])
                && !tokens(&event.to_lowercase())
                    .any(|w| matches!(w, "if" | "not" | "may" | "might"))
                && (matches!(
                    time,
                    "one"
                        | "two"
                        | "three"
                        | "four"
                        | "five"
                        | "six"
                        | "seven"
                        | "eight"
                        | "nine"
                        | "ten"
                        | "eleven"
                        | "twelve"
                        | "noon"
                        | "midnight"
                ) || time.split_once(':').is_some_and(|(h, m)| {
                    h.parse::<u8>().is_ok_and(|n| n < 24)
                        && m.len() == 2
                        && m.parse::<u8>().is_ok_and(|n| n < 60)
                }))
        });
        if let Some(note) = notices.next() {
            if notices.next().is_some() {
                return None;
            }
            if relevant(note)? {
                let wire = json!({"act":"respond","original":draft,"basis":note,"line":note});
                return Some((format!("Open scene: {wire}"), "Recall the posted time"));
            }
            // A positive mismatch still leaves a question about the new
            // activity. Do not let the old notice supply its time or turn
            // this into a generic personal conversation.
            unrelated_notice = true;
            // Entry and the event itself can have different times.
            // Keep a named event as context for the speaker's uncertainty,
            // never as a clock value for the missing boundary.
            let event = note.split_once(" at ")?.0.to_lowercase();
            if tokens(&event).any(|term| {
                term.len() > 3
                    && !connective(term)
                    && words.contains(&term)
                    && !matches!(
                        term,
                        "open" | "opens" | "opening" | "begins" | "starts" | "closes" | "ends"
                    )
            }) {
                related_boundary = Some(note);
            }
        }
    }
    let duration = matches!(
        words.as_slice(),
        ["how", "long", ..] | ["how", "much", "time", ..]
    ) || matches!(words.as_slice(), ["how","many",w,..] if unit(w));
    // A request for the time of an event is not a countdown. An
    // estimate for a different event cannot supply a start time.
    let schedule = match words.as_slice() {
        ["what", "time", "is" | "are", event @ ..]
            if event.iter().any(|w| w.len() > 2 && !connective(w))
                && !event
                    .iter()
                    .any(|w| unit(w) || w.chars().any(char::is_numeric)) =>
        {
            Some(event.join(" "))
        }
        _ => None,
    };
    let interval = duration
        && words
            .iter()
            .any(|w| matches!(*w, "before" | "until" | "till" | "left" | "remaining"));
    if !(asks_when || interval || schedule.is_some())
        || question.contains([',', ':'])
        || words
            .iter()
            .any(|w| matches!(*w, "if" | "would" | "should" | "could" | "or" | "and"))
    {
        return None;
    }

    // Only the current audience's opening, and only its time cue. No
    // private plans or claims about who made the estimate.
    let mut cues = scene.opening_evidence.as_deref().unwrap_or_default()
        .split(['.', '!', '?', '“', '”', '"', '\n'])
        .map(str::trim)
        .filter(|line| line.len()<=120)
        .filter_map(|line| {
            let terms: Vec<_> = tokens(line).collect();
            // In either order, keep the amount attached to its own event.
            // A duration of work is not an estimate of time remaining.
            let (amount,scale,event) = match terms.as_slice() {
                [amount,scale,"before"|"until"|"till"|"left"|"remaining"|"to",event @ ..]
                    if unit(scale) => (*amount,*scale,event),
                [event @ .., "in",amount,scale] if unit(scale) => (*amount,*scale,event),
                _=>return None,
            };
            if event.is_empty() || event.iter().any(|w|matches!(*w,"not"|"if"|"might"|"ago")) {return None;}
            let anchor = event.iter().copied().filter(|s|s.len()>2 && *s!="will" && !connective(&s.to_lowercase()))
                .max_by_key(|s| (words.contains(&s.to_lowercase().as_str()),s.len()))?;
            let event = event.iter().copied().filter(|w| *w!="will").collect::<Vec<_>>().join(" ");
            Some((event, amount, scale, anchor))
        });
    let cue =
        cues.next()
            .filter(|_| cues.next().is_none())
            .filter(|(event, amount, scale, subject)| {
                interval
                    || words.contains(&subject.to_lowercase().as_str())
                    || asks_when && {
                        let timing = if event.ends_with(" open") {
                            format!("The opening for visitors to enter is in {amount} {scale}")
                        } else {
                            format!("{event} in {amount} {scale}")
                        };
                        let answer = relevant(&timing);
                        unrelated_notice |= answer == Some(false);
                        answer == Some(true)
                    }
            });
    if let Some((event, amount, scale, _)) = cue.as_ref().filter(|_| asks_when) {
        // Generate a short retrospective clause separately. A free
        // retelling can update a duration that was only ever an estimate.
        let estimate = format!("{amount} {scale} until {event}").to_lowercase();
        if estimate.chars().all(|c| c.is_alphanumeric() || c == ' ') {
            let prompt = format!("You are {}. Use we as the subject and the past tense of have to report this old estimate: {}. One sentence.",scene.speaker,json!(estimate));
            let pattern = format!(r"^(We|There|It|The estimate) (was|were|had) {estimate}[.]$");
            if let Ok(raw) = generate(Generation {
                role: Role::Narrator,
                prompt,
                schema: Some(json!({"type":"object","additionalProperties":false,
                    "properties":{"text":{"type":"string","pattern":pattern}},"required":["text"]})),
                max_tokens: 58,
            }) {
                let value: Value = serde_json::from_str(&raw).ok()?;
                let line = value["text"].as_str()?;
                let prefix = line.strip_suffix('.')?.strip_suffix(&estimate)?;
                if matches!(
                    prefix,
                    "We had " | "There were " | "It was " | "The estimate was "
                ) && !scene.assigns_self_as_other(line)
                    && scene.unsupported_object(draft, line).is_none()
                {
                    let wire = json!({"act":"respond","original":draft,"line":line});
                    return Some((format!("Open scene: {wire}"), "Recall a time estimate"));
                }
            }
        }
    }
    let topic: Vec<_> = words
        .iter()
        .copied()
        .filter(|w| {
            w.len() > 2
                && !connective(w)
                && !unit(w)
                && !matches!(
                    *w,
                    "when"
                        | "what"
                        | "time"
                        | "can"
                        | "will"
                        | "does"
                        | "this"
                        | "that"
                        | "they"
                        | "you"
                        | "our"
                        | "your"
                        | "there"
                        | "here"
                )
        })
        .collect();
    let schedule = schedule.or_else(|| {
        (asks_when && words.first() == Some(&"when") && !topic.is_empty())
            .then(|| words[1..].join(" "))
    });
    let prompt = if let Some((event, amount, scale, _)) = &cue {
        let note = format!("{amount} {scale} until {}", event.to_lowercase());
        if asks_when {
            format!("Someone asks {}. Tell them about the earlier estimate. Use the past tense of 'we have'. Repeat the duration and the event from this note in order: {}. Do not calculate how much is left.", json!(draft), json!(note))
        } else {
            format!("You are {}. Earlier the estimate was: {}. Remind the visitor what the estimate was FOR. Use past tense and the original amount. Just one short sentence, no guesses about the current time.",scene.speaker,json!(note))
        }
    } else if let Some(event) = &schedule {
        // Leave clock references which could answer this question for
        // grounded recall. An unrelated opening notice is not one.
        let clock = |s: &str| {
            s.chars().any(char::is_numeric)
                || tokens(&s.to_lowercase()).any(|w| matches!(w, "noon" | "midnight" | "clock"))
        };
        if topic.is_empty()
            || clock(&question)
            || scene
                .recent
                .iter()
                .any(|s| clock(s) && tokens(&s.to_lowercase()).any(|w| topic.contains(&w)))
            || !unrelated_notice && scene.opening_evidence.as_deref().is_some_and(clock)
        {
            return None;
        }
        if words.first() == Some(&"what") {
            format!("Speak as {}. The visitor asks for the start time of {}. Answer in first person. Mention the event and make clear that only its exact time is unknown to you. One short sentence.", scene.speaker, json!(event))
        } else {
            format!("You are {}. They ask {}. You don't know the timing of that activity. Respond directly in your own voice in one short sentence. Name the activity from {} and express uncertainty about when. No guesses or commitments.", scene.speaker, json!(draft), json!(event))
        }
    } else {
        let target = words
            .iter()
            .position(|w| matches!(*w, "before" | "until" | "till"))
            .map(|index| words[index + 1..].join(" "))
            .unwrap_or_else(|| "the next event".to_owned());
        format!("Speak as {}. The visitor wants to know the time left before {}. Say that you are unsure when it will happen. One short sentence about the timing only.",scene.speaker,json!(target))
    };
    let mut answer = |prompt: String| -> Option<String> {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(json!({"type":"object","properties":{"text":{"type":"string","pattern":r"^[^,;.!?\n]{8,86}[.]$"}},"required":["text"],"additionalProperties":false})),
            max_tokens: 68,
        }).ok()?;
        let line = super::spoken_question::spoken_reply(&raw, draft, &scene.speaker)?;
        let lower = line.to_lowercase();
        let reply: Vec<_> = tokens(&lower).collect();
        if super::spoken_question::names_another_place(scene, draft, &line) {
            return None;
        }
        if let Some((_, amount, scale, subject)) = cue {
            if !reply.windows(2).any(|pair| {
                (pair[0].eq_ignore_ascii_case(amount)
                    || matches!(amount, "a" | "an") && pair[0] == "one")
                    && pair[1].eq_ignore_ascii_case(scale)
            }) || !reply.iter().any(|w| w.starts_with(&subject.to_lowercase()))
                || !reply
                    .iter()
                    .any(|w| matches!(*w, "was" | "were" | "had" | "said" | "earlier" | "heard"))
                || reply.iter().filter(|w| unit(w)).count() != 1
            {
                return None;
            }
        } else if schedule.is_some()
            && (unrelated_notice
                && related_boundary.is_none()
                && !reply.iter().any(|w| topic.contains(w))
                || line.contains(['—', '–'])
                || reply
                    .iter()
                    .any(|w| matches!(*w, "noon" | "midnight" | "oclock" | "tonight" | "tomorrow"))
                || reply
                    .windows(2)
                    .any(|w| w[0] == "at" && !words.contains(&w[1])))
            || reply
                .iter()
                .any(|w| unit(w) || w.chars().any(char::is_numeric))
            || !reply
                .iter()
                .any(|w| matches!(*w, "not" | "unsure" | "unknown" | "uncertain" | "no"))
                && !reply
                    .windows(2)
                    .any(|p| p[1] == "t" && matches!(p[0], "don" | "can" | "haven"))
            || !reply.iter().any(|w| {
                matches!(*w, "time" | "long" | "when" | "timing" | "countdown")
                    || schedule.is_none() && w.len() >= 4 && words.contains(w)
            })
        {
            return None;
        }
        Some(line)
    };
    // Retry an incomplete or echoed answer with just the subject of
    // the actual question. No time value is supplied or silently guessed.
    let line = answer(prompt).or_else(|| {
        if cue.is_some() || schedule.is_none() {
            return None;
        }
        answer(format!("Speak as {}. The only thing you do not know is the time. The activity is {}. Say so in first person using that subject and the word time or when. A single brief sentence. Do not add a second thought.", scene.speaker, json!(topic.join(" "))))
    })?;
    let wire = match related_boundary.filter(|_| cue.is_none() && schedule.is_some()) {
        Some(note) => json!({"act":"respond","original":draft,"basis":note,
            "line":format!("{line} {note}")}),
        None => json!({"act":"respond","original":draft,"line":line}),
    };
    Some((format!("Open scene: {wire}"), "Ask about time remaining"))
}

pub(super) fn question_for_speaker<'a>(speaker: &str, draft: &'a str) -> Option<&'a str> {
    let question = after_topic_change(draft)
        .unwrap_or(draft)
        .trim()
        .strip_suffix('?')?;
    if question.contains(['?', '!', '.', ';', '\n']) {
        return None;
    }
    let name = speaker.split_whitespace().next().unwrap_or(speaker);
    let addresses_speaker = |address: &str| {
        address.trim().eq_ignore_ascii_case(name) || address.trim().eq_ignore_ascii_case(speaker)
    };
    let question = question
        .split_once(',')
        .filter(|(address, _)| addresses_speaker(address))
        .map_or(question, |(_, question)| question.trim());
    let question = question
        .rsplit_once(',')
        .filter(|(_, address)| addresses_speaker(address))
        .map_or(question, |(question, _)| question.trim());
    let question = [speaker, name]
        .into_iter()
        .find_map(|address| {
            let prefix = question.get(..address.len())?;
            let rest = question.get(address.len()..)?;
            (prefix.eq_ignore_ascii_case(address) && rest.starts_with(' '))
                .then(|| rest.trim_start())
        })
        .unwrap_or(question);
    Some(question)
}

/// Readability establishes that a check is possible. It supplies no result
/// to report, even when the speaker is responsible for taking the reading.
pub(super) fn readable_status<'a>(
    opening: &'a str,
    speaker: &str,
    draft: &str,
) -> Option<OpeningAnswer<'a>> {
    let question = question_for_speaker(speaker, draft)?.to_lowercase();
    let (request, object) = question.rsplit_once(" about ")?;
    if !["what should ", "what do ", "what does "]
        .iter()
        .any(|prefix| request.starts_with(prefix))
        || ![" know", " understand"]
            .iter()
            .any(|last| request.ends_with(last))
        || request.contains([',', ':'])
    {
        return None;
    }
    fn without_article(text: &str) -> &str {
        ["the ", "this ", "that "]
            .iter()
            .find_map(|article| text.strip_prefix(article))
            .unwrap_or(text)
    }
    let object = without_article(object);
    let mut facts = opening_sentences(opening).filter(|fact| {
        let lower = fact.to_lowercase();
        [
            " is readable.",
            " is still readable.",
            " can be read.",
            " can still be read.",
        ]
        .iter()
        .find_map(|suffix| lower.strip_suffix(suffix))
        .is_some_and(|subject| without_article(subject) == object)
    });
    let fact = facts.next()?;
    if facts.next().is_some() {
        return None;
    }
    Some(OpeningAnswer {
        fact,
        options: [
            format!("{fact} That tells us we can read it. It doesn't tell us what it shows."),
            format!("{fact} I'd get an actual reading before I report a result."),
        ],
    })
}

fn placement_target(question: &str) -> Option<(&str, &str)> {
    let rest = [
        "what is ",
        "what’s ",
        "what's ",
        "what rests ",
        "what sits ",
        "what lies ",
        "what is resting ",
        "what is sitting ",
        "what is lying ",
    ]
    .iter()
    .find_map(|prefix| {
        question.strip_prefix(prefix).filter(|rest| {
            ["on ", "under ", "in "]
                .iter()
                .any(|relation| rest.starts_with(relation))
        })
    })?;
    let (relation, target) = rest.split_once(' ')?;
    let target = target.strip_prefix("the ").unwrap_or(target);
    let parts = tokens(target).collect::<Vec<_>>();
    if !(1..=7).contains(&parts.len())
        || target.contains([',', ':', '"', '“', '”'])
        || parts
            .iter()
            .any(|word| matches!(*word, "and" | "or" | "if" | "now" | "not"))
    {
        return None;
    }
    Some((relation, target))
}

pub(super) fn direct_placement_question(speaker: &str, draft: &str) -> bool {
    question_for_speaker(speaker, draft)
        .is_some_and(|question| placement_target(&question.to_lowercase()).is_some())
}

/// Attribute the answer to one visible, explicit placement. Never infer it
/// from an object merely being mentioned near the requested surface.
fn opening_placement<'a>(opening: &'a str, question: &str) -> Option<OpeningAnswer<'a>> {
    let (relation, target) = placement_target(question)?;
    let target = tokens(target).collect::<Vec<_>>();
    let relation = format!(" {relation} ");
    let mut matches = opening_sentences(opening).filter_map(|fact| {
        let statement = fact.strip_suffix('.')?;
        let (subject_and_verb, place) = statement.rsplit_once(&relation)?;
        let place = place.to_lowercase();
        let place = place.strip_prefix("the ").unwrap_or(&place);
        if !tokens(place).eq(target.iter().copied()) || subject_and_verb.contains([',', ':', ';']) {
            return None;
        }
        let words = tokens(subject_and_verb).collect::<Vec<_>>();
        if words.iter().any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "and"
                    | "or"
                    | "not"
                    | "never"
                    | "if"
                    | "unless"
                    | "would"
                    | "could"
                    | "might"
                    | "should"
                    | "said"
                    | "appears"
                    | "seems"
            )
        }) {
            return None;
        }
        let verb = words.iter().position(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "puts"
                    | "put"
                    | "set"
                    | "sets"
                    | "places"
                    | "placed"
                    | "lays"
                    | "laid"
                    | "rests"
                    | "rested"
                    | "sits"
                    | "sat"
                    | "lies"
                    | "lay"
                    | "is"
            )
        })?;
        if verb == 0 {
            return None;
        }
        let token = words[verb];
        let offset = token.as_ptr() as usize - subject_and_verb.as_ptr() as usize;
        let follows = subject_and_verb.get(offset + token.len()..)?.trim();
        let object = if matches!(
            token.to_ascii_lowercase().as_str(),
            "rests" | "rested" | "sits" | "sat" | "lies" | "lay" | "is"
        ) {
            if !follows.is_empty() {
                return None;
            }
            subject_and_verb.get(..offset)?.trim()
        } else {
            follows
        };
        let first = tokens(object).next()?.to_ascii_lowercase();
        if object.len() > 80
            || tokens(object).count() > 8
            || matches!(
                first.as_str(),
                "it" | "them" | "there" | "someone" | "something"
            )
        {
            return None;
        }
        let answer = if matches!(
            first.as_str(),
            "my" | "your" | "his" | "her" | "their" | "our"
        ) {
            format!("The {}", object.get(first.len()..)?.trim_start())
        } else {
            object.to_owned()
        };
        Some(OpeningAnswer {
            fact,
            options: [format!("{answer}."), format!("{answer} is there.")],
        })
    });
    matches.next().filter(|_| matches.next().is_none())
}

fn without_determiner(phrase: &str) -> &str {
    [
        "the ", "a ", "an ", "my ", "our ", "your ", "his ", "her ", "their ", "its ",
    ]
    .iter()
    .find_map(|prefix| phrase.strip_prefix(prefix))
    .unwrap_or(phrase)
}

fn location_target(question: &str) -> Option<(&str, bool)> {
    let placement = question.strip_prefix("where did you ").and_then(|rest| {
        ["leave ", "put ", "set ", "place ", "lay "]
            .iter()
            .find_map(|verb| rest.strip_prefix(verb))
    });
    let target = placement.or_else(|| {
        ["where is ", "where's ", "where’s ", "where was "]
            .iter()
            .find_map(|prefix| question.strip_prefix(prefix))
    })?;
    let target = [" now", " at the start", " when we arrived"]
        .iter()
        .find_map(|suffix| target.strip_suffix(suffix))
        .unwrap_or(target);
    let target = without_determiner(target);
    bounded_location_target(target).then_some((target, placement.is_some()))
}

fn named_location_target(question: &str) -> Option<(&str, &str)> {
    let phrase = question.strip_prefix("where did ")?;
    let phrase = [" at the start", " when we arrived"]
        .iter()
        .find_map(|suffix| phrase.strip_suffix(suffix))
        .unwrap_or(phrase);
    let (actor, clause) = named_placement_clause(phrase, placement_infinitive)?;
    let object = without_determiner(clause.split_once(' ')?.1);
    bounded_location_target(object).then_some((actor, object))
}

fn placement_infinitive(word: &str) -> bool {
    matches!(word, "leave" | "put" | "set" | "place" | "lay")
}

fn named_placement_clause(
    phrase: &str,
    accepts_verb: impl Fn(&str) -> bool,
) -> Option<(&str, &str)> {
    phrase.match_indices(' ').take(3).find_map(|(split, _)| {
        let actor = &phrase[..split];
        let clause = &phrase[split + 1..];
        let verb = clause.split_once(' ')?.0;
        (accepts_verb(verb) && bounded_location_target(actor)).then_some((actor, clause))
    })
}

fn bounded_location_target(target: &str) -> bool {
    (1..=6).contains(&tokens(target).count())
        && !target.contains([',', ':', '"', '“', '”'])
        && !tokens(target).any(|word| {
            matches!(
                word,
                "i" | "you"
                    | "we"
                    | "it"
                    | "he"
                    | "she"
                    | "they"
                    | "and"
                    | "or"
                    | "if"
                    | "not"
                    | "going"
                    | "would"
                    | "could"
            )
        })
}

pub(super) fn direct_location_or_placement_question(speaker: &str, draft: &str) -> bool {
    question_for_speaker(speaker, draft).is_some_and(|question| {
        let question = question.to_lowercase();
        location_target(&question).is_some()
            || named_location_target(&question).is_some()
            || witness_location_target(&question).is_some()
            || placement_question(&question).is_some()
            || placement_and_evidence(&question).is_some()
    })
}

const PLACEMENT_RELATIONS: &[&str] = &["on", "in", "under", "beside", "behind", "by", "at"];

fn bounded_placement(placement: &str) -> Option<&str> {
    let (relation, place) = placement.split_once(' ')?;
    if !PLACEMENT_RELATIONS.contains(&relation)
        || !["the ", "a ", "an "]
            .iter()
            .any(|prefix| place.starts_with(prefix))
        || !(2..=8).contains(&tokens(place).count())
        || !place
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch.is_whitespace() || ch == '-')
        || tokens(place).any(|word| {
            matches!(
                word,
                "and"
                    | "or"
                    | "if"
                    | "unless"
                    | "was"
                    | "were"
                    | "not"
                    | "would"
                    | "could"
                    | "might"
            )
        })
    {
        return None;
    }
    Some(placement)
}

struct OpeningPlacement<'a> {
    verb: &'a str,
    location: &'a str,
    purpose: Option<&'a str>,
}

fn first_person_placement<'a>(sentence: &'a str, target: &str) -> Option<OpeningPlacement<'a>> {
    let (verb, rest) = sentence.strip_prefix("I ")?.split_once(' ')?;
    if !matches!(verb, "left" | "put" | "set" | "placed" | "laid") {
        return None;
    }
    let object = ["the ", "a ", "an "]
        .iter()
        .find_map(|article| rest.strip_prefix(article))?;
    let name = object.get(..target.len())?;
    if !name.eq_ignore_ascii_case(target) {
        return None;
    }
    let location = object.get(name.len()..)?.strip_prefix(' ')?;
    let (location, purpose) = location
        .match_indices(' ')
        .find_map(|(split, _)| {
            let tail = &location[split + 1..];
            ["for ", "so ", "because "]
                .iter()
                .any(|prefix| tail.starts_with(prefix))
                .then_some((&location[..split], tail))
        })
        .map_or((location, None), |(place, purpose)| {
            let purpose = (tokens(purpose).count() >= 2 && !purpose.contains([';', ':', ',']))
                .then_some(purpose);
            (place, purpose)
        });
    Some(OpeningPlacement {
        verb,
        location: bounded_placement(location)?,
        purpose,
    })
}

#[derive(Clone, Copy)]
enum PlacementQuestionKind<'a> {
    Actor,
    Confirmation,
    NamedConfirmation(&'a str),
    Purpose,
}

fn placement_question(question: &str) -> Option<(&str, Option<&str>, PlacementQuestionKind<'_>)> {
    let (phrase, kind) = if let Some(phrase) = question
        .strip_prefix("who ")
        .or_else(|| question.strip_prefix("whose hand "))
        .or_else(|| question.strip_prefix("whose hands "))
    {
        (phrase, PlacementQuestionKind::Actor)
    } else if let Some(phrase) = question.strip_prefix("did you ") {
        (phrase, PlacementQuestionKind::Confirmation)
    } else if let Some(phrase) = question.strip_prefix("did ") {
        let (actor, clause) = named_placement_clause(phrase, placement_infinitive)?;
        (clause, PlacementQuestionKind::NamedConfirmation(actor))
    } else {
        let phrase = question
            .strip_prefix("why did you ")
            .or_else(|| question.strip_prefix("what did you ")?.strip_suffix(" for"))?;
        (phrase, PlacementQuestionKind::Purpose)
    };
    let (verb, phrase) = phrase.split_once(' ')?;
    let placement_verb = match kind {
        PlacementQuestionKind::Actor => matches!(
            verb,
            "left" | "put" | "set" | "placed" | "laid" | "slid" | "tucked" | "slipped"
        ),
        _ => placement_infinitive(verb),
    };
    if !placement_verb {
        return None;
    }
    let phrase = without_determiner(phrase.strip_suffix(" at the start").unwrap_or(phrase));
    let (target, place) = phrase
        .match_indices(' ')
        .find_map(|(split, _)| {
            bounded_placement(&phrase[split + 1..]).map(|place| (&phrase[..split], Some(place)))
        })
        .unwrap_or((phrase.strip_suffix(" there").unwrap_or(phrase), None));
    if matches!(kind, PlacementQuestionKind::NamedConfirmation(_)) && place.is_none() {
        return None;
    }
    bounded_location_target(target).then_some((target, place, kind))
}

// A name and placement must occur in the same unquoted sentence. A shorter
// question can omit modifiers, but it cannot combine parts of two actions.
fn placement_phrase_matches(known: &str, asked: &str) -> bool {
    let known = known.to_lowercase();
    let known: Vec<_> = tokens(without_determiner(&known)).collect();
    let asked: Vec<_> = tokens(without_determiner(asked)).collect();
    !asked.is_empty() && known.ends_with(&asked)
}

fn named_opening_placement<'a>(
    sentence: &'a str,
    target: &str,
    asked_place: Option<&str>,
) -> Option<(&'a str, &'static str, &'a str)> {
    let (actor, past, _, location) = placement_parts(sentence, Some(target), asked_place)?;
    Some((actor, past, location))
}

fn placement_parts<'a>(
    sentence: &'a str,
    target: Option<&str>,
    asked_place: Option<&str>,
) -> Option<(&'a str, &'static str, &'a str, &'a str)> {
    sentence.match_indices(' ').take(3).find_map(|(split, _)| {
        let actor = &sentence[..split];
        let (verb, rest) = sentence[split + 1..].split_once(' ')?;
        let past = match verb {
            "leaves" | "left" => "left",
            "puts" | "put" => "put",
            "sets" | "set" => "set",
            "places" | "placed" => "placed",
            "lays" | "laid" => "laid",
            _ => return None,
        };
        if subject_in(sentence, &[verb]) != Some(actor)
            || !actor
                .split_whitespace()
                .all(|word| word.starts_with(char::is_uppercase))
            || matches!(
                actor,
                "Someone" | "Anyone" | "Nobody" | "Everybody" | "No One"
            )
        {
            return None;
        }
        let (object, location) = rest.match_indices(' ').find_map(|(split, _)| {
            if target.is_some_and(|asked| !placement_phrase_matches(&rest[..split], asked)) {
                return None;
            }
            let query = &rest[split + 1..];
            let location = [" for ", " so ", " because "]
                .iter()
                .filter_map(|tail| query.find(tail))
                .min()
                .map_or(query, |end| &query[..end]);
            Some((&rest[..split], bounded_placement(location)?))
        })?;
        if asked_place.is_some_and(|asked| !placement_matches(location, asked)) {
            return None;
        }
        Some((actor, past, object, location))
    })
}

/// A tentative method can depend on the visitor's previous question
/// even when the answer only mentions a property of the object.
/// Both sides come from the latest receipt shared with this audience.
pub(super) fn method_followup(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let asked = scene.shared_cue_context.first()?;
    let answered = scene.shared_previous_reply.as_deref()?;
    let question = draft.trim().strip_suffix('?')?.to_lowercase();
    if !asked.ends_with('?')
        || answered.ends_with('?')
        || !scene.perception_limits.is_empty()
        || question.contains(['?', '.', '!', ';', '\n', '"'])
    {
        return None;
    }
    let words: Vec<_> = tokens(&question).collect();
    let method = matches!(
        words.as_slice(),
        ["what", "about" | "if", ..] | ["how", "could" | "would" | "can", "i" | "we", ..]
    ) || matches!(words.as_slice(), ["would" | "could", action, ..] if action.ends_with("ing"));
    if !method
        || !words
            .iter()
            .any(|w| matches!(*w, "it" | "them" | "that" | "these" | "those"))
    {
        return None;
    }
    let who = scene.speaker.split_whitespace().next()?;
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!("Visitor: {asked}\n{who}: {answered}\nVisitor: {draft}\nAs {who}, give your own practical reaction to the new method. Which part might work or get in the way? Mention that detail in your reply. Just speak in one short sentence."),
        schema: Some(json!({"type":"object","properties":{"text":{"type":"string","maxLength":200}},
            "required":["text"],"additionalProperties":false})),
        max_tokens: 94,
    }).ok()?;
    let line = super::spoken_question::spoken_reply(&raw, draft, &scene.speaker)?;
    let lower = line.to_lowercase();
    let concrete = words.iter().filter(|w| {
        w.len() >= 4
            && !connective(w)
            && !matches!(
                **w,
                "what" | "about" | "would" | "could" | "that" | "them" | "those" | "these"
            )
    });
    if !concrete
        .into_iter()
        .any(|w| tokens(&lower).any(|t| t == *w))
        || !tokens(&lower).any(|w| matches!(w, "might" | "could" | "would"))
        || super::spoken_question::names_another_place(scene, draft, &line)
    {
        return None;
    }
    let wire = json!({"act":"respond","original":draft,"line":line});
    Some((format!("Open scene: {wire}"), "Consider the new method"))
}

/// Resolve a named object only where its material directly modifies the
/// noun. A placement can describe both the item and the surface beneath it.
fn described_material<'a>(opening: &'a str, question: &str) -> Option<OpeningAnswer<'a>> {
    use locallore::host::creator_voice::material_term;
    let subject = if let Some(rest) = question.strip_prefix("what material is ") {
        rest.strip_suffix(" made of")
            .or_else(|| rest.strip_suffix(" made from"))
            .unwrap_or(rest)
    } else {
        let rest = question
            .strip_prefix("what is ")
            .or_else(|| question.strip_prefix("what's "))
            .or_else(|| question.strip_prefix("what’s "))?;
        rest.strip_suffix(" made of")
            .or_else(|| rest.strip_suffix(" made from"))?
    };
    let subject = subject.strip_prefix("the ").unwrap_or(subject);
    let name = subject.split_whitespace().last()?;
    if !subject.chars().all(|c| c.is_alphabetic() || c == ' ')
        || connective(name)
        || matches!(name, "it" | "this" | "that" | "he" | "she" | "they" | "you")
    {
        return None;
    }
    // Count before filtering. A second mention in dialogue or an
    // exclamation can make the reference ambiguous even if we can't cite it.
    if tokens(opening)
        .filter(|w| w.eq_ignore_ascii_case(name))
        .take(2)
        .count()
        != 1
    {
        return None;
    }
    let fact = opening_sentences(opening)
        .find(|fact| tokens(fact).any(|word| word.eq_ignore_ascii_case(name)))?;
    // A straight single quote is also an apostrophe. Don't attribute a
    // middle sentence of a quotation to the room when the scope is unclear.
    let (prefix, _) = opening.split_once(fact)?;
    if prefix.split_whitespace().any(|word| word.starts_with('\''))
        || prefix.matches('“').count() != prefix.matches('”').count()
    {
        return None;
    }
    let statement = fact.strip_suffix('.')?;
    let phrase = if let Some((_, _, _, location)) = placement_parts(statement, None, None) {
        location.split_once(' ')?.1
    } else {
        statement
    };
    let lower = phrase.to_lowercase();
    let description = ["the ", "a ", "an "]
        .iter()
        .find_map(|p| lower.strip_prefix(p))?;
    let (before, after) = description.split_once(&format!(" {name}"))?;
    // Require the end of the noun phrase. A brass rail cover can say
    // something about the cover without establishing what the rail is.
    if !after.is_empty()
        && !matches!(
            after.strip_prefix(' ')?.split_whitespace().next()?,
            "lies" | "stands" | "hangs" | "runs" | "rests" | "skids" | "sits" | "slides" | "spans"
        )
    {
        return None;
    }
    let mut observed = before.split_whitespace();
    if !material_term(observed.next_back()?)
        || !matches!(
            observed.next(),
            None | Some("curved" | "straight" | "small" | "large" | "old" | "new")
        )
        || observed.next().is_some()
    {
        return None;
    }
    let mut observed = before.split_whitespace();
    if subject
        .split_whitespace()
        .rev()
        .skip(1)
        .any(|modifier| observed.rfind(|w| *w == modifier).is_none())
    {
        return None;
    }
    // Describe the appearance, keeping the noun intact. A paper clip
    // needn't be made of paper, and "wooden" isn't a substance name.
    let article = if before.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    Some(OpeningAnswer {
        fact,
        options: [
            format!("It looks like {article} {before} {name}."),
            format!("I see {article} {before} {name}."),
        ],
    })
}

/// A direct observation can survive a change of subject. Only use a
/// single locally described referent. Do not pair a modifier on one
/// object with the object after a preposition, or use attributed speech.
fn described_colour(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    use locallore::host::creator_voice::colour_term;
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let words: Vec<_> = tokens(&question).collect();
    if !words
        .iter()
        .any(|w| matches!(*w, "color" | "colour" | "hue"))
        || !words.iter().any(|w| matches!(*w, "what" | "which"))
        || words
            .iter()
            .any(|w| matches!(*w, "or" | "and" | "should" | "would" | "if" | "could"))
        || !scene.perception_limits.is_empty()
    {
        return None;
    }
    let mut found = None;
    for fact in opening_sentences(scene.opening_evidence.as_deref()?) {
        let terms: Vec<_> = tokens(fact).collect();
        if terms.iter().filter(|t| colour_term(t)).count() != 1 {
            continue;
        }
        for (i, &hue) in terms.iter().enumerate().filter(|(_, t)| colour_term(t)) {
            let mut description =
                terms[i + 1..].iter().copied().take(2).take_while(|w| {
                    !connective(w) && !colour_term(w) && !matches!(*w, "and" | "or")
                });
            let Some(object) = description.find(|w| {
                words.iter().any(|t| {
                    t.len() > 2
                        && !connective(t)
                        && t.trim_end_matches('s')
                            .eq_ignore_ascii_case(w.trim_end_matches('s'))
                })
            }) else {
                continue;
            };
            if found.replace((fact, hue, object)).is_some() {
                return None;
            }
        }
    }
    let (basis, hue, object) = found?;
    if super::spoken_question::names_another_place(scene, draft, basis) {
        return None;
    }
    let prompt = format!(
        "As {}, answer the visitor from this observation: {}. Visitor: {}. Answer in a short, complete spoken sentence about the color of the {}. If the question is about a change, a different object, or a decision instead, return an empty reply.",
        scene.speaker, json!(basis), json!(draft), object
    );
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 55,
        schema: Some(
            json!({"type":"object","properties":{"reply":{"type":"string","maxLength":100}},
            "required":["reply"],"additionalProperties":false}),
        ),
    })
    .ok()?;
    let data = serde_json::from_str::<Value>(&raw).ok()?;
    let line = data["reply"].as_str()?.trim();
    if !tokens(line).any(|w| hue.eq_ignore_ascii_case(w))
        || tokens(line).any(|w| {
            !connective(&w.to_lowercase())
                && !matches!(
                    w.to_lowercase().as_str(),
                    "it" | "s" | "they" | "re" | "color" | "colour"
                )
                && !tokens(basis).any(|t| t.eq_ignore_ascii_case(w))
        })
        || line.contains(['?', '\n'])
    {
        return None;
    }
    let wire = json!({"act":"respond","basis":basis,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Ask about the evidence"))
}

/// Keep a visible property separate from a tactile one. These are questions
/// about the current evidence, not attempts to handle or change the object.
pub(super) fn perception(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    use locallore::host::creator_voice::{colour_term, texture_term};
    let text = draft.trim().strip_suffix('?')?.to_lowercase();
    let words: Vec<_> = tokens(&text).collect();
    if text.contains(['!', ';', '"', '“', '”', '.'])
        || text.matches('?').count() > 1
        || !scene.perception_limits.is_empty()
        || matches!(words.first().copied()?, "i" | "we" | "let")
    {
        return None;
    }
    let has = |term| words.contains(&term);
    let touch = has("touch") || has("feel") || has("fingertip");
    if !touch && !text.contains('?') {
        if let Some(answer) = question_for_speaker(&scene.speaker, draft)
            .and_then(|q| described_material(scene.opening_evidence.as_deref()?, &q.to_lowercase()))
            .filter(|answer| {
                !super::spoken_question::names_another_place(scene, draft, answer.fact)
            })
        {
            return line_for(answer, scene, draft, generate);
        }
        if let Some(answer) = described_colour(scene, draft, &mut generate) {
            return Some(answer);
        }
    }
    let paired = text.split_once('?').is_some_and(|(first, other)| {
        tokens(first).any(|w| matches!(w, "colour" | "color"))
            && matches!(tokens(other).next(), Some("how" | "can" | "could" | "what"))
            && tokens(other).any(|w| matches!(w, "feel" | "tell" | "texture"))
            && !tokens(other).any(|w| matches!(w, "will" | "should" | "may" | "borrow"))
    }) && touch;
    let about_hue = !text.contains('?')
        && has("feel")
        && matches!(words.first().copied()?, "is" | "can" | "could")
        && words.iter().any(|word| colour_term(word))
        && !words
            .windows(2)
            .any(|pair| pair[0] == "feel" && colour_term(pair[1]) && !has("something"));
    let test = locallore::host::creator_voice::tactile_comparison(draft);
    let (basis, prompt, label) = if paired || about_hue {
        let mut observed =
            opening_sentences(scene.opening_evidence.as_deref()?).filter_map(|fact| {
                let mut terms = tokens(fact);
                let hue = terms.find(|word| colour_term(word))?;
                let named = terms.take(3).any(|next| {
                    words.iter().any(|t| {
                        t.len() > 2
                            && !connective(t)
                            && next
                                .trim_end_matches('s')
                                .eq_ignore_ascii_case(t.trim_end_matches('s'))
                    })
                });
                (paired && named || about_hue && words.iter().any(|w| hue.eq_ignore_ascii_case(w)))
                    .then_some((fact, hue))
            });
        let (fact, hue) = observed.next()?;
        if observed.next().is_some() || tokens(fact).any(texture_term) {
            return None;
        }
        let prompt = if paired {
            format!("Answer both questions in one spoken line. Visitor asks: {} Answer with this visible color: {hue}. Admit that you cannot tell the texture from looks.", json!(draft))
        } else {
            format!("{draft} Tell me in one short sentence why I can't. Use the word {hue}.")
        };
        (fact, prompt, "Ask about the evidence")
    } else if test {
        let fact = scene
            .advice_context
            .as_deref()?
            .split_inclusive('.')
            .find(|s| tokens(s).any(texture_term))?
            .trim();
        if fact.len() > 180
            || fact.contains(['“', '”', '"'])
            || super::spoken_question::names_another_place(scene, draft, fact)
        {
            return None;
        }
        let prompt = format!("How to use touch alone? {fact} Give one short instruction to compare surfaces by feel. Begin with Try.");
        (fact, prompt, "Suggest a comparison")
    } else {
        return None;
    };
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        max_tokens: 82,
        schema: Some(
            json!({"type":"object","properties":{"reply":{"type":"string","maxLength":170}},
            "required":["reply"],"additionalProperties":false}),
        ),
    })
    .ok()?;
    let data = serde_json::from_str::<Value>(&raw).ok()?;
    let line = data["reply"].as_str()?.trim();
    let lower = line.to_lowercase().replace('’', "'");
    let supported = |word: &str| tokens(basis).any(|seen| word.eq_ignore_ascii_case(seen));
    if tokens(line).any(|w| (texture_term(w) || colour_term(w)) && !supported(w)) {
        return None;
    }
    if paired || about_hue {
        if !tokens(line).any(colour_term)
            || !["can't", "don't", "cannot", " not ", "unable"]
                .iter()
                .any(|w| lower.contains(w))
        {
            return None;
        }
    } else if !lower.starts_with("try ") || !tokens(line).any(texture_term) {
        return None;
    }
    let wire = json!({"act":"respond","basis":basis,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), label))
}

/// Keep the full observation for a linked question. Restrict pronouns
/// to the immediately preceding account the current audience actually
/// heard. The room may contain several other people and objects.
pub(super) fn paired_detail(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let (lead, rest) = draft.split_at(draft.find('?')? + 1);
    let first = question_for_speaker(&scene.speaker, lead)?.to_lowercase();
    let opening = scene.opening_evidence.as_deref()?;
    // Resolve the pronoun before parsing. Keep the common target
    // parser strict for callers without access to witnessed history.
    let prior = if rest.trim().is_empty() {
        let line = scene
            .shared_previous_reply
            .as_deref()?
            .trim_end_matches('.');
        let prior = placement_parts(line, None, None)?;
        let (_, object) = first.split_once(' ')?;
        let (_, reference) = object.split_once(' ')?;
        if !matches!(reference, "it" | "it there") {
            return None;
        }
        Some(prior)
    } else {
        None
    };
    let resolved = prior.map(|(_, _, object, _)| first.replacen(" it", &format!(" {object}"), 1));
    let (target, place, PlacementQuestionKind::Actor) =
        placement_question(resolved.as_deref().unwrap_or(&first))?
    else {
        return None;
    };
    if prior.is_none() {
        let second = question_for_speaker(&scene.speaker, rest.trim())?.to_lowercase();
        // A separate decision, hypothetical, or request must still pass
        // through whole-turn interpretation.
        if !matches!(tokens(&second).next()?, "what" | "which" | "how")
            || !tokens(&second).any(|w| w == "it" || w == "its")
            || tokens(&second).any(|w| {
                matches!(
                    w,
                    "you" | "i" | "we" | "would" | "can" | "could" | "should" | "if"
                )
            })
        {
            return None;
        }
        // A visible arrival can establish appearance without identifying a sender.
        if let Some(answer) = attributed_arrival(opening, &first) {
            let line = answer.speak(&scene.speaker, lead, generate).ok()?;
            let wire = json!({"act":"respond","basis":answer.fact,"line":line,"original":draft});
            return Some((format!("Open scene: {wire}"), "Ask about the opening"));
        }
    }
    let mut candidates = opening_sentences(opening).filter_map(|fact| {
        let parts = placement_parts(fact.strip_suffix('.')?, None, place)?;
        // A description may leave out a middle modifier. Every
        // supplied modifier still has to belong to this one noun,
        // in order. The noun itself is never optional.
        let known = without_determiner(parts.2).to_lowercase();
        let mut available = tokens(&known);
        if tokens(target).last() != tokens(&known).last()
            || !tokens(target).all(|word| available.any(|token| token == word))
            || prior.is_some_and(|source| source != parts)
        {
            return None;
        }
        Some((fact, parts))
    });
    let (fact, (actor, past, object, location)) = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    let direction = if prior.is_some() {
        format!(
            "{} Who put it there? Reply only with the person’s name.",
            json!(fact)
        )
    } else {
        format!("Tell someone what happened. Use the past tense of {} Start with the same name, keep every detail.", json!(fact))
    };
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: direction,
        max_tokens: 68,
        schema: Some(
            json!({"type":"object","properties":{"reply":{"type":"string","maxLength":160}},
            "required":["reply"],"additionalProperties":false}),
        ),
    })
    .ok()?;
    let data = serde_json::from_str::<Value>(&raw).ok()?;
    let line = data["reply"].as_str()?.trim();
    let claim = line.trim_end_matches(['.', '!']);
    if !(prior.is_some() && claim.eq_ignore_ascii_case(actor))
        && placement_parts(claim, None, place) != Some((actor, past, object, location))
    {
        return None;
    }
    let wire = json!({"act":"respond","basis":fact,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Ask about the opening"))
}

// Resolve either end of a single relation. The player need not repeat
// every adjective. Only the source's words can describe the actual object.
pub(super) fn placed_detail(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = question_for_speaker(&scene.speaker, draft)?.to_lowercase();
    let (who, what, place) = if let Some(rest) = question.strip_prefix("what did ") {
        let (actor, action) = named_placement_clause(rest, placement_infinitive)?;
        (
            Some(actor),
            None,
            bounded_placement(action.split_once(' ')?.1)?,
        )
    } else {
        let (object, Some(place), PlacementQuestionKind::Actor) = placement_question(&question)?
        else {
            return None;
        };
        (None, Some(object), place)
    };
    let mut candidates = opening_sentences(scene.opening_evidence.as_deref()?).filter_map(|fact| {
        let (actor, past, object, _) = placement_parts(fact.strip_suffix('.')?, None, Some(place))?;
        if !bounded_location_target(without_determiner(object)) || object.contains([':', ';', ','])
        {
            return None;
        }
        if let Some(target) = what {
            let mut modifiers = tokens(target).collect::<Vec<_>>();
            let noun = modifiers.pop()?;
            if !tokens(object).last()?.eq_ignore_ascii_case(noun) {
                return None;
            }
            // Leave simple questions to the existing attribution path.
            if !modifiers.iter().any(|word| {
                !connective(word) && tokens(object).any(|known| known.eq_ignore_ascii_case(word))
            }) {
                return None;
            }
        }
        Some((fact, actor, past, object))
    });
    let (fact, actor, past, object) = candidates.next()?;
    if candidates.next().is_some()
        || what.is_some_and(|target| placement_phrase_matches(object, target))
    {
        return None;
    }

    // Pose the resolved question, not a possibly mistaken name supplied
    // by the visitor. Never detach an object from the person who placed it.
    let direction = if who.is_some() {
        format!("What did {actor} put there? Answer in one short spoken sentence using the person's name and the object.")
    } else {
        "Who put the object there? Answer just the person's name.".to_owned()
    };
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: format!("You observed this: {}. {direction}", json!(fact)),
        max_tokens: 62,
        schema: Some(
            json!({"type":"object","properties":{"reply":{"type":"string","maxLength":145}},
            "required":["reply"],"additionalProperties":false}),
        ),
    })
    .ok()?;
    let data = serde_json::from_str::<Value>(&raw).ok()?;
    let line = data["reply"].as_str()?.trim();
    let statement = line.trim_end_matches('.');
    let grounded = if what.is_some() {
        statement.eq_ignore_ascii_case(actor)
    } else {
        // Reuse the placement parser on the reply. Word overlap alone
        // cannot check reversed roles, a different relation or lost detail.
        placement_parts(statement, None, Some(place)).is_some_and(|(name, verb, item, location)| {
            name == actor
                && (verb == past || verb == "put")
                && without_determiner(item) == without_determiner(object)
                && fact.trim_end_matches('.').ends_with(location)
        })
    };
    let line = if grounded { line } else { fact };
    let wire = json!({"act":"respond","basis":fact,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Ask about the opening"))
}

fn placement_matches(known: &str, asked: &str) -> bool {
    let (Some((relation, known)), Some((asked_relation, asked))) =
        (known.split_once(' '), asked.split_once(' '))
    else {
        return false;
    };
    // Both relations describe adjacency. Keep containment, height and
    // direction distinct, and still require one unique matching source.
    (relation == asked_relation
        || matches!(
            (relation, asked_relation),
            ("by", "beside") | ("beside", "by")
        ))
        && placement_phrase_matches(known, asked)
}

fn placement_actor_matches(known: &str, asked: &str) -> bool {
    known.eq_ignore_ascii_case(asked)
        || known
            .split_whitespace()
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case(asked))
}

fn witness_placement_verb(verb: &str) -> bool {
    placement_infinitive(verb) || matches!(verb, "slide" | "slip" | "tuck")
}

fn witness_location_target(question: &str) -> Option<(&str, &str)> {
    let phrase = [
        "where did you see ",
        "where did you watch ",
        "where did you notice ",
    ]
    .iter()
    .find_map(|prefix| question.strip_prefix(prefix))?;
    let (actor, clause) = named_placement_clause(phrase, witness_placement_verb)?;
    let target = without_determiner(clause.split_once(' ')?.1);
    bounded_location_target(target).then_some((actor, target))
}

fn witnessed_place(placement: &str, pointed: Option<&str>) -> Option<String> {
    if let Some(known) = bounded_placement(placement) {
        return Some(known.to_owned());
    }
    let (relation, demonstrative) = placement.split_once(' ')?;
    let asked = demonstrative.strip_prefix("that ")?;
    let shown = without_determiner(pointed?);
    let shown = shown
        .match_indices(' ')
        .find_map(|(split, _)| {
            let tail = &shown[split + 1..];
            let next = tail.split_once(' ')?.0;
            PLACEMENT_RELATIONS
                .contains(&next)
                .then_some(&shown[..split])
        })
        .unwrap_or(shown);
    if !placement_phrase_matches(shown, asked) {
        return None;
    }
    let resolved = format!("{relation} the {shown}");
    bounded_placement(&resolved)?;
    Some(resolved)
}

// Read a personal account only from a single closing quotation attached to
// a named cue. The cue may resolve "that clip", but the account remains the
// witness's description of an earlier act.
fn opening_witness_location<'a>(
    opening: &'a str,
    speaker: &str,
    question: &str,
) -> Option<OpeningAnswer<'a>> {
    let (asked_actor, target, asked_place) = if let Some((actor, target)) =
        witness_location_target(question)
    {
        (Some(actor), target, None)
    } else {
        let (target, place, PlacementQuestionKind::Actor) = placement_question(question)? else {
            return None;
        };
        (None, target, place)
    };
    let opening = opening.trim_end();
    let close = opening.chars().next_back()?;
    let start = match close {
        '’' => '‘',
        '”' => '“',
        '"' => '"',
        _ => return None,
    };
    let (before, quote) = opening.strip_suffix(close)?.rsplit_once(start)?;
    if before.contains(['‘', '“', '"']) {
        return None;
    }
    let cue = before
        .trim_end()
        .strip_suffix(['.', ',', ':'])?
        .rsplit(['.', '!', '?'])
        .next()?
        .trim();
    let beat = cue
        .split_once(", ")
        .filter(|(place, _)| {
            ["At ", "In ", "On ", "By ", "Near "]
                .iter()
                .any(|prefix| place.starts_with(prefix))
        })
        .map_or(cue, |(_, beat)| beat);
    let (witness, pointed) = if let Some((name, noun)) = beat.split_once(" points to ") {
        (name, Some(noun))
    } else {
        (beat.strip_suffix(" says")?, None)
    };
    if !bounded_location_target(witness)
        || !witness
            .split_whitespace()
            .all(|word| word.starts_with(char::is_uppercase))
        || matches!(
            witness,
            "I" | "You"
                | "He"
                | "She"
                | "They"
                | "We"
                | "It"
                | "The"
                | "A"
                | "An"
                | "Someone"
                | "Nobody"
                | "Anyone"
                | "Everybody"
        )
    {
        return None;
    }
    let mut answers = quote.split_inclusive('.').filter_map(|sentence| {
        let fact = sentence.trim();
        let line = fact.strip_suffix('.')?;
        let account = ["I saw ", "I watched ", "I noticed "]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))?;
        let (actor, action) = named_placement_clause(account, witness_placement_verb)?;
        if asked_actor.is_some_and(|asked| !placement_actor_matches(actor, asked)) {
            return None;
        }
        let (verb, rest) = action.split_once(' ')?;
        // Do not silently change a specific manner of placement. Generic
        // "put" may refer to any witnessed placement.
        if asked_actor.is_none() {
            let past = question.strip_prefix("who ")?.split_once(' ')?.0;
            if !matches!(past, "put" | "left" | "placed" | "set")
                && !matches!(
                    (past, verb),
                    ("slid", "slide") | ("slipped", "slip") | ("laid", "lay") | ("tucked", "tuck")
                )
            {
                return None;
            }
        }
        let location = rest.match_indices(' ').find_map(|(split, _)| {
            placement_phrase_matches(&rest[..split], target)
                .then(|| witnessed_place(&rest[split + 1..], pointed))
                .flatten()
        })?;
        if asked_place.is_some_and(|asked| !placement_matches(&location, asked)) {
            return None;
        }
        Some((fact, actor, verb, location))
    });
    let (fact, actor, verb, location) = answers.next()?;
    if answers.next().is_some() {
        return None;
    }
    if !witness.eq_ignore_ascii_case(speaker) {
        if asked_actor.is_none() {
            return Some(OpeningAnswer {
                fact: beat,
                options: [
                    format!("{witness} described it. Ask them who they saw."),
                    format!("I can’t give you a firsthand account. I’d ask {witness}."),
                ],
            });
        }
        return Some(OpeningAnswer {
            fact: beat,
            options: [
                "I can't give you a firsthand account of where it was left.".to_owned(),
                "I can't tell you where it was placed from my own observation.".to_owned(),
            ],
        });
    }
    Some(OpeningAnswer {
        fact,
        options: [
            format!("I saw {actor} {verb} it {location} at the start."),
            format!("At the start, I watched {actor} {verb} it {location}."),
        ],
    })
}

fn named_placement_confirmation<'a>(
    opening: &'a str,
    speaker: &str,
    asked_actor: &str,
    target: &str,
    asked_place: &str,
) -> Option<OpeningAnswer<'a>> {
    let mut placements = opening_sentences(opening).filter_map(|fact| {
        let (actor, verb, location) =
            named_opening_placement(fact.strip_suffix('.')?, target, None)?;
        Some((fact, actor, verb, location))
    });
    let first = placements.next()?;
    let confirms = |(_, actor, _, location): &(&str, &str, &str, &str)| {
        placement_actor_matches(actor, asked_actor) && placement_matches(location, asked_place)
    };
    let confirmed = if confirms(&first) {
        Some(first)
    } else {
        placements.find(confirms)
    };
    let (fact, actor, verb, location) = confirmed.unwrap_or(first);
    let subject = if placement_actor_matches(speaker, actor) {
        "I"
    } else {
        actor
    };
    let account = format!("At the start, {subject} {verb} it {location}.");
    let options = if confirmed.is_some() {
        [
            format!("Yes. {account}"),
            format!("That's right. {account}"),
        ]
    } else {
        [
            format!("I can't confirm that. {account}"),
            format!("{account} That's the placement I can confirm."),
        ]
    };
    Some(OpeningAnswer { fact, options })
}

// The named actor and object must match one visible sentence. This is a
// report about the original placement, even if the object has since moved.
fn named_opening_location<'a>(
    opening: &'a str,
    question: &str,
    at_opening: bool,
) -> Option<OpeningAnswer<'a>> {
    let (asked, target) = named_location_target(question)?;
    let mut placements = opening_sentences(opening).filter_map(|fact| {
        let (actor, verb, location) =
            named_opening_placement(fact.strip_suffix('.')?, target, None)?;
        if !placement_actor_matches(actor, asked) {
            return None;
        }
        Some((fact, actor, verb, location))
    });
    let (fact, actor, verb, location) = placements.next()?;
    let other = placements.find(|(_, other_actor, _, other_location)| {
        !actor.eq_ignore_ascii_case(other_actor) || !location.eq_ignore_ascii_case(other_location)
    });
    let account = format!("{actor} {verb} it {location}");
    let options = if let Some((_, other_actor, other_verb, other_location)) = other {
        let other_account = format!("{other_actor} {other_verb} it {other_location}");
        [
            format!("At the start, {account}, and {other_account}. Which placement do you mean?"),
            format!("{account}. {other_account}. Which placement are you asking about?"),
        ]
    } else if at_opening {
        [format!("{account}."), format!("At the start, {account}.")]
    } else {
        [
            format!("At the start, {account}."),
            format!("{account} at the start."),
        ]
    };
    Some(OpeningAnswer { fact, options })
}

// A placement can establish who handled a prop without establishing
// that an experiment worked. Keep both halves of the question.
fn placement_and_evidence(question: &str) -> Option<&str> {
    let (first, second) = question.rsplit_once(" and ")?;
    let second = second.strip_prefix("what ")?;
    let mut words = second.split_whitespace();
    if !matches!(words.next()?, "can" | "does" | "could" | "would")
        || !matches!(words.next()?, "it" | "that" | "this")
        || !matches!(
            words.next()?,
            "prove" | "establish" | "show" | "demonstrate"
        )
        || words.next().is_some()
    {
        return None;
    }
    let first = first.trim_end_matches(',');
    let (_, _, kind) = placement_question(first)?;
    matches!(kind, PlacementQuestionKind::Actor).then_some(first)
}

fn opening_placement_account<'a>(
    opening: &'a str,
    speaker: &str,
    question: &str,
    at_opening: bool,
    belongs_to_speaker: bool,
) -> Option<OpeningAnswer<'a>> {
    let evidence = placement_and_evidence(question);
    let (target, asked_place, kind) = placement_question(evidence.unwrap_or(question))?;
    if let PlacementQuestionKind::NamedConfirmation(actor) = kind {
        return named_placement_confirmation(opening, speaker, actor, target, asked_place?);
    }
    let mut candidates = opening_sentences(opening).filter_map(|fact| {
        let sentence = fact.strip_suffix('.')?;
        if matches!(kind, PlacementQuestionKind::Actor) {
            if let Some((actor, verb, location)) =
                named_opening_placement(sentence, target, asked_place)
            {
                if evidence.is_some() {
                    let who = if placement_actor_matches(speaker, actor) { "I" } else { actor };
                    let action = format!("{who} {verb} the {target} {location}");
                    return Some(OpeningAnswer {
                        fact,
                        options: [
                            format!("{action}. That tells us where it was, nothing about a test result."),
                            format!("{action}. I can vouch for the placement. We'd have to try it to learn more."),
                        ],
                    });
                }
                let options = if placement_actor_matches(speaker, actor) {
                    let when = if at_opening { "" } else { " at the start" };
                    [format!("I {verb} it {location}{when}."), format!("That was me{when}.")]
                } else if at_opening {
                    [
                        format!("{actor} {verb} it {location}."),
                        format!("That was {actor}."),
                    ]
                } else {
                    [
                        format!("At the start, {actor} {verb} it {location}."),
                        format!("That was {actor} at the start."),
                    ]
                };
                return Some(OpeningAnswer { fact, options });
            }
        }
        let OpeningPlacement {
            verb,
            location,
            purpose,
        } = first_person_placement(sentence, target)?;
        let options = if !belongs_to_speaker {
            [
                "I can't say who put it there.".to_owned(),
                format!("I don't know who handled the {target}."),
            ]
        } else {
            let time = if at_opening { "" } else { "At the start, " };
            let account = format!("{time}I {verb} it {location}.");
            if asked_place.is_some_and(|place| !place.eq_ignore_ascii_case(location)) {
                [
                    format!("{account} I can't confirm the location you're asking about."),
                    account,
                ]
            } else {
                match kind {
                    PlacementQuestionKind::Actor => {
                        [account.clone(), format!("That was me. {account}")]
                    }
                    PlacementQuestionKind::Confirmation => {
                        // An omitted or deictic location cannot support an unqualified yes.
                        let confirm = if asked_place.is_some() {
                            "Yes."
                        } else {
                            "Here is what I did."
                        };
                        [account.clone(), format!("{confirm} {account}")]
                    }
                    PlacementQuestionKind::NamedConfirmation(_) => return None,
                    PlacementQuestionKind::Purpose => match purpose {
                        Some(purpose) => [
                            format!("{time}I {verb} it {location} {purpose}."),
                            format!("{time}I {verb} the {target} {location} {purpose}."),
                        ],
                        None => [
                            format!("{account} I haven't said why."),
                            format!("{account} I can't tell you more about why."),
                        ],
                    },
                }
            }
        };
        Some(OpeningAnswer { fact, options })
    });
    candidates.next().filter(|_| candidates.next().is_none())
}

/// Recover the location of a named subject from an explicit opening snapshot.
/// Later dialogue may have changed the location, so time-bound this answer.
fn opening_location<'a>(
    opening: &'a str,
    question: &str,
    at_opening: bool,
    belongs_to_speaker: bool,
) -> Option<OpeningAnswer<'a>> {
    let (target, asks_about_placement) = location_target(question)?;
    let mut candidates = opening_sentences(opening).filter_map(|fact| {
        let sentence = fact.strip_suffix('.')?;
        let named = (!asks_about_placement)
            .then(|| named_opening_placement(sentence, target, None))
            .flatten();
        if let Some((_, _, placement)) = named {
            // An observed placement establishes where the object was put,
            // without proving that it stayed there.
            let earlier = format!("At the start, it was {placement}.");
            return Some(OpeningAnswer {
                fact,
                options: [
                    format!("{earlier} I can't confirm it's still there."),
                    format!("I don't know where it is now. {earlier}"),
                ],
            });
        }
        let first_person = (belongs_to_speaker || asks_about_placement)
            .then(|| first_person_placement(sentence, target))
            .flatten();
        let (verb, placement) = match first_person {
            Some(placement) => (Some(placement.verb), placement.location),
            None if !asks_about_placement => {
                let (subject, placement) = sentence.split_once(" is ")?;
                if !tokens(without_determiner(&subject.to_lowercase())).eq(tokens(target)) {
                    return None;
                }
                (
                    None,
                    bounded_placement(placement.strip_prefix("still ").unwrap_or(placement))?,
                )
            }
            None => return None,
        };
        let options = match (verb, at_opening || asks_about_placement) {
            (Some(_), _) if !belongs_to_speaker => [
                format!("I can't confirm that I handled the {target}."),
                format!("I can't say who put the {target} there."),
            ],
            (Some(verb), true) => [
                format!("I {verb} the {target} {placement}."),
                format!("I {verb} it {placement}."),
            ],
            (None, true) => [fact.to_owned(), format!("It's {placement}.")],
            (verb, false) => {
                let earlier = match verb {
                    Some(verb) => format!("At the start, I {verb} the {target} {placement}."),
                    None => format!("At the start, the {target} was {placement}."),
                };
                [
                    format!("{earlier} I don't know if it's still there."),
                    format!("I can't confirm where it is now. {earlier}"),
                ]
            }
        };
        Some(OpeningAnswer { fact, options })
    });
    candidates.next().filter(|_| candidates.next().is_none())
}

/// Both interpretation and recovery use the same authored words. A late model
/// can select delivery, but cannot replace the visible opening fact.
// A request after a named action beat suggests a speaker, but the
// quotation does not establish that anyone agreed or carried it out.
pub(super) fn reported_request(scene: &WayfindingScene, draft: &str) -> bool {
    question_for_speaker(&scene.speaker, draft)
        .zip(scene.opening_evidence.as_deref())
        .is_some_and(|(q, opening)| {
            opening_request(opening, &q.to_lowercase(), &scene.speaker).is_some()
        })
}

// An adjacent named action suggests who spoke. It cannot certify
// the claim or identify an author from another listener's account.
fn preceding_actor<'a>(previous: &'a str, speaker: &str) -> Option<(&'a str, &'a str)> {
    let beat = previous
        .trim_end()
        .strip_suffix('.')?
        .rsplit(['.', '!', '?'])
        .next()?
        .trim();
    let mut action = tokens(beat);
    let actor = action.next()?;
    if !actor.chars().next()?.is_uppercase()
        || !actor.chars().all(char::is_alphabetic)
        || [
            "I", "He", "She", "They", "It", "You", "We", "The", "A", "An", "Someone", "Nobody",
            "Everyone",
        ]
        .contains(&actor)
        || speaker.split_whitespace().next() == Some(actor)
        || !matches!(
            action.next()?,
            "puts"
                | "sets"
                | "lifts"
                | "raises"
                | "leans"
                | "nods"
                | "turns"
                | "steps"
                | "looks"
                | "holds"
                | "points"
                | "taps"
                | "asks"
                | "says"
        )
        || action.any(|w| w == "and" || w.chars().next().is_some_and(char::is_uppercase))
    {
        return None;
    }
    Some((beat, actor))
}

pub(super) fn opening_claim(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    spoken_source(scene, draft, draft, &mut generate)
}

fn spoken_source(
    scene: &WayfindingScene,
    subject: &str,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = question_for_speaker(&scene.speaker, subject)?.to_lowercase();
    let who = question.strip_prefix("who ")?;
    let who = who.strip_prefix("said they ").unwrap_or(who);
    let terms = tokens(who).collect::<Vec<_>>();
    if terms.len() < 2
        || terms.len() > 10
        || terms.iter().any(|w| {
            matches!(
                *w,
                "not" | "never" | "if" | "would" | "you" | "my" | "your" | "could" | "should"
            )
        })
    {
        return None;
    }
    let opening = scene.opening_evidence.as_deref()?;
    let mut parts = opening.split(['"', '“', '”']);
    let mut previous = parts.next()?;
    let mut source = None;
    while let Some(quote) = parts.next() {
        let following = parts.next()?;
        let first = quote.split_once('.').map_or("", |(s, _)| s.trim());
        if first
            .strip_prefix("I ")
            .is_some_and(|said| tokens(&said.to_lowercase()).eq(terms.iter().copied()))
        {
            if source.is_some() || following.trim_start().starts_with(char::is_lowercase) {
                return None;
            }
            let (_, actor) = preceding_actor(previous, &scene.speaker)?;
            source = Some((actor, first));
        }
        previous = following;
    }
    // Follow a question about a request in the same quotation. Keep
    // requests as reported speech, never evidence of completed work.
    let (actor, claim) = match source {
        Some(found) => found,
        None => {
            let (_, actor, request) = request_source(opening, &question, &scene.speaker)?;
            let previous = scene.shared_previous_reply.as_deref()?;
            if !tokens(previous).any(|w| w == actor) {
                return None;
            }
            (actor, request)
        }
    };
    let lower_claim = claim.to_lowercase();
    let terms: Vec<_> = tokens(&lower_claim).filter(|w| *w != "i").collect();
    let name = actor.to_lowercase();
    if lower_claim.starts_with("let me ") {
        // Short attribution avoids assigning the request to its listener.
        let prompt = format!(
            "You heard {} ask for permission. Someone wants to know who asked. \
             Reply with just the person's name, no explanation.",
            actor
        );
        let line = super::division::utter_with_minimum(prompt, 1, &mut generate)?;
        if !tokens(&line.to_lowercase()).eq([name.as_str()]) || line.contains('?') {
            return None;
        }
        let wire = json!({"act":"respond","original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), "Recall a request"));
    }
    let prompt = if subject != draft {
        format!("You heard {} say {}. Answer {} in the first person. Start with I heard {} say and quote the exact words. Do not suggest you saw it.", actor,json!(claim),json!(draft),actor)
    } else {
        format!(
            "You are {}. A visitor asks {}. You heard {} say {}. You did not see the act. \
         Report what {} said in one short sentence. Use their name. No other facts.",
            scene.speaker,
            json!(draft),
            actor,
            json!(claim),
            actor
        )
    };
    let line = super::division::utter_with_minimum(prompt, 4, &mut generate)?;
    // A model may append the visitor's question after quoting a witness.
    // Drop only a verbatim trailing echo separated from a complete answer.
    // Keep the entire attribution subject to the checks below.
    let line = line
        .strip_suffix(draft.trim())
        .and_then(|prefix| {
            let body = prefix.trim_end();
            (prefix.len() > body.len()
                && draft.trim_end().ends_with('?')
                && body
                    .trim_end_matches(['\x27', '"', '”', '’'])
                    .ends_with(['.', '!']))
            .then_some(body)
        })
        .unwrap_or(&line);
    let lower = line.to_lowercase();
    let mut words = tokens(&lower);
    let speech = lower.split_once(&name)?.1;
    if tokens(speech).any(|w| w == "i" || w == "me")
        && !speech.contains(&format!("'{lower_claim}"))
        && !speech.contains(&format!("“{lower_claim}"))
        && !speech.contains(&format!("\"{lower_claim}"))
    {
        return None;
    }
    if line.contains('?')
        || !words.any(|w| w == name)
        || !match words.next()? {
            "say" | "saying" => lower.starts_with("i heard "),
            "said" | "says" | "claimed" | "told" => true,
            _ => false,
        }
        || !terms.iter().all(|term| words.any(|w| w == *term))
        || tokens(&lower).any(|w| {
            w != name
                && !terms.contains(&w)
                && !matches!(
                    w,
                    "i" | "heard"
                        | "say"
                        | "saying"
                        | "that"
                        | "he"
                        | "she"
                        | "they"
                        | "me"
                        | "said"
                        | "says"
                        | "claimed"
                        | "told"
                )
        })
    {
        return None;
    }
    let wire = json!({"act":"respond","original":draft,"line":line});
    Some((format!("Open scene: {wire}"), "Recall a spoken claim"))
}

fn opening_request<'a>(
    opening: &'a str,
    question: &str,
    speaker: &str,
) -> Option<OpeningAnswer<'a>> {
    let (beat, actor, request) = request_source(opening, question, speaker)?;
    let reminder = if request.len() <= 110 && !request.chars().any(char::is_control) {
        format!("I think that was {actor}. I remember “{request}.”")
    } else {
        format!("I think that was {actor}.")
    };
    Some(OpeningAnswer {
        fact: beat,
        options: [
            reminder,
            format!("It sounded like {actor} to me. That's what they asked for."),
        ],
    })
}

fn request_source<'a>(
    opening: &'a str,
    question: &str,
    speaker: &str,
) -> Option<(&'a str, &'a str, &'a str)> {
    // Match the request, not the exact retelling. A reporter can say
    // "we" for the original "you" and describe a second try as "again".
    // Keep the action, objects and timing constraints as evidence. Never
    // turn the retelling into an assertion that the action took place.
    let who = question.strip_prefix("who ")?;
    let who = who.strip_prefix("was it that ").unwrap_or(who);
    // "Another look before closing" and "to look again before
    // closing" can report the same request. In the noun form require
    // support for the action and its anchors in the request itself.
    let repeated = ["wanted ", "asked for ", "requested "]
        .into_iter()
        .find_map(|prefix| who.strip_prefix(prefix))
        .and_then(|rest| {
            ["another ", "one more ", "a second ", "one last "]
                .into_iter()
                .find_map(|prefix| rest.strip_prefix(prefix))
        });
    let task = repeated.or_else(|| {
        [
            "asked to ",
            "wanted to ",
            "asked if they could ",
            "asked for permission to ",
        ]
        .into_iter()
        .find_map(|p| who.strip_prefix(p))
    })?;
    let task = task.replace("once more", "again");
    let mut words = tokens(&task).filter(|w| !connective(w));
    let verb = words.next()?;
    let anchors = words
        .filter(|w| !matches!(*w, "we" | "you" | "they" | "again" | "please"))
        .collect::<Vec<_>>();
    if (anchors.is_empty() && repeated.is_none())
        || anchors.len() > 10
        || matches!(verb, "not" | "never")
        || anchors
            .iter()
            .any(|w| matches!(*w, "not" | "never" | "without"))
    {
        return None;
    }
    let mut parts = opening.split(['"', '“', '”']);
    let mut previous = parts.next()?;
    let mut answer = None;
    while let Some(quote) = parts.next() {
        let following = parts.next()?;
        let lower = quote.to_lowercase();
        let request = quote.split(['.', '?', '!']).map(str::trim).find(|line| {
            let line = line.to_lowercase();
            let Some(action) = line.strip_prefix("let me ") else {
                return false;
            };
            let same_action = tokens(action).next() == Some(verb);
            if repeated.is_none() {
                return same_action;
            }
            // A short "one more go" can omit the action. Only a single
            // unambiguous request for a repeat may answer that question.
            if (!same_action && !matches!(verb, "go" | "try" | "attempt" | "chance"))
                || !tokens(action).any(|w| matches!(w, "once" | "again" | "another" | "more"))
                || tokens(action).any(|w| matches!(w, "not" | "never" | "without"))
            {
                return false;
            }
            let mut words = tokens(action);
            // Keep the order of timing and object qualifiers. Words in
            // another sentence cannot supply missing evidence.
            anchors
                .iter()
                .all(|anchor| words.any(|word| word == *anchor))
        });
        let Some(request) = request else {
            previous = following;
            continue;
        };
        if anchors
            .iter()
            .all(|word| tokens(&lower).any(|w| w == *word))
        {
            if answer.is_some()
                || quote.len() > 220
                || following
                    .trim_start()
                    .starts_with(|c: char| c.is_lowercase())
            {
                return None;
            }
            let (beat, actor) = preceding_actor(previous, speaker)?;
            answer = Some((beat, actor, request));
        }
        previous = following;
    }
    answer
}

fn asks_for_view(view: &str) -> Option<bool> {
    let view = [
        "what do you see",
        "what can you see",
        "what can you make out",
        "what can you spot",
        "what is visible",
        "what's visible",
    ]
    .iter()
    .find_map(|prefix| view.strip_prefix(prefix))?;
    Some(
        view.is_empty()
            || [
                " from here",
                " from there",
                " from your end",
                " from where you are",
                " on your side",
                " from your side",
                " at your end",
                " to you",
                " from your spot",
                " right now",
            ]
            .contains(&view),
    )
}

fn public_detail(opening: &str) -> Option<&str> {
    // Use only complete, impersonal scene prose. The location label and
    // quoted speech are not observations.
    opening_sentences(opening).find(|s| {
        let l = s.to_lowercase();
        ["a ", "an ", "the "].iter().any(|a| l.starts_with(a))
            && s.len() <= 92
            && tokens(&l).count() >= 4
            && !tokens(&l).any(|w| {
                matches!(
                    w,
                    "i" | "my"
                        | "you"
                        | "your"
                        | "unseen"
                        | "secret"
                        | "hidden"
                        | "thinks"
                        | "knows"
                        | "wants"
                        | "heard"
                        | "says"
                        | "behind"
                )
            })
    })
}

/// First reply and retry use the same bounded public opening. Do not
/// manufacture a witness to a proposal or copy another speaker's words.
pub(super) fn immediate_view(
    opening: &str,
    speaker: &str,
    draft: &str,
    style: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = question_for_speaker(speaker, draft)?.to_lowercase();
    if !asks_for_view(&question)? {
        return None;
    }
    let detail = public_detail(opening)?;
    let lower = detail.to_lowercase();
    let source = tokens(&lower).collect::<Vec<_>>();
    for prompt in [
        format!("You are {speaker}. {style} Asked {}. The visible scene: {}. Describe that sight in first person, one short sentence. No other details.",json!(draft),json!(detail)),
        format!("In one short spoken sentence tell someone what you see: {}. Use the exact description with a first-person introduction.", json!(detail)),
    ] {
        let Some(line) = super::division::utter_with_minimum(prompt, 4, &mut generate) else { continue };
        if line.contains(['?', ';']) || line.matches('.').count() > 1 { continue; }
        let low = line.to_lowercase();
        let parts = tokens(&low).collect::<Vec<_>>();
        let rest = match parts.as_slice() {
            ["i", "can", "see", tail @ ..] | ["i", "see" | "notice", tail @ ..] => tail,
            _ => &parts[..],
        };
        let rest = rest.strip_prefix(&["that"]).unwrap_or(rest);
        // Keep the subject, direction, modifiers and order, allowing
        // an inflection change after the perception verb.
        if source.len() == rest.len() && source.iter().zip(rest).all(|(a,b)| {
            a == b || a.strip_suffix('s').is_some_and(|stem| {
                !stem.is_empty() && b.strip_suffix("ing") == Some(stem.trim_end_matches('e'))
            })
        }) {
            return Some(line);
        }
    }
    None
}

// A question about the shared view can be followed by a proposal.
// A cue is still undecided. Neither answer claims the other party saw it.
fn visible_cue<'a>(opening: &'a str, speaker: &str, draft: &str) -> Option<OpeningAnswer<'a>> {
    let (view, proposal) = draft.trim().split_once('?')?;
    let view = question_for_speaker(speaker, &draft.trim()[..=view.len()])?.to_lowercase();
    let proposal = question_for_speaker(speaker, proposal.trim())?.to_lowercase();
    if !asks_for_view(&view)?
        || !["can we ", "could we ", "should we ", "shall we "]
            .iter()
            .any(|p| proposal.starts_with(p))
        || !tokens(&proposal).any(|w| matches!(w, "signal" | "cue" | "wave" | "gesture"))
        || tokens(&proposal).any(|w| {
            matches!(
                w,
                "not" | "never" | "without" | "instead" | "stop" | "cancel" | "avoid"
            )
        })
    {
        return None;
    }
    let fact = public_detail(opening)?;
    Some(OpeningAnswer { fact, options: [
        format!("{fact} I'd try a signal. Show me what to watch for first?"),
        format!("{fact} I'd start with a test. Could you give the cue and let me tell you when I notice it?")
    ]})
}

pub(super) fn choices<'a>(
    opening: &'a str,
    speaker: &str,
    draft: &str,
    at_opening: bool,
    belongs_to_speaker: bool,
) -> Option<OpeningAnswer<'a>> {
    if at_opening && draft.matches('?').count() == 2 {
        return visible_cue(opening, speaker, draft);
    }
    let question = question_for_speaker(speaker, draft)?;
    let name = speaker.split_whitespace().next().unwrap_or(speaker);
    let normalized = question
        .to_lowercase()
        .replace("who’s", "who is")
        .replace("who's", "who is");
    // A conversational setup can precede the actual question. Keep actions,
    // conditions and attributed quotations outside this narrow opening lookup.
    let asks_at_start = OPENING_LOOKBACK.iter().any(|cue| normalized.contains(cue));
    let framed = normalized
        .rsplit_once([',', ':'])
        .and_then(|(frame, next)| {
            let next = next.trim_start();
            let preface = [
                "before ",
                "while ",
                "since ",
                "speaking of ",
                "as for ",
                "i'm curious",
                "i’m curious",
            ]
            .iter()
            .any(|prefix| frame.starts_with(prefix))
                || OPENING_LOOKBACK.contains(&frame.trim())
                || matches!(
                    frame.trim(),
                    "from here"
                        | "from this spot"
                        | "from where we are"
                        | "from where we're sitting"
                        | "from where we’re sitting"
                        | "from where you're standing"
                        | "from where you’re standing"
                );
            let question = [
                "what ", "who ", "how ", "did ", "was ", "were ", "could ", "can ", "do ",
            ]
            .iter()
            .any(|prefix| next.starts_with(prefix));
            (preface && question && !frame.contains(['"', '“', '”', ';'])).then_some(next)
        });
    let normalized = framed.unwrap_or(&normalized);
    if at_opening {
        if let Some(answer) = opening_request(opening, normalized, speaker)
            .or_else(|| own_opening_object(opening, speaker, normalized))
        {
            return Some(answer);
        }
    }
    if let Some(answer) = opening_witness_location(opening, speaker, normalized)
        .or_else(|| {
            opening_placement_account(opening, speaker, normalized, at_opening, belongs_to_speaker)
        })
        .or_else(|| opening_location(opening, normalized, at_opening, belongs_to_speaker))
        .or_else(|| named_opening_location(opening, normalized, at_opening))
    {
        return Some(answer);
    }
    if let Some(answer) = (at_opening || asks_at_start)
        .then(|| opening_sound_source(opening, normalized))
        .flatten()
    {
        return Some(answer);
    }
    if let Some((fact, asks_beyond)) = (at_opening || asks_at_start)
        .then(|| opening_sound(opening, normalized))
        .flatten()
    {
        let sound = if !at_opening {
            format!("At the start: {fact}")
        } else {
            fact.to_owned()
        };
        let options = if asks_beyond {
            [
                format!("{sound} I can't say what else was audible."),
                format!("I can't tell you about any other sounds. {sound}"),
            ]
        } else {
            [
                sound.clone(),
                format!("{sound} That's the sound I can identify."),
            ]
        };
        return Some(OpeningAnswer { fact, options });
    }
    if let Some((fact, object)) = at_opening
        .then(|| opening_object(opening, normalized))
        .flatten()
    {
        return Some(OpeningAnswer {
            fact,
            options: [format!("{object}."), format!("It shows {object}.")],
        });
    }
    if let Some(answer) = at_opening
        .then(|| opening_placement(opening, normalized))
        .flatten()
    {
        return Some(answer);
    }
    if let Some(answer) = at_opening
        .then(|| {
            opening_arrival(opening, normalized).or_else(|| attributed_arrival(opening, normalized))
        })
        .flatten()
    {
        return Some(answer);
    }
    if let Some(answer) = at_opening
        .then(|| opening_comparison(opening, normalized))
        .flatten()
    {
        return Some(answer);
    }
    let mut words = tokens(normalized);
    if !matches!(words.next()?, "who" | "what") {
        return None;
    }
    let anchors: Vec<_> = words.filter(|word| !connective(word)).collect();
    if anchors.len() < 2 {
        return None;
    }
    let mut possible =
        opening_sentences(opening).filter_map(|fact| Some((fact, subject_in(fact, &anchors)?)));
    let (fact, subject) = possible.next()?;
    if possible.next().is_some() {
        return None;
    }
    // Old dialogue might express uncertainty, or the situation may since
    // have changed. Either way the visible opening remains an attributed,
    // time-bounded observation, not a new check of the present situation.
    let is_speaker = subject.eq_ignore_ascii_case(speaker) || subject.eq_ignore_ascii_case(name);
    let spoken = ["The ", "An ", "A "]
        .iter()
        .find(|prefix| subject.starts_with(**prefix))
        .map(|prefix| format!("{}{}", prefix.to_lowercase(), &subject[prefix.len()..]))
        .unwrap_or_else(|| subject.to_string());
    let options = match (is_speaker, at_opening) {
        (true, true) => ["That was me.".to_owned(), "I did.".to_owned()],
        (true, false) => [
            "That was me at the start.".to_owned(),
            "At the start, I did.".to_owned(),
        ],
        (false, true) => [format!("{subject}."), format!("That was {spoken}.")],
        (false, false) => [
            format!("{subject}, when we got here."),
            format!("At the start, it was {spoken}."),
        ],
    };
    Some(OpeningAnswer { fact, options })
}

#[cfg(test)]
mod tests {
    use super::{choices, opening_object};

    #[test]
    fn visible_presence_uses_the_room_never_a_suggestion_or_an_earlier_report() {
        let present = ["Bo Wren".to_owned()];
        let exits = [("Booth".to_owned(), vec!["Pip Arden".to_owned()])];
        let answer = |question| super::visible_presence(question, "Fern Vale", &present, &exits);
        assert!(answer("is pip here with us")
            .unwrap()
            .iter()
            .all(|s| s.contains("Pip Arden") && !s.contains("Booth")));
        assert_eq!(
            answer("is bo wren still here").unwrap()[0],
            "Yes, Bo Wren is here."
        );
        for q in [
            "is pip listening",
            "is pip or bo here",
            "is fern here",
            "is ari here",
            "could pip be here",
            "is pip here if we ask",
        ] {
            assert!(answer(q).is_none(), "{q}");
        }
        let moved = ["Pip Arden".to_owned()];
        assert_eq!(
            super::visible_presence("is pip here", "Fern", &moved, &[]).unwrap()[0],
            "Yes, Pip Arden is here."
        );
        assert!(
            super::visible_presence("is pip here", "Fern", &["Pip Kerr".into()], &exits).is_none()
        );
    }

    #[test]
    fn offer_rehearsal_suggests_a_question_without_answering_for_the_recipient() {
        let advice =
            super::before_offering("what should i ask them before i offer them the spare key")
                .unwrap();
        assert!(advice
            .iter()
            .all(|line| line.contains("the spare key") && line.contains('?')));
        for other in [
            "i offer them the spare key",
            "what should i ask them before i offer them the key or the map",
            "what should i ask them before i offer them the key if i get it",
            "what should i ask them before i offer them the key. give it to jo",
        ] {
            assert!(super::before_offering(other).is_none());
        }
    }

    #[test]
    fn offer_question_after_a_preface_keeps_actions_and_other_speakers_separate() {
        let q = "What should I ask the family before I offer them the back row?";
        let request = |s: &str| {
            super::offer_question("Cleo Moss", s)
                .and_then(|line| super::before_offering(&line.to_lowercase()))
        };
        assert!(request(&format!("Cleo, I can leave the ticket here.\n{q}")).is_some());
        for lead in [
            "I leave the ticket here.",
            "Bo, I can leave it here.",
            "I can help and I take it.",
            "Cleo said.",
        ] {
            assert!(request(&format!("{lead} {q}")).is_none());
        }
    }

    const FERRY_OPENING: &str = concat!(
        "At the water gate landing, Inez points to a brass clip beside the ferry ledger. ",
        "‘I watched Orrin slide the ninth tag under that clip. Departure is close. ",
        "What do you want to check first?’"
    );

    #[test]
    fn witness_location_uses_the_attributed_placement_with_the_visible_referent() {
        for question in [
            "Inez, where did you see Orrin leave the ninth tag?",
            "Where did you watch Orrin put the tag, Inez?",
        ] {
            // Neither speaker owns this shared opening. Attribution comes
            // from the named cue and the speaker's exact name.
            let answer = choices(FERRY_OPENING, "Inez", question, false, false).unwrap();
            assert_eq!(
                answer.fact,
                "I watched Orrin slide the ninth tag under that clip."
            );
            assert_eq!(
                answer.grounded_line(),
                "I saw Orrin slide it under the brass clip at the start."
            );
        }
    }

    #[test]
    fn witness_location_keeps_the_quoted_account_out_of_a_non_witness_reply() {
        let answer = choices(
            FERRY_OPENING,
            "Nell",
            "Nell, where did you see Orrin leave the ninth tag?",
            true,
            false,
        )
        .unwrap();
        assert!(!answer.fact.contains("Orrin"));
        assert!(answer.options.iter().all(|option| !option.contains("clip")));
        assert_eq!(
            answer.grounded_line(),
            "I can't give you a firsthand account of where it was left."
        );
    }

    #[test]
    fn witness_location_requires_the_named_cue_a_single_placement_and_the_asked_actor() {
        let question = "Inez, where did you see Orrin leave the ninth tag?";
        for opening in [
            "A brass clip lies by the ledger. ‘I saw Orrin leave the ninth tag under the clip.’",
            "Inez says, “I saw Orrin leave the ninth tag under the clip.” Nell replies.",
            "Inez says, “I saw Orrin leave the ninth tag under the clip. I saw Orrin put the ninth tag in the tray.”",
            "Inez says, “I saw Bram leave the ninth tag under the clip.”",
            "Inez points to a brass latch. “I saw Orrin leave the ninth tag under that clip.”",
        ] {
            assert!(choices(opening, "Inez", question, true, false).is_none(), "{opening}");
        }
    }

    #[test]
    fn knowledge_question_uses_visible_depiction_instead_of_its_timing_clause() {
        let opening = "A postcard lies face down. On the back someone has drawn a blue heron.";
        let question = "Tess, what do you know about the drawing before you leave the room?";
        let answer = choices(opening, "Tess Lorne", question, true, false).unwrap();
        assert_eq!(answer.grounded_line(), "a blue heron.");
    }

    #[test]
    fn knowledge_question_uses_the_requested_visible_medium() {
        let opening = concat!(
            "A brass plate hangs above the latch. On the front someone inscribed KEEP CLEAR. ",
            "On a wooden sign another person inscribed EXIT.",
        );
        let question =
            "what can you tell me about the inscription on the brass plate before we leave";
        assert_eq!(
            opening_object(opening, question),
            Some(("On the front someone inscribed KEEP CLEAR.", "KEEP CLEAR")),
        );
    }

    #[test]
    fn knowledge_question_ignores_quoted_or_ambiguous_depictions() {
        let question = "what do you know about the drawing before you leave";
        let quoted = "Tess says, “Someone has drawn a blue heron.”";
        let ambiguous = "Someone has drawn a blue heron. Next to it someone has drawn a red wren.";
        assert!(opening_object(quoted, question).is_none());
        assert!(opening_object(ambiguous, question).is_none());
    }

    #[test]
    fn described_material_binds_the_requested_object_in_both_story_openings() {
        let saturn: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../content/stories/the-last-seat-under-saturn.locallore-title"
        ))
        .unwrap();
        let river: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../content/stories/when-the-river-runs-backwards.locallore-title"
        ))
        .unwrap();
        let dome = saturn["definition"]["opening"].as_str().unwrap();
        let theatre = river["definition"]["opening"].as_str().unwrap();
        for (opening, question, fact, reply) in [
            (
                dome,
                "what is the rail made of",
                "Bo sets his white rehearsal card on the curved brass rail.",
                "It looks like a curved brass rail.",
            ),
            (
                theatre,
                "what material is the otter",
                "A paper otter skids backwards into its burrow.",
                "It looks like a paper otter.",
            ),
        ] {
            let answer = super::described_material(opening, question).unwrap();
            assert_eq!(answer.fact, fact);
            assert_eq!(answer.grounded_line(), reply);
        }
        assert!(super::described_material(dome, "what is the rehearsal card made of").is_none());
        assert!(super::described_material(theatre, "what is the rail made of").is_none());
    }

    #[test]
    fn described_material_requires_one_unquoted_observation_of_the_named_object() {
        let question = "what is the rail made of";
        for opening in [
            "The rail follows the stairs.",
            "A brass latch hangs by the rail.",
            "A brass railing runs along the stairs.",
            "A brass rail runs along the stairs. A steel rail borders the ramp.",
            "A brass rail runs along the stairs. Watch the steel rail!",
            "A brass rail cover lies on the desk.",
            "The brass rail is actually painted wood.",
            "Cleo says, 'Look up. A brass rail runs along the stairs. Mind your head.'",
            "The guide says, “A brass rail runs along the stairs.”",
            "There is no brass rail.",
        ] {
            assert!(
                super::described_material(opening, question).is_none(),
                "{opening}"
            );
        }
    }

    #[test]
    fn described_material_preserves_the_noun_and_checks_supplied_modifiers() {
        let clip =
            super::described_material("A paper clip lies on the desk.", "what is the clip made of")
                .unwrap();
        assert!(clip
            .options
            .iter()
            .all(|line| line.contains("a paper clip")));
        let rail = "An old wooden rail runs along the stairs.";
        let answer = super::described_material(rail, "what's the old rail made from").unwrap();
        assert_eq!(answer.grounded_line(), "It looks like an old wooden rail.");
        assert!(super::described_material(rail, "what is the new rail made of").is_none());
    }

    #[test]
    fn described_material_leaves_other_questions_and_actions_to_the_reader() {
        let opening = "A curved brass rail runs along the stairs.";
        for question in [
            "what is the rail made of and who built it",
            "what color is the rail",
            "what is the ticket made of",
            "what is the rail made of if we replace it",
            "i scrape the rail to see what it is made of",
        ] {
            assert!(
                super::described_material(opening, question).is_none(),
                "{question}"
            );
        }
    }
}
