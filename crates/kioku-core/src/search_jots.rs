//! The unverified jots that match a search. They are never memories: they come apart and have a limit of their own.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::search::Searched;
use rusqlite::Connection;

/// A jot found by a search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JotHit {
    /// The number of the jot.
    pub id: i64,
    /// The agent that left it.
    pub author: String,
    /// When it was left, in UTC.
    pub created_at: String,
    /// The id of the drawer.
    pub drawer: String,
    /// The id of the task it belongs to, if it does.
    pub task: Option<String>,
    /// The job it belongs to, if it has one.
    pub job: Option<String>,
    /// What it says, as written.
    pub text: String,
}

macro_rules! matching {
    () => {
        "FROM jot_fts JOIN jot AS j ON j.id = jot_fts.rowid \
         WHERE jot_fts MATCH ?1 AND j.state = 'unverified' \
         AND (CASE ?2 WHEN 1 THEN j.drawer = ?3 \
              ELSE j.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) END) \
         AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?4) \
              OR j.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?4))"
    };
}

/// The unverified jots that match `expression` in the place that was searched, as `agent` may see them: the best
/// match first, at most `limit`, and how many more there are.
pub(crate) fn find(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
    expression: &str,
    limit: i64,
) -> Result<(Vec<JotHit>, usize)> {
    let (one, drawer) = match searched {
        Searched::Drawer { id, .. } => (1_i64, id.as_str()),
        Searched::Everywhere => (0_i64, ""),
    };
    let mut statement = conn.prepare(concat!(
        "SELECT j.id, j.author, j.created_at, j.drawer, j.job, j.text, j.task ",
        matching!(),
        " ORDER BY bm25(jot_fts), j.id DESC LIMIT ?5"
    ))?;
    let hits = statement
        .query_map((expression, one, drawer, &agent.name, limit), |row| {
            Ok(JotHit {
                id: row.get(0)?,
                author: row.get(1)?,
                created_at: row.get(2)?,
                drawer: row.get(3)?,
                job: row.get(4)?,
                text: row.get(5)?,
                task: row.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        concat!("SELECT count(*) ", matching!()),
        (expression, one, drawer, &agent.name),
        |row| row.get(0),
    )?;
    let shown = i64::try_from(hits.len()).unwrap_or(i64::MAX);
    let more = usize::try_from(total.saturating_sub(shown)).unwrap_or(0);
    Ok((hits, more))
}

/// The newest unverified jots of one task, at most `limit`, and how many more there are. The task must be one the
/// caller may see: this does not check it.
pub(crate) fn of_task(conn: &Connection, task: &str, limit: i64) -> Result<(Vec<JotHit>, usize)> {
    let mut statement = conn.prepare(
        "SELECT id, author, created_at, drawer, job, text, task FROM jot \
         WHERE task = ?1 AND state = 'unverified' ORDER BY id DESC LIMIT ?2",
    )?;
    let hits = statement
        .query_map((task, limit), |row| {
            Ok(JotHit {
                id: row.get(0)?,
                author: row.get(1)?,
                created_at: row.get(2)?,
                drawer: row.get(3)?,
                job: row.get(4)?,
                text: row.get(5)?,
                task: row.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        "SELECT count(*) FROM jot WHERE task = ?1 AND state = 'unverified'",
        [task],
        |row| row.get(0),
    )?;
    let shown = i64::try_from(hits.len()).unwrap_or(i64::MAX);
    Ok((
        hits,
        usize::try_from(total.saturating_sub(shown)).unwrap_or(0),
    ))
}
