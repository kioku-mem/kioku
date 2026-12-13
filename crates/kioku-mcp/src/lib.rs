//! Local MCP server of Kioku: tools named for what they are for, each of which runs one command of the terminal
//! program, and a generic one for the other commands, over the standard input and output.

mod announce;
mod catalog;
mod command;
mod fields;
mod gate;
mod handler;
mod line;
mod outcome;
mod panics;
mod serve;
mod spec;
mod tools_read;
mod tools_session;
mod tools_task;
mod tools_write;

pub use serve::run;
