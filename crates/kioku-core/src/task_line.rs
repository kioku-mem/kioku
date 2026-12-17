//! One task as a line of a list: what is needed to tell it apart and to see where it stands.

use crate::error::Result;
use crate::task_took::took_form;
use rusqlite::{Connection, OptionalExtension};

/// How many bytes of a note are read for a line; a line is shorter than that anyway.
const NOTE_BYTES: i64 = 800;

/// A task as a line of a list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskLine {
    /// The id of the task.
    pub id: String,
    /// The id of its drawer.
    pub drawer: String,
    /// Its title, as written.
    pub title: String,
    /// `open`, `active`, `parked` or `closed`.
    pub state: String,
    /// `done` or `abandoned` for a closed task.
    pub result: Option<String>,
    /// The agent that holds it, or that closed it.
    pub holder: Option<String>,
    /// Whether it is a debt.
    pub debt: bool,
    /// Why it was closed.
    pub close_reason: Option<String>,
    /// Its newest note, as `(author, text)`.
    pub note: Option<(String, String)>,
    /// Its short name, when it has one.
    pub name: Option<String>,
    /// Whether it waits for the owner of the house.
    pub for_owner: bool,
    /// Whether it is parked by a take and nobody wrote a note on it: it has no note that says where it was left.
    pub by_take: bool,
    /// The id of its parent, when it has one.
    pub parent: Option<String>,
}

/// The newest note of a task the way a line tells it: a note, or a parking note that came after the task was taken last.
const NEWEST: &str = "SELECT n2.text FROM task_note AS n2 WHERE n2.task = t.id AND (n2.parking = 0 OR n2.id > t.note_floor) \
     ORDER BY n2.id DESC LIMIT 1";

/// The column `column` of the newest note that a person wrote, as a subquery of a line. A note that a take wrote
/// does not count. When the newest note of the line is such a one, the note comes from any time: the newest that a
/// person wrote, a note or a parking note, even from before the task was taken last.
fn written(column: &str) -> String {
    format!(
        "(SELECT {column} FROM task_note AS n WHERE n.task = t.id AND NOT {} \
         AND (n.parking = 0 OR n.id > t.note_floor OR {}) ORDER BY n.id DESC LIMIT 1)",
        took_form("n.text"),
        took_form(&format!("({NEWEST})"))
    )
}

/// The columns that `line_from_row` reads, from a `task` table called `t`: the one before the last says whether a
/// take parked the task in its last parking, which is what a parked task without a note says, and the last is its
/// parent.
fn line_columns() -> String {
    format!(
        "t.id, t.drawer, t.title, t.state, t.result, t.holder, t.debt, t.close_reason, {}, {}, t.name, t.for_owner, \
         EXISTS (SELECT 1 FROM task_note AS n WHERE n.task = t.id AND n.parking = 1 AND n.id > t.note_floor AND {}), \
         t.parent",
        written("n.author"),
        written(&format!("substr(n.text, 1, {NOTE_BYTES})")),
        took_form("n.text")
    )
}

/// The text of a query that reads lines, with the size of a note in place.
pub(crate) fn select_lines(rest: &str) -> String {
    format!("SELECT {} FROM task AS t {rest}", line_columns())
}

/// Reads a line from the columns of `line_columns`.
pub(crate) fn line_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskLine> {
    let author: Option<String> = row.get(8)?;
    let text: Option<String> = row.get(9)?;
    let state: String = row.get(3)?;
    let note = author.zip(text);
    let parked_by_take: bool = row.get(12)?;
    Ok(TaskLine {
        id: row.get(0)?,
        drawer: row.get(1)?,
        title: row.get(2)?,
        by_take: parked_by_take && state == "parked" && note.is_none(),
        state,
        result: row.get(4)?,
        holder: row.get(5)?,
        debt: row.get(6)?,
        close_reason: row.get(7)?,
        note,
        name: row.get(10)?,
        for_owner: row.get(11)?,
        parent: row.get(13)?,
    })
}

/// The line of one task.
pub(crate) fn line_of(conn: &Connection, id: &str) -> Result<Option<TaskLine>> {
    Ok(conn
        .query_row(&select_lines("WHERE t.id = ?1"), [id], line_from_row)
        .optional()?)
}
