//! A task that waits for the owner of the house: how it is opened, how it shows, who may take it and the ways the
//! command refuses.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use owner::{owner_open, refuse};
use tasks::{count, open, ready, run, said, state, text};

// opening for the owner leaves the task parked, held by the owner, marked and with its note by the one who opened it;
// an ordinary task is not marked; a child can hang from another task and a tied agent opens one in its own drawer.
#[test]
fn a_task_for_the_owner_is_born_parked_held_by_him_and_marked() -> TestResult {
    let (sandbox, _app) = ready()?;
    let plain = open(&sandbox, "bo", "Sand the deck")?;
    let id = owner_open(&sandbox, "bo", "Review the prototype")?;
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT for_owner || created_by FROM task WHERE id = '{id}'")
        )?,
        "1bo"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT for_owner FROM task WHERE id = '{plain}'")
        )?,
        0
    );
    assert_eq!(
        count(
            &sandbox,
            &format!(
                "SELECT count(*) FROM task_note WHERE task = '{id}' AND author = 'bo' AND parking = 1 AND text = 'waiting for the owner'"
            )
        )?,
        1
    );
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        shown.stdout.lines().any(|line| line == "for owner: pat"),
        "{shown:?}"
    );
    assert!(shown.stdout.contains("waiting for the owner"), "{shown:?}");
    let plain_card = said(&sandbox, "ana", 0, &["show", &plain])?;
    assert!(!plain_card.stdout.contains("for owner"), "{plain_card:?}");
    let listed = said(&sandbox, "ana", 0, &["list"])?;
    let owned = listed
        .stdout
        .lines()
        .find(|line| line.starts_with(&id))
        .unwrap_or_default();
    assert!(
        owned.starts_with(&format!("{id} | parked | Review the prototype")),
        "{owned}"
    );
    assert!(owned.ends_with(" | for owner"), "{owned}");
    let ordinary = listed
        .stdout
        .lines()
        .find(|line| line.starts_with(&plain))
        .unwrap_or_default();
    assert!(!ordinary.contains("for owner"), "{ordinary}");
    // under a parent, and by an agent tied to its drawer
    let child = said(
        &sandbox,
        "bo",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--parent",
            &plain,
            "--why",
            "x",
            "Ask about colours",
        ],
    )?;
    assert!(
        child.stdout.starts_with(&format!(
            "opened {} | drawer home | parked | for owner\nchild of {plain}",
            tasks::opened_id(&child)
        )),
        "{child:?}"
    );
    sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    let tied = said(
        &sandbox,
        "tia",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--drawer",
            "app",
            "--why",
            "x",
            "Ship the logo",
        ],
    )?;
    assert!(
        tied.stdout.ends_with("| drawer app | parked | for owner\n"),
        "{tied:?}"
    );
    Ok(())
}

// the owner of another house is another name, and the task is his: the program writes no name.
#[test]
fn the_owner_is_whoever_the_house_says() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("zed", &["kim"])?;
    let out = run(
        &sandbox,
        "kim",
        &["open", "--for", "owner", "--why", "x", "Ask the owner"],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        text(
            &sandbox,
            "SELECT holder || ' ' || for_owner || ' ' || state FROM task"
        )?,
        "zed 1 parked"
    );
    Ok(())
}

// only the word owner is understood, an idea is not asked of the owner, a worker leaves a jot, an anonymous caller is
// told to say who it is, and nothing is written in any of these cases.
#[test]
fn opening_for_the_owner_is_refused_when_it_is_asked_wrong() -> TestResult {
    let (sandbox, _app) = ready()?;
    refuse(
        &sandbox,
        "bo",
        1,
        &["open", "--for", "bo", "--why", "x", "Give it to a mate"],
        &["owner"],
    )?;
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "open",
            "--idea",
            "Idea for the owner",
            "--for",
            "owner",
            "--why",
            "x",
        ],
        &["--idea"],
    )?;
    refuse(
        &sandbox,
        "wil",
        1,
        &["open", "--for", "owner", "--why", "x", "A worker asks"],
        &["kioku jot"],
    )?;
    let nobody = sandbox
        .kioku(&["open", "--for", "owner", "--why", "x", "Nobody asks"])
        .run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.all().contains("KIOKU_AGENT"), "{nobody:?}");
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "open",
            "--for",
            "owner",
            "--after",
            "home-aaaa",
            "--why",
            "x",
            "Ordered at birth",
        ],
        &["--ok"],
    )?;
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 0);
    Ok(())
}

// nobody but the owner takes a task of the owner; anybody leaves a note on it; the owner takes it and keeps the mark.
#[test]
fn only_the_owner_takes_a_task_of_the_owner() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Review the prototype")?;
    let held = refuse(
        &sandbox,
        "bo",
        1,
        &["take", &id],
        &["held by pat", "kioku note"],
    )?;
    assert!(held.all().contains(&id), "{held:?}");
    refuse(&sandbox, "ana", 1, &["take", &id], &["held by pat"])?;
    said(&sandbox, "bo", 0, &["note", &id, "Waiting for a look"])?;
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    said(&sandbox, "pat", 0, &["take", &id])?;
    assert_eq!(state(&sandbox, &id)?, "active pat");
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT for_owner FROM task WHERE id = '{id}'")
        )?,
        1
    );
    Ok(())
}
