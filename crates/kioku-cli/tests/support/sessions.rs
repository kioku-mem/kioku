//! Helpers for the tests of the notes of a session and of the tasks a session holds.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use std::error::Error;
use std::fs::OpenOptions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The folder where the house keeps the notes of its sessions.
pub fn folder(sandbox: &Sandbox) -> PathBuf {
    sandbox.house().join(".kioku").join("session")
}

/// Runs the program as `agent` (or with none) in `session` (or with none).
pub fn go(
    sandbox: &Sandbox,
    agent: Option<&str>,
    session: Option<&str>,
    args: &[&str],
) -> Result<Out, Box<dyn Error>> {
    let mut run = sandbox.kioku(args);
    if let Some(agent) = agent {
        run = run.agent(agent);
    }
    if let Some(session) = session {
        run = run.session(session);
    }
    run.run()
}

/// Runs the program as `agent` in `session` and checks the exit code.
pub fn said_in(
    sandbox: &Sandbox,
    agent: &str,
    session: &str,
    code: i32,
    args: &[&str],
) -> Result<Out, Box<dyn Error>> {
    let out = go(sandbox, Some(agent), Some(session), args)?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    Ok(out)
}

/// The permission bits of a file or a folder.
pub fn mode(path: &Path) -> Result<u32, Box<dyn Error>> {
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o777)
}

/// Makes a file look as if it was written `hours` hours ago.
pub fn age(path: &Path, hours: u64) -> Result<(), Box<dyn Error>> {
    let then = SystemTime::now()
        .checked_sub(Duration::from_hours(hours))
        .ok_or("that time is before the epoch")?;
    OpenOptions::new()
        .write(true)
        .open(path)?
        .set_modified(then)?;
    Ok(())
}

/// The names of what a folder holds, sorted; nothing when the folder is not there.
pub fn names(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir).map_or_default(|entries| {
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    });
    found.sort();
    found
}

/// The first line of what a run said.
pub fn first_line(out: &Out) -> &str {
    out.stdout.lines().next().unwrap_or_default()
}

/// The rung that `kioku session show` tells for the session, `none` when there is none.
pub fn rung(sandbox: &Sandbox, session: &str) -> Result<String, Box<dyn Error>> {
    let out = said_in(sandbox, "bo", session, 0, &["session", "show"])?;
    Ok(first_line(&out)
        .rsplit_once("| rung ")
        .map_or_default(|(_, rung)| rung.to_owned()))
}

/// Whether the program can read a file that has no permission at all (it runs as a user that ignores permissions).
pub fn ignores_permissions(dir: &Path) -> Result<bool, Box<dyn Error>> {
    let probe = dir.join("probe");
    std::fs::write(&probe, b"x")?;
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o0))?;
    let readable = std::fs::read(&probe).is_ok();
    std::fs::remove_file(&probe)?;
    Ok(readable)
}
