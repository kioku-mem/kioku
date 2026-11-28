//! Handing a task over to another agent from the terminal: the task is not closed and no other is opened; it comes
//! parked for the receiver, with a note that says whose it was and why, and the history says it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, open, open_child, ready, refused, said, state, take, text};

// a task that nobody holds is handed over to the agent that is named: it is parked and the receiver's, with the
// reason as its note, the answer and the history say so, and the receiver takes it and sees the note.
#[test]
fn a_task_nobody_holds_is_handed_over_parked_with_its_note() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Dig the well")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--for", "bo", "--reason", "Bo knows wells"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("handed {id} | from nobody to bo | parked").as_str())
    );
    assert_eq!(state(&sandbox, &id)?, "parked bo");
    let shown = said(&sandbox, "bo", 0, &["show", &id])?;
    assert!(shown.stdout.contains("Bo knows wells"), "{shown:?}");
    let told = said(&sandbox, "ana", 0, &["history", &id])?.stdout;
    assert!(
        told.lines().any(|line| line.contains("| ana | handed |")
            && line.contains("from nobody to bo")
            && line.contains("Bo knows wells")),
        "{told}"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM event WHERE task = '{id}' AND action = 'handed'")
        )?,
        1
    );
    let taken = said(&sandbox, "bo", 0, &["take", &id])?;
    assert!(taken.stdout.contains("Bo knows wells"), "{taken:?}");
    Ok(())
}

// the agent that holds a task in progress hands it over: it comes parked for the receiver with a note that says
// whose it was and why, and the history says from whom to whom.
#[test]
fn the_holder_hands_it_over_and_the_note_says_whose_it_was_and_why() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Dig the well")?;
    take(&sandbox, "bo", &id)?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &["edit", &id, "--for", "ana", "--reason", "Ana digs faster"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("handed {id} | from bo to ana | parked").as_str())
    );
    assert_eq!(state(&sandbox, &id)?, "parked ana");
    let shown = said(&sandbox, "bo", 0, &["show", &id])?;
    let note = shown
        .stdout
        .lines()
        .rfind(|line| line.starts_with("note by "))
        .ok_or("the task shows no note")?;
    assert!(
        note.contains("Ana digs faster") && note.contains("bo"),
        "{note}"
    );
    let told = said(&sandbox, "bo", 0, &["history", &id])?.stdout;
    assert!(
        told.lines().any(|line| line.contains("| bo | handed |")
            && line.contains("from bo to ana")
            && line.contains("Ana digs faster")),
        "{told}"
    );
    Ok(())
}

// what another agent holds is touched only for this: any agent may hand it over, to themselves or to a third, and
// it is the only thing that works.
#[test]
fn a_task_another_agent_holds_is_touched_only_to_hand_it_over() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Dig the well")?;
    take(&sandbox, "ana", &id)?;
    refused(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &id,
            "--title",
            "Dig two wells",
            "--reason",
            "Not mine",
        ],
    )?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &["edit", &id, "--for", "bo", "--reason", "Ana is away"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("handed {id} | from ana to bo | parked").as_str())
    );
    assert_eq!(state(&sandbox, &id)?, "parked bo");
    let out = said(
        &sandbox,
        "pat",
        0,
        &["edit", &id, "--for", "kai", "--reason", "A third one"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("handed {id} | from bo to kai | parked").as_str())
    );
    assert_eq!(state(&sandbox, &id)?, "parked kai");
    Ok(())
}

// the id, what hangs from the task and its memories do not change, and no task is born.
#[test]
fn the_id_and_what_hangs_do_not_change() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Dig the well")?;
    let child = open_child(&sandbox, "ana", &id, "Rent a drill")?;
    let saved = said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &id,
            "--kind",
            "lesson",
            "Depth",
            "Six metres",
        ],
    )?;
    assert!(saved.stdout.contains(&id), "{saved:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--for", "bo", "--reason", "Bo knows wells"],
    )?;
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 2);
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{child}'")
        )?,
        id
    );
    assert_eq!(text(&sandbox, "SELECT task FROM memory WHERE id = 1")?, id);
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE state = 'closed'")?,
        0
    );
    Ok(())
}

// a task goes to an agent, and not to the one that holds it already, to a worker or to one that cannot write in its
// drawer; nothing is written when it is refused.
#[test]
fn a_task_goes_only_to_an_agent_that_can_hold_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let id = open(&sandbox, "ana", "Dig the well")?;
    said(
        &sandbox,
        "ana",
        0,
        &["edit", &id, "--for", "bo", "--reason", "Bo knows wells"],
    )?;
    let out = refused(
        &sandbox,
        "bo",
        1,
        &["edit", &id, "--for", "bo", "--reason", "Again"],
    )?;
    assert!(out.stderr.contains("already"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &id, "--for", "nobody", "--reason", "To nobody"],
    )?;
    assert!(
        out.stderr.contains("nobody") && out.stderr.contains("agent"),
        "{out:?}"
    );
    let out = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &id, "--for", "wil", "--reason", "To a worker"],
    )?;
    assert!(out.stderr.contains("worker"), "{out:?}");
    refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            &id,
            "--for",
            "tia",
            "--reason",
            "To an agent tied elsewhere",
        ],
    )?;
    Ok(())
}

// in the personal drawer a task is handed over only by those who may write there, and only to them.
#[test]
fn a_personal_task_is_handed_over_only_with_permission_on_both_sides() -> TestResult {
    let (sandbox, _) = ready()?;
    let personal = said(
        &sandbox,
        "pat",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "x",
            "--",
            "Private chore",
        ],
    )?;
    let personal = tasks::opened_id(&personal);
    let out = refused(
        &sandbox,
        "kai",
        1,
        &[
            "edit",
            &personal,
            "--for",
            "bo",
            "--reason",
            "No permission",
        ],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    let out = refused(
        &sandbox,
        "bo",
        1,
        &[
            "edit",
            &personal,
            "--for",
            "kai",
            "--reason",
            "No permission to hand",
        ],
    )?;
    assert!(out.stderr.contains("personal"), "{out:?}");
    said(
        &sandbox,
        "kai",
        0,
        &[
            "edit",
            &personal,
            "--for",
            "owner",
            "--reason",
            "The owner takes it",
            "--ok",
            "Let him have it",
        ],
    )?;
    Ok(())
}

// a reason is required; nothing else is mixed with the handing over; a closed task is reopened first; a worker
// leaves a jot; a task that does not exist is said.
#[test]
fn the_command_is_well_written_and_the_task_can_be_handed_over() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Dig the well")?;
    let out = refused(&sandbox, "ana", 2, &["edit", &id, "--for", "bo"])?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    for other in [
        ["--title", "Dig two wells"],
        ["--why", "Dry"],
        ["--description", "docs/well.md"],
        ["--name", "Well"],
    ] {
        let out = refused(
            &sandbox,
            "ana",
            2,
            &[
                "edit", &id, "--for", "bo", other[0], other[1], "--reason", "Mixed",
            ],
        )?;
        assert!(out.stderr.contains("--for"), "{out:?}");
    }
    let out = refused(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--for", "bo", "--no-name", "--reason", "Mixed"],
    )?;
    assert!(out.stderr.contains("--for"), "{out:?}");
    let out = refused(&sandbox, "ana", 2, &["edit", &id, "--reason", "Nothing"])?;
    assert!(out.stderr.contains("--for"), "{out:?}");
    let out = refused(
        &sandbox,
        "wil",
        1,
        &["edit", &id, "--for", "ana", "--reason", "By a worker"],
    )?;
    assert!(out.stderr.contains("kioku jot"), "{out:?}");
    let out = refused(
        &sandbox,
        "ana",
        1,
        &[
            "edit",
            "home-zzzz",
            "--for",
            "bo",
            "--reason",
            "No such task",
        ],
    )?;
    assert!(out.stderr.contains("home-zzzz"), "{out:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["close", &id, "--abandoned", "--reason", "It is dry"],
    )?;
    let out = refused(
        &sandbox,
        "ana",
        1,
        &["edit", &id, "--for", "bo", "--reason", "It is closed"],
    )?;
    assert!(out.stderr.contains("kioku reopen"), "{out:?}");
    Ok(())
}

// the agent that receives a task does not get two in progress: the task comes parked, and the one in progress
// stays as it was.
#[test]
fn the_receiver_does_not_get_two_in_progress() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = open(&sandbox, "ana", "Keep bees")?;
    take(&sandbox, "ana", &first)?;
    let second = open(&sandbox, "bo", "Lay bricks")?;
    take(&sandbox, "bo", &second)?;
    said(
        &sandbox,
        "bo",
        0,
        &["edit", &second, "--for", "ana", "--reason", "Yours now"],
    )?;
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM task WHERE holder = 'ana' AND state = 'active'"
        )?,
        1
    );
    assert_eq!(state(&sandbox, &first)?, "active ana");
    assert_eq!(state(&sandbox, &second)?, "parked ana");
    // taking the one that was handed over parks the other, as taking always does
    let taken = said(&sandbox, "ana", 0, &["take", &second])?;
    assert!(
        taken.stdout.contains(&format!("parked {first}")),
        "{taken:?}"
    );
    Ok(())
}

// a reason of a handing over that holds a line break does not fake a line in the history or in the note.
#[test]
fn a_line_break_in_the_reason_does_not_fake_a_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Dig the well")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--for",
            "bo",
            "--reason",
            "Odd\nfake | ana | handed",
        ],
    )?;
    let told = said(&sandbox, "ana", 0, &["history", &id])?.stdout;
    let shown = said(&sandbox, "ana", 0, &["show", &id])?.stdout;
    for text in [&told, &shown] {
        assert!(text.lines().all(|line| !line.starts_with("fake")), "{text}");
    }
    Ok(())
}
