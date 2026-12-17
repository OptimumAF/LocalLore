//! Player-supplied stage business. A witness sees the motion, not proof
//! that a sound reached anyone or that the intended image was understood.
use super::*;
const CUE: &str = "Expressive gesture";

#[derive(Clone, PartialEq, Eq)]
pub struct ExpressiveCue {
    pub motion: String,
    pub image: String,
    pub recalled: Option<u64>,
    pub stage: Option<(String, u64)>,
}

fn tokens(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
}
fn body(w: &str) -> bool {
    matches!(
        w.trim_end_matches('s'),
        "finger"
            | "fingertip"
            | "knuckle"
            | "palm"
            | "thumb"
            | "hand"
            | "wrist"
            | "elbow"
            | "arm"
            | "sleeve"
            | "cuff"
            | "shoulder"
            | "knee"
            | "lip"
            | "heel"
            | "foot"
            | "feet"
            | "toe"
            | "tongue"
            | "cheek"
            | "nail"
            | "chin"
    )
}

fn performance(draft: &str) -> Option<(&str, ExpressiveCue)> {
    let text = draft.trim();
    let lower = text.to_ascii_lowercase();
    let (at, join) = [
        " to sound like ",
        " to look like ",
        " to imitate ",
        " to mimic ",
        " to suggest ",
        " to evoke ",
        " in imitation of ",
        " like ",
        " as if ",
    ]
    .into_iter()
    .filter_map(|j| lower.find(j).map(|i| (i, j)))
    .min_by_key(|(i, _)| *i)?;
    let before = &lower[..at];
    let start = before
        .rmatch_indices("i ")
        .find(|(i, _)| *i == 0 || before[..*i].ends_with(char::is_whitespace))?
        .0;
    let action = before[start + 2..].trim();
    let prefix = text[..start]
        .trim()
        .trim_end_matches([',', '.', ';', '!'])
        .trim_end();
    let prefix = prefix
        .strip_suffix(" and")
        .or_else(|| prefix.strip_suffix(" while"))
        .unwrap_or(prefix)
        .trim_end_matches(',');
    let image = text[at + join.len()..]
        .split(['.', '!', '?', ',', ';', '\n'])
        .next()?
        .trim();
    if action.is_empty()
        || action.len() > 120
        || image.is_empty()
        || image.len() > 72
        || !action
            .chars()
            .chain(image.chars())
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\'' | '’'))
        || !tokens(action).any(body)
        || !tokens(action).any(|w| w == "my")
        || tokens(action).any(|w| {
            matches!(
                w,
                "never"
                    | "not"
                    | "if"
                    | "unless"
                    | "might"
                    | "would"
                    | "should"
                    | "could"
                    | "can"
                    | "want"
                    | "pretend"
                    | "imagine"
                    | "promise"
                    | "plan"
                    | "try"
                    | "refuse"
                    | "stop"
                    | "won"
                    | "don"
                    | "did"
                    | "will"
                    | "ask"
                    | "told"
                    | "said"
                    | "give"
                    | "take"
                    | "borrow"
                    | "return"
                    | "sign"
                    | "unlock"
                    | "use"
                    | "spend"
                    | "pay"
                    | "leave"
                    | "steal"
                    | "hurt"
                    | "cut"
            )
        })
        || tokens(&image.to_lowercase()).any(|w| matches!(w, "and" | "then" | "you" | "i" | "we"))
    {
        return None;
    }
    let mut words = action.split_whitespace();
    let verb = words.next()?;
    if body(verb) || verb.contains(['\'', '’']) || verb.ends_with("ed") {
        return None;
    }
    let motion = std::iter::once(verb)
        .chain(words.map(|w| if w == "my" { "your" } else { w }))
        .collect::<Vec<_>>()
        .join(" ");
    Some((
        prefix,
        ExpressiveCue {
            motion,
            image: image.into(),
            recalled: None,
            stage: None,
        },
    ))
}

impl Engine {
    pub(crate) fn expressive_cue(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<ExpressiveCue> {
        if !audience.contains(speaker)
            || self.state.actors.get(speaker)?.location
                != self.state.actors.get(&self.seed.player)?.location
        {
            return None;
        }
        if let Some((prefix, mut cue)) = performance(draft) {
            if !prefix.is_empty() {
                cue.stage = Some(self.stage_followthrough(speaker, audience, prefix)?);
            }
            return Some(cue);
        }
        let lower = draft.to_lowercase();
        if !lower.trim_end().ends_with('?')
            || !tokens(&lower)
                .any(|w| matches!(w, "what" | "how" | "remember" | "recall" | "describe"))
            || tokens(&lower).any(|w| {
                matches!(
                    w,
                    "if" | "should" | "would" | "could" | "will" | "let" | "tell" | "ask"
                )
            })
        {
            return None;
        }
        let specific = tokens(&lower).any(body);
        if !specific
            && !tokens(&lower).any(|w| {
                matches!(
                    w,
                    "imitating"
                        | "imitate"
                        | "mimicking"
                        | "mimic"
                        | "gesture"
                        | "sound"
                        | "miming"
                        | "resemble"
                        | "remind"
                )
            })
        {
            return None;
        }
        for receipt in self.receipts().iter().rev() {
            for event in receipt.events() {
                if !audience.is_subset(event.witnesses())
                    || !event.witnesses().contains(&self.seed.player)
                {
                    continue;
                }
                let Effect::CreatorDialogue(fx) = event.outcome() else {
                    continue;
                };
                let Some(g) = fx
                    .gameplay
                    .iter()
                    .find(|g| g.title == CUE && g.demonstration.is_some())
                else {
                    continue;
                };
                let (wire, _, _) = receipt.request().intent.addressed_dialogue()?;
                let original = parse(wire).ok()?;
                let (_, mut cue) = performance(&original.original)?;
                if specific
                    && !tokens(&lower).filter(|w| body(w)).any(|term| {
                        tokens(&cue.motion)
                            .any(|w| w.trim_end_matches('s') == term.trim_end_matches('s'))
                    })
                {
                    continue;
                }
                cue.recalled = Some(g.source);
                return Some(cue);
            }
        }
        None
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    act: Act,
    expressive_cue: String,
    original: String,
    line: String,
}

pub(super) fn accept(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let p: Wire = serde_json::from_str(text.strip_prefix(PREFIX).ok_or(Error::Rule)?)
        .map_err(|_| Error::Rule)?;
    let cue = engine
        .expressive_cue(speaker, audience, &p.original)
        .ok_or(Error::Rule)?;
    let line = p.line.trim();
    if p.act != Act::Respond
        || cue.motion != p.expressive_cue
        || (cue.recalled.is_some() && !line.starts_with(&format!("I saw you {}.", cue.motion)))
        || !(8..=310).contains(&line.chars().count())
        || line.chars().any(char::is_control)
        || line.contains(['*', '[', ']', '<', '>', '"'])
    {
        return Err(Error::Rule);
    }
    let mut turn = GameplayTurn::recall(&p.original, recipe);
    turn.social_reply = true;
    if let Some(prior) = cue.recalled {
        turn.record(
            CreatorGameplayKind::Lead,
            "Recalled gesture",
            line,
            source,
            Some(prior),
        );
    } else {
        turn.input_kind = CreatorInputKind::Mixed;
        let detail = format!("You {} to suggest {}.", cue.motion, cue.image);
        turn.record(CreatorGameplayKind::Performed, CUE, &detail, source, None);
        turn.effects.last_mut().ok_or(Error::Rule)?.demonstration =
            Some(format!("you {}", cue.motion));
        let dir = state.direction.get_or_insert_with(Default::default);
        dir.source = source;
        dir.next = line.into();
        if let Some((result, basis)) = cue.stage {
            if !line.starts_with(&result) {
                return Err(Error::Rule);
            }
            turn.record(
                CreatorGameplayKind::Performed,
                "Played the next turn",
                &result,
                source,
                Some(basis),
            );
            dir.decision = result;
        } else {
            dir.decision = detail
        }
    }
    if state.open_scenes.len() >= 32 {
        state.open_scenes.remove(0);
    }
    state.open_scenes.push(SceneBeat {
        source,
        act: p.act,
        speaker: speaker.into(),
        audience: audience.clone(),
        location: engine.state.actors[speaker].location.clone(),
        line: line.into(),
        detail: None,
        purpose: None,
    });
    turn.reply = Some(line.into());
    Ok(turn)
}
