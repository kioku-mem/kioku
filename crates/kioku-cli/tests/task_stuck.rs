//! The stuck mark: `kioku stuck` says what a task lacks to go on and takes the mark away. It is a mark and not a
//! state; `show` tells it, a parent marks the child that carries it, and the history keeps both things.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, open, open_child, ready, refused, run, said, take, text};

const LACK: &str = "The tiles from the supplier";

fn has_line(stdout: &str, line: &str) -> bool {
    stdout.lines().any(|found| found == line)
}

fn stuck_of(sandbox: &harness::Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT stuck FROM task WHERE id = '{id}'"),
    )
}

// marking a task says what it lacks, in the first line; `show` tells it and a task without a mark has no such line;
// the state and who holds the task do not move.
#[test]
fn a_task_is_marked_stuck_with_what_it_lacks_and_its_state_does_not_move() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Lay the tiles")?;
    let plain = open(&sandbox, "ana", "Paint the shed")?;
    let marked = said(&sandbox, "ana", 0, &["stuck", &id, "--missing", LACK])?;
    assert_eq!(marked.stdout, format!("stuck {id} | missing: {LACK}\n"));
    assert_eq!(stuck_of(&sandbox, &id)?, LACK);
    assert_eq!(tasks::state(&sandbox, &id)?, "open -");
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        has_line(&shown.stdout, &format!("stuck: {LACK}")),
        "{shown:?}"
    );
    let other = said(&sandbox, "ana", 0, &["show", &plain])?;
    assert!(!other.stdout.contains("stuck:"), "{other:?}");
    // taking and parking leave the mark where it was
    take(&sandbox, "ana", &id)?;
    assert_eq!(tasks::state(&sandbox, &id)?, "active ana");
    said(
        &sandbox,
        "ana",
        0,
        &["park", &id, "--note", "Waiting for the supplier"],
    )?;
    assert_eq!(tasks::state(&sandbox, &id)?, "parked ana");
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        has_line(&shown.stdout, &format!("stuck: {LACK}")),
        "{shown:?}"
    );
    Ok(())
}

// another mark replaces the one the task has; the same one is no change; clearing says so and the task keeps its state.
#[test]
fn a_mark_is_replaced_cleared_and_never_repeated() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Lay the tiles")?;
    said(&sandbox, "ana", 0, &["stuck", &id, "--missing", LACK])?;
    let same = refused(&sandbox, "ana", 1, &["stuck", &id, "--missing", LACK])?;
    assert!(same.stderr.contains("already"), "{same:?}");
    let second = said(
        &sandbox,
        "ana",
        0,
        &["stuck", &id, "--missing", "A second supplier"],
    )?;
    assert_eq!(
        second.stdout,
        format!("stuck {id} | missing: A second supplier\n")
    );
    assert_eq!(stuck_of(&sandbox, &id)?, "A second supplier");
    let cleared = said(&sandbox, "ana", 0, &["stuck", &id, "--clear"])?;
    assert_eq!(cleared.stdout, format!("unstuck {id}\n"));
    assert_eq!(stuck_of(&sandbox, &id)?, "-");
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(!shown.stdout.contains("stuck:"), "{shown:?}");
    let again = refused(&sandbox, "ana", 1, &["stuck", &id, "--clear"])?;
    assert!(again.stderr.contains("not stuck"), "{again:?}");
    assert_eq!(tasks::state(&sandbox, &id)?, "open -");
    Ok(())
}

// the history gains a line for each marking and for each clearing, and the events are called stuck and unstuck.
#[test]
fn the_history_keeps_each_marking_and_each_clearing() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Lay the tiles")?;
    said(&sandbox, "ana", 0, &["stuck", &id, "--missing", LACK])?;
    said(&sandbox, "ana", 0, &["stuck", &id, "--clear"])?;
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    let marked = format!("| ana | stuck | missing: {LACK}");
    assert!(
        history.stdout.lines().any(|line| line.contains(&marked)),
        "{history:?}"
    );
    assert!(
        history
            .stdout
            .lines()
            .any(|line| line.ends_with("| ana | unstuck")),
        "{history:?}"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM event WHERE task = '{id}' AND action = 'stuck'")
        )?,
        1
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM event WHERE task = '{id}' AND action = 'unstuck'")
        )?,
        1
    );
    Ok(())
}

// the parent marks the child that carries a mark, at the end of its line, after the word that says it is a debt.
#[test]
fn a_parent_marks_the_child_that_is_stuck() -> TestResult {
    let (sandbox, _) = ready()?;
    let parent = open(&sandbox, "ana", "Fix the roof")?;
    let stuck = open_child(&sandbox, "ana", &parent, "Lay the tiles")?;
    let free = open_child(&sandbox, "ana", &parent, "Order the paint")?;
    let owed = said(
        &sandbox,
        "ana",
        0,
        &[
            "open", "--parent", &parent, "--debt", "--why", "Owed", "--", "Sweep up",
        ],
    )?;
    let owed = tasks::opened_id(&owed);
    said(&sandbox, "ana", 0, &["stuck", &stuck, "--missing", LACK])?;
    said(
        &sandbox,
        "ana",
        0,
        &["stuck", &owed, "--missing", "A broom"],
    )?;
    let shown = said(&sandbox, "ana", 0, &["show", &parent])?;
    assert!(
        has_line(
            &shown.stdout,
            &format!("child {stuck} | open | Lay the tiles | stuck: {LACK}")
        ),
        "{shown:?}"
    );
    assert!(
        has_line(
            &shown.stdout,
            &format!("child {owed} | open | Sweep up | debt | stuck: A broom")
        ),
        "{shown:?}"
    );
    assert!(
        has_line(
            &shown.stdout,
            &format!("child {free} | open | Order the paint")
        ),
        "{shown:?}"
    );
    Ok(())
}

// what the command does not fit is badly written, and writes nothing: no option, both options, a blank text, a text
// longer than a sentence.
#[test]
fn a_marking_without_what_is_missing_is_badly_written() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Lay the tiles")?;
    let neither = refused(&sandbox, "ana", 2, &["stuck", &id])?;
    assert!(
        neither.stderr.contains("--missing") && neither.stderr.contains("--clear"),
        "{neither:?}"
    );
    let both = refused(
        &sandbox,
        "ana",
        2,
        &["stuck", &id, "--missing", "Tiles", "--clear"],
    )?;
    assert!(
        both.stderr.contains("--missing") && both.stderr.contains("--clear"),
        "{both:?}"
    );
    refused(&sandbox, "ana", 2, &["stuck", &id, "--missing", "   "])?;
    let long = "x".repeat(301);
    let toolong = refused(&sandbox, "ana", 2, &["stuck", &id, "--missing", &long])?;
    assert!(toolong.stderr.contains("300"), "{toolong:?}");
    refused(&sandbox, "ana", 2, &["stuck", "--missing", "Tiles"])?;
    assert_eq!(stuck_of(&sandbox, &id)?, "-");
    let fits = "x".repeat(300);
    said(&sandbox, "ana", 0, &["stuck", &id, "--missing", &fits])?;
    Ok(())
}

// who may mark: whoever may edit; the task nobody holds, any agent that writes in its drawer; the one an agent
// holds, only that agent; never a closed one, a worker, nobody, a task that does not exist or one the agent does not see.
#[test]
fn whoever_edits_a_task_marks_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let id = open(&sandbox, "ana", "Lay the tiles")?;
    said(
        &sandbox,
        "bo",
        0,
        &["stuck", &id, "--missing", "Marked by another"],
    )?;
    take(&sandbox, "ana", &id)?;
    let held = refused(&sandbox, "bo", 1, &["stuck", &id, "--missing", "Not mine"])?;
    assert!(held.stderr.contains("held by ana"), "{held:?}");
    assert!(held.stderr.contains("kioku note"), "{held:?}");
    let held_clear = refused(&sandbox, "bo", 1, &["stuck", &id, "--clear"])?;
    assert!(held_clear.stderr.contains("held by ana"), "{held_clear:?}");
    let worker = refused(
        &sandbox,
        "wil",
        1,
        &["stuck", &id, "--missing", "By a worker"],
    )?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let nobody = sandbox
        .kioku(&["stuck", &id, "--missing", "Nobody"])
        .run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    let tied = refused(
        &sandbox,
        "tia",
        1,
        &["stuck", &id, "--missing", "From a tied agent"],
    )?;
    assert!(!tied.all().contains("Lay the tiles"), "{tied:?}");
    let missing = refused(
        &sandbox,
        "ana",
        1,
        &["stuck", "home-zzzz", "--missing", "No such task"],
    )?;
    assert!(missing.stderr.contains("home-zzzz"), "{missing:?}");
    assert_eq!(stuck_of(&sandbox, &id)?, "Marked by another");
    Ok(())
}

// a closed task is not marked and its mark is not cleared: the way is to reopen it.
#[test]
fn a_closed_task_is_not_marked_and_the_way_is_reopening() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Lay the tiles")?;
    said(&sandbox, "ana", 0, &["stuck", &id, "--missing", LACK])?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &id, "--abandoned", "--reason", "No tiles needed"],
    )?;
    let marking = refused(&sandbox, "ana", 1, &["stuck", &id, "--missing", "Too late"])?;
    assert!(marking.stderr.contains("kioku reopen"), "{marking:?}");
    let clearing = refused(&sandbox, "ana", 1, &["stuck", &id, "--clear"])?;
    assert!(clearing.stderr.contains("kioku reopen"), "{clearing:?}");
    assert_eq!(stuck_of(&sandbox, &id)?, LACK);
    Ok(())
}

// what a person writes as the missing part is data: a line break shows escaped and never fakes another line.
#[test]
fn a_line_break_in_what_is_missing_does_not_fake_a_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let parent = open(&sandbox, "ana", "Fix the roof")?;
    let child = open_child(&sandbox, "ana", &parent, "Lay the tiles")?;
    let marked = run(
        &sandbox,
        "ana",
        &["stuck", &child, "--missing", "Odd\nfake | ana | stuck"],
    )?;
    assert_eq!(marked.code, 0, "{marked:?}");
    for args in [
        ["show", child.as_str()],
        ["show", parent.as_str()],
        ["history", child.as_str()],
    ] {
        let out = said(&sandbox, "bo", 0, &args)?;
        assert!(
            !out.stdout.lines().any(|line| line.starts_with("fake")),
            "{out:?}"
        );
    }
    assert!(
        !marked.stdout.lines().any(|line| line.starts_with("fake")),
        "{marked:?}"
    );
    Ok(())
}
