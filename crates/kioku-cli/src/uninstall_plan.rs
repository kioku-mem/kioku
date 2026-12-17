//! What `kioku admin uninstall` does with each file of the manifest, decided by reading the file and writing nothing. A file that
//! is exactly what the installer left goes back to its original bytes (from the copy) or goes away (when the installer made
//! it); a file that the user changed loses only the entries that are still as they were written; what the user edited stays.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_file::shown;
use crate::install_json::layout;
use crate::install_sha::of_bytes;
use crate::install_toml;
use crate::install_write::resolve;
use crate::uninstall_entries::{forget_hooks, prune, remove};
use crate::uninstall_manifest::{Entry, Kind, Record};
use kioku_core::platform::mode_of;
use serde_json::{Map, Value};
use std::path::PathBuf;

/// The mode that a file has when the system does not say.
const FILE_MODE: u32 = 0o644;
/// The bits of a mode that are permissions.
const MODE_BITS: u32 = 0o7777;

/// What happens to a file.
pub(crate) enum Act {
    /// It is not there any more.
    Gone,
    /// Nothing changes in it.
    Keep,
    /// The original bytes come back.
    Restore(Vec<u8>),
    /// The file goes away.
    Delete,
    /// The file is written again without the entries.
    Rewrite(Vec<u8>),
}

/// A file of the manifest and what is done with it.
pub(crate) struct Plan<'a> {
    pub(crate) record: &'a Record,
    /// Where the writes go: the file, or where a link leads.
    pub(crate) real: PathBuf,
    pub(crate) act: Act,
    /// What the file holds now.
    pub(crate) old: Vec<u8>,
    /// The SHA-256 of what the file holds now.
    pub(crate) sha: String,
    pub(crate) mode: u32,
    /// How many entries are taken out.
    pub(crate) removed: usize,
    /// The entries that stay because the user edited them.
    pub(crate) left: Vec<&'a Entry>,
    /// Whether the file stays because an entry that stays names it by its path.
    pub(crate) held: bool,
}

/// The content of a file as an object of JSON, when the installer can write it back without changing a value.
fn read_object(old: &[u8]) -> Option<Map<String, Value>> {
    let text = std::str::from_utf8(old).ok()?;
    let shape = layout(text);
    if shape.repeated.is_some() || shape.inexact.is_some() {
        return None;
    }
    match serde_json::from_str::<Value>(text).ok()? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// `text` without one entry of the install, when it is still as it was written: the block of Kioku goes, and a switch that
/// is still off is on again. `Err` when the entry is not there any more, and `Ok(None)` when the user edited it.
fn undo_toml(text: &str, entry: &Entry) -> Result<Option<String>, ()> {
    match entry.kind {
        Kind::Block => match install_toml::find(text) {
            Ok(None) => Err(()),
            Ok(Some(range)) => Ok((text.get(range.clone()))
                .filter(|held| of_bytes(held.as_bytes()) == entry.sha)
                .map(|_| install_toml::without(text, range))),
            Err(_) => Ok(None),
        },
        Kind::Off => {
            let switch = entry.place.split_once('.').ok_or(())?;
            match install_toml::turn(text, switch, false) {
                Some(turned) => Ok(Some(turned)),
                None if install_toml::turn(text, switch, true).is_some() => Ok(None),
                None => Err(()),
            }
        }
        _ => Ok(None),
    }
}

/// What to do with a file of TOML that is not exactly what the installer left: take out the block of Kioku and turn on again
/// the switch when they are still as they were written, and leave what the user edited. The rest of the file is not touched.
fn edit_toml<'a>(
    record: &'a Record,
    old: &[u8],
    ours: &[&'a Entry],
) -> (Act, usize, Vec<&'a Entry>) {
    let Ok(mut text) = String::from_utf8(old.to_vec()) else {
        return (Act::Keep, 0, ours.to_vec());
    };
    let (mut removed, mut left) = (0_usize, Vec::new());
    for entry in ours {
        match undo_toml(&text, entry) {
            Ok(Some(new)) => {
                text = new;
                removed = removed.saturating_add(1);
            }
            Ok(None) => left.push(*entry),
            Err(()) => {}
        }
    }
    if removed == 0 {
        (Act::Keep, 0, left)
    } else if record.created && text.trim().is_empty() {
        (Act::Delete, removed, left)
    } else {
        (Act::Rewrite(text.into_bytes()), removed, left)
    }
}

/// What to do with a file that is not exactly what the installer left, or whose copy is not there: take out the entries that
/// are as they were written. Says the act, how many entries it took out and the ones that stay.
fn edit<'a>(record: &'a Record, old: &[u8], names: &[String]) -> (Act, usize, Vec<&'a Entry>) {
    let ours: Vec<&Entry> = record
        .entries
        .iter()
        .filter(|entry| !entry.pre_existing)
        .collect();
    let whole = (Act::Keep, 0, ours.clone());
    if (ours.iter()).any(|entry| matches!(entry.kind, Kind::Block | Kind::Off))
        && record.path.extension().is_some_and(|ext| ext == "toml")
    {
        return edit_toml(record, old, &ours);
    }
    let wrote_whole = ours.iter().any(|entry| entry.kind == Kind::File);
    let Some(mut root) = read_object(old).filter(|_| !wrote_whole) else {
        return whole;
    };
    let taken = remove(&mut root, &record.entries, names);
    if taken.removed.is_empty() {
        return (Act::Keep, 0, taken.left);
    }
    let count = taken.removed.len();
    if record.created {
        prune(&mut root, &taken.removed, None);
        if root.is_empty() {
            return (Act::Delete, count, taken.left);
        }
    } else {
        // The copy is what the file was before the install: what it already had stays, and the empty lists and objects that the
        // installer made go. Without the copy, or when it cannot be read, nothing is taken away.
        let original = record
            .backup
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| read_object(&bytes));
        if let Some(mut had) = original {
            forget_hooks(&mut had, &taken.removed);
            prune(&mut root, &taken.removed, Some(&had));
        }
    }
    match serde_json::to_string_pretty(&Value::Object(root)) {
        Ok(mut text) => {
            text.push('\n');
            (Act::Rewrite(text.into_bytes()), count, taken.left)
        }
        Err(_) => whole,
    }
}

/// Reads the file of a record and decides what is done with it. `names` are the paths that an edited item of a list may still
/// name: the program of Kioku and the files that the installer wrote whole.
pub(crate) fn plan<'a>(record: &'a Record, names: &[String]) -> Result<Plan<'a>, Failure> {
    let real = resolve(&record.path)?;
    let (old, mode) = match std::fs::read(&real) {
        Ok(bytes) => {
            let mode =
                std::fs::metadata(&real).map_or(FILE_MODE, |meta| mode_of(&meta) & MODE_BITS);
            (bytes, mode)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Vec::new(), FILE_MODE),
        Err(error) => {
            return Err(Failure::refused(format!(
                "{} cannot be read: {}",
                shown(&record.path),
                plain(&error.to_string())
            )));
        }
    };
    let sha = of_bytes(&old);
    let exact = sha == record.sha;
    let copy = record
        .backup
        .as_ref()
        .and_then(|path| std::fs::read(path).ok());
    // A file that the install wrote once is the bytes that it left, and it goes back from its copy; one that it wrote more than
    // once may hold things that the user put in it between the runs, which no copy has, so it goes entry by entry. A file that
    // is one whole entry has no entries to take apart, and goes away when it is exactly as it was left.
    let whole = record.entries.iter().any(|entry| entry.kind == Kind::File);
    let (act, removed, left) = match (real.exists(), exact, record.created, copy) {
        (false, ..) => (Act::Gone, 0, Vec::new()),
        (true, true, true, _) if !record.rewritten || whole => (Act::Delete, 0, Vec::new()),
        (true, true, false, Some(bytes)) if !record.rewritten => {
            (Act::Restore(bytes), 0, Vec::new())
        }
        _ => edit(record, &old, names),
    };
    Ok(Plan {
        record,
        real,
        act,
        old,
        sha,
        mode,
        removed,
        left,
        held: false,
    })
}

/// The folders that the install made for the files of the plans, the deepest first.
pub(crate) fn folders_of(plans: &[Plan<'_>]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = Vec::new();
    for folder in plans.iter().flat_map(|plan| &plan.record.folders) {
        if !all.contains(folder) {
            all.push(folder.clone());
        }
    }
    all.sort_by_key(|folder| std::cmp::Reverse(folder.components().count()));
    all
}

/// The folders that are empty once the files of the plans that go are gone, as the preview says them.
pub(crate) fn would_go(plans: &[Plan<'_>]) -> Vec<PathBuf> {
    let mut gone: Vec<PathBuf> = plans
        .iter()
        .filter(|plan| matches!(plan.act, Act::Delete))
        .map(|plan| plan.record.path.clone())
        .collect();
    let mut folders = Vec::new();
    for folder in folders_of(plans) {
        let Ok(inside) = std::fs::read_dir(&folder) else {
            continue;
        };
        if inside
            .filter_map(Result::ok)
            .all(|found| gone.contains(&found.path()))
        {
            gone.push(folder.clone());
            folders.push(folder);
        }
    }
    folders
}
