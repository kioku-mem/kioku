//! The tasks that are pinned to a memory: what `show` of a memory tells and what replacing a memory lists.

use crate::agent::AgentInfo;
use crate::chain;
use crate::error::Result;
use rusqlite::Connection;

/// The most tasks that are listed; the others are counted.
pub const MAX_LISTED: usize = 10;

/// A task pinned to a memory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HangingTask {
    /// The id of the task.
    pub id: String,
    /// `open`, `active`, `parked` or `closed`.
    pub state: String,
    /// The title.
    pub title: String,
    /// The number of the memory it is pinned to.
    pub memory: i64,
}

/// A memory of another agent that a replacement leaves current.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Kept {
    /// The number of the memory.
    pub number: i64,
    /// Whose it is.
    pub owner: String,
}

/// The tasks that hang from what a replacement replaced.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Hanging {
    /// The first of them.
    pub tasks: Vec<HangingTask>,
    /// How many more there are than the ones listed.
    pub more: usize,
    /// Whether several memories were merged: then each task says which one it hangs from.
    pub merged: bool,
    /// The memories of other agents that the replacement did not replace and that tasks may hang from.
    pub kept: Vec<Kept>,
}

/// Which tasks to look for: the ones pinned to `memories` that `agent` sees. A task of a personal or internal drawer
/// is seen only when the memory is of that same drawer.
fn filter(memories: &[i64], alive_only: bool) -> String {
    let numbers = memories
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let alive = if alive_only {
        " AND t.state <> 'closed'"
    } else {
        ""
    };
    format!(
        "WHERE t.decision IN ({numbers}){alive} \
         AND (t.drawer = ?2 OR t.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system'))) \
         AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) \
              OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1))"
    )
}

/// Reads the tasks pinned to any of `memories`, which live in `drawer`: the first ones, oldest first, and how many more
/// there are. `alive_only` leaves the closed ones out.
pub(crate) fn find(
    conn: &Connection,
    agent: &AgentInfo,
    memories: &[i64],
    drawer: &str,
    alive_only: bool,
) -> Result<(Vec<HangingTask>, usize)> {
    if memories.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let rest = filter(memories, alive_only);
    let limit = i64::try_from(MAX_LISTED).unwrap_or(i64::MAX);
    let mut statement = conn.prepare(&format!(
        "SELECT t.id, t.state, t.title, t.decision FROM task AS t {rest} \
         ORDER BY t.created_at, t.id LIMIT ?3"
    ))?;
    let tasks = statement
        .query_map((&agent.name, drawer, limit), |row| {
            Ok(HangingTask {
                id: row.get(0)?,
                state: row.get(1)?,
                title: row.get(2)?,
                memory: row.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM task AS t {rest}"),
        (&agent.name, drawer),
        |row| row.get(0),
    )?;
    let more = usize::try_from(total)
        .unwrap_or(0)
        .saturating_sub(tasks.len());
    Ok((tasks, more))
}

/// The tasks that hang from what a replacement replaced: the ones pinned to the memories asked for and to the copies of
/// the caller that stood for them. A memory of another agent stays current, and the answer says whose it is.
pub(crate) fn of_replacement(
    conn: &Connection,
    agent: &AgentInfo,
    rows: &[chain::Row],
    copies: &[i64],
) -> Result<Hanging> {
    let mut memories: Vec<i64> = rows.iter().map(|row| row.id).collect();
    for copy in copies {
        if !memories.contains(copy) {
            memories.push(*copy);
        }
    }
    let drawer = rows.first().map_or("", |row| row.drawer.as_str());
    let (tasks, more) = find(conn, agent, &memories, drawer, true)?;
    let kept = rows
        .iter()
        .filter(|row| row.owner != agent.name)
        .map(|row| Kept {
            number: row.id,
            owner: row.owner.clone(),
        })
        .collect();
    Ok(Hanging {
        tasks,
        more,
        merged: rows.len() > 1,
        kept,
    })
}
