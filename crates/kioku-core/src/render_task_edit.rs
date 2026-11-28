//! Telling what an edit did: the task, the fields that changed, what each said before and what it says now. What
//! people wrote comes out with its control characters escaped.

use crate::render::escape_line;
use crate::render_task_order::edit_lines;
use crate::task_edit::Edited;
use crate::task_hand::Handed;
use std::fmt::Write as _;

/// The most letters of a text that the answer of an edit repeats; the history keeps it whole.
const SHOWN_LETTERS: usize = 300;

/// A text as the answer repeats it: cut by whole characters before it is escaped, so an escape is never left half
/// written, and `none` when there is no text.
fn shown(text: Option<&str>) -> String {
    let Some(text) = text else {
        return "none".to_owned();
    };
    if text.chars().nth(SHOWN_LETTERS).is_none() {
        return escape_line(text);
    }
    let kept: String = text.chars().take(SHOWN_LETTERS).collect();
    format!("{}...", escape_line(&kept))
}

fn fields(edited: &Edited) -> String {
    let mut named: Vec<&str> = edited.changes.iter().map(|change| change.field).collect();
    if !edited.added.is_empty() || !edited.dropped.is_empty() {
        named.push("after");
    }
    named.join(", ")
}

/// What an edit says: a line with the task and the fields that changed, what each said before and says now, and the
/// way to see the history.
#[must_use]
pub fn edited_report(edited: &Edited) -> String {
    let mut text = format!("edited {} | {}\n", edited.id, fields(edited));
    for change in &edited.changes {
        let label = change.field.replace('-', " ");
        writeln!(
            text,
            "{label} was: {}\n{label} now: {}",
            shown(change.before.as_deref()),
            shown(change.after.as_deref())
        )
        .ok();
    }
    if let Some(parent) = &edited.was_child_of {
        writeln!(text, "was a child of {}", escape_line(parent)).ok();
    }
    edit_lines(&mut text, &edited.added, &edited.dropped);
    writeln!(
        text,
        "see the whole history with: kioku history {}",
        edited.id
    )
    .ok();
    text
}

/// What handing a task over says: a line with the task, from whom to whom, and that it is parked, and how the
/// receiver goes on.
#[must_use]
pub fn handed_report(handed: &Handed) -> String {
    let from = handed
        .from
        .as_deref()
        .map_or_else(|| "nobody".to_owned(), escape_line);
    format!(
        "handed {} | from {from} to {} | parked\n{} goes on with: kioku take {}\n",
        handed.id,
        escape_line(&handed.to),
        escape_line(&handed.to),
        handed.id
    )
}
