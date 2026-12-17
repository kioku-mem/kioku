//! `kioku admin detect` on Windows: the home of the user is `USERPROFILE` and `HOME` is not read, Claude Code is found by
//! the endings of `PATHEXT` in `PATH` and as `.local\bin\claude.exe`, and it is the only platform looked for.
#![cfg(windows)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Run, Sandbox, TestResult};
use kioku_core::render::escape_line;
use std::path::Path;

fn put(path: &Path) -> TestResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, "")?;
    Ok(())
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// A path as detect prints it.
fn printed(path: &Path) -> String {
    escape_line(&text(path))
}

/// `kioku admin detect` from a folder with no house, with no `KIOKU_HOME` and the given `PATH`.
fn detect<'a>(sandbox: &'a Sandbox, path: &str) -> Run<'a> {
    sandbox
        .kioku(&["admin", "detect"])
        .dir(&sandbox.outside())
        .no_home()
        .env_path(path)
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
}

fn answer(out: &Out) -> &str {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    &out.stdout
}

// the folder of Claude Code is found under USERPROFILE, and a HOME that points elsewhere changes nothing.
#[test]
fn the_home_of_the_user_is_userprofile() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    std::fs::create_dir_all(user.join(".claude"))?;
    let elsewhere = sandbox.root().join("elsewhere");
    std::fs::create_dir_all(elsewhere.join(".claude"))?;
    let out = detect(&sandbox, "").env("HOME", &text(&elsewhere)).run()?;
    assert_eq!(
        answer(&out),
        format!(
            "detect | 1 platforms | 0 found\nclaude-code | config-only | config {}\n",
            printed(&user.join(".claude"))
        )
    );
    Ok(())
}

// a program in PATH counts with an ending of PATHEXT and not without one, and the default place is .local\bin\claude.exe.
#[test]
fn claude_code_is_found_by_the_endings_of_pathext() -> TestResult {
    let sandbox = Sandbox::new()?;
    let bin = sandbox.root().join("bin");
    put(&bin.join("claude"))?;
    let out = detect(&sandbox, &text(&bin)).run()?;
    assert_eq!(
        answer(&out),
        "detect | 1 platforms | 0 found\nclaude-code | absent\n"
    );
    put(&bin.join("claude.cmd"))?;
    let out = detect(&sandbox, &text(&bin)).run()?;
    assert_eq!(
        answer(&out),
        format!(
            "detect | 1 platforms | 1 found\nclaude-code | found | program {}\n",
            printed(&bin.join("claude.cmd"))
        )
    );
    let installed = sandbox.user_home().join(".local/bin/claude.exe");
    put(&installed)?;
    let out = detect(&sandbox, "").run()?;
    assert_eq!(
        answer(&out),
        format!(
            "detect | 1 platforms | 1 found\nclaude-code | found | program {}\n",
            printed(&installed)
        )
    );
    Ok(())
}

// where Antigravity and OpenCode keep their settings on Windows has not been measured: another memory is noted only from
// the settings of Claude Code.
#[test]
fn another_memory_is_noted_only_from_claude_code() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let other = r#"{"mcpServers": {"recall": {"command": "mem0"}}}"#;
    let claude = user.join(".claude.json");
    for file in [
        claude.clone(),
        user.join(".gemini/config/mcp_config.json"),
        user.join(".config/opencode/opencode.json"),
    ] {
        put(&file)?;
        std::fs::write(&file, other)?;
    }
    let out = detect(&sandbox, "").run()?;
    let notes: Vec<&str> = answer(&out)
        .lines()
        .filter(|line| line.starts_with("note: "))
        .collect();
    assert_eq!(
        notes,
        [format!(
            "note: another memory is set up in {}: recall",
            printed(&claude)
        )]
    );
    Ok(())
}
