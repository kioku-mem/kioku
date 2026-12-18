//! `kioku setup` from a program in another folder than the one that set Kioku up, as after a second install with another
//! `KIOKU_INSTALL_DIR`: the settings that Kioku wrote point at the program that runs now, with their copies, the text says
//! so in one line and the run ends with 0. A setting that the person changed by hand is still left and said. Each test
//! starts the executable from outside, with a throwaway home folder and stub programs.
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
use hookup::Installed;
use machine::{SETTINGS, put, world};
use setup::Computer;

/// A computer with Claude Code and Cursor where `kioku setup` ran once, and the program then put in another folder.
fn moved() -> Result<Computer, Box<dyn std::error::Error>> {
    let mut computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    computer.installed = Installed::new(true)?;
    Ok(computer)
}

/// The first line of a run from the program of another folder.
fn head(computer: &Computer) -> String {
    format!(
        "Kioku is set up. It is in another folder now, {}, and your tools start it from there.",
        computer.installed.dir.display()
    )
}

const AFTER: &str = "
Claude Code: connected. The memory works on its own.
Cursor: connected. The memory works when the agent asks for it.

A copy of every setting that changed is kept.
To see what changed: kioku setup --list
To undo all of it: kioku setup --undo

Restart your tools and say hello.
";

const AGAIN: &str = "Kioku is already set up. Nothing changed.

Claude Code: connected. The memory works on its own.
Cursor: connected. The memory works when the agent asks for it.

To see what is set up: kioku setup --list
To undo all of it: kioku setup --undo
";

// the settings that Kioku wrote now start the program of the new folder, the text says so, and a second run changes
// nothing.
#[test]
fn a_program_in_another_folder_takes_the_tools_with_it() -> TestResult {
    let computer = moved()?;
    let out = computer.run(&["setup"])?;
    let expected = format!("{}\n{AFTER}", head(&computer));
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (0, expected.as_str()),
        "{out:?}"
    );
    let new = computer.installed.dir.display().to_string();
    for file in [SETTINGS, ".cursor/mcp.json"] {
        let text = std::fs::read_to_string(computer.user().join(file))?;
        assert!(text.contains(&new), "{file}: {text}");
    }
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (0, AGAIN), "{out:?}");
    Ok(())
}

// a setting that the person changed by hand is left as it is and said, also when the program moved; the others follow it.
#[test]
fn a_setting_changed_by_hand_is_still_left_after_a_move() -> TestResult {
    let computer = moved()?;
    let servers = computer.user().join(".cursor/mcp.json");
    let changed = r#"{"mcpServers": {"kioku": {"command": "elsewhere"}}}"#;
    put(&servers, changed.as_bytes())?;
    let out = computer.run(&["setup"])?;
    let expected = format!(
        "{}\n
Claude Code: connected. The memory works on its own.
Cursor: connected. You changed one of its Kioku settings by hand, so Kioku left it as it is.

A copy of every setting that changed is kept.
To see what changed: kioku setup --list
To undo all of it: kioku setup --undo

Restart your tools and say hello.
",
        head(&computer)
    );
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (1, expected.as_str()),
        "{out:?}"
    );
    assert_eq!(std::fs::read_to_string(&servers)?, changed);
    Ok(())
}

// a program moved to a folder without kioku-mcp is refused before any setting or manifest is rewritten.
#[test]
fn a_move_without_the_server_changes_nothing() -> TestResult {
    let mut computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let before = world(&[&computer.user()])?;
    computer.installed = Installed::new(false)?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert!(
        out.stderr.contains("kioku-mcp is not next to kioku"),
        "{out:?}"
    );
    assert_eq!(world(&[&computer.user()])?, before);
    Ok(())
}

// a broken file in one tool does not abort a move for healthy tools or leak raw file paths.
#[test]
fn a_broken_tool_is_left_aside_while_healthy_tools_follow_a_move() -> TestResult {
    let computer = moved()?;
    let servers = computer.user().join(".cursor/mcp.json");
    put(&servers, b"{broken json")?;
    let out = computer.run(&["setup"])?;
    let expected = format!(
        "{}\n
Claude Code: connected. The memory works on its own.
Cursor: connected. Its settings have a form Kioku does not understand, so Kioku left them as they are.

A copy of every setting that changed is kept.
To see what changed: kioku setup --list
To undo all of it: kioku setup --undo

Restart your tools and say hello.
",
        head(&computer)
    );
    assert_eq!(
        (out.code, out.stdout.as_str(), out.stderr.as_str()),
        (1, expected.as_str(), ""),
        "{out:?}"
    );
    let new = computer.installed.dir.display().to_string();
    let settings = std::fs::read_to_string(computer.user().join(SETTINGS))?;
    assert!(settings.contains(&new), "{settings}");
    assert_eq!(std::fs::read(&servers)?, b"{broken json");
    Ok(())
}

// when every file entry of Claude Code was edited by hand, a move still updates its MCP server once.
#[test]
fn claude_server_still_follows_a_move_when_settings_were_edited_by_hand() -> TestResult {
    let mut computer = Computer::new(&["claude"])?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let path = computer.user().join(SETTINGS);
    let old_exe = computer.installed.exe().display().to_string();
    let edited = std::fs::read_to_string(&path)?
        .replace(&old_exe, &format!("true && {old_exe}"))
        .replace("\"assistant\"", "\"elsewhere\"");
    put(&path, edited.as_bytes())?;
    let log = computer.sandbox.root().join("claude.log");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexit 0\n",
        log.display()
    );
    put(&computer.bin.join("claude"), script.as_bytes())?;
    computer.installed = Installed::new(true)?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.starts_with(&head(&computer)), "{out:?}");
    assert!(
        out.stdout.contains(
            "Claude Code: connected. You changed one of its Kioku settings by hand, so Kioku left it as it is."
        ),
        "{out:?}"
    );
    let first_log = std::fs::read_to_string(&log)?;
    assert!(
        first_log.contains("mcp remove kioku --scope user"),
        "{first_log}"
    );
    assert!(
        first_log.contains(&computer.installed.mcp().display().to_string()),
        "{first_log}"
    );
    let again = computer.run(&["setup"])?;
    assert_eq!(again.code, 1, "{again:?}");
    assert!(
        again
            .stdout
            .starts_with("Kioku is already set up. Nothing changed.\n"),
        "{again:?}"
    );
    assert_eq!(std::fs::read_to_string(&log)?, first_log);
    Ok(())
}
