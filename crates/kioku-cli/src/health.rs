//! The `kioku health` command: one line that says whether the memory works.

use crate::failure::{Failure, NO_HOME, REFUSED};
use crate::notes::say;
use crate::session::{locate_home, required_agent};
use crate::way;
use kioku_core::render::escape_line;
use kioku_core::{Health, Store, Verdict};
use std::io::Write;

pub(crate) fn unreachable(cause: &str) -> Failure {
    Failure::answer(
        NO_HOME,
        format!(
            "kioku unreachable | {} | {}",
            escape_line(cause),
            way::UNREACHABLE
        ),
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

#[cfg(test)]
mod tests {
    use super::*;

    // the line has the first part and the cause as before, and the way as its last part.
    #[test]
    fn the_line_keeps_its_first_part_and_ends_with_the_way() {
        let failure = unreachable("no house found: set KIOKU_HOME");
        assert_eq!(failure.code, NO_HOME);
        assert!(failure.whole);
        assert_eq!(
            failure.message,
            format!(
                "kioku unreachable | no house found: set KIOKU_HOME | {}",
                way::UNREACHABLE
            )
        );
    }

    // a cause that carries the separator itself stays whole in the middle, and the way is still the last part.
    #[test]
    fn a_cause_with_the_separator_stays_whole_and_the_way_stays_last() {
        let failure = unreachable("KIOKU_HOME points to /x | y, which is not a folder that exists");
        let parts: Vec<&str> = failure.message.split(" | ").collect();
        assert_eq!(parts.len(), 4);
        assert_eq!(parts.first(), Some(&"kioku unreachable"));
        assert_eq!(parts.last(), Some(&way::UNREACHABLE));
    }

    // a line break or an escape in the cause does not make another line or a control byte.
    #[test]
    fn a_hostile_cause_makes_one_line_without_control_bytes() {
        let failure = unreachable("a\nkioku unreachable | fake\x1b[31m");
        assert_eq!(failure.message.lines().count(), 1);
        assert!(!failure.message.chars().any(char::is_control));
        assert!(failure.message.ends_with(way::UNREACHABLE));
    }
}
