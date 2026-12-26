//! The memories that match a search, looked for in the index of each state apart, so that the ones that do not count
//! never weigh on the order of the ones that do.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::memory_index::{ARCHIVED, CURRENT, MemoryIndex, SUPERSEDED};
use crate::search::{Hit, Searched, WHOLE_LETTERS, hit_from_row};
use rusqlite::Connection;

/// What the memories are looked for with.
pub(crate) struct Wanted<'a> {
    /// The caller.
    pub(crate) agent: &'a AgentInfo,
    /// Where to look.
    pub(crate) searched: &'a Searched,
    /// The words, as the index reads them.
    pub(crate) expression: &'a str,
    /// How many memories to return at most.
    pub(crate) limit: usize,
    /// Whether the memories that were put away come too.
    pub(crate) archived: bool,
}

/// Keeps out the memories whose chain of replacements ends in one that was put away: they lead to nothing that counts.
const LEADS_TO_WHAT_COUNTS: &str = " AND m.id NOT IN (WITH RECURSIVE cold(id) AS ( \
     SELECT s.old FROM supersession AS s JOIN memory AS e ON e.id = s.new WHERE e.state = 'archived' \
     UNION SELECT s.old FROM cold JOIN supersession AS s ON s.new = cold.id) SELECT id FROM cold)";

fn matching(index: MemoryIndex, archived: bool) -> String {
    let table = index.table;
    let leads = if archived || table != SUPERSEDED.table {
        ""
    } else {
        LEADS_TO_WHAT_COUNTS
    };
    format!(
        "FROM {table} JOIN memory AS m ON m.id = {table}.rowid \
         WHERE {table} MATCH ?1 \
         AND (CASE ?2 WHEN 1 THEN m.drawer = ?3 WHEN 2 THEN m.task = ?3 \
              ELSE m.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) END) \
         AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?4) \
              OR m.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?4)){leads}"
    )
}

/// The best matches of one index, at most `limit`, and how many there are in all.
fn in_index(
    conn: &Connection,
    wanted: &Wanted<'_>,
    index: MemoryIndex,
    limit: usize,
) -> Result<(Vec<Hit>, i64)> {
    let (level, target) = wanted.searched.bind();
    let caller = &wanted.agent.name;
    let matching = matching(index, wanted.archived);
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) {matching}"),
        (wanted.expression, level, target, caller),
        |row| row.get(0),
    )?;
    if limit == 0 || total == 0 {
        return Ok((Vec::new(), total));
    }
    let first = match wanted.searched {
        Searched::House { first } => first.as_str(),
        _ => "",
    };
    let hits = conn
        .prepare(&format!(
            "SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, \
             substr(m.body, 1, ?6), length(m.body) > ?6, m.task {matching} \
             ORDER BY bm25({}, 3.0, 1.0) * (CASE WHEN m.drawer = ?7 THEN 1.25 ELSE 1.0 END), m.id DESC LIMIT ?5",
            index.table
        ))?
        .query_map(
            (
                wanted.expression,
                level,
                target,
                caller,
                i64::try_from(limit).unwrap_or(i64::MAX),
                i64::try_from(WHOLE_LETTERS).unwrap_or(i64::MAX),
                first,
            ),
            hit_from_row,
        )?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok((hits, total))
}

/// The memories found, at most the limit, and how many match in all. The ones that count today come first. When they
/// leave room, the replaced ones follow, so that an old word still leads to what counts today. The ones that were put
/// away, and what they had replaced, come only when they are asked for; they go before the replaced ones, and up to half
/// of the answer is kept for them.
pub(crate) fn find(conn: &Connection, wanted: &Wanted<'_>) -> Result<(Vec<Hit>, i64)> {
    let (mut hits, mut total) = in_index(conn, wanted, CURRENT, wanted.limit)?;
    if wanted.archived {
        let (mut cold, matched) = in_index(conn, wanted, ARCHIVED, wanted.limit)?;
        let kept = cold.len().min(wanted.limit.div_ceil(2));
        hits.truncate(wanted.limit.saturating_sub(kept));
        cold.truncate(wanted.limit.saturating_sub(hits.len()));
        hits.append(&mut cold);
        total = total.saturating_add(matched);
    }
    let room = wanted.limit.saturating_sub(hits.len());
    let (mut replaced, matched) = in_index(conn, wanted, SUPERSEDED, room)?;
    hits.append(&mut replaced);
    Ok((hits, total.saturating_add(matched)))
}
