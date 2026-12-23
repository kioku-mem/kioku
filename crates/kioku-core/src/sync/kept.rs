//! What a row said when it came, for the rows that this house keeps in another form: a memory that it already had, or one
//! that lost the mark of its old store. They are handed on as they were said, or their keys would not be the ones of what
//! they say.

use crate::error::{Error, Result};
use crate::sync::json::Value;
use crate::sync::json_read;
use crate::sync::package::Line;
use crate::sync::read::content;
use crate::sync::row::{RowKind, find_local};
use rusqlite::{Connection, OptionalExtension};

/// The name, among the parts of `sync_applied`, of what a row said; no part that changes is called so.
const SAID: &str = "core";

fn keep(conn: &Connection, gid: &str, said: &str) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO sync_applied (item, part, digest) VALUES (?1, ?2, ?3) ON CONFLICT (item, part) DO NOTHING",
    )?
    .execute((gid, SAID, said))?;
    Ok(())
}

/// Keeps what each of these rows, just written, said, when this house would say it in another way.
pub(crate) fn keep_changed(conn: &Connection, lines: &[&Line]) -> Result<()> {
    for line in lines {
        let Some(local) = find_local(conn, line.kind, &line.gid)? else {
            continue;
        };
        let said = line.core.to_string();
        if content(conn, line.kind, &local)?.core.to_string() != said {
            keep(conn, &line.gid, &said)?;
        }
    }
    Ok(())
}

/// Keeps what a row says, under each of its keys, before this house changes it.
pub(crate) fn keep_before(conn: &Connection, kind: RowKind, local: &str) -> Result<()> {
    let said = content(conn, kind, local)?.core.to_string();
    let keys = conn
        .prepare_cached("SELECT gid FROM sync_row WHERE kind = ?1 AND local = ?2")?
        .query_map((kind.as_str(), local), |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    for gid in keys {
        keep(conn, &gid, &said)?;
    }
    Ok(())
}

/// What the row of this key said, when it was kept.
pub(crate) fn kept(conn: &Connection, gid: &str) -> Result<Option<Value>> {
    let said: Option<String> = conn
        .prepare_cached("SELECT digest FROM sync_applied WHERE item = ?1 AND part = ?2")?
        .query_row((gid, SAID), |row| row.get(0))
        .optional()?;
    said.map(|said| {
        json_read::parse(&said)
            .map_err(|error| Error::Storage(format!("a row that was kept is damaged: {error}")))
    })
    .transpose()
}
