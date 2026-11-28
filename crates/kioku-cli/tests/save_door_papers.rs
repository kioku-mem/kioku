//! The door of `kioku save --task` counts only the current memories of the drawer, also those whose rule lives in a
//! paper: a pinned memory counts as any current one, a memory that was replaced does not count even though it was
//! pinned, and the pin that a replacement carries makes the new memory count and nothing more.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/saves.rs"]
mod saves;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use saves::{number, passes, saved, stopped};
use tasks::{open, ready, said};

const FIRST: (&str, &str) = (
    "Corrected invoices go out",
    "Corrected invoices go out every month",
);
const ALIKE: (&str, &str) = (
    "Corrected invoice goes out",
    "The corrected invoice goes out every month",
);
const NEW: (&str, &str) = (
    "Invoice mail",
    "The invoice mail goes out on the first of the month",
);

// a pinned memory is a current memory: a save alike to it is stopped and names it.
#[test]
fn a_pinned_memory_counts_like_any_current_one() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let first = saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    said(
        &sandbox,
        "ana",
        0,
        &["pin", &first.to_string(), "docs/invoices.md"],
    )?;
    let out = stopped(&sandbox, "ana", &task, ALIKE.0, ALIKE.1)?;
    assert!(
        out.stdout.contains(&format!("correct #{first}?")),
        "{out:?}"
    );
    Ok(())
}

// a pinned memory that was replaced does not count; the replacement carries the pin and counts as the only one.
#[test]
fn a_replaced_memory_does_not_count_even_if_it_was_pinned() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let old = saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    said(
        &sandbox,
        "ana",
        0,
        &["pin", &old.to_string(), "docs/invoices.md"],
    )?;
    let replaced = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &old.to_string(),
            "--reason",
            "Clearer",
            "--",
            NEW.0,
            NEW.1,
        ],
    )?;
    let new = number(&replaced);
    let carried = tasks::count(
        &sandbox,
        &format!("SELECT count(*) FROM pin WHERE memory = {new}"),
    )?;
    assert_eq!(
        carried, 1,
        "the pin went with the replacement: {replaced:?}"
    );
    let out = stopped(&sandbox, "ana", &task, NEW.0, NEW.1)?;
    assert!(out.stdout.contains(&format!("correct #{new}?")), "{out:?}");
    assert!(!out.stdout.contains(&format!("correct #{old}?")), "{out:?}");
    // the words of the replaced memory are alike to no current one: they go in
    passes(&sandbox, "ana", &task, FIRST.0, FIRST.1)?;
    Ok(())
}

// no way writes an archived memory today: the database does not let a memory change its state by hand, so the
// replaced ones are the only memories that are left out of the door besides the current ones. This test says it, so
// that a way to archive that comes later has to bring its own test for the door.
#[test]
fn an_archived_memory_cannot_be_written_by_hand() -> TestResult {
    let (sandbox, _) = ready()?;
    let task = open(&sandbox, "ana", "Send the invoices")?;
    let first = saved(&sandbox, "ana", &task, &[], FIRST.0, FIRST.1)?;
    let refused = sandbox.raw()?.execute(
        "UPDATE memory SET state = 'archived' WHERE id = ?1",
        [first],
    );
    let message = refused.err().map_or_default(|error| error.to_string());
    // the refusal keeps its words and says the way to replace a memory
    assert!(
        message.starts_with("a memory cannot be changed; replace it with `kioku supersede"),
        "{message}"
    );
    stopped(&sandbox, "ana", &task, ALIKE.0, ALIKE.1)?;
    Ok(())
}
