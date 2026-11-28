//! What an edit does to the done-when of a task and to the memory it comes from.

use crate::task::TaskRow;
use crate::task_edit::{Changed, EditTask};

/// The changes an edit makes to the done-when: none when the task already says what is asked for.
pub(crate) fn changes(row: &TaskRow, edit: &EditTask<'_>) -> Vec<Changed> {
    let mut found = Vec::new();
    if let Some(text) = edit
        .done_when
        .filter(|text| Some(*text) != row.done_when.as_deref())
    {
        found.push(Changed {
            field: "done-when",
            before: row.done_when.clone(),
            after: Some(text.to_owned()),
        });
    }
    found
}
