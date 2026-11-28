//! The door of `kioku save --task` counts the current memories of the drawer wherever they live: the ones of a task
//! that is closed and the ones of an idea count like the rest, and the answer names the task where they are. (The
//! search leaves the memories of closed steps out; the door does not.)

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/saves.rs"]
mod saves;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ideas::idea;
use saves::{saved, stopped};
use tasks::{open, ready, said};

const FIRST: (&str, &str) = (
    "Corrected invoices go out",
    "Corrected invoices go out every month",
);

// a memory of a task that was closed is still current: the same words saved into another task are stopped and the
// answer says in which task the memory is.
#[test]
fn a_memory_of_a_closed_task_still_counts() -> TestResult {
    let (sandbox, _) = ready()?;
    let old = open(&sandbox, "ana", "Send the invoices")?;
    let first = saved(&sandbox, "ana", &old, &[], FIRST.0, FIRST.1)?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &old, "--abandoned", "--reason", "Done elsewhere"],
    )?;
    let other = open(&sandbox, "ana", "Pay the bills")?;
    let out = stopped(&sandbox, "ana", &other, FIRST.0, FIRST.1)?;
    assert!(
        out.stdout.contains(&format!("correct #{first}?")),
        "{out:?}"
    );
    assert!(out.stdout.contains(&format!("| in {old}")), "{out:?}");
    Ok(())
}

// a memory kept in an idea counts too, and the answer names the idea.
#[test]
fn a_memory_of_an_idea_counts_too() -> TestResult {
    let (sandbox, _) = ready()?;
    let written = idea(&sandbox, "ana", "Try a quieter fan")?;
    let first = saved(&sandbox, "ana", &written, &[], FIRST.0, FIRST.1)?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let out = stopped(&sandbox, "ana", &task, FIRST.0, FIRST.1)?;
    assert!(
        out.stdout.contains(&format!("correct #{first}?")),
        "{out:?}"
    );
    assert!(out.stdout.contains(&format!("| in {written}")), "{out:?}");
    Ok(())
}
