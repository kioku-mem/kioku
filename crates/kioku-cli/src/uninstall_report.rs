//! What `kioku admin uninstall` says: the lines of the preview and of the run that wrote, with the same form as `install`. It
//! prints the places of the entries and never a value of the user.

use crate::hookup_trust::plain;
use crate::install_file::shown;
use crate::uninstall_manifest::Kind;
use crate::uninstall_plan::{Act, Plan};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// What the lines are made of.
pub(crate) struct Lines<'a> {
    pub(crate) manifest: &'a Path,
    pub(crate) plans: &'a [Plan<'a>],
    /// The folders that go.
    pub(crate) folders: &'a [PathBuf],
    /// Whether the command of Claude Code is shown.
    pub(crate) command: bool,
    /// The copy of each file that the run made before it touched it; none for a preview.
    pub(crate) copies: Option<&'a [Option<PathBuf>]>,
    pub(crate) house: &'a str,
    pub(crate) state: &'a Path,
}

/// The command that takes the server out of Claude Code, which the owner runs.
pub(crate) const REMOVE_COMMAND: &str = "claude mcp remove kioku --scope user";

fn file_line(plan: &Plan<'_>, preview: bool, copy: Option<&PathBuf>) -> Option<String> {
    let path = shown(&plan.record.path);
    let (said, what) = match &plan.act {
        Act::Gone => return Some(format!("file {path} | unchanged | not there\n")),
        Act::Keep if plan.left.is_empty() => {
            return Some(format!(
                "file {path} | unchanged | nothing of the installer is in it\n"
            ));
        }
        Act::Keep => return None,
        Act::Restore(_) => (
            ["would restore", "restored"],
            "the file as it was before the install".to_owned(),
        ),
        Act::Delete => (
            ["would remove", "removed"],
            "made by the installer".to_owned(),
        ),
        Act::Rewrite(_) => (
            ["would update", "wrote"],
            format!("entries -{}", plan.removed),
        ),
    };
    Some(if preview {
        format!("file {path} | {} | {what} | would back up\n", said[0])
    } else {
        let kept = copy.map_or_default(|made| format!(" | backup {}", shown(made)));
        format!("file {path} | {} | {what}{kept}\n", said[1])
    })
}

fn left_lines(plan: &Plan<'_>) -> String {
    let path = shown(&plan.record.path);
    let mut text = String::new();
    for entry in &plan.left {
        let place = if entry.kind == Kind::File {
            "whole file".to_owned()
        } else {
            plain(&entry.place)
        };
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
        plans,
        folders,
        command,
        copies,
        house,
        state,
    } = lines;
    let mut names: Vec<&str> = Vec::new();
    for plan in *plans {
        if !names.contains(&plan.record.platform.as_str()) {
            names.push(&plan.record.platform);
        }
    }
    let mut text = format!(
        "uninstall | {} platforms | {} files | manifest {}\n",
        names.len(),
        plans.len(),
        shown(manifest)
    );
    for name in names {
        let mine = plans.iter().filter(|plan| plan.record.platform == name);
        writeln!(
            text,
            "platform {} | {} files",
            plain(name),
            mine.clone().count()
        )
        .ok();
        for (at, plan) in plans.iter().enumerate() {
            if plan.record.platform != name {
                continue;
            }
            let copy = copies.and_then(|all| all.get(at)).and_then(Option::as_ref);
            let line = file_line(plan, copies.is_none(), copy);
            text.push_str(&line.unwrap_or_default());
            text.push_str(&left_lines(plan));
        }
    }
    for folder in *folders {
        let said = if copies.is_some() {
            "removed"
        } else {
            "would remove"
        };
        writeln!(
            text,
            "folder {} | {said} | made by the installer",
            shown(folder)
        )
        .ok();
    }
    if *command {
        writeln!(text, "command {REMOVE_COMMAND} | to run by hand").ok();
    }
    let count = |wanted: fn(&Act) -> bool| plans.iter().filter(|plan| wanted(&plan.act)).count();
    let left: usize = plans.iter().map(|plan| plan.left.len()).sum();
    let past = copies.is_some();
    let (restore, remove, update) = if past {
        ("restored", "removed", "updated")
    } else {
        ("restore", "remove", "update")
    };
    let counts = format!(
        "{restore} {} | {remove} {} | {update} {} | left {left} | folders {} | by hand {}",
        count(|act| matches!(act, Act::Restore(_))),
        count(|act| matches!(act, Act::Delete)),
        count(|act| matches!(act, Act::Rewrite(_))),
        folders.len(),
        usize::from(*command)
    );
    if copies.is_none() {
        writeln!(text, "plan | {counts}").ok();
        text.push_str("nothing was changed: add --yes to do it\n");
        return text;
    }
    writeln!(text, "uninstalled | {counts}").ok();
    let memory = format!("{}/.kioku", plain(house));
    writeln!(
        text,
        "memory | not touched | {memory} | to delete it by hand: rm -r '{memory}' | this cannot be undone"
    )
    .ok();
    let backups = format!("{}/backups", shown(state));
    writeln!(
        text,
        "copies | kept | {backups} | to delete them by hand: rm -r '{backups}'"
    )
    .ok();
    text
}
