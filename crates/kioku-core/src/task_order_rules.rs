//! The rules that tell whether a task may go after another one: both of one kind, neither the task itself nor one that
//! it already goes after, no circle, and both tasks of work. The database keeps the same rules for whoever writes to it
//! by hand.

use crate::error::{Error, Result};
use crate::task::TaskRow;
use crate::task_move::is_personal;
use rusqlite::Connection;
use std::collections::{BTreeMap, VecDeque};

/// Refuses a task of the ideas: an idea or the parent of the ideas is not moved, not hung from and not put in order.
/// `rule` says what to do instead.
pub(crate) fn check_work(row: &TaskRow, rule: &str) -> Result<()> {
    let kind = match row.idea {
        0 => return Ok(()),
        1 => "an idea",
        _ => "the parent of the ideas of its drawer",
    };
    Err(Error::Refused(format!("task {} is {kind}; {rule}", row.id)))
}

/// Refuses an order between the personal drawer and the others, whichever goes first.
pub(crate) fn check_mix(conn: &Connection, drawer: &str, earlier: &TaskRow) -> Result<()> {
    if is_personal(conn, drawer)? == is_personal(conn, &earlier.drawer)? {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "task {} and the task that would go after it are not both personal: personal tasks are not put in order with the others; choose an earlier task of the same kind",
        earlier.id
    )))
}

/// The way from `from` to `to` following the tasks each one goes after, when there is one: `from` first, `to` last.
fn way(conn: &Connection, from: &str, to: &str) -> Result<Option<Vec<String>>> {
    let mut came: BTreeMap<String, String> = BTreeMap::new();
    let mut queue = VecDeque::from([from.to_owned()]);
    let mut statement =
        conn.prepare("SELECT earlier FROM task_after WHERE task = ?1 ORDER BY earlier")?;
    while let Some(at) = queue.pop_front() {
        if at == to {
            let mut path = vec![at.clone()];
            let mut back = at;
            while let Some(before) = came.get(&back) {
                path.push(before.clone());
                back = before.clone();
            }
            path.reverse();
            return Ok(Some(path));
        }
        let next = statement
            .query_map([&at], |found| found.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for id in next {
            if id != from && !came.contains_key(&id) {
                came.insert(id.clone(), at.clone());
                queue.push_back(id);
            }
        }
    }
    Ok(None)
}

/// Refuses an order that the task cannot take: after itself, after one it already goes after, or one that would make
/// a circle.
pub(crate) fn check_new(conn: &Connection, row: &TaskRow, earlier: &TaskRow) -> Result<()> {
    if row.id == earlier.id {
        return Err(Error::Refused(format!(
            "task {} cannot go after itself; choose another task with --after <task>",
            row.id
        )));
    }
    let there: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM task_after WHERE task = ?1 AND earlier = ?2)",
        (&row.id, &earlier.id),
        |found| found.get(0),
    )?;
    if there {
        return Err(Error::Refused(format!(
            "task {} already goes after {}; there is nothing to add",
            row.id, earlier.id
        )));
    }
    if let Some(path) = way(conn, &earlier.id, &row.id)? {
        let links: Vec<String> = path
            .iter()
            .zip(path.iter().skip(1))
            .map(|(later, earlier)| format!("{later} goes after {earlier}"))
            .collect();
        return Err(Error::Refused(format!(
            "task {task} cannot go after {earlier}: {links}, so the order would make a cycle; take one of those orders away first with `kioku edit <task> --drop-after <earlier> --reason <why>`",
            task = row.id,
            earlier = earlier.id,
            links = links.join(", ")
        )));
    }
    Ok(())
}
