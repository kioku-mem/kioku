//! The things of the map that the words of a search name: a word or a run of words that is the name or an alias of a
//! thing the caller sees, compared in the plain form. Each comes with its live cables, by kind and way, as the names of
//! the other side.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::map_cables::cables_of;
use crate::map_find::{FoundThing, find_things};
use crate::map_plain::plain;
use crate::map_reach::{DrawerClass, MapViewer};
use crate::map_scope::locate;
use crate::map_several::all_cables_order;
use crate::search::{Scope, Searched};
use rusqlite::Connection;

/// The most things a search starts with.
pub const MAX_THINGS: usize = 3;
/// The most names shown for one kind and way of cable.
pub const NAMES_PER_KIND: usize = 40;

/// The live cables of a thing of one kind and one way, as the names of the other side.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CableKind {
    /// Whether the cables leave from the thing.
    pub out: bool,
    /// The kind of the cables.
    pub kind: String,
    /// The names of the things on the other side, each once, at most `NAMES_PER_KIND`.
    pub names: Vec<String>,
    /// How many more names there are than `names` holds.
    pub more: usize,
}

/// A thing that the words name, as a search shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThingBlock {
    /// The thing.
    pub thing: FoundThing,
    /// Whether the owner fixed it.
    pub fixed: bool,
    /// Its live cables that the caller sees, by kind and way, in the order of `kioku thing`.
    pub cables: Vec<CableKind>,
    /// The order that shows all of it, when it can be typed as it is.
    pub order: Option<String>,
}

/// The drawers where the things are looked for, in order, and whether the personal drawer was asked for: every drawer
/// the caller sees for the house, with the drawer of the folder first; one drawer and `home` behind it otherwise.
fn places(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
) -> Result<(Vec<String>, bool)> {
    let looking = match searched {
        Searched::Everywhere | Searched::House { .. } => locate(conn, agent, Scope::All)?,
        Searched::Drawer { id } => locate(conn, agent, Scope::Drawer(id))?,
        Searched::Task { id } => {
            let drawer: String =
                conn.query_row("SELECT drawer FROM task WHERE id = ?1", [id], |row| {
                    row.get(0)
                })?;
            locate(conn, agent, Scope::Drawer(&drawer))?
        }
    };
    let mut drawers: Vec<String> = looking.drawers().map(str::to_owned).collect();
    if let Searched::House { first } = searched
        && let Some(at) = drawers.iter().position(|drawer| drawer == first)
    {
        let id = drawers.remove(at);
        drawers.insert(0, id);
    }
    Ok((drawers, looking.asked_personal))
}

/// The most words that a live name or an alias of the map has.
fn longest(conn: &Connection) -> Result<usize> {
    let words: i64 = conn.query_row(
        "SELECT ifnull(max(length(plain) - length(replace(plain, ' ', '')) + 1), 0) FROM \
         (SELECT plain FROM thing WHERE merged_into IS NULL UNION ALL SELECT plain FROM thing_alias)",
        [],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(words).unwrap_or(0))
}

/// Whether some live thing has this plain form as its name or as an alias, whoever sees it.
fn known(conn: &Connection, form: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM thing WHERE plain = ?1 AND merged_into IS NULL) \
         OR EXISTS (SELECT 1 FROM thing_alias WHERE plain = ?1)",
        [form],
        |row| row.get(0),
    )?)
}

/// The plain forms of the runs of words of the query, each once: the longer runs first, and among the same length the one
/// that starts first.
fn runs(terms: &[String], longest: usize) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for length in (1..=longest.min(terms.len())).rev() {
        for run in terms.windows(length) {
            let form = plain(&run.join(" "));
            if !form.is_empty() && !found.contains(&form) {
                found.push(form);
            }
        }
    }
    found
}

fn block(conn: &Connection, agent: &AgentInfo, thing: FoundThing) -> Result<ThingBlock> {
    let viewer = MapViewer::new(agent, thing.class == DrawerClass::Personal);
    let fixed: bool =
        conn.query_row("SELECT fixed FROM thing WHERE id = ?1", [thing.id], |row| {
            row.get(0)
        })?;
    let lines = cables_of(conn, &viewer, &thing, true)?.lines;
    let mut cables: Vec<CableKind> = Vec::new();
    for line in lines.iter().filter(|line| line.retired.is_none()) {
        match cables
            .iter_mut()
            .find(|group| group.out == line.out && group.kind == line.kind)
        {
            Some(group) if group.names.contains(&line.other) => {}
            Some(group) => group.names.push(line.other.clone()),
            None => cables.push(CableKind {
                out: line.out,
                kind: line.kind.clone(),
                names: vec![line.other.clone()],
                more: 0,
            }),
        }
    }
    for group in &mut cables {
        group.more = group.names.len().saturating_sub(NAMES_PER_KIND);
        group.names.truncate(NAMES_PER_KIND);
    }
    let order = all_cables_order(conn, &viewer, &thing)?;
    Ok(ThingBlock {
        thing,
        fixed,
        cables,
        order,
    })
}

/// The things that the words name, as the caller sees them in the place searched, at most `MAX_THINGS`: the longer runs
/// of words first, then the one that comes first in the query; among the things of one run, the drawer of the folder,
/// then `home`, then the others.
pub(crate) fn find(
    conn: &Connection,
    agent: &AgentInfo,
    searched: &Searched,
    terms: &[String],
) -> Result<Vec<ThingBlock>> {
    let longest = longest(conn)?;
    if longest == 0 || terms.is_empty() {
        return Ok(Vec::new());
    }
    let (drawers, asked_personal) = places(conn, agent, searched)?;
    let drawers: Vec<&str> = drawers.iter().map(String::as_str).collect();
    let viewer = MapViewer::new(agent, asked_personal);
    let mut chosen: Vec<FoundThing> = Vec::new();
    for form in runs(terms, longest) {
        if chosen.len() >= MAX_THINGS {
            break;
        }
        if !known(conn, &form)? {
            continue;
        }
        for thing in find_things(conn, &viewer, &drawers, &form, None)? {
            if chosen.len() < MAX_THINGS && chosen.iter().all(|other| other.id != thing.id) {
                chosen.push(thing);
            }
        }
    }
    chosen
        .into_iter()
        .map(|thing| block(conn, agent, thing))
        .collect()
}
