//! The memory a task comes from: pinning a task to it, telling how it stands today and reading its title.

use crate::agent::AgentInfo;
use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use rusqlite::Connection;

/// What an edit does to the memory a task comes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecisionChange {
    /// The task stays pinned as it is.
    Keep,
    /// The task is pinned to this memory.
    Set(i64),
    /// The task comes from no memory afterwards.
    Clear,
}

/// The memory a task comes from, as `show` tells it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecisionView {
    /// The number of the memory.
    pub number: i64,
    /// Its title; `None` when the agent that reads does not see the drawer of the memory.
    pub title: Option<String>,
    /// `current` or the state it is in; empty when the agent does not see the memory.
    pub standing: String,
    /// The memory that counts today when this one was replaced.
    pub today: Option<i64>,
}

/// Reads a memory the agent may pin a task to: it exists, the agent sees it and it counts today. When it was
/// replaced, the refusal names the one that counts today and the option that pins the task to it.
pub(crate) fn pin(conn: &Connection, agent: &AgentInfo, number: i64) -> Result<chain::Row> {
    let row = chain::find(conn, agent, number)?;
    match row.state.as_str() {
        "current" => Ok(row),
        "superseded" => {
            let now = chain::today(conn, row.id)?;
            Err(Error::Refused(format!(
                "memory #{} was replaced and no longer counts; the one that counts today is #{now}; use it with `--decision {now}`",
                row.id
            )))
        }
        _ => Err(chain::not_current(conn, &row)?),
    }
}

/// How a memory is named in the answer of an edit: its number and, when the agent sees it, its title.
pub(crate) fn label(conn: &Connection, agent: &AgentInfo, number: i64) -> String {
    match chain::find(conn, agent, number) {
        Ok(row) => format!("#{number} | {}", row.title),
        Err(_) => format!("#{number}"),
    }
}

/// How the memory a task comes from stands today, for the agent that reads.
pub(crate) fn view(
    conn: &Connection,
    agent: &AgentInfo,
    number: Option<i64>,
) -> Result<Option<DecisionView>> {
    let Some(number) = number else {
        return Ok(None);
    };
    let Ok(row) = chain::find(conn, agent, number) else {
        return Ok(Some(DecisionView {
            number,
            title: None,
            standing: String::new(),
            today: None,
        }));
    };
    let today = if row.state == "superseded" {
        Some(chain::today(conn, number)?)
    } else {
        None
    };
    Ok(Some(DecisionView {
        number,
        title: Some(row.title),
        standing: row.state,
        today,
    }))
}

impl Store {
    /// The title of a memory that `caller` sees, to give a task the reason it comes from it.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or does not see a memory with that number.
    pub fn decision_title(&self, caller: &str, number: i64) -> Result<String> {
        let agent = self.agent(caller)?;
        Ok(chain::find(&self.conn, &agent, number)?.title)
    }
}
