//! `kioku setup` on Windows: puts the house in `USERPROFILE`, connects the tools found under `USERPROFILE`, `APPDATA`,
//! `LOCALAPPDATA` and `PATH`, lists what changed and undoes it cleanly.
#![cfg(windows)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult, emptied};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CLAUDE_STUB: &str = "@echo off\r\nexit /b 0\r\n";
const OPENCODE_STUB: &str = "@echo off\r\nif \"%1\"==\"--version\" (\r\n  echo opencode v2.6.4\r\n  exit /b 0\r\n)\r\nexit /b 0\r\n";

struct Machine {
    sandbox: Sandbox,
    exe: PathBuf,
    bin: PathBuf,
    appdata: PathBuf,
    local_appdata: PathBuf,
}

impl Machine {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let sandbox = Sandbox::new()?;
        let install_dir = sandbox.user_home().join(".local").join("bin");
        std::fs::create_dir_all(&install_dir)?;
        let src_cli = PathBuf::from(env!("CARGO_BIN_EXE_kioku"));
        let src_mcp = src_cli.with_file_name("kioku-mcp.exe");
        assert!(
            src_mcp.exists(),
            "build kioku-mcp.exe next to kioku.exe before running setup_windows: {}",
            src_mcp.display()
        );
        let exe = install_dir.join("kioku.exe");
        std::fs::copy(&src_cli, &exe)?;
        std::fs::copy(&src_mcp, install_dir.join("kioku-mcp.exe"))?;
        let bin = sandbox.root().join("bin");
        let appdata = sandbox.root().join("AppData").join("Roaming");
        let local_appdata = sandbox.root().join("AppData").join("Local");
        std::fs::create_dir_all(&bin)?;
        std::fs::create_dir_all(&appdata)?;
        std::fs::create_dir_all(&local_appdata)?;
        Ok(Self {
            sandbox,
            exe,
            bin,
            appdata,
            local_appdata,
        })
    }

    fn run(&self, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
        let mut command = Command::new(&self.exe);
        let path = match std::env::var_os("PATH") {
            Some(existing) => {
                let mut joined = self.bin.as_os_str().to_os_string();
                joined.push(";");
                joined.push(existing);
                joined
            }
            None => self.bin.as_os_str().to_os_string(),
        };
        let done = emptied(&mut command)
            .args(args)
            .env("USERPROFILE", self.sandbox.user_home())
            .env("USERNAME", "pat")
            .env("APPDATA", &self.appdata)
            .env("LOCALAPPDATA", &self.local_appdata)
            .env("PATH", path)
            .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
            .current_dir(self.sandbox.outside())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()?;
        Ok(Out {
            code: done.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&done.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&done.stderr).into_owned(),
        })
    }

    fn put(path: &Path, body: &str) -> TestResult {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, body)?;
        Ok(())
    }
}

// with no AI tool on the machine, `kioku setup` opens the house under USERPROFILE and says no tool was found.
#[test]
fn setup_with_no_tools_opens_the_house_in_userprofile() -> TestResult {
    let machine = Machine::new()?;
    let out = machine.run(&["setup"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(
        out.stdout
            .contains("Kioku is ready, but it found no AI tool on this computer."),
        "{out:?}"
    );
    assert!(machine.sandbox.user_home().join(".kioku/kioku.db").exists());
    Ok(())
}

fn assert_connected(machine: &Machine) -> TestResult {
    let home = machine.sandbox.user_home();
    let cc_text = std::fs::read_to_string(home.join(".claude/settings.json"))?;
    assert!(cc_text.contains("\"hooks\""), "{cc_text}");
    assert!(cc_text.contains("\"customProbe\""), "{cc_text}");
    for path in [
        home.join(".gemini/config/mcp_config.json"),
        home.join(".config/opencode/opencode.json"),
        machine.appdata.join("Claude/claude_desktop_config.json"),
    ] {
        assert!(path.exists(), "expected {}", path.display());
        let text = std::fs::read_to_string(&path)?;
        assert!(text.contains("kioku-mcp.exe"), "{}: {text}", path.display());
    }
    assert!(
        home.join(".config/opencode/plugins/kioku/index.js")
            .exists(),
        "expected OpenCode plugin"
    );
    let agy_hooks = std::fs::read_to_string(home.join(".gemini/config/hooks.json"))?;
    assert!(
        agy_hooks.contains("hook antigravity session-start"),
        "{agy_hooks}"
    );
    Ok(())
}

fn assert_undone(machine: &Machine) -> TestResult {
    let home = machine.sandbox.user_home();
    assert!(home.join(".kioku/kioku.db").exists());
    let cc_after_undo = std::fs::read_to_string(home.join(".claude/settings.json"))?;
    assert!(!cc_after_undo.contains("\"hooks\""), "{cc_after_undo}");
    assert!(
        cc_after_undo.contains("\"customProbe\""),
        "user setting must survive undo: {cc_after_undo}"
    );
    assert!(
        !home
            .join(".config/opencode/plugins/kioku/index.js")
            .exists(),
        "setup --undo removes OpenCode plugin"
    );
    for path in [
        home.join(".gemini/config/mcp_config.json"),
        home.join(".config/opencode/opencode.json"),
        machine.appdata.join("Claude/claude_desktop_config.json"),
    ] {
        if path.exists() {
            let text = std::fs::read_to_string(&path)?;
            assert!(!text.contains("kioku-mcp"), "{}: {text}", path.display());
        }
    }
    let agy_hooks = home.join(".gemini/config/hooks.json");
    if agy_hooks.exists() {
        let text = std::fs::read_to_string(&agy_hooks)?;
        assert!(!text.contains("hook antigravity"), "{text}");
    }
    Ok(())
}

// `kioku setup` connects Claude Code, Antigravity, OpenCode and Claude Desktop on Windows, is idempotent, lists what
// changed, and undoes it cleanly.
#[test]
fn setup_connects_lists_and_undoes_tools_on_windows() -> TestResult {
    let machine = Machine::new()?;
    Machine::put(
        &machine.sandbox.user_home().join(".claude/settings.json"),
        "{\"customProbe\":\"keep-me\"}\n",
    )?;
    Machine::put(&machine.bin.join("claude.cmd"), CLAUDE_STUB)?;
    Machine::put(&machine.bin.join("opencode.cmd"), OPENCODE_STUB)?;
    Machine::put(&machine.local_appdata.join("agy/bin/agy.exe"), "")?;
    std::fs::create_dir_all(machine.appdata.join("Claude"))?;

    let first = machine.run(&["setup"])?;
    assert_eq!(first.code, 0, "{first:?}");
    assert!(first.stderr.is_empty(), "{first:?}");
    assert!(first.stdout.starts_with("Kioku is set up.\n"), "{first:?}");
    for line in [
        "Claude Code: connected. The memory works on its own.",
        "Antigravity: connected. The memory works on its own.",
        "OpenCode: connected. The memory works on its own.",
        "Claude Desktop: connected. The memory works when the agent asks for it.",
    ] {
        assert!(first.stdout.contains(line), "missing {line}: {first:?}");
    }
    assert_connected(&machine)?;

    let again = machine.run(&["setup"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(
        again
            .stdout
            .starts_with("Kioku is already set up. Nothing changed.\n"),
        "{again:?}"
    );

    let list = machine.run(&["setup", "--list"])?;
    assert_eq!(list.code, 0, "{list:?}");
    for row in [
        "claude-code | level 2, works on its own",
        "claude-desktop | level 1, works when asked",
        "antigravity | level 2, works on its own",
        "opencode | level 2, works on its own",
    ] {
        assert!(list.stdout.contains(row), "missing {row}: {list:?}");
    }

    let undo = machine.run(&["setup", "--undo"])?;
    assert_eq!(undo.code, 0, "{undo:?}");
    assert!(undo.stderr.is_empty(), "{undo:?}");
    assert_undone(&machine)
}
