//! `kioku admin uninstall` takes away what the installer put and only that: an entry that the user edited stays, a key that
//! the user added stays, a file or a folder that the installer made goes only when nothing of the user is in it, and
//! `--only` limits the run to some platforms. Each test starts the executable from outside, with a throwaway `HOME` and
//! programs that the test makes, which leave a mark if they are ever started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/undo.rs"]
mod undo;

use harness::TestResult;
use machine::{ALL, Machine, SETTINGS, put, text, world};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use undo::{commands, lines_with, listed, parsed, put_json};

const SECRET: &str = "sk-fake-1a2b3c4d5e6f7a8b";
const EDITED: &str = "/edited/place-for-the-test";
const LEFT: &str = "| left | edited since it was written |";

fn at(user: &Path, relative: &str) -> PathBuf {
    user.join(relative)
}

/// The settings of Claude Code as the user had them: a key of the installer with the same value that the installer writes,
/// a value that has the form of a key, a hook of their own, and an empty list of hooks that the installer also writes in.
fn the_users_settings() -> Value {
    json!({
        "model": "x",
        "env": {"KIOKU_AGENT": "bo", "API_TOKEN": SECRET},
        "hooks": {
            "Stop": [{"hooks": [{"type": "command", "command": "echo done"}]}],
            "SessionEnd": []
        }
    })
}

/// Edits one hook of the installer in the settings, adds a hook and a key of the user, and edits the value of a key of the
/// installer. Gives the event of the hook and its command.
fn edit_settings(path: &Path, exe: &str) -> Result<(String, String), Box<dyn std::error::Error>> {
    let mut now = parsed(path)?;
    *now.pointer_mut("/env/KIOKU_HOME").ok_or("no home")? = json!(EDITED);
    now.as_object_mut()
        .ok_or("no object")?
        .insert("added".to_owned(), json!("mine"));
    let hooks = now
        .get_mut("hooks")
        .and_then(Value::as_object_mut)
        .ok_or("no hooks")?;
    let event = hooks
        .iter()
        .find(|(_, list)| {
            list.as_array()
                .and_then(|items| items.last())
                .is_some_and(|item| commands(item).iter().any(|text| text.contains(exe)))
        })
        .map(|(name, _)| name.clone())
        .ok_or("no hook calls the program")?;
    let groups = hooks
        .get_mut(&event)
        .and_then(Value::as_array_mut)
        .ok_or("no groups")?;
    let newest = groups.last_mut().ok_or("empty groups")?;
    let command = commands(newest).first().cloned().ok_or("no command")?;
    let timeout = newest.pointer_mut("/hooks/0/timeout").ok_or("no timeout")?;
    *timeout = json!(timeout.as_u64().unwrap_or(0).saturating_add(7));
    groups.push(json!({"hooks": [{"type": "command", "command": "echo mine"}]}));
    put_json(path, &now)?;
    Ok((event, command))
}

/// The entries that the manifest still lists for a file, by place.
fn places(user: &Path, file: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let manifest = undo::manifest(user)?;
    let record = manifest
        .get("files")
        .and_then(Value::as_array)
        .and_then(|all| {
            all.iter()
                .find(|one| one.get("path").and_then(Value::as_str) == Some(&text(file)))
        })
        .ok_or("no record")?;
    let mut found: Vec<String> = record
        .get("entries")
        .and_then(Value::as_array)
        .ok_or("no entries")?
        .iter()
        .filter_map(|entry| entry.get("place").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    found.sort();
    Ok(found)
}

// an entry that the user edited stays and the run says so without its value and ends with 1, after it took away the rest:
// the key of the installer with another value, a hook that was changed, a server and a whole file that were changed. What the
// user added stays, and so does an empty list that the user had; the empty lists that the installer made go; a key that the user had with the very value of the installer stays; a file that only the installer made
// and nobody touched goes; a file that the user added a key to loses only the entries that are still as they were written.
#[test]
fn what_the_user_edited_or_added_stays() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let settings = at(&user, SETTINGS);
    put_json(&settings, &the_users_settings())?;
    undo::install(&machine)?;
    let exe = text(&machine.rig.installed.exe());
    let (event, command) = edit_settings(&settings, &exe)?;
    let hooks_file = at(&user, ".gemini/config/hooks.json");
    let mut hooks = parsed(&hooks_file)?;
    hooks
        .as_object_mut()
        .ok_or("no object")?
        .insert("mine".to_owned(), json!(1));
    put_json(&hooks_file, &hooks)?;
    let jsonc = at(&user, ".config/opencode/opencode.jsonc");
    let mut servers = parsed(&jsonc)?;
    servers
        .pointer_mut("/mcp/servers/kioku")
        .and_then(Value::as_object_mut)
        .ok_or("no server")?
        .insert("edited".to_owned(), json!(true));
    put_json(&jsonc, &servers)?;
    let plugin = at(&user, ".config/opencode/plugins/kioku/index.js");
    let mut code = std::fs::read_to_string(&plugin)?;
    code.push_str("// mine\n");
    put(&plugin, code.as_bytes())?;
    let config = at(&user, ".gemini/config/mcp_config.json");

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let mut said: Vec<String> = lines_with(&out, "file ")
        .into_iter()
        .filter(|line| line.contains(LEFT))
        .map(str::to_owned)
        .collect();
    said.sort_unstable();
    let mut wanted = vec![
        format!("file {} {LEFT} env.KIOKU_HOME", text(&settings)),
        format!("file {} {LEFT} hooks.{event}", text(&settings)),
        format!("file {} {LEFT} mcp.servers.kioku", text(&jsonc)),
        format!("file {} {LEFT} whole file", text(&plugin)),
    ];
    wanted.sort_unstable();
    assert_eq!(said, wanted, "{out:?}");
    assert!(
        out.stderr.starts_with("kioku: 4 entries were left"),
        "{out:?}"
    );
    for value in [EDITED, SECRET, "echo mine", command.as_str()] {
        assert!(!out.all().contains(value), "{value} was printed: {out:?}");
    }

    let now = parsed(&settings)?;
    assert_eq!(now.pointer("/env/KIOKU_HOME"), Some(&json!(EDITED)));
    assert_eq!(now.pointer("/env/KIOKU_AGENT"), Some(&json!("bo")));
    assert_eq!(now.pointer("/env/API_TOKEN"), Some(&json!(SECRET)));
    assert_eq!(now.get("added"), Some(&json!("mine")));
    assert_eq!(now.get("model"), Some(&json!("x")));
    let mut left_commands = commands(now.get("hooks").ok_or("no hooks")?);
    left_commands.sort_unstable();
    let mut kept = vec!["echo done".to_owned(), "echo mine".to_owned(), command];
    kept.sort_unstable();
    assert_eq!(left_commands, kept);
    let events: Vec<&str> = now
        .get("hooks")
        .and_then(Value::as_object)
        .ok_or("no hooks")?
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        events,
        ["Stop", "SessionEnd"],
        "an empty list of the installer stayed, or one of the user went"
    );
    assert_eq!(now.pointer("/hooks/SessionEnd"), Some(&json!([])));
    assert_eq!(parsed(&hooks_file)?, json!({"mine": 1}));
    assert!(!config.exists(), "a file that nobody touched stayed");
    assert!(std::fs::read_to_string(&plugin)?.ends_with("// mine\n"));
    assert!(
        parsed(&jsonc)?
            .pointer("/mcp/servers/kioku/edited")
            .is_some()
    );

    let mut files = vec![text(&settings), text(&jsonc), text(&plugin)];
    files.sort_unstable();
    assert_eq!(listed(&user)?, files);
    let mut in_settings = vec!["env.KIOKU_HOME".to_owned(), format!("hooks.{event}")];
    in_settings.sort_unstable();
    assert_eq!(places(&user, &settings)?, in_settings);

    let tree = world(&[&user])?;
    let again = machine.uninstall(&["--yes"])?;
    assert_eq!(again.code, 1, "{again:?}");
    assert_eq!(lines_with(&again, "file ").len(), 4, "{again:?}");
    assert_eq!(world(&[&user])?, tree, "a run that left everything wrote");
    Ok(())
}

// a file or a folder that the installer made goes when nothing of the user is in it and stays when something is: a file with a
// key that the user added keeps that key and loses the keys of the installer (and the objects that were left empty), a
// folder with a file of the user stays with it, and a folder that was there before the installer is never taken away.
#[test]
fn what_the_installer_made_goes_only_when_nothing_of_the_user_is_in_it() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    std::fs::create_dir_all(at(&user, ".claude"))?;
    undo::install(&machine)?;
    assert!(at(&user, SETTINGS).is_file());
    put(&at(&user, ".gemini/config/notes.txt"), b"mine")?;
    put(
        &at(&user, ".config/opencode/plugins/kioku/mine.js"),
        b"mine",
    )?;
    let config = at(&user, ".gemini/config/mcp_config.json");
    let mut value = parsed(&config)?;
    value
        .as_object_mut()
        .ok_or("no object")?
        .insert("extra".to_owned(), json!(1));
    put_json(&config, &value)?;

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(parsed(&config)?, json!({"extra": 1}));
    for gone in [
        SETTINGS,
        ".gemini/config/hooks.json",
        ".config/opencode/opencode.jsonc",
        ".config/opencode/plugins/kioku/index.js",
    ] {
        assert!(!at(&user, gone).exists(), "{gone} stayed");
    }
    assert!(at(&user, ".claude").is_dir());
    assert_eq!(std::fs::read_dir(at(&user, ".claude"))?.count(), 0);
    for kept in [
        ".gemini/config/notes.txt",
        ".config/opencode/plugins/kioku/mine.js",
    ] {
        assert!(at(&user, kept).is_file(), "{kept} went");
    }
    // Only the folders of the short papers go, which the installer made and nothing of the user is in.
    let gone: Vec<String> = [".gemini/config/rules", ".claude/rules"]
        .iter()
        .map(|folder| {
            format!(
                "folder {} | removed | made by the installer",
                text(&at(&user, folder))
            )
        })
        .collect();
    assert_eq!(lines_with(&out, "folder "), gone, "{out:?}");
    assert!(!undo::state(&user).join("install.json").exists());
    Ok(())
}

// `--only` takes away the platforms that it names and no other: the files of the others and their lines of the manifest stay,
// the command that Claude Code needs is shown only when Claude Code is named, an unknown name is refused, and the run that
// takes the last platform leaves no manifest.
#[test]
fn only_takes_away_the_platforms_that_it_names() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    undo::install(&machine)?;
    let before = world(&[&user])?;
    let remove = "command claude mcp remove kioku --scope user | would run";

    let dry = machine.uninstall(&["--only", "antigravity"])?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(!dry.stdout.contains("claude mcp remove"), "{dry:?}");
    assert_eq!(world(&[&user])?, before, "a preview wrote");
    let claude = machine.uninstall(&["--only", "claude-code,opencode"])?;
    assert!(
        claude.stdout.lines().any(|line| line == remove),
        "{claude:?}"
    );

    let out = machine.uninstall(&["--only", "antigravity", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!at(&user, ".gemini/config/hooks.json").exists());
    assert!(!at(&user, ".gemini").exists());
    for stays in [SETTINGS, ".config/opencode/opencode.jsonc"] {
        assert!(at(&user, stays).is_file(), "{stays} went");
    }
    let mut files = vec![
        text(&at(&user, SETTINGS)),
        text(&at(&user, ".claude/rules/kioku.md")),
        text(&at(&user, ".config/opencode/opencode.jsonc")),
        text(&at(&user, ".config/opencode/kioku-rules.md")),
        text(&at(&user, ".config/opencode/plugins/kioku/index.js")),
    ];
    files.sort_unstable();
    assert_eq!(listed(&user)?, files);
    let agents = undo::manifest(&user)?;
    assert!(agents.pointer("/agents/antigravity").is_none(), "{agents}");
    assert!(agents.pointer("/agents/opencode").is_some(), "{agents}");

    let rest = machine.uninstall(&["--only", "claude-code,opencode", "--yes"])?;
    assert_eq!(rest.code, 0, "{rest:?}");
    let ran = "command claude mcp remove kioku --scope user | ran";
    assert!(rest.stdout.lines().any(|line| line == ran), "{rest:?}");
    assert!(!undo::state(&user).join("install.json").exists());
    assert!(!at(&user, SETTINGS).exists());
    Ok(())
}
