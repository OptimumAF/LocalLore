use super::{AcceptedEvent, Effect, Engine, Error, Projection, Request};

#[derive(Clone, Copy)]
pub(super) enum ArrivalPhase {
    Command { single: bool },
    BeforeReply,
    AfterReply,
}

pub(crate) fn is_witnessed_arrival(previous: &AcceptedEvent, arrival: &AcceptedEvent) -> bool {
    matches!(previous.outcome(), Effect::TimeAdvanced { to, .. } if *to == arrival.story_time)
        && matches!(arrival.outcome(), Effect::Moved { .. })
        && arrival.participants.len() == 2
        && previous.sequence().checked_add(1) == Some(arrival.sequence())
}

impl Engine {
    pub(crate) fn unseen_arrival_actor(&self) -> Option<(String, u64)> {
        let arrival = self
            .seed
            .initial_world
            .as_ref()?
            .creator_rules
            .as_ref()?
            .timed_arrival_v2
            .as_ref()?;
        let prefix = self.seed.id.strip_prefix("world-")?;
        Some((
            format!("a-{prefix}-{}", arrival.actor.index() + 1),
            u64::from(arrival.at),
        ))
    }

    pub(crate) fn is_unseen_timed_arrival(
        &self,
        public: &[AcceptedEvent],
        arrival: &AcceptedEvent,
    ) -> bool {
        let Some((actor, tick)) = self.unseen_arrival_actor() else {
            return false;
        };
        arrival.participants.len() == 1
            && !arrival.witnesses().contains(&self.seed.player)
            && matches!(arrival.outcome(), Effect::Moved { actor: visitor, .. } if *visitor == actor)
            && public.iter().any(|event| matches!(event.outcome(),
                Effect::TimeAdvanced { from, to } if *from < tick && tick <= *to && *to == arrival.story_time))
    }

    pub(super) fn append_timed_arrival(
        &self,
        staged: &mut Projection,
        request: &Request,
        sequence: &mut u64,
        events: &mut Vec<AcceptedEvent>,
        phase: ArrivalPhase,
    ) -> Result<(), Error> {
        let elapsed = match phase {
            ArrivalPhase::AfterReply => events.iter().rev().nth(1),
            _ => events.last(),
        };
        let Some(Effect::TimeAdvanced { from, to }) = elapsed.map(AcceptedEvent::outcome) else {
            return Ok(());
        };
        let Some(origin) = self.seed.initial_world.as_ref() else {
            return Ok(());
        };
        let Some(rules) = origin.creator_rules.as_ref() else {
            return Ok(());
        };
        let Some(arrival) = rules.timed_arrival() else {
            return Ok(());
        };
        let at = u64::from(arrival.at);
        if !(*from < at && at <= *to) {
            return Ok(());
        }

        // Only the declared clock crossing can trigger this rule.
        let (origin, destination) = origin.timed_arrival_route().ok_or(Error::Rule)?;
        let prefix = self.seed.id.strip_prefix("world-").ok_or(Error::Rule)?;
        let actor = format!("a-{prefix}-{}", arrival.actor.index() + 1);
        let from = format!("l-{prefix}-{origin}");
        let to = format!("l-{prefix}-{destination}");
        let player = staged.actors.get(&self.seed.player).ok_or(Error::Rule)?;
        let witnessed = player.location == to;
        let permits_unseen = rules.timed_arrival_v2.is_some();
        if !player.alive
            || (!witnessed && (!permits_unseen || player.location == from))
            || matches!(phase, ArrivalPhase::BeforeReply) && !witnessed
            || matches!(phase, ArrivalPhase::AfterReply) && witnessed
        {
            return Ok(());
        }
        let visitor = staged.actors.get_mut(&actor).ok_or(Error::Rule)?;
        if !visitor.alive || visitor.location != from {
            return Ok(());
        }
        // Keep a private result behind the visible prefix. A compound
        // command with other mutations can instead be sent as separate turns.
        if !witnessed
            && matches!(phase, ArrivalPhase::Command { .. })
            && (!matches!(phase, ArrivalPhase::Command { single: true })
                || !matches!(request.intent, super::Intent::Actions(_)))
        {
            return Err(Error::Rule);
        }
        visitor.location = to.clone();
        staged
            .progression_sources
            .insert(format!("location:{actor}"), *sequence);
        let visitor_place = to.clone();
        let mut event = self.goal_event(
            request,
            *sequence,
            staged.story_time,
            Effect::Moved {
                actor: actor.clone(),
                from,
                to,
            },
        );
        if !witnessed {
            event.participants.clear();
            event.witnesses.clear();
        }
        if permits_unseen {
            event.witnesses.extend(
                staged
                    .actors
                    .iter()
                    .filter(|(_, observer)| observer.alive && observer.location == visitor_place)
                    .map(|(id, _)| id.clone()),
            );
        }
        event.participants.insert(actor.clone());
        event.witnesses.insert(actor);
        events.push(event);
        *sequence = sequence.checked_add(1).ok_or(Error::Rule)?;
        Ok(())
    }
}
