//! The indexes of words of the memories, one for each state. The triggers of the database keep them; what is here makes
//! them again, checks them, and keeps them when a crossing with another node writes with the triggers off.

use crate::error::{Error, Result};
use rusqlite::{Connection, OptionalExtension};

/// The index of the memories in one state and the view that feeds it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MemoryIndex {
    /// The state of its memories.
    state: &'static str,
    /// The table of the index.
    pub(crate) table: &'static str,
    /// The view of the memories in that state.
    view: &'static str,
}

/// The index of the memories that count today.
pub(crate) const CURRENT: MemoryIndex = MemoryIndex {
    state: "current",
    table: "memory_fts",
    view: "memory_current",
};
/// The index of the memories that were replaced.
pub(crate) const SUPERSEDED: MemoryIndex = MemoryIndex {
    state: "superseded",
    table: "memory_superseded_fts",
    view: "memory_superseded",
};
/// The index of the memories that were put away.
pub(crate) const ARCHIVED: MemoryIndex = MemoryIndex {
    state: "archived",
    table: "memory_archived_fts",
    view: "memory_archived",
};
/// Every index of the memories.
const ALL: [MemoryIndex; 3] = [CURRENT, SUPERSEDED, ARCHIVED];

/// The numbers of the memories in any state that match the expression bound to `?1`.
pub(crate) const IN_ANY_STATE: &str = "SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?1 \
     UNION ALL SELECT rowid FROM memory_superseded_fts WHERE memory_superseded_fts MATCH ?1 \
     UNION ALL SELECT rowid FROM memory_archived_fts WHERE memory_archived_fts MATCH ?1";

fn of_state(state: &str) -> Result<MemoryIndex> {
    ALL.into_iter()
        .find(|index| index.state == state)
        .ok_or_else(|| Error::Storage(format!("no index holds the memories that are {state}")))
}

impl MemoryIndex {
    fn add(self, conn: &Connection, number: i64, (title, body): (&str, &str)) -> Result<()> {
        conn.prepare_cached(&format!(
            "INSERT INTO {} (rowid, title, body) VALUES (?1, ?2, ?3)",
            self.table
        ))?
        .execute((number, title, body))?;
        Ok(())
    }

    /// Takes a memory out. The index is told the text it was given, because the view may no longer hold it.
    fn remove(self, conn: &Connection, number: i64, (title, body): (&str, &str)) -> Result<()> {
        conn.prepare_cached(&format!(
            "INSERT INTO {table} ({table}, rowid, title, body) VALUES ('delete', ?1, ?2, ?3)",
            table = self.table
        ))?
        .execute((number, title, body))?;
        Ok(())
    }
}

/// Makes the three indexes again with the splitter `tokenize`, as FTS5 writes it.
pub(crate) fn rebuild(conn: &Connection, tokenize: &str) -> Result<()> {
    for MemoryIndex { table, view, .. } in ALL {
        conn.execute_batch(&format!(
            "DROP TABLE {table}; \
             CREATE VIRTUAL TABLE {table} USING fts5(title, body, content = '{view}', content_rowid = 'id', \
             tokenize = '{tokenize}'); \
             INSERT INTO {table} ({table}) VALUES ('rebuild');"
        ))?;
    }
    Ok(())
}

/// Checks that each index holds the memories of its state and nothing else: `ok`, or what is wrong with the first one
/// that does not.
pub(crate) fn check(conn: &Connection) -> String {
    for MemoryIndex { table, .. } in ALL {
        let checked = conn.execute(
            &format!("INSERT INTO {table} ({table}, rank) VALUES ('integrity-check', 1)"),
            [],
        );
        if let Err(error) = checked {
            return format!("{table}: {error}");
        }
    }
    "ok".to_owned()
}

/// Puts the text of a memory that was just written in the index of its state. Only for a crossing, which writes with
/// the triggers off.
pub(crate) fn insert(
    conn: &Connection,
    number: i64,
    state: &str,
    text: (&str, &str),
) -> Result<()> {
    of_state(state)?.add(conn, number, text)
}

/// Passes a memory from one state to another, and from one index to the other; nothing when it is not in the first one.
/// Only for a crossing, which writes with the triggers off.
pub(crate) fn pass(conn: &Connection, number: i64, from: &str, to: &str) -> Result<()> {
    let found: Option<(String, String)> = conn
        .prepare_cached("SELECT title, body FROM memory WHERE id = ?1 AND state = ?2")?
        .query_row((number, from), |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((title, body)) = found else {
        return Ok(());
    };
    of_state(from)?.remove(conn, number, (&title, &body))?;
    conn.prepare_cached("UPDATE memory SET state = ?2 WHERE id = ?1")?
        .execute((number, to))?;
    of_state(to)?.add(conn, number, (&title, &body))
}
