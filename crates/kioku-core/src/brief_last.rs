//! Where the one who comes in wrote last, as the brief tells it: the alive tasks of any drawer in which the caller
//! saved a memory or wrote a note in the last days. Work saved from the folder of another drawer, or in a task that
//! was opened and never taken, is in no row of the brief of the folder; this is how the next session learns of it.

use crate::brief_extra::Last;
use crate::brief_layout::LAST_ROWS;
use crate::error::Result;
use crate::task_took::took_form;
use rusqlite::Connection;

/// How many days back a writing still counts.
pub const LAST_DAYS: u32 = 7;

/// The tasks the caller (`?1`) wrote in since the moment `?2` days ago, each with the moment of its newest writing. A
/// note that a take wrote is not a writing of the agent.
fn wrote() -> String {
    let since = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || ?2 || ' days')";
    format!(
        "SELECT task, max(at) AS at FROM ( \
         SELECT m.task AS task, m.created_at AS at FROM memory AS m \
         WHERE m.owner = ?1 AND m.task IS NOT NULL AND m.created_at > {since} \
         UNION ALL \
         SELECT n.task, n.created_at FROM task_note AS n \
         WHERE n.author = ?1 AND NOT {} AND n.created_at > {since}) \
         GROUP BY task",
        took_form("n.text")
    )
}

/// The alive tasks of work among them, the one written last first, with the newest note that a person wrote. The
/// personal drawer never comes, and an agent tied to drawers only reads those.
fn query() -> String {
    format!(
        "SELECT t.id, t.drawer, t.title, t.state, t.holder, substr(w.at, 1, 10), \
         (SELECT substr(n.text, 1, 800) FROM task_note AS n WHERE n.task = t.id AND NOT {} ORDER BY n.id DESC LIMIT 1) \
         FROM ({}) AS w JOIN task AS t ON t.id = w.task \
         WHERE t.state <> 'closed' AND t.idea = 0 AND t.area = 0 AND t.for_owner = 0 \
         AND t.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) \
         AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) \
         OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1)) \
         ORDER BY w.at DESC, t.rowid DESC LIMIT ?3",
        took_form("n.text"),
        wrote()
    )
}

/// Reads up to `LAST_ROWS` tasks where `caller` wrote last, leaving out the ones in `shown`, which the brief already
/// tells in its rows of work. The second value says whether the task written last of all is one of those left in:
/// then what the caller left last is not in the rows of work, and the brief tells these tasks before them.
pub(crate) fn read(conn: &Connection, caller: &str, shown: &[&str]) -> Result<(Vec<Last>, bool)> {
    let room = i64::try_from(LAST_ROWS.saturating_add(shown.len())).unwrap_or(i64::MAX);
    let mut statement = conn.prepare(&query())?;
    let rows = statement
        .query_map((caller, LAST_DAYS, room), |row| {
            Ok(Last {
                id: row.get(0)?,
                drawer: row.get(1)?,
                title: row.get(2)?,
                state: row.get(3)?,
                holder: row.get(4)?,
                day: row.get(5)?,
                note: row.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let first = rows
        .first()
        .is_some_and(|row| !shown.contains(&row.id.as_str()));
    let rows = rows
        .into_iter()
        .filter(|row| !shown.contains(&row.id.as_str()))
        .take(LAST_ROWS)
        .collect();
    Ok((rows, first))
}
