//! What `kioku admin sync` says: the lines of the preview and of the run that wrote, with the same form as `install`. It prints
//! the places of the entries and never a value of the user.

use crate::admin_install::MCP_COMMAND;
use crate::hookup_trust::plain;
use crate::install_file::shown;
use crate::install_modes::Change;
use crate::install_write::Written;
use crate::sync_edit::Edit;
use crate::sync_plan::{Item, Plan};
use std::fmt::Write;
use std::path::Path;

/// What the lines are made of.
pub(crate) struct Lines<'a> {
    pub(crate) manifest: &'a Path,
    pub(crate) plan: &'a Plan<'a>,
    /// The files that the run wrote; none for a preview.
    pub(crate) written: Option<&'a [Written]>,
    /// The change of mode that the run makes, when it is one.
    pub(crate) change: Option<&'a Change>,
    /// The agents that the run registered.
    pub(crate) added: &'a [String],
    /// The copy of `.claude.json` that the run made before it put the server again in Claude Code.
    pub(crate) copy: Option<&'a Path>,
}

/// The lines that start a change of mode: the modes and the agents, each one registered or not.
fn change_lines(change: &Change, (count, added, wrote): (usize, &[String], bool)) -> String {
    let mut text = format!(
        "install | mode {} | from {} | {count} platforms\n",
        change.wanted.mode.as_str(),
        plain(&change.from)
    );
    for (agent, registered) in &change.agents {
        let verb = if wrote {
            if added.contains(agent) {
                "added"
            } else {
                "registered"
            }
        } else if *registered {
            "registered"
        } else {
            "would register"
        };
        writeln!(text, "agent | {verb} | {agent}").ok();
    }
    text
}

/// What a file comes to, in words that name no value.
fn what(edit: &Edit) -> String {
    let mut parts = Vec::new();
    if edit.rewritten > 0 {
        parts.push(format!("rewritten {}", edit.rewritten));
    }
    if edit.again > 0 {
        parts.push(format!("written again {}", edit.again));
    }
    parts.join(" | ")
}

fn file_lines(item: &Item<'_>, written: Option<&[Written]>) -> String {
    let path = shown(&item.record.path);
    let said = what(&item.edit);
    let mut text = match (&item.edit.bytes, written) {
        (None, _) if item.edit.left.is_empty() => format!("file {path} | unchanged\n"),
        (None, _) => String::new(),
        (Some(_), None) if item.there => {
            format!("file {path} | would update | {said} | would back up\n")
        }
        (Some(_), None) => format!("file {path} | would create | {said}\n"),
        (Some(_), Some(all)) => match all.iter().find(|done| done.path == item.record.path) {
            Some(done) if done.created => format!("file {path} | created | {said}\n"),
            Some(done) => {
                let copy = done.backup.as_deref().map_or_default(shown);
                format!("file {path} | wrote | {said} | backup {copy}\n")
            }
            None => format!("file {path} | unchanged\n"),
        },
    };
    for place in &item.edit.left {
        let place = plain(place);
        writeln!(
            text,
            "file {path} | left | edited since it was written | {place}"
        )
        .ok();
    }
    text
}

/// The text of the answer.
pub(crate) fn text(lines: &Lines<'_>) -> String {
    let Lines {
        manifest,
        plan,
        written,
        change,
        added,
        copy,
    } = lines;
    let mut names: Vec<&str> = Vec::new();
    for item in &plan.items {
        if !names.contains(&item.record.platform.as_str()) {
            names.push(&item.record.platform);
        }
    }
    let mut text = match change {
        Some(change) => change_lines(change, (names.len(), added, written.is_some())),
        None => format!(
            "sync | {} platforms | {} files | manifest {}\n",
            names.len(),
            plan.items.len(),
            shown(manifest)
        ),
    };
    for name in names {
        let mine: Vec<&Item<'_>> = plan
            .items
            .iter()
            .filter(|item| item.record.platform == name)
            .collect();
        writeln!(text, "platform {} | {} files", plain(name), mine.len()).ok();
        for item in mine {
            text.push_str(&file_lines(item, *written));
        }
    }
    if let Some(server) = &plan.server {
        let line = match (plan.runs, written, copy) {
            (false, ..) => {
                format!(
                    "command claude mcp add-json kioku '{server}' --scope user | to run by hand"
                )
            }
            (true, None, _) => format!("{MCP_COMMAND} | would run\n  server {server}"),
            (true, Some(_), Some(copy)) => format!("{MCP_COMMAND} | ran | backup {}", shown(copy)),
            (true, Some(_), None) => format!("{MCP_COMMAND} | ran"),
        };
        writeln!(text, "{line}").ok();
    }
    for note in &plan.notes {
        writeln!(text, "note: {note}").ok();
    }
    let count =
        |wanted: fn(&Item<'_>) -> bool| plan.items.iter().filter(|item| wanted(item)).count();
    let left: usize = plan.items.iter().map(|item| item.edit.left.len()).sum();
    let (update, create) = (
        count(|item| item.edit.bytes.is_some() && item.there),
        count(|item| item.edit.bytes.is_some() && !item.there),
    );
    let same = count(|item| item.edit.bytes.is_none() && item.edit.left.is_empty());
    let hand = usize::from(plan.server.is_some() && !plan.runs);
    if written.is_none() {
        writeln!(
            text,
            "plan | update {update} | create {create} | unchanged {same} | left {left} | by hand {hand}"
        )
        .ok();
        text.push_str("nothing was changed: add --yes to do it\n");
        return text;
    }
    let tail = if update.saturating_add(create) > 0 || (plan.server.is_some() && plan.runs) {
        format!("manifest {}", shown(manifest))
    } else {
        "nothing needed writing".to_owned()
    };
    let done = if change.is_some() {
        "switched"
    } else {
        "synced"
    };
    writeln!(
        text,
        "{done} | updated {update} | created {create} | unchanged {same} | left {left} | by hand {hand} | {tail}"
    )
    .ok();
    text
}
