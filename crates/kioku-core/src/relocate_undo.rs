//! Undoing a relocation, and listing the relocations that were made.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::relocate::{self, Relocated, RelocationPlan};
use crate::relocate_checks::check_tasks;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// One relocation of the list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelocationLine {
    /// Its number.
    pub number: i64,
    /// The task the tree started from.
    pub task: String,
    /// The drawer the tree lived in.
    pub from: String,
    /// The drawer it went to.
    pub to: String,
    /// How many tasks changed drawer.
    pub tasks: i64,
    /// The relocation this one undid, when it is a return.
    pub undo_of: Option<i64>,
}

/// The first thing that a later relocation moved again, and the number of that relocation.
fn moved_again(conn: &Connection, number: i64) -> Result<Option<(String, String, Option<i64>)>> {
    Ok(conn
        .query_row(
            "SELECT r.kind, r.item, \
                (SELECT min(w.relocation) FROM relocation_row AS w \
                 WHERE w.kind = r.kind AND w.item = r.item AND w.relocation > r.relocation) \
             FROM relocation_row AS r WHERE r.relocation = ?1 AND r.to_drawer IS NOT (CASE r.kind \
                 WHEN 'task' THEN (SELECT drawer FROM task WHERE id = r.item) \
                 WHEN 'memory' THEN (SELECT drawer FROM memory WHERE id = CAST(r.item AS INTEGER)) \
                 ELSE (SELECT drawer FROM jot WHERE id = CAST(r.item AS INTEGER)) END) \
             ORDER BY r.kind <> 'task', r.id LIMIT 1",
            [number],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?)
}

fn ids<T: rusqlite::types::FromSql>(conn: &Connection, sql: &str, number: i64) -> Result<Vec<T>> {
    let rows = conn
        .prepare(sql)?
        .query_map([number], |row| row.get(0))?
        .collect::<std::result::Result<Vec<T>, _>>()?;
    Ok(rows)
}

/// Plans the return of relocation `number`, or refuses it with its cause.
pub(crate) fn plan(conn: &Connection, number: i64) -> Result<RelocationPlan> {
    let found: Option<(String, String, Option<i64>)> = conn
        .query_row(
            "SELECT task, to_drawer, undo_of FROM relocation WHERE id = ?1",
            [number],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((root, now, undo_of)) = found else {
        return Err(Error::Refused(format!(
            "there is no relocation #{number}; list the relocations with `kioku admin relocate`"
        )));
    };
    if let Some(of) = undo_of {
        return Err(Error::Refused(format!(
            "relocation #{number} is the return of relocation #{of}, and a return is not undone (undo); relocate the tree again with `kioku admin relocate <task> --to <drawer>`"
        )));
    }
    let undone: Option<i64> = conn
        .query_row(
            "SELECT id FROM relocation WHERE undo_of = ?1",
            [number],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(by) = undone {
        return Err(Error::Refused(format!(
            "relocation #{number} is already undone, by relocation #{by}"
        )));
    }
    if let Some((kind, item, later)) = moved_again(conn, number)? {
        let later = later.map_or_else(String::new, |k| {
            format!(" (relocation #{k}); undo relocation #{k} first")
        });
        return Err(Error::Refused(format!(
            "relocation #{number} cannot be undone: the {kind} {item} was moved again by a later relocation{later}"
        )));
    }
    let tasks: Vec<String> = ids(
        conn,
        "SELECT item FROM relocation_row WHERE relocation = ?1 AND kind = 'task' ORDER BY item",
        number,
    )?;
    let back: String = conn.query_row(
        "SELECT from_drawer FROM relocation_row WHERE relocation = ?1 AND kind = 'task' AND item = (SELECT task FROM relocation WHERE id = ?1)",
        [number],
        |row| row.get(0),
    )?;
    check_tasks(conn, &tasks, &back)?;
    let of_the_tasks = |table: &str| {
        format!(
            "SELECT id FROM {table} WHERE task IN (SELECT item FROM relocation_row WHERE relocation = ?1 AND kind = 'task') ORDER BY id"
        )
    };
    Ok(RelocationPlan {
        memories: ids(conn, &of_the_tasks("memory"), number)?,
        jots: ids(conn, &of_the_tasks("jot"), number)?,
        root,
        from: now,
        to: back,
        undo_of: Some(number),
        tasks,
        stays: Vec::new(),
        hangs_from: None,
    })
}

impl Store {
    /// Says what undoing a relocation would do, without doing it.
    ///
    /// # Errors
    /// Returns an error when the relocation does not exist, is a return, is already undone, has a thing that a later
    /// relocation moved again, or has a task that an agent holds or that has a live twin where it would go back.
    pub fn plan_undo(&self, number: i64) -> Result<RelocationPlan> {
        plan(&self.conn, number)
    }

    /// Undoes a relocation: every row it wrote goes back to its drawer, with the memories and the jots saved after in
    /// those tasks, and the return is written as another relocation.
    ///
    /// # Errors
    /// Returns the same refusals as `plan_undo`; when anything fails halfway the error says that nothing was undone.
    pub fn undo_relocation(&mut self, caller: Option<&str>, number: i64) -> Result<Relocated> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let info = relocate::writer(&tx, caller)?;
        let plan = plan(&tx, number)?;
        let written = relocate::write(&tx, &info.name, &plan)
            .map_err(|error| relocate::nothing(error, "undone"))?;
        tx.commit()?;
        Ok(Relocated {
            plan,
            number: written,
        })
    }

    /// The relocations that were made, oldest first.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn relocations(&self) -> Result<Vec<RelocationLine>> {
        let mut statement = self.conn.prepare(
            "SELECT r.id, r.task, \
                (SELECT w.from_drawer FROM relocation_row AS w WHERE w.relocation = r.id AND w.kind = 'task' AND w.item = r.task), \
                r.to_drawer, \
                (SELECT count(*) FROM relocation_row AS w WHERE w.relocation = r.id AND w.kind = 'task'), \
                r.undo_of \
             FROM relocation AS r ORDER BY r.id",
        )?;
        let lines = statement
            .query_map([], |row| {
                Ok(RelocationLine {
                    number: row.get(0)?,
                    task: row.get(1)?,
                    from: row.get(2)?,
                    to: row.get(3)?,
                    tasks: row.get(4)?,
                    undo_of: row.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(lines)
    }
}
