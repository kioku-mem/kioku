//! The session of a take: which session of the agent holds a task, and what taking changes when the task is held by
//! another session. The database keeps the session of each take and one active task for each agent, drawer and
//! session; whether a session is alive is for the program that calls, which says it with a function.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::TaskRow;
use rusqlite::{Connection, OptionalExtension};

/// The most letters in the name of a session.
pub const MAX_SESSION_LETTERS: usize = 128;

/// Whether `text` is the name of a session: 1 to 128 letters, digits, `-` and `_`.
#[must_use]
pub fn is_session(text: &str) -> bool {
    (1..=MAX_SESSION_LETTERS).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The name of a file of `session` that ends in `ending`. Each upper-case letter of the session is written `+` and the
/// letter in lower case, so that two sessions that differ only in case have two files also on a disk that does not tell
/// case apart, as on Windows.
#[must_use]
pub fn session_file(session: &str, ending: &str) -> String {
    let mut name = String::with_capacity(session.len().saturating_add(ending.len()));
    for letter in session.chars() {
        if letter.is_ascii_uppercase() {
            name.push('+');
        }
        name.push(letter.to_ascii_lowercase());
    }
    name.push_str(ending);
    name
}

fn nobody(_: &str) -> bool {
    false
}

/// The session a take comes from, and what the caller knows of the other sessions of the same agent.
#[derive(Clone, Copy)]
pub struct SessionTake<'a> {
    /// The session of the caller, when it has one.
    pub session: Option<&'a str>,
    /// Whether the caller asked to take over a task that another live session holds.
    pub relay: bool,
    /// Whether a session is alive.
    pub live: &'a dyn Fn(&str) -> bool,
}

impl SessionTake<'static> {
    /// A take with no session: every task of the agent in the drawer is parked and no session is told apart.
    #[must_use]
    pub fn none() -> Self {
        Self {
            session: None,
            relay: false,
            live: &nobody,
        }
    }
}

/// What taking means for a task that the caller already holds in progress.
pub(crate) struct Judged {
    /// Nothing changes: the caller holds it already.
    pub(crate) stays: bool,
    /// The task goes from the session that held it to the caller's.
    pub(crate) passes: bool,
    /// It was held by another live session and the caller asked to take it over.
    pub(crate) relayed: bool,
}

/// The session of the take that made a task active.
fn held_in(conn: &Connection, task: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT s.session FROM task AS t JOIN task_step AS s ON s.id = t.step WHERE t.id = ?1",
            [task],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

/// Judges taking a task that the caller holds in progress.
///
/// # Errors
/// Returns a refusal that names the way forward when another live session holds it and the caller did not ask to
/// take it over.
pub(crate) fn judge(conn: &Connection, row: &TaskRow, take: &SessionTake<'_>) -> Result<Judged> {
    let stays = Judged {
        stays: true,
        passes: false,
        relayed: false,
    };
    let Some(mine) = take.session else {
        return Ok(stays);
    };
    let Some(theirs) = held_in(conn, &row.id)? else {
        return Ok(passes(false));
    };
    if theirs == mine {
        return Ok(stays);
    }
    if !(take.live)(&theirs) {
        return Ok(passes(false));
    }
    if take.relay {
        return Ok(passes(true));
    }
    Err(Error::Refused(format!(
        "task {} is held by another session of yours that is still alive; if the work goes on in this session, take it over with `kioku take {} --relay`",
        escape_line(&row.id),
        escape_line(&row.id)
    )))
}

fn passes(relayed: bool) -> Judged {
    Judged {
        stays: false,
        passes: true,
        relayed,
    }
}

/// The other tasks the caller holds in progress in the drawer that taking `row` parks: all of them, except the ones
/// that another live session of the same agent holds, the ideas, and every one when `row` is an idea.
pub(crate) fn to_park(
    conn: &Connection,
    caller: &str,
    row: &TaskRow,
    take: &SessionTake<'_>,
) -> Result<Vec<String>> {
    if row.idea == 1 {
        return Ok(Vec::new());
    }
    let mut statement = conn.prepare(
        "SELECT t.id, s.session FROM task AS t LEFT JOIN task_step AS s ON s.id = t.step \
         WHERE t.holder = ?1 AND t.state = 'active' AND t.drawer = ?2 AND t.id <> ?3 AND t.idea <> 1 \
         ORDER BY t.id",
    )?;
    let found = statement
        .query_map((caller, &row.drawer, &row.id), |found| {
            Ok((
                found.get::<_, String>(0)?,
                found.get::<_, Option<String>>(1)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(found
        .into_iter()
        .filter(|(_, theirs)| !held_by_another_live_session(take, theirs.as_deref()))
        .map(|(id, _)| id)
        .collect())
}

fn held_by_another_live_session(take: &SessionTake<'_>, theirs: Option<&str>) -> bool {
    match (take.session, theirs) {
        (Some(mine), Some(theirs)) => theirs != mine && (take.live)(theirs),
        _ => false,
    }
}

/// Writes the step that takes a task, with the session it comes from; a task that passes from one session to
/// another says so in the reason of the step.
pub(crate) fn write_take(
    conn: &Connection,
    task: &str,
    caller: &str,
    session: Option<&str>,
    judged: Option<&Judged>,
) -> Result<()> {
    let reason = judged.filter(|judged| judged.passes).map(|judged| {
        if judged.relayed {
            "relayed from another session"
        } else {
            "passed to another session"
        }
    });
    conn.execute(
        "INSERT INTO task_step (task, agent, action, reason, session) VALUES (?1, ?2, 'take', ?3, ?4)",
        (task, caller, reason, session),
    )?;
    Ok(())
}

impl Store {
    /// Whether the task is an idea or the parent of the ideas: neither is a place where a session goes, so the
    /// rung of a session never points at one. A task that does not exist is not one.
    ///
    /// # Errors
    /// Returns an error when the database does not answer.
    pub fn is_idea(&self, task: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT idea <> 0 FROM task WHERE id = ?1", [task], |row| {
                row.get(0)
            })
            .optional()?
            .unwrap_or(false))
    }

    /// Whether `task` is an area, which nobody holds: the rung of a session never points at one. A task that does
    /// not exist is not one.
    ///
    /// # Errors
    /// Returns an error when the database does not answer.
    pub fn is_area(&self, task: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT area = 1 FROM task WHERE id = ?1", [task], |row| {
                row.get(0)
            })
            .optional()?
            .unwrap_or(false))
    }

    /// Whether `task` is open work that nobody holds: not an idea, an area or a task that waits for the owner. A task
    /// that does not exist is not one.
    ///
    /// # Errors
    /// Returns an error when the database does not answer.
    pub fn is_unheld(&self, task: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT state = 'open' AND idea = 0 AND area = 0 AND for_owner = 0 FROM task WHERE id = ?1",
                [task],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_one_to_a_hundred_and_twenty_eight_plain_characters() {
        for name in ["a", "s1", "night-run_2", "9", &"x".repeat(128)] {
            assert!(is_session(name), "{name}");
        }
        for name in [
            "",
            "a b",
            "a/b",
            "..",
            "../x",
            "caf\u{e9}",
            "a\nb",
            &"x".repeat(129),
        ] {
            assert!(!is_session(name), "{name:?}");
        }
    }
}
