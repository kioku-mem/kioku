//! `kioku admin install` without `--yes` shows the plan of what it would write in each platform and writes nothing. The plan
//! is built by the code of `kioku admin hookup`, every file of it has one verdict, a file in a form the installer does not
//! understand stops the run, the preview starts no tool and opens no house, and no value of the user is ever printed. Each
//! test starts the executable from outside, with a throwaway `HOME` and a `PATH` that holds only programs the test makes.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::{Out, Sandbox, TestResult};
use hookup::{Call, Installed, Rig, commands};
use serde_json::{Value, json};
use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// What a program of the test does if it is ever started: it leaves a mark in the home of the user.
const STARTS: &str = "#!/bin/sh\necho started > \"$HOME/started\"\n";
/// The last line of every preview.
const LAST: &str = "nothing was changed: add --yes to do it";
/// The three tools, each one a program that the test makes.
const ALL: &[&str] = &["claude", "agy", "opencode"];
/// Where Claude Code keeps its settings, from the home of the user.
const SETTINGS: &str = ".claude/settings.json";

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn put(path: &Path, content: &[u8]) -> TestResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)?;
    Ok(())
}

fn stub(path: &Path) -> TestResult {
    put(path, STARTS.as_bytes())?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// Everything under `dir`: each path with its kind, mode and content (or the target of a link).
fn tree(dir: &Path, found: &mut Vec<String>) -> TestResult {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let meta = std::fs::symlink_metadata(&path)?;
        let mode = meta.permissions().mode();
        if meta.is_dir() {
            found.push(format!("{} dir {mode:o}", text(&path)));
            tree(&path, found)?;
        } else if meta.is_symlink() {
            let target = text(&std::fs::read_link(&path)?);
            found.push(format!("{} link {target}", text(&path)));
        } else {
            let content = std::fs::read(&path)?;
            found.push(format!("{} file {mode:o} {content:?}", text(&path)));
        }
    }
    Ok(())
}

fn world(dirs: &[&Path]) -> Result<Vec<String>, Box<dyn Error>> {
    let mut found = Vec::new();
    for dir in dirs {
        tree(dir, &mut found)?;
    }
    Ok(found)
}

/// Gives every folder under `dir` its permissions back, so that a test folder can be removed.
fn open_folders(dir: &Path) -> TestResult {
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if std::fs::symlink_metadata(&path)?.is_dir() {
            open_folders(&path)?;
        }
    }
    Ok(())
}

/// A machine with a house (owner `pat`, agent `bo`), the program installed in a folder that can be trusted, and a `PATH`
/// of stub programs.
struct Machine {
    rig: Rig,
    bin: PathBuf,
}

impl Machine {
    fn new(tools: &[&str]) -> Result<Self, Box<dyn Error>> {
        let rig = Rig::new(true)?;
        let bin = rig.sandbox.root().join("bin");
        let machine = Self { rig, bin };
        machine.reset(tools)?;
        Ok(machine)
    }

    fn user(&self) -> PathBuf {
        self.rig.sandbox.user_home()
    }

    fn house(&self) -> String {
        text(&self.rig.sandbox.house())
    }

    /// An empty home for the user, and the stub programs of `tools` and no other.
    fn reset(&self, tools: &[&str]) -> TestResult {
        open_folders(&self.user())?;
        std::fs::remove_dir_all(self.user())?;
        std::fs::create_dir_all(self.user())?;
        std::fs::remove_dir_all(&self.bin).ok();
        std::fs::create_dir_all(&self.bin)?;
        for tool in tools {
            stub(&self.bin.join(tool))?;
        }
        Ok(())
    }

    fn call(&self, args: &[&str]) -> Call<'_> {
        let mut words = vec!["admin", "install"];
        words.extend_from_slice(args);
        self.rig.call(&words).path(&text(&self.bin))
    }

    fn install(&self, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        self.call(args).run()
    }
}

/// The lines of one platform of the plan: from its `platform` line to the next line that is not one of its own.
fn section(out: &Out, platform: &str) -> Vec<String> {
    let mut inside = false;
    let mut found = Vec::new();
    for line in out.stdout.lines() {
        if line.starts_with("platform ") {
            inside = line.starts_with(&format!("platform {platform} | "));
        } else if !["file ", "command ", "  "]
            .iter()
            .any(|start| line.starts_with(start))
        {
            inside = false;
        }
        if inside {
            found.push(line.to_owned());
        }
    }
    found
}

/// The command and the timeout of every `hook` line.
fn planned_hooks(lines: &[String]) -> Result<Vec<(String, u64)>, Box<dyn Error>> {
    let mut found = Vec::new();
    for line in lines {
        let Some(rest) = line.strip_prefix("  hook ") else {
            continue;
        };
        let (head, command) = rest
            .split_once(" | command ")
            .ok_or("a hook without command")?;
        let (_, seconds) = head
            .rsplit_once(" | timeout ")
            .ok_or("a hook without timeout")?;
        found.push((serde_json::from_str(command)?, seconds.parse()?));
    }
    Ok(found)
}

/// The value of the `server` line, when there is one.
fn planned_server(lines: &[String]) -> Result<Option<Value>, Box<dyn Error>> {
    match lines.iter().find_map(|line| line.strip_prefix("  server ")) {
        Some(value) => Ok(Some(serde_json::from_str(value)?)),
        None => Ok(None),
    }
}

// for the same agent, every hook command (with its timeout) and every server of the plan is the one that `hookup` shows.
#[test]
fn the_plan_holds_the_hooks_and_servers_that_hookup_shows() -> TestResult {
    let machine = Machine::new(ALL)?;
    let out = machine.install(&["--agent", "bo"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(
        out.stdout
            .starts_with("install | mode simple | agent bo | 3 platforms\n")
    );
    let mcp = ["mcpServers", "kioku"].as_slice();
    for (platform, block, server) in [
        ("claude-code", "settings", mcp),
        ("antigravity", "hooks", mcp),
        ("opencode", "", ["mcp", "servers", "kioku"].as_slice()),
    ] {
        let shown = machine.rig.show(platform, "bo")?;
        let mut expected = match block {
            "" => Vec::new(),
            name => commands(&shown.block(name)?.json()?),
        };
        let lines = section(&out, platform);
        let mut planned = planned_hooks(&lines)?;
        expected.sort();
        planned.sort();
        assert_eq!(expected.is_empty(), platform == "opencode", "{platform}");
        assert_eq!(planned, expected, "{platform}");
        let mut wanted = shown.block("mcp")?.json()?;
        for key in server {
            wanted = wanted
                .get(*key)
                .cloned()
                .ok_or("a server block without its place")?;
        }
        assert_eq!(planned_server(&lines)?, Some(wanted), "{platform}");
    }
    Ok(())
}

/// What `hookup` and the installer put in the settings of Claude Code, as the file would hold it.
fn wanted_settings(machine: &Machine) -> Result<Vec<u8>, Box<dyn Error>> {
    let shown = machine.rig.show("claude-code", "bo")?;
    let hooks = shown
        .block("settings")?
        .json()?
        .get("hooks")
        .cloned()
        .ok_or("no hooks")?;
    let env = json!({"KIOKU_AGENT": "bo", "KIOKU_HOME": machine.house()});
    Ok(serde_json::to_vec_pretty(
        &json!({"env": env, "hooks": hooks}),
    )?)
}

/// One file of the user and what the plan has to say about it.
struct Row {
    name: &'static str,
    tools: &'static [&'static str],
    only: &'static str,
    target: &'static str,
    items: Vec<Item>,
    /// `create`, `update`, `unchanged`, `rewritten` (an update that changes the order of the keys), or else the text that
    /// the cause of a refusal has.
    expect: &'static str,
}

enum Item {
    File(&'static str, Vec<u8>),
    Link(&'static str, &'static str),
    Mode(&'static str, u32),
}

fn file(path: &'static str, content: &str) -> Item {
    Item::File(path, content.as_bytes().to_vec())
}

/// A row with one file of the user at the place of the target, or none.
fn row(
    name: &'static str,
    target: &'static str,
    content: Option<&str>,
    expect: &'static str,
) -> Row {
    let only = match target.split('/').next() {
        Some(".gemini") => "antigravity",
        Some(".config") => "opencode",
        _ => "claude-code",
    };
    let items = content
        .map(|content| file(target, content))
        .into_iter()
        .collect();
    Row {
        name,
        tools: ALL,
        only,
        target,
        items,
        expect,
    }
}

/// The forms of the settings of Claude Code that are read from a file and nothing else is needed.
fn claude_forms() -> Vec<Row> {
    let s = SETTINGS;
    let user = r#"{"hooks": {"Stop": [{"hooks": [{"command": "echo done", "type": "command"}]}]}}"#;
    let old =
        r#"{"hooks": {"Start": [{"hooks": [{"type": "command", "command": "/old/kioku.sh"}]}]}}"#;
    let first = "hooks of the first version of Kioku";
    vec![
        row("absent", s, None, "create"),
        row("empty", s, Some(""), "create"),
        row("an empty object", s, Some("{}"), "update"),
        row("with the settings of the user", s, Some(user), "update"),
        row(
            "a comment",
            s,
            Some("{\n// a comment\n}"),
            "is not valid JSON",
        ),
        row(
            "a trailing comma",
            s,
            Some("{\"a\": 1,}"),
            "is not valid JSON",
        ),
        row(
            "a byte-order mark",
            s,
            Some("\u{feff}{}"),
            "is not valid JSON",
        ),
        row("a list at the top", s, Some("[]"), "not an object"),
        row(
            "hooks of another type",
            s,
            Some("{\"hooks\": 1}"),
            "`hooks` is not a JSON object",
        ),
        row(
            "an event of another type",
            s,
            Some("{\"hooks\": {\"Stop\": 3}}"),
            "`hooks.Stop` is not a JSON array",
        ),
        row(
            "env of another type",
            s,
            Some("{\"env\": []}"),
            "`env` is not a JSON object",
        ),
        row(
            "the same key twice",
            s,
            Some("{\"a\": 1, \"a\": 2}"),
            "the same key twice in one object (line 1)",
        ),
        row(
            "a key of ours with another value",
            s,
            Some("{\"env\": {\"KIOKU_AGENT\": \"x\"}}"),
            "`env.KIOKU_AGENT` exists and is not from this installer",
        ),
        row("hooks of the first version", s, Some(old), first),
        row(
            "keys out of order",
            s,
            Some("{\"z\": 1, \"a\": 2}"),
            "rewritten",
        ),
    ]
}

fn claude_rows(wanted: &[u8]) -> Vec<Row> {
    let s = SETTINGS;
    let mut rows = claude_forms();
    let mut one = |name, items, expect| {
        rows.push(Row {
            items,
            ..row(name, s, None, expect)
        });
    };
    one(
        "already what it would write",
        vec![Item::File(s, wanted.to_vec())],
        "unchanged",
    );
    one(
        "larger than 4 MiB",
        vec![Item::File(s, vec![b' '; 4_194_305])],
        "larger than 4 MiB",
    );
    one(
        "a file nobody can write",
        vec![file(s, "{}"), Item::Mode(s, 0o444)],
        "cannot be written",
    );
    one(
        "a folder nobody can write",
        vec![file(".claude/x", ""), Item::Mode(".claude", 0o555)],
        "cannot be written",
    );
    let link = vec![
        file("dotfiles/settings.json", "{}"),
        Item::Link(s, "dotfiles/settings.json"),
    ];
    one("a link to the real file", link, "update");
    let command = "command claude mcp add-json kioku --scope user";
    let items = vec![file(s, "{}")];
    let tools = &["agy", "opencode"][..];
    rows.push(Row {
        tools,
        items,
        ..row(
            "claude is not on the machine",
            command,
            None,
            "claude was not found",
        )
    });
    rows
}

fn other_rows() -> Vec<Row> {
    let (hooks, servers) = (
        ".gemini/config/hooks.json",
        ".gemini/config/mcp_config.json",
    );
    let (json, jsonc) = (
        ".config/opencode/opencode.json",
        ".config/opencode/opencode.jsonc",
    );
    let plugin = ".config/opencode/plugins/kioku/index.js";
    let both = Row {
        items: vec![file(json, "{}"), file(jsonc, "{}")],
        ..row("both files of opencode", json, None, "both exist")
    };
    vec![
        row(
            "a key of ours that is not ours",
            hooks,
            Some("{\"kioku\": {\"x\": 1}}"),
            "`kioku` exists and is not from this installer",
        ),
        row(
            "the old hooks in hooks.json",
            hooks,
            Some("{\"a\": {\"B\": [{\"command\": \"kioku.sh\"}]}}"),
            "hooks of the first version of Kioku",
        ),
        row(
            "servers of another type",
            servers,
            Some("{\"mcpServers\": []}"),
            "`mcpServers` is not a JSON object",
        ),
        row("no file of opencode", jsonc, None, "create"),
        row("only the json of opencode", json, Some("{}"), "update"),
        both,
        row(
            "comments in the jsonc of opencode",
            jsonc,
            Some("{\n  // a comment\n}"),
            "is not valid JSON",
        ),
        row(
            "another plugin in our place",
            plugin,
            Some("// mine\n"),
            "exists and is not from this installer",
        ),
    ]
}

/// Runs one row and checks what the plan said about its file and that the user folder is the same after.
fn check(machine: &Machine, row: &Row) -> TestResult {
    machine.reset(row.tools)?;
    let user = machine.user();
    for item in &row.items {
        match item {
            Item::File(path, content) => put(&user.join(path), content)?,
            Item::Link(path, to) => {
                std::fs::create_dir_all(user.join(path).parent().ok_or("no parent")?)?;
                std::os::unix::fs::symlink(user.join(to), user.join(path))?;
            }
            Item::Mode(path, mode) => {
                std::fs::set_permissions(user.join(path), std::fs::Permissions::from_mode(*mode))?;
            }
        }
    }
    let before = world(&[user.as_path()])?;
    let out = machine.install(&["--agent", "bo", "--only", row.only])?;
    let after = world(&[user.as_path()]);
    open_folders(&user)?;
    assert_eq!(after?, before, "{}: it wrote something", row.name);
    let target = if row.target.starts_with("command ") {
        row.target.to_owned()
    } else {
        text(&user.join(row.target))
    };
    let name = row.name;
    let (verdict, rewritten) = match row.expect {
        "create" | "update" | "unchanged" => (row.expect, false),
        "rewritten" => ("update", true),
        cause => {
            assert_eq!(out.code, 1, "{name}: {out:?}");
            assert!(out.stdout.is_empty(), "{name}: {out:?}");
            let first = out.stderr.lines().next().unwrap_or_default();
            assert!(
                first.starts_with(&format!("kioku: {target} ")),
                "{name}: {out:?}"
            );
            assert!(first.contains(cause), "{name}: {out:?}");
            return Ok(());
        }
    };
    assert_eq!(out.code, 0, "{name}: {out:?}");
    let wanted = match verdict {
        "unchanged" => format!("file {target} | unchanged"),
        other => format!("file {target} | would {other}"),
    };
    assert!(
        out.stdout.lines().any(|line| line.starts_with(&wanted)),
        "{name}: {out:?}"
    );
    let note = format!("note: {target} will be rewritten");
    assert_eq!(
        out.stdout.lines().any(|line| line.starts_with(&note)),
        rewritten,
        "{name}: {out:?}"
    );
    assert_eq!(out.stdout.lines().last(), Some(LAST), "{name}");
    Ok(())
}

// every file of the plan gets one verdict, and a file in a form the installer does not understand stops the run with 1,
// says why and leaves the folder of the user as it was.
#[test]
fn every_file_gets_one_verdict_and_a_form_that_is_not_understood_stops_the_run() -> TestResult {
    let machine = Machine::new(ALL)?;
    let wanted = wanted_settings(&machine)?;
    for row in claude_rows(&wanted).iter().chain(other_rows().iter()) {
        check(&machine, row)?;
    }
    Ok(())
}

// without `--yes` nothing is written, no tool is started and a house that is missing is not opened: the whole machine is
// the same after, and the plan says `would open`.
#[test]
fn without_yes_it_writes_nothing_starts_no_tool_and_opens_no_house() -> TestResult {
    let sandbox = Sandbox::new()?;
    let installed = Installed::new(true)?;
    let bin = sandbox.root().join("bin");
    for tool in ALL {
        stub(&bin.join(tool))?;
    }
    let user = sandbox.user_home();
    put(&user.join(SETTINGS), b"{\"permissions\": {}}\n")?;
    let house = text(&sandbox.house());
    let args = [
        "admin", "install", "--home", &house, "--owner", "pat", "--agent", "bo",
    ];
    let before = world(&[sandbox.root(), installed.dir.as_path()])?;
    let call = Call::new(&sandbox, &installed.exe(), &args);
    let out = call
        .no_home()
        .dir(&sandbox.outside())
        .path(&text(&bin))
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let lines: Vec<&str> = out.stdout.lines().collect();
    let open = format!("house | would open | {house} | owner pat");
    assert_eq!(
        lines.first(),
        Some(&"install | mode simple | agent bo | 3 platforms")
    );
    assert_eq!(lines.get(1), Some(&open.as_str()));
    assert_eq!(lines.get(2), Some(&"agent | would register | bo"));
    assert_eq!(lines.last(), Some(&LAST));
    assert!(!sandbox.house().join(".kioku").exists());
    assert!(!user.join("started").exists());
    assert_eq!(world(&[sandbox.root(), installed.dir.as_path()])?, before);

    let machine = Machine::new(&["claude"])?;
    put(&machine.user().join(SETTINGS), b"{\"permissions\": {}}\n")?;
    let before = (machine.rig.snapshot()?, world(&[machine.user().as_path()])?);
    for (agent, line) in [("newbie", "would register"), ("bo", "registered")] {
        let out = machine.install(&["--agent", agent])?;
        assert_eq!(out.code, 0, "{out:?}");
        let lines: Vec<&str> = out.stdout.lines().collect();
        assert_eq!(
            lines.get(1),
            Some(&format!("house | exists | {}", machine.house()).as_str())
        );
        assert_eq!(
            lines.get(2),
            Some(&format!("agent | {line} | {agent}").as_str())
        );
        assert_eq!(lines.last(), Some(&LAST), "{out:?}");
    }
    assert_eq!(
        (machine.rig.snapshot()?, world(&[machine.user().as_path()])?),
        before
    );
    assert!(!machine.user().join("started").exists());
    Ok(())
}

/// What a refused call gets: the arguments, who calls, whether it is inside the house, the exit status and the cause.
type Case<'a> = (Vec<&'a str>, Option<&'a str>, bool, i32, &'a str);

// the command of this piece is the simple mode and nothing more: `--mode` and `--agent-for` do not exist, `--yes` is
// refused because writing is not built, and every check of the order of work refuses with its cause and writes nothing.
#[test]
fn the_command_takes_the_simple_mode_and_refuses_what_it_cannot_do() -> TestResult {
    let machine = Machine::new(&["claude", "agy"])?;
    let before = machine.rig.snapshot()?;
    let house = machine.house();
    let outside = machine.rig.sandbox.outside();
    let owner = "only the owner can do this; ask the owner";
    let exists = "a house already exists in ";
    let cases: Vec<Case> = vec![
        (
            vec!["--mode", "simple"],
            None,
            true,
            2,
            "unknown option --mode",
        ),
        (
            vec!["--agent-for", "claude-code=bo"],
            None,
            true,
            2,
            "unknown option --agent-for",
        ),
        (vec!["extra"], None, true, 2, "usage: kioku admin install"),
        (vec!["--yes"], None, true, 1, "writing is not built yet"),
        (
            vec!["--only", "zzz"],
            None,
            true,
            1,
            "unknown platform 'zzz'",
        ),
        (
            vec!["--only", "opencode"],
            None,
            true,
            1,
            "opencode was not found on this machine",
        ),
        (
            vec!["--agent", "pat"],
            None,
            true,
            1,
            "agent 'pat' is the owner of the house",
        ),
        (
            vec!["--agent", "Bad Name"],
            None,
            true,
            1,
            "agent name 'Bad Name' is not valid",
        ),
        (
            vec!["--home", "/srv", "--owner", "pat"],
            None,
            true,
            1,
            exists,
        ),
        (vec!["--owner", "pat"], None, true, 1, exists),
        (vec![], Some("bo"), true, 1, owner),
        (vec![], None, false, 1, "there is no house"),
        (vec!["--home", &house], None, false, 1, "--owner"),
        (
            vec!["--home", "/missing", "--owner", "pat"],
            None,
            false,
            1,
            "is not a folder that exists",
        ),
    ];
    for (args, caller, in_house, code, cause) in cases {
        let mut call = machine.call(&args);
        if let Some(agent) = caller {
            call = call.agent(agent);
        }
        if !in_house {
            call = call.no_home().dir(&outside);
        }
        let out = call.run()?;
        let first = out.stderr.lines().next().unwrap_or_default();
        assert_eq!(out.code, code, "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        assert!(
            first.starts_with("kioku: ") && first.contains(cause),
            "{args:?}: {out:?}"
        );
    }
    assert_eq!(machine.rig.snapshot()?, before);
    the_settings_of_claude_can_be_elsewhere(&machine)
}

/// `--claude-dir` moves the settings of Claude Code, and a platform that was not asked for is left out.
fn the_settings_of_claude_can_be_elsewhere(machine: &Machine) -> TestResult {
    let elsewhere = text(&machine.rig.sandbox.root().join("elsewhere"));
    let out = machine.install(&["--only", "claude-code", "--claude-dir", &elsewhere])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .starts_with("install | mode simple | agent assistant | 1 platforms\n")
    );
    assert!(
        out.stdout
            .contains(&format!("file {elsewhere}/settings.json | would create\n"))
    );
    let skipped = |line: &str| {
        line.starts_with("platform antigravity | found | ") && line.ends_with(" | skipped")
    };
    assert!(out.stdout.lines().any(skipped), "{out:?}");
    Ok(())
}

// a value that the user keeps in a settings file, such as the key of a service, is never printed: not when the file is
// updated, not when it is refused, whichever part of the file it is in.
#[test]
fn no_value_of_the_user_is_ever_printed() -> TestResult {
    let secret = format!("{}-{}", "sk", "fake-9f8e7d6c5b4a39281706");
    let old = format!("TOKEN={secret} /old/kioku.sh stop");
    let cut = format!("{{\"env\": {{\"T\": \"{secret}\"");
    let twice = format!("{{\"a\": \"{secret}\", \"a\": \"{secret}\"}}");
    let (hooks, servers, json) = (
        ".gemini/config/hooks.json",
        ".gemini/config/mcp_config.json",
        ".config/opencode/opencode.json",
    );
    let cases: Vec<(&str, String, i32)> = vec![
        (
            SETTINGS,
            json!({"env": {"API_TOKEN": secret}, "note": secret}).to_string(),
            0,
        ),
        (
            SETTINGS,
            json!({"env": {"KIOKU_AGENT": secret}}).to_string(),
            1,
        ),
        (SETTINGS, json!({"hooks": secret}).to_string(), 1),
        (SETTINGS, json!({"env": [secret]}).to_string(), 1),
        (SETTINGS, cut, 1),
        (SETTINGS, twice, 1),
        (
            SETTINGS,
            json!({"hooks": {"Stop": [{"hooks": [{"command": old}]}]}}).to_string(),
            1,
        ),
        (hooks, json!({"kioku": secret}).to_string(), 1),
        (
            servers,
            json!({"mcpServers": {"x": {"env": {"K": secret}}}}).to_string(),
            0,
        ),
        (
            json,
            json!({"mcp": {"servers": {"kioku": secret}}}).to_string(),
            1,
        ),
    ];
    let machine = Machine::new(ALL)?;
    for (path, content, code) in cases {
        machine.reset(ALL)?;
        put(&machine.user().join(path), content.as_bytes())?;
        let out = machine.install(&["--agent", "bo"])?;
        assert_eq!(out.code, code, "{path}: {out:?}");
        assert!(
            !out.stdout.contains(&secret) && !out.stderr.contains(&secret),
            "{path}: {out:?}"
        );
        assert!(
            out.code == 0 || out.stderr.starts_with("kioku: "),
            "{path}: {out:?}"
        );
    }
    Ok(())
}
