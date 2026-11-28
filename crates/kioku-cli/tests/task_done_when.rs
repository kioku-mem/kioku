//! The done-when of a task: it is said when the task is opened or in an edit with its reason, `show` tells it, the
//! history keeps what it said before, and whoever edits a task is the one who changes it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, open, opened_id, ready, refused, run, said, take, text};

const ROD: &str = "The gate swings free";

fn has_line(stdout: &str, line: &str) -> bool {
    stdout.lines().any(|found| found == line)
}

fn open_with_rod(
    sandbox: &harness::Sandbox,
    title: &str,
    rod: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "The gate sags",
            "--done-when",
            rod,
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

// a task opens with a done-when that `show` tells in one line; one without it has no such line; the database keeps it.
#[test]
fn a_task_opens_with_a_done_when_and_show_tells_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_with_rod(&sandbox, "Hang the gate", ROD)?;
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        has_line(&shown.stdout, &format!("done when: {ROD}")),
        "{shown:?}"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT done_when FROM task WHERE id = '{id}'")
        )?,
        ROD
    );
    let plain = open(&sandbox, "ana", "Paint the shed")?;
    let shown = said(&sandbox, "ana", 0, &["show", &plain])?;
    assert!(!shown.stdout.contains("done when:"), "{shown:?}");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT done_when FROM task WHERE id = '{plain}'")
        )?,
        "-"
    );
    Ok(())
}

// a done-when is a sentence: blank or longer than 300 letters is a badly written command, and no task is opened.
#[test]
fn a_blank_or_long_done_when_opens_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--why",
            "x",
            "--done-when",
            "   ",
            "--",
            "Blank rod",
        ],
    )?;
    let long = "x".repeat(301);
    let out = refused(
        &sandbox,
        "ana",
        2,
        &["open", "--why", "x", "--done-when", &long, "--", "Long rod"],
    )?;
    assert!(out.stderr.contains("300"), "{out:?}");
    let fits = "x".repeat(300);
    open_with_rod(&sandbox, "Rod that fits", &fits)?;
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task")?,
        1,
        "only the task with a rod that fits was opened"
    );
    Ok(())
}

// an edit puts or changes the done-when, with its reason: the answer names the field and says what it said before
// and says now, and the history keeps both and the reason.
#[test]
fn an_edit_puts_and_changes_the_done_when_and_the_history_keeps_what_it_said() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Paint the shed")?;
    let put = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--done-when",
            "The shed is red",
            "--reason",
            "A way to know it is done",
        ],
    )?;
    assert_eq!(
        put.stdout.lines().next(),
        Some(format!("edited {id} | done-when").as_str())
    );
    assert!(has_line(&put.stdout, "done when was: none"), "{put:?}");
    assert!(
        has_line(&put.stdout, "done when now: The shed is red"),
        "{put:?}"
    );
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        has_line(&shown.stdout, "done when: The shed is red"),
        "{shown:?}"
    );
    let changed = said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &id,
            "--done-when",
            "The shed is red and dry",
            "--reason",
            "Dry too",
        ],
    )?;
    assert!(
        has_line(&changed.stdout, "done when was: The shed is red"),
        "{changed:?}"
    );
    assert!(
        has_line(&changed.stdout, "done when now: The shed is red and dry"),
        "{changed:?}"
    );
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    let lines: Vec<&str> = history
        .stdout
        .lines()
        .filter(|line| line.contains("| edited |"))
        .collect();
    assert_eq!(lines.len(), 2, "{history:?}");
    assert!(
        lines.iter().any(|line| line
            .contains("| ana | edited | done-when: none -> \"The shed is red\"")
            && line.contains("reason: A way to know it is done")),
        "{history:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains(
            "| bo | edited | done-when: \"The shed is red\" -> \"The shed is red and dry\""
        ) && line.ends_with("reason: Dry too")),
        "{history:?}"
    );
    // with other fields the done-when comes after the name, as the last one that is not the pinned memory
    let both = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--done-when",
            "The barn is red",
            "--name",
            "Barn",
            "--title",
            "Paint the barn",
            "--reason",
            "Both",
        ],
    )?;
    assert_eq!(
        both.stdout.lines().next(),
        Some(format!("edited {id} | title, name, done-when").as_str())
    );
    Ok(())
}

// what does not fit an edit of the done-when writes nothing: the same one is no change, a blank or long one and a
// missing reason are badly written, it does not go with a handover, and it cannot be taken away.
#[test]
fn an_edit_of_the_done_when_that_does_not_fit_writes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_with_rod(&sandbox, "Hang the gate", ROD)?;
    let same = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &id, "--done-when", ROD, "--reason", "The same"],
    )?;
    assert!(same.stderr.contains("already"), "{same:?}");
    refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--done-when", "   ", "--reason", "Blank"],
    )?;
    let long = "x".repeat(301);
    refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--done-when", &long, "--reason", "Long"],
    )?;
    let no_reason = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--done-when", "Something else"],
    )?;
    assert!(no_reason.stderr.contains("--reason"), "{no_reason:?}");
    let with_for = refused(
        &sandbox,
        "ana",
        2,
        &[
            "edit",
            &id,
            "--for",
            "bo",
            "--done-when",
            "Mixed",
            "--reason",
            "With a handover",
        ],
    )?;
    assert!(with_for.stderr.contains("--for"), "{with_for:?}");
    let nothing = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--reason", "Nothing to change"],
    )?;
    assert!(nothing.stderr.contains("--done-when"), "{nothing:?}");
    assert!(nothing.stderr.contains("--title"), "{nothing:?}");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT done_when FROM task WHERE id = '{id}'")
        )?,
        ROD
    );
    Ok(())
}

// whoever may edit a task changes its done-when: the one nobody holds, anybody who writes in its drawer; the one an
// agent holds, only that agent; never a closed one, a worker or an agent who does not see the task.
#[test]
fn whoever_edits_a_task_changes_its_done_when() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open_with_rod(&sandbox, "Hang the gate", ROD)?;
    take(&sandbox, "ana", &id)?;
    let held = refused(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &id,
            "--done-when",
            "Mine now",
            "--reason",
            "Not mine",
        ],
    )?;
    assert!(held.stderr.contains("held by ana"), "{held:?}");
    assert!(held.stderr.contains("kioku note"), "{held:?}");
    let worker = refused(
        &sandbox,
        "wil",
        1,
        &[
            "edit",
            &id,
            "--done-when",
            "By a worker",
            "--reason",
            "A worker",
        ],
    )?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let nobody = sandbox
        .kioku(&["edit", &id, "--done-when", "Nobody", "--reason", "No agent"])
        .run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--done-when",
            "Held and edited",
            "--reason",
            "Mine",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &id, "--abandoned", "--reason", "No gate"],
    )?;
    let closed = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &id, "--done-when", "Too late", "--reason", "Closed"],
    )?;
    assert!(closed.stderr.contains("kioku reopen"), "{closed:?}");
    Ok(())
}

// what a person writes in a done-when is data: a line break shows escaped and never fakes another line.
#[test]
fn a_line_break_in_a_done_when_does_not_fake_a_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Hang the gate")?;
    let odd = "Swings\nfake | ana | edited";
    let edited = said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--done-when", odd, "--reason", "An odd rod"],
    )?;
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    for out in [&edited, &shown, &history] {
        assert!(
            !out.stdout.lines().any(|line| line.starts_with("fake")),
            "{out:?}"
        );
    }
    let opened = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--why",
            "x",
            "--done-when",
            "A\nfake: line",
            "--",
            "Another gate",
        ],
    )?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let other = opened_id(&opened);
    let shown = said(&sandbox, "ana", 0, &["show", &other])?;
    assert!(
        !shown.stdout.lines().any(|line| line.starts_with("fake")),
        "{shown:?}"
    );
    Ok(())
}
