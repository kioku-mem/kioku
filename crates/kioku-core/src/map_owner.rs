//! Finding the thing that a command of the owner names (`merge` and `move`). The finder is the one of every command of the map, over
//! the set of drawers that the command looks in; what is added here is the owner's view (every drawer but the internal one) and one
//! rule that only these commands have: a name that is only that of a thing that was merged does not lead to the thing that stayed,
//! because these commands cannot be undone.

use crate::agent::AgentInfo;
use crate::drawer;
use crate::error::{Error, Result};
use crate::map_find::{FoundThing, Kinds, drawer_class, find_kinds};
use crate::map_name::ThingName;
use crate::map_owner_several::several;
use crate::map_reach::{DrawerClass, MapViewer};
use crate::map_reject::{drawers_named, unknown_drawer};
use crate::render::escape_line;
use rusqlite::{Connection, OptionalExtension};

/// Which command asks, which decides how the answers end and what a line of a list holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Order {
    /// `kioku admin thing merge`.
    Merge,
    /// `kioku admin thing move`.
    Move,
}

impl Order {
    /// What the refusal for a merged thing tells to do.
    fn ending(self) -> &'static str {
        match self {
            Self::Merge => "use that one",
            Self::Move => "it is not moved",
        }
    }
}

/// The drawers that a name is looked in and how the answers say it.
pub(crate) struct Where {
    /// The ids of the drawers.
    pub(crate) drawers: Vec<String>,
    /// Where the search looked, as `drawer <id>` or the words for every drawer that can be named.
    pub(crate) said: String,
    /// Whether the personal drawer is the one that was asked for, which is the only way to look in it.
    pub(crate) personal: bool,
}

/// What a command asks to find.
pub(crate) struct Ask<'a> {
    /// The command.
    pub(crate) order: Order,
    /// The text as it was written, for the answers.
    pub(crate) written: &'a str,
    /// The name as the reader of names read it.
    pub(crate) name: &'a ThingName,
    /// Where to look.
    pub(crate) place: &'a Where,
}

/// A drawer that the owner can name, by its id or an alias: the internal one is never found.
///
/// # Errors
/// The refusal for a drawer that does not exist, with the drawers that can be named.
pub(crate) fn drawer_named(
    conn: &Connection,
    owner: &AgentInfo,
    typed: &str,
) -> Result<(String, DrawerClass)> {
    let found = match drawer::lookup(conn, typed)? {
        Some(id) => drawer_class(conn, &id)?.map(|class| (id, class)),
        None => None,
    };
    match found {
        Some(chosen) => Ok(chosen),
        None => Err(unknown_drawer(conn, &MapViewer::new(owner, false), typed)?),
    }
}

/// The places that a name written with a drawer or without it is looked in: the drawer, or every drawer that can be named (which are
/// all but the personal one and the internal one).
///
/// # Errors
/// The refusal for a drawer that does not exist.
pub(crate) fn place_of(
    conn: &Connection,
    owner: &AgentInfo,
    drawer: Option<&str>,
) -> Result<Where> {
    match drawer {
        Some(typed) => {
            let (id, class) = drawer_named(conn, owner, typed)?;
            Ok(Where {
                said: format!("drawer {id}"),
                drawers: vec![id],
                personal: class == DrawerClass::Personal,
            })
        }
        None => Ok(Where {
            drawers: drawers_named(conn, &MapViewer::new(owner, false))?,
            said: "any drawer except personal and system".to_owned(),
            personal: false,
        }),
    }
}

/// The thing at the end of the chain that a merged thing follows.
fn last_of(conn: &Connection, first: i64) -> Result<(String, String)> {
    let mut id = first;
    for _ in 0..10_000 {
        let (name, drawer, next): (String, String, Option<i64>) = conn.query_row(
            "SELECT name, drawer, merged_into FROM thing WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        match next {
            Some(next) => id = next,
            None => return Ok((name, drawer)),
        }
    }
    Err(Error::Storage(
        "a chain of merged things does not end".to_owned(),
    ))
}

/// The refusal for a name that is that of a thing that was merged in the places that were looked in; the merged thing of the
/// lowest number rules when several are called so, and the kind, when one was given, chooses among them.
fn merged_name(conn: &Connection, ask: &Ask<'_>) -> Result<Option<Error>> {
    let mut first: Option<(i64, String, i64)> = None;
    for drawer in &ask.place.drawers {
        let row: Option<(i64, String, i64)> = conn
            .query_row(
                "SELECT id, name, merged_into FROM thing WHERE drawer = ?1 AND merged_into IS NOT NULL AND plain = ?2 \
                 AND (?3 IS NULL OR kind = ?3) ORDER BY id LIMIT 1",
                (drawer, &ask.name.plain, ask.name.kind),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        if let Some(row) = row
            && first.as_ref().is_none_or(|best| row.0 < best.0)
        {
            first = Some(row);
        }
    }
    let Some((_, name, into)) = first else {
        return Ok(None);
    };
    let (stays, place) = last_of(conn, into)?;
    Ok(Some(Error::Refused(format!(
        "thing '{}' was merged into '{}' (drawer {place}): {}",
        escape_line(&name),
        escape_line(&stays),
        ask.order.ending()
    ))))
}

/// Finds the one thing that a name stands for in the places of the command.
///
/// The name of a live thing rules over an alias, as everywhere; when no live thing is called so and a thing that was merged is, the
/// answer is that one was merged, before the aliases are looked at.
///
/// # Errors
/// A refusal when there is no such thing, when it was merged or when several are called so.
pub(crate) fn find_one(conn: &Connection, owner: &AgentInfo, ask: &Ask<'_>) -> Result<FoundThing> {
    let viewer = MapViewer::new(owner, ask.place.personal);
    let drawers: Vec<&str> = ask.place.drawers.iter().map(String::as_str).collect();
    let kinds = ask.name.kind.map_or(Kinds::Any, Kinds::Is);
    let found = find_kinds(conn, &viewer, &drawers, &ask.name.plain, kinds)?;
    if found.iter().all(|thing| thing.via.is_some())
        && let Some(refusal) = merged_name(conn, ask)?
    {
        return Err(refusal);
    }
    match found.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(Error::Refused(format!(
            "no thing '{}' in {}",
            escape_line(ask.written),
            ask.place.said
        ))),
        _ => Err(several(conn, &viewer, ask, &found)?),
    }
}
