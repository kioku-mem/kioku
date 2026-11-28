//! A phrase of the owner serves the one command that wrote it: once the command ends, nobody can use that phrase
//! again with a statement written by hand, even while it is still the newest memory of the house.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::owner_open;
use tasks::{count, ready, said};

// a command with a phrase changes the task; the same phrase, still the newest memory, does not open the way for a
// second change by hand, in any of the tables a change is written to.
#[test]
fn a_phrase_is_closed_when_its_command_ends() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Choose the colour")?;
    let other = owner_open(&sandbox, "bo", "Hang the lamp")?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "stuck",
            &id,
            "--missing",
            "An answer",
            "--ok",
            "Waiting for him",
        ],
    )?;
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM owner_phrase WHERE closed = 1"
        )?,
        1
    );
    let raw = sandbox.raw()?;
    for statement in [
        format!("INSERT INTO task_stuck (task, agent, missing) VALUES ('{id}', 'bo', 'By hand')"),
        format!(
            "INSERT INTO task_move (task, agent, to_parent, reason) VALUES ('{id}', 'bo', '{other}', 'By hand')"
        ),
        format!(
            "INSERT INTO task_edit (task, agent, reason, title, why) SELECT id, 'bo', 'By hand', 'Changed', why FROM task WHERE id = '{id}'"
        ),
    ] {
        let failed = raw
            .execute_batch(&statement)
            .err()
            .map_or_else(String::new, |error| error.to_string());
        assert!(
            failed.contains("phrase of the owner"),
            "{statement}: {failed}"
        );
    }
    // a closed phrase is not opened again, and nothing else of it changes
    for statement in [
        "UPDATE owner_phrase SET closed = 0",
        "UPDATE owner_phrase SET task = 'home-aaaa'",
    ] {
        assert!(raw.execute_batch(statement).is_err(), "{statement}");
    }
    Ok(())
}
