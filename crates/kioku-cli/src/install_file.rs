//! What the installer finds in a file it would change, and the verdict it gives the file. The verdict reads the file and
//! nothing else: it never writes, and a cause never repeats a value that is in the file, only the names of the places and
//! of the keys of the installer.

use crate::hookup_trust::{plain, seen};
use crate::install_apply::apply;
use crate::install_disk::writable;
use crate::install_foreign::{stops, strip};
use crate::install_json::{FIRST_VERSION, first_version_at, layout};
use crate::install_other::Watch;
use crate::install_sha::of_bytes;
use crate::install_stale::{cause, stale};
use crate::install_toml::{self, Switch};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// The size above which a file is left to a person: nothing in the documentation of the tools gives one, it is a guard.
const MAX_BYTES: u64 = 4_194_304;

/// What the installer wants to find in a file of JSON.
pub(crate) enum Want {
    /// Keys in the object that is at `place` (the names of the objects to go through, from the top).
    Keys {
        place: Vec<String>,
        pairs: Vec<(String, Value)>,
    },
    /// Items at the end of the list that is at `place`, for each one that is not in it yet.
    Items {
        place: Vec<String>,
        items: Vec<Value>,
    },
    /// The key `name` of the object at `place` turned off: false when it is true, or when it is not there and `absent_on`
    /// says that the tool takes it as on.
    Off {
        place: Vec<String>,
        name: String,
        absent_on: bool,
    },
}

/// What the installer wants a file to hold.
pub(crate) enum Body {
    /// JSON, edited in the places that the wants say.
    Json(Vec<Want>),
    /// A whole file, byte for byte, with the mode it asks for (none keeps the mode of a file that is there, or 0644).
    File { bytes: Vec<u8>, mode: Option<u32> },
    /// A file of TOML: the block of the server at the end of the file, between the two lines that mark it, and the line of
    /// a switch that is turned off when it is on.
    Toml {
        block: Option<String>,
        off: Option<Switch>,
    },
}

impl Body {
    /// A whole file of text, with the usual mode.
    pub(crate) fn text(text: String) -> Self {
        Self::File {
            bytes: text.into_bytes(),
            mode: None,
        }
    }
}

/// One file of the plan.
pub(crate) struct Target {
    pub(crate) path: PathBuf,
    pub(crate) body: Body,
    /// Whether a hook of the first version of Kioku in the file stops the run.
    pub(crate) hooks: bool,
    /// A cause that stops the run before the file is read.
    pub(crate) stop: Option<String>,
    /// The lines that show the entries of the plan for the file, which come from the code of `hookup`.
    pub(crate) shows: Vec<String>,
    /// Where in the file the entries of another memory are looked for.
    pub(crate) watch: Watch,
    /// Whether the owner said `--adopt`: the foreign hooks of Kioku in the file are replaced by the ones of the installer.
    pub(crate) adopt: bool,
    /// The fingerprints of the entries that the manifest has of the file.
    pub(crate) known: Vec<String>,
    /// Whether the file, when it is still what an earlier run wrote, is written again with its new bytes: a file of a package
    /// that is filled with answers that may change.
    pub(crate) refill: bool,
    /// The note of a file that may be the user's own: one that is there and is not from this installer is left out of the
    /// plan with this note, instead of stopping the run.
    pub(crate) theirs: Option<String>,
}

/// What a whole file that is there says when the installer did not write it.
pub(crate) const NOT_OURS: &str = "exists and is not from this installer";

/// The one verdict of a file. A cause goes after the path of the file in the line that refuses.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
    Create,
    Update,
    Unchanged,
    Manual(String),
    Refused(String),
}

/// A verdict, what it adds to the file and the SHA-256 of the bytes that were read (none when the file is not there or is
/// empty): the write checks that the file is still the one that was judged.
pub(crate) struct Judged {
    pub(crate) verdict: Verdict,
    pub(crate) added: Vec<String>,
    pub(crate) sha: Option<String>,
}

impl Judged {
    fn only(verdict: Verdict) -> Self {
        Self {
            verdict,
            added: Vec::new(),
            sha: None,
        }
    }
}

/// The path of a file in a line, in plain ASCII.
pub(crate) fn shown(path: &Path) -> String {
    plain(&seen(path))
}

fn judge_json(target: &Target, wants: &[Want], found: Option<&[u8]>) -> Judged {
    let mut root = Map::new();
    let Some(bytes) = found else {
        return match apply(wants, &mut root) {
            Ok(added) => Judged {
                verdict: Verdict::Create,
                added,
                sha: None,
            },
            Err(verdict) => Judged::only(verdict),
        };
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Judged::only(Verdict::Manual(
            "is not valid JSON: it is not text in UTF-8".to_owned(),
        ));
    };
    let value = match serde_json::from_str::<Value>(text) {
        Ok(value) => value,
        Err(error) => {
            return Judged::only(Verdict::Manual(format!(
                "is not valid JSON (line {}, column {}); the installer reads strict JSON, with no comments and no trailing commas",
                error.line(),
                error.column()
            )));
        }
    };
    let shape = layout(text);
    if let Some(line) = shape.repeated {
        return Judged::only(Verdict::Manual(format!(
            "has the same key twice in one object (line {line})"
        )));
    }
    if let Some(line) = shape.inexact {
        return Judged::only(Verdict::Manual(format!(
            "has a number that the installer cannot keep exactly (line {line})"
        )));
    }
    let Value::Object(top) = value else {
        return Judged::only(Verdict::Manual(
            "holds a JSON value at the top that is not an object".to_owned(),
        ));
    };
    let old = match &target.watch {
        Watch::Hooks(place) if target.hooks => first_version_at(&top, place),
        _ => 0,
    };
    if old > 0 {
        return Judged::only(Verdict::Refused(format!(
            "has hooks of the first version of Kioku (commands that start {FIRST_VERSION}): {old} found; take them out first or the opening arrives twice\nhint: the owner takes them out by hand; the installer never changes them and --adopt does not replace them"
        )));
    }
    let mut adopted = 0;
    let mut stripped = top.clone();
    let found = strip(&mut stripped, target);
    if let Some(cause) = stops(&found, target.adopt) {
        return Judged::only(Verdict::Refused(cause));
    }
    root = top;
    if target.adopt && found.foreign > 0 {
        root = stripped;
        adopted = found.foreign;
    }
    if let Some(cause) = stale(wants, &root, &target.known) {
        return Judged::only(Verdict::Refused(cause));
    }
    match apply(wants, &mut root) {
        Ok(added) if added.is_empty() => Judged::only(Verdict::Unchanged),
        Ok(mut added) => {
            if adopted > 0 {
                added.insert(0, said(adopted));
            }
            Judged {
                verdict: Verdict::Update,
                added,
                sha: None,
            }
        }
        Err(verdict) => Judged::only(verdict),
    }
}

/// Reads the file of the plan and gives it its verdict.
pub(crate) fn judge(target: &Target) -> Judged {
    let path = &target.path;
    if let Some(cause) = &target.stop {
        return Judged::only(Verdict::Manual(cause.clone()));
    }
    let length = match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => {
            return Judged::only(Verdict::Refused("is a folder, not a file".to_owned()));
        }
        Ok(meta) if meta.len() > MAX_BYTES => {
            return Judged::only(Verdict::Manual(
                "is larger than 4 MiB, which the installer does not read".to_owned(),
            ));
        }
        Ok(meta) => Some(meta.len()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink()) {
                return Judged::only(Verdict::Refused("is a link that leads nowhere".to_owned()));
            }
            None
        }
        Err(_) => {
            return Judged::only(Verdict::Refused("cannot be looked at".to_owned()));
        }
    };
    if !writable(path) {
        return Judged::only(Verdict::Refused("cannot be written".to_owned()));
    }
    let bytes = match length {
        Some(length) if length > 0 => match std::fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(_) => return Judged::only(Verdict::Refused("cannot be read".to_owned())),
        },
        _ => None,
    };
    let sha = bytes.as_deref().map(of_bytes);
    let judged = match (&target.body, bytes) {
        (Body::Json(wants), found) => judge_json(target, wants, found.as_deref()),
        (Body::Toml { block, off }, found) => {
            let wanted = (block.as_deref(), *off);
            let (verdict, added) = install_toml::judge(wanted, found.as_deref(), &target.known);
            Judged {
                verdict,
                added,
                sha: None,
            }
        }
        (Body::File { .. }, None) => Judged::only(Verdict::Create),
        (Body::File { bytes, .. }, Some(found)) if &found == bytes => {
            Judged::only(Verdict::Unchanged)
        }
        (Body::File { .. }, Some(found)) if target.known.contains(&of_bytes(&found)) => {
            if target.refill {
                Judged {
                    verdict: Verdict::Update,
                    added: vec!["filled again".to_owned()],
                    sha: None,
                }
            } else {
                Judged::only(Verdict::Refused(cause(1)))
            }
        }
        (Body::File { .. }, Some(_)) => Judged::only(Verdict::Refused(NOT_OURS.to_owned())),
    };
    Judged { sha, ..judged }
}

/// What a plan or a run says of the hooks that it replaces.
fn said(count: usize) -> String {
    let word = if count == 1 { "hook" } else { "hooks" };
    format!("adopt {count} {word}")
}
