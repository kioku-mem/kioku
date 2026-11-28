//! Reading the command that closes a task from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::{TaskCommand, blank_reason};

pub(crate) fn close(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &[
            "done",
            "abandoned",
            "reason",
            "proof",
            "close-children",
            "children-to",
            "also",
            "keep",
            "keep-all",
            "ok",
        ],
        "close",
    )?;
    let [id] = parsed.exactly(1, "close <task>")? else {
        return Err(Failure::usage(
            "usage: kioku close <task> --done --proof <proof> --reason <why> [--also <step>]... [--keep <step>]... [--keep-all], or kioku close <task> --abandoned --reason <why>, or kioku close <task> --done|--abandoned --reason <why> --ok <phrase> for a task that waits for the owner",
        ));
    };
    let done = match (parsed.flag("done"), parsed.flag("abandoned")) {
        (true, false) => true,
        (false, true) => false,
        _ => {
            return Err(Failure::usage(
                "say how the task ends with exactly one of --done and --abandoned",
            ));
        }
    };
    let reason = blank_reason(parsed, "say why the task is closed")?;
    let proof = parsed.one("proof")?;
    let ok = crate::task_args::phrase(parsed)?;
    if ok.is_some() && proof.is_some() {
        return Err(Failure::usage(
            "--ok and --proof do not go together: --ok keeps the phrase of the owner as the proof of the closing",
        ));
    }
    if done && ok.is_none() && proof.as_deref().is_none_or(|text| text.trim().is_empty()) {
        return Err(Failure::usage(
            "--proof is required to close a task as done: a commit hash, the number of a memory, or the path of a file that exists; a task that waits for the owner is closed with the phrase of the owner, --ok <phrase>",
        ));
    }
    let close_children = parsed.flag("close-children");
    let children_to = parsed.one("children-to")?;
    if (close_children || children_to.is_some())
        && (done || (close_children && children_to.is_some()))
    {
        return Err(Failure::usage(
            "--close-children and --children-to go only with --abandoned, and one at a time",
        ));
    }
    Ok(Command::Task(TaskCommand::Close {
        task: id.clone(),
        done,
        reason,
        proof,
        close_children,
        children_to,
        also: parsed.values("also"),
        keep: parsed.values("keep"),
        keep_all: parsed.flag("keep-all"),
        ok,
    }))
}
