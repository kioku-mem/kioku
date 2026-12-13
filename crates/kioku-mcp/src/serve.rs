//! Serves the tool on the standard input and output until the client closes its pipe.

use crate::handler::Kioku;
use crate::panics;
use rmcp::ServiceExt;
use rmcp::service::ServerInitializeError;
use std::io::Write;

/// Status for a server that stopped for a reason of its own.
const FAILED: u8 = 1;

/// Writes one line on the error output about a failure that is not a normal end, and returns the failing status.
fn failed(what: &str) -> u8 {
    writeln!(std::io::stderr(), "kioku-mcp: {what}").ok();
    FAILED
}

/// Serves until the pipe closes. A pipe closed before `initialize` is a normal end, like any other close.
async fn serve() -> u8 {
    match Kioku::new().serve(rmcp::transport::stdio()).await {
        Ok(running) => match running.waiting().await {
            Ok(_) => 0,
            Err(error) => failed(&error.to_string()),
        },
        Err(ServerInitializeError::ConnectionClosed(_)) => 0,
        Err(error) => failed(&error.to_string()),
    }
}

/// Runs the server on the standard input and output and returns the exit status. When the pipe closes with a call
/// in flight the runtime is dropped, which waits for that call to end: it is never abandoned.
#[must_use]
pub fn run() -> u8 {
    panics::silence();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => return failed(&error.to_string()),
    };
    let status = runtime.block_on(serve());
    drop(runtime);
    status
}
