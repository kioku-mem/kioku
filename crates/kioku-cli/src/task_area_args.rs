//! Reading `kioku open --area`: an area of a drawer, with its title, its short name and its reason.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::{TaskCommand, task};

const AREA_USAGE: &str = "usage: kioku open --area \"<title>\" --name <name> --why <why> [--drawer <id>] [--description <text>] [--new]";

/// The options that make a task something else, and so do not go with an area.
const OTHER_KINDS: [&str; 7] = [
    "parent",
    "for",
    "idea",
    "after",
    "done-when",
    "decision",
    "debt",
];

pub(crate) fn open_area(parsed: &Parsed) -> Result<Command, Failure> {
    for other in OTHER_KINDS {
        if parsed.flag(other) {
            return Err(Failure::usage(format!(
                "an area does not go with --{other}: an area is a topic at the first level of its drawer with its short name, and nobody holds it; leave out --{other}, or open a task without --area"
            )));
        }
    }
    parsed.allow(
        &["area", "drawer", "new", "why", "name", "description"],
        "open --area",
    )?;
    if parsed.words.len() > 1 {
        return Err(Failure::usage(format!(
            "an area has its title after --area and no loose words; {AREA_USAGE}"
        )));
    }
    let Some(title) = parsed.one("area")? else {
        return Err(Failure::usage(AREA_USAGE));
    };
    let Some(name) = parsed.one("name")? else {
        return Err(Failure::usage(
            "--name is required for an area: its short name, for example `kioku open --area \"Every invoice gets paid\" --name Billing --why \"Bills are a topic of their own\"`",
        ));
    };
    let Some(why) = parsed.one("why")? else {
        return Err(Failure::usage(
            "--why is required for an area: say why the topic is worth an area",
        ));
    };
    Ok(task(TaskCommand::OpenArea {
        drawer: parsed.one("drawer")?,
        new: parsed.flag("new"),
        why,
        name,
        description: parsed.one("description")?,
        title,
    }))
}

/// Reads `kioku list --areas`: the alive areas of a drawer, or the closed ones with --closed.
pub(crate) fn list_areas(parsed: &Parsed) -> Result<Command, Failure> {
    for other in [
        "open",
        "active",
        "parked",
        "ready",
        "by",
        "limit",
        "ideas",
        "today",
        "old-decision",
    ] {
        if parsed.flag(other) {
            return Err(Failure::usage(format!(
                "--areas lists the areas of a drawer, alive or closed with --closed, so it does not go with --{other}"
            )));
        }
    }
    parsed.allow(&["areas", "closed", "drawer", "all"], "list --areas")?;
    parsed.exactly(0, "list")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to list one drawer or --all to list every drawer, not both",
        ));
    }
    Ok(task(TaskCommand::ListAreas {
        drawer,
        all,
        closed: parsed.flag("closed"),
    }))
}
