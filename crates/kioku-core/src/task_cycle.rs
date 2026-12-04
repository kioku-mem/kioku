//! Taking, parking and noting a task.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::{escape_line, shell_word};
use crate::task::{self, MAX_NOTE_BYTES, Step};
use crate::task_contents::{self, TakeContents};
use crate::task_session::{self, SessionTake};
use crate::task_took::{is_took, took_form, took_note};
use rusqlite::{Connection, OptionalExtension};

/// What taking a task did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Taken {
    /// The id of the task.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Whether the caller already held it in progress, so that nothing changed.
    pub already: bool,
    /// Whether it was held by another live session of the caller and the caller took it over.
    pub relayed: bool,
    /// The note that parked it, as `(author, text)`, when it was parked.
    pub parking_note: Option<(String, String)>,
    /// The note somebody left after the one that parked it, as `(author, text)`.
    pub later_note: Option<(String, String)>,
    /// Whether another take parked it and nobody wrote a note on it: there is no note that says where it was left.
    pub by_take: bool,
    /// The tasks of the caller in the same drawer that were parked to make room.
    pub parked: Vec<String>,
    /// What the task holds that is worth knowing when starting.
    pub contents: TakeContents,
}

/// What a task that is taken again says about where it was left: the note that parked it and, when somebody left
/// another note after it, that one. A note that a take wrote does not count: the newest note a person wrote comes
/// in its place, and when there is none the task says that a take parked it.
#[derive(Default)]
struct Notes {
    parking: Option<(String, String)>,
    later: Option<(String, String)>,
    by_take: bool,
}

/// What a task parked by a take says: the newest note that a person wrote, of any time, as the note that parked it when
/// it was a parking note and as a later note when it was not; or nothing, and then that a take parked it.
fn left_by_a_take(conn: &Connection, id: &str) -> Result<Notes> {
    let found: Option<(bool, String, String)> = conn
        .query_row(
            &format!(
                "SELECT parking, author, text FROM task_note WHERE task = ?1 AND NOT {} ORDER BY id DESC LIMIT 1",
                took_form("text")
            ),
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    Ok(match found {
        None => Notes {
            by_take: true,
            ..Notes::default()
        },
        Some((true, author, text)) => Notes {
            parking: Some((author, text)),
            ..Notes::default()
        },
        Some((false, author, text)) => Notes {
            later: Some((author, text)),
            ..Notes::default()
        },
    })
}

fn parking_notes(conn: &Connection, id: &str, floor: i64) -> Result<Notes> {
    let parking: Option<(i64, String, String)> = conn
        .query_row(
            "SELECT id, author, text FROM task_note WHERE task = ?1 AND parking = 1 AND id > ?2 ORDER BY id DESC LIMIT 1",
            (id, floor),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((note, author, text)) = parking else {
        return Ok(Notes::default());
    };
    if is_took(&text) {
        return left_by_a_take(conn, id);
    }
    let later = conn
        .query_row(
            &format!(
                "SELECT author, text FROM task_note WHERE task = ?1 AND parking = 0 AND id > ?2 AND NOT {} ORDER BY id DESC LIMIT 1",
                took_form("text")
            ),
            (id, note),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(Notes {
        parking: Some((author, text)),
        later,
        by_take: false,
    })
}

impl Store {
    /// Takes a task for `caller`: it is active and the caller holds it. The tasks the caller held in progress in
    /// the same drawer are parked, each with a note that names the new one. An idea does not take the place of
    /// the task in progress, and an idea in progress is not parked to make room for a task.
    ///
    /// # Errors
    /// Returns an error when the caller may not write in the drawer, the task does not exist, is closed or is
    /// held by another agent.
    pub fn take_task(&mut self, caller: &str, token: &str) -> Result<Taken> {
        self.take_task_in(caller, token, &SessionTake::none())
    }

    /// Takes a task for `caller` from a session: the tasks that another live session of the caller holds stay in
    /// progress, and a task that another live session holds is taken only when `take` says to take it over.
    ///
    /// # Errors
    /// Returns the errors of `take_task`, and a refusal that names the way forward when another live session
    /// holds the task.
    pub fn take_task_in(
        &mut self,
        caller: &str,
        token: &str,
        take: &SessionTake<'_>,
    ) -> Result<Taken> {
        let (tx, info) = task::begin(self, caller, "take")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        if row.state == "closed" {
            return Err(task::closed(&row));
        }
        if row.area {
            return Err(crate::task_area::not_taken(&row));
        }
        if let Some(holder) = row.holder.as_deref().filter(|holder| *holder != caller) {
            return Err(task::held_by(&row.id, holder));
        }
        let mut out = Taken {
            id: row.id.clone(),
            title: row.title.clone(),
            already: row.state == "active",
            relayed: false,
            parking_note: None,
            later_note: None,
            by_take: false,
            parked: Vec::new(),
            contents: TakeContents::default(),
        };
        let judged = if out.already {
            Some(task_session::judge(&tx, &row, take)?)
        } else {
            None
        };
        if let Some(judged) = &judged {
            out.already = judged.stays;
            out.relayed = judged.relayed;
        }
        if out.already {
            out.contents = task_contents::read_for_take(&tx, &row.id, true)?;
            return Ok(out);
        }
        if row.state == "parked" {
            let notes = parking_notes(&tx, &row.id, row.note_floor)?;
            (out.parking_note, out.later_note, out.by_take) =
                (notes.parking, notes.later, notes.by_take);
        }
        out.contents = task_contents::read_for_take(&tx, &row.id, false)?;
        let others = task_session::to_park(&tx, caller, &row, take)?;
        let why = took_note(&row.id);
        for other in others {
            Step {
                note: Some(&why),
                ..Step::new(&other, caller, "park")
            }
            .write(&tx)?;
            out.parked.push(other);
        }
        task_session::write_take(&tx, &row.id, caller, take.session, judged.as_ref())?;
        tx.commit()?;
        Ok(out)
    }

    /// Parks the task that `caller` holds in progress, with the note that says where it stands.
    ///
    /// # Errors
    /// Returns an error when the note is not allowed, or the task is not one the caller holds in progress.
    pub fn park_task(&mut self, caller: &str, token: &str, note: &str) -> Result<String> {
        task::check_text("note", note, MAX_NOTE_BYTES)?;
        let (tx, info) = task::begin(self, caller, "park")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        match (row.state.as_str(), row.holder.as_deref()) {
            ("closed", _) => return Err(task::closed(&row)),
            ("open", _) => {
                return Err(Error::Refused(format!(
                    "task {} is open and nobody holds it, so there is nothing to park; take it first with `kioku take {}`",
                    row.id, row.id
                )));
            }
            (_, Some(holder)) if holder != caller => return Err(task::held_by(&row.id, holder)),
            ("parked", _) => {
                return Err(Error::Refused(format!(
                    "task {} is already parked; leave what you wrote as a note with `kioku note {} {}`",
                    row.id,
                    row.id,
                    shell_word(note)
                )));
            }
            _ => {}
        }
        Step {
            note: Some(note),
            ..Step::new(&row.id, caller, "park")
        }
        .write(&tx)?;
        tx.commit()?;
        Ok(row.id)
    }

    /// Writes a note on a task, signed by `caller`, without changing its state or who holds it. A note can be
    /// left on a task that another agent holds, and on a closed one.
    ///
    /// # Errors
    /// Returns an error when the text is not allowed, the task does not exist or the caller may not write in
    /// its drawer.
    pub fn note_task(&mut self, caller: &str, token: &str, text: &str) -> Result<String> {
        task::check_text("note", text, MAX_NOTE_BYTES)?;
        let (tx, info) = task::begin(self, caller, "note")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        tx.execute(
            "INSERT INTO task_note (task, author, text) VALUES (?1, ?2, ?3)",
            (&row.id, caller, text),
        )?;
        tx.commit()?;
        Ok(escape_line(&row.id))
    }
}
