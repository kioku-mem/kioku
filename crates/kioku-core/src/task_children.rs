//! The children of a task as `show` tells them.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::task_order::{self, Waits};
use crate::task_show::ChildView;
use rusqlite::Connection;

/// How many live children of a task are named.
const CHILDREN_SHOWN: i64 = 10;

/// What a query adds to keep the tasks of the drawers that `agent` sees, and its arguments: the task first and then the
/// drawers. An agent tied to no drawer sees every drawer.
fn seen(agent: &AgentInfo, id: &str) -> (String, Vec<rusqlite::types::Value>) {
    let clause = if agent.drawers.is_empty() {
        String::new()
    } else {
        let marks = vec!["?"; agent.drawers.len()].join(", ");
        format!(" AND drawer IN ({marks})")
    };
    let mut args: Vec<rusqlite::types::Value> = vec![id.to_owned().into()];
    args.extend(agent.drawers.iter().map(|drawer| drawer.clone().into()));
    (clause, args)
}

/// The live children of a task that the agent sees: an agent tied to some drawers sees only the children of those
/// drawers, and the others are neither listed nor counted.
pub(crate) fn children_of(
    conn: &Connection,
    agent: &AgentInfo,
    id: &str,
) -> Result<(Vec<ChildView>, usize)> {
    let (seen, args) = seen(agent, id);
    let mut statement = conn.prepare(&format!(
        "SELECT id, state, title, debt, stuck FROM task WHERE parent = ?1 AND state <> 'closed'{seen} ORDER BY id LIMIT {CHILDREN_SHOWN}"
    ))?;
    let mut children = statement
        .query_map(rusqlite::params_from_iter(&args), |found| {
            Ok(ChildView {
                id: found.get(0)?,
                state: found.get(1)?,
                title: found.get(2)?,
                debt: found.get(3)?,
                stuck: found.get(4)?,
                waits: Waits::default(),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for child in children.iter_mut().filter(|child| child.state == "open") {
        child.waits = task_order::waits(conn, agent, &child.id)?;
    }
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM task WHERE parent = ?1 AND state <> 'closed'{seen}"),
        rusqlite::params_from_iter(&args),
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

/// The first closed steps of a task that the agent sees, and how many more it has; `all` names up to 200 instead of 10.
pub(crate) fn closed_steps(
    conn: &Connection,
    agent: &AgentInfo,
    id: &str,
    all: bool,
) -> Result<(Vec<ChildView>, usize)> {
    let limit = if all { CLOSED_ALL } else { CLOSED_SHOWN };
    let (seen, args) = seen(agent, id);
    let mut statement = conn.prepare(&format!(
        "SELECT id, state, title, debt, stuck FROM task WHERE {STEP}{seen} ORDER BY id LIMIT {limit}"
    ))?;
    let steps = statement
        .query_map(rusqlite::params_from_iter(&args), |found| {
            Ok(ChildView {
                id: found.get(0)?,
                state: found.get(1)?,
                title: found.get(2)?,
                debt: found.get(3)?,
                stuck: found.get(4)?,
                waits: Waits::default(),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total = count_closed_steps(conn, agent, id)?;
    let more = total.saturating_sub(steps.len());
    Ok((steps, more))
}

/// How many closed steps a task has that the agent sees.
pub(crate) fn count_closed_steps(conn: &Connection, agent: &AgentInfo, id: &str) -> Result<usize> {
    let (seen, args) = seen(agent, id);
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM task WHERE {STEP}{seen}"),
        rusqlite::params_from_iter(&args),
        |found| found.get(0),
    )?;
    Ok(usize::try_from(total).unwrap_or(0))
}
