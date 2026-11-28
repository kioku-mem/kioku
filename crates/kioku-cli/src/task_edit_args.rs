//! Reading the command that edits a task from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::TaskCommand;
use kioku_core::DecisionChange;

/// What a command says about the short name of a task.
#[derive(Debug, Eq, PartialEq)]
pub enum NameArg {
    /// Nothing: the name stays.
    Keep,
    /// The task gets this name.
    Set(String),
    /// The task has no name afterwards.
    Clear,
}

pub(crate) fn edit(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &[
            "title",
            "why",
            "description",
            "name",
            "no-name",
            "for",
            "reason",
            "done-when",
            "decision",
            "no-decision",
            "after",
            "drop-after",
            "ok",
            "area",
        ],
        "edit",
    )?;
    let [id] = parsed.exactly(1, "edit <task>")? else {
        return Err(Failure::usage(
            "usage: kioku edit <task> [--title <title>] [--why <why>] [--description <text>] [--name <name> | --no-name] [--done-when <text>] [--decision <memory> | --no-decision] [--after <task>] [--drop-after <task>] --reason <why> [--ok <phrase>], or kioku edit <task> --area [--name <name>] --reason <why>, or kioku edit <task> --for <agent> | owner --reason <why> [--ok <phrase>]",
        ));
    };
    let reason = crate::task_args::blank_reason(parsed, "say why the task is edited")?;
    let (title, why, description) = (
        parsed.one("title")?,
        parsed.one("why")?,
        parsed.one("description")?,
    );
    let name = match (parsed.one("name")?, parsed.flag("no-name")) {
        (Some(_), true) => {
            return Err(Failure::usage(
                "give --name to set a name or --no-name to take it away, not both",
            ));
        }
        (Some(name), false) => NameArg::Set(name),
        (None, true) => NameArg::Clear,
        (None, false) => NameArg::Keep,
    };
    let done_when = parsed.one("done-when")?;
    let decision = crate::task_decision_args::change(parsed)?;
    let (after, drop_after) = (parsed.values("after"), parsed.values("drop-after"));
    let ok = crate::task_args::phrase(parsed)?;
    let area = parsed.flag("area");
    if area {
        for other in ["no-name", "for", "after", "drop-after", "done-when"] {
            if parsed.flag(other) {
                return Err(Failure::usage(format!(
                    "--area does not go with --{other}: an area has its short name, nobody holds it, it is not put in order and it says no done-when; leave out --{other}, or edit the task without --area"
                )));
            }
        }
    }
    let none = !area
        && title.is_none()
        && why.is_none()
        && description.is_none()
        && name == NameArg::Keep
        && done_when.is_none()
        && decision == DecisionChange::Keep
        && after.is_empty()
        && drop_after.is_empty();
    if let Some(to) = parsed.one("for")? {
        if !none {
            return Err(Failure::usage(
                "--for hands the task over and goes alone: give --for <agent> with --reason, and change the title, the reason, the description, the name, the done-when, the memory or the order in another command",
            ));
        }
        return Ok(Command::Task(TaskCommand::Hand {
            task: id.clone(),
            to,
            reason,
            ok,
        }));
    }
    if none {
        return Err(Failure::usage(
            "there is nothing to change: give at least one of --title, --why, --description, --name (or --no-name to take the name away), --done-when, --decision (or --no-decision to take the memory away), --after, --drop-after or --area, or hand the task over with --for <agent>",
        ));
    }
    Ok(Command::Task(TaskCommand::Edit {
        task: id.clone(),
        title,
        why,
        description,
        name,
        reason,
        done_when,
        decision,
        after,
        drop_after,
        ok,
        area,
    }))
}
