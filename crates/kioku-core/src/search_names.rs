//! What each memory found by a search names: the live things it mentions that the caller sees, by their plain names.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use crate::search::Hit;
use rusqlite::Connection;

/// The most things named under one memory.
pub const MAX_NAMES: usize = 8;

/// A thing that a memory names.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Named {
    /// The name as it is stored.
    pub name: String,
    /// The kind, when it has one.
    pub kind: Option<String>,
}

/// The things a memory kept in `place` names, as the viewer sees them: a mention that was retired and a thing that was
/// merged do not count.
fn named_by(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    id: i64,
    place: DrawerPlace<'_>,
) -> Result<Vec<Named>> {
    let mut statement = conn.prepare(
        "SELECT t.name, t.kind, t.drawer, d.class FROM mention AS n JOIN thing AS t ON t.id = n.thing \
         JOIN drawer AS d ON d.id = t.drawer WHERE n.memory = ?1 AND n.retired_at IS NULL AND t.merged_into IS NULL \
         ORDER BY t.plain, t.id",
    )?;
    let rows = statement
        .query_map([id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, drawer, class)| {
            DrawerClass::from_stored(class).is_some_and(|class| {
                let thing = DrawerPlace { drawer, class };
                map_reach(
                    viewer,
                    &MapRow::Mention {
                        memory: place,
                        thing,
                    },
                )
            })
        })
        .map(|(name, kind, _, _)| Named { name, kind })
        .collect())
}

/// Fills in what each current hit names, at most `MAX_NAMES`, and how many more. The personal drawer is seen only for a
/// memory that is in it.
pub(crate) fn attach(conn: &Connection, agent: &AgentInfo, hits: &mut [Hit]) -> Result<()> {
    for hit in hits.iter_mut().filter(|hit| hit.state == "current") {
        let class: String = conn.query_row(
            "SELECT class FROM drawer WHERE id = ?1",
            [&hit.drawer],
            |row| row.get(0),
        )?;
        let Some(class) = DrawerClass::from_stored(&class) else {
            continue;
        };
        let viewer = MapViewer::new(agent, class == DrawerClass::Personal);
        let place = DrawerPlace {
            drawer: &hit.drawer,
            class,
        };
        let mut all = named_by(conn, &viewer, hit.id, place)?;
        hit.more_names = all.len().saturating_sub(MAX_NAMES);
        all.truncate(MAX_NAMES);
        hit.names = all;
    }
    Ok(())
}
