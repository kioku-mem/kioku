//! Handing a task over to another agent: it is not closed and no other is opened; it comes parked for the receiver
//! with a note that says whose it was and why.

use crate::agent::{AgentInfo, AgentKind};
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, MAX_REASON_BYTES, TaskRow};
use crate::{task_area, task_owner};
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
    /// Whether the task waits for the owner now.
    pub for_owner: bool,
    /// The number of the decision that keeps the phrase of the owner, when one was given.
    pub phrase: Option<i64>,
}

fn agents(conn: &Connection) -> Result<String> {
    let names = conn
        .prepare("SELECT name FROM agent ORDER BY kind <> 'owner', name")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(names.join(", "))
}

/// Where the task goes when `--for owner` says the word that names the owner of the house.
const OWNER_WORD: &str = "owner";

/// Refuses a handing over that would not be the way of an owner task: the owner is given a task with the word
/// `owner`, never with the owner's name; only a task that nobody holds goes to the owner.
fn check_owner_way(row: &TaskRow, receiver: &AgentInfo, word: bool) -> Result<()> {
    if receiver.kind == AgentKind::Owner && !word {
        return Err(Error::Refused(format!(
            "the owner is given a task with --for owner, not with the name of the owner; `kioku edit {} --for owner --reason <why> --ok \"<what the owner said>\"`",
            row.id
        )));
    }
    let held = row.holder.is_some() && row.state != "closed" && !row.for_owner;
    if receiver.kind == AgentKind::Owner && held {
        return Err(Error::Refused(format!(
            "task {id} is held by {holder}, and only a task that nobody holds goes to the owner; open a task under it for the owner with `kioku open --parent {id} --for owner --why <why> <title>`",
            id = row.id,
            holder = escape_line(row.holder.as_deref().unwrap_or_default())
        )));
    }
    Ok(())
}

/// Refuses a receiver that is not an agent that can hold the task: it must be registered, not a worker, allowed to
/// write in the drawer of the task, and not the one that holds it already.
fn check_receiver(conn: &Connection, row: &TaskRow, to: &str) -> Result<AgentInfo> {
    let Some(receiver) = crate::agent::load(conn, to)? else {
        return Err(Error::Refused(format!(
            "there is no agent '{}'; the agents are: {}",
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
    Ok(receiver)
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
        ok: Option<&str>,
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
        if row.area {
            return Err(task_area::not_handed(&row));
        }
        let word = to == OWNER_WORD;
        let to = if word {
            task_owner::owner_name(&tx)?
        } else {
            to.to_owned()
        };
        let receiver = check_receiver(&tx, &row, &to)?;
        check_owner_way(&row, &receiver, word)?;
        let to_owner = receiver.kind == AgentKind::Owner;
        if row.for_owner || to_owner {
            let what = if to_owner {
                "giving it to the owner"
            } else {
                "taking it from the owner"
            };
            task_owner::need_phrase(&info, &row, ok, what)?;
        } else {
            task_owner::check_applies(&row, ok)?;
        }
        let phrase = task_owner::keep_given(&tx, caller, &row, ok)?;
        tx.execute(
            "INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES (?1, ?2, ?3, ?4)",
            (&row.id, caller, &to, reason),
        )?;
        task_owner::seal(&tx, phrase)?;
        tx.commit()?;
        Ok(Handed {
            id: row.id,
            from: row.holder,
            to,
            for_owner: to_owner,
            phrase,
        })
    }
}
