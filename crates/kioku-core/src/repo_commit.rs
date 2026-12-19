//! Whether a commit exists in the repository of a drawer: a task closed as done with a commit proof is closed only
//! with a commit that is there. git is asked with a clean environment and a time limit, and a refusal is never silent.

use crate::context::{GIT_PATIENCE, repository_root};
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::TaskRow;
use rusqlite::{Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The most candidates of a short hash that are looked at; more than that is ambiguous anyway.
const MOST_CANDIDATES: usize = 8;

/// The repository nearest to the folder of a drawer, looking up from it and no higher than the house. `None` when the
/// drawer has no folder or no repository.
pub(crate) fn repository_of(
    conn: &Connection,
    home: &Path,
    drawer: &str,
) -> Result<Option<PathBuf>> {
    let path: Option<String> = conn
        .query_row("SELECT path FROM drawer WHERE id = ?1", [drawer], |row| {
            row.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten();
    let Some(path) = path else {
        return Ok(None);
    };
    let Ok(home) = std::fs::canonicalize(home) else {
        return Ok(None);
    };
    let Ok(folder) = std::fs::canonicalize(home.join(path)) else {
        return Ok(None);
    };
    if !folder.starts_with(&home) {
        return Ok(None);
    }
    Ok(repository_root(&folder, Some(&home)))
}

/// Runs git in `dir` with a clean environment and the usual time limit; `None` when git is missing, fails or is
/// too slow. Long paths are allowed, because on Windows git refuses a path past 260 letters unless it is told so.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut child = Command::new("git")
        .args(args)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.longpaths")
        .env("GIT_CONFIG_VALUE_0", "true")
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env_remove("GIT_NAMESPACE")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return None,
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
    Some(text)
}

/// How many of the objects whose hash starts with `hash` are commits, or `None` when git could not tell.
fn commits_starting_with(repository: &Path, hash: &str) -> Option<usize> {
    let lowered = hash.to_ascii_lowercase();
    if !lowered.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Some(0);
    }
    let wanted = format!("--disambiguate={lowered}");
    let found = git(repository, &["rev-parse", &wanted])?;
    let mut commits: usize = 0;
    for candidate in found.lines().take(MOST_CANDIDATES) {
        let kind = git(repository, &["cat-file", "-t", candidate.trim()])?;
        if kind.trim() == "commit" {
            commits = commits.saturating_add(1);
        }
    }
    Some(commits)
}

fn refusal(what: &str) -> Error {
    Error::Refused(format!(
        "{what}; the task was not closed. Give the commit that did the work, or close it as abandoned with --abandoned"
    ))
}

/// Checks the proof of a task that is closed as done: when the proof is a commit hash, that commit must exist in the
/// repository of the drawer of the task, whether or not the task has a `done_when` condition.
///
/// # Errors
/// Returns a refusal when the drawer has no repository, git cannot be asked, or the commit is not there.
pub(crate) fn check_close(
    conn: &Connection,
    home: &Path,
    row: &TaskRow,
    result: &str,
    proof: Option<&str>,
) -> Result<()> {
    let Some(hash) = proof.and_then(|text| text.strip_prefix("commit ")) else {
        return Ok(());
    };
    if result != "done" {
        return Ok(());
    }
    let shown = escape_line(hash);
    let Some(repository) = repository_of(conn, home, &row.drawer)? else {
        return Err(Error::Refused(format!(
            "the commit {shown} cannot be checked: drawer {} has no git repository, so no commit exists for it; the task was not closed. Give the number of a memory or the path of an existing file as --proof, or close it as abandoned with --abandoned",
            row.drawer
        )));
    };
    match commits_starting_with(&repository, hash) {
        None => Err(refusal(&format!(
            "git did not answer in time or failed, so the commit {shown} could not be checked"
        ))),
        Some(0) => Err(refusal(&format!(
            "the commit {shown} does not exist in the repository of drawer {}",
            row.drawer
        ))),
        Some(1) => Ok(()),
        Some(_) => Err(refusal(&format!(
            "the commit {shown} is ambiguous in the repository of drawer {}: give more letters",
            row.drawer
        ))),
    }
}
