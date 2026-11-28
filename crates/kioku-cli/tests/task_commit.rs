//! Closing a step as done: a task that says when it is done and is closed as done with a commit as its proof needs
//! that commit to exist in the repository of its drawer, wherever the command is run from.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use std::path::Path;
use tasks::{opened_id, ready, refused, said, state};

/// A repository in `folder` with two commits; returns their hashes and the hash of the tree of the last one.
fn make_repo(
    sandbox: &Sandbox,
    folder: &Path,
) -> Result<(String, String, String), Box<dyn std::error::Error>> {
    sandbox.git(folder, &["init", "-q"])?;
    sandbox.git(folder, &["commit", "-q", "--allow-empty", "-m", "one"])?;
    let first = sandbox.git(folder, &["rev-parse", "HEAD"])?;
    sandbox.git(folder, &["commit", "-q", "--allow-empty", "-m", "two"])?;
    let second = sandbox.git(folder, &["rev-parse", "HEAD"])?;
    let tree = sandbox.git(folder, &["rev-parse", "HEAD^{tree}"])?;
    Ok((first, second, tree))
}

/// Opens a step of the drawer `app` that says when it is done.
fn step(sandbox: &Sandbox, title: &str) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--why",
            "x",
            "--done-when",
            "It is done",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

// a commit that does not exist does not close the step: the answer names the proof as it was given and says it does not
// exist, and the step stays as it was; a hash of a tree is not a commit.
#[test]
fn a_commit_that_does_not_exist_does_not_close_a_step() -> TestResult {
    let (sandbox, app) = ready()?;
    let (first, _, tree) = make_repo(&sandbox, &app)?;
    let id = step(&sandbox, "Hang the gate")?;
    let invented = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            "abcdef1234",
            "--reason",
            "Not a commit",
        ],
    )?;
    assert!(invented.stderr.contains("abcdef1234"), "{invented:?}");
    assert!(invented.stderr.contains("exist"), "{invented:?}");
    let forty = "a".repeat(40);
    let long = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close", &id, "--done", "--proof", &forty, "--reason", "Forty",
        ],
    )?;
    assert!(long.stderr.contains("exist"), "{long:?}");
    let on_tree = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close", &id, "--done", "--proof", &tree, "--reason", "A tree",
        ],
    )?;
    assert!(on_tree.stderr.contains("exist"), "{on_tree:?}");
    sandbox.git(&app, &["tag", "abcdef1"])?;
    let tag = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close", &id, "--done", "--proof", "abcdef1", "--reason", "A tag",
        ],
    )?;
    assert!(tag.stderr.contains("exist"), "{tag:?}");
    sandbox.git(&app, &["branch", "release1"])?;
    let branch = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close", &id, "--done", "--proof", "release1", "--reason", "A branch",
        ],
    )?;
    assert!(branch.stderr.contains("exist"), "{branch:?}");
    assert_eq!(state(&sandbox, &id)?, "open -");
    let closed = said(
        &sandbox,
        "ana",
        0,
        &[
            "close", &id, "--done", "--proof", &first, "--reason", "Hung",
        ],
    )?;
    assert_eq!(closed.stdout, format!("closed {id} (done)\n"));
    assert_eq!(state(&sandbox, &id)?, "closed ana");
    Ok(())
}

// a short hash of a commit that exists closes the step, and the repository is the one of the drawer, not the one of the
// folder the command runs from.
#[test]
fn the_repository_is_the_one_of_the_drawer_wherever_the_command_runs() -> TestResult {
    let (sandbox, app) = ready()?;
    let (first, second, _) = make_repo(&sandbox, &app)?;
    let from_outside = step(&sandbox, "Fix the roof")?;
    // a bare token of digits only is read as the number of a memory, so the short hash keeps going until it has a letter
    let short = (9..=first.len())
        .map(|size| first.chars().take(size).collect::<String>())
        .find(|text| text.chars().any(|letter| letter.is_ascii_alphabetic()))
        .ok_or("a commit hash with no letter in it")?;
    let outside = sandbox
        .kioku(&[
            "close",
            &from_outside,
            "--done",
            "--proof",
            &short,
            "--reason",
            "From outside",
        ])
        .agent("ana")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(outside.code, 0, "{outside:?}");
    let from_root = step(&sandbox, "Hang the door")?;
    let root = sandbox
        .kioku(&[
            "close",
            &from_root,
            "--done",
            "--proof",
            &second,
            "--reason",
            "From the root",
        ])
        .agent("ana")
        .dir(&sandbox.house())
        .run()?;
    assert_eq!(root.code, 0, "{root:?}");
    let proof = tasks::text(
        &sandbox,
        &format!("SELECT proof FROM task WHERE id = '{from_outside}'"),
    )?;
    assert_eq!(proof, format!("commit {short}"));
    Ok(())
}

// the repository of a drawer is the nearest one above its folder without leaving the house: a drawer inside a repository
// uses it.
#[test]
fn a_drawer_inside_a_repository_uses_it() -> TestResult {
    let (sandbox, app) = ready()?;
    let (first, _, _) = make_repo(&sandbox, &app)?;
    sandbox.add_drawer("inner", "projects/app/inner")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "inner",
            "--why",
            "x",
            "--done-when",
            "It is done",
            "--",
            "Inner step",
        ],
    )?;
    let id = opened_id(&out);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close", &id, "--done", "--proof", &first, "--reason", "Done",
        ],
    )?;
    assert_eq!(state(&sandbox, &id)?, "closed ana");
    Ok(())
}

// what is not checked: closing as abandoned, a task that says nothing of when it is done, and a proof that is not a
// commit.
#[test]
fn only_a_done_step_with_a_commit_is_checked() -> TestResult {
    let (sandbox, app) = ready()?;
    make_repo(&sandbox, &app)?;
    let abandoned = step(&sandbox, "Dig the well")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &abandoned, "--abandoned", "--reason", "No water"],
    )?;
    let plain = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--why",
            "x",
            "--",
            "A plain task",
        ],
    )?;
    let plain = opened_id(&plain);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &plain,
            "--done",
            "--proof",
            "abcdef1234",
            "--reason",
            "As before",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--kind",
            "lesson",
            "--",
            "Proof",
            "A note that proves it",
        ],
    )?;
    let level = step(&sandbox, "Level the floor")?;
    let by_note = said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &level,
            "--done",
            "--proof",
            "1",
            "--reason",
            "See the note",
        ],
    )?;
    assert_eq!(by_note.stdout, format!("closed {level} (done)\n"));
    Ok(())
}

// a drawer with no repository has no commits: the step stays as it was and the answer says there is no repository.
#[test]
fn a_drawer_without_a_repository_has_no_commits() -> TestResult {
    let (sandbox, app) = ready()?;
    let (first, _, _) = make_repo(&sandbox, &app)?;
    let shed = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "x",
            "--done-when",
            "The shed stands",
            "--",
            "Raise the shed",
        ],
    )?;
    let shed = opened_id(&shed);
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &shed,
            "--done",
            "--proof",
            &first,
            "--reason",
            "No repository here",
        ],
    )?;
    assert!(out.stderr.contains("repository"), "{out:?}");
    assert_eq!(state(&sandbox, &shed)?, "open -");
    Ok(())
}

// when git cannot be asked the closing is refused and says so: it is never accepted without looking.
#[test]
fn a_missing_git_refuses_the_closing() -> TestResult {
    let (sandbox, app) = ready()?;
    let (first, _, _) = make_repo(&sandbox, &app)?;
    let id = step(&sandbox, "Hang the gate")?;
    let out = sandbox
        .kioku(&[
            "close",
            &id,
            "--done",
            "--proof",
            &first,
            "--reason",
            "Without git",
        ])
        .agent("ana")
        .env_path("")
        .run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("git"), "{out:?}");
    assert_eq!(state(&sandbox, &id)?, "open -");
    Ok(())
}
