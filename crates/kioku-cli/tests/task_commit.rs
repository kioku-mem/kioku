//! Closing a task as done with a commit proof: any task (with or without `--done-when`) closed as done with a
//! hexadecimal commit hash needs that commit to exist in the repository of its drawer, wherever the command runs.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use std::path::Path;
use tasks::{home_commit, opened_id, ready, refused, said, state};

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
    for word in ["release1", "arreglado"] {
        let plain_word = refused(
            &sandbox,
            "ana",
            2,
            &[
                "close", &id, "--done", "--proof", word, "--reason", "A word",
            ],
        )?;
        assert!(
            plain_word.stderr.contains("not a proof"),
            "{word}: {plain_word:?}"
        );
    }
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

// what does not check git: closing as abandoned, and a proof that is not a commit (a memory or a file).
#[test]
fn abandoned_and_non_commit_proofs_need_no_repository() -> TestResult {
    let (sandbox, app) = ready()?;
    make_repo(&sandbox, &app)?;
    let abandoned = step(&sandbox, "Dig the well")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &abandoned, "--abandoned", "--reason", "No water"],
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

// a task without --done-when follows the same commit proof rules: plain words are rejected as not a proof, a missing
// hex hash is refused, a real commit closes it, and a drawer with no repository refuses commit proofs just as a step
// does.
#[test]
fn a_plain_task_without_done_when_checks_commits_and_requires_a_repo() -> TestResult {
    let (sandbox, app) = ready()?;
    let (first, _, _) = make_repo(&sandbox, &app)?;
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
    let word = refused(
        &sandbox,
        "ana",
        2,
        &[
            "close",
            &plain,
            "--done",
            "--proof",
            "arreglado",
            "--reason",
            "Not a hex hash",
        ],
    )?;
    assert!(word.stderr.contains("not a proof"), "{word:?}");
    let missing = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &plain,
            "--done",
            "--proof",
            "abcdef1234",
            "--reason",
            "Invented commit",
        ],
    )?;
    assert!(missing.stderr.contains("exist"), "{missing:?}");
    assert_eq!(state(&sandbox, &plain)?, "open -");
    let closed = said(
        &sandbox,
        "ana",
        0,
        &[
            "close", &plain, "--done", "--proof", &first, "--reason", "Real",
        ],
    )?;
    assert_eq!(closed.stdout, format!("closed {plain} (done)\n"));
    assert_eq!(state(&sandbox, &plain)?, "closed ana");

    let no_repo = said(
        &sandbox,
        "ana",
        0,
        &["open", "--why", "x", "--", "Plain task without repo"],
    )?;
    let no_repo = opened_id(&no_repo);
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &no_repo,
            "--done",
            "--proof",
            &first,
            "--reason",
            "No repository here",
        ],
    )?;
    assert!(out.stderr.contains("repository"), "{out:?}");
    assert!(
        out.stderr.contains("memory")
            && out.stderr.contains("file")
            && out.stderr.contains("--abandoned"),
        "{out:?}"
    );
    assert!(
        !out.stderr.contains("Give the commit that did the work"),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &no_repo)?, "open -");
    Ok(())
}

// an ambiguous short commit hash is refused both with and without --done-when.
#[cfg(unix)]
#[test]
fn an_ambiguous_commit_hash_is_refused_with_and_without_done_when() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let (sandbox, app) = ready()?;
    make_repo(&sandbox, &app)?;
    let with_cond = step(&sandbox, "Step with condition")?;
    let without_cond = opened_id(&said(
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
            "Task without condition",
        ],
    )?);

    let fakebin = sandbox.root().join("fakegit");
    std::fs::create_dir_all(&fakebin)?;
    let git_stub = fakebin.join("git");
    std::fs::write(
        &git_stub,
        "#!/bin/sh\n\
         case \"$1\" in\n\
           rev-parse) printf 'abcdef1000000000000000000000000000000001\\nabcdef1000000000000000000000000000000002\\n' ;;\n\
           cat-file) printf 'commit\\n' ;;\n\
           *) exit 1 ;;\n\
         esac\n",
    )?;
    std::fs::set_permissions(&git_stub, std::fs::Permissions::from_mode(0o755))?;
    let path = format!(
        "{}:{}",
        fakebin.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    for id in [&with_cond, &without_cond] {
        let out = sandbox
            .kioku(&[
                "close",
                id,
                "--done",
                "--proof",
                "abcdef1",
                "--reason",
                "Ambiguous hash",
            ])
            .agent("ana")
            .env_path(&path)
            .run()?;
        assert_eq!(out.code, 1, "{id}: {out:?}");
        assert!(out.stderr.contains("ambiguous"), "{id}: {out:?}");
        assert_eq!(state(&sandbox, id)?, "open -");
    }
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
    assert!(
        out.stderr.contains("memory")
            && out.stderr.contains("file")
            && out.stderr.contains("--abandoned"),
        "{out:?}"
    );
    assert!(
        !out.stderr.contains("Give the commit that did the work"),
        "{out:?}"
    );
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

// a short commit hash that happens to be digits only is read as a memory number; the refusal tells the person to pass
// a longer hash with a letter (a-f) or the full 40-character hash, and never suggests a broken `commit <hash>` form.
// The test helper `home_commit` returns the full 40-character hash so tests never flake on an all-digit short hash.
#[test]
fn an_all_digit_short_commit_hash_tells_how_to_give_the_commit() -> TestResult {
    let (sandbox, app) = ready()?;
    let (full, _, _) = make_repo(&sandbox, &app)?;
    let id = step(&sandbox, "Close with an all-digit short hash")?;

    let digits = refused(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            "5166813",
            "--reason",
            "Short all-digit hash",
        ],
    )?;
    assert!(
        digits.stderr.contains("there is no memory #5166813"),
        "{digits:?}"
    );
    assert!(
        digits.stderr.contains("longer hash") && digits.stderr.contains("40"),
        "{digits:?}"
    );
    assert!(!digits.stderr.contains("as in commit <hash>"), "{digits:?}");
    assert_eq!(state(&sandbox, &id)?, "open -");

    // Passing the full 40-character hash of the real commit closes the task.
    let closed = said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            &full,
            "--reason",
            "Full 40-char hash",
        ],
    )?;
    assert_eq!(closed.stdout, format!("closed {id} (done)\n"));

    let helper_hash = home_commit(&sandbox)?;
    assert_eq!(helper_hash.len(), 40, "expected full hash: {helper_hash}");
    Ok(())
}
