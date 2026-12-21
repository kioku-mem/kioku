//! What two nodes changed apart and nobody has decided. Both sides are kept: one counts, chosen the same way in every node,
//! and the other one waits here. A dispute closes by itself when somebody changes the thing again, or replaces one
//! memory with the other; saying that it stays as it is closes it too.

use crate::error::{Error, Result};
use crate::sync::SyncDispute;
use crate::sync::chain::{Fork, open_forks};
use crate::sync::json::{Map, Value};
use crate::sync::key::key;
use crate::sync::part::{Now, Part, now};
use crate::sync::row::{self, RowKind, find_local};
use crate::sync::version::{Version, follow, heads, is_as_marked, load};
use rusqlite::{Connection, OptionalExtension};

/// How many digits of a key name a dispute.
const NAME_DIGITS: usize = 10;

/// What a dispute is about.
enum Matter {
    /// Two replacements of one memory.
    Memories(Fork),
    /// Two versions of a part of an item, by its key and its number or id here.
    Versions(String, Part, String),
}

fn short(gid: &str) -> String {
    gid.chars().take(NAME_DIGITS).collect()
}

fn memory_side(conn: &Connection, number: i64) -> Result<String> {
    let (owner, day, title): (String, String, String) = conn.query_row(
        "SELECT owner, substr(created_at, 1, 10), title FROM memory WHERE id = ?1",
        [number],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    Ok(format!("#{number} by {owner} on {day}: {title}"))
}

fn of_fork(conn: &Connection, fork: &Fork) -> Result<SyncDispute> {
    Ok(SyncDispute {
        key: short(&fork.gid),
        about: format!("memory #{} was replaced in two nodes", fork.old),
        counts: format!("{} (both are current)", memory_side(conn, fork.counts)?),
        others: vec![memory_side(conn, fork.other)?],
        way: format!(
            "kioku supersede {} --merge {} --reason <why> <title> <body>",
            fork.counts, fork.other
        ),
    })
}

/// A value of a version as a person reads it: keys of this house become its numbers and ids.
fn plain(conn: &Connection, name: &str, value: &Value) -> Result<String> {
    let kind = match name {
        "decision" => Some(RowKind::Memory),
        "parent" | "earlier" => Some(RowKind::Task),
        _ => None,
    };
    Ok(match (kind, value) {
        (Some(kind), Value::String(gid)) => {
            let local = find_local(conn, kind, gid)?.unwrap_or_else(|| short(gid));
            if kind == RowKind::Memory {
                format!("#{local}")
            } else {
                local
            }
        }
        (_, Value::Null) => "none".to_owned(),
        (_, Value::String(text)) => text.clone(),
        (_, Value::Array(list)) => {
            let mut names = Vec::new();
            for order in list {
                names.push(plain(
                    conn,
                    "earlier",
                    order.get("earlier").unwrap_or(order),
                )?);
            }
            if names.is_empty() {
                "none".to_owned()
            } else {
                names.join(", ")
            }
        }
        (_, other) => other.to_string(),
    })
}

/// What one version says that another one does not say the same.
fn side(conn: &Connection, version: &Version, all: &[&Version]) -> Result<String> {
    let mut said = Vec::new();
    for (name, value) in version.value.as_object().into_iter().flat_map(Map::iter) {
        let inner = matches!(name.as_str(), "step" | "floor");
        let same = all.iter().all(|other| other.value.get(name) == Some(value));
        if !inner && (!same || all.len() == 1) {
            said.push(format!("{name}: {}", plain(conn, name, value)?));
        }
    }
    let said = if said.is_empty() {
        "the same, done apart".to_owned()
    } else {
        said.join("; ")
    };
    Ok(format!("{said} (by {} at {})", version.agent, version.at))
}

fn of_versions(
    conn: &Connection,
    (item, part, local): (&str, Part, &str),
) -> Result<Option<SyncDispute>> {
    let versions = load(conn, item, part)?;
    let heads = heads(&versions);
    let clash: Option<String> = conn
        .prepare_cached("SELECT clash FROM sync_applied WHERE item = ?1 AND part = ?2")?
        .query_row((item, part.as_str()), |row| row.get(0))
        .optional()?
        .flatten();
    let held = now(conn, part, local)?.value;
    let answered = is_as_marked(conn, item, part, &held)? == Some(false);
    let Some((first, rest)) = heads.split_first() else {
        return Ok(None);
    };
    if answered || (rest.is_empty() && clash.is_none()) {
        return Ok(None);
    }
    let mut names: Vec<&str> = heads.iter().map(|head| head.gid.as_str()).collect();
    names.sort_unstable();
    let (what, way) = match part.owner() {
        RowKind::Memory => (
            format!("the paper of memory #{local}"),
            format!("kioku pin {local} <paper>"),
        ),
        RowKind::Jot => (format!("the review of jot #{local}"), String::new()),
        _ => (
            format!("the {} of task {local}", part.as_str()),
            match part {
                Part::Text | Part::After => format!("kioku edit {local}"),
                Part::Stuck => format!("kioku stuck {local}"),
                Part::Place => format!("kioku move {local}"),
                _ => format!("kioku take, park, close or reopen {local}"),
            },
        ),
    };
    let counts = side(conn, first, &heads)?;
    let mut others = Vec::new();
    for other in rest {
        others.push(side(conn, other, &heads)?);
    }
    Ok(Some(SyncDispute {
        key: short(&key(
            "dispute",
            &format!("{item} {} {}", part.as_str(), names.join(" ")),
        )),
        about: clash.map_or_else(
            || format!("{what} was changed in two nodes"),
            |clash| format!("{what}: {clash}"),
        ),
        counts,
        others,
        way,
    }))
}

fn matters(conn: &Connection) -> Result<Vec<(SyncDispute, Matter)>> {
    let mut found = Vec::new();
    for fork in open_forks(conn)? {
        found.push((of_fork(conn, &fork)?, Matter::Memories(fork)));
    }
    let candidates = conn
        .prepare(
            "SELECT v.item, v.part FROM sync_version AS v \
             WHERE NOT EXISTS (SELECT 1 FROM sync_parent AS p WHERE p.parent = v.gid) \
             GROUP BY v.item, v.part HAVING count(*) > 1 \
             UNION SELECT item, part FROM sync_applied WHERE clash IS NOT NULL ORDER BY 1, 2",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<std::result::Result<Vec<(String, String)>, _>>()?;
    for (item, part) in candidates {
        let Some(part) = Part::parse(&part) else {
            continue;
        };
        let local = find_local(conn, part.owner(), &item)?.unwrap_or_default();
        if let Some(dispute) = of_versions(conn, (&item, part, &local))? {
            found.push((dispute, Matter::Versions(item, part, local)));
        }
    }
    Ok(found)
}

/// Every open dispute.
pub(crate) fn open(conn: &Connection) -> Result<Vec<SyncDispute>> {
    Ok(matters(conn)?
        .into_iter()
        .map(|(dispute, _)| dispute)
        .collect())
}

/// Closes the dispute of this name leaving everything as it is in this house, by the word of `caller`.
pub(crate) fn settle(conn: &Connection, caller: &str, name: &str) -> Result<SyncDispute> {
    let (dispute, matter) = matters(conn)?
        .into_iter()
        .find(|(dispute, _)| dispute.key == name)
        .ok_or_else(|| {
            Error::Refused(format!(
                "there is no open dispute '{}'; `kioku sync status` lists them",
                name.escape_debug()
            ))
        })?;
    let at: String = conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
        row.get(0)
    })?;
    match matter {
        Matter::Memories(fork) => {
            conn.execute(
                "INSERT INTO sync_settled (fork, agent, at) VALUES (?1, ?2, ?3)",
                (&fork.gid, caller, &at),
            )?;
            let gid = key(RowKind::Settle.as_str(), &fork.gid);
            row::add(conn, RowKind::Settle, &gid, &fork.gid)?;
        }
        Matter::Versions(item, part, local) => {
            let held = Now {
                agent: caller.to_owned(),
                at,
                ..now(conn, part, &local)?
            };
            follow(conn, &item, (part, &local), &held)?;
        }
    }
    Ok(dispute)
}
