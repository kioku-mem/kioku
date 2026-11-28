//! The `kioku admin relocate` commands: a tree of tasks to another drawer, the way back, and the list.

use crate::admin::say;
use crate::failure::Failure;
use kioku_core::Store;
use kioku_core::render_relocate::{list_report, plan_report, relocated_report};
use std::io::Write;

/// What the owner asked for about relocations.
#[derive(Debug, Eq, PartialEq)]
pub enum Relocation {
    /// List the relocations of trees of tasks.
    List,
    /// Relocate the tree of a task to another drawer, or say what would happen.
    Tree { task: String, to: String, yes: bool },
    /// Undo a relocation, or say what would happen.
    Undo { number: i64, yes: bool },
}

/// Runs a relocation command for the owner: without `--yes` it only says what would happen.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(
    command: &Relocation,
    caller: Option<&str>,
    store: &mut Store,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let text = match command {
        Relocation::Tree {
            task,
            to,
            yes: false,
        } => plan_report(&store.plan_relocation(caller, task, to)?),
        Relocation::Tree {
            task,
            to,
            yes: true,
        } => relocated_report(&store.relocate(caller, task, to)?),
        Relocation::Undo { number, yes: false } => plan_report(&store.plan_undo(*number)?),
        Relocation::Undo { number, yes: true } => {
            relocated_report(&store.undo_relocation(caller, *number)?)
        }
        Relocation::List => list_report(&store.relocations()?),
    };
    say(out, &text)
}
