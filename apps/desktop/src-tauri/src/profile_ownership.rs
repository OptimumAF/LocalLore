//! One current native process owns each profile. Both product entry points
//! acquire the same lock before opening its catalog, preferences, or WebView.
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    path::Path,
};

const FILE_NAME: &str = ".player-host.lock";

pub(crate) struct ProfileOwnership {
    _file: File,
}

pub(crate) fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn invalid_lock() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid LocalLore profile lock")
}

impl ProfileOwnership {
    pub(crate) fn acquire(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(FILE_NAME);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.is_file() || is_link(&metadata) => {
                return Err(invalid_lock());
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }

        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem::{
                FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
            };
            // Keep the lock leaf in place while owned and inspect its handle.
            options
                .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
        }
        let file = options.open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || is_link(&metadata) {
            return Err(invalid_lock());
        }
        file.try_lock().map_err(io::Error::from)?;
        Ok(Self { _file: file })
    }
}
