//! Full-tree round-trip test for `kioku setup` and `kioku setup --undo` across every tool known on Unix:
//! populates every tool with user settings (themes, foreign MCP servers, foreign hooks, user rules, a symlink, and
//! user instruction files), records the whole home tree before setup, runs `kioku setup` and verifies changes happened,
//! runs `kioku setup --undo`, and checks that every pre-existing path returns byte-for-byte (with symlinks and modes)
//! and that every remaining extra path matches the exact expected list.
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
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Programs that `kioku setup` detects on Unix (`claude-desktop`, `cursor` and `pi` are detected by their folders).
const UNIX_PROGRAMS: &[&str] = &[
    "claude", "agy", "opencode", "codex", "gemini", "code", "devin", "kiro",
];

/// Every tool folder created inside each backup batch under `.config/kioku/backups/<stamp>/`.
const BACKUP_PLATFORMS: &[&str] = &[
    "antigravity",
    "claude-code",
    "claude-desktop",
    "codex",
    "cursor",
    "devin",
    "gemini-cli",
    "kiro",
    "opencode",
    "pi",
    "vscode",
];

/// Exact files backed up by `kioku setup` before editing the user's pre-existing settings.
const SETUP_BACKUP_FILES: &[&str] = &[
    "antigravity/hooks.json",
    "antigravity/mcp_config.json",
    "claude-code/settings.json",
    "claude-desktop/claude_desktop_config.json",
    "codex/config.toml",
    "codex/hooks.json",
    "cursor/config.toml",
    "cursor/mcp.json",
    "devin/mcp_config.json",
    "gemini-cli/settings.json",
    "kiro/mcp.json",
    "opencode/opencode.json",
    "pi/mcp.json",
    "vscode/mcp-config.json",
];

/// Exact files backed up by `kioku setup --undo` before restoring edited settings and removing Kioku-created files.
const UNDO_BACKUP_FILES: &[&str] = &[
    "antigravity/hooks.json",
    "antigravity/kioku.md",
    "antigravity/mcp_config.json",
    "claude-code/kioku.md",
    "claude-code/settings.json",
    "claude-desktop/claude_desktop_config.json",
    "codex/config.toml",
    "codex/hooks.json",
    "codex/kioku.md",
    "cursor/config.toml",
    "cursor/kioku.mdc",
    "cursor/mcp.json",
    "devin/kioku.md",
    "devin/mcp_config.json",
    "gemini-cli/settings.json",
    "kiro/kioku.md",
    "kiro/mcp.json",
    "opencode/index.js",
    "opencode/kioku-rules.md",
    "opencode/opencode.json",
    "pi/mcp.json",
    "vscode/kioku.instructions.md",
    "vscode/mcp-config.json",
];

#[derive(Debug, Eq, PartialEq)]
enum Entry {
    Dir(u32),
    Symlink(PathBuf),
    File(u32, Vec<u8>),
}

impl Entry {
    fn kind(&self) -> &'static str {
        match self {
            Self::Dir(_) => "dir",
            Self::Symlink(_) => "link",
            Self::File(_, _) => "file",
        }
    }
}

fn scan(root: &Path, dir: &Path, out: &mut BTreeMap<String, Entry>) -> TestResult {
    for item in std::fs::read_dir(dir)? {
        let path = item?.path();
        let meta = std::fs::symlink_metadata(&path)?;
        let rel = path
            .strip_prefix(root)?
            .to_string_lossy()
            .replace('\\', "/");
        if meta.is_symlink() {
            out.insert(rel, Entry::Symlink(std::fs::read_link(&path)?));
        } else if meta.is_dir() {
            out.insert(rel, Entry::Dir(meta.permissions().mode()));
            scan(root, &path, out)?;
        } else {
            out.insert(
                rel,
                Entry::File(meta.permissions().mode(), std::fs::read(&path)?),
            );
        }
    }
    Ok(())
}

fn snapshot(root: &Path) -> Result<BTreeMap<String, Entry>, Box<dyn std::error::Error>> {
    let mut found = BTreeMap::new();
    scan(root, root, &mut found)?;
    Ok(found)
}

fn claude_desktop_config() -> &'static str {
    if cfg!(target_os = "macos") {
        "Library/Application Support/Claude/claude_desktop_config.json"
    } else {
        ".config/Claude/claude_desktop_config.json"
    }
}

/// Populates the three hook tools (Claude Code with symlinked settings, Antigravity, `OpenCode`) plus their user
/// instruction files (`CLAUDE.md`, `GEMINI.md`, `AGENTS.md`).
fn populate_hook_tools(user: &Path) -> TestResult {
    let claude_real = user.join("dotfiles/claude-settings.json");
    let claude_bytes = b"{\n\t\"theme\": \"solarized\",\n\t\"env\": {\"EDITOR\": \"vim\"},\n\t\"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo mine\"}]}]}\n}";
    put(&claude_real, claude_bytes)?;
    std::fs::set_permissions(&claude_real, std::fs::Permissions::from_mode(0o640))?;
    let claude_link = user.join(SETTINGS);
    std::fs::create_dir_all(claude_link.parent().ok_or("claude dir")?)?;
    std::os::unix::fs::symlink(&claude_real, &claude_link)?;
    put(&user.join(".claude/rules/mine.md"), b"# My Claude rule\n")?;
    put(
        &user.join(".claude/CLAUDE.md"),
        b"# Personal instructions\nKeep answers brief.\n",
    )?;

    put(
        &user.join(".gemini/config/hooks.json"),
        b"{\n    \"hooks\": {\"Stop\": [{\"command\": \"echo agy-mine\"}]}\n}\n",
    )?;
    put(
        &user.join(".gemini/config/mcp_config.json"),
        b"{\"mcpServers\":{\"other\":{\"command\":\"other-mcp\"}}}",
    )?;
    put(
        &user.join(".gemini/config/rules/mine.md"),
        b"# My Agy rule\n",
    )?;
    put(
        &user.join(".gemini/GEMINI.md"),
        b"# Antigravity user notes\nUse short commits.\n",
    )?;

    put(
        &user.join(".config/opencode/opencode.json"),
        b"{\r\n  \"theme\": \"dark\",\r\n  \"mcp\": {\"servers\": {\"other\": {\"command\": \"other-mcp\"}}}\r\n}\r\n",
    )?;
    put(
        &user.join(".config/opencode/AGENTS.md"),
        b"# OpenCode user rules\nAlways run tests.\n",
    )
}

/// Populates the remaining eight Unix tools (Claude Desktop, Codex, Gemini CLI, Cursor + terminal, VS Code, Devin,
/// Kiro, Pi) with pre-existing settings, foreign MCP servers, memory switches, and user rules.
fn populate_other_tools(user: &Path) -> TestResult {
    put(
        &user.join(claude_desktop_config()),
        b"{\n  \"mcpServers\": {\"other\": {\"command\": \"desktop-mcp\"}}\n}\n",
    )?;
    put(
        &user.join(".codex/config.toml"),
        b"model = \"o3\"\n\n[features]\nmemories = true\n\n[mcp_servers.other]\ncommand = \"codex-mcp\"\n",
    )?;
    put(
        &user.join(".codex/hooks.json"),
        b"{\n  \"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo codex-mine\", \"timeout\": 5}]}]},\n  \"description\": \"mine\"\n}\n",
    )?;
    put(
        &user.join(".codex/rules/default.rules"),
        b"prefix_rule(pattern = [\"git\", \"status\"], decision = \"allow\")\n",
    )?;
    put(
        &user.join(".codex/AGENTS.md"),
        b"# Codex user rules\nPrefer small diffs.\n",
    )?;
    put(
        &user.join(".gemini/settings.json"),
        b"{\n  \"theme\": \"Default\",\n  \"experimental\": {\"autoMemory\": true},\n  \"mcpServers\": {\"other\": {\"command\": \"gemini-mcp\"}}\n}\n",
    )?;
    put(
        &user.join(".cursor/mcp.json"),
        b"{\"mcpServers\": {\"other\": {\"command\": \"cursor-mcp\"}}}\n",
    )?;
    put(
        &user.join(".cursor/rules/mine.mdc"),
        b"---\nalwaysApply: true\n---\n# My Cursor rule\n",
    )?;
    put(
        &user.join(".grok/config.toml"),
        b"[memory]\nenabled = true\n",
    )?;
    put(
        &user.join(".copilot/mcp-config.json"),
        b"{\"mcpServers\": {\"other\": {\"command\": \"vscode-mcp\"}}}\n",
    )?;
    put(
        &user.join(".copilot/instructions/mine.instructions.md"),
        b"# My Copilot instruction\n",
    )?;
    put(
        &user.join(".config/devin/mcp_config.json"),
        b"{\"mcpServers\": {\"other\": {\"command\": \"devin-mcp\"}}}\n",
    )?;
    put(&user.join(".devin/rules/mine.md"), b"# My Devin rule\n")?;
    put(
        &user.join(".kiro/settings/mcp.json"),
        b"{\"mcpServers\": {\"other\": {\"command\": \"kiro-mcp\"}}}\n",
    )?;
    put(&user.join(".kiro/steering/mine.md"), b"# My Kiro rule\n")?;
    put(
        &user.join(".pi/agent/mcp.json"),
        b"{\"mcpServers\": {\"other\": {\"command\": \"pi-mcp\"}}}\n",
    )?;
    put(
        &user.join(".pi/agent/APPEND_SYSTEM.md"),
        b"# My Pi prompt\nKeep it concise.\n",
    )
}

/// Checks that a backup folder name matches `YYYYMMDDTHHMMSSZ-<n>`.
fn is_backup_stamp(name: &str) -> bool {
    let Some((stamp, number)) = name.split_once('-') else {
        return false;
    };
    let bytes = stamp.as_bytes();
    bytes.len() == 16
        && bytes.get(8) == Some(&b'T')
        && bytes.get(15) == Some(&b'Z')
        && bytes
            .iter()
            .enumerate()
            .all(|(i, byte)| i == 8 || i == 15 || byte.is_ascii_digit())
        && !number.is_empty()
        && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// Returns the sorted backup batch directory names under `.config/kioku/backups`.
fn backup_stamps(user: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut stamps = Vec::new();
    for item in std::fs::read_dir(user.join(".config/kioku/backups"))? {
        let name = item?.file_name().to_string_lossy().into_owned();
        assert!(is_backup_stamp(&name), "unexpected backup stamp: {name}");
        stamps.push(name);
    }
    stamps.sort();
    Ok(stamps)
}

/// Builds the exact set of extra paths (and their entry kinds) that remain after `kioku setup --undo`.
fn expected_extras(setup_stamp: &str, undo_stamp: &str) -> BTreeMap<String, &'static str> {
    let mut expected = BTreeMap::from([
        (".kioku".to_owned(), "dir"),
        (".kioku/kioku.db".to_owned(), "file"),
        (".kioku/last-check".to_owned(), "file"),
        (".config/kioku".to_owned(), "dir"),
        (".config/kioku/lock".to_owned(), "file"),
        (".config/kioku/backups".to_owned(), "dir"),
    ]);
    for (stamp, files) in [
        (setup_stamp, SETUP_BACKUP_FILES),
        (undo_stamp, UNDO_BACKUP_FILES),
    ] {
        expected.insert(format!(".config/kioku/backups/{stamp}"), "dir");
        for platform in BACKUP_PLATFORMS {
            expected.insert(format!(".config/kioku/backups/{stamp}/{platform}"), "dir");
        }
        for file in files {
            expected.insert(format!(".config/kioku/backups/{stamp}/{file}"), "file");
        }
    }
    expected
}

fn assert_all_eleven_connected(stdout: &str) {
    for tool in [
        "Claude Code: connected.",
        "Antigravity: connected.",
        "OpenCode: connected.",
        "Claude Desktop: connected.",
        "Codex: connected.",
        "Gemini CLI: connected.",
        "Cursor: connected.",
        "VS Code: connected.",
        "Devin: connected.",
        "Kiro: connected.",
        "Pi: connected.",
    ] {
        assert!(stdout.contains(tool), "missing {tool}:\n{stdout}");
    }
}

// `kioku setup` followed by `kioku setup --undo` across all eleven Unix tools restores every pre-existing file,
// folder, permission mode and symlink byte-for-byte, leaves user instruction files untouched throughout, and leaves
// only the memory folder (`.kioku`), the installer lock and the two backup batches under `.config/kioku`.
#[test]
fn setup_and_undo_restore_whole_home_tree_across_all_unix_tools() -> TestResult {
    let computer = Computer::new(UNIX_PROGRAMS)?;
    let user = computer.user();
    populate_hook_tools(&user)?;
    populate_other_tools(&user)?;

    let before = snapshot(&user)?;

    let set_up = computer.run(&["setup"])?;
    assert_eq!(set_up.code, 0, "{set_up:?}");
    assert_all_eleven_connected(&set_up.stdout);

    let installed = snapshot(&user)?;
    assert_ne!(installed, before, "setup changed nothing");
    for changed in [
        "dotfiles/claude-settings.json",
        ".gemini/config/hooks.json",
        ".gemini/config/mcp_config.json",
        ".config/opencode/opencode.json",
        claude_desktop_config(),
        ".codex/config.toml",
        ".codex/hooks.json",
        ".gemini/settings.json",
        ".cursor/mcp.json",
        ".grok/config.toml",
        ".copilot/mcp-config.json",
        ".config/devin/mcp_config.json",
        ".kiro/settings/mcp.json",
        ".pi/agent/mcp.json",
    ] {
        assert_ne!(
            installed.get(changed),
            before.get(changed),
            "setup did not update {changed}"
        );
    }
    for untouched in [
        ".claude/CLAUDE.md",
        ".gemini/GEMINI.md",
        ".config/opencode/AGENTS.md",
        ".codex/AGENTS.md",
        ".codex/rules/default.rules",
        ".pi/agent/APPEND_SYSTEM.md",
    ] {
        assert_eq!(
            installed.get(untouched),
            before.get(untouched),
            "setup modified user file {untouched}"
        );
    }

    let undone = computer.run(&["setup", "--undo"])?;
    assert_eq!(undone.code, 0, "{undone:?}");
    assert!(!computer.started(), "a stub tool program was started");

    let after = snapshot(&user)?;
    for (path, expected) in &before {
        assert_eq!(
            after.get(path),
            Some(expected),
            "path differed after setup --undo: {path}"
        );
    }

    let stamps = backup_stamps(&user)?;
    let [setup_stamp, undo_stamp] = stamps.as_slice() else {
        return Err(format!("expected exactly 2 backup batches, got {stamps:?}").into());
    };
    let actual_extras: BTreeMap<String, &'static str> = after
        .iter()
        .filter(|(path, _)| !before.contains_key(*path))
        .map(|(path, entry)| (path.clone(), entry.kind()))
        .collect();
    assert_eq!(
        actual_extras,
        expected_extras(setup_stamp, undo_stamp),
        "unexpected leftover paths after setup --undo"
    );
    Ok(())
}
