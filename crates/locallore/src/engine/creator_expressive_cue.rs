//! Player-supplied stage business. A witness sees the motion, not proof
//! that a sound reached anyone or that the intended image was understood.
use super::*;
const CUE: &str = "Expressive gesture";
const DISCUSSION: &str = "Discussed a gesture";
const RESPONSE: &str = "Answered the cue";

#[derive(Clone, PartialEq, Eq)]
pub enum CueReply {
    React,
    Explore,
    Reflect,
    Attempt(u64, String),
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

impl ExpressiveCue {
    /// A denied observation can name a proposal only as it was discussed.
    /// Compare the whole movement so no claim about results or bystanders
    /// can be smuggled into the same sentence.
    pub fn denies_seeing_proposal(&self, reply: &str) -> bool {
        if self.reply != CueReply::RecalledDiscussion || self.image.is_empty() {
            return false;
        }
        let lower = reply.trim().to_lowercase().replace('’', "'");
        let Some(sentence) = lower.strip_suffix('.') else { return false };
        let sentence = sentence.strip_prefix("no, ").unwrap_or(sentence);
        let Some((prefix, motion)) = sentence.split_once(" you ") else { return false };
        matches!(prefix, "i didn't see" | "i did not see" | "i haven't seen" | "i didn't watch")
            && motion == self.image
    }

    /// A player can invite the listener to contribute in the same breath.
    /// Authorize a spoken contribution only, never a physical task or loan.
    pub fn invitation<'a>(&self, draft: &'a str) -> Option<&'a str> {
        if self.reply != CueReply::React || self.image.is_empty() {
            return None;
        }
        let (_, rest) = draft.rsplit_once(self.image.as_str())?;
        let request =
            rest.trim_start_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
        let lower = request.to_lowercase().replace('’', "'");
        let any = |terms: &[&str]| tokens(&lower).any(|w| terms.contains(&w));
        if any(&[
            "not", "don", "never", "won", "shouldn", "wouldn", "couldn", "without", "instead",
            "unless", "if", "later", "wait", "before", "after", "tomorrow", "why", "where",
            "whose", "did", "was", "borrow", "hand", "buy", "pass", "sign", "let", "hear", "see",
        ]) {
            return None;
        }
        if any(&["i", "we", "they"])
            && !lower.starts_with("and ask you ")
            && !lower.contains("could you")
            && !lower.contains("will you")
        {
            return None;
        }
        let music = any(&[
            "sing",
            "hum",
            "whistle",
            "chant",
            "improvise",
            "rhyme",
            "echo",
        ]);
        let contribution = music
            || (any(&[
                "add",
                "answer",
                "try",
                "make",
                "play",
                "take",
                "invent",
                "supply",
                "give",
                "join",
                "lend",
                "contribute",
            ]) && any(&[
                "sound", "noise", "note", "verse", "line", "rhythm", "beat", "song", "refrain",
                "voice", "melody", "harmony", "tune", "chorus", "part",
            ]));
        (contribution
            && (any(&["you", "your", "please"])
                || tokens(&lower).next().is_some_and(|w| {
                    matches!(
                        w,
                        "sing"
                            | "hum"
                            | "whistle"
                            | "chant"
                            | "improvise"
                            | "echo"
                            | "add"
                            | "join"
                    )
                })))
        .then_some(request)
    }
}

// Match a witness's description at either the general or specific level.
// A hand can refer to a palm. A question about a thumb cannot identify a wrist.
fn refers_to(part: &str, observed: &str) -> bool {
    let asked = part.trim_end_matches('s');
    let seen = observed.trim_end_matches('s');
    asked == seen
        || matches!(
            (asked, seen),
            (
                "hand",
                "palm" | "finger" | "fingertip" | "thumb" | "knuckle" | "fist" | "nail"
            ) | ("finger", "fingertip" | "knuckle" | "nail")
                | ("arm", "forearm" | "elbow" | "sleeve")
                | ("foot" | "feet", "heel" | "toe" | "foot" | "feet")
        )
}

fn motion_part(w: &str) -> bool {
    body(w)
        || [
            "eye",
            "fist",
            "pupil",
            "forehead",
            "brow",
            "head",
            "fingerpad",
            "forearm",
            "palm",
            "forefinger",
            "torso",
            "nose",
            "pinky",
            "teeth",
            "chest",
            "ankle",
            "eyelid",
            "eyebrow",
            "ear",
            "neck",
            "waist",
            "hip",
        ]
        .contains(&w.trim_end_matches('s'))
}

fn movement_clause(action: &str) -> bool {
    let Some(verb) = tokens(action).next() else {
        return false;
    };
    let air = action.contains("in the air")
        || action.contains("in midair")
        || action.contains("in mid-air");
    // Leave plans, claims and actions involving someone else's authority
    // to the ordinary intent resolver. This path has no object effects.
    let mental = [
        "am", "have", "see", "watch", "feel", "hear", "like", "think", "know", "guess", "wonder",
        "remember", "need", "say", "tell", "want", "hope", "wish", "ask", "mean", "imagine",
        "pretend", "plan", "offer", "agree", "promise", "try", "refuse", "expect", "saw", "had",
        "dream", "forget", "decide", "love", "hate",
    ];
    let other = [
        "if", "unless", "not", "never", "would", "should", "could", "can", "will", "might", "did",
        "without", "before", "after", "you", "your", "his", "hers", "her", "their", "him", "she",
        "he", "they", "we", "our", "borrow", "lend", "handed", "give", "take", "return", "buy",
        "offer", "trade", "release", "drop", "keep", "steal", "hold", "ask", "tell", "sign",
        "teach", "learn", "spend", "pay", "cast", "use", "accept", "agree", "unlock", "break",
        "cut", "hurt", "hit", "punch", "kill", "leave", "enter", "promise", "prove", "win",
        "claim", "read", "check", "inspect", "measure",
    ];
    let plural_self = action
        .split_once(" them ")
        .is_some_and(|(before, _)| tokens(before).any(|s| s.ends_with('s') && motion_part(s)));
    (!tokens(action).any(|w| w == "them") || plural_self)
        && !verb.ends_with("ed")
        && !mental.contains(&verb)
        && !tokens(action).any(|w| other.contains(&w))
        && (tokens(action).any(motion_part) || air)
}

// A comparison is optional. Separate the performed clause from the
// question, retaining the player's own words for unusual movements.
// Never infer a new prop, change to an object, or another person's action.
fn unscripted(draft: &str) -> Option<(&str, ExpressiveCue)> {
    let text = draft.trim();
    let lower = text.to_ascii_lowercase();
    let start = lower
        .rmatch_indices("i ")
        .find(|(at, _)| *at == 0 || lower[..*at].trim_end().ends_with(['.', '!', ';']))?
        .0;
    let prefix =
        text[..start].trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '!' | ';'));
    let acted = &lower[start + 2..];
    let end = acted.find(['.', '!', ';', '\n'])?;
    let action = acted[..end].trim();
    let rest = acted[end + 1..].trim();
    if !rest.ends_with('?')
        || rest.contains(['.', '!', '\n'])
        || action.len() > 130
        || !action
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ',' | ' ' | '-'))
    {
        return None;
    }
    if !movement_clause(action) {
        return None;
    }
    let motion = to_observer(action);
    Some((
        prefix,
        ExpressiveCue {
            reply: CueReply::React,
            motion,
            image: String::new(),
            recalled: None,
            stage: None,
        },
    ))
}

// Keep a proposed gesture separate from a demonstration. Only the engine's
// validated movement can cross turns. Prose from a voice is never an action.
const PROPOSAL: &str = "Proposed gesture";

fn idea(draft: &str) -> Option<String> {
    let rest = [
        "what if i ",
        "what happens if i ",
        "what would happen if i ",
        "suppose i ",
        "imagine i ",
        "if i ",
        "could i ",
        "should i ",
        "what about if i ",
        "maybe i could ",
        "i could ",
        "i might ",
        "i'm thinking of trying to ",
        "how about i ",
        "say i ",
    ]
    .into_iter()
    .find_map(|prefix| draft.strip_prefix(prefix))?;
    let first = rest.split(['.', '!', '?', ';', '\n']).next()?.trim();
    let action = first
        .split_once(',')
        .filter(|(_, tail)| {
            matches!(
                tokens(tail).next(),
                Some(
                    "would"
                        | "could"
                        | "should"
                        | "what"
                        | "how"
                        | "will"
                        | "do"
                        | "does"
                        | "can"
                        | "might"
                )
            )
        })
        .map_or(first, |(head, _)| head)
        .trim();
    if action.len() > 125
        || !action
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | ',' | '-'))
    {
        return None;
    }
    // A held pose is allowed. Holding an object needs the ordinary custody path.
    let body_pose = action
        .strip_prefix("hold my ")
        .is_some_and(|s| tokens(s).next().is_some_and(motion_part));
    let check = if body_pose {
        action.strip_prefix("hold ")?
    } else {
        action
    };
    let check = check
        .split_once(" and leave ")
        .filter(|(_, ending)| {
            ending.ends_with(" open")
                && tokens(ending).all(|w| {
                    matches!(
                        w,
                        "a" | "one"
                            | "both"
                            | "the"
                            | "an"
                            | "small"
                            | "wide"
                            | "end"
                            | "ends"
                            | "gap"
                            | "open"
                            | "side"
                    )
                })
        })
        .map_or(check, |(start, _)| start);
    if !movement_clause(check)
        || tokens(check).any(|w| {
            matches!(
                w,
                "another" | "someone" | "somebody" | "someones" | "belonging" | "own"
            )
        })
        || tokens(action)
            .next()
            .is_some_and(|v| motion_part(v) || matches!(v, "get" | "obtain" | "lock"))
        || !(action.contains(" my ")
            || action.contains("in the air")
            || tokens(action).any(motion_part)
                && !tokens(action)
                    .any(|w| matches!(w, "his" | "her" | "your" | "someone" | "the" | "another")))
        || tokens(action).any(|w| {
            matches!(
                w,
                "tomorrow"
                    | "later"
                    | "yesterday"
                    | "cancel"
                    | "quit"
                    | "pass"
                    | "send"
                    | "pick"
                    | "grab"
                    | "finish"
                    | "withdraw"
                    | "reserve"
                    | "transfer"
            )
        })
    {
        return None;
    }
    Some(to_observer(action))
}

fn to_observer(action: &str) -> String {
    action
        .split_whitespace()
        .map(|s| match s {
            "my" => "your",
            "myself" => "yourself",
            "me" => "you",
            _ => s,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// Resolve a short reference only against an active, shared proposal.
// Neither an old proposal nor a refusal can trigger an unrelated assignment.
fn attempt(text: &str, motion: &str) -> Option<String> {
    let (first, rest) = text.split_once(['.', '!', ';', '\n']).unwrap_or((text, ""));
    if !rest.trim().is_empty()
        && (!rest.ends_with('?') || rest.trim().contains(['.', '!', ';', '\n']))
    {
        return None;
    }
    let first = first.trim();
    if first.contains('?') {
        return None;
    }
    let first = first.trim_end_matches(" now");
    let (action, change) = first
        .split_once(", but ")
        .or_else(|| first.split_once(" but "))
        .map_or((first, None), |(a, c)| (a, Some(c)));
    let action = action
        .trim_start_matches("so ")
        .strip_prefix("i ")?
        .trim_end_matches(" instead");
    let (verb, reference) = action.split_once(' ')?;
    let idiom = matches!(
        (verb, reference),
        ("give", "it a try" | "that a try" | "it a go" | "that a go")
            | ("go", "ahead with it" | "through with it")
    );
    if !idiom
        && (!matches!(
            verb,
            "do" | "try" | "perform" | "demonstrate" | "show" | "repeat" | "test" | "rehearse"
        ) || !matches!(
            reference,
            "that"
                | "it"
                | "just that"
                | "the gesture"
                | "that gesture"
                | "the movement"
                | "that movement"
                | "the motion"
        ))
    {
        return None;
    }
    let Some(change) = change else {
        return Some(motion.trim_end_matches(" instead").to_owned());
    };
    let change = change.trim_start_matches("i ");
    if change.len() > 54 || !change.chars().all(|c| c.is_alphabetic() || c == ' ') {
        return None;
    }
    let (stem, adjustment) = match change.split_once(' ') {
        Some((
            "close" | "open" | "bend" | "lift" | "lower" | "turn" | "tilt" | "spread" | "curl"
            | "straighten" | "stretch" | "pause" | "stop" | "slow" | "speed",
            _,
        )) => {
            let stem = motion.split_once(" and ").map_or(motion, |(s, _)| s);
            let related = tokens(change).any(motion_part)
                || tokens(change).all(|w| {
                    matches!(
                        w,
                        "close"
                            | "open"
                            | "both"
                            | "end"
                            | "ends"
                            | "side"
                            | "sides"
                            | "them"
                            | "one"
                            | "other"
                            | "the"
                            | "it"
                            | "again"
                            | "together"
                            | "up"
                            | "down"
                            | "pause"
                            | "stop"
                            | "there"
                            | "halfway"
                            | "slow"
                            | "speed"
                            | "turn"
                            | "tilt"
                            | "left"
                            | "right"
                    )
                });
            if !related
                || !movement_clause(&format!("{} and {change}", stem.replace("your ", "my ")))
            {
                return None;
            }
            (stem, format!("and {}", to_observer(change)))
        }
        _ if tokens(change).all(|w| {
            matches!(
                w,
                "much"
                    | "a"
                    | "little"
                    | "bit"
                    | "more"
                    | "less"
                    | "slowly"
                    | "softly"
                    | "slower"
                    | "quicker"
                    | "faster"
                    | "higher"
                    | "lower"
                    | "twice"
                    | "quickly"
                    | "gently"
                    | "quietly"
                    | "louder"
                    | "softer"
            )
        }) =>
        {
            (motion, change.to_string())
        }
        _ => return None,
    };
    let stem = if adjustment.ends_with("slowly") {
        stem.replace("slowly ", "")
    } else {
        stem.to_owned()
    };
    Some(format!("{stem} {adjustment}"))
}

fn movement_from(wire: &str) -> Option<ExpressiveCue> {
    let p = parse(wire).ok()?;
    if let Some((_, cue)) = performance(&p.original) {
        return Some(cue);
    }
    // A short acceptance has no movement words of its own. This is the
    // canonical motion in the accepted receipt, never the generated line.
    Some(ExpressiveCue {
        reply: CueReply::React,
        motion: p.expressive_cue?,
        image: String::new(),
        stage: None,
        recalled: None,
    })
}

// A question can interrupt rehearsal without replacing it. Only step past
// informational dialogue heard in this conversation. A new action, offer,
// refusal, change of speaker, or audience expansion cuts the link.
fn aside(original: &str) -> bool {
    let text = original.trim().to_lowercase().replace('’', "'");
    let Some(question) = text.strip_suffix('?') else {
        return false;
    };
    if question.contains(['.', '!', '?', ';', '\n']) {
        return false;
    }
    // Do not treat a separate first-person action followed by a question as an aside.
    let lead = question.trim_start();
    if lead.starts_with("i ") || lead.starts_with("we ") || lead.contains(", i ") {
        return false;
    }
    let mut words = tokens(question);
    if tokens(question).any(|w| {
        matches!(
            w,
            "instead"
                | "never"
                | "rather"
                | "cancel"
                | "forget"
                | "stop"
                | "abandon"
                | "drop"
                | "quit"
                | "refuse"
                | "promise"
                | "agree"
                | "try"
                | "plan"
                | "suppose"
                | "imagine"
                | "if"
                | "should"
                | "could"
                | "would"
                | "shall"
                | "let"
        )
    }) {
        return false;
    }
    words.any(interrogative)
}

// A trailing question tag on a new instruction cannot keep the old
// assignment in force ("Call it off, is that clear?").
pub(in crate::engine::creator_gameplay) fn direct_aside(text: &str) -> bool {
    tokens(&text.to_lowercase()).next().is_some_and(interrogative) && aside(text)
}

fn interrogative(w: &str) -> bool {
    matches!(
        w,
        "who" | "whose" | "what" | "where" | "why" | "when" | "which" | "how"
            | "is" | "are" | "does" | "did" | "has" | "have" | "was" | "were"
    )
}

impl Engine {
    // Library and Send should agree on what is still a proposal. The
    // caller also checks visibility of this source in the accepted branch.
    pub(crate) fn pending_rehearsal(&self) -> Option<(u64, String)> {
        let (_, speaker, audience) = self
            .receipts()
            .last()?
            .request()
            .intent
            .addressed_dialogue()?;
        let (source, proposal) = self.interrupted_proposal(speaker, audience)?;
        let actor = self.state.actors.get(speaker)?;
        if actor.location != self.state.actors.get(&self.seed.player)?.location {
            return None;
        }
        let movement = proposal.expressive_cue?;
        Some((
            source,
            format!(
                "With {}, you’re deciding whether to {}.",
                actor.name, movement
            ),
        ))
    }

    fn interrupted_proposal(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<(u64, Proposed)> {
        let here = &self.state.actors.get(speaker)?.location;
        let scenes = &self.state.creator.as_ref()?.open_scenes;
        // Bound lookup by the same shared window as conversational recall.
        for receipt in self.receipts().iter().rev().take(6) {
            let intent = &receipt.request().intent;
            let (wire, who, heard) = intent.addressed_dialogue()?;
            if who != speaker || !audience.is_subset(heard) {
                return None;
            }
            let mut events = receipt
                .events()
                .iter()
                .filter(|e| matches!(e.outcome(), Effect::CreatorDialogue(_)));
            let event = events.next()?;
            if events.next().is_some()
                || !event.witnesses().contains(&self.seed.player)
                || !audience.is_subset(event.witnesses())
            {
                return None;
            }
            let Effect::CreatorDialogue(fx) = event.outcome() else {
                return None;
            };
            if fx.gameplay.iter().any(|g| g.title == PROPOSAL) {
                let beat = scenes.iter().find(|beat| beat.source == event.sequence())?;
                if &beat.location != here
                    || beat.speaker != speaker
                    || !audience.is_subset(&beat.audience)
                {
                    return None;
                }
                return Some((beat.source, parse(wire).ok()?));
            }
            if fx.practical
                || fx.comparison
                || fx.checked_action.is_some()
                || fx.ending.is_some()
                || !fx.stats.is_empty()
                || !fx.scenes.is_empty()
                || fx.input_kind != Some(CreatorInputKind::Dialogue)
                || fx.gameplay.iter().any(|g| {
                    !matches!(g.kind, CreatorGameplayKind::Lead)
                        || matches!(g.title.as_str(), DISCUSSION | "Discussed staging")
                })
                || !(fx
                    .gameplay
                    .iter()
                    .any(|g| g.title == "Discussion only" && g.agreement.is_some())
                    || aside(intent.original_input()?))
            {
                return None;
            }
        }
        None
    }
}

impl Engine {
    // A proposal can distribute roles without enlisting anybody. Isolate the
    // prospective clauses so a small model needn't infer who "I" refers to
    // from a summary containing several people. Neither role becomes a fact.
    pub fn proposed_parts(text: &str) -> Option<(&str, &str)> {
        let mut player = None;
        let mut others = None;
        for sentence in text.split(['.', '!', '?', ';', ',', '\n']) {
            for part in sentence.split(" and ") {
                let part = part.trim();
                let low = part.to_lowercase().replace('’', "'");
                let mut words = low.split_whitespace();
                let subject = words.next().unwrap_or_default();
                let modal = matches!(words.next(), Some("can" | "will" | "could" | "might"));
                if subject == "i'll" || subject == "i" && modal {
                    player = Some(part);
                } else if modal && matches!(subject, "they" | "she" | "he") {
                    others = Some(part);
                }
            }
        }
        Some((player?, others?))
    }

    fn rehearsal(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        lower: &str,
        interrupted: bool,
    ) -> Option<ExpressiveCue> {
        let cue = |reply, motion| ExpressiveCue {
            reply,
            motion,
            image: String::new(),
            stage: None,
            recalled: None,
        };
        if ["i think ", "i wish ", "i hope ", "i imagine ", "i wonder "]
            .iter()
            .any(|p| lower.starts_with(p))
            && tokens(lower).any(motion_part)
            && lower.contains(" like ")
            && lower.len() < 150
        {
            return Some(cue(CueReply::Reflect, String::new()));
        }
        if let Some(motion) = idea(lower) {
            return Some(cue(CueReply::Explore, motion));
        }
        if let Some((player, _)) = Self::proposed_parts(lower) {
            let (_, mut action) = player.split_once(' ')?;
            if player.starts_with("i ") {
                action = action.split_once(' ')?.1;
            }
            if let Some(motion) = idea(&format!("i could {action}")) {
                return Some(cue(CueReply::Explore, motion));
            }
        }
        let (basis, previous) = if interrupted {
            self.interrupted_proposal(speaker, audience)?
        } else {
            let beat = self.state.creator.as_ref()?.open_scenes.last()?;
            if beat.speaker != speaker
                || beat.location != self.state.actors.get(speaker)?.location
                || !audience.is_subset(&beat.audience)
            {
                return None;
            }
            // A check that we only discussed the gesture can point back to
            // the proposal. Preserve the original single-exchange rule on replay.
            let mut basis = beat.source;
            let mut recent = self.receipts().iter().rev();
            let wire = loop {
                let receipt = recent.next()?;
                let event = receipt.events().iter().find(|e| {
                    e.sequence() == basis
                        && audience.is_subset(e.witnesses())
                        && e.witnesses().contains(&self.seed.player)
                })?;
                let Effect::CreatorDialogue(fx) = event.outcome() else {
                    return None;
                };
                if fx.gameplay.iter().any(|g| g.title == PROPOSAL) {
                    break receipt.request().intent.addressed_dialogue()?.0;
                }
                if basis != beat.source {
                    return None;
                }
                basis = fx
                    .gameplay
                    .iter()
                    .find(|g| g.title == "Discussion only")?
                    .agreement?;
                if basis >= beat.source {
                    return None;
                }
            };
            let previous = parse(wire).ok()?;

            (basis, previous)
        };
        let motion = previous.expressive_cue?;
        if Self::withdraws_proposal(lower) {
            return Some(cue(CueReply::Discuss, motion));
        }
        let action_text = if interrupted {
            [
                "anyway, ",
                "all right, ",
                "okay, ",
                "ok, ",
                "back to it. ",
                "back to the gesture. ",
            ]
            .iter()
            .find_map(|prefix| lower.strip_prefix(prefix))
            .unwrap_or(lower)
        } else {
            lower
        };
        // A visible demonstration may end by leaving someone else a choice.
        // Only the performer's movement is witnessed. A request to pass time
        // or do other work still belongs to the corresponding resolver.
        if Self::proposed_parts(&previous.original).is_some() {
            let first = action_text.trim_end_matches(['.', '!']);
            let first = first
                .split_once(" and wait for ")
                .or_else(|| {
                    first.split_once(" until ").and_then(|(pose, wait)| {
                        pose.split_once(", ")
                            .filter(|(_, hold)| {
                                hold.split_whitespace().all(|w| {
                                    matches!(
                                        w,
                                        "then" | "pause" | "wait" | "freeze" | "still" | "hold"
                                    )
                                })
                            })
                            .map(|(part, _)| (part, wait))
                    })
                })
                .filter(|(_, tail)| {
                    !tail.contains(['.', '!', '?', ';'])
                        && !tail.contains(" and ")
                        && (tail.contains(" to ") || first.contains(" until "))
                })
                .map_or(first, |(action, _)| action);
            if let Some(part) = first.strip_prefix("i ") {
                if let Some(proposed) = idea(&format!("i could {part}"))
                    .filter(|p| {
                        tokens(p).any(|w| motion_part(w) && tokens(&motion).any(|old| old == w))
                    })
                    .filter(|_| !part.contains(['.', '!', '?', ';']))
                {
                    return Some(cue(CueReply::Attempt(basis, previous.original), proposed));
                }
            }
        }
        if let Some(action) = attempt(action_text, &motion) {
            return Some(cue(CueReply::Attempt(basis, previous.original), action));
        }
        if lower.ends_with('?')
            && [
                "would that ",
                "would it ",
                "could that ",
                "could it ",
                "how would that ",
                "what would that ",
                "does that ",
            ]
            .iter()
            .any(|p| lower.starts_with(p))
        {
            return Some(cue(CueReply::Explore, motion));
        }
        None
    }
}

fn performance(draft: &str) -> Option<(&str, ExpressiveCue)> {
    compared(draft).or_else(|| unscripted(draft))
}

fn compared(draft: &str) -> Option<(&str, ExpressiveCue)> {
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
    let image_text = &text[at + join.len()..];
    let image = image_text
        .split(" and ask you ")
        .next()?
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
    /// An account of a gesture in another room gives the current audience
    /// the visitor's words only. Do not consult the other room's history.
    pub(crate) fn elsewhere_gesture<'a>(&self, draft: &'a str) -> Option<&'a str> {
        let (claim, question) = draft.trim().split_once(['.', '!', ';', '\n'])?;
        let question = question.trim().strip_suffix('?')?;
        if question.is_empty() || question.contains(['?', '.', '!', ';'])
            || claim.len() > 155 || claim.contains(['?', '"', '“', '”'])
        {
            return None;
        }
        let lower = claim.to_lowercase();
        let words = tokens(&lower).collect::<Vec<_>>();
        if !words.contains(&"i") || !words.contains(&"my")
            || !words.iter().any(|word| body(word))
            || words.iter().any(|w| matches!(*w, "if" | "unless" | "would" | "could" | "will" | "might"
                | "plan" | "pretend" | "imagine" | "never" | "not" | "here" | "now" | "go" | "walk"
                | "move" | "return" | "give" | "lend" | "borrow" | "take" | "promise" | "ll"))
        {
            return None;
        }
        let location = &self.state.actors.get(&self.seed.player)?.location;
        let current = location.rsplit('-').next()?.parse::<usize>().ok()?;
        let places = &self.seed.initial_world.as_ref()?.accepted.locations;
        let named = |place: &str| {
            let name = place.to_lowercase();
            let parts = tokens(&name).collect::<Vec<_>>();
            !parts.is_empty() && words.iter().enumerate().any(|(i, w)| {
                let tail = &words[i + 1..];
                matches!(*w, "at" | "in" | "inside" | "by")
                    && (tail.starts_with(&parts) || tail.strip_prefix(&["the"]).is_some_and(|t| t.starts_with(&parts)))
            })
        };
        if named(&places.get(current)?.name) {
            return None;
        }
        places.iter().any(|place| named(&place.name)).then_some(claim.trim())
    }

    pub(super) fn asks_about_motion(draft: &str, claim: &str) -> bool {
        let question = draft.to_lowercase();
        let words: Vec<_> = tokens(&question).collect();
        let Some(stem) = question.trim().strip_suffix('?') else { return false };
        if stem.contains(['?', '.', '!', ';']) || !words.contains(&"you")
            || !words.contains(&"did") || !words.iter().any(|w| matches!(*w, "see" | "watch" | "witness"))
        {
            return false;
        }
        if words.contains(&"yourself") && (words.contains(&"it") || words.contains(&"that")) {
            return true;
        }
        let lower = claim.to_lowercase();
        let family = |w: &str| match w.trim_end_matches('s') {
            "finger" | "fingertip" | "palm" | "thumb" | "hand" | "knuckle" => "hand".to_owned(),
            other => other.to_owned(),
        };
        words.contains(&"me") && words.iter().any(|w| body(w)
            && tokens(&lower).any(|t| family(t) == family(w)))
    }

    pub fn withdraws_proposal(lower: &str) -> bool {
        matches!(
            lower
                .trim_end_matches(['.', '!'])
                .trim_start_matches("no, "),
            "i won't do it"
                | "i will not do it"
                | "i won't"
                | "never mind"
                | "forget it"
                | "let's drop it"
                | "i changed my mind"
                | "i won't try it"
                | "i don't do it"
        )
    }

    pub(crate) fn expressive_cue(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<ExpressiveCue> {
        self.resolve_cue(speaker, audience, draft, true, true)
    }

    fn resolve_cue(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        rehearsal: bool,
        interrupted: bool,
    ) -> Option<ExpressiveCue> {
        if !audience.contains(speaker)
            || self.state.actors.get(speaker)?.location
                != self.state.actors.get(&self.seed.player)?.location
        {
            return None;
        }
        let lower = draft.trim().to_lowercase().replace('’', "'");
        if rehearsal {
            if let Some(cue) = self.rehearsal(speaker, audience, &lower, interrupted) {
                return Some(cue);
            }
            if tokens(&lower).any(|w| matches!(w, "yesterday" | "tomorrow"))
                && !lower.contains(" now")
            {
                return None;
            }
        }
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
        // An unqualified question about the speaker's last act also
        // covers their performed contribution. Keep named tasks on the
        // ordinary path. The beat, speaker and audience are checked below.
        let asks_last_action = rehearsal && lower.strip_suffix('?').is_some_and(|body| {
            if body.contains(['?', '!', '.', ';', '\n']) {
                return false;
            }
            let mut words = tokens(body)
                .filter(|w| !matches!(*w, "just" | "actually" | "really"));
            matches!(
                (words.next(), words.next(), words.next(), words.next(), words.next()),
                (Some("what"), Some("did"), Some("you"), Some("do"), None)
                    | (Some("what"), Some("have"), Some("you"), Some("done"), None)
            )
        });
        let asks_for_words = asks_last_action || lower.trim_end().ends_with('?')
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
                "sound",
                "noise",
                "note",
                "hum",
                "hummed",
                "whistle",
                "whistled",
                "chant",
                "chanted",
                "echo",
                "echoed",
                "add",
                "added",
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
        let checks_gesture = rehearsal
            && lower.ends_with('?')
            && has(&["see", "saw", "did"])
            && has(&["my", "me", "i"])
            && tokens(&lower).any(motion_part);
        if asks_for_words || offers_floor || checks_performance || (checks_gesture && self.receipts().last()?.events().iter().any(|e| {
            audience.is_subset(e.witnesses()) && matches!(e.outcome(), Effect::CreatorDialogue(fx) if fx.gameplay.iter().any(|g|matches!(g.title.as_str(), DISCUSSION | PROPOSAL)))
        })) {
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
            let effect = fx
                .gameplay
                .iter()
                .filter(|g| {
                    matches!(
                        g.title.as_str(),
                        CUE | "Recalled gesture" | RESPONSE | DISCUSSION | PROPOSAL
                    )
                })
                .max_by_key(|g| (asks_for_words || offers_floor) && g.title == RESPONSE)?;
            if effect.title == DISCUSSION || effect.title == PROPOSAL {
                if !checks_performance && !checks_gesture {return None;}
                // Keep the legacy wire's empty motion. Only surface the
                // player proposal from this exact shared exchange. A query
                // about another movement cannot borrow it as evidence.
                let topic = self.interrupted_proposal(speaker, audience)
                    .filter(|(source, _)| effect.title == PROPOSAL && *source == beat.source)
                    .and_then(|(_, prior)| prior.expressive_cue)
                    .filter(|action| tokens(&lower).any(|word| motion_part(word)
                        && tokens(action).any(|part| refers_to(word, part))))
                    .unwrap_or_default();
                return Some(ExpressiveCue {
                    reply: CueReply::RecalledDiscussion,
                    motion: String::new(),
                    image: topic,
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
                let mut cue = movement_from(wire)?;
                cue.reply = CueReply::Remember;
                cue.recalled = Some(effect.source);
                return Some(cue);
            }
            // The visitor can first ask about their own gesture, then about
            // the companion's reply. Link through the cited event only.
            if asks_for_words && effect.title == "Recalled gesture" {
                let source = effect.agreement?;
                let shared = history.open_scenes.iter().find(|b| {
                    b.source == source
                        && b.speaker == speaker
                        && b.location == beat.location
                        && audience.is_subset(&b.audience)
                })?;
                let original = self
                    .receipts()
                    .iter()
                    .rev()
                    .flat_map(|r| r.events())
                    .find(|e| {
                        e.sequence() == shared.source
                            && audience.is_subset(e.witnesses())
                            && e.witnesses().contains(&self.seed.player)
                    })?;
                let Effect::CreatorDialogue(first) = original.outcome() else {
                    return None;
                };
                let spoken = first
                    .gameplay
                    .iter()
                    .find(|e| e.title == RESPONSE && e.source == source)?;
                return Some(ExpressiveCue {
                    reply: CueReply::Quote(spoken.detail.clone()),
                    motion: String::new(),
                    image: String::new(),
                    stage: None,
                    recalled: Some(source),
                });
            }
            if asks_for_words && effect.title == RESPONSE {
                return Some(ExpressiveCue {
                    reply: CueReply::Quote(effect.detail.clone()),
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
                let mut cue = movement_from(wire)?;
                cue.reply = CueReply::Improvise(beat.line.clone());
                cue.recalled = Some(basis);
                return Some(cue);
            }
        }
        if !lower.trim_end().ends_with('?')
            || !tokens(&lower).any(|w| {
                matches!(
                    w,
                    "what" | "where" | "how" | "which" | "remember" | "recall" | "describe"
                )
            })
            || tokens(&lower).any(|w| {
                matches!(
                    w,
                    "if" | "should" | "would" | "could" | "will" | "let" | "tell" | "ask"
                )
            })
        {
            return None;
        }
        let specific = tokens(&lower).any(motion_part);
        // An eyewitness can identify a gesture from the prop or the
        // action itself. Require the full reference in a single movement.
        // Do not infer the motion from the character's generated reply.
        let name = self.state.actors.get(speaker)?.name.to_lowercase();
        let is_name = |s: &str| name == s.trim() || name.split_whitespace().next() == Some(s.trim());
        let stem = lower.trim_end_matches('?').trim();
        let subject = match stem.split_once(',') {
            Some((who, q)) if is_name(who) => q.trim(),
            Some((q, who)) if is_name(who) => q.trim(),
            _ => stem,
        };
        let terms: Vec<_> = tokens(subject).collect();
        let anchor = match terms.as_slice() {
            ["what" | "where", "did", "i", "do", "with", object @ ..] => object,
            ["what", "did", "i", verb, "on" | "against" | "with"] => std::slice::from_ref(verb),
            _ => &[][..],
        };
        // Existing gestures identified by body part can include a second
        // question about the intended image. Replay them by that part
        // alone, as recorded, without treating the question as a prop.
        let wanted: Vec<_> = anchor.iter().copied().filter(|_| !specific)
            .filter(|w| !matches!(*w, "my" | "the" | "that" | "a" | "an" | "this" | "it"))
            .collect();

        if wanted.is_empty() && !specific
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
                        | "shape"
                        | "move"
                        | "movement"
                        | "action"
                        | "motion"
                        | "pattern"
                        | "pause"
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
                let mut cue = movement_from(wire)?;
                if !wanted.iter().all(|word| {
                    tokens(&cue.motion).any(|w| refers_to(word, &w.to_lowercase()))
                }) {
                    continue;
                }
                if specific
                    && !tokens(&lower)
                        .filter(|w| motion_part(w))
                        .any(|term| tokens(&cue.motion).any(|w| refers_to(term, w)))
                {
                    continue;
                }
                if cue.image.is_empty()
                    && !specific
                    && !tokens(&lower)
                        .any(|w| matches!(w, "i" | "me" | "my" | "gesture" | "movement" | "motion"))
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
    #[serde(default)]
    duet: bool,
    // Unmarked receipts retain the earlier interpretation during replay.
    #[serde(default)]
    rehearsal: bool,
    #[serde(default)]
    interrupted: bool,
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
        .resolve_cue(speaker, audience, &p.original, p.rehearsal, p.interrupted)
        .ok_or(Error::Rule)?;
    let line = p.line.trim();
    if p.act != Act::Respond
        || cue.motion != p.expressive_cue
        || (p.duet && cue.invitation(&p.original).is_none())
        || (cue.reply == CueReply::Remember
            && !line.starts_with(&format!("I saw you {}.", cue.motion)))
        || (cue.reply == CueReply::RecalledDiscussion
            && !line.starts_with("We only talked about it.")
            && !cue.denies_seeing_proposal(line))
        || matches!(&cue.reply,CueReply::Quote(prior) if !line.contains(prior))
        || !(if p.duet
            || (cue.reply == CueReply::Explore && p.original.to_lowercase().contains(" or "))
        {
            3
        } else {
            8
        }..=310)
            .contains(&line.chars().count())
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
            CueReply::React
            | CueReply::Explore
            | CueReply::Reflect
            | CueReply::Attempt(..)
            | CueReply::Discuss => return Err(Error::Rule),
        };
        turn.record(kind, title, line, source, Some(prior));
    } else if cue.reply == CueReply::Explore {
        turn.record(CreatorGameplayKind::Lead, PROPOSAL, line, source, None);
    } else if matches!(cue.reply, CueReply::Discuss | CueReply::Reflect) {
        turn.record(CreatorGameplayKind::Lead, DISCUSSION, line, source, None);
    } else {
        turn.input_kind = CreatorInputKind::Mixed;
        let detail = if cue.image.is_empty() {
            format!("You {}.", cue.motion)
        } else {
            format!("You {} to suggest {}.", cue.motion, cue.image)
        };
        let basis = match cue.reply {
            CueReply::Attempt(s, _) => Some(s),
            _ => None,
        };
        turn.record(CreatorGameplayKind::Performed, CUE, &detail, source, basis);
        turn.effects.last_mut().ok_or(Error::Rule)?.demonstration =
            Some(format!("you {}", cue.motion));
        let dir = state.direction.get_or_insert_with(Default::default);
        dir.source = source;
        dir.next = line.into();
        let mut response = line;
        if let Some((result, basis)) = cue.stage {
            response = line.strip_prefix(&result).ok_or(Error::Rule)?.trim_start();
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
        if p.duet {
            if !(3..=138).contains(&response.chars().count()) || response.contains('?') {
                return Err(Error::Rule);
            }
            turn.record(
                CreatorGameplayKind::Shared,
                RESPONSE,
                response,
                source,
                None,
            );
            dir.decision.push_str(&format!(
                " {} answered: “{response}”",
                engine.state.actors[speaker].name
            ));
            dir.next.clear();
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

#[cfg(test)]
mod movement_reading_tests {
    use super::attempt;

    #[test]
    fn gesture_adjustment_replaces_the_ending_but_pace_keeps_it() {
        let motion = "lift your hand and spread your fingers";
        assert_eq!(
            attempt("i try it, but i tilt my head", motion).as_deref(),
            Some("lift your hand and tilt your head")
        );
        assert_eq!(
            attempt("i try it but more slowly", motion).as_deref(),
            Some("lift your hand and spread your fingers more slowly")
        );
        for text in [
            "i try it but open the gate",
            "i try it but tilt her head",
            "i try it but trade my ring",
        ] {
            assert_eq!(attempt(text, motion), None, "{text}");
        }
    }
}
