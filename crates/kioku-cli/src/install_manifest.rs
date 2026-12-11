//! The manifest of the installer, `install.json` in its folder: for each file that a run wrote, where it is, what was put in
//! it and the SHA-256 of each entry, and what the run did about the house. It holds paths, places and fingerprints, and
//! never a value that the user keeps in a file.

use crate::failure::Failure;
use crate::install_atomic::{Stop, remove_if, replace_if, sha_now};
use crate::install_file::shown;
use crate::install_record::joined;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The form of the manifest that this program writes. A manifest of a bigger number was written by a newer program.
const FORMAT: u64 = 1;
/// The mode of the manifest.
const MODE: u32 = 0o600;
/// The size above which a manifest is not read: the program never writes one this big.
const MAX_BYTES: u64 = 4_194_304;

/// The word of the manifest for the mode in which each platform starts an agent of its own.
pub(crate) const MULTI: &str = "multi";

/// What a run says of itself.
pub(crate) struct Facts<'a> {
    pub(crate) house: &'a str,
    pub(crate) executable: &'a str,
    /// The mode of the run, `simple` or `multi`.
    pub(crate) mode: &'a str,
    /// The platforms that the run took, each with the agent that it starts.
    pub(crate) agents: Vec<(&'a str, &'a str)>,
    /// The name of the package of the run and the SHA-256 of its list; without one, the manifest keeps the package it had.
    pub(crate) package: Option<Value>,
    /// The names of the requirements of the package that the run put; the manifest keeps the ones that it had too.
    pub(crate) put: Vec<String>,
    /// The ids of the questions of the package that the run was given an answer to, never the answers; without a package, the
    /// manifest keeps the ones that it had.
    pub(crate) answered: Option<Vec<String>>,
}

/// The key of the manifest with the names of the requirements that the runs put.
pub(crate) const PUT: &str = "requirements_put";
/// The key of the manifest with the ids of the questions that the last run with the package was given an answer to.
const ANSWERED: &str = "answered";

/// The place of the manifest in the folder of the state.
pub(crate) fn path_in(dir: &Path) -> PathBuf {
    dir.join("install.json")
}

pub(crate) fn not_understood(path: &Path) -> Failure {
    Failure::refused(format!(
        "{} is not a manifest that this program understands\nhint: move it aside if it is not needed; the copies of the files are in the folder next to it",
        shown(path)
    ))
}

/// The manifest that is in the folder, when there is one. A manifest that was written by a newer program, or that is not
/// one, is a refusal.
pub(crate) fn load(dir: &Path) -> Result<Option<Map<String, Value>>, Failure> {
    let path = path_in(dir);
    let found = match std::fs::metadata(&path) {
        Ok(meta) if meta.len() <= MAX_BYTES => std::fs::read(&path),
        Ok(_) => return Err(not_understood(&path)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => Err(error),
    };
    let parsed = found
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let Some(Value::Object(top)) = parsed else {
        return Err(not_understood(&path));
    };
    match top.get("format").and_then(Value::as_u64) {
        Some(number) if number > FORMAT => Err(Failure::refused(format!(
            "{} was written by a newer version of this program (form {number}; this one writes form {FORMAT})\nhint: run the newer program",
            shown(&path)
        ))),
        Some(_) => Ok(Some(top)),
        None => Err(not_understood(&path)),
    }
}

/// What `old` holds under `name` as a list, without the items whose `key` is one of `replaced`.
fn kept(
    old: Option<&Map<String, Value>>,
    name: &str,
    (key, replaced): (&str, &[String]),
) -> Vec<Value> {
    old.and_then(|top| top.get(name))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|item| {
            item.get(key)
                .and_then(Value::as_str)
                .is_none_or(|text| !replaced.iter().any(|new| new == text))
        })
        .cloned()
        .collect()
}

/// The texts of a list of texts, none when it is not one.
pub(crate) fn texts_of(list: Option<&Value>) -> Vec<String> {
    (list.and_then(Value::as_array).into_iter().flatten())
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

fn texts(items: &[Value], key: &str) -> Vec<String> {
    items
        .iter()
        .filter_map(|item| item.get(key).and_then(Value::as_str).map(str::to_owned))
        .collect()
}

/// The manifest after a run: what the old one says of other files and commands stays, and what the run wrote takes the
/// place of what the old one said of the same files.
pub(crate) fn merged(
    old: Option<&Map<String, Value>>,
    facts: &Facts<'_>,
    (files, commands): (Vec<Value>, Vec<Value>),
) -> Value {
    let mut agents = old
        .and_then(|top| top.get("agents"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (platform, agent) in &facts.agents {
        agents.insert((*platform).to_owned(), json!(agent));
    }
    let mut all_files = kept(old, "files", ("path", &texts(&files, "path")));
    all_files.extend(joined(old, files));
    let mut all_commands = kept(old, "commands", ("command", &texts(&commands, "command")));
    all_commands.extend(commands);
    let mut top = json!({
        "format": FORMAT,
        "program": env!("CARGO_PKG_VERSION"),
        "mode": facts.mode,
        "house": facts.house,
        "executable": facts.executable,
        "agents": agents,
        "files": all_files,
        "commands": all_commands,
    });
    let package =
        (facts.package.clone()).or_else(|| old.and_then(|top| top.get("package")).cloned());
    if let (Some(object), Some(package)) = (top.as_object_mut(), package) {
        object.insert("package".to_owned(), package);
    }
    let mut put = texts_of(old.and_then(|top| top.get(PUT)));
    for name in &facts.put {
        if !put.contains(name) {
            put.push(name.clone());
        }
    }
    if let (Some(object), false) = (top.as_object_mut(), put.is_empty()) {
        object.insert(PUT.to_owned(), json!(put));
    }
    let answered = (facts.answered.as_ref().map(|ids| json!(ids)))
        .or_else(|| old.and_then(|top| top.get(ANSWERED)).cloned());
    if let (Some(object), Some(answered)) = (top.as_object_mut(), answered) {
        object.insert(ANSWERED.to_owned(), answered);
    }
    top
}

/// Writes the manifest in place of the one that is there, if any. It is the last thing a run writes.
pub(crate) fn write(dir: &Path, manifest: &Value) -> Result<PathBuf, Failure> {
    let path = path_in(dir);
    let mut text = serde_json::to_string_pretty(manifest).unwrap_or_default();
    text.push('\n');
    let before = sha_now(&path).map_err(|_| not_understood(&path))?;
    match replace_if(&path, text.as_bytes(), MODE, before.as_deref()) {
        Ok(()) => Ok(path),
        Err(Stop::Changed) => Err(Failure::refused(format!(
            "{} changed while the run was writing it",
            shown(&path)
        ))),
        Err(Stop::Io(error)) => Err(Failure::refused(format!(
            "{} could not be written: {}",
            shown(&path),
            crate::hookup_trust::plain(&error.to_string())
        ))),
    }
}

/// Takes the manifest away when it still is the one that was read (`before` is its SHA-256). It is the last thing a run that
/// has nothing left to remember does.
pub(crate) fn delete(dir: &Path, before: Option<&str>) -> Result<(), Failure> {
    let path = path_in(dir);
    match remove_if(&path, before) {
        Ok(()) => Ok(()),
        Err(Stop::Changed) => Err(Failure::refused(format!(
            "{} changed while the run was working",
            shown(&path)
        ))),
        Err(Stop::Io(error)) => Err(Failure::refused(format!(
            "{} could not be removed: {}",
            shown(&path),
            crate::hookup_trust::plain(&error.to_string())
        ))),
    }
}
