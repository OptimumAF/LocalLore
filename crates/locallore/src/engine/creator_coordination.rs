use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::engine) struct Focus {
    scene: String,
    choice: Option<Choice>,
    reason: String,
    object: Option<String>,
    destination: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Move,
    Keep,
    Repair,
    Guide,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatorPlacement {
    pub name: String,
    pub location: String,
    pub source: u64,
    #[serde(skip)]
    scene: String,
    #[serde(skip)]
    kept_by: Option<String>,
    #[serde(skip)]
    initial_place: Option<String>,
    #[serde(skip)]
    initial_scene: String,
    #[serde(skip)]
    reported_to: BTreeSet<String>,
}

struct Scene {
    name: String,
    listener: String,
    recipe: CreatorRecipe,
    objects: BTreeMap<String, String>,
    paths: BTreeMap<String, String>,
    descriptions: Vec<Vec<String>>,
}

fn normalized(text: &str) -> String {
    words(text).collect::<Vec<_>>().join(" ")
}

fn noun_phrase(input: &[String]) -> Option<String> {
    let begin = input
        .iter()
        .rposition(|word| word == "s")
        .map_or(0, |index| index + 1);
    let phrase = input[begin..]
        .iter()
        .skip_while(|word| matches!(word.as_str(), "a" | "an" | "the" | "this" | "that"))
        .take_while(|word| {
            !matches!(
                word.as_str(),
                "and"
                    | "or"
                    | "if"
                    | "until"
                    | "to"
                    | "before"
                    | "because"
                    | "so"
                    | "first"
                    | "above"
                    | "below"
                    | "near"
                    | "by"
                    | "at"
                    | "on"
                    | "in"
                    | "into"
                    | "beside"
                    | "from"
                    | "up"
                    | "down"
                    | "along"
                    | "here"
                    | "there"
                    | "right"
                    | "now"
                    | "today"
                    | "carefully"
            )
        })
        .take(8)
        .cloned()
        .collect::<Vec<_>>();
    (!phrase.is_empty()).then(|| phrase.join(" "))
}

fn same_reference(left: &str, right: &str) -> bool {
    left == right || left.ends_with(&format!(" {right}")) || right.ends_with(&format!(" {left}"))
}

fn unique_match<'a>(names: impl Iterator<Item = &'a String>, reference: &str) -> Option<&'a str> {
    let mut matches = names.filter(|name| same_reference(name, reference));
    let first = matches.next()?;
    matches.next().is_none().then_some(first.as_str())
}

fn sentences(text: &str) -> impl Iterator<Item = &str> {
    text.split(['.', '?', '!', ';', '\n'])
        .flat_map(|sentence| sentence.split(", and "))
        .map(str::trim)
        .filter(|sentence| !sentence.is_empty())
}

impl Scene {
    fn new(world: &SharedWorld<'_>, name: String, names: &Participants<'_>) -> Self {
        let mut scene = Self {
            name,
            listener: names.listener.into(),
            recipe: names.recipe,
            objects: BTreeMap::new(),
            paths: BTreeMap::new(),
            descriptions: Vec::new(),
        };
        for sentence in world.facts.iter().flat_map(|fact| sentences(fact)) {
            let tokens = words(sentence).collect::<Vec<_>>();
            if names.recipe.guidance() {
                scene.descriptions.push(tokens.clone());
            }
            let Some(index) = tokens.iter().position(|word| {
                matches!(
                    word.as_str(),
                    "lies" | "rests" | "sits" | "is" | "stands" | "lead" | "leads"
                )
            }) else {
                continue;
            };
            let Some(subject) = noun_phrase(&tokens[..index]) else {
                continue;
            };
            let tail = &tokens[index + 1..];
            if matches!(tokens[index].as_str(), "lead" | "leads") {
                if let Some(place) = tail
                    .iter()
                    .position(|word| word == "to")
                    .and_then(|position| noun_phrase(&tail[position + 1..]))
                {
                    scene.paths.entry(subject).or_insert(place);
                }
            } else if tail.first().is_some_and(|word| {
                matches!(
                    word.as_str(),
                    "on" | "at" | "in" | "by" | "beside" | "under" | "inside"
                )
            }) && !(tokens[index] == "is"
                && world
                    .unavailable_pickups
                    .contains(subject.split_whitespace().last().unwrap_or_default()))
            {
                if let Some(place) = noun_phrase(&tail[1..]) {
                    scene.objects.entry(subject).or_insert(place);
                }
            }
        }
        scene
    }

    fn place(&self, reference: &str) -> Option<String> {
        if !self.recipe.guidance() {
            let places = self
                .paths
                .values()
                .chain(self.objects.values())
                .collect::<BTreeSet<_>>();
            return unique_match(
                places.into_iter().chain(std::iter::once(&self.name)),
                reference,
            )
            .map(str::to_owned);
        }
        let places = self
            .paths
            .values()
            .chain(self.objects.values())
            .chain(std::iter::once(&self.name))
            .collect::<BTreeSet<_>>();
        unique_match(places.into_iter(), reference)
            .map(str::to_owned)
            .or_else(|| {
                let label: Vec<_> = reference.split_whitespace().collect();
                let is_place = label.last().is_some_and(|word| {
                    matches!(
                        *word,
                        "bench"
                            | "shelf"
                            | "table"
                            | "loft"
                            | "landing"
                            | "platform"
                            | "alcove"
                            | "dock"
                            | "room"
                            | "shed"
                            | "cart"
                            | "wall"
                            | "crate"
                    )
                });
                (is_place
                    && self
                        .descriptions
                        .iter()
                        .any(|words| words.windows(label.len()).any(|terms| terms == label)))
                .then(|| reference.to_owned())
            })
    }

    fn path(&self, reference: &str) -> Option<String> {
        let stairs = |name: &str| {
            name.split_whitespace()
                .last()
                .is_some_and(|word| matches!(word, "steps" | "stairs" | "stairway" | "staircase"))
        };
        let mut places = self.paths.iter().filter_map(|(path, place)| {
            (same_reference(path, reference) || stairs(path) && stairs(reference)).then_some(place)
        });
        let place = places.next()?;
        places.all(|known| known == place).then(|| place.clone())
    }

    fn default_destination(&self, from: &str) -> Option<String> {
        let destinations = self
            .paths
            .values()
            .filter(|place| *place != from)
            .collect::<BTreeSet<_>>();
        (destinations.len() == 1).then(|| (*destinations.first().unwrap()).clone())
    }
}

fn agenda<'a>(
    origin: &'a crate::story_authoring::InitialWorldOriginV1,
    speaker: &str,
    prefix: &str,
) -> Option<&'a crate::story_authoring::CreatorSpeakerAgendaV1> {
    let agendas = origin.creator_rules.as_ref()?.speaker_agendas.as_ref()?;
    let slot: usize = speaker
        .strip_prefix(&format!("a-{prefix}-"))?
        .parse()
        .ok()?;
    agendas.get(slot.checked_sub(1)?)
}

fn want_step(input: &[String]) -> Option<(&[String], Choice)> {
    let position = input.iter().position(|word| {
        matches!(
            word.as_str(),
            "move"
                | "carry"
                | "bring"
                | "save"
                | "protect"
                | "keep"
                | "leave"
                | "repair"
                | "fix"
                | "guide"
        )
    })?;
    let choice = match input[position].as_str() {
        "keep" | "leave" => Choice::Keep,
        "repair" | "fix" => Choice::Repair,
        "guide" => Choice::Guide,
        _ => Choice::Move,
    };
    Some((&input[position + 1..], choice))
}

fn destination(input: &[String], scene: &Scene) -> Option<String> {
    let index = input
        .iter()
        .position(|word| matches!(word.as_str(), "to" | "into" | "onto"));
    let index = index.or_else(|| {
        input
            .iter()
            .position(|word| matches!(word.as_str(), "on" | "in" | "at"))
    });
    if let Some(index) = index {
        let reference = noun_phrase(&input[index + 1..])?;
        scene.place(&reference)
    } else {
        let index = input
            .iter()
            .position(|word| matches!(word.as_str(), "up" | "down" | "along"))?;
        scene.path(&noun_phrase(&input[index + 1..])?)
    }
}

fn take_route(verb: &str, arguments: &[String], recipe: CreatorRecipe) -> Option<usize> {
    if verb != "take" || !recipe.carry_take() {
        return None;
    }
    arguments.iter().position(|word| {
        matches!(
            word.as_str(),
            "to" | "into" | "onto" | "up" | "down" | "along"
        )
    })
}

fn authored_sentence(text: &str) -> String {
    let text = compact(text);
    if text.is_empty() {
        text
    } else {
        format!("{text}.")
    }
}

fn perspective_reason(text: &str) -> String {
    let transformed = text
        .replace(" tells her ", " tells me ")
        .replace(" tells him ", " tells me ")
        .replace(" tells them ", " tells me ");
    authored_sentence(&transformed)
}

fn decision(
    origin: &crate::story_authoring::InitialWorldOriginV1,
    prefix: &str,
    scene_id: &str,
    names: &Participants<'_>,
    world: &SharedWorld<'_>,
    scene: &Scene,
) -> Option<(Focus, Option<String>)> {
    let author_agenda = agenda(origin, names.listener, prefix);
    let speaker = normalized(names.speaker_name);
    let persona_prefix = format!("Character {}: ", names.speaker_name);
    let persona = world
        .facts
        .iter()
        .find_map(|fact| fact.strip_prefix(&persona_prefix));
    let named_want = |sentence: &str| {
        let sentence = normalized(sentence);
        ["wants to", "would", "needs to", "plans to", "prefers to"]
            .iter()
            .any(|phrase| sentence.starts_with(&format!("{speaker} {phrase} ")))
    };
    let authored_want = world.facts.iter().find_map(|fact| {
        let mut lines = sentences(fact.strip_prefix(&persona_prefix).unwrap_or(fact));
        while let Some(sentence) = lines.next() {
            let intent = sentence
                .rsplit_once(", ")
                .map_or(sentence, |(_, intent)| intent);
            if named_want(intent) {
                return Some((intent, lines.next()));
            }
        }
        None
    });
    let want = author_agenda
        .and_then(|agenda| agenda.want.as_deref())
        .or(authored_want.map(|(want, _)| want));
    if let Some(want) = want {
        let reason = author_agenda
            .and_then(|agenda| agenda.stakes.as_deref())
            .or_else(|| {
                want.split_once(" because ")
                    .or_else(|| want.split_once(" so "))
                    .map(|(_, reason)| reason)
            })
            .or(authored_want.and_then(|(_, reason)| reason))
            .map(perspective_reason)
            .unwrap_or_default();
        let input = words(want).collect::<Vec<_>>();
        if let Some((arguments, choice)) = want_step(&input) {
            if let Some(subject) = noun_phrase(arguments) {
                let object = unique_match(scene.objects.keys(), &subject).unwrap_or(&subject);
                let destination = destination(arguments, scene).or_else(|| {
                    (choice == Choice::Move)
                        .then(|| {
                            scene
                                .objects
                                .get(object)
                                .and_then(|from| scene.default_destination(from))
                        })
                        .flatten()
                });
                return Some((
                    Focus {
                        scene: scene_id.into(),
                        choice: Some(choice),
                        reason,
                        object: Some(object.into()),
                        destination,
                    },
                    None,
                ));
            }
        }
        return Some((
            Focus {
                scene: scene_id.into(),
                choice: None,
                reason,
                object: None,
                destination: None,
            },
            Some(authored_sentence(want)),
        ));
    }

    let persona = persona?;
    let audience = ["working people", "ferry crews", "neighbors", "families"]
        .into_iter()
        .find(|people| normalized(persona).contains(people))?;
    let access = world
        .facts
        .iter()
        .flat_map(|fact| sentences(fact))
        .find(|sentence| words(sentence).any(|word| matches!(word.as_str(), "steps" | "stairs")))?;
    let access = words(access).collect::<Vec<_>>();
    let steps = access
        .iter()
        .position(|word| matches!(word.as_str(), "steps" | "stairs"))?;
    let path = access[steps.saturating_sub(1)..=steps].join(" ");
    Some((Focus {
        scene: scene_id.into(),
        choice: Some(Choice::Guide),
        reason: format!("I know the {audience} here. If the water cuts off the low ground, the {path} give them a way up."),
        object: Some(audience.into()),
        destination: Some(path),
    }, None))
}

fn offer_to_help(input: &[String]) -> bool {
    [
        &["i", "can", "help"][..],
        &["i", "could", "help"][..],
        &["i", "will", "help"][..],
        &["i", "ll", "help"][..],
        &["i", "offer", "to", "help"][..],
        &["can", "i", "help"][..],
        &["could", "i", "help"][..],
        &["shall", "i", "help"][..],
        &["let", "me", "help"][..],
    ]
    .iter()
    .any(|prefix| starts(input, prefix))
        && !input
            .iter()
            .any(|word| matches!(word.as_str(), "if" | "unless" | "not"))
}

pub(super) fn open_question(input: &[String], text: &str, recipe: CreatorRecipe) -> bool {
    if recipe.guidance()
        && (starts(input, &["do", "you", "think"])
            || starts(input, &["could", "you", "tell", "me"]))
    {
        return true;
    }
    let open = input.first().is_some_and(|word| {
        matches!(
            word.as_str(),
            "what" | "why" | "how" | "where" | "when" | "who" | "which" | "would" | "should" | "if"
        )
    });
    open && (text.trim_end().ends_with('?')
        || input.first().is_some_and(|word| {
            matches!(
                word.as_str(),
                "what" | "why" | "how" | "where" | "when" | "who" | "which"
            )
        }))
}

pub(super) fn offer_terms(input: &[String]) -> &[String] {
    let action = [
        &["i", "offer", "to"][..],
        &["i", "promise", "to"][..],
        &["if", "i"][..],
    ]
    .into_iter()
    .find(|prefix| starts(input, prefix))
    .map_or_else(|| strip_intent(input), |prefix| &input[prefix.len()..]);
    let end = action.windows(2).position(|pair| {
        matches!(pair[0].as_str(), "will" | "can" | "would" | "could") && pair[1] == "you"
    });
    &action[..end.unwrap_or(action.len())]
}

pub(super) fn invites_agreement(input: &[String], recipe: CreatorRecipe) -> bool {
    let has_action = if recipe.guidance() {
        offers_action(input, recipe)
    } else {
        direct_tokens(offer_terms(input))
            .first()
            .is_some_and(|word| Work::parse_for(word, recipe).is_some())
    };
    if negated(input, recipe) || !has_action {
        return false;
    }
    let explicit_offer =
        starts(input, &["i", "offer", "to"]) || starts(input, &["i", "promise", "to"]);
    let asks_partner = input.windows(2).any(|pair| {
        matches!(pair[0].as_str(), "will" | "can" | "would" | "could") && pair[1] == "you"
    });
    let exchange = has(input, "if")
        && (asks_partner || starts(input, &["i", "will"]) || starts(input, &["i", "ll"]));
    explicit_offer || exchange
}

pub(super) fn offers_action(input: &[String], recipe: CreatorRecipe) -> bool {
    [
        &["i", "offer", "to"][..],
        &["i", "promise", "to"][..],
        &["i", "will"][..],
        &["i", "ll"][..],
        &["i", "can"][..],
        &["if", "i"][..],
        &["let", "s"][..],
    ]
    .iter()
    .any(|prefix| starts(input, prefix))
        && !negated(input, recipe)
        && direct_tokens(offer_terms(input))
            .first()
            .is_some_and(|word| Work::parse_for(word, recipe).is_some())
}

fn preference_requested(input: &[String], text: &str, recipe: CreatorRecipe) -> bool {
    if recipe.topic_aware_priority()
        && crate::story_authoring::asks_about_observation(input, recipe.observation_queries())
        && !["prefer", "priority", "want", "stake", "stakes"]
            .iter()
            .any(|word| has(input, word))
    {
        return false;
    }
    (open_question(input, text, recipe) || text.trim_end().ends_with('?'))
        && !starts(input, &["why"])
        && (input.iter().any(|word| {
            matches!(
                word.as_str(),
                "first" | "want" | "prefer" | "priority" | "stake" | "stakes"
            )
        }) || starts(input, &["what", "would", "you"])
            || starts(input, &["what", "do", "you", "think"])
            || starts(input, &["what", "should", "we"])
            || starts(input, &["would", "you", "move"])
            || starts(input, &["would", "you", "keep"])
            || (recipe.guidance()
                && (starts(input, &["what", "happens", "if"])
                    || starts(input, &["what", "would", "happen", "if"])))
            || (has(input, "or")
                && has(input, "move")
                && (has(input, "keep") || recipe.guidance() && has(input, "leave"))))
}

fn reply(turn: &mut GameplayTurn, source: u64, title: &str, detail: String) {
    turn.record(CreatorGameplayKind::Lead, title, &detail, source, None);
    turn.reply = Some(detail);
    turn.quiet_rules = true;
    turn.ending_text = None;
}

fn add_agreement(
    state: &mut CreatorState,
    names: &Participants<'_>,
    turn: &mut GameplayTurn,
    action: Option<Action>,
    terms: String,
    source: u64,
) -> Option<u64> {
    if let Some(saved) = state.agreements.iter().rev().find(|saved| {
        saved.listener == names.listener
            && saved.terms == terms
            && saved.status == CreatorAgreementStatus::Agreed
    }) {
        return Some(saved.id);
    }
    if state.agreements.len() >= 64 {
        turn.setback(
            "We need to finish one of our open offers before taking on another.",
            source,
        );
        return None;
    }
    state.agreements.push(CreatorAgreement {
        id: source,
        partner: names.speaker_name.into(),
        terms: terms.clone(),
        status: CreatorAgreementStatus::Agreed,
        source,
        listener: names.listener.into(),
        promisor_id: None,
        partner_id: Some(names.listener.into()),
        action,
        reserve: false,
    });
    turn.record(
        CreatorGameplayKind::Agreed,
        "Plan agreed",
        &terms,
        source,
        Some(source),
    );
    Some(source)
}

fn move_action(object: &str, place: String) -> Action {
    Action {
        work: Work::Carry,
        subject: noun_key(object.split_whitespace().last().unwrap_or(object)).into(),
        half: false,
        destination: Some(place),
        material: None,
    }
}

fn guide_action(focus: &Focus) -> Option<Action> {
    if focus.choice != Some(Choice::Guide) {
        return None;
    }
    Some(Action {
        work: Work::Guide,
        subject: focus.object.clone()?,
        half: false,
        destination: focus.destination.clone(),
        material: None,
    })
}

fn active_placement<'a>(
    state: &'a CreatorState,
    scene: &Scene,
    scene_id: &str,
    object: &str,
) -> Option<&'a CreatorPlacement> {
    state.placements.iter().find(|entry| {
        entry.name == object
            && (entry.scene == scene_id
                || scene.recipe.shared_placement()
                    && entry
                        .initial_place
                        .as_ref()
                        .zip(scene.objects.get(object))
                        .is_some_and(|(start, authored)| start == authored))
    })
}

fn current_place<'a>(
    state: &'a CreatorState,
    scene: &'a Scene,
    scene_id: &str,
    object: &str,
) -> Option<&'a str> {
    active_placement(state, scene, scene_id, object)
        .map(|entry| entry.location.as_str())
        .or_else(|| {
            let head = object.split_whitespace().last()?;
            state.work.iter().rev().find_map(|entry| {
                if entry.listener == scene.listener
                    && entry.name == head
                    && matches!(entry.work, Work::Carry | Work::Place)
                {
                    entry
                        .condition
                        .strip_prefix(&format!("The {head} is at the "))
                        .and_then(|condition| condition.strip_suffix('.'))
                } else {
                    None
                }
            })
        })
        .or_else(|| scene.objects.get(object).map(String::as_str))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct VisitSite {
    pub(super) object: String,
    pub(super) original: String,
    pub(super) destination: String,
    pub(super) route: String,
}

pub(super) fn visit_site(
    world: &SharedWorld<'_>,
    names: &Participants<'_>,
    liaison_want: &str,
    keeper_want: &str,
) -> Option<VisitSite> {
    let scene = Scene::new(world, String::new(), names);
    let liaison_words: Vec<_> = words(liaison_want).collect();
    let (liaison_terms, Choice::Keep) = want_step(&liaison_words)? else {
        return None;
    };
    let keeper_words: Vec<_> = words(keeper_want).collect();
    let (keeper_terms, Choice::Move) = want_step(&keeper_words)? else {
        return None;
    };
    let object = unique_match(scene.objects.keys(), &noun_phrase(liaison_terms)?)?;
    if unique_match(scene.objects.keys(), &noun_phrase(keeper_terms)?)? != object {
        return None;
    }
    let original = scene.objects.get(object)?;
    let destination = destination(keeper_terms, &scene)?;
    if destination == *original {
        return None;
    }
    let mut routes = scene
        .paths
        .iter()
        .filter(|(_, place)| **place == destination);
    let (route, _) = routes.next()?;
    routes.next().is_none().then(|| VisitSite {
        object: object.into(),
        original: original.clone(),
        destination,
        route: route.clone(),
    })
}

pub(super) fn visit_object_place(
    state: &CreatorState,
    world: &SharedWorld<'_>,
    names: &Participants<'_>,
    site: &VisitSite,
) -> Option<String> {
    let scene = Scene::new(world, String::new(), names);
    current_place(state, &scene, names.location, &site.object).map(str::to_owned)
}

pub(super) fn is_placed_scene_object(
    world: &SharedWorld<'_>,
    names: &Participants<'_>,
    phrase: &str,
) -> bool {
    let Some(head) = phrase.split_whitespace().last() else {
        return false;
    };
    let scene = Scene::new(world, String::new(), names);
    scene.objects.keys().any(|object| {
        same_reference(object, phrase)
            || object
                .split_whitespace()
                .last()
                .is_some_and(|name| noun_key(head) == noun_key(name))
    })
}

pub(super) fn stage_visit_object(
    state: &mut CreatorState,
    world: &SharedWorld<'_>,
    names: &Participants<'_>,
    site: &VisitSite,
    source: u64,
) {
    let scene = Scene::new(world, String::new(), names);
    set_position(
        state,
        &scene,
        CreatorPlacement {
            name: site.object.clone(),
            location: site.destination.clone(),
            source,
            scene: names.location.into(),
            kept_by: None,
            initial_place: Some(site.original.clone()),
            initial_scene: names.location.into(),
            reported_to: BTreeSet::new(),
        },
    );
}

fn set_position(state: &mut CreatorState, scene: &Scene, placement: CreatorPlacement) {
    if let Some(entry) = state.placements.iter_mut().find(|entry| {
        entry.name == placement.name
            && (entry.scene == placement.scene
                || scene.recipe.shared_placement()
                    && entry
                        .initial_place
                        .as_ref()
                        .zip(placement.initial_place.as_ref())
                        .is_some_and(|(start, authored)| start == authored))
    }) {
        *entry = placement;
    } else {
        state.placements.push(placement);
    }
}

fn reported_location(
    state: &CreatorState,
    scene: &Scene,
    scene_id: &str,
    object: &str,
) -> Option<String> {
    let entry = active_placement(state, scene, scene_id, object)?;
    if !scene.recipe.shared_placement() || entry.scene == scene_id || entry.kept_by.is_some() {
        return None;
    }
    if entry.reported_to.contains(&scene.listener) {
        Some(format!(
            "You told me the {object} is at the {}.",
            entry.location
        ))
    } else if entry.initial_scene == scene_id {
        entry
            .initial_place
            .as_deref()
            .map(|place| format!("The {object} has been moved from the {place}. Where did it go?"))
    } else {
        Some(format!(
            "I haven't seen where the {object} ended up. Where did it go?"
        ))
    }
}

pub(super) fn report_move(
    state: &mut CreatorState,
    names: &Participants<'_>,
    turn: &mut GameplayTurn,
    input: &[String],
    source: u64,
) -> bool {
    if negated(input, names.recipe) || future_or_conditional(input) {
        return false;
    }
    let Some(place) = input
        .iter()
        .rposition(|word| matches!(word.as_str(), "to" | "at" | "on" | "in" | "into" | "onto"))
        .and_then(|index| noun_phrase(&input[index + 1..]))
    else {
        return false;
    };
    let mentions = |phrase: &str| {
        let terms = words(phrase).collect::<Vec<_>>();
        !terms.is_empty() && input.windows(terms.len()).any(|words| words == terms)
    };
    let mut matches = state.placements.iter_mut().filter(|entry| {
        entry.kept_by.is_none()
            && (mentions(&entry.name) || entry.name.split_whitespace().last().is_some_and(mentions))
            && same_reference(&entry.location, &place)
            && input
                .iter()
                .any(|word| matches!(word.as_str(), "moved" | "put" | "is" | "took" | "carried"))
    });
    let Some(entry) = matches.next() else {
        return false;
    };
    if matches.next().is_some() {
        return false;
    }
    entry.reported_to.insert(names.listener.into());
    let detail = format!(
        "I hear you. You've put the {} at the {}.",
        entry.name, entry.location
    );
    reply(turn, source, "Location reported", detail);
    true
}

fn remember_focus(state: &mut CreatorState, listener: &str, focus: Focus) {
    state.focus.insert(listener.into(), focus);
}

#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn resolve(
    state: &mut CreatorState,
    names: &Participants<'_>,
    turn: &mut GameplayTurn,
    world: &SharedWorld<'_>,
    origin: &crate::story_authoring::InitialWorldOriginV1,
    prefix: &str,
    scene_id: &str,
    scene_label: &str,
    text: &str,
    input: &[String],
    source: u64,
    can_act: bool,
) -> bool {
    let focus = state
        .focus
        .get(names.listener)
        .filter(|focus| focus.scene == scene_id)
        .cloned();
    let relevant = preference_requested(input, text, names.recipe)
        || offer_to_help(input)
        || starts(input, &["why"])
        || starts(input, &["where"])
        || starts(input, &["what", "happened"])
        || starts(input, &["where", "did"])
        || starts(input, &["let", "s", "keep"])
        || starts(input, &["let", "s", "leave"])
        || starts(input, &["i", "agree", "to", "keep"])
        || starts(input, &["did", "they"])
        || starts(input, &["are", "they"])
        || first_action_clause(text, names.recipe).is_some_and(|(_, words)| {
            direct_tokens(&words)
                .split_first()
                .is_some_and(|(verb, arguments)| {
                    matches!(
                        Work::parse_for(verb, names.recipe),
                        Some(Work::Carry | Work::Place | Work::Guide)
                    ) || take_route(verb, arguments, names.recipe).is_some()
                })
        });
    if !relevant {
        return false;
    }
    if (starts(input, &["where"])
        || starts(input, &["did", "they"])
        || starts(input, &["are", "they"]))
        && input
            .iter()
            .any(|word| matches!(word.as_str(), "they" | "them" | "people"))
    {
        if let Some(known) = focus
            .as_ref()
            .and_then(guide_action)
            .and_then(|action| recorded_work(state, names.listener, &action.subject))
            .filter(|known| known.work == Work::Guide)
        {
            let answer = format!(
                "{} We can look for anyone who still needs help.",
                known.condition
            );
            reply(turn, source, "Guidance witnessed", answer);
            return true;
        }
    }
    let scene = Scene::new(world, normalized(scene_label), names);
    let resolve_subject = |input: &[String]| {
        let object = noun_phrase(input);
        if object
            .as_deref()
            .is_some_and(|reference| matches!(reference, "it" | "them"))
        {
            focus.as_ref().and_then(|focus| focus.object.clone())
        } else {
            object.and_then(|object| unique_match(scene.objects.keys(), &object).map(str::to_owned))
        }
    };

    if starts(input, &["why"])
        && input
            .iter()
            .any(|word| matches!(word.as_str(), "first" | "that" | "it" | "now"))
    {
        if let Some(focus) = &focus {
            if !focus.reason.is_empty() {
                reply(turn, source, "Reason for priority", focus.reason.clone());
                return true;
            }
        }
    }

    if starts(input, &["where"]) || starts(input, &["what", "happened"]) {
        let explicit = scene.objects.keys().find(|object| {
            let head = object.split_whitespace().last().unwrap_or_default();
            input.iter().any(|word| word == head)
        });
        let object = explicit.cloned().or_else(|| {
            input
                .iter()
                .any(|word| matches!(word.as_str(), "it" | "them"))
                .then(|| focus.as_ref().and_then(|focus| focus.object.clone()))
                .flatten()
        });
        if let Some((object, place)) = object.as_deref().and_then(|object| {
            current_place(state, &scene, scene_id, object).map(|place| (object, place))
        }) {
            let detail = reported_location(state, &scene, scene_id, object)
                .unwrap_or_else(|| format!("The {object} is at the {place}."));
            reply(turn, source, "Current location", detail);
            return true;
        }
    }

    if preference_requested(input, text, names.recipe) {
        let Some((priority, wording)) = decision(origin, prefix, scene_id, names, world, &scene)
        else {
            return false;
        };
        let detail = if has(input, "stakes")
            || has(input, "stake")
            || names.recipe.guidance()
                && has(input, "if")
                && (has(input, "happen") || has(input, "happens"))
        {
            (!priority.reason.is_empty()).then(|| priority.reason.clone())
        } else {
            priority_text(state, &scene, &priority).or(wording)
        };
        if let Some(detail) = detail {
            remember_focus(state, names.listener, priority);
            reply(turn, source, "Speaker's priority", detail);
            return true;
        }
    }

    if !can_act {
        return false;
    }

    if offer_to_help(input) && first_action_clause(text, names.recipe).is_none() {
        let Some(focus) = &focus else {
            return false;
        };
        let Some(object) = &focus.object else {
            return false;
        };
        if focus.choice == Some(Choice::Guide) {
            let Some(path) = focus.destination.as_deref() else {
                return false;
            };
            let wording = format!(
                "Help me call the {object} toward the {path} so they can make their way up."
            );
            if !names.recipe.guidance() {
                reply(turn, source, "Help with the priority", wording);
                return true;
            }
            let terms = format!("Call the {object} toward the {path}.");
            if add_agreement(state, names, turn, guide_action(focus), terms, source).is_some() {
                turn.reply = Some(wording);
            }
            turn.quiet_rules = true;
            turn.ending_text = None;
            return true;
        }
        if focus.choice == Some(Choice::Keep) {
            let place = current_place(state, &scene, scene_id, object).unwrap_or(&scene.name);
            reply(turn, source, "Keep it here", format!("I'd keep the {object} at the {place}. Can you help me make sure it stays there?"));
            return true;
        }
        let terms = match focus.choice {
            Some(Choice::Move) => {
                let Some(from) = current_place(state, &scene, scene_id, object) else {
                    return false;
                };
                let Some(to) = destination(input, &scene).or_else(|| focus.destination.clone())
                else {
                    reply(
                        turn,
                        source,
                        "Move destination open",
                        format!("I could use help with the {object}. Where should we put it?"),
                    );
                    return true;
                };
                if from == to {
                    reply(
                        turn,
                        source,
                        "Current location",
                        format!("The {object} is already at the {to}."),
                    );
                    return true;
                }
                let action = move_action(object, to.clone());
                let terms = format!("Move the {object} from the {from} to the {to}.");
                (
                    action,
                    terms,
                    format!("Yes. Help me take the {object} from the {from} to the {to}."),
                )
            }
            Some(Choice::Repair) => {
                let action = Action {
                    work: Work::Repair,
                    ..move_action(object, scene.name.clone())
                };
                let action = Action {
                    destination: None,
                    ..action
                };
                (
                    action,
                    format!("Repair the {object}."),
                    format!("Yes. I'd appreciate help repairing the {object}."),
                )
            }
            _ => return false,
        };
        if add_agreement(state, names, turn, Some(terms.0), terms.1, source).is_some() {
            turn.reply = Some(terms.2);
        }
        turn.quiet_rules = true;
        turn.ending_text = None;
        return true;
    }

    let keep_prefix = [
        &["let", "s", "keep"][..],
        &["let", "s", "leave"][..],
        &["i", "agree", "to", "keep"][..],
    ]
    .into_iter()
    .find(|prefix| starts(input, prefix));
    if let Some(keep_prefix) = keep_prefix {
        if text.contains('?') || negated(input, names.recipe) || has(input, "if") {
            return false;
        }
        let Some(object) = resolve_subject(&input[keep_prefix.len()..]) else {
            return false;
        };
        let Some(place) = current_place(state, &scene, scene_id, &object).map(str::to_owned) else {
            return false;
        };
        if let Some(detail) = reported_location(state, &scene, scene_id, &object) {
            reply(turn, source, "Current location", detail);
            return true;
        }
        if focus
            .as_ref()
            .is_some_and(|focus| focus.choice == Some(Choice::Move))
        {
            let reason = focus
                .as_ref()
                .map(|focus| focus.reason.as_str())
                .unwrap_or_default();
            reply(
                turn,
                source,
                "Keeping it there",
                format!(
                    "You can leave the {object} at the {place}. I'd still rather move it. {reason}"
                )
                .trim_end()
                .to_owned(),
            );
            return true;
        }
        let terms = format!("Keep the {object} at the {place}.");
        if add_agreement(state, names, turn, None, terms.clone(), source).is_some() {
            set_position(
                state,
                &scene,
                CreatorPlacement {
                    name: object.clone(),
                    location: place.clone(),
                    source,
                    scene: scene_id.into(),
                    kept_by: Some(names.speaker_name.into()),
                    initial_place: scene.objects.get(&object).cloned(),
                    initial_scene: scene_id.into(),
                    reported_to: BTreeSet::new(),
                },
            );
            turn.reply = Some(format!("Agreed. The {object} stays at the {place}."));
        }
        turn.quiet_rules = true;
        turn.ending_text = None;
        return true;
    }

    let Some((clause, action_words)) = first_action_clause(text, names.recipe) else {
        return false;
    };
    let Some((verb, arguments)) = direct_tokens(&action_words).split_first() else {
        return false;
    };
    let take_route = take_route(verb, arguments, names.recipe);
    let work = if take_route.is_some() {
        Some(Work::Carry)
    } else {
        Work::parse_for(verb, names.recipe)
    };
    if work == Some(Work::Guide) {
        let Some(action) = focus.as_ref().and_then(guide_action) else {
            return false;
        };
        let path = arguments
            .iter()
            .position(|word| matches!(word.as_str(), "up" | "toward" | "towards" | "to"));
        let people = noun_phrase(&arguments[..path.unwrap_or(arguments.len())]).filter(|phrase| {
            matches!(phrase.as_str(), "them" | "everyone")
                || same_reference(phrase, &action.subject)
        });
        let toward = path.and_then(|index| noun_phrase(&arguments[index + 1..]));
        turn.input_kind = if clause.trim() == text.trim() {
            CreatorInputKind::Action
        } else {
            CreatorInputKind::Mixed
        };
        if people.is_none()
            || (path.is_some()
                && !toward
                    .as_deref()
                    .zip(action.destination.as_deref())
                    .is_some_and(|(toward, known)| same_reference(toward, known)))
        {
            turn.setback(
                &format!(
                    "We're helping the {} get up the {}. What would you do to guide them there?",
                    action.subject,
                    action.destination.as_deref().unwrap_or("steps")
                ),
                source,
            );
            return true;
        }
        perform(state, names, world, &action, clause, turn, source);
        return true;
    }
    if !matches!(work, Some(Work::Carry | Work::Place)) {
        return false;
    }
    let object_arguments = take_route.map_or(arguments, |index| &arguments[..index]);
    let Some(object) = resolve_subject(object_arguments) else {
        if work == Some(Work::Carry)
            && (take_route.is_some()
                || focus.is_some()
                || has(arguments, "it")
                || has(arguments, "them"))
        {
            turn.input_kind = CreatorInputKind::Action;
            turn.setback(
                "Which object are you carrying, and where are you taking it?",
                source,
            );
            return true;
        }
        return false;
    };
    turn.input_kind = if clause.trim() == text.trim() {
        CreatorInputKind::Action
    } else {
        CreatorInputKind::Mixed
    };
    let Some(from) = current_place(state, &scene, scene_id, &object).map(str::to_owned) else {
        turn.setback(
            &format!("Where is the {object} now? We need to locate it first."),
            source,
        );
        return true;
    };
    if let Some(departure) = object_arguments.iter().position(|word| word == "from") {
        let claimed = noun_phrase(&object_arguments[departure + 1..]);
        if !claimed.is_some_and(|claimed| same_reference(&claimed, &from)) {
            turn.setback(&format!("The {object} is at the {from}."), source);
            return true;
        }
    }
    let has_explicit_destination = arguments.iter().any(|word| {
        matches!(
            word.as_str(),
            "to" | "into" | "onto" | "up" | "down" | "on" | "in" | "at" | "along"
        )
    });
    let destination_arguments = take_route.map_or(arguments, |index| &arguments[index..]);
    let to = destination(destination_arguments, &scene).or_else(|| {
        (!has_explicit_destination)
            .then(|| focus.as_ref().and_then(|focus| focus.destination.clone()))
            .flatten()
    });
    let Some(to) = to else {
        turn.setback(
            &format!(
                "Where should the {object} go? I can only place it somewhere we know how to reach."
            ),
            source,
        );
        return true;
    };
    if from == to {
        turn.setback(&format!("The {object} is already at the {to}."), source);
        return true;
    }
    let action = move_action(&object, to.clone());
    if state.custody.iter().any(|item| {
        item.subject == action.subject && (item.quantity == 0 || item.holder_id != names.player)
    }) {
        turn.setback(
            &format!("The {object} needs to be available before you can move it."),
            source,
        );
        return true;
    }
    let previous = active_placement(state, &scene, scene_id, &object);
    if let Some(previous) = previous.filter(|entry| entry.scene != scene_id) {
        let index = |id: &str| {
            id.rsplit_once('-')
                .and_then(|(_, index)| index.parse::<u16>().ok())
        };
        if !origin.accepted.routes.iter().any(|route| {
            Some(route.from) == index(&previous.scene) && Some(route.to) == index(scene_id)
        }) {
            turn.setback(
                &format!("We need a route from the {from} to the {to} before moving the {object}."),
                source,
            );
            return true;
        }
    }
    let prior_keeper = previous.and_then(|entry| entry.kept_by.clone());
    let initial_scene =
        previous.map_or_else(|| scene_id.into(), |entry| entry.initial_scene.clone());
    let resolved = format!("I {verb} the {object} to the {to}.");
    perform(state, names, world, &action, &resolved, turn, source);
    if turn.work.is_none() {
        return true;
    }
    if let Some(keeper) =
        prior_keeper.filter(|keeper| !names.recipe.guidance() || keeper == names.speaker_name)
    {
        let detail = if names.recipe.guidance() {
            format!("We agreed to keep the {object} at the {from}. You moved it to the {to}.")
        } else {
            format!("{keeper} agreed to keep the {object} at the {from}. You moved it to the {to}.")
        };
        turn.record(
            CreatorGameplayKind::Lead,
            "Earlier plan changed",
            &detail,
            source,
            None,
        );
    }
    if names.recipe.guidance() && work == Some(Work::Place) {
        let placement = Action {
            work: Work::Place,
            ..action
        };
        complete_goal(state, turn, source, |required| required.matches(&placement));
        turn.work = Some(Work::Place);
    }
    let outcome = format!("You moved the {object} from the {from} to the {to}.");
    if let Some(last) = turn
        .effects
        .iter_mut()
        .find(|effect| effect.kind == CreatorGameplayKind::Performed)
    {
        last.detail = outcome.clone();
    }
    set_position(
        state,
        &scene,
        CreatorPlacement {
            name: object.clone(),
            location: to,
            source,
            scene: scene_id.into(),
            kept_by: None,
            initial_place: scene.objects.get(&object).cloned(),
            initial_scene,
            reported_to: BTreeSet::new(),
        },
    );
    turn.reply = Some(outcome);
    true
}

fn priority_text(state: &CreatorState, scene: &Scene, focus: &Focus) -> Option<String> {
    let object = focus.object.as_deref()?;
    let current = current_place(state, scene, &focus.scene, object);
    if let Some(detail) = reported_location(state, scene, &focus.scene, object) {
        return Some(match focus.choice? {
            Choice::Keep => format!("I'd have kept the {object} where it was. {detail}"),
            _ => detail,
        });
    }
    let answer = match focus.choice? {
        Choice::Move => match (current, focus.destination.as_deref()) {
            (Some(from), Some(to)) if from == to => format!("The {object} is already at the {to}. That's where I'd keep it."),
            (Some(from), Some(to)) => format!("I'd move the {object} first, from the {from} to the {to}."),
            (Some(from), None) => format!("I'd see to the {object} at the {from} first. We need to decide where it should go."),
            _ => format!("I'd see to the {object} first."),
        },
        Choice::Keep => {
            let start = scene.objects.get(object).map(String::as_str);
            match (current, start) {
                (Some(place), Some(start)) if place != start => format!("I'd have kept the {object} at the {start}. It's at the {place} now."),
                (Some(place), _) => format!("I'd keep the {object} at the {place}."),
                _ => format!("I'd keep the {object} where it is."),
            }
        }
        Choice::Repair => format!("I'd repair the {object} first."),
        Choice::Guide => format!("I'd help the {object} get up the {} first.", focus.destination.as_deref()?),
    };
    Some(answer)
}
