//! The door of saving a memory, into a task or loose: a current memory of the drawer that is alike to what is saved stops
//! the save, shows that memory whole with the command that corrects it, and gives the ticket that saves anyway. Nothing is
//! written when it stops.

use crate::common_memories::reached;
use crate::error::{Error, Result};
use crate::language;
use crate::save_stop::{self, SHOWN};
use crate::save_ticket::ticket;
use crate::stems;
use crate::task_words::Likeness;
use rusqlite::Connection;
use std::cmp::Ordering;

/// What is saved and where, as the door needs it.
pub(crate) struct Draft<'a> {
    /// The agent that saves.
    pub caller: &'a str,
    /// The drawer of the memory.
    pub drawer: &'a str,
    /// The task the memory goes into, or `None` for a loose memory.
    pub task: Option<&'a str>,
    /// The title.
    pub title: &'a str,
    /// The body, already read.
    pub body: &'a str,
}

/// The common area a memory comes from and the drawer the area lives in.
pub(crate) struct Common {
    pub(crate) area: String,
    pub(crate) drawer: String,
}

/// A current memory that the door reads: one of the drawer, or one of a common area.
struct Source {
    id: i64,
    owner: String,
    day: String,
    title: String,
    body: String,
    task: Option<String>,
    common: Option<Common>,
}

/// A current memory that is alike to what is saved.
pub(crate) struct Alike {
    pub(crate) common: Option<Common>,
    pub(crate) id: i64,
    pub(crate) owner: String,
    pub(crate) day: String,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) task: Option<String>,
    likeness: Likeness,
    pub(crate) of_the_task: bool,
    /// For a correction shown in place of an alike memory of another agent: that memory, its owner and who corrected it.
    pub(crate) in_place_of: Option<(i64, String, String)>,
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

/// The current memories of the drawer, and then the current memories of the areas that are common to it, that the
/// caller may see: the door treats them all as the rest of the drawer.
fn sources(conn: &Connection, draft: &Draft<'_>) -> Result<Vec<Source>> {
    let mut statement = conn.prepare(
        "SELECT id, owner, substr(created_at, 1, 10), title, body, task FROM memory \
         WHERE drawer = ?1 AND state = 'current' ORDER BY id",
    )?;
    let mut found = statement
        .query_map([draft.drawer], |row| {
            Ok(Source {
                id: row.get(0)?,
                owner: row.get(1)?,
                day: row.get(2)?,
                title: row.get(3)?,
                body: row.get(4)?,
                task: row.get(5)?,
                common: None,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut common = conn.prepare(&format!(
        "{} SELECT m.id, m.owner, substr(m.created_at, 1, 10), m.title, m.body, m.task, r.area, r.drawer \
         FROM memory AS m JOIN reached AS r ON r.id = m.task \
         WHERE m.state = 'current' AND m.drawer = r.drawer ORDER BY m.id",
        reached()
    ))?;
    let from_common = common
        .query_map(
            &[
                (":drawer", &draft.drawer as &dyn rusqlite::ToSql),
                (":caller", &draft.caller),
            ],
            |row| {
                Ok(Source {
                    id: row.get(0)?,
                    owner: row.get(1)?,
                    day: row.get(2)?,
                    title: row.get(3)?,
                    body: row.get(4)?,
                    task: row.get(5)?,
                    common: Some(Common {
                        area: row.get(6)?,
                        drawer: row.get(7)?,
                    }),
                })
            },
        )?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    found.extend(from_common);
    Ok(found)
}

fn alike_memories(conn: &Connection, draft: &Draft<'_>) -> Result<Vec<Alike>> {
    let language = language::current(conn)?;
    let mine = stems::words(&format!("{}\n{}", draft.title, draft.body), language);
    if mine.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for source in sources(conn, draft)? {
        let theirs = stems::words(&format!("{}\n{}", source.title, source.body), language);
        let Some(likeness) = crate::task_words::compare(&mine, &theirs) else {
            continue;
        };
        let of_the_task = draft.task.is_some() && source.task.as_deref() == draft.task;
        let stops = if of_the_task {
            likeness.reaches_task_floor()
        } else {
            likeness.reaches_drawer_floor()
        };
        if stops {
            found.push(Alike {
                common: source.common,
                id: source.id,
                owner: source.owner,
                day: source.day,
                title: source.title,
                body: source.body,
                task: source.task,
                likeness,
                of_the_task,
                in_place_of: None,
            });
        }
    }
    found.sort_by(closer);
    Ok(found)
}

/// The alike memories with each one that another agent corrected replaced by its corrections that the caller sees, in
/// its place; a memory that comes twice is kept the first time.
fn corrected_in_place(
    conn: &Connection,
    draft: &Draft<'_>,
    found: Vec<Alike>,
) -> Result<Vec<Alike>> {
    let agent = crate::agent::load(conn, draft.caller)?
        .ok_or_else(|| Error::UnknownAgent(draft.caller.escape_debug().to_string()))?;
    let mut kept: Vec<Alike> = Vec::new();
    for alike in found {
        let corrections = crate::corrected::of_memory(conn, &agent, alike.id, &alike.owner)?;
        let mut shown = Vec::new();
        for correction in &corrections {
            let row = crate::chain::find_any(conn, correction.id)?;
            let day: String = conn.query_row(
                "SELECT substr(created_at, 1, 10) FROM memory WHERE id = ?1",
                [row.id],
                |found| found.get(0),
            )?;
            shown.push(Alike {
                common: None,
                id: row.id,
                owner: row.owner,
                day,
                title: row.title,
                body: row.body,
                task: row.task,
                likeness: alike.likeness,
                of_the_task: alike.of_the_task,
                in_place_of: Some((alike.id, alike.owner.clone(), correction.agent.clone())),
            });
        }
        if corrections.is_empty() {
            shown.push(alike);
        }
        for one in shown {
            if !kept.iter().any(|other| other.id == one.id) {
                kept.push(one);
            }
        }
    }
    Ok(kept)
}

/// Lets the memory through or stops it. With a ticket, the save goes on only when the same save stops now and its ticket is
/// that one.
///
/// # Errors
/// Returns `Asked` with the alike memories and the ticket when a current memory of the drawer is alike and no ticket was
/// given; `Usage` when a ticket was given and the save would not stop or its ticket is another; and a refusal when the
/// language of the house is a word this program does not know.
pub(crate) fn check(conn: &Connection, draft: &Draft<'_>, given: Option<&str>) -> Result<()> {
    let found = corrected_in_place(conn, draft, alike_memories(conn, draft)?)?;
    let shown = found.get(..SHOWN).unwrap_or(&found);
    let numbers: Vec<i64> = shown.iter().map(|alike| alike.id).collect();
    let fields = [
        draft.drawer,
        draft.task.unwrap_or_default(),
        draft.title,
        draft.body,
    ];
    let wanted = ticket(&fields, &numbers);
    match (given, found.is_empty()) {
        (None, true) => Ok(()),
        (None, false) => Err(Error::Asked(save_stop::answer(draft, &found, &wanted))),
        (Some(_), true) => Err(Error::Usage(
            "--new <ticket> only works after this save stopped for alike memories, and it would not stop now: leave out --new (the ticket comes from the stop)".to_owned(),
        )),
        (Some(ticket), false) if ticket == wanted => Ok(()),
        (Some(_), false) => Err(Error::Usage(
            "this is not the ticket of this save: the ticket comes from the stop, and it changes with the title, the text, the drawer, the task and the memories shown; run the command without --new to see the stop and its ticket".to_owned(),
        )),
    }
}
