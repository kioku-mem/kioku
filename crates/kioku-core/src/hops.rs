//! What lies one hop from a memory found by a search: the memory that replaced it and the ones linked to it.

use crate::agent::AgentInfo;
use crate::chain;
use crate::error::Result;
use crate::search::Hit;
use rusqlite::Connection;

/// The most hops shown under one memory.
pub const MAX_HOPS: usize = 5;

/// The kind of a hop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HopKind {
    /// The memory that replaced the one found.
    SupersededBy,
    /// A memory joined to the one found with "see also".
    SeeAlso,
}

/// One memory a hop away.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hop {
    /// What the hop is.
    pub kind: HopKind,
    /// The number of the memory.
    pub id: i64,
    /// Its title, as written.
    pub title: String,
    /// Its drawer, when a "see also" leads to a memory of another drawer than the one found.
    pub drawer: Option<String>,
}

fn visible(agent: &AgentInfo, drawer: &str) -> bool {
    agent.drawers.is_empty() || agent.drawers.iter().any(|tied| tied == drawer)
}

/// The memories a hop away from `id`, which lives in `home`, that `agent` may be shown. The personal drawer is shown
/// only when the memory itself is in it, so a common memory never leads to a personal one.
fn hops_of(
    conn: &Connection,
    agent: &AgentInfo,
    id: i64,
    home: &str,
    personal_ok: bool,
) -> Result<Vec<Hop>> {
    let mut found = Vec::new();
    for (kind, sql) in [
        (
            HopKind::SupersededBy,
            "SELECT m.id, m.title, m.drawer, d.class FROM supersession AS s JOIN memory AS m ON m.id = s.new \
             JOIN drawer AS d ON d.id = m.drawer WHERE s.old = ?1 ORDER BY m.id",
        ),
        (
            HopKind::SeeAlso,
            "SELECT m.id, m.title, m.drawer, d.class FROM link AS l \
             JOIN memory AS m ON m.id = CASE WHEN l.a = ?1 THEN l.b ELSE l.a END \
             JOIN drawer AS d ON d.id = m.drawer WHERE l.a = ?1 OR l.b = ?1 ORDER BY m.id",
        ),
    ] {
        let rows = conn
            .prepare(sql)?
            .query_map([id], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?
            .collect::<std::result::Result<Vec<(i64, String, String, String)>, _>>()?;
        for (other, title, drawer, class) in rows {
            if visible(agent, &drawer) && (personal_ok || class != "personal") {
                let elsewhere = kind == HopKind::SeeAlso && drawer != home;
                found.push(Hop {
                    kind,
                    id: other,
                    title,
                    drawer: elsewhere.then_some(drawer),
                });
            }
        }
    }
    Ok(found)
}

/// Fills in the hops of every hit, as `agent` sees them, and the memory that counts today for a replaced one.
pub(crate) fn attach(conn: &Connection, agent: &AgentInfo, hits: &mut [Hit]) -> Result<()> {
    for hit in hits {
        let personal_ok = chain::class_of(conn, &hit.drawer)? == "personal";
        let mut all = hops_of(conn, agent, hit.id, &hit.drawer, personal_ok)?;
        hit.more_hops = all.len().saturating_sub(MAX_HOPS);
        all.truncate(MAX_HOPS);
        hit.hops = all;
        if hit.state == "superseded" {
            let now = chain::today(conn, hit.id)?;
            if now != hit.id {
                hit.valid_today = Some(now);
            }
        }
    }
    Ok(())
}
