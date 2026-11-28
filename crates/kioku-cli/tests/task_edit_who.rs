//! Who may edit a task: the one nobody holds, anybody who writes in its drawer; the one an agent holds, only that
//! agent; never a closed one; never a worker; and in the personal drawer only those who may write there.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{open, ready, refused, run, said, take, text};

// a task that nobody holds is edited by anybody who writes in its drawer: not only the one who opened it.
#[test]
fn a_task_nobody_holds_is_edited_by_anybody_who_may_write_in_its_drawer() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Bake bread")?;
    said(
        &sandbox,
        "bo",
        0,
        &["edit", &id, "--title", "Bake rolls", "--reason", "Smaller"],
    )?;
    said(
        &sandbox,
        "pat",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Bake buns",
            "--reason",
            "Even smaller",
        ],
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT title FROM task WHERE id = '{id}'")
        )?,
        "Bake buns"
    );
    Ok(())
}

// the task that an agent holds, in progress or parked, is edited only by that agent; another one is told who holds
// it and that a note is the way.
#[test]
fn the_task_another_agent_holds_is_not_edited_and_the_way_is_a_note() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Harvest apples")?;
    take(&sandbox, "ana", &id)?;
    let out = refused(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Harvest pears",
            "--reason",
            "Not mine",
        ],
    )?;
    assert!(out.stderr.contains("held by ana"), "{out:?}");
    assert!(out.stderr.contains("kioku note"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Harvest pears",
            "--reason",
            "Mine and active",
        ],
    )?;
    said(&sandbox, "ana", 0, &["park", &id, "--note", "Later"])?;
    let out = refused(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &id,
            "--why",
            "Other reason",
            "--reason",
            "Still not mine",
        ],
    )?;
    assert!(out.stderr.contains("held by ana"), "{out:?}");
    assert!(out.stderr.contains("kioku note"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--why",
            "The pears are ripe",
            "--reason",
            "Mine and parked",
        ],
    )?;
    Ok(())
}

// a closed task is not edited, not even by the one who closed it, and the way forward is reopening it.
#[test]
fn a_closed_task_is_not_edited_and_the_way_is_reopening() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Harvest apples")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &id, "--abandoned", "--reason", "No trees"],
    )?;
    for agent in ["ana", "bo"] {
        let out = refused(
            &sandbox,
            agent,
            1,
            &[
                "edit",
                &id,
                "--title",
                "Harvest plums",
                "--reason",
                "It is closed",
            ],
        )?;
        assert!(out.stderr.contains("kioku reopen"), "{agent}: {out:?}");
    }
    Ok(())
}

// a worker does not edit and is told to leave a jot; an agent tied to other drawers does not see the task, and the
// refusal does not tell its title; without an agent the command is badly written and names the variable.
#[test]
fn a_worker_a_tied_agent_and_nobody_do_not_edit() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let id = open(&sandbox, "ana", "Bake bread")?;
    let out = refused(
        &sandbox,
        "wil",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Bake rolls",
            "--reason",
            "By a worker",
        ],
    )?;
    assert!(out.stderr.contains("kioku jot"), "{out:?}");
    let out = refused(
        &sandbox,
        "tia",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Bake rolls",
            "--reason",
            "From a tied agent",
        ],
    )?;
    assert!(!out.all().contains("Bake bread"), "{out:?}");
    let nobody = sandbox
        .kioku(&["edit", &id, "--title", "Bake rolls", "--reason", "Nobody"])
        .run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    // a tied agent edits what is in its own drawer
    let tied = said(
        &sandbox,
        "tia",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--why",
            "x",
            "--",
            "Ship the app",
        ],
    )?;
    let tied = tasks::opened_id(&tied);
    said(
        &sandbox,
        "tia",
        0,
        &[
            "edit",
            &tied,
            "--title",
            "Ship the app today",
            "--reason",
            "Sooner",
        ],
    )?;
    Ok(())
}

// in the personal drawer only the owner and the agents the owner allowed edit; the others are told it is personal.
#[test]
fn in_the_personal_drawer_only_those_who_may_write_there_edit() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = said(
        &sandbox,
        "pat",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "x",
            "--",
            "Private chore",
        ],
    )?;
    let id = tasks::opened_id(&id);
    let out = refused(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Not so private",
            "--reason",
            "No permission",
        ],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    said(
        &sandbox,
        "kai",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Private errand",
            "--reason",
            "With permission",
        ],
    )?;
    let out = run(
        &sandbox,
        "wil",
        &["edit", &id, "--title", "Worker", "--reason", "A worker"],
    )?;
    assert_eq!(out.code, 1, "{out:?}");
    Ok(())
}
