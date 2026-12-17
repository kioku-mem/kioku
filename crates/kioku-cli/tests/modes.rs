//! The two modes of `kioku admin install`: in `simple` one agent starts every tool, in `multi` each tool starts an agent of its
//! own; an owner's name is refused; going from one mode to the other writes the entries again, in their place, without a
//! touch on the memory; and `sync` and `uninstall` work with a manifest of either mode. Each test starts the executable from
//! outside, with a throwaway `HOME` and programs that the test makes, which leave a mark if they are ever started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/undo.rs"]
mod undo;

use harness::{Out, TestResult};
use hookup::{Call, Installed};
use machine::{ALL, Machine, SETTINGS, open_folders, text, world};
use serde_json::{Value, json};
use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use undo::{commands, lines_with, manifest, parsed, plain, put_json, state};

const HOOKS: &str = ".gemini/config/hooks.json";
const SERVERS: &str = ".gemini/config/mcp_config.json";
const PLUGIN: &str = ".config/opencode/plugins/kioku/index.js";
const CONFIG: &str = ".config/opencode/opencode.jsonc";
/// Each platform with the files that the installer writes for it.
const FILES: [(&str, &[&str]); 3] = [
    ("claude-code", &[SETTINGS]),
    ("antigravity", &[HOOKS, SERVERS]),
    ("opencode", &[PLUGIN, CONFIG]),
];
const LEFT: &str = "| left | edited since it was written | ";
const OWNED: &str = "is the owner of the house";

/// The settings of Claude Code as a user had them before the installer: nothing of Kioku in them.
fn the_users_settings() -> Value {
    json!({
        "model": "x",
        "env": {"API_TOKEN": "sk-fake-1a2b3c4d5e6f7a8b"},
        "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "echo done"}]}]}
    })
}

/// The names that follow `marker` in `content`, up to the first letter that a name cannot have.
fn names_after(content: &str, marker: &str, found: &mut Vec<String>) {
    for part in content.split(marker).skip(1) {
        let name: String = part
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        found.push(name);
    }
}

/// The agents that a file of the installer starts, each once: in a command, in an `env` key or in the constant of the plugin.
fn agents_in(user: &Path, file: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let content = std::fs::read_to_string(user.join(file))?;
    let mut found = Vec::new();
    for marker in [
        "KIOKU_AGENT=",
        " --agent ",
        "\"KIOKU_AGENT\": \"",
        "const AGENT = \"",
    ] {
        names_after(&content, marker, &mut found);
    }
    found.sort();
    found.dedup();
    Ok(found)
}

/// Checks that every file of every platform starts the agent that `wanted` gives for the platform, and no other.
fn starts(user: &Path, wanted: &[(&str, &str)]) -> TestResult {
    for (platform, files) in FILES {
        let agent = wanted
            .iter()
            .find(|(name, _)| *name == platform)
            .map(|(_, agent)| (*agent).to_owned())
            .ok_or("a platform without an agent")?;
        for file in files {
            assert_eq!(agents_in(user, file)?, vec![agent.clone()], "{file}");
        }
    }
    Ok(())
}

/// The agents that the house has, by name.
fn registered(machine: &Machine) -> Result<Vec<String>, Box<dyn Error>> {
    let conn = machine.rig.sandbox.raw()?;
    let names = conn
        .prepare("SELECT name FROM agent ORDER BY name")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    Ok(names)
}

/// How many rows the memories, the tasks, the jots and the events of the house have.
fn rows(machine: &Machine) -> Result<Vec<i64>, Box<dyn Error>> {
    let conn = machine.rig.sandbox.raw()?;
    let mut counts = Vec::new();
    for table in ["memory", "task", "jot", "event"] {
        let sql = format!("SELECT count(*) FROM {table}");
        counts.push(conn.query_row(&sql, [], |row| row.get(0))?);
    }
    Ok(counts)
}

/// The agent that the manifest says for each platform, and its mode.
fn recorded(user: &Path) -> Result<(String, Value), Box<dyn Error>> {
    let manifest = manifest(user)?;
    let mode = manifest.get("mode").and_then(Value::as_str).unwrap_or("");
    let agents = manifest.get("agents").cloned().unwrap_or_default();
    Ok((mode.to_owned(), agents))
}

/// A run of `kioku admin sync` by the copy of the program in `program`.
fn sync(machine: &Machine, program: &Installed, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut words = vec!["admin", "sync"];
    words.extend_from_slice(args);
    Call::new(&machine.rig.sandbox, &program.exe(), &words)
        .path(&text(&machine.bin))
        .run()
}

/// The agents of the three platforms in the multi mode with no name given.
const OWN: [(&str, &str); 3] = [
    ("claude-code", "claude-code"),
    ("antigravity", "antigravity"),
    ("opencode", "opencode"),
];

// the simple mode, said out loud, registers one agent and every entry of every tool names it; the manifest says the mode and
// the agent of each tool; and saying the mode changes nothing in what the command shows.
#[test]
fn the_simple_mode_registers_one_agent_and_every_entry_names_it() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let before = registered(&machine)?;
    let said = machine.install(&["--mode", "simple", "--agent", "scribe"])?;
    let default = machine.install(&["--agent", "scribe"])?;
    assert_eq!(said.code, 0, "{said:?}");
    assert_eq!(said.stdout, default.stdout);

    let out = machine.install(&["--mode", "simple", "--agent", "scribe", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .starts_with("install | mode simple | agent scribe | 3 platforms\n")
    );
    assert_eq!(lines_with(&out, "agent | "), ["agent | added | scribe"]);
    let wanted = [
        ("claude-code", "scribe"),
        ("antigravity", "scribe"),
        ("opencode", "scribe"),
    ];
    starts(&user, &wanted)?;
    let mut after = before;
    after.push("scribe".to_owned());
    after.sort();
    assert_eq!(registered(&machine)?, after);
    let (mode, agents) = recorded(&user)?;
    assert_eq!(mode, "simple");
    assert_eq!(
        agents,
        json!({"claude-code": "scribe", "antigravity": "scribe", "opencode": "scribe"})
    );

    // another agent in the same mode is a change too: every entry is written again with the new name
    let renamed = machine.install(&["--mode", "simple", "--agent", "clerk", "--yes"])?;
    assert_eq!(renamed.code, 0, "{renamed:?}");
    let clerk = [
        ("claude-code", "clerk"),
        ("antigravity", "clerk"),
        ("opencode", "clerk"),
    ];
    starts(&user, &clerk)?;
    assert_eq!(recorded(&user)?.0, "simple");
    Ok(())
}

// the multi mode registers one agent for each tool, named after the tool unless `--agent-for` says another, and each entry
// names the agent of its own tool; the manifest says it.
#[test]
fn the_multi_mode_registers_one_agent_for_each_tool_and_each_entry_names_its_own() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let before = registered(&machine)?;
    let out = machine.install(&["--mode", "multi", "--agent-for", "opencode=oc", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    plain(&out);
    assert!(
        out.stdout
            .starts_with("install | mode multi | 3 platforms\n")
    );
    let mut said = lines_with(&out, "agent | ");
    said.sort_unstable();
    assert_eq!(
        said,
        [
            "agent | added | antigravity",
            "agent | added | claude-code",
            "agent | added | oc"
        ]
    );
    let wanted = [
        ("claude-code", "claude-code"),
        ("antigravity", "antigravity"),
        ("opencode", "oc"),
    ];
    starts(&user, &wanted)?;
    let mut after = before;
    after.extend(["antigravity", "claude-code", "oc"].map(str::to_owned));
    after.sort();
    assert_eq!(registered(&machine)?, after);
    let (mode, agents) = recorded(&user)?;
    assert_eq!(mode, "multi");
    assert_eq!(
        agents,
        json!({"claude-code": "claude-code", "antigravity": "antigravity", "opencode": "oc"})
    );
    Ok(())
}

// a command line that mixes the modes is badly written (2); the name of the owner as the agent of a tool, a platform that
// does not exist and a platform that the run does not take are refused (1); and nothing is written or registered by any of
// them.
#[test]
fn a_badly_said_mode_is_refused_and_so_is_the_name_of_the_owner() -> TestResult {
    let machine = Machine::new(&["claude", "agy"])?;
    let before = (world(&[&machine.user()])?, registered(&machine)?);
    let cases: [(&[&str], i32, &str); 8] = [
        (&["--mode", "both"], 2, "--mode is simple or multi"),
        (
            &["--mode", "multi", "--agent", "bo"],
            2,
            "--agent goes with the simple mode",
        ),
        (
            &["--agent-for", "claude-code=bo"],
            2,
            "--agent-for goes with --mode multi",
        ),
        (
            &["--mode", "simple", "--agent-for", "claude-code=bo"],
            2,
            "--agent-for goes with --mode multi",
        ),
        (
            &["--mode", "multi", "--agent-for", "claude-code"],
            2,
            "--agent-for takes <platform>=<name>",
        ),
        (
            &["--mode", "multi", "--agent-for", "claude-code=pat", "--yes"],
            1,
            OWNED,
        ),
        (
            &["--mode", "multi", "--agent-for", "zzz=bo"],
            1,
            "unknown platform 'zzz'",
        ),
        (
            &["--mode", "multi", "--agent-for", "opencode=bo"],
            1,
            "which this run does not take",
        ),
    ];
    for (args, code, cause) in cases {
        let out = machine.install(args)?;
        assert_eq!(out.code, code, "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        assert!(out.stderr.contains(cause), "{args:?}: {out:?}");
    }
    let owner = machine.install(&["--mode", "simple", "--agent", "pat", "--yes"])?;
    assert_eq!(owner.code, 1, "{owner:?}");
    assert!(owner.stderr.contains(OWNED), "{owner:?}");
    assert_eq!((world(&[&machine.user()])?, registered(&machine)?), before);
    Ok(())
}

/// What a house holds that a change of mode must not touch: a memory, a task that `bo` holds and a jot.
fn some_memory(machine: &Machine) -> TestResult {
    let sandbox = &machine.rig.sandbox;
    sandbox.save("bo", "lesson", "Paint", "the fence is green")?;
    let opened = sandbox
        .kioku(&[
            "open",
            "--why",
            "Because it is needed",
            "--",
            "Paint the fence",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let id = opened
        .stdout
        .strip_prefix("opened ")
        .and_then(|rest| rest.split(' ').next());
    let taken = sandbox
        .kioku(&["take", id.unwrap_or_default()])
        .agent("bo")
        .run()?;
    assert_eq!(taken.code, 0, "{taken:?}");
    let jotted = sandbox.kioku(&["jot", "A loose note"]).agent("bo").run()?;
    assert_eq!(jotted.code, 0, "{jotted:?}");
    Ok(())
}

/// Checks that `--mode multi` without `--yes` shows the change, writes nothing and registers nothing.
fn only_a_preview(machine: &Machine, (tree, agents): (&[String], &[String])) -> TestResult {
    let preview = machine.install(&["--mode", "multi"])?;
    assert_eq!(preview.code, 0, "{preview:?}");
    plain(&preview);
    let start = "install | mode multi | from simple | 3 platforms\n";
    assert!(preview.stdout.starts_with(start), "{preview:?}");
    assert_eq!(lines_with(&preview, "agent | ").len(), 3, "{preview:?}");
    let would = "agent | would register | claude-code\n";
    assert!(preview.stdout.contains(would), "{preview:?}");
    let ends = "nothing was changed: add --yes to do it\n";
    assert!(preview.stdout.ends_with(ends), "{preview:?}");
    assert_eq!(world(&[&machine.user()])?, tree);
    assert_eq!(registered(machine)?, agents);
    Ok(())
}

/// Checks that a run that cannot write the last tool puts every file back and touches no memory.
fn a_run_that_stops(machine: &Machine, counts: &[i64]) -> TestResult {
    let user = machine.user();
    let folder = user.join(".config/opencode");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555))?;
    let mut tree = world(&[&user])?;
    tree.sort_unstable();
    let stopped = machine.install(&["--mode", "multi", "--yes"])?;
    let after = world(&[&user]);
    open_folders(&user)?;
    let mut after = after?;
    after.sort_unstable();
    assert_eq!(after, tree, "{stopped:?}");
    assert_eq!(stopped.code, 1, "{stopped:?}");
    assert!(
        stopped.stderr.contains("could not be written"),
        "{stopped:?}"
    );
    let back = "everything that this run changed was put back";
    assert!(stopped.stderr.contains(back), "{stopped:?}");
    assert_eq!(rows(machine)?, counts);
    Ok(())
}

/// Checks that what the user had in the settings of Claude Code is still there.
fn the_user_keeps_what_was_theirs(user: &Path) -> TestResult {
    let settings = parsed(&user.join(SETTINGS))?;
    let theirs = the_users_settings();
    for place in ["/model", "/env/API_TOKEN", "/hooks/Stop/0"] {
        assert_eq!(settings.pointer(place), theirs.pointer(place), "{place}");
    }
    Ok(())
}

// over an install of the simple mode, `--mode multi`: without `--yes` it shows the plan and writes nothing; a run that stops
// puts every file back; and the run that goes through writes every entry again in its place, one for each thing, with the
// agent of its tool, keeps what the user had, registers the agents that are missing and removes none, touches no memory, task
// or jot, says how many tasks the old agent still holds, and a second run has nothing to do.
#[test]
fn the_multi_mode_over_a_simple_install_rewrites_the_entries_and_touches_no_memory() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    put_json(&user.join(SETTINGS), &the_users_settings())?;
    some_memory(&machine)?;
    undo::install(&machine)?;
    let groups = commands(&parsed(&user.join(SETTINGS))?).len();
    let (tree, agents, counts) = (world(&[&user])?, registered(&machine)?, rows(&machine)?);

    only_a_preview(&machine, (&tree, &agents))?;
    a_run_that_stops(&machine, &counts)?;

    let out = machine.install(&["--mode", "multi", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    plain(&out);
    assert!(
        out.stdout.contains("agent | registered | claude-code\n"),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("note: the agent bo keeps what it saved and still holds 1 task;"),
        "{out:?}"
    );
    assert!(
        lines_with(&out, "file ")
            .iter()
            .all(|line| line.contains("| wrote | ") && line.contains(" | backup ")),
        "{out:?}"
    );
    starts(&user, &OWN)?;
    assert_eq!(commands(&parsed(&user.join(SETTINGS))?).len(), groups);
    the_user_keeps_what_was_theirs(&user)?;
    let mut wanted = agents;
    wanted.extend(["antigravity", "claude-code", "opencode"].map(str::to_owned));
    wanted.sort();
    assert_eq!(registered(&machine)?, wanted);
    assert_eq!(rows(&machine)?, counts);
    let (mode, recorded_agents) = recorded(&user)?;
    assert_eq!(mode, "multi");
    assert_eq!(
        recorded_agents,
        json!(
            OWN.iter()
                .copied()
                .collect::<std::collections::BTreeMap<_, _>>()
        )
    );
    // The server of Claude Code is put again by its own command, with the agent of the tool (the JSON goes to the command).
    let ran = lines_with(&out, "command ");
    assert_eq!(
        ran,
        vec!["command claude mcp add-json kioku --scope user | ran"],
        "{out:?}"
    );

    let settled = world(&[&user])?;
    let again = machine.install(&["--mode", "multi", "--yes"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(
        lines_with(&again, "file ")
            .iter()
            .all(|line| line.ends_with("| unchanged")),
        "{again:?}"
    );
    assert_eq!(world(&[&user])?, settled);
    Ok(())
}

// with a manifest of the multi mode, `sync` brings each tool up to date with the agent of that tool, and `uninstall` leaves
// nothing of the installer in any file and everything of the user.
#[test]
fn sync_and_uninstall_work_with_a_manifest_of_the_multi_mode() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    put_json(&user.join(SETTINGS), &the_users_settings())?;
    let installed = machine.install(&["--mode", "multi", "--yes"])?;
    assert_eq!(installed.code, 0, "{installed:?}");
    let other = Installed::new(true)?;
    let new_dir = text(&other.dir);

    // the install of the simple mode, said without `--mode`, is refused: it would write `assistant` beside the agents of the tools
    let settled = world(&[&user])?;
    let refused = machine.install(&["--yes"])?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(
        refused
            .stderr
            .contains("the installer is in the multi mode"),
        "{refused:?}"
    );
    assert_eq!(world(&[&user])?, settled);

    let out = sync(&machine, &other, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    // the papers name the tools, not the program, so a moved program leaves them as they are; every other file is written again.
    assert!(
        lines_with(&out, "file ").iter().all(|line| {
            let paper = line.contains("kioku.md") || line.contains("kioku-rules.md");
            line.contains(if paper { "| unchanged" } else { "| wrote | " })
        }),
        "{out:?}"
    );
    starts(&user, &OWN)?;
    for (_, files) in FILES {
        for file in files {
            assert!(
                std::fs::read_to_string(user.join(file))?.contains(&new_dir),
                "{file}"
            );
        }
    }
    let (mode, agents) = recorded(&user)?;
    assert_eq!(mode, "multi");
    assert_eq!(
        agents,
        json!({"claude-code": "claude-code", "antigravity": "antigravity", "opencode": "opencode"})
    );

    let gone = machine.uninstall(&["--yes"])?;
    assert_eq!(gone.code, 0, "{gone:?}");
    assert!(!state(&user).join("install.json").exists());
    assert_eq!(parsed(&user.join(SETTINGS))?, the_users_settings());
    for file in [HOOKS, SERVERS, PLUGIN, CONFIG] {
        assert!(!user.join(file).exists(), "{file} is still there");
    }
    Ok(())
}

// going back with `--mode simple --agent`: every entry names the one agent again, in its place; the agents of the multi mode
// stay registered; an entry that the user edited stays and the line says so, with status 1 after the rest was written.
#[test]
fn going_back_to_the_simple_mode_rewrites_the_entries_and_leaves_what_the_user_edited() -> TestResult
{
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let installed = machine.install(&["--mode", "multi", "--yes"])?;
    assert_eq!(installed.code, 0, "{installed:?}");
    let agents = registered(&machine)?;
    let mut settings = parsed(&user.join(SETTINGS))?;
    let timeout = settings
        .pointer_mut("/hooks/SessionEnd/0/hooks/0/timeout")
        .ok_or("no hook")?;
    *timeout = json!(7);
    put_json(&user.join(SETTINGS), &settings)?;

    let out = machine.install(&["--mode", "simple", "--agent", "scribe", "--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    plain(&out);
    assert!(
        out.stdout
            .starts_with("install | mode simple | from multi | 3 platforms\n")
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line.ends_with(&format!("{LEFT}hooks.SessionEnd"))),
        "{out:?}"
    );
    assert!(out.stderr.starts_with("kioku: 1 entry was left"), "{out:?}");
    for (_, files) in &FILES[1..] {
        for file in *files {
            assert_eq!(agents_in(&user, file)?, ["scribe"], "{file}");
        }
    }
    let settings = parsed(&user.join(SETTINGS))?;
    let ends = settings
        .pointer("/hooks/SessionEnd/0/hooks/0")
        .ok_or("no hook")?;
    assert_eq!(ends.get("timeout"), Some(&json!(7)));
    assert!(ends.to_string().contains(r#""--agent","claude-code""#));
    assert_eq!(settings.pointer("/env/KIOKU_AGENT"), Some(&json!("scribe")));
    let mut wanted = agents;
    wanted.push("scribe".to_owned());
    wanted.sort();
    assert_eq!(registered(&machine)?, wanted);
    assert_eq!(recorded(&user)?.0, "simple");
    Ok(())
}
