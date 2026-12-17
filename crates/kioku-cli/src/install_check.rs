//! The refusals that are born with writing: who runs the program, and whose folders it would write in. Each one is a
//! refusal with its cause and its way forward, and each one comes before anything is written. Windows does not tell the
//! owner of a folder in stable Rust: there only the home of the user is checked.

use crate::failure::Failure;
#[cfg(unix)]
use crate::hookup_trust::process_owner;
#[cfg(unix)]
use crate::install_file::shown;
use kioku_core::platform::{USER_HOME_VAR, user_home};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The user that root is.
#[cfg(unix)]
const ROOT: u32 = 0;

/// Whether `path` is a folder of `me`.
#[cfg(unix)]
fn is_mine(path: &Path, me: u32) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_dir() && meta.uid() == me)
}

fn no_home() -> Failure {
    Failure::refused(format!(
        "{USER_HOME_VAR} is not set to an absolute path, so the settings of the tools cannot be found\nhint: set {USER_HOME_VAR} to the home folder of the user that uses the tools"
    ))
}

/// The run is not root and `HOME` is an absolute path to a folder of whoever runs the program: root would configure the
/// tools of root, and a `HOME` of another user would configure the tools of another user.
#[cfg(unix)]
pub(crate) fn who_runs() -> Result<(), Failure> {
    let me = process_owner()?;
    if me == ROOT {
        return Err(Failure::refused(
            "this program is run as root, so it would configure the tools of root and not those of the user\nhint: run it as the user that uses the tools, without sudo",
        ));
    }
    let home = user_home().ok_or_else(no_home)?;
    if !is_mine(&home, me) {
        return Err(Failure::refused(format!(
            "{USER_HOME_VAR} ({}) is not a folder of the user that runs the program\nhint: set {USER_HOME_VAR} to the home folder of that user",
            shown(&home)
        )));
    }
    Ok(())
}

/// `USERPROFILE` is an absolute path.
#[cfg(not(unix))]
pub(crate) fn who_runs() -> Result<(), Failure> {
    user_home().map(drop).ok_or_else(no_home)
}

/// The folder that would hold `path`, or the nearest one above it that exists.
#[cfg(unix)]
fn nearest(path: &Path) -> Option<&Path> {
    path.ancestors().skip(1).find(|dir| dir.is_dir())
}

/// Every folder where a file would be written, or the nearest one that exists, is a folder of whoever runs the program.
#[cfg(unix)]
pub(crate) fn folders(files: &[&Path]) -> Result<(), Failure> {
    let me = process_owner()?;
    for file in files {
        if let Some(folder) = nearest(file)
            && !is_mine(folder, me)
        {
            return Err(Failure::refused(format!(
                "the folder {} belongs to another user\nhint: the installer writes only in folders of the user that runs it; for Claude Code, --claude-dir says another folder",
                shown(folder)
            )));
        }
    }
    Ok(())
}

/// The owner of a folder is not known on Windows: every folder passes.
#[cfg(not(unix))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "it answers as the check of Unix does"
)]
pub(crate) fn folders(_: &[&Path]) -> Result<(), Failure> {
    Ok(())
}
