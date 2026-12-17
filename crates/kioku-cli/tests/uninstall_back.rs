//! `kioku admin uninstall` leaves the machine as it was and loses nothing: the tree of the user comes back byte for byte, the
//! memory and the copies are not touched, a second run has nothing to do, a run that must not write is refused, and a run that
//! stops puts everything back. Each test starts the executable from outside, with a throwaway `HOME` and programs that the
//! test makes, which leave a mark if they are ever started.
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
use machine::{ALL, Machine, SETTINGS, open_folders, put, text, world};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use undo::{lines_with, plain, put_json, state, without_state};

/// Files of the settings of the tools, as a user may have them: their own indentation, their own keys, a value that has the
/// form of a key, no final line break, and a mode that is not the usual one.
fn populate(user: &Path) -> TestResult {
    let settings = "{\n\t\"zeta\": 1,\n\t\"env\": {\"API_TOKEN\": \"sk-fake-1a2b3c4d5e6f7a8b\"},\n\t\"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo done\"}]}]},\n\t\"model\": \"x\"\n}";
    put(&user.join(SETTINGS), settings.as_bytes())?;
    std::fs::set_permissions(user.join(SETTINGS), std::fs::Permissions::from_mode(0o640))?;
    put(
        &user.join(".gemini/config/hooks.json"),
        b"{\n    \"mine\": {\"a\": 1}\n}\n",
    )?;
    put(
        &user.join(".gemini/config/mcp_config.json"),
        b"{\"mcpServers\":{\"mine\":{\"command\":\"x\"}}}",
    )?;
    put(
        &user.join(".config/opencode/opencode.json"),
        b"{\r\n  \"theme\": \"dark\"\r\n}\r\n",
    )
}

// install and then uninstall leave the tree of the user as it was, except the folder of the state: over a home with nothing,
// and over a home with settings that already held things of the user (their indentation, their keys, a value that has the
// form of a key, their mode), where the bytes of every file come back from the copy and not from a new writing of the JSON.
#[test]
fn install_and_uninstall_leave_the_same_tree() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    for populated in [false, true] {
        machine.reset(ALL)?;
        if populated {
            populate(&user)?;
        }
        let before = without_state(world(&[&user])?, &user);
        undo::install(&machine)?;
        let installed = without_state(world(&[&user])?, &user);
        assert_ne!(installed, before, "the install changed nothing");
        let out = machine.uninstall(&["--yes"])?;
        assert_eq!(out.code, 0, "populated {populated}: {out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        let after = without_state(world(&[&user])?, &user);
        assert_eq!(after, before, "populated {populated}");
        assert!(!user.join("started").exists(), "a tool was started");
        assert!(!state(&user).join("install.json").exists());
    }
    Ok(())
}

/// The lines of a tree in the order of their paths: a folder lists its files in the order the system gives them, and that
/// order changes when a file is made again.
fn sorted(tree: Result<Vec<String>, Box<dyn Error>>) -> Result<Vec<String>, Box<dyn Error>> {
    tree.map(|mut lines| {
        lines.sort_unstable();
        lines
    })
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").ok();
            hex
        })
}

/// A path with a letter that a shell reads as its own (a quote, a space) gets no `rm` line, because what is pasted would not
/// delete that folder: the manifest names a house like that, and the user has a home with a quote in its name.
fn odd_paths_get_no_command(machine: &Machine) -> TestResult {
    let odd = machine.rig.sandbox.root().join("it's");
    std::fs::create_dir_all(&odd)?;
    let home = text(&odd);
    let out = machine
        .call(&["--agent", "bo", "--yes"])
        .user_home(Some(&home))
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    let (path, mut manifest) = (state(&odd).join("install.json"), undo::manifest(&odd)?);
    *manifest.get_mut("house").ok_or("no house")? = json!("/tmp/another house");
    put_json(&path, &manifest)?;
    let said = machine
        .call_of("uninstall", &["--yes"])
        .user_home(Some(&home))
        .run()?;
    assert_eq!(said.code, 0, "{said:?}");
    assert!(!said.stdout.contains("rm -r"), "{said:?}");
    let line = |start: &str| {
        said.stdout
            .lines()
            .find(|line| line.starts_with(start))
            .ok_or("no line")
    };
    assert!(line("memory | ")?.contains("/tmp/another house/.kioku"));
    assert!(line("copies | ")?.contains(&format!("{home}/.config/kioku/backups")));
    for start in ["memory | ", "copies | "] {
        assert!(line(start)?.contains("by hand"), "{said:?}");
    }
    Ok(())
}

// the memory, the agents and the copies are not touched; a preview writes nothing; no tool but Claude Code is started, and
// its command, which takes the server out, is shown in the preview and run with `--yes`; the last line says where the copies are and how to take them away, one line says
// how to take away the memory and that it cannot be undone; and the run does not need the house to be there.
#[test]
fn the_memory_and_the_copies_stay_and_no_tool_starts() -> TestResult {
    let machine = Machine::new(ALL)?;
    let (user, sandbox) = (machine.user(), &machine.rig.sandbox);
    sandbox.save("ana", "lesson", "A lesson", "its body")?;
    put(&user.join(SETTINGS), b"{\"model\": \"x\"}\n")?;
    undo::install(&machine)?;
    let (house, folder) = (text(&sandbox.house()), text(&state(&user)));
    let database = sha(&std::fs::read(sandbox.database())?);
    let agents = sandbox.kioku(&["admin", "agent", "list"]).run()?.stdout;
    let copies = world(&[&state(&user).join("backups")])?;
    let (snapshot, tree) = (machine.rig.snapshot()?, world(&[&user])?);

    let dry = machine.uninstall(&[])?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stderr.is_empty(), "{dry:?}");
    plain(&dry);
    assert!(dry.stdout.starts_with("uninstall | "), "{dry:?}");
    assert_eq!(
        dry.stdout.lines().last(),
        Some("nothing was changed: add --yes to do it")
    );
    let would = "command claude mcp remove kioku --scope user | would run";
    assert!(dry.stdout.lines().any(|line| line == would), "{dry:?}");
    assert!(
        lines_with(&dry, "file ")
            .iter()
            .all(|line| line.contains(" | would ")),
        "{dry:?}"
    );
    assert_eq!(machine.rig.snapshot()?, snapshot, "a preview wrote");
    assert_eq!(world(&[&user])?, tree, "a preview wrote");

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    plain(&out);
    let ran = "command claude mcp remove kioku --scope user | ran";
    assert!(out.stdout.lines().any(|line| line == ran), "{out:?}");
    assert!(!user.join("started").exists(), "a tool was started");
    assert_eq!(sha(&std::fs::read(sandbox.database())?), database);
    let after = sandbox.kioku(&["admin", "agent", "list"]).run()?.stdout;
    assert_eq!(after, agents);
    let now = world(&[&state(&user).join("backups")])?;
    assert!(copies.iter().all(|line| now.contains(line)), "a copy went");
    let last = format!(
        "copies | kept | {folder}/backups | to delete them and the folder of the installer by hand: rm -r '{folder}'"
    );
    assert_eq!(out.stdout.lines().last(), Some(last.as_str()), "{out:?}");
    let memory = out
        .stdout
        .lines()
        .find(|line| line.starts_with("memory | not touched | "))
        .ok_or("no line about the memory")?;
    assert!(
        memory.contains(&format!("rm -r '{house}/.kioku'")),
        "{memory}"
    );
    assert!(memory.ends_with("this cannot be undone"), "{memory}");

    odd_paths_get_no_command(&machine)?;

    undo::install(&machine)?;
    std::fs::remove_dir_all(sandbox.house())?;
    let gone = machine
        .call_of("uninstall", &["--yes"])
        .no_home()
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(gone.code, 0, "{gone:?}");
    assert!(gone.stdout.contains(&format!("{house}/.kioku")), "{gone:?}");
    assert_eq!(std::fs::read(user.join(SETTINGS))?, b"{\"model\": \"x\"}\n");
    Ok(())
}

/// What a case makes ready before the run; what it gives back is kept open while the run goes.
type Setup = fn(&Machine) -> Result<Option<std::fs::File>, Box<dyn Error>>;

/// What `HOME` is in the run of a case.
enum Home {
    /// The one of the sandbox.
    Sandbox,
    /// None.
    Missing,
    /// This path.
    Is(&'static str),
}

/// One way for a run to be refused before it writes.
struct Case {
    name: &'static str,
    setup: Setup,
    args: &'static [&'static str],
    caller: Option<&'static str>,
    /// `HOME` of the run: the one of the sandbox, none, or this one.
    home: Home,
    code: i32,
    cause: &'static str,
}

fn installed(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    undo::install(machine)?;
    Ok(None)
}

fn manifest_is(machine: &Machine, content: &[u8]) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    undo::install(machine)?;
    put(&state(&machine.user()).join("install.json"), content)?;
    Ok(None)
}

fn newer(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    manifest_is(machine, b"{\"format\": 99}\n")
}

fn odd(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    manifest_is(machine, b"not a manifest\n")
}

fn wrong_shape(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    manifest_is(machine, b"{\"format\": 1, \"files\": \"none\"}\n")
}

fn held(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    undo::install(machine)?;
    let file = std::fs::File::open(state(&machine.user()).join("lock"))?;
    file.lock()?;
    Ok(Some(file))
}

fn of_another_user(machine: &Machine) -> Result<Option<std::fs::File>, Box<dyn Error>> {
    undo::install(machine)?;
    let record = json!({
        "platform": "claude-code", "path": "/usr/kioku-test-never.json", "created": false,
        "created_folders": [], "backup": null, "sha256": "0".repeat(64), "entries": []
    });
    let path = state(&machine.user()).join("install.json");
    let mut manifest = undo::parsed(&path)?;
    *manifest.get_mut("files").ok_or("no files")? = Value::Array(vec![record]);
    put_json(&path, &manifest)?;
    Ok(None)
}

fn case(name: &'static str, args: &'static [&'static str], cause: &'static str) -> Case {
    Case {
        name,
        setup: installed,
        args,
        caller: None,
        home: Home::Sandbox,
        code: 1,
        cause,
    }
}

fn refusals() -> Vec<Case> {
    let not_user = "is not a folder of the user that runs the program";
    vec![
        Case {
            setup: |_| Ok(None),
            code: 2,
            ..case(
                "a word too many",
                &["extra"],
                "usage: kioku admin uninstall",
            )
        },
        Case {
            setup: |_| Ok(None),
            code: 2,
            ..case(
                "an option that is not there",
                &["--mode", "simple"],
                "unknown option --mode",
            )
        },
        case(
            "a platform that does not exist",
            &["--only", "zzz", "--yes"],
            "unknown platform 'zzz'",
        ),
        Case {
            caller: Some("bo"),
            ..case("an agent calls", &["--yes"], "only the owner can do this")
        },
        Case {
            home: Home::Missing,
            ..case(
                "HOME is missing",
                &["--yes"],
                "HOME is not set to an absolute path",
            )
        },
        Case {
            home: Home::Is("/usr"),
            ..case("HOME is a folder of another user", &["--yes"], not_user)
        },
        Case {
            setup: of_another_user,
            ..case(
                "a file in a folder of another user",
                &["--yes"],
                "belongs to another user",
            )
        },
        Case {
            setup: held,
            ..case(
                "another run holds the lock",
                &["--yes"],
                "another run of the installer holds the lock",
            )
        },
        Case {
            setup: newer,
            ..case(
                "the manifest is of a newer version",
                &["--yes"],
                "was written by a newer version of this program",
            )
        },
        Case {
            setup: odd,
            ..case(
                "the manifest is not a manifest",
                &["--yes"],
                "is not a manifest that this program understands",
            )
        },
        Case {
            setup: wrong_shape,
            ..case(
                "the manifest has another shape",
                &["--yes"],
                "is not a manifest that this program understands",
            )
        },
    ]
}

/// Runs one case from a clean home and checks that it is refused, with its cause, and that nothing moved.
fn is_refused(machine: &Machine, case: &Case) -> TestResult {
    let name = case.name;
    machine.reset(ALL)?;
    let kept = (case.setup)(machine)?;
    let before = world(&[&machine.user()])?;
    let mut call = machine.call_of("uninstall", case.args);
    if let Some(agent) = case.caller {
        call = call.agent(agent);
    }
    call = match case.home {
        Home::Sandbox => call,
        Home::Missing => call.user_home(None),
        Home::Is(path) => call.user_home(Some(path)),
    };
    let out = call.run()?;
    drop(kept);
    assert_eq!(out.code, case.code, "{name}: {out:?}");
    assert!(out.stdout.is_empty(), "{name}: {out:?}");
    assert!(out.stderr.starts_with("kioku: "), "{name}: {out:?}");
    assert!(out.stderr.contains(case.cause), "{name}: {out:?}");
    assert_eq!(world(&[&machine.user()])?, before, "{name}: it wrote");
    Ok(())
}

// without a manifest nothing is installed, with status 0 and nothing written (not even the folder of the state), and the
// same after a run that took everything away; and each run that must not write is refused with its cause and status.
#[test]
fn a_second_run_has_nothing_to_do_and_a_run_that_must_not_write_is_refused() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    for args in [&["--yes"][..], &[]] {
        let before = world(&[&user])?;
        let out = machine.uninstall(args)?;
        assert_eq!(out.code, 0, "{out:?}");
        assert_eq!(out.stdout, "nothing is installed\n", "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        assert_eq!(world(&[&user])?, before);
    }
    undo::install(&machine)?;
    assert_eq!(machine.uninstall(&["--yes"])?.code, 0);
    let after = world(&[&user])?;
    let again = machine.uninstall(&["--yes"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert_eq!(again.stdout, "nothing is installed\n", "{again:?}");
    assert_eq!(world(&[&user])?, after);
    for case in refusals() {
        is_refused(&machine, &case)?;
    }
    Ok(())
}

// a run that stops after it has taken something away puts every file back to its bytes and its mode, makes again the files
// that it took away, takes away the copies that it made, leaves the manifest as it was, and exits with 1 and its cause.
#[test]
fn a_run_that_stops_puts_everything_back() -> TestResult {
    let machine = Machine::new(ALL)?;
    let user = machine.user();
    undo::install(&machine)?;
    let folder = user.join(".config/opencode");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555))?;
    let before = sorted(world(&[&user]));
    let out = machine.uninstall(&["--yes"])?;
    let after = sorted(world(&[&user]));
    open_folders(&user)?;
    assert_eq!(after?, before?, "{out:?}");
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    // The short paper of OpenCode is the first file of that folder that the run takes away.
    let cause = format!(
        "kioku: {} could not be removed",
        text(&folder.join("kioku-rules.md"))
    );
    assert!(out.stderr.starts_with(&cause), "{out:?}");
    assert!(
        out.stderr
            .contains("hint: everything that this run changed was put back"),
        "{out:?}"
    );
    Ok(())
}
