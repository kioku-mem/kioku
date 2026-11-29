//! Entry point of the `kioku-mcp` program.

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(kioku_mcp::run())
}
