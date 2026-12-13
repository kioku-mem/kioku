//! An agreement of the notes of a session, when the session has a task, is also one current memory of that task, one
//! for each key: a new text replaces it without piling up, the same text does nothing, and a pending line never
//! becomes a memory. A worker and a caller with no agent write no memory, and a memory that cannot be written does
//! not stop the notes.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use sessions::{go, said_in};
use tasks::{count, open, ready, text};

fn current(sandbox: &harness::Sandbox, task: &str) -> Result<i64, Box<dyn std::error::Error>> {
    count(
        sandbox,
        &format!("SELECT count(*) FROM memory WHERE task = '{task}' AND state = 'current'"),
    )
}

// with a task taken, an agreement is a current memory of that task, of the type task, owned by the caller and
// titled with its key and the start of the session; a new text replaces it, the same text does nothing.
#[test]
fn an_agreement_is_a_memory_of_the_task_taken() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "abcdefghijkl", 0, &["take", &task])?;
    let first = said_in(
        &sandbox,
        "ana",
        "abcdefghijkl",
        0,
        &["session", "agree", "month", "The month sits on the left"],
    )?;
    let lines: Vec<&str> = first.stdout.lines().collect();
    assert_eq!(
        lines.first(),
        Some(&"noted month | agreement | 1 of 8 | session abcdefghijkl")
    );
    assert!(
        lines
            .get(1)
            .is_some_and(|l| l.starts_with("memory #") && l.ends_with(&format!(" | task {task}"))),
        "{first:?}"
    );
    assert_eq!(lines.len(), 2, "{first:?}");
    let row = text(
        &sandbox,
        &format!(
            "SELECT body || '|' || kind || '|' || owner || '|' || title FROM memory WHERE task = '{task}' AND state = 'current'"
        ),
    )?;
    assert_eq!(
        row,
        "The month sits on the left|task|ana|Session agreement: month (abcdefgh)"
    );
    let changed = said_in(
        &sandbox,
        "ana",
        "abcdefghijkl",
        0,
        &["session", "agree", "month", "The month sits on the right"],
    )?;
    let line = changed
        .stdout
        .lines()
        .find(|l| l.starts_with("memory #"))
        .unwrap_or_default();
    assert!(
        line.contains(&format!(" | task {task} | supersedes #")),
        "{changed:?}"
    );
    assert_eq!(current(&sandbox, &task)?, 1);
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT body FROM memory WHERE task = '{task}' AND state = 'current'")
        )?,
        "The month sits on the right"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{task}'")
        )?,
        2
    );
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM supersession WHERE reason = 'The agreement changed'"
        )?,
        1
    );
    let same = said_in(
        &sandbox,
        "ana",
        "abcdefghijkl",
        0,
        &["session", "agree", "month", "The month sits on the right"],
    )?;
    assert!(
        same.stdout.contains(&format!(" | task {task} | unchanged")),
        "{same:?}"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{task}'")
        )?,
        2
    );
    said_in(
        &sandbox,
        "ana",
        "abcdefghijkl",
        0,
        &["session", "agree", "tone", "Plain tone"],
    )?;
    assert_eq!(current(&sandbox, &task)?, 2);
    Ok(())
}

// a pending line stays in the notes; the same key in another session has its own memory.
#[test]
fn a_pending_line_is_not_a_memory_and_each_session_has_its_own() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &task])?;
    let pending = said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["session", "pending", "look", "Check the hinge"],
    )?;
    assert!(!pending.stdout.contains("memory #"), "{pending:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 0);
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["session", "agree", "month", "Left"],
    )?;
    said_in(&sandbox, "ana", "s2", 0, &["take", &task, "--relay"])?;
    said_in(
        &sandbox,
        "ana",
        "s2",
        0,
        &["session", "agree", "month", "Left again"],
    )?;
    assert_eq!(current(&sandbox, &task)?, 2);
    let titles = text(
        &sandbox,
        &format!(
            "SELECT group_concat(title, ';') FROM (SELECT title FROM memory WHERE task = '{task}' ORDER BY id)"
        ),
    )?;
    assert_eq!(
        titles,
        "Session agreement: month (s1);Session agreement: month (s2)"
    );
    Ok(())
}

// with no task taken the agreement stays in the notes and the answer says that it dies with the session.
#[test]
fn without_a_task_the_agreement_dies_with_the_session() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = said_in(
        &sandbox,
        "ana",
        "s9",
        0,
        &["session", "agree", "loose", "No task here"],
    )?;
    assert!(
        out.stdout
            .contains("no task taken: this agreement dies with the session"),
        "{out:?}"
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 0);
    let shown = said_in(&sandbox, "ana", "s9", 0, &["session", "show"])?;
    assert!(
        shown.stdout.contains("- loose (agreement): No task here"),
        "{shown:?}"
    );
    Ok(())
}

// a worker and a caller with no agent keep the line and write no memory, and say nothing of it.
#[test]
fn a_worker_and_no_agent_write_no_memory() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &task])?;
    for (agent, key) in [(Some("wil"), "from-worker"), (None, "from-nobody")] {
        let out = go(
            &sandbox,
            agent,
            Some("s1"),
            &["session", "agree", key, "A line"],
        )?;
        assert_eq!(out.code, 0, "{out:?}");
        assert_eq!(out.stdout.lines().count(), 1, "{out:?}");
        assert!(
            !out.stdout.contains("memory #") && !out.stdout.contains("did not reach"),
            "{out:?}"
        );
    }
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 0);
    Ok(())
}

// an agent that may not write in the drawer of the task, or a database that is down, leave the line in the notes
// and say that it did not reach the memory.
#[test]
fn a_memory_that_cannot_be_written_does_not_stop_the_notes() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &task])?;
    sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    let tied = go(
        &sandbox,
        Some("tia"),
        Some("s1"),
        &["session", "agree", "from-tied", "A tied agent"],
    )?;
    assert_eq!(tied.code, 0, "{tied:?}");
    assert!(
        tied.stdout
            .contains("this agreement did not reach the memory"),
        "{tied:?}"
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM memory")?, 0);
    std::fs::write(sandbox.database(), b"this is not a database")?;
    let down = said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["session", "agree", "late", "The base is down"],
    )?;
    assert!(
        down.stdout
            .contains("this agreement did not reach the memory"),
        "{down:?}"
    );
    let shown = said_in(&sandbox, "ana", "s1", 0, &["session", "show"])?;
    assert!(
        shown
            .stdout
            .contains("- late (agreement): The base is down"),
        "{shown:?}"
    );
    assert!(
        shown
            .stdout
            .contains("- from-tied (agreement): A tied agent"),
        "{shown:?}"
    );
    Ok(())
}
