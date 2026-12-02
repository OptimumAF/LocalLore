//! Player-directed scene beats. The model proposes a line; only the request
//! can designate a place, a speaker and the people who were actually there.
use super::*;

const PREFIX: &str = "Open scene: ";
pub(in crate::engine) fn is_wire(text: &str) -> bool {
    text.starts_with("Open scene: {")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Respond,
    Observe,
    Wait,
    Delegate,
    Withdraw,
    Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Undertaking {
    Accept,
    Decline,
    Continue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Responsibility {
    pub offer: String,
    pub answer: String,
    pub audience: BTreeSet<String>,
    pub source: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continued_at: Option<u64>,
}

/// A personal account is evidence of what the speaker chose to say. Its
/// interpretation does not grant custody, settle another person's decision,
/// or establish the physical cause of an observation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalWords {
    #[serde(default)]
    answering: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposed {
    act: Act,
    performed_clause: Option<String>,
    division: Option<work_division::Reading>,
    personal_words: Option<PersonalWords>,
    report_source: Option<u64>,
    relayed_source: Option<u64>,
    original: String,
    #[serde(default)]
    shown_pose: Option<String>,
    undertaking: Option<Undertaking>,
    #[serde(default)]
    followup_to: Option<u64>,
    undertaking_basis: Option<String>,
    line: String,
    #[serde(default)]
    basis: String,
    detail: Option<String>,
    purpose: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SceneBeat {
    pub source: u64,
    pub act: Act,
    pub speaker: String,
    pub audience: BTreeSet<String>,
    pub location: String,
    pub line: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

impl CreatorState {
    pub fn open_threads_for(&self, speaker: &str, audience: &BTreeSet<String>) -> Vec<String> {
        let mut entries: Vec<_> = self
            .open_scenes
            .iter()
            .rev()
            .filter(|b| b.audience.contains(speaker) && audience.is_subset(&b.audience))
            .take(5)
            .map(|b| {
                let mut text = Vec::new();
                if let Some(detail) = &b.detail {
                    text.push(format!("Introduced in the scene: {detail}"));
                }
                if let Some(purpose) = &b.purpose {
                    text.push(format!("Player's chosen purpose: {purpose}"));
                }
                text.push(b.line.clone());
                text.join(" · ")
            })
            .collect();
        if let Some(duty) = self
            .responsibilities
            .get(speaker)
            .filter(|r| audience.is_subset(&r.audience))
        {
            let status = if duty.continued_at.is_some() {
                "You continued your responsibility"
            } else {
                "Your accepted responsibility"
            };
            entries.insert(
                0,
                format!("{status}: {}. You said “{}”", duty.offer, duty.answer),
            );
        }
        entries
    }
}

impl Engine {
    /// Accept a separate operational question after a deed only when the
    /// first clause stands alone. The engine will check that entire clause
    /// against the authored action, including speaker, permissions and cost.
    pub fn deed_and_question(draft: &str) -> Option<(&str, &str)> {
        let draft = draft.trim();
        let lower = draft.to_ascii_lowercase();
        if !lower.starts_with("i ") {
            return None;
        }
        let (at, separator) = [".", "!", ";", "\n", ", then ", " and then ", " and i ask ", " and ask "]
            .into_iter()
            .filter_map(|separator| lower.find(separator).map(|at| (at, separator)))
            .min_by_key(|(at, _)| *at)?;
        let (deed, rest) = draft.split_at(at);
        let mut question = rest[separator.len()..].trim();
        for prefix in ["then i ask ", "i ask ", "ask "] {
            if question.get(..prefix.len()).is_some_and(|s| s.eq_ignore_ascii_case(prefix)) {
                question = question[prefix.len()..].trim();
                break;
            }
        }
        let first = question.split_whitespace().next()?.to_ascii_lowercase();
        if !matches!(first.as_str(), "who" | "what" | "when" | "where" | "why" | "how" | "which" | "whose")
            || question.trim_end_matches(['.', '?', '!']).contains(['.', '?', '!', ';', '\n'])
            || deed.contains(['?', '“', '”', '"'])
        {
            return None;
        }
        Some((deed.trim(), question))
    }

    /// Match a performed event noun to the authored verb and the same object.
    /// Restrict "take" to measurements: taking a drawing from its owner is
    /// not the act of drawing that owner.
    pub fn nominal_task_performed(source: &str, task: &str) -> bool {
        if source.trim_end().ends_with('?') || source.contains(['"', '“', '”', ';', '\n']) {
            return false;
        }
        let input: Vec<_> = words(source).collect();
        let pattern: Vec<_> = words(task).collect();
        let [actor, light, rest @ ..] = input.as_slice() else { return false };
        let [verb, object @ ..] = pattern.as_slice() else { return false };
        if actor != "i" || !matches!(light.as_str(), "perform" | "complete" | "carry" | "take" | "make" | "do") {
            return false;
        }
        let nouns: &[&str] = match verb.as_str() {
            "measure" => &["measure", "measurement"], "read" => &["reading"],
            "inspect" => &["inspection"], "observe" => &["observation"],
            "assess" => &["assessment"], "weigh" => &["weighing"],
            "compare" => &["comparison"], "count" => &["count"], "test" => &["test"],
            "scan" => &["scan"], "sample" => &["sample"],
            _ if light == "take" => return false,
            _ => &[],
        };
        let gerund = format!("{}ing", verb.trim_end_matches('e'));
        let significant = |w: &&String| !matches!(w.as_str(), "the" | "a" | "an");
        let object: Vec<_> = object.iter().filter(significant).collect();
        let rest = if light == "carry" {
            match rest.split_first() { Some((out, rest)) if out=="out" => rest, _ => return false }
        } else { rest };
        let rest: Vec<_> = rest.iter().filter(significant).collect();
        if object.is_empty() || rest.len() <= object.len() { return false; }
        let noun = |w: &String| nouns.contains(&w.as_str()) || *w==gerund;
        // "take a reading from the gauge" or "take a gauge reading". Require
        // the entire complement, so a different object or a condition fails.
        if let Some((event, rest)) = rest.split_first() {
            if noun(event) && matches!(rest, [prep, tail @ ..]
                if matches!(prep.as_str(), "of" | "on" | "from" | "at") && tail == object) {
                return true;
            }
        }
        rest.split_last().is_some_and(|(event, rest)| noun(event) && rest==object)
    }

    pub(crate) fn shared_personal_words(
        &self,
        audience: &BTreeSet<String>,
    ) -> Option<(u64, String, String)> {
        self.select_shared_words(audience, None)
    }

    pub(crate) fn select_shared_words(
        &self, audience: &BTreeSet<String>, other_than: Option<&str>,
    ) -> Option<(u64, String, String)> {
        self.receipts().iter().rev().find_map(|receipt| {
            let (_, actor, _) = receipt.request().intent.addressed_dialogue()?;
            if other_than.is_some_and(|speaker| speaker == actor) { return None; }
            let shared = |event: &AcceptedEvent| audience.is_subset(event.witnesses()) && event.witnesses().contains(&self.seed().player);
            let source = receipt.events().iter().filter(|event| shared(event)).find_map(|event| {
                let Effect::CreatorDialogue(fx) = event.outcome() else { return None };
                fx.gameplay.iter().find(|g| matches!(g.title.as_str(), "In their own words" | "Answered a witnessed choice")).map(|g|g.source)
            })?;
            let line = receipt.events().iter().filter(|event| shared(event)).find_map(|event| match event.outcome() {
                Effect::Said(claim) if &claim.speaker == actor && claim.source >= source => Some(claim.text.clone()),
                _ => None,
            })?;
            Some((source, self.state.actors.get(actor)?.name.clone(), line))
        })
    }

    /// Hearing the player pass on a preference does not make the recipient a
    /// witness to the first conversation. Only the clause the player disclosed
    /// is carried into the recipient's dialogue or later recall.
    pub(crate) fn reported_preference(&self,speaker:&str,audience:&BTreeSet<String>,draft:&str)
        -> Option<(u64,String,bool)> {
        let lower=draft.to_lowercase();
        let recall=["how do you know","who told you","did you hear","were you there","hear it yourself",
            "did you learn","who did you hear","where did you hear","where did that come from"]
            .iter().any(|q|lower.contains(q));
        let receiver=&self.state.actors.get(speaker)?.name;
        for receipt in self.receipts().iter().rev() {
            let Some((_,actor,_))=receipt.request().intent.addressed_dialogue() else {continue;};
            for ev in receipt.events() {
                let Effect::CreatorDialogue(fx)=ev.outcome() else {continue;};
                if !ev.witnesses().contains(&self.seed.player) {continue;}
                if recall && ev.witnesses().contains(speaker) && audience.is_subset(ev.witnesses()) {
                    if let Some(report)=fx.gameplay.iter().find(|g|g.title=="Heard the player's account") {
                        return Some((report.source,report.detail.clone(),true));
                    }
                }
                let Some(choice)=fx.gameplay.iter().find(|g|g.title=="In their own words") else {continue;};
                if ev.witnesses().contains(speaker) || actor==speaker {continue;}
                let who=&self.state.actors.get(actor)?.name;
                let first=who.split_whitespace().next()?;
                for sentence in draft.split_inclusive(['.', '!', '?', ';', '\n']) {
                    let clause=sentence.trim().trim_end_matches(['.', '!', ';']);
                    let clause = if clause.ends_with('?') {
                        let Some((statement, _)) = crate::play::report_and_question(clause) else { continue; };
                        statement
                    } else { clause };
                    let clause=clause.split_once(',').filter(|(target,_)|
                        receiver.split_whitespace().next().is_some_and(|first|target.trim().eq_ignore_ascii_case(first)) ||
                        target.trim().eq_ignore_ascii_case(receiver)).map_or(clause,|(_,claim)|claim.trim());
                    let Some((subject,rest)) = clause.split_once(' ') else {continue;};
                    let rest=if clause.to_lowercase().starts_with(&format!("{} ",who.to_lowercase())) {
                        clause.get(who.len()+1..)?
                    } else if subject.eq_ignore_ascii_case(first) {rest} else {continue;};
                    let predicate=rest.split_whitespace().next().unwrap_or("").to_lowercase();
                    if clause.len()<=155 && ["wants","wanted","prefers","preferred","chose","picked","said","asked","told","would"].contains(&predicate.as_str()) {
                        return Some((choice.source,clause.to_owned(),false));
                    }
                }
            }
        }
        None
    }

    /// Resolve a short scope change against the most recent offer from this
    /// conversation. The source is an actual heard exchange, including for
    /// saves which predate explicit references to offers.
    pub fn current_role_offer(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<(u64, String, String)> {
        let state = self.state.creator.as_ref()?;
        let here = &self.state.actors.get(speaker)?.location;
        let beat = state.open_scenes.iter().rev().find(|beat| {
            beat.speaker == speaker
                && beat.location == *here
                && beat.act == Act::Delegate
                && audience.is_subset(&beat.audience)
        })?;
        if self.revision().saturating_sub(beat.source) > 28
            || state
                .responsibilities
                .get(speaker)
                .is_some_and(|d| d.source >= beat.source)
            || state
                .open_scenes
                .iter()
                .any(|b| b.source > beat.source && matches!(b.act, Act::Finish | Act::Withdraw))
        {
            return None;
        }
        let mut source = beat.source;
        for _ in 0..8 {
            let receipt = self.receipts().iter().rev().find(|r| {
                r.events()
                    .iter()
                    .any(|e| e.sequence() == source && audience.is_subset(e.witnesses()))
            })?;
            let text = match &receipt.request().intent {
                Intent::Dialogue { text, .. } | Intent::GroupDialogue { text, .. } => text,
                _ => return None,
            };
            let proposal = parse(text).ok()?;
            if proposal.act != Act::Delegate {
                return None;
            }
            match proposal.followup_to {
                Some(previous) if previous < source => source = previous,
                Some(_) => return None,
                None => return Some((beat.source, proposal.original, beat.line.clone())),
            }
        }
        None
    }
}

fn parse(text: &str) -> Result<Proposed, Error> {
    serde_json::from_str(text.strip_prefix(PREFIX).ok_or(Error::Rule)?).map_err(|_| Error::Rule)
}

pub(in crate::engine) fn shown_pose(wire:&str, original:&str, recipe:CreatorRecipe)->Option<String> {
    let proposal=parse(wire).ok()?;
    if proposal.original!=original || proposal.act!=Act::Respond {return None;}
    if recipe.independent_motion() {
        if let Some(action) = Engine::recorded_player_motion(original, recipe) {
            if proposal.shown_pose.as_ref() == Some(&action) { return Some(action); }
        }
    }
    let candidate=Engine::recorded_pose(original,recipe)?;
    (proposal.shown_pose.as_ref()==Some(&candidate)).then_some(candidate)
}

/// Machine proposals are carried in the request for deterministic replay.
/// The player's attributed speech and private memory use their actual words.
pub(in crate::engine) fn original<'a>(request: &'a Request, text: &str) -> Result<&'a str, Error> {
    let read = match &request.intent {
        Intent::Dialogue {
            interpretation: Some(i),
            ..
        }
        | Intent::GroupDialogue {
            interpretation: Some(i),
            ..
        } => i,
        _ => return Err(Error::Rule),
    };
    if read.model_profile.is_none() || parse(text)?.original != read.original {
        return Err(Error::Rule);
    }
    Ok(&read.original)
}
fn clause(original: &str, candidate: Option<String>) -> Result<Option<String>, Error> {
    let Some(text) = candidate.filter(|t| !t.trim().is_empty()) else {
        return Ok(None);
    };
    if text.len() > 512 || !original.to_lowercase().contains(&text.to_lowercase()) {
        return Err(Error::Rule);
    }
    Ok(Some(text))
}
pub(in crate::engine) fn accept(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let p = parse(text)?;
    let actor = engine
        .state
        .actors
        .get(speaker)
        .ok_or(Error::UnknownReference)?;
    let line = p.line.trim();
    if recipe.named_signals() && p.act == Act::Respond && !line.is_empty() {
        let tokenize = |s: &str| s.split(|c:char| !c.is_alphanumeric()).filter(|w|!w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
        let request = tokenize(&p.original);
        let response = tokenize(line);
        if request.len() >= 4 && response.windows(request.len()).any(|span| span == request)
            || actor.name.split_whitespace().next().is_some_and(|name|
                line.starts_with(&format!("{name},")) || line.starts_with(&format!("{name} "))) {
            return Err(Error::Rule);
        }
    }
    if !audience.contains(speaker)
        || line.len() > 320
        || line.chars().any(char::is_control)
        || p.basis.len() > 960
        || p.original.trim().is_empty()
    {
        return Err(Error::Rule);
    }
    if let Some(prior) = p.relayed_source {
        if !recipe.task_replies() || p.act != Act::Respond || p.performed_clause.is_some() ||
            p.division.is_some() || p.report_source.is_some() || p.personal_words.is_some() ||
            p.shown_pose.is_some() || p.undertaking.is_some() || p.undertaking_basis.is_some() ||
            p.followup_to.is_some() || p.detail.is_some() || p.purpose.is_some() || !p.basis.is_empty() {
            return Err(Error::Rule);
        }
        let report = engine.report_reply(speaker, audience, &p.original).filter(|r| r.source == prior).ok_or(Error::Rule)?;
        let (label, _) = report.options.iter().find(|(_, phrase)| phrase == line).ok_or(Error::Rule)?;
        let mut turn = GameplayTurn::recall(&p.original, recipe);
        turn.social_reply = true;
        if *label == "Kept the account private" {
            turn.record(CreatorGameplayKind::Declined, label, line, source, None);
        } else if *label == "Agreed to wait before sharing" {
            turn.record(CreatorGameplayKind::Agreed, label, line, source, Some(prior));
        } else {
            let kind = if *label == "Source of the relayed account" { CreatorGameplayKind::Lead } else { CreatorGameplayKind::Shared };
            turn.record(kind, label, &report.claim, source, Some(prior));
        }
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(deed) = &p.performed_clause {
        if !recipe.task_replies()
            || p.act != Act::Respond || line.is_empty()
            || p.division.is_some() || p.report_source.is_some() || p.personal_words.is_some()
            || p.shown_pose.is_some() || p.undertaking.is_some() || p.followup_to.is_some()
            || p.undertaking_basis.is_some() || p.detail.is_some() || p.purpose.is_some()
            || !p.basis.is_empty()
        {
            return Err(Error::Rule);
        }
        let (performed, _) = Engine::deed_and_question(&p.original).ok_or(Error::Rule)?;
        if performed != deed && !(recipe.named_deeds() && deed.strip_prefix("I ").is_some_and(|task| {
            Engine::nominal_task_performed(performed, task)
                && engine.seed.initial_world.as_ref().and_then(|world| world.creator_rules.as_ref())
                    .is_some_and(|rules| rules.stats.iter().flat_map(|s| &s.changes)
                        .any(|change| change.action.is_some() && change.phrase == task))
        })) {
            return Err(Error::Rule);
        }
        // Re-evaluate the real action on the current branch. Merely mentioning
        // an authored phrase inside an interpretation cannot perform it.
        let mut turn = engine.creator_gameplay(state, speaker, audience, deed, source, recipe)?;
        if turn.checked_change.is_none() || !turn.effects.iter().any(|e|
            matches!(e.kind, CreatorGameplayKind::Performed | CreatorGameplayKind::Setback | CreatorGameplayKind::Fulfilled)) {
            return Err(Error::Rule);
        }
        turn.record(CreatorGameplayKind::Lead, "Answer to your follow-up", line, source, None);
        turn.reply = Some(line.to_owned());
        return Ok(turn);
    }
    if let Some(basis) = p.report_source {
        if p.act!=Act::Respond || p.division.is_some() || p.personal_words.is_some() || p.purpose.is_some()
            || p.undertaking.is_some() || p.detail.is_some() || !p.basis.is_empty() {return Err(Error::Rule);}
        let (prior,claim,recall)=engine.reported_preference(speaker,audience,&p.original).ok_or(Error::Rule)?;
        if basis!=prior || !line.starts_with(&format!("You told me, “{claim}.”")) {return Err(Error::Rule);}
        let mut turn=GameplayTurn::recall(&p.original,recipe);
        turn.social_reply=true;
        turn.record(if recall {CreatorGameplayKind::Lead} else {CreatorGameplayKind::Shared},
            if recall {"Source of the account"} else {"Heard the player's account"},&claim,source,Some(basis));
        turn.reply=Some(line.to_string());
        return Ok(turn);
    }
    if let Some(turn) = barriers::passage_constraint(&p.original, Some(line), source, recipe) {
        return Ok(turn);
    }
    let personal = p.personal_words.as_ref();
    if let Some(reading) = personal {
        if !recipe.lived_consequences() || p.act != Act::Respond || line.is_empty() ||
            p.division.is_some() || p.shown_pose.is_some() || p.undertaking.is_some() ||
            p.undertaking_basis.is_some() || p.followup_to.is_some() || p.detail.is_some() ||
            p.purpose.is_some() || !p.basis.is_empty() {
            return Err(Error::Rule);
        }
        if let Some(source) = reading.answering {
            if engine.shared_personal_words(audience).is_none_or(|s| s.0 != source)
                && !(recipe.return_signals() && engine.select_shared_words(audience, Some(speaker)).is_some_and(|s| s.0 == source)) {
                return Err(Error::Rule);
            }
        }
    }
    if let Some(division) = &p.division {
        if !recipe.work_division() || p.act != Act::Respond || line.is_empty() ||
            p.shown_pose.is_some() || p.undertaking.is_some() || p.undertaking_basis.is_some() ||
            p.followup_to.is_some() || p.detail.as_deref().is_some_and(|s|!s.is_empty()) ||
            p.purpose.as_deref().is_some_and(|s|!s.is_empty()) {return Err(Error::Rule);}
        return work_division::accept(engine,state,speaker,audience,division,&p.original,line,source,recipe);
    }
    if recipe.report_relay() && engine.relay_conversation_version(speaker,audience,&p.original,recipe).is_some() {
        // A separate untyped beat must not grant a permission, adopt a job or speak for
        // a witness when the player is negotiating delivery of a particular account.
        return Err(Error::Rule);
    }
    if p.shown_pose.is_some() && (!recipe.observed_action() || shown_pose(text,&p.original,recipe).is_none()) {
        return Err(Error::Rule);
    }
    if line.is_empty() {
        // The Director may have identified a performed relation even if no
        // generated reply was acceptable. This wire can only preserve that
        // observation. It cannot advance time, set a goal or speak for an NPC.
        if !recipe.independent_motion() || p.act != Act::Respond ||
            p.undertaking.is_some() || p.undertaking_basis.is_some() || p.followup_to.is_some() ||
            p.detail.as_deref().is_some_and(|s|!s.is_empty()) ||
            p.purpose.as_deref().is_some_and(|s|!s.is_empty()) { return Err(Error::Rule); }
        let motion = shown_pose(text,&p.original,recipe).ok_or(Error::Rule)?;
        let mut turn = GameplayTurn::recall(&p.original,recipe);
        turn.reply = Some(format!("I saw that {motion}."));
        return Ok(turn);
    }
    let prior_offer = if let Some(id) = p.followup_to {
        let (source, offer, _) = engine
            .current_role_offer(speaker, audience)
            .ok_or(Error::Rule)?;
        if id != source || p.act != Act::Delegate {
            return Err(Error::Rule);
        }
        Some(offer)
    } else {
        None
    };
    let offer = prior_offer.as_ref().map_or_else(
        || p.original.clone(),
        |job| format!("{job} · Revised scope: {}", p.original),
    );
    let purpose = clause(&p.original, p.purpose)?;
    let detail = clause(&p.original, p.detail)?;
    let mut turn = GameplayTurn::recall(&p.original, recipe);
    turn.social_reply = true;
    let (kind, title) = match p.act {
        Act::Respond if personal.is_some_and(|p| p.answering.is_some()) =>
            (CreatorGameplayKind::Performed, "Answered a witnessed choice"),
        Act::Respond if personal.is_some() => (CreatorGameplayKind::Shared, "In their own words"),
        Act::Respond => (CreatorGameplayKind::Lead, "Scene conversation"),
        Act::Observe => (CreatorGameplayKind::Lead, "Shared observation"),
        Act::Wait => (CreatorGameplayKind::Performed, "Time passed"),
        Act::Delegate if prior_offer.is_some() && p.undertaking.is_none() => {
            (CreatorGameplayKind::Proposed, "Terms still open")
        }
        Act::Delegate => (CreatorGameplayKind::Proposed, "Responsibility offered"),
        Act::Withdraw => (CreatorGameplayKind::GoalAbandoned, "Stepped away"),
        Act::Finish => (CreatorGameplayKind::GoalCompleted, "Episode concluded"),
    };
    // An incidental detail is a contribution to this scene, never a grant of
    // equipment, store credit, custody, skill or access. A speaker owns only
    // their own line; quoted claims do not become independently verified facts.
    if let Some(goal) = &purpose {
        if state
            .goal
            .as_ref()
            .is_none_or(|g| g.title != *goal || g.status != CreatorGoalStatus::Active)
        {
            direction::set_focus(state, goal, source);
            state.set_aside_practical_work();
            state.goal = Some(CreatorGoal {
                title: goal.clone(),
                status: CreatorGoalStatus::Active,
                source,
                action: None,
            });
        }
    }
    if matches!(p.act, Act::Withdraw | Act::Finish) {
        state.set_aside_practical_work();
        if p.act == Act::Finish || purpose.is_none() {
            let name = state
                .goal
                .as_ref()
                .filter(|g| g.status == CreatorGoalStatus::Active)
                .map(|g| g.title.clone())
                .unwrap_or_else(|| p.original.clone());
            state.goal = Some(CreatorGoal {
                title: name,
                status: CreatorGoalStatus::Completed,
                source,
                action: None,
            });
        }
    }
    let dir = state.direction.get_or_insert_with(Default::default);
    dir.source = source;
    dir.decision = match p.act {
        Act::Finish => format!(
            "You chose to end the episode here. {} said “{line}”",
            actor.name
        ),
        Act::Withdraw => format!("You stepped away. {} said “{line}”", actor.name),
        _ => format!("{} said “{line}”", actor.name),
    };
    dir.next = if p.act == Act::Finish {
        String::new()
    } else if line.ends_with('?') {
        line.to_owned()
    } else {
        format!("Decide how to respond to {}.", actor.name)
    };
    let mut basis = personal.and_then(|statement| statement.answering).or(p.followup_to);
    if let Some(decision) = p.undertaking {
        if recipe.verified_voice() {
            let quote = p
                .undertaking_basis
                .as_deref()
                .map(str::trim)
                .filter(|q| q.len() >= 4 && line.contains(q))
                .ok_or(Error::Rule)?;
            let tokens = words(quote).collect::<Vec<_>>();
            let first_person = tokens
                .iter()
                .any(|w| matches!(w.as_str(), "i" | "me" | "my" | "mine" | "we" | "us"));
            if !first_person || p.original.to_lowercase().contains(&quote.to_lowercase()) {
                return Err(Error::Rule);
            }
        }

        if !recipe.scene_continuation() {
            return Err(Error::Rule);
        }
        match (p.act, decision) {
            (Act::Delegate, Undertaking::Accept) => {
                if state
                    .responsibilities
                    .get(speaker)
                    .is_some_and(|d| d.continued_at.is_none() && d.offer != offer)
                {
                    return Err(Error::Rule);
                }
                state.responsibilities.insert(
                    speaker.into(),
                    Responsibility {
                        // A qualified acceptance assigns only the work the actor actually voiced.
                        // The earlier, possibly broader request remains reachable via the record.
                        offer: if prior_offer.is_some() { line.into() } else { offer.clone() },
                        answer: line.into(),
                        audience: audience.clone(),
                        source,
                        continued_at: None,
                    },
                );
                dir.decision = format!("{} took responsibility: “{line}”", actor.name);
                dir.next = format!(
                    "You can leave this with {} or ask how they plan to do it.",
                    actor.name
                );
            }
            (Act::Delegate, Undertaking::Decline) => {
                dir.decision = format!("{} declined: “{line}”", actor.name);
            }
            (Act::Wait | Act::Withdraw, Undertaking::Continue) => {
                let duty = state
                    .responsibilities
                    .get_mut(speaker)
                    .filter(|d| {
                        d.continued_at.is_none()
                            && audience.is_subset(&d.audience)
                            && d.source < source
                    })
                    .ok_or(Error::Rule)?;
                basis = Some(duty.source);
                duty.continued_at = Some(source);
                dir.decision = format!("{} continued the agreed job: “{line}”", actor.name);
                dir.next = format!("The job is with {}. Your next move is yours.", actor.name);
            }
            _ => return Err(Error::Rule),
        }
    }
    let record = if let Some(value) = &detail {
        format!("You introduced “{value}”. {}: {line}", actor.name)
    } else {
        format!("{}: {line}", actor.name)
    };
    if state.open_scenes.len() >= 32 {
        state.open_scenes.remove(0);
    }
    state.open_scenes.push(SceneBeat {
        source,
        act: p.act,
        speaker: speaker.into(),
        audience: audience.clone(),
        location: actor.location.clone(),
        line: line.into(),
        detail,
        purpose,
    });
    turn.record(kind, title, &record, source, basis);
    turn.reply = Some(line.into());
    Ok(turn)
}
