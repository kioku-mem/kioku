//! The door of saving a memory into a task: a current memory of the drawer that is alike to what is saved stops the
//! save, asks whether it corrects that memory and shows the ways forward. Nothing is written when it stops.

use crate::error::{Error, Result};
use crate::language;
use crate::render::escape_line;
use crate::stems;
use crate::task_words::Likeness;
use rusqlite::Connection;
use std::cmp::Ordering;

/// The most memories the answer shows.
const SHOWN: usize = 3;

/// What is saved and where, as the door needs it.
pub(crate) struct Draft<'a> {
    /// The agent that saves.
    pub caller: &'a str,
    /// The drawer of the task.
    pub drawer: &'a str,
    /// The task the memory goes into.
    pub task: &'a str,
    /// The title.
    pub title: &'a str,
    /// The body, already read.
    pub body: &'a str,
}

struct Alike {
    id: i64,
    owner: String,
    day: String,
    title: String,
    task: Option<String>,
    likeness: Likeness,
    of_the_task: bool,
}

/// How the closest come first: the bigger part of the shorter text, then the ones of the task, then the newest.
fn closer(one: &Alike, other: &Alike) -> Ordering {
    let mine = one.likeness.shared.saturating_mul(other.likeness.shortest);
    let theirs = other.likeness.shared.saturating_mul(one.likeness.shortest);
    theirs
        .cmp(&mine)
        .then_with(|| other.of_the_task.cmp(&one.of_the_task))
        .then_with(|| other.id.cmp(&one.id))
}

fn alike_memories(conn: &Connection, draft: &Draft<'_>) -> Result<Vec<Alike>> {
    let language = language::current(conn)?;
    let mine = stems::words(&format!("{}\n{}", draft.title, draft.body), language);
    if mine.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = conn.prepare(
        "SELECT id, owner, substr(created_at, 1, 10), title, body, task FROM memory \
         WHERE drawer = ?1 AND state = 'current' ORDER BY id",
    )?;
    let rows = statement
        .query_map([draft.drawer], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut found = Vec::new();
    for (id, owner, day, title, body, task) in rows {
        let theirs = stems::words(&format!("{title}\n{body}"), language);
        let Some(likeness) = crate::task_words::compare(&mine, &theirs) else {
            continue;
        };
        let of_the_task = task.as_deref() == Some(draft.task);
        let stops = if of_the_task {
            likeness.reaches_task_floor()
        } else {
            likeness.reaches_drawer_floor()
        };
        if stops {
            found.push(Alike {
                id,
                owner,
                day,
                title,
                task,
                likeness,
                of_the_task,
            });
        }
    }
    found.sort_by(closer);
    Ok(found)
}

fn memory_line(alike: &Alike, caller: &str) -> String {
    let whose = if alike.owner == caller {
        "yours"
    } else {
        alike.owner.as_str()
    };
    let place = match (&alike.task, alike.of_the_task) {
        (_, true) => String::new(),
        (Some(other), false) => format!(" | in {}", escape_line(other)),
        (None, false) => " | loose in the drawer".to_owned(),
    };
    format!(
        "  does it correct #{}? | {whose} | {} | {}{place}",
        alike.id,
        alike.day,
        escape_line(&alike.title)
    )
}

/// The number to write in a way forward: the number of the memory when it is the only one, a placeholder when not.
fn number_of(numbers: &[i64]) -> String {
    match numbers {
        [one] => one.to_string(),
        _ => "<number>".to_owned(),
    }
}

/// The way forward for the memories of other agents: replace one, which copies it, and tell its owner.
fn others_line(others: &[&Alike], task: &str) -> String {
    let mut names: Vec<&str> = Vec::new();
    for alike in others {
        if !names.contains(&alike.owner.as_str()) {
            names.push(alike.owner.as_str());
        }
    }
    let numbers: Vec<i64> = others.iter().map(|alike| alike.id).collect();
    format!(
        "if it corrects one of {}: kioku supersede {} --reason <why> -- <title> <text> (copies theirs and replaces your copy; theirs is not touched), then tell them with `kioku note {task} <text>`",
        names.join(", "),
        number_of(&numbers)
    )
}

fn answer(draft: &Draft<'_>, found: &[Alike]) -> String {
    let task = escape_line(draft.task);
    let shown = found.get(..SHOWN).unwrap_or(found);
    let mut lines = vec![format!(
        "stopped before saving in {task} | these current memories look alike"
    )];
    lines.extend(shown.iter().map(|alike| memory_line(alike, draft.caller)));
    let more = found.len().saturating_sub(shown.len());
    if more > 0 {
        lines.push(format!(
            "  ... and {more} more look alike (see the task with `kioku show {task}`)"
        ));
    }
    let (yours, others): (Vec<&Alike>, Vec<&Alike>) =
        shown.iter().partition(|alike| alike.owner == draft.caller);
    if !yours.is_empty() {
        let numbers: Vec<i64> = yours.iter().map(|alike| alike.id).collect();
        lines.push(format!(
            "if it corrects one of yours: kioku supersede {} --reason <why> -- <title> <text>",
            number_of(&numbers)
        ));
    }
    if !others.is_empty() {
        lines.push(others_line(&others, &task));
    }
    lines.push("if it corrects none, repeat the command with --new".to_owned());
    lines.join("\n")
}

/// Lets the memory through or stops it.
///
/// # Errors
/// Returns `Stopped` with the question and the ways forward when a current memory of the drawer is alike, and a
/// refusal when the language of the house is a word this program does not know.
pub(crate) fn check(conn: &Connection, draft: &Draft<'_>) -> Result<()> {
    let found = alike_memories(conn, draft)?;
    if found.is_empty() {
        return Ok(());
    }
    Err(Error::Stopped(answer(draft, &found)))
}
