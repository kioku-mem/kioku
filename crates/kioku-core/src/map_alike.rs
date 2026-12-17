//! The live things that look like a name, in a set of drawers, for who looks. A thing looks like a name as much as the most alike of
//! its plain form and of its aliases that the viewer is allowed to know; what is shown of it is its own name. This is not the finder
//! of things: a thing that is called like the name is the thing, and the finder gives it.

use crate::error::Result;
use crate::map_find::{FoundThing, drawer_class};
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use crate::map_similar::{Overlap, more_alike, overlap, shown_when_missing, stops_creation};
use crate::render::{escape_line, kind_said};
use rusqlite::Connection;
use std::cmp::Ordering;
use std::collections::HashMap;

/// How many alike things are listed before the rest are only counted.
pub(crate) const LISTED: usize = 5;

/// The floor that a name has to reach to count as alike.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Floor {
    /// 9 of 20: what stops the creation of a thing.
    Stops,
    /// 1 of 5: what is shown when a name is not found.
    Shows,
}

impl Floor {
    fn reached(self, count: Overlap) -> bool {
        match self {
            Self::Stops => stops_creation(count),
            Self::Shows => shown_when_missing(count),
        }
    }
}

/// The things and aliases that count: the ones with a number up to these. What an order wrote itself has a higher number.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Until {
    /// The last thing that counts.
    pub(crate) thing: i64,
    /// The last alias that counts.
    pub(crate) alias: i64,
}

impl Until {
    /// Everything counts.
    pub(crate) const ALL: Self = Self {
        thing: i64::MAX,
        alias: i64::MAX,
    };
}

/// What is asked: where to look, for which plain name, up to which floor.
pub(crate) struct Look<'a> {
    /// The drawers to look in; one that the viewer does not see holds nothing.
    pub(crate) drawers: &'a [&'a str],
    /// The plain form of the name.
    pub(crate) plain: &'a str,
    /// The floor that has to be reached.
    pub(crate) floor: Floor,
    /// What counts.
    pub(crate) until: Until,
    /// A drawer and a plain form: the thing of that drawer with that plain form is left out.
    pub(crate) leave_out: Option<(&'a str, &'a str)>,
}

/// A thing that looks like the name, with the count of its most alike name.
#[derive(Clone, Debug)]
pub(crate) struct Alike {
    /// The thing.
    pub(crate) thing: FoundThing,
    /// The trigrams it shares with the name and the trigrams that either has.
    pub(crate) count: Overlap,
}

/// The plain forms of the aliases of the live things of a drawer that the viewer is allowed to know, by thing.
fn aliases_of(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    place: DrawerPlace<'_>,
    until: Until,
) -> Result<HashMap<i64, Vec<String>>> {
    let mut statement = conn.prepare(
        "SELECT a.thing, a.plain, m.drawer, d.class FROM thing_alias AS a \
         JOIN thing AS t ON t.id = a.thing LEFT JOIN memory AS m ON m.id = a.memory \
         LEFT JOIN drawer AS d ON d.id = m.drawer \
         WHERE t.drawer = ?1 AND t.merged_into IS NULL AND a.id <= ?2 ORDER BY a.id",
    )?;
    let rows = statement
        .query_map((place.drawer, until.alias), |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut by_thing: HashMap<i64, Vec<String>> = HashMap::new();
    for (thing, plain, drawer, class) in rows {
        let memory = match (
            drawer.as_deref(),
            class.as_deref().and_then(DrawerClass::from_stored),
        ) {
            (Some(drawer), Some(class)) => Some(DrawerPlace { drawer, class }),
            _ => None,
        };
        if map_reach(
            viewer,
            &MapRow::Alias {
                thing: place,
                memory,
            },
        ) {
            by_thing.entry(thing).or_default().push(plain);
        }
    }
    Ok(by_thing)
}

/// The most alike count of a name against the plain form of a thing and its aliases.
fn best(plain: &str, own: &str, aliases: &[String]) -> Overlap {
    let mut best = overlap(plain, own);
    for alias in aliases {
        let count = overlap(plain, alias);
        if more_alike(count, best) == Ordering::Greater {
            best = count;
        }
    }
    best
}

/// The things of one drawer that reach the floor.
fn in_drawer(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    place: DrawerPlace<'_>,
    look: &Look<'_>,
) -> Result<Vec<Alike>> {
    let aliases = aliases_of(conn, viewer, place, look.until)?;
    let mut statement = conn.prepare(
        "SELECT id, name, plain, kind FROM thing WHERE drawer = ?1 AND merged_into IS NULL AND id <= ?2 ORDER BY id",
    )?;
    let rows = statement
        .query_map((place.drawer, look.until.thing), |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut alike = Vec::new();
    for (id, name, own, kind) in rows {
        if look.leave_out == Some((place.drawer, own.as_str())) {
            continue;
        }
        let names = aliases.get(&id).map_or(&[][..], Vec::as_slice);
        let count = best(look.plain, &own, names);
        if look.floor.reached(count) {
            alike.push(Alike {
                thing: FoundThing {
                    id,
                    drawer: place.drawer.to_owned(),
                    class: place.class,
                    name,
                    plain: own,
                    kind,
                    via: None,
                },
                count,
            });
        }
    }
    Ok(alike)
}

/// The live things that look like the name in the drawers, the most alike first; at the same count by plain form, and then by
/// number. A drawer that the viewer does not see holds nothing.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn alike_things(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    look: &Look<'_>,
) -> Result<Vec<Alike>> {
    let mut found = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for drawer in look.drawers {
        if seen.contains(drawer) {
            continue;
        }
        seen.push(drawer);
        let Some(class) = drawer_class(conn, drawer)? else {
            continue;
        };
        let place = DrawerPlace { drawer, class };
        if map_reach(viewer, &MapRow::Thing { place }) {
            found.extend(in_drawer(conn, viewer, place, look)?);
        }
    }
    found.sort_by(|first, second| {
        more_alike(second.count, first.count)
            .then_with(|| first.thing.plain.cmp(&second.thing.plain))
            .then_with(|| first.thing.id.cmp(&second.thing.id))
    });
    Ok(found)
}

/// One thing as the answers write it: its stored name, its kind or `no kind`, and its drawer.
pub(crate) fn describe(thing: &FoundThing) -> String {
    format!(
        "{} | {} | drawer {}",
        escape_line(&thing.name),
        kind_said(thing.kind.as_deref()),
        thing.drawer
    )
}

/// The first alike things, at most `LISTED`, each on a line that starts with `lead` and `word`, and `and <k> more` with the
/// count of those that are left out.
pub(crate) fn listed(alike: &[Alike], (lead, word): (&str, &str)) -> Vec<String> {
    let mut lines: Vec<String> = alike
        .iter()
        .take(LISTED)
        .map(|one| format!("{lead}{word}{}", describe(&one.thing)))
        .collect();
    let more = alike.len().saturating_sub(LISTED);
    if more > 0 {
        lines.push(format!("{lead}and {more} more"));
    }
    lines
}
