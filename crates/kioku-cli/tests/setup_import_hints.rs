//! `kioku setup` detects beads, basic-memory, and supermemory alongside engram, claude-mem, mem0, and MCP Memory,
//! and prints one deduplicated plain-language import hint per detected memory without touching it.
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
fn setup_detects_new_memories_and_prints_deduplicated_import_hints() -> TestResult {
    let computer = Computer::new(&["claude", "opencode"])?;
    let user = computer.user();
    put(
        &user.join(".claude.json"),
        br#"{"mcpServers": {
            "engram": {"command": "engram", "args": ["mcp"]},
            "beads": {"command": "bd", "args": ["mcp"]},
            "basic-memory": {"command": "uvx", "args": ["basic-memory", "mcp"]},
            "supermemory": {"command": "npx", "args": ["-y", "supermemory-mcp"]}
        }}"#,
    )?;
    put(
        &user.join(".config/opencode/plugins/engram.js"),
        b"// plugin\n",
    )?;

    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("engram"), "{out:?}");
    assert!(out.stdout.contains("beads"), "{out:?}");
    assert!(out.stdout.contains("basic-memory"), "{out:?}");
    assert!(out.stdout.contains("supermemory"), "{out:?}");

    // Engram appears in both Claude Code and OpenCode, so its import hint appears only once.
    let engram_hint = "To bring your Engram memories into Kioku: run engram export --all engram.json, then kioku import engram.json.";
    assert_eq!(
        out.stdout.matches(engram_hint).count(),
        1,
        "expected exactly one Engram import hint in:\n{}",
        out.stdout
    );
    assert!(
        out.stdout.contains(
            "To bring memories from beads into Kioku, see the import guide or run kioku import --help."
        ),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(
            "To bring memories from basic-memory into Kioku, see the import guide or run kioku import --help."
        ),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(
            "To bring memories from supermemory into Kioku, see the import guide or run kioku import --help."
        ),
        "{out:?}"
    );
    // setup_report never leaks paths or @marketplace suffixes.
    assert!(!out.stdout.contains('/'), "{out:?}");
    assert!(!out.stdout.contains('@'), "{out:?}");
    Ok(())
}

#[test]
fn setup_prints_specific_hints_for_claude_mem_and_mcp_memory() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    let user = computer.user();
    put(
        &user.join(".claude.json"),
        br#"{"mcpServers": {
            "claude-mem": {"command": "claude-mem", "args": []},
            "memory": {"command": "npx", "args": ["-y", "@modelcontextprotocol/server-memory"]}
        }}"#,
    )?;

    let out = computer.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains(
            "To bring your claude-mem memories into Kioku: export them to JSON with claude-mem's export script, then run kioku import <file.json>."
        ),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("To bring your MCP Memory file into Kioku: run kioku import <memory.jsonl>."),
        "{out:?}"
    );
    assert!(!out.stdout.contains('/'), "{out:?}");
    Ok(())
}
