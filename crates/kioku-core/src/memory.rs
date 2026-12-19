//! Memories: saving a loose memory and reading one back.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::origin;
use crate::relations::{self, Step};
use crate::save_door;
use crate::task_memory;
use rusqlite::{OptionalExtension, TransactionBehavior};

pub use crate::kind::Kind;
pub(crate) use crate::save_text::check_text;

/// The most bytes in a title.
pub const MAX_TITLE_BYTES: usize = 1_000;
/// The most bytes in a body.
pub const MAX_BODY_BYTES: usize = 500_000;

/// Where a new memory goes.
#[derive(Clone, Copy, Debug)]
pub enum DrawerChoice<'a> {
    /// The drawer asked for by id or alias.
    Named(&'a str),
    /// The drawer of the folder the caller is in: the path relative to the house, or `None` outside of it.
    Here(Option<&'a str>),
}

/// A memory to save.
#[derive(Clone, Copy, Debug)]
pub struct NewMemory<'a> {
    /// Where it goes.
    pub drawer: DrawerChoice<'a>,
    /// Its type.
    pub kind: Kind,
    /// Its title.
    pub title: &'a str,
    /// Its body.
    pub body: &'a str,
    /// The commit of the repository where it is saved, when there is one.
    pub commit: Option<&'a str>,
    /// Where it came from: an old-store number (`engram:` and the number), or nothing.
    pub origin: Option<&'a str>,
    /// The task it lives in, as typed, or nothing for a loose memory. A memory in a task takes the drawer of
    /// the task.
    pub task: Option<&'a str>,
    /// Whether to skip the door of saving: a text that was dictated, such as an agreement, never stops to ask.
    pub allow_alike: bool,
}

/// Where a saved memory fell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Saved {
    /// The number of the memory.
    pub id: i64,
    /// The id of the drawer.
    pub drawer: String,
    /// The id of the task it lives in, or `None` when it is loose.
    pub task: Option<String>,
    /// The type.
    pub kind: Kind,
}

/// A memory as it is read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryView {
    /// The number of the memory.
    pub id: i64,
    /// `current`, `superseded` or `archived`.
    pub state: String,
    /// The type.
    pub kind: String,
    /// The id of the drawer.
    pub drawer: String,
    /// The id of the task it lives in, if it does.
    pub task: Option<String>,
    /// The agent that owns the memory.
    pub owner: String,
    /// When it was saved, in UTC.
    pub created_at: String,
    /// The commit where it was saved, if any.
    pub commit_hash: Option<String>,
    /// Where it came from, if it says.
    pub origin: Option<String>,
    /// The title, as written.
    pub title: String,
    /// The body, as written.
    pub body: String,
    /// The memories this one replaced, in order of number.
    pub supersedes: Vec<i64>,
    /// The replacement that made this memory superseded, if it is.
    pub superseded_by: Option<Step>,
    /// The memory that counts today, when this one is superseded.
    pub valid_today: Option<i64>,
    /// The memories linked to this one with "see also", in order of number.
    pub see_also: Vec<i64>,
    /// The corrections of it that other agents made in their copies, as the caller sees them.
    pub corrected: Vec<crate::corrected::Correction>,
    /// The paper where the rule of the memory lives, when it is pinned.
    pub pinned: Option<String>,
    /// The first tasks pinned to this memory, alive or closed.
    pub tasks: Vec<crate::task_hanging::HangingTask>,
    /// How many more tasks are pinned to it than the ones listed.
    pub more_tasks: usize,
    /// The disputes that name it: the question for the owner, or the answer.
    pub disputes: crate::dispute::Disputes,
}

pub(crate) fn choose_drawer(
    conn: &rusqlite::Connection,
    agent: &AgentInfo,
    choice: DrawerChoice<'_>,
) -> Result<String> {
    match choice {
        DrawerChoice::Named(token) => drawer::resolve_for(conn, agent, token),
        DrawerChoice::Here(path) => path
            .map(|path| drawer::by_path(conn, path))
            .transpose()?
            .flatten()
            .ok_or_else(|| {
                Error::Refused(
                    "cannot tell which drawer this folder belongs to; it is never guessed, so pass --drawer <id>"
                        .to_owned(),
                )
            }),
    }
}

pub(crate) fn check_may_write(agent: &AgentInfo, drawer: &str, class: &str) -> Result<()> {
    if class == "personal" && !agent.personal {
        let join = if agent.kind == crate::agent::AgentKind::Worker {
            "; "
        } else {
            ", or "
        };
        return Err(Error::Refused(format!(
            "only the owner and the agents the owner allowed write in the personal drawer; choose another drawer with --drawer <id>{join}{}",
            drawer::personal_remedy(agent)
        )));
    }
    if !agent.sees(drawer) {
        return Err(Error::Refused(format!(
            "agent '{}' is tied to other drawers and cannot write here; pass --drawer <id>",
            agent.name
        )));
    }
    Ok(())
}

impl Store {
    /// Saves a memory for `caller` through the door, with no ticket.
    ///
    /// # Errors
    /// The errors of `save_with_ticket`.
    pub fn save(&mut self, caller: &str, new: &NewMemory<'_>) -> Result<Saved> {
        self.save_with_ticket(caller, new, None)
    }

    /// Saves a memory for `caller`, loose or in a task. The number, the state, the date and the owner are set here and by
    /// the database, never by the caller. Unless `allow_alike` skips it, the door compares it with the current memories of
    /// its drawer; `ticket` is the one a stop gave, to save anyway.
    ///
    /// # Errors
    /// Returns an error when the caller may not save, the text is not allowed, the drawer is unknown, the door stops the
    /// save or the ticket is not the one of the stop.
    pub fn save_with_ticket(
        &mut self,
        caller: &str,
        new: &NewMemory<'_>,
        ticket: Option<&str>,
    ) -> Result<Saved> {
        check_text(new.title, new.body)?;
        let origin = new.origin.map(origin::check_given).transpose()?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let info = crate::agent::require(&tx, caller)?;
        crate::chain::require_writer(&info, "save")?;
        let (drawer, task) = task_memory::place(
            &tx,
            &info,
            new.drawer,
            (
                new.task,
                ", or save the memory loose with `kioku save --drawer <id> --kind <kind> <title> <body>`",
            ),
        )?;
        if let Some(origin) = origin {
            let held: Option<i64> = tx
                .query_row(
                    "SELECT id FROM memory WHERE owner = ?1 AND origin = ?2 AND state = 'current'",
                    (caller, origin),
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(held) = held {
                return Err(Error::Refused(format!(
                    "you already hold {origin} in memory #{held}; read it with `kioku show {held}` or replace it with `kioku supersede {held}`"
                )));
            }
        }
        if !new.allow_alike {
            let draft = save_door::Draft {
                caller,
                drawer: &drawer,
                task: task.as_deref(),
                title: new.title,
                body: new.body,
            };
            save_door::check(&tx, &draft, ticket)?;
        }
        tx.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, via, commit_hash, origin, task) \
             VALUES (?1, ?2, ?3, ?4, ?5, 'cli', ?6, ?7, ?8)",
            (
                &drawer,
                new.kind.as_str(),
                new.title,
                new.body,
                caller,
                new.commit,
                origin,
                &task,
            ),
        )?;
        let number = tx.last_insert_rowid();
        tx.commit()?;
        Ok(Saved {
            id: number,
            drawer,
            task,
            kind: new.kind,
        })
    }

    /// Reads a memory for `caller`. Everyone reads what everyone saved, except an agent tied to some drawers,
    /// who does not see the others.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the memory does not exist.
    pub fn view(&self, caller: &str, number: i64) -> Result<MemoryView> {
        let info = self.agent(caller)?;
        let found: Option<MemoryView> = self
            .conn
            .query_row(
                "SELECT id, state, kind, drawer, owner, created_at, commit_hash, title, body, origin, task \
                 FROM memory WHERE id = ?1",
                [number],
                |row| {
                    Ok(MemoryView {
                        id: row.get(0)?,
                        state: row.get(1)?,
                        kind: row.get(2)?,
                        drawer: row.get(3)?,
                        owner: row.get(4)?,
                        created_at: row.get(5)?,
                        commit_hash: row.get(6)?,
                        title: row.get(7)?,
                        body: row.get(8)?,
                        origin: row.get(9)?,
                        task: row.get(10)?,
                        supersedes: Vec::new(),
                        superseded_by: None,
                        valid_today: None,
                        see_also: Vec::new(),
                        corrected: Vec::new(),
                        pinned: None,
                        tasks: Vec::new(),
                        more_tasks: 0,
                        disputes: crate::dispute::Disputes::default(),
                    })
                },
            )
            .optional()?;
        let mut memory = found
            .filter(|memory| info.sees(&memory.drawer))
            .ok_or_else(|| {
                Error::Refused(format!(
                    "there is no memory #{number}; use `kioku search` to find what you need"
                ))
            })?;
        drawer::check_may_read(&info, &crate::chain::class_of(&self.conn, &memory.drawer)?)?;
        relations::fill(&self.conn, &info, &mut memory)?;
        memory.pinned = crate::pin::paper_of(&self.conn, memory.id)?;
        let (tasks, more) =
            crate::task_hanging::find(&self.conn, &info, &[memory.id], &memory.drawer, false)?;
        memory.tasks = tasks;
        memory.more_tasks = more;
        memory.disputes = crate::dispute::of_memory(&self.conn, &info, memory.id)?;
        Ok(memory)
    }
}
