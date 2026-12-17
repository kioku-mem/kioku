//! Listing the areas of a drawer: each with its short name, its memories and what lives under it. The list of tasks
//! reads them too, for the line it ends with.

use crate::connection::Store;
use crate::error::Result;
use crate::search::Scope;
use crate::task_list::{SCOPE, resolve_scope};
use rusqlite::Connection;

/// An area as a list tells it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AreaCard {
    /// The id.
    pub id: String,
    /// `open` or `closed`.
    pub state: String,
    /// The title.
    pub title: String,
    /// The short name.
    pub name: String,
    /// The id of its drawer.
    pub drawer: String,
    /// The current memories of the area and of the tasks under it.
    pub memories: i64,
    /// The tasks under it that someone holds.
    pub active: i64,
    /// The tasks under it that are open and wait for nothing.
    pub ready: i64,
    /// The tasks under it that are alive and neither held nor ready.
    pub waiting: i64,
}

/// A list of areas to read.
#[derive(Clone, Copy, Debug)]
pub struct ListAreas<'a> {
    /// Where to look.
    pub scope: Scope<'a>,
    /// Whether the closed areas are listed and not the alive ones.
    pub closed: bool,
}

/// The areas a list found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AreasListed {
    /// The drawer that was read, or `None` for every drawer.
    pub drawer: Option<String>,
    /// Whether these are the closed areas.
    pub closed: bool,
    /// The areas, by short name.
    pub areas: Vec<AreaCard>,
}

/// The tasks under an area that are in its drawer, at any level; a task of another drawer, and what hangs from it, is
/// left out.
const BELOW: &str = "WITH RECURSIVE below (id) AS ( \
         SELECT id FROM task WHERE parent = ?1 AND drawer = ?2 \
         UNION SELECT t.id FROM task AS t JOIN below AS b ON t.parent = b.id WHERE t.drawer = ?2)";

/// Whether a task waits for a task that is not closed.
const WAITS: &str = "EXISTS (SELECT 1 FROM task_after AS a JOIN task AS e ON e.id = a.earlier \
     WHERE a.task = t.id AND e.state <> 'closed')";

/// The current memories of an area and of the tasks under it that live in its drawer, at any level, whether the task is
/// closed or not. The same number everywhere an area says how many memories it has.
pub(crate) fn memories_under(conn: &Connection, id: &str, drawer: &str) -> Result<i64> {
    Ok(conn.query_row(
        &format!(
            "{BELOW} SELECT count(*) FROM memory WHERE state = 'current' \
             AND (task = ?1 OR task IN (SELECT id FROM below))"
        ),
        (id, drawer),
        |row| row.get(0),
    )?)
}

fn counted(conn: &Connection, id: &str, drawer: &str) -> Result<(i64, i64, i64, i64)> {
    let memories = memories_under(conn, id, drawer)?;
    let (active, ready, waiting) = conn.query_row(
        &format!(
            "{BELOW} SELECT \
             coalesce(sum(t.state = 'active'), 0), \
             coalesce(sum(t.state = 'open' AND NOT {WAITS}), 0), \
             coalesce(sum(t.state <> 'closed' AND t.state <> 'active' AND NOT (t.state = 'open' AND NOT {WAITS})), 0) \
             FROM task AS t WHERE t.id IN (SELECT id FROM below)"
        ),
        (id, drawer),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    Ok((memories, active, ready, waiting))
}

/// The areas that `agent` may see in `drawer` (every drawer for `None`), alive or closed, by short name.
pub(crate) fn read(
    conn: &Connection,
    agent: &str,
    drawer: Option<&str>,
    closed: bool,
) -> Result<Vec<AreaCard>> {
    let mut statement = conn.prepare(&format!(
        "SELECT t.id, t.state, t.title, coalesce(t.name, ''), t.drawer FROM task AS t {SCOPE} AND t.area = 1 \
         AND (CASE WHEN ?4 THEN t.state = 'closed' ELSE t.state <> 'closed' END) \
         ORDER BY lower(t.name), t.id"
    ))?;
    let found = statement
        .query_map((agent, None::<&str>, drawer, closed), |row| {
            Ok(AreaCard {
                id: row.get(0)?,
                state: row.get(1)?,
                title: row.get(2)?,
                name: row.get(3)?,
                drawer: row.get(4)?,
                memories: 0,
                active: 0,
                ready: 0,
                waiting: 0,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    found
        .into_iter()
        .map(|card| {
            let (memories, active, ready, waiting) = counted(conn, &card.id, &card.drawer)?;
            Ok(AreaCard {
                memories,
                active,
                ready,
                waiting,
                ..card
            })
        })
        .collect()
}

impl Store {
    /// Lists the areas for `caller`: the alive ones, or the closed ones. An agent tied to some drawers sees only
    /// those.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the drawer cannot be used.
    pub fn list_areas(&self, caller: &str, list: &ListAreas<'_>) -> Result<AreasListed> {
        let agent = self.agent(caller)?;
        let drawer = resolve_scope(&self.conn, &agent, list.scope)?;
        let areas = read(&self.conn, &agent.name, drawer.as_deref(), list.closed)?;
        Ok(AreasListed {
            drawer,
            closed: list.closed,
            areas,
        })
    }
}
