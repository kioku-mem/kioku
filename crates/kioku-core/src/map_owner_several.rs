//! What `merge` and `move` answer when several things have the name that was written: the number, and one line for each thing that can
//! be typed as it is, as one argument of a terminal, and that names that thing and no other.

use crate::error::{Error, Result};
use crate::map_find::FoundThing;
use crate::map_owner::{Ask, Order};
use crate::map_reach::MapViewer;
use crate::map_several::{alone_in_its_drawer, colon_inside, no_kind_line};
use crate::render::{escape_line, shell_word};
use rusqlite::Connection;

/// The line of one thing: `<name>[:<kind>]`, and `@<drawer>` for `merge`, which looks in many drawers. A thing with no kind whose
/// name has a colon inside, or that has the same name as one with a kind in its drawer, has no such line, and gets the one that says so.
fn typed_line(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    order: Order,
    thing: &FoundThing,
) -> Result<String> {
    let colon = colon_inside(&thing.name);
    if thing.kind.is_none() && (colon || !alone_in_its_drawer(conn, viewer, thing)?) {
        return Ok(no_kind_line(thing, colon));
    }
    let mut line = format!("  {}", shell_word(&thing.name));
    if let Some(kind) = &thing.kind {
        line.push(':');
        line.push_str(kind);
    }
    if order == Order::Merge {
        line.push('@');
        line.push_str(&thing.drawer);
    }
    Ok(line)
}

/// The refusal for a name that several things answer to.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn several(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    ask: &Ask<'_>,
    found: &[FoundThing],
) -> Result<Error> {
    let place = match (ask.order, found.first()) {
        (Order::Move, Some(first)) => format!(" in drawer {}", first.drawer),
        _ => String::new(),
    };
    let mut text = format!(
        "'{}' names {} things{place}; say which one you mean:",
        escape_line(ask.written),
        found.len()
    );
    for thing in found {
        text.push('\n');
        text.push_str(&typed_line(conn, viewer, ask.order, thing)?);
    }
    Ok(Error::Refused(text))
}
