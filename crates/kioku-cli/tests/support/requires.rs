//! Helpers for the tests of the requirements of a package: the made-up requirements of `tests/fixtures/package/requires`, each
//! a script of `sh` that the list names with the mark of the folder of the package, and what they leave in the home of the user.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::TestResult;
use crate::package::change;
use serde_json::{Value, json};
use std::error::Error;
use std::path::Path;

/// The shell that the commands of the made-up requirements start: the program looks for nothing in `PATH` for them.
pub const SH: &str = "/bin/sh";
/// The marks that the commands of a requirement may have.
pub const PACKAGE_DIR: &str = "{{package_dir}}";
pub const USER_DIR: &str = "{{user_dir}}";
pub const HOUSE_DIR: &str = "{{house_dir}}";
pub const AGENT_DIR: &str = "{{agent_dir}}";
/// The system the test runs on, as a list of requirements names it.
pub const HERE: &str = std::env::consts::OS;
/// A system that a list of requirements may name and that is not the one of the test: Linux on macOS, macOS anywhere else.
pub const ELSEWHERE: &str = if cfg!(target_os = "macos") {
    "linux"
} else {
    "macos"
};

/// A command that starts the made-up script `name` of the package with `words`.
pub fn script(name: &str, words: &[&str]) -> Value {
    let mut all = vec![SH.to_owned(), format!("{PACKAGE_DIR}/requires/{name}")];
    all.extend(words.iter().map(|word| (*word).to_owned()));
    json!(all)
}

/// A requirement named `name` that `check` looks for and that `put` puts on the system of the test.
pub fn requirement(name: &str, check: Value, put: Value) -> Value {
    let mut install = serde_json::Map::new();
    install.insert(HERE.to_owned(), put);
    let mut one = serde_json::Map::new();
    one.insert("name".to_owned(), json!(name));
    one.insert("check".to_owned(), check);
    one.insert("install".to_owned(), Value::Object(install));
    Value::Object(one)
}

/// The requirement that is always there.
pub fn there() -> Value {
    requirement(
        "there",
        script("there.sh", &[]),
        script("there.sh", &["put"]),
    )
}

/// The requirement that is missing until it is put; it keeps its calls and its mark in the home of the user.
pub fn missing() -> Value {
    requirement(
        "missing",
        script("missing.sh", &["check", USER_DIR]),
        script("missing.sh", &["put", USER_DIR]),
    )
}

/// The requirement that is missing and cannot be put.
pub fn refuses() -> Value {
    requirement(
        "refuses",
        script("refuses.sh", &["check"]),
        script("refuses.sh", &["put"]),
    )
}

/// The requirement that puts the program of `OpenCode` where its own installer would.
pub fn agent() -> Value {
    let mut value = requirement(
        "made-up-opencode",
        script("agent.sh", &["check", USER_DIR]),
        script("agent.sh", &["put", USER_DIR]),
    );
    if let Some(object) = value.as_object_mut() {
        object.insert("provides".to_owned(), json!("opencode"));
    }
    value
}

/// Gives the package in `dir` these requirements.
pub fn give(dir: &Path, requires: Value) -> TestResult {
    change(dir, |list| {
        if let Some(top) = list.as_object_mut() {
            top.insert("requires".to_owned(), requires);
        }
    })
}

/// The calls that the requirement that is missing got, one word for each: `check` or `put`.
pub fn calls(user: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    match std::fs::read_to_string(user.join("calls")) {
        Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

/// The words that the command that put the requirement that is missing got after its folder, one for each line.
pub fn mark(user: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let text = std::fs::read_to_string(user.join("put-mark"))?;
    Ok(text.lines().map(str::to_owned).collect())
}
