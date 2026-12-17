//! The checks of a package: after `kioku admin install --package <folder> --yes` has written everything, it runs each check that
//! the list declares for the tools of the run, says one line for each, reads back the files of settings that it wrote, and ends
//! with a status that is not 0 when a check failed. Each test starts the executable from outside, with a throwaway `HOME` and a
//! copy of the made-up package of `tests/fixtures/answers`.
#![cfg(unix)]

#[path = "support/answers.rs"]
mod answers;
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

use answers::{ZEB, check, checks, copy, filled, greets, install, set};
use harness::TestResult;
use machine::{Machine, text};
use package::claude;
use serde_json::json;
use std::time::{Duration, Instant};
use undo::state;

const NAME_ZEB: &str = "name=Zebulon";
/// The status of a run whose checks did not all pass.
const FAILED: i32 = 5;

// A7, A8. The preview says which checks the run would run; with `--yes`, after the write, each check of the tools of the run
// runs with its input, and one line says whether it passed, with what was wanted and what came out. A check of a tool that
// the run does not take does not run.
#[test]
fn the_checks_run_after_the_write_and_say_how_each_went() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    let mut echoes = check(
        "echoes",
        &["/bin/sh", "-c", "read -r a; echo \"got $a\"; echo oops >&2"],
        0,
    );
    if let Some(object) = echoes.as_object_mut() {
        object.insert("input".to_owned(), json!("word\n"));
        object.insert("contains".to_owned(), json!("got word"));
        object.insert("lacks".to_owned(), json!("fail"));
    }
    let mut elsewhere = check("elsewhere", &["/bin/false"], 0);
    if let Some(object) = elsewhere.as_object_mut() {
        object.insert("agents".to_owned(), json!(["opencode"]));
    }
    checks(&dir, json!([greets()?, echoes, elsewhere]))?;
    let real = text(&std::fs::canonicalize(&dir)?);
    let out = install(&machine, &dir, &["--answer", NAME_ZEB])?;
    assert_eq!(out.code, 0, "{out:?}");
    let would = format!(
        "check greets | would run /bin/sh {real}/checks/greet.sh {}/greeter/greeter.md\ncheck echoes | would run /bin/sh -c read -r a; echo \"got $a\"; echo oops >&2\nnothing was changed: add --yes to do it\n",
        text(&claude(&user))
    );
    assert!(out.stdout.ends_with(&would), "{out:?}");

    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let ran = format!(
        "check greets | passed | wanted status 0, with \"Greet\" | got status 0 | said hello: Greet {ZEB} in en.\ncheck echoes | passed | wanted status 0, with \"got word\", without \"fail\" | got status 0 | said got word\\noops\nread back | in place | 1 entries of the package in 1 files of settings\nchecks | passed 3 | failed 0\n"
    );
    assert!(out.stdout.ends_with(&ran), "{out:?}");
    assert!(!out.stdout.contains("elsewhere"), "{out:?}");
    Ok(())
}

// A8, A9. A check that fails, by its status, by a text that its output has, or by not ending in time, leaves what was
// installed; the last line counts the checks that failed, and the run ends with a status that is not 0 and not a refusal.
#[test]
fn a_check_that_fails_leaves_the_install_and_the_run_says_how_many() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    let status = check("status", &["/bin/sh", "-c", "echo nope; exit 3"], 0);
    let mut lacks = check("lacks", &["/bin/sh", "-c", "echo an error here"], 0);
    if let Some(object) = lacks.as_object_mut() {
        object.insert("lacks".to_owned(), json!("error"));
    }
    let slow = check("slow", &["/bin/sleep", "30"], 0);
    checks(&dir, json!([greets()?, status, lacks, slow]))?;
    let folder = text(&dir);
    let args = [
        "--agent",
        "bo",
        "--package",
        folder.as_str(),
        "--answer",
        NAME_ZEB,
        "--yes",
    ];
    let start = Instant::now();
    let out = machine.call(&args).var("KIOKU_CHECK_DEADLINE", "1").run()?;
    assert_eq!(out.code, FAILED, "{out:?}");
    let lines = [
        "check status | failed | wanted status 0 | got status 3 | said nope\n",
        "check lacks | failed | wanted status 0, without \"error\" | got status 0 | said an error here\n",
        "check slow | failed | wanted status 0 | got no status: it did not end in 1 seconds and was stopped | said nothing\n",
    ];
    for line in lines {
        assert!(out.stdout.contains(line), "{line}: {out:?}");
    }
    assert!(
        out.stdout.ends_with("checks | passed 2 | failed 3\n"),
        "{out:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(filled(&user).exists());
    assert!(state(&user).join("install.json").exists());
    Ok(())
}

// A10. After the checks, the files of settings that the run wrote are read back from the disk, and an entry of the package that
// is not where it has to be counts as a check that failed.
#[test]
fn the_settings_are_read_back_and_a_missing_entry_fails() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    let mut spoils = check(
        "spoils",
        &[
            "/bin/sh",
            "-c",
            "echo '{}' > \"$0\"",
            "{{agent_dir}}/settings.json",
        ],
        0,
    );
    if let Some(object) = spoils.as_object_mut() {
        object.insert("agents".to_owned(), json!(["claude-code"]));
    }
    checks(&dir, json!([spoils]))?;
    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, FAILED, "{out:?}");
    let settings = text(&claude(&user).join("settings.json"));
    let tail = format!(
        "check spoils | passed | wanted status 0 | got status 0 | said nothing\nread back | failed | {settings} | lacks key env.GREETER_LANGUAGE\nchecks | passed 1 | failed 1\n"
    );
    assert!(out.stdout.ends_with(&tail), "{out:?}");
    Ok(())
}

// A12. What a command of a requirement or of a check writes comes out with its letters as they are; a control character is
// still written as an escape.
#[test]
fn what_a_command_says_keeps_its_letters() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let dir = copy(&machine)?;
    let words = "the caf\u{e9} \u{1b}[31m is open";
    let shown = "the caf\u{e9} \\u{1b}[31m is open";
    let says = json!({
        "name": "says",
        "check": ["/bin/sh", "-c", "test -f \"$0\"", "{{user_dir}}/said"],
        "install": {std::env::consts::OS: ["/bin/sh", "-c", "printf '%s\\n' \"$1\"; : > \"$0\"", "{{user_dir}}/said", words]}
    });
    set(&dir, ("", None), "requires", json!([says]))?;
    let mut tells = check(
        "tells",
        &["/bin/sh", "-c", "printf '%s\\n' \"$0\"", words],
        0,
    );
    if let Some(object) = tells.as_object_mut() {
        object.insert("contains".to_owned(), json!("caf\u{e9}"));
    }
    checks(&dir, json!([tells]))?;
    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains(&format!("  said | {shown}\n")),
        "{out:?}"
    );
    let line = format!(
        "check tells | passed | wanted status 0, with \"caf\u{e9}\" | got status 0 | said {shown}\n"
    );
    assert!(out.stdout.contains(&line), "{out:?}");
    Ok(())
}
