//! Tasks: the work with its cycle. This module holds what the commands that change a task share: the row of a task
//! as the commands read it, who may touch it, and the refusals that every command repeats.

use crate::agent::{self, AgentInfo, AgentKind};
use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};

/// The most bytes in the title of a task.
pub const MAX_TITLE_BYTES: usize = 1_000;
/// The most bytes in the reason a task exists.
pub const MAX_WHY_BYTES: usize = 10_000;
/// The most bytes in a note of a task.
pub const MAX_NOTE_BYTES: usize = 10_000;
/// The most bytes in the reason of a closing, a reopening, an edit or a handing over.
pub const MAX_REASON_BYTES: usize = 1_000;
/// The most letters in the short name of a task.
pub const MAX_NAME_LETTERS: usize = 32;
/// The most letters in the description of a task: what a body shows of itself.
pub const MAX_DESCRIPTION_LETTERS: usize = crate::search::BODY_LETTERS;

/// A task as the commands read it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TaskRow {
    pub(crate) id: String,
    pub(crate) drawer: String,
    pub(crate) parent: Option<String>,
    pub(crate) title: String,
    pub(crate) why: String,
    pub(crate) state: String,
    pub(crate) result: Option<String>,
    pub(crate) holder: Option<String>,
    pub(crate) created_by: String,
    pub(crate) created_at: String,
    pub(crate) debt: bool,
    pub(crate) proof: Option<String>,
    pub(crate) close_reason: Option<String>,
    pub(crate) note_floor: i64,
    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,
    /// 0 for a task of work, 1 for an idea, 2 for the parent of the ideas of a drawer.
    pub(crate) idea: i64,
    pub(crate) done_when: Option<String>,
    pub(crate) stuck: Option<String>,
    pub(crate) decision: Option<i64>,
    /// Whether the task waits for the owner of the house.
    pub(crate) for_owner: bool,
    /// Whether it is an area: a topic of its drawer that nobody holds.
    pub(crate) area: bool,
}

const COLUMNS: &str = "id, drawer, parent, title, why, state, result, holder, created_by, created_at, debt, proof, close_reason, note_floor, name, description, idea, done_when, stuck, decision, for_owner, area";

fn row_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskRow> {
    Ok(TaskRow {
        id: row.get(0)?,
        drawer: row.get(1)?,
        parent: row.get(2)?,
        title: row.get(3)?,
        why: row.get(4)?,
        state: row.get(5)?,
        result: row.get(6)?,
        holder: row.get(7)?,
        created_by: row.get(8)?,
        created_at: row.get(9)?,
        debt: row.get(10)?,
        proof: row.get(11)?,
        close_reason: row.get(12)?,
        note_floor: row.get(13)?,
        name: row.get(14)?,
        description: row.get(15)?,
        idea: row.get(16)?,
        done_when: row.get(17)?,
        stuck: row.get(18)?,
        decision: row.get(19)?,
        for_owner: row.get(20)?,
        area: row.get(21)?,
    })
}

/// The refusal for an id that is not a task the caller can see, with `other_way` after the way to find it.
fn missing_saying(id: &str, other_way: &str) -> Error {
    Error::Refused(format!(
        "there is no task '{}'; use `kioku list` or `kioku search` to find it{other_way}",
        escape_line(id)
    ))
}

/// Reads a task the agent may see: an agent tied to some drawers does not see the others.
pub(crate) fn find(conn: &Connection, agent: &AgentInfo, id: &str) -> Result<TaskRow> {
    find_saying(conn, agent, id, "")
}

/// Reads a task the agent may see; when there is none, the refusal ends with `other_way`.
pub(crate) fn find_saying(
    conn: &Connection,
    agent: &AgentInfo,
    id: &str,
    other_way: &str,
) -> Result<TaskRow> {
    let found = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM task WHERE id = ?1"),
            [id],
            row_from,
        )
        .optional()?;
    let row = found
        .filter(|row| agent.sees(&row.drawer))
        .ok_or_else(|| missing_saying(id, other_way))?;
    crate::drawer::check_may_read(agent, &chain::class_of(conn, &row.drawer)?)?;
    Ok(row)
}

/// Starts a short transaction that takes the turn to write, and says who writes. A worker reads and leaves jots:
/// it is refused here, with the way forward.
pub(crate) fn begin<'a>(
    store: &'a mut Store,
    caller: &str,
    verb: &str,
) -> Result<(Transaction<'a>, AgentInfo)> {
    let tx = store
        .conn
        .transaction_with_behavior(TransactionBehavior::Immediate)?;
    let info = agent::require(&tx, caller)?;
    if info.kind == AgentKind::Worker {
        return Err(Error::Refused(format!(
            "a worker does not {verb} tasks; leave a note with `kioku jot` and put it in your report instead"
        )));
    }
    Ok((tx, info))
}

/// Refuses an agent that may not write in the drawer of the task: the personal drawer is for the owner and the
/// agents the owner allowed, and an agent tied to some drawers writes only in those.
pub(crate) fn check_may_write(conn: &Connection, agent: &AgentInfo, task: &TaskRow) -> Result<()> {
    let class = chain::class_of(conn, &task.drawer)?;
    if class == "personal" && !agent.personal {
        return Err(Error::Refused(format!(
            "task {} is in the personal drawer, where only the owner and the agents the owner allowed write; {}",
            task.id,
            crate::drawer::personal_remedy(agent)
        )));
    }
    if !agent.sees(&task.drawer) {
        return Err(Error::Refused(format!(
            "agent '{}' is tied to other drawers and cannot write in '{}'; ask the owner",
            agent.name, task.drawer
        )));
    }
    Ok(())
}

/// The refusal for text that is blank, too long or holds a NUL character.
pub(crate) fn check_text(what: &str, text: &str, most: usize) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error::Usage(format!("the {what} cannot be blank")));
    }
    if text.len() > most || text.contains('\0') {
        return Err(Error::Usage(format!(
            "the {what} has at most {most} bytes and no NUL character"
        )));
    }
    Ok(())
}

/// The refusal for a short name that is blank, has more than 32 letters or holds a NUL character.
pub(crate) fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(Error::Usage(
            "the name cannot be blank; leave it out, or remove the name of a task with `kioku edit <task> --no-name --reason <why>`"
                .to_owned(),
        ));
    }
    if name.chars().count() > MAX_NAME_LETTERS || name.contains('\0') {
        return Err(Error::Usage(format!(
            "the name has at most {MAX_NAME_LETTERS} letters and no NUL character"
        )));
    }
    Ok(())
}

/// The refusal for a description that is blank, longer than a body shows or holds a NUL character.
pub(crate) fn check_description(description: &str) -> Result<()> {
    if description.trim().is_empty() {
        return Err(Error::Usage("the description cannot be blank".to_owned()));
    }
    if description.chars().count() > MAX_DESCRIPTION_LETTERS || description.contains('\0') {
        return Err(Error::Usage(format!(
            "the description has at most {MAX_DESCRIPTION_LETTERS} letters and no NUL character; keep the long text in a file or a memory and name it here"
        )));
    }
    Ok(())
}

/// The refusal that says who holds a task, with the two ways forward.
pub(crate) fn held_by(id: &str, holder: &str) -> Error {
    Error::Refused(format!(
        "task {id} is held by {}; leave a note for them with `kioku note {id} \"<note>\"`, or open your own task under it with `kioku open --parent {id} --why <why> <title>`",
        escape_line(holder)
    ))
}

/// Refuses a task that another agent holds; a task that waits for the owner is not refused here.
pub(crate) fn check_not_held(row: &TaskRow, caller: &str) -> Result<()> {
    match row
        .holder
        .as_deref()
        .filter(|holder| *holder != caller && !row.for_owner)
    {
        Some(holder) => Err(held_by(&row.id, holder)),
        None => Ok(()),
    }
}

/// The refusal for a task that is closed, with the way to continue it.
pub(crate) fn closed(row: &TaskRow) -> Error {
    let result = row.result.as_deref().unwrap_or("closed");
    Error::Refused(format!(
        "task {} is closed ({result}); reopen it with `kioku reopen {} --reason <why>` if the work goes on, or open a task under it with `kioku open --parent {} --why <why> <title>`",
        row.id, row.id, row.id
    ))
}

/// One step of a task as it is written: the database checks it and applies it to the task.
pub(crate) struct Step<'a> {
    pub(crate) task: &'a str,
    pub(crate) agent: &'a str,
    pub(crate) action: &'a str,
    pub(crate) note: Option<&'a str>,
    pub(crate) result: Option<&'a str>,
    pub(crate) reason: Option<&'a str>,
    pub(crate) proof: Option<&'a str>,
    pub(crate) children_to: Option<&'a str>,
}

impl<'a> Step<'a> {
    pub(crate) fn new(task: &'a str, agent: &'a str, action: &'a str) -> Self {
        Self {
            task,
            agent,
            action,
            note: None,
            result: None,
            reason: None,
            proof: None,
            children_to: None,
        }
    }

    pub(crate) fn write(&self, conn: &Connection) -> Result<()> {
        conn.execute(
            "INSERT INTO task_step (task, agent, action, note, result, reason, proof, children_to) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            (
                self.task,
                self.agent,
                self.action,
                self.note,
                self.result,
                self.reason,
                self.proof,
                self.children_to,
            ),
        )?;
        Ok(())
    }
}
