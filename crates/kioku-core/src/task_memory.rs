//! Where a memory or a jot falls: the drawer asked for, or the task it lives in, which decides the drawer.

use crate::agent::AgentInfo;
use crate::chain;
use crate::drawer;
use crate::error::{Error, Result};
use crate::memory::{self, DrawerChoice};
use crate::render::escape_line;
use crate::task;
use rusqlite::Connection;

/// The drawer and the task of what is written. Without a task, the drawer is the one asked for and the agent
/// must be allowed to write in it. With a task, the agent must see the task and be allowed to write in its
/// drawer, and the drawer is the one of the task: asking for another one is refused, asking for the same one is
/// not. The task comes with the other way to say what is written, which ends the refusal for a task that is not
/// there.
///
/// # Errors
/// Returns a refusal when the drawer or the task cannot be used, or the agent may not write there.
pub(crate) fn place(
    conn: &Connection,
    agent: &AgentInfo,
    choice: DrawerChoice<'_>,
    (task_token, other_way): (Option<&str>, &str),
) -> Result<(String, Option<String>)> {
    let Some(token) = task_token else {
        let id = memory::choose_drawer(conn, agent, choice)?;
        let class = chain::class_of(conn, &id)?;
        memory::check_may_write(agent, &id, &class)?;
        return Ok((id, None));
    };
    let row = task::find_saying(conn, agent, token, other_way)?;
    task::check_may_write(conn, agent, &row)?;
    if let DrawerChoice::Named(named) = choice
        && drawer::resolve_for(conn, agent, named)? != row.drawer
    {
        return Err(Error::Refused(format!(
            "task {} is in drawer {}, and what goes into a task falls in the drawer of the task; leave out --drawer or pass --drawer {}",
            escape_line(&row.id),
            row.drawer,
            row.drawer
        )));
    }
    Ok((row.drawer, Some(row.id)))
}
