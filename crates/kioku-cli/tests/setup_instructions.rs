//! `kioku setup` and `kioku setup --list` warn when a connected tool's user-wide instruction file (`CLAUDE.md`,
//! `GEMINI.md`, `AGENTS.md`) mentions another memory, without editing the file and without matching plain `memory`.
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

#[test]
fn setup_and_list_warn_for_instruction_files_without_editing_them() -> TestResult {
    let computer = Computer::new(&["claude", "agy", "opencode"])?;
    let user = computer.user();
    let claude_md = user.join(".claude/CLAUDE.md");
    let gemini_md = user.join(".gemini/GEMINI.md");
    let agents_md = user.join(".config/opencode/AGENTS.md");
    let claude_bytes = b"# Rules\nAlways save notes with Engram (`mcp__engram__mem_save`).\n";
    let gemini_bytes = b"# Rules\nUse claude-mem and mem0 for long-term notes.\n";
    let agents_bytes = b"# Rules\nStore tasks in beads and notes in supermemory.\n";
    put(&claude_md, claude_bytes)?;
    put(&gemini_md, gemini_bytes)?;
    put(&agents_md, agents_bytes)?;

    let before = computer.run(&["setup", "--list"])?;
    assert_eq!(before.code, 0, "{before:?}");
    for (path, mem) in [
        (&claude_md, "engram"),
        (&gemini_md, "claude-mem"),
        (&gemini_md, "mem0"),
        (&agents_md, "beads"),
        (&agents_md, "supermemory"),
    ] {
        let shown = path.display().to_string();
        assert!(
            before
                .stdout
                .lines()
                .any(|line| line.contains(&shown) && line.contains(mem)),
            "missing pre-install warning for {shown} / {mem} in:\n{}",
            before.stdout
        );
    }

    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for (tool, path, mem) in [
        ("Claude Code", &claude_md, "engram"),
        ("Antigravity", &gemini_md, "claude-mem"),
        ("Antigravity", &gemini_md, "mem0"),
        ("OpenCode", &agents_md, "beads"),
        ("OpenCode", &agents_md, "supermemory"),
    ] {
        let shown = path.display().to_string();
        let matched = out
            .stdout
            .lines()
            .find(|line| line.contains(tool) && line.contains(&shown) && line.contains(mem));
        let line = matched.unwrap_or_else(|| {
            panic!(
                "missing setup warning for {tool} / {shown} / {mem} in:\n{}",
                out.stdout
            )
        });
        assert!(
            line.contains("remove or update"),
            "warning must tell the person what they can do: {line}"
        );
    }

    assert_eq!(std::fs::read(&claude_md)?, claude_bytes);
    assert_eq!(std::fs::read(&gemini_md)?, gemini_bytes);
    assert_eq!(std::fs::read(&agents_md)?, agents_bytes);

    let after = computer.run(&["setup", "--list"])?;
    assert_eq!(after.code, 0, "{after:?}");
    for (path, mem) in [
        (&claude_md, "engram"),
        (&gemini_md, "claude-mem"),
        (&agents_md, "beads"),
    ] {
        let shown = path.display().to_string();
        assert!(
            after
                .stdout
                .lines()
                .any(|line| line.contains(&shown) && line.contains(mem)),
            "missing post-install warning for {shown} / {mem} in:\n{}",
            after.stdout
        );
    }
    Ok(())
}

#[test]
fn plain_memory_word_and_missing_instruction_files_do_not_warn() -> TestResult {
    let computer = Computer::new(&["claude", "agy", "opencode"])?;
    let user = computer.user();
    let claude_md = user.join(".claude/CLAUDE.md");
    let bytes = b"# Rules\nKeep memory usage low and prefer in-memory caches.\n";
    put(&claude_md, bytes)?;

    let before = computer.run(&["setup", "--list"])?;
    assert_eq!(before.code, 0, "{before:?}");
    assert!(!before.stdout.contains("CLAUDE.md"), "{before:?}");
    assert!(!before.stdout.contains("GEMINI.md"), "{before:?}");
    assert!(!before.stdout.contains("AGENTS.md"), "{before:?}");

    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.stdout.contains("CLAUDE.md"), "{out:?}");
    assert!(!out.stdout.contains("GEMINI.md"), "{out:?}");
    assert!(!out.stdout.contains("AGENTS.md"), "{out:?}");
    assert_eq!(std::fs::read(&claude_md)?, bytes);
    assert!(!user.join(".gemini/GEMINI.md").exists());
    assert!(!user.join(".config/opencode/AGENTS.md").exists());
    Ok(())
}

#[test]
fn custom_config_dirs_are_checked_for_instruction_files() -> TestResult {
    let computer = Computer::new(&["claude", "opencode"])?;
    let custom_claude = computer.user().join("custom-claude");
    let custom_opencode = computer.user().join("custom-opencode");
    let claude_md = custom_claude.join("CLAUDE.md");
    let agents_md = custom_opencode.join("AGENTS.md");
    put(&claude_md, b"Use basic-memory for notes.\n")?;
    put(&agents_md, b"Use engram for notes.\n")?;

    let list = computer
        .call(&["setup", "--list"])
        .var("CLAUDE_CONFIG_DIR", &custom_claude.display().to_string())
        .var(
            "OPENCODE_CONFIG_DIR",
            &custom_opencode.display().to_string(),
        )
        .run()?;
    assert_eq!(list.code, 0, "{list:?}");
    assert!(
        list.stdout.contains(&claude_md.display().to_string())
            && list.stdout.contains("basic-memory"),
        "{list:?}"
    );
    assert!(
        list.stdout.contains(&agents_md.display().to_string()) && list.stdout.contains("engram"),
        "{list:?}"
    );

    let out = computer
        .call(&["setup"])
        .var("CLAUDE_CONFIG_DIR", &custom_claude.display().to_string())
        .var(
            "OPENCODE_CONFIG_DIR",
            &custom_opencode.display().to_string(),
        )
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains(&claude_md.display().to_string())
            && out.stdout.contains("basic-memory"),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(&agents_md.display().to_string()) && out.stdout.contains("engram"),
        "{out:?}"
    );
    Ok(())
}

#[test]
fn skipped_tool_does_not_emit_instruction_warning() -> TestResult {
    let computer = Computer::new(&["claude", "opencode"])?;
    let dir = computer.user().join(".config/opencode");
    put(&dir.join("opencode.json"), b"{}\n")?;
    put(&dir.join("opencode.jsonc"), b"{}\n")?;
    put(&dir.join("AGENTS.md"), b"Always use engram.\n")?;

    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(!out.stdout.contains("AGENTS.md"), "{out:?}");
    Ok(())
}
