//! The `kioku admin archive-closed` command: what the closed tasks left behind goes to the archive.

use crate::admin::say;
use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use kioku_core::Store;
use kioku_core::render_archive_closed::{archived_report, leftovers_report};
use std::io::Write;

/// Reads the command, whose only option is `--apply`.
///
/// # Errors
/// Returns the usage for a word after it or for another option.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["apply"], "admin archive-closed")?;
    parsed.exactly::<0>("admin archive-closed")?;
    Ok(Command::ArchiveClosed {
        apply: parsed.flag("apply"),
    })
}

/// Archives what the closed tasks left for the owner; without `apply` it only says what would happen.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(
    apply: bool,
    caller: Option<&str>,
    store: &mut Store,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let text = if apply {
        archived_report(&store.archive_closed(caller)?)
    } else {
        leftovers_report(&store.closed_leftovers()?)
    };
    say(out, &text)
}
