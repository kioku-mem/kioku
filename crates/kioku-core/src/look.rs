//! Which drawers a look at the memory goes through: the drawer of the folder, a drawer asked for, or every drawer
//! that an agent sees but the personal and the internal ones.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::idle::target;
use crate::search::Scope;
use rusqlite::Connection;

/// The drawers a look goes through.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Drawers {
    /// The drawer that was looked at, or `None` for every drawer.
    pub label: Option<String>,
    /// The ids of the drawers to go through.
    pub ids: Vec<String>,
}

/// The drawers that `scope` stands for as `agent` sees them.
///
/// # Errors
/// Returns a refusal when the folder is of no drawer, the drawer is not known or an agent tied to other drawers asks
/// for one that is not its own.
pub(crate) fn drawers(conn: &Connection, agent: &AgentInfo, scope: Scope<'_>) -> Result<Drawers> {
    if let Scope::All = scope {
        return Ok(Drawers {
            label: None,
            ids: every(conn, agent)?,
        });
    }
    let id = target(conn, agent, scope)?;
    Ok(Drawers {
        ids: id.iter().cloned().collect(),
        label: id,
    })
}

fn every(conn: &Connection, agent: &AgentInfo) -> Result<Vec<String>> {
    let mut statement = conn
        .prepare("SELECT id FROM drawer WHERE class NOT IN ('personal', 'system') ORDER BY id")?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(ids
        .into_iter()
        .filter(|id| agent.drawers.is_empty() || agent.drawers.contains(id))
        .collect())
}

/// Every drawer id of the house, the internal one included: the ids that a text may cite a task of.
pub(crate) fn all_ids(conn: &Connection) -> Result<Vec<String>> {
    let mut statement = conn.prepare("SELECT id FROM drawer ORDER BY id")?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(ids)
}
