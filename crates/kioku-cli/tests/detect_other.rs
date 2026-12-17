//! `kioku admin detect` says, in a `note:` line, that a tool already has another memory set up, by a server or by a hook,
//! in each of the three platforms. It reads only the settings of the tools, and never opens, starts or changes a file of the
//! other memory. Each test starts the executable from outside, with a throwaway `HOME` and a `PATH` of programs the test
//! makes.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The text that every note of another memory starts with, up to the file.
const NOTE: &str = "note: another memory is set up in ";
/// What a program of the test does if it is ever started: it leaves a mark in the home of the user.
const STARTS: &str = "#!/bin/sh\necho started > \"$HOME/started\"\n";

fn put(path: &Path, content: &str) -> TestResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)?;
    Ok(())
}

fn put_json(path: &Path, value: &Value) -> TestResult {
    put(path, &serde_json::to_string_pretty(value)?)
}

fn stub(path: &Path) -> TestResult {
    put(path, STARTS)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// The three tools in a folder of `PATH`, as programs that leave a mark when started.
fn tools(sandbox: &Sandbox) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let bin = sandbox.root().join("bin");
    for tool in ["claude", "agy", "opencode"] {
        stub(&bin.join(tool))?;
    }
    Ok(bin)
}

fn detect(sandbox: &Sandbox, bin: &Path) -> Result<Out, Box<dyn std::error::Error>> {
    detect_with(sandbox, bin, None)
}

/// `detect`, with `CLAUDE_CONFIG_DIR` set to `claude` when it is given.
fn detect_with(
    sandbox: &Sandbox,
    bin: &Path,
    claude: Option<&Path>,
) -> Result<Out, Box<dyn std::error::Error>> {
    let run = sandbox
        .kioku(&["admin", "detect"])
        .dir(&sandbox.outside())
        .no_home()
        .env_path(&bin.display().to_string());
    match claude {
        Some(dir) => run
            .env("CLAUDE_CONFIG_DIR", &dir.display().to_string())
            .run(),
        None => run.run(),
    }
}

fn notes(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with(NOTE))
        .map(str::to_owned)
        .collect()
}

fn note(path: &Path, name: &str) -> String {
    format!("{NOTE}{}: {name}", path.display())
}

/// A hook command of Kioku, from a folder whose name has a word of the list, which must give no note.
fn own(platform: &str, moment: &str) -> String {
    format!("KIOKU_AGENT=bo KIOKU_HOME=/srv/house /opt/memory/kioku hook {platform} {moment}")
}

/// The settings of the three tools with another memory set up by a server and by a hook in each, next to the entries of
/// Kioku itself and of a tool that is no memory. Gives the notes that `detect` has to print, in order.
fn other_memory_everywhere(user: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let kioku_server = json!({"command": "/opt/memory/kioku-mcp", "args": []});
    let plain = json!({"command": "/bin/tool", "args": ["run"]});
    let state = user.join(".claude.json");
    put_json(
        &state,
        &json!({"mcpServers": {"engram": {"command": "engram", "args": ["mcp"]}, "kioku": kioku_server, "tool": plain}}),
    )?;
    let settings = user.join(".claude/settings.json");
    put_json(
        &settings,
        &json!({
            "hooks": {
                "Stop": [{"hooks": [{"type": "command", "command": own("claude-code", "stop")}]}],
                "SessionStart": [{"hooks": [{"type": "command", "command": "/opt/mem0/start --quiet"}]}]
            },
            "enabledPlugins": {"claude-mem@market.test": true, "formatter@market.test": true}
        }),
    )?;
    let hooks = user.join(".gemini/config/hooks.json");
    put_json(
        &hooks,
        &json!({
            "kioku": {"SessionStart": [{"type": "command", "command": own("antigravity", "session-start")}]},
            "recall": {"PreInvocation": [{"type": "command", "command": "engram context"}]}
        }),
    )?;
    let servers = user.join(".gemini/config/mcp_config.json");
    put_json(
        &servers,
        &json!({"mcpServers": {"notes": {"command": "npx", "args": ["-y", "@acme/server-memory"]}, "kioku": kioku_server}}),
    )?;
    let opencode = user.join(".config/opencode/opencode.json");
    put_json(
        &opencode,
        &json!({
            "mcp": {"servers": {"kb": {"type": "local", "command": ["node", "mem0.js"]}, "kioku": {"type": "local", "command": ["/opt/memory/kioku-mcp"]}}},
            "plugins": ["opencode-engram", "opencode-format"]
        }),
    )?;
    let plugins = user.join(".config/opencode/plugins");
    put(&plugins.join("claude-mem/index.js"), "export default {}\n")?;
    put(&plugins.join("kioku/index.js"), "export default {}\n")?;
    put(&plugins.join("lint.js"), "export default {}\n")?;
    Ok(vec![
        note(&settings, "mem0"),
        note(&settings, "claude-mem@market.test"),
        note(&state, "engram"),
        note(&hooks, "engram"),
        note(&servers, "notes"),
        note(&opencode, "kb"),
        note(&opencode, "opencode-engram"),
        note(&plugins, "claude-mem"),
    ])
}

// another memory set up by a server or by a hook gives one note for each file and name, in each of the three platforms,
// after the lines of the platforms; the entries of Kioku and of a tool that is no memory give none, and the status is 0.
// With `CLAUDE_CONFIG_DIR` the files of Claude Code are the ones of that folder, and the ones of the home are not read.
#[test]
fn detect_names_another_memory_in_each_platform() -> TestResult {
    let sandbox = Sandbox::new()?;
    let bin = tools(&sandbox)?;
    let wanted = other_memory_everywhere(&sandbox.user_home())?;
    let out = detect(&sandbox, &bin)?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(notes(&out), wanted, "{out:?}");
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines.len(), 12 + wanted.len(), "{out:?}");
    assert_eq!(lines.first(), Some(&"detect | 11 platforms | 3 found"));

    let elsewhere = sandbox.root().join("claude-config");
    let state = elsewhere.join(".claude.json");
    put_json(
        &state,
        &json!({"mcpServers": {"recall": {"command": "mem0"}}}),
    )?;
    let out = detect_with(&sandbox, &bin, Some(&elsewhere))?;
    let mut moved = vec![note(&state, "recall")];
    moved.extend(wanted.iter().skip(3).cloned());
    assert_eq!(notes(&out), moved, "{out:?}");
    Ok(())
}

/// Everything under `dir`: each path with its kind, mode and content, a link with its target and a pipe without reading it.
fn snapshot(dir: &Path, found: &mut Vec<String>) -> TestResult {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        let meta = std::fs::symlink_metadata(&path)?;
        let mode = meta.permissions().mode();
        let shown = path.display();
        if meta.is_dir() {
            found.push(format!("{shown} dir {mode:o}"));
            snapshot(&path, found)?;
        } else if meta.is_file() {
            let content = std::fs::read(&path)?;
            found.push(format!("{shown} file {mode:o} {content:?}"));
        } else {
            found.push(format!("{shown} other {mode:o} {:?}", meta.file_type()));
        }
    }
    Ok(())
}

/// A pipe in the place of the store of the other memory. A thread opens it to write, which waits until somebody opens it to
/// read, and counts each time that happened. `release` opens it once more from the test, so that the thread ends, and
/// gives how many opens were not the test's.
struct Store {
    path: PathBuf,
    done: Arc<AtomicBool>,
    opened: Arc<AtomicUsize>,
    thread: std::thread::JoinHandle<()>,
}

impl Store {
    fn new(path: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let made = std::process::Command::new("mkfifo").arg(&path).status()?;
        assert!(made.success(), "mkfifo failed");
        let (done, opened) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicUsize::new(0)),
        );
        let (to, done_in, opened_in) = (path.clone(), Arc::clone(&done), Arc::clone(&opened));
        let thread = std::thread::spawn(move || {
            while std::fs::OpenOptions::new().write(true).open(&to).is_ok() {
                if done_in.load(Ordering::SeqCst) {
                    return;
                }
                opened_in.fetch_add(1, Ordering::SeqCst);
            }
        });
        Ok(Self {
            path,
            done,
            opened,
            thread,
        })
    }

    fn release(self) -> Result<usize, Box<dyn std::error::Error>> {
        self.done.store(true, Ordering::SeqCst);
        drop(std::fs::File::open(&self.path)?);
        self.thread
            .join()
            .map_err(|_| "the thread of the pipe fell")?;
        Ok(self.opened.load(Ordering::SeqCst))
    }
}

// detect reads the settings of the tools and nothing of the other memory: its store is never opened, its program never
// started, and the whole user folder is the same before and after, byte for byte.
#[test]
fn detect_never_opens_starts_or_changes_the_other_memory() -> TestResult {
    let sandbox = Sandbox::new()?;
    let bin = tools(&sandbox)?;
    let user = sandbox.user_home();
    other_memory_everywhere(&user)?;
    stub(&user.join(".engram/bin/engram"))?;
    put(
        &user.join(".engram/config.json"),
        "{\"store\": \"engram.db\"}\n",
    )?;
    let store = Store::new(user.join(".engram/engram.db"))?;
    let mut before = Vec::new();
    snapshot(sandbox.root(), &mut before)?;
    let out = detect(&sandbox, &bin)?;
    let mut after = Vec::new();
    snapshot(sandbox.root(), &mut after)?;
    let opened = store.release()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!notes(&out).is_empty(), "{out:?}");
    assert_eq!(opened, 0, "the store of the other memory was opened");
    assert_eq!(after, before);
    assert!(!user.join("started").exists());
    Ok(())
}
