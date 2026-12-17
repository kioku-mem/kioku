//! `kioku admin sync` brings what the installer wrote up to date when the program moved: an entry that points at the old
//! program is written again in its place, what the user edited stays, what is missing comes back, a tool that was not
//! installed is not added, a run that stops puts everything back, and `uninstall` after it still leaves the machine clean.
//! Each test starts the executable from outside, with a throwaway `HOME` and programs that the test makes, which leave a
//! mark if they are ever started.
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
use machine::{ALL, Machine, SETTINGS, open_folders, stub, text, world};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use undo::{commands, lines_with, manifest, parsed, plain, put_json, state};

const HOOKS: &str = ".gemini/config/hooks.json";
const SERVERS: &str = ".gemini/config/mcp_config.json";
const PLUGIN: &str = ".config/opencode/plugins/kioku/index.js";
const CONFIG: &str = ".config/opencode/opencode.jsonc";
const FILES: [&str; 8] = [
    SETTINGS,
    ".claude/rules/kioku.md",
    HOOKS,
    SERVERS,
    ".gemini/config/rules/kioku.md",
    PLUGIN,
    ".config/opencode/kioku-rules.md",
    CONFIG,
];
const LEFT: &str = "| left | edited since it was written | ";
const BY_HAND: &str = "someone-else";

/// A run of `kioku admin sync` by the copy of the program in `program`.
fn sync(machine: &Machine, program: &Installed, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut words = vec!["admin", "sync"];
    words.extend_from_slice(args);
    Call::new(&machine.rig.sandbox, &program.exe(), &words)
        .path(&text(&machine.bin))
        .run()
}

/// The settings of Claude Code as a user had them before the installer: nothing of Kioku in them.
fn the_users_settings() -> Value {
    json!({
        "model": "x",
        "env": {"API_TOKEN": "sk-fake-1a2b3c4d5e6f7a8b"},
        "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "echo done"}]}]}
    })
}

/// The value at a place of a value of JSON, like `/env/KIOKU_HOME`.
fn at<'a>(value: &'a Value, place: &str) -> Result<&'a Value, Box<dyn Error>> {
    value
        .pointer(place)
        .ok_or_else(|| format!("nothing at {place}").into())
}

/// Puts a value at a place that is there.
fn set(value: &mut Value, place: &str, new: Value) -> TestResult {
    *value.pointer_mut(place).ok_or("no such place")? = new;
    Ok(())
}

/// Takes a key out of the object at a place.
fn take(value: &mut Value, place: &str, name: &str) -> TestResult {
    let object = value
        .pointer_mut(place)
        .and_then(Value::as_object_mut)
        .ok_or("no such object")?;
    object.shift_remove(name);
    Ok(())
}

/// The lines of the answer that are about a file.
fn verbs(out: &Out) -> Vec<&str> {
    lines_with(out, "file ")
}

/// How many folders of copies a home has.
fn copies(user: &Path) -> Result<usize, Box<dyn Error>> {
    Ok(std::fs::read_dir(state(user).join("backups"))?.count())
}

/// Whether a file is a short paper: it names the tools of the server and no program, so a moved program does not change it.
fn is_paper(file: &str) -> bool {
    file.ends_with("kioku.md") || file.ends_with("kioku-rules.md")
}

/// Checks that no file of the installer points at the old program and that each one that holds a program points at the new one.
fn points_at(user: &Path, (old, new): (&str, &str)) -> TestResult {
    for file in FILES {
        let content = std::fs::read_to_string(user.join(file))?;
        assert!(!content.contains(old), "{file} points at the old program");
        assert!(
            is_paper(file) || content.contains(new),
            "{file} does not point at the new one"
        );
    }
    Ok(())
}

// `sync` without an install says so and names `install`; after an install, a program that moved is written again in every
// place that pointed at the old one, without a second entry and with a copy of each file first; without `--yes` nothing is
// written; and a second run finds everything up to date: every file `unchanged`, no copy, no change of the manifest, status 0.
#[test]
fn a_moved_program_is_written_in_place_and_a_second_run_has_nothing_to_do() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let refused = sync(&machine, &machine.rig.installed, &["--yes"])?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(refused.stdout.is_empty(), "{refused:?}");
    assert!(refused.stderr.starts_with("kioku: "), "{refused:?}");
    assert!(
        refused.stderr.contains("kioku admin install"),
        "{refused:?}"
    );
    assert!(!state(&user).exists());

    put_json(&user.join(SETTINGS), &the_users_settings())?;
    undo::install(&machine)?;
    let old_dir = text(&machine.rig.installed.dir);
    let other = Installed::new(true)?;
    let new_dir = text(&other.dir);
    let groups = commands(&parsed(&user.join(SETTINGS))?).len();
    let before = world(&[&user])?;

    let preview = sync(&machine, &other, &[])?;
    assert_eq!(preview.code, 0, "{preview:?}");
    plain(&preview);
    assert!(
        preview
            .stdout
            .ends_with("nothing was changed: add --yes to do it\n")
    );
    assert_eq!(verbs(&preview).len(), FILES.len(), "{preview:?}");
    assert!(verbs(&preview).iter().all(|line| {
        let paper = FILES
            .iter()
            .any(|file| is_paper(file) && line.contains(file));
        line.contains(if paper {
            "| unchanged"
        } else {
            "| would update | "
        })
    }));
    assert_eq!(world(&[&user])?, before);

    let out = sync(&machine, &other, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    plain(&out);
    assert_eq!(verbs(&out).len(), FILES.len(), "{out:?}");
    let wrote = |line: &&str| {
        if FILES
            .iter()
            .any(|file| is_paper(file) && line.contains(file))
        {
            line.ends_with("| unchanged")
        } else {
            line.contains("| wrote | ") && line.contains(" | backup ")
        }
    };
    assert!(verbs(&out).iter().all(wrote), "{out:?}");
    assert_eq!(lines_with(&out, "command ").len(), 1, "{out:?}");
    points_at(&user, (&old_dir, &new_dir))?;
    assert_eq!(commands(&parsed(&user.join(SETTINGS))?).len(), groups);
    assert_eq!(copies(&user)?, 2);
    let after = manifest(&user)?;
    assert_eq!(at(&after, "/executable")?, &json!(text(&other.exe())));
    let records = at(&after, "/files")?.as_array().ok_or("no files")?;
    assert!(records.iter().all(|record| {
        let path = record.get("path").and_then(Value::as_str).unwrap_or("");
        is_paper(path) || record.get("rewritten") == Some(&json!(true))
    }));

    nothing_to_do(&machine, &other)
}

/// Checks that another run has everything up to date: every file `unchanged`, status 0, and no change on disk.
fn nothing_to_do(machine: &Machine, program: &Installed) -> TestResult {
    let user = machine.user();
    let settled = world(&[&user])?;
    let again = sync(machine, program, &["--yes"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stderr.is_empty(), "{again:?}");
    assert_eq!(verbs(&again).len(), FILES.len(), "{again:?}");
    assert!(
        verbs(&again)
            .iter()
            .all(|line| line.ends_with("| unchanged"))
    );
    assert!(lines_with(&again, "command ").is_empty(), "{again:?}");
    assert_eq!(world(&[&user])?, settled);
    assert!(!user.join("started").exists(), "a tool was started");
    Ok(())
}

/// What the user does with their hands between the install and the sync: edits a hook and a key and the plugin, and takes out
/// a list of hooks, a key and a whole file.
fn by_hand(user: &Path) -> TestResult {
    let mut settings = parsed(&user.join(SETTINGS))?;
    set(
        &mut settings,
        "/hooks/SessionEnd/0/hooks/0/timeout",
        json!(7),
    )?;
    take(&mut settings, "/hooks", "UserPromptSubmit")?;
    set(&mut settings, "/env/KIOKU_AGENT", json!(BY_HAND))?;
    take(&mut settings, "/env", "KIOKU_HOME")?;
    put_json(&user.join(SETTINGS), &settings)?;
    let mut plugin = std::fs::read_to_string(user.join(PLUGIN))?;
    plugin.push_str("// ");
    plugin.push_str(BY_HAND);
    plugin.push('\n');
    std::fs::write(user.join(PLUGIN), plugin)?;
    std::fs::remove_file(user.join(SERVERS))?;
    Ok(())
}

/// Checks the settings after the sync of `by_hand`: what the user edited is as they left it, what they took out is back with
/// the new program, and the rest of their file is untouched.
fn settings_after_the_sync(user: &Path, house: &str, (old, new): (&str, &str)) -> TestResult {
    let settings = parsed(&user.join(SETTINGS))?;
    let ends = at(&settings, "/hooks/SessionEnd")?
        .as_array()
        .ok_or("no list")?;
    assert_eq!(ends.len(), 1, "{settings}");
    assert_eq!(
        at(&settings, "/hooks/SessionEnd/0/hooks/0/timeout")?,
        &json!(7)
    );
    let command = at(&settings, "/hooks/SessionEnd/0/hooks/0/command")?;
    assert!(command.as_str().is_some_and(|text| text.contains(old)));
    assert_eq!(at(&settings, "/env/KIOKU_AGENT")?, &json!(BY_HAND));
    assert_eq!(at(&settings, "/env/KIOKU_HOME")?, &json!(house));
    let prompts = at(&settings, "/hooks/UserPromptSubmit")?
        .as_array()
        .ok_or("no list")?;
    assert_eq!(prompts.len(), 1, "{settings}");
    for place in [
        "/hooks/UserPromptSubmit/0",
        "/hooks/SessionStart/0",
        "/hooks/SessionStart/1",
    ] {
        assert!(at(&settings, place)?.to_string().contains(new), "{place}");
    }
    let users = the_users_settings();
    for place in ["/hooks/Stop/0", "/model", "/env/API_TOKEN"] {
        assert_eq!(at(&settings, place)?, at(&users, place)?, "{place}");
    }
    Ok(())
}

// an entry that the user edited (a hook, a key, a whole file) stays as it is, its line says `left | edited since it was
// written` and the run ends with 1 after it wrote the rest; what the user took out (a list of hooks, a key, a whole file)
// is written again; no value of the user is printed; and the entries that stay are still in the manifest, so a second run
// says them again and writes nothing.
#[test]
fn what_the_user_edited_stays_and_what_is_missing_comes_back() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    put_json(&user.join(SETTINGS), &the_users_settings())?;
    undo::install(&machine)?;
    by_hand(&user)?;
    let old_dir = text(&machine.rig.installed.dir);
    let other = Installed::new(true)?;
    let new_dir = text(&other.dir);
    let plugin = std::fs::read(user.join(PLUGIN))?;

    let out = sync(&machine, &other, &["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    plain(&out);
    let counted = "kioku: 3 entries were left because they were edited since they were written";
    assert!(out.stderr.starts_with(counted), "{out:?}");
    for place in ["hooks.SessionEnd", "env.KIOKU_AGENT", "whole file"] {
        let wanted = format!("{LEFT}{place}");
        let said = out.stdout.lines().any(|line| line.ends_with(&wanted));
        assert!(said, "{place}: {out:?}");
    }
    assert!(
        !out.all().contains(BY_HAND),
        "a value of the user was printed"
    );
    let made = format!("file {}/{SERVERS} | created | ", text(&user));
    assert!(
        out.stdout.lines().any(|line| line.starts_with(&made)),
        "{out:?}"
    );
    settings_after_the_sync(&user, &machine.house(), (&old_dir, &new_dir))?;
    assert_eq!(std::fs::read(user.join(PLUGIN))?, plugin);
    let servers = parsed(&user.join(SERVERS))?;
    let command = at(&servers, "/mcpServers/kioku/command")?;
    assert!(
        command
            .as_str()
            .is_some_and(|text| text.starts_with(&new_dir))
    );

    let settled = world(&[&user])?;
    let again = sync(&machine, &other, &["--yes"])?;
    assert_eq!(again.code, 1, "{again:?}");
    let left = lines_with(&again, "file ")
        .iter()
        .filter(|line| line.contains(LEFT))
        .count();
    assert_eq!(left, 3, "{again:?}");
    assert!(
        verbs(&again)
            .iter()
            .all(|line| line.contains(LEFT) || line.ends_with("| unchanged"))
    );
    assert_eq!(world(&[&user])?, settled);
    Ok(())
}

// a tool that is on the machine and was not installed is named in a line that says the command of `install`, and nothing of
// it is written; a platform that `--only` names and that is not installed is refused with the same command; and a run that
// leaves an installed platform out is refused when the program moved, because the manifest has one program for all.
#[test]
fn a_tool_that_was_not_installed_is_named_and_not_added() -> TestResult {
    let machine = Machine::new(&["claude", "agy"])?;
    let user = machine.user();
    undo::install(&machine)?;
    stub(&machine.bin.join("opencode"))?;
    let before = world(&[&user])?;

    let out = sync(&machine, &machine.rig.installed, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let note = "note: opencode found, not installed; run kioku admin install --only opencode";
    assert!(out.stdout.lines().any(|line| line == note), "{out:?}");
    assert!(
        verbs(&out).iter().all(|line| line.ends_with("| unchanged")),
        "{out:?}"
    );
    assert!(!user.join(".config/opencode").exists());
    assert_eq!(world(&[&user])?, before);

    let same = &machine.rig.installed;
    let named = sync(&machine, same, &["--only", "opencode", "--yes"])?;
    assert_eq!(named.code, 1, "{named:?}");
    let command = "kioku admin install --only opencode";
    assert!(named.stderr.contains(command), "{named:?}");
    let other = Installed::new(true)?;
    let part = sync(&machine, &other, &["--only", "claude-code", "--yes"])?;
    assert_eq!(part.code, 1, "{part:?}");
    assert!(
        part.stderr.contains("run the command without --only"),
        "{part:?}"
    );
    assert_eq!(world(&[&user])?, before);
    Ok(())
}

// a run that stops after it wrote some files puts every file back to its bytes, takes away the copies it made, leaves the
// manifest as it was and ends with 1 and the cause.
#[test]
fn a_run_that_stops_puts_everything_back() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    put_json(&user.join(SETTINGS), &the_users_settings())?;
    undo::install(&machine)?;
    let other = Installed::new(true)?;
    std::fs::set_permissions(
        user.join(".config/opencode"),
        std::fs::Permissions::from_mode(0o555),
    )?;
    let mut before = world(&[&user])?;
    before.sort_unstable();

    let out = sync(&machine, &other, &["--yes"])?;
    let after = world(&[&user]);
    open_folders(&user)?;
    let mut after = after?;
    after.sort_unstable();
    assert_eq!(after, before, "{out:?}");
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    // The papers name no program, so the run does not write them; the configuration of OpenCode is the first file of that folder
    // that it writes.
    let config = ".config/opencode/opencode.jsonc";
    let cause = format!("kioku: {}/{config} could not be written", text(&user));
    assert!(out.stderr.starts_with(&cause), "{out:?}");
    let hint = "hint: everything that this run changed was put back";
    assert!(out.stderr.contains(hint), "{out:?}");
    Ok(())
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

/// How many entries the manifest holds for the settings of Claude Code.
fn entries_of_settings(manifest: &Value) -> Option<usize> {
    let record = manifest.get("files")?.as_array()?.iter().find(|record| {
        let path = record.get("path").and_then(Value::as_str);
        path.is_some_and(|path| path.ends_with(SETTINGS))
    })?;
    Some(record.get("entries")?.as_array()?.len())
}

// settings that already held things of the user, an install, a hand that takes out a key, a sync that moves the program and
// brings the key back, and an uninstall: the manifest keeps one entry for each thing, the uninstall leaves nothing of the
// installer in any file, leaves everything of the user and ends with 0 and no manifest.
#[test]
fn uninstall_after_a_sync_leaves_the_users_and_nothing_else() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    put_json(&user.join(SETTINGS), &the_users_settings())?;
    undo::install(&machine)?;
    let mut settings = parsed(&user.join(SETTINGS))?;
    take(&mut settings, "/env", "KIOKU_HOME")?;
    settings
        .as_object_mut()
        .ok_or("no object")?
        .insert("between".to_owned(), json!("kept"));
    put_json(&user.join(SETTINGS), &settings)?;
    let wrote = entries_of_settings(&manifest(&user)?);

    let other = Installed::new(true)?;
    let synced = sync(&machine, &other, &["--yes"])?;
    assert_eq!(synced.code, 0, "{synced:?}");
    assert_eq!(entries_of_settings(&manifest(&user)?), wrote);

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(
        lines_with(&out, "file ")
            .iter()
            .all(|line| !line.contains("| left |")),
        "{out:?}"
    );
    assert!(!state(&user).join("install.json").exists());
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    found(&user, &user, (&mut files, &mut folders))?;
    files.sort_unstable();
    folders.sort_unstable();
    assert_eq!(files, vec![SETTINGS.to_owned()]);
    assert_eq!(folders, vec![".claude".to_owned(), ".config".to_owned()]);
    let content = std::fs::read_to_string(user.join(SETTINGS))?;
    assert!(!content.to_lowercase().contains("kioku"), "{content}");
    let mut wanted = the_users_settings();
    wanted
        .as_object_mut()
        .ok_or("no object")?
        .insert("between".to_owned(), json!("kept"));
    assert_eq!(parsed(&user.join(SETTINGS))?, wanted);
    Ok(())
}

/// The SHA-256 of bytes, as the manifest writes it.
fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").ok();
            hex
        })
}

/// The plugin of `OpenCode` as the program of before wrote it: the text of that program, with the five constants that the
/// file of now has in the place of its marks.
fn plugin_before(now: &str) -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/plugin_before.js");
    let mut before = std::fs::read_to_string(path)?;
    let marks = [
        ("@EXE@", "EXE"),
        ("@AGENT@", "AGENT"),
        ("@HOME@", "HOME_DIR"),
        ("@WAIT@", "WAIT_MS"),
        ("@MISSING@", "MISSING"),
    ];
    for (mark, name) in marks {
        let start = format!("const {name} = ");
        let value = now
            .lines()
            .find_map(|line| line.strip_prefix(&start))
            .ok_or("a constant is missing")?;
        before = before.replace(mark, value);
    }
    Ok(before)
}

// an install made by the program of before, whose plugin of OpenCode lacks what the program of now writes, is put up to
// date by `sync` with the program in the same place: only that file is written, with a copy first, nothing is added, a
// second run has nothing to do and `uninstall` leaves nothing of the plugin.
#[test]
fn an_install_of_before_gets_the_plugin_of_now_and_uninstall_leaves_nothing() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    put_json(&user.join(SETTINGS), &the_users_settings())?;
    undo::install(&machine)?;
    let now = std::fs::read_to_string(user.join(PLUGIN))?;
    let before = plugin_before(&now)?;
    assert!(before != now, "the plugin of now is the one of before");
    std::fs::write(user.join(PLUGIN), &before)?;
    let mut recorded = manifest(&user)?;
    let records = recorded
        .get_mut("files")
        .and_then(Value::as_array_mut)
        .ok_or("no files")?;
    let record = records
        .iter_mut()
        .find(|record| {
            let path = record.get("path").and_then(Value::as_str);
            path.is_some_and(|path| path.ends_with(PLUGIN))
        })
        .ok_or("no record of the plugin")?;
    record["sha256"] = json!(sha(before.as_bytes()));
    record["entries"][0]["sha256"] = json!(sha(before.as_bytes()));
    put_json(&state(&user).join("install.json"), &recorded)?;
    let same = &machine.rig.installed;
    let copies_before = copies(&user)?;
    let settled = world(&[&user])?;

    let preview = sync(&machine, same, &[])?;
    assert_eq!(preview.code, 0, "{preview:?}");
    let would = verbs(&preview)
        .iter()
        .filter(|line| line.contains("| would update | "))
        .count();
    assert_eq!(would, 1, "{preview:?}");
    assert!(verbs(&preview).iter().any(|line| line.contains(PLUGIN)));
    assert_eq!(world(&[&user])?, settled);

    let out = sync(&machine, same, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let wrote = verbs(&out)
        .iter()
        .filter(|line| line.contains("| wrote | "))
        .count();
    assert_eq!(wrote, 1, "{out:?}");
    assert!(
        verbs(&out)
            .iter()
            .filter(|line| !line.contains("| wrote | "))
            .all(|line| line.ends_with("| unchanged")),
        "{out:?}"
    );
    let after = std::fs::read_to_string(user.join(PLUGIN))?;
    assert!(after == now, "the plugin is not the one of now");
    assert_eq!(copies(&user)?, copies_before + 1);
    nothing_to_do(&machine, same)?;

    let gone = machine.uninstall(&["--yes"])?;
    assert_eq!(gone.code, 0, "{gone:?}");
    assert!(!user.join(".config/opencode/plugins").exists());
    Ok(())
}
