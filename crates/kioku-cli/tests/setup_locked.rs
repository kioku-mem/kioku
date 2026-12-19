//! When `kioku setup` cannot write a tool's settings (`Locked`), the tool's line names the locked path and tells the
//! person what to do: fix the path and run `kioku setup` again, or run the exact command that prints the settings to
//! paste by hand (`kioku admin hookup <tool> --agent assistant` for hook tools, `kioku setup --other` for the rest).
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

// a locked hook tool (Claude Code) names the path, tells to make it writable and run setup again, and gives the exact
// `kioku admin hookup` command; running that suggested command succeeds.
#[test]
fn locked_hook_tool_names_path_and_working_hookup_command() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    let path = computer.user().join(SETTINGS);
    put(&path, b"{}\n")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444))?;
    let out = computer.run(&["setup"]);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
    let out = out?;
    assert_eq!(out.code, 1, "{out:?}");
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with("Claude Code:"))
        .ok_or("no Claude Code line")?;
    let shown = path.display().to_string();
    assert!(
        line.contains(&shown)
            && line.contains("kioku setup")
            && line.contains("kioku admin hookup claude-code --agent assistant"),
        "{line}"
    );
    assert_eq!(std::fs::read(&path)?, b"{}\n");
    let hookup = computer.run(&["admin", "hookup", "claude-code", "--agent", "assistant"])?;
    assert_eq!(hookup.code, 0, "{hookup:?}");
    assert!(hookup.stdout.contains("block settings |"), "{hookup:?}");
    Ok(())
}

// a locked non-hook tool (Cursor) names the path, tells to make it writable and run setup again, and points to
// `kioku setup --other`; running `kioku setup --other` succeeds.
#[test]
fn locked_other_tool_names_path_and_setup_other() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    let path = computer.user().join(".cursor/mcp.json");
    put(&path, b"{}\n")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444))?;
    let out = computer.run(&["setup"]);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
    let out = out?;
    assert_eq!(out.code, 1, "{out:?}");
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with("Cursor:"))
        .ok_or("no Cursor line")?;
    let shown = path.display().to_string();
    assert!(
        line.contains(&shown)
            && line.contains("kioku setup")
            && line.contains("kioku setup --other"),
        "{line}"
    );
    assert_eq!(std::fs::read(&path)?, b"{}\n");
    let other = computer.run(&["setup", "--other"])?;
    assert_eq!(other.code, 0, "{other:?}");
    assert!(other.stdout.contains("\"mcpServers\""), "{other:?}");
    Ok(())
}

// an already-connected tool whose settings are later locked still says connected and gives the next step.
#[test]
fn already_connected_tool_that_becomes_locked_gives_next_step() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let path = computer.user().join(".cursor/mcp.json");
    let before = std::fs::read(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444))?;
    let out = computer.run(&["setup"]);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
    let out = out?;
    assert_eq!(out.code, 1, "{out:?}");
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with("Cursor:"))
        .ok_or("no Cursor line")?;
    let shown = path.display().to_string();
    assert!(
        line.starts_with("Cursor: connected.")
            && line.contains(&shown)
            && line.contains("kioku setup")
            && line.contains("kioku setup --other"),
        "{line}"
    );
    assert_eq!(std::fs::read(&path)?, before);
    Ok(())
}
