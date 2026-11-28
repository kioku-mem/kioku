//! The tasks that match a search: by their title, their reason and their notes, alive or closed; ideas too, and not
//! the parent of the ideas of a drawer. They come apart from the memories and have a limit of their own.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::search::Searched;
use crate::task_line::{TaskLine, line_from_row, select_lines};
use rusqlite::Connection;

const MATCHING: &str = "JOIN task_fts ON task_fts.task = t.id WHERE task_fts MATCH ?1 AND t.idea <> 2 \
     AND (CASE ?2 WHEN 1 THEN t.drawer = ?3 \
          ELSE t.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) END) \
     AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?4) \
          OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?4)) \
     AND NOT (t.state = 'closed' AND t.done_when IS NOT NULL)";

/// The tasks that match `expression` in the place that was searched, as `agent` may see them: the alive ones
/// first, then the best match; at most `limit`, and how many more there are. A search inside one task finds none.
pub(crate) fn find(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
    expression: &str,
    limit: i64,
) -> Result<(Vec<TaskLine>, usize)> {
    if matches!(searched, Searched::Task { .. }) {
        return Ok((Vec::new(), 0));
    }
    let (one, drawer) = searched.bind();
    let mut statement = conn.prepare(&select_lines(&format!(
        "{MATCHING} ORDER BY (t.state = 'closed'), bm25(task_fts, 3.0, 1.0, 1.0, 0.0), t.id LIMIT ?5"
    )))?;
    let lines = statement
        .query_map((expression, one, drawer, &agent.name, limit), line_from_row)?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM task AS t {MATCHING}"),
        (expression, one, drawer, &agent.name),
        |row| row.get(0),
    )?;
    let shown = i64::try_from(lines.len()).unwrap_or(i64::MAX);
    let more = usize::try_from(total.saturating_sub(shown)).unwrap_or(0);
    Ok((lines, more))
}
