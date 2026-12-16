//! Replacing memories with a new one, merging several, and adopting the memory of another agent.

use crate::chain::{self, Row};
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::memory::{self, Kind};
use rusqlite::TransactionBehavior;

/// The most bytes in the reason of a replacement.
pub const MAX_REASON_BYTES: usize = 1_000;

/// A replacement to make: one new memory in place of one or more.
#[derive(Clone, Copy, Debug)]
pub struct Replacement<'a> {
    /// The numbers to replace; the first one decides the drawer and the type of the new memory.
    pub numbers: &'a [i64],
    /// The type of the new memory; the type of the first one when it is not given.
    pub kind: Option<Kind>,
    /// Why the memories are replaced.
    pub reason: &'a str,
    /// The title of the new memory.
    pub title: &'a str,
    /// The body of the new memory.
    pub body: &'a str,
    /// The commit of the repository where it is saved, when there is one.
    pub commit: Option<&'a str>,
}

/// What a replacement made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Replaced {
    /// The number of the new memory.
    pub id: i64,
    /// The id of its drawer.
    pub drawer: String,
    /// The task it lives in: the one of the first memory replaced.
    pub task: Option<String>,
    /// Its type.
    pub kind: Kind,
    /// The memories of the caller that it replaced, in order of number.
    pub supersedes: Vec<i64>,
    /// The tasks that hang from what was replaced.
    pub hanging: crate::task_hanging::Hanging,
}

/// What an adoption made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Adopted {
    /// The number of the copy.
    pub id: i64,
    /// The id of its drawer.
    pub drawer: String,
    /// The task it lives in: the one of the memory copied.
    pub task: Option<String>,
    /// Its type.
    pub kind: Kind,
    /// The origin of the copy.
    pub origin: String,
}

fn check_reason(reason: &str) -> Result<()> {
    if reason.trim().is_empty() {
        return Err(Error::Usage(
            "a reason is required: say why the memory is replaced".to_owned(),
        ));
    }
    if reason.len() > MAX_REASON_BYTES || reason.contains('\0') {
        return Err(Error::Usage(format!(
            "the reason has at most {MAX_REASON_BYTES} bytes and no NUL character"
        )));
    }
    Ok(())
}

fn kind_of(stored: &str) -> Result<Kind> {
    Kind::parse(stored)
        .ok_or_else(|| Error::Storage("a memory has a type this program does not know".to_owned()))
}

impl Store {
    /// Replaces the memories in `request` with one new memory for `caller`. The memory of another agent is not
    /// touched: a copy of it is made for the caller in the same transaction and the copy is replaced. Nothing is
    /// written unless every memory of the list can be replaced.
    ///
    /// # Errors
    /// Returns an error when the caller may not write, a number is not usable, or the text is not allowed.
    pub fn supersede(&mut self, caller: &str, request: &Replacement<'_>) -> Result<Replaced> {
        memory::check_text(request.title, request.body)?;
        check_reason(request.reason)?;
        for (index, number) in request.numbers.iter().enumerate() {
            if request
                .numbers
                .iter()
                .skip(index.saturating_add(1))
                .any(|other| other == number)
            {
                return Err(Error::Usage(format!("memory #{number} is listed twice")));
            }
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let agent = crate::agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        chain::require_writer(&agent, "replace")?;
        let mut rows: Vec<Row> = Vec::new();
        for number in request.numbers {
            let row = chain::find(&tx, &agent, *number)?;
            if row.state != "current" {
                return Err(chain::not_replaceable(&tx, &row)?);
            }
            rows.push(row);
        }
        let first = rows
            .first()
            .ok_or_else(|| Error::Usage("name the memory to replace".to_owned()))?;
        if rows.iter().any(|row| row.drawer != first.drawer) {
            return Err(Error::Refused(
                "memories of different drawers cannot be merged: the new memory would have to choose a drawer; merge the ones of each drawer apart"
                    .to_owned(),
            ));
        }
        let class = chain::class_of(&tx, &first.drawer)?;
        memory::check_may_write(&agent, &first.drawer, &class)?;
        let (drawer, inherited) = (first.drawer.clone(), kind_of(&first.kind)?);
        let task = first.task.clone();
        let kind = request.kind.unwrap_or(inherited);
        let mut olds: Vec<i64> = Vec::new();
        for row in &rows {
            olds.push(mine(&tx, caller, row)?);
        }
        let mut sorted = olds.clone();
        sorted.sort_unstable();
        if let Some(pair) = sorted.windows(2).find(|pair| pair.first() == pair.get(1)) {
            let shared = pair.first().copied().unwrap_or_default();
            return Err(Error::Usage(format!(
                "two memories of the list lead to the same memory of yours, #{shared}; list it once"
            )));
        }
        tx.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, via, commit_hash, task) \
             VALUES (?1, ?2, ?3, ?4, ?5, 'cli', ?6, ?7)",
            (
                &drawer,
                kind.as_str(),
                request.title,
                request.body,
                caller,
                request.commit,
                &task,
            ),
        )?;
        let id = tx.last_insert_rowid();
        // the replacements are written in the order the memories were given: the pin of the first one that has one
        // passes to the new memory
        for old in &olds {
            tx.execute(
                "INSERT INTO supersession (old, new, agent, reason) VALUES (?1, ?2, ?3, ?4)",
                (old, id, caller, request.reason),
            )?;
        }
        let hanging = crate::task_hanging::of_replacement(&tx, &agent, &rows, &olds)?;
        tx.commit()?;
        Ok(Replaced {
            id,
            drawer,
            task,
            kind,
            supersedes: sorted,
            hanging,
        })
    }

    /// Copies the current memory of another agent to `caller`, once, with the origin that says whose it was.
    ///
    /// # Errors
    /// Returns an error, and saves nothing, when the memory is the caller's, was adopted already, is replaced or
    /// archived, or does not exist.
    pub fn adopt(&mut self, caller: &str, number: i64) -> Result<Adopted> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let agent = crate::agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        chain::require_writer(&agent, "adopt")?;
        let row = chain::find(&tx, &agent, number)?;
        if row.owner == caller {
            let (now, note) = if row.state == "current" {
                (number, String::new())
            } else {
                let now = chain::today(&tx, number)?;
                (
                    now,
                    format!("; it is not current, the one that counts today is #{now}"),
                )
            };
            return Err(Error::Refused(format!(
                "memory #{number} is already yours, so there is nothing to adopt{note}; change it with `kioku supersede {now} --reason <why> <title> <body>`"
            )));
        }
        if let Some(copy) = chain::copy_of(&tx, caller, &row)? {
            let now = chain::today(&tx, copy)?;
            return Err(Error::Refused(format!(
                "you already adopted memory #{number} as #{copy}; your copy that counts today is #{now}; change it with `kioku supersede {now} --reason <why> <title> <body>`"
            )));
        }
        if row.state != "current" {
            return Err(chain::not_current(&tx, &row)?);
        }
        let class = chain::class_of(&tx, &row.drawer)?;
        memory::check_may_write(&agent, &row.drawer, &class)?;
        let id = chain::make_copy(&tx, caller, &row)?;
        tx.commit()?;
        Ok(Adopted {
            id,
            drawer: row.drawer.clone(),
            task: row.task.clone(),
            kind: kind_of(&row.kind)?,
            origin: crate::origin::adopted(&row.owner, row.id),
        })
    }
}

/// The memory of the caller that stands for `row`: the row itself when it is the caller's, else the copy of
/// today, made now when there is none.
fn mine(tx: &rusqlite::Transaction<'_>, caller: &str, row: &Row) -> Result<i64> {
    if row.owner == caller {
        return Ok(row.id);
    }
    match chain::copy_of(tx, caller, row)? {
        Some(copy) => {
            let now = chain::today(tx, copy)?;
            let found = chain::find_any(tx, now)?;
            if found.state != "current" {
                return Err(chain::not_replaceable(tx, &found)?);
            }
            Ok(now)
        }
        None => chain::make_copy(tx, caller, row),
    }
}
