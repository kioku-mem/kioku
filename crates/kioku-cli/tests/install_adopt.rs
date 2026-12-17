//! A Kioku that the installer did not put: hooks that somebody pasted from `kioku admin hookup`, or that another build of the
//! program wrote. `kioku admin install` knows them, adds nothing beside them and replaces them with its own only when the
//! owner says `--adopt`, with a copy of the file first; what is adopted is ours, so `uninstall` leaves nothing of Kioku and
//! everything of the user. Each test starts the executable from outside, with a throwaway `HOME` and programs that the test
//! makes, which leave a mark if they are ever started.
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
use machine::{ALL, Machine, SETTINGS, open_folders, put, text, world};
use serde_json::{Value, json};
use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use undo::{commands, lines_with, manifest, parsed, put_json, state};

const HOOKS: &str = ".gemini/config/hooks.json";
/// Where another build of the program lives: not a folder of this machine.
const FORK: &str = "/srv/forkbuild/kioku";
/// Whether a command that the installer wrote says that `bo` calls: in the variables before it or in its words.
fn says_bo(command: &str) -> bool {
    command.starts_with("KIOKU_AGENT=bo KIOKU_HOME=") || command.contains(" --agent bo --home ")
}
const STOP_OF_THE_USER: &str = "echo done";
/// A list of hooks that the user already had, empty, in the settings of Claude Code.
const EMPTY_OF_THE_USER: &str = "MyEmptyList";

fn the_users_group() -> Value {
    json!({"hooks": [{"type": "command", "command": STOP_OF_THE_USER}]})
}

/// Changes every command of a value with `change`.
fn map_commands(value: &mut Value, change: &dyn Fn(&str) -> String) {
    match value {
        Value::Object(object) => {
            for (name, inner) in object.iter_mut() {
                match (name.as_str(), &*inner) {
                    ("command", Value::String(command)) => *inner = Value::String(change(command)),
                    _ => map_commands(inner, change),
                }
            }
        }
        Value::Array(list) => {
            for inner in list {
                map_commands(inner, change);
            }
        }
        _ => {}
    }
}

/// Every hook of a value without the words after its moment, which say who calls and the house.
fn without_who(value: &mut Value) {
    match value {
        Value::Object(object) => match object.get_mut("args") {
            Some(Value::Array(words)) => words.truncate(3),
            _ => object.values_mut().for_each(without_who),
        },
        Value::Array(list) => list.iter_mut().for_each(without_who),
        _ => {}
    }
}

/// The settings of Claude Code and the hooks of Antigravity of a user who pasted the blocks that `hookup` shows for the agent
/// `bo`, without the words of who calls (a launcher sets them), and whose other tool runs a build of the program that is
/// in another folder, with the variables; with things of the user's own in both.
fn hand_made(machine: &Machine) -> Result<(Value, Value), Box<dyn Error>> {
    let rig = &machine.rig;
    let exe = text(&rig.installed.exe());
    let mut settings = rig.show("claude-code", "bo")?.block("settings")?.json()?;
    without_who(&mut settings);
    let top = settings.as_object_mut().ok_or("no object")?;
    top.insert("model".to_owned(), json!("x"));
    top.insert("env".to_owned(), json!({"API_TOKEN": "sk-fake-1a2b3c4d"}));
    let stop = settings
        .pointer_mut("/hooks/Stop")
        .and_then(Value::as_array_mut)
        .ok_or("no list of Stop")?;
    stop.insert(0, the_users_group());
    let hooks = settings
        .pointer_mut("/hooks")
        .and_then(Value::as_object_mut)
        .ok_or("no hooks")?;
    hooks.insert(EMPTY_OF_THE_USER.to_owned(), json!([]));
    let mut hooks = rig.show("antigravity", "bo")?.block("hooks")?.json()?;
    map_commands(&mut hooks, &|command| command.replacen(&exe, FORK, 1));
    let notes = json!({"PreToolUse": [{"type": "command", "command": "echo checked"}]});
    let top = hooks.as_object_mut().ok_or("no object")?;
    top.insert("notes".to_owned(), notes);
    Ok((settings, hooks))
}

/// How many commands of a value start the hooks of Kioku for a platform.
fn calls(value: &Value, platform: &str) -> usize {
    let hook = format!(" hook {platform} ");
    commands(value)
        .iter()
        .filter(|command| command.contains(&hook))
        .count()
}

/// A machine with every tool and the hand-made files in the home of the user.
fn set_up() -> Result<(Machine, Value, Value), Box<dyn Error>> {
    let machine = Machine::new(ALL)?;
    let (settings, hooks) = hand_made(&machine)?;
    put_json(&machine.user().join(SETTINGS), &settings)?;
    put_json(&machine.user().join(HOOKS), &hooks)?;
    Ok((machine, settings, hooks))
}

/// The line of the answer about a file.
fn line_of<'a>(out: &'a Out, user: &Path, file: &str) -> Option<&'a str> {
    let start = format!("file {}/{file} | ", text(user));
    lines_with(out, "file ")
        .into_iter()
        .find(|line| line.starts_with(&start))
}

// Hooks of a Kioku that the installer did not put stop the run, with or without `--yes`: the files that have them are refused
// with how many there are and never what they say, the hint names `--adopt`, and nothing is written, not even in the tools
// whose files are fine.
#[test]
fn a_kioku_that_is_not_ours_stops_the_run_and_nothing_is_written() -> TestResult {
    let (machine, settings, hooks) = set_up()?;
    let user = machine.user();
    let before = world(&[&user])?;
    for args in [&["--agent", "bo"][..], &["--agent", "bo", "--yes"][..]] {
        let out = machine.install(args)?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        let first = format!(
            "kioku: {}/{SETTINGS} has hooks of a Kioku that this installer did not put: {} found",
            text(&user),
            calls(&settings, "claude-code")
        );
        assert!(out.stderr.starts_with(&first), "{out:?}");
        let second = format!(
            "hint: also {}/{HOOKS} has hooks of a Kioku that this installer did not put: {} found",
            text(&user),
            calls(&hooks, "antigravity")
        );
        assert!(out.stderr.contains(&second), "{out:?}");
        assert!(
            out.stderr.contains("hint: run again with --adopt"),
            "{out:?}"
        );
        let said = out.all();
        assert!(
            !said.contains("forkbuild"),
            "a command of the user was printed"
        );
        assert!(!said.contains(&text(&machine.rig.installed.dir)), "{out:?}");
        assert_eq!(world(&[&user])?, before);
    }
    assert!(!state(&user).exists());
    assert!(!user.join("started").exists(), "a tool was started");
    Ok(())
}

// What only looks like a Kioku is not a Kioku that the installer did not put: a command of another program that has the words
// of a hook, a command of the program that is not a hook and a hook of a platform that is not one of ours. Neither are the entries of an earlier install of its own: a
// second install by another copy of the program, which the manifest knows, is not a foreign Kioku: it is refused for what it is
// (an install of its own that `sync` brings up to date), not for this. In every other case the installer adds its own set.
#[test]
fn what_only_looks_like_kioku_is_not_a_kioku_that_is_not_ours() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let words = json!({"hooks": [{"type": "command", "command": "echo hook claude-code stop"}]});
    let brief = json!({"hooks": [{"type": "command", "command": "kioku brief"}]});
    let other = json!({"hooks": [{"type": "command", "command": "kioku hook other-tool stop"}]});
    let hooks = json!({"Stop": [words], "SessionStart": [brief], "UserPromptSubmit": [other]});
    let before = json!({"model": "x", "hooks": hooks});
    put_json(&user.join(SETTINGS), &before)?;

    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.all().contains("adopt"), "{out:?}");
    let after = parsed(&user.join(SETTINGS))?;
    assert_eq!(
        after.pointer("/hooks/Stop/0"),
        before.pointer("/hooks/Stop/0")
    );
    for place in ["/hooks/SessionStart/0", "/hooks/UserPromptSubmit/0"] {
        assert_eq!(after.pointer(place), before.pointer(place), "{place}");
    }
    let ours = commands(&after)
        .iter()
        .filter(|command| says_bo(command))
        .count();
    // every command that starts a hook of Kioku, but the one of the user that only prints the words
    assert_eq!(ours, calls(&after, "claude-code") - 1, "{after}");

    let other = Installed::new(true)?;
    let again = ["admin", "install", "--agent", "bo", "--yes"];
    let moved = Call::new(&machine.rig.sandbox, &other.exe(), &again)
        .path(&text(&machine.bin))
        .run()?;
    assert_eq!(moved.code, 1, "{moved:?}");
    assert!(moved.stderr.contains("`kioku admin sync`"), "{moved:?}");
    assert!(!moved.all().contains("did not put"), "{moved:?}");
    Ok(())
}

/// The only folder of copies and the copy of a file in it.
fn copy_of(user: &Path, platform: &str, name: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut folders = std::fs::read_dir(state(user).join("backups"))?;
    let folder = folders.next().ok_or("no folder of copies")??.path();
    assert!(folders.next().is_none(), "more than one folder of copies");
    Ok(std::fs::read(folder.join(platform).join(name))?)
}

/// The record of a file in the manifest.
fn record_of(user: &Path, file: &str) -> Result<Value, Box<dyn Error>> {
    let path = format!("{}/{file}", text(user));
    let all = manifest(user)?;
    let found = all.get("files").and_then(Value::as_array).and_then(|list| {
        list.iter()
            .find(|one| one.get("path") == Some(&json!(path)))
    });
    Ok(found.ok_or("no record")?.clone())
}

/// Checks the plan of `--adopt`: each file says how many hooks it loses and has a copy to be made, and nothing is written.
fn plan_of_the_adoption(machine: &Machine, counts: (usize, usize)) -> TestResult {
    let user = machine.user();
    let before = world(&[&user])?;
    let plan = machine.install(&["--agent", "bo", "--adopt"])?;
    assert_eq!(plan.code, 0, "{plan:?}");
    assert!(plan.stderr.is_empty(), "{plan:?}");
    for (file, count) in [(SETTINGS, counts.0), (HOOKS, counts.1)] {
        let line = line_of(&plan, &user, file).ok_or("no line")?;
        let said = format!("| would update | adopt {count} hooks | ");
        assert!(line.contains(&said), "{line}");
        assert!(line.ends_with("| would back up"), "{line}");
    }
    assert!(
        plan.stdout
            .ends_with("nothing was changed: add --yes to do it\n")
    );
    assert!(!plan.all().contains("forkbuild"), "{plan:?}");
    assert_eq!(world(&[&user])?, before);
    Ok(())
}

/// Checks the two files after the adoption: each moment calls Kioku once and with the variables of the agent, and what the
/// user had is as it was.
fn files_after_the_adoption(
    user: &Path,
    (settings, hooks): (&Value, &Value),
    counts: (usize, usize),
) -> TestResult {
    let after = parsed(&user.join(SETTINGS))?;
    assert_eq!(calls(&after, "claude-code"), counts.0);
    let strangers = commands(&after)
        .iter()
        .filter(|command| command.contains(" hook claude-code ") && !says_bo(command))
        .count();
    assert_eq!(strangers, 0, "{after}");
    assert_eq!(after.pointer("/model"), settings.pointer("/model"));
    assert_eq!(
        after.pointer("/env/API_TOKEN"),
        settings.pointer("/env/API_TOKEN")
    );
    assert_eq!(after.pointer("/hooks/Stop/0"), Some(&the_users_group()));
    let gemini = parsed(&user.join(HOOKS))?;
    assert_eq!(gemini.pointer("/notes"), hooks.pointer("/notes"));
    let ours = gemini.get("kioku").ok_or("no key of ours")?;
    assert_eq!(calls(ours, "antigravity"), counts.1);
    assert!(
        commands(ours)
            .iter()
            .all(|c| says_bo(c) && !c.contains(FORK))
    );
    Ok(())
}

/// Checks that the manifest has each file as written more than once, with every entry ours.
fn manifest_after_the_adoption(user: &Path) -> TestResult {
    for file in [SETTINGS, HOOKS] {
        let record = record_of(user, file)?;
        assert_eq!(record.get("rewritten"), Some(&json!(true)), "{file}");
        let entries = record.get("entries").and_then(Value::as_array);
        let entries = entries.ok_or("no entries")?;
        assert!(
            entries
                .iter()
                .all(|one| one.get("pre_existing") == Some(&json!(false)))
        );
    }
    Ok(())
}

// `--adopt` without `--yes` says the plan: how many entries each file loses, and writes nothing. With `--yes` the foreign
// hooks are replaced by the ones of the installer and nothing else in the file moves: every moment calls Kioku once, with the
// variables of the agent, the things of the user are as they were, the copy of each file is byte for byte what it was, the
// manifest has the file as written more than once with every entry ours, and a second run has nothing to do.
#[test]
fn adopt_replaces_the_foreign_hooks_and_nothing_else_moves() -> TestResult {
    let (machine, settings, hooks) = set_up()?;
    let user = machine.user();
    let (was_settings, was_hooks) = (
        std::fs::read(user.join(SETTINGS))?,
        std::fs::read(user.join(HOOKS))?,
    );
    let counts = (
        calls(&settings, "claude-code"),
        calls(&hooks, "antigravity"),
    );
    plan_of_the_adoption(&machine, counts)?;

    let out = machine.install(&["--agent", "bo", "--adopt", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(!out.all().contains("forkbuild"), "{out:?}");
    files_after_the_adoption(&user, (&settings, &hooks), counts)?;
    let copy = |platform, name| copy_of(&user, platform, name);
    assert_eq!(copy("claude-code", "settings.json")?, was_settings);
    assert_eq!(copy("antigravity", "hooks.json")?, was_hooks);
    manifest_after_the_adoption(&user)?;

    let settled = world(&[&user])?;
    for args in [&["--adopt", "--yes"][..], &["--yes"][..]] {
        let mut words = vec!["--agent", "bo"];
        words.extend_from_slice(args);
        let again = machine.install(&words)?;
        assert_eq!(again.code, 0, "{again:?}");
        assert!(!again.all().contains("did not put"), "{again:?}");
        assert!(line_of(&again, &user, SETTINGS).is_some_and(|l| l.ends_with("| unchanged")));
        assert_eq!(world(&[&user])?, settled);
    }
    assert!(!user.join("started").exists(), "a tool was started");
    Ok(())
}

// After an adoption, `uninstall` goes entry by entry and does not bring the file back from its copy (the copy has a Kioku):
// nothing of Kioku is left in any file, the group of the session that was in the pasted block included, and everything of
// the user is.
#[test]
fn uninstall_after_an_adoption_leaves_the_users_and_no_kioku() -> TestResult {
    let (machine, settings, hooks) = set_up()?;
    let user = machine.user();
    let out = machine.install(&["--agent", "bo", "--adopt", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");

    let gone = machine.uninstall(&["--yes"])?;
    assert_eq!(gone.code, 0, "{gone:?}");
    assert!(gone.stderr.is_empty(), "{gone:?}");
    assert!(
        lines_with(&gone, "file ")
            .iter()
            .all(|line| !line.contains("| left |")),
        "{gone:?}"
    );
    assert!(!state(&user).join("install.json").exists());
    let content = std::fs::read_to_string(user.join(SETTINGS))?;
    assert!(!content.to_lowercase().contains("kioku"), "{content}");
    let after = parsed(&user.join(SETTINGS))?;
    assert_eq!(after.pointer("/model"), settings.pointer("/model"));
    assert_eq!(after.pointer("/env"), settings.pointer("/env"));
    assert_eq!(commands(&after), vec![STOP_OF_THE_USER.to_owned()]);
    // no list or object is left empty where there was only a Kioku, and the list that the user had empty stays
    let kept = json!({"Stop": [the_users_group()], EMPTY_OF_THE_USER: []});
    assert_eq!(after.pointer("/hooks"), Some(&kept), "{after}");
    let gemini = std::fs::read_to_string(user.join(HOOKS))?;
    assert!(!gemini.to_lowercase().contains("kioku"), "{gemini}");
    assert_eq!(parsed(&user.join(HOOKS))?, json!({"notes": hooks["notes"]}));
    assert!(!user.join("started").exists(), "a tool was started");
    Ok(())
}

// A run that stops after it wrote the adopted files puts every file back to its bytes, with the foreign hooks in it, takes
// away the copies and the state, writes no manifest and ends with 1 and the cause.
#[test]
fn an_adoption_that_stops_puts_everything_back() -> TestResult {
    let (machine, ..) = set_up()?;
    let user = machine.user();
    let blocked = user.join(".gemini/config");
    std::fs::create_dir_all(blocked.join("rules"))?;
    put(&blocked.join("mcp_config.json"), b"{}\n")?;
    std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o555))?;
    let before = world(&[&user])?;

    let out = machine.install(&["--agent", "bo", "--adopt", "--yes"])?;
    let after = world(&[&user]);
    open_folders(&user)?;
    assert_eq!(after?, before, "{out:?}");
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let cause = format!(
        "kioku: {}/.gemini/config/hooks.json could not be written",
        text(&user)
    );
    assert!(out.stderr.starts_with(&cause), "{out:?}");
    assert!(
        out.stderr
            .contains("hint: everything that this run wrote was put back"),
        "{out:?}"
    );
    assert!(!state(&user).exists());
    Ok(())
}
