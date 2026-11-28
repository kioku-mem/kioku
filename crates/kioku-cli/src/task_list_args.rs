//! Reading the command that lists tasks from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::TaskCommand;

pub(crate) fn list(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &[
            "open", "active", "parked", "closed", "by", "drawer", "all", "limit", "ready",
        ],
        "list",
    )?;
    parsed.exactly(0, "list")?;
    let states: Vec<&'static str> = ["open", "active", "parked", "closed", "ready"]
        .into_iter()
        .filter(|state| parsed.flag(state))
        .collect();
    if states.len() > 1 {
        return Err(Failure::usage(
            "choose one of --open, --active, --parked, --closed and --ready, not several",
        ));
    }
    if parsed.flag("ready") && parsed.flag("by") {
        return Err(Failure::usage(
            "--ready lists what nobody holds, so it does not go with --by; use --ready alone, or --by with --active or --parked",
        ));
    }
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to list one drawer or --all to list every drawer, not both",
        ));
    }
    Ok(Command::Task(TaskCommand::List {
        drawer,
        all,
        state: states.first().copied(),
        by: parsed.one("by")?,
        limit: parsed.limit(kioku_core::DEFAULT_LIST_LIMIT)?,
    }))
}
