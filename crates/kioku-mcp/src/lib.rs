//! Local MCP server of Kioku: one tool that runs one command of the terminal program, over the standard input and
//! output.

mod announce;
mod arguments;
mod command;
mod gate;
mod handler;
mod outcome;
mod panics;
mod serve;

pub use serve::run;
