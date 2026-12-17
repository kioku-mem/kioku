//! Writes one file of the plan: the copy of what it holds goes first, then the new content goes by a temporary file in the
//! same folder, and the manifest gets the line of the entries that were put in it. A file that is a link is written where
//! the link leads, and stays a link.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_apply::apply;
use crate::install_atomic::{Stop, replace_if};
use crate::install_file::{Body, Judged, Target, shown};
use crate::install_foreign::strip;
use crate::install_journal::Journal;
use crate::install_marks::entries;
use crate::install_record::REWRITTEN;
use crate::install_sha::of_bytes;
use crate::install_state::State;
use crate::install_toml;
use kioku_core::platform::mode_of;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The mode of the folders that the installer makes for a file of a tool.
const FOLDER_MODE: u32 = 0o755;
/// The mode of a file that the installer makes for a tool.
const FILE_MODE: u32 = 0o644;
/// The bits of a mode that are permissions.
const MODE_BITS: u32 = 0o7777;

/// Why the write of a file stopped, in words that name no file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Cause {
    /// The file or its folder is read-only.
    ReadOnly,
    /// The file changed after the plan was made.
    Changed,
    /// The disk is full.
    Full,
    /// Any other cause.
    Other,
}

/// A write that stopped: the refusal, with its paths, and its cause.
pub(crate) struct Halt {
    pub(crate) failure: Failure,
    pub(crate) cause: Cause,
}

impl From<Failure> for Halt {
    fn from(failure: Failure) -> Self {
        Self {
            failure,
            cause: Cause::Other,
        }
    }
}

impl From<Halt> for Failure {
    fn from(halt: Halt) -> Self {
        halt.failure
    }
}

/// The write of `path` that failed with `error`, and its cause.
fn halted(path: &Path, what: &str, error: &std::io::Error) -> Halt {
    let cause = match error.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
            Cause::ReadOnly
        }
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => Cause::Full,
        _ => Cause::Other,
    };
    Halt {
        failure: failed(path, what, error),
        cause,
    }
}

/// What was done to one file.
pub(crate) struct Written {
    pub(crate) path: PathBuf,
    /// Whether the file was made (and did not exist before).
    pub(crate) created: bool,
    /// Where the copy of what the file held is.
    pub(crate) backup: Option<PathBuf>,
    /// The line of the manifest.
    pub(crate) record: Value,
}

fn changed(path: &Path) -> Failure {
    Failure::refused(format!(
        "{} changed after the plan was made, so it was not written\nhint: run the command again to see the plan for the file as it is now",
        shown(path)
    ))
}

pub(crate) fn failed(path: &Path, what: &str, error: &std::io::Error) -> Failure {
    Failure::refused(format!(
        "{} {what}: {}",
        shown(path),
        plain(&error.to_string())
    ))
}

/// What the file will hold, the entries it gets and how many foreign hooks it loses.
struct Content {
    bytes: Vec<u8>,
    marks: Vec<Value>,
    adopted: usize,
    /// The mode that the file asks for, when it asks for one.
    mode: Option<u32>,
}

/// What the file will hold, the entries it gets and the content it had that the entries come from. With `--adopt`, the content
/// it had is without the foreign hooks of Kioku: what the file gets is all new, and every entry of it is ours.
fn content(target: &Target, old: &[u8]) -> Option<Content> {
    match &target.body {
        Body::File { bytes, mode } => {
            let line = json!({"place": "", "kind": "file", "sha256": of_bytes(bytes), "pre_existing": false});
            Some(Content {
                bytes: bytes.clone(),
                marks: vec![line],
                adopted: 0,
                mode: *mode,
            })
        }
        Body::Toml { block, off } => {
            let mut text = std::str::from_utf8(old).ok()?.to_owned();
            let mut marks = Vec::new();
            if let Some(block) = block {
                let at = install_toml::find(&text).ok()?;
                text = install_toml::with(&text, at, block);
                marks.push(install_toml::mark(block));
            }
            if let Some(switch) = *off
                && let Some(turned) = install_toml::turn(&text, switch, true)
            {
                text = turned;
                marks.push(install_toml::off_mark(switch));
            }
            Some(Content {
                bytes: text.into_bytes(),
                marks,
                adopted: 0,
                mode: None,
            })
        }
        Body::Json(wants) => {
            let mut before: Map<String, Value> = if old.is_empty() {
                Map::new()
            } else {
                serde_json::from_slice(old).ok()?
            };
            let mut adopted = 0;
            if target.adopt {
                let mut stripped = before.clone();
                adopted = strip(&mut stripped, target).foreign;
                if adopted > 0 {
                    before = stripped;
                }
            }
            let mut root = before.clone();
            apply(wants, &mut root).ok()?;
            let mut text = serde_json::to_string_pretty(&Value::Object(root)).ok()?;
            text.push('\n');
            Some(Content {
                bytes: text.into_bytes(),
                marks: entries(wants, &before),
                adopted,
                mode: None,
            })
        }
    }
}

/// Where a write goes: the file itself, or where a link leads.
pub(crate) fn resolve(path: &Path) -> Result<PathBuf, Failure> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_symlink() => std::fs::canonicalize(path)
            .map_err(|error| failed(path, "is a link that leads nowhere", &error)),
        _ => Ok(path.to_path_buf()),
    }
}

/// What a file holds now: where a write goes, its metadata when the file is there, and its bytes.
pub(crate) struct Now {
    real: PathBuf,
    meta: Option<std::fs::Metadata>,
    pub(crate) bytes: Vec<u8>,
}

/// Looks at the file at `path`, or where a link leads.
pub(crate) fn now(path: &Path) -> Result<Now, Failure> {
    let real = resolve(path)?;
    let meta = std::fs::metadata(&real).ok();
    let bytes = match &meta {
        Some(_) => std::fs::read(&real).map_err(|error| failed(&real, "cannot be read", &error))?,
        None => Vec::new(),
    };
    Ok(Now { real, meta, bytes })
}

/// Writes the file of `platform` that the plan says to make or to change.
pub(crate) fn file(
    platform: &str,
    (target, judged): (&Target, &Judged),
    (state, journal): (&mut State, &mut Journal),
) -> Result<Written, Halt> {
    let held = now(&target.path)?;
    let wrote = content(target, &held.bytes).ok_or_else(|| Halt {
        failure: changed(&target.path),
        cause: Cause::Changed,
    })?;
    let mut done = put(
        platform,
        (&target.path, held),
        (wrote.bytes, wrote.marks, judged.sha.as_deref(), wrote.mode),
        (state, journal),
    )?;
    if let (true, Some(record)) = (wrote.adopted > 0, done.record.as_object_mut()) {
        // The copy of before holds a Kioku, so `uninstall` takes this file entry by entry and never from the copy.
        record.insert(REWRITTEN.to_owned(), json!(true));
    }
    Ok(done)
}

/// Puts `new` in the file at `path`, which holds `held`: the copy of what it holds goes first, then the bytes go by a
/// temporary file, if the file still has the SHA-256 `before` that was judged. `marks` are the entries it puts in the file, and
/// `asked` the mode it gets, when it asks for one; without it the file keeps its mode, and a new file gets 0644.
pub(crate) fn put(
    platform: &str,
    (path, held): (&Path, Now),
    (new, marks, before, asked): (Vec<u8>, Vec<Value>, Option<&str>, Option<u32>),
    (state, journal): (&mut State, &mut Journal),
) -> Result<Written, Halt> {
    let Now {
        real,
        meta,
        bytes: old,
    } = held;
    let name = path
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned());
    let backup = match &meta {
        Some(_) => Some(state.back_up((platform, &name), &old, journal)?),
        None => None,
    };
    let had = meta.map_or(FILE_MODE, |meta| mode_of(&meta) & MODE_BITS);
    let mode = asked.unwrap_or(had);
    let folders_before = journal.folders_made();
    if let Some(parent) = real.parent() {
        journal
            .make_folders(parent, FOLDER_MODE)
            .map_err(|error| halted(parent, "cannot be made", &error))?;
    }
    match replace_if(&real, &new, mode, before) {
        Ok(()) => {}
        Err(Stop::Changed) => {
            return Err(Halt {
                failure: changed(path),
                cause: Cause::Changed,
            });
        }
        Err(Stop::Io(error)) => return Err(halted(path, "could not be written", &error)),
    }
    let created = backup.is_none();
    if created {
        journal.made_file(real);
    } else {
        journal.changed_file(real, old, had);
    }
    let record = json!({
        "platform": platform,
        "path": path.to_string_lossy(),
        "created": created,
        "created_folders": journal.folders_since(folders_before).iter().map(|folder| folder.to_string_lossy().into_owned()).collect::<Vec<_>>(),
        "backup": backup.as_ref().map(|path| path.to_string_lossy().into_owned()),
        "sha256": of_bytes(&new),
        "entries": marks,
    });
    Ok(Written {
        path: path.to_path_buf(),
        created,
        backup,
        record,
    })
}
