//! The health of a house: whether it reads, writes and searches, found out without leaving a trace.

use crate::agent::{self, AgentKind};
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use rusqlite::{Connection, TransactionBehavior};

/// The one word the probe memory is made of, and the one the search looks for.
const PROBE_WORD: &str = "healthprobe";

/// The counts of a house that works, as the caller sees it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Health {
    /// Every memory.
    pub memories: i64,
    /// The memories that are current.
    pub current: i64,
    /// The jots that are still unverified.
    pub jots: i64,
    /// Whether the caller only reads, so writing was not tried.
    pub read_only: bool,
}

/// What failed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Fault {
    /// The caller is not an agent of the house.
    Agent(String),
    /// A memory could not be written.
    Write(String),
    /// What was written could not be found by its words.
    Search(String),
}

impl Fault {
    /// The word that says which step failed.
    #[must_use]
    pub fn step(&self) -> &'static str {
        match self {
            Self::Agent(_) => "agent",
            Self::Write(_) => "write",
            Self::Search(_) => "search",
        }
    }

    /// The cause, on one line.
    #[must_use]
    pub fn cause(&self) -> &str {
        match self {
            Self::Agent(cause) | Self::Write(cause) | Self::Search(cause) => cause,
        }
    }
}

/// The verdict on a house that could be read at all.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// It works.
    Ok(Health),
    /// It reads, but a step failed.
    Fails(Fault),
}

fn cause_of(error: impl Into<Error>) -> String {
    escape_line(&error.into().to_string())
}

fn counts(conn: &Connection, caller: &str) -> Result<(i64, i64, i64)> {
    const OWN: &str = "(NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) \
                       OR drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1))";
    Ok(conn.query_row(
        &format!(
            "SELECT (SELECT count(*) FROM memory WHERE {OWN}), \
                    (SELECT count(*) FROM memory WHERE state = 'current' AND {OWN}), \
                    (SELECT count(*) FROM jot WHERE state = 'unverified' AND {OWN})"
        ),
        [caller],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?)
}

/// Looks for the probe word in the index of the memories and, when `row` is given, requires that row to be found.
fn search_probe(conn: &Connection, row: Option<i64>) -> std::result::Result<(), Fault> {
    let expression = format!("\"{PROBE_WORD}\"");
    let found: i64 = conn
        .query_row(
            "SELECT count(*) FROM memory_fts WHERE memory_fts MATCH ?1 AND rowid = coalesce(?2, rowid)",
            (&expression, row),
            |r| r.get(0),
        )
        .map_err(|error| Fault::Search(cause_of(error)))?;
    conn.query_row(
        "SELECT count(*) FROM jot_fts WHERE jot_fts MATCH ?1",
        [&expression],
        |r| r.get::<_, i64>(0),
    )
    .map_err(|error| Fault::Search(cause_of(error)))?;
    conn.query_row(
        "SELECT count(*) FROM task_fts WHERE task_fts MATCH ?1",
        [&expression],
        |r| r.get::<_, i64>(0),
    )
    .map_err(|error| Fault::Search(cause_of(error)))?;
    if row.is_some() && found == 0 {
        return Err(Fault::Search(
            "a memory that was just written was not found by its words".to_owned(),
        ));
    }
    Ok(())
}

impl Store {
    /// Finds out whether the house works for `caller`: counts what the caller sees and, unless the caller is a
    /// worker, writes a probe memory, looks for it by its words and undoes everything in a transaction that is
    /// never committed, so nothing is left: no row, no event and no number spent.
    ///
    /// # Errors
    /// Returns an error when the house cannot be read at all.
    pub fn health(&mut self, caller: &str) -> Result<Verdict> {
        let Some(info) = agent::load(&self.conn, caller)? else {
            return Ok(Verdict::Fails(Fault::Agent(format!(
                "agent '{}' is not registered; ask the owner to add it",
                escape_line(caller)
            ))));
        };
        let (memories, current, jots) = counts(&self.conn, caller)?;
        let read_only = info.kind == AgentKind::Worker;
        let tried = if read_only {
            search_probe(&self.conn, None)
        } else {
            self.write_and_search(caller)
        };
        Ok(match tried {
            Ok(()) => Verdict::Ok(Health {
                memories,
                current,
                jots,
                read_only,
            }),
            Err(fault) => Verdict::Fails(fault),
        })
    }

    fn write_and_search(&mut self, caller: &str) -> std::result::Result<(), Fault> {
        let write = |error: rusqlite::Error| Fault::Write(cause_of(error));
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(write)?;
        tx.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('system', 'lesson', ?1, ?1, ?2)",
            (PROBE_WORD, caller),
        )
        .map_err(write)?;
        let row = tx.last_insert_rowid();
        let searched = search_probe(&tx, Some(row));
        tx.rollback().map_err(write)?;
        searched
    }
}
