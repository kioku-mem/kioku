//! Reading the command that marks a task stuck, or takes the mark away.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::TaskCommand;

pub(crate) fn stuck(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["missing", "clear", "ok"], "stuck")?;
    let [id] = parsed.exactly(1, "stuck <task>")? else {
        return Err(Failure::usage(
            "usage: kioku stuck <task> --missing <what the task lacks> [--ok <phrase>], or kioku stuck <task> --clear [--ok <phrase>]",
        ));
    };
    let missing = parsed.one("missing")?;
    match (missing, parsed.flag("clear")) {
        (Some(_), true) | (None, false) => Err(Failure::usage(
            "give exactly one of --missing <what the task lacks>, to mark it stuck, and --clear, to take the mark away",
        )),
        (missing, _) => Ok(Command::Task(TaskCommand::Stuck {
            task: id.clone(),
            missing,
            ok: crate::task_args::phrase(parsed)?,
        })),
    }
}
