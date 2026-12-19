// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Explicit bounded selected-player maintenance on the existing archive worker.
//! Integration registers only `memory_maintenance_start`; status/cancel reuse archive IPC.
use crate::{archive::ArchiveBroker, lease::WindowLease, WorkspaceState};
use locallore::{
    contracts::Scope,
    host::{
        memory_maintenance::{
            ActorMemoryChoice, ActorMemoryTarget, MaintenanceAction, MaintenanceError,
            MAX_ACTOR_MEMORY_CHOICES,
        },
        Host,
    },
    memory_coverage::ACTOR_OBSERVATION_SUMMARY_VERSION,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;

const MAX_INTEGER: u64 = 9_007_199_254_740_991;
const MAX_REPLY: usize = 4096;

struct StartRequest {
    session: String,
    scope: Scope,
    expected_head: u64,
    action: MaintenanceAction,
    actor: Option<ActorMemoryTarget>,
    actor_selection: Option<ActorSelection>,
}

#[derive(Serialize)]
struct ActorSelection {
    binding: String,
    slot: usize,
}

#[derive(Serialize)]
struct ActorMenu {
    binding: String,
    choices: Vec<ActorMemoryChoice>,
}

fn identifier(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}
impl StartRequest {
    fn parse(value: Value) -> Result<Self, String> {
        let object = value.as_object().ok_or("InvalidInput")?;
        let expected_keys = if object.contains_key("actor_selection") {
            5
        } else {
            4
        };
        if object.len() != expected_keys
            || !["session", "scope", "expected_head", "action"]
                .iter()
                .all(|key| object.contains_key(*key))
        {
            return Err("InvalidInput".into());
        }
        let session = object["session"].as_str().ok_or("InvalidInput")?;
        let expected_head = object["expected_head"].as_u64().ok_or("InvalidInput")?;
        if !identifier(session, 128) || expected_head > MAX_INTEGER {
            return Err("InvalidInput".into());
        }
        let scope = object["scope"].as_object().ok_or("InvalidInput")?;
        if scope.len() != 2 || !scope.contains_key("story") || !scope.contains_key("branch") {
            return Err("InvalidInput".into());
        }
        let story = scope["story"].as_str().ok_or("InvalidInput")?;
        let branch = scope["branch"].as_str().ok_or("InvalidInput")?;
        if !identifier(story, 64) || !identifier(branch, 64) {
            return Err("InvalidInput".into());
        }
        let action = match object["action"].as_str() {
            Some("status") => MaintenanceAction::Status,
            Some("admit") => MaintenanceAction::Admit,
            Some("step") => MaintenanceAction::Step,
            Some("cancel") => MaintenanceAction::Cancel,
            Some("prune") => MaintenanceAction::Prune,
            _ => return Err("InvalidInput".into()),
        };
        let actor_selection = object
            .get("actor_selection")
            .map(|value| {
                let selection = value
                    .as_object()
                    .filter(|s| s.len() == 2)
                    .ok_or("InvalidInput")?;
                let binding = selection
                    .get("binding")
                    .and_then(Value::as_str)
                    .filter(|s| {
                        s.len() == 64
                            && s.bytes()
                                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    })
                    .ok_or("InvalidInput")?;
                let slot = selection
                    .get("slot")
                    .and_then(Value::as_u64)
                    .filter(|&slot| slot < MAX_ACTOR_MEMORY_CHOICES as u64)
                    .ok_or("InvalidInput")? as usize;
                Ok::<_, &str>(ActorSelection {
                    binding: binding.into(),
                    slot,
                })
            })
            .transpose()?;
        Ok(Self {
            session: session.into(),
            scope: Scope {
                story: story.into(),
                branch: branch.into(),
            },
            expected_head,
            action,
            actor: None,
            actor_selection,
        })
    }
}
// This binding identifies a snapshot, not an authorization token. All
// choices are recomputed behind the current native grant before dispatch.
fn actor_menu(host: &Host, root: &str, request: &StartRequest) -> Result<ActorMenu, String> {
    let choices = host
        .actor_memory_choices(&request.session, &request.scope, request.expected_head)
        .map_err(category)?;
    let canonical = serde_json::to_vec(&(
        root,
        &request.session,
        &request.scope,
        request.expected_head,
        ACTOR_OBSERVATION_SUMMARY_VERSION,
        &choices,
    ))
    .map_err(|_| "Internal")?;
    let binding = format!("{:x}", Sha256::digest(canonical));
    Ok(ActorMenu { binding, choices })
}

fn resolve_actor(host: &Host, root: &str, request: &mut StartRequest) -> Result<(), String> {
    let Some(selection) = &request.actor_selection else {
        return Ok(());
    };
    let menu = actor_menu(host, root, request)?;
    if menu.binding != selection.binding {
        return Err("Stale".into());
    }
    let choice = menu.choices.get(selection.slot).ok_or("Scope")?;
    request.actor = Some(ActorMemoryTarget {
        observer: choice.observer.clone(),
        summary_version: ACTOR_OBSERVATION_SUMMARY_VERSION,
    });
    Ok(())
}

fn category(error: MaintenanceError) -> String {
    match error {
        MaintenanceError::Closed => "Closed",
        MaintenanceError::Scope => "Scope",
        MaintenanceError::Stale => "Stale",
        MaintenanceError::Busy => "Busy",
        MaintenanceError::Unsupported => "Unsupported",
        MaintenanceError::Cancelled => "Cancelled",
        MaintenanceError::NotFound => "NotFound",
        MaintenanceError::TooLarge => "TooLarge",
        MaintenanceError::Integrity => "Integrity",
        MaintenanceError::Database => "Database",
        MaintenanceError::Full => "Full",
        MaintenanceError::Internal => "Internal",
    }
    .into()
}

// Same function used by native command and actual model-free adapter tests.
// Worker cancellation reads the existing owner AtomicBool without the Host lock.
fn start_owned(
    host: Arc<Host>,
    lease: Arc<WindowLease>,
    broker: Arc<ArchiveBroker>,
    epoch: u64,
    request: StartRequest,
) -> Result<Value, String> {
    if request.actor_selection.is_some() && request.actor.is_none() {
        return Err("Stale".into());
    }
    broker.start(lease, epoch, move |work| {
        work.phase("memory_maintenance")?;
        #[cfg(feature = "dev-harness")]
        if crate::memory_harness::active() {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while crate::memory_harness::HOLD.load(std::sync::atomic::Ordering::SeqCst) {
                work.check()?;
                if std::time::Instant::now() >= deadline {
                    return Err("Transport".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let maintenance = match &request.actor {
            Some(actor) => host.actor_memory_maintenance(
                &request.session,
                &request.scope,
                request.expected_head,
                request.action,
                actor,
                &|| work.cancelled(),
            ),
            None => host.memory_maintenance(
                &request.session,
                &request.scope,
                request.expected_head,
                request.action,
                &|| work.cancelled(),
            ),
        }
        .map_err(category)?;
        // Host returned a committed mutation or passive snapshot. A late cancel
        // does not relabel that success as rolled back; window retirement still
        // suppresses publication in the existing broker.
        let mut result = json!({
            "version":1,"kind":"memory_maintenance","session":request.session,
            "scope":request.scope,"expected_head":request.expected_head,
            "action":request.action,"maintenance":maintenance
        });
        if let Some(actor) = request.actor {
            // Native resolution is required before using this actor envelope.
            // The selected-player request and reply retain their own shape.
            result["kind"] = json!("actor_memory_maintenance");
            result["actor"] = json!(actor);
            if let Some(selection) = request.actor_selection {
                result["actor_selection"] = json!(selection);
            }
        }
        if serde_json::to_vec(&result).map_err(|_| "Internal")?.len() > MAX_REPLY {
            return Err("TooLarge".into());
        }
        Ok(result)
    })
}

#[tauri::command]
pub async fn memory_maintenance_start(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    broker: tauri::State<'_, Arc<ArchiveBroker>>,
    request: Value,
) -> Result<Value, String> {
    start_for_session(window.label(), &workspace, broker.inner(), request).await
}

pub(crate) async fn start_for_session(
    label: &str,
    workspace: &WorkspaceState,
    broker: &Arc<ArchiveBroker>,
    mut request: Value,
) -> Result<Value, String> {
    let read_actors = request["action"] == "actors";
    if read_actors {
        request["action"] = json!("status");
    }
    let mut request = StartRequest::parse(request)?;
    if read_actors && request.actor_selection.is_some() {
        return Err("InvalidInput".into());
    }
    let epoch = workspace
        .lease
        .capture(label)
        .map_err(str::to_owned)?;
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    let broker = broker.clone();
    let root = format!("{}_{epoch}", workspace.incarnation);
    tauri::async_runtime::spawn_blocking(move || {
        if read_actors {
            return lease.dispatch(epoch, || {
                let menu = actor_menu(&host, &root, &request)?;
                let result = json!({
                    "version":1,"kind":"memory_actors","root":root,"session":request.session,
                    "scope":request.scope,"expected_head":request.expected_head,
                    "summary_version":ACTOR_OBSERVATION_SUMMARY_VERSION,"menu":menu
                });
                if serde_json::to_vec(&result).map_err(|_| "Internal")?.len() > MAX_REPLY {
                    return Err("TooLarge".into());
                }
                Ok(result)
            });
        }
        if request.actor_selection.is_some() {
            lease.dispatch(epoch, || resolve_actor(&host, &root, &mut request))?;
        }
        #[cfg(feature = "dev-harness")]
        let lose_ack = crate::memory_harness::active()
            && crate::memory_harness::LOSE_ACK.swap(false, std::sync::atomic::Ordering::SeqCst);
        #[cfg(feature = "dev-harness")]
        let status_lease = lease.clone();
        let result = start_owned(host, lease, broker.clone(), epoch, request);
        #[cfg(feature = "dev-harness")]
        if lose_ack {
            let id = result
                .as_ref()
                .ok()
                .and_then(|value| value["operation_id"].as_u64())
                .ok_or("SyntheticStart")?;
            for _ in 0..1000 {
                let status = broker.status(&status_lease, epoch, id)?;
                if status["running"] == false {
                    if status["error"] != Value::Null {
                        return Err("SyntheticMemoryFailed".into());
                    }
                    return Err("Transport".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            return Err("SyntheticTimeout".into());
        }
        result
    })
    .await
    .map_err(|_| "Internal".to_owned())?
}

#[cfg(test)]
#[path = "memory_maintenance_command_tests.rs"]
mod tests;
