//! `kioku admin detect` says which of the eleven tools are on the machine, with the path that is the evidence. It only reads: it starts no tool, writes nothing, needs no house and is run by the owner. Each test starts the
//! executable with a throwaway `HOME` and a `PATH` that holds only programs the test makes; none of them is ever started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Run, Sandbox, TestResult};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// What a program of the test does if it is ever started: it leaves a mark in the home of the user.
const STARTS: &str = "#!/bin/sh\necho started > \"$HOME/started\"\n";

fn make(path: &Path, mode: u32) -> TestResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, STARTS)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

fn stub(path: &Path) -> TestResult {
    make(path, 0o755)
}

fn folder(path: &Path) -> TestResult {
    std::fs::create_dir_all(path)?;
    Ok(())
}

/// A file of settings that holds an empty object.
fn put_text(path: &Path) -> TestResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, "{}\n")?;
    Ok(())
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// `kioku admin detect` from a folder with no house, with no `KIOKU_HOME` and the given `PATH`.
fn detect<'a>(sandbox: &'a Sandbox, path: &str) -> Run<'a> {
    sandbox
        .kioku(&["admin", "detect"])
        .dir(&sandbox.outside())
        .no_home()
        .env_path(path)
}

/// The lines of an answer that succeeded with nothing on the errors.
fn lines(out: &Out) -> Vec<String> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    out.stdout.lines().map(str::to_owned).collect()
}

/// The lines of the three tools that Kioku hooks into, followed by the lines of the other tools when none of them is there.
fn and_the_others_absent(mut lines: Vec<String>) -> Vec<String> {
    for name in [
        "claude-desktop",
        "codex",
        "gemini-cli",
        "cursor",
        "vscode",
        "devin",
        "kiro",
        "pi",
    ] {
        lines.push(format!("{name} | absent"));
    }
    lines
}

/// The line of one platform.
fn line_of(out: &Out, platform: &str) -> String {
    lines(out)
        .into_iter()
        .find(|line| line.starts_with(&format!("{platform} | ")))
        .unwrap_or_default()
}

/// Everything under `dir`: each path with its kind, mode, size and content (or the target of a link).
fn snapshot(dir: &Path, found: &mut Vec<String>) -> TestResult {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let meta = std::fs::symlink_metadata(&path)?;
        let mode = meta.permissions().mode();
        if meta.is_dir() {
            found.push(format!("{} dir {mode:o}", text(&path)));
            snapshot(&path, found)?;
        } else if meta.is_symlink() {
            found.push(format!(
                "{} link {}",
                text(&path),
                text(&std::fs::read_link(&path)?)
            ));
        } else {
            let content = std::fs::read(&path)?;
            found.push(format!("{} file {mode:o} {content:?}", text(&path)));
        }
    }
    Ok(())
}

// the answer is a header and one line per platform, with absolute paths; a program in PATH wins over the default place, and
// only a file that can run counts: a file without the permission to run and a folder with the name do not.
#[test]
fn a_program_in_path_wins_over_the_default_place_and_only_a_file_that_runs_counts() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let bin = sandbox.root().join("bin");
    stub(&bin.join("claude"))?;
    stub(&user.join(".local/bin/claude"))?;
    make(&bin.join("agy"), 0o644)?;
    folder(&bin.join("opencode"))?;
    folder(&user.join(".claude"))?;
    let out = detect(&sandbox, &text(&bin)).run()?;
    assert_eq!(
        lines(&out),
        and_the_others_absent(vec![
            "detect | 11 platforms | 1 found".to_owned(),
            format!(
                "claude-code | found | program {} | config {}",
                text(&bin.join("claude")),
                text(&user.join(".claude"))
            ),
            "antigravity | absent".to_owned(),
            "opencode | absent".to_owned(),
        ])
    );
    Ok(())
}

// a program in the default place of the platform is found even when PATH is empty (also as a link, as the installer of
// Claude Code leaves it), and a configuration folder alone is config-only and does not count as found.
#[test]
fn the_default_place_finds_the_program_and_a_folder_alone_is_config_only() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let version = user.join(".local/share/claude/versions/9.9.9");
    stub(&version)?;
    folder(&user.join(".local/bin"))?;
    std::os::unix::fs::symlink(&version, user.join(".local/bin/claude"))?;
    stub(&user.join(".local/bin/agy"))?;
    folder(&user.join(".gemini/config"))?;
    let out = detect(&sandbox, "").run()?;
    assert_eq!(
        lines(&out),
        and_the_others_absent(vec![
            "detect | 11 platforms | 2 found".to_owned(),
            format!(
                "claude-code | found | program {}",
                text(&user.join(".local/bin/claude"))
            ),
            format!(
                "antigravity | found | program {} | config {}",
                text(&user.join(".local/bin/agy")),
                text(&user.join(".gemini/config"))
            ),
            "opencode | absent".to_owned(),
        ])
    );

    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    folder(&user.join(".claude"))?;
    folder(&user.join(".gemini/antigravity-cli"))?;
    folder(&user.join(".config/opencode"))?;
    let out = detect(&sandbox, "").run()?;
    assert_eq!(
        lines(&out),
        and_the_others_absent(vec![
            "detect | 11 platforms | 0 found".to_owned(),
            format!(
                "claude-code | config-only | config {}",
                text(&user.join(".claude"))
            ),
            format!(
                "antigravity | config-only | config {}",
                text(&user.join(".gemini/antigravity-cli"))
            ),
            format!(
                "opencode | config-only | config {}",
                text(&user.join(".config/opencode"))
            ),
        ])
    );
    Ok(())
}

// when `CLAUDE_CONFIG_DIR` is set and not empty it is the folder of Claude Code: it is not mixed with `~/.claude`, a folder
// that does not exist is no evidence, and a relative one is made absolute from the folder where the command runs.
#[test]
fn the_variable_of_the_claude_code_folder_is_the_folder() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let bin = sandbox.root().join("bin");
    let elsewhere = sandbox.root().join("elsewhere").join("claude-config");
    stub(&bin.join("claude"))?;
    folder(&user.join(".claude"))?;
    folder(&elsewhere)?;
    folder(&sandbox.outside().join("relative-config"))?;

    let out = detect(&sandbox, &text(&bin))
        .env("CLAUDE_CONFIG_DIR", &text(&elsewhere))
        .run()?;
    assert_eq!(
        line_of(&out, "claude-code"),
        format!(
            "claude-code | found | program {} | config {}",
            text(&bin.join("claude")),
            text(&elsewhere)
        )
    );

    let missing = text(&sandbox.root().join("missing"));
    let out = detect(&sandbox, "")
        .env("CLAUDE_CONFIG_DIR", &missing)
        .run()?;
    assert_eq!(line_of(&out, "claude-code"), "claude-code | absent");

    let out = detect(&sandbox, "")
        .env("CLAUDE_CONFIG_DIR", "relative-config")
        .run()?;
    assert_eq!(
        line_of(&out, "claude-code"),
        format!(
            "claude-code | config-only | config {}",
            text(&sandbox.outside().join("relative-config"))
        )
    );

    let out = detect(&sandbox, "").env("CLAUDE_CONFIG_DIR", "").run()?;
    assert_eq!(
        line_of(&out, "claude-code"),
        format!(
            "claude-code | config-only | config {}",
            text(&user.join(".claude"))
        )
    );
    Ok(())
}

// it writes nothing, needs no house, starts no tool and exits 0 whatever it finds: the whole sandbox is the same before and
// after, and the programs that would leave a mark when started left none.
#[test]
fn it_writes_nothing_starts_nothing_and_needs_no_house() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let bin = sandbox.root().join("bin");
    stub(&bin.join("claude"))?;
    stub(&user.join(".local/bin/agy"))?;
    stub(&bin.join("opencode"))?;
    folder(&user.join(".claude"))?;
    folder(&user.join(".gemini/config"))?;
    let mut before = Vec::new();
    snapshot(sandbox.root(), &mut before)?;
    let out = detect(&sandbox, &text(&bin)).run()?;
    assert_eq!(lines(&out).len(), 12, "{out:?}");
    assert!(lines(&out)[0].ends_with("3 found"), "{out:?}");
    let mut after = Vec::new();
    snapshot(sandbox.root(), &mut after)?;
    assert_eq!(after, before);
    assert!(!user.join("started").exists());
    Ok(())
}

// the owner runs it, as for every `admin` command: the owner of a house and a caller that says nothing go on, a registered
// agent that is not the owner is refused in the words of the other commands, and with no house there is nobody to refuse.
#[test]
fn the_owner_runs_it_and_another_agent_is_refused() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let ask = |agent: Option<&str>| -> Result<Out, Box<dyn std::error::Error>> {
        let run = sandbox.kioku(&["admin", "detect"]).env_path("");
        match agent {
            Some(name) => run.agent(name).run(),
            None => run.run(),
        }
    };
    for agent in [None, Some("pat")] {
        let out = ask(agent)?;
        assert!(
            lines(&out)[0].starts_with("detect | 11 platforms | "),
            "{out:?}"
        );
    }
    let refused = ask(Some("bo"))?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(refused.stdout.is_empty(), "{refused:?}");
    assert_eq!(
        refused.stderr.lines().next(),
        Some("kioku: only the owner can do this; ask the owner")
    );
    let no_house = detect(&sandbox, "").agent("bo").run()?;
    assert_eq!(lines(&no_house).len(), 12, "{no_house:?}");
    Ok(())
}

// R11. The program of OpenCode is found where its own installer leaves it, `~/.opencode/bin/opencode`, when PATH does not have
// it.
#[test]
fn opencode_is_found_where_its_own_installer_leaves_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    let program = sandbox.user_home().join(".opencode/bin/opencode");
    stub(&program)?;
    let out = detect(&sandbox, "").run()?;
    let wanted = format!("opencode | found | program {}", text(&program));
    assert_eq!(line_of(&out, "opencode"), wanted);
    Ok(())
}

/// The folder of the settings of Claude Desktop under the home folder of the user, which its documentation gives per system.
fn claude_desktop() -> &'static str {
    if cfg!(target_os = "macos") {
        "Library/Application Support/Claude"
    } else {
        ".config/Claude"
    }
}

// each of the eight tools is found by one of its programs in PATH or by the folder of its settings alone: the folder is
// enough, since some of them are an application with no program in PATH. A folder `.gemini` without `settings.json` is
// Antigravity's, not Gemini CLI's, and a variable that moves the folder of a tool is that folder.
#[test]
fn the_eight_tools_are_found_by_a_program_or_by_their_folder() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let bin = sandbox.root().join("bin");
    let codex = sandbox.root().join("codex-home");
    folder(&user.join(claude_desktop()))?;
    stub(&bin.join("codex"))?;
    folder(&codex)?;
    put_text(&user.join(".gemini/settings.json"))?;
    folder(&user.join(".cursor"))?;
    stub(&bin.join("code"))?;
    stub(&bin.join("devin-desktop"))?;
    folder(&user.join(".kiro"))?;
    folder(&user.join(".pi/agent"))?;
    let out = detect(&sandbox, &text(&bin))
        .env("CODEX_HOME", &text(&codex))
        .run()?;
    let all = lines(&out);
    assert_eq!(
        all.first().map(String::as_str),
        Some("detect | 11 platforms | 8 found")
    );
    let found = |name: &str, evidence: String| format!("{name} | found | {evidence}");
    let program = |name: &str| format!("program {}", text(&bin.join(name)));
    let config = |path: &Path| format!("config {}", text(path));
    assert_eq!(
        all.get(4..).unwrap_or_default(),
        [
            found("claude-desktop", config(&user.join(claude_desktop()))),
            found(
                "codex",
                format!("{} | {}", program("codex"), config(&codex))
            ),
            found("gemini-cli", config(&user.join(".gemini"))),
            found("cursor", config(&user.join(".cursor"))),
            found("vscode", program("code")),
            found("devin", program("devin-desktop")),
            found("kiro", config(&user.join(".kiro"))),
            found("pi", config(&user.join(".pi/agent"))),
        ]
    );

    let sandbox = Sandbox::new()?;
    folder(&sandbox.user_home().join(".gemini/config"))?;
    let out = detect(&sandbox, "").run()?;
    assert_eq!(line_of(&out, "gemini-cli"), "gemini-cli | absent");
    Ok(())
}

// `grok` and `pi` are names that other programs have too: without the folder of Cursor or of Pi such a program is only
// seen, as program-only, and does not count; with the folder the tool is found.
#[test]
fn a_program_of_a_common_name_needs_the_folder_of_its_tool() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let bin = sandbox.root().join("bin");
    stub(&bin.join("grok"))?;
    stub(&bin.join("pi"))?;
    let out = detect(&sandbox, &text(&bin)).run()?;
    let all = lines(&out);
    assert_eq!(
        all.first().map(String::as_str),
        Some("detect | 11 platforms | 0 found")
    );
    let tools = [("cursor", "grok", ".cursor"), ("pi", "pi", ".pi/agent")];
    for (name, program, dir) in tools {
        let seen = format!(
            "{name} | program-only | program {}",
            text(&bin.join(program))
        );
        assert_eq!(line_of(&out, name), seen);
        folder(&user.join(dir))?;
    }
    let out = detect(&sandbox, &text(&bin)).run()?;
    for (name, program, dir) in tools {
        let found = format!(
            "{name} | found | program {} | config {}",
            text(&bin.join(program)),
            text(&user.join(dir))
        );
        assert_eq!(line_of(&out, name), found);
    }
    Ok(())
}

// OPENCODE_CONFIG_DIR (winning over XDG_CONFIG_HOME) and XDG_CONFIG_HOME move where OpenCode's settings and other
// memories are looked for; a relative XDG_CONFIG_HOME is ignored as XDG specifies.
#[test]
fn opencode_config_dir_and_xdg_config_home_move_the_opencode_folder() -> TestResult {
    let sandbox = Sandbox::new()?;
    let user = sandbox.user_home();
    let bin = sandbox.root().join("bin");
    let custom = sandbox.root().join("custom-opencode");
    let xdg = sandbox.root().join("xdg-config");
    let xdg_oc = xdg.join("opencode");
    stub(&bin.join("opencode"))?;
    folder(&user.join(".config/opencode"))?;
    folder(&custom)?;
    folder(&xdg_oc)?;
    put_text(&custom.join("plugins/engram.js"))?;
    put_text(&xdg_oc.join("plugins/mem0.js"))?;

    let out = detect(&sandbox, &text(&bin))
        .env("OPENCODE_CONFIG_DIR", &text(&custom))
        .env("XDG_CONFIG_HOME", &text(&xdg))
        .run()?;
    assert_eq!(
        line_of(&out, "opencode"),
        format!(
            "opencode | found | program {} | config {}",
            text(&bin.join("opencode")),
            text(&custom)
        )
    );
    assert!(
        out.stdout.contains(&format!(
            "note: another memory is set up in {}: engram.js",
            text(&custom.join("plugins"))
        )),
        "{out:?}"
    );

    let out = detect(&sandbox, &text(&bin))
        .env("XDG_CONFIG_HOME", &text(&xdg))
        .run()?;
    assert_eq!(
        line_of(&out, "opencode"),
        format!(
            "opencode | found | program {} | config {}",
            text(&bin.join("opencode")),
            text(&xdg_oc)
        )
    );
    assert!(
        out.stdout.contains(&format!(
            "note: another memory is set up in {}: mem0.js",
            text(&xdg_oc.join("plugins"))
        )),
        "{out:?}"
    );

    let out = detect(&sandbox, &text(&bin))
        .env("XDG_CONFIG_HOME", "relative-xdg")
        .run()?;
    assert_eq!(
        line_of(&out, "opencode"),
        format!(
            "opencode | found | program {} | config {}",
            text(&bin.join("opencode")),
            text(&user.join(".config/opencode"))
        )
    );
    Ok(())
}
