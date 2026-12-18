//! `kioku show` and `kioku history` for a task: what it says now and everything that happened to it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, home_commit, open, open_child, ready, said, snapshot, take};

// show says the title, the reason, a line with the state, the parent, who holds it, the newest notes with their
// author, and from the closing its result, its reason and its proof; after reopening it says why; seeing does not
// take.
#[test]
fn show_tells_the_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, "ana", "Orchard plan")?;
    let id = open_child(&sandbox, "ana", &mother, "Prune trees")?;
    let before = snapshot(&sandbox)?;
    let out = said(&sandbox, "bo", 0, &["show", &id])?;
    assert!(
        out.stdout.contains("Prune trees") && out.stdout.contains("Because it is needed"),
        "{out:?}"
    );
    assert!(
        out.stdout.lines().any(|line| line == "state: open"),
        "{out:?}"
    );
    assert!(out.stdout.contains(&format!("parent: {mother}")), "{out:?}");
    assert_eq!(snapshot(&sandbox)?, before);
    take(&sandbox, "ana", &id)?;
    said(
        &sandbox,
        "bo",
        0,
        &["note", &id, "A hint from another agent"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &id, "Waiting for the spare part"],
    )?;
    let out = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        out.stdout.lines().any(|line| line == "state: parked"),
        "{out:?}"
    );
    assert!(out.stdout.contains("held by: ana"), "{out:?}");
    assert!(
        out.stdout.contains("note by bo") && out.stdout.contains("note by ana"),
        "{out:?}"
    );
    assert!(out.stdout.contains("Waiting for the spare part"), "{out:?}");
    let commit = home_commit(&sandbox)?;
    take(&sandbox, "ana", &id)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close", &id, "--done", "--proof", &commit, "--reason", "Pruned",
        ],
    )?;
    let out = said(&sandbox, "ana", 0, &["show", &id])?;
    let expected_proof = format!("proof: commit {commit}");
    for needle in [
        "state: closed",
        "result: done",
        "reason: Pruned",
        expected_proof.as_str(),
    ] {
        assert!(
            out.stdout.lines().any(|line| line == needle),
            "{needle}: {out:?}"
        );
    }
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &id, "--reason", "It grew back"],
    )?;
    let out = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        out.stdout.contains("It grew back") && out.stdout.contains("state: open"),
        "{out:?}"
    );
    assert!(
        !out.stdout.contains("Waiting for the spare part"),
        "{out:?}"
    );
    Ok(())
}

// history says everything that happened with who and when: opened, taken, parked with its note, each note, closed
// with its reason, reopened with its own; and one event for each.
#[test]
fn history_tells_everything_that_happened() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "The printer again")?;
    take(&sandbox, "ana", &id)?;
    said(&sandbox, "ana", 0, &["park", &id, "The parked note"])?;
    said(&sandbox, "bo", 0, &["note", &id, "A loose note"])?;
    let commit = home_commit(&sandbox)?;
    take(&sandbox, "ana", &id)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            &commit,
            "--reason",
            "Done once",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &id, "--reason", "It broke again"],
    )?;
    let out = said(&sandbox, "bo", 0, &["history", &id])?;
    let actions: Vec<&str> = out
        .stdout
        .lines()
        .skip(1)
        .filter_map(|line| line.split(" | ").nth(2))
        .collect();
    assert_eq!(
        actions,
        [
            "opened", "taken", "parked", "noted", "taken", "closed", "reopened"
        ],
        "{out:?}"
    );
    let expected_proof = format!("commit {commit}");
    for needle in [
        "The parked note",
        "A loose note",
        "Done once",
        expected_proof.as_str(),
        "It broke again",
        " | bo | ",
        " | ana | ",
    ] {
        assert!(out.stdout.contains(needle), "{needle}: {out:?}");
    }
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM event WHERE task = '{id}'")
        )?,
        7
    );
    Ok(())
}

// show says how many notes there are and shows the newest five; the loose ones and the parking one count.
#[test]
fn show_counts_the_notes() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Bake bread")?;
    for n in 1..=7 {
        said(
            &sandbox,
            "bo",
            0,
            &["note", &id, &format!("Note number {n}")],
        )?;
    }
    let out = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        out.stdout.contains("notes: 7 in all, the newest 5 follow"),
        "{out:?}"
    );
    assert!(
        out.stdout.contains("Note number 7") && !out.stdout.contains("Note number 2"),
        "{out:?}"
    );
    Ok(())
}

// show and history keep their place for memories: a number is a memory and an id with letters is a task; text that
// is neither is a usage error and a task that does not exist says where to look.
#[test]
fn show_tells_a_memory_from_a_task() -> TestResult {
    let (sandbox, _) = ready()?;
    sandbox.save("ana", "lesson", "The driver", "The vendor driver fixes it")?;
    let memory = said(&sandbox, "ana", 0, &["show", "1"])?;
    assert!(memory.stdout.contains("The driver"), "{memory:?}");
    said(&sandbox, "ana", 2, &["show", "abc"])?;
    said(&sandbox, "ana", 2, &["history", "abc"])?;
    let missing = said(&sandbox, "ana", 1, &["show", "home-zzzz"])?;
    assert!(missing.stderr.contains("kioku list"), "{missing:?}");
    said(&sandbox, "ana", 1, &["history", "home-zzzz"])?;
    Ok(())
}
