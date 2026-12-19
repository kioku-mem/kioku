//! What `kioku admin uninstall` says: the lines of the preview and of the run that wrote, with the same form as `install`. It
//! prints the places of the entries and never a value of the user.

use crate::hookup_trust::plain;
use crate::install_file::shown;
use crate::install_server::REMOVE;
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
    /// What the line of the command that takes the server out of Claude Code says after its name, when there is one.
    pub(crate) command: Option<String>,
    /// The copy of each file that the run made before it touched it; none for a preview.
    pub(crate) copies: Option<&'a [Option<PathBuf>]>,
    pub(crate) house: &'a str,
    pub(crate) state: &'a Path,
    /// The names of the requirements of a package that the runs of `install` put.
    pub(crate) put: &'a [String],
}

/// What the line of the command says when the owner runs it.
pub(crate) const BY_HAND: &str = "to run by hand";

/// What a line says in place of a command to take a folder away, when the path has a letter that a shell would read as its own.
const NO_COMMAND: &str = "remove that folder yourself, no command is shown for a path like this";

/// Whether a folder path can be pasted safely in a delete command on Unix (`/a/b`) or Windows (`C:/a/b`, `C:\a\b`).
fn pastable_for(path: &str, windows: bool) -> bool {
    if windows {
        let [drive, b':', sep, rest @ ..] = path.as_bytes() else {
            return false;
        };
        drive.is_ascii_alphabetic()
            && (*sep == b'/' || *sep == b'\\')
            && !rest.is_empty()
            && path.get(2..).is_some_and(|tail| {
                tail.chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || "_./\\+-".contains(letter))
            })
    } else {
        path.starts_with('/')
            && path
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || "_./+-".contains(letter))
    }
}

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
    let why = if plan.held {
        "named by an entry that was left"
    } else {
        "edited since it was written"
    };
    for entry in &plan.left {
        let place = if entry.kind == Kind::File {
            "whole file".to_owned()
        } else {
            plain(&entry.place)
        };
        writeln!(text, "file {path} | left | {why} | {place}").ok();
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
        put,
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
    if let Some(said) = command {
        writeln!(text, "command {REMOVE} | {said}").ok();
    }
    if !put.is_empty() {
        let names = plain(&put.join(", "));
        writeln!(
            text,
            "requirements | left on the machine | {names} | uninstall takes no program away"
        )
        .ok();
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
        usize::from(command.as_deref() == Some(BY_HAND))
    );
    if copies.is_none() {
        writeln!(text, "plan | {counts}").ok();
        text.push_str("nothing was changed: add --yes to do it\n");
        return text;
    }
    writeln!(text, "uninstalled | {counts}").ok();
    text.push_str(&stays(house, state, manifest));
    text
}

/// How the owner takes a folder away by hand: the command when it can be pasted as it is, and no command when it cannot.
fn how(shown_as: &str, path: Option<&str>) -> String {
    how_for(shown_as, path, cfg!(windows))
}

fn how_for(shown_as: &str, path: Option<&str>, windows: bool) -> String {
    if path.is_some_and(|text| pastable_for(text, windows)) {
        if windows {
            format!("Remove-Item -Recurse -Force '{shown_as}'")
        } else {
            format!("rm -r '{shown_as}'")
        }
    } else {
        NO_COMMAND.to_owned()
    }
}

/// The lines that say what a run leaves where it was: the memory and the copies, each with how to take it away by hand. When
/// the manifest is gone nothing is installed any more, and the command of the copies takes the whole folder of the state, so
/// that its lock does not stay behind.
fn stays(house: &str, state: &Path, manifest: &Path) -> String {
    let memory = format!("{}/.kioku", plain(house));
    let backups = format!("{}/backups", shown(state));
    let (what, folder, on_disk) = if manifest.exists() {
        let on_disk = state.to_str().map(|dir| format!("{dir}/backups"));
        ("them", backups.clone(), on_disk)
    } else {
        let on_disk = state.to_str().map(str::to_owned);
        (
            "them and the folder of the installer",
            shown(state),
            on_disk,
        )
    };
    format!(
        "memory | not touched | {memory} | to delete it by hand: {} | this cannot be undone\ncopies | kept | {backups} | to delete {what} by hand: {}\n",
        how(&memory, Some(&format!("{house}/.kioku"))),
        how(&folder, on_disk.as_deref()),
    )
}

#[cfg(test)]
mod tests {
    use super::{NO_COMMAND, how_for};

    #[test]
    fn manual_delete_command_matches_unix_and_windows_paths() {
        assert_eq!(
            how_for("/u/house/.kioku", Some("/u/house/.kioku"), false),
            "rm -r '/u/house/.kioku'"
        );
        assert_eq!(
            how_for("/u/a'b/.kioku", Some("/u/a'b/.kioku"), false),
            NO_COMMAND
        );
        assert_eq!(
            how_for("C:/Users/ana/.kioku", Some(r"C:\Users\ana\.kioku"), true),
            "Remove-Item -Recurse -Force 'C:/Users/ana/.kioku'"
        );
        assert_eq!(
            how_for("C:/Users/ana/.kioku", Some("C:/Users/ana/.kioku"), true),
            "Remove-Item -Recurse -Force 'C:/Users/ana/.kioku'"
        );
        for bad in [
            "C:",
            "C:/",
            "/unix/only",
            "C:/Users/a b/.kioku",
            "C:/Users/a'b/.kioku",
        ] {
            assert_eq!(how_for(bad, Some(bad), true), NO_COMMAND, "{bad}");
        }
    }
}
