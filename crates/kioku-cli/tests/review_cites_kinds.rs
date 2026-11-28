//! `kioku review` and the ids that are cited: a task for the owner and an area are tasks that exist, so citing them by
//! their id is not a mistake, and an id that is like theirs but is not theirs still is.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{memory, read, section};
use tasks::{opened_id, ready, said};

// a memory cites the id of a task for the owner and the id of an area: nothing is listed; the same memory with the
// last letter of each id changed lists both, and says where they are cited.
#[test]
fn a_task_for_the_owner_and_an_area_that_are_cited_exist() -> TestResult {
    let (sandbox, _) = ready()?;
    let owner = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--why",
            "x",
            "--",
            "Pay the dock fee",
        ],
    )?);
    let area = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            "Bills of the workshop",
            "--name",
            "Shed",
            "--why",
            "x",
        ],
    )?);
    memory(
        &sandbox,
        "ana",
        "",
        "Where the money waits",
        &format!("The fee waits in {owner} and the bills hang from {area}."),
    )?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    assert!(out.stdout.starts_with("nothing smells wrong"), "{out:?}");
    let swap = |id: &str| {
        let (head, last) = id.split_at(id.len().saturating_sub(1));
        format!("{head}{}", if last == "x" { "y" } else { "x" })
    };
    let (bad_owner, bad_area) = (swap(&owner), swap(&area));
    let wrong = memory(
        &sandbox,
        "ana",
        "",
        "Where the debts wait",
        &format!("The debt waits in {bad_owner} and the sheds hang from {bad_area}."),
    )?;
    let found = read(&sandbox, "ana", 0, &["review"])?;
    let lines = section(&found, "ids and numbers that do not exist");
    assert_eq!(lines.len(), 2, "{found:?}");
    for bad in [&bad_owner, &bad_area] {
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with(&format!("{bad} in #{wrong} does not exist"))),
            "{lines:?}"
        );
    }
    Ok(())
}
