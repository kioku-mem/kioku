//! `kioku setup` asks `opencode --version` before writing `OpenCode` settings: `OpenCode` 1.1.50+ gets its `mcp.<name>`
//! server and on Linux its V1 plugin at `plugins/kioku.js` (level 2, works on its own), older `OpenCode` 1.x (below
//! 1.1.50) gets `mcp.<name>` and rules without a plugin (level 1, works when asked), `OpenCode` 2.x gets
//! `mcp.servers.<name>` and on Linux its V2 plugin at `plugins/kioku/index.js` (level 2, works on its own), each plugin
//! with the hooks of its line (the opening, the compact, the tools, the events and the shell), and an
//! `OpenCode` whose version cannot be read or is outside 1.x and 2.x is left untouched and reported as not connected. Each
//! test uses a fake `opencode` program that answers its version.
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
use machine::put;
use serde_json::Value;
use setup::Computer;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Writes a fake `opencode` executable in `dir` with `body`.
fn fake_opencode(dir: &Path, body: &str) -> TestResult {
    let path = dir.join("opencode");
    put(&path, body.as_bytes())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// Reads and parses JSON from `path`.
fn read_json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn check_v1_files(dir: &Path, version: &str) -> TestResult {
    assert!(
        !dir.join("plugins/kioku").exists(),
        "{version}: V2 plugin folder must not be written for OpenCode 1.x"
    );
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        let plugin_text = std::fs::read_to_string(dir.join("plugins/kioku.js"))?;
        assert!(
            plugin_text.contains("export const KiokuPlugin"),
            "{version}: {plugin_text}"
        );
        for hook in [
            "\"experimental.chat.system.transform\"",
            "\"experimental.session.compacting\"",
            "\"tool.execute.after\"",
            "    event: async",
            "\"shell.env\"",
        ] {
            assert!(plugin_text.contains(hook), "{version}: {hook}");
        }
        assert!(!plugin_text.contains('@'), "{version}: a mark stayed");
    } else {
        assert!(!dir.join("plugins").exists(), "{version}");
    }
    assert!(dir.join("kioku-rules.md").is_file(), "{version}");
    let config = read_json(&dir.join("opencode.json"))?;
    assert!(
        config.pointer("/mcp/kioku/command").is_some(),
        "{version}: {config}"
    );
    assert!(
        config.pointer("/mcp/servers").is_none(),
        "{version}: {config}"
    );
    assert_eq!(
        config.pointer("/mcp/kioku/type"),
        Some(&Value::String("local".to_owned())),
        "{version}: {config}"
    );
    assert!(
        config
            .pointer("/instructions/0")
            .and_then(Value::as_str)
            .is_some_and(|path| path.ends_with("kioku-rules.md")),
        "{version}: {config}"
    );
    Ok(())
}

// OpenCode 1.1.50+ receives `mcp.kioku`, `instructions`, and on Linux its V1 plugin at `plugins/kioku.js` (level 2, works
// on its own), and round-trips cleanly through `--list`, a second run and `--undo`.
#[test]
fn opencode_v1_writes_v1_mcp_and_v1_plugin() -> TestResult {
    let expected_line = if cfg!(any(target_os = "linux", target_os = "macos")) {
        "OpenCode: connected. The memory works on its own.\n"
    } else {
        "OpenCode: connected. The memory works when the agent asks for it.\n"
    };
    let expected_list = if cfg!(any(target_os = "linux", target_os = "macos")) {
        "opencode | level 2, works on its own\n"
    } else {
        "opencode | level 1, works when asked\n"
    };
    for version in ["1.19.6", "1.1.50"] {
        let computer = Computer::new(&["opencode"])?;
        fake_opencode(
            &computer.bin,
            &format!(
                "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo '{version}'; exit 0; }}\nexit 1\n"
            ),
        )?;
        let out = computer.run(&["setup"])?;
        assert_eq!(out.code, 0, "{version}: {out:?}");
        assert!(out.stdout.contains(expected_line), "{version}: {out:?}");
        let dir = computer.user().join(".config/opencode");
        check_v1_files(&dir, version)?;

        let list = computer.run(&["setup", "--list"])?;
        assert_eq!(list.code, 0, "{version}: {list:?}");
        assert!(list.stdout.contains(expected_list), "{version}: {list:?}");
        assert!(list.stdout.contains("key mcp.kioku"), "{version}: {list:?}");
        if cfg!(any(target_os = "linux", target_os = "macos")) {
            assert!(
                list.stdout.contains("plugins/kioku.js | created"),
                "{version}: {list:?}"
            );
        }

        let again = computer.run(&["setup"])?;
        assert_eq!(again.code, 0, "{version}: {again:?}");
        assert!(
            again
                .stdout
                .starts_with("Kioku is already set up. Nothing changed.\n"),
            "{version}: {again:?}"
        );
        assert!(again.stdout.contains(expected_line), "{version}: {again:?}");

        let undo = computer.run(&["setup", "--undo"])?;
        assert_eq!(undo.code, 0, "{version}: {undo:?}");
        assert!(
            undo.stdout.contains("OpenCode: disconnected.\n"),
            "{version}: {undo:?}"
        );
        assert!(!dir.join("opencode.json").exists(), "{version}");
        assert!(!dir.join("kioku-rules.md").exists(), "{version}");
        assert!(!dir.join("plugins/kioku.js").exists(), "{version}");
        assert!(!dir.join("plugins").exists(), "{version}");
    }
    Ok(())
}

// OpenCode 1.x before 1.1.50 lacks the `shell.env` plugin hook, so `kioku setup` writes `mcp.kioku` and `kioku-rules.md`
// without a plugin (level 1, works when asked), follows moved binaries without adding a plugin, and undoes cleanly.
#[test]
fn opencode_v1_before_1_1_50_stays_level_1_without_plugin() -> TestResult {
    let expected_line = "OpenCode: connected. The memory works when the agent asks for it.\n";
    for version in ["1.1.4", "1.1.49", "1.0.153"] {
        let computer = Computer::new(&["opencode"])?;
        fake_opencode(
            &computer.bin,
            &format!(
                "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo '{version}'; exit 0; }}\nexit 1\n"
            ),
        )?;
        let out = computer.run(&["setup"])?;
        assert_eq!(out.code, 0, "{version}: {out:?}");
        assert!(out.stdout.contains(expected_line), "{version}: {out:?}");
        let dir = computer.user().join(".config/opencode");
        assert!(!dir.join("plugins").exists(), "{version}: no plugin");
        assert!(dir.join("kioku-rules.md").is_file(), "{version}");
        let config = read_json(&dir.join("opencode.json"))?;
        assert!(config.pointer("/mcp/kioku/command").is_some(), "{version}");
        assert!(config.pointer("/mcp/servers").is_none(), "{version}");

        let list = computer.run(&["setup", "--list"])?;
        assert_eq!(list.code, 0, "{version}: {list:?}");
        assert!(
            list.stdout
                .contains("opencode | level 1, works when asked\n"),
            "{version}: {list:?}"
        );
        assert!(!list.stdout.contains("plugins/"), "{version}: {list:?}");

        let moved = Installed::new(true)?;
        let follow = hookup::Call::new(&computer.sandbox, &moved.exe(), &["setup"])
            .no_home()
            .dir(&computer.sandbox.outside())
            .path(&machine::text(&computer.bin))
            .var("USER", setup::USER)
            .run()?;
        assert_eq!(follow.code, 0, "{version}: {follow:?}");
        assert!(
            !dir.join("plugins").exists(),
            "{version}: no plugin on move"
        );
        let after = read_json(&dir.join("opencode.json"))?;
        assert_eq!(
            after.pointer("/mcp/kioku/command/0"),
            Some(&Value::String(moved.mcp().display().to_string())),
            "{version}: {after}"
        );

        let undo = hookup::Call::new(&computer.sandbox, &moved.exe(), &["setup", "--undo"])
            .no_home()
            .dir(&computer.sandbox.outside())
            .path(&machine::text(&computer.bin))
            .var("USER", setup::USER)
            .run()?;
        assert_eq!(undo.code, 0, "{version}: {undo:?}");
        assert!(!dir.join("opencode.json").exists(), "{version}");
        assert!(!dir.join("kioku-rules.md").exists(), "{version}");
    }
    Ok(())
}

// OpenCode 2.x receives `mcp.servers.kioku`, `instructions`, and on Linux its V2 plugin, and reports working on its own.
#[test]
fn opencode_v2_writes_v2_mcp_and_plugin() -> TestResult {
    let computer = Computer::new(&["opencode"])?;
    fake_opencode(
        &computer.bin,
        "#!/bin/sh\n[ \"$1\" = --version ] && { echo 'opencode v2.4.4'; exit 0; }\nexit 1\n",
    )?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let dir = computer.user().join(".config/opencode");
    let config = read_json(&dir.join("opencode.json"))?;
    assert!(
        config.pointer("/mcp/servers/kioku/command").is_some(),
        "{config}"
    );
    assert!(config.pointer("/mcp/kioku").is_none(), "{config}");
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        assert!(
            out.stdout
                .contains("OpenCode: connected. The memory works on its own.\n"),
            "{out:?}"
        );
        let plugin_text = std::fs::read_to_string(dir.join("plugins/kioku/index.js"))?;
        for hook in [
            "ctx.session.hook(\"context\"",
            "ctx.tool.hook(\"execute.after\"",
            "ctx.event.subscribe(",
            "ctx.shell.hook(\"create.before\"",
        ] {
            assert!(plugin_text.contains(hook), "{hook}");
        }
        assert!(!plugin_text.contains('@'), "a mark stayed");
    } else {
        assert!(
            out.stdout
                .contains("OpenCode: connected. The memory works when the agent asks for it.\n"),
            "{out:?}"
        );
        assert!(!dir.join("plugins").exists());
    }
    Ok(())
}

// An OpenCode whose version cannot be read or is outside 1.x and 2.x is left untouched and reported as not connected,
// while other tools are still connected.
#[test]
fn unknown_or_unsupported_opencode_version_is_left_untouched() -> TestResult {
    let cases = [
        (
            "fails",
            "#!/bin/sh\nexit 1\n",
            "OpenCode: not connected. Kioku could not tell which version of OpenCode this is, so its settings were left as they were.\n",
        ),
        (
            "garbage",
            "#!/bin/sh\necho 'not-a-version'\n",
            "OpenCode: not connected. Kioku could not tell which version of OpenCode this is, so its settings were left as they were.\n",
        ),
        (
            "v0",
            "#!/bin/sh\necho '0.15.0'\n",
            "OpenCode: not connected. Kioku does not know this version of OpenCode, so its settings were left as they were.\n",
        ),
        (
            "v3",
            "#!/bin/sh\necho 'opencode v3.0.0'\n",
            "OpenCode: not connected. Kioku does not know this version of OpenCode, so its settings were left as they were.\n",
        ),
    ];
    for (label, script, expected) in cases {
        let computer = Computer::new(&["claude", "opencode"])?;
        fake_opencode(&computer.bin, script)?;
        let out = computer.run(&["setup"])?;
        assert_eq!(out.code, 1, "{label}: {out:?}");
        assert!(out.stdout.contains(expected), "{label}: {out:?}");
        assert!(
            out.stdout
                .contains("Claude Code: connected. The memory works on its own.\n"),
            "{label}: {out:?}"
        );
        assert!(
            !computer.user().join(".config/opencode").exists(),
            "{label}: OpenCode folder must stay untouched"
        );
    }
    Ok(())
}

// When OpenCode is the only tool and its version cannot be read, setup reports that no tool could be connected.
#[test]
fn unknown_opencode_alone_reports_no_tool_connected() -> TestResult {
    let computer = Computer::new(&["opencode"])?;
    fake_opencode(&computer.bin, "#!/bin/sh\nexit 1\n")?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .starts_with("Kioku could not connect any tool.\n"),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(
            "OpenCode: not connected. Kioku could not tell which version of OpenCode this is, so its settings were left as they were.\n"
        ),
        "{out:?}"
    );
    assert!(!computer.user().join(".config/opencode").exists());
    Ok(())
}

// Moving Kioku to another folder and running `kioku setup` again updates `mcp.kioku` and `plugins/kioku.js` for OpenCode
// 1.x without writing `mcp.servers` or a V2 plugin folder.
#[test]
fn opencode_v1_follows_moved_program_on_second_setup() -> TestResult {
    let computer = Computer::new(&["opencode"])?;
    fake_opencode(
        &computer.bin,
        "#!/bin/sh\n[ \"$1\" = --version ] && { echo '1.19.6'; exit 0; }\nexit 1\n",
    )?;
    let first = computer.run(&["setup"])?;
    assert_eq!(first.code, 0, "{first:?}");
    let moved = Installed::new(true)?;
    let second = hookup::Call::new(&computer.sandbox, &moved.exe(), &["setup"])
        .no_home()
        .dir(&computer.sandbox.outside())
        .path(&machine::text(&computer.bin))
        .var("USER", setup::USER)
        .run()?;
    assert_eq!(second.code, 0, "{second:?}");
    let dir = computer.user().join(".config/opencode");
    let config = read_json(&dir.join("opencode.json"))?;
    assert_eq!(
        config.pointer("/mcp/kioku/command/0"),
        Some(&Value::String(moved.mcp().display().to_string())),
        "{config}"
    );
    assert!(config.pointer("/mcp/servers").is_none(), "{config}");
    assert!(!dir.join("plugins/kioku").exists());
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        let plugin_text = std::fs::read_to_string(dir.join("plugins/kioku.js"))?;
        assert!(
            plugin_text.contains(&moved.exe().display().to_string()),
            "V1 plugin must point to moved kioku: {plugin_text}"
        );
    }
    Ok(())
}

// Another memory set up in OpenCode 1.x `mcp` or `plugin` is named by setup and left untouched.
#[test]
fn opencode_v1_other_memories_are_named_and_left() -> TestResult {
    let computer = Computer::new(&["opencode"])?;
    fake_opencode(
        &computer.bin,
        "#!/bin/sh\n[ \"$1\" = --version ] && { echo '1.19.6'; exit 0; }\nexit 1\n",
    )?;
    let config_path = computer.user().join(".config/opencode/opencode.json");
    put(
        &config_path,
        br#"{"mcp": {"engram": {"type": "local", "command": ["engram", "mcp"]}}, "plugin": ["opencode-memory"]}"#,
    )?;
    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .contains("OpenCode already has other memories, engram and opencode-memory."),
        "{out:?}"
    );
    let config = read_json(&config_path)?;
    assert!(config.pointer("/mcp/engram").is_some(), "{config}");
    assert!(config.pointer("/mcp/kioku").is_some(), "{config}");
    Ok(())
}
