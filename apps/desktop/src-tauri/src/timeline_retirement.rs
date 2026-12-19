//! Desktop-only retirement of an inactive saved timeline after exact consent.
use crate::{exports, WorkspaceState};
use locallore::{contracts::Scope, host::Host, lantern_adventure};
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
    PreviewNativeTemplate {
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

fn preview_native_template(
    host: &Host,
    path: &std::path::Path,
    target: &Target,
    cancel: &dyn Fn() -> bool,
) -> Result<Value, String> {
    host.review_inactive_story(&target.scope.story, || {
        let scope = &target.scope;
        let prefix = format!("{}-", lantern_adventure::STORY_ID_PREFIX);
        let mut template = lantern_adventure::seed();
        if scope.branch != template.scope.branch
            || !scope.story.strip_prefix(&prefix).is_some_and(|suffix| {
                suffix.len() == 32
                    && suffix
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
            })
        {
            return Err("UnsupportedStoryKind".into());
        }
        template.scope.story = scope.story.clone();
        let mut store = Store::open_read_only(path).map_err(|error| error.to_string())?;
        let resumed = store.resume(scope).map_err(|error| error.to_string())?;
        if resumed.engine.seed() != &template {
            return Err("UnsupportedStoryKind".into());
        }
        let plan = store
            .prepare_story_deletion(scope, target.expected_revision, cancel)
            .map_err(|error| error.to_string())?;
        let preview = plan.preview();
        let preferences = crate::player_preferences::native_template_resources(path, &scope.story)?;
        if cancel() {
            return Err("Closed".into());
        }
        Ok(json!({
            "version": 1,
            "scope": scope,
            "revision": target.expected_revision,
            "branches": preview.branch_heads.len(),
            "committed_turns": preview.committed_turns,
            "noncommitted_turns": preview.noncommitted_turns,
            "derived_packets": preview.derived_packets,
            "preferences": preferences,
        }))
    })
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
    let host = if matches!(request, Request::PreviewNativeTemplate { .. }) {
        workspace.ready().ok_or("StorageUnavailable")?
    } else {
        workspace.get(epoch).await?
    };
    let lease = workspace.lease.clone();
    let owner = workspace.timeline_retirement.clone();
    let path = workspace.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        lease.dispatch(epoch, || {
            let cancelled = || !lease.valid(epoch);
            let mut pending = owner.0.lock().map_err(|_| "Closed")?;
            match request {
                Request::PreviewNativeTemplate { target } => {
                    preview_native_template(&host, &path, &target, &cancelled)
                }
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

#[cfg(test)]
mod native_template_preview_oracle {
    use super::*;
    use rusqlite::{params, Connection};
    use std::{fs, path::Path};

    fn host_call(host: &Host, command: Value) -> Value {
        let reply =
            host.call(&serde_json::to_vec(&json!({"version":1,"command":command})).unwrap());
        assert_eq!(reply["status"], "ok", "{reply}");
        reply["data"].clone()
    }

    fn preview(
        workspace: &WorkspaceState,
        label: &str,
        scope: &Scope,
        revision: u64,
    ) -> Result<Value, String> {
        tauri::async_runtime::block_on(branch_retirement_for_player(
            label,
            workspace,
            json!({"op":"preview_native_template","target":{"scope":scope,"expected_revision":revision}}),
        ))
    }

    fn open_template(host: &Host) -> (Scope, String) {
        let reply = host_call(
            host,
            json!({"op":"create","seed":lantern_adventure::SEED_ID}),
        );
        let scope = serde_json::from_value(reply["scope"].clone()).unwrap();
        (scope, reply["session"].as_str().unwrap().into())
    }

    fn preference_fixture(path: &Path, target: &Scope, other: &Scope) {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE player_preferences (preference_key TEXT PRIMARY KEY NOT NULL, value TEXT);
             CREATE TABLE selected_story (singleton INTEGER PRIMARY KEY, story TEXT NOT NULL, branch TEXT NOT NULL);",
        ).unwrap();
        let note = format!("locallore.reader-notes.v1.story:{}", target.story);
        let title_note = format!("locallore.reader-notes.v1.title:{}", target.story);
        let draft = format!(
            "locallore.reader.draft.v1:{}",
            json!([target.story, target.branch, "player"])
        );
        let target_key = json!([target.story, target.branch]).to_string();
        let other_key = json!([other.story, other.branch]).to_string();
        let recent = json!([
            format!("native:{target_key}"),
            format!("native:{other_key}"),
            "title:fixture"
        ])
        .to_string();
        let previews = json!([
            [target_key, {"place":"private place"}],
            [other_key, {"place":"another place"}],
        ])
        .to_string();
        let rows: [(&str, &str); 5] = [
            (&note, "private note"),
            (&draft, "private multiline draft"),
            (&title_note, "authored title's note"),
            ("locallore.recent-sessions.v1", &recent),
            ("locallore.session-previews.v1", &previews),
        ];
        for (key, value) in rows {
            conn.execute(
                "INSERT INTO player_preferences VALUES (?1, ?2)",
                params![key, value],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO selected_story VALUES (1, ?1, ?2)",
            params![target.story, target.branch],
        )
        .unwrap();
    }

    #[test]
    fn native_template_review_checks_identity_and_activity_without_creating_a_removal_token() {
        assert_eq!(
            Host::new(false).review_inactive_story("unauthorized", || Ok(())),
            Err("Forbidden".into()),
        );
        let root = std::env::temp_dir().join(format!(
            "locallore-native-template-review-{}",
            exports::identifier().unwrap()
        ));
        fs::create_dir(&root).unwrap();
        let canon = root.join("stories-v1.sqlite");
        let prefs = root.join(crate::selected_story_preference::FILE_NAME);
        let workspace = WorkspaceState::new(canon.clone()).unwrap();
        let epoch = workspace.lease.begin().unwrap();
        let label = format!("main-{epoch}");
        let absent = Scope {
            story: "not-open".into(),
            branch: "main".into(),
        };
        assert_eq!(
            preview(&workspace, &label, &absent, 0),
            Err("StorageUnavailable".into())
        );
        assert!(!canon.exists() && !prefs.exists());

        let host = tauri::async_runtime::block_on(workspace.get(epoch)).unwrap();
        let (target, active) = open_template(&host);
        let (other, anchor) = open_template(&host);
        assert_eq!(
            preview(&workspace, &label, &target, 0),
            Err("StoryActive".into())
        );
        host_call(&host, json!({"op":"close","session":active,"scope":target}));
        let without_sidecar = preview(&workspace, &label, &target, 0).unwrap();
        assert_eq!(
            without_sidecar["preferences"],
            json!({"direct":0,"recent_entries":0,"preview_entries":0,"selected":0})
        );
        assert!(!prefs.exists());

        preference_fixture(&prefs, &target, &other);
        let mut store = Store::open_application(&canon).unwrap();
        store
            .fork_branch(
                &locallore_storage::ForkRequest {
                    parent: other.clone(),
                    child_branch: "alternate".into(),
                    expected_parent_revision: 0,
                    at_revision: 0,
                },
                &|| false,
            )
            .unwrap();
        let mut lookalike = lantern_adventure::seed();
        lookalike.actors.get_mut("sable").unwrap().name = "Another Sable".into();
        let lookalike = store
            .create_workspace_with_prefix(
                lantern_adventure::TITLE,
                lookalike,
                lantern_adventure::STORY_ID_PREFIX,
            )
            .unwrap();
        drop(store);
        assert_eq!(
            preview(&workspace, &label, &lookalike, 0),
            Err("UnsupportedStoryKind".into())
        );

        let anchor_request = json!({"session":anchor,"scope":other,"revision":0});
        let branch_target =
            json!({"scope":{"story":other.story,"branch":"alternate"},"expected_revision":0});
        let branch_preview = tauri::async_runtime::block_on(branch_retirement_for_player(
            &label,
            &workspace,
            json!({"op":"preview","anchor":anchor_request,"target":branch_target}),
        ))
        .unwrap();
        let branch_token = branch_preview["token"].as_str().unwrap();
        let before = (fs::read(&canon).unwrap(), fs::read(&prefs).unwrap());
        let review = preview(&workspace, &label, &target, 0).unwrap();
        assert_eq!(
            review,
            json!({"version":1,"scope":target,"revision":0,"branches":1,"committed_turns":0,"noncommitted_turns":0,"derived_packets":0,
                "preferences":{"direct":2,"recent_entries":1,"preview_entries":1,"selected":1}})
        );
        assert_eq!(preview(&workspace, &label, &target, 1), Err("Stale".into()));
        assert_eq!(
            workspace
                .timeline_retirement
                .0
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .token,
            branch_token
        );
        assert_eq!(
            before,
            (fs::read(&canon).unwrap(), fs::read(&prefs).unwrap())
        );

        let connection = Connection::open(&prefs).unwrap();
        connection
            .execute(
                "INSERT INTO player_preferences VALUES (?1, 'archived private title')",
                [format!(
                    "locallore.creator.archived-title.v1:{}",
                    target.story
                )],
            )
            .unwrap();
        assert_eq!(
            preview(&workspace, &label, &target, 0),
            Err("UnsupportedStoryKind".into())
        );
        connection
            .execute(
                "DELETE FROM player_preferences WHERE preference_key = ?1",
                [format!(
                    "locallore.creator.archived-title.v1:{}",
                    target.story
                )],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO player_preferences VALUES (?1, 'private native marker')",
                [format!(
                    "{}{}",
                    locallore_storage::NATIVE_TEMPLATE_PENDING_PREFIX,
                    target.story
                )],
            )
            .unwrap();
        assert_eq!(
            preview(&workspace, &label, &target, 0),
            Err("StoryCleanupPending".into())
        );
    }
}
