//! The commands that work on areas.

use crate::failure::Failure;
use crate::notes::say;
use crate::session::{current_dir, locate_home, required_agent};
use crate::task_args::TaskCommand;
use kioku_core::render_task::{areas_report, opened_line};
use kioku_core::search::Scope;
use kioku_core::{DrawerChoice, ListAreas, NewArea, Store};
use std::io::Write;

/// Runs a command about an area.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    match command {
        TaskCommand::OpenArea { .. } => open(command, out),
        TaskCommand::ListAreas { .. } => list(command, out),
        _ => Ok(()),
    }
}

fn list(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let TaskCommand::ListAreas {
        drawer,
        all,
        closed,
    } = command
    else {
        return Ok(());
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let cwd = current_dir()?;
    let store = Store::open(&home)?;
    let folder = store.site(&cwd)?;
    let scope = match (all, drawer.as_deref()) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder.as_deref()),
    };
    let listed = store.list_areas(
        &caller,
        &ListAreas {
            scope,
            closed: *closed,
        },
    )?;
    say(out, &areas_report(&listed))
}

fn open(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let TaskCommand::OpenArea {
        drawer,
        new,
        why,
        name,
        description,
        title,
    } = command
    else {
        return Ok(());
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let cwd = current_dir()?;
    let mut store = Store::open(&home)?;
    let folder = store.site(&cwd)?;
    let choice = drawer
        .as_deref()
        .map_or(DrawerChoice::Here(folder.as_deref()), DrawerChoice::Named);
    let opened = store.open_area(
        &caller,
        &NewArea {
            drawer: choice,
            why,
            title,
            name,
            description: description.as_deref(),
            allow_alike: *new,
        },
    )?;
    say(out, &format!("{}\n", opened_line(&opened)))
}
