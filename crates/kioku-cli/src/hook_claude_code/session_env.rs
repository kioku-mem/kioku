//! `session-env`: leaves the session in the terminal of the agent. Claude Code gives its hooks the session in `session_id`
//! and puts no variable with it in the terminal; it runs the lines that a hook of `SessionStart` adds to the file that
//! `CLAUDE_ENV_FILE` names before each command of the terminal. The work appends one line `export KIOKU_SESSION=<id>`
//! there (it adds, never replaces), and only when the id is a session name, so nothing else that comes in the input
//! reaches a file that the platform runs. Without the variable or without a good id it writes nothing.

use crate::hook::Outcome;
use crate::hook_own::Work;
use crate::session::SESSION_VAR;
use serde_json::{Map, Value};
use std::ffi::OsStr;
use std::io::Write;

/// The variable with the file whose lines Claude Code runs before each command of the terminal.
const ENV_FILE_VAR: &str = "CLAUDE_ENV_FILE";

/// The work of the moment: the line goes to the file on Unix when there is a file and a session, and the answer is always
/// empty. On Windows `CLAUDE_ENV_FILE` is not available in PowerShell and Claude Code sets `CLAUDE_CODE_SESSION_ID` directly.
pub(crate) fn work(work: &Work<'_>) -> Outcome {
    let file = std::env::var_os(ENV_FILE_VAR).filter(|path| !path.is_empty());
    work_for(
        file.as_deref(),
        work.fields.session.as_deref(),
        cfg!(windows),
    )
}

fn work_for(file: Option<&OsStr>, session: Option<&str>, windows: bool) -> Outcome {
    if !windows && let (Some(file), Some(session)) = (file, session) {
        drop(append(file, session));
    }
    Outcome::Made(Value::Object(Map::new()))
}

fn append(file: &OsStr, session: &str) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(format!("export {SESSION_VAR}={session}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_does_not_write_posix_export_to_env_file() {
        let path =
            std::env::temp_dir().join(format!("kioku-session-env-win-{}", std::process::id()));
        std::fs::remove_file(&path).ok();
        let out = work_for(Some(path.as_os_str()), Some("sess-1"), true);
        assert!(matches!(out, Outcome::Made(Value::Object(map)) if map.is_empty()));
        assert!(!path.exists());
        let out = work_for(Some(path.as_os_str()), Some("sess-1"), false);
        assert!(matches!(out, Outcome::Made(Value::Object(map)) if map.is_empty()));
        assert_eq!(
            std::fs::read_to_string(&path).expect("written on unix"),
            "export KIOKU_SESSION=sess-1\n"
        );
        std::fs::remove_file(&path).ok();
    }
}
