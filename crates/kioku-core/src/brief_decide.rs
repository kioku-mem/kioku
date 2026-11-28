//! The tasks the owner may need to decide on: the ones whose parts are all closed, and the ones that come from a
//! memory that no longer counts.

use crate::brief_extra::{Pick, Picks};
use crate::brief_layout::{MOTHER_ROWS, STALE_ROWS};
use crate::brief_read::{Look, PLACE, picks};
use crate::error::Result;
use crate::render::escape_line;
use rusqlite::{Connection, OptionalExtension, Row};

/// Alive tasks of work, not of the owner, with at least one part and no part alive.
pub(crate) const NO_LIVE_CHILDREN: &str = "t.state <> 'closed' AND t.idea = 0 AND t.area = 0 AND t.for_owner = 0 \
     AND EXISTS (SELECT 1 FROM task AS c WHERE c.parent = t.id) \
     AND NOT EXISTS (SELECT 1 FROM task AS c WHERE c.parent = t.id AND c.state <> 'closed')";

/// Alive tasks of work, not of the owner, pinned to a memory that was replaced, is of the archive, or is current but
/// of another agent and was copied by someone else.
pub(crate) const STALE_DECISION: &str = "t.state <> 'closed' AND t.idea = 0 AND t.area = 0 AND t.for_owner = 0 \
     AND t.decision IN (SELECT m.id FROM memory AS m WHERE m.state <> 'current' OR EXISTS ( \
         SELECT 1 FROM memory AS c WHERE c.origin = 'adopted:' || m.owner || '#' || m.id AND c.owner <> m.owner))";

fn plain(row: &Row<'_>) -> rusqlite::Result<Pick> {
    Ok(Pick {
        id: row.get(0)?,
        drawer: row.get(1)?,
        title: row.get(2)?,
        who: None,
        text: String::new(),
    })
}

/// The tasks with every part closed, the newest first.
pub(crate) fn mothers(conn: &Connection, look: Look<'_>) -> Result<Picks> {
    picks(
        conn,
        look,
        (
            &format!("FROM task AS t WHERE {NO_LIVE_CHILDREN} AND {PLACE}"),
            "t.id, t.drawer, t.title",
            "t.created_at DESC, t.rowid DESC",
        ),
        MOTHER_ROWS,
        plain,
    )
}

fn pinned(row: &Row<'_>) -> rusqlite::Result<Pick> {
    let memory: i64 = row.get(3)?;
    Ok(Pick {
        text: memory.to_string(),
        ..plain(row)?
    })
}

/// The end of the chain of replacements that starts at `memory`: the memory that counts today.
fn today(conn: &Connection, memory: i64) -> Result<i64> {
    let mut at = memory;
    for _ in 0..10_000 {
        let next: Option<i64> = conn
            .query_row("SELECT new FROM supersession WHERE old = ?1", [at], |row| {
                row.get(0)
            })
            .optional()?;
        match next {
            Some(found) => at = found,
            None => break,
        }
    }
    Ok(at)
}

/// Says why the memory a task is pinned to no longer counts.
fn why(conn: &Connection, memory: i64) -> Result<String> {
    let (state, owner): (String, String) = conn.query_row(
        "SELECT state, owner FROM memory WHERE id = ?1",
        [memory],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(match state.as_str() {
        "superseded" => format!("decision #{memory} now #{}", today(conn, memory)?),
        "archived" => format!("decision #{memory} in the archive"),
        _ => {
            let copier: Option<String> = conn
                .query_row(
                    "SELECT c.owner FROM memory AS c WHERE c.origin = 'adopted:' || ?2 || '#' || ?1 AND c.owner <> ?2 \
                     ORDER BY c.id DESC LIMIT 1",
                    (memory, &owner),
                    |row| row.get(0),
                )
                .optional()?;
            match copier {
                Some(name) => format!("decision #{memory} copied by {}", escape_line(&name)),
                None => format!("decision #{memory}"),
            }
        }
    })
}

/// The tasks that come from a memory that no longer counts, the newest first, each with why.
pub(crate) fn stale(conn: &Connection, look: Look<'_>) -> Result<Picks> {
    let mut found = picks(
        conn,
        look,
        (
            &format!("FROM task AS t WHERE {STALE_DECISION} AND {PLACE}"),
            "t.id, t.drawer, t.title, t.decision",
            "t.created_at DESC, t.rowid DESC",
        ),
        STALE_ROWS,
        pinned,
    )?;
    for pick in &mut found.rows {
        let memory: i64 = pick.text.parse().unwrap_or_default();
        pick.text = why(conn, memory)?;
    }
    Ok(found)
}
