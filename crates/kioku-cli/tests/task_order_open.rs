//! Putting a task in order when it is opened: `--after` says which tasks it goes after, once each, across drawers,
//! and an earlier task that cannot be used leaves no task born.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ordering.rs"]
mod ordering;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ordering::{abandon, goes_after, joined, open_after};
use placing::{open_in, rejected};
use tasks::{count, open, ready, run, said};

// opening with one or several earlier tasks keeps one order for each, says them sorted and without repeats at the end
// of the first line, and leaves one `after_added` per order in the history, with no reason.
#[test]
fn opening_after_other_tasks_keeps_one_order_for_each() -> TestResult {
    let (sandbox, _) = ready()?;
    let (first, second, third) = (
        open(&sandbox, "ana", "Buy paint")?,
        open(&sandbox, "ana", "Buy brushes")?,
        open(&sandbox, "ana", "Clear the table")?,
    );
    let out = said(
        &sandbox,
        "bo",
        0,
        &[
            "open",
            "--after",
            &third,
            "--after",
            &first,
            "--after",
            &third,
            "--after",
            &second,
            "--why",
            "Paint the fence",
            "--",
            "Paint the fence",
        ],
    )?;
    let id = ordering::id_of(&out);
    let line = out.stdout.lines().next().unwrap_or_default();
    assert!(
        line.ends_with(&format!(
            " | open | after {}",
            joined(&[&first, &second, &third])
        )),
        "{out:?}"
    );
    assert_eq!(
        goes_after(&sandbox, &id)?,
        joined(&[&first, &second, &third]).replace(", ", ",")
    );
    let history = said(&sandbox, "bo", 0, &["history", &id])?.stdout;
    let added: Vec<&str> = history
        .lines()
        .filter(|line| line.contains("| after_added |"))
        .collect();
    assert_eq!(added.len(), 3, "{history}");
    assert!(
        added.iter().all(|line| !line.contains("reason")),
        "{history}"
    );
    assert!(
        added.iter().all(|line| line.contains("| bo |")),
        "{history}"
    );
    let plain = said(
        &sandbox,
        "bo",
        0,
        &["open", "--why", "Needed", "--", "Plain task"],
    )?;
    assert!(!plain.stdout.contains("after"), "{plain:?}");
    Ok(())
}

// the order goes at the very end of the first line, after the debt and the parent.
#[test]
fn the_order_goes_after_the_debt_and_the_parent_in_the_first_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let (mother, earlier) = (
        open(&sandbox, "ana", "Orchard")?,
        open(&sandbox, "ana", "Buy ladders")?,
    );
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &mother,
            "--debt",
            "--after",
            &earlier,
            "--why",
            "Left owing",
            "--",
            "Pick the fruit",
        ],
    )?;
    let line = out.stdout.lines().next().unwrap_or_default();
    assert!(
        line.ends_with(&format!(
            " | open | debt | child of {mother} | after {earlier}"
        )),
        "{out:?}"
    );
    Ok(())
}

// an earlier task may live in another drawer, may be closed and may be held by someone else.
#[test]
fn the_earlier_task_may_be_of_another_drawer_closed_or_held_by_another() -> TestResult {
    let (sandbox, _) = ready()?;
    let in_app = open_in(&sandbox, "ana", "app", "Ship the app")?;
    let closed = open(&sandbox, "ana", "Old chore")?;
    abandon(&sandbox, "ana", &closed)?;
    let held = open(&sandbox, "ana", "Held chore")?;
    tasks::take(&sandbox, "ana", &held)?;
    let id = open_after(&sandbox, "bo", "Announce it", &[&in_app, &closed, &held])?;
    assert_eq!(
        goes_after(&sandbox, &id)?,
        joined(&[&in_app, &closed, &held]).replace(", ", ",")
    );
    Ok(())
}

// an earlier task that does not exist leaves no task born, even when the others are fine.
#[test]
fn an_unknown_earlier_task_leaves_no_task_born() -> TestResult {
    let (sandbox, _) = ready()?;
    let fine = open(&sandbox, "ana", "Fine task")?;
    for earlier in [vec!["home-zzzz"], vec![fine.as_str(), "home-zzzz"]] {
        let mut args = vec!["open", "--why", "Needed"];
        for id in &earlier {
            args.extend(["--after", id]);
        }
        args.extend(["--", "Never born"]);
        let out = rejected(&sandbox, "bo", 1, &args)?;
        assert!(out.stderr.contains("home-zzzz"), "{out:?}");
        assert!(out.stderr.contains("--after"), "{out:?}");
    }
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 1);
    let out = run(&sandbox, "bo", &["open", "--after", "--why", "x", "Title"])?;
    assert_eq!(out.code, 2, "{out:?}");
    Ok(())
}

// the personal drawer is not mixed with the rest, and inside it a task goes after a personal one.
#[test]
fn the_personal_drawer_is_not_put_in_order_with_the_others() -> TestResult {
    let (sandbox, _) = ready()?;
    let chore = open_in(&sandbox, "kai", "personal", "Private chore")?;
    let home = open(&sandbox, "kai", "Home chore")?;
    let out = rejected(
        &sandbox,
        "kai",
        1,
        &["open", "--after", &chore, "--why", "x", "--", "Mixed one"],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    let out = rejected(
        &sandbox,
        "kai",
        1,
        &[
            "open",
            "--drawer",
            "personal",
            "--after",
            &home,
            "--why",
            "x",
            "--",
            "Mixed two",
        ],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    let ok = said(
        &sandbox,
        "kai",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--after",
            &chore,
            "--why",
            "x",
            "--",
            "Both private",
        ],
    )?;
    assert!(ok.stdout.contains(&format!("| after {chore}")), "{ok:?}");
    Ok(())
}

// an agent tied to a drawer does not see an earlier task of another drawer: it is refused with no title, and a worker
// cannot open at all.
#[test]
fn what_an_agent_cannot_see_is_no_earlier_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let hidden = open(&sandbox, "ana", "Secret plan")?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let out = rejected(
        &sandbox,
        "tia",
        1,
        &[
            "open",
            "--drawer",
            "app",
            "--after",
            &hidden,
            "--why",
            "x",
            "--",
            "Tied task",
        ],
    )?;
    assert!(out.stderr.contains(&hidden), "{out:?}");
    assert!(!out.all().contains("Secret plan"), "{out:?}");
    let worker = rejected(
        &sandbox,
        "wil",
        1,
        &[
            "open",
            "--after",
            &hidden,
            "--why",
            "x",
            "--",
            "By a worker",
        ],
    )?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    Ok(())
}
