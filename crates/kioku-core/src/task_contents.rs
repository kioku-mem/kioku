//! What a task holds, in a size that does not grow: its current memories, those that no longer count and its
//! unverified jots.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::hops;
use crate::pin;
use crate::search::{BODY_LETTERS, Hit, hit_from_row};
use crate::search_jots::{self, JotHit};
use crate::task_agreement::is_agreement;
use rusqlite::Connection;

/// The most current memories shown with their body; with more, an index of titles takes their place.
pub const WITH_BODY: usize = 10;
/// The most lines of an index, for the current memories and for the ones that do not count.
pub const INDEX_LINES: usize = 20;
/// The most unverified jots shown.
pub const JOTS_SHOWN: usize = 10;
/// The most decisions shown when a task is taken.
pub const DECISIONS_SHOWN: usize = 8;
/// The most agreements shown when a task is taken.
pub const AGREEMENTS_SHOWN: usize = 20;
/// The most other current memories shown when a task is taken.
pub const OTHERS_SHOWN: usize = 5;

const NEWEST_FIRST: &str = "id DESC";
/// Memories with no origin first, the newest first; then the ones that came from another store, by the number of
/// their origin, the highest first.
const BY_ORIGIN: &str = "origin IS NOT NULL, \
     CASE WHEN origin IS NULL THEN 0 ELSE -CAST(substr(origin, instr(origin, ':') + 1) AS INTEGER) END, id DESC";

/// What a task holds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskContents {
    /// Whether the current memories come as an index of titles, with no body.
    pub indexed: bool,
    /// The current memories: with their body up to ten, as an index from eleven.
    pub current: Vec<Hit>,
    /// How many more current memories there are than `current` holds.
    pub more: usize,
    /// How many memories of the task do not count any more.
    pub not_current: usize,
    /// The ones that do not count, as index lines, when they were asked for.
    pub replaced: Vec<Hit>,
    /// How many more of them there are than `replaced` holds.
    pub more_replaced: usize,
    /// The newest unverified jots.
    pub jots: Vec<JotHit>,
    /// How many more jots there are than `jots` holds.
    pub more_jots: usize,
}

const CURRENT: &str = "state = 'current'";
const NOT_CURRENT: &str = "state <> 'current'";
const DECISIONS: &str = "state = 'current' AND kind = 'decision'";

fn count(conn: &Connection, task: &str, filter: &str) -> Result<usize> {
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM memory WHERE task = ?1 AND {filter}"),
        [task],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(total).unwrap_or(0))
}

fn read_memories(
    conn: &Connection,
    task: &str,
    filter: &str,
    order: &str,
    (letters, limit): (usize, usize),
) -> Result<Vec<Hit>> {
    let mut statement = conn.prepare(&format!(
        "SELECT id, kind, drawer, owner, state, created_at, title, substr(body, 1, ?2), length(body) > ?2, task \
         FROM memory WHERE task = ?1 AND {filter} ORDER BY {order} LIMIT ?3"
    ))?;
    let letters = i64::try_from(letters).unwrap_or(i64::MAX);
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let hits = statement
        .query_map((task, letters, limit), hit_from_row)?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut hits = hits;
    pin::attach(conn, &mut hits)?;
    Ok(hits)
}

/// Reads what the task `task` holds, as `agent` may see it; the task itself must already be one the agent may see.
/// `all` asks for the memories that no longer count too.
pub(crate) fn read(
    conn: &Connection,
    agent: &AgentInfo,
    task: &str,
    all: bool,
) -> Result<TaskContents> {
    let current_total = count(conn, task, CURRENT)?;
    let not_current = count(conn, task, NOT_CURRENT)?;
    let indexed = current_total > WITH_BODY;
    let mut current = if indexed {
        read_memories(conn, task, CURRENT, BY_ORIGIN, (0, INDEX_LINES))?
    } else {
        read_memories(conn, task, CURRENT, NEWEST_FIRST, (BODY_LETTERS, WITH_BODY))?
    };
    if !indexed {
        hops::attach(conn, agent, &mut current)?;
    }
    let more = current_total.saturating_sub(current.len());
    let mut replaced = Vec::new();
    if all {
        replaced = read_memories(conn, task, NOT_CURRENT, NEWEST_FIRST, (0, INDEX_LINES))?;
        hops::attach(conn, agent, &mut replaced)?;
    }
    let more_replaced = if all {
        not_current.saturating_sub(replaced.len())
    } else {
        0
    };
    let limit = i64::try_from(JOTS_SHOWN).unwrap_or(i64::MAX);
    let (jots, more_jots) = search_jots::of_task(conn, task, limit)?;
    Ok(TaskContents {
        indexed,
        current,
        more,
        not_current,
        replaced,
        more_replaced,
        jots,
        more_jots,
    })
}

/// What taking a task shows of its inside.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TakeContents {
    /// The newest current agreements of the sessions that worked on it.
    pub agreements: Vec<Hit>,
    /// How many more current agreements there are than `agreements` holds.
    pub more_agreements: usize,
    /// The newest current decisions, with the start of their body.
    pub decisions: Vec<Hit>,
    /// How many more current decisions there are than `decisions` holds.
    pub more_decisions: usize,
    /// The newest current memories that are neither decisions nor agreements.
    pub others: Vec<Hit>,
    /// How many more of them there are than `others` holds.
    pub more_others: usize,
}

/// The newest memories of `task` that `filter` takes, with the start of their body, and how many more there are.
fn newest(conn: &Connection, task: &str, filter: &str, shown: usize) -> Result<(Vec<Hit>, usize)> {
    let hits = read_memories(conn, task, filter, NEWEST_FIRST, (BODY_LETTERS, shown))?;
    let more = count(conn, task, filter)?.saturating_sub(hits.len());
    Ok((hits, more))
}

/// Reads what taking the task `task` shows: its agreements, its decisions and, unless it was `already` held, its newest
/// other current memories.
pub(crate) fn read_for_take(conn: &Connection, task: &str, already: bool) -> Result<TakeContents> {
    let agreed = is_agreement("memory");
    let (agreements, more_agreements) = newest(
        conn,
        task,
        &format!("state = 'current' AND kind <> 'decision' AND {agreed}"),
        AGREEMENTS_SHOWN,
    )?;
    let (decisions, more_decisions) = newest(conn, task, DECISIONS, DECISIONS_SHOWN)?;
    let (others, more_others) = if already {
        (Vec::new(), 0)
    } else {
        newest(
            conn,
            task,
            &format!("state = 'current' AND kind <> 'decision' AND NOT {agreed}"),
            OTHERS_SHOWN,
        )?
    };
    Ok(TakeContents {
        agreements,
        more_agreements,
        decisions,
        more_decisions,
        others,
        more_others,
    })
}
