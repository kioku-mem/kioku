//! The areas of a drawer as the brief tells them: each with its three counts, what hangs from no area and what hangs
//! from an area of another drawer. Which task is under an area is read here for the order of the work sections too.

use crate::brief_extra::{AreaLine, Areas};
use crate::brief_layout::AREA_ROWS;
use crate::brief_read::Look;
use crate::error::Result;
use crate::task_area_list;
use rusqlite::Connection;

/// For each task that is not closed and has a parent, the tasks above it up to the first area: the area is the last
/// one that comes out. It starts a query as its first words.
pub(crate) const UP: &str = "WITH RECURSIVE up (task, node) AS ( \
     SELECT t.id, t.parent FROM task AS t WHERE t.parent IS NOT NULL AND t.state <> 'closed' \
     UNION SELECT up.task, p.parent FROM up JOIN task AS p ON p.id = up.node \
     WHERE p.area = 0 AND p.parent IS NOT NULL)";

/// Whether a task hangs from an area, in a query that starts with `UP`: sorted by it, what hangs from no area comes
/// before what hangs from one.
pub(crate) const HUNG: &str = "EXISTS (SELECT 1 FROM up JOIN task AS a ON a.id = up.node AND a.area = 1 WHERE up.task = t.id)";

/// The tasks of the work of a drawer that are alive: `?1` is the drawer.
const ALIVE: &str =
    "t.drawer = ?1 AND t.state <> 'closed' AND t.idea = 0 AND t.area = 0 AND t.for_owner = 0";

fn count(conn: &Connection, query: &str, drawer: &str) -> Result<usize> {
    let total: i64 = conn.query_row(query, [drawer], |row| row.get(0))?;
    Ok(usize::try_from(total).unwrap_or(0))
}

/// The areas of another drawer that alive tasks of `drawer` hang from, and how many tasks hang from them.
fn crossing(conn: &Connection, drawer: &str) -> Result<(usize, Vec<String>)> {
    let mut statement = conn.prepare(&format!(
        "{UP} SELECT a.drawer || ' ' || coalesce(a.name, '') FROM task AS t \
         JOIN up ON up.task = t.id JOIN task AS a ON a.id = up.node AND a.area = 1 \
         WHERE {ALIVE} AND a.drawer <> t.drawer"
    ))?;
    let found = statement
        .query_map([drawer], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total = found.len();
    let mut names = found;
    names.sort();
    names.dedup();
    Ok((total, names))
}

/// Reads the areas of the drawer the look is of; the whole house has none to tell.
pub(crate) fn read(conn: &Connection, look: Look<'_>) -> Result<Areas> {
    let Some(drawer) = look.drawer else {
        return Ok(Areas::default());
    };
    let cards = task_area_list::read(conn, look.caller, Some(drawer), false)?;
    let (crossing, crossing_names) = crossing(conn, drawer)?;
    let loose = if cards.is_empty() {
        0
    } else {
        count(
            conn,
            &format!("{UP} SELECT count(*) FROM task AS t WHERE {ALIVE} AND NOT {HUNG}"),
            drawer,
        )?
    };
    let more = cards.len().saturating_sub(AREA_ROWS);
    let lines = cards
        .into_iter()
        .take(AREA_ROWS)
        .map(|card| AreaLine {
            name: card.name,
            id: card.id,
            active: card.active,
            ready: card.ready,
            waiting: card.waiting,
        })
        .collect();
    Ok(Areas {
        lines,
        more,
        loose,
        crossing,
        crossing_names,
    })
}
