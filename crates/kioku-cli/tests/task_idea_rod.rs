//! Where the ideas meet the done-when and the memory a task comes from: an idea is written without them, and the
//! list of the tasks that come from a memory that no longer counts leaves the ideas and their parent out.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ideas::{idea, listed};
use tasks::{count, open, opened_id, ready, said, snapshot};

/// Saves a decision as `ana` and returns its number.
fn decision(sandbox: &harness::Sandbox, title: &str) -> Result<i64, Box<dyn std::error::Error>> {
    let saved = said(
        sandbox,
        "ana",
        0,
        &["save", "--kind", "decision", "--", title, "A body"],
    )?;
    saved
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| "no number in the answer of save".into())
}

// an idea is its text and, when wanted, its reason: --done-when and --decision are refused with a usage error that
// names --idea, as --name and --description are, and nothing is written, not even the parent of the ideas.
#[test]
fn an_idea_does_not_go_with_a_done_when_or_a_decision() -> TestResult {
    let (sandbox, _) = ready()?;
    let memory = decision(&sandbox, "Gate stays white")?.to_string();
    let before = snapshot(&sandbox)?;
    let bad: [(&str, &[&str]); 3] = [
        (
            "--done-when",
            &[
                "open",
                "--idea",
                "A thought",
                "--done-when",
                "It is written",
            ],
        ),
        (
            "--decision",
            &["open", "--idea", "A thought", "--decision", &memory],
        ),
        (
            "--done-when",
            &[
                "open",
                "--idea",
                "A thought",
                "--decision",
                &memory,
                "--done-when",
                "It is written",
            ],
        ),
    ];
    for (option, args) in bad {
        let out = said(&sandbox, "ana", 2, args)?;
        assert!(
            out.stderr
                .contains(&format!("--idea does not go with {option}")),
            "{args:?}: {out:?}"
        );
    }
    assert_eq!(snapshot(&sandbox)?, before);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 0);
    // an idea still goes with its reason, and a task still goes with both
    said(&sandbox, "ana", 0, &["open", "--idea", "A thought"])?;
    let task = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--decision",
            &memory,
            "--done-when",
            "The gate is white",
            "Paint the gate",
        ],
    )?;
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE idea = 0")?,
        1
    );
    assert!(!opened_id(&task).is_empty(), "{task:?}");
    Ok(())
}

// the list of what comes from a memory that no longer counts is a list of work: an idea that was pinned to an old
// memory by an edit, and the parent of the ideas, stay out of it, and --ideas is the list that shows the idea.
#[test]
fn the_list_of_old_decisions_leaves_out_the_ideas_and_their_parent() -> TestResult {
    let (sandbox, _) = ready()?;
    let old = decision(&sandbox, "Gate stays white")?;
    let task = open(&sandbox, "ana", "Mend the roof")?;
    let pinned = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--decision",
            &old.to_string(),
            "Paint the gate white",
        ],
    )?;
    let pinned = opened_id(&pinned);
    let thought = idea(&sandbox, "ana", "Paint the shed too")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &thought,
            "--decision",
            &old.to_string(),
            "--reason",
            "It comes from the gate",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &old.to_string(),
            "--reason",
            "It changed",
            "--",
            "Gate goes blue",
            "A new body",
        ],
    )?;
    let listing = said(&sandbox, "ana", 0, &["list", "--old-decision"])?;
    assert_eq!(
        listed(&listing),
        std::slice::from_ref(&pinned),
        "{listing:?}"
    );
    assert!(
        listing.stdout.contains("a memory that no longer counts"),
        "{listing:?}"
    );
    assert!(!listing.stdout.contains(&task), "{listing:?}");
    assert!(!listing.stdout.contains(&thought), "{listing:?}");
    let ideas = said(&sandbox, "ana", 0, &["list", "--ideas", "--old-decision"])?;
    assert_eq!(listed(&ideas), std::slice::from_ref(&thought), "{ideas:?}");
    assert!(
        ideas
            .stdout
            .contains("alive ideas from a memory that no longer counts"),
        "{ideas:?}"
    );
    let all = said(&sandbox, "ana", 0, &["list", "--all", "--old-decision"])?;
    assert_eq!(listed(&all), [pinned], "{all:?}");
    let today = said(&sandbox, "ana", 0, &["list", "--today", "--old-decision"])?;
    assert!(!today.stdout.contains(&thought), "{today:?}");
    Ok(())
}
