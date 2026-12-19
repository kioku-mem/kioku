//! `kioku admin detect` on Windows: the home of the user is `USERPROFILE` and `HOME` is not read, Claude Code is found by
//! the endings of `PATHEXT` in `PATH` and as `.local\bin\claude.exe`, and the tools are the ones whose documentation says
//! where their settings are on Windows, two of them under `APPDATA`.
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

/// A path as detect prints it: Windows backslashes normalized to `/` without `\\?\`.
fn printed(path: &Path) -> String {
    let raw = text(path);
    let short = raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('\\', "/");
    escape_line(&short)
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
            "detect | 8 platforms | 0 found\nclaude-code | config-only | config {}\n{OTHERS_ABSENT}",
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
        format!("detect | 8 platforms | 0 found\nclaude-code | absent\n{OTHERS_ABSENT}")
    );
    put(&bin.join("claude.cmd"))?;
    let out = detect(&sandbox, &text(&bin)).run()?;
    assert_eq!(
        answer(&out),
        format!(
            "detect | 8 platforms | 1 found\nclaude-code | found | program {}\n{OTHERS_ABSENT}",
            printed(&bin.join("claude.cmd"))
        )
    );
    let installed = sandbox.user_home().join(".local/bin/claude.exe");
    put(&installed)?;
    let out = detect(&sandbox, "").run()?;
    assert_eq!(
        answer(&out),
        format!(
            "detect | 8 platforms | 1 found\nclaude-code | found | program {}\n{OTHERS_ABSENT}",
            printed(&installed)
        )
    );
    Ok(())
}

// Antigravity is found under LOCALAPPDATA\agy\bin\agy.exe with its config under USERPROFILE\.gemini\config.
#[test]
fn antigravity_is_found_under_localappdata() -> TestResult {
    let sandbox = Sandbox::new()?;
    let local = sandbox.root().join("AppData").join("Local");
    let agy = local.join("agy").join("bin").join("agy.exe");
    put(&agy)?;
    let cfg = sandbox.user_home().join(".gemini").join("config");
    std::fs::create_dir_all(&cfg)?;
    let out = detect(&sandbox, "")
        .env("LOCALAPPDATA", &text(&local))
        .run()?;
    assert!(
        answer(&out).contains(&format!(
            "antigravity | found | program {} | config {}\n",
            printed(&agy),
            printed(&cfg)
        )),
        "{out:?}"
    );
    Ok(())
}

// OpenCode is found in PATH (for example opencode.cmd from npm) with its config under USERPROFILE\.config\opencode.
#[test]
fn opencode_is_found_in_path_and_userprofile_config() -> TestResult {
    let sandbox = Sandbox::new()?;
    let bin = sandbox.root().join("npm");
    let oc = bin.join("opencode.cmd");
    put(&oc)?;
    let cfg = sandbox.user_home().join(".config").join("opencode");
    std::fs::create_dir_all(&cfg)?;
    let out = detect(&sandbox, &text(&bin)).run()?;
    assert!(
        answer(&out).contains(&format!(
            "opencode | found | program {} | config {}\n",
            printed(&oc),
            printed(&cfg)
        )),
        "{out:?}"
    );
    Ok(())
}

// another memory is noted from Claude Code, Antigravity and OpenCode on Windows.
#[test]
fn another_memory_is_noted_from_claude_code_antigravity_and_opencode() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let other = r#"{"mcpServers": {"recall": {"command": "mem0"}}}"#;
    let oc_other = r#"{"mcp": {"servers": {"recall": {"command": ["mem0"]}}}}"#;
    let claude = user.join(".claude.json");
    let gemini = user.join(".gemini/config/mcp_config.json");
    let opencode = user.join(".config/opencode/opencode.json");
    let oc_plugins = user.join(".config/opencode/plugins");
    put(&claude)?;
    std::fs::write(&claude, other)?;
    put(&gemini)?;
    std::fs::write(&gemini, other)?;
    put(&opencode)?;
    std::fs::write(&opencode, oc_other)?;
    put(&oc_plugins.join("engram.js"))?;
    let out = detect(&sandbox, "").run()?;
    let notes: Vec<&str> = answer(&out)
        .lines()
        .filter(|line| line.starts_with("note: "))
        .collect();
    assert_eq!(
        notes,
        [
            format!(
                "note: another memory is set up in {}: recall",
                printed(&claude)
            ),
            format!(
                "note: another memory is set up in {}: recall",
                printed(&gemini)
            ),
            format!(
                "note: another memory is set up in {}: recall",
                printed(&opencode)
            ),
            format!(
                "note: another memory is set up in {}: engram.js",
                printed(&oc_plugins)
            ),
        ]
    );
    Ok(())
}

/// The lines of the tools other than Claude Code when none of them is on the machine.
const OTHERS_ABSENT: &str = "antigravity | absent\nopencode | absent\nclaude-desktop | absent\ncodex | absent\ngemini-cli | absent\nvscode | absent\ndevin | absent\n";

// Claude Desktop and Devin keep their settings under APPDATA, and the folder alone says the tool is there; the other tools
// keep them under USERPROFILE.
#[test]
fn claude_desktop_and_devin_are_found_under_appdata() -> TestResult {
    let sandbox = Sandbox::new()?;
    let app_data = sandbox.root().join("AppData").join("Roaming");
    std::fs::create_dir_all(app_data.join("Claude"))?;
    std::fs::create_dir_all(app_data.join("devin"))?;
    std::fs::create_dir_all(sandbox.user_home().join(".codex"))?;
    let out = detect(&sandbox, "")
        .env("APPDATA", &text(&app_data))
        .run()?;
    assert_eq!(
        answer(&out),
        format!(
            "detect | 8 platforms | 3 found\nclaude-code | absent\nantigravity | absent\nopencode | absent\nclaude-desktop | found | config {}\ncodex | found | config {}\ngemini-cli | absent\nvscode | absent\ndevin | found | config {}\n",
            printed(&app_data.join("Claude")),
            printed(&sandbox.user_home().join(".codex")),
            printed(&app_data.join("devin"))
        )
    );
    Ok(())
}
