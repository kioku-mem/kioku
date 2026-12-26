//! Reading the command line into a command.

use crate::failure::{Failure, REFUSED, USAGE};
use crate::hash_hint::exactly_numbered;
use crate::parsed::{Parsed, scan};
use crate::session_args;
use crate::task_args;
use crate::{admin_args, brief, duplicates, idle, memory_args, review};
use crate::{
    task_close_args, task_edit_args, task_list_args, task_move_args, task_open_args,
    task_stuck_args,
};
use kioku_core::search;
use std::ffi::OsString;

pub use crate::command::Command;

fn show_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["all"], "show")?;
    let [text] = exactly_numbered::<1>(parsed, "show", (1, "kioku show 5"))?;
    if task_args::is_task_id(text) {
        return Ok(task_args::show(text, parsed.flag("all")));
    }
    if parsed.flag("all") {
        return Err(Failure::usage(
            "--all is for tasks: it shows the memories of a task that no longer count; a memory is shown whole as it is",
        ));
    }
    Ok(Command::Show {
        number: memory_args::number(text)?,
    })
}

fn search_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "all", "limit", "task", "archived"], "search")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    let task = parsed.one("task")?;
    if task.is_some() && (all || drawer.is_some()) {
        return Err(Failure::usage(
            "--task already narrows the search to one task: leave out --drawer and --all",
        ));
    }
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to search one drawer or --all to search every drawer, not both",
        ));
    }
    let limit = parsed.limit(search::DEFAULT_LIMIT)?;
    Ok(Command::Search {
        drawer,
        task,
        limit,
        archived: parsed.flag("archived"),
        words: parsed.words.get(1..).unwrap_or_default().to_vec(),
    })
}

fn describe_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer"], "describe")?;
    let text = match parsed.words.get(1..).unwrap_or_default() {
        [] => None,
        [text] => Some(text.clone()),
        _ => {
            return Err(Failure::usage(format!(
                "{}: the text is one argument, between quotes",
                crate::help::usage("describe")
            )));
        }
    };
    Ok(Command::Describe {
        drawer: parsed.one("drawer")?,
        text,
    })
}

/// Reads the command line (without the program name) into a command.
///
/// # Errors
/// Returns a usage failure when the command line is not understood, with status 1 for `kioku hook`.
pub fn parse(args: &[OsString]) -> Result<Command, Failure> {
    let read = read(args);
    // An AI tool runs `kioku hook`, and Claude Code takes the status 2 of a hook for an order to stop: settings written by
    // a newer program, with an option that this one does not know, must not stop every message of the person.
    if args.first().is_some_and(|word| word == "hook") {
        return read.map_err(|failure| match failure.code {
            USAGE => Failure {
                code: REFUSED,
                ..failure
            },
            _ => failure,
        });
    }
    read
}

fn read(args: &[OsString]) -> Result<Command, Failure> {
    if let Some(words) = crate::help::asked(args) {
        return crate::help::command(words);
    }
    let parsed = scan(args)?;
    let first = parsed.words.first().map(String::as_str);
    match first {
        None if parsed.flag("version") && parsed.options.len() == 1 => Ok(Command::Version),
        None => Err(Failure::usage(format!(
            "missing command\n{}",
            crate::help::LIST_HINT
        ))),
        Some("admin") => admin_args::admin(&parsed),
        Some("common") => crate::common_args::read(&parsed),
        Some("hook") => crate::hook_args::parse(&parsed),
        Some("save") => crate::save_args::save_command(&parsed),
        Some("show") => show_command(&parsed),
        Some("dispute") => crate::dispute::parse(&parsed),
        Some("supersede") => memory_args::supersede(&parsed),
        Some("adopt") => memory_args::adopt(&parsed),
        Some("link") => memory_args::link(&parsed),
        Some("wire") => crate::wire::parse(&parsed),
        Some("history") => memory_args::history(&parsed),
        Some("pin") => memory_args::pin(&parsed),
        Some("idle") => idle::parse(&parsed),
        Some("duplicates") => duplicates::parse(&parsed),
        Some("review") => review::parse(&parsed),
        Some("jot") => memory_args::jot(&parsed),
        Some("health") => memory_args::health(&parsed),
        Some("brief") => brief::parse(&parsed),
        Some("search") => search_command(&parsed),
        Some("open") => task_open_args::open(&parsed),
        Some("take") => task_args::take(&parsed),
        Some("park") => task_args::park(&parsed),
        Some("note") => task_args::note(&parsed),
        Some("close") => task_close_args::close(&parsed),
        Some("reopen") => task_args::reopen(&parsed),
        Some("edit") => task_edit_args::edit(&parsed),
        Some("describe") => describe_command(&parsed),
        Some("list") if parsed.flag("drawers") => task_list_args::drawers(&parsed),
        Some("list") if crate::list_saved::asked(&parsed) => crate::list_saved::parse(&parsed),
        Some("list") => task_list_args::list(&parsed),
        Some("stuck") => task_stuck_args::stuck(&parsed),
        Some("move") => task_move_args::mv(&parsed),
        Some("ladder") => task_args::ladder(&parsed),
        Some("session") => session_args::session(&parsed),
        Some("thing") => crate::thing::parse(&parsed),
        Some("sync") => crate::nodes_args::parse(&parsed),
        Some("setup") => crate::setup_args::parse(&parsed),
        Some("import") => crate::import::parse(&parsed),
        Some(other) => Err(crate::help::unknown(other)),
    }
}
