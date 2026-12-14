//! The rung of a session: the task where it goes. The command that touches a task notes it in the notes of the
//! session, when the caller has one; the person and the model never write it.

use crate::failure::Failure;
use crate::notes::say;
use crate::nucleus_disk::Folder;
use crate::session::{declared_session, required_agent};
use kioku_core::Store;
use std::io::Write;

/// How a command notes the rung.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum How {
    /// The task is the rung unless a take fixed another one.
    Touch,
    /// A take: the task is the rung until another take moves it.
    Fix,
}

/// Notes the task as the rung of the session of the caller. Without a session nothing is written, and an idea, or a task that waits for the owner and the caller
/// does not hold, is never a rung. A rung that cannot be kept never fails the command that worked: it is said in a note.
///
/// # Errors
/// Returns the failure of writing the output.
pub(crate) fn finish(
    out: &mut dyn Write,
    store: &Store,
    task: &str,
    how: How,
) -> Result<(), Failure> {
    let Some(session) = declared_session() else {
        return Ok(());
    };
    // an idea and an area are never where a session goes: nobody holds them
    if store.is_idea(task).unwrap_or(false) || store.is_area(task).unwrap_or(false) {
        return Ok(());
    }
    // a task that the owner holds is not where a session goes: the session never took it
    if let Ok(caller) = required_agent()
        && store
            .is_owner_task_of_another(task, &caller)
            .unwrap_or(false)
    {
        return Ok(());
    }
    let told = match Folder::of(store.home()) {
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

/// Says, after a memory or a note fell in an open task that nobody holds, the order that takes it: such a task is in
/// progress for nobody, and the brief of the next session has no row that says so. Writing does not take: a take
/// parks what the caller holds in the drawer. A task that cannot be read says nothing.
///
/// # Errors
/// Returns the failure of writing the output.
pub(crate) fn unheld(out: &mut dyn Write, store: &Store, task: &str) -> Result<(), Failure> {
    if !store.is_unheld(task).unwrap_or(false) {
        return Ok(());
    }
    say(
        out,
        &format!("nobody holds {task} | when you work on it: kioku take {task}\n"),
    )
}

/// A task that the caller handed over to another agent is no longer where the session goes: when the rung of the
/// session of the caller is that task, it is taken away and the answer says so. Other sessions keep what they noted.
/// Without a session, or with a rung that is another task, nothing is written. Like `finish`, it never fails the
/// command that worked.
///
/// # Errors
/// Returns the failure of writing the output.
pub(crate) fn release(
    out: &mut dyn Write,
    store: &Store,
    task: &str,
    to: &str,
) -> Result<(), Failure> {
    drop_rung(out, store, task, &format!("{task} went to {to}"))
}

/// A task that an edit made an area is no longer where the session goes, because nobody holds an area: like `release`,
/// when the rung of the session of the caller is that task, it is taken away and the answer says so.
///
/// # Errors
/// Returns the failure of writing the output.
pub(crate) fn release_area(out: &mut dyn Write, store: &Store, task: &str) -> Result<(), Failure> {
    drop_rung(out, store, task, &format!("{task} is an area now"))
}

fn drop_rung(out: &mut dyn Write, store: &Store, task: &str, why: &str) -> Result<(), Failure> {
    let Some(session) = declared_session() else {
        return Ok(());
    };
    let Ok(folder) = Folder::of(store.home()) else {
        return Ok(());
    };
    let there = folder
        .notes(&session)
        .is_ok_and(|notes| notes.rung.as_ref().is_some_and(|rung| rung.task == task));
    if !there {
        return Ok(());
    }
    let told = folder.change_anyway(&session, |notes| {
        if notes.rung.as_ref().is_some_and(|rung| rung.task == task) {
            notes.rung = None;
        }
    });
    let line = told.map_or_else(
        || format!("rung none | {why}\n"),
        |why| format!("note: the rung of this session was not kept: {why}\n"),
    );
    say(out, &line)
}
