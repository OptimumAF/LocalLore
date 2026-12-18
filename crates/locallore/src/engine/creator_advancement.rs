use super::*;
use crate::story_authoring::CreatorAdvancementRule as Rule;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Advancement {
    pub level: u16,
    pub xp: u16,
    pub xp_per_level: u16,
    pub assessment: String,
    pub ability: String,
    pub rank: u8,
    pub instructor: String,
    pub effort_stat: String,
    pub assignment_place: String,
    pub invitation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assessment_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub training_promise: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub training_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub performance_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invitation_source: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invitation_answer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_change: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_source: Option<u64>,
}

impl Advancement {
    pub(in crate::engine) fn new(rule: &Rule) -> Self {
        Self {
            level: 1,
            xp: 0,
            xp_per_level: rule.xp_per_level,
            assessment: rule.assessment.clone(),
            ability: rule.ability.clone(),
            rank: 0,
            instructor: String::new(),
            effort_stat: rule.effort_stat.clone(),
            assignment_place: rule.assignment_place.clone(),
            invitation: rule.invitation.clone(),
            assessment_source: None,
            training_promise: None,
            training_source: None,
            performance_source: None,
            invitation_source: None,
            invitation_answer: None,
            last_change: None,
            last_source: None,
        }
    }
    fn changed(&mut self, source: u64, detail: &str) {
        self.last_change = Some(detail.to_owned());
        self.last_source = Some(source);
    }
}

fn teacher(engine: &Engine, rule: &Rule) -> Option<(String, String)> {
    let origin = engine.seed.initial_world.as_ref()?;
    let role = rule.instructor.index();
    let name = &origin.accepted.characters.get(role)?.name;
    Some((
        format!("a-{}-{}", engine.seed.id.strip_prefix("world-")?, role + 1),
        name.clone(),
    ))
}

fn contains(input: &[String], choices: &str) -> bool {
    choices.split_whitespace().any(|w| has(input, w))
}

fn mentions(input: &[String], label: &str) -> bool {
    let parts = words(label).collect::<Vec<_>>();
    !parts.is_empty() && input.windows(parts.len()).any(|window| window == parts)
}

pub(super) fn assess(
    engine: &Engine,
    state: &mut CreatorState,
    rule: &Rule,
    audience: &BTreeSet<String>,
    source: u64,
    turn: &mut GameplayTurn,
) {
    let scope = AssessmentEvidence::Course;
    award_assessment(engine, state, rule, audience, source, turn, scope);
}

/// Declared object trials already validate location, operation, permission,
/// cost and witnesses. Let authored courses grade that result without
/// enabling the separate field-comparison or follow-on rule families.
pub(super) fn assess_checked_practical(
    engine: &Engine,
    state: &mut CreatorState,
    audience: &BTreeSet<String>,
    source: u64,
    turn: &mut GameplayTurn,
) {
    let Some(rule) = engine
        .seed
        .initial_world
        .as_ref()
        .and_then(|origin| origin.creator_rules.as_ref())
        .and_then(|rules| rules.advancement.as_ref())
    else {
        return;
    };
    award_assessment(
        engine,
        state,
        rule,
        audience,
        source,
        turn,
        AssessmentEvidence::DeclaredTrial,
    );
}

#[derive(Clone, Copy)]
enum AssessmentEvidence {
    Course,
    DeclaredTrial,
}

fn award_assessment(
    engine: &Engine,
    state: &mut CreatorState,
    rule: &Rule,
    audience: &BTreeSet<String>,
    source: u64,
    turn: &mut GameplayTurn,
    scope: AssessmentEvidence,
) {
    let Some((id, name)) = teacher(engine, rule) else {
        return;
    };
    let Some(a) = state.advancement.as_mut() else {
        return;
    };
    if a.assessment_source.is_some() || !audience.contains(&id) {
        return;
    }
    let evidence = turn.effects.iter().find(|e| match scope {
        AssessmentEvidence::Course => {
            e.accord
                .as_ref()
                .is_some_and(|acc| acc.kind == social_accord::Stage::Settled && acc.authority == id)
                || e.kind == CreatorGameplayKind::Performed
                    && (e.practical.is_some() || turn.field_comparison || turn.comparison)
        }
        AssessmentEvidence::DeclaredTrial => {
            e.source == source && e.kind == CreatorGameplayKind::Performed && e.practical.is_some()
        }
    });
    let Some(evidence) = evidence else { return };
    if matches!(scope, AssessmentEvidence::DeclaredTrial) || turn.recipe.mark_comparisons() {
        let origin = engine
            .seed
            .initial_world
            .as_ref()
            .expect("course origins have cast");
        let beneficiary = rule
            .beneficiary
            .and_then(|role| origin.accepted.characters.get(role.index()));
        let missing = if let Some(accord) = evidence.accord.as_ref() {
            beneficiary
                .filter(|p| accord.guest.as_deref() != Some(p.name.as_str()))
                .map(|p| format!("I can sign this assessment for a decision about {}. This agreement concerns someone else.", p.name))
        } else if turn.comparison && turn.evidence_object.is_none() {
            Some(
                "That's the first reading. I need the completed comparison before I can sign."
                    .to_owned(),
            )
        } else if !rule.evidence_objects.is_empty() {
            let object = evidence
                .practical
                .as_ref()
                .map(|p| p.tool.as_str())
                .or(turn.evidence_object.as_deref());
            (!object.is_some_and(|name| {
                rule.evidence_objects
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(name))
            }))
            .then(|| {
                format!(
                    "For this assessment I need to witness a result with {}.",
                    rule.evidence_objects.join(" or ")
                )
            })
        } else {
            None
        };
        if let Some(condition) = missing {
            let original = turn.reply.take().unwrap_or_default();
            turn.reply = Some(format!("{original}\n\n{name}: {condition}"));
            return;
        }
    }
    let Some(stat) = state
        .stats
        .iter()
        .find(|s| s.id == rule.award_stat && s.value < s.max)
    else {
        return;
    };
    let delta = rule.marks.min(stat.max - stat.value);
    a.assessment_source = Some(source);
    a.instructor = name.clone();
    a.xp = rule.xp;
    a.level = 1 + a.xp / rule.xp_per_level;
    let reason = format!(
        "{} signed {} after {}. {} +{}. {} XP; character level {}.",
        name, rule.assessment, evidence.title, stat.name, delta, a.xp, a.level
    );
    turn.course_delta = Some((stat.id.clone(), delta, reason.clone()));
    a.changed(source, &reason);
    let lesson = format!("{} enters the mark beside your name. “That gives me something I can check. Come and train with me in {} when you're ready.”",name, rule.ability);
    turn.reply = Some(match turn.reply.take() {
        Some(r) => format!("{r}\n\n{lesson}"),
        None => lesson,
    });
    turn.record(
        CreatorGameplayKind::Fulfilled,
        &rule.assessment,
        &reason,
        source,
        None,
    );
    turn.social_reply = true;
}

pub(super) fn addresses_technique(text: &str, ability: &str) -> bool {
    let input = words(text).collect::<Vec<_>>();
    mentions(&input, ability)
        && contains(&input, "teach train learn rehearse practice practise drill study demonstrate apply perform use execute invoke")
        && !contains(&input, "told said says shared heard remembers")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InvitationDecision {
    Accept,
    Decline,
}

fn refers_to_invitation(terms: &[&str], rule: &Rule) -> bool {
    if terms
        .iter()
        .any(|word| matches!(*word, "invite" | "invitation"))
    {
        return true;
    }
    let offer = words(&rule.invitation).collect::<Vec<_>>();
    let topic_word = |word: &str| {
        word.len() >= 4
            && !matches!(
                word,
                "could"
                    | "would"
                    | "will"
                    | "with"
                    | "your"
                    | "this"
                    | "that"
                    | "take"
                    | "want"
                    | "join"
                    | "come"
                    | "from"
            )
    };
    offer.windows(2).any(|pair| {
        topic_word(&pair[0])
            && topic_word(&pair[1])
            && terms
                .windows(2)
                .any(|term| term == [pair[0].as_str(), pair[1].as_str()])
    })
}

impl Engine {
    /// Supply a private counterproposal with the instructor's own terms.
    /// A mention of the work isn't proof of accepting it.
    pub(crate) fn open_course_terms(&self, speaker: &str, draft: &str) -> Option<String> {
        let course = self.state.creator.as_ref()?.advancement.as_ref()?;
        course.training_source?;
        let rule = self
            .seed
            .initial_world
            .as_ref()?
            .creator_rules
            .as_ref()?
            .advancement
            .as_ref()?;
        if course.invitation_answer.is_some() || teacher(self, rule)?.0 != speaker {
            return None;
        }
        let tokens = words(draft).collect::<Vec<_>>();
        let terms = tokens.iter().map(String::as_str).collect::<Vec<_>>();
        let asking = draft.contains('?');
        let offered_work = refers_to_invitation(&terms, rule);
        let finishing = asking
            && course.performance_source.is_some()
            && super::creator_dialogue::ends_course(&tokens);
        if !finishing
            && (!offered_work
                || !(asking
                    || contains(&tokens, "if unless provided assuming")
                    || terms.windows(2).any(|w| matches!(w, ["i", "will" | "ll"]))))
        {
            return None;
        }
        Some(course.invitation.clone())
    }
}

fn explicit_invitation_answer(
    text: &str,
    rule: &Rule,
    name: &str,
    direct: bool,
) -> Option<InvitationDecision> {
    let instructor = words(name).collect::<Vec<_>>();
    text.split_inclusive(['.', '!', '?', ';', '\n'])
        .find_map(|clause| {
            let clause = clause.trim();
            if clause.ends_with('?') || clause.starts_with(['"', '“', '\'', '‘', '(']) {
                return None;
            }
            let line = clause.split_once(',').map_or(clause, |(address, rest)| {
                let address = words(address).collect::<Vec<_>>();
                if !address.is_empty()
                    && (address == instructor
                        || instructor.starts_with(&address) && address.len() == 1)
                {
                    rest.trim_start()
                } else {
                    clause
                }
            });
            let line = words(line).collect::<Vec<_>>();
            if contains(&line, "if unless might maybe possibly later undecided") {
                return None;
            }
            let tokens = line.iter().map(String::as_str).collect::<Vec<_>>();
            // A performer can answer in terms of the offered work without
            // repeating "invitation". Do not invert "I won't take ..." or
            // turn a counteroffer into an acceptance.
            let mut answer = tokens.as_slice();
            if direct {
                answer = match answer {
                    ["yes" | "no" | "thanks", tail @ ..] => tail,
                    _ => answer,
                };
                if contains(&line, "but provided assuming unless instead") {
                    return None;
                }
                let verdict = match answer {
                    ["i", "ll" | "will", "take" | "join" | "do" | "cover" | "attend", rest @ ..] => Some((InvitationDecision::Accept,rest)),
                    ["i", "won" | "can" | "don", "t", "take" | "join" | "do" | "cover" | "attend" | "accept", rest @ ..]
                    | ["i", "will" | "can", "not", "take" | "join" | "do" | "cover" | "attend" | "accept", rest @ ..] => Some((InvitationDecision::Decline,rest)),
                    _ => None,
                };
                if let Some((decision,terms)) = verdict {
                    let object = match terms {
                        ["the" | "that" | "your" | "this", rest @ ..] => rest,
                        ["tomorrow" | "today", "s", rest @ ..] => rest,
                        _ => terms,
                    };
                    return refers_to_invitation(&object[..object.len().min(2)],rule).then_some(decision);
                }
            }
            let (decision, terms) = match answer {
                ["i", "accept" | "agree", rest @ ..]
                | ["i", "ll" | "will", "accept" | "agree", rest @ ..]
                | ["count", "me", "in", rest @ ..]
                | ["put", "my", "name", "down", rest @ ..] => (InvitationDecision::Accept, rest),
                ["i", "decline" | "refuse", rest @ ..]
                | ["i", "must", "decline", rest @ ..]
                | ["i", "have", "to", "decline", rest @ ..] => (InvitationDecision::Decline, rest),
                _ => return None,
            };
            refers_to_invitation(terms, rule).then_some(decision)
        })
}

pub(super) fn pending_invitation_addressed(
    engine: &Engine,
    state: &CreatorState,
    rule: &Rule,
    speaker: &str,
    text: &str,
    recipe: CreatorRecipe,
) -> bool {
    state
        .advancement
        .as_ref()
        .is_some_and(|a| a.training_source.is_some() && a.invitation_answer.is_none())
        && teacher(engine, rule).is_some_and(|(instructor, name)| {
            instructor == speaker
                && explicit_invitation_answer(text, rule, &name, recipe.course_closure()).is_some()
        })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn recall_invitation(
    engine: &Engine,
    state: &CreatorState,
    rule: &Rule,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let (instructor, _) = teacher(engine, rule)?;
    if instructor != speaker || !audience.contains(speaker) || !text.trim_end().ends_with('?') {
        return None;
    }
    let input = words(text).collect::<Vec<_>>();
    let terms = input.iter().map(String::as_str).collect::<Vec<_>>();
    if !contains(&input, "i me my we us")
        || !contains(
            &input,
            "record recorded say said answer answered decide decided roster",
        )
        || contains(&input, "if unless suppose imagine pretend")
        || !refers_to_invitation(&terms, rule)
    {
        return None;
    }

    let advancement = state.advancement.as_ref()?;
    let lesson = advancement.training_source?;
    let (basis, title, answer) = match advancement.invitation_answer.as_deref() {
        Some("accepted") => (
            advancement.invitation_source?,
            "Invitation answered",
            "I recorded your answer as yes.",
        ),
        Some("declined") => (
            advancement.invitation_source?,
            "Invitation answered",
            "I recorded that you declined.",
        ),
        None => (
            lesson,
            "Lesson completed",
            "I’m still waiting for your answer.",
        ),
        _ => return None,
    };
    let known = engine
        .records
        .iter()
        .rev()
        .filter_map(CanonicalRecord::receipt)
        .any(|receipt| {
            receipt.events().iter().any(|event| {
                event.sequence() == basis
                    && matches!(event.outcome(), Effect::CreatorDialogue(effects)
                    if effects.gameplay.iter().any(|entry| entry.title == title))
                    && audience
                        .iter()
                        .chain(std::iter::once(&engine.seed.player))
                        .all(|observer| {
                            engine.actor_event_eligible(
                                observer,
                                &engine.scope,
                                engine.revision(),
                                event,
                            )
                        })
            })
        });
    if !known {
        return None;
    }
    let reply = format!("{answer} I asked, “{}”", rule.invitation);
    let mut turn = GameplayTurn::recall(text, recipe);
    turn.record(
        CreatorGameplayKind::Lead,
        "Invitation record",
        &reply,
        source,
        Some(basis),
    );
    turn.reply = Some(reply);
    Some(turn)
}

pub(super) fn lesson(
    engine: &Engine,
    state: &mut CreatorState,
    rule: &Rule,
    speaker: &str,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let (instructor, name) = teacher(engine, rule)?;
    let effort = state.stats.iter().find(|s| s.id == rule.effort_stat)?;
    let a = state.advancement.as_mut()?;
    a.instructor = name.clone();
    let input = words(text).collect::<Vec<_>>();
    let has_any = |choices: &str| contains(&input, choices);
    let line = text.trim_end();
    let question = line.ends_with('?')
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "what"
                    | "why"
                    | "how"
                    | "when"
                    | "where"
                    | "would"
                    | "could"
                    | "can"
                    | "is"
                    | "which"
                    | "who"
            )
        });
    let named = mentions(&input, &rule.ability);
    let recent_lesson = recipe.mark_comparisons() && speaker == instructor && engine.receipts().last().is_some_and(|receipt| {
        receipt.events().iter().any(|event| event.witnesses().contains(speaker)
            && matches!(event.outcome(), Effect::CreatorDialogue(effects) if effects.gameplay.iter().any(|e|
                matches!(e.title.as_str(), "Lesson requirements" | "Practice arranged" | "Assessment record") || Some(e.source) == a.assessment_source)))
    });
    let supervised = recipe.mark_comparisons()
        && (named || recent_lesson && has_any("it that"))
        && has_any("through alongside together")
        && has_any("work go walk run try");
    let request_lesson_now = supervised
        && question
        && !has_any("how what if why would later tomorrow someday")
        && has_any("now together");
    let technique = supervised
        || named
        || (has_any("lesson technique training ability") && !has_any("different another"));
    let teaching = supervised
        || has_any("train practice practise teach learn drill rehearse coach study rehearse");
    let ability_words: Vec<_> = words(&rule.ability).collect();
    let compound_action = recipe.mark_comparisons()
        && input.windows(ability_words.len() + 1).any(|clause| {
            matches!(clause[0].as_str(), "and" | "then") && clause[1..] == ability_words
        });
    let named_action = compound_action
        || input
            .strip_prefix(&["i".to_owned()])
            .is_some_and(|tail| tail.starts_with(&words(&rule.ability).collect::<Vec<_>>()));
    let perform = named_action || has_any("apply use perform invoke execute demonstrate mark certify try test attempt press stamp sign");
    let refusal = has_any("decline pass refuse");
    let negated = has_any("not never cannot refuse pretend imagine")
        || input
            .windows(2)
            .any(|w| matches!(w[0].as_str(), "don" | "can" | "won" | "didn") && w[1] == "t");
    let conditional = future_or_conditional(&input)
        || has_any("someday later planning intend promise pretending");
    let personal = input.first().is_some_and(|w| {
        matches!(w.as_str(), "i" | "we" | "let" | "please")
            || teaching
                && matches!(
                    w.as_str(),
                    "teach" | "train" | "practice" | "learn" | "coach"
                )
            || perform
                && matches!(
                    w.as_str(),
                    "use" | "apply" | "perform" | "demonstrate" | "invoke"
                )
    });
    let mut turn = GameplayTurn::recall(text, recipe);
    turn.social_reply = true;
    let pending = a.training_source.is_some() && a.invitation_answer.is_none();
    let last_was_invitation = engine.receipts().last().is_some_and(|r| {
        r.events()
            .iter()
            .any(|e| Some(e.sequence()) == a.training_source)
    });
    let invitation = has_any("invitation invite")
        || mentions(&input, &rule.invitation)
        || last_was_invitation && input.len() <= 12;
    let accepts_invitation = recipe.mark_comparisons()
        && (mentions(&input, "count me in")
            || mentions(&input, "put my name down")
            || mentions(&input, "be there")
            || mentions(&input, "join you")
            || mentions(&input, "take the invitation"));
    let accept = has_any("accept count agree join yes take") || accepts_invitation;

    let explicit = !question
        && !conditional
        && !negated
        && personal
        && !line.trim_start().starts_with(['"', '“', '‘', '('])
        && !has_any("pretend imagine suggest discuss describe might")
        && (!recipe.mark_comparisons() || !has_any("ask asking about wonder wondering"));
    let asks_for_evidence = speaker == instructor && question && !named
        && has_any("convince convincing evidence demonstrate prove proof assess assessment qualify mark pass persuade")
        && !has_any("invitation invite");
    let explicit_invitation =
        if recipe.explicit_training_invitations() && pending && speaker == instructor {
            explicit_invitation_answer(text, rule, &name, recipe.course_closure())
        } else {
            None
        };
    let answers_invitation = pending
        && (!recipe.course_closure() || !has_any("but provided assuming unless if maybe instead"))
        && (invitation || accepts_invitation)
        && speaker == instructor
        && !question
        && (!conditional || accepts_invitation && !has_any("if maybe unless might should"))
        && (!negated || refusal)
        && (refusal || accept)
        && !teaching
        && !perform;
    use CreatorGameplayKind as Kind;
    let (kind, title, reply) = if asks_for_evidence {
        if a.assessment_source.is_some() {
            (
                Kind::Lead,
                "Assessment record",
                format!(
                    "I signed {}. You're ready to learn {} with me.",
                    rule.assessment, rule.ability
                ),
            )
        } else {
            let message = format!("{} Let me hear the terms you actually settle, or let me witness the practical result. Show me what your evidence leaves open.", rule.evidence);
            (Kind::Lead, "Assessment standard", message)
        }
    } else if answers_invitation || explicit_invitation.is_some() {
        let declining =
            explicit_invitation.map_or(refusal, |answer| answer == InvitationDecision::Decline);
        let (answer, response, kind) = if declining {
            (
                "declined",
                "I'll take your name off the invitation. Your earned mark stands.",
                Kind::Declined,
            )
        } else {
            (
                "accepted",
                "I'll put your name on the roster. You're welcome with us.",
                Kind::Agreed,
            )
        };
        a.invitation_answer = Some(answer.into());
        a.invitation_source = Some(source);
        a.changed(
            source,
            &format!("{name} recorded your answer: invitation {answer}."),
        );
        (kind, "Invitation answered", response.into())
    } else if recipe.mark_comparisons()
        && technique
        && teaching
        && personal
        && !negated
        && !question
        && has_any("promise will ll")
        && !has_any("if unless might maybe")
        && speaker == instructor
    {
        if a.rank > 0 {
            (
                Kind::Lead,
                "Lesson record",
                format!(
                    "You've already learned {} with me. You can practice on the assignment at {}.",
                    rule.ability, rule.assignment_place
                ),
            )
        } else if let Some(id) = a.training_promise {
            let terms = state
                .agreements
                .iter()
                .find(|g| g.id == id)
                .map_or("", |g| g.terms.as_str());
            (
                Kind::Lead,
                "Practice arranged",
                format!(
                    "I have your promise here: “{terms}” We'll do the lesson when you're ready."
                ),
            )
        } else if state.agreements.len() >= 64 {
            (
                Kind::Setback,
                "Promise register full",
                "I can't take another obligation for now.".into(),
            )
        } else {
            state.agreements.push(CreatorAgreement {
                id: source,
                partner: name.clone(),
                terms: text.to_owned(),
                status: CreatorAgreementStatus::Agreed,
                source,
                listener: speaker.into(),
                partner_id: Some(speaker.into()),
                promisor_id: Some(engine.seed.player.clone()),
                action: None,
                reserve: false,
            });
            a.training_promise = Some(source);
            let reason = format!("Promised {} to practice {}.", name, rule.ability);
            a.changed(source, &reason);
            (Kind::Agreed,"Practice arranged",format!("I'll hold a place for you. I'll sign the lesson when we've worked through {} together.",rule.ability))
        }
    } else if technique && teaching && (explicit || request_lesson_now && !negated) {
        if a.rank > 0 {
            (
                Kind::Lead,
                "Lesson record",
                format!(
                    "You've already learned {}. The next assignment is at {}.",
                    rule.ability, rule.assignment_place
                ),
            )
        } else if speaker != instructor {
            (
                Kind::Setback,
                "Instructor needed",
                format!(
                    "{} teaches that lesson. You'll need to practice with them.",
                    name
                ),
            )
        } else if a.assessment_source.is_none() {
            (
                Kind::Setback,
                "Assessment needed",
                format!(
                    "Let me see your evidence for {} first. {}",
                    rule.assessment, rule.evidence
                ),
            )
        } else {
            a.rank = 1;
            a.training_source = Some(source);
            if let Some(pledge) = a
                .training_promise
                .and_then(|id| state.agreements.iter_mut().find(|g| g.id == id))
            {
                pledge.status = CreatorAgreementStatus::Fulfilled;
                pledge.source = source;
                turn.record(
                    Kind::Fulfilled,
                    "Practice promise kept",
                    &pledge.terms,
                    source,
                    Some(pledge.id),
                );
            }
            let reason = format!(
                "{} taught you {} after {}. Skill rank 1.",
                name, rule.ability, rule.assessment
            );
            a.changed(source, &reason);
            let response = format!("I show you the sequence, then pass the work back. You repeat it under my eye. You can use {} at {} now. Allow one {} for the work. One more thing: {}", rule.ability, rule.assignment_place, effort.name, rule.invitation);
            (Kind::Learned, "Lesson completed", response)
        }
    } else if technique && (question || conditional || negated) {
        if conditional && !question && !negated && teaching && has_any("promise will ll") {
            return None; // Ordinary commitments keep their own terms and witnesses.
        }
        let explanation = format!(
            "{} teaches {} once {} is signed. Performing it at {} takes one {}.",
            name, rule.ability, rule.assessment, rule.assignment_place, effort.name
        );
        (Kind::Lead, "Lesson requirements", explanation)
    } else if named && perform && explicit {
        let location = &engine.state.actors.get(&engine.seed.player)?.location;
        let origin = engine.seed.initial_world.as_ref()?;
        let at = location.rsplit_once('-')?.1.parse::<usize>().ok()?;
        let assignment = origin
            .accepted
            .locations
            .get(at)?
            .name
            .eq_ignore_ascii_case(&rule.assignment_place);
        if a.rank == 0 {
            let line = format!(
                "That work requires {}. {} can teach it after your assessment.",
                rule.ability, name
            );
            (Kind::Setback, "Training needed", line)
        } else if !assignment {
            (
                Kind::Setback,
                "Assignment location",
                format!(
                    "The work for that technique is at {}.",
                    rule.assignment_place
                ),
            )
        } else if a.performance_source.is_some() {
            (
                Kind::Lead,
                "Completed assignment",
                if recipe.completed_course_readback() {
                    format!("You already used {} at {} for this assignment. You haven't spent any more {}.",
                        rule.ability, rule.assignment_place, effort.name)
                } else {
                    format!("You already completed this assignment. {}", rule.result)
                },
            )
        } else if effort.value <= effort.min {
            (
                Kind::Setback,
                "More effort needed",
                format!("You need one available {} to do that work.", effort.name),
            )
        } else {
            a.rank = 2;
            a.performance_source = Some(source);
            let reason = format!(
                "Used {} at {}. {} −1. Demonstrated skill rank 2.",
                rule.ability, rule.assignment_place, effort.name
            );
            turn.course_delta = Some((effort.id.clone(), -1, reason.clone()));
            a.changed(source, &reason);
            (
                Kind::Applied,
                "Assignment completed",
                format!(
                    "{} You used one {} to carry it through.",
                    rule.result, effort.name
                ),
            )
        }
    } else {
        return None;
    };
    let mut reply = reply;
    if a.performance_source.is_some()
        && a.invitation_answer.is_some()
        && (a.performance_source == Some(source) || a.invitation_source == Some(source))
    {
        reply.push_str(" Your assessment, lesson and field assignment are all signed off. This term is complete.");
    }
    turn.reply = Some(reply.clone());
    let earlier = if recipe.completed_course_readback() && title == "Completed assignment" {
        a.performance_source
    } else {
        None
    };
    turn.record(kind, title, &reply, source, earlier);
    Some(turn)
}
