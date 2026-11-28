//! Ideas and the order of tasks, seen from the terminal: `kioku list --ready` shows neither an idea nor the parent of
//! the ideas, an idea is not opened with an order, and an idea or the parent of the ideas is neither moved nor hung
//! from nor put in order.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/ordering.rs"]
mod ordering;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/quiet.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ideas::{idea, listed};
use placing::rejected;
use quiet::old_task;
use tasks::{open, ready, run, said, text};

// the parent of the ideas is an open task that waits for nothing, and an idea is a task that waits for nothing: neither
// is ready to do, in this drawer or in every drawer.
#[test]
fn list_ready_shows_neither_an_idea_nor_the_parent_of_the_ideas() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Mend the fence")?;
    let thought = idea(&sandbox, "ana", "A quieter fan")?;
    let mother = text(&sandbox, "SELECT id FROM task WHERE idea = 2")?;
    assert_ne!(mother, "");
    for args in [vec!["list", "--ready"], vec!["list", "--ready", "--all"]] {
        let out = said(&sandbox, "ana", 0, &args)?;
        assert_eq!(listed(&out), vec![work.clone()], "{args:?}: {out:?}");
        assert!(!out.stdout.contains(&thought), "{out:?}");
        assert!(!out.stdout.contains(&mother), "{out:?}");
    }
    Ok(())
}

// the header of the ready list says when it keeps only what comes from a memory that no longer counts.
#[test]
fn list_ready_says_when_it_keeps_the_tasks_of_an_old_memory() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "ana", "Mend the fence")?;
    let out = said(&sandbox, "ana", 0, &["list", "--ready", "--old-decision"])?;
    assert!(
        out.stdout
            .contains("ready tasks from a memory that no longer counts"),
        "{out:?}"
    );
    assert!(out.stdout.contains("none ready to do now"), "{out:?}");
    Ok(())
}

// an idea is its text: it does not go with an order, and nothing is written.
#[test]
fn an_idea_is_not_opened_with_an_order() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Mend the fence")?;
    let out = rejected(
        &sandbox,
        "ana",
        2,
        &["open", "--idea", "A quieter fan", "--after", &work],
    )?;
    assert!(out.stderr.contains("--idea"), "{out:?}");
    assert!(out.stderr.contains("--after"), "{out:?}");
    Ok(())
}

// an idea is not moved, the parent of the ideas is not moved, and a task of work does not hang from either of them.
#[test]
fn an_idea_and_the_parent_of_the_ideas_are_not_moved_and_nothing_hangs_from_them() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Mend the fence")?;
    let thought = idea(&sandbox, "ana", "A quieter fan")?;
    let mother = text(&sandbox, "SELECT id FROM task WHERE idea = 2")?;
    let other = open(&sandbox, "ana", "Dig the well")?;
    for (task, to, culprit) in [
        (&thought, &work, &thought),
        (&mother, &work, &mother),
        (&work, &thought, &thought),
        (&work, &mother, &mother),
    ] {
        let out = rejected(
            &sandbox,
            "ana",
            1,
            &["move", task, "--to", to, "--reason", "Try it"],
        )?;
        assert!(out.stderr.contains(culprit.as_str()), "{out:?}");
        assert!(out.stderr.contains("idea"), "{out:?}");
    }
    said(
        &sandbox,
        "ana",
        0,
        &["move", &work, "--to", &other, "--reason", "A task of work"],
    )?;
    Ok(())
}

// an idea or the parent of the ideas neither goes after a task nor is gone after, by an edit or by opening a task.
#[test]
fn an_idea_and_the_parent_of_the_ideas_are_not_put_in_order() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Mend the fence")?;
    let thought = idea(&sandbox, "ana", "A quieter fan")?;
    let mother = text(&sandbox, "SELECT id FROM task WHERE idea = 2")?;
    let other = open(&sandbox, "ana", "Dig the well")?;
    for (task, earlier, culprit) in [
        (&thought, &work, &thought),
        (&mother, &work, &mother),
        (&work, &thought, &thought),
        (&work, &mother, &mother),
    ] {
        let out = rejected(
            &sandbox,
            "ana",
            1,
            &["edit", task, "--after", earlier, "--reason", "Try it"],
        )?;
        assert!(out.stderr.contains(culprit.as_str()), "{out:?}");
        assert!(out.stderr.contains("idea"), "{out:?}");
    }
    for earlier in [&thought, &mother] {
        let out = rejected(
            &sandbox,
            "ana",
            1,
            &[
                "open",
                "--why",
                "Because",
                "--after",
                earlier,
                "Wait for it",
            ],
        )?;
        assert!(out.stderr.contains(earlier.as_str()), "{out:?}");
        assert!(out.stderr.contains("idea"), "{out:?}");
    }
    ordering::put_after(&sandbox, "ana", &work, &other)?;
    Ok(())
}

// the lines of the card that tell the order sit with the lines of the done-when and the stuck mark, and a child that is
// stuck and waits says both, in the order the pieces came.
#[test]
fn the_card_tells_the_order_next_to_the_done_when_and_the_stuck_mark() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = open(&sandbox, "ana", "Dig the footings")?;
    let mother = open(&sandbox, "ana", "Rebuild the shed")?;
    let child = ordering::open_after(&sandbox, "ana", "Raise the walls", &[&first])?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &child,
            "--to",
            &mother,
            "--reason",
            "Part of the shed",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["stuck", &child, "--missing", "Timber"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &mother,
            "--done-when",
            "The shed stands",
            "--reason",
            "Say it",
        ],
    )?;
    let out = run(&sandbox, "ana", &["show", &mother])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("done when: The shed stands"), "{out:?}");
    let line =
        format!("child {child} | open | Raise the walls | stuck: Timber | waits for {first}");
    assert!(out.stdout.contains(&line), "{out:?}");
    let card = run(&sandbox, "ana", &["show", &child])?;
    assert_eq!(card.code, 0, "{card:?}");
    assert!(card.stdout.contains("stuck: Timber"), "{card:?}");
    assert!(
        card.stdout
            .contains(&format!("after {first} | open | Dig the footings")),
        "{card:?}"
    );
    assert!(
        card.stdout.contains(&format!("waits for: {first}")),
        "{card:?}"
    );
    Ok(())
}

// a task that is moved or put in order is a task that moved, for the list of quiet tasks: it leaves the list, and so does
// the parent that received it, and a task that only another task goes after stays where it was.
#[test]
fn a_move_and_an_order_move_the_tasks_they_touch_for_the_quiet_list() -> TestResult {
    let (sandbox, _) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Dig the well"),
        ("home-bbbb", "Fell the oak"),
        ("home-cccc", "Mend the roof"),
        ("home-dddd", "Paint the barn"),
    ] {
        old_task(&sandbox, id, title, "ana", 30)?;
    }
    let quiet = |sandbox: &harness::Sandbox| -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let out = said(sandbox, "ana", 0, &["idle", "--no-mark"])?;
        let mut ids = listed(&out);
        ids.sort();
        Ok(ids)
    };
    assert_eq!(
        quiet(&sandbox)?,
        ["home-aaaa", "home-bbbb", "home-cccc", "home-dddd"]
    );
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            "home-aaaa",
            "--to",
            "home-bbbb",
            "--reason",
            "Part of the oak work",
        ],
    )?;
    assert_eq!(quiet(&sandbox)?, ["home-cccc", "home-dddd"]);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            "home-cccc",
            "--after",
            "home-dddd",
            "--reason",
            "The barn first",
        ],
    )?;
    assert_eq!(quiet(&sandbox)?, ["home-dddd"]);
    Ok(())
}
