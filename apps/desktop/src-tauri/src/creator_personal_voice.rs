//! Invite the person in front of the player to speak for themselves, or
//! answer something everyone in this conversation actually heard.
use super::*;
use locallore::host::creator_voice::WayfindingScene;
#[path = "creator_witness_voice.rs"]
mod witness_voice;

pub(super) fn interpret(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    mut generate: impl FnMut(Generation) -> Result<String, Fallback>,
    checked: impl Fn(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let tokens: Vec<_> = draft.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty()).map(str::to_lowercase).collect();
    let has = |set: &[&str]| tokens.iter().any(|word| set.contains(&word.as_str()));
    let asks = has(&["you", "your", "yourself"]) || tokens.first().is_some_and(|w| w == "please");
    let expresses = has(&["word", "words", "mean", "meant", "choose", "choice", "rather",
        "prefer", "name", "call", "title", "describe", "explain", "yourself", "speak", "label",
        "caption", "like", "say", "tell", "think", "draw", "drew", "introduce", "read", "repeat", "quote"]);
    // The player can propose a job and offer to be the messenger themselves.
    // Their own later speech clause does not ask this witness to repeat anyone.
    let lower = draft.to_lowercase();
    if let Some(split) = [" while i ", " and i ", " so i ", " while i'll ", " then i'll "].iter()
        .filter_map(|s| lower.find(s)).min() {
        let request = &lower[..split];
        let player_part = &lower[split..];
        if ["would you", "could you", "will you", "can you"].iter().any(|s|request.contains(s))
            && ![" tell ", " say ", " repeat ", " explain ", " describe ", " choose ", " prefer ", " rather "].iter().any(|s|request.contains(s))
            && [" tell ", " ask ", " let ", " say ", " explain ", " share ", " report "].iter().any(|s|player_part.contains(s)) {
            return None;
        }
    }
    let heard = scene.personal_words.as_ref();
    if !asks || !(expresses || heard.is_some() && draft.contains('?')) {
        return None;
    }
    // A word such as "say" may instead be part of a proposed job, movement
    // or question about evidence. Preserve the other interpreters in that case.
    let context = heard.map(|(_, who, words)| format!("{who} said: {words}")).unwrap_or_default();
    let modes = if heard.is_some() { vec!["own", "answer", "other"] } else { vec!["own", "other"] };
    let classify = Generation {
        role: Role::Director,
        prompt: format!("Choose the visitor's intention. Own = asks THIS speaker to express their own meaning, name or preference. Answer = asks this speaker to respond to another person's earlier words. Other = practical advice, a physical job, another person's intentions or unrelated discussion. Speaker: {}. Earlier words shared here: {}. Visitor: {}", scene.speaker, context, json!(draft)),
        max_tokens: 25,
        schema: Some(json!({"type":"object","additionalProperties":false,"properties":{"kind":{"enum":modes}},"required":["kind"]})),
    };
    let direct_meaning = tokens.windows(2).any(|pair| matches!(
        (pair[0].as_str(),pair[1].as_str()), ("you","mean")|("you","meant")|("your","interpretation")|("your","preference")));
    let asks_to_revoice = heard.is_some_and(|(_,name,_)|name!=&scene.speaker)
        && has(&["introduce","repeat","recount","quote","read","announce","say","tell"])
        && has(&["she","he","they","their","her","his","heard","earlier","words","choice","chose","picked"]);
    let kind = if direct_meaning { "own".into() } else if asks_to_revoice { "answer".into() } else {
        let raw = generate(classify).ok()?;
        serde_json::from_str::<Value>(&raw).ok()?["kind"].as_str()?.to_owned()
    };
    let (basis, expected) = match kind.as_str() {
        "own" => (None, "In their own words"),
        "answer" => (Some(heard?.0), "Answered a witnessed choice"),
        _ => return None,
    };
    let history = heard.filter(|_|basis.is_some()).map(|(_,who,words)| {
        if who == &scene.speaker {format!("Earlier you said: {words}")}
        else {format!("You were there when {who} said: {words}. The words were theirs. You may use what you heard.")}
    }).unwrap_or_default();
    let prompt = format!(
        "You are {} at {}. {} {}\nSomeone has come to talk with you: {}\nSpeak in the first person. Give a short, concrete reply. A specific shape, place or name is easier to use than a lesson or metaphor. Answer their actual question aloud. Only speak for yourself.",
        scene.speaker, scene.here, scene.own_persona, history, json!(draft)
    );
    // Generate a spoken line rather than a JSON explanation of the classifier.
    // The opening constraint discourages narrator stage directions; the content
    // and even whether to voice a preference remain the speaker's choices.
    let generation = Generation {
        role: Role::Narrator, prompt, max_tokens: 80,
        schema: Some(json!({"type":"object","additionalProperties":false,
            "properties":{"text":{"type":"string","pattern":r"^(I |My |It |To me, |For me, |The |I'd |I'll |I'm |I'd rather |She |He |They |That's |Let |We |Maybe |Please |No, |Yes, )[A-Za-z][^.!?\n]{4,123}[.!?]$"}},
            "required":["text"]})),
    };
    let other = heard.filter(|(_, who, _)| basis.is_some() && who != &scene.speaker);
    let line = if let Some((_, who, words)) = other.filter(|_| asks_to_revoice) {
        witness_voice::answer(scene, draft, who, words, &mut generate)?
    } else {
        let raw = generate(generation).ok()?;
        let first = spoken_question::spoken_reply(&raw, draft, &scene.speaker)?;
        if let Some((_, who, words)) = other.filter(|(_, _, words)| witness_voice::same_statement(words, &first)) {
            witness_voice::answer(scene, draft, who, words, &mut generate)?
        } else {
            first
        }
    };
    let label = if basis.is_some() { "Answer the choice you heard" } else { "Give them the floor" };
    let text = format!("Open scene: {}", json!({
        "act":"respond","original":draft,"line":line,"personal_words":{"answering":basis}
    }));
    if text.len() > locallore::contracts::MAX_TEXT_BYTES || checked(&text, label).as_deref() != Some(expected) {
        return None;
    }
    Some(CreatorInterpretation::LocalModel {
        candidate: CreatorActionCandidate { text, label: label.into() },
        model_profile: profile.into(),
    })
}
