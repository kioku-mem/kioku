//! Handing a task over to another agent: it is not closed and no other is opened; it comes parked for the receiver
//! with a note that says whose it was and why.

use crate::agent::AgentKind;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, MAX_REASON_BYTES, TaskRow};
use rusqlite::Connection;

/// What handing a task over did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Handed {
    /// The id of the task.
    pub id: String,
    /// The agent that held it, when one did.
    pub from: Option<String>,
    /// The agent that holds it now.
    pub to: String,
}

fn agents(conn: &Connection) -> Result<String> {
    let names = conn
        .prepare("SELECT name FROM agent ORDER BY kind <> 'owner', name")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(names.join(", "))
}

/// Refuses a receiver that is not an agent that can hold the task: it must be registered, not a worker, allowed to
/// write in the drawer of the task, and not the one that holds it already.
fn check_receiver(conn: &Connection, row: &TaskRow, to: &str) -> Result<()> {
    let Some(receiver) = crate::agent::load(conn, to)? else {
        return Err(Error::Refused(format!(
            "'{}' is not an agent; the agents are: {}",
            escape_line(to),
            agents(conn)?
        )));
    };
    if receiver.kind == AgentKind::Worker {
        return Err(Error::Refused(format!(
            "agent '{to}' is a worker and does not hold tasks; hand the task over to an agent"
        )));
    }
    task::check_may_write(conn, &receiver, row).map_err(|refusal| {
        Error::Refused(format!("task {} cannot go to {to}: {refusal}", row.id))
    })?;
    if row.holder.as_deref() == Some(to) {
        return Err(Error::Refused(format!(
            "task {} is already held by {to}",
            row.id
        )));
    }
    Ok(())
}

impl Store {
    /// Hands a task over to the agent `to`, with the reason. The task is parked and the receiver holds it, with a
    /// note that says whose it was and why. Any agent that may write in the drawer of the task can hand it over,
    /// also when another agent holds it.
    ///
    /// # Errors
    /// Returns an error when the reason is not allowed, the task does not exist, is closed or is in a drawer the
    /// caller may not write in, or the receiver is not an agent that can hold it.
    pub fn hand_task(
        &mut self,
        caller: &str,
        token: &str,
        to: &str,
        reason: &str,
    ) -> Result<Handed> {
        task::check_text(
            "reason for the handing over (--reason)",
            reason,
            MAX_REASON_BYTES,
        )?;
        let (tx, info) = task::begin(self, caller, "hand over")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        if row.state == "closed" {
            return Err(task::closed(&row));
        }
        check_receiver(&tx, &row, to)?;
        tx.execute(
            "INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES (?1, ?2, ?3, ?4)",
            (&row.id, caller, to, reason),
        )?;
        tx.commit()?;
        Ok(Handed {
            id: row.id,
            from: row.holder,
            to: to.to_owned(),
        })
    }
}
