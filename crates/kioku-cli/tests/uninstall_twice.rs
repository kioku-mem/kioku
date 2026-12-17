//! `kioku admin uninstall` after the installer ran twice: what the first run put is still the installer's, and what the user
//! changed between the two runs stays. Each test starts the executable from outside, with a throwaway `HOME` and programs
//! that the test makes, which leave a mark if they are ever started.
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
use machine::{ALL, Machine, SETTINGS};
use serde_json::{Value, json};
use std::path::Path;
use undo::{lines_with, parsed, put_json, state};

const HOOKS: &str = ".gemini/config/hooks.json";
const SERVERS: &str = ".gemini/config/mcp_config.json";

/// The settings of Claude Code as a user had them before the installer: nothing of Kioku in them.
fn the_users_settings() -> Value {
    json!({
        "model": "x",
        "env": {"API_TOKEN": "sk-fake-1a2b3c4d5e6f7a8b"},
        "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "echo done"}]}]}
    })
}

/// What the user does between the two runs: takes a key of the installer out of the settings (a file that was there before,
/// or one that the installer made) and puts a key of their own in it, takes a key of the installer out of the servers of
/// another tool (a file that the installer made), and puts a key of their own in a third file that the installer made.
fn between_the_runs(user: &Path) -> TestResult {
    let mut settings = parsed(&user.join(SETTINGS))?;
    settings
        .get_mut("env")
        .and_then(Value::as_object_mut)
        .ok_or("no env")?
        .shift_remove("KIOKU_HOME");
    settings
        .as_object_mut()
        .ok_or("no object")?
        .insert("between".to_owned(), json!("mine"));
    put_json(&user.join(SETTINGS), &settings)?;
    let mut servers = parsed(&user.join(SERVERS))?;
    servers
        .get_mut("mcpServers")
        .and_then(Value::as_object_mut)
        .ok_or("no servers")?
        .shift_remove("kioku");
    put_json(&user.join(SERVERS), &servers)?;
    let mut hooks = parsed(&user.join(HOOKS))?;
    hooks
        .as_object_mut()
        .ok_or("no object")?
        .insert("mine".to_owned(), json!({"a": 1}));
    put_json(&user.join(HOOKS), &hooks)
}

/// The files and the folders under the home of the user, by their path from it, without the folder of the state.
fn found(
    root: &Path,
    dir: &Path,
    (files, folders): (&mut Vec<String>, &mut Vec<String>),
) -> TestResult {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let relative = path.strip_prefix(root)?.display().to_string();
        if path == state(root) {
            continue;
        }
        if path.is_dir() {
            folders.push(relative);
            found(root, &path, (files, folders))?;
        } else {
            files.push(relative);
        }
    }
    Ok(())
}

// after two runs of `install --yes`, with the user taking a key of the installer out of a file that was there and out of a
// file that the installer made, and adding a key of their own to the settings and to another file that the installer made,
// `uninstall --yes` leaves nothing of the installer in any file, leaves the values of the user, takes away the file that the
// installer made and that holds nothing of the user (and the folders that only it needed), keeps the two that hold a key of the
// user, and exits 0 without a manifest; over a home that had the settings of the user and over one that had nothing.
#[test]
fn what_the_first_run_wrote_is_still_the_installers_after_a_second() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    for populated in [false, true] {
        machine.reset(ALL)?;
        if populated {
            put_json(&user.join(SETTINGS), &the_users_settings())?;
        }
        undo::install(&machine)?;
        between_the_runs(&user)?;
        let again = machine.install(&["--agent", "bo", "--yes"])?;
        assert_eq!(again.code, 0, "populated {populated}: {again:?}");
        assert!(
            !again.stdout.contains("nothing needed writing"),
            "{again:?}"
        );

        let out = machine.uninstall(&["--yes"])?;
        assert_eq!(out.code, 0, "populated {populated}: {out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        assert!(
            lines_with(&out, "file ")
                .iter()
                .all(|line| !line.contains("| left |")),
            "{out:?}"
        );
        assert!(!state(&user).join("install.json").exists());
        assert!(!user.join("started").exists(), "a tool was started");

        let (mut files, mut folders) = (Vec::new(), Vec::new());
        found(&user, &user, (&mut files, &mut folders))?;
        let mut wanted = vec![HOOKS.to_owned(), SETTINGS.to_owned()];
        let mut places = vec![".claude", ".config", ".gemini", ".gemini/config"];
        wanted.sort_unstable();
        files.sort_unstable();
        folders.sort_unstable();
        places.sort_unstable();
        assert_eq!(files, wanted, "populated {populated}");
        assert_eq!(folders, places, "populated {populated}");
        for file in &files {
            let content = std::fs::read_to_string(user.join(file))?;
            assert!(
                !content.to_lowercase().contains("kioku"),
                "populated {populated}: {file} still holds what the installer wrote: {content}"
            );
        }
        assert_eq!(parsed(&user.join(HOOKS))?, json!({"mine": {"a": 1}}));
        let mut settings = if populated {
            the_users_settings()
        } else {
            json!({})
        };
        settings["between"] = json!("mine");
        assert_eq!(
            parsed(&user.join(SETTINGS))?,
            settings,
            "populated {populated}"
        );
    }
    Ok(())
}
