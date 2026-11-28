//! Editing, moving and marking stuck a task of the owner of the house: the short name goes without the phrase, the rest
//! needs `--ok`, which is kept as a decision of the task; the owner changes his own task without it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::{decision, owner_open, proof_of, refuse, save_in};
use tasks::{count, open, ready, said, state, text};

// the name of a task of the owner is set, changed and taken away by anybody who writes in its drawer, with a reason and
// without a phrase; no decision is kept and the task stays parked and the owner's.
#[test]
fn the_name_needs_no_phrase() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Redo the cover")?;
    said(
        &sandbox,
        "bo",
        0,
        &["edit", &id, "--name", "Cover", "--reason", "For the panel"],
    )?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--name", "Cover two", "--reason", "Clearer"],
    )?;
    assert!(
        out.stdout.starts_with(&format!("edited {id} | name\n")),
        "{out:?}"
    );
    said(
        &sandbox,
        "bo",
        0,
        &["edit", &id, "--no-name", "--reason", "The title is short"],
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT coalesce(name, '-') FROM task WHERE id = '{id}'")
        )?,
        "-"
    );
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM memory WHERE kind = 'decision'"
        )?,
        0
    );
    refuse(
        &sandbox,
        "wil",
        1,
        &["edit", &id, "--name", "Wil", "--reason", "By a worker"],
        &["kioku jot"],
    )?;
    Ok(())
}

// the title, the reason, the description and what the other pieces add need the phrase, also beside the name; the
// refusal names --ok and the option, and nothing is written.
#[test]
fn the_rest_needs_the_phrase() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Redo the cover")?;
    for option in [
        ["--title", "Another look"],
        ["--why", "Another why"],
        ["--description", "docs/cover.md"],
        ["--done-when", "It is done"],
    ] {
        refuse(
            &sandbox,
            "bo",
            2,
            &["edit", &id, option[0], option[1], "--reason", "I say so"],
            &["--ok", option[0]],
        )?;
    }
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "edit",
            &id,
            "--name",
            "Cover",
            "--title",
            "Another look",
            "--reason",
            "The name does not carry the rest",
        ],
        &["--ok", "--title"],
    )?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["edit", &id, "--after", "home-aaaa", "--reason", "x"],
        &["--ok", "--after"],
    )?;
    let memory = save_in(&sandbox, "ana", &id, "knowledge", "Cover colour")?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["edit", &id, "--decision", &memory, "--reason", "From that"],
        &["--ok", "decision"],
    )?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["edit", &id, "--no-decision", "--reason", "Not any more"],
        &["--ok"],
    )?;
    Ok(())
}

// with the phrase the change is made, the phrase is kept as a decision of the task by the one who edits, the answer
// says the fields and the proof, and the history keeps the change and its reason; the owner needs no phrase.
#[test]
fn with_the_phrase_the_change_is_made_and_the_phrase_is_kept() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Redo the cover")?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Redo the cover page",
            "--why",
            "The owner wants it",
            "--description",
            "docs/cover.md",
            "--name",
            "Cover",
            "--reason",
            "The owner changed it by talking",
            "--ok",
            "Call it the cover page",
        ],
    )?;
    assert!(
        out.stdout.starts_with(&format!(
            "edited {id} | title, why, description, name\nproof: memory #"
        )),
        "{out:?}"
    );
    let number = proof_of(&out);
    assert_eq!(
        decision(&sandbox, &number)?,
        format!("decision|bo|{id}|Call it the cover page|Call it the cover page")
    );
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT title || '|' || why || '|' || description || '|' || name FROM task WHERE id = '{id}'"
            )
        )?,
        "Redo the cover page|The owner wants it|docs/cover.md|Cover"
    );
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    let line = history
        .stdout
        .lines()
        .find(|line| line.contains("| bo | edited"))
        .unwrap_or_default();
    assert!(
        line.contains("Redo the cover page") && line.contains("The owner changed it by talking"),
        "{line}"
    );
    // the owner edits without a phrase and keeps no decision
    said(
        &sandbox,
        "pat",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Cover page redo",
            "--reason",
            "I decide",
        ],
    )?;
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{id}' AND kind = 'decision'")
        )?,
        1
    );
    // --ok with a change of the name alone is kept too, because it was said
    said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &id,
            "--name",
            "Redo",
            "--reason",
            "Short",
            "--ok",
            "Name it Redo",
        ],
    )?;
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{id}' AND kind = 'decision'")
        )?,
        2
    );
    Ok(())
}

// --ok on a task that does not wait for the owner is refused and keeps nothing; a closed task of the owner is refused
// as closed, with the phrase or without it.
#[test]
fn ok_does_not_apply_to_an_ordinary_or_a_closed_task() -> TestResult {
    let (sandbox, _app) = ready()?;
    let plain = open(&sandbox, "ana", "Weed the beds")?;
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "edit",
            &plain,
            "--title",
            "Weed the borders",
            "--reason",
            "x",
            "--ok",
            "Yes",
        ],
        &["owner task"],
    )?;
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "edit", &plain, "--name", "Beds", "--reason", "x", "--ok", "Yes",
        ],
        &["owner task"],
    )?;
    let id = owner_open(&sandbox, "bo", "Choose the font")?;
    said(
        &sandbox,
        "pat",
        0,
        &["close", &id, "--abandoned", "--reason", "No"],
    )?;
    refuse(
        &sandbox,
        "bo",
        1,
        &["edit", &id, "--name", "Late", "--reason", "x"],
        &["closed"],
    )?;
    refuse(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Late title",
            "--reason",
            "x",
            "--ok",
            "Late phrase",
        ],
        &["closed"],
    )?;
    Ok(())
}

// moving a task of the owner needs the phrase, the owner moves his own without it, a closed one is not moved, and an
// ordinary task refuses --ok.
#[test]
fn moving_a_task_of_the_owner_needs_the_phrase() -> TestResult {
    let (sandbox, _app) = ready()?;
    let first = open(&sandbox, "ana", "Banner design project")?;
    let second = open(&sandbox, "ana", "Poster printing job")?;
    let id = owner_open(&sandbox, "bo", "Place the banner")?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["move", &id, "--to", &first, "--reason", "It belongs there"],
        &["--ok"],
    )?;
    let moved = said(
        &sandbox,
        "bo",
        0,
        &[
            "move",
            &id,
            "--to",
            &first,
            "--reason",
            "It belongs there",
            "--ok",
            "Hang it under the banner work",
        ],
    )?;
    assert!(
        moved.stdout.starts_with(&format!(
            "moved {id} | from none to {first}\nproof: memory #"
        )),
        "{moved:?}"
    );
    let number = proof_of(&moved);
    assert_eq!(
        decision(&sandbox, &number)?,
        format!("decision|bo|{id}|Hang it under the banner work|Hang it under the banner work")
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{id}'")
        )?,
        first
    );
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    said(
        &sandbox,
        "pat",
        0,
        &["move", &id, "--to", &second, "--reason", "My call"],
    )?;
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{id}'")
        )?,
        1
    );
    let plain = open(&sandbox, "ana", "Sand the deck")?;
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "move", &plain, "--to", &first, "--reason", "x", "--ok", "Yes",
        ],
        &["owner task"],
    )?;
    let done = owner_open(&sandbox, "bo", "Drop the flag")?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "close",
            &done,
            "--abandoned",
            "--reason",
            "No",
            "--ok",
            "Not going ahead",
        ],
    )?;
    refuse(
        &sandbox,
        "bo",
        1,
        &[
            "move", &done, "--to", &first, "--reason", "x", "--ok", "Late",
        ],
        &["closed"],
    )?;
    Ok(())
}

// marking a task of the owner stuck and clearing the mark need the phrase, the owner does both without it, and an
// ordinary task refuses --ok.
#[test]
fn marking_a_task_of_the_owner_stuck_needs_the_phrase() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Choose the cover")?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["stuck", &id, "--missing", "An answer from the owner"],
        &["--ok"],
    )?;
    let marked = said(
        &sandbox,
        "bo",
        0,
        &[
            "stuck",
            &id,
            "--missing",
            "An answer from the owner",
            "--ok",
            "It waits for my answer",
        ],
    )?;
    assert!(
        marked.stdout.starts_with(&format!(
            "stuck {id} | missing: An answer from the owner\nproof: memory #"
        )),
        "{marked:?}"
    );
    refuse(&sandbox, "bo", 2, &["stuck", &id, "--clear"], &["--ok"])?;
    said(&sandbox, "pat", 0, &["stuck", &id, "--clear"])?;
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT coalesce(stuck, '-') FROM task WHERE id = '{id}'")
        )?,
        "-"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{id}'")
        )?,
        1
    );
    let plain = open(&sandbox, "ana", "Sand the deck")?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["stuck", &plain, "--missing", "A tool", "--ok", "Yes"],
        &["owner task"],
    )?;
    Ok(())
}

// a task of the owner can come from a memory, and the memory is pinned and unpinned only with the phrase.
#[test]
fn the_memory_a_task_of_the_owner_comes_from_goes_with_the_phrase() -> TestResult {
    let (sandbox, _app) = ready()?;
    sandbox.save("ana", "knowledge", "Cover colour", "The cover is blue")?;
    let id = owner_open(&sandbox, "bo", "Choose the cover")?;
    let pinned = said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &id,
            "--decision",
            "1",
            "--reason",
            "It comes from that",
            "--ok",
            "Yes, from that one",
        ],
    )?;
    assert!(
        pinned
            .stdout
            .starts_with(&format!("edited {id} | decision\n")),
        "{pinned:?}"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT decision FROM task WHERE id = '{id}'")
        )?,
        1
    );
    said(
        &sandbox,
        "pat",
        0,
        &["edit", &id, "--no-decision", "--reason", "Not any more"],
    )?;
    let born = said(
        &sandbox,
        "bo",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--decision",
            "1",
            "Order the swatches",
        ],
    )?;
    assert!(born.stdout.contains("| parked | for owner"), "{born:?}");
    Ok(())
}
