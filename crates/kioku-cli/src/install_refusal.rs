//! The refusal of a run of `kioku admin install` whose plan has a file or a command that stops it: a line for each cause, and the
//! ways to go on.

use crate::admin_install::{MCP_COMMAND, Planned};
use crate::failure::Failure;
use crate::install_file::{Verdict, shown};
use crate::install_modes::Wanted;
use std::fmt::Write;

/// The refusal for the files and commands that stop the run, with a line for each and the way forward.
pub(crate) fn refusal(planned: &[Planned], wanted: &Wanted) -> Option<Failure> {
    let mut problems: Vec<(&str, String)> = Vec::new();
    for platform in planned {
        for (target, judged) in &platform.files {
            if let Verdict::Manual(cause) | Verdict::Refused(cause) = &judged.verdict {
                problems.push((platform.name, format!("{} {cause}", shown(&target.path))));
            }
        }
        if (platform.command.as_ref()).is_some_and(|server| server.taken) {
            problems.push((
                platform.name,
                format!(
                    "{MCP_COMMAND} cannot run here: Claude Code already has a server named kioku that is not from this installer\nhint: take it out with `{}` and run this again",
                    crate::install_server::REMOVE
                ),
            ));
        } else if (platform.command.as_ref())
            .is_some_and(|server| !server.added && server.program.is_none())
        {
            problems.push((
                platform.name,
                format!("{MCP_COMMAND} cannot run here: claude was not found on this machine; run it by hand when it is installed"),
            ));
        }
    }
    let ((_, first), others) = problems.split_first()?;
    let mut message = first.clone();
    for (_, text) in others {
        write!(message, "\nhint: also {text}").ok();
    }
    let stopped: Vec<&str> = problems.iter().map(|(name, _)| *name).collect();
    let left: Vec<&str> = planned
        .iter()
        .map(|platform| platform.name)
        .filter(|name| !stopped.contains(name))
        .collect();
    if !left.is_empty() {
        write!(
            message,
            "\nhint: run again with --only {} to leave the others out",
            left.join(",")
        )
        .ok();
    }
    let mut seen: Vec<&str> = Vec::new();
    for name in stopped {
        if !seen.contains(&name) {
            seen.push(name);
            let agent = wanted.of(name).unwrap_or_default();
            write!(message, "\nhint: the block that would be added is printed by `kioku admin hookup {name} --agent {agent}`").ok();
        }
    }
    Some(Failure::refused(message))
}
