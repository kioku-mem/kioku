//! The `kioku health` command: one line that says whether the memory works.

use crate::failure::{Failure, NO_HOME, REFUSED};
use crate::notes::say;
use crate::session::{locate_home, required_agent};
use kioku_core::render::escape_line;
use kioku_core::{Health, Store, Verdict};
use std::io::Write;

pub(crate) fn unreachable(cause: &str) -> Failure {
    Failure::answer(
        NO_HOME,
        format!("kioku unreachable | {}", escape_line(cause)),
    )
}

pub(crate) fn ok_line(health: &Health) -> String {
    let read_only = if health.read_only { " | read only" } else { "" };
    format!(
        "kioku ok{read_only} | memories {} | current {} | jots {}",
        health.memories, health.current, health.jots
    )
}

/// Says whether the memory works, in one line: 0 when it does, 1 when a step fails, 3 when it does not answer.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(out: &mut dyn Write) -> Result<(), Failure> {
    let home = locate_home().map_err(|failure| unreachable(&failure.message))?;
    let mut store = Store::open(&home).map_err(|error| unreachable(&error.to_string()))?;
    let caller = required_agent()?;
    match store
        .health(&caller)
        .map_err(|error| unreachable(&error.to_string()))?
    {
        Verdict::Ok(health) => say(out, &format!("{}\n", ok_line(&health))),
        Verdict::Fails(fault) => Err(Failure::answer(
            REFUSED,
            format!("kioku fails | {} | {}", fault.step(), fault.cause()),
        )),
    }
}
