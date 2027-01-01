//! Local, process-owned player transport. It never starts Tauri or a WebView.
//! Commands use the native reader services and keep their normal lease checks.
use super::*;
use crate::profile_ownership::{is_link, ProfileOwnership};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufRead, Read, Write},
    path::{Component, Path, PathBuf},
    sync::Mutex,
};
use tokio::sync::Semaphore;

const MAX_LINE: usize = 32 * 1024 * 1024;
const MAX_PENDING: usize = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: String,
    cmd: String,
    #[serde(default)]
    args: Value,
}

fn field<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(args[key].clone()).map_err(|_| format!("Invalid argument: {key}"))
}

fn response(value: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|_| "SerializationFailed".to_owned())
}

fn player_assets() -> Result<Value, String> {
    use sha2::{Digest, Sha256};
    let context = packaged_context();
    let mut files = serde_json::Map::new();
    for name in ["app.js", "style.css"] {
        let contents = context
            .assets()
            .get(&name.into())
            .ok_or_else(|| format!("Embedded renderer file missing: {name}"))?;
        files.insert(
            name.to_owned(),
            serde_json::json!({
                "sha256": format!("{:x}", Sha256::digest(&contents)),
                "bytes": contents.len(),
            }),
        );
    }
    files.insert("saveDirectory".into(), json!(crate::save_generation::DIR));
    Ok(Value::Object(files))
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn has_link(path: &Path) -> Result<bool, String> {
    let m = fs::symlink_metadata(path).map_err(|_| "ProfileUnavailable".to_owned())?;
    Ok(is_link(&m))
}

pub(crate) fn shared_save(path: &Path) -> Result<bool, String> {
    let file = File::open(path).map_err(|_| "Cannot inspect agent save")?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // The owned file keeps its handle valid throughout this metadata query.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }
            .map_err(|_| "Cannot inspect agent save")?;
        Ok(info.nNumberOfLinks != 1)
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(file
            .metadata()
            .map_err(|_| "Cannot inspect agent save")?
            .nlink()
            != 1)
    }
}

fn open_profile(dir: &Path) -> Result<ProfileOwnership, String> {
    if !dir.is_absolute()
        || dir.components().any(|c| matches!(c, Component::ParentDir))
        || dir.parent().and_then(Path::file_name) != Some("agent-profiles".as_ref())
        || !dir
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(valid_name)
    {
        return Err("Expected an absolute agent-profiles/NAME directory".into());
    }
    for ancestor in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if ancestor.try_exists().map_err(|_| "ProfileUnavailable")? && has_link(ancestor)? {
            return Err("Agent profile paths cannot follow links".into());
        }
    }
    let owner = ProfileOwnership::acquire(dir).map_err(|error| match error.kind() {
        std::io::ErrorKind::WouldBlock => "Agent profile is already in use",
        std::io::ErrorKind::InvalidData => "Invalid profile lock",
        _ => "ProfileUnavailable",
    })?;
    for entry in fs::read_dir(dir).map_err(|_| "ProfileUnavailable")? {
        let path = entry.map_err(|_| "ProfileUnavailable")?.path();
        if has_link(&path)? {
            return Err("Agent profile contains a linked entry".into());
        }
        if path.is_file()
            && path
                .file_name()
                .and_then(|v| v.to_str())
                .is_some_and(|name| {
                    name.starts_with("stories-v1.sqlite")
                        || name.starts_with("player-preferences-v1.sqlite")
                })
            && shared_save(&path)?
        {
            return Err("Copy the save databases instead of hard-linking them".into());
        }
    }
    Ok(owner)
}

struct Session {
    workspace: WorkspaceState,
    evaluations: Arc<evaluation::EvaluationManager>,
    model: Arc<models::ModelManager>,
    permits: Arc<Semaphore>,
    archive: Arc<archive::ArchiveBroker>,
    captures: capture_exports::CaptureBroker,
    label: String,
    epoch: u64,
    generation: crate::save_generation::Status,
    profile: PathBuf,
    _profile_lock: ProfileOwnership,
}

impl Session {
    fn open(dir: &Path) -> Result<Self, String> {
        let lock = open_profile(dir)?;
        let (saves, generation) = crate::save_generation::open(dir, &lock)
            .map_err(|_| "LibraryUnavailable: keep the profile intact and check disk space and file access. If an older version closed unexpectedly, open it and quit normally before retrying.")?;
        let exe = std::env::current_exe().map_err(|_| "ExecutableUnavailable")?;
        let runtime = exe.parent().ok_or("ExecutableUnavailable")?.join("runtime");
        let workspace = WorkspaceState::new(saves.join("stories-v1.sqlite"))?;
        let epoch = workspace.lease.begin()?;
        workspace
            .close_gate
            .lock()
            .map_err(|_| "Closed")?
            .opened(epoch)?;
        Ok(Self {
            workspace,
            evaluations: Arc::new(evaluation::EvaluationManager::new(
                dir.join("evaluation-runs-v1"),
            )),
            model: Arc::new(models::ModelManager::desktop(
                dir.join("models"),
                runtime,
                saves.join(selected_story_preference::FILE_NAME),
            )),
            permits: Arc::new(Semaphore::new(4)),
            archive: Arc::default(),
            captures: Default::default(),
            label: format!("main-{epoch}"),
            epoch,
            profile: dir.to_owned(),
            generation,
            _profile_lock: lock,
        })
    }

    async fn call(&self, cmd: &str, args: &Value) -> Result<Value, String> {
        let w = &self.workspace;
        let l = self.label.as_str();
        let m = &self.model;
        let p = &self.permits;
        macro_rules! arg {
            ($key:literal) => {
                field(args, $key)?
            };
        }
        match cmd {
            "player_assets" => player_assets(),
            "save_generation_status" => response(self.generation),
            // The renderer clears stale previews on an observer change,
            // including when no private capture has been requested.
            "capture_revoke" => {
                capture_exports::revoke_for_session(l, w, &self.captures, arg!("token"))
            }
            "evaluation_catalog" | "evaluation_curated" => {
                let epoch = w.lease.capture(l).map_err(str::to_owned)?;
                let lease = w.lease.clone();
                let manager = self.evaluations.clone();
                let models = m.clone();
                let request: Option<(String, Value)> = if cmd == "evaluation_curated" {
                    Some((arg!("action"), arg!("query")))
                } else {
                    None
                };
                tauri::async_runtime::spawn_blocking(move || match request {
                    Some((action, query)) => {
                        evaluation_commands::curated(manager, lease, epoch, models, action, query)
                    }
                    None => manager.catalog(&lease, epoch),
                })
                .await
                .map_err(|_| "EvaluationInternal".to_owned())?
            }
            "memory_maintenance_start" => {
                crate::memory_maintenance_commands::start_for_session(
                    l,
                    w,
                    &self.archive,
                    arg!("request"),
                )
                .await
            }
            "author_context" => w.author_context_value(self.epoch).await,
            "author_prepare_start" => response(
                author_ipc::author_prepare_start_for_player(l, w, &self.archive, arg!("request"))
                    .await?,
            ),
            "author_commit_start" => response(
                author_ipc::author_commit_start_for_player(l, w, &self.archive, arg!("request"))
                    .await?,
            ),
            "author_lookup_start" => response(
                author_ipc::author_lookup_start_for_player(l, w, &self.archive, arg!("request"))
                    .await?,
            ),
            "author_preview_discard" => response(
                author_ipc::author_preview_discard_for_player(l, w, &self.archive, arg!("request"))
                    .await?,
            ),
            "host_call" => host_call_for_player(l, w, p, arg!("input")).await,
            "model_status" => model_commands::model_status_for_player(l, w, m, false).await,
            "model_load" => model_commands::model_load_for_player(l, w, m).await,
            "model_unload" => model_commands::model_unload_for_player(l, w, m).await,
            "model_cancel" => {
                model_commands::model_cancel_for_player(l, w, m, arg!("operationId")).await
            }
            "dialogue_model_catalog" => {
                model_commands::dialogue_model_catalog_for_player(l, w, m, false).await
            }
            "select_dialogue_model" => {
                model_commands::select_dialogue_model_for_player(l, w, m, arg!("modelId")).await
            }
            "set_context_window" => {
                model_commands::apply_dialogue_setup(
                    l,
                    w,
                    m,
                    models::SetupRequest::Context(arg!("mode"), arg!("tokens")),
                    None,
                )
                .await
            }
            "set_hardware_acceleration" => {
                model_commands::change_model(
                    l,
                    w,
                    m,
                    models::ModelLoad::SetAcceleration(arg!("mode")),
                )
                .await
            }
            "retry_hardware_acceleration" => {
                model_commands::change_model(l, w, m, models::ModelLoad::RetryAcceleration).await
            }
            "use_bundled_model" => {
                model_commands::change_model(l, w, m, models::ModelLoad::Bundled).await
            }
            "player_preferences" => response(
                player_preferences::player_preferences_for_player(
                    l,
                    w,
                    arg!("changes"),
                    arg!("seed"),
                    arg!("generation"),
                    arg!("versioned"),
                )
                .await?,
            ),
            "selected_story_preference" => response(
                selected_story_preference::selected_story_preference_for_player(
                    l,
                    w,
                    arg!("selection"),
                )
                .await?,
            ),
            "episode_recaps" => {
                response(episode_recaps::episode_recaps_for_player(l, w, arg!("heads")).await?)
            }
            "episode_ending" => {
                response(episode_recaps::episode_ending_for_player(l, w, arg!("head")).await?)
            }
            "portable_title_edition_key" => response(crate::portable_title::checked_edition_key(
                arg!("definition"),
            )?),
            "recover_creator_titles" => response(
                creator_recovery::recover_creator_titles_for_player(l, w, arg!("storyIds")).await?,
            ),
            "publish_creator_assignment" => response(
                creator_recovery::publish_creator_assignment_for_player(
                    l,
                    w,
                    arg!("scope"),
                    arg!("assignment"),
                )
                .await?,
            ),
            "creator_turn_interpret" => response(
                creator_voice::creator_turn_interpret_for_player(
                    creator_voice::VoiceRuntime {
                        label: l,
                        workspace: w,
                        permits: p,
                        model: m,
                    },
                    creator_voice::TurnBinding {
                        session: arg!("session"),
                        scope: arg!("scope"),
                        revision: arg!("revision"),
                    },
                    arg!("speaker"),
                    arg!("draft"),
                    arg!("listeners"),
                )
                .await?,
            ),
            "creator_turn_voice" => response(
                creator_voice::creator_turn_voice_for_player(
                    creator_voice::VoiceRuntime {
                        label: l,
                        workspace: w,
                        permits: p,
                        model: m,
                    },
                    creator_voice::TurnBinding {
                        session: arg!("session"),
                        scope: arg!("scope"),
                        revision: arg!("revision"),
                    },
                    arg!("turn"),
                    arg!("direction"),
                    arg!("brief"),
                )
                .await?,
            ),
            "creator_named_parties" => response(
                creator_voice::named_parties::creator_named_parties_for_player(
                    creator_voice::VoiceRuntime {
                        label: l,
                        workspace: w,
                        permits: p,
                        model: m,
                    },
                    creator_voice::TurnBinding {
                        session: arg!("session"),
                        scope: arg!("scope"),
                        revision: arg!("revision"),
                    },
                    arg!("speaker"),
                    arg!("listeners"),
                    arg!("people"),
                    arg!("draft"),
                )
                .await?,
            ),
            "fork_boundaries" => {
                fork_commands::fork_boundaries_for_player(l, w, arg!("input")).await
            }
            "fork_lookup" => fork_commands::fork_lookup_for_player(l, w, arg!("input")).await,
            "branch_retirement" => {
                crate::timeline_retirement::branch_retirement_for_player(l, w, arg!("request"))
                    .await
            }
            "fork_start" => {
                fork_commands::fork_start_for_player(
                    l,
                    w,
                    &self.archive,
                    arg!("session"),
                    arg!("input"),
                    arg!("consent"),
                    #[cfg(feature = "dev-harness")]
                    None,
                )
                .await
            }
            "portable_workshop_list"
            | "portable_title_select"
            | "portable_title_export"
            | "archive_catalog"
            | "archive_export_preview"
            | "archive_import_preview"
            | "archive_export"
            | "archive_import"
            | "archive_status"
            | "archive_cancel"
            | "archive_discard" => {
                crate::player_transfer::player_transfer(
                    cmd,
                    args,
                    &self.profile,
                    w,
                    self.epoch,
                    &self.archive,
                )
                .await
            }
            "memory_inspection" => {
                memory_inspection_commands::memory_inspection_for_player(
                    l,
                    w,
                    arg!("action"),
                    arg!("request"),
                )
                .await
            }
            _ => Err(format!("Unsupported agent command: {cmd}")),
        }
    }

    fn close(&self) {
        self.workspace.lease.invalidate(&self.label);
        self.captures.invalidate(self.epoch);
        self.evaluations.retire(self.epoch);
        self.evaluations.drain(self.epoch);
        let retired = self.model.retire();
        self.archive.retire(self.epoch);
        self.archive.drain(self.epoch);
        self.workspace.retire_author(self.epoch);
        self.workspace.timeline_retirement.revoke(self.epoch);
        let host = self.workspace.ready();
        self.model.close(host.as_deref(), retired);
        if let Some(host) = host {
            host.close_all();
        }
    }
}

fn reply(output: &Mutex<std::io::Stdout>, id: &str, result: Result<Value, String>) {
    let envelope = match result {
        Ok(value) => json!({"id":id,"value":value}),
        Err(error) => json!({"id":id,"error":error}),
    };
    if let Ok(mut writer) = output.lock() {
        let _ = writeln!(writer, "{envelope}");
        let _ = writer.flush();
    }
}

pub(crate) fn run(dir: PathBuf) -> Result<(), String> {
    let state = Arc::new(Session::open(&dir)?);
    let output = Arc::new(Mutex::new(std::io::stdout()));
    let mut input = std::io::stdin().lock();
    let mut jobs = Vec::new();
    let mut shutdown_id = None;
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        let size = input
            .by_ref()
            .take((MAX_LINE + 1) as u64)
            .read_until(b'\n', &mut buffer);
        match size {
            Ok(n) if n > 0 && n <= MAX_LINE => {}
            _ => break,
        }
        let request: Request = match serde_json::from_slice(&buffer) {
            Ok(r) => r,
            Err(_) => {
                reply(&output, "", Err("InvalidRequest".into()));
                continue;
            }
        };
        if request.id.is_empty() || request.id.len() > 80 {
            reply(&output, "", Err("InvalidRequestId".into()));
            continue;
        }
        if request.cmd == "shutdown" {
            shutdown_id = Some(request.id);
            break;
        }
        jobs.retain(|job: &std::thread::JoinHandle<()>| !job.is_finished());
        if jobs.len() >= MAX_PENDING {
            reply(&output, &request.id, Err("Busy".into()));
            continue;
        }
        let (session, writer) = (state.clone(), output.clone());
        jobs.push(std::thread::spawn(move || {
            let result = tauri::async_runtime::block_on(session.call(&request.cmd, &request.args));
            reply(&writer, &request.id, result);
        }));
    }
    for job in jobs {
        let _ = job.join();
    }
    state.close();
    if let Some(id) = shutdown_id {
        reply(&output, &id, Ok(json!(true)));
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod profile_ownership_oracle {
    use super::*;
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };

    const OWNED_CHILD: &str = "player_stdio::profile_ownership_oracle::owned_child";
    const PROFILE_ROOT: &str = "LOCALLORE_PROFILE_OWNERSHIP_ORACLE";
    const ACTION: &str = "LOCALLORE_PROFILE_OWNERSHIP_ACTION";

    fn child(dir: &Path, action: &str) {
        let result = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", OWNED_CHILD])
            .env(PROFILE_ROOT, dir)
            .env(ACTION, action)
            .stdin(Stdio::null())
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }

    fn call(session: &Session, command: Value) -> Value {
        let args = json!({"input":json!({"version":1,"command":command}).to_string()});
        let reply = tauri::async_runtime::block_on(session.call("host_call", &args)).unwrap();
        assert_eq!(reply["status"], "ok", "{reply}");
        reply
    }

    #[test]
    #[ignore = "used only by the isolated native ownership process control"]
    fn owned_child() {
        let dir = PathBuf::from(std::env::var_os(PROFILE_ROOT).unwrap());
        let physical = fs::canonicalize(&dir).unwrap();
        let root = physical.parent().unwrap();
        assert_eq!(root.file_name().unwrap(), "agent-profiles");
        let group = root.parent().unwrap();
        assert_eq!(
            group.parent().unwrap(),
            fs::canonicalize(std::env::temp_dir()).unwrap()
        );
        assert!(group
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap()
            .starts_with("locallore-profile-ownership-"));
        match std::env::var(ACTION).as_deref() {
            Ok("owned_stdio_refuses") => {
                assert_eq!(
                    Session::open(&physical).err().as_deref(),
                    Some("Agent profile is already in use")
                );
                assert!(!physical.join("stories-v1.sqlite").exists());
                assert!(!physical.join(selected_story_preference::FILE_NAME).exists());
            }
            Ok("desktop_gate_refuses") => {
                assert_eq!(
                    ProfileOwnership::acquire(&physical).err().unwrap().kind(),
                    std::io::ErrorKind::WouldBlock
                );
            }
            Ok("interrupted_owner") => {
                let _owner = Session::open(&physical).unwrap();
                std::process::exit(0);
            }
            _ => panic!("invalid isolated ownership action"),
        }
    }

    #[test]
    fn desktop_and_stdio_exclude_second_owner_before_open_and_recover_after_exit() {
        let group = std::env::temp_dir().join(format!(
            "locallore-profile-ownership-{}",
            crate::exports::identifier().unwrap()
        ));
        let profiles = group.join("agent-profiles");
        let selected = profiles.join("selected");
        let separate = profiles.join("separate");

        let desktop_owner = ProfileOwnership::acquire(&selected).unwrap();
        child(&selected, "owned_stdio_refuses");
        assert!(!selected.join("stories-v1.sqlite").exists());
        assert!(!selected.join(selected_story_preference::FILE_NAME).exists());

        let other = Session::open(&separate).unwrap();
        let scope = call(
            &other,
            json!({"op":"create","seed":locallore::lantern_adventure::SEED_ID}),
        )["data"]["scope"]
            .clone();
        other.close();
        drop(other);
        let other = Session::open(&separate).unwrap();
        assert_eq!(
            call(&other, json!({"op":"resume","scope":scope}))["data"]["scope"],
            scope
        );
        other.close();
        drop(other);

        drop(desktop_owner);
        let native_owner = Session::open(&selected).unwrap();
        let scope = call(
            &native_owner,
            json!({"op":"create","seed":locallore::lantern_adventure::SEED_ID}),
        )["data"]["scope"]
            .clone();
        child(&selected, "desktop_gate_refuses");
        native_owner.close();
        drop(native_owner);
        child(&selected, "interrupted_owner");

        let recovered = Session::open(&selected).unwrap();
        assert_eq!(
            call(&recovered, json!({"op":"resume","scope":scope}))["data"]["scope"],
            scope
        );
        recovered.close();
    }
}
