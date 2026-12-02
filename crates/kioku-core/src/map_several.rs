//! What `kioku thing` answers when no thing has the name and when several do. The answers say only what the caller may know: a
//! thing is named only when it was found, which means that it is seen, and the other drawers are those that the caller sees,
//! never the personal one or the internal one.

use crate::error::{Error, Result};
use crate::map_alike::{Floor, Look, Until, alike_things, listed};
use crate::map_find::{FoundThing, find_things};
use crate::map_name::ThingName;
use crate::map_reach::MapViewer;
use crate::map_reject::drawers_named;
use crate::map_scope::Looking;
use crate::render::{escape_line, shell_word};
use rusqlite::Connection;
use std::fmt::Write as _;

/// The name as it was written, with its kind when one was written.
fn written(name: &ThingName) -> String {
    match name.kind {
        Some(kind) => format!("{}:{kind}", name.name),
        None => name.name.clone(),
    }
}

/// The drawers other than the ones that were looked at where the name is: only the ones that the caller sees.
fn elsewhere(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    looking: &Looking,
    name: &ThingName,
) -> Result<Vec<String>> {
    if looking.everywhere {
        return Ok(Vec::new());
    }
    let looked: Vec<&str> = looking.drawers().collect();
    let named = drawers_named(conn, viewer)?;
    let others: Vec<&str> = named
        .iter()
        .map(String::as_str)
        .filter(|id| !looked.contains(id))
        .collect();
    let found = find_things(conn, viewer, &others, &name.plain, name.kind)?;
    let mut drawers: Vec<String> = Vec::new();
    for thing in found {
        if !drawers.contains(&thing.drawer) {
            drawers.push(thing.drawer);
        }
    }
    Ok(drawers)
}

/// What is added to the refusal of a name that is not found, after a line break: the things that look like it, at least a fifth, or
/// that none does and where else to look. The things are the ones of the drawers that were looked at, and only the ones that the
/// caller sees. When the name is in another drawer that the caller sees, that was already said and nothing more is added if no
/// thing looks like it.
fn alike_text(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    looking: &Looking,
    name: &ThingName,
    elsewhere_known: bool,
) -> Result<String> {
    let drawers: Vec<&str> = looking.drawers().collect();
    let alike = alike_things(
        conn,
        viewer,
        &Look {
            drawers: &drawers,
            plain: &name.plain,
            floor: Floor::Shows,
            until: Until::ALL,
            leave_out: None,
        },
    )?;
    if alike.is_empty() {
        return Ok(match (elsewhere_known, looking.everywhere) {
            (true, _) => String::new(),
            (false, true) => "\nnone looks like it".to_owned(),
            (false, false) => "\nnone looks like it; look in every drawer with --all".to_owned(),
        });
    }
    let mut text = "\nsimilar things, the nearest first:".to_owned();
    for line in listed(&alike, ("  ", "")) {
        text.push('\n');
        text.push_str(&line);
    }
    Ok(text)
}

/// The refusal for a name that no thing answers to: the name as it was written, where it looked and, when the name is in other
/// drawers that the caller sees, which ones and how to ask for it there.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn nothing(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    looking: &Looking,
    name: &ThingName,
) -> Result<Error> {
    let mut text = format!("no thing '{}'", escape_line(&name.name));
    if let Some(kind) = name.kind {
        text.push_str(" of kind ");
        text.push_str(kind);
    }
    text.push_str(" in ");
    text.push_str(&looking.said());
    let drawers = elsewhere(conn, viewer, looking, name)?;
    if let Some(first) = drawers.first() {
        let plural = if drawers.len() > 1 {
            "drawers"
        } else {
            "drawer"
        };
        write!(
            text,
            "; it is in {plural} {}: ask for it with --drawer, for example: {}",
            drawers.join(", "),
            typed_order(&written(name), Some(first), None)
        )
        .ok();
    }
    text.push_str(&alike_text(
        conn,
        viewer,
        looking,
        name,
        !drawers.is_empty(),
    )?);
    Ok(Error::Refused(text))
}

/// Whether the name of a thing, typed alone in its drawer, finds that thing and no other: the others that share its name, in any
/// kind, and the others that have the name as an alias would make the line ask for two.
pub(crate) fn alone_in_its_drawer(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    found: &FoundThing,
) -> Result<bool> {
    let same = find_things(conn, viewer, &[found.drawer.as_str()], &found.plain, None)?;
    Ok(same.iter().all(|other| other.id == found.id))
}

/// Whether a name read alone would be split: a colon that is not its first letter opens a kind.
pub(crate) fn colon_inside(name: &str) -> bool {
    name.rfind(':').is_some_and(|at| at > 0)
}

/// The order that asks for a thing by its text (name, and kind when it has one): the drawer and the flag go in as options, and a
/// text that starts with a dash goes after `--` so that it is not read as an option.
fn typed_order(text: &str, drawer: Option<&str>, flag: Option<&str>) -> String {
    let word = shell_word(text);
    let dashed = text.starts_with('-');
    let mut order = "kioku thing".to_owned();
    if !dashed {
        write!(order, " {word}").ok();
    }
    for option in [
        drawer.map(|id| format!("--drawer {id}")),
        flag.map(str::to_owned),
    ]
    .into_iter()
    .flatten()
    {
        write!(order, " {option}").ok();
    }
    if dashed {
        write!(order, " -- {word}").ok();
    }
    order
}

/// The order that shows all the cables of a thing, written to be typed as it is, or `None` when the thing has no form that
/// finds it and no other: a name with a colon inside and no kind, a name that another thing of its drawer shares, or a kind with
/// another thing of the same name and kind.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn all_cables_order(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    found: &FoundThing,
) -> Result<Option<String>> {
    let text = match &found.kind {
        Some(kind) => format!("{}:{kind}", found.name),
        None if colon_inside(&found.name) => return Ok(None),
        None => found.name.clone(),
    };
    let same = find_things(
        conn,
        viewer,
        &[found.drawer.as_str()],
        &found.plain,
        found.kind.as_deref(),
    )?;
    if !same.iter().all(|other| other.id == found.id) {
        return Ok(None);
    }
    Ok(Some(typed_order(
        &text,
        Some(&found.drawer),
        Some("--all-cables"),
    )))
}

/// The line of a thing with no kind that cannot be asked for by its name: the name has a colon, which is read as the start of a
/// kind, or another thing of its drawer that has a kind is called the same.
pub(crate) fn no_kind_line(found: &FoundThing, colon: bool) -> String {
    let why = if colon {
        "cannot be asked for by its name because the name has a colon, which is read as the start of a kind"
    } else {
        "cannot be asked for by its name while another thing of that name has a kind in this drawer"
    };
    format!(
        "  {} (no kind, drawer {}): {why}",
        escape_line(&found.name),
        found.drawer
    )
}

/// How a thing is asked for, as one line that starts with two spaces and `kioku thing `, or, when it has no form that can be typed,
/// a line that says so. The kind goes in when the kinds of the things differ, when the name alone would not tell the thing from
/// another one of its drawer, and when the name has a colon inside, which the kind keeps from being read as the start of a kind.
fn ask_line(found: &FoundThing, with_kind: bool, drawer: Option<&str>, alone: bool) -> String {
    let colon = colon_inside(&found.name);
    let text = match (&found.kind, with_kind || !alone || colon) {
        (Some(kind), true) => format!("{}:{kind}", found.name),
        (None, _) if colon || !alone => return no_kind_line(found, colon),
        _ => found.name.clone(),
    };
    format!("  {}", typed_order(&text, drawer, None))
}

/// The refusal for a name that several things answer to. When their kinds differ it asks for the kind and lists each as
/// `<name>:<kind>`; when they all have the same kind it does not, because the kind does not tell them apart. Each line can be typed
/// as it is and shows that thing; with `--drawer` or `--all` it carries the drawer, so that it works from any folder.
///
/// # Errors
/// Returns an error when the database cannot be read.
pub(crate) fn several(
    conn: &Connection,
    viewer: &MapViewer<'_>,
    name: &ThingName,
    found: &[FoundThing],
    looking: &Looking,
) -> Result<Error> {
    let first = found.first().and_then(|thing| thing.kind.clone());
    let with_kind = found.iter().any(|thing| thing.kind != first);
    let place = if looking.everywhere {
        "every drawer except personal and system".to_owned()
    } else {
        format!(
            "drawer {}",
            found.first().map_or("", |thing| thing.drawer.as_str())
        )
    };
    let ask = if with_kind {
        "ask for the one you mean with its kind"
    } else {
        "say which one you mean"
    };
    let mut text = format!(
        "'{}' is the name or an alias of {} things in {place}; {ask}:",
        escape_line(&name.name),
        found.len()
    );
    for thing in found {
        let alone = alone_in_its_drawer(conn, viewer, thing)?;
        let fell = looking
            .steps
            .first()
            .is_some_and(|step| !step.contains(&thing.drawer));
        let drawer = (looking.explicit || fell).then_some(thing.drawer.as_str());
        text.push('\n');
        text.push_str(&ask_line(thing, with_kind, drawer, alone));
    }
    Ok(Error::Refused(text))
}
