//! What each memory found by a search names (rule N): the live things it mentions and the things its text names, that
//! the caller sees, each once, by their plain names.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::map_plain::plain;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use crate::map_text_read::TextReader;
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

/// A thing named, with its number and its plain name, by which the list is put in order.
type Row = (String, i64, Named);

/// The things a memory kept in `place` mentions, as the viewer sees them: a mention that was retired and a thing that
/// was merged do not count.
fn mentioned_by(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    id: i64,
    place: DrawerPlace<'_>,
) -> Result<Vec<Row>> {
    let mut statement = conn.prepare(
        "SELECT t.plain, t.id, t.name, t.kind, t.drawer, d.class FROM mention AS n JOIN thing AS t ON t.id = n.thing \
         JOIN drawer AS d ON d.id = t.drawer WHERE n.memory = ?1 AND n.retired_at IS NULL AND t.merged_into IS NULL",
    )?;
    let rows = statement
        .query_map([id], |row| {
            Ok((
                (row.get::<_, String>(0)?, row.get::<_, i64>(1)?),
                Named {
                    name: row.get(2)?,
                    kind: row.get(3)?,
                },
                (row.get::<_, String>(4)?, row.get::<_, String>(5)?),
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, (drawer, class))| {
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
        .map(|((plain, id), named, _)| (plain, id, named))
        .collect())
}

/// Fills in what each current hit names by a mention or by its text, each thing once, at most `MAX_NAMES`, and how
/// many more. The personal drawer is seen only for a memory that is in it.
pub(crate) fn attach(conn: &Connection, agent: &AgentInfo, hits: &mut [Hit]) -> Result<()> {
    let mut reader = TextReader::new(conn, agent)?;
    for hit in hits.iter_mut().filter(|hit| hit.state == "current") {
        let (class, text): (String, String) = conn.query_row(
            "SELECT d.class, m.title || char(10) || m.body FROM memory AS m JOIN drawer AS d ON d.id = m.drawer \
             WHERE m.id = ?1",
            [hit.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let Some(class) = DrawerClass::from_stored(&class) else {
            continue;
        };
        let viewer = MapViewer::new(agent, class == DrawerClass::Personal);
        let place = DrawerPlace {
            drawer: &hit.drawer,
            class,
        };
        let mut all = mentioned_by(conn, &viewer, hit.id, place)?;
        for thing in reader.names(place, &text)? {
            if !all.iter().any(|(_, id, _)| *id == thing.id) {
                let named = Named {
                    name: thing.name,
                    kind: thing.kind,
                };
                all.push((plain(&named.name), thing.id, named));
            }
        }
        all.sort_by(|(a, one, _), (b, other, _)| a.cmp(b).then(one.cmp(other)));
        hit.more_names = all.len().saturating_sub(MAX_NAMES);
        hit.names = all
            .into_iter()
            .take(MAX_NAMES)
            .map(|(_, _, named)| named)
            .collect();
    }
    Ok(())
}
