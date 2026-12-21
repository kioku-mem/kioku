//! The list of what this node knows, with the global key and the local number or id of each row.

use crate::error::{Error, Result};
use rusqlite::{Connection, OptionalExtension};

/// The kinds of rows that cross, in the order they are looked at: a row names only rows of a kind that comes before, or
/// older ones of its own.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum RowKind {
    /// A task, without what changes in it.
    Task,
    /// A memory.
    Memory,
    /// A jot.
    Jot,
    /// A step of a task: taken, parked, closed or reopened.
    Step,
    /// A note of a task.
    Note,
    /// Two memories joined with "see also".
    Link,
    /// A memory that replaces another.
    Replace,
    /// A question to the owner about two memories.
    Dispute,
    /// Something that happened, with who and when.
    Event,
    /// A version of a part that changes.
    Version,
    /// A fork of a memory that somebody left as it is.
    Settle,
}

impl RowKind {
    /// Every kind, in order.
    pub(crate) const ALL: [Self; 11] = [
        Self::Task,
        Self::Memory,
        Self::Jot,
        Self::Step,
        Self::Note,
        Self::Link,
        Self::Replace,
        Self::Dispute,
        Self::Event,
        Self::Version,
        Self::Settle,
    ];

    /// The word of the kind in the database and in a package.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Memory => "memory",
            Self::Jot => "jot",
            Self::Step => "step",
            Self::Note => "note",
            Self::Link => "link",
            Self::Replace => "replace",
            Self::Dispute => "dispute",
            Self::Event => "event",
            Self::Version => "version",
            Self::Settle => "settle",
        }
    }

    /// Reads a kind from its word.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// The global key of a row of this house, or `None` when it has none yet.
pub(crate) fn find_gid(conn: &Connection, kind: RowKind, local: &str) -> Result<Option<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT gid FROM sync_row WHERE kind = ?1 AND local = ?2 ORDER BY seq LIMIT 1",
        )?
        .query_row((kind.as_str(), local), |row| row.get(0))
        .optional()?)
}

/// The global key of a row of this house that has to have one.
pub(crate) fn gid_of(conn: &Connection, kind: RowKind, local: &str) -> Result<String> {
    find_gid(conn, kind, local)?.ok_or_else(|| {
        Error::Storage(format!(
            "the {} {local} has no global key; nothing was changed",
            kind.as_str()
        ))
    })
}

/// The number or the id in this house of the row with this key, or `None` when the house does not have it.
pub(crate) fn find_local(conn: &Connection, kind: RowKind, gid: &str) -> Result<Option<String>> {
    Ok(conn
        .prepare_cached("SELECT local FROM sync_row WHERE gid = ?1 AND kind = ?2")?
        .query_row((gid, kind.as_str()), |row| row.get(0))
        .optional()?)
}

/// Whether the key is already in the list.
pub(crate) fn is_known(conn: &Connection, gid: &str) -> Result<bool> {
    Ok(conn
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM sync_row WHERE gid = ?1)")?
        .query_row([gid], |row| row.get(0))?)
}

/// Adds a row to the end of the list.
pub(crate) fn add(conn: &Connection, kind: RowKind, gid: &str, local: &str) -> Result<()> {
    conn.prepare_cached("INSERT INTO sync_row (gid, kind, local) VALUES (?1, ?2, ?3)")?
        .execute((gid, kind.as_str(), local))?;
    Ok(())
}
