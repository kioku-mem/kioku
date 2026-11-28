//! The refusal of an edit that changes nothing: what it says depends on what was asked.

use crate::error::Error;
use crate::task::TaskRow;
use crate::task_decision::DecisionChange;
use crate::task_edit::{EditTask, NameChange};

/// Whether the only thing an edit asks for is the memory.
fn lone_decision(edit: &EditTask<'_>) -> bool {
    edit.title.is_none()
        && edit.why.is_none()
        && edit.description.is_none()
        && edit.name == NameChange::Keep
        && edit.done_when.is_none()
}

pub(crate) fn nothing_to_change(row: &TaskRow, edit: &EditTask<'_>) -> Error {
    let lone_removal = edit.name == NameChange::Clear
        && row.name.is_none()
        && edit.title.is_none()
        && edit.why.is_none()
        && edit.description.is_none()
        && edit.done_when.is_none()
        && edit.decision == DecisionChange::Keep;
    if lone_removal {
        return Error::Refused(format!(
            "task {} already has no name, so there is no name to take away",
            row.id
        ));
    }
    if edit.decision == DecisionChange::Clear && row.decision.is_none() && lone_decision(edit) {
        return Error::Refused(format!(
            "task {} has no decision, so there is none to take away",
            row.id
        ));
    }
    Error::Refused(format!(
        "task {} already says that: nothing was changed; see it with `kioku show {}`",
        row.id, row.id
    ))
}
