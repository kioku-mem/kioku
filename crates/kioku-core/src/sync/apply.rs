//! Writing in the house the version of a part that counts.

use crate::error::{Error, Result};
use crate::sync::drawers;
use crate::sync::fields::Fields;
use crate::sync::part::Part;
use crate::sync::row::{RowKind, find_local, gid_of};
use crate::sync::version::{heads, load};
use rusqlite::{Connection, OptionalExtension};

/// The number or id in this house of a row that a version names.
fn named(conn: &Connection, kind: RowKind, gid: Option<&str>) -> Result<Option<String>> {
    gid.map(|gid| {
        find_local(conn, kind, gid)?.ok_or_else(|| {
            Error::Refused(format!(
                "the package names a {} that neither it nor this house has; nothing was imported; import a whole package with `kioku sync export` and no --since",
                kind.as_str()
            ))
        })
    })
    .transpose()
}

fn text(conn: &Connection, id: &str, fields: &Fields<'_>) -> Result<()> {
    let decision = named(conn, RowKind::Memory, fields.maybe("decision")?)?;
    conn.prepare_cached(
        "UPDATE task SET title = ?2, why = ?3, description = ?4, name = ?5, done_when = ?6, area = ?7, \
         decision = CAST(?8 AS INTEGER) WHERE id = ?1",
    )?
    .execute((
        id,
        fields.text("title")?,
        fields.text("why")?,
        fields.maybe("description")?,
        fields.maybe("name")?,
        fields.maybe("done_when")?,
        fields.number("area")?,
        decision,
    ))?;
    Ok(())
}

fn state(conn: &Connection, id: &str, fields: &Fields<'_>) -> Result<()> {
    let step = named(conn, RowKind::Step, fields.maybe("step")?)?;
    let floor = named(conn, RowKind::Note, fields.maybe("floor")?)?;
    conn.prepare_cached(
        "UPDATE task SET state = ?2, holder = ?3, result = ?4, close_reason = ?5, proof = ?6, for_owner = ?7, \
         step = CAST(?8 AS INTEGER), note_floor = CAST(coalesce(?9, '0') AS INTEGER) WHERE id = ?1",
    )?
    .execute((
        id,
        fields.text("state")?,
        fields.maybe("holder")?,
        fields.maybe("result")?,
        fields.maybe("reason")?,
        fields.maybe("proof")?,
        fields.number("for_owner")?,
        step,
        floor,
    ))?;
    Ok(())
}

/// The hour and the key of the version of a part of a task that counts, to tell which of two is newer.
fn stamp(conn: &Connection, part: Part, id: &str) -> Result<(String, String)> {
    let item = gid_of(conn, RowKind::Task, id)?;
    let versions = load(conn, &item, part)?;
    Ok(heads(&versions)
        .first()
        .map_or_else(Default::default, |head| (head.at.clone(), head.gid.clone())))
}

/// The task of a circle whose version is the newest: the one that gives way, the same in every node.
fn newest(conn: &Connection, part: Part, circle: &[String]) -> Result<Option<String>> {
    let mut found: Option<((String, String), String)> = None;
    for id in circle {
        let stamp = stamp(conn, part, id)?;
        if found.as_ref().is_none_or(|(last, _)| stamp > *last) {
            found = Some((stamp, id.clone()));
        }
    }
    Ok(found.map(|(_, id)| id))
}

/// The tasks from `id` up to itself, when hanging it from its parent made a circle.
fn circle_above(conn: &Connection, id: &str) -> Result<Vec<String>> {
    let mut path = vec![id.to_owned()];
    let mut at = id.to_owned();
    loop {
        let parent: Option<String> = conn
            .prepare_cached("SELECT parent FROM task WHERE id = ?1")?
            .query_row([&at], |row| row.get(0))?;
        match parent {
            Some(parent) if parent == id => return Ok(path),
            Some(parent) if !path.contains(&parent) => {
                path.push(parent.clone());
                at = parent;
            }
            _ => return Ok(Vec::new()),
        }
    }
}

/// A part that could not be applied as its version says: the task it is of, and why.
pub(crate) type Clash = (String, String);

fn place(conn: &Connection, id: &str, fields: &Fields<'_>) -> Result<Option<Clash>> {
    let drawer = drawers::local(conn, fields.text("drawer")?)?;
    let parent = named(conn, RowKind::Task, fields.maybe("parent")?)?;
    let area: bool = conn
        .prepare_cached("SELECT area FROM task WHERE id = ?1")?
        .query_row([id], |row| row.get(0))?;
    let hangs = parent.as_ref().filter(|_| !area);
    conn.prepare_cached("UPDATE task SET drawer = ?2, parent = ?3 WHERE id = ?1")?
        .execute((id, &drawer, hangs))?;
    for table in ["memory", "jot"] {
        conn.prepare_cached(&format!(
            "UPDATE {table} SET drawer = ?2 WHERE task = ?1 AND drawer <> ?2"
        ))?
        .execute((id, &drawer))?;
    }
    if let Some(parent) = parent.filter(|_| area) {
        return Ok(Some((
            id.to_owned(),
            format!(
                "one node made it an area and another one hung it from {parent}; it stays at the first level"
            ),
        )));
    }
    let Some(loose) = newest(conn, Part::Place, &circle_above(conn, id)?)? else {
        return Ok(None);
    };
    let from: Option<String> = conn
        .prepare_cached("SELECT parent FROM task WHERE id = ?1")?
        .query_row([&loose], |row| row.get(0))?;
    conn.prepare_cached("UPDATE task SET parent = NULL WHERE id = ?1")?
        .execute([&loose])?;
    Ok(Some((
        loose,
        format!(
            "two nodes hung tasks from each other, so it no longer hangs from {}",
            from.unwrap_or_default()
        ),
    )))
}

/// Takes from its parent each task that lives in another drawer than it, as when one node moved a tree while another one
/// hung a task from it, and says why of each.
pub(crate) fn loosen_apart(conn: &Connection) -> Result<Vec<Clash>> {
    let apart = conn
        .prepare(
            "SELECT t.id, p.id FROM task AS t JOIN task AS p ON p.id = t.parent WHERE t.drawer <> p.drawer ORDER BY t.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<std::result::Result<Vec<(String, String)>, _>>()?;
    let mut clashes = Vec::new();
    for (id, parent) in apart {
        conn.prepare_cached("UPDATE task SET parent = NULL WHERE id = ?1")?
            .execute([&id])?;
        clashes.push((
            id,
            format!("{parent} lives in another drawer, so it no longer hangs from it"),
        ));
    }
    Ok(clashes)
}

/// The tasks from `id` back to itself in the order of tasks, when there is a circle.
fn circle_before(conn: &Connection, id: &str, earlier: &str) -> Result<Vec<String>> {
    let path: Option<String> = conn
        .prepare_cached(
            "WITH RECURSIVE walk (at, path) AS (SELECT ?2, ' ' || ?1 || ' ' || ?2 || ' ' \
             UNION SELECT a.earlier, w.path || a.earlier || ' ' FROM walk AS w JOIN task_after AS a ON a.task = w.at \
             WHERE w.at <> ?1 AND (a.earlier = ?1 OR instr(w.path, ' ' || a.earlier || ' ') = 0)) \
             SELECT path FROM walk WHERE at = ?1 ORDER BY length(path), path LIMIT 1",
        )?
        .query_row((id, earlier), |row| row.get(0))
        .optional()?;
    let mut circle: Vec<String> = path
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    circle.pop();
    Ok(circle)
}

fn after(conn: &Connection, id: &str, fields: &Fields<'_>) -> Result<Option<Clash>> {
    conn.prepare_cached("DELETE FROM task_after WHERE task = ?1")?
        .execute([id])?;
    let mut clash = None;
    for order in fields.list("after")? {
        let order = Fields::of(order, 0)?;
        let earlier = named(conn, RowKind::Task, Some(order.text("earlier")?))?.unwrap_or_default();
        conn.prepare_cached(
            "INSERT INTO task_after (task, earlier, agent, reason, at) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute((
            id,
            &earlier,
            order.text("agent")?,
            order.maybe("reason")?,
            order.text("at")?,
        ))?;
        let circle = circle_before(conn, id, &earlier)?;
        if let Some(loser) = newest(conn, Part::After, &circle)? {
            let next = circle
                .iter()
                .position(|task| *task == loser)
                .and_then(|at| circle.get(at.saturating_add(1)))
                .or_else(|| circle.first())
                .cloned()
                .unwrap_or_default();
            conn.prepare_cached("DELETE FROM task_after WHERE task = ?1 AND earlier = ?2")?
                .execute((&loser, &next))?;
            clash = Some((
                loser,
                format!(
                    "two nodes put tasks one after the other in a circle, so it no longer goes after {next}"
                ),
            ));
        }
    }
    Ok(clash)
}

fn paper(conn: &Connection, number: &str, agent: &str, fields: &Fields<'_>) -> Result<()> {
    let paper = fields.text("paper")?;
    let number: i64 = number.parse().unwrap_or_default();
    if crate::pin::paper_of(conn, number)?.as_deref() != Some(paper) {
        conn.prepare_cached("INSERT INTO pin (memory, paper, agent) VALUES (?1, ?2, ?3)")?
            .execute((number, paper, agent))?;
    }
    Ok(())
}

/// Writes in the house the version of a part that counts. It says when the house could not hold it as it is, and of
/// which task the part that gave way is.
pub(crate) fn apply(conn: &Connection, item: &str, part: Part) -> Result<Option<Clash>> {
    let versions = load(conn, item, part)?;
    let heads = heads(&versions);
    let Some(head) = heads.first() else {
        return Ok(None);
    };
    let local = named(conn, part.owner(), Some(item))?.unwrap_or_default();
    let fields = Fields::of(&head.value, 0)?;
    match part {
        Part::Text => text(conn, &local, &fields)?,
        Part::State => state(conn, &local, &fields)?,
        Part::Stuck => {
            conn.prepare_cached("UPDATE task SET stuck = ?2 WHERE id = ?1")?
                .execute((&local, fields.maybe("missing")?))?;
        }
        Part::Place => return place(conn, &local, &fields),
        Part::After => return after(conn, &local, &fields),
        Part::Paper => paper(conn, &local, &head.agent, &fields)?,
        Part::Review => {
            conn.prepare_cached(
                "UPDATE jot SET state = ?2, reviewed_by = ?3 WHERE id = CAST(?1 AS INTEGER)",
            )?
            .execute((&local, fields.text("state")?, fields.maybe("by")?))?;
        }
    }
    Ok(None)
}
