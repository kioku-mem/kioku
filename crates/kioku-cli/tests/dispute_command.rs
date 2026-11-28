//! `kioku dispute`: two current memories that clash become one question for the owner of the house, once for the pair,
//! in any order, by anybody; what is badly asked is refused and writes nothing.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::{refuse, save_in};
use tasks::{count, open, ready, said, text};

/// The id of the task that a `disputed` answer names.
fn task_of(out: &harness::Out) -> String {
    out.stdout
        .split("| task ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned()
}

// the answer says the pair and the task, and the task is one for the owner: its title names the pair, the reason is
// the given one, it was written by the one who disputed, it lives in the drawer of the first memory, it is parked and
// held by the owner, and the two memories are still current.
#[test]
fn disputing_opens_one_question_for_the_owner() -> TestResult {
    let (sandbox, _app) = ready()?;
    let work = open(&sandbox, "ana", "Plan the reminders")?;
    let first = save_in(&sandbox, "ana", &work, "knowledge", "Notice a day ahead")?;
    let second = save_in(&sandbox, "bo", &work, "knowledge", "Nudge shortly")?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &[
            "dispute",
            &second,
            "--against",
            &format!("#{first}"),
            "--why",
            "One says a day, the other says hours",
        ],
    )?;
    let id = task_of(&out);
    assert!(
        out.stdout.starts_with(&format!(
            "disputed #{second} against #{first} | task {id} | for owner\npat decides"
        )),
        "{out:?}"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT title || '|' || why || '|' || created_by || '|' || state || '|' || holder || '|' || drawer FROM task WHERE id = '{id}'"
            )
        )?,
        format!(
            "resolve #{second} against #{first}|One says a day, the other says hours|bo|parked|pat|home"
        )
    );
    assert_eq!(
        count(
            &sandbox,
            &format!(
                "SELECT count(*) FROM task_note WHERE task = '{id}' AND author = 'bo' AND parking = 1 AND text = 'waiting for the owner'"
            )
        )?,
        1
    );
    assert_eq!(
        text(&sandbox, "SELECT group_concat(state, ',') FROM memory")?,
        "current,current"
    );
    // without --why the reason is made up and is not blank
    let third = save_in(&sandbox, "ana", &work, "knowledge", "Gate colour")?;
    let fourth = save_in(&sandbox, "bo", &work, "knowledge", "Fence height")?;
    let plain = said(
        &sandbox,
        "bo",
        0,
        &["dispute", &fourth, "--against", &third],
    )?;
    assert_eq!(
        count(
            &sandbox,
            &format!(
                "SELECT count(*) FROM task WHERE id = '{}' AND length(trim(why)) > 0 AND length(trim(description)) > 0",
                task_of(&plain)
            )
        )?,
        1
    );
    Ok(())
}

// the same pair, in any order and by anybody, does not open another question: the answer is a success that says where
// the owner has it and how to add to it.
#[test]
fn the_same_pair_is_asked_once() -> TestResult {
    let (sandbox, _app) = ready()?;
    let first = save_in_loose(&sandbox, "ana", "Left claim")?;
    let second = save_in_loose(&sandbox, "bo", "Right claim")?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &["dispute", &second, "--against", &first],
    )?;
    let id = task_of(&out);
    let again = said(
        &sandbox,
        "ana",
        0,
        &["dispute", &first, "--against", &second],
    )?;
    assert!(
        again
            .stdout
            .starts_with(&format!("already with the owner: {id}\n")),
        "{again:?}"
    );
    assert!(
        again.stdout.contains(&format!("kioku note {id}")),
        "{again:?}"
    );
    let reversed = said(
        &sandbox,
        "bo",
        0,
        &[
            "dispute",
            &format!("#{second}"),
            "--against",
            &format!("#{first}"),
        ],
    )?;
    assert!(
        reversed
            .stdout
            .starts_with(&format!("already with the owner: {id}")),
        "{reversed:?}"
    );
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE for_owner = 1")?,
        1
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM dispute")?, 1);
    Ok(())
}

fn save_in_loose(
    sandbox: &harness::Sandbox,
    agent: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    sandbox.save(agent, "knowledge", title, &format!("Body of {title}"))?;
    text(sandbox, "SELECT CAST(max(id) AS TEXT) FROM memory").map(|number| number.trim().to_owned())
}

fn ask<'a>(first: &'a str, against: &'a str) -> Vec<&'a str> {
    vec!["dispute", first, "--against", against]
}

// the two memories of the same author are not disputed; one that does not count is not either; what is badly written
// is a usage error that shows how it is written; a memory that does not exist is named; nothing is written.
#[test]
fn what_is_badly_asked_is_refused() -> TestResult {
    let (sandbox, _app) = ready()?;
    let one = save_in_loose(&sandbox, "ana", "Gate colour")?;
    let two = save_in_loose(&sandbox, "ana", "Roof pitch")?;
    let other = save_in_loose(&sandbox, "bo", "Nudge shortly")?;
    refuse(&sandbox, "ana", 1, &ask(&one, &two), &["kioku supersede"])?;
    let replace = [
        "supersede",
        &one,
        "--reason",
        "Repainted",
        "Gate now",
        "The gate is blue",
    ];
    said(&sandbox, "ana", 0, &replace)?;
    refuse(&sandbox, "bo", 1, &ask(&one, &other), &["current"])?;
    refuse(&sandbox, "bo", 2, &ask("abc", &other), &["kioku dispute"])?;
    refuse(&sandbox, "bo", 2, &ask(&other, "abc"), &["kioku dispute"])?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["dispute", &other],
        &["--against", "kioku dispute"],
    )?;
    refuse(&sandbox, "bo", 2, &ask(&other, &other), &["kioku dispute"])?;
    let mut blank = ask(&other, &two);
    blank.extend(["--why", "  "]);
    refuse(&sandbox, "bo", 2, &blank, &["--why"])?;
    refuse(
        &sandbox,
        "bo",
        1,
        &ask("99999", "99998"),
        &["99999", "kioku search"],
    )?;
    refuse(&sandbox, "bo", 1, &ask(&other, "99998"), &["99998"])?;
    assert_eq!(count(&sandbox, "SELECT count(*) FROM dispute")?, 0);
    Ok(())
}

// a worker is told to leave a jot, a caller without a name to say who it is, and an agent tied to another drawer does
// not see the memory, which is not named.
#[test]
fn who_may_dispute() -> TestResult {
    let (sandbox, _app) = ready()?;
    let two = save_in_loose(&sandbox, "ana", "Roof pitch")?;
    let other = save_in_loose(&sandbox, "bo", "Nudge shortly")?;
    refuse(&sandbox, "wil", 1, &ask(&other, &two), &["kioku jot"])?;
    let nobody = sandbox.kioku(&ask(&other, &two)).run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.all().contains("KIOKU_AGENT"), "{nobody:?}");
    let tie = ["admin", "agent", "add", "tia", "--drawer", "app"];
    sandbox.kioku(&tie).run()?;
    let tied = refuse(&sandbox, "tia", 1, &ask(&other, &two), &["no memory"])?;
    assert!(!tied.all().contains("Nudge shortly"), "{tied:?}");
    assert_eq!(count(&sandbox, "SELECT count(*) FROM dispute")?, 0);
    Ok(())
}
