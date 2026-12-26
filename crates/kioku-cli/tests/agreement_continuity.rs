//! An agreement lives in its task and not in the session that said it: another session of the agent reads it when it takes
//! the task and in its ladder, changes it in place, and stops seeing it when the task is closed.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use sessions::said_in;
use std::error::Error;
use tasks::{count, open, open_child, ready, text};

fn ana(sandbox: &Sandbox, session: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
    Ok(said_in(sandbox, "ana", session, 0, args)?.stdout)
}

fn agree(
    sandbox: &Sandbox,
    session: &str,
    key: &str,
    says: &str,
) -> Result<String, Box<dyn Error>> {
    ana(sandbox, session, &["session", "agree", key, says])
}

/// The lines under the heading `agreements:`, up to the next heading.
fn agreements(said: &str) -> Vec<&str> {
    said.lines()
        .skip_while(|line| !line.starts_with("agreements"))
        .skip(1)
        .take_while(|line| line.starts_with(['#', '>', ' ']))
        .collect()
}

fn lessons(sandbox: &Sandbox, task: &str, how_many: usize) -> TestResult {
    for n in 0..how_many {
        let out: Out = sandbox
            .kioku(&["save", "--task", task, "--kind", "lesson", "--"])
            .arg_os(format!("w{n}a w{n}b").into())
            .arg_os(format!("w{n}c w{n}d").into())
            .agent("ana")
            .past_the_door()?;
        assert_eq!(out.code, 0, "{out:?}");
    }
    Ok(())
}

fn current(sandbox: &Sandbox) -> Result<i64, Box<dyn Error>> {
    count(
        sandbox,
        "SELECT count(*) FROM memory WHERE state = 'current' AND title LIKE '%agreement: %'",
    )
}

// the whole life of an agreement: said in a session, read by the next one behind many other memories, changed there with
// no second copy, and put away with its task.
#[test]
fn an_agreement_passes_from_a_session_to_the_next_until_the_task_is_closed() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open(&sandbox, "ana", "Mend the gate")?;
    ana(&sandbox, "s1", &["take", &gate])?;
    agree(&sandbox, "s1", "k1", "Answer in short lines")?;
    lessons(&sandbox, &gate, 7)?;

    let took = ana(&sandbox, "s2", &["take", &gate, "--relay"])?;
    assert_eq!(took.matches("Answer in short lines").count(), 1, "{took}");
    assert!(
        agreements(&took)
            .join("\n")
            .contains("Answer in short lines"),
        "{took}"
    );
    assert!(took.contains("2 more; see them with"), "{took}");
    let again = ana(&sandbox, "s2", &["take", &gate])?;
    assert!(again.starts_with("you already hold"), "{again}");
    assert!(
        agreements(&again)
            .join("\n")
            .contains("Answer in short lines"),
        "{again}"
    );
    let ladder = ana(&sandbox, "s2", &["ladder"])?;
    let lines = agreements(&ladder);
    assert_eq!(lines.len(), 1, "{ladder}");
    assert!(
        lines[0].ends_with(&format!(" | {gate} | k1: Answer in short lines")),
        "{ladder}"
    );
    assert!(
        ladder.contains("other memories in this line: 7 | "),
        "{ladder}"
    );

    let changed = agree(&sandbox, "s2", "k1", "Answer in long lines")?;
    assert!(changed.contains(" | supersedes #1"), "{changed}");
    assert_eq!(current(&sandbox)?, 1);
    let ladder = ana(&sandbox, "s2", &["ladder"])?;
    assert!(ladder.contains("k1: Answer in long lines"), "{ladder}");
    assert!(!ladder.contains("short lines"), "{ladder}");

    ana(
        &sandbox,
        "s2",
        &["close", &gate, "--abandoned", "--reason", "It was sold"],
    )?;
    assert_eq!(current(&sandbox)?, 0);
    let found = ana(&sandbox, "s2", &["search", "long", "lines"])?;
    assert!(!found.contains("Answer in long lines"), "{found}");
    assert!(!found.contains("Session agreement"), "{found}");
    let ladder = ana(&sandbox, "s2", &["ladder", &gate])?;
    assert!(!ladder.contains("agreements:"), "{ladder}");
    Ok(())
}

// what was kept did not die: neither the session whose agreement another one changed, nor the one that closed the task,
// is told at its end that the agreement dies; one that never reached a task is.
#[test]
fn the_end_of_a_session_tells_only_the_agreements_that_reached_no_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open(&sandbox, "ana", "Mend the gate")?;
    ana(&sandbox, "s1", &["take", &gate])?;
    agree(&sandbox, "s1", "k1", "Answer in short lines")?;
    ana(&sandbox, "s2", &["take", &gate, "--relay"])?;
    agree(&sandbox, "s2", "k1", "Answer in long lines")?;
    ana(
        &sandbox,
        "s2",
        &["close", &gate, "--abandoned", "--reason", "It was sold"],
    )?;
    for session in ["s1", "s2"] {
        let closed = ana(&sandbox, session, &["session", "close"])?;
        assert!(
            !closed.contains("dies with the session"),
            "{session}: {closed}"
        );
    }
    // the same words in a session with no task are not the ones that an old task kept.
    agree(&sandbox, "s3", "k1", "Answer in long lines")?;
    let closed = ana(&sandbox, "s3", &["session", "close"])?;
    assert!(
        closed.contains("agreement k1 dies with the session"),
        "{closed}"
    );
    Ok(())
}

// the titles that named the session are the same agreement: a new text replaces every one of them, and a key that only
// begins the same is another agreement.
#[test]
fn an_agreement_with_an_old_title_is_the_same_one() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open(&sandbox, "ana", "Mend the gate")?;
    ana(&sandbox, "s9", &["take", &gate])?;
    let raw = sandbox.raw()?;
    for title in [
        "Session agreement: k1 (abcdefgh)",
        "Session agreement: k1 (ijklmnop)",
        "Acuerdo de sesi\u{f3}n: k1",
        "Session agreement: k1-more (abcdefgh)",
        "Session agreement: k1b",
    ] {
        raw.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('home', 'task', ?1, 'Same words', 'ana', ?2)",
            [title, gate.as_str()],
        )?;
    }
    let took = ana(&sandbox, "s9", &["take", &gate])?;
    assert_eq!(took.matches("> Same words").count(), 5, "{took}");
    let changed = agree(&sandbox, "s9", "k1", "Same words")?;
    assert!(changed.contains(" | supersedes #1, #2, #3"), "{changed}");
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(title, ';') FROM (SELECT title FROM memory WHERE state = 'current' ORDER BY id)"
        )?,
        "Session agreement: k1-more (abcdefgh);Session agreement: k1b;Session agreement: k1"
    );
    let same = agree(&sandbox, "s9", "k1", "Same words")?;
    assert!(same.contains(" | unchanged"), "{same}");
    Ok(())
}

// the ladder brings the agreements of the rung first and then the ones of the live tasks above it, ten at most.
#[test]
fn the_ladder_brings_the_agreements_of_the_rung_and_of_what_is_above() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Build the shed")?;
    let step = open_child(&sandbox, "ana", &work, "Pour the base")?;
    let side = open_child(&sandbox, "ana", &work, "Fit the door")?;
    let raw = sandbox.raw()?;
    let put = |task: &str, key: &str| -> TestResult {
        raw.execute(
            "INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('home', 'task', 'Session agreement: ' || ?1, 'Says ' || ?1, 'ana', ?2)",
            [key, task],
        )?;
        Ok(())
    };
    put(&step, "low")?;
    put(&work, "high")?;
    put(&side, "beside")?;
    let ladder = ana(&sandbox, "s1", &["ladder", &step])?;
    let ends: Vec<_> = agreements(&ladder)
        .iter()
        .filter_map(|line| line.split_once(" | "))
        .map(|(_, rest)| rest.to_owned())
        .collect();
    assert_eq!(
        ends,
        [
            format!("{step} | low: Says low"),
            format!("{work} | high: Says high")
        ],
        "{ladder}"
    );
    for n in 0..11 {
        put(&step, &format!("more{n}"))?;
    }
    let ladder = ana(&sandbox, "s1", &["ladder", &step])?;
    assert!(
        ladder.contains(&format!("  3 more agreements: kioku show {step}\n")),
        "{ladder}"
    );
    assert_eq!(ladder.matches(": Says ").count(), 10, "{ladder}");
    Ok(())
}
