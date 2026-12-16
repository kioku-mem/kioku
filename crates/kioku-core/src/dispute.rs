//! Disputing two memories that clash: one question for the owner of the house, as a task that waits for the owner. The
//! memories stay current while the owner has not answered.

use crate::agent::AgentInfo;
use crate::chain::{self, Row};
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, MAX_DESCRIPTION_LETTERS, MAX_WHY_BYTES};
use crate::{memory, task_open, task_owner};
use rusqlite::{Connection, TransactionBehavior};

/// How many disputes `show` tells about a memory or a task; the others are counted.
const SHOWN: usize = 5;

/// What disputing two memories did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Disputed {
    /// The task that waits for the owner.
    pub task: String,
    /// The memory that was given first.
    pub first: i64,
    /// The memory it is disputed against.
    pub second: i64,
    /// The name of the owner of the house.
    pub owner: String,
    /// Whether the question was opened now; when it is `false`, the owner already had it.
    pub opened: bool,
}

/// One dispute as `show` tells it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisputeLine {
    /// The task that holds the question.
    pub task: String,
    /// Its title.
    pub title: String,
    /// Why the task was closed, when the owner answered.
    pub answer: Option<String>,
}

/// The disputes that touch a memory or the memories of a task.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Disputes {
    /// The first ones, the oldest first.
    pub lines: Vec<DisputeLine>,
    /// How many more there are.
    pub more: usize,
}

const DISPUTE_COLUMNS: &str = "SELECT t.id, t.title, t.state, t.close_reason FROM dispute AS d JOIN task AS t ON t.id = d.task";

fn read(
    conn: &Connection,
    agent: &AgentInfo,
    rest: &str,
    key: &dyn rusqlite::ToSql,
) -> Result<Disputes> {
    let mut statement = conn.prepare(&format!("{DISPUTE_COLUMNS} {rest} ORDER BY d.id"))?;
    let found = statement
        .query_map([key], |row| {
            let closed = row.get::<_, String>(2)? == "closed";
            let reason: Option<String> = row.get(3)?;
            Ok(DisputeLine {
                task: row.get(0)?,
                title: row.get(1)?,
                answer: reason.filter(|_| closed),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut seen: Vec<DisputeLine> = found
        .into_iter()
        .filter(|line| task::find(conn, agent, &line.task).is_ok())
        .collect();
    let more = seen.len().saturating_sub(SHOWN);
    seen.truncate(SHOWN);
    Ok(Disputes { lines: seen, more })
}

/// The disputes that name a memory.
pub(crate) fn of_memory(conn: &Connection, agent: &AgentInfo, number: i64) -> Result<Disputes> {
    read(
        conn,
        agent,
        "WHERE d.memory_a = ?1 OR d.memory_b = ?1",
        &number,
    )
}

/// The disputes that name a memory of the task.
pub(crate) fn of_task(conn: &Connection, agent: &AgentInfo, id: &str) -> Result<Disputes> {
    read(
        conn,
        agent,
        "WHERE d.memory_a IN (SELECT id FROM memory WHERE task = ?1) \
         OR d.memory_b IN (SELECT id FROM memory WHERE task = ?1)",
        &id,
    )
}

fn cut(text: &str, letters: usize) -> String {
    text.chars().take(letters).collect()
}

/// The dispute of a pair, in any order: the task that holds it, its state and why it was closed.
fn existing(
    conn: &Connection,
    first: i64,
    second: i64,
) -> Result<Option<(String, String, Option<String>)>> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row(
            "SELECT t.id, t.state, t.close_reason FROM dispute AS d JOIN task AS t ON t.id = d.task \
             WHERE (d.memory_a = ?1 AND d.memory_b = ?2) OR (d.memory_a = ?2 AND d.memory_b = ?1) \
             ORDER BY d.id LIMIT 1",
            (first, second),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?)
}

fn not_current(row: &Row) -> Error {
    Error::Refused(format!(
        "memory #{} is {}, and a dispute is between two memories that are current; see what counts with `kioku show {}`",
        row.id, row.state, row.id
    ))
}

fn check_pair(info: &AgentInfo, first: &Row, second: &Row) -> Result<()> {
    if first.owner == info.name && second.owner == info.name {
        return Err(Error::Refused(format!(
            "memories #{} and #{} are both yours, so there is nobody to dispute with: replace the one that is wrong with `kioku supersede <number> --reason <why> <title> <body>`",
            first.id, second.id
        )));
    }
    Ok(())
}

fn check_current(first: &Row, second: &Row) -> Result<()> {
    for row in [first, second] {
        if row.state != "current" {
            return Err(not_current(row));
        }
    }
    Ok(())
}

impl Store {
    /// Puts two memories that clash to the owner of the house as one task that waits for the owner, written by
    /// `caller`, in the drawer of the first memory. The same pair, in any order, is not asked twice: while the owner
    /// has not answered, the one who asks again is told where the question is; once the owner answered, it is
    /// refused with the answer.
    ///
    /// # Errors
    /// Returns an error when the reason is not allowed, the caller is a worker or may not write in the drawer of the
    /// first memory, a memory does not exist or is not seen by the caller, the two are the caller's, one is not
    /// current, or the owner already answered this pair.
    pub fn dispute(
        &mut self,
        caller: &str,
        pair: (i64, i64),
        why: Option<&str>,
    ) -> Result<Disputed> {
        if let Some(text) = why {
            task::check_text("reason (--why)", text, MAX_WHY_BYTES)?;
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let info = crate::agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        chain::require_writer(&info, "dispute")?;
        let first = chain::find(&tx, &info, pair.0)?;
        let second = chain::find(&tx, &info, pair.1)?;
        let owner = task_owner::owner_name(&tx)?;
        check_current(&first, &second)?;
        if let Some((task, state, answer)) = existing(&tx, first.id, second.id)? {
            if state != "closed" {
                return Ok(Disputed {
                    task,
                    first: first.id,
                    second: second.id,
                    owner,
                    opened: false,
                });
            }
            return Err(Error::Refused(format!(
                "the owner already answered memories #{} and #{} in {task}: {}; they are not asked again; if something changed, leave a note with `kioku note {task} \"<note>\"`",
                first.id,
                second.id,
                escape_line(&answer.unwrap_or_default())
            )));
        }
        check_pair(&info, &first, &second)?;
        let class = chain::class_of(&tx, &first.drawer)?;
        memory::check_may_write(&info, &first.drawer, &class)?;
        let id = task_open::free_id(&tx, &first.drawer)?;
        let title = format!("resolve #{} against #{}", first.id, second.id);
        let why = why.map_or_else(
            || {
                format!(
                    "memory #{} and memory #{} say different things, and the owner decides which one stands",
                    first.id, second.id
                )
            },
            str::to_owned,
        );
        let description = cut(
            &format!(
                "#{}: {} | #{}: {}",
                first.id, first.title, second.id, second.title
            ),
            MAX_DESCRIPTION_LETTERS,
        );
        tx.execute(
            "INSERT INTO task (id, drawer, title, why, created_by, description, for_owner, state, holder) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 'parked', ?7)",
            (&id, &first.drawer, &title, &why, caller, &description, &owner),
        )?;
        task_owner::park_for_owner(&tx, caller, &id)?;
        tx.execute(
            "INSERT INTO dispute (task, memory_a, memory_b) VALUES (?1, ?2, ?3)",
            (&id, first.id, second.id),
        )?;
        tx.commit()?;
        Ok(Disputed {
            task: id,
            first: first.id,
            second: second.id,
            owner,
            opened: true,
        })
    }
}
