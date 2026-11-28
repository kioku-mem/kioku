//! Relocating a tree of tasks to another drawer: the task and every task below it that lives in the same drawer, with
//! their memories and jots, and without any id changing. The database keeps the rules too; this module checks them
//! first so that a refusal says its cause and the way forward.

use crate::agent::{self, AgentInfo};
use crate::chain;
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::task::{self, TaskRow};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// What a relocation takes and what it leaves where it is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RelocationPlan {
    /// The task the tree starts from.
    pub root: String,
    /// The drawer the tree lives in.
    pub from: String,
    /// The drawer it goes to.
    pub to: String,
    /// The relocation this one undoes, when it is a return.
    pub undo_of: Option<i64>,
    /// The tasks that change drawer.
    pub tasks: Vec<String>,
    /// The numbers of the memories that change drawer.
    pub memories: Vec<i64>,
    /// The numbers of the jots that change drawer.
    pub jots: Vec<i64>,
    /// The tasks of another drawer that hang from the tree and stay where they are, with their drawer.
    pub stays: Vec<(String, String)>,
}

/// A relocation that was made, with the number it was written under.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Relocated {
    /// What it moved.
    pub plan: RelocationPlan,
    /// The number of the relocation.
    pub number: i64,
}

/// The tree of a task: it and every task below it reached through tasks of its own drawer (?1 is the task, ?2 its
/// drawer).
const TREE: &str = "WITH RECURSIVE tree (id) AS (SELECT id FROM task WHERE id = ?1 \
    UNION ALL SELECT t.id FROM task AS t JOIN tree ON t.parent = tree.id WHERE t.drawer = ?2) ";

/// The agent that writes: the caller, or the owner when nobody is declared.
pub(crate) fn writer(conn: &Connection, caller: Option<&str>) -> Result<AgentInfo> {
    let name: String = match caller {
        Some(name) => name.to_owned(),
        None => conn.query_row("SELECT name FROM agent WHERE kind = 'owner'", [], |row| {
            row.get(0)
        })?,
    };
    agent::load(conn, &name)?.ok_or_else(|| Error::UnknownAgent(name.escape_debug().to_string()))
}

fn strings(conn: &Connection, sql: &str, root: &TaskRow) -> Result<Vec<String>> {
    let rows = conn
        .prepare(sql)?
        .query_map((&root.id, &root.drawer), |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(rows)
}

fn numbers(conn: &Connection, table: &str, root: &TaskRow) -> Result<Vec<i64>> {
    let sql =
        format!("{TREE}SELECT id FROM {table} WHERE task IN (SELECT id FROM tree) ORDER BY id");
    let rows = conn
        .prepare(&sql)?
        .query_map((&root.id, &root.drawer), |row| row.get(0))?
        .collect::<std::result::Result<Vec<i64>, _>>()?;
    Ok(rows)
}

/// The tasks of other drawers that hang from the tree.
fn boundary(conn: &Connection, root: &TaskRow) -> Result<Vec<(String, String)>> {
    let sql = format!(
        "{TREE}SELECT id, drawer FROM task WHERE parent IN (SELECT id FROM tree) AND drawer <> ?2 ORDER BY id"
    );
    let rows = conn
        .prepare(&sql)?
        .query_map((&root.id, &root.drawer), |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<std::result::Result<Vec<(String, String)>, _>>()?;
    Ok(rows)
}

/// Refuses a task that is an idea or the parent of the ideas, one that an agent holds, and one that has a live twin in
/// the drawer it would go to (the same title, the same mark and the same place: what `kioku open` refuses).
pub(crate) fn check_tasks(conn: &Connection, ids: &[String], to: &str) -> Result<()> {
    let mut read = conn.prepare("SELECT idea, state, holder FROM task WHERE id = ?1")?;
    let mut twin = conn.prepare(
        "SELECT other.id FROM task AS t JOIN task AS other ON other.drawer = ?2 AND other.state <> 'closed' \
         AND other.idea = t.idea AND other.title_key = t.title_key \
         AND (other.parent IS t.parent OR other.parent IS NULL OR t.parent IS NULL) AND other.id IS NOT t.parent \
         WHERE t.id = ?1 AND t.state <> 'closed' ORDER BY other.id LIMIT 1",
    )?;
    for id in ids {
        let (idea, state, holder): (i64, String, Option<String>) =
            read.query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        if idea != 0 {
            return Err(Error::Refused(format!(
                "task {id} is an idea or the parent of the ideas, and ideas are not relocated; leave it where it is"
            )));
        }
        if let (true, Some(holder)) = (state == "active" || state == "parked", holder) {
            return Err(Error::Refused(format!(
                "task {id} is held by {holder}: a task that an agent holds is not relocated; ask {holder} to close it or hand it over first"
            )));
        }
        let other: Option<String> = twin.query_row((id, to), |row| row.get(0)).optional()?;
        if let Some(other) = other {
            return Err(Error::Refused(format!(
                "the same task is already alive in drawer {to}: {other} is the twin of {id}; close one of them or give one another title first"
            )));
        }
    }
    Ok(())
}

/// Plans the relocation of the tree of `token` to the drawer `to`, or refuses it with its cause.
pub(crate) fn plan(
    conn: &Connection,
    info: &AgentInfo,
    token: &str,
    to: &str,
) -> Result<RelocationPlan> {
    let to = drawer::resolve(conn, to)?;
    let root = task::find(conn, info, token)?;
    if chain::class_of(conn, &root.drawer)? == "personal"
        || chain::class_of(conn, &to)? == "personal"
    {
        return Err(Error::Refused(format!(
            "task {} and drawer {to} are not both outside the personal drawer: personal tasks are not mixed with the others, so none is relocated to it or from it",
            root.id
        )));
    }
    if root.drawer == to {
        return Err(Error::Refused(format!(
            "task {} already lives in drawer {to}; choose another drawer with --to <drawer>",
            root.id
        )));
    }
    let tasks = strings(
        conn,
        &format!("{TREE}SELECT id FROM task WHERE id IN (SELECT id FROM tree) ORDER BY id"),
        &root,
    )?;
    check_tasks(conn, &tasks, &to)?;
    Ok(RelocationPlan {
        memories: numbers(conn, "memory", &root)?,
        jots: numbers(conn, "jot", &root)?,
        stays: boundary(conn, &root)?,
        root: root.id,
        from: root.drawer,
        to,
        undo_of: None,
        tasks,
    })
}

/// Says that nothing was `done` (relocated, or undone), whatever refused it.
pub(crate) fn nothing(error: Error, done: &str) -> Error {
    match error {
        Error::Refused(why) => Error::Refused(format!("{why}; nothing was {done}")),
        other => other,
    }
}

fn add_row(
    conn: &Connection,
    number: i64,
    kind: &str,
    item: &str,
    plan: &RelocationPlan,
) -> Result<()> {
    conn.execute(
        "INSERT INTO relocation_row (relocation, kind, item, from_drawer, to_drawer) VALUES (?1, ?2, ?3, ?4, ?5)",
        (number, kind, item, &plan.from, &plan.to),
    )?;
    Ok(())
}

/// Writes the relocation and its rows; the database applies each row as it is written.
pub(crate) fn write(conn: &Connection, writer: &str, plan: &RelocationPlan) -> Result<i64> {
    conn.execute(
        "INSERT INTO relocation (task, agent, to_drawer, undo_of) VALUES (?1, ?2, ?3, ?4)",
        (&plan.root, writer, &plan.to, plan.undo_of),
    )?;
    let number = conn.last_insert_rowid();
    for id in &plan.tasks {
        add_row(conn, number, "task", id, plan)?;
    }
    for id in &plan.memories {
        add_row(conn, number, "memory", &id.to_string(), plan)?;
    }
    for id in &plan.jots {
        add_row(conn, number, "jot", &id.to_string(), plan)?;
    }
    Ok(number)
}

impl Store {
    /// Says what relocating the tree of a task to another drawer would do, without doing it.
    ///
    /// # Errors
    /// Returns an error when the task or the drawer does not exist, the task is personal or an idea, it already lives
    /// in the drawer, an agent holds a task of the tree, or a live task of the tree has a twin in the drawer.
    pub fn plan_relocation(
        &self,
        caller: Option<&str>,
        token: &str,
        to: &str,
    ) -> Result<RelocationPlan> {
        let info = writer(&self.conn, caller)?;
        plan(&self.conn, &info, token, to)
    }

    /// Relocates the tree of a task to another drawer, with its memories and its jots, in one transaction: what is
    /// relocated and what is written about it, or nothing.
    ///
    /// # Errors
    /// Returns the same refusals as `plan_relocation`; when anything fails halfway the error says that nothing was
    /// relocated.
    pub fn relocate(&mut self, caller: Option<&str>, token: &str, to: &str) -> Result<Relocated> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let info = writer(&tx, caller)?;
        let plan = plan(&tx, &info, token, to)?;
        let number = write(&tx, &info.name, &plan).map_err(|error| nothing(error, "relocated"))?;
        tx.commit()?;
        Ok(Relocated { plan, number })
    }
}
