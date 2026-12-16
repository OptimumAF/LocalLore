//! A player can redirect a creator episode without erasing earlier obligations.
//! Joining grants one visit as a witness; it grants no custody or access to
//! another character's observations. All mutations are replayed from receipts.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Direction {
    pub source: u64,
    pub decision: String,
    pub next: String,
    pub partners: BTreeMap<String, Partner>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Companion,
    Visiting,
    Stationary,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Partner {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub scoped_terms: bool,
    pub terms: String,
    pub home: String,
    pub location: String,
    pub role: Role,
    pub source: u64,
}

// An agreement may contain a condition after the first sentence. Keep every
// clause from the bounded turn on the record, without putting the player's
// original invitation into the NPC's mouth.
fn terms_for_record(text: &str, recipe: CreatorRecipe) -> String {
    if recipe.witness_direction() {
        text.trim().trim_end_matches(['?', '.', '!']).to_owned()
    } else {
        compact(text)
    }
}

fn tail<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    line.get(..prefix.len())?
        .eq_ignore_ascii_case(prefix)
        .then(|| line[prefix.len()..].trim())
        .filter(|rest| !rest.is_empty())
}

pub fn conversation(
    engine: &Engine,
    state: &mut CreatorState,
    speaker: &str,
    audience: &BTreeSet<String>,
    text: &str,
    source: u64,
    recipe: CreatorRecipe,
) -> Option<GameplayTurn> {
    let actor = engine.state.actors.get(speaker)?;
    let mut turn = GameplayTurn::recall(text, recipe);
    turn.social_reply = true;
    let (kind, label, reply, basis) = if let Some(reason) = tail(text, "I leave this job to ") {
        let reason = terms_for_record(reason, recipe);
        state.set_aside_practical_work();
        set_focus(state, &reason, source);
        let direction = state.direction.as_mut()?;
        direction.decision = format!("You chose to step away: {reason}.");
        direction.next = reason.clone();
        direction.source = source;
        state.goal = Some(CreatorGoal {
            title: reason,
            status: CreatorGoalStatus::Active,
            source,
            action: None,
        });
        (
            CreatorGameplayKind::GoalStarted,
            "Changed course",
            direction.decision.clone(),
            None,
        )
    } else if let Some(invitation) = tail(text, "I invite you to help with ") {
        let (terms, stay) = if let Some(terms) = invitation.strip_suffix(" [stay here]") {
            (terms, true)
        } else {
            (
                invitation
                    .strip_suffix(" [come along]")
                    .unwrap_or(invitation),
                false,
            )
        };
        let terms = terms_for_record(terms, recipe);
        if terms.is_empty() {
            return None;
        }
        let dir = state.direction.get_or_insert_with(Direction::default);
        let previous = dir.partners.get(speaker);
        // Do not recast an away visitor's home when renegotiating at the destination.
        let home = previous
            .filter(|p| p.role == Role::Visiting)
            .map_or_else(|| actor.location.clone(), |p| p.home.clone());
        let role = if stay {
            Role::Stationary
        } else if home != actor.location {
            Role::Visiting
        } else {
            Role::Companion
        };
        let reply = if recipe.witness_direction() {
            if stay {
                "I’ll stay at my post. Bring me what you find and I can give you my own reading."
                    .to_owned()
            } else {
                "Yes. I’ll come along for one visit. You can count on me to speak for what I see or hear there.".to_owned()
            }
        } else if stay {
            format!("I’ll stay here. You can come back to me about {terms}.")
        } else {
            format!("I’ll come with you for one visit. I can help with {terms} and speak for what I see there.")
        };
        let goal = state.goal.get_or_insert_with(|| CreatorGoal {
            title: terms.clone(),
            status: CreatorGoalStatus::Active,
            source,
            action: None,
        });
        if goal.status == CreatorGoalStatus::Completed {
            *goal = CreatorGoal {
                title: terms.clone(),
                status: CreatorGoalStatus::Active,
                source,
                action: None,
            };
        }
        dir.partners.insert(
            speaker.to_owned(),
            Partner {
                scoped_terms: recipe.witness_direction(),
                terms: terms.clone(),
                home,
                location: actor.location.clone(),
                role,
                source,
            },
        );
        dir.decision = if recipe.witness_direction() {
            if stay {
                format!("{} chose to stay at their post.", actor.name)
            } else {
                format!("{} agreed to join you for one visit.", actor.name)
            }
        } else if stay {
            format!("{} chose to stay here for {terms}.", actor.name)
        } else {
            format!("{} agreed to join you for {terms}.", actor.name)
        };
        dir.next = if stay {
            format!("Decide what to bring back to {}.", actor.name)
        } else {
            format!(
                "Choose where to take {} or whom to address together.",
                actor.name
            )
        };
        dir.source = source;
        (
            if stay {
                CreatorGameplayKind::Declined
            } else {
                CreatorGameplayKind::Agreed
            },
            "Invitation answered",
            reply,
            Some(source),
        )
    } else if let Some(topic) = tail(text, "I ask you to speak for yourself about ") {
        let topic = terms_for_record(topic, recipe);
        let witnessed_report = recipe
            .witness_direction()
            .then(|| state.observer_account(speaker, audience, &topic))
            .flatten();
        let dir = state.direction.get_or_insert_with(Direction::default);
        // Only report a witnessed setup if every current listener already
        // witnessed it too. An invitation never authorizes disclosing a secret.
        let finding = engine
            .receipts()
            .iter()
            .rev()
            .flat_map(|r| r.events().iter().rev())
            .find_map(|e| {
                if !e.witnesses().contains(speaker) || !audience.is_subset(e.witnesses()) {
                    return None;
                }
                let Effect::CreatorDialogue(t) = e.outcome() else {
                    return None;
                };
                t.gameplay
                    .iter()
                    .rev()
                    .find(|g| {
                        g.kind == CreatorGameplayKind::Performed
                            && g.practical.as_ref().is_some_and(|p| {
                                [p.tool.as_str(), p.target.as_str(), p.operation.as_str()]
                                    .iter()
                                    .any(|field| {
                                        words(field)
                                            .filter(|w| w.len() > 3)
                                            .any(|w| words(&topic).any(|q| w == q))
                                    })
                            })
                    })
                    .map(|g| (g.detail.clone(), g.source))
            });
        let partner = dir.partners.get(speaker);
        let (reply, basis) = if let Some((account, seq)) = witnessed_report {
            (account, Some(seq))
        } else if let Some((description, seq)) = finding {
            (format!("Here's the check I saw. {description}"), Some(seq))
        } else if let Some(p) = partner.filter(|p| p.scoped_terms) {
            let reply = if matches!(p.role, Role::Visiting) {
                let home = engine.seed.initial_world.as_ref().and_then(|world| {
                    let (_, index) = p.home.rsplit_once('-')?;
                    world.accepted.locations.get(index.parse::<usize>().ok()?)
                });
                match home {
                    Some(home) => format!("I came from {} with you. I can give my account from there, but I missed what happened here before we arrived. Shall I listen here for the next one?", home.name),
                    None => "I can vouch for coming here with you. I missed what happened before we arrived.".into()
                }
            } else {
                "I can tell them what I agreed to do. I haven’t witnessed a result I can report yet.".into()
            };
            (reply, Some(p.source))
        } else if let Some(p) = partner {
            (format!("What I can vouch for is my own part: {}. I’ll hear their account of {topic} before I add anything else.",p.terms), Some(p.source))
        } else if recipe.witness_direction() {
            (
                "I haven’t established that for myself. Which part do you want me to check?".into(),
                None,
            )
        } else {
            (format!("I haven’t established that for myself. What would you like me to listen for about {topic}?"),None)
        };
        let mut names: Vec<_> = audience
            .iter()
            .filter(|id| id.as_str() != speaker)
            .filter_map(|id| engine.state.actors.get(id).map(|a| a.name.as_str()))
            .collect();
        names.sort_unstable();
        let shared = !names.is_empty() && basis.is_some();
        if shared {
            dir.source = source;
            dir.decision = format!(
                "{} gave their own account to {}.",
                actor.name,
                names.join(" and ")
            );
            dir.next = if recipe.witness_direction() {
                format!(
                    "{} heard the account. Decide whose view to ask for next.",
                    names.join(" and ")
                )
            } else {
                format!(
                    "Ask {} what they make of the account about {topic}.",
                    names.join(" and ")
                )
            };
        }
        (
            if shared {
                CreatorGameplayKind::Shared
            } else {
                CreatorGameplayKind::Lead
            },
            if shared {
                "Account heard together"
            } else {
                "Asked for an account"
            },
            reply,
            basis,
        )
    } else {
        return None;
    };
    turn.record(kind, label, &reply, source, basis);
    turn.reply = Some(reply);
    Some(turn)
}

pub fn set_focus(state: &mut CreatorState, title: &str, source: u64) {
    let dir = state.direction.get_or_insert_with(Direction::default);
    // A promise to accompany the previous job does not transfer to a new one.
    // Visitors already away from home keep their agreed return journey.
    for partner in dir.partners.values_mut() {
        if partner.role == Role::Companion {
            partner.role = Role::Finished;
        }
    }
    dir.source = source;
    dir.decision.clear();
    dir.next = title.to_owned();
}

impl Engine {
    pub(crate) fn visiting_companion(&self, speaker: &str) -> bool {
        self.state()
            .creator
            .as_ref()
            .and_then(|s| s.direction.as_ref())
            .and_then(|d| d.partners.get(speaker))
            .is_some_and(|p| p.role == Role::Visiting)
    }

    pub(in crate::engine) fn move_companions(
        &self,
        staged: &mut Projection,
        request: &Request,
        from: &str,
        to: &str,
        sequence: &mut u64,
        events: &mut Vec<AcceptedEvent>,
    ) -> Result<(), Error> {
        let Some(dir) = staged.creator.as_mut().and_then(|s| s.direction.as_mut()) else {
            return Ok(());
        };
        let player = &self.seed.player;
        for (id, partner) in &mut dir.partners {
            if super::work_division::stays_on_post(self, id, from, partner.source) {
                continue;
            }
            let actor = staged.actors.get_mut(id).ok_or(Error::UnknownReference)?;
            if actor.location != from {
                continue;
            }
            let (dest, role) = match partner.role {
                Role::Companion => (to, Role::Visiting),
                Role::Visiting => (partner.home.as_str(), Role::Finished),
                _ => continue,
            };
            if !self
                .seed
                .routes
                .contains(&(from.to_owned(), dest.to_owned()))
            {
                continue;
            }
            actor.location = dest.to_owned();
            staged
                .progression_sources
                .insert(format!("location:{id}"), *sequence);
            let mut movement = self.goal_event(
                request,
                *sequence,
                staged.story_time,
                Effect::Moved {
                    actor: id.clone(),
                    from: from.to_owned(),
                    to: dest.to_owned(),
                },
            );
            movement.participants.insert(id.clone());
            movement.witnesses.insert(id.clone());
            events.push(movement);
            *sequence = sequence.checked_add(1).ok_or(Error::TooLarge)?;
            partner.location = dest.to_owned();
            partner.role = role;
            let together = dest == to;
            if together {
                let line = if role == Role::Visiting && partner.scoped_terms {
                    "I'm here like we agreed. Shall I speak first, or do you want to ask?".into()
                } else if role == Role::Visiting {
                    format!(
                        "I came to help with {}. Shall I speak first, or do you want to ask?",
                        partner.terms
                    )
                } else {
                    "We're back. I'll take it from here if you have somewhere else to be.".into()
                };
                let claim = Claim {
                    speaker: id.clone(),
                    audience: BTreeSet::from([player.clone()]),
                    text: line.clone(),
                    source: *sequence,
                };
                staged.claims.push(claim.clone());
                let mut arrival =
                    self.goal_event(request, *sequence, staged.story_time, Effect::Said(claim));
                arrival.participants.insert(id.clone());
                arrival.witnesses.insert(id.clone());
                events.push(arrival);
                dir.next = line;
                dir.source = *sequence;
                *sequence = sequence.checked_add(1).ok_or(Error::TooLarge)?;
            }
        }
        Ok(())
    }
}
