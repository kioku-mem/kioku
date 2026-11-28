//! The door that a task passes to be opened: the same task is not opened twice, and tasks that are alike stop the
//! opening so that the agent can take one of them, hang the new one under one, or open it anyway.

use crate::error::{Error, Result};
use crate::language;
use crate::render_task::task_line;
use crate::stems;
use crate::task_line;
use crate::task_words::Likeness;
use rusqlite::Connection;
use std::cmp::Ordering;

/// The most alike tasks that a refusal shows.
const SHOWN: usize = 5;

struct Candidate {
    id: String,
    same: bool,
    likeness: Option<Likeness>,
}

fn closer(one: &Candidate, other: &Candidate) -> Ordering {
    match (one.likeness, other.likeness) {
        (Some(a), Some(b)) if a.closer_than(b) => Ordering::Less,
        (Some(a), Some(b)) if b.closer_than(a) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

/// The live tasks of the drawer that are the same as the new one or alike to it, the same ones first and then the
/// closest. The parent of the new task is left out. A task is the same only when it is in the same place of the
/// tree: it has the same parent, or one of the two has none. Only tasks with the same idea mark are compared: a
/// task of work, an idea and the parent of the ideas each keep their own company. The task `except` and the tasks
/// that hang from it are left out: they are the task that is being edited and its children.
fn candidates(
    conn: &Connection,
    drawer: &str,
    parent: Option<&str>,
    title: &str,
    idea: i64,
    except: Option<&str>,
) -> Result<Vec<Candidate>> {
    let language = language::current(conn)?;
    let mine = stems::words(title, language);
    let mut statement = conn.prepare(
        "SELECT id, parent, title FROM task WHERE drawer = ?1 AND state <> 'closed' AND idea = ?2 ORDER BY id",
    )?;
    let rows = statement
        .query_map((drawer, idea), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut found = Vec::new();
    for (id, other_parent, other_title) in rows {
        if Some(id.as_str()) == parent
            || Some(id.as_str()) == except
            || (except.is_some() && other_parent.as_deref() == except)
        {
            continue;
        }
        let placed =
            parent.is_none() || other_parent.is_none() || other_parent.as_deref() == parent;
        let theirs = stems::words(&other_title, language);
        let same = placed && stems::same_words(&mine, &theirs, title, &other_title);
        let likeness = crate::task_words::compare(&mine, &theirs);
        if same || likeness.is_some_and(Likeness::alike) {
            found.push(Candidate { id, same, likeness });
        }
    }
    found.sort_by(|a, b| {
        b.same
            .cmp(&a.same)
            .then_with(|| closer(a, b))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(found)
}

fn lines(conn: &Connection, shown: &[&Candidate]) -> Result<String> {
    let mut text = String::new();
    for candidate in shown {
        if let Some(line) = task_line::line_of(conn, &candidate.id)? {
            let mark = candidate.same.then_some("the same");
            text.push('\n');
            text.push_str(&task_line(&line, mark, false));
        }
    }
    Ok(text)
}

/// The live task of the drawer with the idea mark `idea` that is the same as `title` in the same place of the
/// tree, when there is one. The task `except` and its children do not count.
///
/// # Errors
/// Returns an error when the tasks cannot be read.
pub(crate) fn twin(
    conn: &Connection,
    drawer: &str,
    parent: Option<&str>,
    title: &str,
    idea: i64,
    except: Option<&str>,
) -> Result<Option<String>> {
    Ok(candidates(conn, drawer, parent, title, idea, except)?
        .into_iter()
        .find(|candidate| candidate.same)
        .map(|candidate| candidate.id))
}

/// Lets the new task through or refuses it. `allow_alike` is the agent saying that alike tasks are not a reason
/// to stop; the same task stops it all the same.
///
/// # Errors
/// Returns a refusal that lists the tasks in the way and the ways forward.
pub(crate) fn check(
    conn: &Connection,
    drawer: &str,
    parent: Option<&str>,
    title: &str,
    allow_alike: bool,
) -> Result<()> {
    let found = candidates(conn, drawer, parent, title, 0, None)?;
    let Some(first) = found.first() else {
        return Ok(());
    };
    if first.same {
        let shown: Vec<&Candidate> = found
            .iter()
            .filter(|c| c.same || !allow_alike)
            .take(SHOWN)
            .collect();
        return Err(Error::Refused(format!(
            "the same task is already alive: {id}; take it with `kioku take {id}`, or hang this one under another task with --parent <task>{lines}",
            id = first.id,
            lines = lines(conn, &shown)?
        )));
    }
    if allow_alike {
        return Ok(());
    }
    let shown: Vec<&Candidate> = found.iter().take(SHOWN).collect();
    let more = found.len().saturating_sub(shown.len());
    let tail = if more > 0 {
        format!("\n{more} more alike")
    } else {
        String::new()
    };
    Err(Error::Refused(format!(
        "alike tasks are alive in drawer {drawer}; take one with `kioku take {id}`, hang this one under one of them with --parent <task>, or open it anyway with --new{lines}{tail}",
        id = first.id,
        lines = lines(conn, &shown)?
    )))
}
