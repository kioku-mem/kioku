//! The children of a task as `show` tells them.

use crate::error::Result;
use crate::task_show::ChildView;
use rusqlite::Connection;

/// How many live children of a task are named.
const CHILDREN_SHOWN: i64 = 10;

/// The first live children of a task, and how many more it has.
pub(crate) fn live(conn: &Connection, id: &str) -> Result<(Vec<ChildView>, usize)> {
    let mut statement = conn.prepare(
        "SELECT id, state, title, debt, stuck FROM task WHERE parent = ?1 AND state <> 'closed' ORDER BY id LIMIT ?2",
    )?;
    let children = statement
        .query_map((id, CHILDREN_SHOWN), |found| {
            Ok(ChildView {
                id: found.get(0)?,
                state: found.get(1)?,
                title: found.get(2)?,
                debt: found.get(3)?,
                stuck: found.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        "SELECT count(*) FROM task WHERE parent = ?1 AND state <> 'closed'",
        [id],
        |found| found.get(0),
    )?;
    let shown = i64::try_from(children.len()).unwrap_or(i64::MAX);
    Ok((
        children,
        usize::try_from(total.saturating_sub(shown)).unwrap_or(0),
    ))
}
