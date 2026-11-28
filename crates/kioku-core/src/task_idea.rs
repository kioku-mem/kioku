//! Opening an idea: a thought written down in passing. It is born like any task, then taken and parked with the
//! note `idea` by the one who opened it, in the same transaction, and it hangs from the parent of the ideas of its
//! drawer, which is made the first time it is needed.

use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::memory::{self, DrawerChoice};
use crate::task::{self, MAX_TITLE_BYTES, MAX_WHY_BYTES, Step};
use crate::task_door;
use crate::task_open::{Opened, free_id};
use rusqlite::{Connection, OptionalExtension};

/// The mark of an idea.
const IDEA: i64 = 1;
/// The mark of the parent that holds the ideas of a drawer.
const MOTHER: i64 = 2;
/// The note that parks every idea.
pub(crate) const PARKING_NOTE: &str = "idea";

/// An idea to write down.
#[derive(Clone, Copy, Debug)]
pub struct NewIdea<'a> {
    /// Where it goes.
    pub drawer: DrawerChoice<'a>,
    /// Why it is worth keeping; without it, the text of the idea says it.
    pub why: Option<&'a str>,
    /// The idea itself, which is also the title of its task.
    pub text: &'a str,
}

/// The live parent of the ideas of the drawer; it is made when the drawer has none.
fn mother_of(conn: &Connection, drawer: &str, caller: &str) -> Result<String> {
    let found: Option<String> = conn
        .query_row(
            "SELECT id FROM task WHERE drawer = ?1 AND idea = ?2 AND state <> 'closed' ORDER BY id LIMIT 1",
            (drawer, MOTHER),
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        return Ok(id);
    }
    let id = free_id(conn, drawer)?;
    conn.execute(
        "INSERT INTO task (id, drawer, title, why, created_by, idea) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (
            &id,
            drawer,
            format!("Ideas of {drawer}"),
            format!("Holds the ideas written down in drawer {drawer}"),
            caller,
            MOTHER,
        ),
    )?;
    Ok(id)
}

impl Store {
    /// Writes down an idea for `caller`: it is parked, held by `caller`, with the note `idea`, and hangs from the
    /// parent of the ideas of the drawer. What `caller` already held does not change.
    ///
    /// # Errors
    /// Returns an error when the caller may not open, the text is not allowed, the drawer is not usable, or the
    /// same idea is already alive in the drawer.
    pub fn open_idea(&mut self, caller: &str, new: &NewIdea<'_>) -> Result<Opened> {
        task::check_text("idea (--idea)", new.text, MAX_TITLE_BYTES)?;
        let why = new.why.unwrap_or(new.text);
        task::check_text("reason (--why)", why, MAX_WHY_BYTES)?;
        let (tx, info) = task::begin(self, caller, "open")?;
        let drawer = memory::choose_drawer(&tx, &info, new.drawer)?;
        let class = chain::class_of(&tx, &drawer)?;
        memory::check_may_write(&info, &drawer, &class)?;
        if let Some(same) = task_door::twin(&tx, &drawer, None, new.text, IDEA, None)? {
            return Err(Error::Refused(format!(
                "the same idea is already alive: {same}; add to it with `kioku note {same} \"<note>\"` instead of writing it twice"
            )));
        }
        let mother = mother_of(&tx, &drawer, caller)?;
        let id = free_id(&tx, &drawer)?;
        tx.execute(
            "INSERT INTO task (id, drawer, parent, title, why, created_by, idea) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (&id, &drawer, &mother, new.text, why, caller, IDEA),
        )?;
        Step::new(&id, caller, "take").write(&tx)?;
        Step {
            note: Some(PARKING_NOTE),
            ..Step::new(&id, caller, "park")
        }
        .write(&tx)?;
        tx.commit()?;
        Ok(Opened {
            id,
            drawer,
            parent: Some(mother),
            debt: false,
            idea: true,
            area: false,
            after: Vec::new(),
            for_owner: false,
        })
    }
}
