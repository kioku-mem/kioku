//! The one finder of things: it looks in a set of drawers at once, for a plain form and, when one was given, a kind. Every
//! step of the search of a name that a command makes is a call to this function with its own set of drawers.

use crate::error::Result;
use crate::map_reach::{DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach};
use rusqlite::{Connection, OptionalExtension};

/// A thing that was found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FoundThing {
    /// The number of the thing.
    pub id: i64,
    /// The drawer it lives in.
    pub drawer: String,
    /// The class of that drawer.
    pub class: DrawerClass,
    /// The name as it is stored.
    pub name: String,
    /// Its plain form.
    pub plain: String,
    /// Its kind, when it has one.
    pub kind: Option<String>,
    /// The alias by which it was found, when it was found by an alias and not by its name.
    pub via: Option<String>,
}

/// The class of a drawer, or `None` when there is no such drawer.
///
/// # Errors
/// Returns an error when the database cannot be read or holds a class that the program does not know.
pub fn drawer_class(conn: &Connection, drawer: &str) -> Result<Option<DrawerClass>> {
    let stored: Option<String> = conn
        .query_row("SELECT class FROM drawer WHERE id = ?1", [drawer], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(stored.as_deref().and_then(DrawerClass::from_stored))
}

/// The aliases of a thing, each with its plain form, that the viewer is allowed to know (the ones with this plain form when one
/// is given): one that a memory gave must pass the rule of who sees which rows of the map; one that the owner wrote with no
/// memory passes when its thing does.
pub(crate) fn aliases_seen(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    (id, place): (i64, DrawerPlace<'_>),
    plain: Option<&str>,
) -> Result<Vec<(String, String)>> {
    let mut statement = conn.prepare(
        "SELECT a.alias, a.plain, m.drawer, d.class FROM thing_alias AS a \
         LEFT JOIN memory AS m ON m.id = a.memory LEFT JOIN drawer AS d ON d.id = m.drawer \
         WHERE a.thing = ?1 AND (?2 IS NULL OR a.plain = ?2) ORDER BY a.id",
    )?;
    let rows = statement
        .query_map((id, plain), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut seen = Vec::new();
    for (alias, own, drawer, class) in rows {
        let memory = match (
            drawer.as_deref(),
            class.as_deref().and_then(DrawerClass::from_stored),
        ) {
            (Some(drawer), Some(class)) => Some(DrawerPlace { drawer, class }),
            _ => None,
        };
        let row = MapRow::Alias {
            thing: place,
            memory,
        };
        if map_reach(viewer, &row) {
            seen.push((alias, own));
        }
    }
    Ok(seen)
}

/// The alias of a thing with this plain form that the viewer is allowed to know.
pub(crate) fn alias_seen(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    (id, place): (i64, DrawerPlace<'_>),
    plain: &str,
) -> Result<Option<String>> {
    Ok(aliases_seen(conn, viewer, (id, place), Some(plain))?
        .into_iter()
        .next()
        .map(|(alias, _)| alias))
}

/// Which things a search counts, by kind. The kind filters before the name: only what passes it competes for the name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kinds<'a> {
    /// Every thing.
    Any,
    /// The things of this kind.
    Is(&'a str),
    /// The things that have no kind.
    Bare,
}

/// The live things of a drawer that are called like this, by name or by an alias, with the kinds that are asked for.
fn in_drawer(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    place: DrawerPlace<'_>,
    plain: &str,
    kinds: Kinds<'_>,
) -> Result<(Vec<FoundThing>, Vec<FoundThing>)> {
    let mut statement = conn.prepare(
        "SELECT t.id, t.name, t.plain, t.kind FROM thing AS t \
         WHERE t.drawer = ?1 AND t.merged_into IS NULL AND (?3 IS NULL OR t.kind = ?3) AND (?4 = 0 OR t.kind IS NULL) \
         AND (t.plain = ?2 OR EXISTS (SELECT 1 FROM thing_alias AS a WHERE a.thing = t.id AND a.plain = ?2)) \
         ORDER BY t.id",
    )?;
    let (kind, bare) = match kinds {
        Kinds::Any => (None, 0_i64),
        Kinds::Is(kind) => (Some(kind), 0),
        Kinds::Bare => (None, 1),
    };
    let rows = statement
        .query_map((place.drawer, plain, kind, bare), |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let (mut named, mut aliased) = (Vec::new(), Vec::new());
    for (id, name, own, kind) in rows {
        let mut found = FoundThing {
            id,
            drawer: place.drawer.to_owned(),
            class: place.class,
            name,
            plain: own,
            kind,
            via: None,
        };
        if found.plain == plain {
            named.push(found);
        } else if let Some(alias) = alias_seen(conn, viewer, (id, place), plain)? {
            found.via = Some(alias);
            aliased.push(found);
        }
    }
    Ok((named, aliased))
}

/// Finds the live things (not merged) that are called `plain` in a set of drawers, with the kind when one is given.
///
/// The viewer decides what exists: a drawer that the viewer does not see holds nothing, and an alias counts only when
/// its memory and its thing are seen (`map_reach`). The name rules over the alias in the whole set: when some thing is
/// called so, the things that only have it as an alias do not count. A thing found by an alias says which.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub fn find_things(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    drawers: &[&str],
    plain: &str,
    kind: Option<&str>,
) -> Result<Vec<FoundThing>> {
    find_kinds(
        conn,
        viewer,
        drawers,
        plain,
        kind.map_or(Kinds::Any, Kinds::Is),
    )
}

/// `find_things` for the kinds that are asked for: the name rules over the alias among the things that pass the kinds.
pub(crate) fn find_kinds(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    drawers: &[&str],
    plain: &str,
    kinds: Kinds<'_>,
) -> Result<Vec<FoundThing>> {
    let (mut named, mut aliased) = (Vec::new(), Vec::new());
    let mut seen: Vec<&str> = Vec::new();
    for drawer in drawers {
        if seen.contains(drawer) {
            continue;
        }
        seen.push(drawer);
        let Some(class) = drawer_class(conn, drawer)? else {
            continue;
        };
        let place = DrawerPlace { drawer, class };
        if !map_reach(viewer, &MapRow::Thing { place }) {
            continue;
        }
        let (by_name, by_alias) = in_drawer(conn, viewer, place, plain, kinds)?;
        named.extend(by_name);
        aliased.extend(by_alias);
    }
    Ok(if named.is_empty() { aliased } else { named })
}
