//! Writing the items of a package: its tasks, its memories and its jots, each with a number or an id of this house.

use crate::error::Result;
use crate::sync::checks::signer;
use crate::sync::drawers;
use crate::sync::fields::{Fields, bad_line};
use crate::sync::insert::named;
use crate::sync::package::Line;
use crate::sync::part::Part;
use crate::sync::read::ADOPTED;
use crate::sync::row::{self, RowKind};
use crate::task_open;
use rusqlite::{Connection, OptionalExtension};
use std::collections::{BTreeMap, BTreeSet};

/// The greatest number that a package may ask for: far from the end of the numbers of the database.
const MAX_NUMBER: i64 = 1 << 40;

/// What the rows of a package touched, to put it in order when all of them are written.
#[derive(Default)]
pub(crate) struct Touched {
    /// The number that each new memory and jot takes in this house, by key.
    numbers: BTreeMap<String, i64>,
    /// The memories that are new or were replaced.
    pub(crate) memories: BTreeSet<i64>,
    /// The new memories that nobody replaced and that were put away.
    pub(crate) archived: BTreeSet<i64>,
    /// The parts with a new version.
    pub(crate) parts: BTreeSet<(String, Part)>,
    /// The tasks whose texts or notes are searched.
    pub(crate) tasks: BTreeSet<String>,
    /// The tasks that took another id, each with the one it had.
    pub(crate) renamed: Vec<(String, String)>,
    /// How many memories and jots took another number.
    pub(crate) renumbered: usize,
}

fn exists(conn: &Connection, sql: &str, value: &str) -> Result<bool> {
    Ok(conn
        .prepare_cached(sql)?
        .query_row([value], |row| row.get(0))?)
}

/// The global id for a row: the one it had, or that one and the start of its key when this house uses it for another.
/// The rules that keep a memory and a task as they were written look at its dash, so it has to have one.
fn uid(conn: &Connection, table: &str, line: &Line, fields: &Fields<'_>) -> Result<String> {
    let given = fields.text("uid")?;
    if !given.contains('-') {
        return Err(fields.wrong("uid"));
    }
    let taken = exists(
        conn,
        &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE uid = ?1)"),
        given,
    )?;
    let start: String = line.gid.chars().take(8).collect();
    Ok(if taken {
        format!("{given}-{start}")
    } else {
        given.to_owned()
    })
}

/// Writes the new tasks, with nothing that changes: their versions say it later. A task keeps its id unless this house
/// has another task with it; the ones that keep it go first, so that no new id takes the place of one of them.
pub(crate) fn tasks(conn: &Connection, lines: &[&Line], touched: &mut Touched) -> Result<()> {
    let mut taken = Vec::new();
    for line in lines {
        let extra = Fields::of(&line.extra, line.at)?;
        let id = extra.text("id")?;
        if exists(conn, "SELECT EXISTS (SELECT 1 FROM task WHERE id = ?1)", id)? {
            taken.push((line, id));
        } else {
            task(conn, line, id)?;
        }
    }
    for (line, id) in taken {
        let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
        let free = task_open::free_id(conn, drawer)?;
        task(conn, line, &free)?;
        touched.renamed.push((id.to_owned(), free));
    }
    Ok(())
}

fn task(conn: &Connection, line: &Line, id: &str) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    let tail_is_right = id.rsplit_once('-').is_some_and(|(drawer, tail)| {
        crate::names::check_drawer(drawer).is_ok()
            && tail.len() == 4
            && tail
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    });
    if !tail_is_right {
        return Err(bad_line(
            line.at,
            "the id of the task has not the form of one",
        ));
    }
    conn.prepare_cached(
        "INSERT INTO task (id, uid, drawer, title, why, created_by, created_at, debt, idea) \
         VALUES (?1, ?2, (SELECT id FROM drawer WHERE class = 'home'), '?', '?', ?3, ?4, ?5, ?6)",
    )?
    .execute((
        id,
        uid(conn, "task", line, &core)?,
        signer(conn, &core, "created_by")?,
        core.text("created_at")?,
        core.number("debt")?,
        core.number("idea")?,
    ))?;
    row::add(conn, RowKind::Task, &line.gid, id)
}

/// Gives each new memory or jot its number: the one it had, so that what other texts say of it stays true, or a new one
/// when this house uses it for another.
pub(crate) fn number_rows(
    conn: &Connection,
    table: &str,
    lines: &[&Line],
    touched: &mut Touched,
) -> Result<()> {
    let mut last: i64 = conn.query_row(
        &format!("SELECT coalesce(max(id), 0) FROM {table}"),
        [],
        |row| row.get(0),
    )?;
    let mut given = BTreeSet::new();
    let mut waiting = Vec::new();
    for line in lines {
        let extra = Fields::of(&line.extra, line.at)?;
        let number = extra.number("number")?;
        if !(1..=MAX_NUMBER).contains(&number) {
            return Err(extra.wrong("number"));
        }
        let taken: bool = conn
            .prepare_cached(&format!(
                "SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)"
            ))?
            .query_row([number], |row| row.get(0))?;
        if taken || !given.insert(number) {
            waiting.push(line.gid.clone());
        } else {
            last = last.max(number);
            touched.numbers.insert(line.gid.clone(), number);
        }
    }
    touched.renumbered = touched.renumbered.saturating_add(waiting.len());
    for gid in waiting {
        last = last.saturating_add(1);
        touched.numbers.insert(gid, last);
    }
    Ok(())
}

/// A memory of this house that is the one of the line although it was saved apart: a copy of the same memory by the same
/// agent, or the same text of the same old store.
fn twin(conn: &Connection, core: &Fields<'_>, origin: &str) -> Result<Option<i64>> {
    let sql = if origin.starts_with(ADOPTED) {
        "SELECT id FROM memory WHERE owner = ?1 AND origin = ?2 AND ?3 = ?3 AND ?4 = ?4 LIMIT 1"
    } else {
        "SELECT id FROM memory WHERE (owner = ?1 OR via = 'import') AND origin = ?2 AND title = ?3 AND body = ?4 LIMIT 1"
    };
    Ok(conn
        .prepare_cached(sql)?
        .query_row(
            (
                core.text("owner")?,
                origin,
                core.text("title")?,
                core.text("body")?,
            ),
            |row| row.get(0),
        )
        .optional()?)
}

/// The drawer of a new memory or jot: the one of its task here, or the one that its line says when it has none.
fn drawer_for(conn: &Connection, task: Option<&str>, extra: &Fields<'_>) -> Result<String> {
    let said = drawers::local(conn, extra.text("drawer")?)?;
    task.map_or(Ok(said), |task| {
        Ok(conn
            .prepare_cached("SELECT drawer FROM task WHERE id = ?1")?
            .query_row([task], |row| row.get(0))?)
    })
}

/// Writes a new memory.
pub(crate) fn memory(conn: &Connection, line: &Line, touched: &mut Touched) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    let extra = Fields::of(&line.extra, line.at)?;
    let mut origin = core.maybe("origin")?.map(str::to_owned);
    if let Some(source) = named(conn, line, RowKind::Memory, "adopted")? {
        let owner: String = conn
            .prepare_cached("SELECT owner FROM memory WHERE id = CAST(?1 AS INTEGER)")?
            .query_row([&source], |row| row.get(0))?;
        origin = Some(format!("{ADOPTED}{owner}#{source}"));
    }
    if let Some(text) = origin.as_deref() {
        if let Some(same) = twin(conn, &core, text)? {
            return row::add(conn, RowKind::Memory, &line.gid, &same.to_string());
        }
        // One old record is imported once in a house: another text of it comes without that mark.
        if exists(
            conn,
            "SELECT EXISTS (SELECT 1 FROM memory WHERE origin = ?1 AND via = 'import')",
            text,
        )? {
            origin = None;
        }
    }
    let number = touched.numbers.get(&line.gid).copied().unwrap_or_default();
    let task = named(conn, line, RowKind::Task, "task")?;
    // It is born replaced, and it wakes up when every replacement is known and nothing replaces it.
    conn.prepare_cached(
        "INSERT INTO memory (id, uid, drawer, task, kind, title, body, state, owner, created_at, origin, via, commit_hash) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'superseded', ?8, ?9, ?10, ?11, ?12)",
    )?
    .execute((
        number,
        uid(conn, "memory", line, &extra)?,
        drawer_for(conn, task.as_deref(), &extra)?,
        task,
        core.text("kind")?,
        core.text("title")?,
        core.text("body")?,
        signer(conn, &core, "owner")?,
        core.text("created_at")?,
        origin,
        core.text("via")?,
        core.maybe("commit")?,
    ))?;
    conn.prepare_cached("INSERT INTO memory_fts (rowid, title, body) VALUES (?1, ?2, ?3)")?
        .execute((number, core.text("title")?, core.text("body")?))?;
    touched.memories.insert(number);
    if extra.number("archived")? != 0 {
        touched.archived.insert(number);
    }
    row::add(conn, RowKind::Memory, &line.gid, &number.to_string())
}

/// Writes a new jot.
pub(crate) fn jot(conn: &Connection, line: &Line, touched: &Touched) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    let extra = Fields::of(&line.extra, line.at)?;
    let number = touched.numbers.get(&line.gid).copied().unwrap_or_default();
    let task = named(conn, line, RowKind::Task, "task")?;
    conn.prepare_cached(
        "INSERT INTO jot (id, drawer, author, text, job, created_at, task) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?
    .execute((
        number,
        drawer_for(conn, task.as_deref(), &extra)?,
        core.text("author")?,
        core.text("text")?,
        core.maybe("job")?,
        core.text("created_at")?,
        task,
    ))?;
    conn.prepare_cached("INSERT INTO jot_fts (rowid, text) VALUES (?1, ?2)")?
        .execute((number, core.text("text")?))?;
    row::add(conn, RowKind::Jot, &line.gid, &number.to_string())
}
