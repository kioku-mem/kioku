//! `kioku setup` stopped by a write that fails after the first write: everything it changed is put back, and it says so in
//! plain words, with the name of the tool and the cause and no path. The failure is a real one: the file of the settings
//! of Cursor can be written, so the plan takes it, but its folder is read-only, so the write by a temporary file next to it
//! fails. Each test starts the executable from outside, with a throwaway home folder and stub programs.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/setup.rs"]
mod setup;

use harness::TestResult;
use machine::{SETTINGS, put};
use setup::Computer;
use std::os::unix::fs::PermissionsExt;

const UNFINISHED: &str = "Kioku could not finish, so nothing was changed.

Cursor: its settings could not be written, because they are read-only.
Everything Kioku had changed in this run is back as it was.

Run kioku setup again. If it stops again, kioku setup --list shows each setting Kioku would change.
";

// the settings of Claude Code are written first and put back when Cursor fails; nothing of the run stays.
#[test]
fn a_write_that_fails_puts_everything_back_and_says_it_plainly() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    let user = computer.user();
    let settings = user.join(SETTINGS);
    put(&settings, b"{\"theme\": \"dark\"}\n")?;
    let cursor = user.join(".cursor");
    let servers = cursor.join("mcp.json");
    put(&servers, b"{}\n")?;
    std::fs::create_dir_all(cursor.join("rules"))?;
    std::fs::set_permissions(&cursor, std::fs::Permissions::from_mode(0o555))?;
    let out = computer.run(&["setup"]);
    std::fs::set_permissions(&cursor, std::fs::Permissions::from_mode(0o755))?;
    let out = out?;
    assert_eq!((out.code, out.stdout.as_str()), (1, UNFINISHED), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(std::fs::read(&settings)?, b"{\"theme\": \"dark\"}\n");
    assert_eq!(std::fs::read(&servers)?, b"{}\n");
    assert!(!user.join(".claude/rules").exists());
    assert!(!user.join(".config/kioku/install.json").exists());
    assert!(!computer.started());
    Ok(())
}

/// A `claude` that ends well, except when it is asked to add the server: then it spoils the database of the house, which
/// the run opened before, and fails.
const SPOILS_THE_HOUSE: &str = "#!/bin/sh\n[ \"$2\" = add-json ] && { printf 'not a database' > \"$HOME/.kioku/kioku.db\"; exit 1; }\nexit 0\n";

// a house that cannot be described after the run stopped does not hide what the stop says.
#[test]
fn a_house_that_cannot_be_described_does_not_hide_the_stop() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    put(&computer.bin.join("claude"), SPOILS_THE_HOUSE.as_bytes())?;
    let out = computer.run(&["setup"])?;
    let expected = "Kioku could not finish, so nothing was changed.

Claude Code: its settings could not be written, because something on this computer stopped the write.
Everything Kioku had changed in this run is back as it was.

Run kioku setup again. If it stops again, kioku setup --list shows each setting Kioku would change.
";
    assert_eq!((out.code, out.stdout.as_str()), (1, expected), "{out:?}");
    assert!(!computer.user().join(SETTINGS).exists(), "{out:?}");
    Ok(())
}
