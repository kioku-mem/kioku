//! Who may run `kioku duplicates` and `kioku review`, which drawers they go through and what they say to a command
//! line that is wrong. Both only read.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{memory, read, tied};
use tasks::{ready, run};

const COMMANDS: [&str; 2] = ["duplicates", "review"];

fn pair_in(sandbox: &harness::Sandbox, drawer: &str) -> TestResult {
    memory(
        sandbox,
        "ana",
        drawer,
        "Net mending",
        "Mend the nets on Fridays.",
    )?;
    memory(
        sandbox,
        "bo",
        drawer,
        "Net mending",
        "Mend the nets on Fridays.",
    )?;
    Ok(())
}

// a worker reads with both; with nobody named the command line is wrong and names the variable.
#[test]
fn a_worker_may_look_and_nobody_may_not() -> TestResult {
    let (sandbox, _) = ready()?;
    pair_in(&sandbox, "")?;
    for command in COMMANDS {
        read(&sandbox, "wil", 0, &[command])?;
        let nobody = sandbox.kioku(&[command]).run()?;
        assert_eq!(nobody.code, 2, "{nobody:?}");
        assert!(nobody.all().contains("KIOKU_AGENT"), "{nobody:?}");
        let unknown = run(&sandbox, "zed", &[command])?;
        assert_eq!(unknown.code, 1, "{unknown:?}");
        assert!(unknown.stderr.contains("zed"), "{unknown:?}");
    }
    Ok(())
}

// the folder decides the drawer; a folder of no drawer asks for `--drawer` or `--all`; an agent tied to other
// drawers is told to say its drawer, sees only its own with `--all` and does not know the others.
#[test]
fn the_folder_the_drawer_and_the_agent_tied_to_other_drawers() -> TestResult {
    let (sandbox, app) = ready()?;
    pair_in(&sandbox, "")?;
    pair_in(&sandbox, "app")?;
    tied(&sandbox, "tia", &["app"])?;
    for command in COMMANDS {
        let in_app = sandbox.kioku(&[command]).agent("ana").dir(&app).run()?;
        assert_eq!(in_app.code, 0, "{in_app:?}");
        assert!(in_app.stdout.contains("drawer app"), "{in_app:?}");
        let outside = sandbox
            .kioku(&[command])
            .agent("ana")
            .dir(&sandbox.outside())
            .run()?;
        assert_eq!(outside.code, 1, "{outside:?}");
        assert!(
            outside.stderr.contains("--drawer") && outside.stderr.contains("--all"),
            "{outside:?}"
        );
        let here = read(&sandbox, "tia", 1, &[command])?;
        assert!(here.stderr.contains("--drawer"), "{here:?}");
        let theirs = read(&sandbox, "tia", 1, &[command, "--drawer", "home"])?;
        assert!(
            theirs.stderr.contains("unknown drawer 'home'"),
            "{theirs:?}"
        );
        let own = read(&sandbox, "tia", 0, &[command, "--drawer", "app"])?;
        assert!(own.stdout.contains("drawer app"), "{own:?}");
        let every = read(&sandbox, "tia", 0, &[command, "--all"])?;
        assert!(every.stdout.contains("| drawer app"), "{every:?}");
        assert!(!every.stdout.contains("| drawer home"), "{every:?}");
        let nobody = read(&sandbox, "ana", 1, &[command, "--drawer", "nope"])?;
        assert!(nobody.stderr.contains("nope"), "{nobody:?}");
    }
    Ok(())
}

// a command line that is wrong is refused with code 2 and the option it names, and writes nothing.
#[test]
fn a_wrong_command_line_is_refused_and_names_the_option() -> TestResult {
    let (sandbox, _) = ready()?;
    for command in COMMANDS {
        let wrong: [(&[&str], &str); 8] = [
            (&["--all", "--drawer", "app"], "--all"),
            (&["--limit", "0"], "--limit"),
            (&["--limit", "x"], "--limit"),
            (&["--limit", "1001"], "--limit"),
            (&["--limit"], "--limit"),
            (&["--bogus"], "bogus"),
            (&["somewhere"], "usage"),
            (&["--days", "3"], "--days"),
        ];
        for (extra, word) in wrong {
            let mut args = vec![command];
            args.extend_from_slice(extra);
            let out = read(&sandbox, "ana", 2, &args)?;
            assert!(out.stderr.contains(word), "{args:?}: {out:?}");
        }
    }
    Ok(())
}

// a language that the program does not know stops both commands, tells where it is set and writes nothing.
#[test]
fn a_language_the_program_does_not_know_stops_both() -> TestResult {
    let (sandbox, _) = ready()?;
    sandbox
        .raw()?
        .execute_batch("UPDATE meta SET value = 'klingon' WHERE key = 'language'")?;
    for command in COMMANDS {
        let out = read(&sandbox, "ana", 1, &[command])?;
        assert!(out.stderr.contains("kioku admin language"), "{out:?}");
        let tasks = read(&sandbox, "ana", 1, &[command, "--all"])?;
        assert!(tasks.stderr.contains("kioku admin language"), "{tasks:?}");
    }
    let tasks = read(&sandbox, "ana", 1, &["duplicates", "--tasks"])?;
    assert!(tasks.stderr.contains("kioku admin language"), "{tasks:?}");
    Ok(())
}

// a drawer that an agent tied to other drawers does not see is answered word for word as a drawer that does not
// exist, and the list of the drawers it sees holds only its own.
#[test]
fn a_hidden_drawer_is_answered_as_one_that_does_not_exist() -> TestResult {
    let (sandbox, _) = ready()?;
    pair_in(&sandbox, "")?;
    pair_in(&sandbox, "app")?;
    tied(&sandbox, "tia", &["app"])?;
    for command in COMMANDS {
        let hidden = read(&sandbox, "tia", 1, &[command, "--drawer", "home"])?;
        let missing = read(&sandbox, "tia", 1, &[command, "--drawer", "zzz"])?;
        assert_eq!(
            hidden.stderr.replace("home", "zzz"),
            missing.stderr,
            "{command}"
        );
        assert!(
            missing.stderr.ends_with("the drawers you see: app\n"),
            "{missing:?}"
        );
    }
    Ok(())
}
