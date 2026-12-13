//! A session is tied to the task it took. Another live session of the same agent cannot take the task without
//! `--relay`, nor park the work of the first one; a session that has not been written for a day, or was closed, is
//! dead and gives its tasks up. Taking again from the same session says so and writes nothing. Passing a task to
//! another session leaves exactly one event. The database keeps one active task for each agent, drawer and session.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use sessions::{age, folder, go, said_in};
use tasks::{count, open, ready, said, state, text, wording};

fn events(sandbox: &harness::Sandbox, task: &str) -> Result<i64, Box<dyn std::error::Error>> {
    count(
        sandbox,
        &format!("SELECT count(*) FROM event WHERE task = '{task}'"),
    )
}

// the same session taking its own task again, after a compact, does not clash with itself and writes nothing.
#[test]
fn taking_your_own_task_again_from_the_same_session_writes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    let steps = count(&sandbox, "SELECT count(*) FROM task_step")?;
    let before = events(&sandbox, &a)?;
    let again = said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    assert!(
        again.stdout.starts_with(&format!("you already hold {a}")),
        "{again:?}"
    );
    assert_eq!(events(&sandbox, &a)?, before);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM task_step")?, steps);
    Ok(())
}

// another live session is stopped with its way forward and nothing is written; with --relay it takes the task, says
// so, and the history tells it in exactly one event.
#[test]
fn another_live_session_needs_relay_and_the_relay_is_one_event() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    let before = events(&sandbox, &a)?;
    let snapshot = wording(&sandbox)?;
    let stopped = go(&sandbox, Some("ana"), Some("s2"), &["take", &a])?;
    assert_eq!(stopped.code, 1, "{stopped:?}");
    assert!(stopped.stderr.contains("another session"), "{stopped:?}");
    assert!(
        stopped.stderr.contains(&format!("kioku take {a} --relay")),
        "{stopped:?}"
    );
    assert_eq!(events(&sandbox, &a)?, before);
    assert_eq!(wording(&sandbox)?, snapshot);
    let relayed = said_in(&sandbox, "ana", "s2", 0, &["take", &a, "--relay"])?;
    assert!(
        relayed
            .stdout
            .starts_with(&format!("relayed {a}: Mend the gate")),
        "{relayed:?}"
    );
    assert_eq!(events(&sandbox, &a)?, before + 1);
    assert_eq!(state(&sandbox, &a)?, "active ana");
    let history = said(&sandbox, "ana", 0, &["history", &a])?;
    let last = history.stdout.lines().last().unwrap_or_default();
    assert!(last.contains("| taken | relayed"), "{history:?}");
    let back = said_in(&sandbox, "ana", "s1", 1, &["take", &a])?;
    assert!(back.stderr.contains("another session"), "{back:?}");
    Ok(())
}

// a session does not park the work of another live session of the same agent, in the same drawer; a session of no one
// does the same as before and parks everything.
#[test]
fn two_live_sessions_do_not_park_each_others_work() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, c) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
        open(&sandbox, "ana", "Dig the well")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    let second = said_in(&sandbox, "ana", "s2", 0, &["take", &b])?;
    assert!(!second.stdout.contains("parked"), "{second:?}");
    assert_eq!(state(&sandbox, &a)?, "active ana");
    assert_eq!(state(&sandbox, &b)?, "active ana");
    let third = said_in(&sandbox, "ana", "s2", 0, &["take", &c])?;
    assert!(
        third.stdout.contains(&format!("parked {b}: took {c}")),
        "{third:?}"
    );
    assert_eq!(state(&sandbox, &a)?, "active ana");
    assert_eq!(state(&sandbox, &b)?, "parked ana");
    let plain = go(&sandbox, Some("ana"), None, &["take", &b])?;
    assert_eq!(plain.code, 0, "{plain:?}");
    assert!(
        plain.stdout.contains(&format!("parked {a}: took {b}")),
        "{plain:?}"
    );
    assert!(
        plain.stdout.contains(&format!("parked {c}: took {b}")),
        "{plain:?}"
    );
    Ok(())
}

// a session written less than a day ago is alive and one written more than a day ago is dead, and reading its notes
// does not wake it; what a dead session held is parked by a new session and taken without --relay, with one event.
#[test]
fn a_session_quiet_for_more_than_a_day_is_dead() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, c, d) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
        open(&sandbox, "ana", "Dig the well")?,
        open(&sandbox, "ana", "Bake the bread")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    said_in(&sandbox, "ana", "s2", 0, &["take", &b])?;
    age(&folder(&sandbox).join("s1.json"), 23)?;
    let live = said_in(&sandbox, "ana", "s3", 0, &["take", &c])?;
    assert!(!live.stdout.contains("parked"), "{live:?}");
    age(&folder(&sandbox).join("s1.json"), 25)?;
    said_in(&sandbox, "ana", "s1", 0, &["session", "show"])?;
    let aged = std::fs::metadata(folder(&sandbox).join("s1.json"))?
        .modified()?
        .elapsed()?;
    assert!(
        aged.as_secs() > 24 * 3600,
        "reading renewed the time: {aged:?}"
    );
    let new = said_in(&sandbox, "ana", "s4", 0, &["take", &d])?;
    assert!(
        new.stdout.contains(&format!("parked {a}: took {d}")),
        "{new:?}"
    );
    assert!(
        !new.stdout.contains(&format!("parked {b}"))
            && !new.stdout.contains(&format!("parked {c}")),
        "{new:?}"
    );
    assert_eq!(state(&sandbox, &a)?, "parked ana");
    assert_eq!(state(&sandbox, &b)?, "active ana");
    age(&folder(&sandbox).join("s3.json"), 25)?;
    let before = events(&sandbox, &c)?;
    let taken = said_in(&sandbox, "ana", "s6", 0, &["take", &c])?;
    assert!(taken.stdout.starts_with(&format!("taken {c}")), "{taken:?}");
    assert!(!taken.stdout.contains("parked"), "{taken:?}");
    assert_eq!(events(&sandbox, &c)?, before + 1);
    let back = said_in(&sandbox, "ana", "s3", 1, &["take", &c])?;
    assert!(back.stderr.contains("another session"), "{back:?}");
    Ok(())
}

// a session that was closed is dead: its task is taken without --relay and its work is parked by a new session.
#[test]
fn a_closed_session_is_dead() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    said_in(&sandbox, "ana", "s1", 0, &["note", &a, "The hinge is in."])?;
    said_in(&sandbox, "ana", "s1", 0, &["session", "close"])?;
    let new = said_in(&sandbox, "ana", "s2", 0, &["take", &b])?;
    assert!(
        new.stdout.contains(&format!("parked {a}: took {b}")),
        "{new:?}"
    );
    said_in(
        &sandbox,
        "ana",
        "s2",
        0,
        &["note", &b, "The first coat is on."],
    )?;
    said_in(&sandbox, "ana", "s2", 0, &["session", "close"])?;
    let taken = said_in(&sandbox, "ana", "s5", 0, &["take", &b])?;
    assert!(taken.stdout.starts_with(&format!("taken {b}")), "{taken:?}");
    let steps = count(
        &sandbox,
        &format!("SELECT count(*) FROM task_step WHERE task = '{b}' AND action = 'take'"),
    )?;
    assert_eq!(steps, 2);
    Ok(())
}

// taking a task that was taken without a session, or relaying one nobody holds, is an ordinary take; the task of
// another agent is refused as before and says who holds it.
#[test]
fn taking_what_has_no_session_and_what_is_another_agents_goes_as_before() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
    );
    go(&sandbox, Some("ana"), None, &["take", &a])?;
    let taken = said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    assert!(taken.stdout.starts_with(&format!("taken {a}")), "{taken:?}");
    let relay = said_in(&sandbox, "ana", "s2", 0, &["take", &b, "--relay"])?;
    assert!(relay.stdout.starts_with(&format!("taken {b}")), "{relay:?}");
    let other = said_in(&sandbox, "bo", "s9", 1, &["take", &a])?;
    assert!(other.stderr.contains("ana"), "{other:?}");
    let alone = go(&sandbox, Some("ana"), None, &["take", &a])?;
    assert!(
        alone.stdout.starts_with(&format!("you already hold {a}")),
        "{alone:?}"
    );
    Ok(())
}

// the database defends one active task for each agent, drawer and session, whoever writes in it; a step with no session
// counts as one more session, and a session that is not a name is refused.
#[test]
fn the_database_keeps_one_active_task_for_each_session() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    let raw = sandbox.raw()?;
    let attempt = |task: &str, session: &str| {
        raw.execute(
            "INSERT INTO task_step (task, agent, action, session) VALUES (?1, 'ana', 'take', ?2)",
            (task, session),
        )
    };
    let same = attempt(&b, "s1").err().map_or_default(|e| e.to_string());
    assert!(same.contains("already holds an active task"), "{same}");
    assert!(attempt(&b, "a/b").is_err());
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT state FROM task WHERE id = '{b}'")
        )?,
        "open"
    );
    assert!(attempt(&b, "s2").is_ok());
    assert_eq!(state(&sandbox, &b)?, "active ana");
    Ok(())
}
