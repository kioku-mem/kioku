//! What the commands of the map answer when a drawer is not seen and when a name has several things behind it. The two
//! answers say only what the caller may know: no list of drawers has the personal one or the internal one, and a thing is
//! named only when it was found, which means that it is seen.

use crate::error::{Error, Result};
use crate::map_find::FoundThing;
use crate::map_reach::{DrawerClass, DrawerPlace, MapViewer};
use crate::render::escape_line;
use rusqlite::Connection;

/// The ids of the drawers that the viewer sees and that can be named with `@`: the house first, then the others by id, and
/// never the personal drawer or the internal one.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub fn drawers_named(conn: &Connection, viewer: &MapViewer<'_>) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT id, class FROM drawer WHERE class NOT IN ('personal', 'system') \
         ORDER BY CASE class WHEN 'home' THEN 0 ELSE 1 END, id",
    )?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter(|(id, class)| {
            DrawerClass::from_stored(class)
                .is_some_and(|class| viewer.sees(DrawerPlace { drawer: id, class }))
        })
        .map(|(id, _)| id)
        .collect())
}

/// The refusal for a drawer that does not exist or that the viewer does not see: both are answered the same, with what the
/// caller wrote and the drawers the viewer sees (`none` when it sees no drawer that can be named).
///
/// # Errors
/// Returns an error when the database cannot be read.
pub fn unknown_drawer(conn: &Connection, viewer: &MapViewer<'_>, typed: &str) -> Result<Error> {
    let list = drawers_named(conn, viewer)?;
    let seen = if list.is_empty() {
        "none".to_owned()
    } else {
        list.join(", ")
    };
    Ok(Error::Refused(format!(
        "unknown drawer '{}': there is no drawer with that name or alias; the drawers you see: {seen}",
        escape_line(typed)
    )))
}

/// A thing as the answers write it: its name, `:<kind>` when it has one, and its drawer unless it is the one that does not
/// need saying.
#[must_use]
pub fn thing_label(found: &FoundThing, unsaid_drawer: Option<&str>) -> String {
    let mut label = escape_line(&found.name);
    if let Some(kind) = &found.kind {
        label.push(':');
        label.push_str(kind);
    }
    if unsaid_drawer != Some(found.drawer.as_str()) {
        label.push_str(" (drawer ");
        label.push_str(&found.drawer);
        label.push(')');
    }
    label
}

/// The refusal for a name that several things answer to. When the kinds differ and none was asked for, a kind tells them
/// apart, so the answer asks for it and names each as `<name>:<kind>`. When they have the same kind (an alias that two things
/// were given), the kind does not tell them apart: the answer does not ask for it and says to name one by its own name.
/// `unsaid_drawer` is the drawer that needs no saying: the one of the memory for `wire`, none for `kioku thing`.
#[must_use]
pub fn several_things(
    typed: &str,
    found: &[FoundThing],
    asked_kind: Option<&str>,
    unsaid_drawer: Option<&str>,
) -> Error {
    let list = found
        .iter()
        .map(|thing| thing_label(thing, unsaid_drawer))
        .collect::<Vec<_>>()
        .join(", ");
    let kinds_differ = found
        .iter()
        .any(|thing| thing.kind != found.first().and_then(|first| first.kind.clone()));
    let typed = escape_line(typed);
    if asked_kind.is_none() && kinds_differ {
        return Error::Refused(format!(
            "'{typed}' needs a kind: there are several ({list}); say it as <name>:<kind>"
        ));
    }
    Error::Refused(format!(
        "'{typed}' is the name or an alias of several things ({list}); say one of them by its own name"
    ))
}
