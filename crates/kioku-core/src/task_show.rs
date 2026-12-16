//! Reading one task: what it says now, what it holds, its notes and its children.

use crate::connection::Store;
use crate::error::Result;
use crate::task::{self, TaskRow};
use crate::task_children;
use crate::task_contents::{self, TaskContents};
use crate::task_order::{self, OrderView, Waits};
use rusqlite::{Connection, OptionalExtension};

/// How many of the newest notes of a task are shown.
const NOTES_SHOWN: i64 = 5;

/// A note of a task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoteView {
    /// Who wrote it.
    pub author: String,
    /// When.
    pub at: String,
    /// What it says.
    pub text: String,
}

/// A child of a task as its card lists it: a live child, or a closed step.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChildView {
    /// The id.
    pub id: String,
    /// `open`, `active` or `parked`; `closed` for a closed step.
    pub state: String,
    /// The title.
    pub title: String,
    /// Whether it is a debt.
    pub debt: bool,
    /// What it lacks to go on, when it is marked stuck.
    pub stuck: Option<String>,
    /// What it waits for while it is open.
    pub waits: Waits,
}

/// A task as `show` tells it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskView {
    /// The id.
    pub id: String,
    /// The id of its drawer.
    pub drawer: String,
    /// The title.
    pub title: String,
    /// Why it exists.
    pub why: String,
    /// Its short name, when it has one.
    pub name: Option<String>,
    /// Its description, when it has one.
    pub description: Option<String>,
    /// `open`, `active`, `parked` or `closed`.
    pub state: String,
    /// `done` or `abandoned` when closed.
    pub result: Option<String>,
    /// Who holds it, or who closed it.
    pub holder: Option<String>,
    /// Who opened it.
    pub created_by: String,
    /// When it was opened.
    pub created_at: String,
    /// Whether it is a debt.
    pub debt: bool,
    /// Whether it is an area.
    pub area: bool,
    /// The proof it was closed with.
    pub proof: Option<String>,
    /// Why it was closed.
    pub close_reason: Option<String>,
    /// The id and the title of its parent.
    pub parent: Option<(String, String)>,
    /// Its live children, the first ones.
    pub children: Vec<ChildView>,
    /// How many live children it has that are not listed.
    pub more_children: usize,
    /// What it holds: its memories and its jots.
    pub contents: TaskContents,
    /// Its newest notes, the oldest of them first.
    pub notes: Vec<NoteView>,
    /// How many notes it has that show, those that are not listed too.
    pub notes_total: i64,
    /// Who reopened it last, when, and why, while it has not changed since.
    pub reopened: Option<(String, String, String)>,
    /// When it is done, when it says so.
    pub done_when: Option<String>,
    /// What it lacks to go on, when it is marked stuck.
    pub stuck: Option<String>,
    /// The memory it comes from and how it stands today, when it comes from one.
    pub decision: Option<crate::task_decision::DecisionView>,
    /// Its steps that were closed, the first ones; a closed task leaves them folded unless all are asked for.
    pub closed_steps: Vec<ChildView>,
    /// How many closed steps it has that are not listed.
    pub more_closed_steps: usize,
    /// How many closed steps it keeps folded.
    pub folded_steps: usize,
    /// The tasks it goes after and what it waits for.
    pub order: OrderView,
    /// Whether it waits for the owner of the house.
    pub for_owner: bool,
    /// The disputes that name a memory of the task.
    pub disputes: crate::dispute::Disputes,
}

fn notes_of(conn: &Connection, row: &TaskRow) -> Result<Vec<NoteView>> {
    let mut statement = conn.prepare(
        "SELECT author, created_at, text FROM ( \
             SELECT id, author, created_at, text FROM task_note \
             WHERE task = ?1 AND (parking = 0 OR id > ?2) ORDER BY id DESC LIMIT ?3) ORDER BY id",
    )?;
    let notes = statement
        .query_map((&row.id, row.note_floor, NOTES_SHOWN), |found| {
            Ok(NoteView {
                author: found.get(0)?,
                at: found.get(1)?,
                text: found.get(2)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(notes)
}

fn reopened(conn: &Connection, row: &TaskRow) -> Result<Option<(String, String, String)>> {
    Ok(conn
        .query_row(
            "SELECT s.agent, s.at, s.reason FROM task AS t JOIN task_step AS s ON s.id = t.step \
             WHERE t.id = ?1 AND s.action = 'reopen'",
            [&row.id],
            |found| Ok((found.get(0)?, found.get(1)?, found.get(2)?)),
        )
        .optional()?)
}

impl Store {
    /// Reads a task for `caller`, with what it holds; `all` adds the memories that no longer count. Reading does
    /// not take it.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the task does not exist.
    pub fn view_task(&self, caller: &str, token: &str, all: bool) -> Result<TaskView> {
        let agent = self.agent(caller)?;
        let row = task::find(&self.conn, &agent, token)?;
        let parent = match &row.parent {
            Some(id) => self
                .conn
                .query_row("SELECT title FROM task WHERE id = ?1", [id], |found| {
                    found.get::<_, String>(0)
                })
                .optional()?
                .map(|title| (id.clone(), title)),
            None => None,
        };
        let (children, more_children) = task_children::children_of(&self.conn, &agent, &row.id)?;
        let contents = task_contents::read(&self.conn, &agent, &row.id, all)?;
        let notes = notes_of(&self.conn, &row)?;
        let notes_total = self.conn.query_row(
            "SELECT count(*) FROM task_note WHERE task = ?1 AND (parking = 0 OR id > ?2)",
            (&row.id, row.note_floor),
            |found| found.get(0),
        )?;
        let reopened = if row.state == "open" {
            reopened(&self.conn, &row)?
        } else {
            None
        };
        let decision = crate::task_decision::view(&self.conn, &agent, row.decision)?;
        let folded = row.state == "closed" && !all;
        let (closed_steps, more_closed_steps) = if folded {
            (Vec::new(), 0)
        } else {
            task_children::closed_steps(&self.conn, &agent, &row.id, all)?
        };
        let folded_steps = if folded {
            task_children::count_closed_steps(&self.conn, &agent, &row.id)?
        } else {
            0
        };
        let order = task_order::view(&self.conn, &agent, &row)?;
        let disputes = crate::dispute::of_task(&self.conn, &agent, &row.id)?;
        Ok(TaskView {
            disputes,
            for_owner: row.for_owner,
            closed_steps,
            more_closed_steps,
            folded_steps,
            decision,
            order,
            parent,
            children,
            more_children,
            contents,
            notes,
            notes_total,
            reopened,
            id: row.id,
            drawer: row.drawer,
            title: row.title,
            why: row.why,
            name: row.name,
            description: row.description,
            state: row.state,
            result: row.result,
            holder: row.holder,
            created_by: row.created_by,
            created_at: row.created_at,
            debt: row.debt,
            area: row.area,
            proof: row.proof,
            close_reason: row.close_reason,
            done_when: row.done_when,
            stuck: row.stuck,
        })
    }
}
