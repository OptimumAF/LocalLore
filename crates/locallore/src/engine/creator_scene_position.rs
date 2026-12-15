//! Within-room positioning does not create a new route or prove a sightline.
use super::{
    creator_gameplay::{direction::Role, GameplayTurn},
    *,
};
use crate::story_authoring::words;

pub(super) mod view_checks;

pub(super) const MOVED: &str = "Moved within the scene";
pub(super) const UNKNOWN: &str = "Local position not established";
pub(super) const CURRENT: &str = "Current scene position";
pub(super) const VIEW: &str = "View from the current position";
pub(super) const POSTURE: &str = "Posture witnessed";
pub(super) const POSTURE_CHECK: &str = "Posture and view question";
pub(super) const POSTURE_RECALL: &str = "Witness recalls posture";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScenePosition {
    pub room: String,
    pub anchor: String,
    pub actors: Vec<String>,
}

pub(super) struct PositionChoice {
    pub(super) label: &'static str,
    pub(super) options: Vec<(String, bool)>,
    position: Option<ScenePosition>,
    posture: Option<PostureCheck>,
    view_check: Option<ViewCheck>,
    offered_companion: Option<String>,
    consume_visit: Option<String>,
    basis: Option<u64>,
}

struct ViewCheck {
    subject: String,
    performed: bool,
    hold_after_agreement: bool,
    prerequisite: Option<String>,
    scene_condition: Option<String>,
}

fn strip_address<'a>(text: &'a str, speaker: &str) -> &'a str {
    text.trim()
        .split_once(',')
        .filter(|(name, _)| {
            name.trim().eq_ignore_ascii_case(speaker)
                || speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
        })
        .map_or(text.trim(), |(_, action)| action.trim())
}

fn mentions(input: &[String], target: &[String]) -> bool {
    !target.is_empty() && input.windows(target.len()).any(|part| part == target)
}

fn starts(input: &[String], phrase: &[&str]) -> bool {
    input.len() >= phrase.len() && input.iter().zip(phrase).all(|(w, p)| w == p)
}

#[derive(Clone, Copy)]
enum Posture {
    Crouch,
    Bend,
    Kneel,
    Squat,
}

impl Posture {
    fn parse(input: &[String]) -> Option<Self> {
        match input.first()?.as_str() {
            "crouch" | "crouched" => Some(Self::Crouch),
            "bend" | "bent" if starts(input.get(1..)?, &["down"]) => Some(Self::Bend),
            "kneel" | "knelt" => Some(Self::Kneel),
            "squat" | "squatted" => Some(Self::Squat),
            _ => None,
        }
    }

    fn phrase(self) -> (&'static str, &'static str) {
        match self {
            Self::Crouch => ("crouch", "crouched"),
            Self::Bend => ("bend down", "bent down"),
            Self::Kneel => ("kneel", "knelt"),
            Self::Squat => ("squat", "squatted"),
        }
    }
}

struct PostureCheck {
    demonstration: String,
    question: Option<String>,
}

fn visual_question(text: &str, speaker: &str) -> bool {
    let text = strip_address(text, speaker);
    let terms: Vec<_> = words(text).collect();
    let visual = terms.iter().any(|word| {
        matches!(
            word.as_str(),
            "see" | "seeing" | "visible" | "look" | "looks" | "sight" | "view" | "spot" | "make"
        )
    });
    let named = words(speaker).next();
    let indirect = (starts(&terms, &["i", "ask"]) || starts(&terms, &["ask"]))
        && terms
            .iter()
            .skip(if starts(&terms, &["i"]) { 2 } else { 1 })
            .take(1)
            .any(|word| {
                matches!(word.as_str(), "you" | "him" | "her" | "them")
                    || Some(word) == named.as_ref()
            })
        && terms
            .iter()
            .any(|word| matches!(word.as_str(), "what" | "whether" | "which" | "if" | "how"));
    visual
        && (text.ends_with('?') || indirect)
        && text
            .trim_end_matches(['?', '.'])
            .find(['?', '!', ';', '\n'])
            .is_none()
}

fn posture_check<'a>(
    command: &'a str,
    speaker: &str,
) -> Option<(Posture, Vec<String>, Option<&'a str>)> {
    if command.contains(['"', '“', '”']) {
        return None;
    }
    let and_ask = command.to_ascii_lowercase().find(" and ask ");
    let first_stop = command.find(['.', '!', '?', ';', '\n']);
    let split = match (first_stop, and_ask) {
        (Some(stop), Some(ask)) if ask < stop => Some((ask, ask + " and ".len())),
        (None, Some(ask)) => Some((ask, ask + " and ".len())),
        (Some(stop), _) if command.as_bytes()[stop] == b'?' => return None,
        (Some(stop), _) => Some((stop, stop + 1)),
        _ => None,
    };
    let (action, question) = split.map_or((command, ""), |(i, next)| {
        (&command[..i], command[next..].trim())
    });
    let input: Vec<_> = words(action).collect();
    if !starts(&input, &["i"])
        || input.iter().any(|word| {
            matches!(
                word.as_str(),
                "if" | "unless" | "not" | "never" | "pretend" | "or" | "and"
            )
        })
    {
        return None;
    }
    if !question.is_empty() && !visual_question(question, speaker) {
        return None;
    }
    let posture = Posture::parse(&input[1..])?;
    if input[1] != posture.phrase().0.split_whitespace().next()? {
        return None;
    }
    Some((posture, input, (!question.is_empty()).then_some(question)))
}

impl PositionChoice {
    pub(super) fn record(
        self,
        engine: &Engine,
        state: &mut CreatorState,
        draft: &str,
        index: usize,
        source: u64,
        recipe: CreatorRecipe,
    ) -> GameplayTurn {
        let Self {
            options,
            label,
            position,
            posture,
            view_check,
            offered_companion,
            consume_visit,
            basis,
        } = self;
        let (line, follows) = &options[index];
        let mut turn = GameplayTurn::recall(draft, recipe);
        turn.social_reply = true;
        turn.reply = Some(line.clone());
        if let Some(check) = view_check {
            let (kind, detail) = if check.performed {
                (CreatorGameplayKind::Performed, line.as_str())
            } else if matches!(
                label,
                view_checks::ALTERNATIVE
                    | view_checks::WAIT_FOR_WITNESS
                    | view_checks::WAIT_FOR_EVENT
            ) {
                (CreatorGameplayKind::Lead, check.subject.as_str())
            } else if *follows {
                (CreatorGameplayKind::Agreed, check.subject.as_str())
            } else {
                (CreatorGameplayKind::Declined, check.subject.as_str())
            };
            if let Some(position) = position {
                if let Some(actor) = position
                    .actors
                    .first()
                    .and_then(|id| engine.state.actors.get(id))
                {
                    let movement = format!("{} moved to {}.", actor.name, position.anchor);
                    turn.record(
                        CreatorGameplayKind::Performed,
                        MOVED,
                        &movement,
                        source,
                        basis,
                    );
                    if let Some(effect) = turn.effects.last_mut() {
                        effect.position = Some(position);
                    }
                }
            }
            if kind == CreatorGameplayKind::Agreed {
                if let Some(witness) = check.prerequisite.as_ref() {
                    turn.record(
                        CreatorGameplayKind::Lead,
                        view_checks::WAIT_FOR_WITNESS,
                        witness,
                        source,
                        Some(source),
                    );
                } else if let Some(condition) = check.scene_condition.as_ref() {
                    turn.record(
                        CreatorGameplayKind::Lead,
                        view_checks::WAIT_FOR_EVENT,
                        condition,
                        source,
                        Some(source),
                    );
                } else if check.hold_after_agreement {
                    turn.record(
                        CreatorGameplayKind::Lead,
                        view_checks::PAUSED,
                        "The observer is waiting for a separate cue.",
                        source,
                        Some(source),
                    );
                }
            }
            turn.record(kind, label, detail, source, basis);
        } else if let Some(posture) = posture {
            let detail = format!("Those present saw that {}.", posture.demonstration);
            turn.input_kind = if posture.question.is_some() {
                CreatorInputKind::Mixed
            } else {
                CreatorInputKind::Action
            };
            turn.record(
                CreatorGameplayKind::Performed,
                POSTURE,
                &detail,
                source,
                basis,
            );
            if let Some(effect) = turn.effects.last_mut() {
                effect.demonstration = Some(posture.demonstration);
            }
            if let Some(question) = posture.question {
                turn.record(
                    CreatorGameplayKind::Lead,
                    POSTURE_CHECK,
                    &question,
                    source,
                    basis,
                );
            }
        } else if let Some(mut position) = position {
            if let Some(other) = offered_companion.filter(|_| *follows) {
                position.actors.push(other);
            }
            if let Some((id, direction)) =
                consume_visit.and_then(|id| Some((id, state.direction.as_mut()?)))
            {
                if let Some(actor) = direction.partners.get_mut(&id) {
                    actor.role = Role::Finished;
                }
                if let Some(person) = engine.state.actors.get(&id) {
                    direction.source = source;
                    direction.decision =
                        format!("{} came to {} as agreed.", person.name, position.anchor);
                    direction.next = "Decide what to check from this spot.".into();
                }
            }
            let company = position
                .actors
                .iter()
                .skip(1)
                .find_map(|id| engine.state.actors.get(id))
                .map(|person| format!(" {} came with you.", person.name))
                .unwrap_or_default();
            let detail = format!(
                "You went to {}.{company} The view from that spot is still unchecked.",
                position.anchor
            );
            turn.input_kind = CreatorInputKind::Mixed;
            turn.record(
                CreatorGameplayKind::Performed,
                label,
                &detail,
                source,
                basis,
            );
            if let Some(effect) = turn.effects.last_mut() {
                effect.position = Some(position);
            }
        } else {
            turn.record(CreatorGameplayKind::Lead, label, line, source, basis);
        }
        turn
    }

    fn lead(label: &'static str, line: String, basis: Option<u64>) -> Self {
        Self {
            label,
            options: vec![(line, false)],
            position: None,
            posture: None,
            view_check: None,
            offered_companion: None,
            consume_visit: None,
            basis,
        }
    }
}

impl Engine {
    pub(crate) fn latest_scene_position(
        &self,
        actor: &str,
        audience: &BTreeSet<String>,
    ) -> Option<(&ScenePosition, u64)> {
        let room = &self.state.actors.get(actor)?.location;
        for receipt in self.receipts().iter().rev() {
            for event in receipt.events().iter().rev() {
                if matches!(event.outcome(), Effect::Moved { actor: moved, .. } if moved == actor) {
                    return None;
                }
                let Effect::CreatorDialogue(turn) = event.outcome() else {
                    continue;
                };
                if let Some(position) = turn.gameplay.iter().find_map(|effect| {
                    effect
                        .position
                        .as_ref()
                        .filter(|pos| pos.room == *room && pos.actors.iter().any(|id| id == actor))
                }) {
                    return audience
                        .is_subset(event.witnesses())
                        .then_some((position, event.sequence()));
                }
            }
        }
        None
    }

    pub(crate) fn scene_position_question(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<(String, Vec<String>)> {
        self.local_position_choice(
            speaker,
            audience,
            draft,
            CreatorRecipe::for_seed(&self.seed),
        )
        .map(|choice| {
            (
                choice.label.into(),
                choice.options.into_iter().map(|(line, _)| line).collect(),
            )
        })
    }

    fn local_posture_choice(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        command: &str,
        name: &str,
    ) -> Option<PositionChoice> {
        let input: Vec<_> = words(command).collect();
        if command.ends_with('?') {
            if let Some(i) = input
                .windows(2)
                .position(|pair| pair[0] == "see" && pair[1] == "me")
            {
                let asks_about_past = starts(&input, &["did", "you"])
                    || starts(&input, &["could", "you"])
                        && input
                            .iter()
                            .any(|word| matches!(word.as_str(), "earlier" | "before"));
                if let Some(posture) = Posture::parse(&input[i + 2..]).filter(|_| asks_about_past) {
                    let (verb, past) = posture.phrase();
                    let prefix = format!("you {past} at ");
                    let found = self
                        .receipts()
                        .iter()
                        .rev()
                        .flat_map(|receipt| receipt.events().iter().rev())
                        .filter(|event| {
                            audience.is_subset(event.witnesses())
                                && event.witnesses().contains(speaker)
                        })
                        .find_map(|event| {
                            let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                                return None;
                            };
                            let anchor = dialogue
                                .gameplay
                                .iter()
                                .filter(|effect| effect.title == POSTURE)
                                .find_map(|effect| {
                                    effect.demonstration.as_deref()?.strip_prefix(&prefix)
                                })?;
                            Some((anchor, event.sequence()))
                        });
                    return Some(match found {
                        Some((anchor, sequence)) => PositionChoice::lead(POSTURE_RECALL,
                            format!("I saw you {verb} at {anchor}. I can tell you where you were, but I can’t speak for what you saw."),
                            Some(sequence)),
                        None => PositionChoice::lead(POSTURE_RECALL, "I have no firsthand sighting of you doing that.".into(), None),
                    });
                }
                if starts(&input, &["if", "i"]) && Posture::parse(&input[2..]).is_some() {
                    let (position, source) =
                        self.latest_scene_position(&self.seed.player, audience)?;
                    return Some(PositionChoice::lead(VIEW,
                        format!("You’re at {} now. I don’t know what I’d be able to see once you change height there. Try it if you want to check.",
                            position.anchor), Some(source)));
                }
            }
        }

        let (posture, action, question) = posture_check(command, name)?;
        let (position, source) = self.latest_scene_position(&self.seed.player, audience)?;
        let anchor = &position.anchor;
        let anchor_words: Vec<_> = words(anchor).collect();
        let bare_anchor = anchor_words
            .strip_prefix(&["the".into()])
            .unwrap_or(&anchor_words);
        let explicit_place = action.iter().any(|word| {
            matches!(
                word.as_str(),
                "by" | "beside" | "near" | "at" | "behind" | "under" | "next"
            )
        });
        let (verb, past) = posture.phrase();
        if explicit_place && !mentions(&action, bare_anchor) {
            return Some(PositionChoice::lead(
                UNKNOWN,
                format!("I last saw you at {anchor}. Where exactly are you trying to {verb}?"),
                Some(source),
            ));
        }
        let reply = match question {
            Some(text) if mentions(&words(text).collect::<Vec<_>>(), &["see".into(), "me".into()]) =>
                format!("From this side I saw you {verb} at {anchor}. I haven’t taken that position myself."),
            Some(text) if words(text).any(|word| matches!(word.as_str(), "different" | "changed" | "change" | "clearer" | "better")) =>
                format!("I saw you {verb} at {anchor}. I haven’t confirmed a change from that height. What position do you want to compare it with?"),
            Some(_) => format!("I saw you {verb} at {anchor}. I haven’t checked what’s visible from that height yet."),
            None => format!("I saw you {verb} at {anchor}. What do you want to check from there?"),
        };
        let label = if question.is_some() {
            POSTURE_CHECK
        } else {
            POSTURE
        };
        let mut choice = PositionChoice::lead(label, reply, Some(source));
        choice.posture = Some(PostureCheck {
            demonstration: format!("you {past} at {anchor}"),
            question: question.map(str::to_owned),
        });
        Some(choice)
    }

    pub(super) fn local_position_choice(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
        recipe: CreatorRecipe,
    ) -> Option<PositionChoice> {
        if !recipe.local_positions() || !audience.contains(speaker) {
            return None;
        }
        let player = self.state.actors.get(&self.seed.player)?;
        let person = self
            .state
            .actors
            .get(speaker)
            .filter(|actor| actor.alive && actor.location == player.location)?;
        let room = &player.location;
        let origin = self.seed.initial_world.as_ref()?;
        let index = room.rsplit_once('-')?.1.parse::<usize>().ok()?;
        let here = origin.accepted.locations.get(index)?;
        let command = strip_address(draft, &person.name);
        let input: Vec<_> = words(command).collect();
        if recipe.positioned_postures() {
            if let Some(posture) =
                self.local_posture_choice(speaker, audience, command, &person.name)
            {
                return Some(posture);
            }
        }
        if recipe.requested_views() {
            if let Some(check) =
                self.requested_view_check(speaker, audience, command, &here.name, recipe)
            {
                return Some(check);
            }
        }
        if recipe.positioned_views()
            && command.ends_with('?')
            && input.iter().any(|word| word == "see")
            && input
                .iter()
                .any(|word| matches!(word.as_str(), "you" | "we"))
        {
            if let Some(from) = input.iter().position(|word| word == "from") {
                let at = &input[from + 1..];
                let speaker_position = self.latest_scene_position(speaker, audience);
                let player_position = self.latest_scene_position(&self.seed.player, audience);
                let refers_here = starts(at, &["here"]) || starts(at, &["where", "you", "are"]);
                let refers_to = |position: &ScenePosition| {
                    let anchor: Vec<_> = words(&position.anchor).collect();
                    let bare = anchor.strip_prefix(&["the".into()]).unwrap_or(&anchor);
                    starts(at, &["there"]) || mentions(at, bare)
                };
                if let Some((position, source)) =
                    speaker_position.filter(|(position, _)| refers_here || refers_to(position))
                {
                    let checked_since_arrival = self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter().rev())
                        .take_while(|event| event.sequence() > source)
                        .filter(|event| event.witnesses().contains(speaker) && audience.is_subset(event.witnesses()))
                        .any(|event| matches!(event.outcome(), Effect::CreatorDialogue(dialogue)
                            if dialogue.gameplay.iter().any(|effect| effect.kind == CreatorGameplayKind::Performed
                                && effect.practical.as_ref().is_some_and(|use_record| {
                                    let anchor: Vec<_> = words(&position.anchor).collect();
                                    mentions(&words(&use_record.target).collect::<Vec<_>>(), anchor.strip_prefix(&["the".into()]).unwrap_or(&anchor))
                                }))));
                    if !checked_since_arrival {
                        return Some(PositionChoice::lead(VIEW, format!(
                            "I’m at {}. I don’t have a confirmed view to report from this spot yet. What should we check?",
                            position.anchor
                        ), Some(source)));
                    }
                } else if let Some((position, source)) =
                    player_position.filter(|(position, _)| refers_to(position))
                {
                    return Some(PositionChoice::lead(VIEW, format!(
                        "I haven’t joined you at {}. I can’t tell you what’s visible from there.", position.anchor
                    ), Some(source)));
                }
            }
        }
        let asking_me =
            starts(&input, &["where", "am", "i"]) || starts(&input, &["where", "did", "i", "stop"]);
        let asking_us = starts(&input, &["where", "are", "we", "standing"]);
        let asking_you = starts(&input, &["where", "are", "you", "standing"])
            || starts(&input, &["where", "did", "you", "stop"]);
        if command.ends_with('?') && (asking_me || asking_us || asking_you) {
            let actor = if asking_you {
                speaker
            } else {
                self.seed.player.as_str()
            };
            let latest = |id| {
                self.latest_scene_position(id, audience)
                    .map(|(position, source)| (position.anchor.as_str(), source))
            };
            let found = latest(actor);
            let (line, basis) = match found {
                Some((anchor, source)) if asking_us => {
                    let together = latest(speaker).is_some_and(|(other, _)| other == anchor);
                    let line = if together {
                        format!("We’re together at {anchor} in {}.", here.name)
                    } else {
                        format!(
                            "You’re at {anchor} in {}. I haven’t joined you there.",
                            here.name
                        )
                    };
                    (line, Some(source))
                }
                Some((anchor, source)) if asking_you => {
                    (format!("I’m at {anchor} in {}.", here.name), Some(source))
                }
                Some((anchor, source)) => (
                    format!("You’re at {anchor} in {}.", here.name),
                    Some(source),
                ),
                None => (
                    format!(
                        "We’re in {}. I haven’t established a more precise position.",
                        here.name
                    ),
                    None,
                ),
            };
            return Some(PositionChoice::lead(CURRENT, line, basis));
        }

        if command.contains(['?', '"', '“', '”', ';', '\n']) {
            return None;
        }
        let first = command.split(['.', '!']).next()?;
        let input: Vec<_> = words(first).collect();
        let [i, motion, rest @ ..] = input.as_slice() else {
            return None;
        };
        if i != "i"
            || !matches!(
                motion.as_str(),
                "walk" | "go" | "step" | "move" | "head" | "stand" | "cross" | "sit"
            )
            || rest
                .iter()
                .any(|w| matches!(w.as_str(), "not" | "never" | "if" | "unless" | "might"))
        {
            return None;
        }
        let rest = if rest
            .first()
            .is_some_and(|w| matches!(w.as_str(), "over" | "down" | "up" | "back"))
        {
            &rest[1..]
        } else {
            rest
        };
        let mut companion = false;
        let rest = if starts(rest, &["with"]) {
            let names: Vec<_> = words(&person.name).collect();
            let tail = &rest[1..];
            let after = tail
                .strip_prefix(names.as_slice())
                .or_else(|| (tail.first()? == names.first()?).then_some(&tail[1..]))?;
            companion = true;
            after
        } else {
            rest
        };
        let [lead, target @ ..] = rest else {
            return None;
        };
        if !matches!(
            lead.as_str(),
            "to" | "toward" | "towards" | "by" | "beside" | "near" | "at" | "along"
        ) {
            return None;
        }
        let end = target
            .iter()
            .position(|word| {
                matches!(
                    word.as_str(),
                    "so" | "and" | "because" | "while" | "to" | "alone" | "with"
                )
            })
            .unwrap_or(target.len());
        if target.get(end).is_some_and(|word| word == "with") {
            let name: Vec<_> = words(&person.name).collect();
            let following = &target[end + 1..];
            if following.first() != name.first() {
                return None;
            }
            companion = true;
        }
        let target = &target[..end];
        if !target.last().is_some_and(|word| word.len() >= 3)
            || target.len() > 6
            || target.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "here" | "there" | "somewhere" | "him" | "her" | "them"
                )
            })
        {
            return None;
        }
        let noun_phrase =
            if starts(target, &["the"]) || starts(target, &["a"]) || starts(target, &["an"]) {
                &target[1..]
            } else {
                target
            };
        if origin.accepted.locations.iter().any(|place| {
            let names: Vec<_> = words(&place.name).collect();
            noun_phrase == names || noun_phrase.len() == 1 && names.last() == noun_phrase.last()
        }) {
            return None;
        }
        let matches_spot = |context: &str| {
            let context: Vec<_> = words(context).collect();
            mentions(&context, noun_phrase)
        };
        let known_here = matches_spot(&here.description)
            || origin.creator_rules.as_ref().is_some_and(|rules| {
                rules.practical_objects.iter().any(|tool| {
                    tool.place
                        .as_deref()
                        .is_some_and(|place| place.eq_ignore_ascii_case(&here.name))
                        && matches_spot(&tool.name)
                })
            });
        let mut room_at_event = room.as_str();
        let agreed_spot = self
            .receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .find_map(|event| {
                if let Effect::Moved { actor, from, .. } = event.outcome() {
                    if actor == &self.seed.player {
                        room_at_event = from;
                    }
                }
                if room_at_event != room
                    || !event.witnesses().contains(&self.seed.player)
                    || !audience.is_subset(event.witnesses())
                {
                    return None;
                }
                let Effect::CreatorDialogue(turn) = event.outcome() else {
                    return None;
                };
                turn.gameplay
                    .iter()
                    .any(|effect| {
                        effect.title == "Shared their own preference"
                            && matches_spot(&effect.detail)
                    })
                    .then_some(event.sequence())
            });
        if !known_here && agreed_spot.is_none() {
            // Missing local evidence is a limit on the action, not a cue to
            // recite a historic opening or invent a hidden route.
            return Some(PositionChoice::lead(
                UNKNOWN,
                format!(
                    "I haven’t established a spot called {} here in {}. Which place do you mean?",
                    target.join(" "),
                    here.name
                ),
                None,
            ));
        }
        let anchor = if noun_phrase == target {
            format!("the {}", target.join(" "))
        } else {
            target.join(" ")
        };
        let named_visit = self
            .state
            .creator
            .as_ref()
            .and_then(|state| state.direction.as_ref())
            .and_then(|direction| direction.partners.get(speaker))
            .filter(|person| {
                matches!(person.role, Role::Companion | Role::Visiting)
                    && person.location == *room
                    && matches_spot(&person.terms)
            });
        let alone = input.iter().any(|word| word == "alone");
        let accepted = named_visit.filter(|_| !alone);
        let mut actors = vec![self.seed.player.clone()];
        if accepted.is_some() {
            actors.push(speaker.to_owned());
        }
        let offered_companion =
            (companion && accepted.is_none() && !alone).then(|| speaker.to_owned());
        let options = if accepted.is_some() {
            vec![(
                format!("I’m with you at {anchor}, as we agreed. What should we check from here?"),
                false,
            )]
        } else if offered_companion.is_some() {
            vec![
                (
                    format!("Go ahead to {anchor}. I’ll stay here for now."),
                    false,
                ),
                (
                    format!(
                        "I’ll come with you to {anchor}. We can check the view once we’re there."
                    ),
                    true,
                ),
            ]
        } else {
            vec![(
                format!(
                    "You’re at {anchor} in {}. We can check what’s different from there.",
                    here.name
                ),
                false,
            )]
        };
        Some(PositionChoice {
            label: MOVED,
            options,
            position: Some(ScenePosition {
                room: room.clone(),
                anchor,
                actors,
            }),
            posture: None,
            view_check: None,
            offered_companion,
            consume_visit: accepted
                .filter(|visit| visit.role == Role::Companion)
                .map(|_| speaker.to_owned()),
            basis: accepted.map(|visit| visit.source).or(agreed_spot),
        })
    }
}
