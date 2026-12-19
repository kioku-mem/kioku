//! Changing the order of a task with `edit`: `--after` puts an order, `--drop-after` takes one away, each says why,
//! the answer and the history say what changed, and one order that cannot be kept rejects the whole edit.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ordering.rs"]
mod ordering;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ordering::{abandon, goes_after, open_after, put_after};
use placing::{open_in, rejected};
use std::process::{Command, Stdio};
use tasks::{count, open, ready, run, said, take, text};

fn title_of(sandbox: &harness::Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT title FROM task WHERE id = '{id}'"),
    )
}

// an edit that only touches the order says `after` as its field, lists the orders it put and the ones it took away,
// leaves one event of each with its reason, and leaves no `edited` event because no text changed.
#[test]
fn an_edit_puts_and_takes_away_orders_and_says_so() -> TestResult {
    let (sandbox, _) = ready()?;
    let (task, first, second) = (
        open(&sandbox, "ana", "Paint the fence")?,
        open(&sandbox, "ana", "Buy paint")?,
        open(&sandbox, "ana", "Buy brushes")?,
    );
    let out = said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &task,
            "--after",
            &second,
            "--after",
            &first,
            "--after",
            &second,
            "--reason",
            "Needs both",
        ],
    )?;
    let mut ids = [first.as_str(), second.as_str()];
    ids.sort_unstable();
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines[0], format!("edited {task} | after"));
    assert_eq!(lines[1], format!("after added: {}", ids[0]));
    assert_eq!(lines[2], format!("after added: {}", ids[1]));
    assert_eq!(
        lines[3],
        format!("see the whole history with: kioku history {task}")
    );
    assert_eq!(goes_after(&sandbox, &task)?, ids.join(","));
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &task,
            "--drop-after",
            &first,
            "--reason",
            "Brushes are enough",
        ],
    )?;
    assert!(
        out.stdout
            .starts_with(&format!("edited {task} | after\nafter dropped: {first}\n")),
        "{out:?}"
    );
    assert_eq!(goes_after(&sandbox, &task)?, second);
    let history = said(&sandbox, "bo", 0, &["history", &task])?.stdout;
    assert!(
        history
            .lines()
            .any(|line| line.contains("| bo | after_added |")
                && line.contains(&format!("after {first}"))
                && line.ends_with("Needs both")),
        "{history}"
    );
    assert!(
        history
            .lines()
            .any(|line| line.contains("| ana | after_dropped |")
                && line.contains(&format!("after {first}"))
                && line.ends_with("Brushes are enough")),
        "{history}"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM event WHERE task = '{task}' AND action = 'edited'")
        )?,
        0,
        "an edit of the order only leaves no edited event"
    );
    Ok(())
}

// the order combines with the text and with putting and taking away at once; `after` is the last field named.
#[test]
fn the_order_goes_with_the_text_and_with_taking_away_at_once() -> TestResult {
    let (sandbox, _) = ready()?;
    let (first, second) = (
        open(&sandbox, "ana", "Buy paint")?,
        open(&sandbox, "ana", "Buy brushes")?,
    );
    let task = open_after(&sandbox, "ana", "Paint the fence", &[&first])?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &task,
            "--after",
            &second,
            "--drop-after",
            &first,
            "--title",
            "Paint the new fence",
            "--reason",
            "Plans changed",
        ],
    )?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines[0], format!("edited {task} | title, after"), "{out:?}");
    assert!(
        out.stdout.contains("title now: Paint the new fence"),
        "{out:?}"
    );
    let tail = out.stdout.find("after added").unwrap_or(0);
    let drop = out.stdout.find("after dropped").unwrap_or(0);
    assert!(
        out.stdout.find("title now").unwrap_or(usize::MAX) < tail,
        "{out:?}"
    );
    assert!(tail < drop, "{out:?}");
    assert_eq!(goes_after(&sandbox, &task)?, second);
    assert_eq!(title_of(&sandbox, &task)?, "Paint the new fence");
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM event WHERE task = '{task}' AND action = 'edited'")
        )?,
        1
    );
    // a title that says what it already says is no change, and the order is still made
    let third = open(&sandbox, "ana", "Buy tape")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &task,
            "--title",
            "Paint the new fence",
            "--after",
            &third,
            "--reason",
            "Tape first",
        ],
    )?;
    assert!(
        out.stdout.starts_with(&format!("edited {task} | after\n")),
        "{out:?}"
    );
    Ok(())
}

// each order that cannot be kept is refused with its cause and the way forward, and leaves nothing written.
#[test]
fn an_order_that_cannot_be_kept_is_refused_with_its_cause() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, c, loose) = (
        open(&sandbox, "ana", "Sweep the barn")?,
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Clean the gutters")?,
        open(&sandbox, "ana", "Walk the dog")?,
    );
    put_after(&sandbox, "ana", &b, &a)?;
    put_after(&sandbox, "ana", &c, &b)?;
    let edit = |task: &str,
                option: &str,
                other: &str|
     -> Result<harness::Out, Box<dyn std::error::Error>> {
        rejected(
            &sandbox,
            "ana",
            1,
            &["edit", task, option, other, "--reason", "Try"],
        )
    };
    let itself = edit(&loose, "--after", &loose)?;
    assert!(itself.stderr.contains("itself"), "{itself:?}");
    let unknown = edit(&loose, "--after", "home-zzzz")?;
    assert!(unknown.stderr.contains("home-zzzz"), "{unknown:?}");
    let direct = edit(&a, "--after", &b)?;
    for word in ["cycle", a.as_str(), b.as_str(), "--drop-after"] {
        assert!(direct.stderr.contains(word), "{word}: {direct:?}");
    }
    let long = edit(&a, "--after", &c)?;
    for word in ["cycle", a.as_str(), b.as_str(), c.as_str(), "--drop-after"] {
        assert!(long.stderr.contains(word), "{word}: {long:?}");
    }
    let twice = edit(&b, "--after", &a)?;
    assert!(twice.stderr.contains("already"), "{twice:?}");
    let missing = edit(&b, "--drop-after", &loose)?;
    for word in ["does not go after", loose.as_str(), a.as_str()] {
        assert!(missing.stderr.contains(word), "{word}: {missing:?}");
    }
    assert!(
        missing.stderr.contains(&format!("kioku show {b}")),
        "{missing:?}"
    );
    Ok(())
}

// one order of the edit that fails rejects the whole edit: the title, the other orders and the ones taken away stay.
#[test]
fn one_order_that_fails_rejects_everything_that_came_with_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, loose, other) = (
        open(&sandbox, "ana", "Sweep the barn")?,
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Walk the dog")?,
        open(&sandbox, "ana", "Wash the car")?,
    );
    put_after(&sandbox, "ana", &b, &a)?;
    for args in [
        vec!["edit", &a, "--title", "New A", "--after", &b],
        vec!["edit", &b, "--title", "New B", "--after", &a],
        vec!["edit", &loose, "--after", &other, "--after", "home-zzzz"],
        vec!["edit", &b, "--after", &other, "--drop-after", &loose],
        vec!["edit", &b, "--drop-after", &a, "--after", &b],
        vec!["edit", &b, "--drop-after", &a, "--drop-after", &loose],
    ] {
        let mut full = args.clone();
        full.extend(["--reason", "Try"]);
        let out = rejected(&sandbox, "ana", 1, &full)?;
        assert!(!out.stderr.is_empty(), "{out:?}");
    }
    assert_eq!(title_of(&sandbox, &a)?, "Sweep the barn");
    assert_eq!(goes_after(&sandbox, &b)?, a);
    Ok(())
}

// an edit with nothing to change is still a usage error and names the order options too; handing over with `--for`
// goes alone.
#[test]
fn nothing_to_change_and_handing_over_name_the_order_options() -> TestResult {
    let (sandbox, _) = ready()?;
    let (task, earlier) = (
        open(&sandbox, "ana", "Repaint shed")?,
        open(&sandbox, "ana", "Order timber")?,
    );
    let empty = run(&sandbox, "ana", &["edit", &task, "--reason", "Try"])?;
    assert_eq!(empty.code, 2, "{empty:?}");
    for option in ["--after", "--drop-after"] {
        assert!(empty.stderr.contains(option), "{option}: {empty:?}");
    }
    for option in ["--after", "--drop-after"] {
        let out = run(
            &sandbox,
            "ana",
            &[
                "edit", &task, "--for", "bo", option, &earlier, "--reason", "Try",
            ],
        )?;
        assert_eq!(out.code, 2, "{out:?}");
        assert!(out.stderr.contains("--for"), "{out:?}");
    }
    assert_eq!(goes_after(&sandbox, &task)?, "-");
    Ok(())
}

// who may change the order: whoever could edit the task; the earlier task may be closed or held by another.
#[test]
fn the_order_is_changed_by_whoever_could_edit_the_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let (task, earlier, closed) = (
        open(&sandbox, "ana", "Repaint shed")?,
        open(&sandbox, "ana", "Order timber")?,
        open(&sandbox, "ana", "Retire the cart")?,
    );
    abandon(&sandbox, "ana", &closed)?;
    take(&sandbox, "ana", &earlier)?;
    put_after(&sandbox, "bo", &task, &earlier)?;
    put_after(&sandbox, "bo", &task, &closed)?;
    // held by another
    let held = open(&sandbox, "ana", "Mow the lawn")?;
    take(&sandbox, "ana", &held)?;
    let out = rejected(
        &sandbox,
        "bo",
        1,
        &["edit", &held, "--after", &task, "--reason", "Try"],
    )?;
    assert!(out.stderr.contains("held by ana"), "{out:?}");
    assert!(out.stderr.contains("kioku note"), "{out:?}");
    let out = rejected(
        &sandbox,
        "bo",
        1,
        &["edit", &held, "--drop-after", &task, "--reason", "Try"],
    )?;
    assert!(out.stderr.contains("held by ana"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &held, "--after", &task, "--reason", "Mine"],
    )?;
    // closed
    let out = rejected(
        &sandbox,
        "ana",
        1,
        &["edit", &closed, "--after", &task, "--reason", "Try"],
    )?;
    assert!(out.stderr.contains("kioku reopen"), "{out:?}");
    // a worker
    let out = rejected(
        &sandbox,
        "wil",
        1,
        &["edit", &task, "--drop-after", &closed, "--reason", "Try"],
    )?;
    assert!(out.stderr.contains("kioku jot"), "{out:?}");
    // nobody
    let out = sandbox
        .kioku(&["edit", &task, "--after", &held, "--reason", "Try"])
        .run()?;
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stderr.contains("KIOKU_AGENT"), "{out:?}");
    Ok(())
}

// an agent tied to a drawer neither sees the task nor the earlier task of another drawer, and no title comes out.
#[test]
fn what_a_tied_agent_does_not_see_is_not_put_in_order() -> TestResult {
    let (sandbox, _) = ready()?;
    let (hidden, mine) = (
        open(&sandbox, "ana", "Secret plan")?,
        open_in(&sandbox, "ana", "app", "App task")?,
    );
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    for args in [
        ["edit", &mine, "--after", &hidden, "--reason", "Try"],
        ["edit", &hidden, "--after", &mine, "--reason", "Try"],
        ["edit", &hidden, "--drop-after", &mine, "--reason", "Try"],
    ] {
        let out = rejected(&sandbox, "tia", 1, &args)?;
        assert!(!out.all().contains("Secret plan"), "{out:?}");
    }
    // the hidden orders are not listed as the ones that are there
    put_after(&sandbox, "ana", &mine, &hidden)?;
    let out = rejected(
        &sandbox,
        "tia",
        1,
        &["edit", &mine, "--drop-after", "app-zzzz", "--reason", "Try"],
    )?;
    assert!(!out.all().contains(&hidden), "{out:?}");
    Ok(())
}

// the personal drawer is not put in order with the others; inside it only those who may write there change an order.
#[test]
fn the_personal_drawer_is_put_in_order_only_inside_itself() -> TestResult {
    let (sandbox, _) = ready()?;
    let (chore, errand, home) = (
        open_in(&sandbox, "kai", "personal", "Private chore")?,
        open_in(&sandbox, "kai", "personal", "Private errand")?,
        open(&sandbox, "kai", "Home chore")?,
    );
    for args in [
        ["edit", &chore, "--after", &home, "--reason", "Try"],
        ["edit", &home, "--after", &chore, "--reason", "Try"],
    ] {
        let out = rejected(&sandbox, "kai", 1, &args)?;
        assert!(out.stderr.contains("personal"), "{out:?}");
    }
    let out = rejected(
        &sandbox,
        "bo",
        1,
        &["edit", &chore, "--after", &errand, "--reason", "Try"],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    put_after(&sandbox, "kai", &chore, &errand)?;
    let out = rejected(
        &sandbox,
        "bo",
        1,
        &["edit", &chore, "--drop-after", &errand, "--reason", "Try"],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    Ok(())
}

fn spawn(
    sandbox: &harness::Sandbox,
    agent: &str,
    args: &[&str],
) -> std::io::Result<std::process::Child> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kioku"));
    harness::emptied(&mut command)
        .args(args)
        .env(kioku_core::platform::USER_HOME_VAR, sandbox.user_home())
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", agent)
        .current_dir(sandbox.house())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

// two agents that put at the same time orders that together would close a circle: the second waits for the first and
// is refused as a cycle; the same with two moves that hang each task from the other.
#[test]
fn two_writers_cannot_close_a_circle_together() -> TestResult {
    for round in 0..4 {
        let (sandbox, _) = ready()?;
        let (a, b) = (
            open(&sandbox, "ana", "Sweep the barn")?,
            open(&sandbox, "ana", "Mend the gate")?,
        );
        let moving = round % 2 == 1;
        let (first, second) = if moving {
            (
                spawn(
                    &sandbox,
                    "ana",
                    &["move", &a, "--to", &b, "--reason", "A under B"],
                )?,
                spawn(
                    &sandbox,
                    "bo",
                    &["move", &b, "--to", &a, "--reason", "B under A"],
                )?,
            )
        } else {
            (
                spawn(
                    &sandbox,
                    "ana",
                    &["edit", &a, "--after", &b, "--reason", "A after B"],
                )?,
                spawn(
                    &sandbox,
                    "bo",
                    &["edit", &b, "--after", &a, "--reason", "B after A"],
                )?,
            )
        };
        let outs = [first.wait_with_output()?, second.wait_with_output()?];
        let codes: Vec<i32> = outs
            .iter()
            .map(|out| out.status.code().unwrap_or(-1))
            .collect();
        assert!(
            codes.contains(&0) && codes.contains(&1),
            "one wins and one is refused: {codes:?}"
        );
        let refused = outs
            .iter()
            .find(|out| out.status.code() == Some(1))
            .map_or_else(String::new, |out| {
                String::from_utf8_lossy(&out.stderr).into_owned()
            });
        assert!(refused.contains("cycle"), "{refused}");
    }
    Ok(())
}
