//! `kioku admin install --yes` writes the plan: a copy of each file goes first, nothing of the user changes outside the
//! places of the plan, the manifest holds fingerprints and never values, a run that stops puts everything back, and a file
//! that changes after the plan is not written. Each test starts the executable from outside, with a throwaway `HOME` and
//! programs that the test makes, which leave a mark if they are ever started.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;

use harness::{Out, Sandbox, TestResult};
use hookup::{Call, Installed};
use machine::{ALL, Machine, QUIET, SETTINGS, open_folders, put, stub, text, world};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").ok();
            hex
        })
}

fn mode_of(path: &Path) -> Result<u32, Box<dyn Error>> {
    Ok(std::fs::symlink_metadata(path)?.permissions().mode() & 0o7777)
}

fn parsed(path: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

/// The value at a place written with dots, from the top of a file.
fn at<'a>(root: &'a Value, place: &str) -> Option<&'a Value> {
    place
        .split('.')
        .try_fold(root, |value, name| value.get(name))
}

fn object<'a>(
    value: &'a mut Value,
    name: &str,
) -> Result<&'a mut serde_json::Map<String, Value>, Box<dyn Error>> {
    value
        .get_mut(name)
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("no object {name}").into())
}

/// What the file of Claude Code holds after the run: what the user had, then what `hookup` shows, at the end of each place.
fn claude_after(machine: &Machine, user_had: &Value) -> Result<Value, Box<dyn Error>> {
    let shown = machine.rig.show("claude-code", "bo")?;
    let ours = shown.block("settings")?.json()?;
    let mut want = user_had.clone();
    let events = ours
        .get("hooks")
        .and_then(Value::as_object)
        .ok_or("no hooks")?;
    for (event, groups) in events {
        let hooks = object(&mut want, "hooks")?;
        let list = hooks.entry(event.clone()).or_insert_with(|| json!([]));
        list.as_array_mut()
            .ok_or("no list")?
            .extend(groups.as_array().cloned().unwrap_or_default());
    }
    let env = object(&mut want, "env")?;
    env.insert("KIOKU_AGENT".to_owned(), json!("bo"));
    env.insert("KIOKU_HOME".to_owned(), json!(machine.house()));
    (want.as_object_mut().ok_or("no object")?).insert("autoMemoryEnabled".to_owned(), json!(false));
    Ok(want)
}

/// What a file of JSON holds after the run: what the user had, and the block of `hookup` at the end of its place (the keys
/// to go through, the last one being ours).
fn with_ours(had: &str, ours: &Value, place: &[&str]) -> Result<Value, Box<dyn Error>> {
    let (leaf, parents) = place.split_last().ok_or("no place")?;
    let kioku = place
        .iter()
        .try_fold(ours, |value, name| value.get(*name))
        .ok_or("no block")?
        .clone();
    let mut want: Value = serde_json::from_str(had)?;
    let mut inside = &mut want;
    for name in parents {
        inside = inside.get_mut(*name).ok_or("no place")?;
    }
    inside
        .as_object_mut()
        .ok_or("no object")?
        .insert((*leaf).to_owned(), kioku);
    Ok(want)
}

/// The backup folder of the run, which has to be the only one.
fn only_backup(user: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let root = user.join(".config").join("kioku").join("backups");
    let mut all = std::fs::read_dir(&root)?
        .map(|entry| entry.map(|found| found.path()))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(all.len(), 1, "{all:?}");
    Ok(all.remove(0))
}

// before a file changes a copy of it, byte for byte, is in the folder of the copies (the folders in mode 700 and the files
// in 600); after the run every value of the files outside the places of the plan is what it was, with its keys in the order
// the user had them and what is ours at the end of its place; a settings file that is a link stays a link and its target
// holds the change; and the files keep their mode.
#[test]
fn a_file_is_copied_first_and_nothing_of_the_user_moves() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    let kept = "sk-fake-1a2b3c4d5e6f7a8b";
    let settings = format!(
        "{{\"zeta\": 1, \"model\": \"x\", \"env\": {{\"API_TOKEN\": \"{kept}\"}}, \"hooks\": {{\"Stop\": [{{\"hooks\": [{{\"type\": \"command\", \"command\": \"echo done\"}}]}}]}}, \"alpha\": [3, 1, 2]}}"
    );
    let real = user.join("dotfiles/settings.json");
    put(&real, settings.as_bytes())?;
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640))?;
    std::fs::create_dir_all(user.join(".claude"))?;
    std::os::unix::fs::symlink(&real, user.join(SETTINGS))?;
    let others = [
        (
            ".gemini/config/hooks.json",
            "{\"zz\": {\"a\": 1}, \"aa\": 2}",
        ),
        (
            ".gemini/config/mcp_config.json",
            "{\"keep\": true, \"mcpServers\": {\"zzz\": {\"command\": \"x\"}, \"aaa\": {\"command\": \"y\"}}}",
        ),
        (
            ".config/opencode/opencode.json",
            "{\"theme\": \"dark\", \"mcp\": {\"servers\": {\"mine\": {\"type\": \"local\"}}}}",
        ),
    ];
    for (path, content) in others {
        put(&user.join(path), content.as_bytes())?;
    }
    let out = machine.install(&["--agent", "bo", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");

    assert!(std::fs::symlink_metadata(user.join(SETTINGS))?.is_symlink());
    assert_eq!(std::fs::read_link(user.join(SETTINGS))?, real);
    assert_eq!(mode_of(&real)?, 0o640);
    let user_had: Value = serde_json::from_str(&settings)?;
    let wanted = claude_after(&machine, &user_had)?;
    assert_eq!(
        serde_json::to_string(&parsed(&real)?)?,
        serde_json::to_string(&wanted)?
    );
    let blocks = [
        ("antigravity", "hooks", vec!["kioku"]),
        ("antigravity", "mcp", vec!["mcpServers", "kioku"]),
        ("opencode", "mcp", vec!["mcp", "servers", "kioku"]),
    ];
    for ((path, content), (platform, block, place)) in others.into_iter().zip(blocks) {
        let ours = machine.rig.show(platform, "bo")?.block(block)?.json()?;
        let mut want = with_ours(content, &ours, &place)?;
        if platform == "opencode" {
            // OpenCode also gets the path of the short paper at the end of `instructions`.
            let paper = text(&user.join(".config/opencode/kioku-rules.md"));
            want.as_object_mut()
                .ok_or("no object")?
                .insert("instructions".to_owned(), json!([paper]));
        }
        assert_eq!(
            serde_json::to_string(&parsed(&user.join(path))?)?,
            serde_json::to_string(&want)?,
            "{path}"
        );
    }

    let copies = only_backup(&user)?;
    let name = copies
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("no name")?;
    let (stamp, number) = name.split_once('-').ok_or("no number")?;
    assert_eq!((stamp.len(), number), (16, "1"), "{name}");
    let year: u32 = stamp.get(..4).ok_or("short")?.parse()?;
    let month: u32 = stamp.get(4..6).ok_or("short")?.parse()?;
    assert!(year >= 2026 && (1..=12).contains(&month), "{name}");
    assert!(
        stamp.ends_with('Z') && stamp.get(8..9) == Some("T"),
        "{name}"
    );
    let state = user.join(".config").join("kioku");
    for folder in [&state, &state.join("backups"), &copies] {
        assert_eq!(mode_of(folder)?, 0o700, "{folder:?}");
    }
    let held = [
        ("claude-code", "settings.json", settings.as_str()),
        ("antigravity", "hooks.json", others[0].1),
        ("antigravity", "mcp_config.json", others[1].1),
        ("opencode", "opencode.json", others[2].1),
    ];
    for (platform, file, content) in held {
        let copy = copies.join(platform).join(file);
        assert_eq!(std::fs::read(&copy)?, content.as_bytes(), "{copy:?}");
        assert_eq!(mode_of(&copy)?, 0o600, "{copy:?}");
        assert_eq!(mode_of(copy.parent().ok_or("no parent")?)?, 0o700);
        assert!(out.stdout.contains(&format!("| backup {}", text(&copy))));
    }
    Ok(())
}

/// The files and folders under `dir`, each with what the tree test says of it.
fn lines(dir: &Path) -> Result<std::collections::BTreeMap<String, String>, Box<dyn Error>> {
    let prefix = format!("{}/", text(dir));
    Ok(world(&[dir])?
        .into_iter()
        .filter_map(|line| {
            let (path, rest) = line.split_once(' ')?;
            Some((path.strip_prefix(&prefix)?.to_owned(), rest.to_owned()))
        })
        .collect())
}

/// What the plan says is written, from a home that has only the settings of Claude Code, and what is new in the folders.
fn expected_changes(copies: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let files: BTreeSet<String> = [
        ".claude/settings.json",
        ".claude/rules/kioku.md",
        ".gemini/config/hooks.json",
        ".gemini/config/mcp_config.json",
        ".gemini/config/rules/kioku.md",
        ".config/opencode/plugins/kioku/index.js",
        ".config/opencode/kioku-rules.md",
        ".config/opencode/opencode.jsonc",
        ".config/kioku/lock",
        ".config/kioku/install.json",
    ]
    .iter()
    .map(|path| (*path).to_owned())
    .chain([format!(
        ".config/kioku/backups/{copies}/claude-code/settings.json"
    )])
    .collect();
    let mut folders = BTreeSet::new();
    for file in &files {
        for (at, _) in file.match_indices('/') {
            folders.insert(file.get(..at).unwrap_or_default().to_owned());
        }
    }
    folders.remove(".claude");
    (files, folders)
}

/// What the manifest says of one entry of a file, checked against the file as it is on disk.
fn check_entry(entry: &Value, path: &Path, bytes: &[u8]) -> TestResult {
    let whole = parsed(path).ok();
    let wanted = entry
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or("no sha")?;
    let place = entry
        .get("place")
        .and_then(Value::as_str)
        .ok_or("no place")?;
    assert_eq!(entry.get("pre_existing"), Some(&json!(false)));
    let found = match (entry.get("kind").and_then(Value::as_str), &whole) {
        (Some("file"), _) => sha(bytes),
        (Some("key" | "off"), Some(root)) => {
            sha(at(root, place).ok_or("no key")?.to_string().as_bytes())
        }
        (Some("item"), Some(root)) => {
            let list = at(root, place).and_then(Value::as_array).ok_or("no list")?;
            let mut shas = list.iter().map(|item| sha(item.to_string().as_bytes()));
            shas.find(|one| one == wanted).ok_or("no item")?
        }
        other => return Err(format!("odd entry {other:?}").into()),
    };
    assert_eq!(found, wanted, "{} {place}", path.display());
    Ok(())
}

/// What the manifest says of one file: its fingerprint, whether the run made it, its copy, and each entry.
fn check_record(record: &Value, user: &Path) -> TestResult {
    let path = PathBuf::from(
        record
            .get("path")
            .and_then(Value::as_str)
            .ok_or("no path")?,
    );
    let bytes = std::fs::read(&path)?;
    let said = record.get("sha256").and_then(Value::as_str);
    assert_eq!(said, Some(sha(&bytes).as_str()), "{}", path.display());
    let created = record.get("created") == Some(&json!(true));
    assert_eq!(created, path != user.join(SETTINGS), "{}", path.display());
    assert_eq!(record.get("backup").is_some_and(Value::is_string), !created);
    for entry in record
        .get("entries")
        .and_then(Value::as_array)
        .ok_or("no entries")?
    {
        check_entry(entry, &path, &bytes)?;
    }
    Ok(())
}

// a run writes exactly the files of its plan and the folder of its state, opens the house and registers the agent, starts no
// tool but Claude Code (for its server, counted apart), and writes a manifest that holds the fingerprint of every entry and of
// every file and no value; a second run changes nothing.
#[test]
fn a_run_writes_its_plan_and_a_manifest_of_what_is_ours() -> TestResult {
    let sandbox = Sandbox::new()?;
    let installed = Installed::new(true)?;
    let bin = sandbox.root().join("bin");
    for tool in ALL {
        stub(&bin.join(tool))?;
    }
    put(&bin.join("claude"), QUIET.as_bytes())?;
    let user = sandbox.user_home();
    put(&user.join(SETTINGS), b"{\"model\": \"x\"}\n")?;
    let before = lines(&user)?;
    let house = text(&sandbox.house());
    let args = [
        "admin", "install", "--home", &house, "--owner", "pat", "--agent", "bo", "--yes",
    ];
    let call = Call::new(&sandbox, &installed.exe(), &args);
    let out = call
        .no_home()
        .dir(&sandbox.outside())
        .path(&text(&bin))
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");

    let after = lines(&user)?;
    let changed: BTreeSet<String> = before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect();
    let copies = only_backup(&user)?;
    let name = copies
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("no name")?;
    let (files, folders) = expected_changes(name);
    let wanted: BTreeSet<String> = files.union(&folders).cloned().collect();
    assert_eq!(changed, wanted);
    assert!(!user.join("started").exists(), "a tool was started");

    assert!(sandbox.house().join(".kioku").is_dir());
    let agents = sandbox.kioku(&["admin", "agent", "list"]).run()?;
    assert!(agents.stdout.contains("bo | agent"), "{agents:?}");
    let lines_out: Vec<&str> = out.stdout.lines().collect();
    assert!(lines_out.contains(&format!("house | opened | {house} | owner pat").as_str()));
    assert!(lines_out.contains(&"agent | added | bo"));
    assert!(lines_out.contains(&"command claude mcp add-json kioku --scope user | ran"));
    assert!(!out.stdout.contains("manual"), "{out:?}");
    let manifest_path = user.join(".config/kioku/install.json");
    let last = format!(
        "installed | files 8 | commands 1 | manifest {}",
        text(&manifest_path)
    );
    assert_eq!(lines_out.last(), Some(&last.as_str()));

    let manifest = parsed(&manifest_path)?;
    assert_eq!(manifest.get("format"), Some(&json!(1)));
    let records = manifest
        .get("files")
        .and_then(Value::as_array)
        .ok_or("no files")?;
    assert_eq!(records.len(), 8);
    for record in records {
        check_record(record, &user)?;
    }
    assert_eq!(mode_of(&manifest_path)?, 0o600);
    assert!(!std::fs::read_to_string(&manifest_path)?.contains("\"model\""));

    let again = Call::new(
        &sandbox,
        &installed.exe(),
        &["admin", "install", "--agent", "bo", "--yes"],
    )
    .path(&text(&bin))
    .run()?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(
        again
            .stdout
            .lines()
            .filter(|line| line.starts_with("file "))
            .all(|line| line.ends_with(" | unchanged")),
        "{again:?}"
    );
    assert_eq!(
        again.stdout.lines().last(),
        Some("installed | files 0 | commands 0 | nothing needed writing")
    );
    assert_eq!(lines(&user)?, after);
    Ok(())
}

// a run that stops after it has written puts every file back to its bytes, takes away the files and the folders that it made
// (the folder of its state too), writes no manifest and exits 1; the house that it opened stays, and the refusal says so.
#[test]
fn a_run_that_stops_puts_everything_back() -> TestResult {
    let sandbox = Sandbox::new()?;
    let installed = Installed::new(true)?;
    let bin = sandbox.root().join("bin");
    for tool in ALL {
        stub(&bin.join(tool))?;
    }
    let user = sandbox.user_home();
    put(&user.join(SETTINGS), b"{\"model\": \"x\"}\n")?;
    let blocked = user.join(".gemini/config");
    std::fs::create_dir_all(blocked.join("rules"))?;
    put(&blocked.join("hooks.json"), b"{}\n")?;
    put(&blocked.join("mcp_config.json"), b"{}\n")?;
    std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o555))?;
    let before = world(&[&user])?;
    let house = text(&sandbox.house());
    let args = [
        "admin", "install", "--home", &house, "--owner", "pat", "--agent", "bo", "--yes",
    ];
    let call = Call::new(&sandbox, &installed.exe(), &args);
    let out = call
        .no_home()
        .dir(&sandbox.outside())
        .path(&text(&bin))
        .run()?;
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
    let stays = format!(
        "hint: this run opened the house in {house} and registered the agent bo, and they stay"
    );
    assert!(out.stderr.contains(&stays), "{out:?}");
    assert!(sandbox.house().join(".kioku").is_dir());
    let agents = sandbox.kioku(&["admin", "agent", "list"]).run()?;
    assert!(agents.stdout.contains("bo | agent"), "{agents:?}");
    Ok(())
}

// a file that changes between the plan and its write is not written: the run is refused, nothing of it is kept, and the
// file is what the user made it. The test holds the write of the house so that the run waits after it made its plan.
#[test]
fn a_file_that_changes_after_the_plan_is_not_written() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    put(&user.join(SETTINGS), b"{\"model\": \"x\"}\n")?;
    let lock = user.join(".config/kioku/lock");
    let edited = b"{\"model\": \"changed by the user\"}\n";
    let before = world(&[&user])?;
    let conn = machine.rig.sandbox.raw()?;
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let out = std::thread::scope(|scope| -> Result<Out, Box<dyn Error>> {
        let run = scope.spawn(|| {
            machine
                .install(&["--agent", "newbie", "--only", "claude-code", "--yes"])
                .map_err(|error| error.to_string())
        });
        for _ in 0..400 {
            if lock.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(lock.exists(), "the run never took its lock");
        std::fs::write(user.join(SETTINGS), edited)?;
        conn.execute_batch("COMMIT")?;
        Ok(run.join().map_err(|_| "the run panicked")??)
    })?;
    assert_eq!(out.code, 1, "{out:?}");
    let cause = format!(
        "kioku: {} changed after the plan was made, so it was not written",
        text(&user.join(SETTINGS))
    );
    assert!(out.stderr.starts_with(&cause), "{out:?}");
    assert_eq!(std::fs::read(user.join(SETTINGS))?, edited);
    let others = |tree: Vec<String>| -> Vec<String> {
        tree.into_iter()
            .filter(|line| !line.contains("settings.json"))
            .collect()
    };
    assert_eq!(others(world(&[&user])?), others(before));
    assert!(
        out.stderr.contains("registered the agent newbie"),
        "{out:?}"
    );
    Ok(())
}

/// What `HOME` is in the run of a case.
enum Home {
    /// The one of the sandbox.
    Sandbox,
    /// None.
    Missing,
    /// This path.
    Is(String),
}

/// Makes ready what a case needs; what it returns is kept open while the run goes.
type Setup = fn(&Machine) -> Result<Option<std::fs::File>, Box<dyn Error>>;

/// One way for a run to be refused before it writes.
struct Case {
    name: &'static str,
    args: Vec<String>,
    home: Home,
    setup: Option<Setup>,
    /// Whether the run is outside the house.
    outside: bool,
    /// The exit status: 1 for a refusal, the one of the file error for a house that cannot be made.
    code: i32,
    cause: &'static str,
}

/// A case that is run with `HOME` of the sandbox, from the house, with nothing made ready.
fn case(name: &'static str, args: &[&str], cause: &'static str) -> Case {
    Case {
        name,
        args: args.iter().map(|word| (*word).to_owned()).collect(),
        home: Home::Sandbox,
        setup: None,
        outside: false,
        code: 1,
        cause,
    }
}

fn state_with(machine: &Machine, file: &str, content: &[u8]) -> TestResult {
    put(&machine.user().join(".config/kioku").join(file), content)
}

fn held_lock(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    state_with(machine, "lock", b"")?;
    let file = std::fs::File::open(machine.user().join(".config/kioku/lock"))?;
    file.lock()?;
    Ok(Some(file))
}

fn newer_manifest(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    state_with(machine, "install.json", b"{\"format\": 99}\n")?;
    Ok(None)
}

fn odd_manifest(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    state_with(machine, "install.json", b"not a manifest\n")?;
    Ok(None)
}

fn a_file_as_home(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    put(&machine.user().join("afile"), b"")?;
    Ok(None)
}

fn a_folder_nobody_writes(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    let folder = machine.rig.sandbox.root().join("ro");
    std::fs::create_dir_all(&folder)?;
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555))?;
    Ok(None)
}

/// The refusals of a run that has `--yes`.
fn refusals(machine: &Machine) -> Vec<Case> {
    let not_user = "is not a folder of the user that runs the program";
    let read_only = text(&machine.rig.sandbox.root().join("ro"));
    vec![
        Case {
            home: Home::Missing,
            ..case(
                "HOME is missing",
                &["--yes"],
                "HOME is not set to an absolute path",
            )
        },
        Case {
            home: Home::Is(text(&machine.user().join("afile"))),
            setup: Some(a_file_as_home),
            ..case("HOME is a file", &["--yes"], not_user)
        },
        Case {
            home: Home::Is("/usr".to_owned()),
            ..case("HOME is a folder of another user", &["--yes"], not_user)
        },
        case(
            "the folder of Claude Code is of another user",
            &["--yes", "--only", "claude-code", "--claude-dir", "/usr"],
            "belongs to another user",
        ),
        Case {
            setup: Some(held_lock),
            ..case(
                "another run holds the lock",
                &["--yes"],
                "another run of the installer holds the lock",
            )
        },
        Case {
            setup: Some(newer_manifest),
            ..case(
                "the manifest is of a newer version",
                &["--yes"],
                "was written by a newer version of this program",
            )
        },
        Case {
            setup: Some(odd_manifest),
            ..case(
                "the manifest is not a manifest",
                &["--yes"],
                "is not a manifest that this program understands",
            )
        },
        Case {
            setup: Some(a_folder_nobody_writes),
            outside: true,
            code: 3,
            ..case(
                "the house cannot be opened",
                &["--yes", "--home", &read_only, "--owner", "pat"],
                "Permission denied",
            )
        },
    ]
}

/// Runs one case from a clean home and checks that it is refused, with its cause and a way forward, and that nothing moved.
fn is_refused(machine: &Machine, case: &Case) -> TestResult {
    let name = case.name;
    machine.reset(ALL)?;
    put(&machine.user().join(SETTINGS), b"{\"model\": \"x\"}\n")?;
    let kept = case.setup.map(|setup| setup(machine)).transpose()?;
    let before = world(&[&machine.user()])?;
    let args: Vec<&str> = case.args.iter().map(String::as_str).collect();
    let mut call = machine.call(&args);
    call = match &case.home {
        Home::Sandbox => call,
        Home::Missing => call.user_home(None),
        Home::Is(path) => call.user_home(Some(path)),
    };
    if case.outside {
        call = call.no_home().dir(&machine.rig.sandbox.outside());
    }
    let out = call.run()?;
    drop(kept);
    let after = world(&[&machine.user()]);
    open_folders(&machine.rig.sandbox.root().join("ro")).ok();
    assert_eq!(out.code, case.code, "{name}: {out:?}");
    assert!(out.stdout.is_empty(), "{name}: {out:?}");
    let first = out.stderr.lines().next().unwrap_or_default();
    assert!(first.starts_with("kioku: "), "{name}: {out:?}");
    assert!(out.stderr.contains(case.cause), "{name}: {out:?}");
    assert!(
        out.stderr.contains("\nhint: ") || case.cause.is_empty(),
        "{name}: {out:?}"
    );
    assert_eq!(after?, before, "{name}: it wrote something");
    Ok(())
}

// the refusals that are born with writing, each with status 1, its cause and its way forward, and with nothing written: the
// caller is not the one of the tools, `HOME` is missing or is not a folder of the user, a folder is of another user, the
// lock is held, the manifest is of a newer version or is not one, and the house cannot be opened. (The caller being root is
// not here: it cannot be set up without being root.)
#[test]
fn a_run_that_must_not_write_is_refused_with_its_cause() -> TestResult {
    let root = runs_as_root()?;
    assert!(!root, "this test cannot run as root");
    let machine = Machine::new(ALL)?;
    for case in refusals(&machine) {
        is_refused(&machine, &case)?;
    }
    Ok(())
}

/// Whether the test runs as root: the owner of `/proc/self`, or on a system without `/proc` (macOS) the owner of a file
/// the test creates.
fn runs_as_root() -> Result<bool, Box<dyn Error>> {
    if let Ok(meta) = std::fs::metadata("/proc/self") {
        return Ok(meta.uid() == 0);
    }
    let probe = std::env::temp_dir().join(format!("kioku-root-probe-{}", std::process::id()));
    std::fs::write(&probe, "")?;
    let root = std::fs::metadata(&probe)?.uid() == 0;
    std::fs::remove_file(&probe)?;
    Ok(root)
}
