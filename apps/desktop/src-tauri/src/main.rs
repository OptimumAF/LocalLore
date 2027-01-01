#![cfg_attr(
    all(windows, not(feature = "dev-harness")),
    windows_subsystem = "windows"
)]
use locallore::host::Host;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::Manager;
mod archive;
mod archive_commands;
#[cfg(feature = "dev-harness")]
mod archive_v3_harness;
mod author_commands;
#[cfg(feature = "dev-harness")]
mod author_harness;
mod author_ipc;
#[cfg(all(test, windows))]
mod author_ipc_review;
mod capture_exports;
mod close_gate;
mod comparison_commands;
mod comparison_native_commands;
#[cfg(feature = "dev-harness")]
mod comparison_reader_harness;
mod comparison_run_commands;
#[cfg(feature = "dev-harness")]
mod comparison_run_native_harness;
mod creator_portrait;
mod creator_recovery;
mod creator_voice;
mod episode_recaps;
mod evaluation;
mod evaluation_commands;
mod export_commands;
mod exports;
mod fork_commands;
mod generation_admission;
#[cfg(test)]
mod generation_admission_review;
mod lease;
mod memory_inspection_commands;
mod memory_maintenance_commands;
mod model_acceleration;
mod model_acquisition;
mod model_commands;
mod models;
mod player_preferences;
mod profile_ownership;
mod save_generation;
mod player_stdio;
mod player_transfer;
mod portable_title;
#[cfg(feature = "dev-harness")]
mod scene_harness;
#[cfg(feature = "dev-harness")]
mod scene_model_guard_harness;
mod selected_commands;
#[cfg(feature = "dev-harness")]
mod selected_harness;
mod selected_story_preference;
mod shutdown;
#[cfg(feature = "dev-harness")]
mod shutdown_harness;
mod timeline_retirement;
use lease::WindowLease;
#[cfg(feature = "dev-harness")]
mod domain2_fork_harness;
#[cfg(feature = "dev-harness")]
mod fork_harness;
#[cfg(feature = "dev-harness")]
mod harness;
#[cfg(feature = "dev-harness")]
mod memory_harness;
#[cfg(feature = "dev-harness")]
mod memory_inspection_harness;
#[cfg(feature = "dev-harness")]
mod test_bridge;
#[cfg(feature = "dev-harness")]
mod timeline_harness;
#[cfg(feature = "dev-harness")]
mod v2_inspection_paging_harness;
#[cfg(feature = "dev-harness")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(feature = "dev-harness")]
struct Reopen(AtomicBool);

struct WorkspaceState {
    close_gate: std::sync::Mutex<close_gate::CloseGate>,
    timeline_retirement: Arc<timeline_retirement::TimelineRetirement>,
    incarnation: String,
    path: std::path::PathBuf,
    lease: Arc<WindowLease>,
    host: tokio::sync::OnceCell<Arc<Host>>,
    preview_cleanup: Arc<std::sync::Mutex<Value>>,
    author: std::sync::Mutex<Option<author_ipc::AuthorOwner>>,
}
impl WorkspaceState {
    fn new(path: std::path::PathBuf) -> Result<Self, String> {
        if let Err(error) = player_preferences::recover_cold_story_cleanup(&path) {
            // Leave authoritative preferences and any ambiguous receipt intact.
            // One profile's cleanup error must not prevent opening Library.
            eprintln!("Native preference recovery held: {error}");
        }
        #[cfg(target_os = "linux")]
        let incarnation = {
            let mut bytes = [0; 16];
            getrandom::fill(&mut bytes).map_err(|_| "Io".to_owned())?;
            format!("{:032x}", u128::from_be_bytes(bytes))
        };
        #[cfg(not(target_os = "linux"))]
        let incarnation = exports::identifier()?;
        Ok(Self {
            close_gate: std::sync::Mutex::new(close_gate::CloseGate::default()),
            timeline_retirement: Arc::default(),
            incarnation,
            path,
            lease: Arc::new(WindowLease::default()),
            host: tokio::sync::OnceCell::new(),
            preview_cleanup: Arc::new(std::sync::Mutex::new(json!({"pending":true}))),
            author: std::sync::Mutex::new(None),
        })
    }

    async fn get(&self, epoch: u64) -> Result<Arc<Host>, String> {
        self.host
            .get_or_try_init(|| async {
                let path = self.path.clone();
                let lease = self.lease.clone();
                let cleanup = self.preview_cleanup.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    lease.dispatch(epoch, || {
                        #[cfg(feature = "dev-harness")]
                        if harness::active()
                            && std::env::var("LOCALLORE_TEST_MEMORY").as_deref() == Ok("1")
                        {
                            return Ok(Arc::new(Host::new(!harness::native_comparison_denied())));
                        }
                        let parent = path.parent().ok_or_else(|| "InvalidInput".to_owned())?;
                        std::fs::create_dir_all(parent).map_err(|_| "Io".to_owned())?;
                        let report = exports::reap_private_previews(
                            &parent.join("inspection-preview-cache"),
                        )
                        .unwrap_or_else(|error| json!({"unavailable":error}));
                        if let Ok(mut value) = cleanup.lock() {
                            *value = report;
                        }
                        let host = locallore_workspace::open(&path, true)?;
                        #[cfg(feature = "dev-harness")]
                        if scene_harness::requested() {
                            scene_harness::configure(&path, &host)?;
                        }
                        Ok(Arc::new(host))
                    })
                })
                .await
                .map_err(|_| "StorageUnavailable".to_owned())?
            })
            .await
            .cloned()
    }
    fn ready(&self) -> Option<Arc<Host>> {
        self.host.get().cloned()
    }
}
#[tauri::command]
async fn host_call(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    permits: tauri::State<'_, Arc<tokio::sync::Semaphore>>,
    input: String,
) -> Result<Value, String> {
    host_call_for_player(window.label(), workspace.inner(), permits.inner(), input).await
}

pub(crate) async fn host_call_for_player(
    label: &str,
    workspace: &WorkspaceState,
    permits: &Arc<tokio::sync::Semaphore>,
    input: String,
) -> Result<Value, String> {
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    if input.len() > locallore::host::MAX_INPUT {
        return Err("TooLarge".into());
    }
    let preparing = generation_admission::requires_generation_permit(&input);
    // Disk/replay/commit and generation all stay outside the UI event thread.
    // Only generation consumes the bounded permit; cancel/status can still run.
    let permit = if preparing {
        Some(
            permits
                .clone()
                .try_acquire_owned()
                .map_err(|_| "Busy".to_owned())?,
        )
    } else {
        None
    };
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        generation_admission::dispatch(&lease, epoch, preparing, || {
            Ok(host.call_for_player(input.as_bytes()))
        })
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}
fn allows_app_navigation(url: &tauri::Url) -> bool {
    url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(
            (url.scheme(), url.host_str()),
            ("http", Some("tauri.localhost")) | ("tauri", Some("localhost"))
        )
}

// A portable edition keeps its library, preferences, model and WebView together.
fn player_data_dir(
    app: &tauri::AppHandle,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let executable = std::env::current_exe()?;
    let folder = executable
        .parent()
        .ok_or_else(|| std::io::Error::other("Missing game folder"))?;
    let root = if folder.join("LocalLore.portable").try_exists()? {
        folder.join("Player Data")
    } else {
        app.path().app_local_data_dir()?
    };
    // Keep the original location for existing players. A named profile isolates
    // the entire catalog, including its WebView, drafts and model preferences.
    for arg in std::env::args_os() {
        let Some(name) = arg
            .to_str()
            .and_then(|s| s.strip_prefix("--player-profile="))
        else {
            continue;
        };
        if name.is_empty()
            || name.len() > 40
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Player profile names need 1â€“40 letters, digits, hyphens or underscores.",
            )
            .into());
        }
        return Ok(root
            .join("Profiles")
            .join(format!("player-{}", name.to_ascii_lowercase())));
    }
    Ok(root)
}

#[cfg(all(windows, not(feature = "dev-harness")))]
fn show_windows_reader_error(title: windows::core::PCWSTR, message: windows::core::PCWSTR) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    // No WebView is available to show this error.
    unsafe { MessageBoxW(None, message, title, MB_OK | MB_ICONERROR) };
}

fn build_window(app: &tauri::AppHandle, reopened: bool) -> Result<(), Box<dyn std::error::Error>> {
    let epoch = app
        .state::<WorkspaceState>()
        .lease
        .begin()
        .map_err(std::io::Error::other)?;
    let label = format!("main-{epoch}");
    app.state::<WorkspaceState>()
        .close_gate
        .lock()
        .map_err(|_| std::io::Error::other("Cleanup"))?
        .opened(epoch)
        .map_err(std::io::Error::other)?;
    let testing = cfg!(feature = "dev-harness")
        && std::env::var("LOCALLORE_D02_HARNESS").as_deref() == Ok("1");
    #[cfg(feature = "dev-harness")]
    let reviewing = comparison_run_native_harness::review_active();
    #[cfg(not(feature = "dev-harness"))]
    let reviewing = false;
    let script = if testing {
        format!(
            "window.__LOCALLORE_TEST__={{enabled:true,backend:'native',durable:{},failure:{},exporting:{},localplay:{},inspecting:{},debugging:{},liveNarrationDiagnostic:{},capturing:{},legacy:{},evaluating:{},curated:{},comparisonReading:{},selectedEvaluating:{},fullComparing:{},nativeFullComparing:{},sceneFullComparing:{},sceneModelGuard:{},nativeComparisonDenied:{},archiving:{},timelining:{},forking:{},maintaining:{},inspectingMemory:{},authoring:{},sceneCase:'{}',archiveStage:'{}',stage:'{}'}};",
            std::env::var("LOCALLORE_TEST_MEMORY").as_deref() != Ok("1"),
            std::env::var("LOCALLORE_TEST_STORAGE_FAILURE").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D03_HARNESS").as_deref() == Ok("1"),
              std::env::var("LOCALLORE_D04_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D05_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D06_HARNESS").as_deref() == Ok("1"),
            cfg!(feature = "dev-harness")
                && std::env::var("LOCALLORE_D06_LIVE_NARRATION_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D06_CAPTURE_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_M07_LEGACY_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D07_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D07_CURATED_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D07_COMPARISON_READER_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D07_SELECTED_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D07_FULL_COMPARISON_HARNESS").as_deref() == Ok("1"),
            {
                #[cfg(feature = "dev-harness")]
                { comparison_run_native_harness::active() }
                #[cfg(not(feature = "dev-harness"))]
                { false }
            },
            {
                #[cfg(feature = "dev-harness")]
                { comparison_run_native_harness::scene_active() }
                #[cfg(not(feature = "dev-harness"))]
                { false }
            },
            {
                #[cfg(feature = "dev-harness")]
                { comparison_run_native_harness::scene_active()
                    && std::env::var("LOCALLORE_D07_SCENE_MODEL_GUARD_HARNESS").as_deref() == Ok("1") }
                #[cfg(not(feature = "dev-harness"))]
                { false }
            },
            {
                #[cfg(feature = "dev-harness")]
                { harness::native_comparison_denied() }
                #[cfg(not(feature = "dev-harness"))]
                { false }
            },
            std::env::var("LOCALLORE_D08_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D08_TIMELINE_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_D08_FORK_HARNESS").as_deref() == Ok("1"),
            std::env::var("LOCALLORE_M07_MEMORY_HARNESS").as_deref() == Ok("1"),
            {
                #[cfg(feature = "dev-harness")]
                { memory_inspection_harness::active() }
                #[cfg(not(feature = "dev-harness"))]
                { false }
            },
            std::env::var("LOCALLORE_M08_AUTHOR_HARNESS").as_deref() == Ok("1"),
            match std::env::var("LOCALLORE_D04_SCENE_HARNESS").as_deref() {
                Ok("literal")=>"literal", Ok("memory")=>"memory", _=>""
            },
            match std::env::var("LOCALLORE_D08_STAGE").as_deref(){
                Ok("import")=>"import",Ok("uncertain")=>"uncertain",Ok("retire")=>"retire",Ok("restarted")=>"restarted",
                Ok("v3-source")=>"v3-source",Ok("v3-import")=>"v3-import",Ok("v3-restarted")=>"v3-restarted",Ok("v3-uncertain")=>"v3-uncertain",Ok("v3-continued")=>"v3-continued",Ok("v3-continued-restarted")=>"v3-continued-restarted",_=>"source"
            },
            if reopened {
                "reopened"
            } else if reviewing {
                "review"
            } else if std::env::var("LOCALLORE_TEST_RESTART").as_deref() == Ok("1") {
                "restart"
            } else {
                "initial"
            }
        )
    } else {
        "window.__LOCALLORE_TEST__=undefined;".into()
    };
    #[cfg(feature = "dev-harness")]
    let script = if domain2_fork_harness::active() {
        format!("{script}window.__LOCALLORE_TEST__.domain2Fork=true;")
    } else {
        script
    };
    #[cfg(feature = "dev-harness")]
    let script = if v2_inspection_paging_harness::active() {
        format!(
            "{script}window.__LOCALLORE_TEST__.{}=true;",
            if std::env::var("LOCALLORE_D08_TIMELINE_BROWSER_HARNESS").as_deref() == Ok("1") {
                "timelineBrowser"
            } else {
                "inspectorPaging"
            }
        )
    } else {
        script
    };
    let episode = std::env::args_os().find_map(|arg| {
        let (story, branch) = arg
            .to_str()?
            .strip_prefix("--continue-episode=")?
            .split_once('/')?;
        let valid = |id: &str| {
            !id.is_empty()
                && id.len() <= 128
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        (valid(story) && valid(branch)).then(|| format!("{story}/{branch}"))
    });
    let script = match episode {
        Some(target) if !testing => format!(
            "{script}window.__LOCALLORE_CONTINUE__={};",
            serde_json::json!(target)
        ),
        _ => script,
    };
    let builder =
        tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App("index.html".into()));
    // Use the existing Tauri profile location to retain any legacy WebView storage.
    #[cfg(windows)]
    let builder = builder.data_directory(player_data_dir(app)?);
    #[cfg(feature = "dev-harness")]
    let builder = if testing {
        let path = std::path::PathBuf::from(
            std::env::var_os("LOCALLORE_TEST_WORKSPACE").unwrap_or_default(),
        );
        let profile = if v2_inspection_paging_harness::active() || domain2_fork_harness::active() {
            v2_inspection_paging_harness::webview_profile(&path).map_err(std::io::Error::other)?
        } else if comparison_run_native_harness::review_active() {
            comparison_run_native_harness::review_webview_profile(&path)
                .map_err(std::io::Error::other)?
        } else {
            path.parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join("webview-profile")
        };
        builder.data_directory(profile)
    } else {
        builder
    };
    // Position the hidden window before showing it when a player shares a desktop.
    let secondary = !testing && std::env::args_os().any(|arg| arg == "--secondary-display");
    let window = builder
        .title("LocalLore")
        .inner_size(1280.0, 900.0)
        .min_inner_size(360.0, 480.0)
        // The native close control must appear only after Tauri has attached its listeners.
        .visible(false)
        .focused(false)
        .on_navigation(allows_app_navigation)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .initialization_script(script)
        .build();
    #[cfg(all(windows, not(feature = "dev-harness")))]
    if !reopened && matches!(&window, Err(tauri::Error::Runtime(_))) {
        use windows::core::w;

        show_windows_reader_error(
            w!("LocalLore could not open the reader"),
            w!("Microsoft Edge WebView2 was detected, but the LocalLore reader could not open.\n\nFor a portable copy, extract the whole ZIP to a new, shorter, writable folder. Keep your original folder. To bring your saves along, quit LocalLore and copy the entire Player Data folder beside the new executable before opening it.\n\nIf you installed through Steam, verify the installed files. Open Quick start.md in the install folder for more help."),
        );
    }
    let window = window?;
    if secondary {
        let primary = app
            .primary_monitor()?
            .ok_or_else(|| std::io::Error::other("No primary display"))?;
        let monitor = app
            .available_monitors()?
            .into_iter()
            .find(|m| m.position() != primary.position())
            .ok_or_else(|| std::io::Error::other("No secondary display"))?;
        let origin = monitor.position();
        let area = monitor.size();
        window.set_size(tauri::PhysicalSize::new(
            area.width.saturating_sub(80).min(1280),
            area.height.saturating_sub(110).min(900),
        ))?;
        window.set_position(tauri::PhysicalPosition::new(origin.x + 24, origin.y + 40))?;
    }
    if !testing {
        window.show()?;
    }
    #[cfg(feature = "dev-harness")]
    shutdown_harness::phase("window_created", epoch);
    Ok(())
}
#[cfg(feature = "dev-harness")]
#[tauri::command]
async fn harness_stats(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
) -> Result<Value, &'static str> {
    if !harness::active() || !window.label().starts_with("main-") {
        return Err("Forbidden");
    }
    let epoch = workspace.lease.capture(window.label())?;
    let (sessions, workers) = workspace
        .get(epoch)
        .await
        .map_err(|_| "StorageUnavailable")?
        .live_counts();
    Ok(serde_json::json!({"sessions":sessions,"workers":workers}))
}
#[cfg(feature = "dev-harness")]
#[tauri::command]
fn harness_oracle(window: tauri::WebviewWindow, receipts: Value) -> Result<Value, &'static str> {
    if !harness::active() || !window.label().starts_with("main-") {
        return Err("Forbidden");
    }
    Ok(test_bridge::oracle(&receipts))
}
#[cfg(feature = "dev-harness")]
#[tauri::command]
fn harness_reopen(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, Reopen>,
) -> Result<(), &'static str> {
    if !harness::active()
        || !window.label().starts_with("main-")
        || state.0.swap(true, Ordering::SeqCst)
    {
        return Err("Forbidden");
    }
    let old_label = window.label().to_owned();
    window.destroy().map_err(|_| "CloseFailed")?;
    tauri::async_runtime::spawn(async move {
        for _ in 0..40 {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            if app.get_webview_window(&old_label).is_none()
                && app.state::<WorkspaceState>().lease.can_open()
                && app
                    .state::<WorkspaceState>()
                    .ready()
                    .is_none_or(|h| h.live_counts() == (0, 0))
            {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if build_window(&handle, true).is_err() {
                        handle.exit(1);
                    }
                });
                return;
            }
        }
        app.exit(1);
    });
    Ok(())
}
fn packaged_context() -> tauri::Context<tauri::Wry> {
    #[cfg(feature = "dev-harness")]
    {
        include!(concat!(env!("OUT_DIR"), "/harness-context.rs"))
    }
    #[cfg(not(feature = "dev-harness"))]
    {
        tauri::generate_context!()
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg == "--player-stdio") {
        if args.len() != 2 || args[0] != "--player-stdio" {
            eprintln!("Expected --player-stdio <absolute agent-profiles/NAME>");
            std::process::exit(2);
        }
        if let Err(error) = player_stdio::run(std::path::PathBuf::from(&args[1])) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }

    // Refuse mixed/invalid paging requests before any Host/model/fixture setup.
    #[cfg(feature = "dev-harness")]
    if v2_inspection_paging_harness::requested() {
        if let Err(error) = v2_inspection_paging_harness::prepare() {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
    // Refuse malformed retained-review requests before any workspace/model setup.
    #[cfg(feature = "dev-harness")]
    if comparison_run_native_harness::review_requested() {
        let valid = comparison_run_native_harness::review_active()
            && std::env::var_os("LOCALLORE_TEST_WORKSPACE").is_some_and(|path| {
                comparison_run_native_harness::review_webview_profile(&std::path::PathBuf::from(
                    path,
                ))
                .is_ok()
            });
        if !valid {
            eprintln!("ForbiddenRetainedReviewConfiguration");
            std::process::exit(2);
        }
    }
    #[cfg(feature = "dev-harness")]
    if std::env::args().any(|a| a == "--host-stdio") {
        test_bridge::run();
        return;
    }

    #[cfg(all(windows, not(feature = "dev-harness")))]
    if tauri::webview_version().is_err() {
        use windows::core::w;

        show_windows_reader_error(
            w!("LocalLore needs WebView2"),
            w!("LocalLore could not start its Windows reader.\n\nInstall or repair Microsoft Edge WebView2 Evergreen Runtime (x64), then try again.\n\nOpen Quick start.md in the LocalLore install folder for the Microsoft download link. In Steam, use Library > LocalLore > Properties > Installed Files > Browse."),
        );
        std::process::exit(1);
    }

    let builder = tauri::Builder::default()
        .manage(Arc::new(capture_exports::CaptureBroker::default()))
        .manage(Arc::new(archive::ArchiveBroker::default()))
        .manage(Arc::new(tokio::sync::Semaphore::new(4)))
        .manage(Arc::new(exports::ExportBroker::default()));
    #[cfg(feature = "dev-harness")]
    let builder = builder
        .manage(capture_exports::TestCaptureState::default())
        .manage(Reopen(AtomicBool::new(false)))
        .manage(export_commands::TestExportState::default())
        .manage(archive_commands::TestArchiveState::default())
        .manage(Arc::new(fork_harness::ForkHarnessState::default()))
        .manage(model_commands::TestModelState::default())
        .invoke_handler(tauri::generate_handler![
            capture_exports::harness_capture_case,
            capture_exports::capture_preview,
            capture_exports::capture_save,
            capture_exports::capture_revoke,
            host_call,
            selected_story_preference::selected_story_preference,
            player_preferences::player_preferences,
            save_generation::save_generation_status,
            creator_recovery::recover_creator_titles,
            creator_recovery::publish_creator_assignment,
            episode_recaps::episode_recaps,
            episode_recaps::episode_ending,
            shutdown::application_close,
            archive_commands::archive_catalog,
            author_ipc::author_prepare_start,
            author_ipc::author_context,
            author_ipc::author_commit_start,
            author_ipc::author_lookup_start,
            author_ipc::author_preview_discard,
            timeline_retirement::branch_retirement,
            fork_commands::fork_start,
            fork_commands::fork_lookup,
            fork_commands::fork_boundaries,
            fork_harness::harness_fork_case,
            memory_harness::harness_memory_case,
            author_harness::harness_author_case,
            scene_harness::harness_scene_oracle,
            v2_inspection_paging_harness::harness_v2_inspection_paging,
            memory_maintenance_commands::memory_maintenance_start,
            memory_inspection_commands::memory_inspection,
            archive_commands::archive_export_preview,
            archive_commands::archive_import_preview,
            archive_commands::archive_export,
            archive_commands::archive_import,
            archive_commands::archive_status,
            archive_commands::archive_cancel,
            archive_commands::archive_discard,
            archive_commands::harness_archive_case,
            archive_v3_harness::harness_archive_v3_fixture,
            evaluation_commands::evaluation_catalog,
            evaluation_commands::evaluation_curated,
            comparison_commands::evaluation_comparison,
            comparison_run_commands::evaluation_comparison_run,
            comparison_native_commands::evaluation_comparison_native,
            selected_commands::evaluation_selected,
            selected_harness::harness_selected_case,
            comparison_run_native_harness::harness_native_comparison_case,
            scene_model_guard_harness::harness_scene_model_guards,
            comparison_reader_harness::harness_comparison_reader_case,
            evaluation_commands::evaluation_start,
            evaluation_commands::evaluation_open,
            evaluation_commands::evaluation_status,
            evaluation_commands::evaluation_read,
            evaluation_commands::evaluation_cancel,
            evaluation_commands::evaluation_resume,
            evaluation_commands::evaluation_rerun,
            model_commands::harness_model_case,
            model_commands::model_status,
            model_commands::model_import,
            creator_portrait::creator_portrait_pick,
            creator_voice::creator_turn_voice,
            creator_voice::creator_turn_interpret,
            creator_voice::named_parties::creator_named_parties,
            portable_title::portable_workshop_list,
            portable_title::portable_title_select,
            portable_title::portable_title_export,
            portable_title::portable_title_edition_key,
            model_commands::model_load,
            model_commands::set_hardware_acceleration,
            model_commands::retry_hardware_acceleration,
            model_commands::use_bundled_model,
            model_commands::dialogue_model_catalog,
            model_commands::install_dialogue_model,
            model_commands::import_dialogue_model,
            model_commands::select_dialogue_model,
            model_commands::remove_dialogue_model,
            model_commands::set_context_window,
            model_commands::model_unload,
            model_commands::model_cancel,
            export_commands::inspection_preview,
            export_commands::inspection_database_preview,
            export_commands::inspection_save,
            export_commands::inspection_cancel,
            export_commands::inspection_open,
            export_commands::inspection_storage,
            export_commands::inspection_load,
            export_commands::harness_export_case,
            evaluation_commands::harness_evaluation_case,
            harness::harness_checkpoint,
            harness::harness_viewport,
            harness::harness_finish,
            harness_stats,
            harness_oracle,
            harness_reopen
        ]);
    #[cfg(not(feature = "dev-harness"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        capture_exports::capture_preview,
        capture_exports::capture_save,
        capture_exports::capture_revoke,
        host_call,
        selected_story_preference::selected_story_preference,
        player_preferences::player_preferences,
        save_generation::save_generation_status,
        creator_recovery::recover_creator_titles,
        creator_recovery::publish_creator_assignment,
        episode_recaps::episode_recaps,
        episode_recaps::episode_ending,
        shutdown::application_close,
        archive_commands::archive_catalog,
        author_ipc::author_prepare_start,
        author_ipc::author_context,
        author_ipc::author_commit_start,
        author_ipc::author_lookup_start,
        author_ipc::author_preview_discard,
        timeline_retirement::branch_retirement,
        fork_commands::fork_start,
        fork_commands::fork_lookup,
        fork_commands::fork_boundaries,
        memory_maintenance_commands::memory_maintenance_start,
        memory_inspection_commands::memory_inspection,
        archive_commands::archive_export_preview,
        archive_commands::archive_import_preview,
        archive_commands::archive_export,
        archive_commands::archive_import,
        archive_commands::archive_status,
        archive_commands::archive_cancel,
        archive_commands::archive_discard,
        evaluation_commands::evaluation_catalog,
        evaluation_commands::evaluation_curated,
        comparison_commands::evaluation_comparison,
        comparison_run_commands::evaluation_comparison_run,
        comparison_native_commands::evaluation_comparison_native,
        selected_commands::evaluation_selected,
        evaluation_commands::evaluation_start,
        evaluation_commands::evaluation_open,
        evaluation_commands::evaluation_status,
        evaluation_commands::evaluation_read,
        evaluation_commands::evaluation_cancel,
        evaluation_commands::evaluation_resume,
        evaluation_commands::evaluation_rerun,
        model_commands::model_status,
        model_commands::model_import,
        creator_portrait::creator_portrait_pick,
        creator_voice::creator_turn_voice,
        creator_voice::creator_turn_interpret,
        creator_voice::named_parties::creator_named_parties,
        portable_title::portable_workshop_list,
        portable_title::portable_title_select,
        portable_title::portable_title_export,
        portable_title::portable_title_edition_key,
        model_commands::model_load,
        model_commands::set_hardware_acceleration,
        model_commands::retry_hardware_acceleration,
        model_commands::use_bundled_model,
        model_commands::dialogue_model_catalog,
        model_commands::install_dialogue_model,
        model_commands::import_dialogue_model,
        model_commands::select_dialogue_model,
        model_commands::remove_dialogue_model,
        model_commands::set_context_window,
        model_commands::model_unload,
        model_commands::model_cancel,
        export_commands::inspection_preview,
        export_commands::inspection_database_preview,
        export_commands::inspection_save,
        export_commands::inspection_cancel,
        export_commands::inspection_open,
        export_commands::inspection_storage,
        export_commands::inspection_load
    ]);
    builder
        .setup(|app| {
            #[cfg(feature = "dev-harness")]
            app.manage(Arc::new(
                comparison_reader_harness::ComparisonReaderHarness::default(),
            ));
            #[cfg(feature = "dev-harness")]
            app.manage(Arc::new(selected_harness::SelectedHarness::default()));
            #[cfg(feature = "dev-harness")]
            app.manage(Arc::new(
                comparison_run_native_harness::NativeComparisonHarness::default(),
            ));
            let path = match player_data_dir(app.handle()) {
                Ok(root) => root.join("stories-v1.sqlite"),
                Err(error) => {
                    #[cfg(all(windows, not(feature = "dev-harness")))]
                    {
                        eprintln!("LocalLore could not locate the player profile: {error}");
                        let invalid = error.downcast_ref::<std::io::Error>()
                            .is_some_and(|e| e.kind() == std::io::ErrorKind::InvalidInput);
                        show_windows_reader_error(
                            windows::core::w!("LocalLore could not find the player profile"),
                            if invalid {
                                windows::core::w!("Check the --player-profile launch option. Use the original profile name with 1 to 40 English letters, digits, hyphens or underscores. A different name opens a different Library.")
                            } else {
                                windows::core::w!("Check that the game and user folders are accessible. Keep the original files in place and see Quick start.md in the install folder for help.")
                            },
                        );
                        app.handle().exit(1);
                        return Ok(());
                    }
                    #[cfg(any(not(windows), feature = "dev-harness"))]
                    return Err(error.into());
                }
            };
            #[cfg(feature = "dev-harness")]
            let path = if harness::active() {
                std::path::PathBuf::from(
                    std::env::var_os("LOCALLORE_TEST_WORKSPACE")
                        .ok_or_else(|| std::io::Error::other("TestWorkspaceMissing"))?,
                )
            } else {
                path
            };
            let profile = path.parent().ok_or_else(|| std::io::Error::other("InvalidInput"))?;
            let ownership = match profile_ownership::ProfileOwnership::acquire(profile) {
                Ok(ownership) => ownership,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    eprintln!("This LocalLore profile is already open. Return to its window or open a different profile.");
                    #[cfg(all(windows, not(feature = "dev-harness")))]
                    show_windows_reader_error(
                        windows::core::w!("LocalLore is already using this profile"),
                        windows::core::w!("Return to the open game. If you just closed it, wait a moment for saving to finish, then try again.\n\nKeep the lock and save files in place."),
                    );
                    app.handle().exit(0);
                    return Ok(());
                }
                Err(error) => {
                    #[cfg(all(windows, not(feature = "dev-harness")))]
                    {
                        eprintln!("LocalLore could not secure the save folder: {error}");
                        show_windows_reader_error(
                            windows::core::w!("LocalLore could not open the save folder"),
                            windows::core::w!("Check that you have free disk space and can write to the save folder, then try again.\n\nKeep the lock and save files in place. If this continues, see Quick start.md in the install folder for help."),
                        );
                        app.handle().exit(1);
                        return Ok(());
                    }
                    #[cfg(any(not(windows), feature = "dev-harness"))]
                    return Err(error.into());
                }
            };
            // A dev fixture names its database explicitly. Product entry points
            // always fork the Library under the shared, profile-wide lock.
            #[cfg(feature = "dev-harness")]
            let fixture = harness::active();
            #[cfg(not(feature = "dev-harness"))]
            let fixture = false;
            let (saves, generation) = if fixture {
                (profile.to_owned(), save_generation::Status::default())
            } else {
                match save_generation::open(profile, &ownership) {
                    Ok(result) => result,
                    Err(error) => {
                        #[cfg(all(windows, not(feature = "dev-harness")))]
                        {
                            eprintln!("LocalLore could not prepare the Library: {error}");
                            show_windows_reader_error(
                                windows::core::w!("LocalLore could not open your Library"),
                                windows::core::w!("Keep the entire profile folder intact. Check free space and file access. Before switching versions, back up the whole folder. If the first copy failed after a crash, use only the version that last saved the original library to reopen it and quit normally. For help, see Quick start.md in the install folder."),
                            );
                            app.handle().exit(1);
                            return Ok(());
                        }
                        #[cfg(any(not(windows), feature = "dev-harness"))]
                        return Err(error.into());
                    }
                }
            };
            app.manage(generation);
            app.manage(ownership);
            #[cfg(feature = "dev-harness")]
            if harness::active()
                && std::env::var("LOCALLORE_D08_TIMELINE_HARNESS").as_deref() == Ok("1")
                && std::env::var("LOCALLORE_TEST_RESTART").as_deref() != Ok("1")
            {
                timeline_harness::seed(&path).map_err(std::io::Error::other)?;
            }
            #[cfg(feature = "dev-harness")]
            if harness::active()
                && std::env::var("LOCALLORE_D08_FORK_HARNESS").as_deref() == Ok("1")
                && std::env::var("LOCALLORE_TEST_RESTART").as_deref() != Ok("1")
            {
                fork_harness::seed(&path).map_err(std::io::Error::other)?;
            }
            #[cfg(feature = "dev-harness")]
            if memory_harness::active()
                && std::env::var("LOCALLORE_TEST_RESTART").as_deref() != Ok("1")
            {
                memory_harness::seed(&path).map_err(std::io::Error::other)?;
            }
            #[cfg(feature = "dev-harness")]
            if author_harness::active()
                && std::env::var("LOCALLORE_TEST_RESTART").as_deref() != Ok("1")
            {
                author_harness::seed(&path).map_err(std::io::Error::other)?;
            }
            #[cfg(feature = "dev-harness")]
            if scene_harness::requested()
                && std::env::var("LOCALLORE_TEST_RESTART").as_deref() != Ok("1")
            {
                scene_harness::seed(&path).map_err(std::io::Error::other)?;
            }
            let model_root = path
                .parent()
                .ok_or_else(|| std::io::Error::other("InvalidInput"))?
                .join("models");
            #[cfg(feature = "dev-harness")]
            let model_root = if harness::active()
                && std::env::var("LOCALLORE_D04_HARNESS").as_deref() == Ok("1")
            {
                std::env::var_os("LOCALLORE_D04_MODEL_ROOT")
                    .map(std::path::PathBuf::from)
                    .unwrap_or(model_root)
            } else {
                model_root
            };
            #[cfg(feature = "dev-harness")]
            let model_root = if comparison_run_native_harness::active() {
                comparison_run_native_harness::model_root(&path).map_err(std::io::Error::other)?
            } else {
                model_root
            };
            let path = if fixture { path.clone() } else { saves.join("stories-v1.sqlite") };
            app.manage(Arc::new(models::ModelManager::desktop(
                model_root,
                app.path().resource_dir()?.join("runtime"),
                path.with_file_name(selected_story_preference::FILE_NAME),
            )));
            app.manage(Arc::new(evaluation::EvaluationManager::new(
                profile.join("evaluation-runs-v1"),
            )));
            app.manage(WorkspaceState::new(path).map_err(std::io::Error::other)?);
            #[cfg(feature = "dev-harness")]
            if harness::active() {
                app.manage(harness::HarnessState::from_env().map_err(std::io::Error::other)?);
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(
                        if comparison_run_native_harness::active() {
                            2100
                        } else if std::env::var("LOCALLORE_D04_HARNESS").as_deref() == Ok("1") {
                            900
                        } else if std::env::var("LOCALLORE_D07_SELECTED_HARNESS").as_deref()
                            == Ok("1")
                            || std::env::var("LOCALLORE_D07_FULL_COMPARISON_HARNESS").as_deref()
                                == Ok("1")
                            || (comparison_reader_harness::active()
                                && std::env::var("LOCALLORE_D07_SCENE_COMPARISON_READER")
                                    .as_deref()
                                    == Ok("1"))
                        {
                            // Serial real SQLite fixtures, read revalidation and
                            // 27+ app-owned render checkpoints and an explicit
                            // fresh-source resume; not a turn latency SLA.
                            900
                        } else {
                            180
                        },
                    ));
                    eprintln!("D02_NATIVE_HARNESS TIMEOUT");
                    handle.exit(2);
                });
            }
            build_window(app.handle(), false)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = shutdown::request(
                    window.app_handle(),
                    window.label(),
                    close_gate::Intent::Window,
                );
            } else if matches!(event, tauri::WindowEvent::Destroyed) {
                #[cfg(feature = "dev-harness")]
                if let Some(epoch) = window
                    .label()
                    .strip_prefix("main-")
                    .and_then(|s| s.parse().ok())
                {
                    shutdown_harness::phase("native_destroyed", epoch);
                }
                // Also fence direct destruction in the app-owned dev harness.
                let _ = shutdown::destroyed(window.app_handle(), window.label());
            }
        })
        .build(packaged_context())
        .expect("desktop startup failed")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                // An already-owned profile exits before setting up a workspace.
                if app.try_state::<WorkspaceState>().is_none() {
                    return;
                }
                #[cfg(feature = "dev-harness")]
                if harness::active() && code.is_none() && !shutdown_harness::finishing() {
                    api.prevent_exit();
                    return;
                }
                if !shutdown::exit_requested(app, code) {
                    api.prevent_exit();
                }
            }
        });
}

#[cfg(test)]
mod navigation_tests {
    use super::allows_app_navigation;
    use tauri::Url;

    #[test]
    fn accepts_bundled_navigation() {
        for address in [
            "http://tauri.localhost/",
            "http://tauri.localhost:80/index.html?view=lab#receipt",
            "tauri://localhost/index.html",
        ] {
            assert!(
                allows_app_navigation(&Url::parse(address).unwrap()),
                "{address}"
            );
        }
    }

    #[test]
    fn rejects_other_authorities_and_schemes() {
        for address in [
            "http://tauri.localhost:8765/",
            "tauri://localhost:80/",
            "http://user@tauri.localhost/",
            "http://:password@tauri.localhost/",
            "tauri://user:password@localhost/",
            "http://tauri.localhost.example/",
            "http://127.0.0.1/",
            "https://tauri.localhost/",
            "file:///index.html",
        ] {
            assert!(
                !allows_app_navigation(&Url::parse(address).unwrap()),
                "{address}"
            );
        }
    }
}
