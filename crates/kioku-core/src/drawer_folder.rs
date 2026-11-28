//! The folders of a drawer besides its root: giving them, taking them away and listing them.

use crate::connection::Store;
use crate::context;
use crate::drawer;
use crate::error::{Error, Result};
use crate::names;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;

/// A folder of a drawer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderInfo {
    /// The path relative to the house, clean.
    pub path: String,
    /// The id of the drawer the folder belongs to.
    pub drawer: String,
}

/// Where a folder that a person typed falls.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Given {
    /// The house itself.
    Root,
    /// A folder below the house, as a clean path relative to it.
    Below(String),
    /// A folder that is not in the house.
    Outside,
}

fn invalid(given: &str) -> Error {
    Error::Usage(format!(
        "invalid folder path '{}': give a path relative to the house, or an absolute one inside it, with no '.' or '..' parts, no doubled '/' and no trailing '/'",
        given.escape_debug()
    ))
}

fn relative(rest: &Path, given: &str) -> Result<Given> {
    if rest.as_os_str().is_empty() {
        return Ok(Given::Root);
    }
    let text = rest.to_str().ok_or_else(|| invalid(given))?;
    names::check_path(text).map_err(|_| invalid(given))?;
    Ok(Given::Below(text.to_owned()))
}

/// Reads a folder typed by a person: relative to the house or absolute.
pub(crate) fn parse(home: &Path, given: &str) -> Result<Given> {
    if given == "." {
        return Ok(Given::Root);
    }
    let Some(rest) = given.strip_prefix('/') else {
        names::check_path(given).map_err(|_| invalid(given))?;
        return Ok(Given::Below(given.to_owned()));
    };
    if rest.chars().any(|c| c.is_control() || c == '\\')
        || rest
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid(given));
    }
    let path = Path::new(given);
    let real_home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    let real_path = std::fs::canonicalize(path).ok();
    for (base, candidate) in [
        (home, Some(path)),
        (real_home.as_path(), Some(path)),
        (real_home.as_path(), real_path.as_deref()),
    ] {
        if let Some(rest) = candidate.and_then(|found| found.strip_prefix(base).ok()) {
            return relative(rest, given);
        }
    }
    Ok(Given::Outside)
}

fn root_owner(conn: &Connection, path: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT id FROM drawer WHERE path = ?1", [path], |row| {
            row.get(0)
        })
        .optional()?)
}

fn folder_owner(conn: &Connection, path: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT drawer FROM drawer_folder WHERE path = ?1",
            [path],
            |row| row.get(0),
        )
        .optional()?)
}

impl Store {
    /// Gives a drawer a folder besides its root. The folder is given absolute or relative to the house and is
    /// kept relative to the house.
    ///
    /// # Errors
    /// Returns an error when the drawer does not exist or is the personal one, the path is not clean, the folder
    /// is outside the house, belongs to a drawer already, is the root of a drawer or of the house, or is inside a
    /// repository whose root is another folder.
    pub fn add_folder(&mut self, drawer: &str, given: &str) -> Result<FolderInfo> {
        let home = self.home.clone();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = drawer::resolve(&tx, drawer)?;
        let class: String =
            tx.query_row("SELECT class FROM drawer WHERE id = ?1", [&id], |row| {
                row.get(0)
            })?;
        if class == "personal" {
            return Err(Error::Refused(
                "the personal drawer has no folders: it has no path, and what is personal is reached with --drawer personal"
                    .to_owned(),
            ));
        }
        let path = match parse(&home, given)? {
            Given::Root => ".".to_owned(),
            Given::Below(path) => path,
            Given::Outside => {
                return Err(Error::Refused(format!(
                    "the folder '{}' is outside the house: a folder of a drawer must be inside it",
                    given.escape_debug()
                )));
            }
        };
        if let Some(owner) = root_owner(&tx, &path)? {
            return Err(Error::Refused(format!(
                "the folder '{path}' is the root of the drawer '{owner}' and cannot be a folder of another"
            )));
        }
        if let Some(owner) = folder_owner(&tx, &path)? {
            return Err(Error::Refused(format!(
                "the folder '{path}' already belongs to the drawer '{owner}'; take it away from there first"
            )));
        }
        let place = home.join(&path);
        if let Some(root) = context::repository_below(&home, &place)
            && root != place
        {
            let shown = root
                .strip_prefix(&home)
                .map_or_else(|_| root.display().to_string(), |r| r.display().to_string());
            return Err(Error::Refused(format!(
                "the folder '{path}' is inside the repository '{shown}': a drawer comes from the root of its repository, so give '{shown}' instead"
            )));
        }
        tx.execute(
            "INSERT INTO drawer_folder (drawer, path) VALUES (?1, ?2)",
            (&id, &path),
        )?;
        tx.commit()?;
        Ok(FolderInfo { path, drawer: id })
    }

    /// Takes a folder away from a drawer.
    ///
    /// # Errors
    /// Returns an error when the drawer does not exist, the path is not clean, or the folder is not one of that
    /// drawer; the error names the drawer.
    pub fn remove_folder(&mut self, drawer: &str, given: &str) -> Result<FolderInfo> {
        let home = self.home.clone();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = drawer::resolve(&tx, drawer)?;
        let path = match parse(&home, given)? {
            Given::Root => ".".to_owned(),
            Given::Below(path) => path,
            Given::Outside => given.to_owned(),
        };
        let removed = tx.execute(
            "DELETE FROM drawer_folder WHERE drawer = ?1 AND path = ?2",
            (&id, &path),
        )?;
        if removed == 0 {
            let whose = folder_owner(&tx, &path)?.map_or_else(String::new, |owner| {
                format!("; it belongs to the drawer '{owner}'")
            });
            return Err(Error::Refused(format!(
                "'{}' is not a folder of the drawer '{id}'{whose}; `kioku admin drawer folder list {id}` shows its folders",
                path.escape_debug()
            )));
        }
        tx.commit()?;
        Ok(FolderInfo { path, drawer: id })
    }

    /// Lists the extra folders of every drawer, or of one, in the order of their paths.
    ///
    /// # Errors
    /// Returns an error when the drawer does not exist or the database cannot be read.
    pub fn folders(&self, drawer: Option<&str>) -> Result<Vec<FolderInfo>> {
        let id = drawer
            .map(|token| drawer::resolve(&self.conn, token))
            .transpose()?;
        let mut statement = self.conn.prepare(
            "SELECT path, drawer FROM drawer_folder WHERE ?1 IS NULL OR drawer = ?1 ORDER BY path",
        )?;
        let rows = statement.query_map([id], |row| {
            Ok(FolderInfo {
                path: row.get(0)?,
                drawer: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_typed_by_a_person_is_read_relative_or_absolute() {
        let home = Path::new("/nowhere/house");
        let below = Some(Given::Below("misc/x".to_owned()));
        assert_eq!(parse(home, "misc/x").ok(), below);
        assert_eq!(parse(home, "/nowhere/house/misc/x").ok(), below);
        assert_eq!(parse(home, "/nowhere/house").ok(), Some(Given::Root));
        assert_eq!(parse(home, ".").ok(), Some(Given::Root));
        assert_eq!(parse(home, "/nowhere/elsewhere").ok(), Some(Given::Outside));
        assert_eq!(parse(home, "/nowhere/housed/x").ok(), Some(Given::Outside));
    }

    #[test]
    fn a_folder_badly_written_is_not_read() {
        let home = Path::new("/nowhere/house");
        for text in [
            "", "..", "a/../b", "a//b", "a/", "./a", "/", "/a//b", "/a/", "/a/./b", "/a/../b",
            "/a\\b",
        ] {
            assert!(parse(home, text).is_err(), "{text:?}");
        }
    }
}
