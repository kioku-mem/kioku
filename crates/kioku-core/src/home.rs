//! Finding the house: the folder that holds the `.kioku` folder.

use crate::error::{Error, Result};
use crate::platform::user_home;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The name of the folder that marks a house.
pub const MARK_DIR: &str = ".kioku";
/// The name of the database file inside the marker folder.
pub const DB_FILE: &str = "kioku.db";

/// The path of the database of a house.
#[must_use]
pub fn database_path(home: &Path) -> PathBuf {
    home.join(MARK_DIR).join(DB_FILE)
}

/// Finds the house of `cwd` itself: the folder named by `KIOKU_HOME` (a relative path is taken from `cwd`), or else
/// the first folder at or above `cwd` that has a `.kioku` folder. `None` when there is neither.
///
/// # Errors
/// Returns an error that names `KIOKU_HOME` when the variable is empty or names no folder.
pub fn locate_near(env_home: Option<&OsStr>, cwd: &Path) -> Result<Option<PathBuf>> {
    if let Some(value) = env_home {
        if value.is_empty() {
            return Err(Error::NoHome("KIOKU_HOME is set but empty".to_owned()));
        }
        let given = cwd.join(value);
        return std::fs::canonicalize(&given).map(Some).map_err(|_| {
            Error::NoHome(format!(
                "KIOKU_HOME points to {}, which is not a folder that exists",
                given.display()
            ))
        });
    }
    Ok(cwd
        .ancestors()
        .find(|dir| dir.join(MARK_DIR).is_dir())
        .map(Path::to_path_buf))
}

/// Finds the house: the one of [`locate_near`], or else the home folder of the user when it has a `.kioku` folder.
/// The home folder comes last so that a program started outside of it, such as a server started by an editor from
/// `/`, still finds the house kept there, and a house nearer to `cwd` keeps winning.
///
/// # Errors
/// Returns an error that names `KIOKU_HOME` when there is no house.
pub fn locate(env_home: Option<&OsStr>, cwd: &Path) -> Result<PathBuf> {
    locate_near(env_home, cwd)?
        .or_else(|| {
            user_home()
                .filter(|dir| dir.join(MARK_DIR).is_dir())
                .and_then(|dir| std::fs::canonicalize(dir).ok())
        })
        .ok_or_else(|| {
            Error::NoHome(
                "no house found: set KIOKU_HOME, or work inside a folder that has a .kioku folder"
                    .to_owned(),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kioku-home-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        std::fs::canonicalize(&dir).unwrap_or(dir)
    }

    #[test]
    fn the_variable_wins_and_a_relative_one_becomes_absolute() {
        let dir = scratch("var");
        std::fs::create_dir_all(dir.join("house")).ok();
        let found = locate(Some(OsStr::new("house")), &dir).ok();
        assert_eq!(found, Some(dir.join("house")));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn without_the_variable_the_first_marked_folder_above_wins() {
        let dir = scratch("walk");
        std::fs::create_dir_all(dir.join(MARK_DIR)).ok();
        std::fs::create_dir_all(dir.join("a/b")).ok();
        assert_eq!(locate(None, &dir.join("a/b")).ok(), Some(dir.clone()));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn no_house_names_the_variable() {
        let dir = scratch("none");
        let error = locate(Some(OsStr::new("missing")), &dir).err();
        assert!(error.is_some_and(|e| e.to_string().contains("KIOKU_HOME")));
        std::fs::remove_dir_all(&dir).ok();
    }
}
