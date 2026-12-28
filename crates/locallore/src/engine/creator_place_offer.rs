//! A keeper can offer one returning place after an inconclusive finding.
//! The offer, its public delivery and a later responsibility have distinct sources.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlaceOfferView {
    pub group: String,
    pub capacity: u8,
    pub holder: String,
    pub agreed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub individual: bool,
    pub condition: Option<String>,
    pub volunteer: Option<String>,
    pub public_source: Option<u64>,
    pub member_reply: Option<String>,
    pub assigned_to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_signal: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub awaiting_signal: bool,
    pub returned: bool,
}

const GROUP: &[&str] = &[
    "queue",
    "line",
    "crowd",
    "family",
    "families",
    "people waiting",
    "people at the back",
    "people in the lane",
    "people in line",
    "visitors",
    "customers",
    "guests",
    "audience",
    "passengers",
    "waiting people",
    "workers",
    "neighbors",
    "neighbours",
];
const PLACE: &[&str] = &[
    "place",
    "places",
    "spot",
    "spots",
    "position",
    "turn",
    "priority",
    "return",
    "come back",
    "comes back",
    "go home",
    "step away",
    "leave",
    "rejoin",
];
const RECOGNIZE: &[&str] = &[
    "recognize",
    "recognise",
    "recognizing",
    "recognising",
    "recognition",
    "identify",
    "identifying",
    "vouch",
    "remember",
    "know who",
    "look out",
    "watch for",
    "welcome back",
    "greet",
    "check them in",
    "check the person",
    "recognizes",
    "recognises",
];
const MEMBER_PREFIX: &str = "Someone in the line: ";

fn group_in_scene(e: &Engine, speaker: &str) -> Option<String> {
    let origin = e.seed.initial_world.as_ref()?;
    let who: usize = speaker.rsplit('-').next()?.parse().ok()?;
    let room: usize = e
        .state
        .actors
        .get(speaker)?
        .location
        .rsplit('-')
        .next()?
        .parse()
        .ok()?;
    let description = &origin.accepted.locations.get(room)?.description;
    let agenda = origin
        .creator_rules
        .as_ref()
        .and_then(|r| r.speaker_agendas.as_ref())
        .and_then(|a| a.get(who.checked_sub(1)?));
    let evidence = format!(
        "{} {} {}",
        description,
        agenda.and_then(|a| a.want.as_deref()).unwrap_or(""),
        agenda.and_then(|a| a.stakes.as_deref()).unwrap_or("")
    );
    // "line" alone also denotes a mark, a rope or a line of dialogue.
    GROUP
        .iter()
        .filter(|word| **word != "line")
        .find(|word| has_name(&evidence, word))
        .map(|word| (*word).into())
}

fn asks_keeper(text: &str) -> bool {
    says(
        text,
        &[
            "would you",
            "could you",
            "can you",
            "will you",
            "would that",
            "how about",
            "what if",
            "what about",
            "would it work",
            "are you willing",
            "would it help",
            "could we",
            "can we",
        ],
    ) || has(text, &["hold", "reserve", "save", "keep"]) && has(text, &["please", "let's", "shall"])
}

fn public_speech(text: &str, group: &str) -> bool {
    let reporting = says(
        text,
        &[
            "i tell ",
            "i say ",
            "i call ",
            "i ask ",
            "i announce ",
            "i explain ",
            "i address ",
            "i turn to ",
            "i face ",
            "i let ",
            "i offer ",
            "i repeat ",
            "i share ",
        ],
    );
    let explicitly_addressed = has(text, GROUP)
        || has_name(text, group)
        || says(
            text,
            &[
                "another person",
                "the next person",
                "anyone else",
                "anyone waiting",
                "anyone here",
            ],
        );
    if !reporting
        || !explicitly_addressed
        || says(
            text,
            &[
                "if i ",
                "should i ",
                "shall i ",
                "before i ",
                "what if",
                "can i ",
                "could i ",
                "would it help if",
                "later i'll",
                "i might ",
                "i won't ",
                "i will not",
                "i don't ",
                "i do not ",
                "hypothetically",
                "i tell you",
                "i ask you",
            ],
        )
    {
        return false;
    }
    // Addressing the keeper ABOUT the queue is not addressing the queue.
    let first = text
        .find("i ")
        .and_then(|at| text.get(at..))
        .unwrap_or(text);
    let end = [" about ", " whether ", " if ", " that ", " why "]
        .iter()
        .filter_map(|term| first.find(term))
        .min()
        .unwrap_or(first.len());
    let before_topic = &first[..end];
    has(before_topic, GROUP)
        || has_name(before_topic, group)
        || says(
            before_topic,
            &[
                "another person",
                "the next person",
                "anyone else",
                "anyone waiting",
                "anyone here",
            ],
        )
}

/// Resolve the addressee of a performed utterance before interpreting its subject.
fn offer_addressee(text: &str, group: &str, indirect: bool) -> Option<bool> {
    let verbs = [
        "i speak to ",
        "i talk to ",
        "i say to ",
        "i call out to ",
        "i announce to ",
        "i explain to ",
        "i tell ",
        "i ask ",
        "i address ",
        "i let ",
        "i offer it to ",
        "i offer that to ",
        "i repeat the offer to ",
        "i explain the offer to ",
        "i offer one place to ",
        "i offer a place to ",
        "i offer ",
        "i turn to ",
        "i face ",
    ];
    let (at, verb) = verbs
        .iter()
        .filter(|verb| {
            indirect
                || ![
                    "i offer it to ",
                    "i offer that to ",
                    "i repeat the offer to ",
                    "i explain the offer to ",
                    "i offer one place to ",
                    "i offer a place to ",
                ]
                .contains(verb)
        })
        .filter_map(|verb| text.find(verb).map(|at| (at, *verb)))
        .min_by_key(|(at, verb)| (*at, std::cmp::Reverse(verb.len())))?;
    let prefix = text[..at]
        .rsplit(['.', '?', '!', ';'])
        .next()
        .unwrap_or("")
        .trim();
    if has(
        prefix,
        &[
            "if", "before", "should", "can", "could", "shall", "when", "might", "unless",
        ],
    ) {
        return None;
    }
    let rest = &text[at + verb.len()..];
    if matches!(verb, "i turn to " | "i face ")
        && !says(
            rest,
            &[
                " and say",
                " and offer",
                " and tell",
                " and ask",
                " and explain",
                " calling",
                " and call",
                " and announce",
                ":",
                "“",
                "\"",
            ],
        )
    {
        return None;
    }
    let stop = [
        " about ",
        " whether ",
        " if ",
        " that ",
        " why ",
        " to tell ",
        " and ",
        " what ",
        " the offer",
        " my offer",
        " your offer",
        ",",
        ":",
        ".",
        "?",
        "“",
        "\"",
    ]
    .iter()
    .filter_map(|term| rest.find(term))
    .min()
    .unwrap_or(rest.len());
    let target = rest[..stop].trim().trim_start_matches("the ");
    let individual = [
        "one person",
        "another person",
        "a different person",
        "the person behind",
        "a person",
        "the next person",
        "next person",
        "one of",
        "a customer",
        "a visitor",
        "a guest",
        "one visitor",
        "one customer",
        "one guest",
        "the person",
        "person at",
        "someone",
    ];
    if individual.iter().any(|name| {
        target == *name
            || target
                .strip_prefix(name)
                .is_some_and(|rest| rest.starts_with(' '))
    }) {
        return Some(true);
    }
    GROUP
        .iter()
        .copied()
        .chain([
            group,
            "people at the back",
            "people waiting",
            "people in line",
            "people at the end",
            "people at the rear",
            "anyone waiting",
            "anyone else",
            "anyone here",
        ])
        .find(|name| {
            target == *name
                || target
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with(' '))
        })
        .map(|_| false)
}

fn holding_a_place(text: &str) -> bool {
    has(
        text,
        &[
            "place", "places", "spot", "spots", "position", "turn", "priority", "slot",
        ],
    ) && has(
        text,
        &[
            "hold",
            "keep",
            "save",
            "reserve",
            "guarantee",
            "promise",
            "reclaim",
            "honor",
            "honour",
        ],
    ) || has(
        text,
        &["someone", "one person", "they", "the person", "a person"],
    ) && has(
        text,
        &[
            "rejoin",
            "come back",
            "comes back",
            "return later",
            "have their turn",
        ],
    )
}
fn capacity_exceeded(text: &str) -> bool {
    says(
        text,
        &[
            "two place",
            "two spot",
            "two people",
            "two return",
            "three place",
            "three people",
            "two of you",
            "three of you",
            "both of you",
            "any number",
            "all of you",
            "everyone can leave",
            "every place",
            "all their places",
            "as many as",
            "everyone's place",
            "everybody's place",
        ],
    ) || text
        .split_whitespace()
        .filter_map(|w| {
            w.trim_matches(|c: char| !c.is_ascii_digit())
                .parse::<u32>()
                .ok()
        })
        .any(|n| n > 1)
}
fn actual_return(text: &str) -> bool {
    !query(text)
        && !says(
            text,
            &[
                "if ",
                "when ",
                "until ",
                "might ",
                "will return",
                "i'll",
                "i will",
                "hasn't",
                "has not",
                "didn't",
                "did not",
                "pretend",
                "imagine",
            ],
        )
        && has(
            text,
            &[
                "is back",
                "has returned",
                "comes back",
                "just came back",
                "back again",
                "is here again",
                "returns",
                "back now",
                "came back",
            ],
        )
        && has(
            text,
            &[
                "person",
                "one who",
                "visitor",
                "volunteer",
                "customer",
                "guest",
                "them",
                "who left",
                "recognize",
                "recognise",
            ],
        )
}

/// The person who left never agreed to memorize a passphrase. The player
/// proposes to give a particular cue to the keeper after recognizing them.
fn proposed_signal(text: &str) -> Option<&str> {
    let spoken_by_player = has(
        text,
        &[
            "my signal",
            "our signal",
            "my cue",
            "our cue",
            "our word",
            "our codeword",
            "our passphrase",
            "from me",
        ],
    ) || has(text, &["i", "i'll", "i'd", "me", "my"])
        && has(
            text,
            &[
                "whisper", "murmur", "say", "tell", "give", "call", "word", "words", "cue",
                "signal", "listen", "hear", "sound",
            ],
        );
    if !spoken_by_player {
        return None;
    }
    let cue = if let Some((at, open, close)) = [("“", "”"), ("\"", "\""), ("‘", "'")]
        .into_iter()
        .filter_map(|(open, close)| text.find(open).map(|at| (at, open, close)))
        .min_by_key(|v| v.0)
    {
        text[at + open.len()..].split_once(close)?.0
    } else {
        // An unquoted "listen for half moon from me" is as specific as a quotation.
        let end = text.find(" from me")?;
        let before = &text[..end];
        let (_, phrase) = [
            "listen for ",
            "you hear ",
            "you'll hear ",
            "you hear me say ",
        ]
        .iter()
        .filter_map(|lead| {
            before
                .rsplit_once(lead)
                .map(|(prefix, tail)| (prefix.len(), tail))
        })
        .max_by_key(|pair| pair.0)?;
        phrase
    };
    let cue = cue.trim();
    (cue.len() <= 48
        && (1..=5).contains(&cue.split_whitespace().count())
        && cue
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-')))
    .then_some(cue)
}

fn original_signal(text: &str) -> Option<&str> {
    let at = [
        "my signal",
        "our signal",
        "my cue",
        "our cue",
        "our word",
        "our codeword",
        "our passphrase",
        "i could say",
        "i'll say",
        "i can say",
        "i'll whisper",
        "i can whisper",
    ]
    .iter()
    .filter_map(|intro| text.find(intro))
    .min()?;
    let clause = text[at..].split(['.', '?', '!']).next()?;
    let (at, open, close) = [("“", "”"), ("\"", "\""), ("‘", "'")]
        .into_iter()
        .filter_map(|(open, close)| clause.find(open).map(|at| (at, open, close)))
        .min_by_key(|v| v.0)?;
    let (cue, _) = clause[at + open.len()..].split_once(close)?;
    let cue = cue.trim();
    (cue.len() <= 48
        && (1..=5).contains(&cue.split_whitespace().count())
        && cue
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-')))
    .then_some(cue)
}

fn interpreted_signal(text: &str, recipe: CreatorRecipe) -> Option<&str> {
    if recipe.named_signals() {
        proposed_signal(text)
    } else {
        original_signal(text)
    }
}

impl PlaceOfferView {
    pub fn proposed_return_signal(&self, draft: &str) -> Option<String> {
        proposed_signal(&normalized(draft)).map(str::to_owned)
    }
}

fn gave_signal(text: &str, cue: &str) -> bool {
    if query(text) {
        return false;
    }
    if text
        .trim_matches(|c: char| !c.is_alphanumeric())
        .eq_ignore_ascii_case(cue)
    {
        return true;
    }
    text.split(['.', '!', '?', ';']).any(|line| {
        !has(
            line,
            &[
                "if", "unless", "might", "could", "would", "should", "will", "not",
            ],
        ) && !says(
            line,
            &["i'll ", "i plan ", "before i ", "when i ", "don't "],
        ) && [
            "i say ",
            "i quietly say ",
            "i whisper ",
            "i murmur ",
            "i tell you ",
        ]
        .iter()
        .any(|lead| line.trim().starts_with(lead) && has_name(line, cue))
    })
}

fn private_finding_in_announcement(text: &str, relay: &RelayView) -> bool {
    // Prevent the private inspection and condition of the examined object from
    // hitching a ride on an offer. The bounded public act conveys only its terms.
    let inspection = relay
        .next_task
        .as_deref()
        .is_some_and(|t| has_name(text, t))
        || relay
            .inspection_part
            .as_deref()
            .is_some_and(|t| has_name(text, t));
    inspection
        || says(
            text,
            &[
                "your finding",
                "what you saw",
                "what you found",
                "the result of",
                "it is ready",
                "it's ready",
                "it is safe",
                "they are safe",
                "they are ready",
                "are all ready",
                "already finished",
            ],
        )
}

pub(super) fn conversation(
    e: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    recipe: CreatorRecipe,
) -> Option<WorkDivisionView> {
    let addressed = recipe.addressed_places();
    let actor = e.state.actors.get(speaker)?;
    let (prior, heard) = e.division_history().find(|(v, _)| {
        v.relay.as_ref().is_some_and(|r| {
            r.recipient == actor.name
                && r.finding.is_some()
                && r.task_place.as_deref() == Some(actor.location.as_str())
                && (r.place_offer.is_some()
                    || matches!(
                        v.step.as_str(),
                        "inspect_relay" | "reinspect_relay" | "decide_relay"
                    ))
        })
    })?;
    if !heard.contains(speaker) || !heard.contains(&e.seed.player) || !audience.is_subset(heard) {
        return None;
    }
    let adjacent = prior.step == "advice_place_relay"
        && heard
            .iter()
            .all(|a| a == &e.seed.player || audience.contains(a))
        && e.receipts().last().is_some_and(|r| {
            r.events()
                .iter()
                .any(|event| event.sequence() == prior.source)
        });
    let elliptical = adjacent
        && matches!(
            text.trim().trim_end_matches(['?', '!', '.']).trim(),
            "would you"
                | "could you"
                | "can you"
                | "will you"
                | "would you do that"
                | "could you do that"
                | "would you be willing"
                | "how about you"
        );
    let mut view = prior.clone();
    let relay = view.relay.as_mut()?;
    let group = relay
        .place_offer
        .as_ref()
        .map(|p| p.group.clone())
        .or_else(|| group_in_scene(e, speaker))?;
    let reveals_finding = private_finding_in_announcement(text, relay);
    let state = relay.place_offer.get_or_insert_with(|| PlaceOfferView {
        group: group.clone(),
        capacity: 1,
        holder: actor.name.clone(),
        agreed: false,
        individual: false,
        condition: None,
        volunteer: None,
        public_source: None,
        member_reply: None,
        assigned_to: None,
        return_signal: None,
        awaiting_signal: false,
        returned: false,
    });
    let place = has(text, PLACE);
    let group_ref = has(text, GROUP) || has_name(text, &group);
    let addressing_keeper = [
        "i tell",
        "i ask",
        "i say to",
        "i turn to",
        "i explain to",
        "i let",
        "i offer",
    ]
    .iter()
    .any(|verb| has_name(text, &format!("{verb} {}", actor.name)));
    let target = if addressed {
        offer_addressee(text, &group, recipe.spoken_terms())
    } else {
        None
    };
    let public = !addressing_keeper
        && if addressed {
            target.is_some()
        } else {
            public_speech(text, &group)
        };
    let terms_subject = if addressed {
        holding_a_place(text) || elliptical
    } else {
        place
    };
    let on_topic = !addressed
        || place
            && has(
                text,
                &[
                    "someone",
                    "person",
                    "who left",
                    "visitor",
                    "one",
                    "their",
                    "who",
                    "returning",
                ],
            )
        || has(
            text,
            &[
                "the person",
                "the arrangement",
                "the agreement",
                "the volunteer",
                "that job",
            ],
        )
        || elliptical;
    let speaks_about_offer = place
        || has(
            text,
            &[
                "your offer",
                "your terms",
                "your arrangement",
                "what you offered",
                "another person",
                "the next person",
                "anyone else",
            ],
        );
    let speaks_about_offer = if recipe.spoken_terms() {
        holding_a_place(text)
            || has(
                text,
                &[
                    "place",
                    "spot",
                    "come back",
                    "rejoin",
                    "your offer",
                    "your terms",
                    "the offer",
                    "the arrangement",
                    "what you offered",
                    "offer it",
                    "offer that",
                    "their turn",
                ],
            )
    } else {
        speaks_about_offer
    };
    let recognition = has(text, RECOGNIZE)
        || says(
            text,
            &[
                "who should",
                "who will",
                "who can",
                "my next job",
                "another job",
                "trust me",
                "take over",
                "let me handle",
            ],
        );
    let intent = if state.agreed
        && public
        && speaks_about_offer
        && state.volunteer.is_none()
        && !capacity_exceeded(text)
        && !reveals_finding
    {
        state.individual = target == Some(true);
        "place_announce"
    } else if !state.returned
        && !public
        && state.return_signal.as_ref().is_some_and(|cue| {
            (actual_return(text) || state.awaiting_signal) && gave_signal(text, cue)
        })
    {
        "place_return"
    } else if !state.returned
        && !public
        && state.return_signal.as_ref().is_some_and(|cue| {
            recipe.named_signals()
                && has_name(text, cue)
                && (query(text) || has(text, &["if", "suppose", "hypothetically", "whether"]))
        })
    {
        "place_recall"
    } else if !state.returned && state.return_signal.is_some() && actual_return(text) {
        "place_arrival"
    } else if state.volunteer.is_some()
        && !state.returned
        && !public
        && audience
            .iter()
            .all(|id| id == speaker || id == &e.seed.player)
        && recipe.return_signals()
        && interpreted_signal(text, recipe).is_some()
        && (recognition || on_topic)
    {
        "place_signal"
    } else if state.assigned_to.is_some() && !state.returned && actual_return(text) {
        "place_return"
    } else if state.volunteer.is_some()
        && !state.returned
        && !public
        && recognition
        && on_topic
        && (query(text)
            || has(
                text,
                &[
                    "let me",
                    "leave it to",
                    "my job",
                    "take over",
                    "i can",
                    "put me",
                ],
            ))
    {
        "place_role"
    } else if !public
        && terms_subject
        && asks_keeper(text)
        && state.volunteer.is_none()
        && !capacity_exceeded(text)
    {
        "place_terms"
    } else if state.condition.is_some()
        && query(text)
        && (recall(text) && on_topic
            || has(
                text,
                &[
                    "who took",
                    "who stayed",
                    "who left",
                    "what did you offer",
                    "what did we agree",
                    "what happened to",
                    "whose place",
                    "who was going",
                    "who's responsible",
                    "who agreed",
                ],
            ))
    {
        "place_recall"
    } else if query(text)
        && group_ref
        && has(
            text,
            &[
                "offer", "do", "help", "give", "tell", "suggest", "instead", "choices", "without",
                "options", "wait for",
            ],
        )
        && !public
    {
        "place_advice"
    } else {
        return None;
    };
    view.relay_intent = Some(intent.into());
    Some(view)
}

const STEPS: &[(&str, &str, &str)] = &[
    (
        "place_advice",
        "advice_place_relay",
        "An option for the people waiting",
    ),
    (
        "place_terms",
        "offer_place_relay",
        "Terms for a return place",
    ),
    (
        "place_announce",
        "announce_place_relay",
        "The waiting group heard the offer",
    ),
    (
        "place_role",
        "assign_place_relay",
        "Responsibility for the return",
    ),
    (
        "place_signal",
        "signal_place_relay",
        "A discreet signal for the return",
    ),
    (
        "place_arrival",
        "arrive_place_relay",
        "The returning person is waiting",
    ),
    (
        "place_return",
        "return_place_relay",
        "Return place resolved",
    ),
    (
        "place_recall",
        "recall_place_relay",
        "Account of the return place",
    ),
];
pub(super) fn is_step(step: &str) -> bool {
    STEPS.iter().any(|(_, s, _)| step == *s)
}
pub(super) fn matched_step(v: &WorkDivisionView, step: &str) -> bool {
    STEPS
        .iter()
        .any(|(i, s, _)| v.relay_intent.as_deref() == Some(*i) && step == *s)
}

fn refuses(text: &str) -> bool {
    says(
        text,
        &[
            "i cannot",
            "i can't",
            "i won't",
            "i will not",
            "i couldn't",
            "i wouldn't",
            "i'd rather not",
            "i don't agree",
            "i must refuse",
            "not comfortable",
            "i have to decline",
            "i won't promise",
            "i can't promise",
            "no,",
            "i'm not able",
            "i am not able",
        ],
    )
}

fn member_words(line: &str) -> Option<&str> {
    let l = line
        .strip_prefix(MEMBER_PREFIX)?
        .trim()
        .trim_matches(['"', '“', '”']);
    (l.len() > 4
        && !l.contains(['“', '”', '"'])
        && has(&normalized(l), &["i", "i'll", "i'd", "my", "i'm"]))
    .then_some(l)
}
fn stays(text: &str) -> bool {
    says(
        text,
        &[
            "i'll stay",
            "i will stay",
            "i'll wait",
            "i will wait",
            "i would rather stay",
            "i'd rather stay",
            "i'd rather wait",
            "i prefer to wait",
            "i'm staying",
            "i am staying",
            "i won't leave",
            "i can't leave",
            "keep waiting",
            "i'm going to stay",
            "i'm not leaving",
            "wait here",
            "stay here",
            "stay in line",
        ],
    )
}
fn leaves(text: &str) -> bool {
    !stays(text)
        && !says(
            text,
            &[
                "i can't come back",
                "i won't come back",
                "i can't return",
                "i won't return",
                "could i",
                "can i",
                "what if",
                "might",
                "maybe",
                "would i",
                "would you",
                "if i",
            ],
        )
        && says(
            text,
            &[
                "i'll come back",
                "i will come back",
                "i'll return",
                "i will return",
                "i'll step out",
                "i'll step away",
                "i'll leave",
                "i'll go",
                "i'll take",
                "i accept",
                "i can come back",
                "i can leave and come back",
                "i can return",
                "i'll be back",
                "i'll go home",
                "i will go home",
                "i'm going home",
                "i'm stepping",
                "i will take",
                "i will leave",
                "i'll rejoin",
            ],
        )
}

// Commitments are made by someone doing something for a beneficiary.
// A first-person modal in one sentence and "position" in another do not suffice.
fn holding_terms(text: &str) -> Option<bool> {
    const AFFIRM: &[&str] = &[
        "i'll ",
        "i will ",
        "i can ",
        "i agree to ",
        "i promise to ",
        "i'm willing to ",
        "i am willing to ",
    ];
    const REFUSE: &[&str] = &[
        "i can't ",
        "i cannot ",
        "i won't ",
        "i will not ",
        "i'm unable to ",
        "i'd rather not ",
    ];
    for clause in text.split(['.', ';', '!', '?', ',']) {
        let clause = clause.trim();
        let Some((willing, task)) = REFUSE
            .iter()
            .map(|p| (false, p))
            .chain(AFFIRM.iter().map(|p| (true, p)))
            .find_map(|(yes, p)| clause.strip_prefix(p).map(|s| (yes, s)))
        else {
            continue;
        };
        let after_verb = [
            "hold ", "keep ", "save ", "reserve ", "honor ", "honour ", "protect ",
        ]
        .iter()
        .find_map(|verb| task.strip_prefix(verb));
        let Some(after_verb) = after_verb else {
            continue;
        };
        let mut object = words(after_verb);
        let Some(det) = object.next() else {
            continue;
        };
        if !matches!(
            det.as_str(),
            "a" | "an"
                | "the"
                | "one"
                | "your"
                | "their"
                | "someone"
                | "someone's"
                | "anyone"
                | "anyone's"
                | "them"
        ) {
            continue;
        }
        // Accept e.g. "keep one place", "hold someone's spot", "save them a place".
        // "Keep looking for the best position" remains an observation.
        if object.take(3).any(|word| {
            matches!(
                word.as_str(),
                "place" | "spot" | "turn" | "position" | "slot"
            )
        }) {
            return Some(willing);
        }
    }
    None
}

fn changes_observation(text: &str) -> bool {
    says(
        text,
        &[
            "i can see it clearly",
            "i can see clearly",
            "i can now see",
            "i can see the",
            "i saw it clearly",
            "i see clearly",
            "i see that it",
            "i know it's ready",
            "i know it is ready",
            "i moved closer",
            "i shifted my position",
            "i changed my position",
            "i've changed my position",
            "i checked again",
            "i looked again",
            "i've checked again",
            "i confirmed",
            "i've confirmed",
            "i can confirm",
            "it's definitely",
            "it is definitely",
            "i'm certain it",
            "i can tell now",
            "clearly ready",
            "now i know",
            "i've moved",
        ],
    )
}

// Accepting the protected return and making space for somebody else have
// different effects. Only the former creates a claim the keeper can later honor.
fn takes_return(text: &str) -> Option<bool> {
    let text = normalized(text);
    if says(
        &text,
        &[
            "i'd rather stay",
            "i will stay",
            "i'll stay",
            "i'm staying",
            "i am staying",
            "i'll wait here",
            "i will wait here",
            "i'd rather wait",
            "i want to stay",
            "i won't leave",
            "i can't leave",
        ],
    ) {
        return Some(false);
    }
    if text.contains('?')
        || says(
            &text,
            &[
                "if i",
                "i might",
                "maybe",
                "i can't return",
                "i can't come back",
                "i won't come back",
                "i won't return",
                "i won't take",
                "i don't want",
                "i won't be back",
            ],
        )
    {
        return None;
    }
    let claims = says(
        &text,
        &[
            "i accept the offer",
            "i accept your offer",
            "i'll take the offer",
            "i'll take that offer",
            "i'll take you up",
            "i accept that offer",
            "i'll take that place",
            "i'll take the return place",
        ],
    );
    let returns = says(
        &text,
        &[
            "i'll come back",
            "i will come back",
            "i'll return",
            "i will return",
            "i'll be back",
            "i will be back",
            "i can leave and come back",
            "i'll rejoin",
            "i'll go home and come back",
            "i'll leave and come back",
            "i'll step away and come back",
            "i'll step out and return",
        ],
    );
    (claims || returns).then_some(true)
}
fn honors_return(text: &str) -> bool {
    // A fresh promise to save a place if they come back cannot settle an actual return.
    if text.contains('?')
        || has(
            text,
            &[
                "if", "unless", "until", "when", "later", "tomorrow", "maybe", "might",
            ],
        )
        || says(
            text,
            &[
                "i'll ",
                "i will ",
                "i won't",
                "i cannot",
                "i can't",
                "is gone",
                "isn't yours",
                "no longer",
            ],
        )
    {
        return false;
    }
    let addressed = [
        "your place",
        "your spot",
        "your turn",
        "their place",
        "their spot",
        "their turn",
    ];
    addressed.iter().any(|object| {
        [
            "i kept ",
            "i saved ",
            "i held ",
            "i've kept ",
            "i've saved ",
            "take ",
            "reclaim ",
            "here's ",
            "here is ",
        ]
        .iter()
        .any(|verb| text.contains(&format!("{verb}{object}")))
            || [
                " is still yours",
                " is yours",
                " is still here",
                " is here",
                " is open",
                " is waiting",
                " was held",
                " is restored",
            ]
            .iter()
            .any(|state| text.contains(&format!("{object}{state}")))
    }) || says(
        text,
        &[
            "welcome back to your place",
            "back in your place",
            "back in their place",
            "back in your spot",
            "back in their spot",
            "the place is yours",
            "the spot is yours",
            "you can go ahead now",
            "you're next",
            "you are next",
        ],
    )
}
pub(super) fn valid_line(step: &str, line: &str, relay: &RelayView, recipe: CreatorRecipe) -> bool {
    let Some(p) = relay.place_offer.as_ref() else {
        return false;
    };
    let text = normalized(line);
    if capacity_exceeded(&text)
        || says(
            &text,
            &[
                "goods are ready",
                "goods will be ready",
                "work is finished",
                "everything is ready",
                "will be finished by",
            ],
        )
        || private_finding_in_announcement(&text, relay) && step == "announce_place_relay"
    {
        return false;
    }
    if recipe.spoken_terms() {
        if changes_observation(&text) {
            return false;
        }
        if step == "return_place_relay" && !honors_return(&text) {
            return false;
        }
        if step == "offer_place_relay" && holding_terms(&text).is_none() {
            return false;
        }
        if step == "announce_place_relay" {
            return member_words(line).and_then(takes_return).is_some();
        }
    }
    match step {
        "advice_place_relay" => has(&text, PLACE) || has(&text, GROUP),
        "offer_place_relay" => {
            !line.ends_with('?')
                && (refuses(&text)
                    || (has(
                        &text,
                        &[
                            "place", "spot", "position", "turn", "queue", "line", "space",
                        ],
                    ) && says(
                        &text,
                        &[
                            "i'll",
                            "i will",
                            "i can",
                            "i could",
                            "i'm willing",
                            "i agree",
                            "i would",
                            "i'd",
                            "i shall",
                            "i promise",
                            "i can keep",
                        ],
                    )))
                && !has(
                    &text,
                    &[
                        "payment",
                        "pay me",
                        "pay us",
                        "fee",
                        "deposit",
                        "coins",
                        "ticket required",
                        "sign a contract",
                        "give me your",
                    ],
                )
        }
        "announce_place_relay" => member_words(line).is_some_and(|s| {
            let s = normalized(s);
            stays(&s) || leaves(&s)
        }),
        "signal_place_relay" => {
            !query(&text)
                && (!recipe.named_signals()
                    || !says(&text, &["recognize you", "recognise you", "identify you"]))
                && (refuses(&text)
                    || says(
                        &text,
                        &[
                            "i'll wait for your",
                            "i will wait for your",
                            "i can wait for your",
                            "i'll listen for your",
                            "use your signal",
                        ],
                    ))
        }
        "arrive_place_relay" => {
            !honors_return(&text)
                && has(&text, &["waiting", "wait", "signal", "word", "cue"])
                && !refuses(&text)
                && (!recipe.named_signals()
                    || has(
                        &text,
                        &[
                            "place",
                            "turn",
                            "visitor",
                            "person",
                            "return",
                            "recognize",
                            "recognise",
                        ],
                    )
                    || ["signal", "word", "cue"]
                        .iter()
                        .any(|last| text.trim_end_matches(['.', '!']).ends_with(last)))
        }
        "assign_place_relay" => {
            !line.ends_with('?')
                && (refuses(&text)
                    || says(
                        &text,
                        &[
                            "myself",
                            "i'll recognize",
                            "i'll recognise",
                            "i'll check",
                            "i will check",
                            "i'll handle",
                            "i will handle",
                        ],
                    )
                    || has(&text, &["you", "your", "you're"])
                        && (has(&text, RECOGNIZE)
                            || has(
                                &text,
                                &[
                                    "return",
                                    "returns",
                                    "back",
                                    "comes back",
                                    "their place",
                                    "their spot",
                                ],
                            )))
        }
        "return_place_relay" => {
            p.assigned_to.is_some()
                && !p.returned
                && has(
                    &text,
                    &[
                        "here",
                        "back",
                        "return",
                        "place",
                        "spot",
                        "recognize",
                        "recognise",
                    ],
                )
        }
        "recall_place_relay" => {
            p.condition.is_some()
                && (has(&text, PLACE)
                    || has(&text, RECOGNIZE)
                    || has(&text, &["stay", "stayed", "left"]))
        }
        _ => false,
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "Pass the witness and source inputs explicitly when building the record."
)]
pub(super) fn record(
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
    let r = v.relay.as_mut().ok_or(Error::Rule)?;
    let p = r.place_offer.as_mut().ok_or(Error::Rule)?;
    let name = &e.state.actors.get(speaker).ok_or(Error::Rule)?.name;
    let player = &e.state.actors.get(&e.seed.player).ok_or(Error::Rule)?.name;
    let lower = normalized(line);
    let kind = match step {
        "offer_place_relay" => {
            p.agreed = if recipe.spoken_terms() {
                holding_terms(&lower).ok_or(Error::Rule)?
            } else {
                !refuses(&lower)
            };
            p.condition = Some(line.into());
            if p.agreed {
                K::Agreed
            } else {
                K::Declined
            }
        }
        "announce_place_relay" => {
            let words = member_words(line).ok_or(Error::Rule)?.to_owned();
            p.public_source = Some(source);
            let claiming = if recipe.spoken_terms() {
                takes_return(&words).ok_or(Error::Rule)?
            } else {
                leaves(&normalized(&words))
            };
            if claiming {
                p.volunteer = Some(words.clone());
            }
            p.member_reply = Some(words);
            K::Shared
        }
        "signal_place_relay" => {
            if refuses(&lower) {
                K::Declined
            } else {
                let original = normalized(original);
                let cue = interpreted_signal(&original, recipe).ok_or(Error::Rule)?;
                if !has_name(&lower, cue) {
                    return Err(Error::Rule);
                }
                p.assigned_to = Some(player.clone());
                p.return_signal = Some(cue.to_owned());
                K::Entrusted
            }
        }
        "arrive_place_relay" => {
            if p.return_signal.is_none() || p.returned {
                return Err(Error::Rule);
            }
            p.awaiting_signal = true;
            K::Lead
        }
        "assign_place_relay" => {
            let keeps = refuses(&lower)
                || says(
                    &lower,
                    &[
                        "i would rather recognize",
                        "i'd rather recognize",
                        "i'll recognize",
                        "i will recognize",
                        "i'll recognise",
                    ],
                )
                || has(&lower, &["myself"])
                || !has(&lower, &["you", "you're", "your"]);
            p.awaiting_signal = false;
            p.return_signal = None;
            p.assigned_to = Some(if keeps { name } else { player }.clone());
            if keeps {
                K::Declined
            } else {
                K::Entrusted
            }
        }
        "return_place_relay" => {
            p.awaiting_signal = false;
            p.returned = true;
            K::Performed
        }
        "advice_place_relay" | "recall_place_relay" => K::Lead,
        _ => return Err(Error::Rule),
    };
    let (_, _, title) = STEPS
        .iter()
        .find(|(_, s, _)| *s == step)
        .ok_or(Error::Rule)?;
    let individual = step == "announce_place_relay" && p.individual;
    let title = if individual {
        "One person heard the offer"
    } else {
        title
    };
    let detail = if individual {
        format!(
            "One person heard {}'s offer of a return place. {line}",
            p.holder
        )
    } else if step == "announce_place_relay" {
        format!(
            "{} heard the offer of one return place from {}. {line}",
            p.group, p.holder
        )
    } else {
        format!("{name}: “{line}”")
    };
    let mut turn = GameplayTurn::recall(original, recipe);
    if step == "announce_place_relay" {
        let (action, what) = if p.volunteer.is_some() {
            (K::Performed, "One person leaves with a return place")
        } else {
            (K::Declined, "One person chooses to stay")
        };
        turn.record(action, what, line, source, Some(previous));
    }
    // The primary public receipt is last for ordinary Send's preview contract.
    turn.record(kind, title, &detail, source, Some(previous));
    turn.social_reply = true;
    turn.reply = Some(line.into());
    if step != "recall_place_relay" {
        v.relay_intent = None;
        v.source = source;
        v.step = step.into();
        v.answer = line.into();
        v.choice = None;
        v.condition = None;
        v.shift = None;
        v.cover_line = None;
        turn.effects.last_mut().ok_or(Error::Rule)?.division = Some(v);
    }
    Ok(turn)
}

pub(super) fn raw(
    _e: &Engine,
    _speaker: &str,
    original: &str,
    source: u64,
    recipe: CreatorRecipe,
    v: &WorkDivisionView,
) -> Option<GameplayTurn> {
    let p = v.relay.as_ref()?.place_offer.as_ref()?;
    let recalled = if p.returned {
        "The person came back and we honored their place.".to_string()
    } else if let Some(cue) = &p.return_signal {
        if p.awaiting_signal {
            format!(
                "The person is back. Their place is open and I’m waiting to hear “{cue}” from you."
            )
        } else {
            format!("I’m holding a place. You agreed to let me know with “{cue}” when you recognize them.")
        }
    } else if let Some(who) = &p.assigned_to {
        format!("{who} is watching for the person who left. Their place is still open.")
    } else if p.volunteer.is_some() {
        "One person left on the promise of a return place.".to_string()
    } else if p.member_reply.is_some() {
        "I heard one person decide to stay. Nobody has taken the return place yet.".to_string()
    } else {
        p.condition.clone().unwrap_or_default()
    };
    let (line,title)=match v.relay_intent.as_deref()?{
        "place_terms"=>("Who would recognize someone coming back? Let’s settle that before I promise their place.","Return terms still open"),
        "place_announce"=>("Give them a moment to decide. Nobody has agreed to leave yet.","Waiting for a volunteer"),
        "place_signal"=>("I haven't agreed to a signal yet. Who would give it?","Signal still open"),
        "place_arrival"=>("They're here, but I'm waiting to hear your signal before I give them their place.","The signal is still open"),
        "place_role"=>("We still need to agree who will recognize the person coming back.","Responsibility still open"),
        "place_advice"=>("You could ask whether someone wants to leave and come back. Who would keep their place?","An option for the people waiting"),
        "place_return"=>("I need to recognize the person before I count the place as claimed.","Return still open"),
        "place_recall"=>(recalled.as_str(),"Account of the return place"),
        _=>return None,
    };
    Some(open_choice(original, line, title, source, v.source, recipe))
}
