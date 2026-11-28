//! `kioku brief`: the first line is the health line of `kioku health`, which says who to tell when it fails; a worker
//! reads without writing or waiting for the turn; a house that does not answer gives the status of `kioku health`.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{assert_fits, brief, brief_in, lines, trace};
use harness::TestResult;
use std::time::{Duration, Instant};
use tasks::{open, ready, run};

// the first line is what `kioku health` says, with the same words.
#[test]
fn the_first_line_is_the_one_of_health() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "ana", "Keep this one")?;
    sandbox.save("ana", "lesson", "A lesson", "its body")?;
    let health = run(&sandbox, "ana", &["health"])?;
    assert_eq!(health.code, 0, "{health:?}");
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        lines(&out).first(),
        health.stdout.lines().collect::<Vec<_>>().first()
    );
    Ok(())
}

// a worker gets the read-only health line, writes nothing and does not wait for another writer.
#[test]
fn a_worker_reads_without_writing_or_waiting() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "ana", "Keep this one")?;
    let before = trace(&sandbox)?;
    let plain = brief(&sandbox, "wil", &[])?;
    assert!(
        lines(&plain)
            .first()
            .is_some_and(|line| line.starts_with("kioku ok | read only | memories 0")),
        "{plain:?}"
    );
    assert_eq!(trace(&sandbox)?, before);
    let holder = sandbox.raw()?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    let started = Instant::now();
    let held = brief(&sandbox, "wil", &[])?;
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "the worker waited for the turn"
    );
    assert!(held.stdout.contains("Keep this one"), "{held:?}");
    holder.execute_batch("ROLLBACK")?;
    assert_eq!(trace(&sandbox)?, before);
    Ok(())
}

// with the turn held by another writer the health fails and says whom to tell, and the brief comes out all the same,
// with the work that the database could still read.
#[test]
fn a_failing_health_says_whom_to_tell_and_the_brief_goes_on() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "ana", "Keep this one")?;
    let holder = sandbox.raw()?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    let out = brief(&sandbox, "ana", &[])?;
    holder.execute_batch("ROLLBACK")?;
    let first = lines(&out).first().copied().unwrap_or_default();
    assert!(first.starts_with("kioku fails | write | "), "{out:?}");
    assert!(first.ends_with(" | tell pat"), "{out:?}");
    assert!(out.stdout.contains("Keep this one"), "{out:?}");
    assert!(out.stdout.contains("kioku search"), "{out:?}");
    assert_fits(&out, 27);
    Ok(())
}

// a house that is not there gives the status and the message of `kioku health`, and nothing more.
#[test]
fn a_house_that_does_not_answer_gives_the_status_of_health() -> TestResult {
    let (sandbox, _) = ready()?;
    let missing = sandbox.root().join("nothing").display().to_string();
    let health = sandbox
        .kioku(&["health"])
        .agent("ana")
        .home_var(&missing)
        .run()?;
    assert_eq!(health.code, 3, "{health:?}");
    let out = sandbox
        .kioku(&["brief"])
        .agent("ana")
        .home_var(&missing)
        .run()?;
    assert_eq!(out.code, 3, "{out:?}");
    assert_eq!(out.stdout, health.stdout);
    assert!(out.stdout.starts_with("kioku unreachable"), "{out:?}");
    let outside = brief_in(&sandbox, "ana", &sandbox.outside(), &[])?;
    assert_eq!(outside.code, 0, "{outside:?}");
    Ok(())
}
