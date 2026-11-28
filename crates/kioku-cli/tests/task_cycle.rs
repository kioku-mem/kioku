//! The cycle of a task from the terminal: take, park, note, and who may move a task.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{count, open, ready, run, said, snapshot, state, take, text};

// a task goes from open to active, parked and active again, and closes with its proof, at the name of the one who
// held it; taking a parked task shows the note that parked it; listing shows that note.
#[test]
fn the_cycle_runs_from_end_to_end() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Draft report")?;
    let out = said(&sandbox, "ana", 0, &["take", &id])?;
    assert_eq!(out.stdout, format!("taken {id}: Draft report\n"));
    assert_eq!(state(&sandbox, &id)?, "active ana");
    let out = said(
        &sandbox,
        "ana",
        0,
        &["park", &id, "--note", "The numbers are missing"],
    )?;
    assert_eq!(out.stdout, format!("parked {id}\n"));
    assert_eq!(state(&sandbox, &id)?, "parked ana");
    let listed = said(&sandbox, "ana", 0, &["list", "--parked"])?;
    assert!(
        listed.stdout.contains("The numbers are missing"),
        "{listed:?}"
    );
    let again = said(&sandbox, "ana", 0, &["take", &id])?;
    assert!(
        again.stdout.contains("The numbers are missing"),
        "{again:?}"
    );
    let file = sandbox.root().join("report.txt");
    std::fs::write(&file, "x")?;
    let proof = file.to_string_lossy().into_owned();
    let closed = said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            &proof,
            "--reason",
            "The report is written",
        ],
    )?;
    assert_eq!(closed.stdout, format!("closed {id} (done)\n"));
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT state || ' ' || result || ' ' || holder || ' ' || close_reason FROM task WHERE id = '{id}'"
            )
        )?,
        "closed done ana The report is written"
    );
    Ok(())
}

// an agent has one task in progress in each drawer: taking another parks the one held, with a note that names
// the new one, and says so; another drawer and another agent stay as they are; taking what you hold changes
// nothing and says so.
#[test]
fn taking_another_parks_the_one_you_held() -> TestResult {
    let (sandbox, app) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Paint fence")?,
        open(&sandbox, "ana", "Mend roof")?,
    );
    let other = sandbox
        .kioku(&["open", "--why", "x", "Tune engine"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let c = other
        .stdout
        .split(' ')
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let e = open(&sandbox, "bo", "Sweep attic")?;
    take(&sandbox, "ana", &a)?;
    sandbox.kioku(&["take", &c]).agent("ana").dir(&app).run()?;
    take(&sandbox, "bo", &e)?;
    let out = said(&sandbox, "ana", 0, &["take", &b])?;
    assert!(
        out.stdout.starts_with(&format!("taken {b}: Mend roof\n")),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(&format!("parked {a}: took {b}")),
        "{out:?}"
    );
    assert_eq!(state(&sandbox, &a)?, "parked ana");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT text FROM task_note WHERE task = '{a}' ORDER BY id DESC LIMIT 1")
        )?,
        format!("took {b}")
    );
    assert_eq!(state(&sandbox, &c)?, "active ana");
    assert_eq!(state(&sandbox, &e)?, "active bo");
    let before = snapshot(&sandbox)?;
    let held = said(&sandbox, "ana", 0, &["take", &b])?;
    assert_eq!(held.stdout, format!("you already hold {b}\n"));
    assert_eq!(snapshot(&sandbox)?, before);
    Ok(())
}

// the task that another agent holds is not taken, parked or closed by anyone else, and the refusal says who holds
// it and gives two ways forward; nothing changes; two that take the same task at once leave one holder.
#[test]
fn the_task_of_another_does_not_move() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Harvest apples")?;
    take(&sandbox, "ana", &id)?;
    let mine = open(&sandbox, "bo", "Bake bread")?;
    take(&sandbox, "bo", &mine)?;
    let before = snapshot(&sandbox)?;
    for args in [
        vec!["take", id.as_str()],
        vec!["park", id.as_str(), "--note", "Not mine"],
        vec!["close", id.as_str(), "--abandoned", "--reason", "Not mine"],
    ] {
        let out = said(&sandbox, "bo", 1, &args)?;
        assert!(out.stderr.contains("held by ana"), "{out:?}");
        assert!(
            out.stderr.contains("--parent") && out.stderr.contains("kioku note"),
            "{out:?}"
        );
    }
    assert_eq!(state(&sandbox, &mine)?, "active bo");
    assert_eq!(snapshot(&sandbox)?, before);
    said(&sandbox, "ana", 0, &["park", &id, "--note", "Still mine"])?;
    let out = said(&sandbox, "bo", 1, &["take", &id])?;
    assert!(out.stderr.contains("held by ana"), "{out:?}");
    assert_ne!(before, snapshot(&sandbox)?);
    for round in 0..4 {
        let title = ["Amber kettle", "Birch table", "Cedar lamp", "Dune chair"][round];
        let shared = open(&sandbox, "ana", title)?;
        let outs: Vec<i32> = std::thread::scope(|scope| {
            ["ana", "bo"]
                .map(|agent| {
                    let (sandbox, shared) = (&sandbox, &shared);
                    scope.spawn(move || {
                        run(sandbox, agent, &["take", shared])
                            .ok()
                            .map(|out| out.code)
                    })
                })
                .into_iter()
                .filter_map(|handle| handle.join().ok().flatten())
                .collect()
        });
        assert_eq!(outs.iter().sum::<i32>(), 1, "{outs:?}");
        assert_eq!(
            count(
                &sandbox,
                &format!("SELECT count(*) FROM task WHERE id = '{shared}' AND state = 'active'")
            )?,
            1
        );
    }
    Ok(())
}

// parking needs a note, given once, in either form; only the task you hold in progress is parked; parking what is
// parked hands over the order that leaves the note.
#[test]
fn parking_needs_a_note_given_once() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Mend fence")?;
    let free = open(&sandbox, "ana", "Idle errand")?;
    take(&sandbox, "ana", &id)?;
    let before = snapshot(&sandbox)?;
    let none = said(&sandbox, "ana", 2, &["park", &id])?;
    assert!(none.stderr.contains("--note"), "{none:?}");
    said(&sandbox, "ana", 2, &["park", &id, "--note", "one", "two"])?;
    assert_eq!(snapshot(&sandbox)?, before);
    said(&sandbox, "ana", 0, &["park", &id, "Left at step two"])?;
    let again = said(&sandbox, "ana", 1, &["park", &id, "--note", "It's again"])?;
    assert!(again.stderr.contains("already parked"), "{again:?}");
    assert!(
        again
            .stderr
            .contains(&format!("kioku note {id} 'It'\\''s again'")),
        "{again:?}"
    );
    let open_one = said(
        &sandbox,
        "ana",
        1,
        &["park", &free, "--note", "Never taken"],
    )?;
    assert!(open_one.stderr.contains("kioku take"), "{open_one:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["close", &free, "--abandoned", "--reason", "Dropped"],
    )?;
    let closed = said(&sandbox, "ana", 1, &["park", &free, "--note", "x"])?;
    assert!(closed.stderr.contains("closed"), "{closed:?}");
    Ok(())
}

// a note is signed by who writes it, also on the task of another, and changes nothing else; an empty text, a task
// that does not exist, a worker and the personal drawer are refused with their cause.
#[test]
fn notes_are_signed_and_leave_their_event() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Bake bread")?;
    take(&sandbox, "ana", &id)?;
    let events = count(&sandbox, "SELECT count(*) FROM event")?;
    let out = said(&sandbox, "ana", 0, &["note", &id, "Halfway there"])?;
    assert_eq!(out.stdout, format!("noted {id}\n"));
    said(
        &sandbox,
        "bo",
        0,
        &["note", &id, "A hint from another agent"],
    )?;
    assert_eq!(count(&sandbox, "SELECT count(*) FROM event")?, events + 2);
    assert_eq!(state(&sandbox, &id)?, "active ana");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT author FROM task_note WHERE task = '{id}' ORDER BY id DESC LIMIT 1")
        )?,
        "bo"
    );
    said(&sandbox, "ana", 2, &["note", &id, ""])?;
    let missing = said(&sandbox, "bo", 1, &["note", "home-zzzz", "To nothing"])?;
    assert!(missing.stderr.contains("kioku list"), "{missing:?}");
    let worker = said(&sandbox, "wil", 1, &["note", &id, "By a worker"])?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let private = said(
        &sandbox,
        "pat",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "x",
            "Private chore",
        ],
    )?;
    let private_id = private
        .stdout
        .split(' ')
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let denied = said(&sandbox, "bo", 1, &["note", &private_id, "Not allowed"])?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    said(&sandbox, "kai", 0, &["note", &private_id, "Allowed"])?;
    for args in [
        vec!["take", private_id.as_str()],
        vec!["park", private_id.as_str(), "--note", "x"],
        vec!["close", private_id.as_str(), "--abandoned", "--reason", "x"],
        vec!["reopen", private_id.as_str(), "--reason", "x"],
        vec!["note", private_id.as_str(), "x"],
    ] {
        let out = said(&sandbox, "bo", 1, &args)?;
        assert!(out.stderr.contains("personal"), "{out:?}");
        assert!(!out.stderr.contains("--drawer"), "{out:?}");
    }
    Ok(())
}

// a worker reads and does not write: take, park, close and reopen are refused with the way to leave a jot.
#[test]
fn a_worker_does_not_move_a_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Unclaimed chore")?;
    for args in [
        vec!["take", id.as_str()],
        vec!["park", id.as_str(), "--note", "x"],
        vec!["close", id.as_str(), "--abandoned", "--reason", "x"],
        vec!["reopen", id.as_str(), "--reason", "x"],
    ] {
        let out = said(&sandbox, "wil", 1, &args)?;
        assert!(out.stderr.contains("kioku jot"), "{out:?}");
    }
    assert_eq!(state(&sandbox, &id)?, "open -");
    Ok(())
}

// a closed task is not taken or parked: the refusal names the way to continue it; an unknown id says where to look.
#[test]
fn a_closed_task_is_only_reopened() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Stack crates")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &id, "--abandoned", "--reason", "Dropped"],
    )?;
    let out = said(&sandbox, "ana", 1, &["take", &id])?;
    assert!(
        out.stderr.contains("closed") && out.stderr.contains("kioku reopen"),
        "{out:?}"
    );
    let missing = said(&sandbox, "ana", 1, &["take", "home-zzzz"])?;
    assert!(missing.stderr.contains("kioku list"), "{missing:?}");
    Ok(())
}
