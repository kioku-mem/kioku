//! Runs one command of the terminal program on the pool of tasks that may block, with its outputs kept in memory.

use crate::outcome::{self, Ran};
use crate::spec::Run;
use rmcp::model::CallToolResult;
use std::ffi::OsString;
use std::io::Cursor;
use std::sync::Arc;

/// Runs the command with the words and the input of the call, in the session the call gives (explicit `session`
/// argument first, then validated MCP metadata such as `OpenCode`'s `ai.opencode/sessionID`), or else, when nobody
/// gives one, in the session of the server. The house and the caller come from the environment of this process, and
/// the terminal library reads them itself.
fn blocking(run: Run, meta_session: Option<&str>, own: &str) -> Ran {
    let args: Vec<OsString> = run.args.into_iter().map(OsString::from).collect();
    let mut input = Cursor::new(run.input.unwrap_or_default().into_bytes());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let given = run.session.as_deref().or(meta_session);
    let sessions = (given, own);
    let code = kioku_cli::served::run_served(sessions, &args, &mut input, &mut out, &mut err);
    (code, out, err)
}

/// Runs the command on a thread that may block (the core waits on SQLite) and turns what it did into a result.
pub async fn execute(run: Run, meta_session: Option<String>, own: Arc<str>) -> CallToolResult {
    outcome::settle(
        tokio::task::spawn_blocking(move || blocking(run, meta_session.as_deref(), &own)).await,
    )
}
