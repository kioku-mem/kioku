//! What the installer asks of the disk without changing it.

use std::path::Path;

/// Whether a person could write the file: it is not read-only and the system opens it for writing, or it does not exist
/// and the folder that would hold it is not read-only. Opening it for appending changes nothing.
pub(crate) fn writable(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) => {
            !meta.permissions().readonly()
                && std::fs::OpenOptions::new().append(true).open(path).is_ok()
        }
        Err(_) => path
            .ancestors()
            .skip(1)
            .find_map(|dir| std::fs::metadata(dir).ok())
            .is_some_and(|meta| meta.is_dir() && !meta.permissions().readonly()),
    }
}
