//! Tasks that wait for the owner of the house: who the owner is, what everybody else must say to change one, and how
//! the phrase of the owner is kept as a decision of the task.

use crate::agent::{AgentInfo, AgentKind};
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::memory::MAX_TITLE_BYTES;
use crate::task::TaskRow;
use rusqlite::{Connection, OptionalExtension};

/// The most bytes in the phrase of the owner.
pub const MAX_PHRASE_BYTES: usize = 10_000;
/// The note that a task of the owner is born with.
pub(crate) const WAITING_NOTE: &str = "waiting for the owner";

/// The name of the owner of the house.
pub(crate) fn owner_name(conn: &Connection) -> Result<String> {
    Ok(
        conn.query_row("SELECT name FROM agent WHERE kind = 'owner'", [], |row| {
            row.get(0)
        })?,
    )
}

/// Refuses a phrase that is blank, too long or holds a NUL character.
pub(crate) fn check_phrase(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error::Usage(
            "--ok needs the phrase of the owner in words: it cannot be empty".to_owned(),
        ));
    }
    if text.len() > MAX_PHRASE_BYTES || text.contains('\0') {
        return Err(Error::Usage(format!(
            "the phrase of --ok has at most {MAX_PHRASE_BYTES} bytes and no NUL character"
        )));
    }
    Ok(())
}

/// Refuses `--ok` on a task that does not wait for the owner, and a phrase that cannot be kept.
pub(crate) fn check_applies(row: &TaskRow, ok: Option<&str>) -> Result<()> {
    let Some(text) = ok else {
        return Ok(());
    };
    check_phrase(text)?;
    if row.for_owner {
        return Ok(());
    }
    Err(Error::Usage(format!(
        "task {} is not an owner task, so --ok does not apply: leave it out",
        row.id
    )))
}

/// Refuses a change that comes without the phrase of the owner, when the one who changes it is not the owner, and a
/// phrase that cannot be kept. `what` says the change, as it is worded in the refusal.
pub(crate) fn need_phrase(
    info: &AgentInfo,
    row: &TaskRow,
    ok: Option<&str>,
    what: &str,
) -> Result<()> {
    if let Some(text) = ok {
        return check_phrase(text);
    }
    if info.kind == AgentKind::Agent {
        let id = &row.id;
        let whose = if row.for_owner {
            " is an owner task"
        } else {
            ""
        };
        return Err(Error::Usage(format!(
            "task {id}{whose}: {what} needs the phrase of the owner; add --ok \"<what the owner said>\", which is kept as a decision of the task; the owner needs no phrase"
        )));
    }
    Ok(())
}

/// Refuses a change of a task that waits for the owner when it comes without the owner's phrase, and `--ok` on any
/// other task.
pub(crate) fn check_phrase_given(
    info: &AgentInfo,
    row: &TaskRow,
    ok: Option<&str>,
    what: &str,
) -> Result<()> {
    check_applies(row, ok)?;
    if row.for_owner {
        need_phrase(info, row, ok, what)?;
    }
    Ok(())
}

/// The title of the decision that keeps a phrase: its first line that is not empty, cut to the size of a title.
fn title_of(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let mut end = line.len().min(MAX_TITLE_BYTES);
    while !line.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    line.get(..end).unwrap_or_default().to_owned()
}

/// Leaves the note that a task of the owner is born with, written by the one who opened it.
pub(crate) fn park_for_owner(conn: &Connection, caller: &str, id: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO task_note (task, author, text, parking) VALUES (?1, ?2, ?3, 1)",
        (id, caller, WAITING_NOTE),
    )?;
    Ok(())
}

/// Keeps the phrase as a decision of the task written by `caller` and returns its number. With `bind`, it is also
/// the phrase that the database accepts for the change that follows: it must be the last memory written before that
/// change, and the change must come in the same transaction.
pub(crate) fn keep(
    conn: &Connection,
    caller: &str,
    row: &TaskRow,
    text: &str,
    bind: bool,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO memory (drawer, task, kind, title, body, owner) VALUES (?1, ?2, 'decision', ?3, ?4, ?5)",
        (&row.drawer, &row.id, title_of(text), text, caller),
    )?;
    let number = conn.last_insert_rowid();
    if bind {
        conn.execute(
            "INSERT INTO owner_phrase (task, agent, memory) VALUES (?1, ?2, ?3)",
            (&row.id, caller, number),
        )?;
    }
    Ok(number)
}

/// Keeps the phrase of a change when there is one.
pub(crate) fn keep_given(
    conn: &Connection,
    caller: &str,
    row: &TaskRow,
    ok: Option<&str>,
) -> Result<Option<i64>> {
    ok.map(|text| keep(conn, caller, row, text, true))
        .transpose()
}

/// Closes the phrase of the change that was just written: the database accepts no change with a closed phrase, so
/// the phrase serves this command and no other. Called after the last change row of the command.
pub(crate) fn seal(conn: &Connection, phrase: Option<i64>) -> Result<()> {
    if let Some(memory) = phrase {
        conn.execute(
            "UPDATE owner_phrase SET closed = 1 WHERE memory = ?1",
            [memory],
        )?;
    }
    Ok(())
}

impl Store {
    /// Whether a task waits for the owner of the house and `agent` is not the one who holds it: a place where a session
    /// of `agent` never went, because the owner holds the task and only the owner takes it.
    ///
    /// # Errors
    /// Returns an error when the database does not answer.
    pub fn is_owner_task_of_another(&self, task: &str, agent: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT for_owner = 1 AND holder IS NOT ?2 FROM task WHERE id = ?1",
                (task, agent),
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }
}

/// The agent that closed a closed task: for a task of the owner, the one of its newest closing step, because the
/// owner keeps holding it; for any other, the one that holds it.
pub(crate) fn closer(conn: &Connection, row: &TaskRow) -> Result<Option<String>> {
    if !row.for_owner {
        return Ok(row.holder.clone());
    }
    Ok(conn
        .query_row(
            "SELECT agent FROM task_step WHERE task = ?1 AND action = 'close' ORDER BY id DESC LIMIT 1",
            [&row.id],
            |found| found.get(0),
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::{MAX_TITLE_BYTES, title_of};

    #[test]
    fn the_title_is_the_first_line_that_is_not_empty() {
        assert_eq!(title_of("\n  First line  \nsecond"), "First line");
        assert_eq!(title_of("One"), "One");
    }

    #[test]
    fn the_title_is_cut_on_a_letter() {
        let long = format!("a{}", "\u{e9}".repeat(800));
        let title = title_of(&long);
        assert_eq!(title.len(), MAX_TITLE_BYTES.saturating_sub(1));
        assert!(long.starts_with(&title));
    }
}
