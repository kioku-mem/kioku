//! The rung of a session is the task where it goes. The commands that touch a task note it in the notes of the
//! session, never the model: save in a task, note, take, open, edit and park. A take fixes it, and what comes after
//! does not move it; a command that fails does not move it; reading does not; each session has its own; without a
//! session nothing is written; it takes no line of the notes and it survives closing the session.
//!
//! `kioku move` will note the rung too when it exists; it does not exist yet, so nothing here measures it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use sessions::{first_line, folder, go, names, rung, said_in};
use tasks::{open, ready};

fn open_in(
    sandbox: &harness::Sandbox,
    session: &str,
    parent: Option<&str>,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut args = vec!["open", "--why", "Because it is needed"];
    if let Some(parent) = parent {
        args.extend(["--parent", parent]);
    }
    args.extend(["--", title]);
    let out = said_in(sandbox, "ana", session, 0, &args)?;
    Ok(tasks::opened_id(&out))
}

// each command that touches a task, and comes out well, notes it: save in a task, note, edit, open and park; with no
// take, the rung is the last one touched.
#[test]
fn the_commands_that_touch_a_task_note_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, c) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
        open(&sandbox, "ana", "Dig the well")?,
    );
    assert_eq!(rung(&sandbox, "s1")?, "none");
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &[
            "save",
            "--task",
            &b,
            "--kind",
            "lesson",
            "Paint",
            "Two coats",
        ],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, b);
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "by the gate"])?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["edit", &c, "--name", "Well", "--reason", "A short name"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, c);
    let child = open_in(&sandbox, "s1", Some(&a), "Oil the hinge")?;
    assert_eq!(rung(&sandbox, "s1")?, child);
    let other = open_in(&sandbox, "s1", None, "Bake the bread")?;
    assert_eq!(rung(&sandbox, "s1")?, other);
    said_in(&sandbox, "ana", "s2", 0, &["note", &c, "first"])?;
    said_in(&sandbox, "ana", "s2", 0, &["take", &a])?;
    said_in(&sandbox, "ana", "s2", 0, &["park", &a, "--note", "Resting"])?;
    assert_eq!(rung(&sandbox, "s2")?, a);
    Ok(())
}

// a take fixes the rung: a note on the way, a save on the way, a child and parking the task taken leave it where it
// was; another take moves it, and taking the same task again fixes it there.
#[test]
fn a_take_fixes_the_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, c, d) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
        open(&sandbox, "ana", "Dig the well")?,
        open(&sandbox, "ana", "Bake the bread")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "before"])?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &c])?;
    assert_eq!(rung(&sandbox, "s1")?, c);
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "a step on the way"])?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &[
            "save",
            "--task",
            &b,
            "--kind",
            "lesson",
            "Paint",
            "A third coat",
        ],
    )?;
    open_in(&sandbox, "s1", Some(&c), "Oil the hinge")?;
    open_in(&sandbox, "s1", None, "Fell the oak")?;
    assert_eq!(rung(&sandbox, "s1")?, c);
    said_in(&sandbox, "ana", "s1", 0, &["park", &c, "--note", "Resting"])?;
    assert_eq!(rung(&sandbox, "s1")?, c);
    said_in(&sandbox, "ana", "s1", 0, &["take", &d])?;
    assert_eq!(rung(&sandbox, "s1")?, d);
    said_in(&sandbox, "ana", "s1", 0, &["take", &d])?;
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "away"])?;
    assert_eq!(rung(&sandbox, "s1")?, d);
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    Ok(())
}

// parking a task that the same agent held with no session notes it in the session that parks; a task held by
// another live session is not taken and does not move the rung.
#[test]
fn parking_a_task_of_no_session_notes_it_and_a_refused_take_does_not() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "bo", "Keep the bees")?,
        open(&sandbox, "ana", "Mend the gate")?,
    );
    go(&sandbox, Some("bo"), None, &["take", &a])?;
    said_in(&sandbox, "bo", "s7", 0, &["park", &a, "--note", "Later"])?;
    assert_eq!(rung(&sandbox, "s7")?, a);
    said_in(&sandbox, "ana", "s1", 0, &["take", &b])?;
    let refused = said_in(&sandbox, "ana", "s3", 1, &["take", &b])?;
    assert!(refused.stderr.contains("another session"), "{refused:?}");
    assert_eq!(rung(&sandbox, "s3")?, "none");
    Ok(())
}

// a command that fails does not move the rung, and neither does reading.
#[test]
fn a_command_that_fails_and_reading_do_not_move_the_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "one"])?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        1,
        &["note", "home-zzzz", "no such task"],
    )?;
    said_in(&sandbox, "ana", "s1", 1, &["take", "home-zzzz"])?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        1,
        &["park", &b, "--note", "It is not taken"],
    )?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        1,
        &["save", "--task", "home-zzzz", "--kind", "lesson", "T", "B"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    for args in [
        &["show", &b][..],
        &["list"],
        &["history", &b],
        &["search", "--task", &b, "--", "paint"],
    ] {
        said_in(&sandbox, "ana", "s1", 0, args)?;
    }
    assert_eq!(rung(&sandbox, "s1")?, a);
    Ok(())
}

// each session has its own rung; without a session, or with one that is not a name, the commands work and write
// nothing in the folder of the sessions.
#[test]
fn each_session_has_its_own_rung_and_without_one_nothing_is_written() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
    );
    assert!(!folder(&sandbox).exists());
    go(&sandbox, Some("ana"), None, &["note", &b, "no session"])?;
    let bad = go(
        &sandbox,
        Some("ana"),
        Some("../x"),
        &["note", &b, "a session that is not a name"],
    )?;
    assert_eq!(bad.code, 0, "{bad:?}");
    assert!(!folder(&sandbox).exists());
    assert!(!sandbox.house().join(".kioku").join("x.json").exists());
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "one"])?;
    said_in(&sandbox, "ana", "s2", 0, &["note", &b, "two"])?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    assert_eq!(rung(&sandbox, "s2")?, b);
    Ok(())
}

// the rung is not a line of the notes, it comes back when the session is picked up again, and closing a session that
// has only a rung archives it.
#[test]
fn the_rung_takes_no_line_and_survives_closing_the_session() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s2", 0, &["note", &a, "only a rung"])?;
    let shown = said_in(&sandbox, "ana", "s2", 0, &["session", "show"])?;
    assert_eq!(
        first_line(&shown),
        format!("session s2 | 0 of 8 | rung {a}")
    );
    assert!(shown.stdout.contains("empty"), "{shown:?}");
    said_in(
        &sandbox,
        "ana",
        "s2",
        0,
        &["session", "agree", "one", "A line next to the rung"],
    )?;
    assert_eq!(rung(&sandbox, "s2")?, a);
    said_in(&sandbox, "ana", "s2", 0, &["session", "drop", "one"])?;
    let closed = said_in(&sandbox, "ana", "s2", 0, &["session", "close"])?;
    assert!(
        first_line(&closed).starts_with("session archived"),
        "{closed:?}"
    );
    assert!(!folder(&sandbox).join("s2.json").exists());
    assert!(folder(&sandbox).join("archive").join("s2.json").exists());
    assert_eq!(rung(&sandbox, "s2")?, a);
    assert!(names(&folder(&sandbox)).contains(&"s2.json".to_owned()));
    Ok(())
}

// closing a task, reopening it, leaving a jot in it and handing it over do not note the rung.
#[test]
fn close_reopen_jot_and_handing_over_do_not_note_the_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "one"])?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["close", &b, "--abandoned", "--reason", "Not needed"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["reopen", &b, "--reason", "Needed after all"],
    )?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["jot", "--task", &b, "A thought"],
    )?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["edit", &b, "--for", "bo", "--reason", "Bo paints"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    Ok(())
}
