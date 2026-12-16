//! What stops a relocation before it is written: an area, a task that hangs from an area, an idea, a task that an
//! agent holds and a task that has a live twin where it would go. The database keeps the rules too; these checks say
//! the cause and the way forward.

use crate::error::{Error, Result};
use crate::task::TaskRow;
use rusqlite::{Connection, OptionalExtension};

/// The name of the owner of the house.
fn owner_name(conn: &Connection) -> Result<String> {
    Ok(
        conn.query_row("SELECT name FROM agent WHERE kind = 'owner'", [], |row| {
            row.get(0)
        })?,
    )
}

/// What an area is told when it is asked to change drawer.
fn area_stays(id: &str) -> Error {
    Error::Refused(format!(
        "task {id} is an area, and an area stays in its drawer: leave it where it is, or take the tasks that hang from it out of the area with `kioku move <task> --to <task> --reason <why>` and relocate them one by one"
    ))
}

/// The first task of work of the drawer that is not inside the tree of `root`, does not wait for the owner and does not
/// hang, near or far, from an area, when there is one: the place that `kioku move` can give to a task that hangs from
/// an area, so that it leaves the area.
fn way_out(conn: &Connection, root: &TaskRow) -> Result<Option<String>> {
    let found = conn
        .query_row(
            "WITH RECURSIVE inside (id) AS (SELECT id FROM task WHERE id = ?1 \
             UNION ALL SELECT t.id FROM task AS t JOIN inside ON t.parent = inside.id), \
             below (id) AS (SELECT id FROM task WHERE parent IN (SELECT id FROM task WHERE area <> 0) \
             UNION ALL SELECT t.id FROM task AS t JOIN below ON t.parent = below.id) \
             SELECT id FROM task WHERE drawer = ?2 AND state <> 'closed' AND idea = 0 AND area = 0 AND for_owner = 0 \
             AND id NOT IN (SELECT id FROM inside) AND id NOT IN (SELECT id FROM below) ORDER BY rowid LIMIT 1",
            (&root.id, &root.drawer),
            |row| row.get(0),
        )
        .optional()?;
    Ok(found)
}

/// Refuses an area, and a task that hangs from an area of its own drawer when a place exists to move it to, with the
/// order that moves it; says which area a task hangs from when it goes along with it.
pub(crate) fn check_root(conn: &Connection, root: &TaskRow) -> Result<Option<(String, String)>> {
    if root.area {
        return Err(area_stays(&root.id));
    }
    let Some(mother) = root.parent.as_deref() else {
        return Ok(None);
    };
    let (area, drawer): (bool, String) = conn.query_row(
        "SELECT area <> 0, drawer FROM task WHERE id = ?1",
        [mother],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if !area {
        return Ok(None);
    }
    if drawer == root.drawer
        && let Some(other) = way_out(conn, root)?
    {
        let phrase = if root.for_owner {
            " --ok \"<what the owner said>\""
        } else {
            ""
        };
        return Err(Error::Refused(format!(
            "task {id} hangs from the area {mother}, and an area stays in its drawer: take it out of the area first with `kioku move {id} --to {other} --reason <why>{phrase}`, then relocate it",
            id = root.id
        )));
    }
    Ok(Some((mother.to_owned(), drawer)))
}

/// Refuses an area, a task that is an idea or the parent of the ideas, one that an agent holds (the task that waits for
/// the owner and that the owner holds parked is not held in that sense: the owner is who relocates), and one that has
/// a live twin in the drawer it would go to (the same title, the same mark and the same place: what `kioku open`
/// refuses).
pub(crate) fn check_tasks(conn: &Connection, ids: &[String], to: &str) -> Result<()> {
    let owner = owner_name(conn)?;
    let mut read = conn
        .prepare("SELECT idea, state, holder, area <> 0, for_owner <> 0 FROM task WHERE id = ?1")?;
    let mut twin = conn.prepare(
        "SELECT other.id FROM task AS t JOIN task AS other ON other.drawer = ?2 AND other.state <> 'closed' \
         AND other.idea = t.idea AND other.title_key = t.title_key \
         AND (other.parent IS t.parent OR other.parent IS NULL OR t.parent IS NULL) AND other.id IS NOT t.parent \
         WHERE t.id = ?1 AND t.state <> 'closed' ORDER BY other.id LIMIT 1",
    )?;
    for id in ids {
        let (idea, state, holder, area, for_owner): (i64, String, Option<String>, bool, bool) =
            read.query_row([id], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?;
        if area {
            return Err(area_stays(id));
        }
        if idea != 0 {
            return Err(Error::Refused(format!(
                "task {id} is an idea or the parent of the ideas, and ideas are not relocated; leave it where it is"
            )));
        }
        let owners_own =
            for_owner && state == "parked" && holder.as_deref() == Some(owner.as_str());
        if let (true, Some(holder)) = (
            (state == "active" || state == "parked") && !owners_own,
            holder,
        ) {
            return Err(Error::Refused(format!(
                "task {id} is held by {holder}: a task that an agent holds is not relocated; ask {holder} to close it or hand it over first"
            )));
        }
        let other: Option<String> = twin.query_row((id, to), |row| row.get(0)).optional()?;
        if let Some(other) = other {
            return Err(Error::Refused(format!(
                "the same task is already alive in drawer {to}: {other} is the twin of {id}; close one of them or give one another title first"
            )));
        }
    }
    Ok(())
}
