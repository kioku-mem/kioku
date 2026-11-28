//! The tasks that wait for the owner and the sessions. The rung of a session is the task where the session goes: a
//! task that the owner holds and the session never took is not that place. Opening a task for the owner, closing one
//! with the phrase, giving one to him and disputing do their work with a session as they do without it, and the steps
//! they write are the steps of any close: only a take carries the session.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::{give, save_in};
use sessions::{rung, said_in};
use tasks::{count, open, ready};

// opening a task for the owner, giving him one, closing one with his phrase and disputing, all from a session that has
// taken a task of its own: the rung stays where the session took it, and the closing step carries no session.
#[test]
fn a_session_does_not_go_to_a_task_of_the_owner() -> TestResult {
    let (sandbox, _) = ready()?;
    let mine = open(&sandbox, "bo", "Orchard work")?;
    said_in(&sandbox, "bo", "s1", 0, &["take", &mine])?;
    assert_eq!(rung(&sandbox, "s1")?, mine);
    let out = said_in(
        &sandbox,
        "bo",
        "s1",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--why",
            "He chooses",
            "--",
            "Pick the paint",
        ],
    )?;
    let asked = tasks::opened_id(&out);
    assert_eq!(rung(&sandbox, "s1")?, mine, "opening for the owner");
    let plain = open(&sandbox, "bo", "Wire the garden")?;
    said_in(
        &sandbox,
        "bo",
        "s1",
        0,
        &give(&plain, "owner", Some("He wants it")),
    )?;
    assert_eq!(rung(&sandbox, "s1")?, mine, "giving a task to the owner");
    let first = save_in(&sandbox, "ana", &mine, "knowledge", "Notice a day ahead")?;
    let second = save_in(&sandbox, "bo", &mine, "knowledge", "Ring the client")?;
    said_in(
        &sandbox,
        "bo",
        "s1",
        0,
        &["dispute", &first, "--against", &second],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, mine, "disputing");
    let mother = open(&sandbox, "bo", "Decorate the porch")?;
    said_in(
        &sandbox,
        "bo",
        "s1",
        0,
        &[
            "move",
            &asked,
            "--to",
            &mother,
            "--reason",
            "It is about paint",
            "--ok",
            "Under the paint",
        ],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, mine, "moving a task of the owner");
    said_in(
        &sandbox,
        "bo",
        "s1",
        0,
        &[
            "close",
            &asked,
            "--abandoned",
            "--reason",
            "No longer",
            "--ok",
            "He said drop it",
        ],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, mine, "closing with the phrase");
    assert_eq!(
        count(
            &sandbox,
            &format!(
                "SELECT count(*) FROM task_step WHERE task = '{asked}' AND session IS NOT NULL"
            )
        )?,
        0
    );
    Ok(())
}

// a session with no rung yet is not given one by a task of the owner either.
#[test]
fn a_task_of_the_owner_is_not_the_first_rung_of_a_session() -> TestResult {
    let (sandbox, _) = ready()?;
    said_in(
        &sandbox,
        "bo",
        "s2",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--why",
            "He chooses",
            "--",
            "Pick the paint",
        ],
    )?;
    assert_eq!(rung(&sandbox, "s2")?, "none");
    Ok(())
}
