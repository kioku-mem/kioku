//! Moving a task under another parent: the task goes with its children, its memories and its notes, and the parent may
//! be a task of another drawer; the task keeps its own drawer. The database keeps the rules too; this module checks
//! them first so that a refusal says its cause and the way forward.

use crate::agent::AgentInfo;
use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, MAX_REASON_BYTES, TaskRow};
use crate::task_area;
use crate::task_close_place::is_inside;
use crate::task_order_rules::check_work;
use crate::task_owner;
use crate::task_words;
use rusqlite::Connection;

/// What a move did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Moved {
    /// The id of the task.
    pub id: String,
    /// The parent it hung from, when it had one.
    pub from: Option<String>,
    /// The parent it hangs from now.
    pub to: String,
    /// The drawer of the task and the drawer of its new parent, when they are not the same drawer.
    pub across: Option<(String, String)>,
    /// The number of the decision that keeps the phrase of the owner, when one was given.
    pub phrase: Option<i64>,
}

pub(crate) fn is_personal(conn: &Connection, drawer: &str) -> Result<bool> {
    Ok(chain::class_of(conn, drawer)? == "personal")
}

/// Refuses a move between the personal drawer and the others, and a caller that may not write in one of the two.
fn check_drawers(
    conn: &Connection,
    info: &AgentInfo,
    row: &TaskRow,
    mother: &TaskRow,
) -> Result<()> {
    if is_personal(conn, &row.drawer)? != is_personal(conn, &mother.drawer)? {
        return Err(Error::Refused(format!(
            "task {} and task {} are not both personal: personal tasks are not mixed with the others, so neither hangs from the other",
            row.id, mother.id
        )));
    }
    task::check_may_write(conn, info, row)?;
    task::check_may_write(conn, info, mother)
}

/// Refuses a task that is closed or that another agent holds.
fn check_task(row: &TaskRow, caller: &str) -> Result<()> {
    if row.state == "closed" {
        return Err(task::closed(row));
    }
    match row
        .holder
        .as_deref()
        .filter(|holder| *holder != caller && !row.for_owner)
    {
        Some(holder) => Err(task::held_by(&row.id, holder)),
        None => Ok(()),
    }
}

/// The live task under `mother` that is the same task as `row`, when there is one.
fn twin_under(conn: &Connection, mother: &str, row: &TaskRow) -> Result<Option<String>> {
    let mut statement = conn.prepare(
        "SELECT id, title FROM task WHERE parent = ?1 AND state <> 'closed' AND id <> ?2 ORDER BY id",
    )?;
    let found = statement
        .query_map((mother, &row.id), |found| {
            Ok((found.get::<_, String>(0)?, found.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(found
        .into_iter()
        .find(|(_, title)| task_words::same(&row.title, title))
        .map(|(id, _)| id))
}

/// Refuses a parent that the task cannot hang from.
fn check_parent(conn: &Connection, row: &TaskRow, mother: &TaskRow) -> Result<()> {
    if mother.id == row.id {
        return Err(Error::Refused(format!(
            "task {} cannot hang from itself; choose another parent with --to <task>",
            row.id
        )));
    }
    if mother.state == "closed" {
        return Err(Error::Refused(format!(
            "task {} is closed, and nothing hangs from a closed task; reopen it with `kioku reopen {} --reason <why>` or choose another parent",
            mother.id, mother.id
        )));
    }
    if row.parent.as_deref() == Some(mother.id.as_str()) {
        return Err(Error::Refused(format!(
            "task {} already hangs from {}; there is nothing to move",
            row.id, mother.id
        )));
    }
    if is_inside(conn, &mother.id, &row.id)? {
        return Err(Error::Refused(format!(
            "task {mother} hangs from {task}, inside it, so moving {task} under {mother} would make a cycle; choose a parent that is not inside {task}",
            mother = mother.id,
            task = row.id
        )));
    }
    if let Some(twin) = twin_under(conn, &mother.id, row)? {
        return Err(Error::Refused(format!(
            "the same task is already alive under {}: {twin}; take it with `kioku take {twin}` or give this task another title first",
            mother.id
        )));
    }
    Ok(())
}

impl Store {
    /// Moves a task under another parent for `caller`, with the reason: the task takes its children, its memories
    /// and its notes with it and keeps its drawer, its state and the agent that holds it. A task that nobody holds
    /// is moved by any agent that may write in its drawer and in the drawer of the parent; one that an agent holds,
    /// only by that agent; a closed one never.
    ///
    /// # Errors
    /// Returns an error when the reason is not allowed, the task or the parent does not exist or is not seen by the
    /// caller, the move would make a cycle, the task already hangs from the parent, the task or the parent is
    /// closed, another agent holds the task, the same task is alive under the parent, or the move mixes the personal
    /// drawer with the others.
    pub fn move_task(
        &mut self,
        caller: &str,
        token: &str,
        to: &str,
        reason: &str,
        ok: Option<&str>,
    ) -> Result<Moved> {
        task::check_text("reason for the move (--reason)", reason, MAX_REASON_BYTES)?;
        let (tx, info) = task::begin(self, caller, "move")?;
        let row = task::find(&tx, &info, token)?;
        let mother = task::find(&tx, &info, to).map_err(|_| {
            Error::Refused(format!(
                "there is no task '{}' to hang this one under; check --to <task> with `kioku list`",
                escape_line(to)
            ))
        })?;
        check_work(&row, "ideas and the parent of the ideas are not moved")?;
        check_work(
            &mother,
            "no task of work hangs from it; choose a task of work with --to <task>",
        )?;
        if row.area {
            return Err(task_area::not_moved(&row));
        }
        check_drawers(&tx, &info, &row, &mother)?;
        check_task(&row, caller)?;
        task_owner::check_phrase_given(&info, &row, ok, "moving it (--to)")?;
        check_parent(&tx, &row, &mother)?;
        let phrase = task_owner::keep_given(&tx, caller, &row, ok)?;
        tx.execute(
            "INSERT INTO task_move (task, agent, to_parent, reason) VALUES (?1, ?2, ?3, ?4)",
            (&row.id, caller, &mother.id, reason),
        )?;
        task_owner::seal(&tx, phrase)?;
        tx.commit()?;
        let across = (row.drawer != mother.drawer).then_some((row.drawer, mother.drawer));
        Ok(Moved {
            id: row.id,
            from: row.parent,
            to: mother.id,
            across,
            phrase,
        })
    }
}
