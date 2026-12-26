//! Bringing a package into the house: everything it has that is new, or nothing.

use crate::archive_closed;
use crate::error::{Error, Result};
use crate::memory_index;
use crate::sync::apply::{apply, loosen_apart};
use crate::sync::checks;
use crate::sync::cursor::Cursor;
use crate::sync::dispute;
use crate::sync::fields::bad_line;
use crate::sync::insert;
use crate::sync::insert_items::{Touched, number_rows, tasks};
use crate::sync::kept::keep_changed;
use crate::sync::package::{Line, Package, node_id};
use crate::sync::part::{Part, now};
use crate::sync::row::{self, RowKind, find_local};
use crate::sync::scan::scan;
use crate::sync::version::mark;
use crate::sync::{SyncReport, SyncRow};
use crate::sync::{chain, drawers};
use crate::task_owner;
use rusqlite::{Connection, OptionalExtension};
use std::collections::{BTreeMap, BTreeSet};

/// Up to where this node has received from another one.
pub(crate) fn received(conn: &Connection, node: &str) -> Result<Cursor> {
    let text: Option<String> = conn
        .query_row(
            "SELECT received FROM sync_peer WHERE node = ?1",
            [node],
            |row| row.get(0),
        )
        .optional()?;
    text.map_or_else(|| Ok(Cursor::default()), |text| Cursor::parse(&text))
}

/// Refuses a package that cannot come into this house.
fn check(conn: &Connection, package: &Package) -> Result<()> {
    if package.node == node_id(conn)? {
        return Err(Error::Refused(
            "the package comes from this same node; if this house began as a copy of the other one, give it an id of its own with `kioku sync new-node` and cross them again".to_owned(),
        ));
    }
    let owner = task_owner::owner_name(conn)?;
    if package.owner != owner {
        return Err(Error::Refused(format!(
            "the package is of a house of '{}' and this house is of '{owner}'; only houses of one owner are synced",
            package.owner.escape_debug()
        )));
    }
    let had = received(conn, &package.node)?;
    if package.since.seq > had.seq {
        return Err(Error::Refused(format!(
            "the package starts after {} and this house has received from that node up to {had}, so what is between them would be lost; export it with `kioku sync export --since {had}`",
            package.since
        )));
    }
    Ok(())
}

/// The rows that this house does not have, each once.
fn news(conn: &Connection, package: &Package) -> Result<Vec<usize>> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for (at, line) in package.lines.iter().enumerate() {
        if seen.insert(line.gid.as_str()) && !row::is_known(conn, &line.gid)? {
            found.push(at);
        }
    }
    Ok(found)
}

/// Every new task says its text, its state and its place, or the package was not made by an export.
fn check_whole(lines: &[&Line], touched: &Touched) -> Result<()> {
    for line in lines.iter().filter(|line| line.kind == RowKind::Task) {
        for part in [Part::Text, Part::State, Part::Place] {
            if !touched.parts.contains(&(line.gid.clone(), part)) {
                return Err(bad_line(
                    line.at,
                    &format!("the package has no {} of this task", part.as_str()),
                ));
            }
        }
    }
    Ok(())
}

/// Writes the parts that changed, in an order in which what each one needs is already there, and looks at them again so
/// that the next look does not take them for changes of this house.
fn apply_parts(conn: &Connection, touched: &mut Touched) -> Result<()> {
    let clashing = conn
        .prepare("SELECT item, part FROM sync_applied WHERE clash IS NOT NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<std::result::Result<Vec<(String, String)>, _>>()?;
    let mut parts = std::mem::take(&mut touched.parts);
    parts.extend(
        clashing
            .into_iter()
            .filter_map(|(item, part)| Some((item, Part::parse(&part)?))),
    );
    // Whether a task is an area says whether it can hang from another one.
    let hung: Vec<(String, Part)> = parts
        .iter()
        .filter(|(_, part)| *part == Part::Text)
        .map(|(item, _)| (item.clone(), Part::Place))
        .collect();
    parts.extend(hung);
    let mut order: Vec<(Part, String)> =
        parts.into_iter().map(|(item, part)| (part, item)).collect();
    order.sort();
    let mut clashes: BTreeMap<(String, Part), String> = BTreeMap::new();
    for (part, item) in &order {
        if let Some((task, why)) = apply(conn, item, *part)? {
            let gave_way = row::gid_of(conn, RowKind::Task, &task)?;
            clashes.insert((gave_way, *part), why);
        }
    }
    for (task, why) in loosen_apart(conn)? {
        clashes.insert((row::gid_of(conn, RowKind::Task, &task)?, Part::Place), why);
    }
    let mut looked: BTreeSet<(String, Part)> = clashes.keys().cloned().collect();
    looked.extend(order.into_iter().map(|(part, item)| (item, part)));
    for (item, part) in looked {
        let Some(local) = find_local(conn, part.owner(), &item)? else {
            continue;
        };
        let value = now(conn, part, &local)?.value;
        let clash = clashes.get(&(item.clone(), part)).map(String::as_str);
        mark(conn, &item, part, &value, clash)?;
        if part == Part::Text {
            touched.tasks.insert(local);
        }
    }
    Ok(())
}

/// Writes again what is searched of each task that changed.
fn index_tasks(conn: &Connection, touched: &Touched) -> Result<()> {
    for id in &touched.tasks {
        conn.prepare_cached("DELETE FROM task_fts WHERE task = ?1")?
            .execute([id])?;
        conn.prepare_cached(
            "INSERT INTO task_fts (title, why, notes, task) \
             SELECT t.title, t.why, coalesce((SELECT group_concat(text, char(10)) \
             FROM (SELECT text FROM task_note WHERE task = t.id ORDER BY id)), ''), t.id FROM task AS t WHERE t.id = ?1",
        )?
        .execute([id])?;
    }
    Ok(())
}

/// Writes down how far this node and the other one have received from each other.
fn remember(conn: &Connection, package: &Package) -> Result<()> {
    let had = received(conn, &package.node)?;
    // A package from the beginning says how far the other node really is, even when it was put back from an old copy.
    let now_at = if package.since.seq == 0 || package.cursor.seq > had.seq {
        &package.cursor
    } else {
        &had
    };
    conn.execute(
        "INSERT INTO sync_peer (node, received, received_at) VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) \
         ON CONFLICT (node) DO UPDATE SET received = excluded.received, received_at = excluded.received_at",
        (&package.node, now_at.to_string()),
    )?;
    let own = node_id(conn)?;
    if let Some((_, sent)) = package.seen.iter().find(|(node, _)| *node == own) {
        conn.execute(
            "UPDATE sync_peer SET sent = ?2 WHERE node = ?1",
            (&package.node, sent.to_string()),
        )?;
    }
    Ok(())
}

/// Brings a package. It runs in a transaction of the caller, with the rules of what is said in a house turned off.
pub(crate) fn import(conn: &Connection, package: &Package) -> Result<SyncReport> {
    check(conn, package)?;
    scan(conn)?;
    let before = Cursor::newest(conn)?;
    let disputed: BTreeSet<String> = dispute::open(conn)?
        .into_iter()
        .map(|dispute| dispute.key)
        .collect();
    let (drawers, agents) = drawers::bring(conn, &package.house)?;
    let lines: Vec<&Line> = news(conn, package)?
        .into_iter()
        .filter_map(|at| package.lines.get(at))
        .collect();
    checks::keys(conn, package, &lines)?;
    let of = |kind: RowKind| -> Vec<&Line> {
        lines
            .iter()
            .copied()
            .filter(|line| line.kind == kind)
            .collect()
    };
    let mut touched = Touched::default();
    tasks(conn, &of(RowKind::Task), &mut touched)?;
    number_rows(conn, "memory", &of(RowKind::Memory), &mut touched)?;
    number_rows(conn, "jot", &of(RowKind::Jot), &mut touched)?;
    for line in lines.iter().filter(|line| line.kind != RowKind::Task) {
        insert::row(conn, line, &mut touched)?;
    }
    check_whole(&lines, &touched)?;
    keep_changed(conn, &lines)?;
    chain::settle(conn, &touched.memories)?;
    for number in &touched.archived {
        memory_index::pass(conn, *number, "current", "archived")?;
    }
    apply_parts(conn, &mut touched)?;
    // After every part, because what holds a memory (a pin, the reason of a live task) comes with them.
    archive_closed::sweep(conn)?;
    index_tasks(conn, &touched)?;
    remember(conn, package)?;
    let mut rows = Vec::new();
    for kind in RowKind::ALL {
        let count = lines.iter().filter(|line| line.kind == kind).count();
        if count > 0 {
            rows.push(SyncRow {
                kind: kind.as_str(),
                count,
            });
        }
    }
    Ok(SyncReport {
        node: package.node.clone(),
        rows,
        drawers,
        agents,
        renamed: touched.renamed,
        renumbered: touched.renumbered,
        disputes: dispute::open(conn)?
            .into_iter()
            .filter(|dispute| !disputed.contains(&dispute.key))
            .collect(),
        before: before.to_string(),
        after: Cursor::newest(conn)?.to_string(),
        seen: package
            .seen
            .iter()
            .find(|(node, _)| node_id(conn).is_ok_and(|own| own == *node))
            .map_or_else(|| "0".to_owned(), |(_, cursor)| cursor.to_string()),
    })
}
