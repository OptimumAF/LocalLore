//! Resolve who a player addresses and who a spoken account is for. The
//! model only sees the names currently on the reader's audience sheet.
use super::*;
use locallore::engine::Engine;

#[derive(Deserialize)]
pub struct Person {
    id: String,
    name: String,
    #[serde(default, rename = "ambiguousFirst")]
    ambiguous_first: bool,
}

#[derive(Deserialize)]
struct Reading {
    speaker: String,
    recipient: String,
}

#[derive(Serialize)]
pub struct Parties {
    speaker: String,
    listeners: Vec<String>,
    accepted: String,
    label: String,
    profile: Option<String>,
}
pub(super) fn tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}
// Discussing a possible disclosure isn't permission to make it. This
// classification must run before resolving an unsigned handoff, a report
// or a named helper. Keep any audience the player has explicitly selected.
const RELAY_VERBS: &[&str] = &[
    "tell", "explain", "show", "describe", "share", "give", "walk", "talk", "relay", "pass",
    "report", "repeat", "recount", "answer", "speak",
];

pub(super) fn disclosure_under_discussion(words: &[String]) -> Option<&[String]> {
    let pos = words
        .iter()
        .position(|word| RELAY_VERBS.contains(&word.as_str()))?;
    // A "walk" or a "give" can be an actual trip or transfer. Only
    // information requests belong in the advice branch.
    if matches!(words[pos].as_str(), "walk" | "give" | "pass" | "show")
        && !words[pos + 1..].iter().any(|word| {
            matches!(
                word.as_str(),
                "account" | "message" | "report" | "news" | "what" | "through"
            )
        })
    {
        return None;
    }
    let before = &words[..pos];
    // An infinitive normally describes a possibility, except when the
    // player explicitly directs the current speaker ("I want you to tell…").
    let infinitive = before.last().is_some_and(|w| w == "to")
        && before.iter().rev().nth(1).is_none_or(|w| w != "you");
    let considering = infinitive
        || before.windows(2).any(|pair| {
            let (left, right) = (pair[0].as_str(), pair[1].as_str());
            let modal = |s: &str| {
                matches!(
                    s,
                    "might" | "could" | "would" | "can" | "should" | "may" | "will" | "must"
                )
            };
            matches!(
                (left, right),
                ("if" | "unless", "i" | "we")
                    | ("between", "us")
                    | ("in", "confidence")
                    | ("thinking", "of")
                    | ("thinking", "about")
                    | ("what", "if")
            ) || matches!(right, "i" | "we") && modal(left)
                || matches!(left, "i" | "we")
                    && (modal(right)
                        || matches!(right, "ll" | "d" | "shouldn" | "couldn" | "won" | "wouldn"))
        })
        || before.iter().any(|word| {
            matches!(
                word.as_str(),
                "whether" | "confidentially" | "perhaps" | "maybe" | "suppose" | "supposing"
            )
        });
    considering.then_some(&words[pos + 1..])
}

/// The player asks whether to consult someone before disclosure. The named
/// person is the subject of advice, not another participant in this turn.
pub(super) fn sharing_consultation_target(draft: &str, speaker: &str) -> Option<Vec<String>> {
    let question = opening_question::question_for_speaker(speaker, draft)?.to_lowercase();
    if question.contains(['"', '“', '”']) {
        return None;
    }
    let (request, disclosure) = if let Some(framed) = question.strip_prefix("before ") {
        let (disclosure, request) = framed.split_once(',')?;
        (request.trim(), disclosure)
    } else {
        question.split_once(" before ")?
    };
    let disclosure = tokens(disclosure);
    if !disclosure.iter().any(|word| {
        matches!(
            word.as_str(),
            "share"
                | "sharing"
                | "show"
                | "showing"
                | "tell"
                | "telling"
                | "explain"
                | "explaining"
                | "describe"
                | "describing"
                | "repeat"
                | "repeating"
                | "quote"
                | "quoting"
                | "publish"
                | "publishing"
        )
    }) {
        return None;
    }
    let request = tokens(request);
    let [modal, asker, verb, target @ ..] = request.as_slice() else {
        return None;
    };
    if !matches!(modal.as_str(), "should" | "would" | "could" | "can" | "may")
        || !matches!(asker.as_str(), "i" | "we")
    {
        return None;
    }
    let tail = match verb.as_str() {
        "ask" | "consult" => target,
        "check" if target.first().is_some_and(|word| word == "with") => &target[1..],
        _ => return None,
    };
    tail.iter()
        .any(|word| {
            matches!(
                word.as_str(),
                "want"
                    | "wants"
                    | "prefer"
                    | "prefers"
                    | "permission"
                    | "consent"
                    | "comfortable"
                    | "mind"
                    | "okay"
            )
        })
        .then(|| tail.to_vec())
}

/// Keep the current addressee when a question names somebody who might
/// perform a check. Simultaneous work instructions still go to the helper.
pub(super) fn inspection_permission<'name, 'draft>(
    draft: &'draft str,
    addressee: &'name str,
    names: impl Iterator<Item = &'name str> + Clone,
) -> Option<(&'name str, &'draft str)> {
    let (question, tail) = draft.trim().split_once('?')?;
    let tail = tail.trim().trim_end_matches('.');
    if !tail.is_empty()
        && (!tail.to_ascii_lowercase().starts_with("i can ")
            || tail.contains(['.', '?', '!', ';', '\n']))
    {
        return None;
    }
    if question.contains(['.', '!', ';', '"', '“', '”', '\n']) {
        return None;
    }
    let low = question.to_ascii_lowercase();
    if [
        " while i ",
        " while you ",
        " if i ",
        " if you ",
        " and i ",
        " and you ",
        " meanwhile i ",
    ]
    .iter()
    .any(|part| low.contains(part))
    {
        return None;
    }
    let (name, task) = Engine::named_work_actor(question, names.chain(std::iter::once(addressee)))?;
    let topic = tokens(task);
    let inspecting = match topic.first()?.as_str() {
        "inspect" | "examine" => true,
        "check" => topic
            .get(1)
            .is_some_and(|word| !matches!(word.as_str(), "with" | "in" | "if" | "whether")),
        "look" => topic
            .get(1)
            .is_some_and(|word| matches!(word.as_str(), "at" | "over" | "inside")),
        "take" => topic.last().is_some_and(|word| word == "look"),
        _ => false,
    };
    (name != addressee && inspecting && task.chars().count() <= 100).then_some((name, task))
}

fn at(words: &[String], name: &str) -> Option<usize> {
    let n = tokens(name);
    if n.is_empty() {
        return None;
    }
    words
        .windows(n.len())
        .position(|w| w == n)
        .or_else(|| words.iter().position(|w| Some(w) == n.first()))
}
// A prop offered at the end of a shared performance can pass the floor.
// This selects an addressee, never an owner. Leave equipment and any
// unresolved reference to the normal action and custody checks.
fn offered_to<'a>(draft: &'a str, name: &str) -> Option<&'a str> {
    let mut turn = draft.trim().trim_end_matches(['.', '!']);
    if turn.ends_with('?') {
        let (offer, question) = turn.split_once('.')?;
        let words = tokens(question);
        if question.contains(['.', '!', ',', ';'])
            || words.len() > 10
            || !words
                .iter()
                .any(|s| matches!(s.as_str(), "turn" | "try" | "go"))
        {
            return None;
        }
        turn = offer;
    }
    if turn.contains(['?', '"', '“', '”', '.', '!', '\n', ';', ',']) {
        return None;
    }
    let (action, rest) = turn.split_once(' ')?;
    if !action.eq_ignore_ascii_case("i") {
        return None;
    }
    let (verb, rest) = rest.split_once(' ')?;
    if !matches!(
        verb.to_ascii_lowercase().as_str(),
        "pass" | "offer" | "hand" | "hold" | "give"
    ) {
        return None;
    }
    let first = name.split_whitespace().next()?;
    if let Some((thing, target)) = rest.rsplit_once(" to ") {
        return (target.eq_ignore_ascii_case(name) || target.eq_ignore_ascii_case(first))
            .then(|| thing.strip_suffix(" out").unwrap_or(thing));
    }
    for address in [name, first] {
        if let Some((person, thing)) = rest.split_at_checked(address.len()) {
            if person.eq_ignore_ascii_case(address) {
                return thing.strip_prefix(' ');
            }
        }
    }
    None
}

pub(super) fn offered_prop(
    draft: &str,
    scene: &locallore::host::creator_voice::WayfindingScene,
    revision: u64,
) -> Option<String> {
    let reference = tokens(offered_to(draft, &scene.speaker)?);
    let (turn, action) = scene.shared_demonstrations.first()?;
    if revision.checked_sub(*turn)? > 2 || !action.starts_with("You ") {
        return None;
    }
    let details = open_scene::detail_phrases(action);
    let subject = match reference.split_first()? {
        (s, tail) if matches!(s.as_str(), "the" | "my" | "this" | "that") => tail,
        _ => &reference[..],
    };
    let mut matches = details.into_iter().skip(1).filter(|item| {
        !subject.is_empty() && (subject == ["it"] || tokens(item).ends_with(subject))
    });
    let item = matches.next()?;
    if matches.next().is_some()
        || scene
            .present_helpers
            .iter()
            .any(|other| other != &scene.speaker && offered_to(draft, other).is_some())
    {
        return None;
    }
    let noun = tokens(&item);
    for (tool, _) in &scene.props {
        if tokens(tool).last() == noun.last() {
            return None;
        }
    }
    Some(item)
}

fn label<'a>(person: &'a Person, roster: &[Person]) -> &'a str {
    let first = person
        .name
        .split_whitespace()
        .next()
        .unwrap_or(&person.name);
    if roster
        .iter()
        .filter(|p| {
            p.name
                .split_whitespace()
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(first))
        })
        .count()
        == 1
    {
        first
    } else {
        &person.name
    }
}
// An unpunctuated name only changes the speaker when it introduces a
// direct question, plea, or imperative. A sentence about that person does not.
fn direct_without_comma(words: &[String], person: &Person, roster: &[Person]) -> bool {
    let full = tokens(&person.name);
    let unique_label = tokens(label(person, roster));
    let Some(request) = words
        .strip_prefix(full.as_slice())
        .or_else(|| words.strip_prefix(unique_label.as_slice()))
    else {
        return false;
    };
    match request {
        [lead, ..]
            if matches!(
                lead.as_str(),
                "please"
                    | "what"
                    | "who"
                    | "when"
                    | "where"
                    | "why"
                    | "how"
                    | "which"
                    | "tell"
                    | "explain"
                    | "show"
                    | "describe"
                    | "ask"
                    | "look"
                    | "listen"
                    | "come"
                    | "go"
                    | "try"
            ) =>
        {
            true
        }
        [modal, target, ..] => {
            matches!(
                modal.as_str(),
                "can" | "could" | "would" | "will" | "do" | "did"
            ) && target == "you"
        }
        _ => false,
    }
}

fn generation(draft: &str, roster: &[Person]) -> Generation {
    let names = roster
        .iter()
        .map(|person| label(person, roster))
        .collect::<Vec<_>>();
    let mut listeners = names.clone();
    listeners.push("nobody");
    Generation {
        role: Role::Director,
        max_tokens: 40,
        schema: Some(
            json!({"type":"object","additionalProperties":false,"properties":{
            "speaker":{"enum":names},"recipient":{"enum":listeners}},"required":["speaker","recipient"]}),
        ),
        prompt: format!(
            "Read the question: {}. Which person is asked to speak? Which person should hear their account? Output JSON using the cast's first names.",
            json!(draft)
        ),
    }
}

fn correction_name<'a>(people: &'a [Person], target: &str) -> Option<&'a Person> {
    let mut matches = people.iter().filter(|person| {
        let name = person.name.to_lowercase().replace('’', "'");
        (name == target && target.contains(' '))
            || (!person.ambiguous_first && name.split_whitespace().next() == Some(target))
    });
    let found = matches.next()?;
    matches.next().is_none().then_some(found)
}

// Resolve the address separately from the message. Quoted questions and
// negated requests have no delivery target and stay in the selected audience.
fn correction_request<'a>(
    speaker: &'a str,
    people: &'a [Person],
    draft: &'a str,
) -> Result<Option<(&'a str, &'a str, String)>, ()> {
    if let Some(target) = Engine::correction_relay_target(draft) {
        return Ok(Some((speaker, draft, target)));
    }
    for (comma, _) in draft.match_indices(',').take(2) {
        let request = draft[comma + 1..].trim();
        if let Some(target) = Engine::correction_relay_target(request) {
            let name = draft[..comma].trim().to_lowercase().replace('’', "'");
            let actor = correction_name(people, &name).ok_or(())?;
            return Ok(Some((&actor.id, request, target)));
        }
    }
    Ok(None)
}

// A request to pass on an amendment has one intended listener. Preview the
// exact turn before inviting them. The engine checks the whole cast and the
// speaker's evidence, including information unavailable to the recipient.
fn correction_parties(
    speaker: &str,
    people: &[Person],
    draft: &str,
    target: &str,
    can_relay: impl FnOnce(&[String]) -> bool,
) -> Parties {
    let mut listeners = Vec::new();
    if let Some(to) = correction_name(people, target).filter(|to| to.id != speaker) {
        if can_relay(std::slice::from_ref(&to.id)) {
            listeners.push(to.id.clone());
        }
    }
    Parties {
        speaker: speaker.to_owned(),
        listeners,
        accepted: draft.to_owned(),
        label: "Pass along the correction".into(),
        profile: None,
    }
}

#[tauri::command]
#[expect(
    clippy::too_many_arguments,
    reason = "Tauri injects window and managed state alongside the existing flat IPC arguments"
)]
pub async fn creator_named_parties(
    window: WebviewWindow,
    workspace: State<'_, WorkspaceState>,
    permits: State<'_, Arc<Semaphore>>,
    model: State<'_, Arc<ModelManager>>,
    session: String,
    scope: Scope,
    revision: u64,
    speaker: String,
    listeners: Vec<String>,
    people: Vec<Person>,
    draft: String,
) -> Result<Option<Parties>, String> {
    creator_named_parties_for_player(
        VoiceRuntime {
            label: window.label(),
            workspace: workspace.inner(),
            permits: permits.inner(),
            model: model.inner(),
        },
        TurnBinding {
            session,
            scope,
            revision,
        },
        speaker,
        listeners,
        people,
        draft,
    )
    .await
}

pub(crate) async fn creator_named_parties_for_player(
    runtime: VoiceRuntime<'_>,
    binding: TurnBinding,
    speaker: String,
    listeners: Vec<String>,
    people: Vec<Person>,
    draft: String,
) -> Result<Option<Parties>, String> {
    let VoiceRuntime {
        label: window_label,
        workspace,
        permits,
        model,
    } = runtime;
    let TurnBinding {
        session,
        scope,
        revision,
    } = binding;
    if people.is_empty()
        || people.len() > 8
        || listeners.len() > 6
        || draft.len() > 2048
        || people
            .iter()
            .any(|p| p.name.is_empty() || p.name.len() > 100 || p.id.len() > 128)
    {
        return Ok(None);
    }
    // Preserve the selected conversation and the player's wording when
    // discussing a name. Only a direct delivery request can invite someone.
    let relay = match correction_request(&speaker, &people, &draft) {
        Ok(route) => route.map(|(id, request, target)| (id.to_owned(), request.to_owned(), target)),
        Err(()) => {
            return Ok(Some(Parties {
                speaker,
                listeners: Vec::new(),
                accepted: draft,
                label: "Name one speaker here before the comma".into(),
                profile: None,
            }));
        }
    };
    if relay.is_none()
        && (Engine::asks_about_correction_audience(&draft)
            || Engine::asks_about_correction_relay(&draft))
    {
        return Ok(None);
    }
    let epoch = workspace.lease.capture(window_label)?;
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    let permits = permits.clone();
    let model = model.clone();
    tauri::async_runtime::spawn_blocking(move || {
        with_creator_cpu_retry(&model, &host, &lease, epoch, |attempt| {
            if let Some((from, request, target)) = &relay {
                let selected = people.iter().find(|person| &person.id == from)?;
                let can_relay = |group: &[String]| {
                    host.creator_wayfinding_scene(&session, &scope, revision, from, request, group)
                        .ok()
                        .and_then(|scene| scene.account_comparison)
                        // Requests for clarification or missing evidence have no sources.
                        .is_some_and(|account| !account.sources.is_empty())
                };
                return Some(correction_parties(
                    &selected.id,
                    &people,
                    request,
                    target,
                    can_relay,
                ));
            }
            let words = tokens(&draft);
            // A past-tense question can name a person without inviting
            // them into this turn. Do not deliver new testimony to them.
            let recalling_report = draft.trim_end().ends_with('?')
                && words.windows(3).any(|p| {
                    matches!(
                        (p[0].as_str(), p[1].as_str(), p[2].as_str()),
                        ("did", "i", "tell" | "say" | "report")
                            | ("what", "i", "told" | "reported")
                    )
                });
            let discussion = recalling_report || disclosure_under_discussion(&words).is_some();
            let indirect = discussion
                || words.iter().any(|w| {
                    matches!(
                        w.as_str(),
                        "pretend" | "imagine" | "suppose" | "unless" | "never" | "not"
                    )
                })
                || words.windows(2).any(|w| {
                    matches!(
                        (w[0].as_str(), w[1].as_str()),
                        ("don", "t") | ("what", "if")
                    )
                })
                || draft.trim_start().starts_with(['"', '“']);
            if words.is_empty() {
                return None;
            }
            // A vocative belongs to the person being spoken to, even if an earlier
            // sentence declined an idea. Quoted, reported and hypothetical names
            // cannot add a recipient to this turn.
            let direct_name = draft
                .split(['.', '!', '?', '\n'])
                .take_while(|s| {
                    let text = s.trim_start();
                    !text.starts_with('\'')
                        && !text.contains(" '")
                        && !text.contains(['"', '“', '”', '‘'])
                })
                .filter_map(|sentence| {
                    let (name, _) = sentence.trim().split_once(',')?;
                    let mut matching = people.iter().filter(|p| {
                        name.eq_ignore_ascii_case(&p.name)
                            || name.eq_ignore_ascii_case(label(p, &people))
                    });
                    let person = matching.next()?;
                    matching.next().is_none().then_some(person)
                })
                .collect::<Vec<_>>();
            let vocative = direct_name
                .first()
                .copied()
                .filter(|p| direct_name.iter().all(|other| other.id == p.id));
            let selected = people.iter().find(|p| p.id == speaker)?;
            // The player, not the model, decides whether another person hears
            // this request. No listener is granted by the preview itself.
            if !indirect
                && listeners.is_empty()
                && (super::visit_question::indirect_topic(&selected.name, &draft).is_some()
                    || (vocative.is_none_or(|person| person.id == selected.id)
                        && people.iter().any(|person| {
                            person.id != selected.id
                                && super::visit_question::suggestion_topic(&person.name, &draft)
                                    .is_some()
                                && host
                                    .creator_wayfinding_scene(
                                        &session,
                                        &scope,
                                        revision,
                                        &speaker,
                                        &draft,
                                        std::slice::from_ref(&person.id),
                                    )
                                    .is_ok_and(|scene| scene.visit_listeners.contains(&person.name))
                        })))
            {
                return Some(Parties {
                    speaker: selected.id.clone(),
                    listeners: Vec::new(),
                    accepted: draft.clone(),
                    label: "Select a listener for this question".into(),
                    profile: None,
                });
            }
            if !indirect && vocative.is_none() {
                let mut targets = people
                    .iter()
                    .filter(|p| offered_to(&draft, &p.name).is_some());
                if let Some(target) = targets.next().filter(|_| targets.next().is_none()) {
                    // Restrict this to the player's existing group, even if
                    // another person happens to be in the room.
                    if let Some(slot) = listeners.iter().position(|id| id == &target.id) {
                        let mut group = listeners.clone();
                        group[slot] = selected.id.clone();
                        if host
                            .creator_wayfinding_scene(
                                &session, &scope, revision, &target.id, &draft, &group,
                            )
                            .is_ok_and(|s| offered_prop(&draft, &s, revision).is_some())
                        {
                            return Some(Parties {
                                speaker: target.id.clone(),
                                listeners: group,
                                accepted: draft.clone(),
                                label: "Hear from the person offered the prop".into(),
                                profile: None,
                            });
                        }
                    }
                }
            }
            if !indirect {
                let visitor = vocative.unwrap_or(selected);
                if let Some((listener, _)) = super::visit_question::target(
                    &visitor.name,
                    people
                        .iter()
                        .filter(|p| p.id != visitor.id)
                        .map(|p| p.name.as_str()),
                    &draft,
                ) {
                    let to = people.iter().find(|p| p.name == listener)?;
                    let mut group: Vec<_> = listeners
                        .iter()
                        .filter(|id| **id != visitor.id)
                        .cloned()
                        .collect();
                    if visitor.id != selected.id && listeners.contains(&visitor.id) {
                        group.push(selected.id.clone());
                    }
                    group.push(to.id.clone());
                    group.sort();
                    group.dedup();
                    if host
                        .creator_wayfinding_scene(
                            &session,
                            &scope,
                            revision,
                            &visitor.id,
                            &draft,
                            &group,
                        )
                        .is_ok_and(|s| s.visit_listeners.iter().any(|name| name == listener))
                    {
                        return Some(Parties {
                            speaker: visitor.id.clone(),
                            listeners: group,
                            accepted: draft.clone(),
                            label: "Give the visitor the floor".into(),
                            profile: None,
                        });
                    }
                }
            }
            let operator = vocative.unwrap_or(selected);
            // A named receiver belongs to this turn only when the engine
            // resolves a specific, authorized unsigned account for them.
            if !indirect
                && (words.len() <= 5
                    || words
                        .iter()
                        .any(|word| matches!(word.as_str(), "unsigned" | "without" | "sign")))
            {
                for receiver in people
                    .iter()
                    .filter(|person| person.id != operator.id && at(&words, &person.name).is_some())
                {
                    let mut hearers = listeners
                        .iter()
                        .filter(|id| **id != operator.id)
                        .cloned()
                        .collect::<Vec<_>>();
                    if operator.id != selected.id && listeners.contains(&operator.id) {
                        hearers.push(selected.id.clone());
                    }
                    hearers.push(receiver.id.clone());
                    hearers.sort();
                    hearers.dedup();
                    let resolved = host
                        .creator_wayfinding_scene(
                            &session,
                            &scope,
                            revision,
                            &operator.id,
                            &draft,
                            &hearers,
                        )
                        .ok()
                        .and_then(|scene| scene.report_reply)
                        .is_some_and(|account| account.delivers_unsigned_account());
                    if resolved {
                        return Some(Parties {
                            speaker: operator.id.clone(),
                            listeners: hearers,
                            accepted: draft.clone(),
                            label: "Give the unsigned account".into(),
                            profile: None,
                        });
                    }
                }
            }
            if indirect && vocative.is_none() {
                return None;
            }
            let mentions: Vec<_> = people
                .iter()
                .filter_map(|p| Some((at(&words, &p.name)?, p)))
                .collect();
            if mentions.is_empty() {
                return None;
            }
            let trailing = draft.rsplit_once(',').and_then(|(_, tail)| {
                let address = tokens(tail);
                mentions
                    .iter()
                    .find(|(_, p)| {
                        address == tokens(&p.name)
                            || (address.len() == 1 && address.first() == tokens(&p.name).first())
                    })
                    .map(|(_, p)| *p)
            });
            // "Ilan told me ..." names a source, not a person to summon.
            // Preserve the selected audience unless the player actually addressed
            // someone with a vocative.
            if vocative.is_none()
                && trailing.is_none()
                && mentions.iter().any(|(index, person)| {
                    if *index != 0 {
                        return false;
                    }
                    let full_name = tokens(&person.name);
                    let after_name = if words.starts_with(&full_name) {
                        full_name.len()
                    } else {
                        1
                    };
                    words.get(after_name).is_some_and(|word| {
                        matches!(
                            word.as_str(),
                            "said"
                                | "says"
                                | "told"
                                | "tells"
                                | "reported"
                                | "reports"
                                | "explained"
                                | "explains"
                                | "heard"
                                | "hears"
                                | "asked"
                                | "asks"
                        )
                    })
                })
            {
                return None;
            }
            let other_names = || {
                people
                    .iter()
                    .filter(|person| person.id != operator.id)
                    .map(|person| person.name.as_str())
            };
            let consultation =
                discussion || sharing_consultation_target(&draft, &operator.name).is_some();
            let named_work = if consultation
                || inspection_permission(&draft, &operator.name, other_names()).is_some()
            {
                None
            } else {
                Engine::named_work_actor(&draft, people.iter().map(|person| person.name.as_str()))
                    .and_then(|(name, _)| people.iter().find(|person| person.name == name))
            };
            let leading = vocative
                .or(trailing)
                .or_else(|| {
                    mentions
                        .iter()
                        .find(|(i, person)| {
                            *i == 0 && direct_without_comma(&words, person, &people)
                        })
                        .map(|(_, p)| *p)
                })
                .or(named_work);
            let tell = (!consultation)
                .then(|| words.iter().position(|w| RELAY_VERBS.contains(&w.as_str())))
                .flatten();
            // Hearing an event in the scene is different from hearing somebody
            // recount it. The former still needs the ordinary scene interpreter.
            let audible_event = words.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "sound"
                        | "sounds"
                        | "noise"
                        | "noises"
                        | "footsteps"
                        | "bell"
                        | "react"
                        | "clap"
                        | "clapped"
                        | "laugh"
                        | "laughed"
                        | "gasp"
                        | "knock"
                        | "knocked"
                        | "rattle"
                        | "rattled"
                        | "creak"
                        | "creaked"
                )
            });
            let received_words = words.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "told" | "said" | "hearsay" | "secondhand" | "reported"
                )
            });
            let names_an_account = words
                .iter()
                .any(|word| matches!(word.as_str(), "account" | "rumor"));
            let hearsay = !consultation
                && ((words.iter().any(|w| w == "did")
                    && words.windows(2).any(|pair| {
                        matches!(
                            (pair[0].as_str(), pair[1].as_str()),
                            ("tell", "you") | ("say", "to")
                        )
                    }))
                    || received_words
                    || ((!audible_event || names_an_account)
                        && words.iter().any(|word| word == "heard")));
            // Only an explicitly addressed recipient can gain access beyond the
            // selected audience. References to an absent person confer no access.
            let recipient = mentions
                .iter()
                .filter(|(_, p)| leading.is_none_or(|lead| lead.id != p.id))
                .find(|(i, _)| {
                    tell.is_some_and(|v| {
                        *i == v + 1
                            || (*i > v
                                && words
                                    .get(i - 1)
                                    .is_some_and(|w| w == "to" || w == "for" || w == "with"))
                    }) || !consultation && words.get(i + 1).is_some_and(|w| w == "listening")
                })
                .map(|(_, p)| *p);
            let witness = words.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "saw"
                        | "seen"
                        | "see"
                        | "noticed"
                        | "observed"
                        | "witnessed"
                        | "heard"
                        | "account"
                        | "firsthand"
                        | "remember"
                        | "remembered"
                        | "happened"
                        | "found"
                )
            });
            // Skip gratuitous model calls when the names are only conversational scenery.
            if leading.is_none() && recipient.is_none() && !hearsay {
                return None;
            }
            let reading = attempt
                .profile()
                .filter(|_| leading.is_none() || (recipient.is_some() || hearsay))
                .and_then(|profile| {
                    let _permit = permits.try_acquire().ok()?;
                    let raw = attempt.generate(generation(&draft, &people)).ok()?;
                    serde_json::from_str::<Reading>(&raw)
                        .ok()
                        .map(|r| (r, profile))
                });
            // A model reading can support the explicit address. It cannot add
            // a speaker to a private turn merely because the person was named.
            let resolved = leading.unwrap_or(selected);
            // Arranging a later delivery is private to the selected audience.
            // Naming its future recipient does not let them hear the offer.
            let later_delivery = tell.is_some_and(|i| {
                words[i + 1..].iter().take(6).any(|w| {
                    matches!(
                        w.as_str(),
                        "later" | "tomorrow" | "afterward" | "afterwards" | "eventually"
                    )
                })
            });
            let receiver =
                recipient.filter(|p| !indirect && !later_delivery && p.id != resolved.id);
            // A question about whether a job was offered, done, or accepted
            // needs the work record. A mention of hearing is not itself a
            // request for the most recent secondhand gesture.
            let recalling = !indirect
                && !later_delivery
                && hearsay
                && draft.contains('?')
                && receiver.is_none()
                && !super::division::work_question(&draft);
            let sharing = receiver.is_some() && witness;
            let mut group = listeners
                .iter()
                .filter(|id| **id != resolved.id)
                .cloned()
                .collect::<Vec<_>>();
            // Changing who speaks does not dismiss a member of the selected audience.
            if resolved.id != selected.id && listeners.contains(&resolved.id) {
                group.push(selected.id.clone());
            }
            if let Some(to) = receiver.filter(|_| sharing) {
                group.push(to.id.clone());
            }
            group.sort();
            group.dedup();
            // A person can pass on a report without claiming they witnessed
            // the original. Resolve the exact consent, listener and source
            // before expanding the effective audience or routing to testimony.
            if !indirect && (hearsay || receiver.is_some()) {
                let mut hearers = group.clone();
                if let Some(to) = receiver {
                    if !hearers.contains(&to.id) {
                        hearers.push(to.id.clone());
                    }
                }
                if let Ok(scene) = host.creator_wayfinding_scene(
                    &session,
                    &scope,
                    revision,
                    &resolved.id,
                    &draft,
                    &hearers,
                ) {
                    if receiver.is_none() && scene.own_suggestion.is_some() {
                        return Some(Parties {
                            speaker: resolved.id.clone(),
                            listeners: hearers,
                            accepted: draft.clone(),
                            label: "Ask about the speaker's suggestion".into(),
                            profile: None,
                        });
                    }
                    if scene
                        .report_reply
                        .is_some_and(|report| hearsay || report.delivers_personal_choice())
                    {
                        return Some(Parties {
                            speaker: resolved.id.clone(),
                            listeners: hearers,
                            accepted: draft.clone(),
                            label: "Discuss the reported account".into(),
                            profile: None,
                        });
                    }
                }
            }
            // Resolving a vocative must not turn a disclosed account (or a
            // source question about one) into recall of a different testimony.
            // Keep the entire draft for the ordinary, source-aware interpreter.
            if hearsay
                && !sharing
                && lease.valid(epoch)
                && host
                    .creator_wayfinding_scene(
                        &session,
                        &scope,
                        revision,
                        &resolved.id,
                        &draft,
                        &group,
                    )
                    .ok()
                    .is_some_and(|scene| scene.reported_preference.is_some())
            {
                return Some(Parties {
                    speaker: resolved.id.clone(),
                    listeners: group,
                    accepted: draft.clone(),
                    label: "Discuss the reported account".into(),
                    profile: None,
                });
            }
            let (accepted, action_label) = if recalling {
                (
                    format!("Recall a received account: {draft}"),
                    "Ask where the account came from",
                )
            } else if sharing {
                (
                    format!("Share a firsthand account with {}: {draft}", receiver?.id),
                    "Ask the witness to tell the listener",
                )
            } else if resolved.id != selected.id && leading.is_some() {
                (draft.clone(), "Address the named speaker")
            } else {
                return None;
            };
            if accepted.len() > 2048 || !lease.valid(epoch) {
                return None;
            }
            // The engine independently checks speaker presence, witnesses, and
            // whether the speaker has the requested firsthand/secondhand evidence.
            if host
                .creator_wayfinding_scene(&session, &scope, revision, &resolved.id, &draft, &group)
                .is_err()
            {
                return None;
            }
            let profile = reading
                .as_ref()
                .filter(|(r, _)| {
                    r.speaker == label(resolved, &people)
                        && (!sharing
                            || receiver.is_some_and(|to| r.recipient == label(to, &people)))
                })
                .map(|(_, p)| p.clone());
            Some(Parties {
                speaker: resolved.id.clone(),
                listeners: group,
                accepted,
                label: action_label.into(),
                profile,
            })
        })
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, name: &str) -> Person {
        Person {
            id: id.into(),
            name: name.into(),
            ambiguous_first: false,
        }
    }

    #[test]
    fn named_account_relay_only_invites_the_authorized_recipient_for_this_draft() {
        let present = [
            person("bo", "Bo Wren"),
            person("cleo", "Cleo Moss"),
            person("eli", "Eli Reed"),
        ];
        for draft in [
            "Tell Cleo what I corrected.",
            "Can you pass that correction on to Cleo Moss?",
            "Tell Cleo I took it back.",
            "Tell Cleo I took that back.",
            "Let Cleo know I withdrew it.",
            "Tell Cleo I retracted it.",
            "Pass Eli’s withdrawal on to Cleo.",
            "Tell Cleo my correction stands again.",
            "Pass Eli’s reinstatement on to Cleo.",
            "Tell Cleo which came first.",
            "Can you tell Cleo which came first?",
            "Pass the timeline on to Cleo Moss.",
            "Explain the order of events to Cleo.",
        ] {
            let target = Engine::correction_relay_target(draft).unwrap();
            let parties = correction_parties("bo", &present, draft, &target, |group| {
                assert_eq!(group, ["cleo"]);
                true
            });
            assert_eq!(parties.speaker, "bo");
            assert_eq!(parties.listeners, ["cleo"]);
            assert_eq!(parties.accepted, draft);
            assert!(parties.profile.is_none());

            let refused = correction_parties("bo", &present, draft, &target, |_| false);
            assert!(refused.listeners.is_empty());
            assert_eq!(refused.accepted, draft);
        }
    }

    #[test]
    fn named_account_relay_cannot_guess_an_absent_ambiguous_or_self_recipient() {
        let present = [
            person("bo", "Bo Wren"),
            person("cleo", "Cleo Moss"),
            person("other", "Cleo Lee"),
        ];
        for name in ["Cleo", "Bo", "Eli", "Cleo Dale"] {
            let draft = format!("Tell {name} what I corrected.");
            let target = Engine::correction_relay_target(&draft).unwrap();
            let parties = correction_parties("bo", &present, &draft, &target, |_| {
                panic!("unexpected invitation for {name}")
            });
            assert!(parties.listeners.is_empty());
        }
        let draft = "Tell Cleo Lee what I corrected.";
        let target = Engine::correction_relay_target(draft).unwrap();
        let parties = correction_parties("bo", &present, draft, &target, |_| true);
        assert_eq!(parties.listeners, ["other"]);
    }

    #[test]
    fn named_account_comparisons_keep_messengers_out_of_the_audience() {
        let present = [
            person("bo", "Bo Wren"),
            person("cleo", "Cleo Moss"),
            person("eli", "Eli Reed"),
        ];
        for line in [
            "Which version came from Bo?",
            "Compare their timelines.",
            "Who told you which came first?",
            "What order did Cleo give you?",
            "Which came first according to Bo Wren?",
            "Back to the drawing, what order did Cleo Moss give you?",
            "I trust Cleo’s timeline.",
            "I’ll go with Bo Wren’s timeline.",
            "I haven't chosen a timeline yet.",
            "I don't trust Cleo’s timeline.",
            "I trust Bo’s timeline if Cleo agrees.",
            "I trust Bo or Cleo’s timeline.",
            "“I trust Bo’s timeline.”",
            "What did Cleo tell you?",
            "Back to the drawing, who told whom?",
            "About the drawing, what did Bo tell you?",
            "Who said what?",
            "Did Cleo hear I took it back?",
            "Back to the drawing, was that correction withdrawn?",
            "Who took it back?",
            "Who heard that reinstatement?",
            "Which came first?",
            "Which version stands now?",
            "The withdrawal came first.",
            "The reinstatement came first.",
            "Back to the drawing, which came first?",
            "Who told you which came first?",
            "Did Cleo share the timeline?",
            "Tell Cleo which came first?",
            "“Tell Cleo which came first.”",
            "Don’t tell Cleo which came first.",
            "If I asked you to tell Cleo which came first, would you?",
            "Did Cleo hear that reinstatement?",
            "Back to the drawing, was that correction reinstated?",
            "Don't tell Cleo my correction stands again.",
            "What if I pass Bo’s reinstatement on to Cleo?",
        ] {
            assert!(Engine::asks_about_correction_relay(line), "{line}");
            assert_eq!(correction_request("eli", &present, line), Ok(None));
        }
        // An item reference is not permission to change speakers.
        assert!(correction_request(
            "eli",
            &present,
            "Back to the drawing, tell Cleo what I corrected."
        )
        .is_err());
    }

    #[test]
    fn named_account_relay_resolves_the_address_before_testing_the_request() {
        let mut present = [
            person("bo", "Bo Wren"),
            person("cleo", "Cleo Moss"),
            person("eli", "Eli Reed"),
        ];
        let line = "Bo, tell Cleo what I corrected.";
        let (speaker, body, target) = correction_request("eli", &present, line).unwrap().unwrap();
        assert_eq!(speaker, "bo");
        assert_eq!(body, "tell Cleo what I corrected.");
        let parties = correction_parties(speaker, &present, body, &target, |_| true);
        assert_eq!(parties.listeners, ["cleo"]);
        assert_eq!(parties.accepted, body);
        for prefix in ["Absent", "Bo and Eli", "Bo, Eli"] {
            let line = format!("{prefix}, tell Cleo what I corrected.");
            assert!(correction_request("eli", &present, &line).is_err());
        }
        present[0].ambiguous_first = true;
        assert!(correction_request("eli", &present, line).is_err());
        let full = "Bo Wren, please tell Cleo what I corrected.";
        let (from, _, _) = correction_request("eli", &present, full).unwrap().unwrap();
        assert_eq!(from, "bo");
        for line in [
            "Bo, did you tell Cleo the correction?",
            "Bo, don't tell Cleo what I corrected.",
            "Bo, don't tell Cleo I stand by my correction again.",
        ] {
            assert_eq!(correction_request("eli", &present, line), Ok(None));
        }
    }
}
