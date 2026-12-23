//! What the import checks by itself, because the rules of the database do not run while a package comes in: that each row
//! has the key of what it says, and that nobody signs what its kind of agent cannot do.

use crate::error::Result;
use crate::sync::fields::{Fields, bad_line};
use crate::sync::json::Value;
use crate::sync::key::key;
use crate::sync::package::{Line, Package};
use crate::sync::part::Part;
use crate::sync::row::{self, RowKind};
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet};

/// The keys of the rows that say one same thing, as far as they were worked out.
struct Turns {
    turn: u32,
    last: String,
    keys: BTreeSet<String>,
}

/// Checks that each new row has the key of what it says: under another one it would keep the row of that key out of this
/// house for ever. A row that says the same as others has the key of its turn, and the turns before it have to be here or
/// in the package.
pub(crate) fn keys(conn: &Connection, package: &Package, new: &[&Line]) -> Result<()> {
    let sent: BTreeSet<&str> = package.lines.iter().map(|line| line.gid.as_str()).collect();
    let mut all: BTreeMap<String, Turns> = BTreeMap::new();
    for line in new {
        let kind = line.kind.as_str();
        let said = match line.kind {
            RowKind::Settle => Fields::of(&line.core, line.at)?.text("fork")?.to_owned(),
            _ => line.core.to_string(),
        };
        let first = key(kind, &said);
        if line.gid == first {
            continue;
        }
        let turns = all.entry(first.clone()).or_insert_with(|| Turns {
            turn: 1,
            last: first,
            keys: BTreeSet::new(),
        });
        while !turns.keys.contains(&line.gid) {
            if !sent.contains(turns.last.as_str()) && !row::is_known(conn, &turns.last)? {
                return Err(bad_line(
                    line.at,
                    "its key is not the one of what it says; the node that sends it may need this version of kioku",
                ));
            }
            turns.turn = turns.turn.saturating_add(1);
            turns.last = key(kind, &format!("{said}\n{}", turns.turn));
            turns.keys.insert(turns.last.clone());
        }
    }
    Ok(())
}

/// Refuses the line of `fields` when `agent` is a worker here.
pub(crate) fn not_a_worker(conn: &Connection, fields: &Fields<'_>, agent: &str) -> Result<()> {
    let worker: bool = conn
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM agent WHERE name = ?1 AND kind = 'worker')")?
        .query_row([agent], |row| row.get(0))?;
    if worker {
        return Err(fields.bad(&format!(
            "'{agent}' is a worker in this house, and a worker only leaves jots"
        )));
    }
    Ok(())
}

/// The agent that a field names as who did something that a worker cannot do.
pub(crate) fn signer<'a>(conn: &Connection, fields: &Fields<'a>, name: &str) -> Result<&'a str> {
    let agent = fields.text(name)?;
    not_a_worker(conn, fields, agent)?;
    Ok(agent)
}

/// Checks the agents that the value of a part names.
pub(crate) fn signers(conn: &Connection, part: Part, value: &Value, at: usize) -> Result<()> {
    let fields = Fields::of(value, at)?;
    let name = match part {
        Part::State => "holder",
        Part::Review => "by",
        Part::After => {
            for order in fields.list("after")? {
                signer(conn, &Fields::of(order, at)?, "agent")?;
            }
            return Ok(());
        }
        _ => return Ok(()),
    };
    if fields.maybe(name)?.is_some() {
        signer(conn, &fields, name)?;
    }
    Ok(())
}
