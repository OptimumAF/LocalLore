//! Process-local original-world generation and explicit reviewed creation.
//! Generation never owns a Store write transaction or an existing story context.
use super::*;
use crate::story_authoring::{
    self as core, InitialGenerationV1, InitialProviderKindV1, InitialStoryInputV1,
    InitialWorldOriginV1, InitialWorldProposalV1,
};
use sha2::{Digest, Sha256};

#[derive(Default)]
pub(super) struct AuthoringState {
    next: u64,
    job: Option<Job>,
    running: Option<Arc<()>>,
}
struct Job {
    id: String,
    input: InitialStoryInputV1,
    cancel: Cancellation,
    phase: &'static str,
    error: Option<String>,
    generation: Option<InitialGenerationV1>,
    reviewed: Option<(InitialWorldOriginV1, String)>,
    created: Option<(String, String)>,
}
impl AuthoringState {
    pub(super) fn generation_in_progress(&self) -> bool {
        self.running.is_some()
    }

    pub(super) fn cancel_current(&mut self) {
        if let Some(job) = self.job.as_mut().filter(|job| job.phase != "created") {
            job.cancel.cancel();
            job.phase = "cancelled";
            job.error = None;
            job.generation = None;
            job.reviewed = None;
        }
    }
}
struct GenerationOwner {
    state: Arc<Mutex<State>>,
    identity: Arc<()>,
}
impl Drop for GenerationOwner {
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        state.workers -= 1;
        if state
            .authoring
            .running
            .as_ref()
            .is_some_and(|id| Arc::ptr_eq(id, &self.identity))
        {
            state.authoring.running = None;
        }
    }
}
fn provider_kind(local: &LocalPlay) -> InitialProviderKindV1 {
    if local.real_model {
        InitialProviderKindV1::Local
    } else {
        InitialProviderKindV1::Scripted
    }
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hash_shape(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn attach_recovered(
    state: &mut State,
    captured: Engine,
    creation_id: &str,
    hash: &str,
) -> Result<Value, String> {
    let scope = Scope {
        story: format!("original-{creation_id}"),
        branch: "main".into(),
    };
    if captured.scope() != &scope {
        return Err("Integrity".into());
    }
    // Recheck presence immediately before attachment; this path has NO insert capability.
    let latest = state
        .persistence
        .as_mut()
        .ok_or("Unsupported")?
        .resume(&scope)?;
    if latest.seed() != captured.seed()
        || latest
            .seed()
            .initial_world
            .as_ref()
            .map(core::origin_hash)
            .transpose()?
            .as_deref()
            != Some(hash)
    {
        return Err("Stale".into());
    }
    let existing = state
        .sessions
        .iter()
        .find(|(_, s)| s.engine.scope() == &scope)
        .map(|(id, _)| id.clone());
    let mut reply = if let Some(id) = existing {
        refresh_session(state, &id, &scope)
            .map_err(|r| r["error"].as_str().unwrap_or("Internal").to_owned())?;
        ok(json!({"session":id,"scope":scope,"revision":state.sessions[&id].engine.revision()}))
    } else {
        if state.sessions.len() >= MAX_SESSIONS {
            return Err("SessionLimit".into());
        }
        attach_engine(state, latest)
    };
    if reply["status"] != "ok" {
        return Err(reply["error"].as_str().unwrap_or("Internal").to_owned());
    }
    reply["data"]["created"] = json!(false);
    Ok(reply)
}
fn preview(job: &str, origin: &InitialWorldOriginV1, hash: &str) -> Result<Value, String> {
    let seed = core::materialize(
        origin,
        Scope {
            story: "initial-review".into(),
            branch: "main".into(),
        },
    )?;
    Engine::new(seed.clone()).map_err(|_| "InvalidInput".to_owned())?;
    let mut details = vec!["Author review: world truth and private beliefs are distinct. This is not player knowledge.".to_owned()];
    for fact in seed.facts.values() {
        let names: Vec<_> = fact
            .known_by
            .iter()
            .map(|id| seed.actors[id].name.as_str())
            .collect();
        details.push(format!(
            "World truth · {} · Known to: {}",
            fact.proposition,
            names.join(", ")
        ));
    }
    for belief in &seed.beliefs {
        details.push(format!(
            "Character belief (may be false) · {} · {:?} · {}",
            seed.actors[&belief.believer].name, belief.confidence, belief.proposition
        ));
    }
    let mut value = json!({"job":job,"review_sha256":hash,"input":origin.reviewed,"proposal":origin.accepted,"title":origin.title,"details":details});
    if origin.is_manual() {
        if let Some(rules) = &origin.creator_rules {
            value["creator_rules"] = json!(rules);
        }
        value["cast"] = json!(seed
            .actors
            .iter()
            .filter(|(id, _)| *id != &seed.player)
            .map(|(id, actor)| {
                if origin.accepted.characters.len() >= 2 {
                    json!({"id": id, "name": actor.name, "location": actor.location})
                } else {
                    json!({"id": id, "name": actor.name})
                }
            })
            .collect::<Vec<_>>());
    }
    Ok(value)
}
impl Host {
    pub(super) fn generate_initial_world(&self, job_id: &str) -> Value {
        let (input, local, cancel, _owner) = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            if state.persistence.is_none() {
                return reject("Unsupported");
            }
            if state.authoring.running.is_some() || state.workers >= MAX_WORKERS {
                return reject("Busy");
            }
            let Some(local) = state.local_play.clone() else {
                return reject("Unsupported");
            };
            let Some(job) = state.authoring.job.as_mut().filter(|job| job.id == job_id) else {
                return reject("NotFound");
            };
            if job.cancel.is_cancelled() {
                return reject("Cancelled");
            }
            if job.phase != "draft" {
                return reject("Stale");
            }
            job.phase = "generating";
            let input = job.input.clone();
            let cancel = job.cancel.clone();
            let identity = Arc::new(());
            state.authoring.running = Some(identity.clone());
            state.workers += 1;
            (
                input,
                local,
                cancel,
                GenerationOwner {
                    state: self.state.clone(),
                    identity,
                },
            )
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Result<InitialGenerationV1, String> {
                let request = core::generation_request(&input, &local.profile.id, job_id)?;
                let mut provider = (local.provider)();
                let response =
                    generate(provider.as_mut(), &request, &cancel).map_err(|e| e.to_string())?;
                // Dropping the bridge provider invalidates its exact ticket before publication.
                drop(provider);
                if cancel.is_cancelled() {
                    return Err("Cancelled".into());
                }
                if response.len() > 8192 {
                    return Err("TooLarge".into());
                }
                let proposal: InitialWorldProposalV1 =
                    serde_json::from_slice(&response).map_err(|_| "Malformed".to_owned())?;
                core::validate_proposal(&input, &proposal)?;
                let response_sha256 = digest(&response);
                let response = String::from_utf8(response).map_err(|_| "Malformed".to_owned())?;
                Ok(InitialGenerationV1 {
                    input: input.clone(),
                    proposal,
                    model_profile: local.profile.id.clone(),
                    model_configuration: (&local.profile).into(),
                    provider: provider_kind(&local),
                    prompt_version: core::PROMPT_VERSION.into(),
                    schema_version: core::SCHEMA_VERSION.into(),
                    response,
                    response_sha256,
                })
            },
        ))
        .unwrap_or_else(|_| Err("Internal".into()));
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        let Some(job) = state.authoring.job.as_mut().filter(|job| job.id == job_id) else {
            return reject("Cancelled");
        };
        if cancel.is_cancelled() || job.phase != "generating" {
            return reject("Cancelled");
        }
        match result {
            Ok(generation) => {
                let reply = ok(
                    json!({"job":job.id,"input":generation.input,"proposal":generation.proposal,"provider":generation.provider}),
                );
                job.generation = Some(generation);
                job.phase = "ready";
                reply
            }
            Err(error) => {
                job.phase = "failed";
                job.error = Some(error.clone());
                reject(error)
            }
        }
    }
    pub(super) fn dispatch_authoring(
        &self,
        state: &mut State,
        command: &HostCommand,
    ) -> Option<Value> {
        let result = (|| -> Result<Value, String> {
            match command {
                HostCommand::AuthoringCapabilities {} => {
                    let available = state.persistence.is_some() && state.local_play.is_some();
                    Ok(ok(
                        json!({"available":available,"provider":state.local_play.as_ref().filter(|_| available).map(provider_kind),"max_tokens":1024}),
                    ))
                }
                HostCommand::AuthoringBegin { input } => {
                    core::validate_input(input)?;
                    if state.persistence.is_none() || state.local_play.is_none() {
                        return Err("Unsupported".into());
                    }
                    if state.authoring.running.is_some() {
                        return Err("Busy".into());
                    }
                    let next = state.authoring.next.checked_add(1).ok_or("IdExhausted")?;
                    let input_sha256 =
                        digest(&serde_json::to_vec(input).map_err(|_| "InvalidInput")?);
                    state.authoring.cancel_current();
                    let provider = provider_kind(state.local_play.as_ref().unwrap());
                    let id = format!("initial-{next}");
                    state.authoring.next = next;
                    state.authoring.job = Some(Job {
                        id: id.clone(),
                        input: input.clone(),
                        cancel: Cancellation::default(),
                        phase: "draft",
                        error: None,
                        generation: None,
                        reviewed: None,
                        created: None,
                    });
                    Ok(ok(
                        json!({"job":id,"input_sha256":input_sha256,"provider":provider}),
                    ))
                }
                HostCommand::AuthoringReview {
                    job,
                    input,
                    proposal,
                    title,
                } => {
                    if state.authoring.running.is_some() {
                        return Err("Busy".into());
                    }
                    let current = state
                        .authoring
                        .job
                        .as_mut()
                        .filter(|j| &j.id == job)
                        .ok_or("NotFound")?;
                    // Any submitted edit revokes the old review, including an invalid edit.
                    current.reviewed = None;
                    if current.cancel.is_cancelled() {
                        return Err("Cancelled".into());
                    }
                    if !matches!(current.phase, "ready" | "reviewed") {
                        return Err("Stale".into());
                    }
                    current.phase = "ready";
                    let generation = current.generation.clone().ok_or("Stale")?;
                    let origin = InitialWorldOriginV1 {
                        version: 1,
                        generation,
                        reviewed: input.clone(),
                        accepted: proposal.clone(),
                        title: title.clone(),
                        creator_kind: None,
                        creator_rules: None,
                    };
                    let hash = match core::origin_hash(&origin) {
                        Ok(hash) => hash,
                        Err(error) if error == "InvalidProposal" => {
                            // Preserve the legacy rejection and expose only actionable,
                            // text-free reasons from the validator for the edited proposal.
                            use core::InitialProposalFailureV1::{
                                CharacterSelfKnowledge, RouteReachability,
                            };
                            let problem = match core::validate_proposal_detailed(
                                &origin.reviewed,
                                &origin.accepted,
                            ) {
                                Err(RouteReachability) => Some("RouteReachability"),
                                Err(CharacterSelfKnowledge) => Some("CharacterSelfKnowledge"),
                                _ => None,
                            };
                            let mut reply = reject(error);
                            if let Some(problem) = problem {
                                reply["review_problem"] = json!(problem);
                            }
                            return Ok(reply);
                        }
                        Err(error) => return Err(error),
                    };
                    let reply = preview(job, &origin, &hash)?;
                    current.reviewed = Some((origin, hash));
                    current.phase = "reviewed";
                    Ok(ok(reply))
                }
                HostCommand::AuthoringManualReview {
                    input,
                    proposal,
                    title,
                    creator_kind,
                    creator_rules,
                } => {
                    if state.persistence.is_none() {
                        return Err("Unsupported".into());
                    }
                    if state.authoring.running.is_some() {
                        return Err("Busy".into());
                    }
                    let origin = InitialWorldOriginV1::manual(
                        input,
                        proposal,
                        title,
                        *creator_kind,
                        creator_rules.clone(),
                    )?;
                    let hash = core::origin_hash(&origin)?;
                    let next = state.authoring.next.checked_add(1).ok_or("IdExhausted")?;
                    let id = format!("initial-{next}");
                    let reply = preview(&id, &origin, &hash)?;
                    state.authoring.cancel_current();
                    state.authoring.next = next;
                    state.authoring.job = Some(Job {
                        id,
                        input: input.clone(),
                        cancel: Cancellation::default(),
                        phase: "reviewed",
                        error: None,
                        generation: None,
                        reviewed: Some((origin, hash)),
                        created: None,
                    });
                    Ok(ok(reply))
                }
                HostCommand::AuthoringCreate {
                    job,
                    review_sha256,
                    creation_id,
                } => {
                    if !crate::story_setup::valid_creation_id(creation_id)
                        || !hash_shape(review_sha256)
                    {
                        return Err("InvalidInput".into());
                    }
                    if let Some((created_id, created_hash)) = state
                        .authoring
                        .job
                        .as_ref()
                        .filter(|current| &current.id == job)
                        .and_then(|current| current.created.as_ref())
                    {
                        if created_id != creation_id || created_hash != review_sha256 {
                            return Err("Stale".into());
                        }
                    }
                    let port = state.persistence.as_mut().ok_or("Unsupported")?;
                    // A completed creation can be recovered without a generation job or model.
                    if let Some(engine) = port.lookup_original(creation_id, review_sha256)? {
                        let reply = attach_recovered(state, engine, creation_id, review_sha256)?;
                        // A lost acknowledgement may recover while this exact review is
                        // still live. Successful recovery consumes its create consent just
                        // like the insert path; an unrelated draft remains untouched.
                        if let Some(current) = state.authoring.job.as_mut().filter(|current| {
                            &current.id == job
                                && current.phase == "reviewed"
                                && current
                                    .reviewed
                                    .as_ref()
                                    .is_some_and(|(_, hash)| hash == review_sha256)
                        }) {
                            current.phase = "created";
                            current.created = Some((creation_id.clone(), review_sha256.clone()));
                        }
                        return Ok(reply);
                    }
                    if state.authoring.running.is_some() {
                        return Err("Busy".into());
                    }
                    let current = state
                        .authoring
                        .job
                        .as_ref()
                        .filter(|j| &j.id == job)
                        .ok_or("NotFound")?;
                    if current.cancel.is_cancelled() {
                        return Err("Cancelled".into());
                    }
                    if current.phase != "reviewed" {
                        return Err("Stale".into());
                    }
                    let (origin, expected) = current.reviewed.as_ref().ok_or("Stale")?;
                    if expected != review_sha256 || core::origin_hash(origin)? != *expected {
                        return Err("Stale".into());
                    }
                    let starter = crate::story_setup::prepare_original(origin, creation_id)?;
                    let reply = attach_named_starter(state, &starter).map_err(|reply| {
                        reply["error"].as_str().unwrap_or("Internal").to_owned()
                    })?;
                    // The Store commit won; a later cancellation cannot undo it.
                    if let Some(current) = state.authoring.job.as_mut() {
                        current.phase = "created";
                        current.created = Some((creation_id.clone(), review_sha256.clone()));
                    }
                    Ok(reply)
                }
                HostCommand::AuthoringCancel { job } => {
                    let current = state
                        .authoring
                        .job
                        .as_ref()
                        .filter(|j| &j.id == job)
                        .ok_or("NotFound")?;
                    let cancelled = current.phase != "created";
                    state.authoring.cancel_current();
                    Ok(ok(json!({"cancelled":cancelled})))
                }
                HostCommand::AuthoringStatus { job } => {
                    let current = state
                        .authoring
                        .job
                        .as_ref()
                        .filter(|j| &j.id == job)
                        .ok_or("NotFound")?;
                    Ok(ok(
                        json!({"job":job,"phase":current.phase,"error":current.error}),
                    ))
                }
                _ => Err("NotAuthoringCommand".into()),
            }
        })();
        match result {
            Err(error) if error == "NotAuthoringCommand" => None,
            Err(error) => Some(reject(error)),
            Ok(reply) => Some(reply),
        }
    }
}
