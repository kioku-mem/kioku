//! The `kioku duplicates` command: the alike memories or tasks of a drawer, read and never written.

use crate::args::Command;
use crate::failure::Failure;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render::{duplicates_report, escape_line};
use kioku_core::search::Scope;
use kioku_core::{DEFAULT_LOOK_LIMIT, DuplicatesLook, Store, context};
use std::io::Write;

/// Checks the way of comparing: only words are compared today.
fn check_by(parsed: &Parsed) -> Result<(), Failure> {
    match parsed.one("by")?.as_deref() {
        None | Some("words") => Ok(()),
        Some("vector") => Err(Failure::usage(
            "--by vector is not there yet: today the memories and the tasks are compared by words; use --by words or leave --by out",
        )),
        Some(other) => Err(Failure::usage(format!(
            "--by must be words (got '{}'); today the memories and the tasks are compared by words",
            escape_line(other)
        ))),
    }
}

/// Reads `kioku duplicates` and its options.
///
/// # Errors
/// Returns a usage failure when the command line is not understood.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["tasks", "by", "drawer", "all", "limit"], "duplicates")?;
    parsed.exactly(0, "duplicates")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to look at one drawer or --all to look at every drawer, not both",
        ));
    }
    check_by(parsed)?;
    Ok(Command::Duplicates {
        drawer,
        all,
        tasks: parsed.flag("tasks"),
        limit: parsed.limit(DEFAULT_LOOK_LIMIT)?,
    })
}

/// The scope of a look: every drawer, the one asked for, or the one of the folder.
pub(crate) fn scope<'a>(drawer: Option<&'a str>, all: bool, folder: Option<&'a str>) -> Scope<'a> {
    match (all, drawer) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder),
    }
}

/// Lists the pairs of alike memories or tasks.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    (drawer, all, tasks): (Option<&str>, bool, bool),
    limit: usize,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let folder = context::folder(&home, &current_dir()?);
    let mut store = Store::open(&home)?;
    let request = DuplicatesLook {
        scope: scope(drawer, all, folder.as_deref()),
        tasks,
    };
    let found = store.duplicates(&caller, &request)?;
    say(out, &duplicates_report(&request, &found, limit))
}
