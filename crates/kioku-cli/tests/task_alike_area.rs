//! The work of a task is what hangs from its highest ancestor that is not an area: an area is never a step of any work,
//! and two works under the same area do not look at each other when a task closes.

#[path = "support/alike.rs"]
mod alike;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use alike::{Failing, WHY, asked, close, closed_line, closer, open};
use harness::{Sandbox, TestResult};
use tasks::{opened_id, ready, said, state};

/// Opens an area at the first level of the drawer, with a why that talks about the same as the closing tasks, and returns
/// its id.
fn open_area(sandbox: &Sandbox, title: &str) -> Failing<String> {
    let args = ["open", "--area", title, "--name", "Workshop", "--why", WHY];
    Ok(opened_id(&said(sandbox, "ana", 0, &args)?))
}

/// What an older step says when it talks about the same as the closing task.
const OLDER_WHY: &str = "regild the pendulum bob with brass gold leaf";

// two works under one area: closing a task of one asks about its own older step only, and neither the other work nor the
// area, which talks about the same too, comes out in the stop.
#[test]
fn two_works_under_the_same_area_do_not_look_at_each_other() -> TestResult {
    let (sandbox, _) = ready()?;
    let area = open_area(&sandbox, "Keep the clocks right")?;
    let first = open(&sandbox, Some(&area), "Hall1 of stones", "Tower1")?;
    let second = open(&sandbox, Some(&area), "Hall2 of stones", "Tower2")?;
    let older_one = open(&sandbox, Some(&first), OLDER_WHY, "Regild1")?;
    let older_two = open(&sandbox, Some(&second), OLDER_WHY, "Regild2")?;
    let closing_one = closer(&sandbox, &first, 1, WHY)?;
    let closing_two = closer(&sandbox, &second, 2, WHY)?;
    let out = close(&sandbox, 4, &closing_one, &[])?;
    assert_eq!(asked(&out), vec![older_one.clone()], "{out:?}");
    for other in [&older_two, &second, &area, &closing_two.id] {
        assert!(!out.stdout.contains(other.as_str()), "{other}: {out:?}");
    }
    close(&sandbox, 0, &closing_one, &["--keep", &older_one])?;
    let out = close(&sandbox, 4, &closing_two, &[])?;
    assert_eq!(asked(&out), vec![older_two.clone()], "{out:?}");
    assert!(!out.stdout.contains(&older_one), "{out:?}");
    assert!(!out.stdout.contains(&area), "{out:?}");
    assert_eq!(state(&sandbox, &area)?, "open -");
    Ok(())
}

// a task that hangs straight from an area is a work of its own: an area that talks about the same, and the tasks of
// another work under it, are not steps of it, so it closes in one line.
#[test]
fn an_area_is_no_step_and_a_task_under_it_is_its_own_work() -> TestResult {
    let (sandbox, _) = ready()?;
    let area = open_area(&sandbox, "Tune the pendulum")?;
    let other = open(&sandbox, Some(&area), OLDER_WHY, "Regild1")?;
    let closing = closer(&sandbox, &area, 1, WHY)?;
    let out = close(&sandbox, 0, &closing, &[])?;
    assert_eq!(out.stdout, closed_line(&closing), "{out:?}");
    assert_eq!(state(&sandbox, &other)?, "open -");
    assert_eq!(state(&sandbox, &area)?, "open -");
    Ok(())
}
