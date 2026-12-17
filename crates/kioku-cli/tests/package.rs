//! `kioku admin install --package <folder>` puts, besides the files of Kioku, the files and the settings that the list of a
//! package says, in one run that is all or nothing, and `kioku admin uninstall` takes them away by the same rules. Each test
//! starts the executable from outside, with a throwaway `HOME`, the made-up package of `tests/fixtures/package` and programs
//! that the test makes, which leave a mark if they are ever started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/package.rs"]
mod package;
#[path = "support/undo.rs"]
mod undo;

use harness::TestResult;
use machine::{ALL, Machine, SETTINGS, put, text, world};
use package::{LIST, MARK, NAME, claude, fixture, gemini, install, opencode, placed, source};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use undo::{listed, manifest, parsed, plain, put_json, state, without_state};

const HOOKS: &str = ".gemini/config/hooks.json";
const NOT_OURS: &str = "exists and is not from this installer";

/// The files of the backups of a home.
fn backups(user: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut found = Vec::new();
    machine::tree(&state(user).join("backups"), &mut found)?;
    Ok(found
        .into_iter()
        .filter(|line| line.contains(" file "))
        .collect())
}

/// The command of the first hook of the group that a value of settings has at `place`.
fn command_at<'a>(settings: &'a Value, place: &str) -> Option<&'a str> {
    settings.pointer(place).and_then(Value::as_str)
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").ok();
            hex
        })
}

// P4. The settings of a package go into the file of settings that the installer already writes for the tool, beside its own
// entries and in the same write: one copy of the file, one record of it, the hooks of Kioku and of the user kept, and the group
// of the package written whole, with a field that the installer does not know.
#[test]
fn the_settings_of_a_package_go_with_the_ones_of_kioku_in_one_write() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let path = user.join(SETTINGS);
    let mine = json!({"matcher": "Edit", "hooks": [{"type": "command", "command": "echo mine"}]});
    put_json(
        &path,
        &json!({"model": "x", "hooks": {"PreToolUse": [mine.clone()]}}),
    )?;

    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let settings = parsed(&path)?;
    let groups = settings
        .pointer("/hooks/PreToolUse")
        .and_then(Value::as_array)
        .ok_or("no groups")?;
    let gate = format!("{}/review-kit/gate.sh", text(&claude(&user)));
    let theirs = json!({"matcher": "Bash", "hooks": [{"type": "command", "command": gate, "timeout": 10, "onFailure": "block"}]});
    assert_eq!(groups.first(), Some(&mine));
    assert_eq!(groups.last(), Some(&theirs));
    let all = settings.to_string();
    assert!(all.contains(r#""args":["hook","claude-code","#), "{all}");

    let manifest = manifest(&user)?;
    let records = (manifest.get("files").and_then(Value::as_array))
        .ok_or("no files")?
        .iter()
        .filter(|record| record.get("path") == Some(&json!(text(&path))))
        .count();
    assert_eq!(records, 1, "{manifest}");
    assert_eq!(backups(&user)?.len(), 1, "{:?}", backups(&user)?);
    Ok(())
}

// P1. Without `--yes` the run shows each file of the package, with where it comes from, and each entry of its settings, and
// writes nothing. With `--yes`, a file of the package that is refused stops the whole run: nothing is written, not even the
// files of Kioku.
#[test]
fn the_preview_shows_the_package_and_a_refusal_in_it_writes_nothing() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let before = world(&[&user])?;
    let out = install(&machine, &fixture(), &[])?;
    assert_eq!(out.code, 0, "{out:?}");
    plain(&out);
    assert!(
        out.stdout
            .ends_with("nothing was changed: add --yes to do it\n"),
        "{out:?}"
    );
    for file in placed(&user) {
        let path = text(&file.path);
        let lines = format!(
            "file {path} | would create\n  package {NAME} | from {}\n",
            file.source
        );
        assert!(out.stdout.contains(&lines), "{lines}{out:?}");
    }
    let entries = [
        format!("  package {NAME} | item hooks.PreToolUse | {{\"matcher\":\"Bash\","),
        format!(
            "  package {NAME} | key review-kit | {{\"PreToolUse\":[{{\"matcher\":\"run_command\","
        ),
        format!(
            "  package {NAME} | item permissions | {{\"action\":\"shell\",\"resource\":\"rm *\",\"effect\":\"ask\"}}"
        ),
    ];
    for entry in entries {
        assert!(out.stdout.contains(&entry), "{entry}{out:?}");
    }
    assert_eq!(world(&[&user])?, before);

    let theirs = opencode(&user).join("skills/lint/SKILL.md");
    put(&theirs, b"a skill of the user\n")?;
    let before = world(&[&user])?;
    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let cause = format!("kioku: {} {NOT_OURS}", text(&theirs));
    assert!(out.stderr.starts_with(&cause), "{out:?}");
    assert_eq!(world(&[&user])?, before);
    assert!(!state(&user).exists());
    Ok(())
}

// P3. Each file goes, byte for byte, to each tool that the list names for it and to no other, at its place in the folder of the
// settings of the tool: text or not, with the mark of the settings left as it is, and in mode 755 when the list says that it is
// a program to run (the file in the package is not), in 644 when not.
#[test]
fn each_file_goes_byte_for_byte_with_its_mode_to_its_tools() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for file in placed(&user) {
        assert_eq!(
            std::fs::read(&file.path)?,
            source(file.source)?,
            "{}",
            text(&file.path)
        );
        let mode = std::fs::metadata(&file.path)?.permissions().mode() & 0o7777;
        assert_eq!(mode, file.mode, "{}", text(&file.path));
    }
    assert!(
        source("skills/lint/SKILL.md")?
            .windows(MARK.len())
            .any(|part| part == MARK.as_bytes())
    );
    assert!(std::str::from_utf8(&source("assets/logo.png")?).is_err());
    for missing in [
        opencode(&user).join("review-kit"),
        gemini(&user).join("review-kit/logo.png"),
    ] {
        assert!(!missing.exists(), "{}", text(&missing));
    }
    Ok(())
}

// P5. In the texts of the settings, the mark becomes the folder of the settings of each tool, wherever that folder is, so a hook
// names the script that the package put there; nothing else is changed.
#[test]
fn the_mark_becomes_the_folder_of_each_tool() -> TestResult {
    let machine = Machine::new(&["claude", "agy"])?;
    let user = machine.user();
    let elsewhere = user.join("tools").join("claude");
    let given = text(&elsewhere);
    let out = install(&machine, &fixture(), &["--claude-dir", &given, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let settings = parsed(&elsewhere.join("settings.json"))?;
    let groups = settings
        .pointer("/hooks/PreToolUse")
        .and_then(Value::as_array)
        .ok_or("no groups")?;
    let last = groups.last().ok_or("no group")?;
    let gate = format!("{given}/review-kit/gate.sh");
    assert_eq!(command_at(last, "/hooks/0/command"), Some(gate.as_str()));
    assert!(Path::new(&gate).is_file());
    let hooks = parsed(&user.join(HOOKS))?;
    let gate = format!("{}/review-kit/gate.sh", text(&gemini(&user)));
    let place = "/review-kit/PreToolUse/0/hooks/0/command";
    assert_eq!(command_at(&hooks, place), Some(gate.as_str()));
    for value in [settings, hooks] {
        assert!(!value.to_string().contains(MARK), "{value}");
    }
    Ok(())
}

// P6. What the package has for a tool that the run does not take is not written, and the preview says so in one line for
// each such tool.
#[test]
fn what_is_for_a_tool_that_the_run_does_not_take_is_not_written() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let out = install(&machine, &fixture(), &["--only", "claude-code"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for (tool, files) in [("antigravity", 3), ("opencode", 2)] {
        let line = format!(
            "note: the package {NAME} has {files} files and 1 settings for {tool}, which this run does not take, so they are not written"
        );
        assert!(
            out.stdout.lines().any(|said| said == line),
            "{line}\n{out:?}"
        );
    }
    let out = install(&machine, &fixture(), &["--only", "claude-code", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(claude(&user).join("skills/review/SKILL.md").is_file());
    assert!(!user.join(".gemini").exists());
    assert!(!opencode(&user).exists());
    Ok(())
}

// P7. A file that is there as the package has it is left as it is and is not recorded, so `uninstall` leaves it; a key of the
// settings that is there with another value refuses the run.
#[test]
fn what_is_there_already_is_left_or_refuses() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let same = claude(&user).join("skills/review/SKILL.md");
    put(&same, &source("skills/review/SKILL.md")?)?;
    let out = install(&machine, &fixture(), &[])?;
    let line = format!("file {} | unchanged\n", text(&same));
    assert!(out.stdout.contains(&line), "{out:?}");
    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!listed(&user)?.contains(&text(&same)));
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(std::fs::read(&same)?, source("skills/review/SKILL.md")?);

    machine.reset(&["agy"])?;
    let hooks = user.join(HOOKS);
    put_json(&hooks, &json!({"review-kit": {"Stop": []}}))?;
    let before = world(&[&user])?;
    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let cause = format!("kioku: {} `review-kit` {NOT_OURS}", text(&hooks));
    assert!(out.stderr.starts_with(&cause), "{out:?}");
    assert_eq!(world(&[&user])?, before);
    Ok(())
}

// P8. The manifest says which package was put (its name and the SHA-256 of its list) and records each file and entry of it
// without a value; another list of the package is refused; `uninstall` takes it all away and leaves the file that the owner
// changed.
#[test]
fn the_manifest_records_the_package_and_uninstall_takes_it_away() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let out = install(&machine, &fixture(), &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let manifest = manifest(&user)?;
    let list = std::fs::read(fixture().join(LIST))?;
    let wanted = json!({"name": NAME, "sha256": sha(&list)});
    assert_eq!(manifest.get("package"), Some(&wanted));
    let all = manifest.to_string();
    for value in ["onFailure", "rm *", "run_command", "\"matcher\""] {
        assert!(!all.contains(value), "{value} in {all}");
    }
    let files = listed(&user)?;
    for file in placed(&user) {
        assert!(files.contains(&text(&file.path)), "{}", text(&file.path));
    }

    let other = package::copy(&machine)?;
    package::change(&other, |list| {
        if let Some(files) = list.get_mut("files").and_then(Value::as_array_mut) {
            files.pop();
        }
    })?;
    let out = install(&machine, &other, &[])?;
    assert_eq!(out.code, 1, "{out:?}");
    let cause = format!("kioku: the package {NAME} is installed already, from another list");
    assert!(out.stderr.starts_with(&cause), "{out:?}");
    let folder = text(&fixture());
    let out = machine.install(&["--mode", "multi", "--package", &folder])?;
    assert_eq!(out.code, 1, "{out:?}");
    let cause = "kioku: a change of mode does not put a package";
    assert!(out.stderr.starts_with(cause), "{out:?}");

    let edited = claude(&user).join("skills/review/SKILL.md");
    put(&edited, b"the owner wrote this\n")?;
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let left = format!("file {} | left", text(&edited));
    assert!(out.stdout.contains(&left), "{out:?}");
    let rest = without_state(world(&[&user])?, &user);
    let kept: Vec<String> = [".claude", ".claude/skills", ".claude/skills/review"]
        .iter()
        .map(|dir| format!("{} dir 40755", text(&user.join(dir))))
        .chain([format!(
            "{} file 100644 {:?}",
            text(&edited),
            b"the owner wrote this\n".to_vec()
        )])
        .collect();
    assert_eq!(rest, kept);
    Ok(())
}
