//! What the installer finds in a file it would change, and the verdict it gives the file. The verdict reads the file and
//! nothing else: it never writes, and a cause never repeats a value that is in the file, only the names of the places and
//! of the keys of the installer.

use crate::hookup_trust::plain;
use crate::install_disk::writable;
use crate::install_json::{FIRST_VERSION, first_version, layout};
use crate::install_other::Watch;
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
}

/// What the installer wants a file to hold.
pub(crate) enum Body {
    /// JSON, edited in the places that the wants say.
    Json(Vec<Want>),
    /// A whole file of text.
    Text(String),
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
}

/// The one verdict of a file. A cause goes after the path of the file in the line that refuses.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
    Create,
    Update,
    Unchanged,
    Manual(String),
    Refused(String),
}

/// A verdict, what it adds to the file and whether the order of the keys of the file changes.
pub(crate) struct Judged {
    pub(crate) verdict: Verdict,
    pub(crate) added: Vec<String>,
    pub(crate) reordered: bool,
}

impl Judged {
    fn only(verdict: Verdict) -> Self {
        Self {
            verdict,
            added: Vec::new(),
            reordered: false,
        }
    }
}

/// The path of a file in a line, in plain ASCII.
pub(crate) fn shown(path: &Path) -> String {
    plain(&path.display().to_string())
}

fn dotted(place: &[String]) -> String {
    place.join(".")
}

/// The object at `place`, made of nothing but objects, which are created when they are not there.
fn descend<'a>(
    mut object: &'a mut Map<String, Value>,
    place: &[String],
) -> Result<&'a mut Map<String, Value>, Verdict> {
    for (depth, name) in place.iter().enumerate() {
        let next = object
            .entry(name.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        let here = place.get(..=depth).unwrap_or_default();
        object = next
            .as_object_mut()
            .ok_or_else(|| Verdict::Manual(format!("`{}` is not a JSON object", dotted(here))))?;
    }
    Ok(object)
}

/// Puts the pairs in the object at `place`; the pairs that are already there with the same value are left. Says how many
/// were added.
fn add_keys(
    root: &mut Map<String, Value>,
    (place, pairs): (&[String], &[(String, Value)]),
) -> Result<usize, Verdict> {
    let object = descend(root, place)?;
    let mut added = 0_usize;
    for (name, value) in pairs {
        match object.get(name) {
            None => {
                object.insert(name.clone(), value.clone());
                added = added.saturating_add(1);
            }
            Some(found) if found == value => {}
            Some(_) => {
                let mut full = place.to_vec();
                full.push(name.clone());
                return Err(Verdict::Refused(format!(
                    "`{}` exists and is not from this installer",
                    dotted(&full)
                )));
            }
        }
    }
    Ok(added)
}

/// Puts the items at the end of the list at `place`, leaving the ones that are already in it. Says how many were added.
fn add_items(
    root: &mut Map<String, Value>,
    (place, items): (&[String], &[Value]),
) -> Result<usize, Verdict> {
    let (Some((leaf, parents)), true) = (place.split_last(), !place.is_empty()) else {
        return Ok(0);
    };
    let object = descend(root, parents)?;
    let entry = object
        .entry(leaf.clone())
        .or_insert_with(|| Value::Array(Vec::new()));
    let Value::Array(list) = entry else {
        return Err(Verdict::Manual(format!(
            "`{}` is not a JSON array",
            dotted(place)
        )));
    };
    let mut added = 0_usize;
    for item in items {
        if !list.contains(item) {
            list.push(item.clone());
            added = added.saturating_add(1);
        }
    }
    Ok(added)
}

/// Applies the wants to the content of a file and says what was added, in words that name no value of the file.
fn apply(wants: &[Want], root: &mut Map<String, Value>) -> Result<Vec<String>, Verdict> {
    let mut said = Vec::new();
    let mut groups: Vec<(String, usize)> = Vec::new();
    for want in wants {
        match want {
            Want::Keys { place, pairs } => {
                let count = add_keys(root, (place, pairs))?;
                match (count, pairs.first()) {
                    (0, _) => {}
                    (1, Some((name, _))) => {
                        let mut full = place.clone();
                        full.push(name.clone());
                        said.push(format!("key {}", dotted(&full)));
                    }
                    _ => said.push(format!("{} +{count} keys", dotted(place))),
                }
            }
            Want::Items { place, items } => {
                let count = add_items(root, (place, items))?;
                let label = place.first().cloned().unwrap_or_default();
                match groups.iter_mut().find(|(name, _)| *name == label) {
                    Some((_, total)) => *total = total.saturating_add(count),
                    None => groups.push((label, count)),
                }
            }
        }
    }
    for (label, count) in groups.into_iter().filter(|(_, count)| *count > 0) {
        said.insert(
            0,
            format!(
                "{label} +{count} {}",
                if count == 1 { "group" } else { "groups" }
            ),
        );
    }
    Ok(said)
}

fn judge_json(target: &Target, wants: &[Want], found: Option<&[u8]>) -> Judged {
    let mut root = Map::new();
    let Some(bytes) = found else {
        return match apply(wants, &mut root) {
            Ok(added) => Judged {
                verdict: Verdict::Create,
                added,
                reordered: false,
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
    let Value::Object(top) = value else {
        return Judged::only(Verdict::Manual(
            "holds a JSON value at the top that is not an object".to_owned(),
        ));
    };
    let old = first_version(&Value::Object(top.clone()));
    if target.hooks && old > 0 {
        return Judged::only(Verdict::Refused(format!(
            "has hooks of the first version of Kioku (commands that start {FIRST_VERSION}): {old} found; take them out first or the opening arrives twice"
        )));
    }
    root = top;
    match apply(wants, &mut root) {
        Ok(added) if added.is_empty() => Judged::only(Verdict::Unchanged),
        Ok(added) => Judged {
            verdict: Verdict::Update,
            added,
            reordered: shape.unsorted,
        },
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
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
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
    match (&target.body, bytes) {
        (Body::Json(wants), found) => judge_json(target, wants, found.as_deref()),
        (Body::Text(_), None) => Judged::only(Verdict::Create),
        (Body::Text(wanted), Some(found)) if found == wanted.as_bytes() => {
            Judged::only(Verdict::Unchanged)
        }
        (Body::Text(_), Some(_)) => Judged::only(Verdict::Refused(
            "exists and is not from this installer".to_owned(),
        )),
    }
}
