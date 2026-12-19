//! The corrections of a memory of another agent: each copy of it that an agent adopted and then replaced, with the memory
//! that counts today at the end of that copy. They are worked out when the memory is read; nothing is stored for them.

use crate::agent::AgentInfo;
use crate::chain;
use crate::error::Result;
use crate::search::Hit;
use rusqlite::Connection;

/// One agent's correction of a memory of another agent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Correction {
    /// The agent that corrected it: the owner of the copy.
    pub agent: String,
    /// The memory that counts today at the end of the chain of the copy.
    pub id: i64,
    /// The day the copy was replaced, in UTC.
    pub day: String,
    /// Why the copy was replaced, as the agent wrote it.
    pub reason: String,
}

/// The corrections of memory `id` of `owner` that `agent` may see, the oldest copy first. A correction whose memory of
/// today lives in a drawer the agent is not tied to is left out.
pub(crate) fn of_memory(
    conn: &Connection,
    agent: &AgentInfo,
    id: i64,
    owner: &str,
) -> Result<Vec<Correction>> {
    let copies = conn
        .prepare(
            "SELECT c.owner, c.id, substr(s.at, 1, 10), s.reason \
             FROM memory AS c JOIN supersession AS s ON s.old = c.id \
             WHERE c.origin = 'adopted:' || ?2 || '#' || ?1 ORDER BY c.id",
        )?
        .query_map((id, owner), |row| {
            Ok(Correction {
                agent: row.get(0)?,
                id: row.get(1)?,
                day: row.get(2)?,
                reason: row.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut found = Vec::new();
    for mut correction in copies {
        correction.id = chain::today(conn, correction.id)?;
        let drawer = chain::find_any(conn, correction.id)?.drawer;
        if agent.sees(&drawer) && (agent.personal || chain::class_of(conn, &drawer)? != "personal")
        {
            found.push(correction);
        }
    }
    Ok(found)
}

/// Fills in the corrections of every hit and moves each corrected hit to just after the last of its corrections that is
/// among the hits.
pub(crate) fn attach(conn: &Connection, agent: &AgentInfo, hits: &mut Vec<Hit>) -> Result<()> {
    for hit in hits.iter_mut() {
        hit.corrected = of_memory(conn, agent, hit.id, &hit.owner)?;
    }
    let ids: Vec<i64> = hits.iter().map(|hit| hit.id).collect();
    let mut placed: Vec<(usize, bool, usize, Hit)> = hits
        .drain(..)
        .enumerate()
        .map(|(index, hit)| {
            let after = hit
                .corrected
                .iter()
                .filter_map(|correction| ids.iter().position(|id| *id == correction.id))
                .max();
            (after.unwrap_or(index), after.is_some(), index, hit)
        })
        .collect();
    placed.sort_by_key(|(at, moved, index, _)| (*at, *moved, *index));
    hits.extend(placed.into_iter().map(|(_, _, _, hit)| hit));
    Ok(())
}
