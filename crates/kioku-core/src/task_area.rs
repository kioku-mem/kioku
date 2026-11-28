//! Areas: a topic of a drawer, a task at the first level with its short name that nobody holds or takes, and from which
//! the tasks and the memories of the topic hang. This module opens one and holds the refusals that the commands about
//! tasks share when the task is an area or is about to become one. The database keeps the same rules for whoever
//! writes to it by hand.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::memory::{self, DrawerChoice};
use crate::render::escape_line;
use crate::task::{self, MAX_TITLE_BYTES, MAX_WHY_BYTES, TaskRow};
use crate::task_edit::{Changed, EditTask, NameChange};
use crate::task_open::{Opened, free_id};
use crate::task_order_rules::check_work;
use crate::{chain, task_door};
use rusqlite::{Connection, OptionalExtension};

/// The most live tasks that the refusal to close an area names.
const NAMED: usize = 3;

/// An area to open.
#[derive(Clone, Copy, Debug)]
pub struct NewArea<'a> {
    /// Where it goes.
    pub drawer: DrawerChoice<'a>,
    /// Why the topic is worth an area.
    pub why: &'a str,
    /// Its title.
    pub title: &'a str,
    /// Its short name, which no other live area of the drawer has.
    pub name: &'a str,
    /// Its description, when it has one.
    pub description: Option<&'a str>,
    /// Whether tasks that are alike are no reason to stop; the same task always is.
    pub allow_alike: bool,
}

/// The live area of the drawer that has this name, whatever the capitals, when there is one; `except` is left out.
pub(crate) fn same_name(
    conn: &Connection,
    drawer: &str,
    name: &str,
    except: Option<&str>,
) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM task WHERE area = 1 AND state <> 'closed' AND drawer = ?1 AND lower(name) = lower(?2) \
             AND id IS NOT ?3 ORDER BY id LIMIT 1",
            (drawer, name, except),
            |row| row.get(0),
        )
        .optional()?)
}

/// The refusal for a name that another live area of the drawer has.
pub(crate) fn name_taken(name: &str, other: &str) -> Error {
    Error::Refused(format!(
        "an area called '{}' already lives in this drawer: {other}; choose another name",
        escape_line(name)
    ))
}

/// The refusal for moving an area under a task.
pub(crate) fn not_moved(row: &TaskRow) -> Error {
    Error::Refused(format!(
        "task {id} is an area, and an area stays at the first level: it is not moved under any task, not even under another area; put the tasks of its topic in it with `kioku move <task> --to {id}`",
        id = row.id
    ))
}

fn in_an_order(conn: &Connection, id: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM task_after WHERE task = ?1 OR earlier = ?1)",
        [id],
        |found| found.get(0),
    )?)
}

/// What an edit says about the mark, after checking that the task may be an area or, when it is one, that the edit keeps
/// what an area needs. `next` is the title and the short name the task has after the edit.
pub(crate) fn check_edit(
    conn: &Connection,
    row: &TaskRow,
    edit: &EditTask<'_>,
    next: (&str, Option<&str>),
) -> Result<Option<Changed>> {
    if row.area {
        if edit.area {
            return Err(Error::Refused(format!(
                "task {} is already an area; edit it without --area",
                row.id
            )));
        }
        check_kept(conn, row, edit)?;
        return Ok(None);
    }
    if !edit.area {
        return Ok(None);
    }
    check_work(row, "an idea is not made an area")?;
    if row.debt {
        return Err(Error::Refused(format!(
            "task {} is a debt, and a debt is not made an area",
            row.id
        )));
    }
    if row.done_when.is_some() || edit.done_when.is_some() {
        return Err(Error::Refused(format!(
            "task {} says when it is done (done-when), so it is a step, and a step is not made an area",
            row.id
        )));
    }
    if in_an_order(conn, &row.id)? {
        return Err(Error::Refused(format!(
            "task {id} goes after another task or another waits for it, and a task in an order is not made an area; take the order away first with `kioku edit <task> --drop-after <earlier> --reason <why>`",
            id = row.id
        )));
    }
    let Some(name) = next.1 else {
        return Err(Error::Usage(
            "an area needs its short name, and the task has none: give it with --name <name>"
                .to_owned(),
        ));
    };
    if let Some(other) = same_name(conn, &row.drawer, name, Some(&row.id))? {
        return Err(name_taken(name, &other));
    }
    if row.parent.is_some() {
        let twin = task_door::twin(conn, &row.drawer, None, next.0, row.idea, Some(&row.id))?;
        if let Some(twin) = twin {
            return Err(Error::Refused(format!(
                "the same task is already alive at the first level: {twin}; take it with `kioku take {twin}` or choose another title"
            )));
        }
    }
    Ok(Some(Changed {
        field: "area",
        before: Some("no".to_owned()),
        after: Some("yes".to_owned()),
    }))
}

/// What an edit of an area may not do: carry a done-when, take the name away or take the name of another live area.
fn check_kept(conn: &Connection, row: &TaskRow, edit: &EditTask<'_>) -> Result<()> {
    if edit.done_when.is_some() {
        return Err(Error::Refused(format!(
            "task {} is an area, and an area has no done-when: that is for the steps of a work",
            row.id
        )));
    }
    match edit.name {
        NameChange::Clear => Err(Error::Refused(format!(
            "task {} is an area, and an area needs its short name; change it with --name <name>",
            row.id
        ))),
        NameChange::Set(name) if row.name.as_deref() != Some(name) => {
            match same_name(conn, &row.drawer, name, Some(&row.id))? {
                Some(other) => Err(name_taken(name, &other)),
                None => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

/// Refuses to close an area while a task hangs from it that is not closed, at any level: an area lives while its topic
/// does, whatever is said about the children.
pub(crate) fn check_close(conn: &Connection, row: &TaskRow) -> Result<()> {
    let mut statement = conn.prepare(
        "WITH RECURSIVE below (id) AS ( \
             SELECT id FROM task WHERE parent = ?1 AND state <> 'closed' \
             UNION SELECT t.id FROM task AS t JOIN below AS b ON t.parent = b.id WHERE t.state <> 'closed') \
         SELECT t.id, t.title FROM below AS b JOIN task AS t ON t.id = b.id ORDER BY t.id",
    )?;
    let live = statement
        .query_map([&row.id], |found| {
            Ok((found.get::<_, String>(0)?, found.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if live.is_empty() {
        return Ok(());
    }
    let named: Vec<String> = live
        .iter()
        .take(NAMED)
        .map(|(id, title)| format!("{id} ({})", escape_line(title)))
        .collect();
    let more = live.len().saturating_sub(NAMED);
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    Err(Error::Refused(format!(
        "task {id} is an area and has live tasks hanging from it: {names}{tail}; an area lives while its topic does, so close or move those first, one by one: --close-children and --children-to do not apply to an area",
        id = row.id,
        names = named.join(", ")
    )))
}

impl Store {
    /// Opens an area for `caller`: open, at the first level, with nobody holding it, with its short name, in the drawer
    /// asked for.
    ///
    /// # Errors
    /// Returns an error when the caller may not open, the text is not allowed, the drawer is not usable, another live
    /// area of the drawer has the name, or the door refuses the title because the same task or alike ones are alive.
    pub fn open_area(&mut self, caller: &str, new: &NewArea<'_>) -> Result<Opened> {
        task::check_text("title", new.title, MAX_TITLE_BYTES)?;
        task::check_text("reason (--why)", new.why, MAX_WHY_BYTES)?;
        task::check_name(new.name)?;
        if let Some(description) = new.description {
            task::check_description(description)?;
        }
        let (tx, info) = task::begin(self, caller, "open")?;
        let drawer = memory::choose_drawer(&tx, new.drawer)?;
        let class = chain::class_of(&tx, &drawer)?;
        memory::check_may_write(&info, &drawer, &class)?;
        if let Some(other) = same_name(&tx, &drawer, new.name, None)? {
            return Err(name_taken(new.name, &other));
        }
        task_door::check(&tx, &drawer, None, new.title, new.allow_alike)?;
        let id = free_id(&tx, &drawer)?;
        tx.execute(
            "INSERT INTO task (id, drawer, title, why, created_by, name, description, area) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
            (
                &id,
                &drawer,
                new.title,
                new.why,
                caller,
                new.name,
                new.description,
            ),
        )?;
        tx.commit()?;
        Ok(Opened {
            id,
            drawer,
            parent: None,
            debt: false,
            idea: false,
            area: true,
            after: Vec::new(),
        })
    }
}
