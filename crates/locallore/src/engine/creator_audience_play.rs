//! A reversible stage action and a response from an unnamed audience.
//! Fresh proposals and replay use the same room, original words and witnesses.
use super::*;

const CHOICE: &str = "Audience choice";
const PLAYED: &str = "Played the next turn";

struct Beat {
    key: &'static str,
    observation: String,
    motion: Option<String>,
    source: Option<u64>,
}

fn parts(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn any(input: &[String], terms: &[&str]) -> bool {
    input.iter().any(|w| terms.contains(&w.as_str()))
}

// A real first-person action must precede the invitation. A suggested line,
// conditional rehearsal or invitation by itself doesn't move a prop.
fn invitation(draft: &str, scene: &[String]) -> Option<(String, String, String)> {
    // Keep a direct address after the movement in the same beat, including
    // "I spread ... . Children, which way ...?".
    let lower = draft.trim().to_ascii_lowercase();
    let offset = lower.rfind(". i ").map_or(0, |i| i + 2);
    let sentence = lower[offset..].trim();
    let tokens = parts(sentence);
    let input = tokens.as_slice();
    let [subject, verb, ..] = input else {
        return None;
    };
    let movement = [
        "pull", "spread", "part", "separate", "fan", "stretch", "slide", "hold", "lay", "open",
        "move", "draw", "split",
    ];
    if subject != "i"
        || !movement.contains(&verb.as_str())
        || !sentence.starts_with("i ")
        || any(
            input,
            &[
                "not", "never", "instead", "pretend", "if", "unless", "borrow", "take", "steal",
                "without", "imagine", "before", "together", "close", "don", "wait", "refuse",
                "locked", "leave", "won", "stop", "force",
            ],
        )
    {
        return None;
    }
    let ask = input.iter().position(|s| {
        matches!(
            s.as_str(),
            "ask"
                | "invite"
                | "let"
                | "offer"
                | "have"
                | "give"
                | "children"
                | "kids"
                | "audience"
                | "crowd"
                | "spectators"
                | "visitors"
        )
    })?;
    let (action, question) = input.split_at(ask);
    let prop = action.iter().find(|s| {
        matches!(
            s.as_str(),
            "ribbons"
                | "strings"
                | "strips"
                | "flags"
                | "ropes"
                | "cords"
                | "scarves"
                | "banners"
                | "panels"
                | "curtains"
                | "cards"
                | "threads"
                | "lanterns"
        ) && scene.contains(s)
    })?;
    if !any(
        action,
        &[
            "spread", "part", "separate", "fan", "open", "apart", "wide", "out", "sides", "fork",
            "split",
        ],
    ) || !any(
        question,
        &[
            "which", "choose", "pick", "decide", "vote", "point", "select", "prefer",
        ],
    ) {
        return None;
    }
    let group = question.iter().find(|s| {
        matches!(
            s.as_str(),
            "children" | "kids" | "audience" | "crowd" | "spectators" | "visitors"
        )
    })?;
    let respondent = match group.as_str() {
        "children" | "kids"
            if any(scene, &["children", "kids"])
                || (any(scene, &["child", "kid"]) && any(scene, &["audience", "crowd"])) =>
        {
            "A child"
        }
        "audience" if scene.contains(group) => "Someone in the audience",
        "crowd" if scene.contains(group) => "Someone in the crowd",
        "spectators" if scene.contains(group) => "A spectator",
        "visitors" if scene.contains(group) => "A visitor",
        _ => return None,
    };
    let route = question.iter().find_map(|w| {
        let noun = w.trim_end_matches('s');
        matches!(
            noun,
            "stream"
                | "way"
                | "path"
                | "route"
                | "side"
                | "channel"
                | "trail"
                | "road"
                | "fork"
                | "lane"
                | "river"
        )
        .then_some(noun)
    })?;
    Some((prop.clone(), respondent.into(), route.into()))
}

impl Engine {
    pub(crate) fn audience_options(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Vec<(String, String)> {
        self.planned_or_played(speaker, audience, draft)
            .unwrap_or_default()
            .into_iter()
            .map(|beat| (beat.key.into(), beat.observation))
            .collect()
    }

    fn planned_or_played(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<Vec<Beat>> {
        let choices = self.stage_choices(speaker, audience, draft)?;
        let words = parts(draft);
        if choices
            .iter()
            .any(|b| matches!(b.key, "left" | "right" | "follow" | "other"))
            && any(
                &words,
                &[
                    "imagine",
                    "suppose",
                    "tomorrow",
                    "later",
                    "someday",
                    "eventually",
                    "hypothetically",
                    "plan",
                    "might",
                ],
            )
        {
            return Some(vec![Beat {
                key: "defer",
                observation: String::new(),
                motion: None,
                source: None,
            }]);
        }
        Some(choices)
    }

    pub(super) fn stage_followthrough(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        clause: &str,
    ) -> Option<(String, u64)> {
        let mut choices = self.stage_choices(speaker, audience, clause)?;
        let beat = choices.pop()?;
        (choices.is_empty() && matches!(beat.key, "follow" | "other"))
            .then_some((beat.observation, beat.source?))
    }

    fn stage_choices(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<Vec<Beat>> {
        let here = &self.state.actors.get(speaker)?.location;
        if !audience.contains(speaker)
            || self.state.actors.get(&self.seed.player)?.location != *here
        {
            return None;
        }
        let origin = self.seed.initial_world.as_ref()?;
        let slot = here.rsplit('-').next()?.parse::<usize>().ok()?;
        let place = origin.accepted.locations.get(slot)?;
        let scene = self
            .creator_opening(origin)
            .filter(|_| slot == usize::from(origin.accepted.player_location))
            .map_or(place.description.as_str(), |alt| alt.opening.as_str());
        let room = parts(scene);
        if let Some((prop, respondent, route)) = invitation(draft, &room) {
            // Never let scenery substitute for a tool with authored permissions.
            if origin.creator_rules.as_ref().is_some_and(|r| {
                r.practical_objects.iter().any(|p| {
                    parts(&p.name)
                        .iter()
                        .any(|w| w.trim_end_matches('s') == prop.trim_end_matches('s'))
                })
            }) {
                return None;
            }
            return Some(
                ["left", "right"]
                    .map(|side| Beat {
                        key: side,
                        observation: format!("{respondent} points to the {side} {route}."),
                        motion: Some(format!("You spread the {prop} into two paths.")),
                        source: None,
                    })
                    .into(),
            );
        }

        // A hypothetical is a question about staging, even when it names
        // every element of a real demonstration.
        let words = parts(draft);
        if draft.trim_end().ends_with('?')
            && words.get(..2).is_some_and(|pair| {
                (pair[0] == "what" && pair[1] == "if")
                    || (["could", "should", "can"].contains(&pair[0].as_str())
                        && (pair[1] == "i" || pair[1] == "we"))
            })
            && any(&words, &["ask", "asked", "invite", "invited", "let"])
            && any(&words, &["choose", "pick", "which", "vote", "decide"])
            && any(
                &words,
                &[
                    "children",
                    "kids",
                    "audience",
                    "crowd",
                    "spectators",
                    "visitors",
                ],
            )
            && any(
                &room,
                &["audience", "crowd", "spectators", "visitors", "children"],
            )
            && words
                .iter()
                .any(|s| s.ends_with('s') && room.contains(s) && s.len() > 3)
        {
            return Some(vec![Beat {
                key: "consider",
                observation: "That would give them a say in the performance.".into(),
                motion: None,
                source: None,
            }]);
        }
        let recall = draft.trim_end().ends_with('?')
            && !any(
                &words,
                &[
                    "let", "invite", "ask", "if", "should", "would", "will", "might", "could",
                    "try",
                ],
            )
            && any(&words, &["which", "where", "what", "who", "remind"])
            && any(
                &words,
                &[
                    "choose", "chose", "chosen", "point", "pointed", "pick", "picked", "vote",
                    "voted", "want", "prefer", "decide", "say",
                ],
            );
        let play = words.get(1).is_some_and(|verb| {
            [
                "guide", "move", "steer", "lead", "send", "take", "follow", "play", "turn",
                "float", "sail", "carry", "nudge", "swim", "walk", "glide", "escort", "usher",
                "drift",
            ]
            .contains(&verb.as_str())
        }) && draft.trim_start().to_ascii_lowercase().starts_with("i ")
            && !draft.trim_end().ends_with('?')
            && !any(
                &words,
                &[
                    "not", "never", "if", "unless", "pretend", "might", "without", "back",
                ],
            )
            && any(
                &words,
                &[
                    "chosen", "picked", "chose", "their", "other", "opposite", "instead",
                    "pointed", "voted", "left", "right", "selected",
                ],
            );
        if !recall && !play {
            return None;
        }
        // A speaker who was outside the exchange has no result to quote.
        // The same response is available before any vote, without inspecting
        // another private conversation for possible wording.
        let unknown = || {
            (recall
                && any(
                    &words,
                    &["children", "audience", "crowd", "spectators", "visitors"],
                )
                && any(
                    &words,
                    &[
                        "stream", "route", "trail", "path", "way", "side", "channel", "lane",
                        "road", "fork",
                    ],
                )
                && any(
                    &room,
                    &["audience", "crowd", "spectators", "visitors", "children"],
                ))
            .then(|| {
                vec![Beat {
                    key: "unknown",
                    observation: "I can’t say which way they pointed.".into(),
                    motion: None,
                    source: None,
                }]
            })
        };
        let history = self.state.creator.as_ref()?;
        let mut played = false;
        for receipt in self.receipts().iter().rev() {
            for event in receipt.events() {
                let Effect::CreatorDialogue(fx) = event.outcome() else {
                    continue;
                };
                for g in &fx.gameplay {
                    if g.title != CHOICE && g.title != PLAYED {
                        continue;
                    }
                    if !history
                        .open_scenes
                        .iter()
                        .any(|beat| beat.source == g.source && beat.location == *here)
                    {
                        continue;
                    }
                    if !event.witnesses().contains(&self.seed.player)
                        || !audience.is_subset(event.witnesses())
                    {
                        return unknown();
                    }
                    if g.title == PLAYED {
                        played = true;
                        continue;
                    }
                    let (wire, _, _) = receipt.request().intent.addressed_dialogue()?;
                    let original = parse(wire).ok()?;
                    let (_, _, route) = invitation(&original.original, &room)?;
                    let side = original.audience_play?;

                    if recall
                        && (any(
                            &words,
                            &[
                                &route,
                                "children",
                                "child",
                                "kids",
                                "audience",
                                "visitors",
                                "spectators",
                                "crowd",
                                "they",
                                "them",
                            ],
                        ))
                    {
                        return Some(vec![Beat {
                            key: "recall",
                            observation: g.detail.clone(),
                            motion: None,
                            source: Some(g.source),
                        }]);
                    }
                    if !play
                        || played
                        || !any(&words, &[&route, "way", "path", "direction", "side"])
                    {
                        return None;
                    }
                    // This only moves a figure from the same performance, never a
                    // person, inventory item or the player between locations.
                    let figure = words.iter().find(|s| {
                        // The invitation need not name the figure. The next
                        // turn can introduce an existing stage figure by name.
                        room.windows(2).any(|pair| {
                            pair[1] == **s
                                && matches!(
                                    pair[0].as_str(),
                                    "paper"
                                        | "puppet"
                                        | "painted"
                                        | "toy"
                                        | "wooden"
                                        | "felt"
                                        | "cardboard"
                                        | "cloth"
                                        | "shadow"
                                        | "model"
                                        | "stuffed"
                                )
                        }) && !self
                            .state
                            .actors
                            .values()
                            .any(|a| parts(&a.name).contains(s))
                            && !origin.creator_rules.as_ref().is_some_and(|r| {
                                r.practical_objects
                                    .iter()
                                    .any(|p| parts(&p.name).contains(s))
                            })
                    })?;
                    let opposite = if side == "left" { "right" } else { "left" };
                    let named = any(&words, &["left", "right"]);
                    let other = any(&words, &["other", "opposite"])
                        || (named && any(&words, &[opposite]))
                        || (!named && any(&words, &["instead"]));
                    let target = if other { opposite } else { &side };
                    if any(&words, &[if other { side.as_str() } else { opposite }])
                        || (other
                            && any(&words, &["chosen", "picked", "voted"])
                            && !any(&words, &["instead", "opposite", "other"]))
                    {
                        return None;
                    }
                    return Some(vec![Beat {
                        key: if other { "other" } else { "follow" },
                        observation: format!("The {figure} takes the {target} {route}."),
                        motion: None,
                        source: Some(g.source),
                    }]);
                }
            }
        }
        unknown()
    }
}

// Separate envelope prevents attaching custody, a promise or a second
// unrelated action to an otherwise valid audience response.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    act: Act,
    audience_play: String,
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
    let options = if p.audience_play == "defer" {
        engine.planned_or_played(speaker, audience, &p.original)
    } else {
        engine.stage_choices(speaker, audience, &p.original)
    };
    let beat = options
        .ok_or(Error::Rule)?
        .into_iter()
        .find(|b| b.key == p.audience_play)
        .ok_or(Error::Rule)?;
    let question = if beat.key == "defer" {
        p.line.as_str()
    } else {
        p.line
            .strip_prefix(&beat.observation)
            .and_then(|s| s.strip_prefix(' '))
            .ok_or(Error::Rule)?
    };
    if p.act != Act::Respond
        || !question.ends_with('?')
        || !(8..=120).contains(&question.chars().count())
        || question[..question.len() - 1].contains(['.', '!', '?', '<', '>', '*', '[', ']', '"'])
        || question.chars().any(char::is_control)
        || any(
            &parts(question),
            &[
                "left",
                "right",
                "promised",
                "signed",
                "agreed",
                "proved",
                "unanimous",
                "everyone",
            ],
        )
    {
        return Err(Error::Rule);
    }
    let mut turn = GameplayTurn::recall(&p.original, recipe);
    turn.social_reply = true;
    if beat.key == "consider" || beat.key == "defer" {
        turn.record(
            CreatorGameplayKind::Lead,
            "Discussed staging",
            &p.line,
            source,
            None,
        );
    } else if beat.key == "unknown" {
        turn.record(
            CreatorGameplayKind::Lead,
            "Choice not witnessed",
            &p.line,
            source,
            None,
        );
    } else if beat.key == "recall" {
        turn.record(
            CreatorGameplayKind::Lead,
            "Recalled audience choice",
            &beat.observation,
            source,
            beat.source,
        );
    } else {
        turn.input_kind = CreatorInputKind::Mixed;
        if let Some(motion) = beat.motion {
            turn.record(
                CreatorGameplayKind::Performed,
                "Staged two paths",
                &motion,
                source,
                None,
            );
            turn.record(
                CreatorGameplayKind::Shared,
                CHOICE,
                &beat.observation,
                source,
                None,
            );
        } else {
            turn.record(
                CreatorGameplayKind::Performed,
                PLAYED,
                &beat.observation,
                source,
                beat.source,
            );
        }
        let dir = state.direction.get_or_insert_with(Default::default);
        dir.decision = beat.observation;
        dir.source = source;
        dir.next = question.into();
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
        line: p.line.clone(),
        detail: None,
        purpose: None,
    });
    turn.reply = Some(p.line);
    Ok(turn)
}
