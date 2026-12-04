//! Desktop-only retirement of an inactive saved timeline after exact consent.
use crate::{exports, WorkspaceState};
use locallore::contracts::Scope;
use locallore_storage::{PreparedBranchDeletion, Store};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Mutex;

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Anchor {
    session: String,
    scope: Scope,
    revision: u64,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Target {
    scope: Scope,
    expected_revision: u64,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Preview {
        anchor: Anchor,
        target: Target,
    },
    Confirm {
        anchor: Anchor,
        target: Target,
        token: String,
        consent: bool,
    },
    Discard {
        token: String,
    },
}

struct Pending {
    epoch: u64,
    token: String,
    anchor: Anchor,
    target: Target,
    affected: Vec<String>,
    plan: PreparedBranchDeletion,
}

#[derive(Default)]
pub(crate) struct TimelineRetirement(Mutex<Option<Pending>>);

impl TimelineRetirement {
    pub(crate) fn revoke(&self, epoch: u64) {
        if let Ok(mut pending) = self.0.lock() {
            if pending.as_ref().is_some_and(|plan| plan.epoch == epoch) {
                *pending = None;
            }
        }
    }
}

fn matched_scope(anchor: &Anchor, target: &Target) -> Result<(), String> {
    if anchor.session.is_empty() || anchor.session.len() > 128 {
        return Err("Malformed".into());
    }
    if anchor.scope.story != target.scope.story || anchor.scope == target.scope {
        return Err("Scope".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn branch_retirement(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    request: Value,
) -> Result<Value, String> {
    branch_retirement_for_player(window.label(), workspace.inner(), request).await
}

pub(crate) async fn branch_retirement_for_player(
    label: &str,
    workspace: &WorkspaceState,
    request: Value,
) -> Result<Value, String> {
    let request: Request = serde_json::from_value(request).map_err(|_| "Malformed")?;
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    let owner = workspace.timeline_retirement.clone();
    let path = workspace.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        lease.dispatch(epoch, || {
            let cancelled = || !lease.valid(epoch);
            let mut pending = owner.0.lock().map_err(|_| "Closed")?;
            match request {
                Request::Preview { anchor, target } => {
                    matched_scope(&anchor, &target)?;
                    *pending = None;
                    let mut store = Store::open_read_only(&path).map_err(|e| e.to_string())?;
                    let plan = store
                        .prepare_branch_deletion(
                            &target.scope,
                            target.expected_revision,
                            &cancelled,
                        )
                        .map_err(|e| e.to_string())?;
                    let preview = plan.preview();
                    let affected = std::iter::once(preview.scope.branch.clone())
                        .chain(preview.removed_branches.iter().cloned())
                        .chain(preview.retained_heads.keys().cloned())
                        .collect::<Vec<_>>();
                    host.with_inactive_timelines(
                        &anchor.session,
                        &anchor.scope,
                        anchor.revision,
                        &affected,
                        || Ok(()),
                    )?;
                    let token = exports::identifier()?;
                    let reply = json!({"token":token,"preview":preview});
                    if cancelled() {
                        return Err("Closed".into());
                    }
                    *pending = Some(Pending {
                        epoch,
                        token,
                        anchor,
                        target,
                        affected,
                        plan,
                    });
                    Ok(reply)
                }
                Request::Confirm {
                    anchor,
                    target,
                    token,
                    consent,
                } => {
                    if !consent {
                        return Err("RetirementConsentRequired".into());
                    }
                    matched_scope(&anchor, &target)?;
                    if !pending.as_ref().is_some_and(|preview| {
                        preview.epoch == epoch
                            && preview.token == token
                            && preview.anchor == anchor
                            && preview.target == target
                    }) {
                        return Err("InvalidToken".into());
                    }
                    let Pending { affected, plan, .. } = pending.take().ok_or("InvalidToken")?;
                    host.with_inactive_timelines(
                        &anchor.session,
                        &anchor.scope,
                        anchor.revision,
                        &affected,
                        || {
                            if !path.is_file() {
                                return Err("Stale".into());
                            }
                            let mut store = Store::open(&path, None).map_err(|e| e.to_string())?;
                            let outcome = store
                                .delete_branch(plan, &cancelled)
                                .map_err(|e| e.to_string())?;
                            Ok(json!(outcome))
                        },
                    )
                }
                Request::Discard { token } => {
                    if pending
                        .as_ref()
                        .is_some_and(|plan| plan.epoch == epoch && plan.token == token)
                    {
                        *pending = None;
                    }
                    Ok(json!(null))
                }
            }
        })
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}
