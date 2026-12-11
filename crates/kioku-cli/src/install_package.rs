//! The package of `kioku admin install --package <folder>`: a folder of files with a list at its top, `kioku-package.json`,
//! that says where each file goes in each platform and what goes into the file of settings that the installer already writes
//! for the platform. The list is read and checked whole, with the bytes of each file, before anything is planned: a list that
//! is not right refuses the whole package, with one line that says what.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_checks::{Check, read as read_checks};
use crate::install_fill::check as check_filled;
use crate::install_manifest::load;
use crate::install_questions::{Answers, Question, read as read_questions};
use crate::install_requires::{Requirement, read as read_requires};
use crate::install_sha::of_bytes;
use crate::install_state::folder_of;
use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};

/// The name of the list at the top of a package.
pub(crate) const LIST: &str = "kioku-package.json";
/// The form of the list that this program reads. A list of a bigger number was written for a newer program.
const FORMAT: u64 = 1;
/// The platforms, each with the name that a list gives to the file of settings that the installer writes for it.
pub(crate) const SETTINGS: [(&str, &str); 3] = [
    ("claude-code", "settings.json"),
    ("antigravity", "hooks.json"),
    ("opencode", "opencode.json"),
];
/// The mode of a file that the list says is a program to run.
const RUN_MODE: u32 = 0o755;
/// The mode of any other file of a package.
const FILE_MODE: u32 = 0o644;

/// One file of a package.
pub(crate) struct Item {
    /// Where it is in the package, as the list says it.
    pub(crate) source: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) mode: u32,
    /// The platforms it goes to.
    pub(crate) agents: Vec<String>,
    /// Where it goes, from the folder of the settings of each platform.
    pub(crate) target: PathBuf,
    /// Whether its marks are filled with what the run knows and the answers.
    pub(crate) fill: bool,
}

/// What one entry of the settings of a package adds: keys to an object, or items at the end of a list.
pub(crate) enum Adds {
    Keys(Vec<(String, Value)>),
    Items(Vec<Value>),
}

/// One entry of the settings of a package: the platform, the place in its file of settings, and what it adds there.
pub(crate) struct Setting {
    pub(crate) agent: String,
    pub(crate) place: Vec<String>,
    pub(crate) adds: Adds,
}

/// A package, as its list says it, checked.
pub(crate) struct Package {
    pub(crate) name: String,
    /// The SHA-256 of the bytes of the list.
    pub(crate) sha: String,
    /// The folder of the package, as the command line gave it.
    pub(crate) dir: PathBuf,
    /// The absolute path of the folder, once its links are followed.
    pub(crate) root: PathBuf,
    pub(crate) files: Vec<Item>,
    pub(crate) settings: Vec<Setting>,
    pub(crate) requires: Vec<Requirement>,
    pub(crate) questions: Vec<Question>,
    pub(crate) checks: Vec<Check>,
    /// The answers of the run, once they are taken.
    pub(crate) answers: Answers,
}

/// What a list says, checked: the name, the files, the settings, the requirements, the questions and the checks.
type Parsed = (
    String,
    Vec<Item>,
    Vec<Setting>,
    Vec<Requirement>,
    Vec<Question>,
    Vec<Check>,
);

impl Package {
    /// The refusal of the whole package, with what is wrong.
    pub(crate) fn refuse(&self, what: &str) -> Failure {
        wrong(&self.dir, what)
    }

    /// What the manifest says of the package: its name and the SHA-256 of its list.
    pub(crate) fn record(&self) -> Value {
        json!({"name": self.name, "sha256": self.sha})
    }
}

fn wrong(dir: &Path, what: &str) -> Failure {
    let line = format!("the package in {} is refused: {what}", dir.display());
    Failure::refused(plain(&line))
}

/// A path inside a folder, as a list writes it: relative, and made of names only (no `.`, no `..`, nothing empty).
fn relative(text: &str) -> Option<PathBuf> {
    let path = PathBuf::from(text);
    let names = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    (!text.is_empty() && names).then_some(path)
}

fn text_of<'a>(raw: &'a Value, name: &str, at: &str) -> Result<&'a str, String> {
    raw.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{at} has no text `{name}`"))
}

fn texts(raw: &Value, name: &str, at: &str) -> Result<Vec<String>, String> {
    let list = raw.get(name).and_then(Value::as_array);
    list.and_then(|all| {
        all.iter()
            .map(|one| one.as_str().map(str::to_owned))
            .collect()
    })
    .ok_or_else(|| format!("{at} has no list of texts `{name}`"))
}

/// A platform that the installer knows.
pub(crate) fn agent(name: &str) -> Result<(), String> {
    if SETTINGS.iter().any(|(known, _)| *known == name) {
        Ok(())
    } else {
        Err(format!(
            "the agent {name} is not one of claude-code, antigravity, opencode"
        ))
    }
}

/// A name of a place or of a key, which the manifest writes with dots between the names.
fn named(name: &str) -> Result<(), String> {
    if name.is_empty() || name.contains('.') {
        Err(format!(
            "the name `{name}` is empty or has a dot, which the manifest cannot say"
        ))
    } else {
        Ok(())
    }
}

/// The bytes of the file of the package at `source`, which has to be a file inside the folder `root`.
fn read_source(root: &Path, source: &str) -> Result<Vec<u8>, String> {
    let path = relative(source)
        .ok_or_else(|| format!("the source {source} is not a path inside the package"))?;
    let real = std::fs::canonicalize(root.join(path))
        .map_err(|_| format!("the source {source} is not in the package"))?;
    if !real.starts_with(root) {
        return Err(format!(
            "the source {source} leads out of the package by a link"
        ));
    }
    std::fs::read(&real).map_err(|_| format!("the source {source} is not a file that can be read"))
}

fn file(root: &Path, raw: &Value, at: &str) -> Result<Item, String> {
    let source = text_of(raw, "source", at)?;
    let to = text_of(raw, "target", at)?;
    let target = relative(to)
        .ok_or_else(|| format!("the target {to} is not a path inside the folder of a platform"))?;
    let agents = texts(raw, "agents", at)?;
    for name in &agents {
        agent(name)?;
    }
    let mode = if flag(raw, "executable", at)? {
        RUN_MODE
    } else {
        FILE_MODE
    };
    Ok(Item {
        source: source.to_owned(),
        bytes: read_source(root, source)?,
        mode,
        agents,
        target,
        fill: flag(raw, "fill", at)?,
    })
}

/// A field that is true or false, false when it is missing.
fn flag(raw: &Value, name: &str, at: &str) -> Result<bool, String> {
    match raw.get(name) {
        None | Some(Value::Bool(false)) => Ok(false),
        Some(Value::Bool(true)) => Ok(true),
        Some(_) => Err(format!("{at} has a `{name}` that is not true or false")),
    }
}

fn setting(raw: &Value, at: &str) -> Result<Setting, String> {
    let name = text_of(raw, "agent", at)?;
    agent(name)?;
    let file = text_of(raw, "file", at)?;
    if !SETTINGS.contains(&(name, file)) {
        return Err(format!(
            "the file {file} is not the file of settings that the installer writes for {name}"
        ));
    }
    let place = texts(raw, "place", at)?;
    for part in &place {
        named(part)?;
    }
    let adds = match (raw.get("keys"), raw.get("items")) {
        (Some(Value::Object(keys)), None) => {
            for key in keys.keys() {
                named(key)?;
            }
            Adds::Keys(keys.clone().into_iter().collect())
        }
        (None, Some(Value::Array(items))) if !place.is_empty() => Adds::Items(items.clone()),
        _ => {
            return Err(format!(
                "{at} has neither `keys` (an object) nor `items` (a list, at a place that is not the top)"
            ));
        }
    };
    Ok(Setting {
        agent: name.to_owned(),
        place,
        adds,
    })
}

/// The entries of the list under `name`, each read by `read` with its number.
fn each<T>(
    list: &Value,
    name: &str,
    read: impl Fn(&Value, &str) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let all = list
        .get(name)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{LIST} has no list `{name}`"))?;
    let mut found = Vec::new();
    for (number, raw) in all.iter().enumerate() {
        found.push(read(raw, &format!("{name} {}", number.saturating_add(1)))?);
    }
    Ok(found)
}

fn parse(root: &Path, bytes: &[u8]) -> Result<Parsed, String> {
    let list: Value = serde_json::from_slice(bytes).map_err(|_| format!("{LIST} is not JSON"))?;
    let format = (list.get("format").and_then(Value::as_u64))
        .ok_or_else(|| format!("{LIST} has no number `format`"))?;
    if format > FORMAT {
        return Err(format!(
            "{LIST} is of form {format}, and this program reads form {FORMAT}; a newer program reads it"
        ));
    }
    let name = text_of(&list, "name", LIST)?.to_owned();
    let files = each(&list, "files", |raw, at| file(root, raw, at))?;
    let settings = each(&list, "settings", setting)?;
    let questions = read_questions(&list)?;
    check_filled(&files, &questions)?;
    let (requires, checks) = (read_requires(&list)?, read_checks(&list)?);
    Ok((name, files, settings, requires, questions, checks))
}

/// Reads the package in `dir` and checks it against the one that the manifest in the home `user` has, if any: the program puts
/// a package once and does not bring one up to date.
///
/// # Errors
/// Returns the refusal of a package whose list is missing or not right, and of one that is not the package installed already.
pub(crate) fn open(dir: &Path, user: &Path) -> Result<Package, Failure> {
    let refuse = |what: String| wrong(dir, &what);
    let root = std::fs::canonicalize(dir).map_err(|_| refuse("it is not a folder".to_owned()))?;
    let bytes = std::fs::read(root.join(LIST)).map_err(|_| refuse(format!("it has no {LIST}")))?;
    let (name, files, settings, requires, questions, checks) =
        parse(&root, &bytes).map_err(refuse)?;
    let package = Package {
        name,
        sha: of_bytes(&bytes),
        dir: dir.to_path_buf(),
        root,
        files,
        settings,
        requires,
        questions,
        checks,
        answers: Answers::default(),
    };
    let manifest = load(&folder_of(user)).ok().flatten();
    match manifest.as_ref().and_then(|top| top.get("package")) {
        Some(had) if *had != package.record() => Err(Failure::refused(format!(
            "the package {} is installed already, from another list, and this program does not bring a package up to date\nhint: run `kioku admin uninstall --yes` first, then install the package again",
            plain(had.get("name").and_then(Value::as_str).unwrap_or_default())
        ))),
        _ => Ok(package),
    }
}
