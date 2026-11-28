//! Who may move a task: whoever could edit it. What another agent holds is not moved, a closed task is reopened first,
//! a worker leaves a jot, and nobody at all is a badly written command.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use placing::rejected;
use tasks::{open, ready, run, said, take};

// a task that an agent holds, in progress or parked, is moved only by that agent; another one is told who holds it and
// that a note is the way.
#[test]
fn a_task_another_agent_holds_is_not_moved_by_someone_else() -> TestResult {
    let (sandbox, _) = ready()?;
    let (mother, held) = (
        open(&sandbox, "ana", "Rebuild the shed")?,
        open(&sandbox, "ana", "Dig the footings")?,
    );
    take(&sandbox, "ana", &held)?;
    let out = rejected(
        &sandbox,
        "bo",
        1,
        &["move", &held, "--to", &mother, "--reason", "Not yours"],
    )?;
    assert!(out.stderr.contains("held by ana"), "{out:?}");
    assert!(out.stderr.contains("kioku note"), "{out:?}");
    said(&sandbox, "ana", 0, &["park", &held, "--note", "Later"])?;
    let out = rejected(
        &sandbox,
        "bo",
        1,
        &[
            "move",
            &held,
            "--to",
            &mother,
            "--reason",
            "Still not yours",
        ],
    )?;
    assert!(out.stderr.contains("held by ana"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["move", &held, "--to", &mother, "--reason", "Mine to move"],
    )?;
    Ok(())
}

// a closed task is not moved: the way is to reopen it first.
#[test]
fn a_closed_task_is_reopened_before_it_is_moved() -> TestResult {
    let (sandbox, _) = ready()?;
    let (mother, gone) = (
        open(&sandbox, "ana", "Rebuild the shed")?,
        open(&sandbox, "ana", "Dig the footings")?,
    );
    said(
        &sandbox,
        "ana",
        0,
        &["close", &gone, "--abandoned", "--reason", "Not needed"],
    )?;
    for agent in ["ana", "bo"] {
        let out = rejected(
            &sandbox,
            agent,
            1,
            &["move", &gone, "--to", &mother, "--reason", "Back"],
        )?;
        assert!(out.stderr.contains("kioku reopen"), "{out:?}");
    }
    Ok(())
}

// a worker does not move tasks and is told to leave a jot; with no agent at all the command is badly written.
#[test]
fn a_worker_leaves_a_jot_and_nobody_is_a_badly_written_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let (mother, task) = (
        open(&sandbox, "ana", "Rebuild the shed")?,
        open(&sandbox, "ana", "Dig the footings")?,
    );
    let out = rejected(
        &sandbox,
        "wil",
        1,
        &["move", &task, "--to", &mother, "--reason", "By a worker"],
    )?;
    assert!(out.stderr.contains("kioku jot"), "{out:?}");
    let out = sandbox
        .kioku(&["move", &task, "--to", &mother, "--reason", "By nobody"])
        .run()?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stderr.contains("KIOKU_AGENT"), "{out:?}");
    let out = run(
        &sandbox,
        "ana",
        &["move", &task, "--to", &mother, "--reason", "Fine"],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}
