//! `kioku admin sync` with a package installed brings the entries of Kioku up to date and leaves the files and the settings of
//! the package as they are, without failing. The test starts the executable from outside, with a throwaway `HOME`, the made-up
//! package of `tests/fixtures/package` and programs that the test makes, which leave a mark if they are ever started.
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

use harness::{Out, TestResult};
use hookup::{Call, Installed};
use machine::{Machine, SETTINGS, text, world};
use package::{NAME, claude, fixture, install, source};
use serde_json::Value;
use std::error::Error;
use undo::{manifest, parsed, without_state};

/// A run of `kioku admin sync` by the copy of the program in `program`.
fn sync(machine: &Machine, program: &Installed, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut words = vec!["admin", "sync"];
    words.extend_from_slice(args);
    Call::new(&machine.rig.sandbox, &program.exe(), &words)
        .path(&text(&machine.bin))
        .run()
}

/// The groups of the hooks of one event of the settings of Claude Code.
fn groups(settings: &Value, event: &str) -> Vec<Value> {
    let place = format!("/hooks/{event}");
    settings
        .pointer(&place)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

// P11. After an install with a package, a program that moved is written again in the entries of Kioku, and the files and the
// settings of the package stay as they were; the run ends well, a second one has nothing to do, and `uninstall` after it still
// takes everything away.
#[test]
fn sync_leaves_a_package_as_it_is() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let before = without_state(world(&[&user])?, &user);
    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let old = parsed(&user.join(SETTINGS))?;
    let theirs = groups(&old, "PreToolUse");
    let other = Installed::new(true)?;

    let out = sync(&machine, &other, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let new = parsed(&user.join(SETTINGS))?;
    assert_eq!(groups(&new, "PreToolUse"), theirs);
    let all = new.to_string();
    assert!(all.contains(&text(&other.exe())), "{all}");
    assert!(!all.contains(&text(&machine.rig.installed.exe())), "{all}");
    for name in ["review", "lint"] {
        let file = format!("skills/{name}/SKILL.md");
        assert_eq!(std::fs::read(claude(&user).join(&file))?, source(&file)?);
    }
    let gate = claude(&user).join("review-kit/gate.sh");
    assert_eq!(std::fs::read(gate)?, source("bin/gate.sh")?);
    let package = manifest(&user)?.get("package").cloned().unwrap_or_default();
    assert_eq!(package.get("name").and_then(Value::as_str), Some(NAME));

    let settled = world(&[&user])?;
    let again = sync(&machine, &other, &["--yes"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert_eq!(world(&[&user])?, settled);

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(without_state(world(&[&user])?, &user), before);
    Ok(())
}
