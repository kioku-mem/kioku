//! `kioku admin install` without `--yes` says, in a `note:` line, that another memory is already set up in a file that it
//! would change, and goes on. The line names the file and the entry, or the word of the list that a hook command has, and
//! never a value of the user. The entries of Kioku itself give no note. Each test starts the executable from outside, with
//! a throwaway `HOME`, a `PATH` that holds only programs the test makes, and the program in a folder whose name holds a word
//! of the list (so that a note for something of Kioku would show).
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::{Sandbox, TestResult};
use hookup::{Call, copy_settled, parse};
use serde_json::{Value, json};
use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The text that every note of another memory starts with, up to the file.
const NOTE: &str = "note: another memory is set up in ";
/// The last line of every preview.
const LAST: &str = "nothing was changed: add --yes to do it";
/// The files of the three platforms that the cases write, from the home of the user.
const SETTINGS: &str = ".claude/settings.json";
const HOOKS: &str = ".gemini/config/hooks.json";
const SERVERS: &str = ".gemini/config/mcp_config.json";
const OPENCODE: &str = ".config/opencode/opencode.json";

/// A house, the program in a folder that can be trusted and whose name has the word `memory`, and a `PATH` of three stub
/// tools.
struct Machine {
    sandbox: Sandbox,
    program: PathBuf,
    bin: PathBuf,
}

/// What `hookup` shows for the three platforms: the entries that Kioku itself writes.
struct Ours {
    claude_hooks: Value,
    antigravity_hooks: Value,
    server: Value,
}

fn put(path: &Path, content: &str) -> TestResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)?;
    Ok(())
}

impl Machine {
    fn new() -> Result<Self, Box<dyn Error>> {
        let sandbox = Sandbox::new()?;
        sandbox.open_house("pat", &["bo"])?;
        let program = sandbox.root().join("memory-tools");
        let bin = sandbox.root().join("bin");
        for dir in [&program, &bin] {
            std::fs::create_dir_all(dir)?;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
        }
        let source = Path::new(env!("CARGO_BIN_EXE_kioku"));
        copy_settled(source, &program.join("kioku"))?;
        copy_settled(
            &source.with_file_name("kioku-mcp"),
            &program.join("kioku-mcp"),
        )?;
        for tool in ["claude", "agy", "opencode"] {
            let body = if tool == "opencode" {
                "#!/bin/sh\n[ \"$1\" = --version ] && { echo 'opencode v2.4.4'; exit 0; }\nexit 0\n"
            } else {
                "#!/bin/sh\nexit 0\n"
            };
            put(&bin.join(tool), body)?;
            std::fs::set_permissions(bin.join(tool), std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(Self {
            sandbox,
            program,
            bin,
        })
    }

    fn call(&self, args: &[&str]) -> Call<'_> {
        Call::new(&self.sandbox, &self.program.join("kioku"), args)
            .path(&self.bin.display().to_string())
    }

    fn ours(&self) -> Result<Ours, Box<dyn Error>> {
        let block = |platform: &str, name: &str| -> Result<Value, Box<dyn Error>> {
            let out = self
                .call(&["admin", "hookup", platform, "--agent", "bo"])
                .run()?;
            parse(&out)?.block(name)?.json()
        };
        let place = |value: Value, keys: &[&str]| -> Result<Value, Box<dyn Error>> {
            keys.iter()
                .try_fold(value, |found, key| found.get(*key).cloned())
                .ok_or_else(|| "a block of hookup without its place".into())
        };
        Ok(Ours {
            claude_hooks: place(block("claude-code", "settings")?, &["hooks"])?,
            antigravity_hooks: place(block("antigravity", "hooks")?, &["kioku"])?,
            server: place(block("antigravity", "mcp")?, &["mcpServers", "kioku"])?,
        })
    }

    /// Starts again from an empty home of the user with these files, runs the preview and gives what it said and the
    /// lines that are notes of another memory.
    fn run(&self, files: &[(&str, Value)]) -> Result<(harness::Out, Vec<String>), Box<dyn Error>> {
        let user = self.sandbox.user_home();
        std::fs::remove_dir_all(&user)?;
        std::fs::create_dir_all(&user)?;
        for (path, content) in files {
            put(&user.join(path), &content.to_string())?;
        }
        let out = self.call(&["admin", "install", "--agent", "bo"]).run()?;
        let notes = out
            .stdout
            .lines()
            .filter(|line| line.starts_with(NOTE))
            .map(str::to_owned)
            .collect();
        Ok((out, notes))
    }

    /// The note that the plan has to give for the entry `name` of the file `path`.
    fn note(&self, path: &str, name: &str) -> String {
        let file = self.sandbox.user_home().join(path);
        format!("{NOTE}{}: {name}", file.display())
    }
}

/// The settings of Claude Code with the hooks of Kioku and, in an event of their own, one group for each command.
fn claude_with(ours: &Ours, commands: &[&str]) -> Value {
    let mut hooks = ours.claude_hooks.clone();
    let groups: Vec<Value> = commands
        .iter()
        .map(|command| json!({"hooks": [{"type": "command", "command": command}]}))
        .collect();
    if let Some(map) = hooks.as_object_mut() {
        map.insert("Notification".to_owned(), Value::Array(groups));
    }
    json!({"hooks": hooks})
}

/// One file or more of the user, the notes the plan has to give for them (file and name), and the status of the run.
struct Case {
    name: &'static str,
    files: Vec<(&'static str, Value)>,
    notes: Vec<(&'static str, &'static str)>,
    code: i32,
}

fn case(
    name: &'static str,
    files: Vec<(&'static str, Value)>,
    notes: Vec<(&'static str, &'static str)>,
) -> Case {
    Case {
        name,
        files,
        notes,
        code: 0,
    }
}

fn cases(ours: &Ours) -> Vec<Case> {
    let plain = json!({"command": "/bin/tool", "args": ["run"]});
    let first = json!({"hooks": {"Stop": [{"hooks": [{"command": "/old/memory/kioku.sh stop"}]}]}});
    vec![
        case(
            "a server named for another memory",
            vec![(
                SERVERS,
                json!({"mcpServers": {"engram": plain, "tool": plain}}),
            )],
            vec![(SERVERS, "engram")],
        ),
        case(
            "a server whose arguments have a word",
            vec![(
                SERVERS,
                json!({"mcpServers": {"notes": {"command": "npx", "args": ["-y", "@acme/server-memory"]}}}),
            )],
            vec![(SERVERS, "notes")],
        ),
        case(
            "words in other letters, and two names",
            vec![(
                SERVERS,
                json!({"mcpServers": {"Mem0": plain, "claude-mem": plain}}),
            )],
            vec![(SERVERS, "Mem0"), (SERVERS, "claude-mem")],
        ),
        case(
            "a server of opencode, with its command as a list",
            vec![(
                OPENCODE,
                json!({"mcp": {"servers": {"kb": {"type": "local", "command": ["node", "engram.js"]}}}}),
            )],
            vec![(OPENCODE, "kb")],
        ),
        case(
            "hooks of others in the settings of claude, one note for each word",
            vec![(
                SETTINGS,
                claude_with(
                    ours,
                    &["engram save", "engram stop", "claude-mem save", "echo done"],
                ),
            )],
            vec![(SETTINGS, "engram"), (SETTINGS, "claude-mem")],
        ),
        case(
            "a hook of another in the hooks of antigravity",
            vec![(
                HOOKS,
                json!({"kioku": ours.antigravity_hooks, "x": {"Pre": [{"command": "/opt/mem0/run"}]}}),
            )],
            vec![(HOOKS, "mem0")],
        ),
        case(
            "what Kioku wrote itself gives no note",
            vec![
                (SETTINGS, json!({"hooks": ours.claude_hooks})),
                (HOOKS, json!({"kioku": ours.antigravity_hooks})),
                (SERVERS, json!({"mcpServers": {"kioku": ours.server}})),
            ],
            vec![],
        ),
        Case {
            code: 1,
            ..case(
                "hooks of the first version are refused",
                vec![(SETTINGS, first)],
                vec![],
            )
        },
    ]
}

// a server or a hook of another memory gives one note for each file and name, the entries of Kioku give none, and the
// plan goes on with status 0 (a refused file still stops the run, with no note).
#[test]
fn another_memory_gives_a_note_and_the_plan_goes_on() -> TestResult {
    let machine = Machine::new()?;
    let ours = machine.ours()?;
    for case in cases(&ours) {
        let (out, found) = machine.run(&case.files)?;
        let name = case.name;
        assert_eq!(out.code, case.code, "{name}: {out:?}");
        let wanted: Vec<String> = case
            .notes
            .iter()
            .map(|(path, entry)| machine.note(path, entry))
            .collect();
        assert_eq!(found, wanted, "{name}: {out:?}");
        if case.code == 0 {
            assert!(out.stderr.is_empty(), "{name}: {out:?}");
            assert_eq!(out.stdout.lines().last(), Some(LAST), "{name}");
        } else {
            assert!(out.stdout.is_empty(), "{name}: {out:?}");
        }
    }
    Ok(())
}

// the note names the file and the entry or the word, and never the command, its arguments or its environment.
#[test]
fn the_note_never_holds_a_value_of_the_user() -> TestResult {
    let machine = Machine::new()?;
    let ours = machine.ours()?;
    let secret = format!("{}-{}", "sk", "fake-9f8e7d6c5b4a39281706");
    let files = vec![
        (
            SETTINGS,
            claude_with(&ours, &[&format!("engram --key {secret}")]),
        ),
        (
            HOOKS,
            json!({"x": {"Pre": [{"command": format!("/opt/mem0/run {secret}")}]}}),
        ),
        (
            SERVERS,
            json!({"mcpServers": {"engram": {"command": "engram", "args": ["--token", secret], "env": {"TOKEN": secret}}}}),
        ),
        (
            OPENCODE,
            json!({"mcp": {"servers": {"memory": {"type": "local", "command": ["run", secret], "environment": {"K": secret}}}}}),
        ),
    ];
    let (out, found) = machine.run(&files)?;
    assert_eq!(out.code, 0, "{out:?}");
    let wanted = [
        machine.note(SETTINGS, "engram"),
        machine.note(HOOKS, "mem0"),
        machine.note(SERVERS, "engram"),
        machine.note(OPENCODE, "memory"),
    ];
    assert_eq!(found, wanted, "{out:?}");
    assert!(
        !out.stdout.contains(&secret) && !out.stderr.contains(&secret),
        "{out:?}"
    );
    Ok(())
}
