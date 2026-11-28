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

/// How many closed steps of a work are named when it is alive, and when all of them are asked for.
const CLOSED_SHOWN: i64 = 10;
const CLOSED_ALL: i64 = 200;

/// What a step is: a task that says when it is done.
const STEP: &str = "parent = ?1 AND state = 'closed' AND done_when IS NOT NULL";

/// The first closed steps of a task, and how many more it has; `all` names up to 200 instead of 10.
pub(crate) fn closed_steps(
    conn: &Connection,
    id: &str,
    all: bool,
) -> Result<(Vec<ChildView>, usize)> {
    let limit = if all { CLOSED_ALL } else { CLOSED_SHOWN };
    let mut statement = conn.prepare(&format!(
        "SELECT id, state, title, debt, stuck FROM task WHERE {STEP} ORDER BY id LIMIT ?2"
    ))?;
    let steps = statement
        .query_map((id, limit), |found| {
            Ok(ChildView {
                id: found.get(0)?,
                state: found.get(1)?,
                title: found.get(2)?,
                debt: found.get(3)?,
                stuck: found.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total = count_closed_steps(conn, id)?;
    let more = total.saturating_sub(steps.len());
    Ok((steps, more))
}

/// How many closed steps a task has.
pub(crate) fn count_closed_steps(conn: &Connection, id: &str) -> Result<usize> {
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM task WHERE {STEP}"),
        [id],
        |found| found.get(0),
    )?;
    Ok(usize::try_from(total).unwrap_or(0))
}
