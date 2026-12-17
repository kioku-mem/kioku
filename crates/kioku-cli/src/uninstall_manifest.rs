//! The manifest of the installer, read for `kioku admin uninstall`: every file and every entry has the form that the installer
//! writes, or the manifest is refused before anything is touched. The manifest is data of the user's folder, so a path in it
//! has to be absolute, and the copy of a file has to be inside the folder of the copies.

use crate::failure::Failure;
use crate::install_atomic::sha_now;
use crate::install_manifest::{PUT, load, not_understood, path_in, texts_of};
use crate::install_record::REWRITTEN;
use crate::install_server::{Added, RAN};
use serde_json::{Map, Value};
use std::path::{Component, Path, PathBuf};

/// The platform that has a command for the owner to run by hand.
pub(crate) const COMMAND_PLATFORM: &str = "claude-code";
/// What the command of that platform starts with in the manifest.
const COMMAND_START: &str = "claude mcp add-json kioku";

/// What an entry is: a whole file, a key of an object, an item of a list, a block of TOML or a switch turned off.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Kind {
    File,
    Key,
    Item,
    Block,
    Off,
}

/// One entry that the installer put in a file: where, what kind, the SHA-256 of what was put, and whether it was there before.
pub(crate) struct Entry {
    pub(crate) place: String,
    pub(crate) kind: Kind,
    pub(crate) sha: String,
    pub(crate) pre_existing: bool,
    pub(crate) raw: Value,
}

/// One file that the installer wrote.
pub(crate) struct Record {
    pub(crate) platform: String,
    pub(crate) path: PathBuf,
    /// Whether the file did not exist before the install.
    pub(crate) created: bool,
    /// The folders that the install made for it.
    pub(crate) folders: Vec<PathBuf>,
    /// The copy of what the file held before the install.
    pub(crate) backup: Option<PathBuf>,
    /// The SHA-256 of the whole file as the install left it.
    pub(crate) sha: String,
    pub(crate) entries: Vec<Entry>,
    /// Whether the install wrote the file more than once.
    pub(crate) rewritten: bool,
    pub(crate) raw: Value,
}

/// The manifest as it was read.
pub(crate) struct Loaded {
    pub(crate) house: String,
    pub(crate) executable: String,
    pub(crate) records: Vec<Record>,
    /// Whether the manifest has a command of Claude Code; when `server` is none, the owner runs it by hand.
    pub(crate) by_hand: bool,
    /// The server that a run had Claude Code add.
    pub(crate) server: Option<Added>,
    top: Map<String, Value>,
    /// The SHA-256 of the manifest as it was read.
    pub(crate) sha: Option<String>,
}

/// Whether a run limited to `only` takes Claude Code.
fn takes_claude(only: &[String]) -> bool {
    only.is_empty() || only.iter().any(|name| name == COMMAND_PLATFORM)
}

fn absolute(text: &str) -> Option<PathBuf> {
    let path = PathBuf::from(text);
    let plain = path.components().all(|part| part != Component::ParentDir);
    (path.is_absolute() && plain).then_some(path)
}

fn text<'a>(raw: &'a Value, name: &str) -> Option<&'a str> {
    raw.get(name).and_then(Value::as_str)
}

fn entry(raw: &Value) -> Option<Entry> {
    let kind = match text(raw, "kind")? {
        "file" => Kind::File,
        "key" => Kind::Key,
        "item" => Kind::Item,
        "block" => Kind::Block,
        "off" => Kind::Off,
        _ => return None,
    };
    if kind == Kind::Off {
        raw.get("was")?.as_bool()?;
    }
    let place = text(raw, "place")?.to_owned();
    if place.is_empty() != (kind == Kind::File) {
        return None;
    }
    Some(Entry {
        place,
        kind,
        sha: text(raw, "sha256")?.to_owned(),
        pre_existing: raw.get("pre_existing")?.as_bool()?,
        raw: raw.clone(),
    })
}

fn record(raw: &Value, copies: &Path) -> Option<Record> {
    let backup = match raw.get("backup")? {
        Value::Null => None,
        Value::String(name) => Some(absolute(name).filter(|path| path.starts_with(copies))?),
        _ => return None,
    };
    let folders = raw
        .get("created_folders")?
        .as_array()?
        .iter()
        .map(|folder| absolute(folder.as_str()?))
        .collect::<Option<Vec<_>>>()?;
    let entries = raw
        .get("entries")?
        .as_array()?
        .iter()
        .map(entry)
        .collect::<Option<Vec<_>>>()?;
    let rewritten = match raw.get(REWRITTEN) {
        None => false,
        Some(Value::Bool(said)) => *said,
        Some(_) => return None,
    };
    Some(Record {
        platform: text(raw, "platform")?.to_owned(),
        path: absolute(text(raw, "path")?)?,
        created: raw.get("created")?.as_bool()?,
        folders,
        backup,
        sha: text(raw, "sha256")?.to_owned(),
        entries,
        rewritten,
        raw: raw.clone(),
    })
}

/// What a line of the manifest says of a server that a run added: its fingerprint, the program of Claude Code and its folder.
fn added(raw: &Value) -> Option<Added> {
    let config = match raw.get("config")? {
        Value::Null => None,
        Value::String(dir) => Some(absolute(dir)?),
        _ => return None,
    };
    Some(Added {
        sha: text(raw, "sha256")?.to_owned(),
        program: absolute(text(raw, "program")?)?,
        config,
    })
}

/// The manifest that is in the folder of the state, when there is one. A manifest that was written by a newer program, that is
/// not one, or that has a file or an entry of another form is a refusal.
pub(crate) fn open(dir: &Path) -> Result<Option<Loaded>, Failure> {
    let Some(top) = load(dir)? else {
        return Ok(None);
    };
    let path = path_in(dir);
    let odd = || not_understood(&path);
    let copies = dir.join("backups");
    let records: Vec<Record> = top
        .get("files")
        .and_then(Value::as_array)
        .and_then(|all| all.iter().map(|raw| record(raw, &copies)).collect())
        .ok_or_else(odd)?;
    let commands: Vec<&Value> = match top.get("commands") {
        None => Vec::new(),
        Some(Value::Array(list)) => (list.iter())
            .filter(|raw| text(raw, "command").is_some_and(|said| said.starts_with(COMMAND_START)))
            .collect(),
        Some(_) => return Err(odd()),
    };
    let ran = |raw: &&Value| text(raw, "status") == Some(RAN);
    let server = match commands.iter().copied().find(ran) {
        Some(raw) => Some(added(raw).ok_or_else(odd)?),
        None => None,
    };
    Ok(Some(Loaded {
        house: top
            .get("house")
            .and_then(Value::as_str)
            .ok_or_else(odd)?
            .to_owned(),
        executable: top
            .get("executable")
            .and_then(Value::as_str)
            .ok_or_else(odd)?
            .to_owned(),
        records,
        by_hand: !commands.is_empty(),
        server,
        sha: sha_now(&path).map_err(|_| odd())?,
        top,
    }))
}

impl Loaded {
    /// The files of the platforms that `only` names, or all of them when it names none.
    pub(crate) fn chosen(&self, only: &[String]) -> Vec<&Record> {
        self.records
            .iter()
            .filter(|record| only.is_empty() || only.contains(&record.platform))
            .collect()
    }

    /// The names of the requirements of a package that the runs put.
    pub(crate) fn put(&self) -> Vec<String> {
        texts_of(self.top.get(PUT))
    }

    /// The agent that the platform starts, as the manifest says.
    pub(crate) fn agent_of(&self, platform: &str) -> Option<&str> {
        self.top.get("agents")?.get(platform)?.as_str()
    }

    /// The mode that the manifest says, `simple` when it does not say one.
    pub(crate) fn mode(&self) -> &str {
        self.top
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("simple")
    }

    /// The platforms that have a file in the manifest, each once.
    pub(crate) fn platforms(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for record in &self.records {
            if !names.contains(&record.platform.as_str()) {
                names.push(&record.platform);
            }
        }
        names
    }

    /// Whether the command of Claude Code is shown to the owner in a run limited to `only`.
    pub(crate) fn shows_command(&self, only: &[String]) -> bool {
        self.by_hand && takes_claude(only)
    }

    /// The server that a run added, when a run limited to `only` takes it out.
    pub(crate) fn server_in(&self, only: &[String]) -> Option<&Added> {
        self.server.as_ref().filter(|_| takes_claude(only))
    }

    /// The manifest that is left when the run took the entries away, or none when nothing is left to remember. `left` says,
    /// for each file that the run looked at, the entries that stay; `gone` whether the run takes the server out.
    pub(crate) fn after(&self, left: &[(&Record, Vec<&Entry>)], gone: bool) -> Option<Value> {
        let mut files: Vec<Value> = Vec::new();
        for record in &self.records {
            match left.iter().find(|(one, _)| std::ptr::eq(*one, record)) {
                None => files.push(record.raw.clone()),
                Some((_, stay)) if stay.is_empty() => {}
                Some((_, stay)) => {
                    let mut raw = record.raw.clone();
                    if let Some(object) = raw.as_object_mut() {
                        let kept = stay.iter().map(|one| one.raw.clone()).collect();
                        object.insert("entries".to_owned(), Value::Array(kept));
                    }
                    files.push(raw);
                }
            }
        }
        if files.is_empty() {
            return None;
        }
        let has = |name: &str| {
            files
                .iter()
                .any(|raw| text(raw, "platform").is_some_and(|platform| platform == name))
        };
        let mut top = self.top.clone();
        if let Some(Value::Object(agents)) = top.get_mut("agents") {
            let names: Vec<String> = agents.keys().cloned().collect();
            for name in names.into_iter().filter(|name| !has(name)) {
                agents.shift_remove(&name);
            }
        }
        if gone || !has(COMMAND_PLATFORM) {
            top.insert("commands".to_owned(), Value::Array(Vec::new()));
        }
        top.insert("files".to_owned(), Value::Array(files));
        Some(Value::Object(top))
    }
}
