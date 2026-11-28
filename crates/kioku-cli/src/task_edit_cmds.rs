//! `kioku edit`: the answer says what changed, and the rung of the session follows the task unless the edit made it an
//! area, which nobody holds.

use crate::failure::Failure;
use crate::notes::say;
use crate::rung::{self, How};
use crate::session::{locate_home, required_agent};
use crate::task_args::TaskCommand;
use crate::task_edit_args::NameArg;
use kioku_core::render_task::edited_report;
use kioku_core::{EditTask, NameChange, Store};
use std::io::Write;

/// Edits a task.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let TaskCommand::Edit {
        task,
        title,
        why,
        description,
        name,
        reason,
        done_when,
        decision,
        after,
        drop_after,
        ok,
        area,
    } = command
    else {
        return Ok(());
    };
    let caller = required_agent()?;
    let mut store = Store::open(&locate_home()?)?;
    let edit = EditTask {
        title: title.as_deref(),
        why: why.as_deref(),
        description: description.as_deref(),
        name: match name {
            NameArg::Keep => NameChange::Keep,
            NameArg::Set(name) => NameChange::Set(name),
            NameArg::Clear => NameChange::Clear,
        },
        reason,
        done_when: done_when.as_deref(),
        decision: *decision,
        after,
        drop_after,
        ok: ok.as_deref(),
        area: *area,
    };
    let edited = store.edit_task(&caller, task, &edit)?;
    say(out, &edited_report(&edited))?;
    if edited.changes.iter().any(|change| change.field == "area") {
        rung::release_area(out, &store, &edited.id)
    } else {
        rung::finish(out, &store, &edited.id, How::Touch)
    }
}
