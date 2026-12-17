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

/// The work of the moment: the line goes to the file when there is a file and a session, and the answer is always empty.
pub(crate) fn work(work: &Work<'_>) -> Outcome {
    let file = std::env::var_os(ENV_FILE_VAR).filter(|path| !path.is_empty());
    if let (Some(file), Some(session)) = (file, work.fields.session.as_deref()) {
        drop(append(&file, session));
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
