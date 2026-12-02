//! Seeing a thing: it is found by a name in the places that the scope names, and what is shown of it (its aliases and the memories
//! that talk about it) is what the caller is allowed to see. The map is asked twice with the same rule of who sees what: to find the
//! thing, with the drawer that was asked for, and to show it, with whether the thing found is personal.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::error::Result;
use crate::map_cables::{Cables, cables_of};
use crate::map_find::{FoundThing, find_things};
use crate::map_name::ThingName;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use crate::map_scope::{Looking, locate};
use crate::map_several::{all_cables_order, nothing, several};
use crate::search::Scope;
use rusqlite::Connection;

/// How many memories of a thing are shown.
pub const MEMORIES_SHOWN: usize = 5;

/// What is asked: a name and where to look for it.
#[derive(Clone, Copy, Debug)]
pub struct ThingAsk<'a> {
    /// The name, as the lower layer of the reader of names reads it.
    pub name: &'a ThingName,
    /// Where to look.
    pub scope: Scope<'a>,
    /// Whether to show all the cables of the thing, the retired ones too and with no limit.
    pub all_cables: bool,
}

/// A memory that talks about a thing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryLine {
    /// The number of the memory.
    pub id: i64,
    /// The day it was saved, as `yyyy-mm-dd`.
    pub day: String,
    /// The drawer it is kept in.
    pub drawer: String,
    /// The title, as written.
    pub title: String,
    /// `current`, `superseded` or `archived`.
    pub state: String,
}

/// A thing as it is shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThingView {
    /// The name as it is stored.
    pub name: String,
    /// The kind, when it has one.
    pub kind: Option<String>,
    /// The drawer it lives in.
    pub drawer: String,
    /// Whether the owner fixed it.
    pub fixed: bool,
    /// The aliases that the caller sees, by their plain form.
    pub aliases: Vec<String>,
    /// The cables that the caller sees.
    pub cables: Cables,
    /// The order that shows all of its cables, when it can be typed as it is.
    pub cables_order: Option<String>,
    /// How many memories talk about it that the caller sees.
    pub memories_seen: usize,
    /// The newest of them, at most `MEMORIES_SHOWN`.
    pub memories: Vec<MemoryLine>,
}

fn memory_place<'a>(drawer: Option<&'a str>, class: Option<&str>) -> Option<DrawerPlace<'a>> {
    match (drawer, class.and_then(DrawerClass::from_stored)) {
        (Some(drawer), Some(class)) => Some(DrawerPlace { drawer, class }),
        _ => None,
    }
}

fn aliases_of(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    thing: (i64, DrawerPlace<'_>),
) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT a.alias, m.drawer, d.class FROM thing_alias AS a \
         LEFT JOIN memory AS m ON m.id = a.memory LEFT JOIN drawer AS d ON d.id = m.drawer \
         WHERE a.thing = ?1 ORDER BY a.plain, a.id",
    )?;
    let rows = statement
        .query_map([thing.0], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, drawer, class)| {
            let row = MapRow::Alias {
                thing: thing.1,
                memory: memory_place(drawer.as_deref(), class.as_deref()),
            };
            map_reach(viewer, &row)
        })
        .map(|(alias, _, _)| alias)
        .collect())
}

/// The memories that talk about the thing and are seen, newest first: how many, and the first `MEMORIES_SHOWN`. A mention that was
/// retired does not count. The limit is put after the rows that are not seen are gone.
fn memories_of(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    thing: (i64, DrawerPlace<'_>),
) -> Result<(usize, Vec<MemoryLine>)> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.created_at, m.drawer, d.class, m.title, m.state FROM mention AS n \
         JOIN memory AS m ON m.id = n.memory JOIN drawer AS d ON d.id = m.drawer \
         WHERE n.thing = ?1 AND n.retired_at IS NULL ORDER BY m.created_at DESC, m.id DESC",
    )?;
    let rows = statement
        .query_map([thing.0], |row| {
            Ok((
                MemoryLine {
                    id: row.get(0)?,
                    day: row.get::<_, String>(1)?.chars().take(10).collect(),
                    drawer: row.get(2)?,
                    title: row.get(4)?,
                    state: row.get(5)?,
                },
                row.get::<_, String>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let seen: Vec<MemoryLine> = rows
        .into_iter()
        .filter(|(line, class)| {
            memory_place(Some(&line.drawer), Some(class)).is_some_and(|memory| {
                map_reach(
                    viewer,
                    &MapRow::Mention {
                        memory,
                        thing: thing.1,
                    },
                )
            })
        })
        .map(|(line, _)| line)
        .collect();
    let total = seen.len();
    Ok((total, seen.into_iter().take(MEMORIES_SHOWN).collect()))
}

fn view_of(
    conn: &Connection,
    agent: &AgentInfo,
    found: &FoundThing,
    all_cables: bool,
) -> Result<ThingView> {
    let viewer = MapViewer::new(agent, found.class == DrawerClass::Personal);
    let place = DrawerPlace {
        drawer: &found.drawer,
        class: found.class,
    };
    let fixed: bool =
        conn.query_row("SELECT fixed FROM thing WHERE id = ?1", [found.id], |row| {
            row.get(0)
        })?;
    let aliases = aliases_of(conn, &viewer, (found.id, place))?;
    let cables = cables_of(conn, &viewer, found, all_cables)?;
    let cables_order = all_cables_order(conn, &viewer, found)?;
    let (memories_seen, memories) = memories_of(conn, &viewer, (found.id, place))?;
    Ok(ThingView {
        name: found.name.clone(),
        kind: found.kind.clone(),
        drawer: found.drawer.clone(),
        fixed,
        aliases,
        cables,
        cables_order,
        memories_seen,
        memories,
    })
}

/// The things that answer to the name: the first step of the places that has any.
fn search(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    looking: &Looking,
    name: &ThingName,
) -> Result<Vec<FoundThing>> {
    for step in &looking.steps {
        let drawers: Vec<&str> = step.iter().map(String::as_str).collect();
        let found = find_things(conn, viewer, &drawers, &name.plain, name.kind)?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

impl Store {
    /// Shows the thing that a name stands for, for `caller`: its name, kind, drawer, aliases and memories. It only reads.
    ///
    /// The thing is looked for in the drawer of the folder, in the one asked for or in every drawer, and in `home` after a single
    /// drawer. Whatever is shown of it is what the caller sees: the aliases and memories are filtered by the rule of the map, with
    /// the personal drawer asked for only when the thing found is personal.
    ///
    /// # Errors
    /// Returns a refusal when the caller is not registered, when the drawer is not known or not seen, when no thing answers to the
    /// name and when several do; and an error when the database cannot be read.
    pub fn thing(&self, caller: &str, ask: &ThingAsk<'_>) -> Result<ThingView> {
        let agent = self.agent(caller)?;
        let looking = locate(&self.conn, &agent, ask.scope)?;
        let viewer = MapViewer::new(&agent, looking.asked_personal);
        let found = search(&self.conn, &viewer, &looking, ask.name)?;
        match found.as_slice() {
            [] => Err(nothing(&self.conn, &viewer, &looking, ask.name)?),
            [one] => view_of(&self.conn, &agent, one, ask.all_cables),
            _ => Err(several(&self.conn, &viewer, ask.name, &found, &looking)?),
        }
    }
}
