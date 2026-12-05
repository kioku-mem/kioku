//! What the manifest says of a file that a run writes when an earlier run wrote it too. The file is still the installer's after
//! the second run: what the first run put in it is still ours (the second run only finds it there), the file that the first run
//! made is still made by the installer, and the folders it made are still its folders. The record says that the file was
//! written more than once, so that `uninstall` takes it entry by entry and never from a copy of the file.

use serde_json::{Map, Value, json};

/// The name of the field of a file record that says the installer wrote the file more than once.
pub(crate) const REWRITTEN: &str = "rewritten";

/// The text under `name` of a record.
fn text<'a>(record: &'a Value, name: &str) -> Option<&'a str> {
    record.get(name).and_then(Value::as_str)
}

/// Whether two entries are the same one: the same place and kind, and for an item of a list the same fingerprint too, since
/// a list holds many items at one place.
fn same(old: &Value, new: &Value) -> bool {
    text(old, "place") == text(new, "place")
        && text(old, "kind") == text(new, "kind")
        && (text(old, "kind") != Some("item") || text(old, "sha256") == text(new, "sha256"))
}

/// The entries of a file after a second run: the ones of the first run in their order, each with the fingerprint that the run
/// left (or as it was, when the run did not write it) and with the answer of the first run to whether the user already had
/// it, and then the entries that are new.
fn entries(old: &[Value], new: &[Value]) -> Vec<Value> {
    let mut all: Vec<Value> = old
        .iter()
        .map(|before| match new.iter().find(|now| same(before, now)) {
            Some(now) => {
                let mut kept = now.clone();
                if let (Some(object), Some(had)) =
                    (kept.as_object_mut(), before.get("pre_existing"))
                {
                    object.insert("pre_existing".to_owned(), had.clone());
                }
                kept
            }
            None => before.clone(),
        })
        .collect();
    all.extend(
        new.iter()
            .filter(|now| !old.iter().any(|before| same(before, now)))
            .cloned(),
    );
    all
}

fn list<'a>(record: &'a Value, name: &str) -> &'a [Value] {
    record
        .get(name)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

/// The record of a file that this run wrote, given the record that the manifest already has of it.
fn again(old: &Value, new: Value) -> Value {
    let Value::Object(mut record) = new else {
        return new;
    };
    let made =
        old.get("created") == Some(&json!(true)) || record.get("created") == Some(&json!(true));
    let mut folders: Vec<Value> = list(old, "created_folders").to_vec();
    for folder in record
        .get("created_folders")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        if !folders.contains(folder) {
            folders.push(folder.clone());
        }
    }
    let backup = match old.get("backup") {
        Some(Value::String(_)) => old.get("backup").cloned(),
        _ => record.get("backup").cloned(),
    };
    let all = entries(
        list(old, "entries"),
        record
            .get("entries")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice),
    );
    record.insert("created".to_owned(), json!(made));
    record.insert("created_folders".to_owned(), Value::Array(folders));
    record.insert("backup".to_owned(), backup.unwrap_or(Value::Null));
    record.insert("entries".to_owned(), Value::Array(all));
    record.insert(REWRITTEN.to_owned(), json!(true));
    Value::Object(record)
}

/// The records of the files that a run wrote: the ones that the manifest `old` had no record of are as the run made them, and
/// the ones that it had are the first record with what the run did to the file.
pub(crate) fn joined(old: Option<&Map<String, Value>>, files: Vec<Value>) -> Vec<Value> {
    let before = old
        .and_then(|top| top.get("files"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    files
        .into_iter()
        .map(|record| {
            let path = text(&record, "path");
            match before
                .iter()
                .find(|one| path.is_some() && text(one, "path") == path)
            {
                Some(first) => again(first, record),
                None => record,
            }
        })
        .collect()
}
