//! Native file delivery for the optional, local Gemma preview.
//! Call only after consent. These synchronous operations belong on a worker thread.

use std::path::{Path, PathBuf};

pub(crate) const MODEL_ID: &str = "gemma3-4b";
pub(crate) const MODEL_NAME: &str = "Gemma 3 4B Instruct Q4_K_M";
pub(crate) const MODEL_BYTES: u64 = 2_489_757_856;
pub(crate) const MODEL_SHA256: &str =
    "882e8d2db44dc554fb0ea5077cb7e4bc49e7342a1f0da57901c0802ea21a0863";
pub(crate) const TEMPLATE_SHA256: &str =
    "7de1c58e208eda46e9c7f86397df37ec49883aeece39fb961e0a6b24088dd3c4";
pub(crate) const MODEL_SOURCE: &str = "https://huggingface.co/ggml-org/gemma-3-4b-it-GGUF/resolve/d0976223747697cb51e056d85c532013931fe52e/gemma-3-4b-it-Q4_K_M.gguf";
pub(crate) const MODEL_NOTICE: &str =
    include_str!("../../../../licenses/model-delivery/Gemma-3-4B-Instruct-GGUF/Notice.txt");
const PARTIAL: &str = ".gemma3-4b-preview-d0976223747697cb51e056d85c532013931fe52e.part";
pub(crate) const DISK_RESERVE: u64 = 64 * 1024 * 1024;

pub(crate) fn installed_path(root: &Path) -> PathBuf {
    root.join("managed-gemma3-4b-preview.gguf")
}

pub(crate) fn remaining_download_bytes(root: &Path) -> u64 {
    let existing = std::fs::symlink_metadata(root.join(PARTIAL))
        .ok()
        .filter(|meta| meta.is_file() && meta.len() <= MODEL_BYTES)
        .map_or(0, |meta| meta.len());
    MODEL_BYTES - existing
}

pub(crate) fn install(
    root: &Path,
    cancelled: impl Fn() -> bool,
    progress: impl Fn(u64),
) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        native::install(root, &cancelled, &progress).map_err(str::to_owned)
    }
    #[cfg(not(windows))]
    {
        let _ = (root, cancelled, progress);
        Err("Unsupported".into())
    }
}

pub(crate) fn remove(root: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        native::remove(root).map_err(str::to_owned)
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        Err("Unsupported".into())
    }
}

pub(crate) fn import(
    root: &Path,
    source: &Path,
    cancelled: impl Fn() -> bool,
    progress: impl Fn(u64),
) -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        native::import(root, source, &cancelled, &progress).map_err(str::to_owned)
    }
    #[cfg(not(windows))]
    {
        let _ = (root, source, cancelled, progress);
        Err("Unsupported".into())
    }
}

#[cfg(windows)]
mod native {
    use super::{installed_path, DISK_RESERVE, MODEL_BYTES, MODEL_SHA256, MODEL_SOURCE, PARTIAL};
    use crate::exports::{atomic_finalize_detailed, pin_directory, AtomicFinalizeError};
    use sha2::{Digest, Sha256};
    use std::{
        ffi::c_void,
        fs::{self, File, OpenOptions},
        io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
        os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
        path::{Component, Path, PathBuf, Prefix},
        ptr::null,
        time::{Duration, Instant},
    };
    use windows::{
        core::{w, HRESULT, PCWSTR},
        Win32::{Foundation::HANDLE, Networking::WinHttp::*, Storage::FileSystem::*},
    };

    type ModelResult<T> = Result<T, &'static str>;
    const IMPORT_PARTIAL: &str = ".gemma3-4b-preview-import.part";
    const LOCK: &str = ".gemma3-4b-preview.lock";
    const CHUNK: usize = 256 * 1024;
    const REQUEST_BYTES: u64 = 64 * 1024 * 1024;
    const DOWNLOAD_LIMIT: Duration = Duration::from_secs(4 * 60 * 60);

    pub(super) fn install(
        root: &Path,
        cancelled: &dyn Fn() -> bool,
        progress: &dyn Fn(u64),
    ) -> ModelResult<PathBuf> {
        acquire(root, PARTIAL, cancelled, progress, |partial| {
            download(root, partial, cancelled, progress)
        })
    }

    pub(super) fn import(
        root: &Path,
        source: &Path,
        cancelled: &dyn Fn() -> bool,
        progress: &dyn Fn(u64),
    ) -> ModelResult<PathBuf> {
        acquire(root, IMPORT_PARTIAL, cancelled, progress, |partial| {
            if !local_drive(source) {
                return Err("ModelInvalid");
            }
            let parent = source.parent().ok_or("ModelInvalid")?;
            let _pins = pin_directory(parent).map_err(|_| "ModelInvalid")?;
            let mut input = OpenOptions::new()
                .read(true)
                .share_mode(1)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
                .open(source)
                .map_err(|_| "ModelInvalid")?;
            use std::os::windows::fs::MetadataExt;
            let metadata = input.metadata().map_err(|_| "ModelInvalid")?;
            if !metadata.is_file()
                || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
                || metadata.len() != MODEL_BYTES
            {
                return Err("ModelInvalid");
            }
            partial.set_len(0).map_err(|error| file_error(&error))?;
            check_disk(root, MODEL_BYTES)?;
            transfer(
                &mut input,
                partial,
                0,
                MODEL_BYTES,
                &|| check_cancel(cancelled),
                progress,
            )
        })
    }

    fn acquire(
        root: &Path,
        staging: &str,
        cancelled: &dyn Fn() -> bool,
        progress: &dyn Fn(u64),
        fill: impl FnOnce(&mut File) -> ModelResult<()>,
    ) -> ModelResult<PathBuf> {
        check_cancel(cancelled)?;
        if !local_drive(root) {
            return Err("UnsafeDestination");
        }
        let parent = root.parent().ok_or("UnsafeDestination")?;
        let _parent_pins = pin_directory(parent).map_err(|_| "UnsafeDestination")?;
        match fs::create_dir(root) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(file_error(&error)),
        }
        let _root_pins = pin_directory(root).map_err(|_| "UnsafeDestination")?;
        let _lock = open_owned(&root.join(LOCK), true, false)?.ok_or("Io")?;
        let target = installed_path(root);
        if let Some(mut installed) = open_owned(&target, false, false)? {
            // Preserve even invalid installed bytes. Explicit removal can recover.
            if !verify(&mut installed, MODEL_BYTES, MODEL_SHA256, cancelled)? {
                return Err("ModelInvalid");
            }
            check_cancel(cancelled)?;
            progress(MODEL_BYTES);
            return Ok(target);
        }

        let mut partial = open_owned(&root.join(staging), true, true)?.ok_or("Io")?;
        let result = (|| {
            fill(&mut partial)?;
            if !verify(&mut partial, MODEL_BYTES, MODEL_SHA256, cancelled)? {
                // A bad prefix must not poison subsequent resume attempts.
                partial.set_len(0).map_err(|error| file_error(&error))?;
                return Err("ModelInvalid");
            }
            partial.sync_all().map_err(|error| file_error(&error))?;
            check_cancel(cancelled)?;
            atomic_finalize_detailed(&partial, &target).map_err(|error| match error {
                AtomicFinalizeError::Exists => "ModelExists",
                _ => "Io",
            })
        })();
        if result.is_err() && staging == IMPORT_PARTIAL {
            // Manual imports do not resume. Keep independent network partials.
            delete_opened(&partial)?;
        }
        result?;
        drop(partial);
        progress(MODEL_BYTES);
        Ok(target)
    }

    fn download(
        root: &Path,
        partial: &mut File,
        cancelled: &dyn Fn() -> bool,
        progress: &dyn Fn(u64),
    ) -> ModelResult<()> {
        check_cancel(cancelled)?;
        let mut offset = partial.metadata().map_err(|_| "Io")?.len();
        if offset > MODEL_BYTES {
            partial.set_len(0).map_err(|error| file_error(&error))?;
            offset = 0;
        }
        let deadline = Instant::now() + DOWNLOAD_LIMIT;
        let check = || {
            check_cancel(cancelled)?;
            if Instant::now() >= deadline {
                return Err("DownloadTimedOut");
            }
            Ok(())
        };
        check_disk(root, MODEL_BYTES - offset)?;
        while offset < MODEL_BYTES {
            check()?;
            let mut end = (offset + REQUEST_BYTES).min(MODEL_BYTES);
            let mut response = Response::open(offset, end, MODEL_BYTES, cancelled)
                .map_err(|error| cancelled_error(cancelled, error))?;
            if offset != 0 && !response.ranged {
                // If the publisher ignored Range, restart only after validating
                // the fresh response and checking disk for the whole copy.
                check_cancel(cancelled)?;
                check_disk(root, MODEL_BYTES)?;
                partial.set_len(0).map_err(|error| file_error(&error))?;
                offset = 0;
            }
            if !response.ranged {
                end = MODEL_BYTES;
            }
            transfer(&mut response, partial, offset, end, &check, progress)?;
            offset = end;
        }
        Ok(())
    }

    pub(super) fn remove(root: &Path) -> ModelResult<()> {
        if !local_drive(root) {
            return Err("UnsafeDestination");
        }
        match fs::symlink_metadata(root) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(file_error(&error)),
            Ok(_) => {}
        }
        let _pins = pin_directory(root).map_err(|_| "UnsafeDestination")?;
        let _lock = open_owned(&root.join(LOCK), true, false)?.ok_or("Io")?;
        let Some(file) = open_owned(&installed_path(root), false, true)? else {
            return Ok(());
        };
        delete_opened(&file)
    }

    fn delete_opened(file: &File) -> ModelResult<()> {
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        // Delete the opened optional file only; never follow or re-resolve its path.
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileDispositionInfo,
                (&raw const info).cast(),
                std::mem::size_of_val(&info) as u32,
            )
        }
        .map_err(|_| "Io")
    }

    fn open_owned(path: &Path, create: bool, delete_access: bool) -> ModelResult<Option<File>> {
        let mut options = OpenOptions::new();
        options
            .read(true)
            .access_mode(
                0x8000_0000
                    | (if create { 0x4000_0000 } else { 0 })
                    | (if delete_access { 0x0001_0000 } else { 0 }),
            )
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .write(create)
            .create(create);
        let file = match options.open(path) {
            Ok(file) => file,
            Err(error) if !create && error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(file_error(&error)),
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }
            .map_err(|_| "Io")?;
        if info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_REPARSE_POINT.0)
            != 0
            || info.nNumberOfLinks != 1
        {
            return Err("UnsafeDestination");
        }
        Ok(Some(file))
    }

    fn check_disk(root: &Path, bytes: u64) -> ModelResult<()> {
        let wide: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut free = 0;
        unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }
            .map_err(|_| "Io")?;
        if free < bytes + DISK_RESERVE {
            return Err("InsufficientSpace");
        }
        Ok(())
    }

    fn local_drive(path: &Path) -> bool {
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return false;
        };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
            return false;
        };
        let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
        // GetDriveTypeW: removable, fixed, optical, and RAM disk.
        matches!(
            unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) },
            2 | 3 | 5 | 6
        )
    }

    fn file_error(error: &io::Error) -> &'static str {
        match error.raw_os_error() {
            Some(39 | 112) => "InsufficientSpace",
            Some(32 | 33) => "ModelBusy",
            _ => "Io",
        }
    }

    fn check_cancel(cancelled: &dyn Fn() -> bool) -> ModelResult<()> {
        if cancelled() {
            return Err("Cancelled");
        }
        Ok(())
    }

    fn cancelled_error(cancelled: &dyn Fn() -> bool, error: &'static str) -> &'static str {
        check_cancel(cancelled).err().unwrap_or(error)
    }

    fn transfer(
        input: &mut impl Read,
        partial: &mut File,
        offset: u64,
        total: u64,
        check: &dyn Fn() -> ModelResult<()>,
        progress: &dyn Fn(u64),
    ) -> ModelResult<()> {
        partial.seek(SeekFrom::Start(offset)).map_err(|_| "Io")?;
        let mut bytes = offset;
        progress(bytes);
        let mut next_progress = bytes + 4 * 1024 * 1024;
        let mut buffer = vec![0; CHUNK];
        loop {
            check()?;
            // Read at most one byte beyond the expected payload to detect overflow.
            let limit = ((total - bytes + 1) as usize).min(buffer.len());
            let count = input.read(&mut buffer[..limit]);
            check()?;
            let count = count.map_err(|error| match error.kind() {
                ErrorKind::TimedOut => "DownloadTimedOut",
                _ => "DownloadFailed",
            })?;
            if count == 0 {
                return if bytes == total {
                    Ok(())
                } else {
                    Err("DownloadIncomplete")
                };
            }
            if bytes + count as u64 > total {
                return Err("DownloadInvalid");
            }
            partial
                .write_all(&buffer[..count])
                .map_err(|error| file_error(&error))?;
            bytes += count as u64;
            if bytes >= next_progress || bytes == total {
                // Exactly total signifies verified publication, not just received bytes.
                progress(bytes.min(total - 1));
                next_progress = bytes + 4 * 1024 * 1024;
            }
        }
    }

    fn verify(
        file: &mut File,
        bytes: u64,
        sha256: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> ModelResult<bool> {
        if file.metadata().map_err(|_| "Io")?.len() != bytes {
            return Ok(false);
        }
        file.seek(SeekFrom::Start(0)).map_err(|_| "Io")?;
        let mut remaining = bytes;
        let mut sha = Sha256::new();
        let mut buffer = vec![0; CHUNK];
        while remaining != 0 {
            check_cancel(cancelled)?;
            let limit = (remaining as usize).min(buffer.len());
            let count = file.read(&mut buffer[..limit]).map_err(|_| "Io")?;
            if count == 0 {
                return Ok(false);
            }
            sha.update(&buffer[..count]);
            remaining -= count as u64;
        }
        Ok(format!("{:x}", sha.finalize()) == sha256)
    }

    struct HttpHandle(*mut c_void);

    impl HttpHandle {
        fn new(handle: *mut c_void) -> ModelResult<Self> {
            if handle.is_null() {
                return Err("DownloadFailed");
            }
            Ok(Self(handle))
        }

        fn option(&self, option: u32, value: u32) -> ModelResult<()> {
            unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }
                .map_err(|_| "DownloadFailed")
        }

        fn header(&self, header: u32) -> ModelResult<Option<String>> {
            let mut buffer = [0u16; 128];
            let mut size = std::mem::size_of_val(&buffer) as u32;
            let mut index = 0;
            match unsafe {
                WinHttpQueryHeaders(
                    self.0,
                    header,
                    PCWSTR::null(),
                    Some(buffer.as_mut_ptr().cast()),
                    &mut size,
                    &mut index,
                )
            } {
                Ok(()) => String::from_utf16(&buffer[..size as usize / 2])
                    .map(Some)
                    .map_err(|_| "DownloadInvalid"),
                Err(error)
                    if error.code() == HRESULT::from_win32(ERROR_WINHTTP_HEADER_NOT_FOUND) =>
                {
                    Ok(None)
                }
                Err(_) => Err("DownloadInvalid"),
            }
        }
    }

    impl Drop for HttpHandle {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    struct Response {
        ranged: bool,
        // Keep all handles alive while reading, closing request first.
        request: HttpHandle,
        _connection: HttpHandle,
        _session: HttpHandle,
    }

    impl Response {
        fn open(
            offset: u64,
            end: u64,
            total: u64,
            cancelled: &dyn Fn() -> bool,
        ) -> ModelResult<Self> {
            check_cancel(cancelled)?;
            let session = HttpHandle::new(unsafe {
                WinHttpOpen(
                    w!("LocalLore Model Setup"),
                    WINHTTP_ACCESS_TYPE_NO_PROXY,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    0,
                )
            })?;
            unsafe { WinHttpSetTimeouts(session.0, 5_000, 5_000, 5_000, 5_000) }
                .map_err(|_| "DownloadFailed")?;
            session.option(
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
            )?;
            session.option(WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, 30_000)?;
            session.option(WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS, 4)?;
            let source = MODEL_SOURCE
                .strip_prefix("https://")
                .ok_or("DownloadFailed")?;
            let (host, path) = source.split_at(source.find('/').ok_or("DownloadFailed")?);
            let host: Vec<u16> = host.encode_utf16().chain(Some(0)).collect();
            let path: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
            let connection = HttpHandle::new(unsafe {
                WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0)
            })?;
            let request = HttpHandle::new(unsafe {
                WinHttpOpenRequest(
                    connection.0,
                    w!("GET"),
                    PCWSTR(path.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    null(),
                    WINHTTP_FLAG_SECURE,
                )
            })?;
            request.option(
                WINHTTP_OPTION_REDIRECT_POLICY,
                WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
            )?;
            request.option(
                WINHTTP_OPTION_DISABLE_FEATURE,
                WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES,
            )?;
            request.option(WINHTTP_OPTION_MAX_RESPONSE_HEADER_SIZE, 32 * 1024)?;
            let mut headers = String::from("Accept-Encoding: identity\r\n");
            headers.push_str(&format!("Range: bytes={offset}-{}\r\n", end - 1));
            let headers: Vec<u16> = headers.encode_utf16().collect();
            check_cancel(cancelled)?;
            unsafe { WinHttpSendRequest(request.0, Some(&headers), None, 0, 0, 0) }
                .map_err(|error| network_error(error.code()))?;
            check_cancel(cancelled)?;
            unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }
                .map_err(|error| network_error(error.code()))?;
            check_cancel(cancelled)?;
            let status = request.header(WINHTTP_QUERY_STATUS_CODE)?;
            let range = request.header(WINHTTP_QUERY_CONTENT_RANGE)?;
            let length = request.header(WINHTTP_QUERY_CONTENT_LENGTH)?;
            let encoding = request.header(WINHTTP_QUERY_CONTENT_ENCODING)?;
            let ranged = response_shape(
                status.as_deref(),
                range.as_deref(),
                length.as_deref(),
                encoding.as_deref(),
                offset,
                end,
                total,
            )?;
            Ok(Self {
                ranged,
                request,
                _connection: connection,
                _session: session,
            })
        }
    }

    fn network_error(code: HRESULT) -> &'static str {
        if code == HRESULT::from_win32(ERROR_WINHTTP_TIMEOUT) {
            "DownloadTimedOut"
        } else {
            "DownloadFailed"
        }
    }

    fn response_shape(
        status: Option<&str>,
        range: Option<&str>,
        length: Option<&str>,
        encoding: Option<&str>,
        offset: u64,
        end: u64,
        total: u64,
    ) -> ModelResult<bool> {
        if encoding.is_some_and(|value| !value.eq_ignore_ascii_case("identity")) {
            return Err("DownloadInvalid");
        }
        let length = length.and_then(|value| value.parse::<u64>().ok());
        match status {
            Some("200") if range.is_none() && length == Some(total) => Ok(false),
            Some("206")
                if range == Some(&format!("bytes {offset}-{}/{total}", end - 1))
                    && length == Some(end - offset) =>
            {
                Ok(true)
            }
            _ => Err("DownloadInvalid"),
        }
    }

    impl Read for Response {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if buffer.is_empty() {
                return Ok(0);
            }
            // Wait for some data rather than filling the entire caller buffer.
            // This yields back to the cancellation/deadline checks on slow links.
            let mut available = 0;
            unsafe { WinHttpQueryDataAvailable(self.request.0, &mut available) }
                .map_err(|error| response_error(error.code()))?;
            if available == 0 {
                return Ok(0);
            }
            let mut count = 0;
            unsafe {
                WinHttpReadData(
                    self.request.0,
                    buffer.as_mut_ptr().cast(),
                    available.min(buffer.len() as u32),
                    &mut count,
                )
            }
            .map_err(|error| response_error(error.code()))?;
            Ok(count as usize)
        }
    }

    fn response_error(code: HRESULT) -> io::Error {
        if code == HRESULT::from_win32(ERROR_WINHTTP_TIMEOUT) {
            io::Error::from(ErrorKind::TimedOut)
        } else {
            io::Error::other("WinHTTP read failed")
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::{
            cell::Cell,
            sync::atomic::{AtomicU64, Ordering},
        };

        struct TestRoot(PathBuf);

        impl TestRoot {
            fn new() -> Self {
                static NEXT: AtomicU64 = AtomicU64::new(0);
                let path = std::env::temp_dir().join(format!(
                    "locallore-model-acquisition-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                fs::create_dir(&path).unwrap();
                Self(path)
            }
        }

        impl Drop for TestRoot {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        #[test]
        fn publisher_response_must_match_the_requested_interval() {
            let shape = |status, range, length, encoding| {
                response_shape(Some(status), range, length, encoding, 4, 10, 10)
            };
            assert_eq!(
                shape("206", Some("bytes 4-9/10"), Some("6"), None),
                Ok(true)
            );
            assert_eq!(shape("200", None, Some("10"), None), Ok(false));
            for range in ["bytes 0-5/10", "bytes 4-8/10", "bytes 4-9/11"] {
                assert_eq!(
                    shape("206", Some(range), Some("6"), None),
                    Err("DownloadInvalid")
                );
            }
            assert_eq!(
                shape("206", Some("bytes 4-9/10"), Some("5"), None),
                Err("DownloadInvalid")
            );
            assert_eq!(
                shape("206", Some("bytes 4-9/10"), Some("6"), Some("gzip")),
                Err("DownloadInvalid")
            );
        }

        #[test]
        fn resume_keeps_prefix_and_verification_checks_the_full_file() {
            let root = TestRoot::new();
            let path = root.0.join(PARTIAL);
            fs::write(&path, b"ab").unwrap();
            let mut file = open_owned(&path, true, true).unwrap().unwrap();
            let done = Cell::new(0);
            transfer(&mut &b"c"[..], &mut file, 2, 3, &|| Ok(()), &|bytes| {
                done.set(bytes)
            })
            .unwrap();
            assert_eq!(done.get(), 2);
            let digest = format!("{:x}", Sha256::digest(b"abc"));
            assert!(verify(&mut file, 3, &digest, &|| false).unwrap());
            file.seek(SeekFrom::Start(0)).unwrap();
            file.write_all(b"x").unwrap();
            assert!(!verify(&mut file, 3, &digest, &|| false).unwrap());
        }

        #[test]
        fn cancelled_or_wrong_length_streams_do_not_publish() {
            let root = TestRoot::new();
            let mut partial = open_owned(&root.0.join(PARTIAL), true, true)
                .unwrap()
                .unwrap();
            let check_count = Cell::new(0);
            let check = || {
                check_count.set(check_count.get() + 1);
                if check_count.get() > 1 {
                    return Err("Cancelled");
                }
                Ok(())
            };
            assert_eq!(
                transfer(&mut &b"abc"[..], &mut partial, 0, 3, &check, &|_| {}),
                Err("Cancelled")
            );
            assert_eq!(partial.metadata().unwrap().len(), 0);
            assert_eq!(
                transfer(&mut &b"abcd"[..], &mut partial, 0, 3, &|| Ok(()), &|_| {}),
                Err("DownloadInvalid")
            );
            assert_eq!(partial.metadata().unwrap().len(), 0);
            assert_eq!(
                transfer(&mut &b"ab"[..], &mut partial, 0, 3, &|| Ok(()), &|_| {}),
                Err("DownloadIncomplete")
            );
            assert_eq!(partial.metadata().unwrap().len(), 2);
            assert!(!installed_path(&root.0).exists());
        }

        #[test]
        fn import_and_remove_leave_other_model_bytes_and_download_partial_alone() {
            let root = TestRoot::new();
            let models = root.0.join("models");
            fs::create_dir(&models).unwrap();
            let source = root.0.join("picked.gguf");
            let bundled = models.join("Qwen3-0.6B-Q8_0.gguf");
            let partial = models.join(PARTIAL);
            let installed = installed_path(&models);
            fs::write(&source, b"wrong model").unwrap();
            fs::write(&bundled, b"bundled").unwrap();
            fs::write(&partial, b"resumable").unwrap();
            assert_eq!(
                import(&models, &source, &|| false, &|_| {}),
                Err("ModelInvalid")
            );
            assert!(!models.join(IMPORT_PARTIAL).exists());
            fs::write(&installed, b"existing").unwrap();
            assert_eq!(install(&models, &|| false, &|_| {}), Err("ModelInvalid"));
            assert_eq!(fs::read(&installed).unwrap(), b"existing");
            let locked = open_owned(&models.join(LOCK), true, false).unwrap();
            assert_eq!(remove(&models), Err("ModelBusy"));
            drop(locked);
            remove(&models).unwrap();
            remove(&models).unwrap();
            assert!(!installed.exists());
            assert_eq!(fs::read(&source).unwrap(), b"wrong model");
            assert_eq!(fs::read(&bundled).unwrap(), b"bundled");
            assert_eq!(fs::read(&partial).unwrap(), b"resumable");
        }

        #[test]
        fn hardlinked_partial_cannot_overwrite_other_data() {
            let root = TestRoot::new();
            let path = root.0.join("other");
            fs::write(&path, b"untouched").unwrap();
            let partial = root.0.join(PARTIAL);
            fs::hard_link(&path, &partial).unwrap();
            assert_eq!(
                install(&root.0, &|| false, &|_| {}),
                Err("UnsafeDestination")
            );
            assert_eq!(fs::read(&path).unwrap(), b"untouched");
        }

        #[test]
        fn publish_renames_the_held_file_and_does_not_replace_existing() {
            let root = TestRoot::new();
            let _pins = pin_directory(&root.0).unwrap();
            let path = root.0.join(PARTIAL);
            let mut partial = open_owned(&path, true, true).unwrap().unwrap();
            partial.write_all(b"verified fixture").unwrap();
            partial.sync_all().unwrap();
            let target = installed_path(&root.0);
            fs::write(&target, b"existing").unwrap();
            assert_eq!(
                atomic_finalize_detailed(&partial, &target),
                Err(AtomicFinalizeError::Exists)
            );
            assert_eq!(fs::read(&target).unwrap(), b"existing");
            fs::remove_file(&target).unwrap();
            atomic_finalize_detailed(&partial, &target).unwrap();
            drop(partial);
            assert_eq!(fs::read(&target).unwrap(), b"verified fixture");
            assert!(!path.exists());
        }

        #[test]
        #[ignore = "checks the fresh response headers and a one-byte range from the public publisher"]
        fn publisher_supports_starting_and_resuming_in_winhttp() {
            let mut initial = Response::open(0, 4096, MODEL_BYTES, &|| false).unwrap();
            assert!(initial.ranged);
            let mut prefix = [0; 4];
            initial.read_exact(&mut prefix).unwrap();
            assert_eq!(&prefix, b"GGUF");
            drop(initial);
            let mut response =
                Response::open(MODEL_BYTES - 1, MODEL_BYTES, MODEL_BYTES, &|| false).unwrap();
            assert!(response.ranged);
            let mut buffer = [0; 1];
            response.read_exact(&mut buffer).unwrap();
            assert_eq!(response.read(&mut buffer).unwrap(), 0);
        }
    }
}
