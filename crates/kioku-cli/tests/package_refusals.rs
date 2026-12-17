//! A package that is not right is refused whole by `kioku admin install --package`, with one line that says what is wrong and
//! nothing written. The test starts the executable from outside, with a throwaway `HOME`, copies of the made-up package of
//! `tests/fixtures/package` that it spoils one way each, and programs that the test makes, which leave a mark if they are ever
//! started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/package.rs"]
mod package;
#[path = "support/undo.rs"]
mod undo;

use harness::TestResult;
use machine::{Machine, put, text, world};
use package::{LIST, change, claude, install};
use serde_json::{Value, json};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use undo::state;

/// Sets the field `name` of the first entry of the list `list` (`files` or `settings`) of the package in `dir`.
fn first(dir: &Path, (list, name): (&str, &str), value: Value) -> TestResult {
    change(dir, |all| {
        let entry = all.get_mut(list).and_then(|items| items.get_mut(0));
        if let Some(Value::Object(entry)) = entry {
            entry.insert(name.to_owned(), value);
        }
    })
}

/// A spoiled package: what the case does to its copy, and the words of the line that refuses it.
type Spoil = fn(&Path, &Path) -> TestResult;

fn cases() -> Vec<(Spoil, &'static str)> {
    vec![
        (
            |dir, _| Ok(std::fs::remove_file(dir.join(LIST))?),
            "it has no kioku-package.json",
        ),
        (
            |dir, _| Ok(std::fs::write(dir.join(LIST), b"{\"format\": 1,")?),
            "kioku-package.json is not JSON",
        ),
        (
            |dir, _| {
                change(dir, |list| {
                    if let Some(top) = list.as_object_mut() {
                        top.insert("format".to_owned(), json!(2));
                    }
                })
            },
            "kioku-package.json is of form 2, and this program reads form 1; a newer program reads it",
        ),
        (
            |dir, _| first(dir, ("files", "agents"), json!(["cursor"])),
            "unknown platform 'cursor'; the platforms are claude-code, antigravity, opencode",
        ),
        (
            |dir, _| first(dir, ("settings", "file"), json!("config.toml")),
            "the file config.toml is not the file of settings that the installer writes for claude-code",
        ),
        (
            |dir, _| first(dir, ("files", "source"), json!("skills/none/SKILL.md")),
            "the source skills/none/SKILL.md is not in the package",
        ),
        (
            |dir, _| first(dir, ("files", "source"), json!("/etc/hostname")),
            "the source /etc/hostname is not a path inside the package",
        ),
        (
            |dir, _| first(dir, ("files", "source"), json!("skills/../../outside.md")),
            "the source skills/../../outside.md is not a path inside the package",
        ),
        (
            |dir, _| {
                let outside = dir.with_file_name("outside.md");
                put(&outside, b"not in the package\n")?;
                symlink(&outside, dir.join("skills/away.md"))?;
                first(dir, ("files", "source"), json!("skills/away.md"))
            },
            "the source skills/away.md leads out of the package by a link",
        ),
        (
            |dir, _| first(dir, ("files", "target"), json!("/tmp/SKILL.md")),
            "the target /tmp/SKILL.md is not a path inside the folder of a platform",
        ),
        (
            |dir, _| first(dir, ("files", "target"), json!("../SKILL.md")),
            "the target ../SKILL.md is not a path inside the folder of a platform",
        ),
        (
            |dir, user| {
                let away = dir.with_file_name("away");
                std::fs::create_dir_all(&away)?;
                std::fs::create_dir_all(claude(user))?;
                Ok(symlink(&away, claude(user).join("skills"))?)
            },
            "the target skills/review/SKILL.md leads out of the folder of claude-code by a link",
        ),
        (
            |dir, _| first(dir, ("files", "target"), json!("settings.json")),
            "two files go to settings.json in claude-code",
        ),
        (
            |dir, _| first(dir, ("settings", "place"), json!(["hooks.x"])),
            "the name `hooks.x` is empty or has a dot, which the manifest cannot say",
        ),
    ]
}

// P10. Each way to spoil a package refuses it whole, with or without `--yes`: status 1, one line that names the folder of the
// package and what is wrong, and nothing written in the home of the user.
#[test]
fn a_package_that_is_not_right_is_refused_whole() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    for (spoil, what) in cases() {
        machine.reset(&["claude"])?;
        let dir: PathBuf = package::copy(&machine)?;
        spoil(&dir, &user)?;
        let before = world(&[&user])?;
        for args in [&[][..], &["--yes"][..]] {
            let out = install(&machine, &dir, args)?;
            assert_eq!(out.code, 1, "{what}: {out:?}");
            let line = format!("kioku: the package in {} is refused: {what}\n", text(&dir));
            assert_eq!(out.stderr, line, "{what}");
            assert!(out.stdout.is_empty(), "{what}: {out:?}");
            assert_eq!(world(&[&user])?, before, "{what}");
            assert!(!state(&user).exists(), "{what}");
        }
    }
    Ok(())
}
