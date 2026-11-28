//! The place the live children of a closed task go to: a live task of the same drawer that is not inside it.

use crate::error::{Error, Result};
use crate::task::TaskRow;
use rusqlite::{Connection, OptionalExtension, Transaction};

pub(crate) fn is_inside(conn: &Connection, id: &str, outer: &str) -> Result<bool> {
    let mut at = Some(id.to_owned());
    for _ in 0..1_000 {
        let Some(current) = at else {
            return Ok(false);
        };
        if current == outer {
            return Ok(true);
        }
        at = conn
            .query_row("SELECT parent FROM task WHERE id = ?1", [&current], |row| {
                row.get(0)
            })
            .optional()?
            .flatten();
    }
    Ok(false)
}

pub(crate) fn check_place(tx: &Transaction<'_>, row: &TaskRow, place: &TaskRow) -> Result<()> {
    let why = if place.state == "closed" {
        format!("task {} is closed", place.id)
    } else if place.id == row.id {
        "it is the task being closed".to_owned()
    } else if place.drawer != row.drawer {
        format!("it is in drawer {}, not {}", place.drawer, row.drawer)
    } else if is_inside(tx, &place.id, &row.id)? {
        format!("it hangs inside {}", row.id)
    } else {
        return Ok(());
    };
    Err(Error::Refused(format!(
        "the children of {} cannot go to {}: {why}; choose a live task of the same drawer that is not inside it",
        row.id, place.id
    )))
}
