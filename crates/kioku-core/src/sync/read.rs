//! What a row of the house says in a package: a core that never changes, from which its key comes, and some extra that
//! helps the other node and may differ from one node to another. Numbers of this house are written as global keys.

use crate::error::{Error, Result};
use crate::sync::drawers;
use crate::sync::json::{Value, json};
use crate::sync::read_log;
use crate::sync::row::{RowKind, gid_of};
use rusqlite::{Connection, Row};

/// The start of the origin of a memory that is a copy of the memory of another agent.
pub(crate) const ADOPTED: &str = "adopted:";
/// What stands in the detail of an event in the place of a number of this house.
pub(crate) const PLACE: &str = "*";

/// What a row says.
pub(crate) struct Content {
    /// What never changes.
    pub(crate) core: Value,
    /// What is only good to know.
    pub(crate) extra: Value,
}

impl From<Value> for Content {
    fn from(core: Value) -> Self {
        Self {
            core,
            extra: Value::Null,
        }
    }
}

/// The key of a row that another one names, or null when it names none.
pub(crate) fn named(conn: &Connection, kind: RowKind, local: Option<String>) -> Result<Value> {
    local.map_or(Ok(Value::Null), |local| {
        Ok(Value::String(gid_of(conn, kind, &local)?))
    })
}

pub(crate) fn number_at(row: &Row<'_>, at: usize) -> rusqlite::Result<Option<String>> {
    Ok(row
        .get::<_, Option<i64>>(at)?
        .map(|number| number.to_string()))
}

/// The two numbers of a pair written `<a>:<b>`.
pub(crate) fn pair(local: &str) -> Result<(i64, i64)> {
    local
        .split_once(':')
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .ok_or_else(|| Error::Storage(format!("'{local}' does not name a pair of memories")))
}

fn task(conn: &Connection, id: &str) -> Result<Content> {
    Ok(conn
        .prepare_cached("SELECT uid, created_by, created_at, debt, idea FROM task WHERE id = ?1")?
        .query_row([id], |row| {
            Ok(Content {
                core: json!({
                    "uid": row.get::<_, String>(0)?,
                    "created_by": row.get::<_, String>(1)?,
                    "created_at": row.get::<_, String>(2)?,
                    "debt": row.get::<_, i64>(3)?,
                    "idea": row.get::<_, i64>(4)?,
                }),
                extra: json!({ "id": id }),
            })
        })?)
}

fn memory(conn: &Connection, number: &str) -> Result<Content> {
    let (mut core, extra, origin, task, drawer) = conn
        .prepare_cached(
            "SELECT kind, title, body, owner, created_at, via, commit_hash, uid, state = 'archived', origin, task, drawer \
             FROM memory WHERE id = ?1",
        )?
        .query_row([number], |row| {
            Ok((
                json!({
                    "kind": row.get::<_, String>(0)?,
                    "title": row.get::<_, String>(1)?,
                    "body": row.get::<_, String>(2)?,
                    "owner": row.get::<_, String>(3)?,
                    "created_at": row.get::<_, String>(4)?,
                    "via": row.get::<_, String>(5)?,
                    "commit": row.get::<_, Option<String>>(6)?,
                }),
                json!({
                    "uid": row.get::<_, String>(7)?,
                    "archived": row.get::<_, i64>(8)?,
                }),
                row.get::<_, Option<String>>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, String>(11)?,
            ))
        })?;
    let source = origin
        .as_deref()
        .and_then(|text| text.strip_prefix(ADOPTED))
        .and_then(|rest| rest.rsplit_once('#'))
        .map(|(_, source)| source.to_owned());
    let copied = source.is_some();
    set(&mut core, "adopted", named(conn, RowKind::Memory, source)?);
    set(
        &mut core,
        "origin",
        origin
            .filter(|_| !copied)
            .map_or(Value::Null, Value::String),
    );
    set(&mut core, "task", named(conn, RowKind::Task, task)?);
    let mut extra = extra;
    set(&mut extra, "number", whole(number));
    set(
        &mut extra,
        "drawer",
        Value::String(drawers::word(conn, &drawer)?),
    );
    Ok(Content { core, extra })
}

/// A number written in digits, as a number.
fn whole(text: &str) -> Value {
    text.parse::<i64>().map_or(Value::Null, Value::Number)
}

pub(crate) fn set(object: &mut Value, name: &str, value: Value) {
    if let Some(map) = object.as_object_mut() {
        map.insert(name.to_owned(), value);
    }
}

fn jot(conn: &Connection, number: &str) -> Result<Content> {
    let (mut core, task, drawer) = conn
        .prepare_cached(
            "SELECT author, text, job, created_at, task, drawer FROM jot WHERE id = ?1",
        )?
        .query_row([number], |row| {
            Ok((
                json!({
                    "author": row.get::<_, String>(0)?,
                    "text": row.get::<_, String>(1)?,
                    "job": row.get::<_, Option<String>>(2)?,
                    "created_at": row.get::<_, String>(3)?,
                }),
                row.get::<_, Option<String>>(4)?,
                row.get::<_, String>(5)?,
            ))
        })?;
    set(&mut core, "task", named(conn, RowKind::Task, task)?);
    let extra = json!({ "number": whole(number), "drawer": drawers::word(conn, &drawer)? });
    Ok(Content { core, extra })
}

/// What the row of this kind with this number or id says.
pub(crate) fn content(conn: &Connection, kind: RowKind, local: &str) -> Result<Content> {
    match kind {
        RowKind::Task => task(conn, local),
        RowKind::Memory => memory(conn, local),
        RowKind::Jot => jot(conn, local),
        RowKind::Step => read_log::step(conn, local),
        RowKind::Note => read_log::note(conn, local),
        RowKind::Link => read_log::link(conn, local),
        RowKind::Replace => read_log::replace(conn, local),
        RowKind::Dispute => read_log::dispute(conn, local),
        RowKind::Event => read_log::event(conn, local),
        RowKind::Version => read_log::version(conn, local),
        RowKind::Settle => read_log::settle(conn, local),
    }
}
