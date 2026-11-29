//! Runs one command of the terminal program on the pool of tasks that may block, with its outputs kept in memory.

use crate::arguments::Request;
use crate::outcome::{self, Ran};
use rmcp::model::CallToolResult;
use std::ffi::OsString;
use std::io::Cursor;

/// Runs the command with the words and the input of the request. The house, the caller and the session come from
/// the environment of this process, and the terminal library reads them itself.
fn blocking(request: &Request) -> Ran {
    let args: Vec<OsString> = request.args.iter().map(OsString::from).collect();
    let mut input = Cursor::new(request.input.clone().unwrap_or_default().into_bytes());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = kioku_cli::run(&args, &mut input, &mut out, &mut err);
    (code, out, err)
}

/// Runs the command on a thread that may block (the core waits on SQLite) and turns what it did into a result.
pub async fn execute(request: Request) -> CallToolResult {
    outcome::settle(tokio::task::spawn_blocking(move || blocking(&request)).await)
}
