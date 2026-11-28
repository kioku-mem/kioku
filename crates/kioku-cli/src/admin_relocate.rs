//! The `kioku admin relocate` commands: a tree of tasks to another drawer, the way back, and the list.

use crate::admin::say;
use crate::args::Command;
use crate::failure::Failure;
use kioku_core::Store;
use kioku_core::render_relocate::{list_report, plan_report, relocated_report};
use std::io::Write;

/// Runs a relocation command for the owner: without `--yes` it only says what would happen.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(
    command: &Command,
    caller: Option<&str>,
    store: &mut Store,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let text = match command {
        Command::Relocate {
            task,
            to,
            yes: false,
        } => plan_report(&store.plan_relocation(caller, task, to)?),
        Command::Relocate {
            task,
            to,
            yes: true,
        } => relocated_report(&store.relocate(caller, task, to)?),
        Command::RelocateUndo { number, yes: false } => plan_report(&store.plan_undo(*number)?),
        Command::RelocateUndo { number, yes: true } => {
            relocated_report(&store.undo_relocation(caller, *number)?)
        }
        _ => list_report(&store.relocations()?),
    };
    say(out, &text)
}
