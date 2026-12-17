//! Player-supplied stage business. A witness sees the motion, not proof
//! that a sound reached anyone or that the intended image was understood.
use super::*;
const CUE: &str = "Expressive gesture";
const DISCUSSION: &str = "Discussed a gesture";
const RESPONSE: &str = "Answered the cue";

#[derive(Clone, PartialEq, Eq)]
pub enum CueReply {
    React,
    Discuss,
    RecalledDiscussion,
    Remember,
    Improvise(String),
    Quote(String),
}

#[derive(Clone, PartialEq, Eq)]
pub struct ExpressiveCue {
    pub reply: CueReply,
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
    let mut action_start = start + 2;
    // A coordinated verb can share the first clause's subject.
    if let Some((movement, continuation)) = before[action_start..].rsplit_once(" and ") {
        if !tokens(movement).any(body) && tokens(continuation).any(body) {
            action_start += movement.len() + 5;
        }
    }
    let action = before[action_start..].trim();
    let prefix = if action_start == start + 2 {
        &text[..start]
    } else {
        &text[..action_start - 5]
    };
    let prefix = prefix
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
            reply: CueReply::React,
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
        let lower = draft.trim().to_lowercase().replace('’', "'");
        for prefix in [
            "i won't ",
            "i will not ",
            "i refuse to ",
            "i don't ",
            "what if i ",
            "should i ",
            "could i ",
        ] {
            if let Some(words) = lower.strip_prefix(prefix) {
                let (_, mut cue) = performance(&format!("I {words}"))?;
                cue.reply = CueReply::Discuss;
                return Some(cue);
            }
        }
        if let Some((prefix, mut cue)) = performance(draft) {
            if !prefix.is_empty() {
                cue.stage = Some(self.stage_followthrough(speaker, audience, prefix)?);
            }
            return Some(cue);
        }
        let has = |terms: &[&str]| tokens(&lower).any(|w| terms.contains(&w));
        let asks_for_words = lower.trim_end().ends_with('?')
            && has(&["what", "how", "recall", "repeat", "remember"])
            && has(&["you", "your"])
            && has(&[
                "turn",
                "verse",
                "line",
                "response",
                "beat",
                "reply",
                "sang",
                "sing",
                "improvise",
                "sounded",
            ])
            && !has(&[
                "could", "would", "might", "if", "should", "will", "not", "didn", "my",
            ]);
        let offers_floor = !has(&[
            "if", "not", "no", "never", "don", "stop", "unless", "won", "without", "before",
            "instead", "leave", "what", "how", "why", "wait", "rather",
        ]) && (lower.contains("your turn")
            || lower.contains("you go first")
            || (has(&["you", "your"])
                && has(&[
                    "beat",
                    "verse",
                    "line",
                    "rhythm",
                    "sound",
                    "part",
                    "cue",
                    "improvise",
                    "solo",
                ])
                && has(&[
                    "take",
                    "first",
                    "answer",
                    "add",
                    "give",
                    "sing",
                    "start",
                    "try",
                    "improvise",
                    "play",
                    "invent",
                    "make",
                ])));
        let checks_performance = lower.ends_with('?')
            && has(&["did", "have", "was", "were"])
            && has(&["i", "me", "my"])
            && has(&[
                "perform",
                "performed",
                "make",
                "made",
                "play",
                "played",
                "show",
                "shown",
                "demonstrate",
                "demonstrated",
                "try",
                "tried",
            ])
            && has(&[
                "beat", "gesture", "sound", "it", "that", "rhythm", "motion", "movement",
            ])
            && !has(&["if", "would", "could"]);
        if asks_for_words || offers_floor || checks_performance {
            // Only build on a performance shared in this room with the same
            // speaker. Don't volunteer someone else's private reply.
            let history = self.state.creator.as_ref()?;
            let beat = history.open_scenes.last()?;
            if beat.speaker != speaker
                || beat.location != self.state.actors.get(speaker)?.location
                || !audience.is_subset(&beat.audience)
            {
                return None;
            }
            let event = self
                .receipts()
                .last()?
                .events()
                .iter()
                .find(|e| e.sequence() == beat.source)?;
            if !audience.is_subset(event.witnesses())
                || !event.witnesses().contains(&self.seed.player)
            {
                return None;
            }
            let Effect::CreatorDialogue(fx) = event.outcome() else {
                return None;
            };
            let effect = fx.gameplay.iter().find(|g| {
                matches!(
                    g.title.as_str(),
                    CUE | "Recalled gesture" | RESPONSE | DISCUSSION
                )
            })?;
            if effect.title == DISCUSSION {
                if !checks_performance {
                    return None;
                }
                return Some(ExpressiveCue {
                    reply: CueReply::RecalledDiscussion,
                    motion: String::new(),
                    image: String::new(),
                    stage: None,
                    recalled: Some(beat.source),
                });
            }
            if checks_performance && effect.title == CUE {
                let (wire, _, _) = self
                    .receipts()
                    .last()?
                    .request()
                    .intent
                    .addressed_dialogue()?;
                let (_, mut cue) = performance(&parse(wire).ok()?.original)?;
                cue.reply = CueReply::Remember;
                cue.recalled = Some(effect.source);
                return Some(cue);
            }
            if asks_for_words && effect.title == RESPONSE {
                return Some(ExpressiveCue {
                    reply: CueReply::Quote(beat.line.clone()),
                    motion: String::new(),
                    image: String::new(),
                    stage: None,
                    recalled: Some(beat.source),
                });
            }
            if offers_floor && effect.title != RESPONSE {
                let basis = if effect.title == CUE {
                    effect.source
                } else {
                    effect.agreement?
                };
                let receipt = self.receipts().iter().rev().find(|r| {
                    r.events().iter().any(|e| {
                        e.sequence() == basis
                            && audience.is_subset(e.witnesses())
                            && e.witnesses().contains(&self.seed.player)
                    })
                })?;
                let (wire, _, _) = receipt.request().intent.addressed_dialogue()?;
                let (_, mut cue) = performance(&parse(wire).ok()?.original)?;
                cue.reply = CueReply::Improvise(beat.line.clone());
                cue.recalled = Some(basis);
                return Some(cue);
            }
        }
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
                cue.reply = CueReply::Remember;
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
        || (cue.reply == CueReply::Remember
            && !line.starts_with(&format!("I saw you {}.", cue.motion)))
        || (cue.reply == CueReply::RecalledDiscussion
            && !line.starts_with("We only talked about it."))
        || matches!(&cue.reply,CueReply::Quote(prior) if !line.contains(prior))
        || !(8..=310).contains(&line.chars().count())
        || line.chars().any(char::is_control)
        || line.contains(['*', '[', ']', '<', '>', '"'])
    {
        return Err(Error::Rule);
    }
    let mut turn = GameplayTurn::recall(&p.original, recipe);
    turn.social_reply = true;
    if let Some(prior) = cue.recalled {
        let (kind, title) = match &cue.reply {
            CueReply::Improvise(_) => {
                let dir = state.direction.get_or_insert_with(Default::default);
                dir.source = source;
                dir.decision = format!("{} answered: “{line}”", engine.state.actors[speaker].name);
                dir.next = String::new();
                (CreatorGameplayKind::Shared, RESPONSE)
            }
            CueReply::RecalledDiscussion => (CreatorGameplayKind::Lead, "Discussion only"),
            CueReply::Quote(_) => (CreatorGameplayKind::Lead, "Recalled own performance"),
            CueReply::Remember => (CreatorGameplayKind::Lead, "Recalled gesture"),
            CueReply::React | CueReply::Discuss => return Err(Error::Rule),
        };
        turn.record(kind, title, line, source, Some(prior));
    } else if cue.reply == CueReply::Discuss {
        turn.record(CreatorGameplayKind::Lead, DISCUSSION, line, source, None);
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
            dir.decision = format!("{result} {detail}");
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
