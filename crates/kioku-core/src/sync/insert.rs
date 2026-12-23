//! Writing in the house the rows of a package that it does not have. The rules that date and check what is said in a house
//! do not run here, because these rows passed them in the house where they were said; the forms of the columns, the
//! names that have to exist and what cannot be twice are still checked by the database, and `checks` looks at who signs.

use crate::error::{Error, Result};
use crate::sync::checks::{signer, signers};
use crate::sync::fields::{Fields, bad_line};
use crate::sync::insert_items::{Touched, jot, memory};
use crate::sync::key;
use crate::sync::package::Line;
use crate::sync::part::Part;
use crate::sync::read::{PLACE, pair};
use crate::sync::read_log::told;
use crate::sync::row::{self, RowKind, find_local};
use crate::sync::version::{self, Version};
use rusqlite::Connection;

/// The number or id in this house of a row that the line names.
pub(crate) fn named(
    conn: &Connection,
    line: &Line,
    kind: RowKind,
    field: &str,
) -> Result<Option<String>> {
    let Some(gid) = Fields::of(&line.core, line.at)?.maybe(field)? else {
        return Ok(None);
    };
    find_local(conn, kind, gid)?.map(Some).ok_or_else(|| {
        bad_line(
            line.at,
            &format!(
                "it names a {} that neither the package nor this house has",
                kind.as_str()
            ),
        )
    })
}

fn needed(conn: &Connection, line: &Line, kind: RowKind, field: &str) -> Result<String> {
    named(conn, line, kind, field)?
        .ok_or_else(|| bad_line(line.at, &format!("the field {field} is missing or wrong")))
}

/// Adds the row that was just written, under the number the database gave it.
fn list_last(conn: &Connection, line: &Line) -> Result<()> {
    let number = conn.last_insert_rowid().to_string();
    row::add(conn, line.kind, &line.gid, &number)
}

fn step(conn: &Connection, line: &Line) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    conn.prepare_cached(
        "INSERT INTO task_step (task, agent, action, note, result, reason, proof, children_to, at, session) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?
    .execute((
        needed(conn, line, RowKind::Task, "task")?,
        signer(conn, &core, "agent")?,
        core.text("action")?,
        core.maybe("note")?,
        core.maybe("result")?,
        core.maybe("reason")?,
        core.maybe("proof")?,
        named(conn, line, RowKind::Task, "children_to")?,
        core.text("at")?,
        core.maybe("session")?,
    ))?;
    list_last(conn, line)
}

fn note(conn: &Connection, line: &Line, touched: &mut Touched) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    let task = needed(conn, line, RowKind::Task, "task")?;
    conn.prepare_cached(
        "INSERT INTO task_note (task, author, text, parking, step, created_at) \
         VALUES (?1, ?2, ?3, ?4, CAST(?5 AS INTEGER), ?6)",
    )?
    .execute((
        &task,
        signer(conn, &core, "author")?,
        core.text("text")?,
        core.number("parking")?,
        named(conn, line, RowKind::Step, "step")?,
        core.text("created_at")?,
    ))?;
    touched.tasks.insert(task);
    list_last(conn, line)
}

/// The number in this house of the memory with this key.
fn memory_of(conn: &Connection, line: &Line, gid: &str) -> Result<i64> {
    find_local(conn, RowKind::Memory, gid)?
        .and_then(|local| local.parse().ok())
        .ok_or_else(|| {
            bad_line(
                line.at,
                "it names a memory that neither the package nor this house has",
            )
        })
}

fn link(conn: &Connection, line: &Line) -> Result<()> {
    let ends = Fields::of(&line.core, line.at)?.texts("ends")?;
    let [one, other] = ends.as_slice() else {
        return Err(bad_line(line.at, "a link has two ends"));
    };
    let (one, other) = (memory_of(conn, line, one)?, memory_of(conn, line, other)?);
    let (a, b) = (one.min(other), one.max(other));
    let extra = Fields::of(&line.extra, line.at)?;
    conn.prepare_cached(
        "INSERT INTO link (a, b, agent, at) VALUES (?1, ?2, ?3, ?4) ON CONFLICT (a, b) DO NOTHING",
    )?
    .execute((a, b, signer(conn, &extra, "agent")?, extra.text("at")?))?;
    row::add(conn, RowKind::Link, &line.gid, &format!("{a}:{b}"))
}

/// A replacement waits among the forks until all of them are known.
fn replace(conn: &Connection, line: &Line, touched: &mut Touched) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    let old = memory_of(conn, line, core.text("old")?)?;
    let new = memory_of(conn, line, core.text("new")?)?;
    if old == new {
        return Err(bad_line(line.at, "a memory does not replace itself"));
    }
    let local = format!("{old}:{new}");
    if row::find_gid(conn, RowKind::Replace, &local)?.is_none() {
        conn.prepare_cached(
            "INSERT INTO sync_fork (old, new, agent, at, reason) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute((
            old,
            new,
            signer(conn, &core, "agent")?,
            core.text("at")?,
            core.text("reason")?,
        ))?;
    }
    touched.memories.extend([old, new]);
    row::add(conn, RowKind::Replace, &line.gid, &local)
}

fn dispute(conn: &Connection, line: &Line) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    conn.prepare_cached(
        "INSERT INTO dispute (task, memory_a, memory_b, at) VALUES (?1, ?2, ?3, ?4)",
    )?
    .execute((
        needed(conn, line, RowKind::Task, "task")?,
        memory_of(conn, line, core.text("first")?)?,
        memory_of(conn, line, core.text("second")?)?,
        core.text("at")?,
    ))?;
    list_last(conn, line)
}

fn event(conn: &Connection, line: &Line) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    let action = core.text("action")?;
    let mut detail = core.maybe("detail")?.map(str::to_owned);
    if core.maybe("about")?.is_some() {
        let kind = told(action).ok_or_else(|| core.wrong("about"))?;
        let number = needed(conn, line, kind, "about")?;
        detail = detail.map(|text| text.replacen(PLACE, &number, 1));
    }
    conn.prepare_cached(
        "INSERT INTO event (at, agent, action, detail, memory, task, step, note) \
         VALUES (?1, ?2, ?3, ?4, CAST(?5 AS INTEGER), ?6, CAST(?7 AS INTEGER), CAST(?8 AS INTEGER))",
    )?
    .execute((
        core.text("at")?,
        core.text("agent")?,
        action,
        detail,
        named(conn, line, RowKind::Memory, "memory")?,
        named(conn, line, RowKind::Task, "task")?,
        named(conn, line, RowKind::Step, "step")?,
        named(conn, line, RowKind::Note, "note")?,
    ))?;
    list_last(conn, line)
}

fn version(conn: &Connection, line: &Line, touched: &mut Touched) -> Result<()> {
    let core = Fields::of(&line.core, line.at)?;
    let extra = Fields::of(&line.extra, line.at)?;
    let part = Part::parse(core.text("part")?).ok_or_else(|| core.wrong("part"))?;
    let item = core.text("item")?;
    needed(conn, line, part.owner(), "item")?;
    let parents: Vec<String> = core
        .texts("parents")?
        .into_iter()
        .map(str::to_owned)
        .collect();
    for parent in &parents {
        if !key::is_key(parent) || !row::is_known(conn, parent)? {
            return Err(core.wrong("parents"));
        }
    }
    signers(conn, part, core.any("value"), line.at)?;
    let version = Version {
        gid: line.gid.clone(),
        value: core.any("value").clone(),
        agent: signer(conn, &extra, "agent")?.to_owned(),
        at: extra.text("at")?.to_owned(),
        saw: extra.text("saw")?.to_owned(),
        parents,
    };
    touched.parts.insert((item.to_owned(), part));
    version::write(conn, item, part, &version)
}

fn settle(conn: &Connection, line: &Line) -> Result<()> {
    let extra = Fields::of(&line.extra, line.at)?;
    let fork = Fields::of(&line.core, line.at)?.text("fork")?;
    pair(&needed(conn, line, RowKind::Replace, "fork")?)?;
    conn.prepare_cached("INSERT INTO sync_settled (fork, agent, at) VALUES (?1, ?2, ?3)")?
        .execute((fork, signer(conn, &extra, "agent")?, extra.text("at")?))?;
    row::add(conn, RowKind::Settle, &line.gid, fork)
}

/// Writes one new row that is not a task.
pub(crate) fn row(conn: &Connection, line: &Line, touched: &mut Touched) -> Result<()> {
    match line.kind {
        RowKind::Task => Err(Error::Storage(
            "a task is written before the rest".to_owned(),
        )),
        RowKind::Memory => memory(conn, line, touched),
        RowKind::Jot => jot(conn, line, touched),
        RowKind::Step => step(conn, line),
        RowKind::Note => note(conn, line, touched),
        RowKind::Link => link(conn, line),
        RowKind::Replace => replace(conn, line, touched),
        RowKind::Dispute => dispute(conn, line),
        RowKind::Event => event(conn, line),
        RowKind::Version => version(conn, line, touched),
        RowKind::Settle => settle(conn, line),
    }
}
