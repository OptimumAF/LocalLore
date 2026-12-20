//! A holder can change how they keep an entrusted object without giving it
//! away. Only the original holder and witnesses can act on that handoff.
use super::*;

const PLACED: &str = "Item positioned";
const DECLINED: &str = "Placement declined";
const ACCOUNT: &str = "Position recalled";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keeping {
    pub item: String,
    pub anchor: String,
    pub position: String,
    pub limit: Option<String>,
    pub recall: Option<String>,
    pub refused: bool,
    pub basis: u64,
    pub question: Option<&'static str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestBody {
    act: Act,
    original: String,
    keeping: String,
    holding_source: u64,
    holding_position: String,
    line: String,
}

fn tokens(s: &str) -> Vec<String> {
    words(s).collect()
}

fn any(t: &[String], alternatives: &[&str]) -> bool {
    t.iter().any(|word| alternatives.contains(&word.as_str()))
}

impl Keeping {
    // A question, future commitment, or assertion about a different place
    // cannot stand in for the completed act. The model may retry the voice.
    pub fn accepts_words(&self, mode: &str, line: &str) -> bool {
        let said = tokens(line);
        if line.is_empty()
            || line.len() > 360
            || line.chars().any(char::is_control)
            || line.ends_with('?')
            || any(&said, &["promised", "agreed", "agreement"])
        {
            return false;
        }
        let object = line.to_lowercase().contains(&self.item.to_lowercase());
        // An opinion can refer to the transfer, but cannot stand in for
        // consent, a fresh promise, a change of custody, or an inspection.
        if let Some(question) = self.question {
            if mode != question
                || !object
                || any(
                    &said,
                    &[
                        "will", "shall", "ll", "promise", "promises", "returned", "opened", "sold",
                        "bought",
                    ],
                )
            {
                return false;
            }
            return match question {
                "origin" => {
                    let source = said.windows(2).any(|w| {
                        (w[0] == "you"
                            && matches!(w[1].as_str(), "gave" | "handed" | "passed" | "entrusted"))
                            || (w[0] == "from" && w[1] == "you")
                    });
                    source
                        && !any(
                            &said,
                            &["else", "originally", "wrote", "found", "bought", "sold"],
                        )
                }
                "view" => {
                    any(&said, &["i", "my", "me", "our"])
                        && !any(&said, &["gave", "delivered", "read", "told"])
                }
                _ => false,
            };
        }
        if matches!(mode, "origin" | "view") {
            return false;
        }
        if self.refused {
            return mode == "recall"
                && (said.contains(&self.anchor) || object)
                && !line.to_lowercase().contains(&self.position);
        }
        if !said.contains(&self.anchor) {
            return false;
        }
        if mode == "decline" {
            return self.limit.as_ref().is_none_or(|s| {
                tokens(s).iter().any(|w| {
                    matches!(
                        w.as_str(),
                        "locked" | "sealed" | "closed" | "shut" | "inaccessible"
                    ) && said.contains(w)
                })
            });
        }
        object
            && line.to_lowercase().contains(&self.position)
            && !future_or_conditional(&said)
            && !any(&said, &["not", "never", "cannot", "instead"])
    }
}

impl Engine {
    pub fn keeping_request(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        draft: &str,
    ) -> Option<Keeping> {
        let state = self.state.creator.as_ref()?;
        let actor = self.state.actors.get(speaker)?;
        let here = &actor.location;
        if !actor.alive
            || !audience.contains(speaker)
            || &self.state.actors.get(&self.seed.player)?.location != here
            || state.custody.is_empty()
        {
            return None;
        }
        let input = tokens(draft);
        let mut held = state.custody.iter().filter(|item| {
            if item.holder_id != speaker || item.quantity == 0 {
                return false;
            }
            self.records
                .iter()
                .rev()
                .filter_map(CanonicalRecord::receipt)
                .flat_map(|r| r.events())
                .find(|e| e.sequence() == item.source)
                .is_some_and(|e| {
                    audience.is_subset(e.witnesses()) &&
                    matches!(e.outcome(), Effect::CreatorDialogue(d) if d.gameplay.iter()
                        .any(|g| g.kind == CreatorGameplayKind::Entrusted && g.source == item.source))
                })
        });
        let first = held.next()?;
        let item = if let Some(second) = held.next() {
            let mut named = [first, second]
                .into_iter()
                .chain(held)
                .filter(|item| input.iter().any(|w| noun_key(w) == item.subject));
            let selected = named.next()?;
            if named.next().is_some() {
                return None;
            }
            selected
        } else {
            first
        };
        let item_name = item.display_name.clone();
        let explicit = input.iter().any(|w| noun_key(w) == item.subject);
        let pronoun = any(&input, &["it", "them"]);
        let original = draft.trim();
        // The visible holder can discuss a direct transfer without changing
        // the item. A reserve or an earlier owner's handoff does not establish
        // that the player personally gave this particular object to the holder.
        if original.ends_with('?')
            && (explicit || pronoun)
            && !any(
                &input,
                &["if", "unless", "might", "would", "could", "should"],
            )
            && input
                .iter()
                .filter(|w| matches!(w.as_str(), "who" | "where" | "how" | "what"))
                .count()
                == 1
        {
            let provenance = any(&input, &["who", "where", "how"])
                && (any(
                    &input,
                    &["gave", "handed", "got", "received", "came", "come"],
                ) || (any(&input, &["get"]) && any(&input, &["did"])));
            let judgment = any(&input, &["what", "how"])
                && any(&input, &["opinion", "feel", "think"])
                && any(&input, &["about", "of"]);
            let about_holder = any(&input, &["you", "your"])
                || (any(&input, &["where"]) && any(&input, &["from"]));
            let related = explicit
                || self
                    .records
                    .iter()
                    .rev()
                    .filter_map(CanonicalRecord::receipt)
                    .find_map(|r| {
                        r.events().iter().find_map(|e| match e.outcome() {
                            Effect::CreatorDialogue(d) => Some(
                                audience.is_subset(e.witnesses())
                                    && d.gameplay.iter().any(|g| {
                                        g.source == item.source
                                            || g.agreement == Some(item.source)
                                            || (g.title == ACCOUNT
                                                && tokens(&g.detail)
                                                    .iter()
                                                    .any(|w| noun_key(w) == item.subject))
                                    }),
                            ),
                            _ => None,
                        })
                    })
                    .unwrap_or(false);
            if related && about_holder && (provenance || judgment) {
                let direct = self.records.iter().rev()
                    .filter_map(CanonicalRecord::receipt)
                    .flat_map(|r| r.events())
                    .find(|e| e.sequence() == item.source)
                    .is_some_and(|e| matches!(e.outcome(), Effect::CreatorDialogue(d)
                        if d.gameplay.iter().any(|g| g.title == "Custody entrusted" && g.source == item.source)));
                if direct {
                    return Some(Keeping {
                        item: item_name,
                        position: String::new(),
                        anchor: String::new(),
                        limit: None,
                        recall: None,
                        refused: false,
                        basis: item.source,
                        question: Some(if provenance { "origin" } else { "view" }),
                    });
                }
            }
        }
        // An item can also be the subject of questions about its origin,
        // value or a proposed use. Only recall a location when the question
        // asks for that information or for the holder's completed action.
        let location = input.iter().position(|w| w == "where").is_some_and(|i| {
            let clause = &input[i + 1..];
            clause
                .first()
                .is_some_and(|w| matches!(w.as_str(), "is" | "are" | "s"))
                || any(
                    clause,
                    &["put", "placed", "kept", "left", "leave", "keeping"],
                )
        });
        let handling = input.iter().any(|w| w == "what")
            && input
                .windows(2)
                .any(|pair| matches!(pair[0].as_str(), "do" | "done" | "did") && pair[1] == "with");
        let inquiry = (explicit || pronoun) && (location || handling);
        if inquiry && !any(&input, &["if", "could", "would", "should", "might", "can"]) {
            // A private revision cannot turn into public knowledge. Neither
            // should it expose a previous position as the current one.
            for receipt in self
                .records
                .iter()
                .rev()
                .filter_map(CanonicalRecord::receipt)
            {
                let Some(event) = receipt
                    .events()
                    .iter()
                    .find(|e| matches!(e.outcome(), Effect::CreatorDialogue(_)))
                else {
                    continue;
                };
                if event.sequence() <= item.source {
                    break;
                }
                let Effect::CreatorDialogue(d) = event.outcome() else {
                    continue;
                };
                let Some(result) = d.gameplay.iter().find(|g| {
                    matches!(g.title.as_str(), PLACED | DECLINED)
                        && g.agreement == Some(item.source)
                }) else {
                    continue;
                };
                if !audience.is_subset(event.witnesses()) {
                    return None;
                }
                let (wire, _, _) = receipt.request().intent.addressed_dialogue()?;
                let prior: RequestBody = serde_json::from_str(wire.strip_prefix(PREFIX)?).ok()?;
                return Some(Keeping {
                    item: item_name,
                    anchor: tokens(&prior.holding_position).pop()?,
                    position: prior.holding_position,
                    refused: result.title == DECLINED,
                    recall: Some(prior.line),
                    limit: None,
                    basis: event.sequence(),
                    question: None,
                });
            }
            return None;
        }
        if original.starts_with(['"', '“', '\''])
            || input.is_empty()
            || any(
                &input,
                &["if", "unless", "pretend", "imagine", "hypothetically"],
            )
            || matches!(
                input[0].as_str(),
                "i" | "we"
                    | "he"
                    | "she"
                    | "they"
                    | "why"
                    | "who"
                    | "where"
                    | "what"
                    | "did"
                    | "have"
                    | "was"
                    | "is"
            )
            || original.ends_with('?') && !any(&input, &["you"])
        {
            return None;
        }
        let origin = self.seed.initial_world.as_ref()?;
        let slot = here.rsplit('-').next()?.parse::<usize>().ok()?;
        let place = origin.accepted.locations.get(slot)?;
        let room = self
            .creator_opening(origin)
            .filter(|_| slot == usize::from(origin.accepted.player_location))
            .map_or(place.description.as_str(), |alt| alt.opening.as_str());
        let scene = tokens(room);
        let at = input.iter().position(|s| {
            matches!(
                s.as_str(),
                "inside"
                    | "in"
                    | "into"
                    | "under"
                    | "beneath"
                    | "underneath"
                    | "behind"
                    | "against"
                    | "beside"
                    | "on"
                    | "atop"
                    | "above"
                    | "alongside"
            )
        })?;
        let lead = &input[..at];
        if any(
            lead,
            &["not", "never", "don", "avoid", "until", "no", "later"],
        ) || !(lead.is_empty()
            || lead
                .iter()
                .any(|w| noun_key(w) == item.subject || w == "it" || w == "them"))
        {
            return None;
        }
        let distance = input[at + 1..]
            .iter()
            .take(6)
            .take_while(|w| {
                !matches!(
                    w.as_str(),
                    "but"
                        | "and"
                        | "then"
                        | "so"
                        | "leave"
                        | "keep"
                        | "with"
                        | "please"
                        | "instead"
                        | "without"
                )
            })
            .count();
        if distance == 0 {
            return None;
        }
        let anchor = input[at + distance].clone();
        if anchor.len() < 3
            || !scene.contains(&anchor)
            || noun_key(&anchor) == item.subject
            || origin.creator_rules.as_ref().is_some_and(|rules| {
                rules.practical_objects.iter().any(|obj| {
                    tokens(&obj.name).contains(&anchor) || tokens(&obj.name).contains(&item.subject)
                })
            })
        {
            return None;
        }
        let position = input[at..=at + distance].join(" ");
        let facts = self
            .observed_facts(speaker, &self.scope, self.revision())
            .ok()?;
        let prefix = format!("Character {}: ", actor.name);
        let character = facts
            .values()
            .find_map(|fact| fact.proposition.strip_prefix(&prefix))
            .unwrap_or("");
        let interior = matches!(input[at].as_str(), "inside" | "in" | "into")
            || any(&input, &["open", "unlock", "unseal"]);
        let limit = interior
            .then(|| {
                [room, character]
                    .into_iter()
                    .flat_map(|s| s.split(['.', '!', '?', ';', '\n']))
                    .find_map(|s| {
                        let clause = tokens(s);
                        (clause.contains(&anchor)
                            && any(
                                &clause,
                                &["sealed", "locked", "closed", "shut", "inaccessible"],
                            ))
                        .then(|| s.trim().to_owned())
                    })
            })
            .flatten();
        Some(Keeping {
            item: item_name,
            anchor,
            position,
            limit,
            recall: None,
            refused: false,
            basis: item.source,
            question: None,
        })
    }
}

pub(super) fn accept(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    wire: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Result<GameplayTurn, Error> {
    let req: RequestBody = serde_json::from_str(wire.strip_prefix(PREFIX).ok_or(Error::Rule)?)
        .map_err(|_| Error::Rule)?;
    let plan = engine
        .keeping_request(speaker, audience, &req.original)
        .ok_or(Error::Rule)?;
    let line = req.line.trim();
    if req.act != Act::Respond
        || req.holding_source != plan.basis
        || req.holding_position != plan.position
        || !plan.accepts_words(&req.keeping, line)
    {
        return Err(Error::Rule);
    }
    let name = &engine.state.actors[speaker].name;
    let (kind, title, detail) = match req.keeping.as_str() {
        "origin" | "view" if plan.question.is_some() => (
            CreatorGameplayKind::Lead,
            if req.keeping == "origin" {
                "Transfer recalled"
            } else {
                "Holder’s opinion"
            },
            format!("{name}: {line}"),
        ),
        "recall" if plan.recall.is_some() => (
            CreatorGameplayKind::Lead,
            if plan.refused {
                "Refusal recalled"
            } else {
                ACCOUNT
            },
            format!("{name} previously said: {}", plan.recall.unwrap()),
        ),
        "place" if plan.limit.is_none() && plan.recall.is_none() => (
            CreatorGameplayKind::Performed,
            PLACED,
            format!("{name} held the {} {}.", plan.item, plan.position),
        ),
        "decline" if plan.recall.is_none() => (
            CreatorGameplayKind::Declined,
            DECLINED,
            format!("{name} kept the {} in hand. {line}", plan.item),
        ),
        _ => return Err(Error::Rule),
    };
    let mut turn = GameplayTurn::recall(&req.original, recipe);
    turn.social_reply = true;
    turn.record(kind, title, &detail, source, Some(plan.basis));
    turn.reply = Some(line.into());
    if state.open_scenes.len() >= 32 {
        state.open_scenes.remove(0);
    }
    state.open_scenes.push(SceneBeat {
        source,
        act: Act::Respond,
        speaker: speaker.into(),
        audience: audience.clone(),
        location: engine.state.actors[speaker].location.clone(),
        line: line.into(),
        detail: None,
        purpose: None,
    });
    Ok(turn)
}
