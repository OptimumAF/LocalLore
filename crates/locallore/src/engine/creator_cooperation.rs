use super::*;
use crate::story_authoring::InitialWorldOriginV1;

pub(super) struct KeeperLoan {
    keeper: String,
    location: String,
    resource: String,
    repair: String,
    use_on: String,
}

fn subject(name: &str) -> String {
    words(name)
        .last()
        .map_or_else(String::new, |word| noun_key(&word).into())
}

fn mentions(input: &[String], name: &str) -> bool {
    let target = subject(name);
    !target.is_empty() && input.iter().any(|word| noun_key(word) == target)
}

fn loan_request(input: &[String]) -> bool {
    let direct = direct_tokens(input);
    let borrowing = |word: &str| matches!(word, "borrow" | "use" | "take" | "have");
    let lending = |word: &str| matches!(word, "lend" | "loan" | "spare" | "release" | "give");
    match input {
        [modal, person, rest @ ..]
            if matches!(modal.as_str(), "can" | "could" | "may" | "would" | "will") =>
        {
            let verb = rest.iter().find(|word| word.as_str() != "please");
            verb.is_some_and(|verb| match person.as_str() {
                "i" | "we" => borrowing(verb),
                "you" => lending(verb),
                _ => false,
            })
        }
        [please, verb, ..] if please == "please" => verb == "borrow" || lending(verb),
        _ if starts(input, &["i", "ask"]) || starts(input, &["i", "d", "like", "to"]) => {
            input.iter().any(|word| word == "borrow" || lending(word))
        }
        _ => direct
            .first()
            .is_some_and(|word| word == "borrow" || !starts(input, &["i"]) && lending(word)),
    }
}

fn object(input: &[String]) -> Option<String> {
    let input = if input
        .first()
        .is_some_and(|word| matches!(word.as_str(), "a" | "an" | "the"))
    {
        &input[1..]
    } else {
        input
    };
    (!input.is_empty()
        && input.len() <= 4
        && input
            .iter()
            .all(|word| is_subject(word) && word.chars().any(char::is_alphabetic)))
    .then(|| input.join(" "))
}

fn need(input: &[String]) -> Option<String> {
    let boundary = input
        .iter()
        .position(|word| matches!(word.as_str(), "before" | "because" | "so" | "after"))
        .unwrap_or(input.len());
    let input = &input[..boundary];
    let front = input
        .iter()
        .take_while(|word| matches!(word.as_str(), "to" | "get" | "help" | "with"))
        .count();
    let input = &input[front..];
    if let Some((end, head)) = input.split_last() {
        if matches!(end.as_str(), "repaired" | "fixed" | "mended" | "patched") {
            return object(head);
        }
    }
    let (verb, target) = input.split_first()?;
    (Work::parse(verb) == Some(Work::Repair))
        .then(|| object(target))
        .flatten()
}

fn scene_terms(text: &[&str], name: &str, want: Option<&str>) -> Option<(String, String, String)> {
    let name = words(name).collect::<Vec<_>>();
    let mut stock = None;
    let mut repair = want.and_then(|want| need(&words(want).collect::<Vec<_>>()));
    for clause in text
        .iter()
        .flat_map(|line| line.split(['.', '!', '?', ';', '\n']))
    {
        let parts = words(clause).collect::<Vec<_>>();
        let Some((verb, rest)) = parts
            .strip_prefix(name.as_slice())
            .and_then(|parts| parts.split_first())
        else {
            continue;
        };
        match verb.as_str() {
            "holds" | "keeps" | "guards" | "has" | "stores" | "controls" => {
                let Some(index) = rest.iter().position(|word| word == "for") else {
                    continue;
                };
                let target = &rest[index + 1..];
                let target = if target
                    .first()
                    .is_some_and(|word| Work::parse(word) == Some(Work::Stabilize))
                {
                    &target[1..]
                } else {
                    target
                };
                stock = stock.or_else(|| Some((object(&rest[..index])?, object(target)?)));
            }
            "wants" | "needs" | "requests" | "asks" => {
                repair = repair.or_else(|| need(rest));
            }
            _ => {}
        }
    }
    let (resource, use_on) = stock?;
    Some((resource, repair?, use_on))
}

impl KeeperLoan {
    pub(super) fn from_origin(
        origin: &InitialWorldOriginV1,
        prefix: &str,
        opening: Option<&str>,
        recipe: CreatorRecipe,
    ) -> Option<Self> {
        origin.creator_kind?;
        if let Some(loan) = origin
            .creator_rules
            .as_ref()
            .and_then(|rules| rules.keeper_loan.as_ref())
        {
            let index = loan.keeper.index();
            return Self::new(
                origin,
                prefix,
                index,
                loan.resource.clone(),
                loan.repair.clone(),
                loan.use_on.clone(),
                recipe,
            );
        }
        origin
            .accepted
            .characters
            .iter()
            .enumerate()
            .find_map(|(index, character)| {
                let index_location = usize::from(character.location);
                let location = origin.accepted.locations.get(index_location)?;
                let scene = if character.location == origin.accepted.player_location {
                    opening.unwrap_or(&location.description)
                } else {
                    &location.description
                };
                let keeper = u16::try_from(index + 1).ok()?;
                let persona = character
                    .known_by
                    .contains(&0)
                    .then_some(character.description.as_str());
                let local_facts = origin
                    .accepted
                    .facts
                    .iter()
                    .filter(|fact| {
                        fact.discoverable_at
                            .is_none_or(|place| place == character.location)
                            && fact.known_by.contains(&0)
                            && fact.known_by.contains(&keeper)
                    })
                    .map(|fact| fact.text.as_str());
                let authored = std::iter::once(scene)
                    .chain(persona)
                    .chain(local_facts)
                    .collect::<Vec<_>>();
                let want = origin
                    .creator_rules
                    .as_ref()
                    .and_then(|rules| rules.speaker_agendas.as_ref())
                    .and_then(|agendas| agendas.get(index))
                    .and_then(|agenda| agenda.want.as_deref());
                let (resource, repair, use_on) = scene_terms(&authored, &character.name, want)?;
                Self::new(origin, prefix, index, resource, repair, use_on, recipe)
            })
    }

    fn new(
        origin: &InitialWorldOriginV1,
        prefix: &str,
        index: usize,
        resource: String,
        repair: String,
        use_on: String,
        recipe: CreatorRecipe,
    ) -> Option<Self> {
        let location = origin.accepted.characters.get(index)?.location;
        let resource_key = subject(&resource);
        let repair_key = subject(&repair);
        let target_key = subject(&use_on);
        if !recipe.keeper_loan_custody() && repair_key == target_key
            || [
                resource_key.as_str(),
                repair_key.as_str(),
                target_key.as_str(),
            ]
            .contains(&"")
            || resource_key == repair_key
            || resource_key == target_key
            || origin
                .accepted
                .possessions
                .iter()
                .any(|item| subject(&item.name) == resource_key)
        {
            return None;
        }
        Some(Self {
            keeper: format!("a-{prefix}-{}", index + 1),
            location: format!("l-{prefix}-{location}"),
            resource,
            repair,
            use_on,
        })
    }

    fn present(&self, names: &Participants<'_>) -> bool {
        names.listener == self.keeper && names.location == self.location
    }

    pub(super) fn preserves_custody(&self, state: &CreatorState) -> bool {
        let key = subject(&self.resource);
        state
            .custody
            .iter()
            .all(|item| item.subject != key || item.supplier_id == self.keeper)
    }

    pub(super) fn add_world<'a>(&'a self, world: &mut SharedWorld<'a>, names: &Participants<'_>) {
        world.unavailable_pickups.insert(subject(&self.resource));
        if names.location == self.location {
            world
                .facts
                .extend([self.repair.as_str(), self.use_on.as_str()]);
        }
    }

    fn item<'a>(&self, state: &'a CreatorState) -> Option<&'a CreatorCustody> {
        state
            .custody
            .iter()
            .find(|item| item.subject == subject(&self.resource) && item.supplier_id == self.keeper)
    }

    fn installed_detail(&self) -> String {
        format!(
            "The {} is still holding the {} steady. Leave it in place.",
            self.resource, self.use_on
        )
    }

    pub(super) fn guard_action(
        &self,
        state: &CreatorState,
        names: &Participants<'_>,
        action: &Action,
        turn: &mut GameplayTurn,
        source: u64,
    ) -> bool {
        if names.location != self.location
            && (action.work == Work::Repair && action.subject == subject(&self.repair)
                || action.work == Work::Stabilize && action.subject == subject(&self.use_on))
        {
            turn.setback(
                "You'll need to be where the work is before you can do that.",
                source,
            );
            return false;
        }
        if action.subject == subject(&self.resource) && action.work != Work::Inspect {
            let detail = if self.present(names) {
                format!("Ask me to borrow the {} for the {}. Bring it back to me if you're finished with it.", self.resource, self.use_on)
            } else {
                "Any change of custody needs to go through the person responsible for the item."
                    .into()
            };
            turn.setback(&detail, source);
            return false;
        }
        if action
            .material
            .as_ref()
            .is_some_and(|material| subject(material) == subject(&self.resource))
        {
            if action.subject != subject(&self.use_on) {
                turn.setback(
                    &format!(
                        "The {} was lent for work on the {}.",
                        self.resource, self.use_on
                    ),
                    source,
                );
                return false;
            }
            if self
                .item(state)
                .is_none_or(|item| item.holder_id != names.player || item.quantity == 0)
                || state
                    .work
                    .iter()
                    .any(|work| work.material.as_ref() == Some(&self.resource))
            {
                turn.setback(
                    "That support needs to be available in your hands before you can fit it.",
                    source,
                );
                return false;
            }
        }
        true
    }

    pub(super) fn interact(
        &self,
        state: &mut CreatorState,
        names: &Participants<'_>,
        text: &str,
        turn: &mut GameplayTurn,
        source: u64,
    ) -> bool {
        let text = text.trim();
        let input = words(text).collect::<Vec<_>>();
        if text.starts_with(['"', '“', '\'', '‘', '`', '('])
            || negated(&input, names.recipe)
            || ["if", "unless", "or", "whether", "imagine", "pretend"]
                .iter()
                .any(|word| has(&input, word))
        {
            return false;
        }
        let target = mentions(&input, &self.resource);
        let direct = direct_tokens(&input);
        let wants_loan = target && loan_request(&input);
        let returning = target
            && !text.ends_with('?')
            && (direct
                .first()
                .is_some_and(|word| matches!(word.as_str(), "return" | "give" | "hand" | "bring"))
                && (has(&input, "return") || has(&input, "back")));
        if !self.present(names) {
            if (wants_loan || returning)
                && (self
                    .item(state)
                    .is_some_and(|item| item.holder_id == names.player)
                    || returning)
            {
                turn.setback(
                    "You need to settle custody with the person who supplied the item.",
                    source,
                );
                return true;
            }
            return false;
        }

        let item = self.item(state);
        let with_player =
            item.is_some_and(|item| item.holder_id == names.player && item.quantity > 0);
        let in_use = state
            .work
            .iter()
            .any(|work| work.material.as_ref() == Some(&self.resource));
        let helped = state.work.iter().any(|work| {
            work.listener == self.keeper
                && work.location.as_deref() == Some(&self.location)
                && work.name == subject(&self.repair)
                && work.work == Work::Repair
        });
        if returning {
            if !with_player || in_use {
                let detail = if in_use {
                    self.installed_detail()
                } else {
                    "I don't have an open loan for that item.".into()
                };
                turn.setback(&detail, source);
                return true;
            }
            self.transfer(state, names, false, source);
            turn.input_kind = CreatorInputKind::Mixed;
            let detail = format!(
                "Thanks for bringing back the {}. That settles the loan.",
                self.resource
            );
            turn.record(
                CreatorGameplayKind::Returned,
                "Loan repaid",
                &detail,
                source,
                None,
            );
            complete_goal(state, turn, source, |goal| {
                goal.work == Work::Return && goal.subject == subject(&self.resource)
            });
            turn.reply = Some(detail);
        } else if wants_loan {
            let (effect, title, detail) = if names.recipe.keeper_loan_custody() && in_use {
                (
                    CreatorGameplayKind::Lead,
                    "Support installed",
                    self.installed_detail(),
                )
            } else if with_player {
                (
                    CreatorGameplayKind::Lead,
                    "Loan outstanding",
                    format!(
                        "You already have the {}. Please bring it back when the work is finished.",
                        self.resource
                    ),
                )
            } else if helped {
                self.transfer(state, names, true, source);
                turn.input_kind = CreatorInputKind::Mixed;
                (CreatorGameplayKind::Entrusted, "Support lent", format!("You repaired the {} while I was here. Take the {} for the {}. Bring it back if you don't use it.", self.repair, self.resource, self.use_on))
            } else {
                (CreatorGameplayKind::Declined, "Loan declined", format!("I'm keeping the {} here for the {}. Let me see the {} repaired first, then I'll lend it to you. You can also look for another support.", self.resource, self.use_on, self.repair))
            };
            turn.record(effect, title, &detail, source, None);
            turn.reply = Some(detail);
        } else if text.ends_with('?')
            && (target
                || mentions(&input, &self.repair)
                || ["help", "need", "want", "work", "trouble", "problem", "job"]
                    .iter()
                    .any(|word| has(&input, word))
                    && (has(&input, "you") || has(&input, "here")))
        {
            let detail = if names.recipe.keeper_loan_custody() && in_use {
                self.installed_detail()
            } else if with_player {
                format!(
                    "You have the {} on loan for the {}.",
                    self.resource, self.use_on
                )
            } else if helped {
                format!("You repaired the {} while I was here. If you need the {} for the {}, ask me for it.", self.repair, self.resource, self.use_on)
            } else {
                format!("I need help repairing the {}. I have the {} set aside for the {}. Ask me about it once I've seen the repair.", self.repair, self.resource, self.use_on)
            };
            turn.record(
                CreatorGameplayKind::Lead,
                "Keeper's request",
                &detail,
                source,
                None,
            );
            turn.reply = Some(detail);
        } else {
            return false;
        }
        turn.quiet_rules = true;
        turn.ending_text = None;
        true
    }

    fn transfer(
        &self,
        state: &mut CreatorState,
        names: &Participants<'_>,
        to_player: bool,
        source: u64,
    ) {
        let key = subject(&self.resource);
        let holder = if to_player {
            (names.player, names.player_name)
        } else {
            (names.listener, names.speaker_name)
        };
        let item = set_custody(state, &key, &self.resource, holder, names, 2, source);
        item.supplier_id = self.keeper.clone();
        item.allocation = if to_player {
            format!("On loan from {}", names.speaker_name)
        } else {
            "Available".into()
        };
    }
}

pub(super) fn stabilization_goal(
    input: &[String],
    world: &SharedWorld<'_>,
    recipe: CreatorRecipe,
) -> Option<Action> {
    let (verb, arguments) = input.split_first()?;
    if Work::parse_for(verb, recipe) != Some(Work::Stabilize)
        || ["with", "using", "around", "against", "under", "over"]
            .iter()
            .any(|word| has(arguments, word))
    {
        return None;
    }
    let (subject, _) = stabilization(arguments, world)?;
    Some(Action {
        work: Work::Stabilize,
        subject,
        half: false,
        destination: None,
        material: None,
    })
}
