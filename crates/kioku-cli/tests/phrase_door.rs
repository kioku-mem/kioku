//! The phrase of the owner and the doors of the house. The phrase is saved as a decision of its task straight, so the
//! door of saving that stops memories that look alike never stops it: the same words said twice in a task are two
//! decisions. Opening a task for the owner is a different matter: it goes through the door of opening, like any task.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::{owner_open, refuse};
use tasks::{count, ready, said};

// two phrases that are the same words, in the same task, are both kept and neither is stopped with exit 4.
#[test]
fn two_alike_phrases_in_a_task_are_both_kept() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Choose the colour of the fence")?;
    let first = said(
        &sandbox,
        "bo",
        0,
        &[
            "stuck",
            &id,
            "--missing",
            "His colour",
            "--ok",
            "Pat says wait for the paint shop",
        ],
    )?;
    assert!(first.stdout.contains("proof: memory #"), "{first:?}");
    let second = said(
        &sandbox,
        "bo",
        0,
        &[
            "stuck",
            &id,
            "--clear",
            "--ok",
            "Pat says wait for the paint shop",
        ],
    )?;
    assert!(second.stdout.contains("proof: memory #"), "{second:?}");
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{id}' AND kind = 'decision'")
        )?,
        2
    );
    Ok(())
}

// a task for the owner whose title is alike to a live one is stopped by the door of opening, and goes with --new.
#[test]
fn opening_for_the_owner_goes_through_the_door_of_opening() -> TestResult {
    let (sandbox, _app) = ready()?;
    owner_open(&sandbox, "bo", "Choose the colour of the fence")?;
    refuse(
        &sandbox,
        "bo",
        1,
        &[
            "open",
            "--for",
            "owner",
            "--why",
            "x",
            "--",
            "Choose the colour of the old fence",
        ],
        &["alike", "--new"],
    )?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--new",
            "--why",
            "x",
            "--",
            "Choose the colour of the old fence",
        ],
    )?;
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE for_owner = 1")?,
        2
    );
    Ok(())
}
