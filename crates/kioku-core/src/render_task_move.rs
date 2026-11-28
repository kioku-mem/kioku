//! Telling what a move did: the task, the parent it left, the parent it went to and where to see the history.

use crate::task_move::Moved;
use std::fmt::Write as _;

/// What a move says: a line with the task and the two parents, with the two drawers when the parent is of another
/// drawer, and the way to see the history.
#[must_use]
pub fn moved_report(moved: &Moved) -> String {
    let from = moved.from.as_deref().unwrap_or("none");
    let mut text = format!("moved {} | from {from} to {}", moved.id, moved.to);
    if let Some((own, parent)) = &moved.across {
        write!(text, " | across drawers {own} to {parent}").ok();
    }
    text.push('\n');
    text.push_str(&crate::render_task_edit::proof_line(moved.phrase));
    writeln!(
        text,
        "see the whole history with: kioku history {}",
        moved.id
    )
    .ok();
    text
}
