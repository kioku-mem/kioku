//! Writing a file so that a reader sees the old content or the new one and never half of it: the bytes go to a temporary
//! file in the same folder and a change of name puts it in place.

use crate::install_sha::of_bytes;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Why a file was not written.
pub(crate) enum Stop {
    /// The file is not the one that was judged: somebody changed it after the plan.
    Changed,
    /// The system refused.
    Io(std::io::Error),
}

fn temp_of(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    path.with_file_name(format!(".{name}.kioku-new"))
}

/// Makes a new file with these bytes and this mode. It does not replace a file that is there.
pub(crate) fn create(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

/// The SHA-256 of what the file holds now: none when it is not there or is empty.
pub(crate) fn sha_now(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read(path) {
        Ok(bytes) if bytes.is_empty() => Ok(None),
        Ok(bytes) => Ok(Some(of_bytes(&bytes))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Puts the bytes in place of the file when `holds` says yes to what the file holds at the moment before the change of name
/// (its SHA-256, or none when it is not there or is empty); if it says no, the file is left as it is.
fn swap(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    holds: &dyn Fn(Option<&str>) -> bool,
) -> Result<(), Stop> {
    let temp = temp_of(path);
    std::fs::remove_file(&temp).ok();
    let result = create(&temp, bytes, mode)
        .map_err(Stop::Io)
        .and_then(|()| match sha_now(path) {
            Err(error) => Err(Stop::Io(error)),
            Ok(now) if !holds(now.as_deref()) => Err(Stop::Changed),
            Ok(_) => std::fs::rename(&temp, path).map_err(Stop::Io),
        });
    if result.is_err() {
        std::fs::remove_file(&temp).ok();
    }
    result
}

/// Replaces the file when it still holds what was judged (`before` is its SHA-256, or none when it was not there).
pub(crate) fn replace_if(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    before: Option<&str>,
) -> Result<(), Stop> {
    swap(path, bytes, mode, &|now| now == before)
}

/// Puts the bytes in place of the file, whatever it holds.
pub(crate) fn restore(path: &Path, bytes: &[u8], mode: u32) -> Result<(), Stop> {
    swap(path, bytes, mode, &|_| true)
}

/// Takes the file away when it still holds what was judged (`before` is its SHA-256).
pub(crate) fn remove_if(path: &Path, before: Option<&str>) -> Result<(), Stop> {
    match sha_now(path) {
        Err(error) => Err(Stop::Io(error)),
        Ok(now) if now.as_deref() != before => Err(Stop::Changed),
        Ok(_) => std::fs::remove_file(path).map_err(Stop::Io),
    }
}
