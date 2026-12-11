//! Helpers for the tests of the questions and the checks of a package: the made-up package of `tests/fixtures/answers`, which
//! asks two questions, fills one file with the answers and checks what it put, and the places where it puts things.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, TestResult};
use crate::machine::{Machine, text};
use crate::package::{change, claude, copy_of};
use serde_json::{Value, json};
use std::error::Error;
use std::path::{Path, PathBuf};

/// The name that the made-up package gives itself.
pub const NAME: &str = "greeter";
/// Where the filled file goes, from the folder of the settings of each tool.
pub const FILLED: &str = "greeter/greeter.md";
/// Where the file that is not filled goes in the folder of Claude Code.
pub const RAW: &str = "greeter/raw.md";
/// The answer to the question `name` that the tests give, a word that nothing else in a run says.
pub const ZEB: &str = "Zebulon";

/// The made-up package, as it is in the repository.
pub fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("answers")
}

/// A copy of the made-up package that the test may change.
pub fn copy(machine: &Machine) -> Result<PathBuf, Box<dyn Error>> {
    copy_of(machine, &fixture())
}

/// A run of `kioku admin install --agent bo --package <dir>` with more arguments.
pub fn install(machine: &Machine, dir: &Path, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let folder = text(dir);
    let mut all = vec!["--agent", "bo", "--package", folder.as_str()];
    all.extend_from_slice(args);
    machine.install(&all)
}

/// The filled file in the folder of Claude Code of the home `user`.
pub fn filled(user: &Path) -> PathBuf {
    claude(user).join(FILLED)
}

/// Sets the value of `field` in the list of the package in `dir`: at the top, or in the entry `number` of the list `list`.
pub fn set(
    dir: &Path,
    (list, number): (&str, Option<usize>),
    field: &str,
    value: Value,
) -> TestResult {
    change(dir, |top| {
        let place = match number {
            None => Some(top),
            Some(number) => top.get_mut(list).and_then(|all| all.get_mut(number)),
        };
        if let Some(Value::Object(object)) = place {
            object.insert(field.to_owned(), value);
        }
    })
}

/// Gives the package in `dir` these checks.
pub fn checks(dir: &Path, all: Value) -> TestResult {
    set(dir, ("", None), "checks", all)
}

/// A check named `name` of the command `command`, that wants the status `status`.
pub fn check(name: &str, command: &[&str], status: i64) -> Value {
    json!({"name": name, "command": command, "status": status})
}

/// The check of the made-up package, as its list has it.
pub fn greets() -> Result<Value, Box<dyn Error>> {
    let list: Value =
        serde_json::from_slice(&std::fs::read(fixture().join("kioku-package.json"))?)?;
    let first = list.get("checks").and_then(|all| all.get(0)).cloned();
    first.ok_or_else(|| "no check".into())
}
