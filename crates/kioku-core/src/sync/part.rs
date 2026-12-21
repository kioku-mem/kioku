//! The parts of an item that change, as values that every node reads the same: with global keys in the place of numbers.

use crate::error::Result;
use crate::sync::drawers;
use crate::sync::json::{Value, json};
use crate::sync::row::{RowKind, find_gid, gid_of};
use rusqlite::{Connection, OptionalExtension};

/// A part that changes on its own: two nodes that change different parts of an item do not clash.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Part {
    /// The title of a task, its reason and the other texts, with the memory it comes from and whether it is an area.
    Text,
    /// The state of a task and who holds it.
    State,
    /// What a task lacks to go on.
    Stuck,
    /// The drawer of a task and the task it hangs from.
    Place,
    /// The tasks that go before a task.
    After,
    /// The paper where the rule of a memory lives.
    Paper,
    /// What a review said of a jot.
    Review,
}

/// The parts of a task, in the order they are applied.
pub(crate) const OF_TASK: [Part; 5] = [
    Part::Text,
    Part::State,
    Part::Stuck,
    Part::Place,
    Part::After,
];

/// A part as this house holds it now.
pub(crate) struct Now {
    /// The value.
    pub(crate) value: Value,
    /// Whether nobody ever said anything about it, so there is nothing to tell the other nodes.
    pub(crate) untouched: bool,
    /// Who said it.
    pub(crate) agent: String,
    /// When.
    pub(crate) at: String,
}

impl Part {
    /// The word of the part in the database and in a package.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::State => "state",
            Self::Stuck => "stuck",
            Self::Place => "place",
            Self::After => "after",
            Self::Paper => "paper",
            Self::Review => "review",
        }
    }

    /// Reads a part from its word.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        OF_TASK
            .into_iter()
            .chain([Self::Paper, Self::Review])
            .find(|part| part.as_str() == text)
    }

    /// The kind of the items that have this part.
    pub(crate) fn owner(self) -> RowKind {
        match self {
            Self::Paper => RowKind::Memory,
            Self::Review => RowKind::Jot,
            _ => RowKind::Task,
        }
    }

    /// The actions of the events that say who changed this part of a task and when.
    fn actions(self) -> &'static str {
        match self {
            Self::Text => "('opened', 'edited')",
            Self::Stuck => "('stuck', 'unstuck')",
            Self::Place => "('opened', 'moved', 'relocated')",
            Self::After => "('after_added', 'after_dropped')",
            _ => "('opened', 'taken', 'parked', 'closed', 'reopened', 'handed')",
        }
    }
}

fn text(conn: &Connection, id: &str) -> Result<Value> {
    let (mut value, decision) = conn
        .prepare_cached(
            "SELECT title, why, description, name, done_when, area, decision FROM task WHERE id = ?1",
        )?
        .query_row([id], |row| {
            Ok((
                json!({
                    "title": row.get::<_, String>(0)?,
                    "why": row.get::<_, String>(1)?,
                    "description": row.get::<_, Option<String>>(2)?,
                    "name": row.get::<_, Option<String>>(3)?,
                    "done_when": row.get::<_, Option<String>>(4)?,
                    "area": row.get::<_, i64>(5)?,
                }),
                row.get::<_, Option<i64>>(6)?,
            ))
        })?;
    let decision = decision
        .map(|number| gid_of(conn, RowKind::Memory, &number.to_string()))
        .transpose()?;
    if let Some(map) = value.as_object_mut() {
        map.insert(
            "decision".to_owned(),
            decision.map_or(Value::Null, Value::String),
        );
    }
    Ok(value)
}

/// The state, with the step that made it and the last note before the task was last reopened.
fn state(conn: &Connection, id: &str) -> Result<Value> {
    let (state, holder, result, reason, proof, for_owner, step, floor) = conn
        .prepare_cached(
            "SELECT state, holder, result, close_reason, proof, for_owner, \
             (SELECT s.id FROM task_step AS s WHERE s.task = t.id ORDER BY s.id = t.step DESC, s.id DESC LIMIT 1), \
             (SELECT max(n.id) FROM task_note AS n WHERE n.task = t.id AND n.id <= t.note_floor) \
             FROM task AS t WHERE id = ?1",
        )?
        .query_row([id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<i64>>(7)?,
            ))
        })?;
    let step = step
        .map(|number| gid_of(conn, RowKind::Step, &number.to_string()))
        .transpose()?;
    let floor = floor
        .map(|number| gid_of(conn, RowKind::Note, &number.to_string()))
        .transpose()?;
    Ok(json!({
        "state": state,
        "holder": holder,
        "result": result,
        "reason": reason,
        "proof": proof,
        "for_owner": for_owner,
        "step": step,
        "floor": floor,
    }))
}

fn place(conn: &Connection, id: &str) -> Result<Value> {
    let (drawer, parent): (String, Option<String>) = conn
        .prepare_cached("SELECT drawer, parent FROM task WHERE id = ?1")?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let parent = parent
        .map(|parent| gid_of(conn, RowKind::Task, &parent))
        .transpose()?;
    Ok(json!({ "drawer": drawers::word(conn, &drawer)?, "parent": parent }))
}

fn after(conn: &Connection, id: &str) -> Result<Value> {
    let rows = conn
        .prepare_cached("SELECT earlier, agent, reason, at FROM task_after WHERE task = ?1")?
        .query_map([id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut list = Vec::new();
    for (earlier, agent, reason, at) in rows {
        list.push((gid_of(conn, RowKind::Task, &earlier)?, agent, reason, at));
    }
    list.sort();
    let list: Vec<Value> = list
        .into_iter()
        .map(|(earlier, agent, reason, at)| {
            json!({ "earlier": earlier, "agent": agent, "reason": reason, "at": at })
        })
        .collect();
    Ok(json!({ "after": list }))
}

/// Who changed something and when.
type Author = (String, String);

/// Who last changed a part of a task and when, if an event of its kind says it, and who opened the task.
fn authors(conn: &Connection, part: Part, id: &str) -> Result<(Option<Author>, Author)> {
    let last = conn
        .prepare_cached(&format!(
            "SELECT agent, at FROM event WHERE task = ?1 AND action IN {} ORDER BY at DESC, id DESC LIMIT 1",
            part.actions()
        ))?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let first = conn
        .prepare_cached("SELECT created_by, created_at FROM task WHERE id = ?1")?
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok((last, first))
}

fn of_task(conn: &Connection, part: Part, id: &str) -> Result<Now> {
    let value = match part {
        Part::Text => text(conn, id)?,
        Part::Place => place(conn, id)?,
        Part::After => after(conn, id)?,
        Part::Stuck => {
            let missing: Option<String> = conn
                .prepare_cached("SELECT stuck FROM task WHERE id = ?1")?
                .query_row([id], |row| row.get(0))?;
            json!({ "missing": missing })
        }
        _ => state(conn, id)?,
    };
    let (last, first) = authors(conn, part, id)?;
    let untouched = matches!(part, Part::Stuck | Part::After) && last.is_none();
    let (agent, at) = last.unwrap_or(first);
    Ok(Now {
        value,
        untouched,
        agent,
        at,
    })
}

fn paper(conn: &Connection, number: &str) -> Result<Now> {
    let found: Option<(String, String, String)> = conn
        .prepare_cached(
            "SELECT p.paper, p.agent, coalesce((SELECT max(e.at) FROM event AS e WHERE e.memory = p.memory AND e.action = 'pinned'), m.created_at) \
             FROM pin AS p JOIN memory AS m ON m.id = p.memory WHERE p.memory = ?1 ORDER BY p.id DESC LIMIT 1",
        )?
        .query_row([number], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()?;
    let untouched = found.is_none();
    let (paper, agent, at) = found.unwrap_or_default();
    Ok(Now {
        value: json!({ "paper": paper }),
        untouched,
        agent,
        at,
    })
}

fn review(conn: &Connection, number: &str) -> Result<Now> {
    let (state, by, at): (String, Option<String>, String) = conn
        .prepare_cached("SELECT state, reviewed_by, created_at FROM jot WHERE id = ?1")?
        .query_row([number], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    Ok(Now {
        untouched: by.is_none(),
        value: json!({ "state": state, "by": by }),
        agent: by.unwrap_or_default(),
        at,
    })
}

/// A part of an item as this house holds it now.
pub(crate) fn now(conn: &Connection, part: Part, local: &str) -> Result<Now> {
    match part {
        Part::Paper => paper(conn, local),
        Part::Review => review(conn, local),
        _ => of_task(conn, part, local),
    }
}

/// The events of an item that this house knows, by the first digits of their keys, in order.
pub(crate) fn events_seen(conn: &Connection, part: Part, local: &str) -> Result<String> {
    let sql = match part.owner() {
        RowKind::Task => "SELECT id FROM event WHERE task = ?1",
        RowKind::Memory => "SELECT id FROM event WHERE memory = CAST(?1 AS INTEGER)",
        _ => return Ok(String::new()),
    };
    let numbers = conn
        .prepare_cached(sql)?
        .query_map([local], |row| row.get(0))?
        .collect::<std::result::Result<Vec<i64>, _>>()?;
    let mut keys = Vec::new();
    for number in numbers {
        if let Some(gid) = find_gid(conn, RowKind::Event, &number.to_string())? {
            keys.push(gid.chars().take(16).collect::<String>());
        }
    }
    keys.sort();
    Ok(keys.join(" "))
}
