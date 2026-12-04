use super::{AcceptedEvent, Effect, Engine, Error, Projection, Request};

pub(crate) fn is_witnessed_arrival(previous: &AcceptedEvent, arrival: &AcceptedEvent) -> bool {
    matches!(previous.outcome(), Effect::TimeAdvanced { to, .. } if *to == arrival.story_time)
        && matches!(arrival.outcome(), Effect::Moved { .. })
        && arrival.participants.len() == 2
        && previous.sequence().checked_add(1) == Some(arrival.sequence())
}

impl Engine {
    pub(super) fn append_timed_arrival(
        &self,
        staged: &mut Projection,
        request: &Request,
        sequence: &mut u64,
        events: &mut Vec<AcceptedEvent>,
    ) -> Result<(), Error> {
        let Some(Effect::TimeAdvanced { from, to }) = events.last().map(AcceptedEvent::outcome)
        else {
            return Ok(());
        };
        let Some(origin) = self.seed.initial_world.as_ref() else {
            return Ok(());
        };
        let Some(arrival) = origin
            .creator_rules
            .as_ref()
            .and_then(|rules| rules.timed_arrival_v1.as_ref())
        else {
            return Ok(());
        };
        let at = u64::from(arrival.at);
        if !(*from < at && at <= *to) {
            return Ok(());
        }

        // Only an authorized advance can trigger this rule. The single
        // opportunity expires if its scene is not reachable at this boundary.
        let (origin, destination) = origin.timed_arrival_route().ok_or(Error::Rule)?;
        let prefix = self.seed.id.strip_prefix("world-").ok_or(Error::Rule)?;
        let actor = format!("a-{prefix}-{}", arrival.actor.index() + 1);
        let from = format!("l-{prefix}-{origin}");
        let to = format!("l-{prefix}-{destination}");
        let player = staged.actors.get(&self.seed.player).ok_or(Error::Rule)?;
        if !player.alive || player.location != to {
            return Ok(());
        }
        let visitor = staged.actors.get_mut(&actor).ok_or(Error::Rule)?;
        if !visitor.alive || visitor.location != from {
            return Ok(());
        }
        visitor.location = to.clone();
        staged
            .progression_sources
            .insert(format!("location:{actor}"), *sequence);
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
        event.participants.insert(actor.clone());
        event.witnesses.insert(actor);
        events.push(event);
        *sequence = sequence.checked_add(1).ok_or(Error::Rule)?;
        Ok(())
    }
}
