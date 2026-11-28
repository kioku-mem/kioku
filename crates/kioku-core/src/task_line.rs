//! One task as a line of a list: what is needed to tell it apart and to see where it stands.

use crate::error::Result;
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
}

/// The columns that `line_from_row` reads, from a `task` table called `t`.
pub(crate) const LINE_COLUMNS: &str = "t.id, t.drawer, t.title, t.state, t.result, t.holder, t.debt, t.close_reason, \
     (SELECT n.author FROM task_note AS n WHERE n.task = t.id AND (n.parking = 0 OR n.id > t.note_floor) ORDER BY n.id DESC LIMIT 1), \
     (SELECT substr(n.text, 1, ?NOTE) FROM task_note AS n WHERE n.task = t.id AND (n.parking = 0 OR n.id > t.note_floor) ORDER BY n.id DESC LIMIT 1), \
     t.name, t.for_owner";

/// The text of a query that reads lines, with the size of a note in place.
pub(crate) fn select_lines(rest: &str) -> String {
    format!(
        "SELECT {} FROM task AS t {rest}",
        LINE_COLUMNS.replace("?NOTE", &NOTE_BYTES.to_string())
    )
}

/// Reads a line from the columns of `LINE_COLUMNS`.
pub(crate) fn line_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskLine> {
    let author: Option<String> = row.get(8)?;
    let text: Option<String> = row.get(9)?;
    Ok(TaskLine {
        id: row.get(0)?,
        drawer: row.get(1)?,
        title: row.get(2)?,
        state: row.get(3)?,
        result: row.get(4)?,
        holder: row.get(5)?,
        debt: row.get(6)?,
        close_reason: row.get(7)?,
        note: author.zip(text),
        name: row.get(10)?,
        for_owner: row.get(11)?,
    })
}

/// The line of one task.
pub(crate) fn line_of(conn: &Connection, id: &str) -> Result<Option<TaskLine>> {
    Ok(conn
        .query_row(&select_lines("WHERE t.id = ?1"), [id], line_from_row)
        .optional()?)
}
