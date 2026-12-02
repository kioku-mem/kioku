//! Reading the cables of a thing as the viewer sees them: each cable of the database with the thing on its other side and the
//! memories it names, kept only when the viewer sees it, with the memory that denied it looked at like any other memory.

use crate::error::Result;
use crate::map_cables::Retirement;
use crate::map_find::FoundThing;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use rusqlite::Connection;

/// What a cable is joined by, for a thing: the other thing, the kind and the way, the state, whether it is retired and the memory
/// that denied it.
pub(crate) type Key = (bool, i64, String, String, bool, Option<i64>);

pub(crate) struct Row {
    pub(crate) key: Key,
    pub(crate) other: (String, Option<String>),
    pub(crate) day: String,
    pub(crate) id: i64,
    pub(crate) origin: String,
    pub(crate) retired: Option<Retirement>,
}

fn place<'a>(drawer: &'a str, class: &str) -> Option<DrawerPlace<'a>> {
    DrawerClass::from_stored(class).map(|class| DrawerPlace { drawer, class })
}

fn mark(state: &str) -> String {
    match state {
        "current" => String::new(),
        other => format!(" ({other})"),
    }
}

/// A cable as the database holds it, with the thing on the other side and the memories it names.
struct Raw {
    pub(crate) id: i64,
    out: bool,
    kind: String,
    state: String,
    pub(crate) day: String,
    other: (i64, String, Option<String>, String, String),
    memory: Option<i64>,
    paper: Option<String>,
    source: Option<(String, String, String)>,
    retired: Option<(String, String, Option<i64>)>,
    denying: Option<(String, String)>,
}

fn pair(first: Option<String>, second: Option<String>) -> Option<(String, String)> {
    first.zip(second)
}

fn raw_cables(conn: &Connection, thing: i64) -> Result<Vec<Raw>> {
    let mut statement = conn.prepare(
        "SELECT c.id, c.from_thing = ?1, c.kind, c.state, c.said_on, o.id, o.name, o.kind, o.drawer, od.class, c.memory, c.paper, \
         m.drawer, md.class, m.state, c.retired_at, c.retired_by, c.retired_from, rm.drawer, rmd.class FROM cable AS c \
         JOIN thing AS o ON o.id = CASE WHEN c.from_thing = ?1 THEN c.to_thing ELSE c.from_thing END \
         JOIN drawer AS od ON od.id = o.drawer LEFT JOIN memory AS m ON m.id = c.memory LEFT JOIN drawer AS md ON md.id = m.drawer \
         LEFT JOIN memory AS rm ON rm.id = c.retired_from LEFT JOIN drawer AS rmd ON rmd.id = rm.drawer \
         WHERE c.from_thing = ?1 OR c.to_thing = ?1 ORDER BY c.id",
    )?;
    let rows = statement
        .query_map([thing], |row| {
            let source = match (row.get(12)?, row.get(13)?, row.get(14)?) {
                (Some(drawer), Some(class), Some(state)) => Some((drawer, class, state)),
                _ => None,
            };
            let retired = match (row.get(15)?, row.get(16)?) {
                (Some(at), Some(by)) => Some((at, by, row.get(17)?)),
                _ => None,
            };
            Ok(Raw {
                id: row.get(0)?,
                out: row.get(1)?,
                kind: row.get(2)?,
                state: row.get(3)?,
                day: row.get(4)?,
                other: (
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                ),
                memory: row.get(10)?,
                paper: row.get(11)?,
                source,
                retired,
                denying: pair(row.get(18)?, row.get(19)?),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Whether the viewer sees the memory that denied a cable, as a memory of that cable.
fn denial_seen(
    viewer: &MapViewer<'_>,
    (from, to): (DrawerPlace<'_>, DrawerPlace<'_>),
    denying: Option<&(String, String)>,
) -> bool {
    denying
        .and_then(|(drawer, class)| place(drawer, class))
        .is_some_and(|memory| {
            map_reach(
                viewer,
                &MapRow::Cable {
                    from,
                    to,
                    memory: Some(memory),
                },
            )
        })
}

fn seen_rows(viewer: &MapViewer<'_>, found: &FoundThing, raw: Vec<Raw>) -> Vec<Row> {
    let own = DrawerPlace {
        drawer: &found.drawer,
        class: found.class,
    };
    let mut rows = Vec::new();
    for cable in raw {
        let (other_id, name, other_kind, drawer, class) = cable.other;
        let Some(other) = place(&drawer, &class) else {
            continue;
        };
        let ends = if cable.out {
            (own, other)
        } else {
            (other, own)
        };
        let memory_place = cable
            .source
            .as_ref()
            .and_then(|(drawer, class, _)| place(drawer, class));
        if cable.memory.is_some() && memory_place.is_none() {
            continue;
        }
        let row = MapRow::Cable {
            from: ends.0,
            to: ends.1,
            memory: memory_place,
        };
        if !map_reach(viewer, &row) {
            continue;
        }
        let origin = match (cable.memory, cable.paper, &cable.source) {
            (Some(number), _, Some((_, _, state))) => format!("#{number}{}", mark(state)),
            (None, Some(path), _) => format!("paper {path}"),
            _ => continue,
        };
        let denied = cable
            .retired
            .as_ref()
            .and_then(|(_, _, from)| *from)
            .filter(|_| denial_seen(viewer, ends, cable.denying.as_ref()));
        rows.push(Row {
            key: (
                cable.out,
                other_id,
                cable.kind,
                cable.state,
                cable.retired.is_some(),
                denied,
            ),
            other: (name, other_kind),
            day: cable.day,
            id: cable.id,
            origin,
            retired: cable.retired.map(|(at, by, _)| Retirement {
                day: at.chars().take(10).collect(),
                by,
                from: denied,
            }),
        });
    }
    rows
}

/// The cables of a thing that the viewer sees, in the order of their numbers.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn seen_cables(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    found: &FoundThing,
) -> Result<Vec<Row>> {
    Ok(seen_rows(viewer, found, raw_cables(conn, found.id)?))
}
