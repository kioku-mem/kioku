//! Opening a task.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::memory::{self, DrawerChoice};
use crate::render::escape_line;
use crate::task::{self, MAX_TITLE_BYTES, MAX_WHY_BYTES};
use crate::{chain, task_door, task_order, task_owner};
use rusqlite::Connection;

/// The letters and digits that the last four characters of the id of a task are drawn from.
const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
/// How many times a free id is looked for before giving up.
const DRAWS: usize = 50;

/// A task to open.
#[derive(Clone, Copy, Debug)]
pub struct NewTask<'a> {
    /// Where it goes, when it has no parent; a child goes to the drawer of its parent.
    pub drawer: DrawerChoice<'a>,
    /// The task it hangs from.
    pub parent: Option<&'a str>,
    /// Whether it records what its parent left owing.
    pub debt: bool,
    /// Why it exists.
    pub why: &'a str,
    /// Its title.
    pub title: &'a str,
    /// Its short name, when it has one.
    pub name: Option<&'a str>,
    /// Its description, when it has one.
    pub description: Option<&'a str>,
    /// Whether tasks that are alike are no reason to stop; the same task always is.
    pub allow_alike: bool,
    /// When the task is done, in one sentence, when it has one.
    pub done_when: Option<&'a str>,
    /// The number of the memory the task comes from, when it comes from one.
    pub decision: Option<i64>,
    /// The tasks it goes after, as the person named them.
    pub after: &'a [String],
    /// Whether the task waits for the owner of the house: it is born parked and held by the owner.
    pub for_owner: bool,
}

/// Where an opened task fell.
#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact the answer to `kioku open` prints, and the code that opens refuses the combinations that cannot be"
)]
pub struct Opened {
    /// The id of the task.
    pub id: String,
    /// The id of its drawer.
    pub drawer: String,
    /// The task it hangs from, when it has one.
    pub parent: Option<String>,
    /// Whether it is a debt.
    pub debt: bool,
    /// Whether it is an idea.
    pub idea: bool,
    /// Whether it is an area.
    pub area: bool,
    /// The ids of the tasks it goes after, by id.
    pub after: Vec<String>,
    /// Whether it waits for the owner of the house.
    pub for_owner: bool,
}

/// A free id for a task of the drawer: the drawer, a dash and four letters or digits.
pub(crate) fn free_id(conn: &Connection, drawer: &str) -> Result<String> {
    for _ in 0..DRAWS {
        let bytes: Vec<u8> = conn.query_row("SELECT randomblob(8)", [], |row| row.get(0))?;
        let tail: String = bytes
            .iter()
            .filter(|byte| **byte < 252)
            .filter_map(|byte| byte.checked_rem(36))
            .filter_map(|number| ALPHABET.chars().nth(usize::from(number)))
            .take(4)
            .collect();
        if tail.len() < 4 {
            continue;
        }
        let id = format!("{drawer}-{tail}");
        let taken: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM task WHERE id = ?1)",
            [&id],
            |row| row.get(0),
        )?;
        if !taken {
            return Ok(id);
        }
    }
    Err(Error::Storage(
        "no free id for a task was found; try again".to_owned(),
    ))
}

impl Store {
    /// Opens a task for `caller`: open, with nobody holding it, with its reason, in the drawer of its parent or
    /// the drawer asked for. The id, the date and the global id are set here and by the database.
    ///
    /// # Errors
    /// Returns an error when the caller may not open, the text is not allowed, the drawer or the parent is not
    /// usable, or the door refuses the task because the same one or alike ones are alive.
    pub fn open_task(&mut self, caller: &str, new: &NewTask<'_>) -> Result<Opened> {
        task::check_text("title", new.title, MAX_TITLE_BYTES)?;
        task::check_text("reason (--why)", new.why, MAX_WHY_BYTES)?;
        if let Some(name) = new.name {
            task::check_name(name)?;
        }
        if let Some(description) = new.description {
            task::check_description(description)?;
        }
        if let Some(done_when) = new.done_when {
            crate::task_rod::check_done_when(done_when)?;
        }
        let (tx, info) = task::begin(self, caller, "open")?;
        let (drawer, parent) = if let Some(token) = new.parent {
            let mother = task::find(&tx, &info, token).map_err(|_| {
                Error::Refused(format!(
                    "there is no task '{}' to hang this one under; check --parent <task> with `kioku list`",
                    escape_line(token)
                ))
            })?;
            if let DrawerChoice::Named(asked) = new.drawer {
                let wanted = crate::drawer::resolve_for(&tx, &info, asked)?;
                if wanted != mother.drawer {
                    return Err(Error::Refused(format!(
                        "a child task lives in the drawer of its parent {}, which is {}; drop --drawer or choose a parent of drawer {wanted}",
                        mother.id, mother.drawer
                    )));
                }
            }
            (mother.drawer.clone(), Some(mother.id))
        } else {
            (memory::choose_drawer(&tx, &info, new.drawer)?, None)
        };
        let class = chain::class_of(&tx, &drawer)?;
        memory::check_may_write(&info, &drawer, &class)?;
        if let Some(number) = new.decision {
            crate::task_decision::pin(&tx, &info, number)?;
        }
        task_door::check(&tx, &drawer, parent.as_deref(), new.title, new.allow_alike)?;
        if new.for_owner && !new.after.is_empty() {
            return Err(Error::Usage(
                "an owner task is put in order only with the phrase of the owner: open it without --after, then `kioku edit <task> --after <task> --reason <why> --ok \"<what the owner said>\"`".to_owned(),
            ));
        }
        let earlier = task_order::check_opening(&tx, &info, &drawer, new.after)?;
        let id = free_id(&tx, &drawer)?;
        let owner = new
            .for_owner
            .then(|| task_owner::owner_name(&tx))
            .transpose()?;
        tx.execute(
            "INSERT INTO task (id, drawer, parent, title, why, created_by, debt, name, description, done_when, decision, for_owner, state, holder) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            (
                &id,
                &drawer,
                &parent,
                new.title,
                new.why,
                caller,
                new.debt,
                new.name,
                new.description,
                new.done_when,
                new.decision,
                new.for_owner,
                if new.for_owner { "parked" } else { "open" },
                &owner,
            ),
        )?;
        if new.for_owner {
            task_owner::park_for_owner(&tx, caller, &id)?;
        }
        task_order::put(&tx, caller, &id, &earlier, None)?;
        tx.commit()?;
        Ok(Opened {
            id,
            drawer,
            parent,
            debt: new.debt,
            idea: false,
            area: false,
            after: earlier.into_iter().map(|before| before.id).collect(),
            for_owner: new.for_owner,
        })
    }
}
