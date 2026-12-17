//! The trust of a program on Windows. Stable Rust cannot read the owner or the permissions of a file there, so they are
//! not checked: the executable and the program for assistants have to be under the folder of the user or under the
//! folder of the programs, which Windows keeps from other users.

use super::cannot;
use crate::failure::Failure;
use kioku_core::platform::user_home;
use std::path::{Path, PathBuf};

/// The folders that a program can be trusted under, resolved: the one of the user and the one of the programs.
fn trusted_folders() -> Vec<PathBuf> {
    [
        user_home(),
        std::env::var_os("ProgramFiles").map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    .filter_map(|dir| std::fs::canonicalize(dir).ok())
    .collect()
}

fn check_place(path: &Path, folders: &[PathBuf]) -> Result<(), Failure> {
    if folders.iter().any(|folder| path.starts_with(folder)) {
        Ok(())
    } else {
        Err(cannot(
            path,
            "is neither under the folder of the user (USERPROFILE) nor under Program Files",
        ))
    }
}

/// Checks that the executable and the program for assistants, when there is one, are under a folder that can be trusted.
/// Both paths have been resolved before.
pub(crate) fn check_trusted(exe: &Path, mcp: Option<&Path>) -> Result<(), Failure> {
    let folders = trusted_folders();
    check_place(exe, &folders)?;
    mcp.map_or(Ok(()), |path| check_place(path, &folders))
}

#[cfg(test)]
mod tests {
    use super::*;

    // a program under one of the folders is trusted; one beside them, or under a folder whose name only begins the same,
    // is not.
    #[test]
    fn only_a_program_under_a_trusted_folder_is_trusted() {
        let folders = [
            PathBuf::from(r"C:\profiles\ana"),
            PathBuf::from(r"C:\Program Files"),
        ];
        for good in [
            r"C:\profiles\ana\bin\kioku.exe",
            r"C:\Program Files\kioku\kioku.exe",
        ] {
            assert!(check_place(Path::new(good), &folders).is_ok(), "{good}");
        }
        for bad in [
            r"C:\tools\kioku.exe",
            r"C:\profiles\anna\kioku.exe",
            r"D:\profiles\ana\kioku.exe",
        ] {
            let refused = check_place(Path::new(bad), &folders).expect_err(bad);
            assert!(
                refused.message.contains("USERPROFILE"),
                "{}",
                refused.message
            );
        }
    }
}
