//! An idea is edited like any task: it keeps its mark and its holder, and it is the same only as another idea.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ideas::{idea, listed};
use tasks::{count, open, said, state};

// the text of an idea is changed with a reason, the idea is still an idea of the same holder, and it stays with the
// ideas and out of the work.
#[test]
fn an_idea_is_edited_and_stays_an_idea() -> TestResult {
    let (sandbox, _) = tasks::ready()?;
    let work = open(&sandbox, "ana", "Fix the roof")?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    let edited = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &parrot,
            "--title",
            "Teach the parrot to sing",
            "--reason",
            "Whistling was too small",
        ],
    )?;
    assert!(edited.stdout.contains(&parrot), "{edited:?}");
    assert_eq!(state(&sandbox, &parrot)?, "parked ana");
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT idea FROM task WHERE id = '{parrot}'")
        )?,
        1
    );
    let ideas = said(&sandbox, "ana", 0, &["list", "--ideas"])?;
    assert_eq!(listed(&ideas), std::slice::from_ref(&parrot), "{ideas:?}");
    assert!(ideas.stdout.contains("sing"), "{ideas:?}");
    let listing = said(&sandbox, "ana", 0, &["list"])?;
    assert_eq!(listed(&listing), [work], "{listing:?}");
    let found = said(&sandbox, "ana", 0, &["search", "sing"])?;
    assert_eq!(listed(&found), [parrot], "{found:?}");
    Ok(())
}

// another agent does not edit the idea of the one who holds it, as with any task.
#[test]
fn an_idea_is_edited_only_by_who_holds_it() -> TestResult {
    let (sandbox, _) = tasks::ready()?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    let refused = said(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &parrot,
            "--title",
            "Teach the cat",
            "--reason",
            "Mine now",
        ],
    )?;
    assert!(refused.stderr.contains("held by ana"), "{refused:?}");
    Ok(())
}

// the new text of an idea is the same only as the text of another idea: a task of work with those words does not
// stop it, and neither does an idea stop the edit of a task.
#[test]
fn an_edit_looks_for_the_same_only_among_its_own_mark() -> TestResult {
    let (sandbox, _) = tasks::ready()?;
    let first = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    let second = idea(&sandbox, "ana", "Bake a cake")?;
    let task = open(&sandbox, "ana", "Fix the roof")?;
    let twin = said(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &second,
            "--title",
            "Teach the parrot to whistle",
            "--reason",
            "Same thought",
        ],
    )?;
    assert!(
        twin.stderr.contains("same") && twin.stderr.contains(&first),
        "{twin:?}"
    );
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &second,
            "--title",
            "Fix the roof",
            "--reason",
            "The roof is the thought",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &task,
            "--title",
            "Teach the parrot to whistle",
            "--reason",
            "A job now",
        ],
    )?;
    Ok(())
}
