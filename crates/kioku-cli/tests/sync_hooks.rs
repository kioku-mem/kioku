//! `kioku admin sync` writes the hooks of a tool only where the manifest has them: a manifest whose settings of Claude Code
//! have no hooks, as `kioku setup` leaves them where the hooks were not tried, gets none from the sync, and a manifest
//! with them keeps them, pointing at the program that moved. The test does not depend on the system it runs on: it makes
//! the manifest without hooks from the one of `admin install`. Each test starts the executable from outside, with a
//! throwaway `HOME` and programs that the test makes.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/undo.rs"]
mod undo;

use harness::{Out, TestResult};
use hookup::{Call, Installed};
use machine::{Machine, SETTINGS, text};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt::Write;
use undo::{commands, manifest, parsed, put_json, state};

/// A run of `kioku admin sync --yes` by the copy of the program in `program`.
fn sync(machine: &Machine, program: &Installed) -> Result<Out, Box<dyn Error>> {
    Call::new(
        &machine.rig.sandbox,
        &program.exe(),
        &["admin", "sync", "--yes"],
    )
    .path(&text(&machine.bin))
    .run()
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").ok();
            hex
        })
}

/// The commands of the hooks that the settings of Claude Code have.
fn hooks(machine: &Machine) -> Result<Vec<String>, Box<dyn Error>> {
    let settings = parsed(&machine.user().join(SETTINGS))?;
    Ok(settings.get("hooks").map_or_default(commands))
}

/// Takes the hooks out of the settings of Claude Code and out of their line in the manifest, as `kioku setup` leaves them
/// where the hooks were not tried.
fn without_hooks(machine: &Machine) -> TestResult {
    let path = machine.user().join(SETTINGS);
    let mut settings = parsed(&path)?;
    settings
        .as_object_mut()
        .ok_or("the settings are not an object")?
        .remove("hooks");
    put_json(&path, &settings)?;
    let mut held = manifest(&machine.user())?;
    let files = held
        .get_mut("files")
        .and_then(Value::as_array_mut)
        .ok_or("no files")?;
    let line = files
        .iter_mut()
        .find(|record| record.get("path").and_then(Value::as_str) == Some(&text(&path)))
        .ok_or("no line of the settings")?;
    let entries = line
        .get_mut("entries")
        .and_then(Value::as_array_mut)
        .ok_or("no entries")?;
    entries.retain(|entry| {
        let place = entry
            .get("place")
            .and_then(Value::as_str)
            .unwrap_or_default();
        !place.starts_with("hooks.")
    });
    line["sha256"] = Value::String(sha(&std::fs::read(&path)?));
    put_json(&state(&machine.user()).join("install.json"), &held)
}

// a manifest without hooks gets none from the sync of a program that moved; the server and the agent follow it.
#[test]
fn a_manifest_without_hooks_gets_none_from_the_sync() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    undo::install(&machine)?;
    without_hooks(&machine)?;
    assert!(hooks(&machine)?.is_empty());
    let other = Installed::new(true)?;
    let out = sync(&machine, &other)?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(hooks(&machine)?, Vec::<String>::new(), "{out:?}");
    let settings = parsed(&machine.user().join(SETTINGS))?;
    assert!(settings.pointer("/env/KIOKU_AGENT").is_some(), "{settings}");
    Ok(())
}

// a manifest with hooks keeps them through the sync, each one pointing at the program that moved.
#[test]
fn a_manifest_with_hooks_keeps_them_through_the_sync() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    undo::install(&machine)?;
    let before = hooks(&machine)?.len();
    assert!(before > 0);
    let other = Installed::new(true)?;
    let out = sync(&machine, &other)?;
    assert_eq!(out.code, 0, "{out:?}");
    let after = hooks(&machine)?;
    assert_eq!(after.len(), before, "{out:?}");
    let new = text(&other.exe());
    assert!(
        after.iter().all(|command| command.starts_with(&new)),
        "{after:?}"
    );
    Ok(())
}
