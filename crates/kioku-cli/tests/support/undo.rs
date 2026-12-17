//! Helpers for the tests of `kioku admin uninstall`: the manifest and the state folder of the installer, the tree of a home
//! without them, and an install that has to work before anything is taken away.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, TestResult};
use crate::machine::{Machine, put, text};
use serde_json::Value;
use std::error::Error;
use std::path::{Path, PathBuf};

/// The folder of the state of the installer in a home.
pub fn state(user: &Path) -> PathBuf {
    user.join(".config").join("kioku")
}

pub fn parsed(path: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

/// Writes a value of JSON as the installer does: two spaces and a final line break.
pub fn put_json(path: &Path, value: &Value) -> TestResult {
    let mut bytes = serde_json::to_string_pretty(value)?;
    bytes.push('\n');
    put(path, bytes.as_bytes())
}

/// The manifest of the installer, as it is on disk.
pub fn manifest(user: &Path) -> Result<Value, Box<dyn Error>> {
    parsed(&state(user).join("install.json"))
}

/// The paths of the files that the manifest lists.
pub fn listed(user: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let manifest = manifest(user)?;
    let mut paths: Vec<String> = manifest
        .get("files")
        .and_then(Value::as_array)
        .ok_or("no files")?
        .iter()
        .filter_map(|record| record.get("path").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    paths.sort();
    Ok(paths)
}

/// A tree of `world`, in the order of its paths, without the state folder of the installer and without `.config` itself,
/// which holds it.
pub fn without_state(tree: Vec<String>, user: &Path) -> Vec<String> {
    let config = text(&user.join(".config"));
    let kept = format!("{config} ");
    let mut lines: Vec<String> = tree
        .into_iter()
        .filter(|line| !line.starts_with(&text(&state(user))) && !line.starts_with(&kept))
        .collect();
    lines.sort_unstable();
    lines
}

/// Runs the install of every tool for the agent `bo` and checks that it wrote.
pub fn install(machine: &Machine) -> TestResult {
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

/// The lines of the answer that start with `word`.
pub fn lines_with<'a>(out: &'a Out, word: &str) -> Vec<&'a str> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with(word))
        .collect()
}

/// Checks that the answer has no control byte and no letter outside ASCII.
pub fn plain(out: &Out) {
    for stream in [&out.stdout, &out.stderr] {
        assert!(
            stream
                .bytes()
                .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
            "{stream:?}"
        );
    }
}

/// Every string that a key `command` holds in a value of JSON, in the order they are found, followed by the words of the
/// `args` beside it, joined by spaces.
pub fn commands(value: &Value) -> Vec<String> {
    let mut found = Vec::new();
    walk(value, &mut found);
    found
}

fn walk(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            for (name, inner) in object {
                match (name.as_str(), inner) {
                    ("command", Value::String(command)) => {
                        let words = object.get("args").and_then(Value::as_array);
                        let all = std::iter::once(command.as_str())
                            .chain(words.into_iter().flatten().filter_map(Value::as_str));
                        found.push(all.collect::<Vec<_>>().join(" "));
                    }
                    _ => walk(inner, found),
                }
            }
        }
        Value::Array(list) => {
            for inner in list {
                walk(inner, found);
            }
        }
        _ => {}
    }
}
