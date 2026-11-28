//! The memories of a drawer as the review reads them.

use crate::error::Result;
use rusqlite::Connection;

/// A current memory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MemoryRow {
    /// Its number.
    pub id: i64,
    /// The agent that owns it.
    pub owner: String,
    /// Its title, as written.
    pub title: String,
    /// Its body, as written.
    pub body: String,
}

impl MemoryRow {
    /// The text that is compared: the title, a line break and the body.
    pub(crate) fn text(&self) -> String {
        format!("{}\n{}", self.title, self.body)
    }
}

/// The current memories of a drawer, the lowest number first.
pub(crate) fn current_memories(conn: &Connection, drawer: &str) -> Result<Vec<MemoryRow>> {
    let mut statement = conn.prepare(
        "SELECT id, owner, title, body FROM memory WHERE drawer = ?1 AND state = 'current' ORDER BY id",
    )?;
    let rows = statement
        .query_map([drawer], |row| {
            Ok(MemoryRow {
                id: row.get(0)?,
                owner: row.get(1)?,
                title: row.get(2)?,
                body: row.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}
