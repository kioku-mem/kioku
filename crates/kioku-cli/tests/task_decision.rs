//! The memory a task comes from: it is given when the task is opened or in an edit with its reason, it must be a
//! memory that counts today, `show` tells whether it still does, and whoever edits a task is the one who changes it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use tasks::{count, open, opened_id, ready, refused, said, said_past_the_door, take, text};

fn has_line(stdout: &str, line: &str) -> bool {
    stdout.lines().any(|found| found == line)
}

/// Saves a memory as `agent` and returns its number.
fn memory(
    sandbox: &Sandbox,
    agent: &str,
    kind: &str,
    title: &str,
) -> Result<i64, Box<dyn std::error::Error>> {
    let saved = said_past_the_door(
        sandbox,
        agent,
        &["save", "--kind", kind, "--", title, "A body"],
    )?;
    let number = saved
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or("no number in the answer of save")?;
    Ok(number)
}

/// Replaces a memory of `agent` with a new one and returns the number of the new one.
fn replace(
    sandbox: &Sandbox,
    agent: &str,
    old: i64,
    title: &str,
) -> Result<i64, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        agent,
        0,
        &[
            "supersede",
            &old.to_string(),
            "--reason",
            "It changed",
            "--",
            title,
            "A new body",
        ],
    )?;
    let number = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or("no number in the answer of supersede")?;
    Ok(number)
}

fn decision_of(sandbox: &Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT CAST(decision AS TEXT) FROM task WHERE id = '{id}'"),
    )
}

// a task opens from a memory, with or without the sign of a number, of any agent and of any type; without a reason of
// its own it takes the title of the memory.
#[test]
fn a_task_opens_from_a_memory_and_takes_its_title_as_its_reason() -> TestResult {
    let (sandbox, _) = ready()?;
    let white = memory(&sandbox, "ana", "decision", "Gate stays white")?;
    let rust = memory(&sandbox, "bo", "lesson", "Rust under the paint")?;
    let first = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--decision",
            &white.to_string(),
            "--",
            "Paint the gate",
        ],
    )?;
    let first = opened_id(&first);
    let shown = said(&sandbox, "ana", 0, &["show", &first])?;
    assert!(
        has_line(&shown.stdout, "why: Gate stays white"),
        "{shown:?}"
    );
    assert!(
        has_line(
            &shown.stdout,
            &format!("decision: #{white} | Gate stays white | current")
        ),
        "{shown:?}"
    );
    assert_eq!(decision_of(&sandbox, &first)?, white.to_string());
    let second = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--decision",
            &format!("#{rust}"),
            "--why",
            "Because of the rust",
            "--",
            "Sand the rust",
        ],
    )?;
    let second = opened_id(&second);
    let shown = said(&sandbox, "ana", 0, &["show", &second])?;
    assert!(
        has_line(&shown.stdout, "why: Because of the rust"),
        "{shown:?}"
    );
    assert_eq!(decision_of(&sandbox, &second)?, rust.to_string());
    let loose = open(&sandbox, "ana", "A loose task")?;
    assert_eq!(decision_of(&sandbox, &loose)?, "-");
    let shown = said(&sandbox, "ana", 0, &["show", &loose])?;
    assert!(!shown.stdout.contains("decision:"), "{shown:?}");
    Ok(())
}

// what does not fit opens nothing: no reason and no memory, a number that is not one, a memory that does not exist, one
// that was replaced (the message gives the one that counts today and the command with it) and one that is not seen.
#[test]
fn a_task_does_not_open_from_what_is_not_a_memory_that_counts() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let old = memory(&sandbox, "ana", "decision", "Old plan")?;
    let new = replace(&sandbox, "ana", old, "New plan")?;
    let nothing = refused(&sandbox, "ana", 2, &["open", "--", "Nothing to say"])?;
    assert!(
        nothing.stderr.contains("--why") && nothing.stderr.contains("--decision"),
        "{nothing:?}"
    );
    let text_one = refused(
        &sandbox,
        "ana",
        2,
        &[
            "open",
            "--decision",
            "abc",
            "--why",
            "x",
            "--",
            "Not a number",
        ],
    )?;
    assert!(text_one.stderr.contains("number"), "{text_one:?}");
    let missing = refused(
        &sandbox,
        "ana",
        1,
        &[
            "open",
            "--decision",
            "99999",
            "--why",
            "x",
            "--",
            "No such memory",
        ],
    )?;
    assert!(missing.stderr.contains("99999"), "{missing:?}");
    let replaced = refused(
        &sandbox,
        "ana",
        1,
        &[
            "open",
            "--decision",
            &old.to_string(),
            "--why",
            "x",
            "--",
            "An old one",
        ],
    )?;
    assert!(replaced.stderr.contains(&format!("#{old}")), "{replaced:?}");
    assert!(
        replaced.stderr.contains(&format!("--decision {new}")),
        "{replaced:?}"
    );
    let hidden = memory(&sandbox, "ana", "decision", "Plan of the house")?;
    let unseen = refused(
        &sandbox,
        "tia",
        1,
        &[
            "open",
            "--drawer",
            "app",
            "--decision",
            &hidden.to_string(),
            "--why",
            "x",
            "--",
            "Tied extra",
        ],
    )?;
    assert!(unseen.stderr.contains(&hidden.to_string()), "{unseen:?}");
    assert!(!unseen.all().contains("Plan of the house"), "{unseen:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 0);
    Ok(())
}

/// Edits the memory of a task as `agent`, with `reason`, and returns what was said.
fn pin_as(
    sandbox: &Sandbox,
    agent: &str,
    id: &str,
    flags: &[&str],
    reason: &str,
) -> Result<harness::Out, Box<dyn std::error::Error>> {
    let mut args = vec!["edit", id];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--reason", reason]);
    said(sandbox, agent, 0, &args)
}

// an edit pins a task to a memory, pins it to another and takes it away, always with a reason; the answer says what
// the memory was and is.
#[test]
fn an_edit_pins_repins_and_unpins_a_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let white = memory(&sandbox, "ana", "decision", "Gate stays white")?;
    let rust = memory(&sandbox, "bo", "lesson", "Rust under the paint")?;
    let id = open(&sandbox, "ana", "Paint the gate")?;
    let w = white.to_string();
    let pinned = pin_as(&sandbox, "ana", &id, &["--decision", &w], "From the gate")?;
    assert_eq!(
        pinned.stdout.lines().next(),
        Some(format!("edited {id} | decision").as_str())
    );
    assert!(has_line(&pinned.stdout, "decision was: none"), "{pinned:?}");
    let now = format!("decision now: #{white} | Gate stays white");
    assert!(has_line(&pinned.stdout, &now), "{pinned:?}");
    assert_eq!(decision_of(&sandbox, &id)?, w);
    let flag = format!("#{rust}");
    let moved = pin_as(&sandbox, "bo", &id, &["--decision", &flag], "Closer")?;
    let was = format!("decision was: #{white} | Gate stays white");
    assert!(has_line(&moved.stdout, &was), "{moved:?}");
    let now = format!("decision now: #{rust} | Rust under the paint");
    assert!(has_line(&moved.stdout, &now), "{moved:?}");
    let cleared = pin_as(&sandbox, "ana", &id, &["--no-decision"], "Not from there")?;
    let was = format!("decision was: #{rust} | Rust under the paint");
    assert!(has_line(&cleared.stdout, &was), "{cleared:?}");
    assert!(
        has_line(&cleared.stdout, "decision now: none"),
        "{cleared:?}"
    );
    assert_eq!(decision_of(&sandbox, &id)?, "-");
    Ok(())
}

// the history keeps the numbers from before and from after and the reason of each edit of the memory.
#[test]
fn the_history_keeps_the_numbers_of_each_pinning() -> TestResult {
    let (sandbox, _) = ready()?;
    let white = memory(&sandbox, "ana", "decision", "Gate stays white")?;
    let rust = memory(&sandbox, "bo", "lesson", "Rust under the paint")?;
    let id = open(&sandbox, "ana", "Paint the gate")?;
    pin_as(
        &sandbox,
        "ana",
        &id,
        &["--decision", &white.to_string()],
        "From the gate",
    )?;
    pin_as(
        &sandbox,
        "bo",
        &id,
        &["--decision", &rust.to_string()],
        "Closer",
    )?;
    pin_as(&sandbox, "ana", &id, &["--no-decision"], "Not from there")?;
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    let lines: Vec<&str> = history
        .stdout
        .lines()
        .filter(|line| line.contains("| edited |"))
        .collect();
    assert_eq!(lines.len(), 3, "{history:?}");
    let first = format!("| ana | edited | decision: none -> #{white} | reason: From the gate");
    assert!(
        lines.iter().any(|line| line.ends_with(&first)),
        "{history:?}"
    );
    let second = format!("| bo | edited | decision: #{white} -> #{rust} | reason: Closer");
    assert!(
        lines.iter().any(|line| line.ends_with(&second)),
        "{history:?}"
    );
    let third = format!("| ana | edited | decision: #{rust} -> none | reason: Not from there");
    assert!(
        lines.iter().any(|line| line.ends_with(&third)),
        "{history:?}"
    );
    Ok(())
}

// the memory goes with the other fields in one edit, and the fields come in a fixed order: title, reason,
// description, name, done-when, then the memory.
#[test]
fn the_memory_goes_with_the_other_fields_in_the_order_of_the_card() -> TestResult {
    let (sandbox, _) = ready()?;
    let white = memory(&sandbox, "ana", "decision", "Gate stays white")?;
    let id = open(&sandbox, "ana", "Paint the gate")?;
    let both = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--decision",
            &white.to_string(),
            "--done-when",
            "The gate is white",
            "--title",
            "Gate overhaul",
            "--reason",
            "All at once",
        ],
    )?;
    assert_eq!(
        both.stdout.lines().next(),
        Some(format!("edited {id} | title, done-when, decision").as_str())
    );
    Ok(())
}

/// An edit of the memory that is refused with `code`, as `ana`.
fn edit_refused(
    sandbox: &Sandbox,
    code: i32,
    id: &str,
    flags: &[&str],
) -> Result<harness::Out, Box<dyn std::error::Error>> {
    let mut args = vec!["edit", id];
    args.extend_from_slice(flags);
    refused(sandbox, "ana", code, &args)
}

// what does not fit an edit of the memory writes nothing: the same one is no change, both options together, no
// reason, a handover with it and one to take away that is not there.
#[test]
fn an_edit_of_the_memory_that_does_not_fit_writes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let white = memory(&sandbox, "ana", "decision", "Gate stays white")?;
    let w = white.to_string();
    let id = open(&sandbox, "ana", "Paint the gate")?;
    let none = edit_refused(&sandbox, 1, &id, &["--no-decision", "--reason", "Nothing"])?;
    assert!(none.stderr.contains("no decision"), "{none:?}");
    pin_as(&sandbox, "ana", &id, &["--decision", &w], "Pinned")?;
    let same = edit_refused(&sandbox, 1, &id, &["--decision", &w, "--reason", "Same"])?;
    assert!(same.stderr.contains("already"), "{same:?}");
    let both = ["--decision", &w, "--no-decision", "--reason", "Both"];
    edit_refused(&sandbox, 2, &id, &both)?;
    let no_reason = edit_refused(&sandbox, 2, &id, &["--decision", &w])?;
    assert!(no_reason.stderr.contains("--reason"), "{no_reason:?}");
    let mixed = ["--for", "bo", "--decision", &w, "--reason", "Mixed"];
    let with_for = edit_refused(&sandbox, 2, &id, &mixed)?;
    assert!(with_for.stderr.contains("--for"), "{with_for:?}");
    let nothing = edit_refused(&sandbox, 2, &id, &["--reason", "Nothing to change"])?;
    for option in ["--title", "--done-when", "--decision"] {
        assert!(nothing.stderr.contains(option), "{option}: {nothing:?}");
    }
    assert_eq!(decision_of(&sandbox, &id)?, w);
    Ok(())
}

// a memory that does not count is no memory to pin to: one that was replaced says which counts today, one that
// does not exist is named, and a number that is not one is badly written.
#[test]
fn an_edit_does_not_pin_to_a_memory_that_does_not_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let old = memory(&sandbox, "ana", "decision", "Old plan")?;
    let new = replace(&sandbox, "ana", old, "New plan")?;
    let id = open(&sandbox, "ana", "Paint the gate")?;
    let flags = ["--decision", &old.to_string(), "--reason", "An old one"];
    let replaced = edit_refused(&sandbox, 1, &id, &flags)?;
    assert!(replaced.stderr.contains(&format!("#{old}")), "{replaced:?}");
    let command = format!("--decision {new}");
    assert!(replaced.stderr.contains(&command), "{replaced:?}");
    let gone = edit_refused(
        &sandbox,
        1,
        &id,
        &["--decision", "99999", "--reason", "None"],
    )?;
    assert!(gone.stderr.contains("99999"), "{gone:?}");
    let letters = edit_refused(&sandbox, 2, &id, &["--decision", "abc", "--reason", "Text"])?;
    assert!(letters.stderr.contains("number"), "{letters:?}");
    assert_eq!(decision_of(&sandbox, &id)?, "-");
    Ok(())
}

// whoever may edit a task pins it: the one nobody holds, any agent that writes in its drawer; the one an agent holds,
// only that agent; never a worker, nobody or an agent that does not see the memory.
#[test]
fn whoever_edits_a_task_pins_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let white = memory(&sandbox, "ana", "decision", "Gate stays white")?;
    let w = white.to_string();
    let id = open(&sandbox, "ana", "Paint the gate")?;
    take(&sandbox, "ana", &id)?;
    let held = refused(
        &sandbox,
        "bo",
        1,
        &["edit", &id, "--decision", &w, "--reason", "Not mine"],
    )?;
    assert!(held.stderr.contains("held by ana"), "{held:?}");
    let worker = refused(
        &sandbox,
        "wil",
        1,
        &["edit", &id, "--no-decision", "--reason", "A worker"],
    )?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let nobody = sandbox
        .kioku(&["edit", &id, "--no-decision", "--reason", "Nobody"])
        .run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    let in_app = said(
        &sandbox,
        "tia",
        0,
        &["open", "--drawer", "app", "--why", "x", "--", "A tied task"],
    )?;
    let in_app = opened_id(&in_app);
    let hidden = refused(
        &sandbox,
        "tia",
        1,
        &["edit", &in_app, "--decision", &w, "--reason", "Not visible"],
    )?;
    assert!(!hidden.all().contains("Gate stays white"), "{hidden:?}");
    Ok(())
}

// show tells whether the memory still counts; when it was replaced it says which one counts today and the command
// to pin the task to it; an agent that does not see the memory is not told its title.
#[test]
fn show_tells_whether_the_memory_still_counts() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let white = memory(&sandbox, "ana", "decision", "Gate stays white")?;
    let id = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--decision",
            &white.to_string(),
            "--",
            "Paint the gate",
        ],
    )?;
    let id = opened_id(&id);
    let in_app = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--decision",
            &white.to_string(),
            "--why",
            "The fence too",
            "--",
            "Paint the fence",
        ],
    )?;
    let in_app = opened_id(&in_app);
    let blue = replace(&sandbox, "ana", white, "Gate goes blue")?;
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        has_line(
            &shown.stdout,
            &format!("decision: #{white} | Gate stays white | superseded by #{blue}")
        ),
        "{shown:?}"
    );
    assert!(
        has_line(
            &shown.stdout,
            &format!("to follow the new memory: kioku edit {id} --decision {blue} --reason <why>")
        ),
        "{shown:?}"
    );
    // the task keeps pointing at the old memory and can be edited for other things without a word about it
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--title",
            "Paint the blue gate",
            "--reason",
            "Blue now",
        ],
    )?;
    assert_eq!(decision_of(&sandbox, &id)?, white.to_string());
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--decision",
            &blue.to_string(),
            "--reason",
            "To the new one",
        ],
    )?;
    let shown = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        has_line(
            &shown.stdout,
            &format!("decision: #{blue} | Gate goes blue | current")
        ),
        "{shown:?}"
    );
    assert!(!shown.stdout.contains("kioku edit"), "{shown:?}");
    let tied = said(&sandbox, "tia", 0, &["show", &in_app])?;
    assert!(
        tied.stdout
            .lines()
            .any(|line| line.starts_with(&format!("decision: #{white} | "))),
        "{tied:?}"
    );
    assert!(!tied.stdout.contains("Gate stays white"), "{tied:?}");
    Ok(())
}
