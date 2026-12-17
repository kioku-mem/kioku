//! The memories of the common areas that match a search from a drawer: the current ones that hang from an area that is
//! common to the drawer and were not printed above as hits, best first, three at most, with how many more there are.

use crate::agent::AgentInfo;
use crate::common_memories::reached;
use crate::error::Result;
use crate::search::{BODY_LETTERS, Hit, Searched, hit_from_row};
use rusqlite::Connection;

/// The most memories the block of what is common shows.
pub const COMMON_ROWS: usize = 3;

/// A memory found in a common area, and the area it comes from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommonHit {
    /// The memory; it says no task.
    pub hit: Hit,
    /// The id of the area.
    pub area: String,
    /// The short name of the area.
    pub name: String,
}

/// The block of what is common in the answer to a search.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CommonFound {
    /// The memories, best first.
    pub hits: Vec<CommonHit>,
    /// How many more match than are in `hits`, leaving out the ones printed above as hits.
    pub more: usize,
    /// How many different areas all the memories that match come from, the ones shown and the others.
    pub areas: usize,
    /// The drawer that was searched.
    pub drawer: String,
}

/// The rows of the block: the current memories of an area that match, but the ones in `printed`.
/// How many matched past the ones shown: `total` as the database counted it, `shown` the ones kept.
pub(crate) fn more_after(total: i64, shown: usize) -> usize {
    usize::try_from(total).unwrap_or(0).saturating_sub(shown)
}

fn rows_from(printed: &[Hit]) -> String {
    let ids: Vec<String> = printed.iter().map(|hit| hit.id.to_string()).collect();
    format!(
        "FROM memory_fts JOIN memory AS m ON m.id = memory_fts.rowid JOIN reached AS r ON r.id = m.task \
         WHERE memory_fts MATCH :terms AND m.state = 'current' AND m.drawer = r.drawer AND m.id NOT IN ({})",
        ids.join(", ")
    )
}

/// Looks for the words in the common areas of the drawer that was searched, or of the drawer of the folder when the search
/// started there, leaving out the memories in `printed`. A search of the whole house or of a task has no block.
pub(crate) fn find(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
    expression: &str,
    printed: &[Hit],
) -> Result<CommonFound> {
    let (Searched::Drawer { id } | Searched::House { first: id }) = searched else {
        return Ok(CommonFound::default());
    };
    let from = rows_from(printed);
    let letters = i64::try_from(BODY_LETTERS).unwrap_or(i64::MAX);
    let shown = i64::try_from(COMMON_ROWS).unwrap_or(i64::MAX);
    let mut statement = conn.prepare(&format!(
        "{} SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, \
         substr(m.body, 1, :letters), length(m.body) > :letters, m.task, r.area, \
         (SELECT coalesce(name, '') FROM task WHERE id = r.area) {from} \
         ORDER BY bm25(memory_fts, 3.0, 1.0), m.id DESC LIMIT :shown",
        reached()
    ))?;
    let hits = statement
        .query_map(
            &[
                (":drawer", id as &dyn rusqlite::ToSql),
                (":caller", &agent.name),
                (":terms", &expression),
                (":letters", &letters),
                (":shown", &shown),
            ],
            |row| {
                let mut hit = hit_from_row(row)?;
                hit.task = None;
                Ok(CommonHit {
                    hit,
                    area: row.get(10)?,
                    name: row.get(11)?,
                })
            },
        )?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let (total, areas): (i64, i64) = conn.query_row(
        &format!(
            "{} SELECT count(*), count(DISTINCT r.area) {from}",
            reached()
        ),
        &[
            (":drawer", id as &dyn rusqlite::ToSql),
            (":caller", &agent.name),
            (":terms", &expression),
        ],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let more = more_after(total, hits.len());
    Ok(CommonFound {
        hits,
        more,
        areas: usize::try_from(areas).unwrap_or(0),
        drawer: id.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_is_the_count_past_the_shown_and_never_below_none() {
        assert_eq!(more_after(7, 5), 2);
        assert_eq!(more_after(5, 5), 0);
        assert_eq!(more_after(3, 5), 0);
        assert_eq!(more_after(-1, 0), 0);
    }
}
