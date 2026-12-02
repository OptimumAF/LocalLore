use crate::WorkspaceState;
use tauri::{ipc::Response, State, WebviewWindow};

#[tauri::command]
pub async fn creator_portrait_pick(
    window: WebviewWindow,
    workspace: State<'_, WorkspaceState>,
) -> Result<Response, String> {
    let epoch = workspace.lease.capture(window.label())?;
    #[cfg(windows)]
    {
        let lease = workspace.lease.clone();
        let owner = window.hwnd().map_err(|_| "Closed")?.0 as isize;
        tauri::async_runtime::spawn_blocking(move || {
            // The picker can stay open while the window closes, so do not hold the lease gate.
            static PICKER: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _picker = PICKER.try_lock().map_err(|_| "PickerUnavailable")?;
            if !lease.valid(epoch) {
                return Err("Closed".into());
            }
            let path = choose_portrait(owner)?;
            let bytes = path.as_deref().map(read_portrait).transpose()?;
            if !lease.valid(epoch) {
                return Err("Closed".into());
            }
            // No image can be empty. An empty body means the user cancelled.
            Ok(Response::new(bytes.unwrap_or_default()))
        })
        .await
        .map_err(|_| "PickerUnavailable".to_owned())?
    }
    #[cfg(not(windows))]
    {
        let _ = epoch;
        Err("PickerUnavailable".into())
    }
}

#[cfg(windows)]
fn read_portrait(path: &std::path::Path) -> Result<Vec<u8>, String> {
    use std::{fs::File, io::Read};

    const MAX_BYTES: u64 = 8 * 1024 * 1024;
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .ok_or("InvalidPortrait")?
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
        return Err("InvalidPortrait".into());
    }
    let file = File::open(path).map_err(|_| "PortraitReadFailed")?;
    let metadata = file.metadata().map_err(|_| "PortraitReadFailed")?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err("InvalidPortrait".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "PortraitReadFailed")?;
    let recognized = match extension.as_str() {
        "jpg" | "jpeg" => bytes.starts_with(b"\xff\xd8\xff"),
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        _ => false,
    };
    if !recognized || bytes.len() as u64 > MAX_BYTES {
        return Err("InvalidPortrait".into());
    }
    Ok(bytes)
}

#[cfg(windows)]
fn choose_portrait(owner: isize) -> Result<Option<std::path::PathBuf>, String> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
    use windows::{
        core::w,
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND},
            System::Com::*,
            UI::Shell::{Common::COMDLG_FILTERSPEC, *},
        },
    };

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "PickerUnavailable")?;
        let result = (|| {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                    .map_err(|_| "PickerUnavailable")?;
            dialog
                .SetOptions(
                    FOS_FORCEFILESYSTEM
                        | FOS_FILEMUSTEXIST
                        | FOS_PATHMUSTEXIST
                        | FOS_NOCHANGEDIR
                        | FOS_DONTADDTORECENT,
                )
                .map_err(|_| "PickerUnavailable")?;
            dialog
                .SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("Portrait images (*.jpg, *.jpeg, *.png, *.webp)"),
                    pszSpec: w!("*.jpg;*.jpeg;*.png;*.webp"),
                }])
                .map_err(|_| "PickerUnavailable")?;
            dialog
                .SetTitle(w!("Choose a portrait"))
                .map_err(|_| "PickerUnavailable")?;
            if let Err(error) = dialog.Show(Some(HWND(owner as *mut _))) {
                return if error.code() == ERROR_CANCELLED.to_hresult() {
                    Ok(None)
                } else {
                    Err("PickerUnavailable".into())
                };
            }
            let item = dialog.GetResult().map_err(|_| "PickerUnavailable")?;
            let raw = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|_| "PickerUnavailable")?;
            let path = OsString::from_wide(raw.as_wide());
            CoTaskMemFree(Some(raw.0.cast()));
            Ok(Some(PathBuf::from(path)))
        })();
        CoUninitialize();
        result
    }
}
