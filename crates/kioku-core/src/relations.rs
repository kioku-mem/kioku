//! What a memory is joined to: what it replaced, what replaced it and the memories it is linked to, and the
//! history of a chain of replacements.

use crate::agent::AgentInfo;
use crate::chain;
use crate::connection::Store;
use crate::error::Result;
use crate::memory::MemoryView;
use crate::pin::{self, PinEvent};
use rusqlite::Connection;

/// One replacement: the old memory, the new one, and who, when and why.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Step {
    /// The memory that was replaced.
    pub old: i64,
    /// The memory that replaced it.
    pub new: i64,
    /// The agent that replaced it.
    pub agent: String,
    /// When, in UTC.
    pub at: String,
    /// Why, as the agent wrote it.
    pub reason: String,
}

/// The replacements around a memory, from the oldest to the newest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct History {
    /// The memory asked about.
    pub number: i64,
    /// The state of that memory.
    pub state: String,
    /// The replacements that led to it and the ones that followed it, in the order they happened.
    pub steps: Vec<Step>,
    /// The memory that counts today at the end of the chain.
    pub today: i64,
    /// Every time a memory of the chain was pinned, the oldest first.
    pub pins: Vec<PinEvent>,
}

fn steps_where(conn: &Connection, column: &str, number: i64) -> Result<Vec<(i64, Step)>> {
    let sql = format!(
        "SELECT rowid, old, new, agent, at, reason FROM supersession WHERE {column} = ?1 ORDER BY rowid"
    );
    let rows = conn
        .prepare(&sql)?
        .query_map([number], |row| {
            Ok((
                row.get(0)?,
                Step {
                    old: row.get(1)?,
                    new: row.get(2)?,
                    agent: row.get(3)?,
                    at: row.get(4)?,
                    reason: row.get(5)?,
                },
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Fills in what the memory was replaced by, what it replaced and what it is linked to, as `agent` sees it.
pub(crate) fn fill(conn: &Connection, agent: &AgentInfo, view: &mut MemoryView) -> Result<()> {
    view.superseded_by = steps_where(conn, "old", view.id)?
        .into_iter()
        .next()
        .map(|(_, step)| step);
    if view.superseded_by.is_some() {
        view.valid_today = chain::counts_today(conn, view.id)?;
    }
    let mut replaced = Vec::new();
    for (_, step) in steps_where(conn, "new", view.id)? {
        let drawer = chain::find_any(conn, step.old)?.drawer;
        if agent.sees(&drawer) && (agent.personal || chain::class_of(conn, &drawer)? != "personal")
        {
            replaced.push(step.old);
        }
    }
    replaced.sort_unstable();
    view.supersedes = replaced;
    let others = conn
        .prepare(
            "SELECT other FROM (SELECT b AS other FROM link WHERE a = ?1 \
             UNION SELECT a FROM link WHERE b = ?1) ORDER BY other",
        )?
        .query_map([view.id], |row| row.get::<_, i64>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut also = Vec::new();
    for other in others {
        let drawer = chain::find_any(conn, other)?.drawer;
        if agent.sees(&drawer) && (agent.personal || chain::class_of(conn, &drawer)? != "personal")
        {
            also.push(other);
        }
    }
    view.see_also = also;
    view.corrected = crate::corrected::of_memory(conn, agent, view.id, &view.owner)?;
    Ok(())
}

impl Store {
    /// The replacements around a memory, from the oldest to the newest, with who, when and why and with no text of
    /// any memory.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the memory does not exist.
    pub fn history(&self, caller: &str, number: i64) -> Result<History> {
        let agent = self.agent(caller)?;
        let row = chain::find(&self.conn, &agent, number)?;
        let mut found: Vec<(i64, Step)> = Vec::new();
        let mut waiting = vec![number];
        while let Some(next) = waiting.pop() {
            for (rowid, step) in steps_where(&self.conn, "new", next)? {
                if !found.iter().any(|(seen, _)| *seen == rowid) {
                    waiting.push(step.old);
                    found.push((rowid, step));
                }
            }
        }
        let today = chain::today(&self.conn, number)?;
        let mut at = number;
        while let Some((rowid, step)) = steps_where(&self.conn, "old", at)?.into_iter().next() {
            at = step.new;
            if !found.iter().any(|(seen, _)| *seen == rowid) {
                found.push((rowid, step));
            }
        }
        found.sort_by_key(|(rowid, _)| *rowid);
        let mut chain_of = vec![number];
        for (_, step) in &found {
            for id in [step.old, step.new] {
                if !chain_of.contains(&id) {
                    chain_of.push(id);
                }
            }
        }
        Ok(History {
            number,
            state: row.state,
            steps: found.into_iter().map(|(_, step)| step).collect(),
            today,
            pins: pin::events_of(&self.conn, &chain_of)?,
        })
    }
}
