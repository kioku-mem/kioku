//! Editing the short name and the description of a task: they are set, changed and taken away with a reason, the
//! history keeps them, and the name has its limit.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{open, ready, refused, said, text};

fn name_of(sandbox: &harness::Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(sandbox, &format!("SELECT name FROM task WHERE id = '{id}'"))
}

// a name is put, changed and taken away, each time with its reason, and the history keeps what it was and what it
// became and why.
#[test]
fn a_name_is_set_changed_and_taken_away_with_its_reason() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Paint the shed")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--name", "Shed", "--reason", "A short name"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {id} | name").as_str())
    );
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--name", "Shed paint", "--reason", "Clearer"],
    )?;
    assert_eq!(name_of(&sandbox, &id)?, "Shed paint");
    let out = said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--no-name", "--reason", "Not needed"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {id} | name").as_str())
    );
    assert_eq!(name_of(&sandbox, &id)?, "-");
    let told = said(&sandbox, "bo", 0, &["history", &id])?.stdout;
    for pieces in [
        ["Shed", "A short name"],
        ["Shed paint", "Clearer"],
        ["Shed paint", "Not needed"],
    ] {
        assert!(
            told.lines().any(|line| line.contains("| ana | edited |")
                && pieces.iter().all(|piece| line.contains(piece))),
            "{pieces:?}: {told}"
        );
    }
    let shown = said(&sandbox, "bo", 0, &["show", &id])?;
    assert!(!shown.stdout.contains("name:"), "{shown:?}");
    Ok(())
}

// the name has its limit of 32 letters, counted as letters and not as bytes; a blank one says how to take a name
// away; a name and its removal at once make no sense; there is no name to take away from a task without one; and
// the same name is no change.
#[test]
fn the_name_has_its_limit_and_its_refusals() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Mend the gate")?;
    let out = refused(&sandbox, "ana", 2, &["edit", &id, "--name", "Gate"])?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        2,
        &[
            "edit",
            &id,
            "--name",
            &"n".repeat(33),
            "--reason",
            "One too many",
        ],
    )?;
    assert!(out.stderr.contains("32"), "{out:?}");
    let letters = "\u{f1}".repeat(32);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--name",
            &letters,
            "--reason",
            "Letters, not bytes",
        ],
    )?;
    assert_eq!(name_of(&sandbox, &id)?, letters);
    let out = refused(
        &sandbox,
        "ana",
        2,
        &[
            "edit",
            &id,
            "--name",
            &"\u{f1}".repeat(33),
            "--reason",
            "One too many",
        ],
    )?;
    assert!(out.stderr.contains("32"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--name", "   ", "--reason", "A blank name"],
    )?;
    assert!(out.stderr.contains("--no-name"), "{out:?}");
    refused(
        &sandbox,
        "ana",
        2,
        &[
            "edit",
            &id,
            "--name",
            "Gate",
            "--no-name",
            "--reason",
            "Both",
        ],
    )?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &id, "--name", &letters, "--reason", "The same name"],
    )?;
    assert!(out.stderr.contains("already"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--no-name", "--reason", "Not needed"],
    )?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &id, "--no-name", "--reason", "It has none"],
    )?;
    assert!(out.stderr.contains("no name"), "{out:?}");
    Ok(())
}

// the name goes with the title in one gesture, and a name that does not fit changes nothing of what came with it.
#[test]
fn the_name_goes_with_the_title_in_one_gesture() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Paint the shed")?;
    refused(
        &sandbox,
        "ana",
        2,
        &[
            "edit",
            &id,
            "--title",
            "Paint the barn",
            "--name",
            &"n".repeat(33),
            "--reason",
            "Too long",
        ],
    )?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Paint the barn",
            "--name",
            "Barn",
            "--reason",
            "Both",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {id} | title, name").as_str())
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT name || '|' || title FROM task WHERE id = '{id}'")
        )?,
        "Barn|Paint the barn"
    );
    Ok(())
}

// a description is put and changed with a reason, shown, kept by the history, and refused when it is blank, too
// long or the same.
#[test]
fn a_description_is_set_and_changed_with_its_reason() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Mend the gate")?;
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(!shown.stdout.contains("description:"), "{shown:?}");
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--description",
            "docs/gate.md",
            "--reason",
            "Where the plan is",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("edited {id} | description").as_str())
    );
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        shown.stdout.contains("\ndescription: docs/gate.md\n"),
        "{shown:?}"
    );
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--description",
            "docs/gate-plan.md",
            "--reason",
            "It moved",
        ],
    )?;
    let told = said(&sandbox, "bo", 0, &["history", &id])?.stdout;
    assert!(
        told.lines().any(|line| line.contains("| ana | edited |")
            && line.contains("docs/gate.md")
            && line.contains("docs/gate-plan.md")
            && line.contains("It moved")),
        "{told}"
    );
    refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--description", "  ", "--reason", "Blank"],
    )?;
    let out = refused(
        &sandbox,
        "ana",
        2,
        &[
            "edit",
            &id,
            "--description",
            &"d".repeat(601),
            "--reason",
            "Too long",
        ],
    )?;
    assert!(out.stderr.contains("600"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &id,
            "--description",
            "docs/gate-plan.md",
            "--reason",
            "The same",
        ],
    )?;
    assert!(out.stderr.contains("already"), "{out:?}");
    Ok(())
}
