//! Takes out of the content of a file of JSON the entries that the installer put in it and that are still as they were written,
//! and leaves everything else where it is: a key that the user added, an entry that the user edited, and the order of the keys.

use crate::install_foreign::only_hooks;
use crate::install_sha::of_value;
use crate::uninstall_manifest::{Entry, Kind};
use serde_json::{Map, Value};

/// What was done with the entries of a file.
pub(crate) struct Removal<'a> {
    /// The entries that were taken out.
    pub(crate) removed: Vec<&'a Entry>,
    /// The entries that stay because the user edited them.
    pub(crate) left: Vec<&'a Entry>,
}

/// What an entry came to when it was looked for.
enum Found {
    Removed,
    /// It is not in the file any more.
    Absent,
    /// Something else is in its place.
    Differs,
}

fn object_at<'a>(
    root: &'a mut Map<String, Value>,
    path: &[&str],
) -> Option<&'a mut Map<String, Value>> {
    let mut object = root;
    for name in path {
        object = object.get_mut(*name)?.as_object_mut()?;
    }
    Some(object)
}

/// Takes out a key that is still as it was written. A switch that the install turned off and that is still off gets back
/// true when it held true, and goes when it was not there.
fn take_key(root: &mut Map<String, Value>, entry: &Entry) -> Found {
    let place: Vec<&str> = entry.place.split('.').collect();
    let Some((leaf, parents)) = place.split_last() else {
        return Found::Absent;
    };
    let Some(object) = object_at(root, parents) else {
        return Found::Absent;
    };
    match object.get(*leaf) {
        None => Found::Absent,
        Some(value) if of_value(value) == entry.sha => {
            if entry.kind == Kind::Off && entry.raw.get("was") == Some(&Value::Bool(true)) {
                object.insert((*leaf).to_owned(), Value::Bool(true));
            } else {
                object.shift_remove(*leaf);
            }
            Found::Removed
        }
        Some(_) => Found::Differs,
    }
}

/// The list at the place of an entry.
fn list_at<'a>(root: &'a mut Map<String, Value>, place: &str) -> Option<&'a mut Vec<Value>> {
    let parts: Vec<&str> = place.split('.').collect();
    let (leaf, parents) = parts.split_last()?;
    object_at(root, parents)?.get_mut(*leaf)?.as_array_mut()
}

fn take_item(root: &mut Map<String, Value>, entry: &Entry) -> Found {
    let Some(list) = list_at(root, &entry.place) else {
        return Found::Absent;
    };
    match list.iter().rposition(|item| of_value(item) == entry.sha) {
        Some(at) => {
            list.remove(at);
            Found::Removed
        }
        None => Found::Differs,
    }
}

/// The paths of `names` that an item of the list of an entry still names: a hook that was edited and still runs the program of
/// Kioku, or a file that the installer wrote whole, is the entry edited, and one that names none of them is not ours.
pub(crate) fn still_names(
    root: &mut Map<String, Value>,
    entry: &Entry,
    names: &[String],
) -> Vec<String> {
    let Some(list) = list_at(root, &entry.place) else {
        return Vec::new();
    };
    let items: Vec<String> = list.iter().map(Value::to_string).collect();
    (names.iter())
        .filter(|name| items.iter().any(|item| item.contains(&json_text(name))))
        .cloned()
        .collect()
}

/// The text of a string as it is inside a value of JSON, without its quotes.
pub(crate) fn json_text(text: &str) -> String {
    let quoted = Value::String(text.to_owned()).to_string();
    quoted
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or_default()
        .to_owned()
}

/// Takes out the entries of `entries` that are still as they were written. An entry that the user already had is not ours and
/// is not looked at. A key with another value is left. An item that is not there as it was written is left when the list
/// still has an item that names one of `names` (the program of Kioku and the files that the installer wrote whole), and is
/// gone when it has not.
pub(crate) fn remove<'a>(
    root: &mut Map<String, Value>,
    entries: &'a [Entry],
    names: &[String],
) -> Removal<'a> {
    let (mut removed, mut left, mut doubtful) = (Vec::new(), Vec::new(), Vec::new());
    for entry in entries.iter().filter(|entry| !entry.pre_existing) {
        let found = match entry.kind {
            Kind::Key | Kind::Off => take_key(root, entry),
            Kind::Item => take_item(root, entry),
            Kind::File | Kind::Block => Found::Differs,
        };
        match (found, entry.kind) {
            (Found::Removed, _) => removed.push(entry),
            (Found::Differs, Kind::Item) => doubtful.push(entry),
            (Found::Differs, _) => left.push(entry),
            (Found::Absent, _) => {}
        }
    }
    for entry in doubtful {
        if !still_names(root, entry, names).is_empty() {
            left.push(entry);
        }
    }
    Removal { removed, left }
}

/// Takes out of the object at `path` the objects and the lists that are empty, going down to the place. An object or a list that
/// `before` (what the file held before the install) already had is the user's and stays, empty or not.
fn prune_at(map: &mut Map<String, Value>, path: &[&str], before: Option<&Map<String, Value>>) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    let had = before.is_some_and(|held| held.contains_key(*first));
    let empty = match map.get_mut(*first) {
        Some(Value::Object(inner)) => {
            let below = before
                .and_then(|held| held.get(*first))
                .and_then(Value::as_object);
            prune_at(inner, rest, below);
            inner.is_empty()
        }
        Some(Value::Array(list)) => rest.is_empty() && list.is_empty(),
        _ => false,
    };
    if empty && !had {
        map.shift_remove(*first);
    }
}

/// Takes the hooks of Kioku out of the lists of `before` where the installer took entries out, with the entries that the installer
/// took out (an adoption writes again the entries that were already as it writes them), and the lists and objects that this
/// leaves empty. `before` is the copy of what the file held before an adoption: what the installer replaced in it is not the
/// user's, and a list that held only that is not the user's either.
pub(crate) fn forget_hooks(before: &mut Map<String, Value>, removed: &[&Entry]) {
    let ours: Vec<&str> = removed.iter().map(|entry| entry.sha.as_str()).collect();
    for entry in removed.iter().filter(|entry| entry.kind == Kind::Item) {
        let place: Vec<&str> = entry.place.split('.').collect();
        forget_at(before, &place, &ours);
    }
}

fn forget_at(map: &mut Map<String, Value>, path: &[&str], ours: &[&str]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    let (changed, empty) = match map.get_mut(*first) {
        Some(Value::Object(inner)) => (forget_at(inner, rest, ours), inner.is_empty()),
        Some(Value::Array(list)) if rest.is_empty() => {
            let held = list.len();
            list.retain(|item| !only_hooks(item) && !ours.contains(&of_value(item).as_str()));
            (list.len() != held, list.is_empty())
        }
        _ => (false, false),
    };
    if changed && empty {
        map.shift_remove(*first);
    }
    changed
}

/// Takes away the objects and the lists that the removal of `removed` left empty, going up from each place, except the ones that
/// `before` had. A file that the installer made had nothing, which is `None`.
pub(crate) fn prune(
    root: &mut Map<String, Value>,
    removed: &[&Entry],
    before: Option<&Map<String, Value>>,
) {
    for entry in removed {
        let place: Vec<&str> = entry.place.split('.').collect();
        match entry.kind {
            Kind::Item => prune_at(root, &place, before),
            _ => prune_at(
                root,
                place.split_last().map_or(&[][..], |(_, up)| up),
                before,
            ),
        }
    }
}
