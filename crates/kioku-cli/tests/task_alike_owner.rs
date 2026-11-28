//! A task that waits for the owner and talks about the same as the task that closes is shown by the stop and never asks:
//! it does not stop the closing and it is not closed together with the task. One that what the task keeps names still asks.

#[path = "support/alike.rs"]
mod alike;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use alike::{
    Failing, OTHER_WHY, REASON, WHY, asked, close, close_with, closed_line, closer, line_with,
    open, open_with,
};
use harness::{Sandbox, TestResult};
use tasks::{ready, state};

/// What an older step says when it talks about the same as the closing task.
const OLDER_WHY: &str = "regild the pendulum bob with brass gold leaf";

fn owner_task(sandbox: &Sandbox, parent: &str, why: &str, title: &str) -> Failing<String> {
    open_with(sandbox, Some(parent), why, &["--for", "owner"], title)
}

// with only a task of the owner that talks about the same, the closing is not stopped: it closes and then shows the task
// with the mark that says it waits for the owner, and the task stays as it was.
#[test]
fn an_owner_task_that_talks_about_the_same_does_not_stop_the_closing() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall1 of stones", "Tower1")?;
    let owner = owner_task(&sandbox, &mother, OLDER_WHY, "Review1")?;
    let closing = closer(&sandbox, &mother, 1, WHY)?;
    let out = close(&sandbox, 0, &closing, &[])?;
    assert_eq!(
        out.stdout,
        format!(
            "{}see {owner} | parked | Review1 | for owner\n",
            closed_line(&closing)
        ),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &owner)?, "parked pat");
    Ok(())
}

// when another step stops the closing, the task of the owner comes out among the `see` lines and does not ask; it cannot
// be answered with `--also`, which is badly written before the stop and writes nothing, and it comes out after the closing
// that follows the answer.
#[test]
fn an_owner_task_is_shown_beside_the_stop_and_cannot_be_closed_together() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall2 of stones", "Tower2")?;
    let owner = owner_task(&sandbox, &mother, OLDER_WHY, "Review2")?;
    let older = open(&sandbox, Some(&mother), OLDER_WHY, "Regild2")?;
    let closing = closer(&sandbox, &mother, 2, WHY)?;
    let out = close(&sandbox, 4, &closing, &[])?;
    assert_eq!(asked(&out), vec![older.clone()], "{out:?}");
    assert_eq!(
        line_with(&out, &format!("see {owner} |")),
        Some(format!("see {owner} | parked | Review2 | for owner").as_str()),
        "{out:?}"
    );
    assert!(!out.stdout.contains(&format!("ask {owner}")), "{out:?}");
    let out = close(&sandbox, 2, &closing, &["--also", &owner])?;
    assert!(
        out.stderr.contains("owner") && out.stderr.contains(&owner),
        "{out:?}"
    );
    let out = close(&sandbox, 2, &closing, &["--also", &older, "--also", &owner])?;
    assert!(
        out.stderr.contains("owner") && out.stderr.contains(&owner),
        "{out:?}"
    );
    let out = close(&sandbox, 0, &closing, &["--keep", &older])?;
    assert_eq!(
        out.stdout,
        format!(
            "{}see {owner} | parked | Review2 | for owner\n",
            closed_line(&closing)
        ),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &owner)?, "parked pat");
    assert_eq!(state(&sandbox, &older)?, "open -");
    Ok(())
}

// a task of the owner born after the closing task shows nothing, and it is not an answer either.
#[test]
fn a_newer_owner_task_shows_nothing_and_is_no_answer() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall3 of stones", "Tower3")?;
    let closing = closer(&sandbox, &mother, 3, WHY)?;
    let owner = owner_task(&sandbox, &mother, OLDER_WHY, "Review3")?;
    let out = close(&sandbox, 2, &closing, &["--also", &owner])?;
    assert!(
        out.stderr.contains("owner") && out.stderr.contains(&owner),
        "{out:?}"
    );
    let out = close(&sandbox, 0, &closing, &[])?;
    assert_eq!(out.stdout, closed_line(&closing), "{out:?}");
    Ok(())
}

// a task of the owner that what the task keeps names by its id still asks, as every older step that is named does; it is
// answered with `--keep` and never with `--also`.
#[test]
fn an_owner_task_that_is_named_still_asks_and_is_answered_with_keep() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall4 of stones", "Tower4")?;
    let owner = owner_task(&sandbox, &mother, OTHER_WHY, "Review4")?;
    let closing = closer(&sandbox, &mother, 4, WHY)?;
    let reason = format!("{REASON} {owner}");
    let out = close_with(&sandbox, 4, &closing, &reason, &[])?;
    assert_eq!(asked(&out), vec![owner.clone()], "{out:?}");
    let out = close_with(&sandbox, 2, &closing, &reason, &["--also", &owner])?;
    assert!(out.stderr.contains("owner"), "{out:?}");
    let out = close_with(&sandbox, 0, &closing, &reason, &["--keep", &owner])?;
    assert_eq!(out.stdout, closed_line(&closing), "{out:?}");
    assert_eq!(state(&sandbox, &owner)?, "parked pat");
    Ok(())
}
