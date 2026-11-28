//! The rung of a session: the task where it goes. The command that touches a task notes it in the notes of the
//! session, when the caller has one; the person and the model never write it.

use crate::failure::Failure;
use crate::notes::say;
use crate::nucleus_disk::Folder;
use crate::session::declared_session;
use std::io::Write;
use std::path::Path;

/// How a command notes the rung.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum How {
    /// The task is the rung unless a take fixed another one.
    Touch,
    /// A take: the task is the rung until another take moves it.
    Fix,
}

/// Notes the task as the rung of the session of the caller. Without a session nothing is written. A rung that
/// cannot be kept never fails the command that worked: it is said in a note.
///
/// # Errors
/// Returns the failure of writing the output.
pub(crate) fn finish(
    out: &mut dyn Write,
    home: &Path,
    task: &str,
    how: How,
) -> Result<(), Failure> {
    let Some(session) = declared_session() else {
        return Ok(());
    };
    let told = match Folder::of(home) {
        Ok(folder) => folder.change_anyway(&session, |notes| {
            notes.note_rung(task, how == How::Fix);
        }),
        Err(failure) => Some(failure.message),
    };
    match told {
        Some(why) => say(
            out,
            &format!("note: the rung of this session was not kept: {why}\n"),
        ),
        None => Ok(()),
    }
}
