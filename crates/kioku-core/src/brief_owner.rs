//! What waits for the owner of the house and what the owner said yes to in the last day, as the brief tells it.

use crate::brief_extra::{Pick, Picks};
use crate::brief_layout::{OK_ROWS, OWNER_ROWS};
use crate::brief_read::{Look, PLACE, picks};
use crate::error::Result;
use rusqlite::{Connection, Row};

/// Alive tasks of the owner: the ones with the mark, not the ones of work that the owner took.
pub(crate) const FOR_OWNER: &str =
    "t.state <> 'closed' AND t.idea = 0 AND t.area = 0 AND t.for_owner = 1";

fn waiting_line(row: &Row<'_>) -> rusqlite::Result<Pick> {
    Ok(Pick {
        id: row.get(0)?,
        drawer: row.get(1)?,
        title: row.get(2)?,
        who: None,
        text: String::new(),
    })
}

/// The tasks of the owner that are alive, the newest first; a tie of date breaks by the order they were written.
/// The same tasks `kioku list --for-owner` lists.
pub(crate) fn waiting(conn: &Connection, look: Look<'_>) -> Result<Picks> {
    picks(
        conn,
        look,
        (
            &format!("FROM task AS t WHERE {FOR_OWNER} AND {PLACE}"),
            "t.id, t.drawer, t.title",
            "t.created_at DESC, t.rowid DESC",
        ),
        OWNER_ROWS,
        waiting_line,
    )
}

fn ok_line(row: &Row<'_>) -> rusqlite::Result<Pick> {
    let phrase: String = row.get(4)?;
    Ok(Pick {
        id: row.get(0)?,
        drawer: row.get(1)?,
        title: row.get(2)?,
        who: Some(row.get(3)?),
        text: phrase.lines().next().unwrap_or_default().to_owned(),
    })
}

/// The tasks of the owner closed as done in the last 24 hours with the phrase of the owner, the one closed last
/// first. The phrase is the decision of the task that proves the closing, never another decision it had saved.
pub(crate) fn oks(conn: &Connection, look: Look<'_>) -> Result<Picks> {
    picks(
        conn,
        look,
        (
            &format!(
                "FROM task AS t \
                 JOIN task_step AS s ON s.id = t.step AND s.action = 'close' \
                 JOIN memory AS m ON t.proof = 'memory #' || m.id AND m.task = t.id AND m.kind = 'decision' \
                 WHERE t.for_owner = 1 AND t.state = 'closed' AND t.result = 'done' \
                 AND s.at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-1 day') AND {PLACE}"
            ),
            "t.id, t.drawer, t.title, s.agent, m.body",
            "s.at DESC, t.rowid DESC",
        ),
        OK_ROWS,
        ok_line,
    )
}
