//! The order between tasks: a task goes after others and waits for them while one of them is not closed. This module
//! reads and checks the orders; the database keeps the same rules for whoever writes to it by hand.

use crate::agent::AgentInfo;
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task::{self, TaskRow};
use crate::task_move::is_personal;
use rusqlite::Connection;
use std::collections::{BTreeMap, VecDeque};

/// How many tasks `waits for` names.
pub(crate) const NAMED: usize = 3;
/// How many lines of order a card shows.
pub(crate) const SHOWN: usize = 10;

/// An earlier task as a card shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AfterView {
    /// The id.
    pub id: String,
    /// `open`, `active`, `parked` or `closed`.
    pub state: String,
    /// The title.
    pub title: String,
}

/// The tasks that a task waits for, as the one who looks sees them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Waits {
    /// The first of them, by id.
    pub ids: Vec<String>,
    /// How many more there are than the ones named.
    pub more: usize,
}

/// What a card says of the order of a task.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OrderView {
    /// The tasks it goes after, by id, the first ones.
    pub after: Vec<AfterView>,
    /// How many more it goes after than the ones listed.
    pub more_after: usize,
    /// What it waits for while it is open.
    pub waits: Waits,
}

/// The orders of an edit, checked: the earlier tasks to put and the ids of the ones to take away, each by id.
#[derive(Debug, Default)]
pub(crate) struct Order {
    pub(crate) add: Vec<TaskRow>,
    pub(crate) drop: Vec<String>,
}

impl Order {
    pub(crate) fn is_empty(&self) -> bool {
        self.add.is_empty() && self.drop.is_empty()
    }
}

fn sees(agent: &AgentInfo, drawer: &str) -> bool {
    agent.drawers.is_empty() || agent.drawers.iter().any(|seen| seen == drawer)
}

/// The tasks that `task` goes after: id, state, title and drawer, by id.
fn earlier_rows(conn: &Connection, task: &str) -> Result<Vec<(String, String, String, String)>> {
    let mut statement = conn.prepare(
        "SELECT e.id, e.state, e.title, e.drawer FROM task_after AS a JOIN task AS e ON e.id = a.earlier \
         WHERE a.task = ?1 ORDER BY e.id",
    )?;
    let rows = statement
        .query_map([task], |found| {
            Ok((found.get(0)?, found.get(1)?, found.get(2)?, found.get(3)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// What a task waits for as `agent` sees it: the tasks it goes after that are not closed and that `agent` sees.
pub(crate) fn waits(conn: &Connection, agent: &AgentInfo, task: &str) -> Result<Waits> {
    let alive: Vec<String> = earlier_rows(conn, task)?
        .into_iter()
        .filter(|(_, state, _, drawer)| state != "closed" && sees(agent, drawer))
        .map(|(id, ..)| id)
        .collect();
    Ok(Waits {
        more: alive.len().saturating_sub(NAMED),
        ids: alive.into_iter().take(NAMED).collect(),
    })
}

/// What the card of a task says of its order, for `agent`.
pub(crate) fn view(conn: &Connection, agent: &AgentInfo, row: &TaskRow) -> Result<OrderView> {
    let seen: Vec<_> = earlier_rows(conn, &row.id)?
        .into_iter()
        .filter(|(.., drawer)| sees(agent, drawer))
        .collect();
    let more_after = seen.len().saturating_sub(SHOWN);
    let after = seen
        .into_iter()
        .take(SHOWN)
        .map(|(id, state, title, _)| AfterView { id, state, title })
        .collect();
    let waits = if row.state == "open" {
        waits(conn, agent, &row.id)?
    } else {
        Waits::default()
    };
    Ok(OrderView {
        after,
        more_after,
        waits,
    })
}

/// The earlier task that a token names, when `agent` sees it.
pub(crate) fn find_earlier(conn: &Connection, agent: &AgentInfo, token: &str) -> Result<TaskRow> {
    task::find(conn, agent, token).map_err(|_| {
        Error::Refused(format!(
            "there is no task '{}' to go after; check --after <task> with `kioku list`",
            escape_line(token)
        ))
    })
}

/// Refuses an order between the personal drawer and the others, whichever goes first.
pub(crate) fn check_mix(conn: &Connection, drawer: &str, earlier: &TaskRow) -> Result<()> {
    if is_personal(conn, drawer)? == is_personal(conn, &earlier.drawer)? {
        return Ok(());
    }
    Err(Error::Refused(format!(
        "task {} and the task that would go after it are not both personal: personal tasks are not put in order with the others; choose an earlier task of the same kind",
        earlier.id
    )))
}

/// The way from `from` to `to` following the tasks each one goes after, when there is one: `from` first, `to` last.
fn way(conn: &Connection, from: &str, to: &str) -> Result<Option<Vec<String>>> {
    let mut came: BTreeMap<String, String> = BTreeMap::new();
    let mut queue = VecDeque::from([from.to_owned()]);
    let mut statement =
        conn.prepare("SELECT earlier FROM task_after WHERE task = ?1 ORDER BY earlier")?;
    while let Some(at) = queue.pop_front() {
        if at == to {
            let mut path = vec![at.clone()];
            let mut back = at;
            while let Some(before) = came.get(&back) {
                path.push(before.clone());
                back = before.clone();
            }
            path.reverse();
            return Ok(Some(path));
        }
        let next = statement
            .query_map([&at], |found| found.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for id in next {
            if id != from && !came.contains_key(&id) {
                came.insert(id.clone(), at.clone());
                queue.push_back(id);
            }
        }
    }
    Ok(None)
}

/// Refuses an order that the task cannot take: after itself, after one it already goes after, or one that would make
/// a circle.
fn check_new(conn: &Connection, row: &TaskRow, earlier: &TaskRow) -> Result<()> {
    if row.id == earlier.id {
        return Err(Error::Refused(format!(
            "task {} cannot go after itself; choose another task with --after <task>",
            row.id
        )));
    }
    let there: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM task_after WHERE task = ?1 AND earlier = ?2)",
        (&row.id, &earlier.id),
        |found| found.get(0),
    )?;
    if there {
        return Err(Error::Refused(format!(
            "task {} already goes after {}; there is nothing to add",
            row.id, earlier.id
        )));
    }
    if let Some(path) = way(conn, &earlier.id, &row.id)? {
        let links: Vec<String> = path
            .iter()
            .zip(path.iter().skip(1))
            .map(|(later, earlier)| format!("{later} goes after {earlier}"))
            .collect();
        return Err(Error::Refused(format!(
            "task {task} cannot go after {earlier}: {links}, so the order would make a cycle; take one of those orders away first with `kioku edit <task> --drop-after <earlier> --reason <why>`",
            task = row.id,
            earlier = earlier.id,
            links = links.join(", ")
        )));
    }
    Ok(())
}

/// Checks the earlier tasks that a new task goes after, by their tokens: the tasks, once each, by id.
pub(crate) fn check_opening(
    conn: &Connection,
    agent: &AgentInfo,
    drawer: &str,
    tokens: &[String],
) -> Result<Vec<TaskRow>> {
    let mut found: BTreeMap<String, TaskRow> = BTreeMap::new();
    for token in tokens {
        let earlier = find_earlier(conn, agent, token)?;
        check_mix(conn, drawer, &earlier)?;
        found.insert(earlier.id.clone(), earlier);
    }
    Ok(found.into_values().collect())
}

/// Checks the orders of an edit: each earlier task to put must be seen, be of the same kind, not be the task, not be
/// there already and not close a circle; each one to take away must be there. One that fails fails the edit.
pub(crate) fn check_edit(
    conn: &Connection,
    agent: &AgentInfo,
    row: &TaskRow,
    after: &[String],
    drop: &[String],
) -> Result<Order> {
    let mut add: BTreeMap<String, TaskRow> = BTreeMap::new();
    for token in after {
        let earlier = find_earlier(conn, agent, token)?;
        check_mix(conn, &row.drawer, &earlier)?;
        check_new(conn, row, &earlier)?;
        add.insert(earlier.id.clone(), earlier);
    }
    let there = earlier_rows(conn, &row.id)?;
    let mut gone: Vec<String> = Vec::new();
    for token in drop {
        if !there.iter().any(|(id, ..)| id == token) {
            let named: Vec<String> = there
                .iter()
                .filter(|(.., drawer)| sees(agent, drawer))
                .map(|(id, ..)| id.clone())
                .collect();
            let list = if named.is_empty() {
                "no task you see".to_owned()
            } else {
                named.join(", ")
            };
            return Err(Error::Refused(format!(
                "task {} does not go after {}; it goes after {list}; see them with `kioku show {}`",
                row.id,
                escape_line(token),
                row.id
            )));
        }
        if !gone.contains(token) {
            gone.push(token.clone());
        }
    }
    gone.sort_unstable();
    Ok(Order {
        add: add.into_values().collect(),
        drop: gone,
    })
}

/// Writes an order: `task` goes after each of `earlier`, with the reason of an edit or none when the task is opened.
pub(crate) fn put(
    conn: &Connection,
    caller: &str,
    task: &str,
    earlier: &[TaskRow],
    reason: Option<&str>,
) -> Result<()> {
    for before in earlier {
        conn.execute(
            "INSERT INTO task_after (task, earlier, agent, reason) VALUES (?1, ?2, ?3, ?4)",
            (task, &before.id, caller, reason),
        )?;
    }
    Ok(())
}

/// Writes the orders of an edit: the ones to take away first, then the ones to put.
pub(crate) fn apply(
    conn: &Connection,
    caller: &str,
    task: &str,
    order: &Order,
    reason: &str,
) -> Result<()> {
    for earlier in &order.drop {
        conn.execute(
            "INSERT INTO task_after_drop (task, earlier, agent, reason) VALUES (?1, ?2, ?3, ?4)",
            (task, earlier, caller, reason),
        )?;
    }
    put(conn, caller, task, &order.add, Some(reason))
}
