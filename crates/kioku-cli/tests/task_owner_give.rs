//! Giving a task to the owner of the house and taking it from him: `kioku edit <task> --for owner` and `--for <agent>`
//! need the phrase of whoever does it; the owner passes his own without one.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::{decision, give, owner_open, proof_of, refuse};
use tasks::{count, open, ready, said, state, take};

// an open task goes to the owner with his phrase: it is parked, held by him and marked, the answer says so, the history
// tells it and the phrase is a decision of the task by the one who gave it.
#[test]
fn an_open_task_goes_to_the_owner_with_his_phrase() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = open(&sandbox, "bo", "Wire the garden")?;
    let out = refuse(
        &sandbox,
        "ana",
        2,
        &["edit", &id, "--for", "owner", "--reason", "He should look"],
        &["--ok", "giving it to the owner needs the phrase"],
    )?;
    // the task is not the owner's yet, and the answer does not say it is
    assert!(!out.all().contains("owner task"), "{out:?}");
    assert_eq!(state(&sandbox, &id)?, "open -");
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &id,
            "--for",
            "owner",
            "--reason",
            "He should decide",
            "--ok",
            "Hand it to me",
        ],
    )?;
    assert!(
        out.stdout.starts_with(&format!(
            "handed {id} | from nobody to pat | parked | for owner\nproof: memory #"
        )),
        "{out:?}"
    );
    let number = proof_of(&out);
    assert_eq!(
        decision(&sandbox, &number)?,
        format!("decision|ana|{id}|Hand it to me|Hand it to me")
    );
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    assert_eq!(
        count(
            &sandbox,
            &format!("SELECT for_owner FROM task WHERE id = '{id}'")
        )?,
        1
    );
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task")?, 1);
    let shown = said(&sandbox, "bo", 0, &["show", &id])?;
    assert!(
        shown.stdout.lines().any(|line| line == "for owner: pat"),
        "{shown:?}"
    );
    let history = said(&sandbox, "bo", 0, &["history", &id])?;
    let line = history
        .stdout
        .lines()
        .find(|line| line.contains("| ana | handed"))
        .unwrap_or_default();
    assert!(
        line.contains("from nobody to pat") && line.contains("He should decide"),
        "{line}"
    );
    Ok(())
}

// the name of the owner is not the way, a task that already is his says so, a mix with another change goes alone, and a
// worker is refused.
#[test]
fn the_owner_is_given_a_task_only_the_right_way() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = open(&sandbox, "bo", "Paint the fence")?;
    let by_name = give(&id, "pat", Some("By name"));
    refuse(&sandbox, "ana", 1, &by_name, &["--for owner"])?;
    let mut mixed = give(&id, "owner", Some("Mixed"));
    mixed.extend(["--title", "Paint the gate"]);
    refuse(&sandbox, "ana", 2, &mixed, &["--for"])?;
    refuse(
        &sandbox,
        "wil",
        1,
        &give(&id, "owner", Some("Worker")),
        &["kioku jot"],
    )?;
    let mine = owner_open(&sandbox, "bo", "Choose the tiles")?;
    refuse(
        &sandbox,
        "bo",
        1,
        &give(&mine, "owner", Some("Again")),
        &["already"],
    )?;
    // --ok with a handing over that does not touch the owner is refused
    refuse(
        &sandbox,
        "ana",
        2,
        &give(&id, "bo", Some("Yes")),
        &["owner task"],
    )?;
    assert_eq!(state(&sandbox, &id)?, "open -");
    Ok(())
}

// a task that somebody holds, in progress or parked, is not given to the owner and the refusal points at a child task
// for him; a closed task is refused as closed.
#[test]
fn only_a_task_that_nobody_holds_goes_to_the_owner() -> TestResult {
    let (sandbox, _app) = ready()?;
    let held = open(&sandbox, "bo", "Mend the roof")?;
    take(&sandbox, "bo", &held)?;
    let ask = give(&held, "owner", Some("Hand it"));
    refuse(&sandbox, "ana", 1, &ask, &["--parent", "--for owner"])?;
    assert_eq!(state(&sandbox, &held)?, "active bo");
    said(&sandbox, "bo", 0, &["park", &held, "--note", "Later"])?;
    refuse(&sandbox, "ana", 1, &ask, &["--parent"])?;
    assert_eq!(state(&sandbox, &held)?, "parked bo");
    let closed = open(&sandbox, "ana", "Fell the oak")?;
    let abandon = ["close", &closed, "--abandoned", "--reason", "It is healthy"];
    said(&sandbox, "ana", 0, &abandon)?;
    refuse(
        &sandbox,
        "ana",
        1,
        &give(&closed, "owner", Some("No")),
        &["closed"],
    )?;
    Ok(())
}

// taking a task from the owner needs his phrase and leaves it parked for whoever is named, who takes it, unmarked.
#[test]
fn a_task_is_taken_from_the_owner_with_his_phrase() -> TestResult {
    let (sandbox, _app) = ready()?;
    let id = owner_open(&sandbox, "ana", "Lay the patio")?;
    refuse(&sandbox, "bo", 2, &give(&id, "bo", None), &["--ok"])?;
    assert_eq!(state(&sandbox, &id)?, "parked pat");
    let out = said(&sandbox, "bo", 0, &give(&id, "bo", Some("Bo, you do it")))?;
    let first = format!("handed {id} | from pat to bo | parked\nproof: memory #");
    assert!(out.stdout.starts_with(&first), "{out:?}");
    assert_eq!(state(&sandbox, &id)?, "parked bo");
    let mark = format!("SELECT for_owner FROM task WHERE id = '{id}'");
    assert_eq!(count(&sandbox, &mark)?, 0);
    take(&sandbox, "bo", &id)?;
    assert_eq!(state(&sandbox, &id)?, "active bo");
    // what was given to the owner is closed later with his phrase
    let last = open(&sandbox, "bo", "Stain the shed")?;
    said(&sandbox, "ana", 0, &give(&last, "owner", Some("Ask him")))?;
    let close = [
        "close",
        &last,
        "--done",
        "--reason",
        "He answered",
        "--ok",
        "Dark brown",
    ];
    said(&sandbox, "bo", 0, &close)?;
    let decisions =
        format!("SELECT count(*) FROM memory WHERE task = '{last}' AND kind = 'decision'");
    assert_eq!(count(&sandbox, &decisions)?, 2);
    Ok(())
}

// a worker as receiver, a name that is not an agent and a worker who asks are refused; the owner passes his own task
// without a phrase, and no decision is kept.
#[test]
fn only_an_agent_receives_the_task_and_the_owner_passes_it_alone() -> TestResult {
    let (sandbox, _app) = ready()?;
    let other = owner_open(&sandbox, "ana", "Choose the grout")?;
    refuse(
        &sandbox,
        "bo",
        1,
        &give(&other, "wil", Some("To Wil")),
        &["worker"],
    )?;
    refuse(
        &sandbox,
        "bo",
        1,
        &give(&other, "nobody", Some("Away")),
        &["nobody", "agent"],
    )?;
    refuse(
        &sandbox,
        "wil",
        1,
        &give(&other, "ana", Some("Worker")),
        &["kioku jot"],
    )?;
    let passed = said(&sandbox, "pat", 0, &give(&other, "ana", None))?;
    let line = format!("handed {other} | from pat to ana | parked");
    assert_eq!(passed.stdout.lines().next().unwrap_or_default(), line);
    assert_eq!(state(&sandbox, &other)?, "parked ana");
    let mark = format!("SELECT for_owner FROM task WHERE id = '{other}'");
    assert_eq!(count(&sandbox, &mark)?, 0);
    let kept = format!("SELECT count(*) FROM memory WHERE task = '{other}'");
    assert_eq!(count(&sandbox, &kept)?, 0);
    Ok(())
}
