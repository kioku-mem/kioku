//! Reading memories for the commands that replace, adopt and link them, and following a chain of replacements.

use crate::agent::{AgentInfo, AgentKind};
use crate::error::{Error, Result};
use crate::origin;
use rusqlite::{Connection, OptionalExtension};

/// The most steps followed along a chain of replacements; a chain cannot loop, this only bounds the walk.
const MAX_STEPS: usize = 100_000;

/// A memory as the replacing commands need it.
pub(crate) struct Row {
    pub(crate) id: i64,
    pub(crate) owner: String,
    pub(crate) state: String,
    pub(crate) drawer: String,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) commit: Option<String>,
    pub(crate) task: Option<String>,
}

/// The columns of a memory that `row_from` reads.
const COLUMNS: &str = "id, owner, state, drawer, kind, title, body, commit_hash, task";

/// The refusal for a number that is not a memory the caller can see.
pub(crate) fn missing(number: i64) -> Error {
    Error::Refused(format!(
        "there is no memory #{number}; use `kioku search` to find what you need"
    ))
}

/// Refuses a worker: it reads and leaves notes, nothing else.
pub(crate) fn require_writer(agent: &AgentInfo, verb: &str) -> Result<()> {
    if agent.kind == AgentKind::Worker {
        return Err(Error::Refused(format!(
            "a worker does not {verb} memories; leave a note with `kioku jot` and put it in your report instead"
        )));
    }
    Ok(())
}

fn row_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    Ok(Row {
        id: row.get(0)?,
        owner: row.get(1)?,
        state: row.get(2)?,
        drawer: row.get(3)?,
        kind: row.get(4)?,
        title: row.get(5)?,
        body: row.get(6)?,
        commit: row.get(7)?,
        task: row.get(8)?,
    })
}

/// Reads a memory the agent may see: an agent tied to some drawers does not see the others.
pub(crate) fn find(conn: &Connection, agent: &AgentInfo, number: i64) -> Result<Row> {
    let found = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM memory WHERE id = ?1"),
            [number],
            row_from,
        )
        .optional()?;
    let row = found
        .filter(|row| agent.sees(&row.drawer))
        .ok_or_else(|| missing(number))?;
    crate::drawer::check_may_read(agent, &class_of(conn, &row.drawer)?)?;
    Ok(row)
}

/// Reads a memory with no regard to who is asking.
pub(crate) fn find_any(conn: &Connection, number: i64) -> Result<Row> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM memory WHERE id = ?1"),
        [number],
        row_from,
    )
    .optional()?
    .ok_or_else(|| missing(number))
}

/// The memory that counts today for `number`: the end of its chain of replacements.
pub(crate) fn today(conn: &Connection, number: i64) -> Result<i64> {
    let mut current = number;
    for _ in 0..MAX_STEPS {
        let next: Option<i64> = conn
            .query_row(
                "SELECT new FROM supersession WHERE old = ?1",
                [current],
                |row| row.get(0),
            )
            .optional()?;
        match next {
            Some(next) => current = next,
            None => return Ok(current),
        }
    }
    Err(Error::Storage(
        "a chain of replacements is too long to follow".to_owned(),
    ))
}

/// The memory that counts today for `number`, or nothing when the end of its chain was put away.
pub(crate) fn counts_today(conn: &Connection, number: i64) -> Result<Option<i64>> {
    let end = today(conn, number)?;
    Ok((find_any(conn, end)?.state == "current").then_some(end))
}

/// The refusal for a memory that is not current, with the one that counts today when there is one.
pub(crate) fn not_current(conn: &Connection, row: &Row) -> Result<Error> {
    if row.state == "superseded" {
        let now = today(conn, row.id)?;
        return Ok(Error::Refused(format!(
            "memory #{} is superseded; the one that counts today is #{now}; use #{now} instead",
            row.id
        )));
    }
    Ok(Error::Refused(format!(
        "memory #{} is {}; the owner decides what happens to it",
        row.id, row.state
    )))
}

/// The refusal for replacing a memory that is not current: as `not_current`, and for a memory that was replaced it
/// gives the command that replaces the one that counts today.
pub(crate) fn not_replaceable(conn: &Connection, row: &Row) -> Result<Error> {
    if row.state == "superseded" {
        let now = today(conn, row.id)?;
        return Ok(Error::Refused(format!(
            "memory #{} is superseded; the one that counts today is #{now}; use #{now} instead, with `kioku supersede {now} --reason <why> <title> <body>`",
            row.id
        )));
    }
    not_current(conn, row)
}

/// The copy of `source` that `caller` made by adopting it, if there is one.
pub(crate) fn copy_of(conn: &Connection, caller: &str, source: &Row) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM memory WHERE owner = ?1 AND origin = ?2",
            (caller, origin::adopted(&source.owner, source.id)),
            |row| row.get(0),
        )
        .optional()?)
}

/// Copies `source` to `caller`, with the origin that says whose it was. The copy lives in the task of the source.
pub(crate) fn make_copy(conn: &Connection, caller: &str, source: &Row) -> Result<i64> {
    conn.execute(
        "INSERT INTO memory (drawer, kind, title, body, owner, via, commit_hash, origin, task) \
         VALUES (?1, ?2, ?3, ?4, ?5, 'cli', ?6, ?7, ?8)",
        (
            &source.drawer,
            &source.kind,
            &source.title,
            &source.body,
            caller,
            &source.commit,
            origin::adopted(&source.owner, source.id),
            &source.task,
        ),
    )?;
    Ok(conn.last_insert_rowid())
}

/// The class of a drawer.
pub(crate) fn class_of(conn: &Connection, drawer: &str) -> Result<String> {
    Ok(
        conn.query_row("SELECT class FROM drawer WHERE id = ?1", [drawer], |row| {
            row.get(0)
        })?,
    )
}
