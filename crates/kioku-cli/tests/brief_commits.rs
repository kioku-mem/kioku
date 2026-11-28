//! `kioku brief`: the last three commits of the repository of the drawer, newest first, escaped and short; no
//! section for a drawer without git, without commits or without a folder.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{assert_fits, brief, brief_in, section};
use harness::{Sandbox, TestResult};
use std::path::Path;
use tasks::ready;

fn commit(sandbox: &Sandbox, dir: &Path, subject: &str) -> TestResult {
    sandbox.git(dir, &["commit", "--allow-empty", "-q", "-m", subject])?;
    Ok(())
}

// three commits of four, the newest first, each with the first seven letters of its hash, from the folder and from
// another folder with --drawer; after the work and before the way to look for the rest.
#[test]
fn the_last_three_commits_come_newest_first() -> TestResult {
    let (sandbox, app) = ready()?;
    sandbox.git(&app, &["init", "-q"])?;
    for subject in [
        "First commit",
        "Second commit",
        "Third commit",
        "Fourth commit",
    ] {
        commit(&sandbox, &app, subject)?;
    }
    let head = sandbox.git(&app, &["rev-parse", "HEAD"])?;
    let out = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(out.code, 0, "{out:?}");
    let rows = section(&out, "last commits:");
    assert_eq!(rows.len(), 3, "{out:?}");
    assert_eq!(
        rows.first().copied(),
        Some(format!("  {} Fourth commit", head.get(..7).unwrap_or_default()).as_str())
    );
    assert!(
        rows.get(1)
            .is_some_and(|row| row.ends_with(" Third commit")),
        "{out:?}"
    );
    assert!(
        rows.get(2)
            .is_some_and(|row| row.ends_with(" Second commit")),
        "{out:?}"
    );
    assert!(!out.stdout.contains("First commit"), "{out:?}");
    assert!(
        out.stdout.find("nothing alive") < out.stdout.find("last commits:"),
        "{out:?}"
    );
    assert!(
        out.stdout.find("last commits:") < out.stdout.find("kioku search"),
        "{out:?}"
    );
    let named = brief(&sandbox, "ana", &["--drawer", "app"])?;
    assert_eq!(section(&named, "last commits:"), rows);
    Ok(())
}

// a drawer with no repository, with a repository that has no commit, or with no folder at all has no section.
#[test]
fn no_repository_no_commit_or_no_folder_means_no_section() -> TestResult {
    let (sandbox, app) = ready()?;
    let plain = brief_in(&sandbox, "ana", &app, &[])?;
    assert!(!plain.stdout.contains("last commits:"), "{plain:?}");
    sandbox.git(&app, &["init", "-q"])?;
    let empty = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(empty.code, 0, "{empty:?}");
    assert!(!empty.stdout.contains("last commits:"), "{empty:?}");
    let home = brief(&sandbox, "ana", &[])?;
    assert!(!home.stdout.contains("last commits:"), "{home:?}");
    let personal = brief(&sandbox, "kai", &["--drawer", "personal"])?;
    assert!(!personal.stdout.contains("last commits:"), "{personal:?}");
    commit(&sandbox, &app, "Only commit")?;
    let all = brief(&sandbox, "ana", &["--all"])?;
    assert!(!all.stdout.contains("last commits:"), "{all:?}");
    Ok(())
}

// a subject with a control character comes escaped, and a subject that is too long is cut with dots.
#[test]
fn a_subject_is_escaped_and_cut_to_fit() -> TestResult {
    let (sandbox, app) = ready()?;
    sandbox.git(&app, &["init", "-q"])?;
    commit(&sandbox, &app, &format!("Long {}", "w".repeat(400)))?;
    commit(&sandbox, &app, "Odd\u{1b}[2Jsubject")?;
    let out = brief_in(&sandbox, "ana", &app, &[])?;
    let rows = section(&out, "last commits:");
    assert!(
        rows.first()
            .is_some_and(|row| row.ends_with(" Odd\\u{1b}[2Jsubject")),
        "{out:?}"
    );
    assert!(
        rows.get(1)
            .is_some_and(|row| row.contains(" Long www") && row.ends_with("...")),
        "{out:?}"
    );
    assert_fits(&out, 27);
    Ok(())
}
