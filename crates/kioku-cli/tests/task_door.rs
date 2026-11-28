//! The door of `kioku open`: the same task is not opened twice, alike tasks stop the opening and show the ways
//! forward, and what is closed or in another drawer does not count.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use tasks::{count, open, open_child, opened_id, ready, run};

fn open_with(
    sandbox: &Sandbox,
    flags: &[&str],
    title: &str,
) -> Result<harness::Out, Box<dyn std::error::Error>> {
    let mut args = vec!["open"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--why", "Again", "--", title]);
    run(sandbox, "ana", &args)
}

fn starts_a_line_with(out: &harness::Out, id: &str) -> bool {
    out.stderr
        .lines()
        .any(|line| line.starts_with(&format!("{id} | ")))
}

// the same words in any order, with other capitals, spaces, signs or accents, are the same task while the
// original lives; the refusal says so, names the task and how to take it, and does not offer --new.
#[test]
fn the_same_task_is_not_opened_twice_not_even_with_new() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Fix the printer")?;
    let menu = open(&sandbox, "ana", "Caf\u{e9} menu")?;
    for title in ["fix   the PRINTER", "Printer: THE fix.", "the printer fix"] {
        let out = open_with(&sandbox, &[], title)?;
        assert_eq!(out.code, 1, "{title}: {out:?}");
        assert!(out.stderr.contains("the same"), "{out:?}");
        assert!(out.stderr.contains(&format!("kioku take {id}")), "{out:?}");
        assert!(starts_a_line_with(&out, &id), "{out:?}");
        assert!(!out.all().contains("--new"), "{out:?}");
    }
    let forced = open_with(&sandbox, &["--new"], "Fix the printer")?;
    assert_eq!(forced.code, 1, "{forced:?}");
    assert!(
        forced.stderr.contains(&format!("kioku take {id}")),
        "{forced:?}"
    );
    let accents = open_with(&sandbox, &["--new"], "cafe MENU")?;
    assert_eq!(accents.code, 1, "{accents:?}");
    assert!(accents.stderr.contains(&menu), "{accents:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 2);
    Ok(())
}

// the place in the tree decides what is the same: a top task clashes with a child that is the same, and two
// children of one parent clash; the parent itself, and children of other parents, do not.
#[test]
fn the_place_in_the_tree_decides_what_is_the_same() -> TestResult {
    let (sandbox, _) = ready()?;
    let printer = open(&sandbox, "ana", "Fix the printer")?;
    let toner = open_child(&sandbox, "ana", &printer, "Buy the toner")?;
    let other = open(&sandbox, "ana", "Another piece of work")?;
    // a top task against a child that is the same
    let top = open_with(&sandbox, &["--new"], "buy the toner")?;
    assert_eq!(top.code, 1, "{top:?}");
    assert!(top.stderr.contains(&toner), "{top:?}");
    // a child of another parent against a top task that is the same
    let below = open_with(&sandbox, &["--new", "--parent", &other], "Fix the printer.")?;
    assert_eq!(below.code, 1, "{below:?}");
    assert!(below.stderr.contains(&printer), "{below:?}");
    // two children of one parent
    let twin = open_with(&sandbox, &["--new", "--parent", &printer], "Buy the TONER")?;
    assert_eq!(twin.code, 1, "{twin:?}");
    assert!(twin.stderr.contains(&toner), "{twin:?}");
    // the same title under another parent is alike and not the same: it stops, and with --new it opens
    let stopped = open_with(&sandbox, &["--parent", &other], "Buy the toner")?;
    assert_eq!(stopped.code, 1, "{stopped:?}");
    assert!(starts_a_line_with(&stopped, &toner), "{stopped:?}");
    assert!(!stopped.all().contains("the same"), "{stopped:?}");
    let forced = open_with(&sandbox, &["--new", "--parent", &other], "Buy the toner")?;
    assert_eq!(forced.code, 0, "{forced:?}");
    // a child may repeat the title of its parent
    let echo = open_with(&sandbox, &["--parent", &printer], "Fix the printer")?;
    assert_eq!(echo.code, 0, "{echo:?}");
    Ok(())
}

// alike tasks stop the opening with one line each, in the form of the list, and the ways forward; --new opens
// anyway; half of the words of the shorter title is not enough, and more than half is.
#[test]
fn alike_tasks_stop_the_opening_and_show_the_ways_forward() -> TestResult {
    let (sandbox, _) = ready()?;
    let printer = open(&sandbox, "ana", "Fix the printer")?;
    let sell = open(&sandbox, "ana", "Sell printer")?;
    assert_ne!(printer, sell);
    let alike = open_with(&sandbox, &[], "Fix the old printer")?;
    assert_eq!(alike.code, 1, "{alike:?}");
    assert!(starts_a_line_with(&alike, &printer), "{alike:?}");
    assert!(
        alike
            .stderr
            .contains(&format!("{printer} | open | Fix the printer")),
        "{alike:?}"
    );
    assert!(!starts_a_line_with(&alike, &sell), "{alike:?}");
    for way in ["--new", "--parent", &format!("kioku take {printer}")] {
        assert!(alike.stderr.contains(way), "{way}: {alike:?}");
    }
    assert!(!alike.all().contains("the same"), "{alike:?}");
    let forced = open_with(&sandbox, &["--new"], "Fix the old printer")?;
    assert_eq!(forced.code, 0, "{forced:?}");
    let before = count(&sandbox, "SELECT count(*) FROM task")?;
    // a task that nothing is alike to opens without asking
    let apart = open_with(&sandbox, &[], "Water the ferns")?;
    assert_eq!(apart.code, 0, "{apart:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, before + 1);
    Ok(())
}

// the alike tasks are shown at most five, the closest first, the same one before the rest, and the rest are counted.
#[test]
fn at_most_five_alike_tasks_are_shown_the_closest_first() -> TestResult {
    let (sandbox, _) = ready()?;
    let mut ids = Vec::new();
    for n in 1..=7 {
        let title = format!("Paint the old fence number{n}");
        let out = run(
            &sandbox,
            "ana",
            &["open", "--new", "--why", "x", "--", &title],
        )?;
        assert_eq!(out.code, 0, "{out:?}");
        ids.push(opened_id(&out));
    }
    let out = open_with(&sandbox, &[], "Paint the fence")?;
    assert_eq!(out.code, 1, "{out:?}");
    let shown = out
        .stderr
        .lines()
        .filter(|line| line.contains(" | open | "))
        .count();
    assert_eq!(shown, 5, "{out:?}");
    assert!(out.stderr.contains("2 more"), "{out:?}");
    let nearest = run(
        &sandbox,
        "ana",
        &["open", "--new", "--why", "x", "--", "Paint the fence now"],
    )?;
    assert_eq!(nearest.code, 0, "{nearest:?}");
    let close = opened_id(&nearest);
    let again = open_with(&sandbox, &[], "Paint the fence")?;
    let first = again
        .stderr
        .lines()
        .find(|line| line.contains(" | open | "))
        .unwrap_or_default();
    assert!(first.starts_with(&close), "{again:?}");
    Ok(())
}

// what is closed does not count, nor what is in another drawer; reopening does not bring back a twin.
#[test]
fn what_is_closed_or_in_another_drawer_does_not_count() -> TestResult {
    let (sandbox, app) = ready()?;
    let menu = open(&sandbox, "ana", "Cafe menu")?;
    let closed = run(
        &sandbox,
        "ana",
        &["close", &menu, "--abandoned", "--reason", "Closed"],
    )?;
    assert_eq!(closed.code, 0, "{closed:?}");
    let again = open(&sandbox, "ana", "Cafe menu")?;
    assert_ne!(menu, again);
    let elsewhere = sandbox
        .kioku(&["open", "--why", "x", "Cafe menu"])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(elsewhere.code, 0, "{elsewhere:?}");
    assert!(opened_id(&elsewhere).starts_with("app-"), "{elsewhere:?}");
    Ok(())
}

// two agents that open the same task at the same time leave one task, and the one who waited is refused.
#[test]
fn two_that_open_the_same_task_at_once_leave_one() -> TestResult {
    let (sandbox, _) = ready()?;
    let titles = [
        "Sweep the cellar floor",
        "Mend a broken window",
        "Write the yearly budget",
        "Order new shelves",
    ];
    for (round, title) in titles.iter().enumerate() {
        let outs: Vec<harness::Out> = std::thread::scope(|scope| {
            ["ana", "bo"]
                .map(|agent| {
                    let (sandbox, title) = (&sandbox, &title);
                    scope.spawn(move || {
                        run(sandbox, agent, &["open", "--why", "x", "--", title]).ok()
                    })
                })
                .into_iter()
                .filter_map(|handle| handle.join().ok().flatten())
                .collect()
        });
        let codes: Vec<i32> = outs.iter().map(|out| out.code).collect();
        assert_eq!(outs.len(), 2, "{round}");
        assert_eq!(codes.iter().sum::<i32>(), 1, "{round}: {outs:?}");
        let alive = count(
            &sandbox,
            &format!("SELECT count(*) FROM task WHERE title = '{title}' AND state <> 'closed'"),
        )?;
        assert_eq!(alive, 1, "{round}");
        assert!(
            outs.iter().all(|out| !out.all().contains("constraint")),
            "{outs:?}"
        );
    }
    Ok(())
}
