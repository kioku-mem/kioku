//! Closing a task, with what happens to its children, and reopening it.

use crate::agent::{AgentInfo, AgentKind};
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, MAX_REASON_BYTES, Step, TaskRow};
use crate::task_close_place::check_place;
use crate::{task_owner, task_owner_close, task_proof};
use rusqlite::Connection;
use std::path::Path;

/// What happens to the live children of a task that is closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Children<'a> {
    /// Nothing was said: a task with live children is not closed.
    Unsaid,
    /// Every live descendant is closed as abandoned, the deepest first.
    CloseAll,
    /// The live children go to this task.
    MoveTo(&'a str),
}

/// A task to close.
#[derive(Clone, Copy, Debug)]
pub struct CloseTask<'a> {
    /// `done` or `abandoned`.
    pub result: &'a str,
    /// Why it is closed.
    pub reason: &'a str,
    /// The proof as typed, when there is one.
    pub proof: Option<&'a str>,
    /// What happens to the live children.
    pub children: Children<'a>,
    /// The folder a relative path of a proof starts from.
    pub dir: &'a Path,
    /// The steps of the work that close together with the task.
    pub also: &'a [&'a str],
    /// The steps of the work that stay alive.
    pub keep: &'a [&'a str],
    /// Whether every step that the stop names stays alive.
    pub keep_all: bool,
    /// The phrase of the owner that closes a task that waits for him, kept as the proof, when there is one.
    pub ok: Option<&'a str>,
}

/// What closing did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Closed {
    /// The id of the task.
    pub id: String,
    /// `done` or `abandoned`.
    pub result: String,
    /// The descendants that were closed with it, the deepest first.
    pub closed: Vec<String>,
    /// The children that went to another parent, and where.
    pub moved: Vec<String>,
    /// The parent they went to.
    pub moved_to: Option<String>,
    /// The steps that closed together with the task.
    pub also: Vec<String>,
    /// The number of the decision that keeps the phrase of the owner, when one was given.
    pub phrase: Option<i64>,
    /// The tasks that wait for the owner, older than the task and alike to it, as the lines that show them.
    pub seen: Vec<String>,
}

struct Live {
    id: String,
    state: String,
    holder: Option<String>,
    title: String,
    for_owner: bool,
}

fn live_below(conn: &Connection, id: &str, all: bool) -> Result<Vec<Live>> {
    let mut statement = conn.prepare(
        "WITH RECURSIVE below (id, depth) AS ( \
             SELECT id, 1 FROM task WHERE parent = ?1 AND state <> 'closed' \
             UNION ALL \
             SELECT t.id, b.depth + 1 FROM task AS t JOIN below AS b ON t.parent = b.id \
             WHERE t.state <> 'closed' AND ?2 = 1) \
         SELECT t.id, t.state, t.holder, t.title, t.for_owner FROM below AS b JOIN task AS t ON t.id = b.id \
         ORDER BY b.depth DESC, t.id",
    )?;
    let found = statement
        .query_map((id, all), |row| {
            Ok(Live {
                id: row.get(0)?,
                state: row.get(1)?,
                holder: row.get(2)?,
                title: row.get(3)?,
                for_owner: row.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(found)
}

fn names(children: &[Live]) -> String {
    children
        .iter()
        .map(|child| format!("{} ({})", child.id, escape_line(&child.title)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn ids(children: &[Live]) -> Vec<String> {
    children.iter().map(|child| child.id.clone()).collect()
}

fn refuse_children(row: &TaskRow, children: &[Live]) -> Error {
    Error::Refused(format!(
        "task {id} has live children: {names}; say what happens to them: close them as abandoned with --close-children, or pass them to another task with --children-to <task> (both go with --abandoned)",
        id = row.id,
        names = names(children)
    ))
}

/// An agent does not pass on, with the mother, a live child that waits for the owner: moving it needs his phrase.
fn owner_children(info: &AgentInfo, children: &[Live], mother: &str, place: &str) -> Option<Error> {
    if info.kind != AgentKind::Agent {
        return None;
    }
    let waiting: Vec<&Live> = children.iter().filter(|child| child.for_owner).collect();
    let first = waiting.first()?;
    let names: Vec<&str> = waiting.iter().map(|child| child.id.as_str()).collect();
    Some(Error::Refused(format!(
        "the children of {mother} include tasks that wait for the owner ({}), and an agent does not pass those on with --children-to; nothing was closed or moved; move each first with `kioku move {} --to {place} --reason <why> --ok \"<what the owner said>\"`, or let the owner close {mother}",
        names.join(", "),
        first.id
    )))
}

fn held_children(caller: &str, children: &[Live]) -> Option<Error> {
    let held: Vec<String> = children
        .iter()
        .filter(|child| child.state != "open")
        .filter_map(|child| {
            let holder = child.holder.as_deref().filter(|holder| *holder != caller)?;
            Some(format!("{} is held by {}", child.id, escape_line(holder)))
        })
        .collect();
    (!held.is_empty()).then(|| {
        Error::Refused(format!(
            "children are held by other agents ({}); nothing was closed; ask them to finish, or use --children-to <task> to pass the children on",
            held.join(", ")
        ))
    })
}

/// What stops a task from being closed by `caller` before anything is read about its children: it is closed already,
/// it waits for the owner and the phrase does not apply, another agent holds it, or it is an area with live tasks.
fn check_closable(
    conn: &Connection,
    caller: &str,
    row: &TaskRow,
    close: &CloseTask<'_>,
) -> Result<()> {
    if row.state == "closed" {
        return Err(task::closed(row));
    }
    task_owner::check_applies(row, close.ok)?;
    if let Some(holder) = row
        .holder
        .as_deref()
        .filter(|holder| *holder != caller && !row.for_owner)
    {
        return Err(task::held_by(&row.id, holder));
    }
    if row.area {
        crate::task_area::check_close(conn, row)?;
    }
    Ok(())
}

impl Store {
    /// Closes a task for `caller`. The one who holds it closes it; one nobody holds is closed by anyone who may
    /// write in its drawer, in their name.
    ///
    /// # Errors
    /// Returns an error when the text or the proof is not allowed, the task is closed or held by another agent, or
    /// it has live children and the way they go was not said or cannot be done.
    pub fn close_task(
        &mut self,
        caller: &str,
        token: &str,
        close: &CloseTask<'_>,
    ) -> Result<Closed> {
        crate::task::check_text("reason (--reason)", close.reason, MAX_REASON_BYTES)?;
        let home = self.home.clone();
        let (tx, info) = task::begin(self, caller, "close")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        check_closable(&tx, caller, &row, close)?;
        let proof = close
            .proof
            .map(|raw| task_proof::classify(&tx, &info, raw, close.dir))
            .transpose()?;
        task_owner_close::gate(&tx, &info, &row, close, proof.as_deref())?;
        crate::repo_commit::check_close(&tx, &home, &row, close.result, proof.as_deref())?;
        let together =
            crate::task_close_plan::plan(&tx, &info, &row, close, (&home, proof.as_deref()))?;
        let children = live_below(&tx, &row.id, close.children == Children::CloseAll)?;
        let mut done = Closed {
            id: row.id.clone(),
            result: close.result.to_owned(),
            closed: Vec::new(),
            moved: Vec::new(),
            moved_to: None,
            also: Vec::new(),
            phrase: None,
            seen: together.seen.clone(),
        };
        let mut reason = close.reason.to_owned();
        let mut moved_to = None;
        match close.children {
            Children::Unsaid if !children.is_empty() => {
                return Err(refuse_children(&row, &children));
            }
            Children::Unsaid => {}
            Children::CloseAll => {
                if let Some(refusal) = held_children(caller, &children) {
                    return Err(refusal);
                }
                let why = format!("closed with its parent {}: {}", row.id, close.reason);
                for child in &children {
                    Step {
                        result: Some("abandoned"),
                        reason: Some(&why),
                        ..Step::new(&child.id, caller, "close")
                    }
                    .write(&tx)?;
                }
                if !children.is_empty() {
                    reason = format!(
                        "{} (closed children: {})",
                        close.reason,
                        ids(&children).join(", ")
                    );
                }
                done.closed = ids(&children);
            }
            Children::MoveTo(place) => {
                let target = task::find(&tx, &info, place).map_err(|_| {
                    Error::Refused(format!(
                        "there is no task '{}' to pass the children to; check --children-to <task> with `kioku list`",
                        escape_line(place)
                    ))
                })?;
                check_place(&tx, &row, &target)?;
                if let Some(refusal) = owner_children(&info, &children, &row.id, &target.id) {
                    return Err(refusal);
                }
                done.moved = ids(&children);
                moved_to = Some(target.id);
            }
        }
        done.phrase = close
            .ok
            .map(|text| task_owner::keep(&tx, caller, &row, text, false))
            .transpose()?;
        let proof = done
            .phrase
            .map(|number| format!("memory #{number}"))
            .or(proof);
        Step {
            result: Some(close.result),
            reason: Some(&reason),
            proof: proof.as_deref(),
            children_to: moved_to.as_deref().filter(|_| !children.is_empty()),
            ..Step::new(&row.id, caller, "close")
        }
        .write(&tx)?;
        done.moved_to = moved_to.filter(|_| !children.is_empty());
        done.also =
            together.close_together(&tx, caller, &row.id, close.reason, proof.as_deref())?;
        tx.commit()?;
        Ok(done)
    }
}
