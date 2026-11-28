//! Reading the command that moves a task from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::TaskCommand;

/// What a move says: the task, the parent it goes under and why.
#[derive(Debug, Eq, PartialEq)]
pub struct MoveArgs {
    /// The task to move.
    pub task: String,
    /// The parent it goes under.
    pub to: String,
    /// Why it moves.
    pub reason: String,
    /// The phrase of the owner, when the task waits for him.
    pub ok: Option<String>,
}

pub(crate) fn mv(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["to", "reason", "ok"], "move")?;
    let [id] = parsed.exactly(1, "move <task>")? else {
        return Err(Failure::usage(
            "usage: kioku move <task> --to <parent task> --reason <why> [--ok <phrase>]",
        ));
    };
    let to = parsed
        .one("to")?
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| {
            Failure::usage(
                "--to is required: say which task this one hangs from, for example `kioku move <task> --to <parent task> --reason <why>`",
            )
        })?;
    let reason = crate::task_args::blank_reason(parsed, "say why the task moves")?;
    Ok(Command::Task(TaskCommand::Move(MoveArgs {
        task: id.clone(),
        to,
        reason,
        ok: crate::task_args::phrase(parsed)?,
    })))
}
