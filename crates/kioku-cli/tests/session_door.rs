//! The door of `kioku save --task` and the notes of a session: an agreement is a word that was dictated, so it is
//! saved even when it looks alike to another one of the same task; and a save that the door stops does not note the
//! rung of the session, because a command that does not come out well does not move it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/saves.rs"]
mod saves;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use saves::{passes, stopped};
use sessions::{rung, said_in};
use tasks::{count, open, ready};

const SESSION: &str = "abcdefghijkl";

// two agreements of other keys with almost the same text are both memories of the task: they do not go through the
// door. The same words saved by hand in that task are stopped all the same, and name both.
#[test]
fn two_agreements_with_alike_texts_are_both_saved() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", SESSION, 0, &["take", &task])?;
    for key in ["month", "week"] {
        let out = said_in(
            &sandbox,
            "ana",
            SESSION,
            0,
            &["session", "agree", key, "The gate hangs on two new hinges"],
        )?;
        assert!(
            out.stdout.lines().any(|line| line.starts_with("memory #")),
            "{key}: {out:?}"
        );
    }
    let current = count(
        &sandbox,
        &format!("SELECT count(*) FROM memory WHERE task = '{task}' AND state = 'current'"),
    )?;
    assert_eq!(current, 2);
    let by_hand = stopped(
        &sandbox,
        "ana",
        &task,
        "The gate",
        "The gate hangs on two new hinges",
    )?;
    assert_eq!(saves::memory_lines(&by_hand).len(), 2, "{by_hand:?}");
    Ok(())
}

// a save that the door stops leaves the rung of the session as it was; the same save with --new notes it.
#[test]
fn a_stopped_save_does_not_note_the_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Mend the gate")?;
    passes(
        &sandbox,
        "ana",
        &task,
        "Hinges",
        "The gate hangs on two new hinges",
    )?;
    let before = rung(&sandbox, "other")?;
    let args = [
        "save",
        "--task",
        &task,
        "--kind",
        "lesson",
        "--",
        "Hinges",
        "The gate hangs on two new hinges",
    ];
    let out = said_in(&sandbox, "ana", "other", 4, &args)?;
    assert!(out.stdout.contains("stopped before saving"), "{out:?}");
    assert_eq!(rung(&sandbox, "other")?, before);
    let ticket = out.stdout.lines().last().unwrap_or_default();
    let ticket = ticket.rsplit(' ').next().unwrap_or_default();
    let mut forced = args.to_vec();
    forced.insert(5, "--new");
    forced.insert(6, ticket);
    said_in(&sandbox, "ana", "other", 0, &forced)?;
    assert_eq!(rung(&sandbox, "other")?, task);
    Ok(())
}
