//! Telling what a task says of when it is done: the lines `show` adds to the card of a task. What people wrote comes
//! out with its control characters escaped.

use crate::render::escape_line;
use crate::task_show::TaskView;
use std::fmt::Write as _;

/// The lines of the card that tell the done-when of a task; a task without one has none.
pub(crate) fn rod_lines(view: &TaskView) -> String {
    let mut text = String::new();
    if let Some(rod) = &view.done_when {
        writeln!(text, "done when: {}", escape_line(rod)).ok();
    }
    text
}
