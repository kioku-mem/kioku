//! What `kioku setup` and `kioku setup --undo` refuse, and the tools that `setup` leaves as it found them: an agent cannot
//! undo it, a manifest of `kioku admin install` for another house is left to that command, and a tool whose settings
//! already have a Kioku or cannot be written is left with its own line. The undo counts the settings that it left in one
//! tool. Each test starts the executable from outside, with a throwaway home folder and stub programs.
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
use machine::{SETTINGS, put, world};
use serde_json::Value;
use setup::Computer;
use std::os::unix::fs::PermissionsExt;

const ANOTHER_INSTALL: &str = "Kioku is set up in your tools by kioku admin install, for another house or with other agents, so kioku setup leaves it as it is";

const THEIRS: &str = "Kioku is set up.

Claude Code: connected. The memory works on its own.
Cursor: not connected. Its settings already have a Kioku that kioku setup did not put there, so they were left as they were.

The memory of Claude Code itself is now off, so the two do not get mixed.
A copy of every setting that changed is kept.
To see what changed: kioku setup --list
To undo all of it: kioku setup --undo

Restart your tools and say hello.
";

fn locked_writable(path: &std::path::Path) -> String {
    let shown = path.display();
    format!(
        "Cursor: not connected. Its settings cannot be written ({shown}), so they were left as they were. Make {shown} writable and run kioku setup again, or run kioku setup --other for the lines to paste by hand."
    )
}

fn locked_link(path: &std::path::Path) -> String {
    let shown = path.display();
    format!(
        "Cursor: not connected. Its settings cannot be written ({shown}), so they were left as they were. Fix or remove the broken link at {shown} and run kioku setup again, or run kioku setup --other for the lines to paste by hand."
    )
}

const TWO_LEFT: &str = "Claude Code: disconnected, except 2 settings you changed by hand; they were left as they are. kioku setup --list says which.";

/// A computer with Claude Code and Cursor.
fn with_two() -> Result<Computer, Box<dyn std::error::Error>> {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    Ok(computer)
}

// an agent cannot undo what the owner set up, and the settings stay as setup left them.
#[test]
fn undo_is_refused_to_an_agent() -> TestResult {
    let computer = with_two()?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let before = world(&[&computer.user()])?;
    let out = computer
        .call(&["setup", "--undo"])
        .agent("assistant")
        .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("only the owner"), "{out:?}");
    assert_eq!(world(&[&computer.user()])?, before);
    Ok(())
}

// a manifest that `kioku admin install` wrote for another house is left by setup and by its undo, with status 1.
#[test]
fn another_install_is_left_by_setup_and_by_undo() -> TestResult {
    let computer = with_two()?;
    let house = computer.sandbox.house();
    computer.sandbox.open_house("pat", &["bo"])?;
    let install = computer
        .call(&["admin", "install", "--agent", "bo", "--yes"])
        .home_var(&house.display().to_string())
        .dir(&house)
        .run()?;
    assert_eq!(install.code, 0, "{install:?}");
    let before = world(&[&computer.user()])?;
    for args in [&["setup"][..], &["setup", "--undo"]] {
        let out = computer.run(args)?;
        assert_eq!((out.code, out.stdout.as_str()), (1, ""), "{out:?}");
        assert!(out.stderr.contains(ANOTHER_INSTALL), "{out:?}");
        assert_eq!(world(&[&computer.user()])?, before, "{args:?}");
    }
    Ok(())
}

// a tool whose settings already have a Kioku that setup did not put there is left as it was, with its line.
#[test]
fn a_kioku_that_setup_did_not_put_is_left() -> TestResult {
    let computer = with_two()?;
    let servers = computer.user().join(".cursor/mcp.json");
    let theirs = r#"{"mcpServers": {"kioku": {"command": "elsewhere"}}}"#;
    put(&servers, theirs.as_bytes())?;
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (1, THEIRS), "{out:?}");
    assert_eq!(std::fs::read_to_string(&servers)?, theirs);
    Ok(())
}

// a file that cannot be written is seen before anything is written: that tool is left, the other one is connected.
#[test]
fn a_file_that_cannot_be_written_is_left() -> TestResult {
    let computer = with_two()?;
    let servers = computer.user().join(".cursor/mcp.json");
    put(&servers, b"{}\n")?;
    std::fs::set_permissions(&servers, std::fs::Permissions::from_mode(0o444))?;
    let out = computer.run(&["setup"])?;
    std::fs::set_permissions(&servers, std::fs::Permissions::from_mode(0o644))?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|line| line == locked_writable(&servers)),
        "{out:?}"
    );
    assert!(out.stdout.starts_with("Kioku is set up.\n"), "{out:?}");
    assert_eq!(std::fs::read(&servers)?, b"{}\n");
    Ok(())
}

// two settings of one tool changed by hand are counted in its line of the undo; they stay, and the rest is taken out.
#[test]
fn undo_counts_the_settings_it_left() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let path = computer.user().join(SETTINGS);
    let mut settings: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    settings["env"]["KIOKU_AGENT"] = Value::from("elsewhere");
    settings["autoMemoryEnabled"] = Value::from(true);
    put(&path, &serde_json::to_vec_pretty(&settings)?)?;
    let out = computer.run(&["setup", "--undo"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.lines().any(|line| line == TWO_LEFT), "{out:?}");
    let left: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(left["env"]["KIOKU_AGENT"], "elsewhere", "{left}");
    assert_eq!(left["autoMemoryEnabled"], true, "{left}");
    assert!(left.get("hooks").is_none(), "{left}");
    Ok(())
}

// a broken symlink in one tool's settings is seen during planning: that tool is left aside and the others are connected.
#[test]
fn a_broken_symlink_leaves_only_that_tool_aside() -> TestResult {
    let computer = with_two()?;
    let servers = computer.user().join(".cursor/mcp.json");
    let missing = computer.user().join("does-not-exist/mcp.json");
    std::os::unix::fs::symlink(&missing, &servers)?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.starts_with("Kioku is set up.\n"), "{out:?}");
    assert!(
        out.stdout.lines().any(|line| line == locked_link(&servers)),
        "{out:?}"
    );
    assert!(computer.user().join(SETTINGS).is_file());
    assert!(std::fs::symlink_metadata(&servers)?.is_symlink());
    assert_eq!(std::fs::read_link(&servers)?, missing);
    Ok(())
}

// a writable file inside a read-only folder is caught during planning so only that tool is left aside.
#[test]
fn a_file_in_a_read_only_folder_is_left() -> TestResult {
    let computer = with_two()?;
    let cursor = computer.user().join(".cursor");
    let servers = cursor.join("mcp.json");
    put(&servers, b"{}\n")?;
    std::fs::create_dir_all(cursor.join("rules"))?;
    std::fs::set_permissions(&cursor, std::fs::Permissions::from_mode(0o555))?;
    let out = computer.run(&["setup"]);
    std::fs::set_permissions(&cursor, std::fs::Permissions::from_mode(0o755))?;
    let out = out?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.starts_with("Kioku is set up.\n"), "{out:?}");
    assert!(
        out.stdout
            .lines()
            .any(|line| line == locked_writable(&servers)),
        "{out:?}"
    );
    assert!(computer.user().join(SETTINGS).is_file());
    assert_eq!(std::fs::read(&servers)?, b"{}\n");
    Ok(())
}
