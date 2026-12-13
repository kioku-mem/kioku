//! The memories that the map connects to a search: current memories that do not match the words but name a thing that
//! the words name (rule N: by a mention or by their text), in the place searched. Whatever the caller does not see is
//! left out before anything is counted.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use crate::map_text_read::TextReader;
use crate::pin;
use crate::search::{Hit, Searched, hit_from_row};
use crate::search_things::ThingBlock;
use rusqlite::Connection;

/// The most memories the map brings.
pub const MAX_NEIGHBOURS: usize = 5;

/// A memory that the map connects.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Neighbour {
    /// The memory, with no body.
    pub hit: Hit,
    /// The name of the thing the memory names, one of the things the words name.
    pub thing: String,
}

/// A memory that may name a thing of the search: the memory, the class of its drawer, and the thing.
type Candidate = (Hit, String, i64);

/// The columns of a memory, as `hit_from_row` reads them, and the class of its drawer.
const COLUMNS: &str = "SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, '', 0, m.task, d.class";

/// The current memories in the place searched that do not match the words.
const PLACE: &str = "m.state = 'current' AND m.id NOT IN (SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?1) \
                     AND (CASE ?2 WHEN 1 THEN m.drawer = ?3 WHEN 2 THEN m.task = ?3 \
                     ELSE d.class NOT IN ('personal', 'system') END)";

/// The memories with a live mention of a thing of the search.
fn by_mention(
    conn: &Connection,
    searched: &Searched,
    ids: &[String],
    expression: &str,
) -> Result<Vec<Candidate>> {
    let (one, drawer) = searched.bind();
    let mut statement = conn.prepare(&format!(
        "{COLUMNS}, n.thing FROM mention AS n JOIN memory AS m ON m.id = n.memory JOIN drawer AS d ON d.id = m.drawer \
         WHERE n.thing IN ({}) AND n.retired_at IS NULL AND {PLACE}",
        ids.join(", ")
    ))?;
    let rows = statement
        .query_map((expression, one, drawer), |row| {
            Ok((hit_from_row(row)?, row.get(10)?, row.get(11)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The memories whose text names a thing of the search: the index of words finds the ones that hold a name or an alias
/// of those things, and the catalog of the drawer of each says which of the things its text names.
fn by_text(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
    things: &[ThingBlock],
    expression: &str,
) -> Result<Vec<Candidate>> {
    let ids: Vec<i64> = things.iter().map(|block| block.thing.id).collect();
    let mut reader = TextReader::only(conn, agent, &ids)?;
    let phrases = reader.phrases();
    if phrases.is_empty() {
        return Ok(Vec::new());
    }
    let (one, drawer) = searched.bind();
    let mut statement = conn.prepare(&format!(
        "{COLUMNS}, m.title || char(10) || m.body FROM memory AS m JOIN drawer AS d ON d.id = m.drawer \
         WHERE m.id IN (SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?4) AND {PLACE}"
    ))?;
    let rows = statement
        .query_map((expression, one, drawer, &phrases), |row| {
            Ok((
                hit_from_row(row)?,
                row.get::<_, String>(10)?,
                row.get::<_, String>(11)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut found = Vec::new();
    for (hit, class, text) in rows {
        let Some(memory) = DrawerClass::from_stored(&class) else {
            continue;
        };
        let place = DrawerPlace {
            drawer: &hit.drawer,
            class: memory,
        };
        for named in reader.names(place, &text)? {
            if ids.contains(&named.id) {
                found.push((hit.clone(), class.clone(), named.id));
            }
        }
    }
    Ok(found)
}

/// The memories that name a thing of the search, by a mention or by their text, newest first, at most
/// `MAX_NEIGHBOURS`, each once. A memory that names several of them says the first one the words name.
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
    let ids: Vec<String> = things
        .iter()
        .map(|block| block.thing.id.to_string())
        .collect();
    let mut rows = by_mention(conn, searched, &ids, expression)?;
    rows.extend(by_text(conn, agent, searched, things, expression)?);
    let asked_personal = matches!(searched, Searched::Drawer { .. } | Searched::Task { .. })
        && rows.iter().any(|(_, class, _)| class == "personal");
    let viewer = MapViewer::new(agent, asked_personal);
    let mut chosen: Vec<(Hit, usize)> = Vec::new();
    for (hit, class, thing) in rows {
        let Some(rank) = things.iter().position(|block| block.thing.id == thing) else {
            continue;
        };
        let seen = things.get(rank).is_some_and(|block| {
            DrawerClass::from_stored(&class).is_some_and(|class| {
                let memory = DrawerPlace {
                    drawer: &hit.drawer,
                    class,
                };
                let thing = DrawerPlace {
                    drawer: &block.thing.drawer,
                    class: block.thing.class,
                };
                map_reach(&viewer, &MapRow::Mention { memory, thing })
            })
        });
        if !seen {
            continue;
        }
        match chosen.iter_mut().find(|(other, _)| other.id == hit.id) {
            Some((_, best)) => *best = (*best).min(rank),
            None => chosen.push((hit, rank)),
        }
    }
    chosen.sort_by(|(one, _), (other, _)| {
        (&other.created_at, other.id).cmp(&(&one.created_at, one.id))
    });
    chosen.truncate(MAX_NEIGHBOURS);
    let mut hits: Vec<Hit> = chosen.iter().map(|(hit, _)| hit.clone()).collect();
    pin::attach(conn, &mut hits)?;
    Ok(hits
        .into_iter()
        .zip(chosen)
        .filter_map(|(hit, (_, rank))| {
            things.get(rank).map(|block| Neighbour {
                hit,
                thing: block.thing.name.clone(),
            })
        })
        .collect())
}
