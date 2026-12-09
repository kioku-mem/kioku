//! `kioku admin uninstall --yes`: takes away what the installer put, as one run that is all or nothing. The order is the one of
//! the install: the lock, the copy of each file before it is touched, the write of each file by a temporary file with the check
//! of its SHA-256, the folders that are empty, and the manifest last. When anything fails after the first write, the files and
//! the folders that were taken away are made again and the files are put back; the manifest is not changed.

use crate::admin::say;
use crate::failure::Failure;
use crate::install_atomic::{Stop, remove_if, replace_if};
use crate::install_file::shown;
use crate::install_journal::Journal;
use crate::install_manifest::{delete, path_in, write};
use crate::install_server::{REMOVE, remove};
use crate::install_state::{State, folder_of};
use crate::install_write::failed;
use crate::uninstall_manifest::{Entry, Record, open};
use crate::uninstall_plan::{Act, Plan, folders_of, plan};
use crate::uninstall_report::{BY_HAND, Lines, text};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The bits of a mode that are permissions.
const MODE_BITS: u32 = 0o7777;
/// What a run says when the manifest is not there.
pub(crate) const NOTHING: &str = "nothing is installed\n";

/// What a run that went through says.
struct Done {
    text: String,
    left: usize,
    /// What Claude Code answered when it did not take the server out.
    failed: Option<String>,
}

fn changed(path: &Path) -> Failure {
    Failure::refused(format!(
        "{} changed after the plan was made, so it was not touched\nhint: run the command again to see the plan for the file as it is now",
        shown(path)
    ))
}

/// Takes a copy of the file and does what the plan says. Gives the place of the copy, when the plan touches the file.
fn apply(
    plan: &Plan<'_>,
    (state, journal): (&mut State, &mut Journal),
) -> Result<Option<PathBuf>, Failure> {
    let (path, real) = (&plan.record.path, &plan.real);
    if matches!(plan.act, Act::Gone | Act::Keep) {
        return Ok(None);
    }
    let name = path
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    let copy = state.back_up((&plan.record.platform, &name), &plan.old, journal)?;
    let before = Some(plan.sha.as_str());
    let done = match &plan.act {
        Act::Restore(bytes) | Act::Rewrite(bytes) => replace_if(real, bytes, plan.mode, before),
        _ => remove_if(real, before),
    };
    match done {
        Ok(()) => {}
        Err(Stop::Changed) => return Err(changed(path)),
        Err(Stop::Io(error)) if matches!(plan.act, Act::Delete) => {
            return Err(failed(path, "could not be removed", &error));
        }
        Err(Stop::Io(error)) => return Err(failed(path, "could not be written", &error)),
    }
    if matches!(plan.act, Act::Delete) {
        journal.removed_file(real.clone(), plan.old.clone(), plan.mode);
    } else {
        journal.changed_file(real.clone(), plan.old.clone(), plan.mode);
    }
    Ok(Some(copy))
}

/// Takes away the folders that the install made and that are empty now. A folder that is not empty stays.
fn take_folders(plans: &[Plan<'_>], journal: &mut Journal) -> Vec<PathBuf> {
    let mut gone = Vec::new();
    for folder in folders_of(plans) {
        let Ok(meta) = std::fs::metadata(&folder) else {
            continue;
        };
        if std::fs::remove_dir(&folder).is_ok() {
            journal.removed_folder(folder.clone(), meta.permissions().mode() & MODE_BITS);
            gone.push(folder);
        }
    }
    gone
}

/// The steps, in order. What was done goes in `journal`, so that a failure can undo it.
fn steps(user: &Path, only: &[String], journal: &mut Journal) -> Result<Option<Done>, Failure> {
    let mut state = State::take(user, journal)?;
    let dir = folder_of(user);
    let Some(loaded) = open(&dir)? else {
        return Ok(None);
    };
    let chosen = loaded.chosen(only);
    if chosen.is_empty() {
        return Ok(None);
    }
    let plans = chosen
        .iter()
        .map(|record| plan(record, &loaded.executable))
        .collect::<Result<Vec<_>, _>>()?;
    let mut copies = Vec::new();
    for one in &plans {
        copies.push(apply(one, (&mut state, journal))?);
    }
    let gone = take_folders(&plans, journal);
    let stays: Vec<(&Record, Vec<&Entry>)> = plans
        .iter()
        .map(|one| (one.record, one.left.clone()))
        .collect();
    let server = loaded.server_in(only);
    match loaded.after(&stays, server.is_some()) {
        Some(manifest) => write(&dir, &manifest).map(|_| ())?,
        None => delete(&dir, loaded.sha.as_deref())?,
    }
    // The server goes last, once the files and the manifest are done: a server that Claude Code does not take out is said
    // without undoing the rest, and one that is not there any more is what the run wanted.
    let answer = server.map(remove);
    let command = match &answer {
        Some(Err(cause)) => Some(format!("failed | {cause}")),
        Some(Ok(Some(said))) => Some(format!("not there | {said}")),
        Some(Ok(None)) => Some("ran".to_owned()),
        None => loaded.shows_command(only).then(|| BY_HAND.to_owned()),
    };
    let failed = answer.and_then(Result::err);
    let manifest = path_in(&dir);
    let lines = Lines {
        manifest: &manifest,
        plans: &plans,
        folders: &gone,
        command,
        copies: Some(&copies),
        house: &loaded.house,
        state: &dir,
    };
    Ok(Some(Done {
        text: text(&lines),
        left: plans.iter().map(|one| one.left.len()).sum(),
        failed,
    }))
}

/// The refusal of a run that stopped, with the files that were put back.
pub(crate) fn explain(failure: Failure, touched: bool, stuck: &[PathBuf], user: &Path) -> Failure {
    let hint = if stuck.is_empty() {
        touched.then(|| "everything that this run changed was put back".to_owned())
    } else {
        let list: Vec<String> = stuck.iter().map(|path| shown(path)).collect();
        Some(format!(
            "these could not be put back, copy each file from the folder of the copies, {}: {}",
            shown(&folder_of(user).join("backups")),
            list.join(", ")
        ))
    };
    let Failure {
        message,
        code,
        whole,
    } = failure;
    Failure {
        message: hint.map_or(message.clone(), |hint| format!("{message}\nhint: {hint}")),
        code,
        whole,
    }
}

/// What the run says about the entries that stay, as the refusal that ends it.
pub(crate) fn left_failure(left: usize) -> Failure {
    let (what, were) = if left == 1 {
        ("entry", "was")
    } else {
        ("entries", "were")
    };
    Failure::refused(format!(
        "{left} {what} {were} left because {} edited since {} written\nhint: look at the lines that say left, change them by hand, and run this again",
        if left == 1 { "it was" } else { "they were" },
        if left == 1 { "it was" } else { "they were" },
    ))
}

/// Takes away what the install put, in the platforms of `only` or in all of them.
///
/// # Errors
/// Returns the refusal of the lock, of the manifest or of a file, or the cause of the first step that failed after everything
/// that the run changed has been put back; and a refusal that ends the run when an entry was left.
pub(crate) fn run(user: &Path, only: &[String], out: &mut dyn Write) -> Result<(), Failure> {
    let mut journal = Journal::default();
    match steps(user, only, &mut journal) {
        Ok(None) => say(out, NOTHING),
        Ok(Some(done)) => {
            say(out, &done.text)?;
            if let Some(cause) = done.failed {
                return Err(Failure::refused(format!(
                    "{REMOVE} failed: {cause}\nhint: everything else was taken away; `claude mcp list` says whether Claude Code still has the server, and `{REMOVE}` takes it out by hand"
                )));
            }
            if done.left > 0 {
                return Err(left_failure(done.left));
            }
            Ok(())
        }
        Err(failure) => {
            let touched = journal.touched();
            let stuck = journal.undo();
            Err(explain(failure, touched, &stuck, user))
        }
    }
}
