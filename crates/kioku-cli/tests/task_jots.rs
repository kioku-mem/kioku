//! `kioku jot --task`: a jot belongs to its task, takes the drawer of the task, says so when it is left and when it
//! is found, and the database defends it even when it is written without the program.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, open, opened_id, ready, run, said, snapshot, text};

// a jot left in a task falls in the drawer of the task, wherever it is left from, with the task in the answer where
// a loose jot says `loose`; a worker leaves it and any agent leaves it too.
#[test]
fn a_jot_left_in_a_task_takes_its_drawer_and_says_its_task() -> TestResult {
    let (sandbox, app) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let engine = sandbox
        .kioku(&["open", "--why", "It does not start", "Tune the engine"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let engine = opened_id(&engine);
    let first = said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &fence, "The primer is in the shed"],
    )?;
    assert_eq!(
        first.stdout,
        format!("jotted #1 | drawer home | task {fence} | unverified\n")
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT task || '|' || drawer || '|' || author || '|' || state FROM jot WHERE id = 1"
        )?,
        format!("{fence}|home|wil|unverified")
    );
    let outside = sandbox
        .kioku(&["jot", "--task", &engine, "The plugs are worn"])
        .agent("wil")
        .dir(&sandbox.outside())
        .run()?;
    assert!(
        outside
            .stdout
            .starts_with("jotted #2 | drawer app | task app-"),
        "{outside:?}"
    );
    let same = said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &fence, "--drawer", "home", "Same drawer"],
    )?;
    assert!(
        same.stdout.contains(&format!("| task {fence} |")),
        "{same:?}"
    );
    let loose = said(&sandbox, "wil", 0, &["jot", "A loose jot"])?;
    assert_eq!(
        loose.stdout,
        "jotted #4 | drawer home | loose | unverified\n"
    );
    let agent = said(
        &sandbox,
        "bo",
        0,
        &["jot", "--task", &fence, "An agent jots too"],
    )?;
    assert!(
        agent.stdout.contains(&format!("| task {fence} |")),
        "{agent:?}"
    );
    Ok(())
}

// another drawer is refused with the task and its drawer, a task that is not there with its id, an empty text is a
// usage error; a refusal writes nothing.
#[test]
fn a_jot_in_a_task_refuses_what_does_not_fit_and_writes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let before = snapshot(&sandbox)?;
    let jots = count(&sandbox, "SELECT count(*) FROM jot")?;
    let wrong = said(
        &sandbox,
        "wil",
        1,
        &["jot", "--task", &fence, "--drawer", "app", "Wrong drawer"],
    )?;
    assert!(
        wrong.stderr.contains(&fence) && wrong.stderr.contains("home"),
        "{wrong:?}"
    );
    let missing = said(
        &sandbox,
        "wil",
        1,
        &["jot", "--task", "home-zzzz", "No such task"],
    )?;
    assert!(missing.stderr.contains("home-zzzz"), "{missing:?}");
    let empty = said(&sandbox, "wil", 2, &["jot", "--task", &fence, "   "])?;
    assert!(empty.stderr.contains("empty"), "{empty:?}");
    assert_eq!(snapshot(&sandbox)?, before);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM jot")?, jots);
    Ok(())
}

// in a task of the personal drawer a jot is left by who writes in the personal drawer; a tied agent does not see a
// task of another drawer.
#[test]
fn who_may_jot_in_a_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let private = run(
        &sandbox,
        "kai",
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "Private",
            "A private chore",
        ],
    )?;
    let chore = opened_id(&private);
    let denied = said(
        &sandbox,
        "wil",
        1,
        &["jot", "--task", &chore, "Not allowed"],
    )?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    assert!(!denied.stderr.contains("--drawer"), "{denied:?}");
    let allowed = said(&sandbox, "kai", 0, &["jot", "--task", &chore, "Allowed"])?;
    assert!(
        allowed
            .stdout
            .starts_with("jotted #1 | drawer personal | task "),
        "{allowed:?}"
    );
    let tied = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    let seen = said(
        &sandbox,
        "tia",
        1,
        &["jot", "--task", &fence, "From a tied agent"],
    )?;
    assert!(seen.stderr.contains(&fence), "{seen:?}");
    Ok(())
}

// the jot says its task when it is found, after its drawer and before its job; a loose jot says none.
#[test]
fn a_jot_says_its_task_when_it_is_found() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let job = sandbox
        .kioku(&["jot", "--task", &fence, "kappa jot in the fence task"])
        .agent("wil")
        .run()?;
    assert_eq!(job.code, 0, "{job:?}");
    said(&sandbox, "wil", 0, &["jot", "kappa loose jot"])?;
    let found = said(&sandbox, "ana", 0, &["search", "kappa"])?;
    let line = |number: &str| {
        found
            .stdout
            .lines()
            .find(|line| line.starts_with(&format!("jot #{number} |")))
            .unwrap_or_default()
            .to_owned()
    };
    assert!(
        line("1").ends_with(&format!("| drawer home | task {fence}")),
        "{found:?}"
    );
    assert!(line("2").ends_with("| drawer home"), "{found:?}");
    Ok(())
}

// the database refuses a jot written without the program when its task is not there, when the drawer is not the
// one of the task, and when someone moves it to another task or to none; a jot that is well formed enters.
#[test]
fn the_database_defends_the_task_of_a_jot() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &fence, "A first jot"],
    )?;
    let raw = sandbox.raw()?;
    let refused = |sql: &str, reason: &str| {
        let message = raw
            .execute_batch(sql)
            .err()
            .map_or_default(|error| error.to_string());
        assert!(message.contains(reason), "{sql}: {message}");
    };
    refused(
        "INSERT INTO jot (drawer, author, text, task) VALUES ('home', 'wil', 'by hand', 'home-zzzz')",
        "unknown task",
    );
    refused(
        &format!(
            "INSERT INTO jot (drawer, author, text, task) VALUES ('app', 'wil', 'by hand', '{fence}')"
        ),
        "drawer of its task",
    );
    refused(
        "UPDATE jot SET task = NULL WHERE id = 1",
        "the task of a jot cannot change",
    );
    refused(
        &format!("UPDATE jot SET task = '{roof}' WHERE id = 1"),
        "the task of a jot cannot change",
    );
    raw.execute_batch(&format!(
        "INSERT INTO jot (drawer, author, text, task) VALUES ('home', 'wil', 'by hand and valid', '{fence}')"
    ))?;
    Ok(())
}
