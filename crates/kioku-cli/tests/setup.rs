//! `kioku setup` puts the memory in every tool that it finds, with nothing asked: the house in the home folder of the user,
//! the user of the system as its owner and one agent, `assistant`, in every tool. It says what it did in plain words: the
//! text that was approved for a person with Claude Code and Cursor, the one of a second run, the one of a computer with no
//! tool and the one of a tool that has another memory. Only the owner runs it, and it leaves a house of another folder to
//! `kioku admin install`. Each test starts the executable from outside, with a throwaway home folder and stub programs.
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
use setup::{Computer, USER};

/// What a person with Claude Code and Cursor sees, as it was approved.
const ANA: &str = "Kioku is set up.

Claude Code: connected. The memory works on its own.
Cursor: connected. The memory works when the agent asks for it.

The memory of Claude Code itself is now off, so the two do not get mixed.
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

const NONE: &str = "Kioku is ready, but it found no AI tool on this computer.

Your memory is in its place, and no setting of any tool was changed.
When you install a tool, run kioku setup again.

Kioku knows Claude Code, Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode, Cursor, VS Code, Devin, Kiro and Pi.
If you use another tool, kioku setup --other shows the lines to paste in its settings.
";

const BESIDE: &str = "Kioku is set up.

Claude Code: connected. The memory works on its own.
Cursor: connected. The memory works when the agent asks for it.

Claude Code already has another memory, engram. Kioku did not touch it, and the two will work side by side.
To bring your Engram memories into Kioku: run engram export --all engram.json, then kioku import engram.json.
The memory of Claude Code itself is now off, so the two do not get mixed.
A copy of every setting that changed is kept.
To see what changed: kioku setup --list
To undo all of it: kioku setup --undo

Restart your tools and say hello.
";

/// A computer with Claude Code and Cursor, as the person of the approved text has.
fn with_two() -> Result<Computer, Box<dyn std::error::Error>> {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    Ok(computer)
}

/// The files of the tools under the home folder of the user, without the house.
fn tools_of(computer: &Computer) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let all = world(&[&computer.user()])?;
    let house = computer.user().join(".kioku");
    let house = house.display().to_string();
    Ok(all
        .into_iter()
        .filter(|line| !line.starts_with(&house))
        .collect())
}

// the person with Claude Code and Cursor sees the approved text, letter by letter; the house is in the home folder, its
// owner is the user of the system, the agent is `assistant`, and the house is not new to the first interview.
#[test]
fn ana_sees_the_approved_text() -> TestResult {
    let computer = with_two()?;
    let out = computer.run(&["setup"])?;
    assert_eq!(
        (out.code, out.stdout.as_str(), out.stderr.as_str()),
        (0, ANA, "")
    );
    let agents = computer
        .call(&["admin", "agent", "list"])
        .dir(&computer.user())
        .run()?;
    assert_eq!(
        agents.stdout,
        format!("{USER} | owner\nassistant | agent\n"),
        "{agents:?}"
    );
    let brief = computer
        .call(&["brief"])
        .dir(&computer.user())
        .agent("assistant")
        .run()?;
    assert_eq!(brief.code, 0, "{brief:?}");
    assert!(!brief.stdout.contains("interview"), "{brief:?}");
    let settings = std::fs::read_to_string(computer.user().join(SETTINGS))?;
    assert!(
        settings.contains("\"autoMemoryEnabled\": false"),
        "{settings}"
    );
    assert!(!computer.started());
    Ok(())
}

// said a second time, it changes nothing and says so.
#[test]
fn a_second_run_changes_nothing() -> TestResult {
    let computer = with_two()?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let before = tools_of(&computer)?;
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (0, AGAIN), "{out:?}");
    assert_eq!(tools_of(&computer)?, before);
    Ok(())
}

// with no tool on the computer the memory is still opened, no setting is touched, and the text names the tools that Kioku
// knows and the way for another one.
#[test]
fn with_no_tool_the_memory_is_ready() -> TestResult {
    let computer = Computer::new(&[])?;
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (0, NONE), "{out:?}");
    let left: Vec<String> = std::fs::read_dir(computer.user())?
        .map(|entry| entry.map(|found| found.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    assert_eq!(left, vec![".kioku".to_owned()]);
    Ok(())
}

// a program named `grok` or `pi` without the folder of Cursor or of Pi connects nothing and makes no folder for them.
#[test]
fn a_program_of_a_common_name_alone_connects_nothing() -> TestResult {
    let computer = Computer::new(&["grok", "pi"])?;
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (0, NONE), "{out:?}");
    assert!(!computer.user().join(".cursor").exists(), "{out:?}");
    assert!(!computer.user().join(".pi").exists(), "{out:?}");
    assert!(!computer.started());
    Ok(())
}

// another memory that a tool already has is named by its entry and left where it is.
#[test]
fn another_memory_is_named_and_left() -> TestResult {
    let computer = with_two()?;
    let hook =
        r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "engram save"}]}]}}"#;
    put(&computer.user().join(SETTINGS), hook.as_bytes())?;
    let out = computer.run(&["setup"])?;
    assert_eq!((out.code, out.stdout.as_str()), (0, BESIDE), "{out:?}");
    let settings = std::fs::read_to_string(computer.user().join(SETTINGS))?;
    assert!(settings.contains("engram save"), "{settings}");
    Ok(())
}

// an agent cannot set Kioku up, with a house or before there is one.
#[test]
fn an_agent_is_refused() -> TestResult {
    let computer = with_two()?;
    let before = computer.call(&["setup"]).agent("bo").run()?;
    assert_eq!(before.code, 1, "{before:?}");
    assert!(before.stderr.contains("only the owner"), "{before:?}");
    assert!(!computer.user().join(".kioku").exists());
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let after = computer.call(&["setup"]).agent("assistant").run()?;
    assert_eq!(after.code, 1, "{after:?}");
    assert!(after.stderr.contains("only the owner"), "{after:?}");
    Ok(())
}

// inside a house that is not the one of the home folder, it writes nothing and sends to `kioku admin install`.
#[test]
fn another_house_is_left_to_admin_install() -> TestResult {
    let computer = with_two()?;
    computer.sandbox.open_house("pat", &[])?;
    let out = computer
        .call(&["setup"])
        .dir(&computer.sandbox.house())
        .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("kioku admin install"), "{out:?}");
    assert!(!computer.user().join(".kioku").exists());
    assert!(!computer.user().join(".claude").exists());
    Ok(())
}

// other memories in .claude.json, Claude Code enabledPlugins, and OpenCode plugins folder are also named by setup.
#[test]
fn other_memories_in_claude_state_and_plugins_are_named() -> TestResult {
    let computer = Computer::new(&["claude", "opencode"])?;
    let user = computer.user();
    put(
        &user.join(".claude.json"),
        br#"{"mcpServers": {"mem0": {"command": "mem0-mcp"}}}"#,
    )?;
    put(
        &user.join(SETTINGS),
        br#"{"enabledPlugins": {"claude-mem@market.test": true}}"#,
    )?;
    put(
        &user.join(".config/opencode/plugins/engram.js"),
        b"// plugin\n",
    )?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains(
            "Claude Code already has other memories, claude-mem and mem0. Kioku did not touch them, and they will work side by side with it."
        ),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(
            "OpenCode already has another memory, engram.js. Kioku did not touch it, and the two will work side by side."
        ),
        "{out:?}"
    );
    Ok(())
}

// a system user named `assistant` falls back to `owner` so setup does not collide with the default agent.
#[test]
fn a_user_named_assistant_still_completes_setup() -> TestResult {
    let computer = with_two()?;
    let out = computer
        .call(&["setup"])
        .var("USER", "assistant")
        .var("LOGNAME", "assistant")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    let agents = computer
        .call(&["admin", "agent", "list"])
        .dir(&computer.user())
        .run()?;
    assert_eq!(
        agents.stdout, "owner | owner\nassistant | agent\n",
        "{agents:?}"
    );
    Ok(())
}

// a memory present both as an MCP server and as a plugin with @marketplace is named once without the @ suffix.
#[test]
fn a_memory_in_both_server_and_plugin_is_named_once() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    let user = computer.user();
    let plugin = ["engram", "@", "engram"].concat();
    put(
        &user.join(".claude.json"),
        br#"{"mcpServers": {"engram": {"command": "engram", "args": ["mcp"]}}}"#,
    )?;
    put(
        &user.join(SETTINGS),
        format!("{{\"enabledPlugins\": {{\"{plugin}\": true}}}}").as_bytes(),
    )?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains(
            "Claude Code already has another memory, engram. Kioku did not touch it, and the two will work side by side."
        ),
        "{out:?}"
    );
    assert!(!out.stdout.contains('@'), "{out:?}");
    let list = computer.run(&["setup", "--list"])?;
    assert_eq!(list.code, 0, "{list:?}");
    let notes: Vec<&str> = list
        .stdout
        .lines()
        .filter(|line| line.starts_with("note: another memory is set up in "))
        .collect();
    assert_eq!(notes.len(), 1, "{list:?}");
    assert!(notes[0].ends_with(": engram"), "{notes:?}");
    Ok(())
}

// two genuinely distinct memories are both named, without any @marketplace suffix.
#[test]
fn two_distinct_memories_are_both_named_without_marketplace_suffix() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    let user = computer.user();
    let plugin = ["claude-mem", "@", "thedotmack"].concat();
    put(
        &user.join(".claude.json"),
        br#"{"mcpServers": {"engram": {"command": "engram", "args": ["mcp"]}}}"#,
    )?;
    put(
        &user.join(SETTINGS),
        format!("{{\"enabledPlugins\": {{\"{plugin}\": true}}}}").as_bytes(),
    )?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains(
            "Claude Code already has other memories, claude-mem and engram. Kioku did not touch them, and they will work side by side with it."
        ),
        "{out:?}"
    );
    assert!(!out.stdout.contains('@'), "{out:?}");
    Ok(())
}

// with no OpenCode config yet, setup creates opencode.json; an existing opencode.jsonc with comments is refused untouched.
#[test]
fn opencode_creates_json_and_leaves_commented_jsonc_untouched() -> TestResult {
    let computer = Computer::new(&["opencode"])?;
    let dir = computer.user().join(".config/opencode");
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(dir.join("opencode.json").is_file(), "{out:?}");
    assert!(!dir.join("opencode.jsonc").exists(), "{out:?}");

    let computer2 = Computer::new(&["opencode"])?;
    let dir2 = computer2.user().join(".config/opencode");
    let commented = b"// OpenCode config\n{\n  \"theme\": \"dark\"\n}\n";
    put(&dir2.join("opencode.jsonc"), commented)?;
    let out2 = computer2.run(&["setup"])?;
    assert_eq!(out2.code, 1, "{out2:?}");
    assert!(
        out2.stdout.contains(
            "OpenCode: not connected. Its settings have a form Kioku does not understand, so they were left as they were."
        ),
        "{out2:?}"
    );
    assert_eq!(std::fs::read(dir2.join("opencode.jsonc"))?, commented);
    assert!(!dir2.join("opencode.json").exists(), "{out2:?}");
    Ok(())
}

// Antigravity on Linux and macOS connects with hooks, MCP and rules: setup says the memory works on its own, writes
// hooks.json with the four events of its table, and lists it as level 2.
#[test]
fn antigravity_connects_with_hooks_on_linux_and_macos() -> TestResult {
    let computer = Computer::new(&["agy"])?;
    let dir = computer.user().join(".gemini/config");
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .contains("Antigravity: connected. The memory works on its own."),
        "{out:?}"
    );
    assert!(dir.join("hooks.json").is_file(), "{out:?}");
    let hooks: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("hooks.json"))?)?;
    let events: Vec<&String> = hooks["kioku"]
        .as_object()
        .ok_or("the group kioku")?
        .keys()
        .collect();
    assert_eq!(
        events,
        ["PreInvocation", "PreToolUse", "SessionStart", "Stop"],
        "{hooks}"
    );
    assert!(dir.join("mcp_config.json").is_file(), "{out:?}");
    assert!(dir.join("rules/kioku.md").is_file(), "{out:?}");
    let list = computer.run(&["setup", "--list"])?;
    assert_eq!(list.code, 0, "{list:?}");
    assert!(
        list.stdout
            .contains("antigravity | level 2, works on its own"),
        "{list:?}"
    );
    Ok(())
}

// Codex on Linux and macOS connects with hooks and the server: setup says the memory works on its own and that the hooks
// are approved once with /hooks, writes hooks.json and config.toml, nothing in rules/, and lists it as level 2.
#[test]
fn codex_connects_with_hooks_on_linux_and_macos() -> TestResult {
    let computer = Computer::new(&["codex"])?;
    let dir = computer.user().join(".codex");
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .contains("Codex: connected. The memory works on its own."),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("Codex runs the hooks of Kioku once you approve them with /hooks."),
        "{out:?}"
    );
    assert!(dir.join("hooks.json").is_file(), "{out:?}");
    assert!(dir.join("config.toml").is_file(), "{out:?}");
    assert!(!dir.join("rules").exists(), "{out:?}");
    assert!(!dir.join("AGENTS.md").exists(), "{out:?}");
    let list = computer.run(&["setup", "--list"])?;
    assert_eq!(list.code, 0, "{list:?}");
    assert!(
        list.stdout.contains("codex | level 2, works on its own"),
        "{list:?}"
    );
    assert!(
        list.stdout
            .contains("  approve the hooks of Kioku once in Codex with /hooks"),
        "{list:?}"
    );
    Ok(())
}

// an agent does not set Kioku up with the name of the owner either, and it does not read what `setup` put.
#[test]
fn an_agent_neither_opens_the_memory_nor_lists_what_was_put() -> TestResult {
    let computer = with_two()?;
    for args in [&["setup"][..], &["setup", "--list"]] {
        let out = computer.call(args).agent(USER).run()?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stderr.contains("only the owner"), "{out:?}");
    }
    assert!(!computer.user().join(".kioku").exists());
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let out = computer
        .call(&["setup", "--list"])
        .agent("assistant")
        .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    assert_eq!(computer.run(&["setup", "--list"])?.code, 0);
    Ok(())
}
