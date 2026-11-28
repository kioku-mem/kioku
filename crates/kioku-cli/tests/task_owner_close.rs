//! Closing and reopening a task of the owner of the house: only the decision of the one who closes closes it, `--ok`
//! saves that decision and closes in one gesture, the owner abandons his own without one, and the one who closed it
//! reopens it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::{decision, owner_open, proof_of, refuse, save_in};
use tasks::{count, open, ready, said, state, take, text};

// a commit, a path, a memory that is not the decision, the decision of another task or the one that somebody else
// saved do not close it, not even for the owner: the refusal is a usage error that names --ok.
#[test]
fn what_is_not_the_decision_of_the_one_who_closes_does_not_close() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Review the prototype")?;
    let other = owner_open(&sandbox, "bo", "Check the footer")?;
    let file = sandbox.outside().join("done.md");
    std::fs::write(&file, "done")?;
    let path = file.to_string_lossy().into_owned();
    for agent in ["bo", "pat"] {
        for proof in ["abc1234", path.as_str()] {
            refuse(
                &sandbox,
                agent,
                2,
                &["close", &id, "--done", "--reason", "Done", "--proof", proof],
                &["--ok"],
            )?;
        }
    }
    let lesson = format!(
        "#{}",
        save_in(&sandbox, "bo", &id, "lesson", "Prototype timing")?
    );
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "close", &id, "--done", "--reason", "Done", "--proof", &lesson,
        ],
        &["--ok"],
    )?;
    let elsewhere = format!(
        "#{}",
        save_in(&sandbox, "bo", &other, "decision", "Footer fine")?
    );
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "close", &id, "--done", "--reason", "Done", "--proof", &elsewhere,
        ],
        &["--ok"],
    )?;
    let owners = format!(
        "#{}",
        save_in(&sandbox, "pat", &id, "decision", "Verdict satisfactory")?
    );
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "close", &id, "--done", "--reason", "Done", "--proof", &owners,
        ],
        &["--ok"],
    )?;
    // abandoning without the phrase is a refusal that names who holds it and the way to leave a note
    refuse(
        &sandbox,
        "bo",
        1,
        &["close", &id, "--abandoned", "--reason", "Not needed"],
        &["--ok", "pat", "kioku note"],
    )?;
    refuse(
        &sandbox,
        "ana",
        1,
        &["close", &id, "--abandoned", "--reason", "Not needed"],
        &["--ok"],
    )?;
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    assert_eq!(state(&sandbox, &other)?, "parked pat");
    Ok(())
}

// --ok keeps the phrase as a decision of the task written by the one who closes it, takes it as the proof and closes
// in one gesture; the task stays held by the owner and marked, and the history tells who closed it.
#[test]
fn ok_keeps_the_phrase_as_the_proof_and_closes() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Review the prototype")?;
    let closed = said(
        &sandbox,
        "bo",
        0,
        &[
            "close",
            &id,
            "--done",
            "--reason",
            "The owner liked it",
            "--ok",
            "I like it, ship it",
        ],
    )?;
    assert!(
        closed
            .stdout
            .starts_with(&format!("closed {id} (done)\nproof: memory #")),
        "{closed:?}"
    );
    let number = proof_of(&closed);
    assert_eq!(
        decision(&sandbox, &number)?,
        format!("decision|bo|{id}|I like it, ship it|I like it, ship it")
    );
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT state || ' ' || result || ' ' || holder || ' ' || for_owner || ' ' || proof FROM task WHERE id = '{id}'"
            )
        )?,
        format!("closed done pat 1 memory #{number}")
    );
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    let line = history
        .stdout
        .lines()
        .find(|line| line.contains("| bo | closed"))
        .unwrap_or_default();
    assert!(
        line.contains("done")
            && line.contains("The owner liked it")
            && line.contains(&format!("memory #{number}")),
        "{line}"
    );
    // a decision of the task by the one who closes it is a proof by itself, without --ok
    let second = owner_open(&sandbox, "bo", "Check the footer")?;
    let number = save_in(&sandbox, "bo", &second, "decision", "Approved wording")?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "close",
            &second,
            "--done",
            "--reason",
            "Heard it",
            "--proof",
            &format!("#{number}"),
        ],
    )?;
    assert_eq!(state(&sandbox, &second)?, "closed pat");
    // abandoning with the phrase keeps it as the proof too
    let third = owner_open(&sandbox, "bo", "Choose the font")?;
    let abandoned = said(
        &sandbox,
        "bo",
        0,
        &[
            "close",
            &third,
            "--abandoned",
            "--reason",
            "The owner says no",
            "--ok",
            "That is not going ahead",
        ],
    )?;
    let number = proof_of(&abandoned);
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT result || ' ' || proof FROM task WHERE id = '{third}'")
        )?,
        format!("abandoned memory #{number}")
    );
    Ok(())
}

// the phrase comes in as data: a line break does not write another line, the title is its first line that is not
// empty, and a phrase that looks like another one is kept all the same.
#[test]
fn the_phrase_is_kept_as_it_was_said() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Print the leaflet")?;
    let phrase = "\n  First line  \nfake | bo | closed | second line";
    let closed = said(
        &sandbox,
        "bo",
        0,
        &[
            "close", &id, "--done", "--reason", "Heard it", "--ok", phrase,
        ],
    )?;
    let number = proof_of(&closed);
    assert_eq!(
        decision(&sandbox, &number)?,
        format!("decision|bo|{id}|First line|{phrase}")
    );
    let shown = said(&sandbox, "bo", 0, &["history", &id])?;
    assert!(
        !shown.stdout.lines().any(|line| line.starts_with("fake")),
        "{shown:?}"
    );
    // two phrases that are almost the same, in the same task, are both kept
    let again = owner_open(&sandbox, "bo", "Print the poster")?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &again,
            "--why",
            "Once",
            "--reason",
            "Say it",
            "--ok",
            "The owner says yes",
        ],
    )?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "edit",
            &again,
            "--why",
            "Twice",
            "--reason",
            "Say it again",
            "--ok",
            "The owner says yes again",
        ],
    )?;
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{again}' AND kind = 'decision'")
        )?,
        2
    );
    Ok(())
}

// --ok is refused beside --proof, blank, without a value and on a task that does not wait for the owner; a worker
// and an anonymous caller are refused as always, and a tied agent does not see the task; nothing is written.
#[test]
fn ok_is_refused_where_it_does_not_apply() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Pick the typeface")?;
    let plain = open(&sandbox, "ana", "Whittle the spoon")?;
    refuse(
        &sandbox,
        "bo",
        2,
        &[
            "close", &id, "--done", "--reason", "x", "--ok", "Fine", "--proof", "abc1234",
        ],
        &["--ok", "--proof"],
    )?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["close", &id, "--done", "--reason", "x", "--ok", "   "],
        &["--ok"],
    )?;
    refuse(
        &sandbox,
        "bo",
        2,
        &["close", &id, "--done", "--reason", "x", "--ok"],
        &["--ok"],
    )?;
    refuse(
        &sandbox,
        "wil",
        1,
        &["close", &id, "--done", "--reason", "x", "--ok", "Fine"],
        &["kioku jot"],
    )?;
    let nobody = sandbox
        .kioku(&["close", &id, "--done", "--reason", "x", "--ok", "Fine"])
        .run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.all().contains("KIOKU_AGENT"), "{nobody:?}");
    sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    let tied = refuse(
        &sandbox,
        "tia",
        1,
        &["close", &id, "--done", "--reason", "x", "--ok", "Fine"],
        &[],
    )?;
    assert!(!tied.all().contains("Pick the typeface"), "{tied:?}");
    take(&sandbox, "ana", &plain)?;
    refuse(
        &sandbox,
        "ana",
        2,
        &["close", &plain, "--done", "--reason", "x", "--ok", "Fine"],
        &["owner task"],
    )?;
    refuse(
        &sandbox,
        "ana",
        2,
        &[
            "close",
            &plain,
            "--abandoned",
            "--reason",
            "x",
            "--ok",
            "Fine",
        ],
        &["owner task"],
    )?;
    assert_eq!(state(&sandbox, &plain)?, "active ana");
    assert_eq!(
        count(
            &sandbox,
            "SELECT count(*) FROM memory WHERE kind = 'decision'"
        )?,
        0
    );
    Ok(())
}

// the owner takes his task, closes it with his phrase and abandons without one, keeping the mark, and what he abandons
// has no proof and no decision.
#[test]
fn the_owner_closes_and_abandons_his_own() -> TestResult {
    let (sandbox, _app) = ready()?;
    let first = owner_open(&sandbox, "bo", "Approve the poster")?;
    said(&sandbox, "pat", 0, &["take", &first])?;
    said(
        &sandbox,
        "pat",
        0,
        &[
            "close",
            &first,
            "--done",
            "--reason",
            "I saw it",
            "--ok",
            "It stays as it is",
        ],
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT state || ' ' || result || ' ' || holder || ' ' || for_owner FROM task WHERE id = '{first}'"
            )
        )?,
        "closed done pat 1"
    );
    let second = owner_open(&sandbox, "bo", "Drop the banner")?;
    said(
        &sandbox,
        "pat",
        0,
        &["close", &second, "--abandoned", "--reason", "Not needed"],
    )?;
    assert_eq!(
        text(
            &sandbox,
            &format!(
                "SELECT state || ' ' || result || ' ' || holder || ' ' || for_owner || ' ' || coalesce(proof, '-') FROM task WHERE id = '{second}'"
            )
        )?,
        "closed abandoned pat 1 -"
    );
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT count(*) FROM memory WHERE task = '{second}'")
        )?,
        0
    );
    Ok(())
}

// the one who closed a task of the owner reopens it, whoever holds it; another agent does not and is told who closed
// it; it comes back parked, held by the owner and marked; the owner reopens what he closed himself.
#[test]
fn the_one_who_closed_it_reopens_it() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "bo", "Review the prototype")?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "close", &id, "--done", "--reason", "Done", "--ok", "Go ahead",
        ],
    )?;
    refuse(
        &sandbox,
        "ana",
        1,
        &["reopen", &id, "--reason", "Not the closer"],
        &["closed it: bo"],
    )?;
    refuse(
        &sandbox,
        "pat",
        1,
        &["reopen", &id, "--reason", "He holds it"],
        &["closed it: bo"],
    )?;
    assert_eq!(state(&sandbox, &id)?, "closed pat");
    said(
        &sandbox,
        "bo",
        0,
        &["reopen", &id, "--reason", "I changed my mind"],
    )?;
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT for_owner FROM task WHERE id = '{id}'")
        )?,
        1
    );
    let own = owner_open(&sandbox, "bo", "Drop the flag")?;
    said(
        &sandbox,
        "pat",
        0,
        &["close", &own, "--abandoned", "--reason", "No"],
    )?;
    refuse(
        &sandbox,
        "bo",
        1,
        &["reopen", &own, "--reason", "Not the closer"],
        &["closed it: pat"],
    )?;
    said(
        &sandbox,
        "pat",
        0,
        &["reopen", &own, "--reason", "I was wrong"],
    )?;
    assert_eq!(state(&sandbox, &own)?, "parked pat");
    Ok(())
}
