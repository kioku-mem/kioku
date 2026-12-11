//! Helpers for the tests of `kioku admin install --package`: the made-up package that lives with the tests, a copy of it
//! that a test can change, and the places where each tool keeps its settings in a home.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, TestResult};
use crate::machine::{Machine, text};
use serde_json::Value;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The name of the list at the top of a package.
pub const LIST: &str = "kioku-package.json";
/// The name that the made-up package gives itself.
pub const NAME: &str = "review-kit";
/// The mark that the settings of a package write for the folder of the settings of its tool.
pub const MARK: &str = "{{agent_dir}}";

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The made-up package, as it is in the repository.
pub fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("package")
}

fn copy_tree(from: &Path, to: &Path) -> TestResult {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let path = entry?.path();
        let name = path.file_name().ok_or("no name")?;
        if path.is_dir() {
            copy_tree(&path, &to.join(name))?;
        } else {
            std::fs::copy(&path, to.join(name))?;
        }
    }
    Ok(())
}

/// A copy of the made-up package in the folder of the test, outside the home of the user, which the test may change.
pub fn copy(machine: &Machine) -> Result<PathBuf, Box<dyn Error>> {
    copy_of(machine, &fixture())
}

/// A copy of the made-up package in `from`, in the folder of the test, which the test may change.
pub fn copy_of(machine: &Machine, from: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = machine.rig.sandbox.root().join(format!("package-{number}"));
    copy_tree(from, &dir)?;
    Ok(dir)
}

/// The list of a package as a value.
pub fn list(dir: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&std::fs::read(dir.join(LIST))?)?)
}

/// Writes the list of a package after `change` has changed it.
pub fn change(dir: &Path, change: impl FnOnce(&mut Value)) -> TestResult {
    let mut value = list(dir)?;
    change(&mut value);
    std::fs::write(dir.join(LIST), serde_json::to_vec_pretty(&value)?)?;
    Ok(())
}

/// The folders where the three tools keep their settings, in the home of the user.
pub fn claude(user: &Path) -> PathBuf {
    user.join(".claude")
}

pub fn gemini(user: &Path) -> PathBuf {
    user.join(".gemini").join("config")
}

pub fn opencode(user: &Path) -> PathBuf {
    user.join(".config").join("opencode")
}

/// A run of `kioku admin install --agent bo --package <dir>` with more arguments.
pub fn install(machine: &Machine, dir: &Path, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let folder = text(dir);
    let mut all = vec!["--agent", "bo", "--package", folder.as_str()];
    all.extend_from_slice(args);
    machine.install(&all)
}

/// One file that the made-up package puts: where it goes, where it comes from in the package, and its mode.
pub struct Placed {
    pub path: PathBuf,
    pub source: &'static str,
    pub mode: u32,
}

/// Every file that the made-up package puts in a home when the run takes the three tools.
pub fn placed(user: &Path) -> Vec<Placed> {
    let one = |dir: PathBuf, target: &str, source: &'static str, mode: u32| Placed {
        path: dir.join(target),
        source,
        mode,
    };
    let mut all = Vec::new();
    for dir in [claude(user), gemini(user), opencode(user)] {
        let review = "skills/review/SKILL.md";
        let lint = "skills/lint/SKILL.md";
        all.push(one(dir.clone(), review, review, 0o644));
        all.push(one(dir, lint, lint, 0o644));
    }
    for dir in [claude(user), gemini(user)] {
        all.push(one(dir, "review-kit/gate.sh", "bin/gate.sh", 0o755));
    }
    all.push(one(
        claude(user),
        "review-kit/logo.png",
        "assets/logo.png",
        0o644,
    ));
    all
}

/// The bytes of a file of the made-up package.
pub fn source(name: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(std::fs::read(fixture().join(name))?)
}
