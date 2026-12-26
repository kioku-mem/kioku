//! What a search that found nothing can say about the personal drawer without showing any of it. It counts the
//! memories, the unverified jots and the tasks.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::search::Searched;
use rusqlite::{Connection, OptionalExtension};

/// How many memories, jots and tasks of the personal drawer match `expression`, when the caller may read that drawer and the
/// search was not about it. The ones that were put away count only when `archived` asks for them. Nothing of what matches
/// is read, only counted.
pub(crate) fn count(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
    (expression, archived): (&str, bool),
) -> Result<usize> {
    let drawer: Option<String> = conn
        .query_row(
            "SELECT id FROM drawer WHERE class = 'personal'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let Some(drawer) = drawer else {
        return Ok(0);
    };
    let may_read = agent.personal && agent.sees(&drawer);
    let asked = matches!(searched, Searched::Drawer { id, .. } if *id == drawer);
    if !may_read || asked {
        return Ok(0);
    }
    let total: i64 = conn.query_row(
        "SELECT (SELECT count(*) FROM memory_fts JOIN memory AS m ON m.id = memory_fts.rowid \
                 WHERE memory_fts MATCH ?1 AND m.drawer = ?2) \
              + (SELECT count(*) FROM memory_superseded_fts JOIN memory AS m ON m.id = memory_superseded_fts.rowid \
                 WHERE memory_superseded_fts MATCH ?1 AND m.drawer = ?2) \
              + (SELECT count(*) FROM memory_archived_fts JOIN memory AS m ON m.id = memory_archived_fts.rowid \
                 WHERE memory_archived_fts MATCH ?1 AND m.drawer = ?2 AND ?3) \
              + (SELECT count(*) FROM jot_fts JOIN jot AS j ON j.id = jot_fts.rowid \
                 WHERE jot_fts MATCH ?1 AND j.state = 'unverified' AND j.drawer = ?2) \
              + (SELECT count(*) FROM task_fts JOIN task AS t ON t.id = task_fts.task \
                 WHERE task_fts MATCH ?1 AND t.drawer = ?2)",
        (expression, &drawer, archived),
        |row| row.get(0),
    )?;
    Ok(usize::try_from(total).unwrap_or(0))
}
