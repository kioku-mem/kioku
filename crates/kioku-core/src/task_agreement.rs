//! An agreement of a session as a memory of the task the session holds: one current memory for each agreement of an
//! agent in a task, whatever session says it.

use crate::connection::Store;
use crate::error::Result;
use crate::memory::{DrawerChoice, Kind, NewMemory};
use crate::supersede::Replacement;
use rusqlite::Connection;

/// The reason written when an agreement changes and its memory is replaced.
const CHANGED: &str = "The agreement changed";
/// How the title of the memory of an agreement starts; its key goes behind.
const TITLE: &str = "Session agreement: ";
/// How the title started in another language. A title of before may also end with the session between brackets.
const OLD_TITLE: &str = "Acuerdo de sesi\u{f3}n: ";

/// What noting an agreement did to the memories of the task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Agreement {
    /// A new memory was saved.
    Saved(i64),
    /// The memory of the agreement was replaced by a new one.
    Replaced {
        /// The number of the new memory.
        new: i64,
        /// The numbers of the memories it replaced: more than one when several sessions had said it apart.
        old: Vec<i64>,
    },
    /// The memory already said it: nothing was written.
    Unchanged(i64),
}

/// The test, in SQL, that the memory `alias` is an agreement.
pub(crate) fn is_agreement(alias: &str) -> String {
    format!("({alias}.title GLOB '{TITLE}*' OR {alias}.title GLOB '{OLD_TITLE}*')")
}

/// The test, in SQL, that the memory `alias` is the agreement whose key is bound to `key`: its title is the start and the
/// key, with nothing behind or with the session between brackets.
fn is_named(alias: &str, key: &str) -> String {
    let one = |start: &str| {
        format!(
            "substr({alias}.title || ' (', 1, length('{start}' || {key} || ' (')) = '{start}' || {key} || ' ('"
        )
    };
    format!("({} OR {})", one(TITLE), one(OLD_TITLE))
}

/// The key of an agreement, from the title of its memory.
pub(crate) fn key_of(title: &str) -> &str {
    title
        .strip_prefix(TITLE)
        .or_else(|| title.strip_prefix(OLD_TITLE))
        .unwrap_or(title)
}

/// The current memories of the agreement `key` of `owner` in `task`, the newest first, each with its text.
fn current(conn: &Connection, owner: &str, task: &str, key: &str) -> Result<Vec<(i64, String)>> {
    let rows = conn
        .prepare(&format!(
            "SELECT m.id, m.body FROM memory AS m \
             WHERE m.owner = ?1 AND m.task = ?2 AND {} AND m.state = 'current' ORDER BY m.id DESC",
            is_named("m", "?3")
        ))?
        .query_map((owner, task, key), |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

impl Store {
    /// Notes the agreement `key` as a memory of `task` for `caller`. The memories that said it before, in this session or
    /// in another one, are replaced when the text changed, and one that already says it is left alone.
    ///
    /// # Errors
    /// Returns an error when the caller may not write in the task, or the text is not allowed.
    pub fn note_agreement(
        &mut self,
        caller: &str,
        task: &str,
        key: &str,
        body: &str,
    ) -> Result<Agreement> {
        let title = format!("{TITLE}{key}");
        let held = current(&self.conn, caller, task, key)?;
        if let [(id, said)] = held.as_slice()
            && said == body
        {
            return Ok(Agreement::Unchanged(*id));
        }
        if held.is_empty() {
            let saved = self.save(
                caller,
                &NewMemory {
                    drawer: DrawerChoice::Here(None),
                    kind: Kind::Task,
                    title: &title,
                    body,
                    commit: None,
                    origin: None,
                    task: Some(task),
                    // An agreement is a word that was dictated, so it never stops to ask if it looks alike.
                    allow_alike: true,
                },
            )?;
            return Ok(Agreement::Saved(saved.id));
        }
        let numbers: Vec<i64> = held.iter().map(|(id, _)| *id).collect();
        let replaced = self.supersede(
            caller,
            &Replacement {
                numbers: &numbers,
                kind: Some(Kind::Task),
                reason: CHANGED,
                title: &title,
                body,
                commit: None,
            },
        )?;
        Ok(Agreement::Replaced {
            new: replaced.id,
            old: replaced.supersedes,
        })
    }

    /// Whether the agreement `key` of `owner`, with this text, was kept as a memory of a task of `session`: one that it
    /// took, or its `rung`. It counts also when another session changed it later or the task was closed.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn agreement_was_kept(
        &self,
        owner: &str,
        (session, rung): (&str, Option<&str>),
        (key, body): (&str, &str),
    ) -> Result<bool> {
        Ok(self.conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM memory AS m WHERE m.owner = ?1 AND {} AND m.body = ?3 \
                 AND (m.task = ?5 OR m.task IN \
                 (SELECT task FROM task_step WHERE session = ?4 AND agent = ?1 AND action = 'take')))",
                is_named("m", "?2")
            ),
            (owner, key, body, session, rung),
            |row| row.get(0),
        )?)
    }

    /// Whether `owner` wrote a note, or a memory that is not an agreement, in `task` since `began`.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn wrote_in_task(&self, owner: &str, task: &str, began: &str) -> Result<bool> {
        Ok(self.conn.query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM task_note WHERE task = ?1 AND author = ?2 AND created_at >= ?3) \
                 OR EXISTS (SELECT 1 FROM memory AS m WHERE m.task = ?1 AND m.owner = ?2 AND m.created_at >= ?3 AND NOT {})",
                is_agreement("m")
            ),
            (task, owner, began),
            |row| row.get(0),
        )?)
    }
}
