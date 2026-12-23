//! `kioku admin install` can be run again from outside the house: `--home` names a house that is there as well as a place
//! where one would open, `--owner` has to be the owner of the house, and the command of the first time, said again as it
//! was, ends well after a good run and after a run that stopped half way. Each test starts the executable from outside.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;

use harness::{Out, Sandbox, TestResult};
use hookup::{Call, Installed};
use machine::{ALL, Machine, SETTINGS, put, stub, text, world};
use std::path::{Path, PathBuf};

/// One call of the table: the arguments, who calls, whether it is inside the house, and what it says.
struct Case {
    name: &'static str,
    args: Vec<String>,
    caller: Option<&'static str>,
    inside: bool,
    /// `None` when the call ends well; the cause that the refusal has, with status 1, otherwise.
    refused: Option<String>,
}

fn case(name: &'static str, args: &[&str], inside: bool, refused: Option<&str>) -> Case {
    Case {
        name,
        args: args.iter().map(|word| (*word).to_owned()).collect(),
        caller: None,
        inside,
        refused: refused.map(str::to_owned),
    }
}

fn cases(machine: &Machine) -> Vec<Case> {
    let house = machine.house();
    let outside = text(&machine.rig.sandbox.outside());
    let not_house = format!("--home {outside} is not the house of this folder");
    let not_owner = "--owner bo is not the owner of the house";
    vec![
        case(
            "home names the house, from outside",
            &["--home", &house],
            false,
            None,
        ),
        case(
            "home and owner, from outside",
            &["--home", &house, "--owner", "pat"],
            false,
            None,
        ),
        case(
            "the owner is another, from outside",
            &["--home", &house, "--owner", "bo"],
            false,
            Some(not_owner),
        ),
        Case {
            caller: Some("bo"),
            ..case(
                "an agent calls, from outside",
                &["--home", &house],
                false,
                Some("only the owner can do this"),
            )
        },
        case("the owner is said, inside", &["--owner", "pat"], true, None),
        case(
            "the owner is another, inside",
            &["--owner", "bo"],
            true,
            Some(not_owner),
        ),
        case(
            "home names the same house, inside",
            &["--home", &house],
            true,
            None,
        ),
        case(
            "home names another folder, inside",
            &["--home", &outside],
            true,
            Some(&not_house),
        ),
        case(
            "home is not a house and owner is missing",
            &["--home", &outside],
            false,
            Some("--owner is needed to open a house"),
        ),
        case(
            "no house and no home",
            &[],
            false,
            Some("there is no house here"),
        ),
    ]
}

// the house is found by `--home` when it is there, from outside or inside: the owner said with `--owner` has to be the owner
// of the house, `--home` inside a house has to name that house, and a folder that is not a house still needs its owner; the
// plan writes nothing in any of these.
#[test]
fn home_names_a_house_that_is_there() -> TestResult {
    let machine = Machine::new(ALL)?;
    let before = machine.rig.snapshot()?;
    for case in cases(&machine) {
        let args: Vec<&str> = case.args.iter().map(String::as_str).collect();
        let mut call = machine.call(&args);
        if let Some(agent) = case.caller {
            call = call.agent(agent);
        }
        if !case.inside {
            call = call.no_home().dir(&machine.rig.sandbox.outside());
        }
        let out = call.run()?;
        let name = case.name;
        match &case.refused {
            None => {
                assert_eq!(out.code, 0, "{name}: {out:?}");
                let line = format!("house | exists | {}", machine.house());
                assert!(
                    out.stdout.lines().any(|found| found == line),
                    "{name}: {out:?}"
                );
            }
            Some(cause) => {
                assert_eq!(out.code, 1, "{name}: {out:?}");
                assert!(out.stdout.is_empty(), "{name}: {out:?}");
                assert!(out.stderr.starts_with("kioku: "), "{name}: {out:?}");
                assert!(out.stderr.contains(cause.as_str()), "{name}: {out:?}");
            }
        }
    }
    assert_eq!(machine.rig.snapshot()?, before);
    let hint = machine.call(&["--owner", "bo"]).run()?;
    assert!(
        hint.stderr.contains("\nhint: leave --owner out"),
        "{hint:?}"
    );
    let named = machine
        .call(&["--home", &text(&machine.rig.sandbox.outside())])
        .run()?;
    assert!(named.stderr.contains(&machine.house()), "{named:?}");
    Ok(())
}

// a house in the home folder of the user is not the house of a folder outside it: from there, `--home` names the house the
// plan is for, as it does when the home folder has none.
#[test]
fn a_house_in_the_home_folder_does_not_stand_for_a_folder_outside() -> TestResult {
    let machine = Machine::new(ALL)?;
    let sandbox = &machine.rig.sandbox;
    let opened = sandbox
        .kioku(&["admin", "init", "--owner", "uma"])
        .home_var(&machine.user().to_string_lossy())
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let out = machine
        .call(&["--home", &machine.house()])
        .no_home()
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    let line = format!("house | exists | {}", machine.house());
    assert!(out.stdout.lines().any(|found| found == line), "{out:?}");
    Ok(())
}

/// The command of the first time, said again as it was.
fn first_command(
    sandbox: &Sandbox,
    installed: &Installed,
    bin: &Path,
) -> Result<Out, Box<dyn std::error::Error>> {
    let house = text(&sandbox.house());
    let args = [
        "admin", "install", "--home", &house, "--owner", "pat", "--agent", "bo", "--yes",
    ];
    Call::new(sandbox, &installed.exe(), &args)
        .no_home()
        .dir(&sandbox.outside())
        .path(&text(bin))
        .run()
}

fn lines_with(out: &Out, mark: &str) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with("file "))
        .filter(|line| line.contains(mark))
        .map(str::to_owned)
        .collect()
}

// the command of the first time, said again as it was, ends with status 0: after a good run every file is `unchanged`, no
// copy is made and the manifest is not touched; after a run that stopped half way and left the house open, it writes the
// whole plan.
#[test]
fn the_command_of_the_first_time_can_be_said_again() -> TestResult {
    let sandbox = Sandbox::new()?;
    let installed = Installed::new(true)?;
    let bin = sandbox.root().join("bin");
    for tool in ALL {
        stub(&bin.join(tool))?;
    }
    let user = sandbox.user_home();
    put(&user.join(SETTINGS), b"{\"model\": \"x\"}\n")?;
    let first = first_command(&sandbox, &installed, &bin)?;
    assert_eq!(first.code, 0, "{first:?}");
    let state = user.join(".config/kioku");
    let manifest = std::fs::read(state.join("install.json"))?;
    let kept = world(&[&state.join("backups")])?;
    let after = world(&[&user])?;

    let again = first_command(&sandbox, &installed, &bin)?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stderr.is_empty(), "{again:?}");
    assert_eq!(lines_with(&again, " | unchanged").len(), 8, "{again:?}");
    assert_eq!(lines_with(&again, "backup").len(), 0, "{again:?}");
    assert_eq!(std::fs::read(state.join("install.json"))?, manifest);
    assert_eq!(world(&[&state.join("backups")])?, kept);
    assert_eq!(world(&[&user])?, after);

    stops_half_way(&installed)
}

/// A run that stops after its first write and leaves the house open, and the same command said again.
fn stops_half_way(installed: &Installed) -> TestResult {
    let sandbox = Sandbox::new()?;
    let bin = sandbox.root().join("bin");
    for tool in ALL {
        stub(&bin.join(tool))?;
    }
    let user = sandbox.user_home();
    put(&user.join(SETTINGS), b"{\"model\": \"x\"}\n")?;
    let blocked: PathBuf = user.join(".gemini/config");
    std::fs::create_dir_all(blocked.join("rules"))?;
    put(&blocked.join("hooks.json"), b"{}\n")?;
    put(&blocked.join("mcp_config.json"), b"{}\n")?;
    let trap = blocked.join(".hooks.json.kioku-new");
    std::fs::create_dir(&trap)?;
    let failed = first_command(&sandbox, installed, &bin)?;
    std::fs::remove_dir(&trap)?;
    assert_eq!(failed.code, 1, "{failed:?}");
    assert!(failed.stderr.contains("they stay"), "{failed:?}");
    assert!(sandbox.house().join(".kioku").is_dir());

    let again = first_command(&sandbox, installed, &bin)?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stderr.is_empty(), "{again:?}");
    assert_eq!(lines_with(&again, " | wrote | ").len(), 3, "{again:?}");
    assert!(
        again
            .stdout
            .lines()
            .any(|line| line.starts_with("installed | files 8 | commands 1 | manifest ")),
        "{again:?}"
    );
    assert!(user.join(".config/kioku/install.json").is_file());
    Ok(())
}

// an agent does not get the plan of a house that would open, where it would be the owner, and no check of a package runs.
#[test]
fn an_agent_does_not_plan_a_house_that_would_open() -> TestResult {
    let machine = Machine::new(ALL)?;
    let outside = machine.rig.sandbox.outside();
    let package = outside.join("package");
    let mark = outside.join("ran");
    std::fs::create_dir_all(&package)?;
    std::fs::write(
        package.join("kioku-package.json"),
        serde_json::json!({
            "format": 1, "name": "probe", "files": [], "settings": [],
            "requires": [{
                "name": "probe", "provides": "claude-code", "install": {},
                "check": ["/bin/sh", "-c", format!("echo ran > '{}'", mark.display())],
            }],
        })
        .to_string(),
    )?;
    let (home, package) = (text(&outside), text(&package));
    let words = [
        "--home",
        &home,
        "--owner",
        "bo",
        "--only",
        "claude-code",
        "--package",
        &package,
    ];
    let plan = |agent: Option<&str>| {
        let call = machine.call(&words).no_home().dir(&outside);
        match agent {
            Some(name) => call.agent(name),
            None => call,
        }
        .run()
    };
    let out = plan(Some("bo"))?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("only the owner"), "{out:?}");
    assert!(!mark.exists(), "the check of the package ran");
    let owner = plan(None)?;
    assert!(mark.exists(), "{owner:?}");
    Ok(())
}
