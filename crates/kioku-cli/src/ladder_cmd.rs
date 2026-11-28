//! `kioku ladder`: where the session goes, with its work, its steps and the decisions of its line. It only reads.

use crate::failure::Failure;
use crate::notes::say;
use crate::nucleus_disk::Folder;
use crate::session::{declared_session, locate_home, required_agent};
use kioku_core::Store;
use kioku_core::render_ladder::{ladder_report, no_rung_report};
use std::io::Write;
use std::path::Path;

/// The rung of the session of the caller, as the notes of the session say; `None` without a session or without a
/// rung. The notes are read, never changed, and a closed session is read from its archive.
fn session_rung(home: &Path) -> Result<Option<String>, Failure> {
    let Some(session) = declared_session() else {
        return Ok(None);
    };
    let notes = Folder::of(home)?.peek(&session)?;
    Ok(notes.rung.map(|rung| rung.task))
}

/// Shows the ladder of `task`, or of the rung of the session when no task is given.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(task: Option<&str>, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let store = Store::open(&home)?;
    let (rung, given) = match task {
        Some(task) => (Some(task.to_owned()), true),
        None => (session_rung(&home)?, false),
    };
    let Some(rung) = rung else {
        store.agent(&caller)?;
        return say(out, &no_rung_report());
    };
    let ladder = store.ladder(&caller, &rung)?;
    say(out, &ladder_report(&ladder, given))
}
