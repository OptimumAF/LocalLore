use crate::{
    models::{optional_model, ContextMode, ModelManager, SetupRequest},
    WorkspaceState,
};
use serde_json::Value;
use std::sync::Arc;
#[tauri::command]
pub async fn model_status(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
) -> Result<Value, String> {
    #[cfg(feature = "dev-harness")]
    let file_picker_available = !crate::comparison_run_native_harness::scene_requested();
    #[cfg(not(feature = "dev-harness"))]
    let file_picker_available = cfg!(windows);
    model_status_for_player(
        window.label(),
        workspace.inner(),
        models.inner(),
        file_picker_available,
    )
    .await
}

pub(crate) async fn model_status_for_player(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
    file_picker_available: bool,
) -> Result<Value, String> {
    workspace.lease.capture(label).map_err(str::to_owned)?;
    let manager = models.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut status = manager.status()?;
        status["file_picker_available"] = Value::Bool(file_picker_available);
        Ok(status)
    })
    .await
    .map_err(|_| "Internal".to_owned())?
}
#[tauri::command]
pub async fn model_cancel(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
    operation_id: u64,
) -> Result<Value, String> {
    model_cancel_for_player(
        window.label(),
        workspace.inner(),
        models.inner(),
        operation_id,
    )
    .await
}

pub(crate) async fn model_cancel_for_player(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
    operation_id: u64,
) -> Result<Value, String> {
    if operation_id == 0 || operation_id > 9_007_199_254_740_991 {
        return Err("InvalidInput".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let lease = workspace.lease.clone();
    let manager = models.clone();
    tauri::async_runtime::spawn_blocking(move || {
        lease.dispatch(epoch, || manager.cancel(operation_id))
    })
    .await
    .map_err(|_| "Internal".to_owned())?
}
#[tauri::command]
pub async fn model_import(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
) -> Result<Value, String> {
    // Must precede manager.import: it reaps staging files before calling picker.
    #[cfg(feature = "dev-harness")]
    if crate::comparison_run_native_harness::scene_requested() {
        return Err("Forbidden".into());
    }
    let epoch = workspace
        .lease
        .capture(window.label())
        .map_err(str::to_owned)?;
    let lease = workspace.lease.clone();
    let manager = models.inner().clone();
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|_| "Closed")?.0 as isize;
    #[cfg(not(windows))]
    let owner = 0;
    #[cfg(feature = "dev-harness")]
    let scenario = window.state::<TestModelState>().take();
    #[cfg(feature = "dev-harness")]
    let native_workspace = workspace.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        manager.import(&lease, epoch, || {
            #[cfg(feature = "dev-harness")]
            if crate::comparison_run_native_harness::active() {
                return crate::comparison_run_native_harness::approved_model_source(
                    &native_workspace,
                );
            }
            #[cfg(feature = "dev-harness")]
            if crate::harness::active()
                && std::env::var("LOCALLORE_D04_HARNESS").as_deref() == Ok("1")
            {
                if scenario == "cancel" {
                    return Ok(None);
                }
                if ["missing", "corrupt"].contains(&scenario.as_str()) {
                    return std::env::var_os("LOCALLORE_D04_CASE_ROOT")
                        .map(std::path::PathBuf::from)
                        .map(|p| {
                            Some(p.join(if scenario == "missing" {
                                "missing.gguf"
                            } else {
                                "corrupt.gguf"
                            }))
                        })
                        .ok_or_else(|| "ModelInvalid".into());
                }
                return std::env::var_os("LOCALLORE_D04_MODEL_SOURCE")
                    .map(std::path::PathBuf::from)
                    .map(Some)
                    .ok_or_else(|| "ModelInvalid".into());
            }
            crate::models::choose_model(owner)
        })
    })
    .await
    .map_err(|_| "Internal".to_owned())?
}
#[tauri::command]
pub async fn model_load(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
) -> Result<Value, String> {
    model_load_for_player(window.label(), workspace.inner(), models.inner()).await
}

pub(crate) async fn model_load_for_player(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
) -> Result<Value, String> {
    // Ordinary load also reaps staging. Scene comparisons use only their own
    // existing reservation/native-startup path on the reused publication.
    #[cfg(feature = "dev-harness")]
    if crate::comparison_run_native_harness::scene_requested() {
        return Err("Forbidden".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    let manager = models.clone();
    tauri::async_runtime::spawn_blocking(move || manager.load(&host, &lease, epoch))
        .await
        .map_err(|_| "Internal".to_owned())?
}

#[tauri::command]
pub async fn set_hardware_acceleration(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
    mode: crate::models::Mode,
) -> Result<Value, String> {
    change_model(
        window.label(),
        workspace.inner(),
        models.inner(),
        crate::models::ModelLoad::SetAcceleration(mode),
    )
    .await
}

#[tauri::command]
pub async fn retry_hardware_acceleration(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
) -> Result<Value, String> {
    change_model(
        window.label(),
        workspace.inner(),
        models.inner(),
        crate::models::ModelLoad::RetryAcceleration,
    )
    .await
}

#[tauri::command]
pub async fn use_bundled_model(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
) -> Result<Value, String> {
    change_model(
        window.label(),
        workspace.inner(),
        models.inner(),
        crate::models::ModelLoad::Bundled,
    )
    .await
}

pub(crate) async fn change_model(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
    request: crate::models::ModelLoad,
) -> Result<Value, String> {
    #[cfg(feature = "dev-harness")]
    if crate::comparison_run_native_harness::scene_requested() {
        return Err("Forbidden".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    let manager = models.clone();
    tauri::async_runtime::spawn_blocking(move || manager.load_model(&host, &lease, epoch, request))
        .await
        .map_err(|_| "Internal".to_owned())?
}

#[tauri::command]
pub async fn dialogue_model_catalog(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
) -> Result<Value, String> {
    dialogue_model_catalog_for_player(window.label(), &workspace, &models, true).await
}

pub(crate) async fn dialogue_model_catalog_for_player(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
    manage_files: bool,
) -> Result<Value, String> {
    workspace.lease.capture(label).map_err(str::to_owned)?;
    let manager = models.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut catalog = manager.dialogue_model_catalog()?;
        catalog["manage_files"] = Value::Bool(manage_files);
        Ok(catalog)
    })
    .await
    .map_err(|_| "Internal".to_owned())?
}

#[tauri::command]
pub async fn install_dialogue_model(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
    model_id: String,
    consent: bool,
) -> Result<Value, String> {
    if !consent || !optional_model(&model_id)? {
        return Err("ConsentRequired".into());
    }
    apply_dialogue_setup(
        window.label(),
        &workspace,
        &models,
        SetupRequest::Install,
        None,
    )
    .await
}

#[tauri::command]
pub async fn import_dialogue_model(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
    model_id: String,
    consent: bool,
) -> Result<Value, String> {
    if !consent || !optional_model(&model_id)? {
        return Err("ConsentRequired".into());
    }
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|_| "Closed")?.0 as isize;
    #[cfg(not(windows))]
    let owner = 0;
    apply_dialogue_setup(
        window.label(),
        &workspace,
        &models,
        SetupRequest::Import,
        Some(owner),
    )
    .await
}

#[tauri::command]
pub async fn select_dialogue_model(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<Value, String> {
    select_dialogue_model_for_player(window.label(), &workspace, &models, model_id).await
}

pub(crate) async fn select_dialogue_model_for_player(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
    model_id: String,
) -> Result<Value, String> {
    let request = SetupRequest::Select {
        optional: optional_model(&model_id)?,
    };
    apply_dialogue_setup(label, workspace, models, request, None).await
}

#[tauri::command]
pub async fn remove_dialogue_model(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<Value, String> {
    if !optional_model(&model_id)? {
        return Err("Forbidden".into());
    }
    apply_dialogue_setup(
        window.label(),
        &workspace,
        &models,
        SetupRequest::Remove,
        None,
    )
    .await
}

#[tauri::command]
pub async fn set_context_window(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
    mode: ContextMode,
    tokens: Option<u32>,
) -> Result<Value, String> {
    apply_dialogue_setup(
        window.label(),
        &workspace,
        &models,
        SetupRequest::Context(mode, tokens),
        None,
    )
    .await
}

pub(crate) async fn apply_dialogue_setup(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
    request: SetupRequest,
    owner: Option<isize>,
) -> Result<Value, String> {
    #[cfg(feature = "dev-harness")]
    if crate::comparison_run_native_harness::scene_requested() {
        return Err("Forbidden".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    let manager = models.clone();
    tauri::async_runtime::spawn_blocking(move || {
        manager.configure_dialogue(&host, &lease, epoch, request, owner)
    })
    .await
    .map_err(|_| "Internal".to_owned())?
}

#[tauri::command]
pub async fn model_unload(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    models: tauri::State<'_, Arc<ModelManager>>,
) -> Result<Value, String> {
    model_unload_for_player(window.label(), workspace.inner(), models.inner()).await
}

pub(crate) async fn model_unload_for_player(
    label: &str,
    workspace: &WorkspaceState,
    models: &Arc<ModelManager>,
) -> Result<Value, String> {
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    let host = workspace.get(epoch).await?;
    let lease = workspace.lease.clone();
    let manager = models.clone();
    tauri::async_runtime::spawn_blocking(move || manager.unload(&host, &lease, epoch))
        .await
        .map_err(|_| "Internal".to_owned())?
}

#[cfg(feature = "dev-harness")]
use tauri::Manager;
#[cfg(feature = "dev-harness")]
#[derive(Default)]
pub struct TestModelState(std::sync::Mutex<String>);
#[cfg(feature = "dev-harness")]
impl TestModelState {
    fn take(&self) -> String {
        self.0
            .lock()
            .map(|mut s| std::mem::take(&mut *s))
            .unwrap_or_default()
    }
}
#[cfg(feature = "dev-harness")]
#[tauri::command]
pub fn harness_model_case(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, TestModelState>,
    case: String,
) -> Result<(), String> {
    if !crate::harness::active()
        || std::env::var("LOCALLORE_D04_HARNESS").as_deref() != Ok("1")
        || !window.label().starts_with("main-")
    {
        return Err("Forbidden".into());
    }
    if !["cancel", "missing", "corrupt", "approved"].contains(&case.as_str()) {
        return Err("InvalidInput".into());
    }
    *state.0.lock().map_err(|_| "Internal")? = case;
    Ok(())
}
