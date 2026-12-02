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

pub(super) fn answer(
    scene: &WayfindingScene,
    draft: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<(String, &'static str)> {
    let question = draft.trim().strip_suffix('?')?;
    if question.contains(['?', '!', '.', ';', '\n']) {
        return None;
    }
    let normalized = question
        .to_lowercase()
        .replace("who’s", "who is")
        .replace("who's", "who is");
    let mut words = tokens(&normalized);
    if !matches!(words.next()?, "who" | "what") {
        return None;
    }
    let anchors: Vec<_> = words.filter(|word| !connective(word)).collect();
    if anchors.len() < 2 {
        return None;
    }
    let mut possible = opening_sentences(scene.current_place.as_deref()?)
        .filter_map(|fact| Some((fact, subject_in(fact, &anchors)?)));
    let (fact, subject) = possible.next()?;
    if possible.next().is_some() {
        return None;
    }
    // Old dialogue might express uncertainty, or the situation may since
    // have changed. Either way the visible opening remains an attributed,
    // time-bounded observation, not a new check of the present situation.
    let first_name = scene.speaker.split_whitespace().next().unwrap_or("");
    let is_speaker =
        subject.eq_ignore_ascii_case(&scene.speaker) || subject.eq_ignore_ascii_case(first_name);
    let spoken = ["The ", "An ", "A "]
        .iter()
        .find(|prefix| subject.starts_with(**prefix))
        .map(|prefix| format!("{}{}", prefix.to_lowercase(), &subject[prefix.len()..]))
        .unwrap_or_else(|| subject.to_string());
    let options = match (is_speaker, scene.recent.is_empty()) {
        (true, true) => vec!["That was me.".to_owned(), "I did.".to_owned()],
        (true, false) => vec![
            "That was me at the start.".to_owned(),
            "At the start, I did.".to_owned(),
        ],
        (false, true) => vec![format!("{subject}."), format!("That was {spoken}.")],
        (false, false) => vec![
            format!("{subject}, when we got here."),
            format!("At the start, it was {spoken}."),
        ],
    };
    let prompt = format!("You are {} at {}. The scene began with this recorded fact: {}. The visitor asks {}. Who or what did that in the opening? Choose one spoken answer identifying the grammatical subject. Each option answers the same established fact. Recall the opening only. This does not claim that a new check happened or that the situation is unchanged.",
        scene.speaker, scene.here, json!(fact), json!(draft));
    let raw = generate(Generation {role:Role::Narrator, prompt, max_tokens:52,
        schema:Some(json!({"type":"object","properties":{"answer":{"enum":options}},"required":["answer"],"additionalProperties":false}))}).ok()?;
    let response: Value = serde_json::from_str(&raw).ok()?;
    let line = response["answer"].as_str()?;
    if !options.iter().any(|s| s == line) {
        return None;
    }
    let wire = json!({"act":"respond","basis":fact,"line":line,"original":draft});
    Some((format!("Open scene: {wire}"), "Ask about the opening"))
}
