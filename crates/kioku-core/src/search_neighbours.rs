//! The memories that the map connects to a search: current memories that do not match the words but name a thing that
//! the words name, or a thing one live cable away from it, in the place searched. Whatever the caller does not see is
//! left out before anything is counted.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::map_cables_rows::seen_cables;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use crate::pin;
use crate::search::{Hit, Searched, hit_from_row};
use crate::search_things::ThingBlock;
use rusqlite::Connection;

/// The most memories the map brings.
pub const MAX_NEIGHBOURS: usize = 5;

/// How a memory is connected: the thing it names and, for a thing one cable away, the cable that joins it to a thing the
/// words name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Via {
    /// The name of the thing the memory names.
    pub thing: String,
    /// For a thing one cable away: whether the cable leaves from it, the kind of the cable and the name of the thing the
    /// words name.
    pub cable: Option<(bool, String, String)>,
}

/// A memory that the map connects.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Neighbour {
    /// The memory, with no body.
    pub hit: Hit,
    /// How it is connected.
    pub via: Via,
}

/// The things that connect, each once and the ones the words name first, with how each one is connected.
fn linked(conn: &Connection, agent: &AgentInfo, things: &[ThingBlock]) -> Result<Vec<(i64, Via)>> {
    let mut found: Vec<(i64, Via)> = things
        .iter()
        .map(|block| {
            let via = Via {
                thing: block.thing.name.clone(),
                cable: None,
            };
            (block.thing.id, via)
        })
        .collect();
    for block in things {
        let viewer = MapViewer::new(agent, block.thing.class == DrawerClass::Personal);
        for row in seen_cables(conn, &viewer, &block.thing)? {
            let (out, other, kind, _, retired, _) = &row.key;
            if *retired || found.iter().any(|(id, _)| id == other) {
                continue;
            }
            let via = Via {
                thing: row.other.0.clone(),
                cable: Some((!*out, kind.clone(), block.thing.name.clone())),
            };
            found.push((*other, via));
        }
    }
    Ok(found)
}

fn place<'a>(drawer: &'a str, class: &str) -> Option<DrawerPlace<'a>> {
    DrawerClass::from_stored(class).map(|class| DrawerPlace { drawer, class })
}

/// The memories connected to the things of a search, at most `MAX_NEIGHBOURS`: first the ones that name a thing the
/// words name, newest first, then in the room left the ones that name a thing a cable away, newest first.
pub(crate) fn find(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
    things: &[ThingBlock],
    expression: &str,
) -> Result<Vec<Neighbour>> {
    if things.is_empty() {
        return Ok(Vec::new());
    }
    let links = linked(conn, agent, things)?;
    let ids: Vec<String> = links.iter().map(|(id, _)| id.to_string()).collect();
    let (one, drawer) = searched.bind();
    let mut statement = conn.prepare(&format!(
        "SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, '', 0, m.task, \
         n.thing, d.class, t.drawer, td.class FROM mention AS n JOIN memory AS m ON m.id = n.memory \
         JOIN drawer AS d ON d.id = m.drawer JOIN thing AS t ON t.id = n.thing JOIN drawer AS td ON td.id = t.drawer \
         WHERE n.thing IN ({}) AND n.retired_at IS NULL AND m.state = 'current' \
         AND m.id NOT IN (SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?1) \
         AND (CASE ?2 WHEN 1 THEN m.drawer = ?3 WHEN 2 THEN m.task = ?3 \
              ELSE d.class NOT IN ('personal', 'system') END) \
         ORDER BY m.created_at DESC, m.id DESC",
        ids.join(", ")
    ))?;
    let rows = statement
        .query_map((expression, one, drawer), |row| {
            Ok((
                hit_from_row(row)?,
                row.get::<_, i64>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, String>(12)?,
                row.get::<_, String>(13)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let asked_personal = matches!(searched, Searched::Drawer { .. } | Searched::Task { .. })
        && rows.iter().any(|(_, _, class, _, _)| class == "personal");
    let viewer = MapViewer::new(agent, asked_personal);
    let mut chosen: Vec<(Hit, usize)> = Vec::new();
    for (hit, thing, class, thing_drawer, thing_class) in rows {
        let seen = place(&hit.drawer, &class)
            .zip(place(&thing_drawer, &thing_class))
            .is_some_and(|(memory, thing)| map_reach(&viewer, &MapRow::Mention { memory, thing }));
        let Some(rank) = links.iter().position(|(id, _)| *id == thing) else {
            continue;
        };
        if !seen {
            continue;
        }
        match chosen.iter_mut().find(|(other, _)| other.id == hit.id) {
            Some((_, best)) => *best = (*best).min(rank),
            None => chosen.push((hit, rank)),
        }
    }
    chosen.sort_by_key(|(_, rank)| links.get(*rank).is_some_and(|(_, via)| via.cable.is_some()));
    chosen.truncate(MAX_NEIGHBOURS);
    let mut hits: Vec<Hit> = chosen.iter().map(|(hit, _)| hit.clone()).collect();
    pin::attach(conn, &mut hits)?;
    Ok(hits
        .into_iter()
        .zip(chosen)
        .filter_map(|(hit, (_, rank))| {
            links.get(rank).map(|(_, via)| Neighbour {
                hit,
                via: via.clone(),
            })
        })
        .collect())
}
