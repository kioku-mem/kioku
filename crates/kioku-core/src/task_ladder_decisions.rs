//! What the line of a rung knows: its decisions, the newest first, and how many other current memories it holds.
//!
//! The line is the rung, every task above it up to its work and every task that hangs from it. The age of a
//! decision is the oldest creation date among the memory and all the memories it replaced, directly or through
//! the chain, and the ones that were merged into it.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::task_ladder::{climb, seen};
use rusqlite::Connection;

/// The most decisions of a line that are shown; the rest are counted.
pub const DECISIONS_SHOWN: usize = 10;

/// A decision of the line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LadderDecision {
    /// The number of the memory.
    pub number: i64,
    /// The task it belongs to.
    pub task: String,
    /// Its title.
    pub title: String,
    /// Its body.
    pub body: String,
}

/// What a line holds.
pub(crate) struct LineMemories {
    pub(crate) decisions: Vec<LadderDecision>,
    pub(crate) more: usize,
    pub(crate) others: usize,
}

/// The tasks of the line of `?1`, and the memories of those tasks that count and that the agent sees.
fn line_ctes() -> String {
    format!(
        "{}, down(id) AS (SELECT ?1 UNION ALL SELECT t.id FROM task AS t JOIN down ON t.parent = down.id WHERE {}), \
         line(id) AS (SELECT id FROM up UNION SELECT id FROM down)",
        climb(),
        seen("t")
    )
}

fn count(conn: &Connection, agent: &AgentInfo, rung: &str, kind_test: &str) -> Result<usize> {
    let total: i64 = conn.query_row(
        &format!(
            "WITH RECURSIVE {} SELECT count(*) FROM memory AS m \
             WHERE m.state = 'current' AND {kind_test} AND m.task IN (SELECT id FROM line) AND {}",
            line_ctes(),
            seen("m")
        ),
        (rung, &agent.name),
        |row| row.get(0),
    )?;
    Ok(usize::try_from(total).unwrap_or(0))
}

fn newest(conn: &Connection, agent: &AgentInfo, rung: &str) -> Result<Vec<LadderDecision>> {
    let mut statement = conn.prepare(&format!(
        "WITH RECURSIVE {}, \
         cand(id, task, title, body) AS (SELECT m.id, m.task, m.title, m.body FROM memory AS m \
             WHERE m.state = 'current' AND m.kind = 'decision' AND m.task IN (SELECT id FROM line) AND {}), \
         chain(root, id) AS (SELECT id, id FROM cand UNION \
             SELECT chain.root, s.old FROM chain JOIN supersession AS s ON s.new = chain.id) \
         SELECT cand.id, cand.task, cand.title, cand.body, \
             (SELECT min(m.created_at) FROM chain JOIN memory AS m ON m.id = chain.id WHERE chain.root = cand.id) AS age \
         FROM cand ORDER BY age DESC, cand.id DESC LIMIT {DECISIONS_SHOWN}",
        line_ctes(),
        seen("m")
    ))?;
    let found = statement
        .query_map((rung, &agent.name), |row| {
            Ok(LadderDecision {
                number: row.get(0)?,
                task: row.get(1)?,
                title: row.get(2)?,
                body: row.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(found)
}

/// Reads the decisions of the line of `rung`, the newest first, how many more there are and how many other current
/// memories the line holds. Only what the agent sees counts.
pub(crate) fn read(conn: &Connection, agent: &AgentInfo, rung: &str) -> Result<LineMemories> {
    let decisions = newest(conn, agent, rung)?;
    let total = count(conn, agent, rung, "m.kind = 'decision'")?;
    let more = total.saturating_sub(decisions.len());
    let others = count(conn, agent, rung, "m.kind <> 'decision'")?;
    Ok(LineMemories {
        decisions,
        more,
        others,
    })
}
