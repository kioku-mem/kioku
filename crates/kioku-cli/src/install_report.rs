//! What `kioku admin install --yes` says when it has finished: the lines of the plan with what was done to each file, the
//! command that is left for the owner to run by hand, and the count. It never prints a value of the user.

use crate::admin_install::{MCP_COMMAND, Planned};
use crate::install_file::{Judged, Target, shown};
use crate::install_house::Settled;
use crate::install_modes::Wanted;
use crate::install_other::others;
use crate::install_rows::{Row, status_line};
use crate::install_server::Ran;
use crate::install_write::Written;
use std::fmt::Write;
use std::path::Path;

/// What the report says besides the plan.
pub(crate) struct Said<'a> {
    pub(crate) wanted: &'a Wanted,
    pub(crate) house: &'a str,
    /// The owner, when this run opened the house.
    pub(crate) owner: Option<&'a str>,
    pub(crate) settled: &'a Settled,
    pub(crate) notes: Vec<String>,
    /// What the run did when it had Claude Code add the server.
    pub(crate) ran: Option<&'a Ran>,
    /// The manifest, when the run wrote one.
    pub(crate) manifest: Option<&'a Path>,
}

fn file_line((target, judged): (&Target, &Judged), written: &[Written]) -> String {
    let path = shown(&target.path);
    match written.iter().find(|done| done.path == target.path) {
        Some(done) if done.created => format!("file {path} | created\n"),
        Some(done) => {
            let copy = done.backup.as_deref().map_or_default(shown);
            format!(
                "file {path} | wrote | {} | backup {copy}\n",
                judged.added.join(" | ")
            )
        }
        None => format!("file {path} | unchanged\n"),
    }
}

/// The whole text of the answer.
pub(crate) fn text(
    said: Said<'_>,
    (planned, rows): (&[Planned], &[Row]),
    written: &[Written],
) -> String {
    let mut text = said.wanted.head(planned.len());
    match (said.settled.opened, said.owner) {
        (true, Some(owner)) => {
            writeln!(text, "house | opened | {} | owner {owner}", said.house).ok()
        }
        _ => writeln!(text, "house | exists | {}", said.house).ok(),
    };
    for agent in said.wanted.names() {
        let verb = if said.settled.added.iter().any(|added| added == agent) {
            "added"
        } else {
            "registered"
        };
        writeln!(text, "agent | {verb} | {agent}").ok();
    }
    let mut notes = said.notes;
    for row in rows {
        let Some(platform) = planned.iter().find(|platform| platform.name == row.name) else {
            writeln!(text, "{} | skipped", status_line(row.name, &row.status)).ok();
            continue;
        };
        writeln!(text, "{}", platform.line).ok();
        for (target, judged) in &platform.files {
            text.push_str(&file_line((target, judged), written));
            for name in others(target) {
                notes.push(format!(
                    "another memory is set up in {}: {name}",
                    shown(&target.path)
                ));
            }
        }
        if platform.command.is_some() {
            let done = match said.ran.map(|ran| ran.copy.as_deref()) {
                Some(Some(copy)) => format!("ran | backup {}", shown(copy)),
                Some(None) => "ran".to_owned(),
                None => "unchanged".to_owned(),
            };
            writeln!(text, "{MCP_COMMAND} | {done}").ok();
        }
    }
    for note in notes {
        writeln!(text, "note: {note}").ok();
    }
    let tail = match said.manifest {
        Some(path) => format!("manifest {}", shown(path)),
        None => "nothing needed writing".to_owned(),
    };
    let count = written.len();
    let commands = usize::from(said.ran.is_some());
    writeln!(
        text,
        "installed | files {count} | commands {commands} | {tail}"
    )
    .ok();
    text
}
