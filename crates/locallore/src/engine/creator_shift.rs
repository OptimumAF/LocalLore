//! A staffed post is distinct from an offer to staff it. A check made after
//! the player leaves belongs to its keeper until that person reports it.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShiftView {
    pub keeper: String,
    pub subject: String,
    pub place: String,
    pub started: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
}

struct Post {
    subject: String,
    place: String,
    hand: bool,
}
impl Post {
    fn opening(&self) -> String {
        if self.hand {
            format!("I'm holding the {} here.", self.subject)
        } else {
            format!("I'm on watch at {}.", self.place)
        }
    }
    fn report(&self, checked: bool) -> String {
        match (self.hand, checked) {
            (true, true) => format!(
                "I checked the {}. It was still in my hand. I can speak for that moment.",
                self.subject
            ),
            (false, true) => format!(
                "I checked my post at {}. I can speak for that moment.",
                self.place
            ),
            (true, false) => format!(
                "I took my post with the {}. I haven't made a later check yet.",
                self.subject
            ),
            (false, false) => format!(
                "I took my post at {}. I haven't made a later check yet.",
                self.place
            ),
        }
    }
}
fn authored_hold(description: &str, actor: &str, subject: &str) -> bool {
    description.split(['.', '!', '?', '\n']).any(|sentence| {
        let lower = normalized(sentence.trim());
        let Some(rest) = lower.strip_prefix(&normalized(actor)) else {
            return false;
        };
        let rest = if let Some(apposition) = rest.strip_prefix(',') {
            let Some((_, tail)) = apposition.split_once(',') else {
                return false;
            };
            tail.trim_start()
        } else if rest.starts_with(' ') {
            rest.trim_start()
        } else {
            return false;
        };
        let Some(object) = ["holds ", "is holding ", "carries ", "is carrying ", "has "]
            .iter()
            .find_map(|p| rest.strip_prefix(p))
        else {
            return false;
        };
        if [
            " no ",
            " not ",
            " if ",
            " unless ",
            " might ",
            " used to ",
            " another ",
            " given ",
            " lost ",
        ]
        .iter()
        .any(|p| format!(" {object} ").contains(p))
        {
            return false;
        }
        let end = [
            " in ", " with ", " behind ", " on ", " and ", " beside ", " near ", " below ",
            " over ",
        ]
        .iter()
        .filter_map(|p| object.find(p))
        .min()
        .unwrap_or(object.len());
        let item = super::words(&object[..end]).collect::<Vec<_>>();
        // A noun inside a description ("a drawing of the clapper") is
        // not itself the object in the keeper's hand.
        let subject_words = super::words(subject).collect::<Vec<_>>();
        !subject_words.is_empty()
            && item.ends_with(&subject_words)
            && !item.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "of" | "about" | "showing" | "depicting" | "without" | "like"
                )
            })
    })
}
fn place_of<'a>(e: &'a Engine, id: &str) -> Option<(&'a str, &'a str)> {
    let world = e.seed.id.strip_prefix("world-")?;
    let index = id
        .strip_prefix(&format!("l-{world}-"))?
        .parse::<usize>()
        .ok()?;
    if id != format!("l-{world}-{index}") || !e.seed.locations.contains(id) {
        return None;
    }
    let loc = e
        .seed
        .initial_world
        .as_ref()?
        .accepted
        .locations
        .get(index)?;
    Some((&loc.name, &loc.description))
}
pub(super) fn staying_at_current_place(e: &Engine, here: &str, task: &str) -> bool {
    let Some((place, _)) = place_of(e, here) else {
        return false;
    };
    let words: Vec<_> = super::words(task).collect();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let [verb, rest @ ..] = words.as_slice() else {
        return false;
    };
    if !matches!(*verb, "stay" | "remain" | "wait" | "stand") {
        return false;
    }
    if matches!(rest, ["here"] | ["behind"] | ["put"]) {
        return true;
    }
    let rest = rest.strip_prefix(&["here"]).unwrap_or(rest);
    let ["in" | "at", named @ ..] = rest else {
        return false;
    };
    let named = named.strip_prefix(&["the"]).unwrap_or(named);
    let place: Vec<_> = super::words(place).collect();
    !named.is_empty()
        && named
            .iter()
            .copied()
            .eq(place.iter().map(String::as_str).skip_while(|s| *s == "the"))
}

fn post(e: &Engine, state: &Projection, id: &str, job: &str) -> Option<Post> {
    let actor = state.actors.get(id).filter(|a| a.alive)?;
    let (place, desc) = place_of(e, &actor.location)?;
    let lower = normalized(job);
    let w = super::words(&lower).collect::<Vec<_>>();
    let w = w.iter().map(String::as_str).collect::<Vec<_>>();
    let mut w = w.as_slice();
    for prefix in [
        &["would", "you"][..],
        &["could", "you"][..],
        &["please"][..],
    ] {
        if let Some(rest) = w.strip_prefix(prefix) {
            w = rest;
        }
    }
    if w.iter().any(|w| {
        matches!(
            *w,
            "if" | "unless" | "maybe" | "someday" | "not" | "without"
        )
    }) {
        return None;
    }
    if matches!(
        w,
        ["stay" | "wait" | "stand", "here" | "put", ..]
            | ["stand" | "keep", "watch", ..]
            | ["stay", "at", ..]
            | ["remain", "here", ..]
    ) {
        if !(w.contains(&"here")
            || w.contains(&"put")
            || has_name(&lower, place)
            || matches!(w, ["stand" | "keep", "watch"]))
        {
            return None;
        }
        return Some(Post {
            subject: "post".into(),
            place: place.into(),
            hand: false,
        });
    }
    let [verb, tail @ ..] = w else { return None };
    if !matches!(*verb, "hold" | "guard" | "watch" | "keep" | "mind") {
        return None;
    }
    let body = tail
        .iter()
        .copied()
        .take_while(|w| {
            !matches!(
                *w,
                "here"
                    | "there"
                    | "until"
                    | "while"
                    | "at"
                    | "by"
                    | "beside"
                    | "for"
                    | "in"
                    | "on"
                    | "and"
            )
        })
        .filter(|w| !matches!(*w, "the" | "a" | "an" | "this" | "that" | "your"))
        .collect::<Vec<_>>();
    if body.is_empty() || body.len() > 6 {
        return None;
    }
    let subject = body.join(" ");
    let noun = body.last()?;
    let ledger = state.creator.as_ref().and_then(|s| {
        s.custody
            .iter()
            .rev()
            .find(|c| c.subject == noun_key(noun) || has_name(&c.display_name, &subject))
    });
    let holds = if let Some(item) = ledger {
        item.holder_id == id && item.quantity > 0
    } else if let Some(item) = state.items.iter().find(|(key, _)| has_name(key, &subject)) {
        item.1.owner == id && item.1.quantity > 0
    } else {
        authored_hold(desc, &actor.name, &subject)
    };
    holds.then(|| Post {
        subject,
        place: place.into(),
        hand: true,
    })
}
fn agreed_here(e: &Engine, id: &str, source: u64) -> bool {
    let Some(now) = e.state.actors.get(id) else {
        return false;
    };
    if e.state
        .actors
        .get(&e.seed.player)
        .is_none_or(|p| p.location != now.location)
    {
        return false;
    }
    let last = e
        .receipts()
        .iter()
        .rev()
        .flat_map(|r| r.events().iter().rev())
        .find_map(|x| {
            if x.sequence() >= source {
                return None;
            }
            match x.outcome() {
                Effect::Moved { actor, to, .. } if actor == id => Some(to.as_str()),
                _ => None,
            }
        })
        .or_else(|| e.seed.actors.get(id).map(|a| a.location.as_str()));
    last == Some(now.location.as_str())
}
fn cue(draft: &str) -> bool {
    let l = normalized(draft);
    let words = super::words(&l).collect::<Vec<_>>();
    if [
        "said ",
        "says ",
        "told ",
        "whether ",
        "after you ",
        "before you ",
        "when you ",
        "might ",
        "might've ",
        "perhaps ",
        "instead ",
        "should i ",
        "did i ",
        "might i ",
        "would i ",
        "we could ",
    ]
    .iter()
    .any(|p| l.contains(p))
        || l.contains('"')
        || l.contains(['“', '”', '‘'])
        || l.split_whitespace().any(|w| {
            matches!(
                w.trim_matches(|c: char| !c.is_alphabetic()),
                "if" | "unless"
                    | "suppose"
                    | "imagine"
                    | "pretend"
                    | "hypothetically"
                    | "would"
                    | "could"
                    | "might"
                    | "cancel"
                    | "stop"
                    | "not"
                    | "never"
            )
        })
    {
        return false;
    }
    if [
        "don't",
        "didn't",
        "cancel",
        "never mind",
        "hold off",
        "not yet",
        "do not",
        "actually stop",
        "what if",
        "did you",
        "have you",
        "how did",
        "when did",
        "will you be",
        "would it",
        "unless",
    ]
    .iter()
    .any(|p| l.contains(p))
    {
        return false;
    }
    !l.trim_start().starts_with(['"', '“'])
        && ([
            "go ahead",
            "take your post",
            "take the post",
            "take up your post",
            "start your watch",
            "take the watch",
            "you're on",
            "you can start",
            "please start",
            "please begin",
            "keep watch",
            "stay here",
            "hold it here",
            "you're covering",
        ]
        .iter()
        .any(|p| l.contains(p))
            || words.iter().any(|w| w == "now")
                && words.iter().any(|w| {
                    matches!(
                        w.as_str(),
                        "hold" | "guard" | "watch" | "start" | "begin" | "cover"
                    )
                }))
}
fn asks(draft: &str, subject: &str) -> bool {
    let l = normalized(draft);
    let w = super::words(&l).collect::<Vec<_>>();
    let has = |s: &str| w.iter().any(|word| word == s);
    l.contains('?')
        && (has("what")
            || has("did")
            || has("have")
            || has("how")
            || has("were")
            || has("was")
            || has("still")
            || has("are"))
        && (has_name(&l, subject)
            || [
                "watch", "shift", "post", "check", "check-in", "away", "gone", "left", "back",
                "station", "watching", "happen", "happened", "heard", "during", "kept", "covered",
                "held",
            ]
            .iter()
            .any(|x| has(x)))
}
fn active_cover<'a>(e: &'a Engine, id: &str) -> Option<&'a WorkDivisionView> {
    let name = &e.state.actors.get(id)?.name;
    e.division_history()
        .find(|(v, _)| {
            &v.helper == name && matches!(v.step.as_str(), "cover" | "accept" | "perform")
        })
        .and_then(|(v, _)| (v.step == "cover").then_some(v))
}
fn travel_check(e: &Engine, started: u64, id: &str) -> Option<u64> {
    e.division_history()
        .find(|(v, w)| {
            v.step == "checkpoint"
                && v.shift.as_ref().is_some_and(|s| s.started == started)
                && w.contains(id)
        })
        .map(|(v, _)| v.source)
}
pub(super) fn enrich(
    e: &Engine,
    speaker: &str,
    _audience: &BTreeSet<String>,
    v: &mut WorkDivisionView,
) {
    let Some(actor) = e.state.actors.get(speaker) else {
        return;
    };
    if v.step == "accept"
        && v.recipient.is_none()
        && actor.name == v.helper
        && v.speaker == actor.name
        && agreed_here(e, speaker, v.source)
    {
        v.cover_line = post(e, &e.state, speaker, &v.helper_task).map(|p| p.opening());
    }
}
fn keeper_account(e: &Engine, speaker: &str, v: &mut WorkDivisionView) {
    let Some(actor) = e.state.actors.get(speaker) else {
        return;
    };
    let Some(shift) = v.shift.as_mut() else {
        return;
    };
    if actor.name != shift.keeper {
        // Public disclosure is already in v.answer. No source lookup into
        // the keeper's private record is performed for another listener.
        return;
    }
    if v.step != "cover" && v.step != "reported" {
        return;
    }
    let Some(checked) = travel_check(e, shift.started, speaker) else {
        return;
    };
    {
        let hand = shift.subject != "post";
        let p = Post {
            subject: shift.subject.clone(),
            place: shift.place.clone(),
            hand,
        };
        shift.checkpoint = Some(checked);
        shift.report = Some(p.report(true));
    }
}

impl Engine {
    pub fn work_conversation(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<WorkDivisionView> {
        let own = self.witnessed_division(speaker, &BTreeSet::from([speaker.to_owned()]));
        if let Some(mut v) = own.filter(|r| {
            matches!(r.step.as_str(), "cover" | "reported")
                && r.shift.as_ref().is_some_and(|s| {
                    self.state
                        .actors
                        .get(speaker)
                        .is_some_and(|a| a.name == s.keeper)
                        && asks(draft, &s.subject)
                })
        }) {
            keeper_account(self, speaker, &mut v);
            if self
                .division_history()
                .find(|(d, _)| d.source == v.source)
                .is_some_and(|(_, w)| !audience.is_subset(w))
            {
                // The speaker may answer a direct question in a new audience;
                // only their own work is available to the voice generator.
                v.helper_task = v
                    .shift
                    .as_ref()
                    .map(|s| format!("watch the {}", s.subject))
                    .unwrap_or_default();
                v.player_task.clear();
                v.trial_reference = None;
                v.answer.clear();
                v.condition = None;
                v.cover_line = None;
            }
            return Some(v);
        }
        self.witnessed_division(speaker, audience)
    }
}

pub(super) fn raw(
    e: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    original: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let view = e.work_conversation(speaker, audience, original);
    if let Some(v) = view
        .as_ref()
        .filter(|v| v.step == "accept" && v.cover_line.is_some() && asks(original, &v.helper_task))
    {
        let actor = e.state.actors.get(speaker)?;
        let line = if actor.name == v.helper {
            format!(
                "I agreed to {}. I don't have a check from that shift to report.",
                v.helper_task
            )
        } else {
            format!(
                "I heard {} agree to {}. I haven't witnessed a check.",
                v.helper, v.helper_task
            )
        };
        return Some(account_only(
            original,
            &line,
            source,
            Some(v.source),
            recipe,
        ));
    }
    if view.as_ref().is_none_or(|v| v.shift.is_none())
        && e.division_history().any(|(v, _)| {
            v.step == "cover"
                && v.shift.as_ref().is_some_and(|s| {
                    (has_name(original, &s.keeper) || has_name(original, &s.subject))
                        && asks(original, &s.subject)
                })
        })
    {
        return Some(account_only(
            original,
            "I didn't witness that work. I can't tell you what happened there.",
            source,
            None,
            recipe,
        ));
    }
    let v = view?;
    if cue(original) && v.step == "accept" {
        let line = v.cover_line.as_ref()?;
        return start(e, speaker, &v, original, line, source, recipe).ok();
    }
    let s = v.shift.as_ref()?;
    if !asks(original, &s.subject) {
        return None;
    }
    let line = answer(e, speaker, &v)?;
    disclosure(e, speaker, &v, original, &line, source, recipe).ok()
}
fn account_only(
    original: &str,
    line: &str,
    source: u64,
    link: Option<u64>,
    recipe: CreatorRecipe,
) -> GameplayTurn {
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.social_reply = true;
    turn.record(
        CreatorGameplayKind::Lead,
        "Work account",
        line,
        source,
        link,
    );
    turn.reply = Some(line.into());
    turn
}
fn answer(e: &Engine, speaker: &str, v: &WorkDivisionView) -> Option<String> {
    let shift = v.shift.as_ref()?;
    let actor = e.state.actors.get(speaker)?;
    if actor.name == shift.keeper {
        return shift.report.clone();
    }
    if v.step == "reported" {
        return Some(format!("I heard {} say, “{}”", v.speaker, v.answer));
    }
    Some(format!(
        "I heard {} take the post. I didn't witness a later check.",
        shift.keeper
    ))
}
#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn read(
    e: &Engine,
    _state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    r: &Reading,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<Result<GameplayTurn, Error>> {
    let v = e.work_conversation(speaker, audience, original)?;
    if r.step == "cover" {
        if !cue(original)
            || r.source != Some(v.source)
            || r.player_task.is_some()
            || r.helper_task.is_some()
            || r.recipient.is_some()
            || r.choice.is_some()
        {
            return Some(Err(Error::Rule));
        }
        return Some(start(e, speaker, &v, original, line, source, recipe));
    }
    let shift = v.shift.as_ref()?;
    if !asks(original, &shift.subject) {
        return None;
    }
    if r.player_task.is_some()
        || r.helper_task.is_some()
        || r.recipient.is_some()
        || r.choice.is_some()
    {
        return Some(Err(Error::Rule));
    }
    if r.source != Some(v.source) {
        return Some(Err(Error::Rule));
    }
    Some(disclosure(e, speaker, &v, original, line, source, recipe))
}
fn start(
    e: &Engine,
    speaker: &str,
    v: &WorkDivisionView,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let a = e.state.actors.get(speaker).ok_or(Error::Rule)?;
    if !agreed_here(e, speaker, v.source)
        || v.step != "accept"
        || v.helper != a.name
        || v.recipient.is_some()
        || e.division_history()
            .find(|(row, _)| row.origin == v.origin && row.step != "checkpoint")
            .is_none_or(|(latest, _)| latest.source != v.source)
    {
        return Err(Error::Rule);
    }
    let p = post(e, &e.state, speaker, &v.helper_task).ok_or(Error::Rule)?;
    let subject = &p.subject;
    let mut choices = vec![p.opening()];
    if p.hand {
        choices.extend([
            format!("I am holding the {subject} here."),
            format!("I have the {subject} in my hand."),
            format!("I've got the {subject} in hand."),
            format!("I've got the {subject} here."),
            format!("I'm holding the {subject}."),
            format!("I have the {subject} here."),
        ]);
    }
    if !voice_matches(line, &choices) {
        return Err(Error::Rule);
    }
    let mut view = v.clone();
    view.source = source;
    view.step = "cover".into();
    view.answer = line.into();
    view.speaker = a.name.clone();
    view.cover_line = None;
    view.shift = Some(ShiftView {
        keeper: a.name.clone(),
        subject: p.subject.clone(),
        place: p.place.clone(),
        started: source,
        checkpoint: None,
        report: Some(p.report(false)),
    });
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.social_reply = true;
    turn.record(
        CreatorGameplayKind::Performed,
        "Shift started",
        &format!("{}: “{}”", a.name, line),
        source,
        Some(v.source),
    );
    turn.effects.last_mut().unwrap().division = Some(view);
    turn.reply = Some(line.into());
    Ok(turn)
}
fn voice_matches(line: &str, choices: &[String]) -> bool {
    let tokens = |s: &str| {
        normalized(s)
            .split(|c: char| !c.is_alphanumeric() && c != '\'')
            .filter(|w| !w.is_empty())
            .map(String::from)
            .collect::<Vec<_>>()
    };
    choices.iter().any(|s| tokens(s) == tokens(line))
}
fn disclosure(
    e: &Engine,
    speaker: &str,
    v: &WorkDivisionView,
    original: &str,
    line: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let expected = answer(e, speaker, v).ok_or(Error::Rule)?;

    let s = v.shift.as_ref().ok_or(Error::Rule)?;
    let actor = e.state.actors.get(speaker).ok_or(Error::Rule)?;
    let mut choices = vec![expected.clone()];
    if actor.name == s.keeper && s.checkpoint.is_some() {
        let n = &s.subject;
        if n != "post" {
            for claim in [
                format!("I checked the {n}. It was still in my hand."),
                format!("I checked that the {n} was still in my hand."),
                format!("When I checked, I was still holding the {n}."),
                format!("I checked and I was still holding the {n}."),
                format!("I checked the {n}. I was still holding it."),
                format!("When I checked, the {n} was still in my hand."),
            ] {
                choices.extend([
                    claim.clone(),
                    format!("{claim} That's what I saw."),
                    format!("{claim} I can speak for that moment."),
                ]);
            }
        }
    }
    if !voice_matches(line, &choices) {
        return Err(Error::Rule);
    }
    let mut turn = GameplayTurn::recall(original, recipe);
    turn.social_reply = true;
    // Link the report to a conversation, not a travel receipt the player did
    // not witness. The typed checkpoint still ties it to the keeper's action.
    turn.record(
        CreatorGameplayKind::Lead,
        "Work account",
        line,
        source,
        Some(v.source),
    );
    if actor.name == s.keeper {
        let mut disclosed = v.clone();
        disclosed.step = "reported".into();
        disclosed.source = source;
        disclosed.answer = line.into();
        disclosed.speaker = actor.name.clone();
        disclosed.player_task.clear();
        disclosed.trial_reference = None;
        disclosed.condition = None;
        disclosed.helper_task = format!("watch the {}", s.subject);
        turn.effects.last_mut().unwrap().division = Some(disclosed);
    }
    turn.reply = Some(line.into());
    Ok(turn)
}

pub(in crate::engine) fn stays_on_post(
    e: &Engine,
    id: &str,
    from: &str,
    partner_source: u64,
) -> bool {
    active_cover(e, id)
        .and_then(|d| d.shift.as_ref())
        .is_some_and(|s| {
            s.started >= partner_source
                && place_of(e, from).is_some_and(|(name, _)| name == s.place)
        })
}
#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(in crate::engine) fn departure_checkpoint(
    e: &Engine,
    state: &Projection,
    request: &Request,
    from: &str,
    to: &str,
    seq: &mut u64,
    events: &mut Vec<AcceptedEvent>,
    recipe: CreatorRecipe,
) -> Result<(), Error> {
    if from == to {
        return Ok(());
    }
    for (id, actor) in &state.actors {
        if id == &e.seed.player || !actor.alive || actor.location != from {
            continue;
        }
        let Some(v) = active_cover(e, id) else {
            continue;
        };
        let Some(s) = v.shift.as_ref() else { continue };
        if place_of(e, from).is_none_or(|(name, _)| name != s.place)
            || travel_check(e, s.started, id).is_some()
        {
            continue;
        }
        let Some(p) = post(e, state, id, &v.helper_task) else {
            continue;
        };
        let mut view = v.clone();
        view.step = "checkpoint".into();
        view.source = *seq;
        view.player_task.clear();
        view.trial_reference = None;
        view.answer = p.report(true);
        let marker = view.shift.as_mut().ok_or(Error::Rule)?;
        marker.checkpoint = Some(*seq);
        marker.report = Some(p.report(true));
        let mut turn = GameplayTurn::recall("", recipe);
        turn.record(
            CreatorGameplayKind::Performed,
            "Keeper checked the post",
            &p.report(true),
            *seq,
            Some(s.started),
        );
        turn.effects.last_mut().ok_or(Error::Rule)?.division = Some(view);
        let fx = CreatorDialogueEffects {
            comparison: false,
            practical: false,
            checked_action: None,
            source: *seq,
            notes: vec![],
            stats: vec![],
            ending: None,
            input_kind: Some(CreatorInputKind::Action),
            gameplay_version: recipe.version(),
            gameplay: turn.effects,
            scenes: vec![],
        };
        let mut event = e.goal_event(request, *seq, state.story_time, Effect::CreatorDialogue(fx));
        event.participants = BTreeSet::from([id.clone()]);
        event.witnesses = event.participants.clone();
        events.push(event);
        *seq = seq.checked_add(1).ok_or(Error::TooLarge)?;
    }
    Ok(())
}
