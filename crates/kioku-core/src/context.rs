//! Reading the place the caller is in: which folder of the house stands for it, and the commit of its repository.

use crate::connection::Store;
use crate::drawer::by_path;
use crate::error::Result;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long git may take to answer before it is given up on.
pub(crate) const GIT_PATIENCE: Duration = Duration::from_secs(5);

/// What is known about where the caller stands.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Place {
    /// The folder that stands for the caller, relative to the house (`.` for the house itself), or `None`
    /// outside of the house.
    pub relative: Option<String>,
    /// The commit at the head of the repository the caller is in, when there is one.
    pub commit: Option<String>,
}

fn relative_to(home: &Path, base: &Path) -> Option<String> {
    let rest = base.strip_prefix(home).ok()?;
    if rest.as_os_str().is_empty() {
        return Some(".".to_owned());
    }
    let parts: Option<Vec<&str>> = rest
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect();
    parts.map(|parts| parts.join("/"))
}

/// The nearest folder at or above `start` that holds a `.git` entry, looking no higher than `limit` when given.
pub(crate) fn repository_root(start: &Path, limit: Option<&Path>) -> Option<PathBuf> {
    for dir in start.ancestors() {
        if dir.join(".git").exists() {
            return Some(dir.to_path_buf());
        }
        if limit.is_some_and(|limit| dir == limit) {
            return None;
        }
    }
    None
}

/// The root of the repository that holds `dir`, a folder below `home`: the nearest folder at or above `dir` that
/// has a `.git` entry, never `home` itself or anything above it. `dir` need not exist.
#[must_use]
pub fn repository_below(home: &Path, dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .take_while(|folder| *folder != home && folder.starts_with(home))
        .find(|folder| folder.join(".git").exists())
        .map(Path::to_path_buf)
}

fn is_hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Asks git for the commit at the head of the repository in `dir`. Any failure gives `None`. Long paths are allowed,
/// because on Windows git refuses a path past 260 letters unless it is told so.
fn head_commit(dir: &Path) -> Option<String> {
    let mut child = Command::new("git")
        .args(["rev-parse", "--verify", "--quiet", "HEAD"])
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.longpaths")
        .env("GIT_CONFIG_VALUE_0", "true")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                break;
            }
            Ok(None) if started.elapsed() < GIT_PATIENCE => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                child.kill().ok();
                child.wait().ok();
                return None;
            }
        }
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    let hash = text.trim();
    is_hash(hash).then(|| hash.to_owned())
}

/// Where the caller stands: its folder and the house, both resolved, the root of the repository it is in and the folder
/// that stands for it when no drawer is found above it.
struct Located {
    home: PathBuf,
    cwd: PathBuf,
    root: Option<PathBuf>,
    relative: Option<String>,
}

fn locate(home: &Path, cwd: &Path) -> Located {
    let home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    let cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    let inside = cwd.starts_with(&home);
    let limit = inside.then_some(home.as_path());
    let root = repository_root(&cwd, limit);
    let relative = relative_to(&home, root.as_deref().unwrap_or(&cwd));
    Located {
        home,
        cwd,
        root,
        relative,
    }
}

/// The folders where a drawer is looked for, nearest first: the folder of the caller and each one above it, up to the
/// root of its repository (which is looked at too) and never as far as the root of the house.
fn candidates(at: &Located) -> Vec<String> {
    let mut found = Vec::new();
    for dir in at.cwd.ancestors() {
        if dir == at.home {
            break;
        }
        found.extend(relative_to(&at.home, dir));
        if at.root.as_deref() == Some(dir) {
            break;
        }
    }
    found
}

impl Store {
    /// The folder that stands for `cwd`, relative to the house: the folder of the nearest drawer at or above `cwd`
    /// (see `candidates`), or, when there is none, the root of the repository `cwd` is in, or the folder itself
    /// outside of a repository. `None` outside of the house. The drawer of the folder is then found by exact path.
    /// While the house has no drawer of a repository, every folder that no drawer holds is the root of the house,
    /// inside the house or outside of it: with home as the only drawer to write to, there is nothing to guess.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn site(&self, cwd: &Path) -> Result<Option<String>> {
        self.site_of(&locate(self.home(), cwd))
    }

    /// Whether `cwd` stands for the root of the house only because no drawer holds it: the house has no drawer of a
    /// repository, and `cwd` is not the root of the house.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn by_default(&self, cwd: &Path) -> Result<bool> {
        let at = locate(self.home(), cwd);
        let root = at.relative.as_deref() == Some(".");
        Ok(!root && self.site_of(&at)?.as_deref() == Some("."))
    }

    fn site_of(&self, at: &Located) -> Result<Option<String>> {
        for folder in candidates(at) {
            if by_path(&self.conn, &folder)?.is_some() {
                return Ok(Some(folder));
            }
        }
        let repositories: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM drawer WHERE class = 'repo')",
            [],
            |row| row.get(0),
        )?;
        if repositories {
            Ok(at.relative.clone())
        } else {
            Ok(Some(".".to_owned()))
        }
    }

    /// Looks at where `cwd` is: its `site`, and the commit at the head of the repository it is in, when there is one.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn place(&self, cwd: &Path) -> Result<Place> {
        let at = locate(self.home(), cwd);
        let relative = self.site_of(&at)?;
        let commit = at.root.and_then(|_| head_commit(&at.cwd));
        Ok(Place { relative, commit })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_have_the_shape_of_a_commit() {
        assert!(is_hash(&"a".repeat(40)));
        assert!(is_hash(&"0".repeat(64)));
        assert!(!is_hash(&"A".repeat(40)));
        assert!(!is_hash("abc"));
        assert!(!is_hash(&"g".repeat(40)));
    }

    #[test]
    fn paths_are_taken_relative_to_the_house() {
        let home = Path::new("/h");
        assert_eq!(relative_to(home, Path::new("/h")).as_deref(), Some("."));
        assert_eq!(
            relative_to(home, Path::new("/h/a/b")).as_deref(),
            Some("a/b")
        );
        assert_eq!(relative_to(home, Path::new("/x")), None);
    }
}
