//! The replacements of memories when two nodes replaced the same one. A memory has one replacement in `supersession`; the
//! others are kept in `sync_fork`, and both new memories stay current. Which one is the replacement comes from the hours
//! and the keys alone, so every node that knows the same replacements chooses the same.

use crate::error::Result;
use crate::sync::kept::keep_before;
use crate::sync::row::{RowKind, gid_of};
use rusqlite::{Connection, OptionalExtension};
use std::collections::{BTreeMap, BTreeSet};

/// One memory replaced by another.
#[derive(Clone, Debug)]
struct Edge {
    at: String,
    gid: String,
    old: i64,
    new: i64,
    agent: String,
    reason: String,
}

/// The replacements, counted or forked, that name a memory on one side or the other.
fn edges_of(conn: &Connection, number: i64) -> Result<Vec<Edge>> {
    let rows = conn
        .prepare_cached(
            "SELECT at, old, new, agent, reason FROM supersession WHERE old = ?1 OR new = ?1 \
             UNION ALL SELECT at, old, new, agent, reason FROM sync_fork WHERE old = ?1 OR new = ?1",
        )?
        .query_map([number], |row| {
            Ok(Edge {
                at: row.get(0)?,
                gid: String::new(),
                old: row.get(1)?,
                new: row.get(2)?,
                agent: row.get(3)?,
                reason: row.get(4)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut edges = Vec::new();
    for mut edge in rows {
        edge.gid = gid_of(
            conn,
            RowKind::Replace,
            &format!("{}:{}", edge.old, edge.new),
        )?;
        edges.push(edge);
    }
    Ok(edges)
}

/// Every memory joined to `start` by replacements, with those replacements, the oldest first.
fn family(conn: &Connection, start: i64) -> Result<(BTreeSet<i64>, Vec<Edge>)> {
    let mut members = BTreeSet::from([start]);
    let mut edges = BTreeMap::new();
    let mut next = vec![start];
    while let Some(number) = next.pop() {
        for edge in edges_of(conn, number)? {
            for end in [edge.old, edge.new] {
                if members.insert(end) {
                    next.push(end);
                }
            }
            edges.insert((edge.at.clone(), edge.gid.clone()), edge);
        }
    }
    Ok((members, edges.into_values().collect()))
}

/// The end of the chain of replacements that starts at `number`.
fn end_of(chosen: &BTreeMap<i64, i64>, number: i64) -> i64 {
    let mut at = number;
    while let Some(next) = chosen.get(&at) {
        at = *next;
    }
    at
}

/// The replacement of each memory: the oldest one that does not close a circle.
fn choose(edges: &[Edge]) -> BTreeMap<i64, i64> {
    let mut chosen = BTreeMap::new();
    for edge in edges {
        if !chosen.contains_key(&edge.old) && end_of(&chosen, edge.new) != edge.old {
            chosen.insert(edge.old, edge.new);
        }
    }
    chosen
}

/// Makes a memory current. Two current memories of one agent cannot come from one number of an old store: the one that
/// arrives second loses that mark and keeps the rest.
fn wake(conn: &Connection, number: i64) -> Result<()> {
    let taken: bool = conn
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM memory AS w JOIN memory AS m ON m.owner = w.owner AND m.origin = w.origin \
             WHERE w.id = ?1 AND w.origin GLOB 'engram:*' AND m.state = 'current' AND m.id <> ?1)",
        )?
        .query_row([number], |row| row.get(0))?;
    if taken {
        keep_before(conn, RowKind::Memory, &number.to_string())?;
        conn.prepare_cached("UPDATE memory SET origin = NULL WHERE id = ?1")?
            .execute([number])?;
    }
    conn.prepare_cached(
        "UPDATE memory SET state = 'current' WHERE id = ?1 AND state = 'superseded'",
    )?
    .execute([number])?;
    Ok(())
}

/// Puts in order the replacements around each of these memories, and the state of every memory they reach.
pub(crate) fn settle(conn: &Connection, touched: &BTreeSet<i64>) -> Result<()> {
    let mut done = BTreeSet::new();
    for start in touched {
        if done.contains(start) {
            continue;
        }
        let (members, edges) = family(conn, *start)?;
        let chosen = choose(&edges);
        for edge in &edges {
            for table in ["supersession", "sync_fork"] {
                conn.prepare_cached(&format!("DELETE FROM {table} WHERE old = ?1 AND new = ?2"))?
                    .execute((edge.old, edge.new))?;
            }
        }
        for edge in &edges {
            let table = if chosen.get(&edge.old) == Some(&edge.new) {
                "supersession"
            } else {
                "sync_fork"
            };
            conn.prepare_cached(&format!(
                "INSERT INTO {table} (old, new, agent, at, reason) VALUES (?1, ?2, ?3, ?4, ?5)"
            ))?
            .execute((edge.old, edge.new, &edge.agent, &edge.at, &edge.reason))?;
        }
        for number in chosen.keys() {
            conn.prepare_cached("UPDATE memory SET state = 'superseded' WHERE id = ?1")?
                .execute([number])?;
        }
        for number in members.iter().filter(|number| !chosen.contains_key(number)) {
            wake(conn, *number)?;
        }
        done.extend(members);
    }
    Ok(())
}

/// A replacement that does not count because another node had made another one.
#[derive(Clone, Debug)]
pub(crate) struct Fork {
    /// Its key.
    pub(crate) gid: String,
    /// The memory that two nodes replaced.
    pub(crate) old: i64,
    /// The memory that counts today in its place.
    pub(crate) counts: i64,
    /// The other new memory.
    pub(crate) other: i64,
}

/// The memory that counts today in the place of `number`.
fn today(conn: &Connection, number: i64) -> Result<i64> {
    let mut at = number;
    while let Some(next) = conn
        .prepare_cached("SELECT new FROM supersession WHERE old = ?1")?
        .query_row([at], |row| row.get(0))
        .optional()?
    {
        at = next;
    }
    Ok(at)
}

/// The forks that nobody has decided: the two new memories do not lead to the same one, or each was replaced by the other,
/// and nobody said that they stay as they are.
pub(crate) fn open_forks(conn: &Connection) -> Result<Vec<Fork>> {
    let rows = conn
        .prepare("SELECT old, new FROM sync_fork ORDER BY at, old, new")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<std::result::Result<Vec<(i64, i64)>, _>>()?;
    let mut forks = Vec::new();
    for (old, new) in rows {
        let gid = gid_of(conn, RowKind::Replace, &format!("{old}:{new}"))?;
        let settled: bool = conn
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM sync_settled WHERE fork = ?1)")?
            .query_row([&gid], |row| row.get(0))?;
        let (counts, other) = (today(conn, old)?, today(conn, new)?);
        let circle = counts == old && other == old;
        if !settled && (counts != other || circle) {
            forks.push(Fork {
                gid,
                old,
                counts,
                other: if circle { new } else { other },
            });
        }
    }
    Ok(forks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(at: &str, old: i64, new: i64) -> Edge {
        Edge {
            at: at.to_owned(),
            gid: at.to_owned(),
            old,
            new,
            agent: "ana".to_owned(),
            reason: "why".to_owned(),
        }
    }

    #[test]
    fn the_oldest_replacement_of_a_memory_counts() {
        let chosen = choose(&[edge("1", 1, 2), edge("2", 1, 3)]);
        assert_eq!(chosen, BTreeMap::from([(1, 2)]));
    }

    // two nodes that settle a fork each its own way do not leave the memory with nothing that counts.
    #[test]
    fn a_circle_is_cut_and_one_memory_stays_current() {
        let chosen = choose(&[
            edge("1", 1, 2),
            edge("2", 1, 3),
            edge("3", 2, 3),
            edge("4", 3, 2),
        ]);
        assert_eq!(chosen, BTreeMap::from([(1, 2), (2, 3)]));
        assert_eq!(end_of(&chosen, 1), 3);
    }
}
