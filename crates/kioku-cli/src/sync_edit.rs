//! What `kioku admin sync` does with the entries of one file: an entry that is still as it was written and that the program
//! would write differently now is written again in its place, an entry that is not in the file any more is written again, and
//! an entry that the user edited is left. Nothing that the manifest does not have is added, and nothing is ever printed of a
//! value of the file.

use crate::install_apply::descend;
use crate::install_file::{Verdict, Want};
use crate::install_marks::{at, entries as marks_of};
use crate::install_sha::{of_bytes, of_value};
use crate::uninstall_entries::json_text;
use crate::uninstall_manifest::{Entry, Kind};
use serde_json::{Map, Value, json};

/// What a file comes to.
#[derive(Default)]
pub(crate) struct Edit {
    /// What the file will hold, when it changes.
    pub(crate) bytes: Option<Vec<u8>>,
    /// The entries that the run writes, as the manifest holds them.
    pub(crate) marks: Vec<Value>,
    /// The entries of the list that changed their fingerprint: the one that the manifest has and the new one.
    pub(crate) swaps: Vec<(String, String)>,
    /// The entries that were as written and are written again with another value.
    pub(crate) rewritten: usize,
    /// The entries that were not in the file and are written again.
    pub(crate) again: usize,
    /// The places of the entries that stay because the user edited them.
    pub(crate) left: Vec<String>,
}

/// What a verdict of the form of a file says is wrong with it.
fn cause(verdict: Verdict) -> String {
    match verdict {
        Verdict::Manual(text) | Verdict::Refused(text) => text,
        other => format!("{other:?}"),
    }
}

/// The place of an entry of an object.
fn full(place: &[String], name: &str) -> String {
    place
        .iter()
        .map(String::as_str)
        .chain([name])
        .collect::<Vec<_>>()
        .join(".")
}

/// The keys of the object at `place` that the run writes: the ones that are as they were written and that the program writes
/// differently now, and the ones that are not there. A key that the user edited is left. Says them in `edit` and gives the
/// pairs to put.
fn keys(
    root: &Map<String, Value>,
    (place, pairs): (&[String], &[(String, Value)]),
    (entries, edit): (&[Entry], &mut Edit),
) -> Vec<(String, Value)> {
    let mut written = Vec::new();
    for (name, value) in pairs {
        let here = full(place, name);
        let ours = entries
            .iter()
            .find(|entry| entry.kind == Kind::Key && entry.place == here && !entry.pre_existing);
        let Some(entry) = ours else {
            continue;
        };
        let differs = of_value(value) != entry.sha;
        match at(root, place).and_then(|object| object.get(name)) {
            None => edit.again = edit.again.saturating_add(1),
            Some(held) if of_value(held) == entry.sha && differs => {
                edit.rewritten = edit.rewritten.saturating_add(1);
            }
            Some(held) if of_value(held) != entry.sha => {
                edit.left.push(here);
                continue;
            }
            Some(_) => continue,
        }
        written.push((name.clone(), value.clone()));
    }
    written
}

/// The items of the list at `place`: each entry of the manifest at that place takes the item of the same position. An item
/// that is as it was written is replaced in its place; one that is not there is edited when the list still has an item that
/// starts the old program, and is missing when it has not, and a missing one is written again at the end of the list.
fn items(
    root: &mut Map<String, Value>,
    (place, wanted): (&[String], &[Value]),
    (entries, program, edit): (&[Entry], &str, &mut Edit),
) -> Result<Vec<Value>, String> {
    let Some((leaf, parents)) = place.split_last() else {
        return Ok(Vec::new());
    };
    let here = place.join(".");
    let mine: Vec<&Entry> = entries
        .iter()
        .filter(|entry| entry.kind == Kind::Item && entry.place == here)
        .collect();
    let mut list = match at(root, parents).and_then(|object| object.get(leaf)) {
        None => Vec::new(),
        Some(Value::Array(held)) => held.clone(),
        Some(_) => return Err(format!("`{here}` is not a JSON array")),
    };
    let known: Vec<&str> = mine.iter().map(|entry| entry.sha.as_str()).collect();
    let calls = json_text(program);
    let mut edited = list
        .iter()
        .filter(|item| {
            !known.contains(&of_value(item).as_str()) && item.to_string().contains(&calls)
        })
        .count();
    let mut written = Vec::new();
    for (entry, item) in mine
        .iter()
        .zip(wanted)
        .filter(|(entry, _)| !entry.pre_existing)
    {
        let new = of_value(item);
        let spot = list.iter().position(|held| of_value(held) == entry.sha);
        match spot {
            Some(index) if new != entry.sha => {
                if let Some(slot) = list.get_mut(index) {
                    *slot = item.clone();
                }
                edit.rewritten = edit.rewritten.saturating_add(1);
            }
            Some(_) => continue,
            None if edited > 0 => {
                edited = edited.saturating_sub(1);
                edit.left.push(here.clone());
                continue;
            }
            None => {
                list.push(item.clone());
                edit.again = edit.again.saturating_add(1);
            }
        }
        edit.swaps.push((entry.sha.clone(), new));
        written.push(item.clone());
    }
    if !written.is_empty() {
        descend(root, parents)
            .map_err(cause)?
            .insert(leaf.clone(), Value::Array(list));
    }
    Ok(written)
}

/// The edit of a file of JSON whose content is `root`, for the entries that the manifest has.
pub(crate) fn json(
    wants: &[Want],
    root: Map<String, Value>,
    (entries, program): (&[Entry], &str),
) -> Result<Edit, String> {
    let before = root.clone();
    let mut root = root;
    let (mut edit, mut put) = (Edit::default(), Vec::new());
    for want in wants {
        match want {
            Want::Keys { place, pairs } => {
                let written = keys(&root, (place, pairs), (entries, &mut edit));
                for (name, value) in &written {
                    descend(&mut root, place)
                        .map_err(cause)?
                        .insert(name.clone(), value.clone());
                }
                if !written.is_empty() {
                    put.push(Want::Keys {
                        place: place.clone(),
                        pairs: written,
                    });
                }
            }
            // A switch that the install turned off is left as it is: sync does not turn it off again.
            Want::Off { .. } => {}
            Want::Items {
                place,
                items: wanted,
            } => {
                let written = items(&mut root, (place, wanted), (entries, program, &mut edit))?;
                if !written.is_empty() {
                    put.push(Want::Items {
                        place: place.clone(),
                        items: written,
                    });
                }
            }
        }
    }
    if edit.rewritten.saturating_add(edit.again) > 0 {
        let mut text = serde_json::to_string_pretty(&Value::Object(root))
            .map_err(|_| "cannot be written back".to_owned())?;
        text.push('\n');
        edit.bytes = Some(text.into_bytes());
        edit.marks = marks_of(&put, &before);
    }
    Ok(edit)
}

/// The edit of a file that is one whole entry, the plugin of `OpenCode`: `found` is what it holds, none when it is not there.
pub(crate) fn text(wanted: &[u8], found: Option<&[u8]>, entry: Option<&Entry>) -> Edit {
    let mut edit = Edit::default();
    let Some(entry) = entry.filter(|entry| !entry.pre_existing) else {
        return edit;
    };
    let new = of_bytes(wanted);
    match found {
        None => edit.again = 1,
        Some(held) if of_bytes(held) == entry.sha && new != entry.sha => edit.rewritten = 1,
        Some(held) if of_bytes(held) != entry.sha => {
            edit.left.push("whole file".to_owned());
            return edit;
        }
        Some(_) => return edit,
    }
    edit.bytes = Some(wanted.to_vec());
    edit.marks = vec![json!({"place": "", "kind": "file", "sha256": new, "pre_existing": false})];
    edit
}
