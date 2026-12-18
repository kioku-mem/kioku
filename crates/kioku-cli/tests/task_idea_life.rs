//! What an idea lives like once it is written: search finds it, only the one who wrote it moves it, it does not take
//! the place of the task in progress, and it is closed and reopened like any task without coming back to the work.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ideas::{idea, listed};
use tasks::{count, home_commit, open, ready, said, state, take, text};

// search finds an idea by its words, alive or closed, in the block of the tasks with the line of any task, and
// does not show the parent of the ideas.
#[test]
fn search_finds_an_idea_by_its_words_and_leaves_the_parent_out() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open(&sandbox, "ana", "Fix the roof")?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    let found = said(&sandbox, "ana", 0, &["search", "parrot"])?;
    assert_eq!(listed(&found), std::slice::from_ref(&parrot), "{found:?}");
    assert!(
        found
            .stdout
            .lines()
            .any(|line| line.starts_with(&format!("{parrot} | parked | "))),
        "{found:?}"
    );
    let work = said(&sandbox, "ana", 0, &["search", "roof"])?;
    assert_eq!(listed(&work), [roof], "{work:?}");
    // the parent is not a thing to find
    let mother = said(&sandbox, "ana", 0, &["search", "ideas"])?;
    assert!(!mother.stdout.contains("Ideas of"), "{mother:?}");
    // closed, it is found still
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &parrot,
            "--abandoned",
            "--reason",
            "The parrot refuses",
        ],
    )?;
    let closed = said(&sandbox, "ana", 0, &["search", "parrot"])?;
    assert!(
        closed
            .stdout
            .lines()
            .any(|line| line.starts_with(&format!("{parrot} | closed | "))),
        "{closed:?}"
    );
    Ok(())
}

// the one who wrote an idea holds it: another agent neither takes it nor closes it, and is told who holds it and
// that a note is the way; a note from anybody goes in.
#[test]
fn an_idea_is_held_by_who_wrote_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    let take_it = said(&sandbox, "bo", 1, &["take", &parrot])?;
    assert!(
        take_it.stderr.contains("held by ana") && take_it.stderr.contains("kioku note"),
        "{take_it:?}"
    );
    let close_it = said(
        &sandbox,
        "bo",
        1,
        &["close", &parrot, "--abandoned", "--reason", "Not mine"],
    )?;
    assert!(close_it.stderr.contains("held by ana"), "{close_it:?}");
    let noted = said(&sandbox, "bo", 0, &["note", &parrot, "Parrots can learn"])?;
    assert!(
        noted.stdout.starts_with(&format!("noted {parrot}")),
        "{noted:?}"
    );
    assert_eq!(state(&sandbox, &parrot)?, "parked ana");
    let own = idea(&sandbox, "bo", "Bake a cake")?;
    let theirs = said(
        &sandbox,
        "ana",
        1,
        &["close", &own, "--abandoned", "--reason", "Mine now"],
    )?;
    assert!(theirs.stderr.contains("held by bo"), "{theirs:?}");
    said(
        &sandbox,
        "bo",
        0,
        &["close", &own, "--abandoned", "--reason", "No flour"],
    )?;
    Ok(())
}

// an idea does not take the place of the task in progress, in either direction: taking an idea parks nothing, and
// taking a task parks the task that was in progress and leaves the idea in progress alone.
#[test]
fn an_idea_does_not_take_the_place_of_the_task_in_progress() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open(&sandbox, "ana", "Fix the roof")?;
    take(&sandbox, "ana", &roof)?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    assert_eq!(state(&sandbox, &roof)?, "active ana");
    // a task taken parks the task in progress and not the idea
    let yard = open(&sandbox, "ana", "Sweep the yard")?;
    let taken = said(&sandbox, "ana", 0, &["take", &yard])?;
    assert!(
        taken.stdout.starts_with(&format!("taken {yard}")),
        "{taken:?}"
    );
    assert_eq!(state(&sandbox, &yard)?, "active ana");
    assert_eq!(state(&sandbox, &roof)?, "parked ana");
    assert_eq!(state(&sandbox, &parrot)?, "parked ana");
    // an idea taken does not park the task in progress
    let taken = said(&sandbox, "ana", 0, &["take", &parrot])?;
    assert!(
        taken.stdout.starts_with(&format!("taken {parrot}")),
        "{taken:?}"
    );
    assert!(!taken.stdout.contains(&yard), "{taken:?}");
    assert_eq!(state(&sandbox, &parrot)?, "active ana");
    assert_eq!(state(&sandbox, &yard)?, "active ana");
    // a task taken while an idea is in progress leaves the idea in progress
    let taken = said(&sandbox, "ana", 0, &["take", &roof])?;
    assert!(taken.stdout.contains(&yard), "{taken:?}");
    assert_eq!(state(&sandbox, &roof)?, "active ana");
    assert_eq!(state(&sandbox, &yard)?, "parked ana");
    assert_eq!(state(&sandbox, &parrot)?, "active ana");
    Ok(())
}

// an idea is closed like any task: abandoned with its reason, done with its proof; it is reopened open and held by
// nobody, and then it does not come back to the work.
#[test]
fn an_idea_is_closed_and_reopened_like_any_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    take(&sandbox, "ana", &parrot)?;
    let no_reason = said(&sandbox, "ana", 2, &["close", &parrot, "--abandoned"])?;
    assert!(no_reason.stderr.contains("--reason"), "{no_reason:?}");
    let no_proof = said(
        &sandbox,
        "ana",
        2,
        &["close", &parrot, "--done", "--reason", "No proof given"],
    )?;
    assert!(no_proof.stderr.contains("--proof"), "{no_proof:?}");
    let closed = said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &parrot,
            "--abandoned",
            "--reason",
            "The parrot refuses",
        ],
    )?;
    assert!(
        closed
            .stdout
            .starts_with(&format!("closed {parrot} (abandoned)")),
        "{closed:?}"
    );
    assert_eq!(state(&sandbox, &parrot)?, "closed ana");
    // reopened: open and held by nobody, and still an idea
    let reopened = said(
        &sandbox,
        "ana",
        0,
        &["reopen", &parrot, "--reason", "The parrot relented"],
    )?;
    assert!(
        reopened.stdout.starts_with(&format!("reopened {parrot}")),
        "{reopened:?}"
    );
    assert_eq!(state(&sandbox, &parrot)?, "open -");
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT idea FROM task WHERE id = '{parrot}'")
        )?,
        1
    );
    // and it is done with its proof
    let commit = home_commit(&sandbox)?;
    take(&sandbox, "ana", &parrot)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &parrot,
            "--done",
            "--proof",
            &commit,
            "--reason",
            "It whistles",
        ],
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT state || '|' || result || '|' || idea FROM task WHERE id = '{parrot}'"
            )
        )?,
        "closed|done|1"
    );
    Ok(())
}

// an idea reopened is refused while the same idea is alive, and a task is reopened while an idea of its words is
// alive; a task with the words of a closed idea does not stop its reopening.
#[test]
fn reopening_an_idea_looks_for_the_same_idea_only() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = idea(&sandbox, "ana", "Try a quieter fan")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &first,
            "--abandoned",
            "--reason",
            "Too noisy to try",
        ],
    )?;
    let task = open(&sandbox, "bo", "Try a quieter fan")?;
    let again = idea(&sandbox, "bo", "Try a quieter fan")?;
    let refused = said(
        &sandbox,
        "ana",
        1,
        &["reopen", &first, "--reason", "Worth another go"],
    )?;
    assert!(
        refused.stderr.contains("same") && refused.stderr.contains(&again),
        "{refused:?}"
    );
    said(
        &sandbox,
        "bo",
        0,
        &["close", &again, "--abandoned", "--reason", "Written twice"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &first, "--reason", "Worth another go"],
    )?;
    assert_eq!(state(&sandbox, &first)?, "open -");
    assert_eq!(state(&sandbox, &task)?, "open -");
    Ok(())
}

// an idea is not work: no list of work shows it or the parent of the ideas, whatever the filter.
#[test]
fn an_idea_is_not_in_the_list_of_work() -> TestResult {
    let (sandbox, _) = ready()?;
    let roof = open(&sandbox, "ana", "Fix the roof")?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    for args in [
        vec!["list"],
        vec!["list", "--all"],
        vec!["list", "--parked"],
        vec!["list", "--by", "ana"],
    ] {
        let out = said(&sandbox, "ana", 0, &args)?;
        assert!(!out.stdout.contains(&parrot), "{args:?}: {out:?}");
        assert!(!out.stdout.contains("Ideas of"), "{args:?}: {out:?}");
    }
    let plain = said(&sandbox, "ana", 0, &["list"])?;
    assert_eq!(listed(&plain), [roof], "{plain:?}");
    Ok(())
}
