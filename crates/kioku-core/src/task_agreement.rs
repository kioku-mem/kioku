//! An agreement of a session as a memory of the task the session holds: one current memory for each agreement.

use crate::connection::Store;
use crate::error::Result;
use crate::memory::{DrawerChoice, Kind, NewMemory};
use crate::supersede::Replacement;
use rusqlite::{Connection, OptionalExtension};

/// The reason written when an agreement changes and its memory is replaced.
const CHANGED: &str = "The agreement changed";

/// What noting an agreement did to the memories of the task.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Agreement {
    /// A new memory was saved.
    Saved(i64),
    /// The memory of the agreement was replaced by a new one.
    Replaced {
        /// The number of the new memory.
        new: i64,
        /// The number of the memory it replaced.
        old: i64,
    },
    /// The memory already said it: nothing was written.
    Unchanged(i64),
}

fn current(
    conn: &Connection,
    owner: &str,
    task: &str,
    title: &str,
) -> Result<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, body FROM memory \
             WHERE owner = ?1 AND task = ?2 AND title = ?3 AND state = 'current' ORDER BY id DESC LIMIT 1",
            (owner, task, title),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

impl Store {
    /// Notes an agreement as a memory of `task` for `caller`, with a title that names the agreement. The memory
    /// that said it before is replaced when the text changed and left alone when it did not.
    ///
    /// # Errors
    /// Returns an error when the caller may not write in the task, or the text is not allowed.
    pub fn note_agreement(
        &mut self,
        caller: &str,
        task: &str,
        title: &str,
        body: &str,
    ) -> Result<Agreement> {
        match current(&self.conn, caller, task, title)? {
            Some((id, held)) if held == body => Ok(Agreement::Unchanged(id)),
            Some((old, _)) => {
                let replaced = self.supersede(
                    caller,
                    &Replacement {
                        numbers: &[old],
                        kind: None,
                        reason: CHANGED,
                        title,
                        body,
                        commit: None,
                    },
                )?;
                Ok(Agreement::Replaced {
                    new: replaced.id,
                    old,
                })
            }
            None => {
                let saved = self.save(
                    caller,
                    &NewMemory {
                        drawer: DrawerChoice::Here(None),
                        kind: Kind::Task,
                        title,
                        body,
                        commit: None,
                        origin: None,
                        task: Some(task),
                        // An agreement is a word that was dictated, so it never stops to ask if it looks alike.
                        allow_alike: true,
                    },
                )?;
                Ok(Agreement::Saved(saved.id))
            }
        }
    }
}
