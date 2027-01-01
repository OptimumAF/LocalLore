//! A scene partner can respond outside an authored solution. The inference
//! worker proposes a line and an act. Only an engine preview with the original
//! actor, audience and player wording can turn it into a candidate.
use super::*;
#[path = "creator_improv.rs"]
pub(super) mod improv;
use locallore::host::creator_voice::WayfindingScene;
use locallore::intent_guard::chooses_time_passage;
pub(super) use locallore::intent_guard::ends_with_elapsed_interval;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Act {
    Respond,
    Observe,
    Wait,
    Delegate,
    Withdraw,
    Finish,
}

/// A desired outcome followed by a tentative suggestion is not evidence
/// of custody. Keep the subject of the suggestion out of observed props.
pub(super) fn consider_method(
    scene: &WayfindingScene,
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let aim = WayfindingScene::stated_outcome(draft)?;
    let offer = draft
        .trim()
        .get(aim.len()..)?
        .trim_start_matches(['.', '!', ';', ' ', '\n']);
    if offer
        .strip_suffix('?')?
        .contains(['?', '.', '!', ';', '\n'])
    {
        return None;
    }
    let kind = super::division::ask_model(
        format!("Visitor says {}. Is the question suggesting a possible method for this goal (proposal), or asking for action now, checking facts, offering an agreement or describing something done (other)?", json!(draft)),
        "kind", &["proposal", "other"], 16, generate,
    )?;
    if kind != "proposal" {
        return None;
    }
    let anchors = super::named_parties::tokens(offer);
    let grounded = |line: &str| {
        let words = super::named_parties::tokens(line);
        anchors.iter().any(|x| {
            x.len() > 3
                && !matches!(
                    x.as_str(),
                    "would"
                        | "should"
                        | "could"
                        | "about"
                        | "have"
                        | "that"
                        | "with"
                        | "them"
                        | "give"
                )
                && words.contains(x)
        }) && !scene.assigns_self_as_other(line)
            && scene.unsupported_object(draft, line).is_none()
    };
    let prompt = format!("My goal: {aim} My suggestion: {offer} How could we try it without deciding for them? One helpful sentence starting with We could.");
    if let Some(line) = super::free_voice::spoken_reply(&scene.speaker, draft, prompt, generate) {
        let lower = line.to_lowercase();
        if lower.starts_with("we could ")
            && !lower.trim_end_matches('.').contains(['.', '!', '?', ';'])
            && !super::named_parties::tokens(&line).iter().any(|w| {
                matches!(
                    w.as_str(),
                    "already"
                        | "has"
                        | "had"
                        | "got"
                        | "gave"
                        | "did"
                        | "will"
                        | "was"
                        | "chose"
                        | "took"
                )
            })
            && grounded(&line)
        {
            return Some(line);
        }
    }
    super::free_voice::follow(&scene.speaker, &scene.disposition, draft,
        "The idea is still open. Ask about one practical detail of trying it, naming what was proposed. Nobody has acted yet.",
        generate).filter(|q| grounded(q))
}

impl Act {
    fn effect(self) -> &'static str {
        match self {
            Self::Respond => "Scene conversation",
            Self::Observe => "Shared observation",
            Self::Wait => "Time passed",
            Self::Delegate => "Responsibility offered",
            Self::Withdraw => "Stepped away",
            Self::Finish => "Episode concluded",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Respond => "Continue the conversation",
            Self::Observe => "Try this observation",
            Self::Wait => "Let time pass",
            Self::Delegate => "Offer to hand over this job",
            Self::Withdraw => "Step away from this job",
            Self::Finish => "End this episode here",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    act: Act,
    detail: String,
    purpose: String,
}

pub(super) struct SceneReading {
    act: Act,
    has_detail: bool,
    performed: bool,
    has_purpose: bool,
    confirm_purpose: bool,
    answers_question: bool,
    candidate: Option<CreatorActionCandidate>,
}

impl SceneReading {
    pub fn includes_placement(&self, draft: &str) -> bool {
        self.act == Act::Observe
            && self.has_purpose
            && self.has_detail
            && placed_before_goal(draft).is_some()
    }

    pub fn is_demonstration(&self) -> bool {
        self.performed && self.act == Act::Observe && !self.has_purpose
    }

    pub fn answers_question(&self) -> bool {
        self.answers_question && self.candidate.is_some() && self.act == Act::Respond
    }

    pub fn changes_course(&self) -> bool {
        self.has_detail
            || self.performed
            || self.has_purpose
            || matches!(
                self.act,
                Act::Wait | Act::Delegate | Act::Withdraw | Act::Finish
            )
    }
    pub fn accepted(self, profile: &str) -> CreatorInterpretation {
        let Some(candidate) = self.candidate else {
            return CreatorInterpretation::Clarification {
                candidates: Vec::new(),
                model_profile: Some(profile.into()),
            };
        };
        if self.confirm_purpose
            || matches!(
                self.act,
                Act::Wait | Act::Delegate | Act::Withdraw | Act::Finish
            )
        {
            CreatorInterpretation::Clarification {
                candidates: vec![candidate],
                model_profile: Some(profile.into()),
            }
        } else {
            CreatorInterpretation::LocalModel {
                candidate,
                model_profile: profile.into(),
            }
        }
    }
}

fn quotes_from<'a>(draft: &'a str, proposed: &str, limit: usize) -> &'a str {
    let phrase = proposed
        .trim()
        .trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace());
    if phrase.is_empty() || phrase.len() > limit {
        return "";
    }
    draft
        .to_ascii_lowercase()
        .find(&phrase.to_ascii_lowercase())
        .and_then(|start| draft.get(start..start + phrase.len()))
        .unwrap_or("")
}

fn basis(scene: &WayfindingScene) -> Vec<String> {
    // The host constructs this view for the current speaker and listeners only.
    let extras = serde_json::to_value(scene)
        .ok()
        .and_then(|v| v.get("open_threads").cloned())
        .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
        .unwrap_or_default();
    extras
        .iter()
        .chain(scene.evidence.iter())
        .chain(scene.recent.iter().rev())
        .take(9)
        .map(|line| line.chars().take(120).collect())
        .collect()
}

// Offer only phrases present in the player's own utterance as incidental
// objects. Whether the detail matters is a model decision. Permission or
// capability is not conferred by mentioning something.
pub(super) fn detail_phrases(draft: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut noun: Vec<&str> = Vec::new();
    let mut reading = false;
    for word in draft.split_whitespace().chain(std::iter::once(".")) {
        let clean = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
        let low = clean.to_ascii_lowercase();
        let article = matches!(low.as_str(), "a" | "an" | "the" | "my" | "this" | "that");
        let stop = article
            || clean.is_empty()
            || matches!(
                low.as_str(),
                "at" | "in"
                    | "on"
                    | "of"
                    | "near"
                    | "by"
                    | "along"
                    | "against"
                    | "into"
                    | "from"
                    | "for"
                    | "with"
                    | "to"
                    | "under"
                    | "is"
                    | "was"
                    | "can"
                    | "could"
                    | "while"
                    | "before"
                    | "then"
                    | "and"
                    | "but"
                    | "or"
                    | "as"
                    | "has"
                    | "would"
                    | "until"
                    | "who"
                    | "when"
                    | "what"
                    | "so"
                    | "i"
                    | "you"
                    | "it"
                    | "they"
                    | "we"
            );
        if reading && !stop {
            noun.push(clean);
        }
        if stop || word != clean || noun.len() >= 4 {
            if !noun.is_empty() {
                let phrase = noun.join(" ");
                if out.len() < 12 && !out.contains(&phrase) {
                    out.push(phrase);
                }
                noun.clear();
            }
            reading = article;
        }
    }
    out
}

// When a character claims to see a relative position, check the relation,
// not just whether both objects exist. A known table is not evidence that a
// swatch was put below it.
fn supported_visible_position(line: &str, scene: &WayfindingScene, draft: &str) -> bool {
    fn relations(text: &str) -> Vec<(String, &'static str, String)> {
        let words = text
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .filter(|word| {
                !matches!(
                    word.as_str(),
                    "the" | "a" | "an" | "its" | "is" | "was" | "are" | "were"
                )
            })
            .collect::<Vec<_>>();
        words
            .windows(3)
            .filter_map(|part| {
                let relation = match part[1].as_str() {
                    "below" | "beneath" | "under" => "below",
                    "above" | "overhead" => "above",
                    "behind" => "behind",
                    "inside" => "inside",
                    "in" if matches!(part[2].as_str(), "front" | "back" | "corner" | "middle") => {
                        "in"
                    }
                    _ => return None,
                };
                Some((part[0].clone(), relation, part[2].clone()))
            })
            .collect()
    }
    let claims = line
        .split_inclusive(['.', '!', '?'])
        .filter(|sentence| {
            let lower = sentence.trim().to_lowercase();
            [
                "i see ",
                "i can see ",
                "i saw ",
                "i notice ",
                "i can make out ",
            ]
            .iter()
            .any(|lead| lower.starts_with(lead))
                && !lower.ends_with('?')
        })
        .flat_map(relations)
        .collect::<Vec<_>>();
    if claims.is_empty() {
        return true;
    }
    let supported = scene
        .evidence
        .iter()
        .chain(scene.current_place.iter())
        .chain(scene.opening_evidence.iter())
        .flat_map(|fact| opening_question::opening_sentences(fact).flat_map(relations))
        .chain(
            draft
                .split_inclusive(['.', '!', '?', '\n'])
                .filter(|sentence| {
                    let lower = sentence.trim().to_lowercase();
                    !lower.ends_with('?')
                        && ["i set ", "i place ", "i put ", "i lay ", "i move "]
                            .iter()
                            .any(|lead| lower.starts_with(lead))
                })
                .flat_map(relations),
        )
        .collect::<Vec<_>>();
    claims.iter().all(|claim| supported.contains(claim))
}

fn broken_word(line: &str, scene: &WayfindingScene, draft: &str, seed: Option<&str>) -> bool {
    // A grammar can finish an overlong word with a stray token
    // in another script. Use the existing retry, keeping genuine
    // mixed-language words supplied in the scene.
    line.split(|c: char| !c.is_alphabetic()).any(|word| {
        word.bytes().any(|b| b.is_ascii_alphabetic())
            && word.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
            && !draft.contains(word)
            && !seed.is_some_and(|s| s.contains(word))
            && !scene.own_persona.contains(word)
    })
}

fn spoken_line(raw: &str, draft: &str, scene: &WayfindingScene) -> Option<String> {
    spoken_line_in_context(raw, draft, scene, draft)
}

fn spoken_line_in_context(
    raw: &str,
    draft: &str,
    scene: &WayfindingScene,
    shared: &str,
) -> Option<String> {
    let reply: Value = serde_json::from_str(raw).ok()?;
    let line = reply
        .get("reply")?
        .as_str()?
        .trim()
        .trim_matches(|c: char| matches!(c, '“' | '”' | '"'))
        .trim();
    let lower = line.to_lowercase();
    let content = lower.trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace());
    let speaker = scene.speaker.as_str();
    let name = speaker
        .split_whitespace()
        .next()
        .unwrap_or(speaker)
        .to_lowercase();
    if line.split_whitespace().count() < 4
        || broken_word(line, scene, draft, None)
        || line.len() > 270
        || spoken_question::narrates_own_mind(line, speaker)
        || !spoken_question::displayable_speech(line, &scene.own_persona)
        || line.chars().any(char::is_control)
        || draft.to_lowercase().contains(content)
        || spoken_question::echoes_player(draft, line)
        || [
            "the player",
            "the speaker",
            "the volunteer",
            "responds with",
            "speaks directly",
            "specific shape",
            "as an ai",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
        || (lower.contains("the visitor") && !shared.to_lowercase().contains("the visitor"))
        || lower.starts_with(&format!("{name} "))
        || lower.starts_with(&format!("{name}:"))
    {
        return None;
    }
    Some(line.to_owned())
}

pub(super) fn commitment(line: &str, choice: &str) -> bool {
    let lower = line.to_lowercase().replace('’', "'");
    let clean = lower.trim_start_matches(|c: char| !c.is_alphanumeric());
    let words = clean.split_whitespace().count();
    if words < 4 || clean.ends_with('?') {
        return false;
    }
    let marks: &[&str] = match choice {
        "accept" => &[
            "i will ",
            "i'll ",
            "i can take ",
            "i can keep ",
            "i can handle ",
            "i can run ",
            "i agree to ",
            "i'm taking ",
            "i am taking ",
            "i'll handle ",
            "leave it with me",
        ],
        "decline" => &[
            "i cannot ",
            "i can't ",
            "i will not ",
            "i won't ",
            "i refuse ",
            "i'm unable ",
            "i have to decline ",
        ],
        "continue" => &[
            "i will ",
            "i'll ",
            "i am ",
            "i'm ",
            "i kept ",
            "i have ",
            "i've ",
            "i made ",
            "i took ",
            "i handled ",
            "i ran ",
            "i am still ",
        ],
        _ => return false,
    };
    marks.iter().any(|marker| clean.contains(marker))
        && (choice != "accept"
            || ![
                "i will not",
                "i won't",
                "i can't",
                "i cannot",
                "i'll try",
                "i'll see",
            ]
            .iter()
            .any(|m| clean.contains(m)))
}

fn retained_by_player(draft: &str, line: &str) -> bool {
    let lower = draft.to_lowercase().replace('’', "'");
    let Some((offer, retained)) = [" while i ", " and i'll ", ". i can ", " and i can "]
        .iter()
        .find_map(|p| lower.split_once(p))
    else {
        return false;
    };
    let spoken = line.to_lowercase();
    let relates = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|s| {
                s.len() >= 4
                    && !matches!(
                        *s,
                        "would"
                            | "could"
                            | "please"
                            | "while"
                            | "your"
                            | "this"
                            | "from"
                            | "have"
                            | "leave"
                            | "hands"
                            | "will"
                            | "take"
                    )
            })
            .any(|s| spoken.contains(s))
    };
    relates(retained) && !relates(offer)
}

const PURPOSE_PREFIXES: &[&str] = &[
    "i'd sooner ",
    "i’d sooner ",
    "i would sooner ",
    "i'd rather ",
    "i’d rather ",
    "i would rather ",
    "my aim is to ",
    "my goal is to ",
    "my priority is ",
    "i want to ",
    "i'd like to ",
    "i’d like to ",
];

fn action_clause(draft: &str) -> &str {
    let full = draft.trim().trim_end_matches(['.', '!']);
    // A short exclamation may precede a performed action. Keep the
    // full turn for intent and narration. Never trim a second actor,
    // conditions, or a separate plan into an action.
    full.split_once(['.', '!'])
        .filter(|(prefix, _)| {
            let words = prefix.split_whitespace();
            let short = words.clone().count() == 2;
            words.clone().count() <= 3
                && !prefix.contains(['?', ';', '"', '“', '”'])
                && !words.clone().any(|word| {
                    matches!(
                        word.to_ascii_lowercase().as_str(),
                        "we" | "if" | "unless" | "you" | "they" | "he" | "she"
                    )
                })
                && (short || !words.clone().any(|word| word.eq_ignore_ascii_case("i")))
        })
        .map_or(full, |(_, rest)| rest.trim())
}

// A second reading can distinguish the deed in front of the speaker
// from a longer-term change of plan. It can only remove an inferred
// objective. The engine still owns the effects and the original text.
pub(super) fn present_action(
    draft: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let sentence = action_clause(draft);
    let (actor, action) = sentence.split_once(char::is_whitespace)?;
    if !matches!(actor.to_ascii_lowercase().as_str(), "i" | "i'm" | "i’m")
        || sentence.contains(['?', '.', '!', ';', '"', '“', '”', '\n'])
        || action.split_whitespace().any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "could"
                    | "might"
                    | "would"
                    | "will"
                    | "want"
                    | "plan"
                    | "intend"
                    | "need"
                    | "if"
                    | "unless"
                    | "don't"
                    | "don’t"
                    | "never"
                    | "not"
                    | "you"
                    | "your"
            )
        })
    {
        return None;
    }
    let prompt = format!("Choose the meaning of this line in a story. Is the writer describing their physical action at this moment (doing), choosing a continuing objective (goal), or thinking about an option (idea)? {}", json!(draft));
    let raw = generate(Generation {
        role: Role::Director,
        prompt,
        schema: Some(
            json!({"type":"object","properties":{"answer":{"enum":["doing","goal","idea"]}},
            "required":["answer"],"additionalProperties":false}),
        ),
        max_tokens: 40,
    })
    .ok()?;
    if serde_json::from_str::<Value>(&raw).ok()?["answer"] != "doing" {
        return None;
    }
    Some(
        action
            .split_whitespace()
            .map(|w| match w {
                "I" | "i" | "me" => "you",
                "my" => "your",
                "myself" => "yourself",
                other => other,
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn personal_purpose(draft: &str) -> Option<&str> {
    let text = draft.to_ascii_lowercase();
    for &prefix in PURPOSE_PREFIXES {
        if let Some(start) = text.rfind(prefix) {
            let rest = draft[start + prefix.len()..].trim();
            let clause = rest.split(['.', '?', '!', '\n']).next()?.trim();
            if !clause.is_empty() && clause.len() <= 160 {
                return Some(clause);
            }
        }
    }
    None
}

fn detail_slate(scene: &WayfindingScene, draft: &str, shared: &[String]) -> Vec<String> {
    // Incidental details describe the scene, not words in quoted dialogue.
    // Keep the action either side of the quotation, even across punctuation.
    let mut end_quote = None;
    let unquoted = draft
        .chars()
        .map(|c| {
            if end_quote == Some(c) {
                end_quote = None;
                return ' ';
            }
            if end_quote.is_some() {
                return ' ';
            }
            end_quote = match c {
                '“' => Some('”'),
                '‘' => Some('’'),
                '"' => Some('"'),
                _ => None,
            };
            if end_quote.is_some() {
                ' '
            } else {
                c
            }
        })
        .collect::<String>();
    let draft = unquoted.as_str();
    // An article in a condition or a question is not a newly placed prop.
    // Preserve a performed clause in mixed action-and-speech turns.
    let mut phrases = vec![String::new()];
    for sentence in draft.split_inclusive(['.', '!', '?', ';', '\n']) {
        for clause in sentence.split([',', ':']) {
            let clause = clause.trim();
            let lower = clause.to_ascii_lowercase();
            let aside = [
                "before ", "after ", "while ", "until ", "unless ", "if ", "when ",
            ]
            .iter()
            .any(|p| lower.starts_with(p));
            let question = sentence.trim_end().ends_with('?');
            let asserted = [
                "i ",
                "we ",
                "there is ",
                "there's ",
                "there are ",
                "here is ",
                "here's ",
            ]
            .iter()
            .any(|p| lower.starts_with(p));
            if aside || question && !asserted {
                continue;
            }
            let end = [
                " so ",
                " where ",
                " while ",
                " before ",
                " until ",
                " and what ",
                " and how ",
                " and why ",
                " and which ",
                " and can ",
                " without ",
            ]
            .iter()
            .filter_map(|delimiter| lower.find(delimiter))
            .min()
            .unwrap_or(clause.len());
            // Plans and preferences describe future work. Preserve anything
            // actually placed before the intention in the same clause.
            let end = PURPOSE_PREFIXES
                .iter()
                .copied()
                .chain([
                    "i intend to ",
                    "i plan to ",
                    "i hope to ",
                    "i will ",
                    "i’ll ",
                    "i'll ",
                    "we plan to ",
                    "we want to ",
                    "we will ",
                ])
                .filter_map(|prefix| lower[..end].find(prefix))
                .filter(|&at| at == 0 || lower[..at].ends_with(char::is_whitespace))
                .min()
                .unwrap_or(end);
            for phrase in detail_phrases(&clause[..end]) {
                if !phrase.is_empty()
                    && !phrases.contains(&phrase)
                    && !matches!(
                        phrase.to_ascii_lowercase().as_str(),
                        "thumb"
                            | "thumbs"
                            | "finger"
                            | "fingers"
                            | "palm"
                            | "hand"
                            | "hands"
                            | "eyes"
                            | "chin"
                            | "head"
                    )
                {
                    phrases.push(phrase);
                }
            }
        }
    }
    let introduced = shared
        .iter()
        .filter_map(|s| s.strip_prefix("Introduced in the scene: "))
        .filter_map(|s| s.split('·').next())
        .map(|s| s.trim().to_lowercase())
        .collect::<Vec<_>>();
    let direct = phrases
        .iter()
        .skip(1)
        .filter(|p| introduced.iter().any(|name| name.eq_ignore_ascii_case(p)))
        .cloned()
        .collect::<Vec<_>>();
    if !direct.is_empty() {
        phrases = direct;
        phrases.push(String::new());
    } else {
        phrases.retain(|p| p.is_empty() || !scene.has_established_detail(p));
        let input = draft.to_lowercase();
        let introduced_with_article = |term: &String| {
            let phrase = term.to_lowercase();
            ["a ", "an "]
                .iter()
                .any(|article| input.contains(&format!("{article}{phrase}")))
        };
        if phrases
            .iter()
            .filter(|term| !term.is_empty())
            .any(introduced_with_article)
        {
            phrases.retain(|phrase| phrase.is_empty() || introduced_with_article(phrase));
        }
    }
    phrases
}

pub(super) fn player_offers_view(scene: &WayfindingScene, draft: &str) -> bool {
    let text = draft.trim().trim_end_matches(['.', '!']).to_lowercase();
    if text.contains(['?', '.', '!', ';', '\n', '"', '“', '”']) {
        return false;
    }
    let Some((deed, purpose)) = [" so ", " where "]
        .iter()
        .find_map(|delimiter| text.split_once(delimiter))
    else {
        return false;
    };
    let mut words = deed.split_whitespace();
    if words.next() != Some("i")
        || !words.next().is_some_and(|word| {
            matches!(
                word,
                "raise" | "lift" | "hold" | "turn" | "tilt" | "show" | "bring"
            )
        })
    {
        return false;
    }
    let speaker = scene.speaker.to_lowercase();
    [
        "you",
        speaker.as_str(),
        speaker.split_whitespace().next().unwrap_or(""),
    ]
    .iter()
    .filter(|name| !name.is_empty())
    .any(|name| {
        purpose.strip_prefix(name).is_some_and(|rest| {
            [" can see ", " can inspect ", " can look ", " can make out "]
                .iter()
                .any(|clause| rest.starts_with(clause))
        })
    })
}

fn directed_act(act: Act, draft: &str, detail: &str, purpose: Option<&str>) -> Act {
    let lower = draft.to_lowercase();
    let mentions = |parts: &[&str]| parts.iter().any(|p| lower.contains(p));
    // A suggested handover to an absent third party doesn't commit the addressed
    // person. Waiting by somebody else does not advance the episode clock.
    let reserved = mentions(&[
        "what if",
        "suppose",
        "don't ",
        "don’t ",
        "not going to",
        "not ready to",
    ]);
    if !reserved
        && mentions(&[
            "in your hands",
            "over to you",
            "yours to run",
            "all yours to",
            "take it from here",
            "take over for me",
            "take the lead",
            "hand this on to you",
            "hand this over to you",
        ])
    {
        return Act::Delegate;
    }
    let unsupported = match act {
        Act::Delegate => {
            !mentions(&[
                "you take",
                "you handle",
                "you do",
                "you manage",
                "you carry",
                "you finish",
                "you continue",
                "to you",
                "your hands",
                "your turn",
                "you could",
                "for me",
                "over for",
                "in charge",
                "up to you",
                "your call",
                "you're taking",
                "you’re taking",
                "be yours",
                "all yours",
                "would you",
                "could you",
                "can you",
            ]) || (purpose.is_some()
                && !mentions(&[
                    "you take",
                    "to you",
                    "your hands",
                    "your turn",
                    "would you",
                    "could you",
                    "can you",
                    "over for",
                    "for me",
                ]))
        }
        Act::Wait => !chooses_time_passage(draft),
        _ => false,
    };
    if unsupported {
        if detail.is_empty() {
            Act::Respond
        } else {
            Act::Observe
        }
    } else {
        act
    }
}

fn undertaking(
    act: Act,
    shared: &[String],
    draft: &str,
    line: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, String)> {
    let accepted = shared
        .iter()
        .find(|s| s.contains("Your accepted responsibility:"));
    let options = match act {
        Act::Delegate => vec!["accept", "decline", "unresolved"],
        Act::Wait | Act::Withdraw if accepted.is_some() => vec!["continue", "unresolved"],
        _ => return None,
    };
    let prompt=format!("Read the character’s ACTUAL answer. Did they personally agree to take the job, decline it, or carry on a responsibility they already accepted? A counteroffer or question is unresolved. Player: {}. Prior accepted responsibility: {}. Character's words: {}. Quote the exact first-person commitment from their answer. If it does not commit the speaker to the offered job, choose unresolved and leave quote empty.",json!(draft),json!(accepted),json!(line));
    let mut quotes = vec![""];
    quotes.extend(
        line.split_inclusive(['.', '?', '!'])
            .map(str::trim)
            .filter(|sentence| {
                options.iter().any(|choice| commitment(sentence, choice))
                    && !retained_by_player(draft, sentence)
            }),
    );
    if quotes.len() == 1 {
        return None;
    }
    let schema = json!({"type":"object","properties":{"decision":{"enum":options},
        "quote":{"enum":quotes}},"additionalProperties":false,"required":["decision","quote"]});
    let raw = generate(Generation {
        role: Role::Director,
        prompt,
        schema: Some(schema),
        max_tokens: 85,
    })
    .ok()?;
    let decision: Value = serde_json::from_str(&raw).ok()?;
    let choice = decision.get("decision")?.as_str()?;
    let quote = decision.get("quote")?.as_str()?.trim();
    (options.contains(&choice)
        && choice != "unresolved"
        && !quote.is_empty()
        && line.to_lowercase().contains(&quote.to_lowercase())
        && commitment(quote, choice)
        && !retained_by_player(draft, quote))
    .then(|| (choice.to_owned(), quote.to_owned()))
}

fn spoken_limit(draft: &str, reply: &str) -> bool {
    let reply = reply.to_lowercase();
    let words: Vec<_> = reply.split(|c: char| !c.is_alphanumeric()).collect();
    draft
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| match w {
            "one" | "single" | "once" | "1" => words
                .iter()
                .any(|w| matches!(*w, "one" | "single" | "once" | "1")),
            "two" | "twice" | "2" => words.iter().any(|w| matches!(*w, "two" | "twice" | "2")),
            "tonight" | "today" | "hour" | "minute" | "shift" | "afternoon" | "morning"
            | "before" | "until" | "through" => words.contains(&w),
            _ => w.parse::<u32>().is_ok() && words.contains(&w),
        })
}

/// A short counteroffer may omit the task entirely. Reattach only a
/// speaker/audience-checked offer from this branch. The qualifier is speech,
/// not an attempt to transfer a physical item.
pub(super) fn scoped_offer(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl FnOnce(&str, &str, &str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let (source, offer, previous) = scene.open_offer.as_ref()?;
    let tokens: Vec<_> = draft
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect();
    let first = tokens.first()?.as_str();
    let limit = tokens.iter().any(|w| {
        matches!(
            w.as_str(),
            "one"
                | "two"
                | "single"
                | "only"
                | "just"
                | "until"
                | "through"
                | "before"
                | "tonight"
                | "today"
                | "once"
                | "hour"
                | "minute"
        ) || w.parse::<u32>().is_ok()
    });
    let scope_clause = matches!(
        first,
        "for" | "only" | "just" | "until" | "through" | "before" | "even" | "one" | "two" | "once"
    ) || draft.contains('?')
        && tokens.iter().any(|w| {
            matches!(
                w.as_str(),
                "limit" | "cover" | "take" | "handle" | "keep" | "instead"
            )
        });
    if !limit || !scope_clause || tokens.len() > 45 {
        return None;
    }
    let choices = json!({"type":"object","properties":{"choice":{"enum":["accept","decline","counter"]}},"required":["choice"],"additionalProperties":false});
    let decision_prompt=format!("You are {} deciding whether to take a job. Your motive: {}. The outstanding job: {}. Your earlier answer: {}. The player now proposes a limit: {}. Choose accept if the smaller job suits you, decline if not, or counter to propose different terms.",scene.speaker,json!(scene.disposition),json!(offer),json!(previous),json!(draft));
    let answer = generate(Generation {
        role: Role::Director,
        prompt: decision_prompt,
        schema: Some(choices),
        max_tokens: 12,
    })
    .ok()?;
    let decision: Value = serde_json::from_str(&answer).ok()?;
    let choice = decision["choice"].as_str()?;
    if !matches!(choice, "accept" | "decline" | "counter") {
        return None;
    }
    let schema = json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":145}},"required":["reply"]});
    let prompt=format!("You are {} at {}. The people here know {}. Your offered job: {}. The player's revised limit: {}. You have decided to {} this smaller commitment. Answer in your own words, one concise spoken line addressed to the player. Name what you will or won't do, including the scope. Do not ask who has the item. Do not repeat the question. Use I will for a commitment or I cannot for a refusal.",scene.speaker,scene.here,json!(scene.evidence.first()),json!(offer),json!(draft),choice);
    let boundary = draft.split(['.', '?', '!', ',']).next()?.trim();
    let mut line = None;
    for attempt in 0..2 {
        let request = if attempt == 0 {
            prompt.clone()
        } else if boundary.split_whitespace().count() <= 7 {
            format!("Write {}'s part in this conversation at {}. The player offered this work: {}. You answered: {}. Player: {}. {}: {}, I ... Finish that sentence by saying what specific part of the work you will take, decline, or leave for the player. Include the opening phrase in your spoken reply. No stage directions.",scene.speaker,scene.here,offer,previous,draft,scene.speaker,boundary)
        } else {
            format!("The player revised an offer: {}. You are {}. Earlier you said {} about taking on {}. Name the work and limit you would accept. If you can only accept part, ask if the player will cover the rest.",draft,scene.speaker,previous,offer)
        };
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: request,
            schema: Some(schema.clone()),
            max_tokens: 68,
        })
        .ok()?;
        let Some(answer) = spoken_line(&raw, draft, scene) else {
            continue;
        };
        let answer = answer.replace("**", "");
        if !previous.to_lowercase().contains(&answer.to_lowercase()) {
            let complete = choice != "accept" || spoken_limit(draft, &answer);
            line = Some(answer);
            if complete {
                break;
            }
        }
    }
    let line = line?;
    let mut wire = json!({"act":"delegate","original":draft,"line":line,"detail":"","purpose":"","basis":previous,"followup_to":source});
    // The actor's chosen answer is a proposal. First-person evidence in their
    // actual reply is still mandatory before the engine can assign the job.
    if choice == "decline" || (choice == "accept" && spoken_limit(draft, &line)) {
        if let Some(quote) = line
            .split_inclusive(['.', '!', '?'])
            .map(str::trim)
            .find(|q| commitment(q, choice) && !retained_by_player(draft, q))
        {
            wire["undertaking"] = json!(choice);
            wire["undertaking_basis"] = json!(quote);
        }
    }
    let label = "Negotiate the scope of the offer";
    let text = format!("Open scene: {wire}");
    if !matches!(
        preview(&text, draft, label, profile).as_deref(),
        Some("Responsibility offered" | "Terms still open")
    ) {
        return None;
    }
    Some(CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate {
            label: label.into(),
            text,
        },
        model_profile: profile.into(),
    })
}

// The subject of a short feasibility question can be the action in the
// preceding exchange. Keep this model context inside the shared audience.
pub(super) fn discuss_constraint(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['.', ';', '?', '\n', '!', '"', '“']) {
        return None;
    }
    let words = question.to_lowercase();
    let words = words
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let joint = words
        .windows(2)
        .position(|p| matches!(p, ["can" | "could" | "would" | "should", "we" | "i"]))?;
    let action = &words[joint + 2..];
    let reference = action
        .iter()
        .position(|w| matches!(*w, "that" | "it" | "this"))?;
    let limits = &action[reference + 1..];
    if !matches!(
        limits.first(),
        Some(&"with" | &"without" | &"while" | &"using" | &"by" | &"if")
    ) || limits.len() < 2
    {
        return None;
    }
    let previous = scene.shared_previous_reply.as_deref()?;
    let context = scene.shared_cue_context.first()?;
    let schema = json!({"type":"object","additionalProperties":false,
        "properties":{"reply":{"type":"string","maxLength":180}},"required":["reply"]});
    let movement = scene.last_shared_movement.as_deref();
    for pass in 0..2 {
        let prompt = if pass == 0 && movement.is_some() {
            format!("Last time {}. Your friend asks {} about doing this. Suggest a way to adapt the motion. Give one short suggestion in direct speech using the constraints. No need for new objects.",json!(movement),json!(draft))
        } else if pass == 0 || movement.is_some() {
            format!("You are {} at {}. I said {}. Your answer was {}. Recent shared action if relevant: {}. Now I ask {}. Can we make that work under this constraint? Give a concrete suggestion or a reason it is difficult. No action has been taken. One short line of dialogue.",
                scene.speaker,scene.here,json!(context),json!(previous),json!(movement),json!(draft))
        } else {
            format!("You said {}. My question: {} Suggest a specific way to adapt that action under this constraint. Give one first-person sentence about the method.",json!(previous),draft)
        };
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(schema.clone()),
            max_tokens: 78,
        })
        .ok()?;
        let Some(line) = spoken_line(&raw, draft, scene) else {
            continue;
        };
        if scene.assigns_self_as_other(&line) || scene.unsupported_object(draft, &line).is_some() {
            continue;
        }
        let wire = json!({"act":"respond","line":line,"original":draft});
        return Some(format!("Open scene: {wire}"));
    }
    None
}

/// A reported plan followed by a question about relaying it is still talk.
/// Keep any actual offer, performance, or public delivery a separate turn.
pub(super) fn discuss_reported_plan(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let (report, question) = draft.split_once(['.', ';', '\n'])?;
    if report.contains(['"', '“', '”', ',']) || !super::wayfinding::only_questions(question) {
        return None;
    }
    let report = report.to_lowercase();
    let words = report.split_whitespace().collect::<Vec<_>>();
    let reports_commitment = words
        .windows(2)
        .enumerate()
        .skip(1)
        .take(4)
        .any(|(index, pair)| {
            let subject = &words[..index];
            if subject.iter().any(|word| {
                matches!(
                    *word,
                    "i" | "we" | "and" | "then" | "if" | "before" | "after"
                )
            }) {
                return false;
            }
            matches!(
                pair[0],
                "agreed" | "offered" | "volunteered" | "promised" | "planned"
            ) && pair[1] == "to"
        });
    let question = question.trim_start().to_lowercase();
    let asks_to_relay = [
        "can we ",
        "could we ",
        "should we ",
        "may we ",
        "can i ",
        "could i ",
        "should i ",
    ]
    .iter()
    .find_map(|prefix| question.strip_prefix(prefix))
    .is_some_and(|rest| {
        [
            "tell ", "explain ", "report ", "mention ", "update ", "let ",
        ]
        .iter()
        .any(|verb| rest.starts_with(verb))
    });
    if !reports_commitment || !asks_to_relay {
        return None;
    }
    let options = [
        "We can explain what was agreed to. I’d check the result before saying the work is done.",
        "I’d tell them why we’re waiting and say what we still have to find out.",
        "I’d check with the person who offered first. Then we can tell them what we actually know.",
    ];
    let raw = generate(Generation {
        role: Role::Narrator, max_tokens: 85,
        prompt: format!("You are {} at {}. Your priority: {}. The player reports a plan and asks whether to share it: {}. Pick the advice that fits. A reported plan establishes neither completed work nor a public announcement.",
            scene.speaker, scene.here, json!(scene.disposition), json!(draft)),
        schema: Some(json!({"type":"object","properties":{"reply":{"enum":options}},
            "required":["reply"],"additionalProperties":false})),
    }).ok()?;
    let response: Value = serde_json::from_str(&raw).ok()?;
    let line = options
        .into_iter()
        .find(|line| response["reply"].as_str() == Some(*line))?;
    let wire = json!({"act":"respond","line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Discuss what to tell them"))
}

/// A proposal about someone else's choice is not that person's reply.
/// Answer the live request without granting a duty or speaking for them.
pub(super) fn consider_request(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (context, request) = super::division::separate_request(draft)?;
    let words = named_parties::tokens(request);
    if !words.iter().any(|w| matches!(w.as_str(), "if" | "whether"))
        || named_parties::tokens(context)
            .iter()
            .any(|w| matches!(w.as_str(), "unless" | "if" | "suppose" | "imagine"))
    {
        return None;
    }
    let prompt = format!("You are {}. {}. A visitor explains the change: {}. They want your decision: would you {}? Answer this last question with your own preference and one reason. Name the subject of their request. Leave other people's answers open. One short sentence in first person.",scene.speaker,scene.own_persona,json!(context),request);
    let retry = format!("You are {}. Visitor: {}. What would you prefer about the proposal to {}? Start with your view, explain why. Nobody has acted yet. Speak directly to the visitor.",scene.speaker,json!(draft),request);
    let focused = format!("You are {}. Would you {request}? Give your opinion in the first person. Explain your reason in fewer than twenty words. No promises.", scene.speaker);
    for prompt in [prompt, focused, retry] {
        let Some(line) =
            super::free_voice::spoken_reply(&scene.speaker, draft, prompt, &mut generate)
        else {
            continue;
        };
        let spoken = named_parties::tokens(&line);
        if !scene.assigns_self_as_other(&line)
            && !commitment(&line, "accept")
            && scene.unsupported_object(draft, &line).is_none()
            && !spoken_question::echoes_player(draft, &line)
            && words.iter().any(|w| w.len() >= 4 && spoken.contains(w))
            && !changes_owner(&words, &spoken)
        {
            return Some(format!(
                "Open scene: {}",
                json!({"act":"respond","original":draft,"line":line})
            ));
        }
    }
    None
}

// Asking to talk, even with a following preference, does not perform an
// observation. Leave actions and less explicit wording to ordinary planning.
/// Keep an exploratory question in speech. No prop, goal, permission
/// or undertaking may be attached to the model's answer here.
pub(super) fn discuss_terms(
    scene: &WayfindingScene,
    draft: &str,
    initial: bool,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['.', '?', '!', ';', '\n']) {
        return None;
    }
    let who = question.to_lowercase().starts_with("who ");
    let prompts = if initial {
        let lower = question.to_lowercase();
        if !lower.split_whitespace().any(|word| word == "if") {
            return None;
        }
        let (premise, request) = draft
            .trim()
            .split_once(',')
            .filter(|(part, _)| {
                part.get(..5)
                    .is_some_and(|p| p.eq_ignore_ascii_case("if i "))
            })
            .map(|(part, rest)| {
                (
                    format!("The visitor proposes to {}. ", part[5..].trim()),
                    rest.trim(),
                )
            })
            .unwrap_or((String::new(), draft));
        [
            format!("You are {}. {}. {premise}They ask: {}. Say whether you would be willing to try this and why. One brief answer, as a suggestion. Keep the choice open for everyone.",scene.speaker,scene.own_persona.trim_end_matches('.'),json!(request)),
            format!("You are {}. {}. Answer in character. Visitor: {}. Say what you would prefer and why in one sentence. Keep their part separate from yours. Refer to the visitor as you. No narration.",scene.speaker,scene.own_persona,json!(draft)),
        ]
    } else {
        let proposal = scene.shared_cue_context.first()?;
        let reply = scene.shared_previous_reply.as_ref()?;
        if !scene.previous_consultation || question.split_whitespace().count() > 12 {
            return None;
        }
        // Give the player a clean change of subject. Route unrelated and
        // factual questions back through the normal evidence paths.
        let topic = generate(Generation {
            role: Role::Narrator,
            prompt: format!("Proposal: {}. Follow-up: {}. Does the follow-up concern a possible difficulty with the proposal or its terms (arrangement), known evidence (fact), or an unrelated subject (different)?", json!(proposal),json!(draft)),
            schema: Some(json!({"type":"object","properties":{"topic":{"enum":["fact","different","arrangement"]}},
                "required":["topic"],"additionalProperties":false})),
            max_tokens: 18,
        }).ok()?;
        if serde_json::from_str::<Value>(&topic).ok()?["topic"] != "arrangement" {
            return None;
        }
        let focus = proposal
            .split_once(',')
            .filter(|(part, _)| {
                part.get(..5)
                    .is_some_and(|p| p.eq_ignore_ascii_case("if i "))
            })
            .map_or(proposal.as_str(), |(_, request)| request.trim());
        let aim = if who {
            "Say who you would choose from the proposal and why, without committing them."
        } else {
            "Address the concern in this question. Say how the proposal might work or where it would fail, without deciding for anyone else."
        };
        [
            if !who
                && question
                    .split_whitespace()
                    .any(|w| w.eq_ignore_ascii_case("if"))
            {
                format!("Someone asks you: {} Reply with a specific alternative that would work under that condition. One short sentence, in plain everyday words. The idea being questioned was {}.", json!(draft), json!(proposal))
            } else {
                format!("You are answering a follow-up. An idea: {}. Your view: {}. Now answer {} directly in first person. {aim}",json!(proposal),json!(reply),json!(draft))
            },
            if who {
                format!("You just said: {}. Your colleague asks {}. Respond with a short proposed role assignment from this idea: {focus} Refer to the person or group directly. One sentence.", json!(reply), json!(draft))
            } else {
                format!("Discuss a suggestion: {proposal} The visitor wants to know: {draft} Offer one specific recommendation. You previously said {}. Make a NEW point. One sentence.",json!(reply))
            },
        ]
    };
    for prompt in prompts {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            max_tokens: 94,
            schema: Some(
                json!({"type":"object","properties":{"reply":{"type":"string"}},
                "required":["reply"],"additionalProperties":false}),
            ),
        })
        .ok()?;
        if let Some(line) = spoken_line(&raw, draft, scene).filter(|s| {
            !scene.assigns_self_as_other(s)
                && s.ends_with(['.', '?', '!'])
                && !s
                    .split_inclusive(['.', '?', '!'])
                    .any(|part| commitment(part, "accept"))
                && !scene
                    .shared_previous_reply
                    .as_ref()
                    .is_some_and(|p| spoken_question::echoes_player(p, s))
        }) {
            return Some(format!(
                "Open scene: {}",
                json!({"act":"respond","original":draft,"line":line})
            ));
        }
    }
    None
}

pub(super) fn hypothetical_question(draft: &str) -> bool {
    let text = draft.trim().to_ascii_lowercase();
    let Some(question) = text.strip_suffix('?') else {
        return false;
    };
    !question.contains(['.', '!', '?', ';', '\n'])
        && question.starts_with("what would ")
        && (question.contains(" if i ") || question.contains(" if we "))
}

// A courtesy after a question gives the other speaker the floor. Asking
// to wait an interval, wait for an event, or skip ahead stays actionable.
fn awaits_reply(draft: &str) -> bool {
    let Some((_, tail)) = draft.rsplit_once('?') else {
        return false;
    };
    let lower = tail
        .trim()
        .trim_end_matches(['.', '!'])
        .to_lowercase()
        .replace('’', "'");
    let Some(rest) = [
        "i'll wait ",
        "i wait ",
        "we'll wait ",
        "we wait ",
        "i will wait ",
        "we will wait ",
    ]
    .iter()
    .find_map(|p| lower.strip_prefix(p)) else {
        return false;
    };
    matches!(
        rest,
        "for you to answer" | "for you to reply" | "for you to respond"
    ) || rest.strip_prefix("for ").is_some_and(|s| {
        let mut parts = s.split_whitespace();
        matches!(parts.next(), Some("an" | "a" | "your" | "the"))
            && matches!(
                parts.next(),
                Some("answer" | "reply" | "response" | "thoughts" | "opinion")
            )
            && parts.next().is_none()
    })
}

fn asks_to_talk(draft: &str) -> bool {
    let lower = draft.to_lowercase();
    let mut speech_question = false;
    for clause in lower
        .split_inclusive(['.', '!', '?', ';', '\n'])
        .map(str::trim)
    {
        if clause.is_empty() {
            continue;
        }
        if clause.ends_with('?') {
            let words = clause.split_whitespace().take(3).collect::<Vec<_>>();
            if matches!(words.as_slice(), [modal, actor, verb] if
                matches!(*modal, "can" | "could" | "would" | "should" | "may" | "shall")
                    && matches!(*actor, "i" | "we" | "you")
                    && matches!(*verb, "ask" | "tell" | "say" | "explain" | "discuss" | "talk"))
            {
                speech_question = true;
                continue;
            }
            return false;
        }
        let preference = [
            "i want them to ",
            "i want you to ",
            "i want her to ",
            "i want him to ",
        ]
        .iter()
        .any(|lead| clause.starts_with(lead));
        if !preference
            || [" and ", " then ", ",", ":", "\"", "“", "”"]
                .iter()
                .any(|part| clause.contains(part))
        {
            return false;
        }
    }
    speech_question
}

// The goal parser can claim the entire turn even when the first sentence
// places a prop. Admit only a single, completed placement and a separate
// intention. Never turn a plan, question or conditional into an observation.
fn placed_before_goal(draft: &str) -> Option<&str> {
    let (deed, plan) = draft.split_once(['.', '!', ';', '\n'])?;
    let lower = deed.trim().to_lowercase();
    let spoken = plan.trim().trim_end_matches(['.', '!']);
    if !["i place ", "i put ", "i set ", "i lay "]
        .iter()
        .any(|lead| lower.starts_with(lead))
        || lower.contains(['?', ',', '"', '“', '”'])
        || [" if ", " unless ", " and ", " would "]
            .iter()
            .any(|word| lower.contains(word))
        || spoken.contains(['.', '!', '?', ';', '\n'])
        || !PURPOSE_PREFIXES
            .iter()
            .any(|prefix| spoken.to_lowercase().starts_with(prefix))
        || personal_purpose(spoken).is_none()
    {
        return None;
    }
    Some(deed.trim())
}

pub(super) fn propose(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    preview: impl Fn(&str, &str, &str, &str) -> Option<String>,
) -> Option<SceneReading> {
    let shared = basis(scene);
    let elapsed_interval = ends_with_elapsed_interval(draft);
    let mut demonstration = None;
    let answer = scene.last_question.as_deref().filter(|question| {
        // Don't let a quoted aim or timing condition inside an answer
        // replace the player's goal. Let mixed turns take the full route.
        if elapsed_interval || personal_purpose(draft).is_some()
            || draft.trim_end_matches(['.', '!']).contains(['?', '.', '!', ';', '\n'])
            || scene.agreed_player_attempt || player_offers_view(scene, draft)
        {
            return false;
        }
        let raw = generate(Generation {
            role: Role::Director,
            prompt: format!("You asked {}. The visitor replies {}. Does this answer your question by explaining what something means or why? Choose explanation for an explanation ONLY. Choose other for a new direction, proposal, action, time passing, order or change of objective.",json!(question),json!(draft)),
            schema: Some(json!({"type":"object","properties":{"kind":{"enum":["explanation","other"]}},"required":["kind"],"additionalProperties":false})),
            max_tokens: 16,
        });
        let explains = raw.ok().and_then(|v| serde_json::from_str::<Value>(&v).ok())
            .is_some_and(|v| v["kind"] == "explanation");
        // Showing how it works is also an answer. Keep the demonstration
        // available to the witnesses instead of reducing it to speech.
        if explains {
            demonstration = present_action(draft, &mut generate);
        }
        explains && demonstration.is_none()
    });
    let speech = answer.is_some()
        || asks_to_talk(draft)
        || hypothetical_question(draft)
        || awaits_reply(draft);
    let placement = placed_before_goal(draft);
    let proposed: Proposal = if let Some(deed) = placement {
        let choices = detail_slate(scene, deed, &shared);
        let [_, prop] = choices.as_slice() else {
            return None;
        };
        Proposal {
            act: Act::Observe,
            detail: prop.clone(),
            purpose: String::new(),
        }
    } else if speech {
        Proposal {
            act: Act::Respond,
            detail: String::new(),
            purpose: String::new(),
        }
    } else if elapsed_interval {
        Proposal {
            act: Act::Wait,
            detail: String::new(),
            purpose: String::new(),
        }
    } else {
        let phrases = detail_slate(scene, draft, &shared);
        let schema = json!({"type":"object","additionalProperties":false,
            "properties":{"act":{"enum":["respond","observe","wait","delegate","withdraw","finish"]},

            "detail":{"enum":phrases}, "purpose":{"type":"string","maxLength":120}},
            "required":["act","detail","purpose"]});
        let prompt=format!("Extract the player's action as JSON. A new mundane prop is a short quote from the message. Respond means talk/change subject. Observe means dealing with a thing in sight. Delegate means ask someone else to handle a responsibility. Wait means choose to advance time. Withdraw means stop doing a job. Finish means explicitly close the episode. Purpose is a verbatim NEW objective or empty. Player says: {}.",json!(draft));
        let raw = generate(Generation {
            role: Role::Director,
            prompt,
            schema: Some(schema),
            max_tokens: 85,
        })
        .ok()?;
        let proposed: Proposal = serde_json::from_str(&raw).ok()?;
        if !phrases.contains(&proposed.detail) {
            return None;
        }
        proposed
    };
    let selected = quotes_from(draft, &proposed.detail, 72);
    let explicit = personal_purpose(draft);
    let performs_display = player_offers_view(scene, draft);
    // In a compound turn the player may retire a method and then state a
    // different objective. Consider the last stated purpose independently.
    let retiring_tactic = scene.retires_tactic(explicit.unwrap_or(draft));
    let mut act = if speech {
        Act::Respond
    } else if elapsed_interval {
        Act::Wait
    } else if performs_display {
        Act::Observe
    } else {
        match directed_act(proposed.act, draft, selected, explicit) {
            Act::Respond if demonstration.is_some() => Act::Observe,
            other => other,
        }
    };
    if retiring_tactic && act == Act::Withdraw
        || super::wayfinding::only_questions(draft)
            && matches!(act, Act::Withdraw | Act::Finish | Act::Wait)
    {
        act = Act::Respond;
    }
    // Displaying a definite object already at hand supplies a new view,
    // not a new prop. An explicitly introduced indefinite object can still
    // be considered under the usual engine checks.
    let lower = draft.to_lowercase();
    let explicit_new_prop = !selected.is_empty()
        && [" a ", " an "]
            .iter()
            .any(|article| lower.contains(&format!("{article}{}", selected.to_lowercase())));
    let detail = if !scene.agreed_player_attempt
        && matches!(act, Act::Observe | Act::Respond)
        && (!performs_display || explicit_new_prop)
    {
        selected
    } else {
        ""
    };
    let stated = WayfindingScene::stated_outcome(draft);
    let proposed_aim = quotes_from(draft, &proposed.purpose, 160);
    let demonstration_in_reply = demonstration.is_some();
    let previous_idea = scene.suggestion_for(draft);
    // Closing something in hand can look like a scene ending. Give
    // the model a separate chance to recognise a physical gesture. No
    // inferred object, payment or completion is awarded from this check.
    let handling = !speech
        && !retiring_tactic
        && !selected.is_empty()
        && matches!(act, Act::Finish | Act::Respond)
        && lower.split_whitespace().nth(2) == Some("my")
        && scene.division.is_none()
        && !shared
            .iter()
            .any(|s| s.contains("Your accepted responsibility:"));
    let personal = !speech
        && !retiring_tactic
        && act == Act::Respond
        && super::wayfinding::first_person_activity(draft);
    let movement = ((act == Act::Observe || handling || personal)
        && explicit.is_none()
        && stated.is_none()
        && !performs_display
        && !scene.agreed_player_attempt
        && (previous_idea.is_some() || proposed_aim.is_empty() || {
            // A verbatim action without its pronoun is sometimes returned
            // as the purpose. Ask the director about the complete turn.
            let clause = action_clause(draft);
            let aim = proposed_aim.trim_end_matches(['.', '!']);
            // The director can mistake the second movement of a compound
            // demonstration for a separate objective.
            let second = !aim.is_empty()
                && clause.split(" and ").skip(1).any(|tail| {
                    tail.trim().strip_prefix(aim).is_some_and(|rest| {
                        rest.is_empty() || rest.starts_with(char::is_whitespace)
                    })
                });
            second
                || aim == draft.trim().trim_end_matches(['.', '!'])
                || aim == clause
                || clause
                    .split_once(char::is_whitespace)
                    .is_some_and(|(actor, rest)| {
                        actor.eq_ignore_ascii_case("i") && rest.trim() == aim
                    })
        }))
    .then(|| demonstration.or_else(|| present_action(draft, &mut generate)))
    .flatten();
    if (handling || personal) && movement.is_some() {
        act = Act::Observe;
    }
    // A material being sought isn't an established object. An incidental
    // noun phrase can also include part of the action ("a hand along").
    let detail = if movement.is_some()
        && (!explicit_new_prop
            || lower.contains(&format!(" for a {}", detail.to_lowercase()))
            || detail.split_whitespace().next_back().is_some_and(|word| {
                matches!(
                    word,
                    "down"
                        | "up"
                        | "along"
                        | "across"
                        | "over"
                        | "under"
                        | "through"
                        | "between"
                        | "behind"
                )
            })) {
        ""
    } else {
        detail
    };
    let purpose = if movement.is_some()
        || stated.is_some()
        || retiring_tactic
        || elapsed_interval
        || performs_display
        || speech
    {
        ""
    } else {
        explicit.unwrap_or_else(|| {
            if scene.agreed_player_attempt
                || draft.contains('?')
                || matches!(act, Act::Wait | Act::Delegate | Act::Finish)
            {
                ""
            } else if proposed_aim.split_whitespace().count() >= 2 {
                proposed_aim
            } else {
                ""
            }
        })
    };
    let terms = draft
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() > 3)
        .map(str::to_lowercase)
        .collect::<std::collections::BTreeSet<_>>();
    let acknowledgment = scene
        .own_detail_acknowledgment
        .as_ref()
        .map(|(_, detail, line)| {
            format!("The player introduced “{detail}” here. You replied “{line}”.")
        });
    let chosen = acknowledgment.as_deref().unwrap_or_else(|| {
        shared
            .iter()
            .map(|s| {
                let lower = s.to_lowercase();
                let hits = terms
                    .iter()
                    .filter(|word| lower.contains(word.as_str()))
                    .count();
                (s.as_str(), hits)
            })
            .filter(|(_, hits)| *hits > 0)
            .max_by_key(|(_, hits)| *hits)
            .map_or("", |(s, _)| s)
    });
    let recall = if acknowledgment.is_some() {
        " Remember your earlier acknowledgment. Say what you can check about the player's question. The earlier words alone establish no practical result."
    } else {
        ""
    };
    // A question followed by an explanation still needs an answer. Keep
    // the whole draft in the prompt and the player's purpose in the record.
    let question = draft
        .split_inclusive(['.', '!', ';', '?', '\n'])
        .map(str::trim)
        .find(|part| part.len() > 1 && part.ends_with('?'))
        .filter(|_| (explicit.is_some() || awaits_reply(draft)) && detail.is_empty());
    if question.is_some()
        && act == Act::Observe
        && !scene.agreed_player_attempt
        && !performs_display
    {
        act = Act::Respond;
    }
    // An observation proposed by the director need not mean a performed
    // observation. A plain question has no new object or action to witness.
    // Give the speaker both the scene and the relevant affordance. A single
    // highest-scoring snippet can omit the thing the question is about.
    let consult = act == Act::Observe
        && detail.is_empty()
        && purpose.is_empty()
        && movement.is_none()
        && !scene.agreed_player_attempt
        && !performs_display
        && super::wayfinding::only_questions(draft);
    if consult {
        act = Act::Respond;
    }
    let opening_pair = (act == Act::Respond && question.is_none())
        .then(|| super::wayfinding::opening_pair(scene, draft))
        .flatten();
    let situation = (consult && scene.recent.is_empty() && !chosen.is_empty())
        .then(|| {
            let place = scene
                .evidence
                .first()?
                .strip_prefix(&scene.here)?
                .strip_prefix(". ")?;
            let setup = place
                .split_inclusive(['.', '!', '?'])
                .take(2)
                .collect::<String>();
            let setting = setup.to_lowercase();
            let supporting = scene.evidence.iter().skip(1).max_by_key(|s| {
                let s = s.to_lowercase();
                let in_question = terms.iter().filter(|w| s.contains(w.as_str())).count();
                let in_setting = s
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| w.len() > 3 && setting.contains(w))
                    .count();
                (in_question, in_setting)
            })?;
            Some(format!("{} {supporting}", setup.trim()))
        })
        .flatten();
    let subject = if let Some(aim) = stated {
        draft.trim()[aim.len()..].trim_start_matches(['.', ';', '!', ' ', '\n'])
    } else if let Some(question) = question {
        question
    } else if !detail.is_empty() {
        detail
    } else if !purpose.is_empty() {
        purpose
    } else {
        draft
    };
    let task = match act {
        Act::Delegate => {
            "Decide whether to take this job. Say what you personally are willing to do or decline."
        }
        Act::Respond | Act::Observe if stated.is_some() => "The first part explains the player’s aim. Answer the request that follows. Tell them whether you would try it and what you need, or offer another approach. You have not yet tried the idea.",
        Act::Respond if awaits_reply(draft) => "They are waiting for your answer, not moving time forward. Answer the question with a possible next step using a known detail. Do not claim an action happened.",
        Act::Respond if hypothetical_question(draft) => "This is hypothetical. Explain what you would do. Nobody has performed or agreed to anything.",
        Act::Respond if question.is_some_and(|q| q.to_ascii_lowercase().contains(" you ")) => {
            "Answer the question FIRST. Say whether you are willing, give your terms, or decline. The player's plan is still future. Do not claim anyone has acted or anyone else is present."
        }
        Act::Wait => {
            "Speak as yourself. Say what YOU want to do with this time. Use I or me for yourself. Do not describe anyone else thinking, speaking, finishing or leaving."
        }
        Act::Withdraw | Act::Finish => {
            "Respond to the player's choice to leave the activity or end this episode."
        }
        Act::Observe if !detail.is_empty() => "React to the object the player just presented. Do not invent who made it, what it contains, or the result of a future task. Say what you could check.",
        Act::Observe => "Respond to what the player presents. If the observation has no established result, say what you could check. Do not infer where an object is or assert a result from the mere attempt.",
        _ => "Answer the particular question or observation from your own perspective.",
    };
    let schema = json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":185}},"required":["reply"]});
    let mut prompt=format!("Roleplay as {} at {}. Your motive: {}. Earlier shared observation: {}.{recall} The player writes {}. Reply to the player about {}. {} Give one or two short first-person spoken sentences. Guess honestly instead of claiming what an absent person sees. Do not restate the player's line or write stage directions. Write only your reply, like a text message.",json!(scene.speaker),json!(scene.here),json!(scene.disposition),json!(chosen),json!(draft),json!(subject),task);
    // Only expose the opening when this speaker has it as evidence.
    // Keep both sentences for intent, but direct the voice at the actual request.
    if stated.is_some() || awaits_reply(draft) {
        let request = subject
            .split_once(',')
            .filter(|(name, _)| {
                scene
                    .speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
            })
            .map_or(subject, |(_, s)| s.trim());
        let offer = scene
            .personal_words
            .as_ref()
            .filter(|(_, name, _)| name == &scene.speaker)
            .map(|(_, _, words)| words);
        prompt = format!("You are {} at {}. {} Known to you: {}. Your previous suggestion: {}. The visitor's aim: {}. The visitor asks you: {}. {} Start with I or I'd. Reply in one brief first-person sentence. Refer to the visitor as you. Use only known objects and no stage directions.", scene.speaker,scene.here,scene.own_persona,json!(scene.evidence),json!(offer),json!(stated),json!(request),task);
    }
    // The partner has accepted a role, but an action by the player
    // alone doesn't cue that partner. Ask for a reaction rather than
    // a new offer of work or an invented joint performance.
    let solo = movement.is_some()
        && scene.division.is_some()
        && !handling
        && !demonstration_in_reply
        && super::wayfinding::first_person_activity(draft);
    let suggestion = movement.as_ref().and(previous_idea);
    if let Some(idea) = suggestion {
        prompt = format!("What you just suggested: {} Their action: {}. Speak to them about the detail that catches your eye in their version. Up to 12 words. No narration.",json!(idea),json!(draft));
    } else if handling && movement.is_some() {
        prompt = format!("You are at the {}. A visitor just did this in front of you: {} Ask them a short question about that specific action in the second person.",scene.here,json!(draft));
    } else if solo {
        prompt = format!("Your scene partner says: {} You notice something about their timing. What would you say to them? Mention the action directly. One sentence of dialogue.", json!(draft));
    } else if movement.is_some() {
        prompt = format!("Speak as {} at {}. {} You just watched the visitor do this: {}. React to a specific detail you saw. Speak directly to them as you. One brief sentence in your own voice. No stage directions, no guessing results.",scene.speaker,scene.here,scene.own_persona,json!(draft));
    } else if let Some(asked) = answer {
        prompt = format!("You are {}. {} You asked {}. Your visitor explains {}. Respond to this explanation with one concrete thing you can do or one concern about it. No event has happened yet. Answer in one short sentence in your own voice.",scene.speaker,scene.own_persona,json!(asked),json!(draft));
    } else if let Some(facts) = &opening_pair {
        prompt = format!("Your visitor asks {}. You see this: {facts} What would you suggest, and why? Answer them in a single spoken sentence using the facts in front of you.", json!(draft));
    } else if let Some(ref facts) = situation {
        prompt = format!("We are at {}. {facts}\nI ask: {draft} What would you try? Answer in the first person with one simple proposal. Start with I could.", scene.here);
    }
    let mut line = None;
    let mut correction = String::new();
    for pass in 0..2 {
        let request = if pass == 0 {
            prompt.clone()
        } else if let Some(facts) = &opening_pair {
            format!("Visible: {facts}\nMy questions: {draft} Answer with one idea for what we can check together. Talk to me in one simple sentence under 15 words.")
        } else if let Some(ref facts) = situation {
            format!("You and I are at {}. {facts}\nI ask: {draft} {correction} Give me a specific answer in first person, what we could try with what we have. One short sentence.",scene.here)
        } else if let Some(asked) = answer {
            let task = scene
                .division
                .as_ref()
                .filter(|role| role.step == "accept" && role.helper == scene.speaker)
                .map(|role| {
                    format!(
                        "You already agreed to {}. That is still pending.",
                        role.helper_task
                    )
                })
                .unwrap_or_default();
            format!("You asked {}. Your friend explained: {}. {task} {correction} Answer as {}. What do you think of their reason? Use fresh words in first person in one sentence, no narration.", json!(asked),json!(draft),scene.speaker)
        } else if solo {
            let action = movement.as_deref()?;
            let focus = action.rsplit(" and ").next()?.split_whitespace().next()?;
            format!("I just did this: {} Ask me one specific question about why I did that. Use the word {} so I know what you mean.", json!(draft), json!(focus))
        } else if let Some(action) = &movement {
            if !detail.is_empty() || demonstration_in_reply || suggestion.is_some() {
                format!("React to what you see in front of you: I see you {action}. Give your reaction about that visible detail in one sentence.")
            } else if action.contains(" for ") {
                format!("I saw you {action}. What stands out about that movement? Say it in one short sentence.")
            } else {
                format!("I saw you {action}. What detail stands out? Answer in one short phrase.")
            }
        } else {
            let prior = acknowledgment.as_ref().map_or_else(String::new, |line| {
                format!(" Earlier shared exchange: {}.{recall}", json!(line))
            });
            format!("Write the first-person dialogue of {} alone.{prior} {correction} Player says {}. Subject: {}. {} Answer with your own view, a counteroffer, or an honest uncertainty. Include what YOU are willing to do. No repetition or narration. Respond in the reply field.",json!(scene.speaker),json!(draft),json!(subject),task)
        };
        let result = generate(Generation {
            role: Role::Narrator,
            prompt: request,
            schema: Some(if pass > 0 && movement.is_some() && !solo {
                json!({"type":"object","properties":{"reply":{"type":"string",
                    "pattern":r"^(I (see|notice|can see|noticed|like) (a|the|your)|Your|That) [^.!?*:\n]{10,174}[.]$"}},
                    "required":["reply"],"additionalProperties":false})
            } else { schema.clone() }),
            max_tokens: 78,
        })
        .ok()?;
        if let Some(spoken) = spoken_line(&result, draft, scene) {
            if movement.is_some() {
                let answer = spoken.to_lowercase();
                if !movement.as_deref().is_some_and(|action| {
                    action.split_whitespace().any(|word| {
                        (word.len() > 3 || solo && word.len() >= 3 && action.starts_with(word))
                            && word != "your"
                            && answer.split(|c: char| !c.is_alphanumeric()).any(|token| {
                                token.trim_end_matches('s')
                                    == word.to_lowercase().trim_end_matches('s')
                            })
                    })
                }) || !answer.ends_with(['.', '!', '?'])
                    || answer.ends_with(",.")
                    || answer.contains("you felt")
                    || answer.starts_with("i ")
                        && draft
                            .split_whitespace()
                            .nth(1)
                            .is_some_and(|verb| answer[2..].starts_with(&verb.to_lowercase()))
                {
                    continue;
                }
            }
            if scene.assigns_self_as_other(&spoken) {
                correction = format!("You ARE {}. Say what you would try using I. The visitor is the person you call you.",scene.speaker);
                continue;
            }
            if stated.is_some()
                && [
                    "i'm checking",
                    "i’m checking",
                    "i tried",
                    "i was ",
                    "i did ",
                    "i've tried",
                    "i’ve tried",
                ]
                .iter()
                .any(|s| spoken.to_lowercase().starts_with(s))
            {
                correction =
                    "The player is still waiting for your decision. Answer in the conditional."
                        .into();
                continue;
            }
            let context = answer
                .or(suggestion)
                .map(|asked| format!("{asked} {draft}"));
            if let Some(object) =
                scene.unsupported_object(context.as_deref().unwrap_or(draft), &spoken)
            {
                correction = format!("No shared evidence establishes {object:?}. Use only these shared facts: {}. If a prop is missing ask whether it is available.", json!(scene.evidence));
                continue;
            }
            if (act != Act::Delegate || !retained_by_player(draft, &spoken))
                && (!matches!(act, Act::Observe | Act::Respond)
                    || supported_visible_position(&spoken, scene, draft))
            {
                line = Some(spoken);
                break;
            }
        }
    }
    if line.is_none() && elapsed_interval {
        // The interval is the player's decision. Recover the speaker's reaction
        // independently when unconstrained dialogue confuses the participants.
        let options = [
            "I'd like a little time to think.",
            "I can wait here with you.",
            "I'll give you a moment.",
        ];
        let raw = generate(Generation {role:Role::Narrator, max_tokens:32,
            prompt:format!("You are {} at {}. {}. The player is waiting. Would you like thinking time, to keep them company, or to give them a moment?",scene.speaker,scene.here,scene.disposition),
            schema:Some(json!({"type":"object","properties":{"reply":{"enum":options}},"required":["reply"],"additionalProperties":false}))}).ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        line = options
            .into_iter()
            .find(|opt| Some(*opt) == parsed["reply"].as_str())
            .map(String::from);
    }
    let Some(line) = line else {
        return (act == Act::Delegate).then_some(SceneReading {
            act,
            has_detail: false,
            performed: false,
            has_purpose: false,
            confirm_purpose: true,
            answers_question: false,
            candidate: None,
        });
    };
    if !speech && !elapsed_interval && explicit.is_none() && !retiring_tactic {
        if let Some(division) = super::division::spoken_work_counteroffer(draft, &line) {
            let text = format!(
                "Open scene: {}",
                json!({"act":"respond","line":line,"original":draft,"division":division})
            );
            let label = "Record the conditional work offer";
            if preview(&text, draft, label, profile).as_deref() == Some("Role terms open") {
                return Some(SceneReading {
                    act: Act::Respond,
                    has_detail: false,
                    performed: false,
                    has_purpose: false,
                    confirm_purpose: false,
                    answers_question: false,
                    candidate: Some(CreatorActionCandidate {
                        label: label.into(),
                        text,
                    }),
                });
            }
        }
    }
    let mut wire = json!({"act":act,"basis":chosen,"detail":detail,"purpose":purpose,"line":line,"original":draft});
    if let Some((decision, quote)) = undertaking(act, &shared, draft, &line, &mut generate) {
        wire["undertaking"] = json!(decision);
        wire["undertaking_basis"] = json!(quote);
    }
    let text = format!("Open scene: {wire}");
    if text.len() > locallore::contracts::MAX_TEXT_BYTES {
        return None;
    }
    if preview(&text, draft, act.label(), profile).as_deref() != Some(act.effect()) {
        return None;
    }
    Some(SceneReading {
        act,
        has_detail: !detail.is_empty(),
        performed: movement.is_some(),
        has_purpose: !purpose.is_empty(),
        answers_question: answer.is_some(),
        confirm_purpose: !purpose.is_empty() && (explicit.is_none() || scene.has_player_goal()),
        candidate: Some(CreatorActionCandidate {
            label: if !purpose.is_empty() && scene.has_player_goal() {
                format!("Change my goal to {purpose}")
            } else {
                act.label().into()
            },
            text,
        }),
    })
}

// Resolve an implicit object for advice only. Use a consecutive exchange
// heard by the entire current audience. Never amend the witnessed action,
// or infer ownership or even existence from a mention in a question.
fn paired_advice(
    scene: &WayfindingScene,
    lead: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let previous = scene.shared_cue_context.first()?;
    if !question.split(|c: char| !c.is_alphabetic()).any(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "both" | "these" | "those" | "them"
        )
    }) || !lead.split(|c: char| !c.is_alphabetic()).any(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "it" | "these" | "those" | "them"
        )
    }) {
        return None;
    }
    let last = scene.shared_previous_reply.as_deref().unwrap_or("");
    let options = |source: &str| {
        let mut choices = Vec::new();
        for phrase in detail_phrases(source) {
            let object = phrase
                .split_whitespace()
                .take_while(|word| {
                    !matches!(
                        word.to_ascii_lowercase().as_str(),
                        "beside" | "around" | "next" | "behind" | "across" | "above" | "between"
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            if object.len() >= 3 && source.contains(&object) && !choices.contains(&object) {
                choices.push(object);
            }
        }
        choices
    };
    let mut objects = options(previous);
    if objects.is_empty() {
        objects = options(last);
    }
    let added = options(lead);
    if objects.is_empty() || added.len() != 1 {
        return None;
    }
    let raw = generate(Generation {
        role: Role::Director,
        prompt: format!("Resolve \"it\" in the last action. Last subject of conversation: {} {}. Action: {}. Choose the object being discussed, rather than the background place. Possible objects: {}. Leave empty if unclear.",
            json!(previous),json!(last),json!(lead),json!(objects)),
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"object":{"enum":objects.iter().map(String::as_str).chain([""]).collect::<Vec<_>>()}},
            "required":["object"]})),
        max_tokens: 32,
    }).ok()?;
    let pair = serde_json::from_str::<Value>(&raw).ok()?;
    let old = pair["object"].as_str()?;
    let new = &added[0];
    if old.eq_ignore_ascii_case(new) || !objects.iter().any(|s| s == old) {
        return None;
    }
    Some(format!("A friend is asking for an idea. {} Possible materials: {old}, {new}. Suggest how they could use one WITH the other. Be specific. In one brief sentence tell them what to do, naming both things, no introduction.",json!(format!("{}?",question.trim()))))
}

// Asking a speaker who should decide gives them an opinion. It does
// not delegate a job, accept the suggestion or speak for another actor.
pub(super) fn recommend(
    scene: &WayfindingScene,
    draft: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let question = question.trim().trim_end_matches('?').trim_end();
    let mut terms = question.split_whitespace();
    if !terms.next()?.eq_ignore_ascii_case("who")
        || !matches!(
            terms.next()?.to_ascii_lowercase().as_str(),
            "should" | "could" | "would"
        )
        || terms.next().is_none_or(|w| w.eq_ignore_ascii_case("have"))
        || scene.own_persona.is_empty()
    {
        return None;
    }
    let choices = match scene.present_helpers.as_slice() {
        [] => "me or yourself".to_owned(),
        helpers => format!("{}, me or yourself", helpers.join(", ")),
    };
    // A biography alone tends to elicit hiring criteria. Keep the gesture and the
    // last remark heard by this audience in the same point of view as the advice.
    let shared = scene
        .shared_previous_reply
        .as_deref()
        .map(|line| format!(" You just told me {}.", json!(line)))
        .unwrap_or_default();
    let ask = |suffix: &str| {
        format!(
        "Speak as {}. {}{shared} My move and question: {}. {suffix} Give a personal recommendation about this move, without committing anyone. One short spoken sentence.",
        scene.speaker, scene.own_persona, json!(draft),
    )
    };
    let mut suggest = |prompt| {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","pattern":r"^(I|You|We) (should|could|might|would) [a-zA-Z’, '-]{6,150}[.!]$"}},
                "required":["reply"]})),
            max_tokens: 85,
        }).ok()?;
        spoken_line(&raw, draft, scene).filter(|line| {
            !scene.assigns_self_as_other(line)
                && !line.to_lowercase().contains(&question.to_lowercase())
                && !super::spoken_question::echoes_player(question, line)
                // Reject a word forced short by the grammar boundary.
                && line.chars().count() < 154
                && !line.trim_end_matches(['.', '!']).ends_with([' ', ',', '-', '\'', '’'])
        })
    };
    // Keep the question on a retry. A physical description alone
    // cannot answer a request for a recommendation.
    let words = named_parties::tokens(question);
    let direct = scene.co_listeners.is_empty()
        && !scene.present_helpers.iter().any(|name| {
            name.split_whitespace()
                .next()
                .is_some_and(|first| words.iter().any(|w| w.eq_ignore_ascii_case(first)))
        });
    direct.then(|| suggest(ask("Choose between you (the speaker) and me (your friend). Say I for yourself and you for me."))).flatten().or_else(|| {
        suggest(ask(&format!("Suggest {choices}. Tell me why, in eight words.")))
    })
}

// Report a witnessed start in the speaker's voice. A question about
// another party's choice needs uncertainty, never a decision for them.
pub(super) fn recall_continuation(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let (_, evidence, underway) = scene.work_evidence.as_ref()?;
    let source = named_parties::tokens(evidence);
    let own = named_parties::tokens(draft).iter().any(|w| w == "you");
    let prompts = if !underway {
        [
            format!("You promised {} They ask {} All you can confirm is your promise. Restate it beginning I agreed to. Do not say the work was done.",json!(evidence),json!(draft)),
            format!("You said: {} What did you promise? Change only I will to I agreed to. Please keep the rest exactly as written.",json!(evidence)),
        ]
    } else if own {
        [
            format!("You said: {} Now they ask {} Tell them what you started doing. Use first person, past tense. Only repeat your action, no result. One sentence.", json!(evidence), json!(draft)),
            format!("What were you doing? You said: {} Respond in past continuous, beginning I was. Only describe that action. Don't claim a result.",json!(evidence)),
        ]
    } else {
        [
            format!("You said: {} Now they ask {} No reply has been established. Tell them what you asked and that you don't know the answer yet. One sentence.",json!(evidence),json!(draft)),
            format!("Your only evidence is {}. {} Tell your friend you do not know the outcome yet. Say only that in the first person.",json!(evidence),draft),
        ]
    };
    for prompt in prompts {
        let raw = generate(Generation {role:Role::Narrator, prompt, max_tokens:80,
            schema:Some(json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let Some(line) = spoken_line_in_context(&raw, draft, scene, evidence) else {
            continue;
        };
        let answer = named_parties::tokens(&line);
        if answer.first().is_none_or(|w| w != "i")
            || line.contains('?')
            || scene.assigns_self_as_other(&line)
            || scene.unsupported_object(evidence, &line).is_some()
        {
            continue;
        }
        if !underway {
            if !matches!(
                answer.get(1).map(String::as_str),
                Some("agreed" | "promised")
            ) || answer.get(2).is_none_or(|w| w != "to")
                || source.len() < 4
                || source[2..] != answer[3..]
            {
                continue;
            }
        } else if own {
            if !keeps_possessors(&source, &answer)
                || !answer
                    .iter()
                    .any(|w| matches!(w.as_str(), "was" | "began" | "started"))
                || !source
                    .iter()
                    .filter(|w| w.len() > 3 && !matches!(w.as_str(), "starting" | "they" | "which"))
                    .all(|w| {
                        answer
                            .iter()
                            .any(|a| a.trim_end_matches("ed") == w.trim_end_matches("ed"))
                    })
                || !answer.iter().all(|w| {
                    source.contains(w)
                        || matches!(w.as_str(), "was" | "began" | "started")
                        || source.iter().any(|s| {
                            s == w.trim_end_matches("ed") || s == w.trim_end_matches("ing")
                        })
                })
            {
                continue;
            }
        } else if !answer
            .iter()
            .any(|w| matches!(w.as_str(), "don" | "not" | "haven"))
            || !answer
                .iter()
                .any(|w| matches!(w.as_str(), "know" | "heard" | "sure"))
            || answer.iter().any(|w| {
                w.len() > 2
                    && !source.contains(w)
                    && !matches!(
                        w.as_str(),
                        "know"
                            | "not"
                            | "don"
                            | "yet"
                            | "still"
                            | "sure"
                            | "about"
                            | "answer"
                            | "heard"
                            | "haven"
                            | "asked"
                            | "their"
                            | "choice"
                            | "what"
                            | "chose"
                            | "them"
                            | "but"
                            | "the"
                            | "outcome"
                    )
            })
        {
            continue;
        }
        let wire = json!({"act":Act::Respond,"original":draft,"line":line});
        return Some(format!("Open scene: {wire}"));
    }
    None
}

// The engine offers only a choice made in reply to this speaker's own
// witnessed question. Their answer can still leave the job unaccepted.
pub(super) fn answer_priority(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let (source, task, changed) = scene.priority_answer.as_ref()?;
    let asked = scene.shared_previous_reply.as_deref()?;
    for prompt in [
        format!("You are {}. {} You asked {}. They said {}. You are being asked to {}. Give your own short first-person answer. If willing, begin I will and restate that exact task. Otherwise give a reason to decline or ask a question. Nobody has acted yet.", scene.speaker, scene.own_persona, json!(asked), json!(draft), task),
        format!("Your friend asks: {task}? Give your decision in first person, using 'I will' or 'I cannot' with the verb {}. One plain sentence only.", task.split_whitespace().next()?),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, max_tokens: 80,
            prompt,
            schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","maxLength":180}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let Some(line) = spoken_line_in_context(&raw, draft, scene, asked) else { continue; };
        let agrees = line.trim_end_matches('.').strip_prefix("I will ")
            .or_else(|| line.trim_end_matches('.').strip_prefix("I'll "))
            .is_some_and(|value| value.eq_ignore_ascii_case(task));
        if *changed && agrees {
            let wire = json!({"act":Act::Delegate,"original":draft,"line":line,
                "priority_to":source,"undertaking":"accept","undertaking_basis":line});
            return Some((format!("Open scene: {wire}"), Act::Delegate.effect()));
        }
        if !(agrees || line.ends_with('?') || commitment(&line, "decline")) {
            continue;
        }
        let reply = named_parties::tokens(&line);
        if scene.assigns_self_as_other(&line) || !named_parties::tokens(task).iter().any(|w| w.len()>3 && reply.contains(w)) {
            continue;
        }
        let wire = json!({"act":Act::Respond,"original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), Act::Respond.effect()));
    }
    None
}

// A speaker can paraphrase or omit a detail. If both parties name the
// same thing, swapping perspectives must not make it change hands.
fn changes_owner(source: &[String], spoken: &[String]) -> bool {
    let owner = |w: &str| matches!(w, "my" | "your" | "his" | "her" | "our" | "their" | "its");
    source.windows(2).any(|pair| {
        let expected = match pair[0].as_str() {
            "my" => "your",
            "your" => "my",
            word if owner(word) => word,
            _ => return false,
        };
        spoken
            .windows(2)
            .any(|other| other[1] == pair[1] && owner(&other[0]) && other[0] != expected)
    })
}

// A short possessive can change the people or property in an agreement
// even when every longer word in the answer was in the source.
fn keeps_possessors(source: &[String], spoken: &[String]) -> bool {
    let supported = |from: &[String], by: &[String]| {
        from.windows(2).all(|pair| {
            !matches!(
                pair[0].as_str(),
                "my" | "your" | "his" | "her" | "our" | "its" | "their"
            ) || by.windows(2).any(|other| other == pair)
        })
    };
    supported(source, spoken) && supported(spoken, source)
}

// A player making room for an agreed job is different from asking a
// question about waiting. Continue only that speaker's witnessed duty.
// This never establishes a result, a third party's choice or a transfer.
pub(super) fn take_up_job(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let accepted = scene.open_responsibility.as_deref()?;
    let draft_words = draft.to_lowercase().replace('’', "'");
    if draft.contains(['?', '"', '“', '”']) || !commitment(accepted, "accept") {
        return None;
    }
    let (wait, task) = draft_words.split_once(" while you ")?;
    let task = task.trim().trim_end_matches('.');
    if wait.contains(['.', ';', '!', ',', '\n'])
        || (!chooses_time_passage(wait) && !ends_with_elapsed_interval(wait))
    {
        return None;
    }
    let job = named_parties::tokens(accepted);
    let requested = named_parties::tokens(task);
    if job.get(2) != requested.first()
        || job.len() < 4
        || !matches!(job[1].as_str(), "will" | "ll")
        || job.iter().any(|w| {
            matches!(
                w.as_str(),
                "if" | "unless" | "after" | "before" | "until" | "when" | "but"
            )
        })
    {
        return None;
    }
    if requested.iter().enumerate().any(|(i, w)| {
        // "Ask them" can point back to the just-accepted request.
        // Never substitute a new name, task, condition or audience.
        if i == 1 && requested.len() == 2 && matches!(w.as_str(), "them" | "it") {
            !scene.just_agreed
        } else {
            w.len() > 2 && !job.contains(w)
        }
    }) {
        // Giving the helper time for a different job cannot silently
        // replace the original agreement. Let them ask about the change.
        if !scene.just_agreed || task.contains(['.', ';', '!', ',', '\n']) {
            return None;
        }
        let old = &job[2..];
        let differs = |a: &[String], b: &[String], reply: &[String]| {
            a.iter()
                .any(|w| w.len() > 3 && !b.contains(w) && reply.contains(w))
        };
        if !differs(old, &requested, old) || !differs(&requested, old, &requested) {
            return None;
        }
        let raw = generate(Generation {
            role: Role::Narrator, max_tokens: 75,
            prompt: format!("Your friend just changed your job. Ask them if they want you to {} before you {}. Ask as yourself, using I. One short question.", task, old.join(" ")),
            schema: Some(json!({"type":"object","properties":{"reply":{"type":"string",
                "pattern":"^(Should |Would |Do |Which |Shall |Could |Are |Am |Did |What )[^.!?]{12,132}[?]$"}},
                "required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let line = spoken_line_in_context(&raw, draft, scene, accepted)?;
        let words = named_parties::tokens(&line);
        if !differs(old, &requested, &words)
            || !differs(&requested, old, &words)
            || !words.iter().any(|w| w == "i" || w == "me")
            || scene.assigns_self_as_other(&line)
        {
            return None;
        }
        let wire = json!({"act":Act::Respond,"original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), Act::Respond.effect()));
    }
    for prompt in [
        format!("You agreed: {} Your friend gives you time. What do you start doing? Say it to your friend in one sentence beginning I'm, using the same verb in the present continuous. Do not claim a result or give anyone else's answer.", json!(accepted)),
        format!("Change only the tense of this promise to present continuous beginning I'm. Keep all the other words exactly. {}", json!(accepted)),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, max_tokens: 75,
            prompt,
            schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let Some(line) = spoken_line_in_context(&raw, draft, scene, accepted) else { continue; };
        let spoken = named_parties::tokens(&line);
        let stem = job[2].trim_end_matches('e');
        let underway = spoken.iter().any(|w| w.starts_with(stem) && w.ends_with("ing"))
            || spoken.windows(3).any(|w| w[0] == "starting" && w[1] == "to" && w[2] == job[2]);
        if !commitment(&line,"continue") || stem.len() < 3 || !underway ||
            !job.iter().skip(3).any(|w| w.len()>3 && spoken.contains(w)) ||
            spoken.iter().any(|w| w.len()>2 && !job.contains(w) && !w.ends_with("ing")) ||
            !keeps_possessors(&job, &spoken) || scene.assigns_self_as_other(&line)
        {continue;}
        let wire = json!({"act":Act::Wait,"original":draft,"line":line,
            "undertaking":"continue","undertaking_basis":line});
        return Some((format!("Open scene: {wire}"), Act::Wait.effect()));
    }
    None
}

// A visible move followed by an appeal to the listener has two different
// owners. Keep the first clause as the player's contribution. A decision
// belongs to the addressee only when their own words support it.
fn answer_after_motion(
    scene: &WayfindingScene,
    draft: &str,
    attempt: &str,
    question: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = question.trim();
    let request = match question.split_once(',') {
        Some((name, rest))
            if scene
                .speaker
                .split_whitespace()
                .next()?
                .eq_ignore_ascii_case(name.trim()) =>
        {
            rest.trim()
        }
        _ => question,
    };
    let terms = named_parties::tokens(request);
    if terms.len() < 4
        || terms[1] != "you"
        || !matches!(terms[0].as_str(), "can" | "would" | "will" | "could")
        || matches!(
            terms[2].as_str(),
            "see" | "hear" | "notice" | "feel" | "tell" | "sense" | "have" | "know" | "remember"
        )
    {
        return None;
    }
    let task = &terms[2..];
    // Relative time belongs to the person who set it. Resolve the
    // perspective once, then check the generated clause against it.
    let limit = task
        .iter()
        .position(|w| {
            matches!(
                w.as_str(),
                "until" | "unless" | "before" | "after" | "if" | "while"
            )
        })
        .map(|at| {
            task[at..]
                .iter()
                .map(|w| match w.as_str() {
                    "i" => "you",
                    "my" => "your",
                    "me" => "you",
                    "your" => "my",
                    "you" => "i",
                    other => other,
                })
                .collect::<Vec<_>>()
        });
    let repair = if let Some(bound) = limit.as_ref() {
        format!("Your friend asks: {request}? In your reply, the condition is '{}'. Accept or decline the task in one sentence using I will or I cannot.",bound.join(" "))
    } else {
        format!("Your friend asks: {request}? Give your decision in first person, using 'I will' or 'I cannot' with the verb {}. One plain sentence only.",task[0])
    };
    for prompt in [
        format!("You are {}. {} Your friend just did this: {}. Now they ask you: {}? Respond to the request. Say briefly what you personally will or won't do and why. Leave other decisions to them.",scene.speaker, scene.own_persona,json!(attempt),request),
        repair,
        format!("Your friend asks: {request}? Give a direct first-person decision. Repeat the task including its time limit. Begin with I will or I cannot. Keep it short."),
        format!("\"{request}?\" Reply to this request as yourself. Accept using I will, decline using I cannot, or propose an alternative. Repeat the task in your own words. One short sentence."),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator, prompt, max_tokens: 85,
            schema: Some(json!({"type":"object","properties":{"reply":{"type":"string","maxLength":200}},"required":["reply"],"additionalProperties":false})),
        }).ok()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let first = parsed["reply"].as_str()?.split_inclusive(['.', '?', '!']).next()?.trim();
        let line = if let Some(start) = first.strip_suffix(',') { format!("{start}.") } else { first.to_owned() };
        let Some(line) = spoken_line(&json!({"reply":line}).to_string(),attempt,scene) else {continue;};
        let reply = named_parties::tokens(&line);
        if !reply.contains(&task[0]) || !task.iter().skip(1).any(|w| w.len() > 3 && reply.contains(w))
            || scene.assigns_self_as_other(&line) || scene.unsupported_object(draft,&line).is_some()
            || !reply.iter().any(|word| word == "i") || line.contains(request)
            || limit.as_ref().is_some_and(|bound| !reply.windows(bound.len()).any(|w| w == bound.as_slice()))
        {continue;}
        let mut wire = json!({"act":Act::Delegate,"original":draft,"basis":request,"detail":attempt,"line":line});
        // For a direct answer, the exact first-person clause is already
        // the evidence. A qualified or indirect reply still needs a reading.
        let explicit = ["accept","decline"].into_iter().find(|choice| {
            reply.first().is_some_and(|word| word == "i") && reply.get(2) == task.first()
                && commitment(&line, choice) && !retained_by_player(draft, &line)
                && !reply.iter().any(|w|matches!(w.as_str(),"if"|"unless"|"when"|"but"|"maybe"|"or"))
        });
        let decision = explicit.map(|choice| (choice.to_string(),line.clone()))
            .or_else(|| undertaking(Act::Delegate, &basis(scene), draft, &line, generate));
        if let Some((choice, quote)) = decision {
            wire["undertaking"] = json!(choice);
            wire["undertaking_basis"] = json!(quote);
        } else if commitment(&line,"accept") || commitment(&line,"decline") {
            continue;
        }
        return Some((format!("Open scene: {wire}"), Act::Delegate.effect()));
    }
    None
}

// The person demonstrating something and the person being proposed for
// a job can differ. Consult the public cast only for role resolution. Don't
// import the other person's location, knowledge or an invented acceptance.
fn proposed_helper<'a>(scene: &'a WayfindingScene, question: &str) -> Option<&'a str> {
    let cast = std::iter::once(&scene.speaker)
        .chain(&scene.present_helpers)
        .chain(scene.exits.iter().flat_map(|(_, people)| people))
        .map(String::as_str);
    let (name, _) = locallore::engine::Engine::named_work_actor(question, cast)?;
    (name != scene.speaker).then_some(name)
}

fn discuss_placement(
    scene: &WayfindingScene,
    draft: &str,
    lead: &str,
    question: &str,
    helper: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let name = helper.split_whitespace().next()?;
    let topic = named_parties::tokens(draft);
    // The speaker's name is a vocative, not a request to address
    // themselves. Keep the complete draft on the event.
    let question = question.trim();
    let request = match question.split_once(',') {
        Some((name, rest))
            if scene
                .speaker
                .split_whitespace()
                .next()?
                .eq_ignore_ascii_case(name.trim()) =>
        {
            rest.trim()
        }
        _ => question,
    };
    for prompt in [
        format!("I show you my idea: {lead}. {request}? Suggest one adjustment to my method that would help {name} if they try it. Speak to me in one practical sentence under 18 words."),
        format!("You are {}. I show you this: {lead}. My proposal: {request}? Nobody has agreed yet. Suggest how to test the idea using one detail of the demonstration. One short sentence.", scene.speaker),
    ] {
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt,
            schema: Some(json!({"type":"object","additionalProperties":false,
                "properties":{"reply":{"type":"string","maxLength":220}},"required":["reply"]})),
            max_tokens: 100,
        }).ok()?;
        let Some(line) = spoken_line(&raw, draft, scene) else { continue };
        let words = named_parties::tokens(&line);
        if line.len() > 200 || !spoken_question::displayable_speech(&line, &scene.own_persona)
            || scene.assigns_self_as_other(&line)
            || !words.iter().any(|w| w.len() > 3 && topic.contains(w) && !w.eq_ignore_ascii_case(name))
        {
            continue;
        }
        // A suggestion can mention a helper without making a second,
        // unsupported assertion about what they have already done.
        if line.split_inclusive(['.', '!', '?', ';']).any(|clause| {
            let part = named_parties::tokens(clause);
            part.windows(2).any(|pair| pair[0].eq_ignore_ascii_case(name)
                && matches!(pair[1].as_str(), "is" | "has" | "was" | "did" | "will"))
                && !clause.ends_with('?')
        }) {
            continue;
        }
        let status = division::ask_model(
            format!("A proposed job for {name} is still open. Assess this reply: {}. advice means a possibility, opinion, invitation or suggestion. claim means it says {name} is already acting, has agreed, or will definitely act.", json!(line)),
            "kind", &["advice", "claim"], 14, generate,
        )?;
        if status == "advice" {
            return Some(line);
        }
    }
    None
}

// A first-person move followed by a question may be asking the
// listener to judge a physical attempt, not to invent a line of fiction.
pub(super) fn assess_attempt(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let text = draft.trim().strip_suffix('?')?;
    let (lead, question) = text.rsplit_once(['.', '!', ';', '\n'])?;
    // A short lead-in can precede the action. Keep all clauses for
    // classification and the saved statement, and use the actual move
    // rather than the introduction when repairing an answer.
    let lead = lead.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ';' | '!'));
    let attempt = lead.rsplit(['.', '!', ';', '\n']).next()?.trim();
    if !attempt.to_ascii_lowercase().starts_with("i ")
        || lead.contains(['?', '"', '“', '”'])
        || question.trim().is_empty()
        || improv::played_as(lead).is_some()
        || improv::rethinking(lead)
        || chooses_time_passage(draft)
    {
        return None;
    }
    if let Some(text) = improv::continue_part(scene, draft, lead, question, &mut generate) {
        return Some((text, Act::Respond.effect()));
    }
    let intent = generate(Generation {
        role: Role::Director,
        prompt: format!("Classify the full turn {}. physical means the player describes a visible attempt now AND asks what you think of it. Other cases including a request to perform, a promise, future, fictional scene, asking for a line, movement to another place, borrowing or using equipment are other.", json!(draft)),
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":["physical","other"]}},"required":["kind"]})),
        max_tokens: 16,
    }).ok()?;
    if serde_json::from_str::<Value>(&intent).ok()?["kind"] != "physical" {
        return None;
    }
    // Even if the director sees a tangible method in the proposal, a
    // conditional or negative first-person clause has not happened.
    let words = lead.to_lowercase().replace('’', "'");
    let tentative = words.split_whitespace().any(|word| {
        matches!(
            word,
            "might" | "would" | "could" | "will" | "if" | "unless" | "never" | "not"
        ) || word.ends_with("n't")
    });
    if !tentative {
        if let Some(line) = super::opening_question::assess_change(scene, draft, &mut generate) {
            let wire = json!({"act":Act::Observe,"original":draft,"basis":draft,"line":line});
            return Some((format!("Open scene: {wire}"), Act::Observe.effect()));
        }
        if let Some((action, body, count)) = locallore::engine::Engine::direct_touch(lead) {
            let past = locallore::engine::Engine::touch_past(&action)?;
            let prompt = format!(
                "You felt a cue. You {past} my {body} {count}. {}? What would you take it to mean? Give a short personal interpretation in first person, one sentence.",
                question.trim(),
            );
            if let Some(line) = super::division::utter_with_minimum(prompt, 3, &mut generate)
                .filter(|line| {
                    let words = named_parties::tokens(line);
                    words.iter().any(|w| w == "i" || w == "my")
                        && !words.windows(2).any(|p| {
                            p[0] == "your" && p[1] == body
                                || p[0] == "i" && p[1].starts_with(&action)
                        })
                        && !scene.assigns_self_as_other(line)
                        && !super::spoken_question::echoes_player(draft, line)
                        && super::spoken_question::displayable_speech(line, &scene.own_persona)
                        && !line.ends_with([',', ';', ':'])
                })
            {
                let wire = json!({"act":Act::Observe,"original":draft,"basis":draft,"line":line});
                return Some((format!("Open scene: {wire}"), Act::Observe.effect()));
            }
        }
        if let Some(helper) = proposed_helper(scene, question) {
            let line = discuss_placement(scene, draft, lead, question, helper, &mut generate)?;
            let wire = json!({"act":Act::Observe,"original":draft,"basis":draft,"line":line});
            return Some((format!("Open scene: {wire}"), Act::Observe.effect()));
        }
        if let Some(reply) = answer_after_motion(scene, draft, attempt, question, &mut generate) {
            return Some(reply);
        }
        if let Some(line) =
            super::spoken_question::check_perception(scene, draft, attempt, &mut generate)
        {
            let wire = json!({"act":Act::Observe,"original":draft,"basis":draft,"line":line});
            return Some((format!("Open scene: {wire}"), Act::Observe.effect()));
        }
    }
    if let Some(line) =
        super::spoken_question::unverified_count(scene, draft, question, &mut generate)
    {
        let wire = json!({"act":Act::Respond,"original":draft,"line":line});
        return Some((format!("Open scene: {wire}"), Act::Respond.effect()));
    }
    let stance = if tentative {
        "Discuss the possibility only. They haven't performed it."
    } else {
        "Mention something they just did."
    };
    let concern = scene
        .division
        .as_ref()
        .filter(|role| role.speaker == scene.speaker)
        .map(|role| role.answer.as_str());
    // A short follow-up can omit the object entirely. The preceding
    // gesture is useful here, but its trailing question is not a fact
    // about the people named in it. Keep only the shared action clause.
    let earlier = scene
        .shared_cue_context
        .first()
        .filter(|_| {
            scene.after_demonstration == 0
                && scene.last_shared_movement.is_some()
                && attempt.split_whitespace().count() <= 5
                && question.split_whitespace().count() <= 6
        })
        .and_then(|s| {
            s.split_inclusive(['.', '!', ';', '?'])
                .rev()
                .find(|part| !part.ends_with('?') && part.trim_start().starts_with("I "))
        });
    // A real action in the first sentence can be followed by a possible
    // use. Asking about that use is not evidence of an effect. Keep the
    // two clauses in different roles when asking for an assessment.
    let query = named_parties::tokens(question);
    // A demonstrative can point to the action just taken while
    // asking about an effect that has not yet been established.
    // A named person's future decision remains theirs.
    let prediction = query.first().is_some_and(|w| w == "will")
        && query
            .get(1)
            .is_some_and(|w| matches!(w.as_str(), "this" | "it" | "that"));
    let proposal = query
        .first()
        .is_some_and(|w| matches!(w.as_str(), "could" | "might" | "would" | "should"));
    let asks_method = query
        .get(1)
        .is_some_and(|w| matches!(w.as_str(), "could" | "might" | "would" | "should"))
        && query
            .first()
            .is_some_and(|w| matches!(w.as_str(), "what" | "how" | "where"));
    let proposed_use = !tentative && (proposal || asks_method || prediction);
    // Describe the effect as a goal. Replaying a yes/no question as
    // the final instruction often makes the speaker simply affirm it.
    let prediction_goal = if query.len() > 2 {
        query[2..].join(" ")
    } else {
        question.trim().to_owned()
    };
    let advice = (!tentative && prediction).then(|| format!(
        "Setup already in place: {}. My question is about the effect: can this {}? Give one short instruction. What should I look or listen for to judge that effect?",
        json!(attempt), prediction_goal
    )).or_else(|| (!tentative).then(|| paired_advice(scene, lead, question, &mut generate)).flatten())
        .or_else(|| earlier.filter(|_| !tentative).map(|before| format!(
            "Look at these two frames of an experiment. Frame 1: {} Frame 2: {}. {}? Reply in one sentence, beginning with Your and describing a physical detail.",
            before.trim(), attempt.replacen("I ", "You ", 1), question.trim(),
        )));
    if !tentative && advice.is_none() && concern.is_none() {
        if let Some(line) = recommend(scene, draft, question, &mut generate) {
            let wire = json!({"act":Act::Observe,"original":draft,"basis":draft,"line":line});
            return Some((format!("Open scene: {wire}"), Act::Observe.effect()));
        }
    }
    if !tentative && proposal && advice.is_none() {
        // Invite a check of the possible use. Asking for a check allows
        // uncertainty without assigning the player another task.
        let prompt = format!(
            "You play {}. Here's my idea: {}. Suggest a first step in the form of a question to me, proposing what to try with the object. For example ask where to put it or which part we should try first. Do not repeat my question.",
            scene.speaker, json!(draft),
        );
        if let Some(line) = super::free_voice::single_question(prompt, &mut generate) {
            let anchors = detail_phrases(draft);
            let reply = named_parties::tokens(&line);
            if anchors.iter().any(|a| {
                named_parties::tokens(a)
                    .iter()
                    .any(|t| t.len() > 2 && reply.contains(t))
            }) && !scene.assigns_self_as_other(&line)
                && scene.unsupported_object(draft, &line).is_none()
                && !super::spoken_question::echoes_player(draft, &line)
                && !line
                    .to_lowercase()
                    .contains(&question.trim().to_lowercase())
                && super::spoken_question::displayable_speech(&line, &scene.own_persona)
            {
                let wire = json!({"act":Act::Observe,"original":draft,"basis":draft,"line":line});
                return Some((format!("Open scene: {wire}"), Act::Observe.effect()));
            }
        }
    }
    let advice = advice.or_else(|| (!tentative && asks_method).then(|| {
        if query.get(2).is_some_and(|w| w == "you") {
            format!(
                "You are {}. I say: {}. My question to you is: {}? Tell me how you personally would do it. Speak in the first person in one short sentence. Leave the decision to the person concerned.",
                scene.speaker, json!(lead), question.trim(),
            )
        } else {
            format!(
                "As {}, answer my question: {}? What I have done so far: {}. Give one practical suggestion in a short sentence, including a specific means or action. No recap and no invented result.",
                scene.speaker, question.trim(), json!(lead),
            )
        }
    })).or_else(|| proposed_use.then(|| format!(
        "I have done just this: {}. My question: {}? Propose a simple test I could try next to find out the answer, using this material. Give a single short instruction to me starting with Try.",
        json!(lead), question.trim()
    )));
    let schema = if advice.is_some() {
        json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","pattern":r"^[^?!.\n]{10,140}[.!]$"}},"required":["reply"]})
    } else {
        json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":184}},"required":["reply"]})
    };
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt: advice.unwrap_or_else(|| format!("You are {} in {}. Your last terms: {}. A friend describes THEIR OWN attempt: {}. They ask {}? Answer that question directly. Address the friend as you. Describe what you see happening as a result, without taking credit for their actions. {stance} Suggest one adjustment if needed. No final verdict or other people's choices. One short spoken sentence in JSON reply.", scene.speaker, scene.here, json!(concern), json!(lead), question.trim())),
        schema: Some(schema.clone()),
        max_tokens: 85,
    }).ok()?;
    // Echo detection against the whole turn misses a verbatim question
    // after an action. Retry just the judgment without changing the act.
    let responds = |line: &String| {
        let lower = line.to_lowercase();
        !scene.assigns_self_as_other(line)
            && !line
                .trim_end_matches(['.', '!', '?'])
                .ends_with(char::is_whitespace)
            && !lower.contains(&question.trim().to_lowercase())
            && !lower.contains("the friend ")
            && !lower.contains("the friend’s ")
            && !lower.contains("the friend's ")
            && !lower.contains("your friend ")
    };
    // A confident yes or no answers a different question from how
    // the player could tell. Give the model another chance to propose
    // an observation, without upgrading a hypothesis to a finding.
    // If the answer only picks up the setup, restate the aim once.
    // The retry can still paraphrase it freely.
    let relevant = |line: &String| {
        if !prediction || tentative {
            return true;
        }
        let reply = named_parties::tokens(line);
        if matches!(reply.first().map(String::as_str), Some("yes" | "no")) {
            return false;
        }
        let mut focus = query
            .iter()
            .skip(2)
            .filter(|term| term.len() > 2 && *term != "the");
        focus.clone().next().is_none()
            || focus.any(|term| reply.iter().any(|word| word.starts_with(term)))
    };
    let first = spoken_line(&raw, draft, scene).filter(responds);
    let line = first.filter(relevant).or_else(|| {
        // When an assessment abstains, don't invent advice over a
        // possible handoff. Keep the whole draft for work negotiation.
        let terms = named_parties::tokens(question);
        let names_helper = scene.present_helpers.iter().any(|person| {
            person.split_whitespace().next().is_some_and(|name|
                terms.iter().any(|term| term.eq_ignore_ascii_case(name)))
        });
        if tentative || names_helper { return None; }
        // Keep the actual experiment in the repair. Recasting the
        // question as a request for advice made the model report what
        // a third party wanted to know instead of judging the effect.
        // A previous suggestion can swamp a new question. Keep the speaker
        // and the present move together; don't force a sentence boundary
        // that can cut off a longer answer in the middle of a phrase.
        if prediction {
            let mut suggest = |prompt| {
                let raw = generate(Generation {
                    role: Role::Narrator,
                    prompt,
                    schema: Some(schema.clone()),
                    max_tokens: 85,
                }).ok()?;
                spoken_line(&raw, draft, scene).filter(responds)
            };
            let check = suggest(format!("Setup already in place: {}. The aim is to {}. Give one short instruction. What should I look or listen for to judge that effect?", json!(attempt), prediction_goal));
            if check.as_ref().is_some_and(relevant) {
                return check;
            }
            // A different test is still useful if the speaker can't
            // explain the effect. Allow paraphrases on this last pass.
            let adjustment = suggest(format!("I just did this: {}. I ask you: {}? Tell me how to test it by making one small change. Start with Try. One short sentence, no more than twelve words. Plain speech.", json!(attempt), question.trim()));
            if adjustment.as_ref().is_some_and(relevant) {
                return adjustment;
            }
            return check.or(adjustment);
        }
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: format!(
                "You're {} at the {}. Someone shows you a movement. Answer the question by giving one concrete suggestion that uses their gesture. Keep it to one short sentence.\n{}",
                scene.speaker, scene.here, draft,
            ),
            schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","maxLength":198}},"required":["reply"]})),
            max_tokens: 85,
        }).ok()?;
        spoken_line(&raw, draft, scene).filter(responds)
    })?;
    let act = if tentative {
        Act::Respond
    } else {
        Act::Observe
    };
    let wire = json!({"act":act,"original":draft,"basis":draft,"line":line});
    Some((format!("Open scene: {wire}"), act.effect()))
}
