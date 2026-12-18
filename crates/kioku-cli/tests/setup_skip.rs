//! `kioku setup` goes on when the settings of a tool have a problem that is seen before anything is written: that tool is
//! left as it was, the others are connected, the line of the tool says why, and the command ends with status 1. A setting of
//! Kioku that the person changed by hand is left too, and its line says so. Each test starts the executable from outside,
//! with a throwaway home folder and stub programs.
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
use machine::put;
use setup::Computer;

const SKIPPED: &str = "Kioku is set up.

Claude Code: connected. The memory works on its own.
OpenCode: not connected. Its settings have a form Kioku does not understand, so they were left as they were.

The memory of Claude Code itself is now off, so the two do not get mixed.
A copy of every setting that changed is kept.
To see what changed: kioku setup --list
To undo all of it: kioku setup --undo

Restart your tools and say hello.
";

const BY_HAND: &str = "Kioku is already set up. Nothing changed.

Claude Code: connected. The memory works on its own.
Cursor: connected. You changed one of its Kioku settings by hand, so Kioku left it as it is.

To see what is set up: kioku setup --list
To undo all of it: kioku setup --undo
";

// a tool with two files of settings, which OpenCode merges, is left as it was; the other one is connected.
#[test]
fn a_tool_with_a_problem_is_left_and_the_others_are_connected() -> TestResult {
    let computer = Computer::new(&["claude", "opencode"])?;
    let dir = computer.user().join(".config/opencode");
    let (json, jsonc) = (dir.join("opencode.json"), dir.join("opencode.jsonc"));
    put(&json, b"{}\n")?;
    put(&jsonc, b"{}\n")?;
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (1, SKIPPED), "{out:?}");
    assert_eq!(std::fs::read(&json)?, b"{}\n");
    assert_eq!(std::fs::read(&jsonc)?, b"{}\n");
    let left: Vec<_> = std::fs::read_dir(&dir)?.collect::<Result<_, _>>()?;
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(!computer.started());
    Ok(())
}

// a setting of Kioku that was changed by hand stays as it is, said again or not.
#[test]
fn a_setting_changed_by_hand_is_left() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let servers = computer.user().join(".cursor/mcp.json");
    let changed = r#"{"mcpServers": {"kioku": {"command": "elsewhere"}}}"#;
    put(&servers, changed.as_bytes())?;
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (1, BY_HAND), "{out:?}");
    assert_eq!(std::fs::read_to_string(&servers)?, changed);
    Ok(())
}

const NONE_CONNECTED: &str = "Kioku could not connect any tool.

Your memory is in its place, and no setting of any tool was changed.

OpenCode: not connected. Its settings have a form Kioku does not understand, so they were left as they were.

kioku setup --list shows each setting Kioku would change.
";

// when every tool that is found is left, the text says that none was connected; the memory is in its place all the same.
#[test]
fn when_no_tool_can_be_connected_the_text_says_so() -> TestResult {
    let computer = Computer::new(&["opencode"])?;
    let dir = computer.user().join(".config/opencode");
    put(&dir.join("opencode.json"), b"{}\n")?;
    put(&dir.join("opencode.jsonc"), b"{}\n")?;
    let out = computer.run(&["setup"])?;
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (1, NONE_CONNECTED),
        "{out:?}"
    );
    assert!(computer.user().join(".kioku").is_dir());
    assert!(!computer.user().join(".config/kioku").exists());
    Ok(())
}

/// A `claude` that refuses `add-json` because a server named `kioku` is already in `.claude.json`.
const SERVER_EXISTS: &str = "#!/bin/sh\n[ \"$2\" = add-json ] && { echo 'MCP server kioku already exists in user config' >&2; exit 1; }\nexit 0\n";

// when `.claude.json` already has a `kioku` server that setup did not put, Claude Code is left aside and Cursor is connected.
#[test]
fn a_foreign_claude_server_leaves_claude_aside_and_connects_cursor() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    put(&computer.bin.join("claude"), SERVER_EXISTS.as_bytes())?;
    let state = computer.user().join(".claude.json");
    let theirs = r#"{"mcpServers": {"kioku": {"type": "stdio", "command": "elsewhere"}}}"#;
    put(&state, theirs.as_bytes())?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.starts_with("Kioku is set up.\n"), "{out:?}");
    assert!(
        out.stdout.lines().any(|line| {
            line == "Claude Code: not connected. Its settings already have a Kioku that kioku setup did not put there, so they were left as they were."
        }),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line == "Cursor: connected. The memory works when the agent asks for it."),
        "{out:?}"
    );
    assert!(computer.user().join(".cursor/mcp.json").is_file());
    assert!(!computer.user().join(".claude/settings.json").exists());
    assert_eq!(std::fs::read_to_string(&state)?, theirs);
    Ok(())
}

// when `.claude.json` already holds the exact same `kioku` server (as after moving `install.json` aside), setup does not
// call `claude mcp add-json` again and does not roll back the run.
#[test]
fn an_identical_claude_server_in_state_is_not_added_again() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    let mcp = computer.installed.mcp().display().to_string();
    let state = computer.user().join(".claude.json");
    let same = format!(
        r#"{{"mcpServers": {{"kioku": {{"type": "stdio", "command": "{mcp}", "args": [], "env": {{"KIOKU_AGENT": "assistant"}}}}}}}}"#
    );
    put(&state, same.as_bytes())?;
    put(&computer.bin.join("claude"), SERVER_EXISTS.as_bytes())?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(computer.user().join(".claude/settings.json").is_file());
    assert!(computer.user().join(".cursor/mcp.json").is_file());
    Ok(())
}
