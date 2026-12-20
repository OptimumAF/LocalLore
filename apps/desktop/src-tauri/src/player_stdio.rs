//! Local, process-owned player transport. It never starts Tauri or a WebView.
//! Commands use the native reader services and keep their normal lease checks.
use super::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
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
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        Ok(m.file_attributes() & 0x400 != 0)
    }
    #[cfg(not(windows))]
    Ok(m.file_type().is_symlink())
}

fn shared_save(path: &Path) -> Result<bool, String> {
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

fn open_profile(dir: &Path) -> Result<File, String> {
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
    fs::create_dir_all(dir).map_err(|_| "ProfileUnavailable")?;
    let lock_path = dir.join(".player-host.lock");
    if lock_path.exists() && has_link(&lock_path)? {
        return Err("Invalid profile lock".into());
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|_| "ProfileUnavailable")?;
    file.try_lock()
        .map_err(|_| "Agent profile is already in use".to_owned())?;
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
    Ok(file)
}

struct Session {
    _profile_lock: File,
    workspace: WorkspaceState,
    evaluations: Arc<evaluation::EvaluationManager>,
    model: Arc<models::ModelManager>,
    permits: Arc<Semaphore>,
    archive: Arc<archive::ArchiveBroker>,
    captures: capture_exports::CaptureBroker,
    label: String,
    epoch: u64,
}

impl Session {
    fn open(dir: &Path) -> Result<Self, String> {
        let lock = open_profile(dir)?;
        let exe = std::env::current_exe().map_err(|_| "ExecutableUnavailable")?;
        let runtime = exe.parent().ok_or("ExecutableUnavailable")?.join("runtime");
        let workspace = WorkspaceState::new(dir.join("stories-v1.sqlite"))?;
        let epoch = workspace.lease.begin()?;
        workspace
            .close_gate
            .lock()
            .map_err(|_| "Closed")?
            .opened(epoch)?;
        Ok(Self {
            _profile_lock: lock,
            workspace,
            evaluations: Arc::new(evaluation::EvaluationManager::new(dir.join("evaluation-runs-v1"))),
            model: Arc::new(models::ModelManager::desktop(
                dir.join("models"),
                runtime,
                dir.join(selected_story_preference::FILE_NAME),
            )),
            permits: Arc::new(Semaphore::new(4)),
            archive: Arc::default(),
            captures: Default::default(),
            label: format!("main-{epoch}"),
            epoch,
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
                    Some((action, query)) => evaluation_commands::curated(
                        manager, lease, epoch, models, action, query,
                    ),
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
                    l,
                    w,
                    p,
                    m,
                    arg!("session"),
                    arg!("scope"),
                    arg!("revision"),
                    arg!("speaker"),
                    arg!("draft"),
                    arg!("listeners"),
                )
                .await?,
            ),
            "creator_turn_voice" => response(
                creator_voice::creator_turn_voice_for_player(
                    l,
                    w,
                    p,
                    m,
                    arg!("session"),
                    arg!("scope"),
                    arg!("revision"),
                    arg!("turn"),
                    arg!("direction"),
                    arg!("brief"),
                )
                .await?,
            ),
            "creator_named_parties" => response(
                creator_voice::named_parties::creator_named_parties_for_player(
                    l,
                    w,
                    p,
                    m,
                    arg!("session"),
                    arg!("scope"),
                    arg!("revision"),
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
                    w.path.parent().ok_or("InvalidProfile")?,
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
