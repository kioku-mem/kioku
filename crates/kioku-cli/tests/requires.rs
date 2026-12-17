//! The requirements of a package: before `kioku admin install --package` plans any file, it looks whether each thing that the
//! package needs on the machine is there and, with `--yes`, runs the command that puts what is missing. The program does not
//! know what a requirement is: it runs the commands that the list says. Each test starts the executable from outside, with a
//! throwaway `HOME`, a copy of the made-up package of `tests/fixtures/package` and its made-up requirements, scripts of `sh` that
//! leave marks in the home of the user.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/package.rs"]
mod package;
#[path = "support/requires.rs"]
mod requires;
#[path = "support/undo.rs"]
mod undo;

use harness::TestResult;
use machine::{Machine, text, world};
use package::{claude, install, opencode};
use requires::{
    AGENT_DIR, ELSEWHERE, HERE, HOUSE_DIR, PACKAGE_DIR, SH, USER_DIR, agent, calls, give, mark,
    missing, refuses, requirement, script, there,
};
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};
use undo::{manifest, state};

/// The line that says what would put the requirement that is missing, or what puts it.
fn running(dir: &Path, user: &Path, verb: &str) -> String {
    format!(
        "require missing | missing | {verb} /bin/sh {}/requires/missing.sh put {}\n",
        text(dir),
        text(user)
    )
}

// R1, R3. A list with `requires` is read; without `--yes` the run looks at each requirement with its check only and says one
// line of each: that it is there, or that it is missing and the command that would put it. Nothing that puts runs.
#[test]
fn the_preview_looks_and_puts_nothing() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    give(&dir, json!([there(), missing()]))?;
    let out = install(&machine, &dir, &[])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.starts_with(&format!(
            "require there | there\n{}install | ",
            running(&dir, &user, "would run")
        )),
        "{out:?}"
    );
    assert_eq!(calls(&user)?, vec!["check"]);
    assert!(!user.join("put-mark").exists());
    assert!(!state(&user).exists());
    assert!(!claude(&user).exists());
    Ok(())
}

// R2. In the commands the marks become the folder of the package, the home of the user and the house of the run, and, in a
// requirement for one agent, the folder of the settings of that agent; also inside a longer text.
#[test]
fn the_marks_become_the_folders_of_the_run() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    let longer = format!("{PACKAGE_DIR}/more");
    let words = ["put", USER_DIR, PACKAGE_DIR, USER_DIR, HOUSE_DIR, AGENT_DIR];
    let mut put = script("missing.sh", &words);
    if let Some(list) = put.as_array_mut() {
        list.push(json!(longer));
    }
    let mut one = requirement("missing", script("missing.sh", &["check", USER_DIR]), put);
    if let Some(object) = one.as_object_mut() {
        object.insert("agents".to_owned(), json!(["claude-code"]));
    }
    give(&dir, json!([one]))?;
    let out = install(&machine, &dir, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let real = std::fs::canonicalize(&dir)?;
    assert_eq!(
        mark(&user)?,
        vec![
            text(&real),
            text(&user),
            machine.house(),
            text(&claude(&user)),
            format!("{}/more", text(&real)),
        ]
    );
    Ok(())
}

// R4. With `--yes` the command that puts a missing requirement runs before any file is planned, its output is shown, and the
// requirement is looked at again; then the run goes on and installs.
#[test]
fn a_missing_requirement_is_put_and_the_run_goes_on() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    give(&dir, json!([there(), missing()]))?;
    let out = install(&machine, &dir, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let shown = format!(
        "require there | there\n{}  said | putting the made-up tool\n  said | a line on the errors\nrequire missing | put\ninstall | ",
        running(&dir, &user, "running")
    );
    assert!(out.stdout.starts_with(&shown), "{out:?}");
    assert_eq!(calls(&user)?, vec!["check", "put", "check"]);
    assert!(claude(&user).join("review-kit/gate.sh").exists());
    Ok(())
}

// R4. A requirement that is still missing after its command, or that has no command for this system, refuses the run there:
// nothing of the package or of Kioku is written, the line says which one, and what an earlier command put stays and is said.
#[test]
fn a_requirement_that_stays_missing_refuses_the_run() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    give(&dir, json!([missing(), refuses()]))?;
    let out = install(&machine, &dir, &["--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let cause = format!(
        "kioku: the requirement refuses is still missing after /bin/sh {}/requires/refuses.sh put ran\nhint: the requirement missing was put by this run, and it stays\n",
        text(&dir)
    );
    assert_eq!(out.stderr, cause);
    assert!(
        out.stdout
            .contains("  said | the made-up tool cannot be put here\n"),
        "{out:?}"
    );
    assert!(user.join("put-mark").exists());
    assert!(!state(&user).exists());
    assert!(!claude(&user).exists());

    machine.reset(&["claude"])?;
    let elsewhere = json!({
        "name": "elsewhere",
        "check": [SH, "-c", "exit 1"],
        "install": {ELSEWHERE: [SH, "-c", "exit 0"]}
    });
    give(&dir, json!([elsewhere]))?;
    let before = world(&[&user])?;
    for args in [&[][..], &["--yes"][..]] {
        let out = install(&machine, &dir, args)?;
        assert_eq!(out.code, 1, "{out:?}");
        let cause = format!(
            "kioku: the requirement elsewhere is missing and has no command to put it on {HERE}\n"
        );
        assert_eq!(out.stderr, cause);
        assert_eq!(world(&[&user])?, before);
    }
    Ok(())
}

// R5, R11. An agent that `--only` names and that is not on the machine is put first by the requirement that says it puts its
// program, and is found after, where the installer of OpenCode leaves it; the preview says what would put it and writes nothing.
#[test]
fn an_agent_that_is_not_there_is_put_first() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    give(&dir, json!([agent()]))?;
    let before = world(&[&user])?;
    let out = install(&machine, &dir, &["--only", "opencode"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let line = "require made-up-opencode | missing | would run /bin/sh ";
    assert!(out.stdout.starts_with(line), "{out:?}");
    assert_eq!(world(&[&user])?, before);

    let out = install(&machine, &dir, &["--only", "opencode", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let program = user.join(".opencode/bin/opencode");
    let found = format!("platform opencode | found | program {}\n", text(&program));
    assert!(out.stdout.contains(&found), "{out:?}");
    assert!(opencode(&user).join("skills/review/SKILL.md").exists());
    Ok(())
}

// R6. A requirement for an agent that the run does not take is neither looked at nor put.
#[test]
fn a_requirement_of_an_agent_left_out_is_not_looked_at() -> TestResult {
    let machine = Machine::new(&["claude", "agy"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    let mut theirs = missing();
    if let Some(object) = theirs.as_object_mut() {
        object.insert("agents".to_owned(), json!(["antigravity"]));
    }
    give(&dir, json!([theirs]))?;
    let out = install(&machine, &dir, &["--only", "claude-code", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.stdout.contains("require "), "{out:?}");
    assert!(calls(&user)?.is_empty());
    Ok(())
}

// R7. The manifest keeps the name of each requirement that the run put, and `uninstall` takes no program away: one line says
// their names.
#[test]
fn the_manifest_names_what_was_put_and_uninstall_leaves_it() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    give(&dir, json!([there(), missing()]))?;
    let out = install(&machine, &dir, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let put = manifest(&user)?.get("requirements_put").cloned();
    assert_eq!(put, Some(json!(["missing"])));
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let line = "requirements | left on the machine | missing | uninstall takes no program away\n";
    assert!(out.stdout.contains(line), "{out:?}");
    assert!(user.join("put-mark").exists());
    Ok(())
}

// R8. Run again, every requirement is there and no command that puts runs.
#[test]
fn a_second_run_finds_every_requirement_there() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    give(&dir, json!([there(), missing()]))?;
    let out = install(&machine, &dir, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let first = manifest(&user)?;
    let out = install(&machine, &dir, &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .starts_with("require there | there\nrequire missing | there\ninstall | "),
        "{out:?}"
    );
    assert_eq!(calls(&user)?, vec!["check", "put", "check", "check"]);
    assert_eq!(manifest(&user)?, first);
    Ok(())
}

// R9. A command of a requirement that does not end in time is stopped and counts as missing: a check that hangs says missing,
// and a command that puts and hangs refuses the run. `KIOKU_REQUIRE_DEADLINE` lowers the ten minutes for the test.
#[test]
fn a_command_that_does_not_end_is_stopped() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = package::copy(&machine)?;
    let slow = json!({"name": "slow", "check": ["/bin/sleep", "30"], "install": {HERE: ["/bin/sleep", "30"]}});
    give(&dir, json!([slow]))?;
    let folder = text(&dir);
    let args = ["--agent", "bo", "--package", folder.as_str()];
    let start = Instant::now();
    let out = machine
        .call(&args)
        .var("KIOKU_REQUIRE_DEADLINE", "1")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .starts_with("require slow | missing | would run /bin/sleep 30\n"),
        "{out:?}"
    );
    let mut yes = args.to_vec();
    yes.push("--yes");
    let out = machine
        .call(&yes)
        .var("KIOKU_REQUIRE_DEADLINE", "1")
        .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    let cause = "kioku: the requirement slow is still missing: /bin/sleep 30 did not end in 1 seconds and was stopped\n";
    assert_eq!(out.stderr, cause);
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(!state(&user).exists());
    Ok(())
}

/// A copy of the made-up package whose requirements are `requires`.
fn spoiled(
    machine: &Machine,
    requires: Value,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let dir = package::copy(machine)?;
    give(&dir, requires)?;
    Ok(dir)
}

// R10. A list of requirements that is not right refuses the whole package, with or without `--yes`, with one line that says
// what, before any command runs.
#[test]
fn requirements_that_are_not_right_are_refused_whole() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let check = script("missing.sh", &["check", USER_DIR]);
    let put = json!({HERE: script("missing.sh", &["put", USER_DIR])});
    let with = |field: &str, value: Value| {
        let mut one = missing();
        if let Some(object) = one.as_object_mut() {
            object.insert(field.to_owned(), value);
        }
        json!([one])
    };
    let cases = vec![
        (json!({}), "`requires` is not a list".to_owned()),
        (
            json!([{"check": check, "install": put}]),
            "requires 1 has no text `name`".to_owned(),
        ),
        (
            json!([{"name": "a", "install": put}]),
            "requires 1 has no list of texts `check`".to_owned(),
        ),
        (
            with("check", json!([])),
            "requires 1 has an empty command `check`".to_owned(),
        ),
        (
            with("install", json!({"linux": []})),
            "requires 1 has an empty command `install.linux`".to_owned(),
        ),
        (
            with("install", json!({"beos": ["/bin/true"]})),
            "requires 1 names the system beos, which is not one of linux, macos, windows"
                .to_owned(),
        ),
        (
            with("agents", json!(["cursor"])),
            "unknown platform 'cursor'; the platforms are claude-code, antigravity, opencode"
                .to_owned(),
        ),
        (
            with("provides", json!("cursor")),
            "unknown platform 'cursor'; the platforms are claude-code, antigravity, opencode"
                .to_owned(),
        ),
        (
            json!([missing(), missing()]),
            "two requirements are named missing".to_owned(),
        ),
        (
            with("check", json!(["/bin/test", "-d", AGENT_DIR])),
            "requires 1 has {{agent_dir}} and is not for one agent".to_owned(),
        ),
        (
            json!([{"name": "a", "check": check, "install": put, "agents": ["opencode"], "provides": "opencode"}]),
            "requires 1 has both `agents` and `provides`".to_owned(),
        ),
    ];
    for (requires, what) in cases {
        machine.reset(&["claude"])?;
        let dir = spoiled(&machine, requires)?;
        let before = world(&[&user])?;
        for args in [&[][..], &["--yes"][..]] {
            let out = install(&machine, &dir, args)?;
            assert_eq!(out.code, 1, "{what}: {out:?}");
            let line = format!("kioku: the package in {} is refused: {what}\n", text(&dir));
            assert_eq!(out.stderr, line, "{what}");
            assert!(out.stdout.is_empty(), "{what}: {out:?}");
            assert_eq!(world(&[&user])?, before, "{what}");
        }
    }
    Ok(())
}
