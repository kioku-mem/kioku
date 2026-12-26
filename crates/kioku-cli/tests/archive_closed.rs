//! Closing a task from the terminal puts away its progress, and `kioku admin archive-closed` does the same with what the
//! tasks that were already closed left behind.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult, numbers};
use std::error::Error;
use tasks::{count, open, open_child, ready, run};

const PENDING: &str = "SELECT (SELECT count(*) FROM memory WHERE state = 'current' AND kind = 'task') * 100 \
     + (SELECT count(*) FROM jot WHERE state = 'unverified')";

fn done(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let out = run(sandbox, agent, args)?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(out)
}

fn owner(sandbox: &Sandbox, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let out = sandbox.kioku(args).run()?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(out)
}

fn save(sandbox: &Sandbox, task: &str, kind: &str, title: &str) -> TestResult {
    let out = sandbox
        .kioku(&[
            "save",
            "--task",
            task,
            "--kind",
            kind,
            "--",
            title,
            "Some body.",
        ])
        .agent("ana")
        .past_the_door()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

fn abandon(sandbox: &Sandbox, task: &str, more: &[&str]) -> TestResult {
    let mut args = vec!["close", task, "--abandoned", "--reason", "Not needed"];
    args.extend(more);
    done(sandbox, "ana", &args)?;
    Ok(())
}

// a search after the closing gives what was decided and not the progress nor the clue; `--archived` and `show --all` still
// give the progress, and so does its history.
#[test]
fn closing_leaves_what_was_decided_in_sight() -> TestResult {
    let (sandbox, _app) = ready()?;
    let work = open(&sandbox, "ana", "Raise the wall")?;
    save(&sandbox, &work, "decision", "Mortar of lime")?;
    save(&sandbox, &work, "task", "Mortar half done")?;
    done(
        &sandbox,
        "ana",
        &["jot", "--task", &work, "--", "mortar clue"],
    )?;
    abandon(&sandbox, &work, &[])?;

    let found = done(&sandbox, "ana", &["search", "mortar"])?;
    assert_eq!(numbers(&found), [1], "{found:?}");
    assert!(!found.stdout.contains("mortar clue"), "{found:?}");
    let cold = done(&sandbox, "ana", &["search", "--archived", "mortar"])?;
    assert_eq!(numbers(&cold), [1, 2], "{cold:?}");
    let whole = done(&sandbox, "ana", &["show", &work, "--all"])?;
    assert!(whole.stdout.contains("Mortar half done"), "{whole:?}");
    let shown = done(&sandbox, "ana", &["show", "2"])?;
    assert!(shown.stdout.contains("archived"), "{shown:?}");
    done(&sandbox, "ana", &["history", "2"])?;
    Ok(())
}

// the tasks that close together, below one or beside it, put away their progress too.
#[test]
fn the_children_put_away_their_progress_with_their_parent() -> TestResult {
    let (sandbox, _app) = ready()?;
    let work = open(&sandbox, "ana", "Raise the wall")?;
    let step = open_child(&sandbox, "ana", &work, "Mix the lime")?;
    for task in [&work, &step] {
        save(&sandbox, task, "task", &format!("Progress of {task}"))?;
        done(&sandbox, "ana", &["jot", "--task", task, "--", "a clue"])?;
    }
    abandon(&sandbox, &work, &["--close-children"])?;
    assert_eq!(count(&sandbox, PENDING)?, 0);
    Ok(())
}

/// A house where two drawers have closed tasks with progress and clues that came after the closing, and a live task.
fn with_leftovers() -> Result<Sandbox, Box<dyn Error>> {
    let (sandbox, app) = ready()?;
    let work = open(&sandbox, "ana", "Raise the wall")?;
    let opened = sandbox
        .kioku(&["open", "--why", "It is needed", "--", "Paint the door"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let paint = tasks::opened_id(&opened);
    let live = open(&sandbox, "ana", "Sweep the yard")?;
    abandon(&sandbox, &work, &[])?;
    abandon(&sandbox, &paint, &[])?;
    for (task, title) in [
        (&work, "Bricks laid"),
        (&work, "Lime bought"),
        (&paint, "First coat"),
        (&live, "Half swept"),
    ] {
        save(&sandbox, task, "task", title)?;
    }
    save(&sandbox, &work, "lesson", "Lime burns")?;
    done(&sandbox, "ana", &["jot", "--task", &work, "--", "a clue"])?;
    done(&sandbox, "ana", &["jot", "--task", &live, "--", "a clue"])?;
    Ok(sandbox)
}

// without --apply it tells and writes nothing; with it, it does exactly that, and the second time there is nothing to do.
#[test]
fn archive_closed_tells_first_and_does_it_once() -> TestResult {
    let sandbox = with_leftovers()?;
    let counts = "memories 3 | jots 1\ndrawer app | memories 1 | jots 0\ndrawer home | memories 2 | jots 1\n";
    let events = "SELECT count(*) FROM event";
    let before = count(&sandbox, events)?;
    let told = owner(&sandbox, &["admin", "archive-closed"])?;
    assert_eq!(
        told.stdout,
        format!(
            "would archive what the closed tasks left | {counts}nothing was changed: add --apply to do it\n"
        )
    );
    assert_eq!(count(&sandbox, PENDING)?, 402);
    assert_eq!(count(&sandbox, events)?, before);

    let applied = owner(&sandbox, &["admin", "archive-closed", "--apply"])?;
    assert_eq!(
        applied.stdout,
        format!("archived what the closed tasks left | {counts}")
    );
    assert_eq!(count(&sandbox, PENDING)?, 101);
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM event WHERE action = 'reviewed' AND agent = 'pat'"
        )?,
        1
    );
    let doctor = owner(&sandbox, &["admin", "doctor"])?;
    assert!(
        doctor.stdout.contains("memory_index_check ok"),
        "{doctor:?}"
    );

    let again = owner(&sandbox, &["admin", "archive-closed", "--apply"])?;
    assert_eq!(
        again.stdout,
        "archived what the closed tasks left | memories 0 | jots 0\n"
    );
    let nothing = owner(&sandbox, &["admin", "archive-closed"])?;
    assert_eq!(
        nothing.stdout,
        "would archive what the closed tasks left | memories 0 | jots 0\nnothing to do\n"
    );
    Ok(())
}

// only the owner does it, and a badly written command changes nothing.
#[test]
fn archive_closed_is_of_the_owner() -> TestResult {
    let sandbox = with_leftovers()?;
    for agent in ["ana", "wil"] {
        for args in [
            &["admin", "archive-closed"][..],
            &["admin", "archive-closed", "--apply"],
        ] {
            let out = run(&sandbox, agent, args)?;
            assert_eq!(out.code, 1, "{agent}: {out:?}");
            assert!(out.stderr.contains("owner"), "{agent}: {out:?}");
        }
    }
    for args in [
        &["admin", "archive-closed", "extra"][..],
        &["admin", "archive-closed", "--yes"],
        &["search", "--apply", "lime"],
    ] {
        let out = sandbox.kioku(args).run()?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
    }
    assert_eq!(count(&sandbox, PENDING)?, 402);
    Ok(())
}
