//! Telling what the closed tasks left to put away, or what was put away.

use crate::archive_closed::ClosedLeftovers;
use std::fmt::Write as _;

/// The line of the whole house, that starts with `verb`, and a line for each drawer.
fn counts(verb: &str, found: &[ClosedLeftovers]) -> String {
    let memories: i64 = found.iter().map(|one| one.memories).sum();
    let jots: i64 = found.iter().map(|one| one.jots).sum();
    let mut text = format!("{verb} | memories {memories} | jots {jots}\n");
    for one in found {
        writeln!(
            text,
            "drawer {} | memories {} | jots {}",
            one.drawer, one.memories, one.jots
        )
        .ok();
    }
    text
}

/// What would be put away, and how to do it.
#[must_use]
pub fn leftovers_report(found: &[ClosedLeftovers]) -> String {
    let mut text = counts("would archive what the closed tasks left", found);
    text.push_str(if found.is_empty() {
        "nothing to do\n"
    } else {
        "nothing was changed: add --apply to do it\n"
    });
    text
}

/// What was put away.
#[must_use]
pub fn archived_report(found: &[ClosedLeftovers]) -> String {
    counts("archived what the closed tasks left", found)
}
