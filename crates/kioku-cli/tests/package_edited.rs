//! `kioku admin uninstall` and an item of the settings of a package that the owner edited: the item stays, is said in a `left`
//! line, the run ends with the status of something left, and the files of the package that the item names by their path stay
//! too. The test starts the executable from outside, with a throwaway `HOME` and the made-up package of `tests/fixtures/package`.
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
use machine::{Machine, SETTINGS, text};
use package::{claude, fixture, install, source};
use serde_json::{Value, json};
use undo::{listed, parsed, put_json};

// R12. The owner changes `onFailure` of the hook of the package; `uninstall` leaves that hook with a `left` line, exits 1, and
// does not delete the script that the hook starts, which stays in the manifest.
#[test]
fn an_edited_item_of_a_package_stays_with_the_files_it_names() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let path = user.join(SETTINGS);
    let mut settings = parsed(&path)?;
    let gate = claude(&user).join("review-kit/gate.sh");
    let edited = (settings.pointer_mut("/hooks/PreToolUse"))
        .and_then(Value::as_array_mut)
        .and_then(|groups| groups.last_mut())
        .and_then(|group| group.pointer_mut("/hooks/0/onFailure"))
        .ok_or("no hook of the package")?;
    *edited = json!("allow");
    put_json(&path, &settings)?;

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let left = format!(
        "file {} | left | edited since it was written | hooks.PreToolUse\n",
        text(&path)
    );
    assert!(out.stdout.contains(&left), "{out:?}");
    let named = format!(
        "file {} | left | named by an entry that was left | whole file\n",
        text(&gate)
    );
    assert!(out.stdout.contains(&named), "{out:?}");
    assert!(out.stdout.contains(" | left 2 | "), "{out:?}");
    assert_eq!(std::fs::read(&gate)?, source("bin/gate.sh")?);
    let hook = parsed(&path)?.to_string();
    assert!(hook.contains("\"allow\""), "{hook}");
    assert!(listed(&user)?.contains(&text(&gate)));
    Ok(())
}
