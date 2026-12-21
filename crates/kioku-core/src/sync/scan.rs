//! Looking at the house before it crosses: every row that has no global key gets one, and every part that is not as it was
//! after the last look gets a version. It is the only place where what was done in this house enters the list.

use crate::error::Result;
use crate::sync::key::key;
use crate::sync::part::{OF_TASK, Part, now};
use crate::sync::read::content;
use crate::sync::row::{self, RowKind};
use crate::sync::version::{follow, is_as_marked};
use rusqlite::Connection;

/// The rows of a kind that have no key, the oldest first.
fn unlisted(kind: RowKind) -> Option<String> {
    let (local, from, order) = match kind {
        RowKind::Task => ("t.id", "task", "t.created_at, t.id"),
        RowKind::Memory => ("CAST(t.id AS TEXT)", "memory", "t.id"),
        RowKind::Jot => ("CAST(t.id AS TEXT)", "jot", "t.id"),
        RowKind::Step => ("CAST(t.id AS TEXT)", "task_step", "t.id"),
        RowKind::Note => ("CAST(t.id AS TEXT)", "task_note", "t.id"),
        RowKind::Link => ("t.a || ':' || t.b", "link", "t.at, t.a, t.b"),
        RowKind::Replace => ("t.old || ':' || t.new", "supersession", "t.at, t.old"),
        RowKind::Dispute => ("CAST(t.id AS TEXT)", "dispute", "t.id"),
        RowKind::Event => ("CAST(t.id AS TEXT)", "event", "t.id"),
        RowKind::Version | RowKind::Settle => return None,
    };
    Some(format!(
        "SELECT {local} FROM {from} AS t WHERE NOT EXISTS \
         (SELECT 1 FROM sync_row AS r WHERE r.kind = '{}' AND r.local = {local}) ORDER BY {order}",
        kind.as_str()
    ))
}

fn texts(conn: &Connection, sql: &str) -> Result<Vec<String>> {
    Ok(conn
        .prepare(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?)
}

/// Gives a row its key. Two rows of a house that say the very same are told apart by their turn, which is the same in a
/// copy of the house.
fn list(conn: &Connection, kind: RowKind, local: &str) -> Result<()> {
    let text = content(conn, kind, local)?.core.to_string();
    let mut gid = key(kind.as_str(), &text);
    let mut turn = 1_u32;
    while row::is_known(conn, &gid)? {
        turn = turn.saturating_add(1);
        gid = key(kind.as_str(), &format!("{text}\n{turn}"));
    }
    row::add(conn, kind, &gid, local)
}

/// Gives a part a version when it changed in this house since the last look.
fn look(conn: &Connection, part: Part, local: &str) -> Result<()> {
    let item = row::gid_of(conn, part.owner(), local)?;
    let held = now(conn, part, local)?;
    match is_as_marked(conn, &item, part, &held.value)? {
        Some(true) => Ok(()),
        None if held.untouched => Ok(()),
        _ => follow(conn, &item, (part, local), &held),
    }
}

/// Brings the list up to date with the house.
pub(crate) fn scan(conn: &Connection) -> Result<()> {
    for kind in RowKind::ALL {
        if let Some(sql) = unlisted(kind) {
            for local in texts(conn, &sql)? {
                list(conn, kind, &local)?;
            }
        }
    }
    for id in texts(conn, "SELECT id FROM task ORDER BY created_at, id")? {
        for part in OF_TASK {
            look(conn, part, &id)?;
        }
    }
    for number in texts(
        conn,
        "SELECT DISTINCT CAST(memory AS TEXT) FROM pin ORDER BY memory",
    )? {
        look(conn, Part::Paper, &number)?;
    }
    for number in texts(
        conn,
        "SELECT CAST(id AS TEXT) FROM jot WHERE state <> 'unverified' ORDER BY id",
    )? {
        look(conn, Part::Review, &number)?;
    }
    Ok(())
}
