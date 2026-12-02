//! A character may undertake their share of a job. Asking somebody and
//! hearing that person's answer are separate witnessed events.
use super::*;
#[path = "creator_relay.rs"]
mod relay;
#[path = "creator_shift.rs"]
mod shift;
pub use relay::RelayView;
pub use shift::ShiftView;
pub(in crate::engine) use shift::{departure_checkpoint, stays_on_post};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reading {
    // Older agreements retain the travel semantics saved in their original request.
    #[serde(default)]
    honor_visit_terms: bool,
    step: String,
    helper_task: Option<String>,
    player_task: Option<String>,
    recipient: Option<String>,
    source: Option<u64>,
    choice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WorkDivisionView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelayView>,
    /// Only set on the current interpretation view, never on saved receipts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay_intent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<ShiftView>,
    pub source: u64,
    pub origin: u64,
    pub step: String,
    pub speaker: String,
    pub helper: String,
    pub helper_task: String,
    pub player_task: String,
    pub answer: String,
    pub recipient: Option<String>,
    pub recipient_location: Option<String>,
    pub recipient_here: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
}

fn normalized(s: &str) -> String {
    s.to_lowercase().replace('’', "'")
}
fn has_name(text: &str, name: &str) -> bool {
    let hay = words(text).collect::<Vec<_>>();
    let needle = words(name).collect::<Vec<_>>();
    !needle.is_empty() && hay.windows(needle.len()).any(|part| part == needle)
}
fn quoted_part(text: &str, span: Option<&str>) -> Result<String, Error> {
    let span = span.ok_or(Error::Rule)?.trim();
    if span.len() > 250 || span.chars().any(char::is_control) || span.split_whitespace().count() < 2
    {
        return Err(Error::Rule);
    }
    let index = text
        .to_ascii_lowercase()
        .find(&span.to_ascii_lowercase())
        .ok_or(Error::Rule)?;
    text.get(index..index + span.len())
        .map(str::to_owned)
        .ok_or(Error::Rule)
}
// A model may copy a sentence after the quoted responsibility. Retain the
// contiguous job clause alone; an unrelated question remains in the player turn.
fn task_span(original: &str, proposed: Option<&str>, player: bool) -> Result<String, Error> {
    let quoted = quoted_part(original, proposed)?;
    let task = quoted
        .split(['.', '!', '?', ';', '\n'])
        .next()
        .ok_or(Error::Rule)?
        .trim();
    if task.split_whitespace().count() < 2 {
        return Err(Error::Rule);
    }
    let at = original.find(task).ok_or(Error::Rule)?;
    let before = normalized(&original[..at]);
    let beginning = normalized(task);
    let identified_player = beginning.starts_with("i ")
        || beginning.starts_with("i'll ")
        || ["while i ", "and i ", "i'll ", "let me "]
            .iter()
            .any(|p| before.ends_with(p));
    let identified_helper = beginning.starts_with("would you ")
        || beginning.starts_with("can you ")
        || ["would you ", "could you ", "will you ", "can you "]
            .iter()
            .any(|p| before.ends_with(p));
    if player && identified_helper || !player && identified_player {
        return Err(Error::Rule);
    }
    Ok(task.to_owned())
}

// A shared noun is not a job assignment. Look for a performed predicate and
// its objects from the player's clause, within a clause spoken as the helper.
// This still permits the helper to confirm the player's part in second person.
fn takes_players_part(line: &str, player: &str, helper: &str) -> bool {
    fn stem(word: &str) -> String {
        let w = if word.len() > 5 {
            word.strip_suffix("ing")
                .or_else(|| word.strip_suffix("ed"))
                .unwrap_or(word)
        } else {
            word
        };
        let w = w.trim_end_matches('s');
        if w.len() > 3 {
            w.trim_end_matches('e').into()
        } else {
            w.into()
        }
    }
    fn terms(s: &str) -> Vec<String> {
        words(s)
            .filter(|w| {
                ![
                    "the", "a", "an", "as", "to", "for", "of", "at", "in", "on", "and", "with",
                    "it", "her", "him", "them", "my", "your", "i", "you", "while", "we", "our",
                    "can", "should", "will", "would", "be", "here", "i'll", "i’ll", "keep", "let",
                    "do", "go", "me",
                ]
                .contains(&w.as_str())
            })
            .map(|w| stem(&w))
            .collect()
    }
    let lower = normalized(line);
    let task = terms(player);
    let shared = terms(helper);
    let Some(verb) = task.first() else {
        return false;
    };
    let parts = lower
        .replace(" while ", ";")
        .replace(" and then ", ";")
        .replace(" but ", ";")
        .replace(" and ", ";");
    for raw in parts.split(['.', ';', '?', '!', '—', ',']) {
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }
        // Report about the other worker, their freedom or their scope.
        if [
            "you ",
            "you'll ",
            "you'd ",
            "you can ",
            "your ",
            "that's yours",
            "that is yours",
            "leave you ",
            "leaving you ",
            "would you ",
            "can you ",
            "could you ",
            "let you ",
            "letting you ",
            "i'll let you ",
            "i'll leave you ",
        ]
        .iter()
        .any(|p| text.starts_with(p))
            || [
                " up to you",
                " is yours",
                " is your job",
                " leave to you",
                " i leave to you",
            ]
            .iter()
            .any(|p| text.contains(p))
        {
            continue;
        }
        let reply = terms(text);
        if !shared.contains(verb)
            && reply.contains(verb)
            && (task.len() == 1
                || task
                    .iter()
                    .skip(1)
                    .any(|w| !shared.contains(w) && reply.contains(w)))
        {
            return true;
        }
        // “I stay here as a guide” also reserves the guide role if the helper
        // drops the verb “stay” and instead claims “I'll guide them”.
        if let Some((_, role)) = normalized(player).split_once(" as a ") {
            if let Some(noun) = words(role).next() {
                if [
                    "i'll ",
                    "i will ",
                    "i can ",
                    "let me ",
                    "i am the ",
                    "i'll be the ",
                ]
                .iter()
                .any(|p| {
                    text.strip_prefix(p).is_some_and(|rest| {
                        words(rest)
                            .next()
                            .is_some_and(|word| stem(&word) == stem(&noun))
                    })
                }) {
                    return true;
                }
            }
        }
    }
    false
}

fn placement(text: &str, name: &str, place: &str) -> bool {
    let name = normalized(name);
    let place = normalized(place);
    text.split(['.', '!', '?', '\n']).any(|sentence| {
        let sentence = normalized(sentence.trim());
        let Some(rest) = sentence.strip_prefix(&name) else {
            return false;
        };
        if !rest.starts_with(' ') || !has_name(rest, &place) {
            return false;
        }
        if [
            " if ",
            " might ",
            " may ",
            " unless ",
            " not ",
            " never ",
            " no longer ",
            " either ",
            " or ",
        ]
        .iter()
        .any(|p| rest.contains(p))
        {
            return false;
        }
        let (before, after) = match [" at ", " in ", " by ", " near ", " outside ", " inside "]
            .iter()
            .find_map(|p| rest.split_once(p))
        {
            Some(parts) => parts,
            None => return false,
        };
        let location = after.trim_start_matches("the ").trim();
        location == place
            && (before.trim() == "is"
                || before.trim() == "waits"
                || before.trim() == "stands"
                || before.split_whitespace().any(|w| {
                    matches!(
                        w,
                        "waiting" | "standing" | "working" | "seated" | "sitting" | "stationed"
                    )
                }))
    })
}

struct Recipient {
    name: String,
    id: Option<String>,
    place: String,
}
impl Engine {
    fn place_name_for_division(&self, id: &str) -> Option<String> {
        let index = id.rsplit('-').next()?.parse::<usize>().ok()?;
        Some(
            self.seed
                .initial_world
                .as_ref()?
                .accepted
                .locations
                .get(index)?
                .name
                .clone(),
        )
    }
    fn division_recipient(
        &self,
        candidate: &str,
        audience: &BTreeSet<String>,
    ) -> Option<Recipient> {
        let candidate = candidate.trim();
        if candidate.is_empty() || candidate.len() > 80 || candidate.split_whitespace().count() > 4
        {
            return None;
        }
        let mut actors = self.state.actors.iter().filter(|(id, actor)| {
            *id != &self.seed.player
                && actor.alive
                && (actor.name.eq_ignore_ascii_case(candidate)
                    || actor
                        .name
                        .split_whitespace()
                        .next()
                        .is_some_and(|name| name.eq_ignore_ascii_case(candidate)))
        });
        if let Some((id, actor)) = actors.next() {
            return actors.next().is_none().then(|| Recipient {
                name: actor.name.clone(),
                id: Some(id.clone()),
                place: actor.location.clone(),
            });
        }
        // Background participants need an affirmative authored placement in a fact
        // these people share; a model's imagined visitor does not establish presence.
        if !candidate.split_whitespace().all(|w| {
            w.chars().next().is_some_and(char::is_uppercase)
                && w.chars()
                    .all(|c| c.is_alphabetic() || c == '-' || c == '\'')
        }) {
            return None;
        }
        let mut places = self.seed.locations.iter().filter(|loc| {
            let Some(name) = self.place_name_for_division(loc) else {
                return false;
            };
            self.seed.facts.values().any(|f| {
                audience.is_subset(&f.known_by)
                    && f.known_by.contains(&self.seed.player)
                    && placement(&f.proposition, candidate, &name)
            })
        });
        let loc = places.next()?;
        places.next().is_none().then(|| Recipient {
            name: candidate.into(),
            id: None,
            place: loc.clone(),
        })
    }
    fn division_history(&self) -> impl Iterator<Item = (&WorkDivisionView, &BTreeSet<String>)> {
        self.receipts()
            .iter()
            .rev()
            .flat_map(|r| r.events().iter().rev())
            .filter_map(|e| {
                let Effect::CreatorDialogue(effect) = e.outcome() else {
                    return None;
                };
                let entry = effect
                    .gameplay
                    .iter()
                    .rev()
                    .find_map(|g| g.division.as_ref())?;
                Some((entry, e.witnesses()))
            })
    }
    pub fn witnessed_division(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<WorkDivisionView> {
        let mut view = self.division_for(speaker, audience, true, true)?;
        shift::enrich(self, speaker, audience, &mut view);
        Some(view)
    }
    fn division_for(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        separate_roles: bool,
        spoken_delivery: bool,
    ) -> Option<WorkDivisionView> {
        let actor = self.state.actors.get(speaker)?;
        let (record, witnesses) = self.division_history().find(|(v, w)| {
            if v.step == "checkpoint" || !w.contains(speaker) {
                return false;
            }
            if audience.is_subset(w) {
                return true;
            }
            // An accepted commission to ask a named person authorizes delivering
            // the question. Other private words need fresh consent to be shared.
            v.step == "accept"
                && v.helper == actor.name
                && v.recipient
                    .as_ref()
                    .and_then(|n| self.division_recipient(n, w))
                    .and_then(|r| r.id)
                    .is_some_and(|id| audience.difference(w).all(|new| new == &id))
        })?;
        let mut view = record.clone();
        // A helper may deliver a question without disclosing the player's
        // private job. Original witnesses still retain their own earlier memory.
        if separate_roles && view.player_task.is_empty() {
            if let Some((origin, _)) = self.division_history().find(|(v, w)| {
                v.source == view.origin && w.contains(speaker) && audience.is_subset(w)
            }) {
                view.player_task = origin.player_task.clone();
                if spoken_delivery && view.helper_task == view.answer {
                    view.helper_task = origin.helper_task.clone();
                    view.condition = origin.condition.clone();
                }
            }
        }
        if !audience.is_subset(witnesses) {
            view.player_task.clear();
            view.answer.clear();
            view.condition = None;
        }
        let recipient = view
            .recipient
            .as_ref()
            .and_then(|n| self.division_recipient(n, witnesses));
        view.recipient_here = recipient
            .as_ref()
            .is_some_and(|r| r.place == actor.location);
        view.recipient_location = recipient.and_then(|r| self.place_name_for_division(&r.place));
        Some(view)
    }
}

fn commits(line: &str, separate_roles: bool) -> bool {
    let l = format!(" {} ", normalized(line));
    [
        "i'll ",
        "i will ",
        "i can ",
        "i agree",
        "i accept",
        "i'm willing",
        "let me ",
        "count on me",
        "leave it to me",
        "i take ",
        "i volunteer",
        "i'm happy to ",
        "i'd be happy to ",
    ]
    .iter()
    .any(|s| l.contains(s))
        && ![
            "i won't",
            "i'll not",
            "i can't",
            "i cannot",
            "i will not",
            "unless ",
            "might ",
            "i'm not sure",
            "i can only ",
            "i'll only ",
        ]
        .iter()
        .any(|s| l.contains(s))
        && !(if separate_roles {
            conditional_offer(&l)
        } else {
            l.contains("if ")
        })
        && !line.ends_with('?')
}
fn refuses(l: &str) -> bool {
    [
        "i won't",
        "i wouldn't",
        "i can't",
        "i cannot",
        "i refuse",
        "i decline",
        "i don't want",
        "i'd rather not",
        "i will not",
        "no,",
        "no thanks",
        "no thank",
        "not today",
    ]
    .iter()
    .any(|s| l.contains(s))
        || l.trim_matches(['.', '!', ' ']) == "no"
}
fn challenge(l: &str) -> bool {
    l.ends_with('?')
        || [
            " if ",
            "unless ",
            "only ",
            "instead",
            "rather ",
            "provided ",
            "on condition",
            "i need",
            "before i ",
            "i'd prefer",
        ]
        .iter()
        .any(|s| l.contains(s))
}
fn conditional_offer(line: &str) -> bool {
    line.trim_start().starts_with("if ")
        || line.split_once(" if ").is_some_and(|(before, _)| {
            let clause = before.rsplit(['.', ',', ';', '!']).next().unwrap_or(before);
            clause.contains("only")
                || !["ask", "check", "find out", "see whether"]
                    .iter()
                    .any(|w| clause.contains(w))
        })
}
fn stance(line: &str, question: &str, separate_roles: bool) -> Option<&'static str> {
    let l = normalized(line);
    if !separate_roles {
        // Frozen owner-review builds used an unqualified preference as assent.
        // Preserve their receipts without using that interpretation for new play.
        return if refuses(&l) {
            Some("decline")
        } else if challenge(&l) {
            Some("alternative")
        } else if commits(line, false)
            || [
                "i want ",
                "i would like ",
                "i'd like ",
                "i prefer ",
                "i choose ",
                "i'd love ",
                "i'd welcome ",
                "yes",
                "please ",
            ]
            .iter()
            .any(|p| l.starts_with(p))
        {
            Some("accept")
        } else {
            None
        };
    }
    let question = normalized(question);
    let q = question
        .split_once(',')
        .filter(|(who, _)| who.split_whitespace().count() <= 3)
        .map_or(question.as_str(), |(_, q)| q.trim());
    let factual = [
        "how long",
        "how much",
        "how many",
        "how soon",
        "when ",
        "where ",
        "what time",
        "what did",
        "what can you tell",
        "what would you tell",
        "why ",
        "who ",
    ];
    if factual.iter().any(|prefix| q.starts_with(prefix))
        || [
            "tell me when",
            "tell us when",
            "tell me how long",
            "tell us how long",
        ]
        .iter()
        .any(|phrase| q.contains(phrase))
    {
        // An estimate or a firsthand account is intelligible in its own
        // right. It is not permission to act or an acceptance of a job.
        return None;
    }
    if refuses(&l) {
        return Some("decline");
    }
    let restricted = ["on my own", "by myself", "alone", "without ", "just me"]
        .iter()
        .any(|p| l.contains(p) && !question.contains(p));
    if challenge(&l) || restricted {
        return Some("alternative");
    }
    if l.trim_matches(['.', '!', ' ']) == "yes"
        || [
            "yes,",
            "yes.",
            "yes please",
            "yes!",
            "i accept",
            "i agree",
            "i'd like that",
            "i would like that",
            "please do",
            "that would help",
            "that works",
        ]
        .iter()
        .any(|p| l.starts_with(p))
    {
        return Some("accept");
    }
    // A stated preference is not an affirmative reply to whatever was offered.
    // Keep the words so a different arrangement can be proposed.
    if commits(line, true)
        || [
            "i'd like ",
            "i would like ",
            "i want ",
            "i choose ",
            "i prefer ",
            "i'd welcome ",
            "please ",
        ]
        .iter()
        .any(|p| l.starts_with(p))
    {
        Some("alternative")
    } else {
        None
    }
}

fn unknown_account(line: &str) -> bool {
    let l = normalized(line);
    let epistemic = [
        "i didn't hear",
        "i did not hear",
        "i haven't heard",
        "i have not heard",
        "i never heard",
        "i don't know",
        "i do not know",
        "i wasn't there",
        "i was not there",
        "i couldn't hear",
        "i couldn't say",
        "i can't tell",
        "i cannot tell",
        "i can't say",
        "i can't vouch",
        "i haven't seen",
        "i haven't been told",
        "i wasn't told",
        "no one told me",
        "nobody told me",
        "i'm not sure",
    ];
    // A disclaimer cannot license a conclusion in the following clause.
    l.split(['.', '!', '?', ';', ',', '—'])
        .flat_map(|s| s.split(" but "))
        .flat_map(|s| s.split(" and "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .all(|s| {
            let s = s.trim_start_matches("so ").trim_start_matches("and ");
            epistemic.iter().any(|p| s.starts_with(p))
                || [
                    "you could ask ",
                    "you can ask ",
                    "ask ",
                    "we could ask ",
                    "we can ask ",
                    "you'd have to ask ",
                ]
                .iter()
                .any(|p| s.starts_with(p))
                || s.starts_with("whether ")
                || s.starts_with("what they chose")
        })
        && epistemic.iter().any(|p| l.contains(p))
}

fn names_different_participant(
    engine: &Engine,
    speaker: &str,
    v: &WorkDivisionView,
    question: &str,
    recipe: CreatorRecipe,
) -> bool {
    engine.state.actors.iter().any(|(id, a)| {
        // A roleplay persona may literally be named "You". In "did you hear"
        // the pronoun addresses this witness; it doesn't introduce an NPC.
        if recipe.addressed_work_recall() && id == &engine.seed.player {
            return false;
        }
        let name = a.name.split_whitespace().next().unwrap_or(&a.name);
        id != speaker
            && a.name != v.helper
            && v.recipient.as_ref() != Some(&a.name)
            && has_name(question, name)
    })
}

fn recall(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    r: &Reading,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    if r.helper_task.is_some()
        || r.player_task.is_some()
        || r.recipient.is_some()
        || r.choice.is_some()
    {
        return Err(Error::Rule);
    }
    let visible = engine.witnessed_division(speaker, audience);
    let l = normalized(line);
    let valid = match (&visible, r.source) {
        (None, None) => unknown_account(line),
        (Some(v), Some(id))
            if id == v.source
                && !v.answer.is_empty()
                && !(recipe.addressed_work_recall()
                    && names_different_participant(engine, speaker, v, original, recipe)) =>
        {
            if line.contains(&v.answer) {
                // Require an attribution or self-report; no extra claims outside
                // the quotation, except an unresolved boundary the speaker knows.
                let (intro, tail) = line.split_once(&v.answer).ok_or(Error::Rule)?;
                let intro = normalized(intro);
                let tail = tail.trim_matches(|c: char| {
                    c.is_whitespace() || matches!(c, '“' | '”' | '"' | '.' | '!' | '?' | ',')
                });
                let own = engine
                    .state
                    .actors
                    .get(speaker)
                    .is_some_and(|a| a.name == v.speaker);
                let first = v.speaker.split_whitespace().next().unwrap_or(&v.speaker);
                (own && ["i said", "i asked", "i offered", "i agreed", "my words"]
                    .iter()
                    .any(|p| intro.contains(p))
                    || !own
                        && has_name(&intro, first)
                        && [
                            "heard", "asked", "said", "offered", "answered", "told", "agreed",
                        ]
                        .iter()
                        .any(|p| intro.contains(p)))
                    && (tail.is_empty() || unknown_account(tail))
            } else {
                let anchor = words(&v.helper_task)
                    .chain(words(&v.player_task))
                    .chain(words(&v.answer))
                    .chain(words(&v.helper))
                    .chain(v.recipient.iter().flat_map(|n| words(n)))
                    .any(|w| {
                        w.len() > 2
                            && ![
                                "the", "and", "was", "who", "with", "would", "will", "while",
                                "you", "they", "here", "can", "she", "that", "did", "ask", "said",
                                "want", "for", "her", "what", "your", "this", "have", "heard",
                            ]
                            .contains(&w.as_str())
                            && has_name(line, &w)
                    });
                let absent = unknown_account(line)
                    || [
                        "haven't heard",
                        "didn't hear",
                        "don't know",
                        "not heard",
                        "not sure",
                        "still has",
                        "hasn't answered",
                        "wasn't there",
                        "haven't seen",
                        "don't yet know",
                    ]
                    .iter()
                    .any(|p| l.contains(p));
                let claim = match v.step.as_str() {
                    "accept" => {
                        [
                            "agreed",
                            "offered",
                            "promised",
                            "will ask",
                            "going to",
                            "would ask",
                            "i'll ask",
                            "i can ask",
                            "said they'd",
                            "said he'd",
                            "said she'd",
                        ]
                        .iter()
                        .any(|p| l.contains(p))
                            && ![
                                "already asked",
                                "did ask",
                                "has asked",
                                "was asked",
                                " wanted ",
                                " chose ",
                            ]
                            .iter()
                            .any(|p| l.contains(p))
                            && absent
                    }
                    "carry" => {
                        ["heard", "asked", "put the question"]
                            .iter()
                            .any(|p| l.contains(p))
                            && absent
                    }
                    "counter" => {
                        ["terms", "wanted", "would", "only", "conditions", "asked"]
                            .iter()
                            .any(|p| l.contains(p))
                            && absent
                    }
                    "decline" => ["declined", "refused", "wouldn't", "couldn't", "would not"]
                        .iter()
                        .any(|p| l.contains(p)),
                    // The actual recipient's exact words are required when their
                    // decision is quoted; another person mustn't strengthen it.
                    _ => false,
                };
                claim && anchor
            }
        }
        _ => false,
    };
    if !valid {
        return Err(Error::Rule);
    }
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.social_reply = true;
    turn.reply = Some(line.to_owned());
    turn.record(
        CreatorGameplayKind::Lead,
        "Work account",
        line,
        source,
        r.source,
    );
    Ok(turn)
}

/// An unanswered status inquiry must not become a request to transfer
/// testimony about an unrelated object or gesture when narration fails.
pub(in crate::engine) fn raw_recall(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    original: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    if !recipe.work_division() {
        return None;
    }
    if recipe.report_relay() {
        if let Some(turn) = relay::raw(engine, speaker, audience, original, source, recipe) {
            return Some(turn);
        }
    }
    if recipe.covered_shift() {
        if let Some(turn) = shift::raw(engine, speaker, audience, original, source, recipe) {
            return Some(turn);
        }
    }
    let actor = engine.state.actors.get(speaker)?;
    let text = normalized(original);
    let question = text
        .split_once(',')
        .filter(|(who, _)| {
            actor
                .name
                .split_whitespace()
                .any(|n| who.trim().eq_ignore_ascii_case(n))
        })
        .map(|(_, q)| q.trim())
        .unwrap_or(text.trim());
    if !question.trim_end().ends_with('?') {
        return None;
    }
    let w = words(question).collect::<Vec<_>>();
    let has = |word: &str| w.iter().any(|t| t == word);
    let heard = has("hear") || has("heard") || has("witness") || has("witnessed");
    let asks = has("ask") || has("asked") || has("asking");
    let terms = [
        "agree",
        "agreed",
        "promise",
        "promised",
        "decline",
        "declined",
        "volunteer",
        "volunteered",
        "accept",
        "accepted",
        "choice",
        "chosen",
        "choose",
        "chose",
        "answer",
        "answered",
    ]
    .iter()
    .any(|term| has(term));
    let past = matches!(
        w.first().map(String::as_str),
        Some("did" | "has" | "have" | "had" | "was" | "were" | "who" | "what")
    );
    let known = engine.witnessed_division(speaker, audience);
    let named_outcome = recipe.addressed_work_recall()
        && terms
        && known
            .as_ref()
            .and_then(|v| v.recipient.as_ref())
            .and_then(|name| name.split_whitespace().next())
            .is_some_and(|name| has_name(question, name))
        && [
            "did", "had", "has", "chose", "chosen", "answered", "decided", "accepted", "declined",
        ]
        .iter()
        .any(|token| has(token));
    if !past
        || !(heard && (asks || terms)
            || asks && (has("yet") || has("already") || has("actually"))
            || terms && (has("terms") || has("job") || has("roles"))
            || named_outcome)
    {
        return None;
    }
    if known
        .as_ref()
        .is_some_and(|v| names_different_participant(engine, speaker, v, question, recipe))
    {
        return None;
    }
    let line = known.as_ref().map_or_else(
        || "I haven't heard an answer. I can't tell you what they chose.".to_owned(),
        |record| {
            let author = if record.speaker == actor.name {
                "I said".into()
            } else {
                format!("I heard {} say", record.speaker)
            };
            let mut account = format!("{author}, “{}”", record.answer);
            if matches!(record.step.as_str(), "accept" | "carry" | "counter") {
                account.push_str(" I haven't heard their answer.");
            }
            account
        },
    );
    let r = Reading {
        honor_visit_terms: false,
        step: "recall".into(),
        source: known.map(|k| k.source),
        choice: None,
        helper_task: None,
        player_task: None,
        recipient: None,
    };
    recall(
        engine, speaker, audience, &r, original, &line, source, recipe,
    )
    .ok()
}

fn stage_meta(step: &str) -> Option<(CreatorGameplayKind, &'static str)> {
    use CreatorGameplayKind::*;
    Some(match step {
        "accept" => (Agreed, "Roles agreed"),
        "counter" => (Proposed, "Role terms open"),
        "decline" => (Declined, "Role declined"),
        "carry" => (Performed, "Question carried"),
        "choose" => (Shared, "Recipient answered"),
        "perform" => (Fulfilled, "Role carried out"),
        _ => return None,
    })
}

/// A privately addressed cue can authorize speaking to the designated
/// recipient. It does not turn their presence into blanket permission to
/// disclose this conversation or bring anyone else into it.
fn outward_cue(original: &str) -> bool {
    let text = normalized(original);
    let tokens = words(&text).collect::<Vec<_>>();
    if [
        "not",
        "no",
        "don't",
        "never",
        "unless",
        "instead",
        "cancel",
        "stop",
        "secretly",
        "privately",
        "yesterday",
        "pretend",
        "imagine",
        "rehearse",
        "hypothetically",
    ]
    .iter()
    .any(|w| tokens.iter().any(|t| t == w))
        || [
            "don't",
            "didn't",
            "wouldn't",
            "shouldn't",
            "not yet",
            "later",
            "tomorrow",
        ]
        .iter()
        .any(|p| text.contains(p))
        || text.contains(['"', '“', '”'])
        || [
            "what if",
            "should we",
            "if you",
            "what would",
            "did you",
            "why did",
            "when did",
            "what did",
            "do you want",
            "how would",
            "have you",
            "among ourselves",
            "between us",
            "keep this to yourself",
        ]
        .iter()
        .any(|w| text.contains(w))
    {
        return false;
    }
    [
        "go ahead",
        "the floor is yours",
        "over to you",
        "your turn",
        "take it from here",
        "put the question",
        "you can ask",
        "let's hear",
        "let them hear",
    ]
    .iter()
    .any(|w| text.contains(w))
        || tokens.iter().any(|w| w == "now" || w == "aloud")
            && tokens.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "ask" | "speak" | "tell" | "offer" | "invite" | "start" | "begin"
                )
            })
}

fn public_question(line: &str, requested: &str, name: &str) -> bool {
    fn root(w: &str) -> String {
        let mut w = w.to_lowercase();
        for ending in ["ing", "ed", "es", "s"] {
            if w.len() > ending.len() + 2 && w.ends_with(ending) {
                w.truncate(w.len() - ending.len());
                break;
            }
        }
        w
    }
    let text = normalized(line);
    let target = name.split_whitespace().next().unwrap_or(name);
    let question = text
        .split_once(',')
        .filter(|(who, _)| {
            who.trim().eq_ignore_ascii_case(target) || who.trim().eq_ignore_ascii_case(name)
        })
        .map_or(text.trim(), |(_, q)| q.trim());
    if !question.ends_with('?')
        || question[..question.len() - 1].contains(['.', '!', '?', ';', ':', '“', '”', '"'])
    {
        return false;
    }
    let interrogative = [
        "would", "could", "should", "do", "did", "does", "have", "has", "how", "when", "what",
        "which", "where", "who", "why", "are", "is", "will", "can", "may",
    ];
    if !words(question)
        .next()
        .is_some_and(|w| interrogative.contains(&w.as_str()))
    {
        return false;
    }
    // Reasons, private conditions and other people's tasks aren't topics the
    // helper was commissioned to pass on, even when a generation echoes them.
    let low = normalized(requested);
    let subject = &low[..[
        " because ",
        " while ",
        " although ",
        " without telling ",
        " in confidence",
        " in your own words",
        " on my behalf",
        " between us",
        " but don't ",
        ";",
    ]
    .iter()
    .filter_map(|sep| low.find(sep))
    .min()
    .unwrap_or(low.len())];
    let grammar = [
        "the", "a", "an", "of", "for", "with", "about", "in", "at", "as", "or", "and", "can",
        "could", "may", "might", "will", "would", "should", "does", "is", "are", "has", "have",
        "did", "do", "who", "why", "what", "which", "when", "where", "how", "you", "your", "yours",
        "me", "we", "our", "us", "be", "it", "them", "this", "that", "those", "these", "to", "if",
        "still", "until", "before", "after", "any", "some", "another", "much", "long", "many",
        "more", "little", "want", "wants", "like", "prefer", "mind", "take", "need", "please",
        "tell", "say", "let", "know", "share", "try", "ready", "get", "getting", "very", "just",
        "right", "feel", "think", "enough", "now", "here", "there", "remain", "give", "possibly",
        "my", "i", "checking", "check", "come", "out", "finish", "done", "yourself",
    ];
    let anchors = words(subject)
        .filter(|w| {
            !grammar.contains(&w.as_str())
                && !["offer", "ask", "invite", "whether", "his", "her", "their"]
                    .contains(&w.as_str())
                && !w.eq_ignore_ascii_case(target)
        })
        .map(|w| root(&w))
        .collect::<BTreeSet<_>>();
    let mut matched = false;
    for word in words(question) {
        let key = root(&word);
        if anchors.contains(&key) {
            matched = true;
            continue;
        }
        if !grammar.contains(&word.as_str())
            && !subject
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == word)
        {
            return false;
        }
    }
    matched
}

pub(super) fn accept(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    r: &Reading,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let actor = engine.state.actors.get(speaker).ok_or(Error::Rule)?;
    if engine
        .state
        .actors
        .get(&engine.seed.player)
        .is_none_or(|p| p.location != actor.location)
    {
        return Err(Error::Rule);
    }
    if recipe.report_relay() {
        if let Some(result) =
            relay::checked(engine, speaker, audience, r, original, line, source, recipe)
        {
            return result;
        }
    }
    if recipe.covered_shift() && matches!(r.step.as_str(), "cover" | "recall") {
        if let Some(turn) = shift::read(
            engine, state, speaker, audience, r, original, line, source, recipe,
        ) {
            return turn;
        }
        if r.step == "cover" {
            return Err(Error::Rule);
        }
    }
    if r.step == "recall" {
        return recall(engine, speaker, audience, r, original, line, source, recipe);
    }
    let separate_roles = recipe.separate_work_roles();
    let (kind, title) = stage_meta(&r.step).ok_or(Error::Rule)?;
    let lower = normalized(line);
    let mut rec = if let Some(id) = r.source {
        let visible = engine
            .division_for(speaker, audience, separate_roles, recipe.spoken_delivery())
            .filter(|v| v.source == id)
            .ok_or(Error::Rule)?;
        // An uninformed witness may recall an old offer but cannot execute a
        // stale transition after its owner has already changed or completed it.
        if engine
            .division_history()
            .find(|(v, _)| v.origin == visible.origin)
            .is_none_or(|(v, _)| v.source != id)
        {
            return Err(Error::Rule);
        }
        if r.helper_task.is_some() || r.player_task.is_some() || r.recipient.is_some() {
            return Err(Error::Rule);
        }
        let is_helper = visible.helper == actor.name;
        match (r.step.as_str(), visible.step.as_str()) {
            ("accept" | "counter" | "decline", "counter") if is_helper => {}
            ("carry", "accept") if is_helper && visible.recipient_here => {}
            ("choose", "carry") if visible.recipient_here => {}
            ("perform", "accept") if is_helper && visible.recipient.is_none() => {}
            ("perform", "choose") if is_helper && visible.choice.as_deref() == Some("accept") => {}
            _ => return Err(Error::Rule),
        }
        visible
    } else {
        if !matches!(r.step.as_str(), "accept" | "counter" | "decline") {
            return Err(Error::Rule);
        }
        let job = |proposed: Option<&str>, player| {
            if separate_roles {
                task_span(original, proposed, player)
            } else {
                quoted_part(original, proposed)
            }
        };
        let helper = job(r.helper_task.as_deref(), false)?;
        let player = job(r.player_task.as_deref(), true)?;
        if helper.to_lowercase().contains(&player.to_lowercase())
            || player.to_lowercase().contains(&helper.to_lowercase())
        {
            return Err(Error::Rule);
        }
        let recipient = match r.recipient.as_deref().filter(|n| !n.is_empty()) {
            Some(name) => {
                let found = engine
                    .division_recipient(name, audience)
                    .ok_or(Error::Rule)?;
                if found.id.as_deref() == Some(speaker) {
                    return Err(Error::Rule);
                }
                let first = found.name.split_whitespace().next().ok_or(Error::Rule)?;
                let known = has_name(original, first)
                    || engine
                        .state
                        .claims
                        .iter()
                        .rev()
                        .filter(|c| {
                            c.speaker == engine.seed.player && audience.is_subset(&c.audience)
                        })
                        .take(4)
                        .any(|c| has_name(&c.text, first));
                if !known {
                    return Err(Error::Rule);
                }
                Some(found)
            }
            None => None,
        };
        WorkDivisionView {
            shift: None,
            relay: None,
            relay_intent: None,
            cover_line: None,
            source,
            origin: source,
            step: String::new(),
            speaker: actor.name.clone(),
            helper: actor.name.clone(),
            helper_task: helper,
            player_task: player,
            answer: String::new(),
            recipient: recipient.as_ref().map(|r| r.name.clone()),
            recipient_location: recipient
                .as_ref()
                .and_then(|r| engine.place_name_for_division(&r.place)),
            recipient_here: recipient.is_some_and(|r| r.place == actor.location),
            choice: None,
            condition: None,
        }
    };
    if separate_roles
        && matches!(r.step.as_str(), "accept" | "perform")
        && takes_players_part(line, &rec.player_task, &rec.helper_task)
    {
        return Err(Error::Rule);
    }
    if r.step != "choose" && r.choice.is_some() {
        return Err(Error::Rule);
    }
    let mut delivered_to = None;
    match r.step.as_str() {
        "accept" if !commits(line, separate_roles) => return Err(Error::Rule),
        "counter" if !challenge(&lower) => return Err(Error::Rule),
        "decline" if !refuses(&lower) => return Err(Error::Rule),
        "carry" | "choose" => {
            let recipient = engine
                .division_recipient(rec.recipient.as_deref().ok_or(Error::Rule)?, audience)
                .ok_or(Error::Rule)?;
            if recipient.place != actor.location {
                return Err(Error::Rule);
            }
            if let Some(id) = recipient.id.as_ref().filter(|id| !audience.contains(*id)) {
                if r.step != "carry"
                    || !recipe.spoken_delivery()
                    || !outward_cue(original)
                    || !public_question(line, &rec.helper_task, &recipient.name)
                    || Engine::recorded_player_motion(original, recipe).is_some()
                {
                    return Err(Error::Rule);
                }
                delivered_to = Some(id.clone());
                rec.player_task.clear();
                rec.condition = None;
                rec.helper_task = line.to_owned();
            }
            if r.step == "carry" {
                // Direct address is the act of asking. An intention to ask
                // or a helper announcing somebody else's choice cannot qualify.
                if !line.ends_with('?')
                    || [
                        "i'll ask",
                        "i will ask",
                        "i already asked",
                        "she wants",
                        "he wants",
                    ]
                    .iter()
                    .any(|s| lower.contains(s))
                {
                    return Err(Error::Rule);
                }
            } else {
                if let Some(id) = &recipient.id {
                    if id != speaker {
                        return Err(Error::Rule);
                    }
                } else if rec.helper != actor.name {
                    return Err(Error::Rule);
                }
                let choice = stance(line, &rec.answer, separate_roles);
                if r.choice.as_deref().is_some_and(|c| Some(c) != choice) {
                    return Err(Error::Rule);
                }
                rec.choice = choice.map(str::to_owned);
                rec.speaker = recipient.name;
            }
        }
        "perform"
            if line.ends_with('?')
                || ["i'll ", "i will ", "i might ", "would ", "if "]
                    .iter()
                    .any(|w| lower.contains(w)) =>
        {
            return Err(Error::Rule)
        }
        _ => {}
    }
    if r.step == "counter" {
        rec.condition = Some(line.into());
    }
    if r.step != "choose" {
        rec.speaker = actor.name.clone();
    }
    rec.source = source;
    rec.step = r.step.clone();
    rec.answer = line.into();
    let description = format!("{}: “{}”", rec.speaker, line);
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.delivered_to = delivered_to;
    turn.social_reply = true;
    turn.record(kind, title, &description, source, r.source);
    turn.effects.last_mut().ok_or(Error::Rule)?.division = Some(rec.clone());
    turn.reply = Some(line.into());
    let direction = state.direction.get_or_insert_with(Default::default);
    if r.honor_visit_terms && rec.step == "accept" && rec.recipient.is_none()
        && rec.condition.is_none() && shift::staying_at_current_place(engine, &actor.location, &rec.helper_task)
    {
        if let Some(partner) = direction.partners.get_mut(speaker).filter(|p|
            p.location == actor.location && matches!(p.role, direction::Role::Visiting | direction::Role::Companion)
        ) {
            // Remaining behind retires the older invitation. It does not constitute
            // starting a shift, performing the work, or witnessing the visitor's journey.
            partner.role = direction::Role::Stationary;
            partner.terms = rec.helper_task.clone();
            partner.source = source;
        }
    }
    direction.source = source;
    direction.decision = format!("{title}. {description}");
    direction.next = match rec.step.as_str() {
        "accept" if rec.recipient.is_some() => format!(
            "{} agreed to {}. {} still has a choice.",
            rec.helper,
            rec.helper_task,
            rec.recipient.as_deref().unwrap_or("The recipient")
        ),
        "accept" => format!(
            "{} agreed to {}. Your part: {}.",
            rec.helper, rec.helper_task, rec.player_task
        ),
        "carry" => format!(
            "{} has heard the question. Give them room to answer.",
            rec.recipient.as_deref().unwrap_or("The recipient")
        ),
        "choose" => format!("{} has answered. Decide how to respond.", rec.speaker),
        "counter" => format!("Decide whether {}'s terms work for you.", rec.helper),
        "decline" => format!("{} declined. How would you like to proceed?", rec.helper),
        _ => "Decide what you want to do next.".into(),
    };
    Ok(turn)
}
