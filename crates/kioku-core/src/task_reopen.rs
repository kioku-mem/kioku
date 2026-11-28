//! Reopening a closed task.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, MAX_REASON_BYTES, Step};
use crate::{task_door, task_owner};

impl Store {
    /// Reopens a closed task for the agent who closed it: it is open, nobody holds it, and what its closing and
    /// its parking left on it no longer shows. The history keeps all of it. A task that waits for the owner comes
    /// back parked, held by the owner and marked, and the one who closed it is the one of its closing step, because
    /// the owner kept holding it.
    ///
    /// # Errors
    /// Returns an error when the reason is not allowed, the task is not closed, was closed by another agent, or
    /// another live task is the same.
    pub fn reopen_task(&mut self, caller: &str, token: &str, reason: &str) -> Result<String> {
        task::check_text("reason (--reason)", reason, MAX_REASON_BYTES)?;
        let (tx, info) = task::begin(self, caller, "reopen")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        if row.state != "closed" {
            return Err(Error::Refused(format!(
                "task {} is not closed (it is {}); if you want to work on it, `kioku take {}`",
                row.id, row.state, row.id
            )));
        }
        let closed_by = task_owner::closer(&tx, &row)?;
        if let Some(closer) = closed_by.as_deref().filter(|closer| *closer != caller) {
            let closer = escape_line(closer);
            return Err(Error::Refused(if row.for_owner {
                format!(
                    "a task that waits for the owner is reopened by the agent who closed it: {closer}; ask them, or open a new task under it with `kioku open --parent {} --why <why> <title>`",
                    row.id
                )
            } else {
                format!(
                    "task {id} was closed by {closer}, and only the one who closed a task reopens it; open a new task under it with `kioku open --parent {id} --why <why> <title>`",
                    id = row.id
                )
            }));
        }
        let found = task_door::twin(
            &tx,
            &row.drawer,
            row.parent.as_deref(),
            &row.title,
            row.idea,
            None,
        )?;
        if let Some(twin) = found {
            return Err(Error::Refused(format!(
                "the same task is already alive: {twin}; take it with `kioku take {twin}` instead of reopening {}",
                row.id
            )));
        }
        Step {
            reason: Some(reason),
            ..Step::new(&row.id, caller, "reopen")
        }
        .write(&tx)?;
        tx.commit()?;
        Ok(row.id)
    }
}
