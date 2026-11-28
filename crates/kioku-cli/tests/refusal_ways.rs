//! Refusals of the terminal that said no without saying what to do instead: taking a closed task, saving into a task
//! that does not exist, replacing a memory that was replaced already, and naming a drawer that does not exist.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{open, ready, refused, said, take};

// a closed task is not taken: the answer says how to reopen it and that a task can be opened under it.
#[test]
fn taking_a_closed_task_names_reopening_it_and_opening_a_child() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Sweep the yard")?;
    take(&sandbox, "ana", &id)?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &id, "--abandoned", "--reason", "Gone for good"],
    )?;
    let out = refused(&sandbox, "ana", 1, &["take", &id])?;
    assert!(
        out.stderr.contains(&format!("kioku reopen {id} --reason")),
        "{out:?}"
    );
    assert!(
        out.stderr
            .contains(&format!("kioku open --parent {id} --why")),
        "{out:?}"
    );
    Ok(())
}

// saving into a task that is not there says so, sends to the lists, and names the other way: saving the memory loose
// with its kind in a drawer. A jot into a task that is not there is not told about a kind.
#[test]
fn saving_into_a_task_that_does_not_exist_names_the_loose_way() -> TestResult {
    let (sandbox, _) = ready()?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "save",
            "--task",
            "app-zzzz",
            "--kind",
            "lesson",
            "--",
            "To nowhere",
            "body",
        ],
    )?;
    for word in [
        "there is no task 'app-zzzz'",
        "kioku list",
        "kioku search",
        "--kind",
        "--drawer",
    ] {
        assert!(out.stderr.contains(word), "{word}: {out:?}");
    }
    let jot = refused(&sandbox, "ana", 1, &["jot", "--task", "app-zzzz", "a note"])?;
    assert!(
        jot.stderr.contains("there is no task 'app-zzzz'"),
        "{jot:?}"
    );
    assert!(!jot.stderr.contains("--kind"), "{jot:?}");
    Ok(())
}

// replacing a memory that was replaced says which one counts today and gives the whole command that replaces that
// one, with the number written without the hash.
#[test]
fn replacing_what_was_replaced_gives_the_command_for_the_memory_of_today() -> TestResult {
    let (sandbox, _) = ready()?;
    said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "--", "First note", "alpha body"],
    )?;
    let second = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            "1",
            "--reason",
            "Sharper",
            "--",
            "First note again",
            "alpha body again",
        ],
    )?;
    assert!(second.stdout.starts_with("saved #2"), "{second:?}");
    for agent in ["ana", "bo"] {
        let out = refused(
            &sandbox,
            agent,
            1,
            &[
                "supersede",
                "1",
                "--reason",
                "Again",
                "--",
                "Third",
                "gamma body",
            ],
        )?;
        for word in [
            "memory #1 is superseded",
            "the one that counts today is #2",
            "use #2 instead",
            "kioku supersede 2 --reason",
        ] {
            assert!(out.stderr.contains(word), "{word}: {out:?}");
        }
    }
    Ok(())
}

// a drawer that does not exist is not guessed, and the drawers the agent sees are listed.
#[test]
fn a_drawer_that_does_not_exist_lists_the_drawers_the_agent_sees() -> TestResult {
    let (sandbox, _) = ready()?;
    for agent in ["ana", "bo"] {
        let out = refused(
            &sandbox,
            agent,
            1,
            &[
                "open",
                "--drawer",
                "nowhere",
                "--why",
                "x",
                "--",
                "Lost task",
            ],
        )?;
        assert!(out.stderr.contains("unknown drawer 'nowhere'"), "{out:?}");
        assert!(out.stderr.contains("never guessed"), "{out:?}");
        let shown = said(&sandbox, agent, 0, &["list", "--drawers"])?;
        for id in ["home", "app", "personal"] {
            assert!(
                shown.stdout.contains(&format!("drawer {id} |")),
                "{shown:?}"
            );
            assert!(out.stderr.contains(id), "{id}: {out:?}");
        }
    }
    Ok(())
}
