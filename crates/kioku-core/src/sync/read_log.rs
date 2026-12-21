//! What the rows that only add up say in a package: steps, notes, links, replacements, disputes, events, versions and
//! what was settled.

use crate::error::{Error, Result};
use crate::sync::json::{Value, json};
use crate::sync::json_read;
use crate::sync::read::{Content, PLACE, named, number_at, pair, set};
use crate::sync::row::{RowKind, find_gid, gid_of};
use rusqlite::Connection;

/// A step of a task.
pub(crate) fn step(conn: &Connection, number: &str) -> Result<Content> {
    let (mut core, task, children) = conn
        .prepare_cached(
            "SELECT agent, action, note, result, reason, proof, at, session, task, children_to FROM task_step WHERE id = ?1",
        )?
        .query_row([number], |row| {
            Ok((
                json!({
                    "agent": row.get::<_, String>(0)?,
                    "action": row.get::<_, String>(1)?,
                    "note": row.get::<_, Option<String>>(2)?,
                    "result": row.get::<_, Option<String>>(3)?,
                    "reason": row.get::<_, Option<String>>(4)?,
                    "proof": row.get::<_, Option<String>>(5)?,
                    "at": row.get::<_, String>(6)?,
                    "session": row.get::<_, Option<String>>(7)?,
                }),
                row.get::<_, Option<String>>(8)?,
                row.get::<_, Option<String>>(9)?,
            ))
        })?;
    set(&mut core, "task", named(conn, RowKind::Task, task)?);
    set(
        &mut core,
        "children_to",
        named(conn, RowKind::Task, children)?,
    );
    Ok(core.into())
}

/// A note of a task.
pub(crate) fn note(conn: &Connection, number: &str) -> Result<Content> {
    let (mut core, task, step) = conn
        .prepare_cached(
            "SELECT author, text, parking, created_at, task, step FROM task_note WHERE id = ?1",
        )?
        .query_row([number], |row| {
            Ok((
                json!({
                    "author": row.get::<_, String>(0)?,
                    "text": row.get::<_, String>(1)?,
                    "parking": row.get::<_, i64>(2)?,
                    "created_at": row.get::<_, String>(3)?,
                }),
                row.get::<_, Option<String>>(4)?,
                number_at(row, 5)?,
            ))
        })?;
    set(&mut core, "task", named(conn, RowKind::Task, task)?);
    set(&mut core, "step", named(conn, RowKind::Step, step)?);
    Ok(core.into())
}

/// A link is the same link whoever made it: its core is the two memories, in the order of their keys.
pub(crate) fn link(conn: &Connection, local: &str) -> Result<Content> {
    let (a, b) = pair(local)?;
    let mut ends = [
        gid_of(conn, RowKind::Memory, &a.to_string())?,
        gid_of(conn, RowKind::Memory, &b.to_string())?,
    ];
    ends.sort();
    let extra = conn
        .prepare_cached("SELECT agent, at FROM link WHERE a = ?1 AND b = ?2")?
        .query_row((a, b), |row| {
            Ok(json!({ "agent": row.get::<_, String>(0)?, "at": row.get::<_, String>(1)? }))
        })?;
    Ok(Content {
        core: json!({ "ends": ends }),
        extra,
    })
}

/// A replacement of a memory, whether it counts or is a fork.
pub(crate) fn replace(conn: &Connection, local: &str) -> Result<Content> {
    let (old, new) = pair(local)?;
    let mut core = conn
        .prepare_cached(
            "SELECT agent, at, reason FROM supersession WHERE old = ?1 AND new = ?2 \
             UNION ALL SELECT agent, at, reason FROM sync_fork WHERE old = ?1 AND new = ?2",
        )?
        .query_row((old, new), |row| {
            Ok(json!({
                "agent": row.get::<_, String>(0)?,
                "at": row.get::<_, String>(1)?,
                "reason": row.get::<_, String>(2)?,
            }))
        })?;
    set(
        &mut core,
        "old",
        named(conn, RowKind::Memory, Some(old.to_string()))?,
    );
    set(
        &mut core,
        "new",
        named(conn, RowKind::Memory, Some(new.to_string()))?,
    );
    Ok(core.into())
}

/// A question to the owner about two memories.
pub(crate) fn dispute(conn: &Connection, number: &str) -> Result<Content> {
    let (at, task, a, b) = conn
        .prepare_cached("SELECT at, task, memory_a, memory_b FROM dispute WHERE id = ?1")?
        .query_row([number], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                number_at(row, 2)?,
                number_at(row, 3)?,
            ))
        })?;
    Ok(json!({
        "at": at,
        "task": named(conn, RowKind::Task, task)?,
        "first": named(conn, RowKind::Memory, a)?,
        "second": named(conn, RowKind::Memory, b)?,
    })
    .into())
}

/// The kind of row whose number the detail of an event of this action carries.
pub(crate) fn told(action: &str) -> Option<RowKind> {
    match action {
        "linked" | "superseded" => Some(RowKind::Memory),
        "jotted" | "reviewed" => Some(RowKind::Jot),
        _ => None,
    }
}

/// The detail of an event with the number after its first `#` taken out, and that number.
fn untold(detail: &str) -> Option<(String, String)> {
    let (before, rest) = detail.split_once('#')?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = rest.strip_prefix(digits.as_str())?;
    (!digits.is_empty()).then(|| (format!("{before}#{PLACE}{after}"), digits))
}

/// Something that happened.
pub(crate) fn event(conn: &Connection, number: &str) -> Result<Content> {
    let (at, agent, action, detail, names) = conn
        .prepare_cached(
            "SELECT at, agent, action, detail, memory, task, step, note FROM event WHERE id = ?1",
        )?
        .query_row([number], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                (
                    number_at(row, 4)?,
                    row.get::<_, Option<String>>(5)?,
                    number_at(row, 6)?,
                    number_at(row, 7)?,
                ),
            ))
        })?;
    let mut detail = detail;
    let mut about = Value::Null;
    if let Some(kind) = told(&action)
        && let Some((text, local)) = detail.as_deref().and_then(untold)
        && let Some(gid) = find_gid(conn, kind, &local)?
    {
        detail = Some(text);
        about = Value::String(gid);
    }
    Ok(json!({
        "at": at,
        "agent": agent,
        "action": action,
        "detail": detail,
        "about": about,
        "memory": named(conn, RowKind::Memory, names.0)?,
        "task": named(conn, RowKind::Task, names.1)?,
        "step": named(conn, RowKind::Step, names.2)?,
        "note": named(conn, RowKind::Note, names.3)?,
    })
    .into())
}

/// A version of a part.
pub(crate) fn version(conn: &Connection, gid: &str) -> Result<Content> {
    let (item, part, value, extra) = conn
        .prepare_cached(
            "SELECT item, part, value, agent, at, saw FROM sync_version WHERE gid = ?1",
        )?
        .query_row([gid], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                json!({
                    "agent": row.get::<_, String>(3)?,
                    "at": row.get::<_, String>(4)?,
                    "saw": row.get::<_, String>(5)?,
                }),
            ))
        })?;
    let value: Value = json_read::parse(&value)
        .map_err(|error| Error::Storage(format!("a stored version is damaged: {error}")))?;
    let parents = conn
        .prepare_cached("SELECT parent FROM sync_parent WHERE child = ?1 ORDER BY parent")?
        .query_map([gid], |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(Content {
        core: json!({ "item": item, "part": part, "value": value, "parents": parents }),
        extra,
    })
}

/// A fork that somebody left as it is.
pub(crate) fn settle(conn: &Connection, fork: &str) -> Result<Content> {
    let extra = conn
        .prepare_cached("SELECT agent, at FROM sync_settled WHERE fork = ?1")?
        .query_row([fork], |row| {
            Ok(json!({ "agent": row.get::<_, String>(0)?, "at": row.get::<_, String>(1)? }))
        })?;
    Ok(Content {
        core: json!({ "fork": fork }),
        extra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_of_a_detail_comes_out_and_the_rest_stays() {
        assert_eq!(
            untold("jot #12 accepted"),
            Some(("jot #* accepted".to_owned(), "12".to_owned()))
        );
        assert_eq!(untold("by #7"), Some(("by #*".to_owned(), "7".to_owned())));
        assert_eq!(untold("no number"), None);
        assert_eq!(untold("a # alone"), None);
    }
}
