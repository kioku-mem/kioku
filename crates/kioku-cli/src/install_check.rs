//! The refusals that are born with writing: who runs the program, and whose folders it would write in. Each one is a
//! refusal with its cause and its way forward, and each one comes before anything is written.

use crate::failure::Failure;
use crate::hookup_trust::process_owner;
use crate::install_file::shown;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The user that root is.
const ROOT: u32 = 0;

/// Whether `path` is a folder of `me`.
fn is_mine(path: &Path, me: u32) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_dir() && meta.uid() == me)
}

/// The run is not root and `HOME` is an absolute path to a folder of whoever runs the program: root would configure the
/// tools of root, and a `HOME` of another user would configure the tools of another user.
pub(crate) fn who_runs() -> Result<(), Failure> {
    let me = process_owner()?;
    if me == ROOT {
        return Err(Failure::refused(
            "this program is run as root, so it would configure the tools of root and not those of the user\nhint: run it as the user that uses the tools, without sudo",
        ));
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute());
    let Some(home) = home else {
        return Err(Failure::refused(
            "HOME is not set to an absolute path, so the settings of the tools cannot be found\nhint: set HOME to the home folder of the user that uses the tools",
        ));
    };
    if !is_mine(&home, me) {
        return Err(Failure::refused(format!(
            "HOME ({}) is not a folder of the user that runs the program\nhint: set HOME to the home folder of that user",
            shown(&home)
        )));
    }
    Ok(())
}

/// The folder that would hold `path`, or the nearest one above it that exists.
fn nearest(path: &Path) -> Option<&Path> {
    path.ancestors().skip(1).find(|dir| dir.is_dir())
}

/// Every folder where a file would be written, or the nearest one that exists, is a folder of whoever runs the program.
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
