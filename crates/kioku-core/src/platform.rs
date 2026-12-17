//! What the system says about a file and about the home of the user, the same on Unix and on Windows. Windows has no
//! permission modes and stable Rust gives no link count nor file number there: a mode given is ignored, a mode read is
//! fixed (644 for a file, 755 for a folder) and a file has one link. A file on Windows is as private as the folder of
//! its user.

use std::fs::{DirBuilder, Metadata, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// The variable that holds the home folder of the user.
pub const USER_HOME_VAR: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

/// The home folder of the user, from [`USER_HOME_VAR`]; none when it is not an absolute path.
#[must_use]
pub fn user_home() -> Option<PathBuf> {
    std::env::var_os(USER_HOME_VAR)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
}

/// The mode that a file or a folder gets when it is created.
pub trait CreateMode {
    /// Sets the permission bits of what is created; on Windows it does nothing.
    fn create_mode(&mut self, mode: u32) -> &mut Self;
}

impl CreateMode for OpenOptions {
    #[cfg(unix)]
    fn create_mode(&mut self, mode: u32) -> &mut Self {
        std::os::unix::fs::OpenOptionsExt::mode(self, mode)
    }

    #[cfg(not(unix))]
    fn create_mode(&mut self, _: u32) -> &mut Self {
        self
    }
}

impl CreateMode for DirBuilder {
    #[cfg(unix)]
    fn create_mode(&mut self, mode: u32) -> &mut Self {
        std::os::unix::fs::DirBuilderExt::mode(self, mode)
    }

    #[cfg(not(unix))]
    fn create_mode(&mut self, _: u32) -> &mut Self {
        self
    }
}

/// The permission bits of a file or a folder.
#[cfg(unix)]
#[must_use]
pub fn mode_of(meta: &Metadata) -> u32 {
    std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o7777
}

/// The permission bits of a file or a folder.
#[cfg(not(unix))]
#[must_use]
pub fn mode_of(meta: &Metadata) -> u32 {
    if meta.is_dir() { 0o755 } else { 0o644 }
}

/// Gives `path` the permission bits `mode`; on Windows it does nothing.
///
/// # Errors
/// Returns the error of the system when the mode cannot be set.
#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(mode))
}

/// Gives `path` the permission bits `mode`; on Windows it does nothing.
///
/// # Errors
/// Returns the error of the system when the mode cannot be set.
#[cfg(not(unix))]
pub fn set_mode(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

/// How many hard links the file has.
#[cfg(unix)]
#[must_use]
pub fn links(meta: &Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::nlink(meta)
}

/// How many hard links the file has.
#[cfg(not(unix))]
#[must_use]
pub fn links(_: &Metadata) -> u64 {
    1
}

/// The disk and the number on the disk of a file, which no other file shares while it lives. `None` on Windows.
#[cfg(unix)]
#[must_use]
pub fn file_number(meta: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((meta.dev(), meta.ino()))
}

/// The disk and the number on the disk of a file, which no other file shares while it lives. `None` on Windows.
#[cfg(not(unix))]
#[must_use]
pub fn file_number(_: &Metadata) -> Option<(u64, u64)> {
    None
}
