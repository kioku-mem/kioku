//! What the installer asks of the disk without changing it.

use std::path::Path;

#[cfg(unix)]
fn owner_can_write(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o200 != 0
}

#[cfg(not(unix))]
fn owner_can_write(_meta: &std::fs::Metadata) -> bool {
    true
}

/// Whether a folder can be written to by its owner.
fn folder_writable(dir: &Path) -> bool {
    std::fs::metadata(dir)
        .is_ok_and(|meta| meta.is_dir() && !meta.permissions().readonly() && owner_can_write(&meta))
}

/// Whether a person could write the file: it is not read-only, the system opens it for writing and the folder that holds
/// the real file is writable, or it does not exist and the nearest folder above it is writable. Opening it for appending
/// changes nothing.
pub(crate) fn writable(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) => {
            if meta.permissions().readonly()
                || std::fs::OpenOptions::new().append(true).open(path).is_err()
            {
                return false;
            }
            let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            real.parent().is_none_or(folder_writable)
        }
        Err(_) => path
            .ancestors()
            .skip(1)
            .find(|dir| dir.exists())
            .is_some_and(folder_writable),
    }
}
