//! Reading what the brief shows: the tasks that are alive in a drawer or in the house, in the order each section
//! tells them, and how many more there are than the section has room for.

use crate::brief::{BriefRow, Rows};
use crate::brief_areas::{HUNG, UP};
use crate::brief_extra::{Pick, Picks};
use crate::error::Result;
use crate::task_took::took_form;
use rusqlite::{Connection, Row};

/// The three kinds of work the brief shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Active,
    Parked,
    Open,
}

impl Kind {
    fn state(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Parked => "parked",
            Self::Open => "open",
        }
    }
}

/// What a read looks at: the caller, and the drawer or, with `None`, the house without its personal drawer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look<'a> {
    pub(crate) caller: &'a str,
    pub(crate) drawer: Option<&'a str>,
}

/// The place that `?1` (the caller) and `?2` (the drawer) say: the drawer, or the house without its personal drawer, and
/// only the drawers the caller is tied to.
pub(crate) const PLACE: &str = "(?2 IS NOT NULL OR t.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system'))) \
     AND (?2 IS NULL OR t.drawer = ?2) \
     AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1))";

/// The tasks of work that are in `state` (`?3`) in the place that `?1` and `?2` say. An area and a task of the owner
/// are not work of the agent: they have their own sections.
fn work() -> String {
    format!(
        "FROM task AS t WHERE t.idea = 0 AND t.area = 0 AND t.for_owner = 0 AND t.state = ?3 AND {PLACE}"
    )
}

/// When the task moved last: its newest event that is not a question (a note leaves an event) or its newest memory.
const MOVED: &str = "max(t.created_at, \
     coalesce((SELECT max(e.at) FROM event AS e WHERE e.task = t.id AND e.action <> 'asked'), t.created_at), \
     coalesce((SELECT max(m.created_at) FROM memory AS m WHERE m.task = t.id), t.created_at))";

/// The newest note that parked a task.
const PARKING: &str = "SELECT n.text FROM task_note AS n WHERE n.task = t.id AND n.parking = 1 ORDER BY n.id DESC LIMIT 1";

/// The note a parked task was left with: the newest one that parked it. A note that a take wrote does not count: in its
/// place comes the newest note that a person wrote, of any time.
fn left() -> String {
    format!(
        "(CASE WHEN {} THEN (SELECT substr(n.text, 1, 800) FROM task_note AS n WHERE n.task = t.id AND NOT {} \
         ORDER BY n.id DESC LIMIT 1) ELSE ({}) END)",
        took_form(&format!("({PARKING})")),
        took_form("n.text"),
        PARKING.replace("n.text", "substr(n.text, 1, 800)")
    )
}

/// Whether a take parked the task and nobody wrote a note on it.
fn by_take() -> String {
    format!(
        "coalesce({} AND NOT EXISTS (SELECT 1 FROM task_note AS n WHERE n.task = t.id AND NOT {}), 0)",
        took_form(&format!("({PARKING})")),
        took_form("n.text")
    )
}

fn query(kind: Kind) -> String {
    let (since, left, order) = match kind {
        Kind::Active => (
            format!("substr({MOVED}, 1, 10)"),
            "NULL, 0".to_owned(),
            format!("{MOVED} DESC, t.rowid DESC"),
        ),
        Kind::Parked => (
            format!("substr({MOVED}, 1, 10)"),
            format!("{}, {}", left(), by_take()),
            format!("{MOVED} DESC, t.rowid DESC"),
        ),
        Kind::Open => (
            "''".to_owned(),
            "NULL, 0".to_owned(),
            "t.created_at DESC, t.rowid DESC".to_owned(),
        ),
    };
    format!(
        "{UP} SELECT t.id, t.drawer, t.title, t.holder, {since}, {left} {} ORDER BY {HUNG}, {order} LIMIT ?4",
        work()
    )
}

/// Reads up to `limit` tasks of the kind, and how many more there are.
pub(crate) fn rows(conn: &Connection, look: Look<'_>, kind: Kind, limit: usize) -> Result<Rows> {
    let room = i64::try_from(limit).unwrap_or(i64::MAX);
    let mut statement = conn.prepare(&query(kind))?;
    let rows = statement
        .query_map((look.caller, look.drawer, kind.state(), room), |row| {
            Ok(BriefRow {
                id: row.get(0)?,
                drawer: row.get(1)?,
                title: row.get(2)?,
                holder: row.get(3)?,
                since: row.get(4)?,
                left: row.get(5)?,
                by_take: row.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) {}", work()),
        (look.caller, look.drawer, kind.state()),
        |row| row.get(0),
    )?;
    let more = usize::try_from(total)
        .unwrap_or(0)
        .saturating_sub(rows.len());
    Ok(Rows { rows, more })
}

/// Reads up to `limit` lines of a section that says more than a row of work does. `from` holds the tables and the
/// condition, in the place that `?1` and `?2` say; the lines are `columns` in `order`, and `make` turns each into a pick.
pub(crate) fn picks(
    conn: &Connection,
    look: Look<'_>,
    (from, columns, order): (&str, &str, &str),
    limit: usize,
    make: fn(&Row<'_>) -> rusqlite::Result<Pick>,
) -> Result<Picks> {
    let room = i64::try_from(limit).unwrap_or(i64::MAX);
    let mut statement = conn.prepare(&format!(
        "SELECT {columns} {from} ORDER BY {order} LIMIT ?3"
    ))?;
    let rows = statement
        .query_map((look.caller, look.drawer, room), make)?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) {from}"),
        (look.caller, look.drawer),
        |row| row.get(0),
    )?;
    let more = usize::try_from(total)
        .unwrap_or(0)
        .saturating_sub(rows.len());
    Ok(Picks { rows, more })
}
