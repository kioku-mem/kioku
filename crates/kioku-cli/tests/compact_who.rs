//! What each caller gets after a compact: an agent its ladder and its notes with the header of the owner; a worker its
//! notes with the header of whoever gave it the job and no ladder, and nothing when its notes are empty; a caller whose
//! kind cannot be read, or who is not an agent of the house, is taken for an agent and the missing ladder is said.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/compact.rs"]
mod compacts;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::trace;
use compacts::{
    COMPACT, FIRST, HEADER_AGENT, HEADER_WORKER, NO_LADDER, agree, compact_input, expected, hook,
    outside_the_database, reply, said, work_on,
};
use harness::TestResult;
use std::os::unix::ffi::OsStringExt;
use tasks::ready;

/// An agent by name or by bytes, and a word of the cause that the person has to read.
type Case = (Option<&'static str>, Option<Vec<u8>>, &'static str);

// an agent, one with the personal drawer and a worker: each gets what its own commands say.
#[test]
fn each_caller_gets_its_own() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "sb", &app, "Tighten the latch bolt")?;
    agree(&sandbox, "bo", "sb", "style", "short answers please")?;
    work_on(&sandbox, "kai", "sk", &app, "Scrape the old paint")?;
    agree(&sandbox, "kai", "sk", "recheck", "look at the weather")?;
    agree(&sandbox, "wil", "sw", "focus", "read only the reports")?;
    let pending = said(
        &sandbox,
        "wil",
        "sw",
        &app,
        &[
            "session",
            "pending",
            "ask",
            "tell the lead what was found",
            "--from",
            "bo",
        ],
    )?;
    assert_eq!(pending.code, 0, "{pending:?}");
    let before = (trace(&sandbox)?, outside_the_database(&sandbox)?);
    for (agent, session, worker) in [
        ("bo", "sb", false),
        ("kai", "sk", false),
        ("wil", "sw", true),
    ] {
        let want = expected(&sandbox, agent, session, &app, worker)?.ok_or("something to give")?;
        let input = compact_input(&app, session, "compact");
        let out = hook(
            &sandbox,
            &COMPACT,
            Some(agent),
            None,
            &sandbox.house(),
            input.as_bytes(),
        )?;
        let answer = reply(&out)?;
        assert_eq!(answer.context.as_deref(), Some(want.as_str()), "{agent}");
        assert!(answer.message.is_none(), "{agent}");
        let text = answer.context.ok_or("a context")?;
        if worker {
            assert!(
                text.contains(HEADER_WORKER) && !text.contains("owner"),
                "{text}"
            );
            assert!(
                text.starts_with(&format!("{FIRST}\n{HEADER_WORKER}\nsession ")),
                "{text}"
            );
            assert!(!text.contains("ladder"), "{text}");
            assert!(
                text.contains("- focus (agreement): read only the reports"),
                "{text}"
            );
        } else {
            assert!(
                text.contains(HEADER_AGENT) && !text.contains("whoever gave you"),
                "{text}"
            );
            assert!(text.contains("\nladder "), "{text}");
        }
    }
    assert_eq!((trace(&sandbox)?, outside_the_database(&sandbox)?), before);
    Ok(())
}

// a worker with empty notes gets nothing at all; one with notes of another session does not get those.
#[test]
fn a_worker_with_empty_notes_gets_nothing() -> TestResult {
    let (sandbox, app) = ready()?;
    agree(&sandbox, "wil", "sw", "focus", "read only the reports")?;
    for session in ["sw-empty", "s-nobody"] {
        let input = compact_input(&app, session, "compact");
        let out = hook(
            &sandbox,
            &COMPACT,
            Some("wil"),
            None,
            &sandbox.house(),
            input.as_bytes(),
        )?;
        let answer = reply(&out)?;
        assert!(answer.is_empty(), "{session}: {out:?}");
    }
    assert!(expected(&sandbox, "wil", "sw-empty", &app, true)?.is_none());
    Ok(())
}

// with no agent, with one the house does not have or with one that is not UTF-8, the ladder does not come, the model
// reads a fixed line without the cause, the notes come, and the person reads the cause.
#[test]
fn a_ladder_that_cannot_be_asked_for_is_said_and_the_notes_come() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    let notes = said(&sandbox, "bo", "s1", &app, &["session", "show"])?;
    let want = format!(
        "{FIRST}\n{NO_LADDER}\n\n{HEADER_AGENT}\n{}",
        notes.stdout.trim_end_matches('\n')
    );
    let input = compact_input(&app, "s1", "compact");
    let cases: [Case; 3] = [
        (None, None, "KIOKU_AGENT"),
        (Some("zq9"), None, "not registered"),
        (None, Some(vec![0xff]), "UTF-8"),
    ];
    for (agent, raw, cause) in cases {
        let mut run = sandbox
            .kioku(&COMPACT)
            .session("zzz")
            .dir(&sandbox.house())
            .stdin(input.as_bytes());
        if let Some(name) = agent {
            run = run.agent(name);
        }
        if let Some(bytes) = raw {
            run = run.agent_os(std::ffi::OsString::from_vec(bytes));
        }
        let out = run.run()?;
        let answer = reply(&out)?;
        assert_eq!(answer.context.as_deref(), Some(want.as_str()), "{cause}");
        let message = answer.message.ok_or("a message for the person")?;
        assert!(
            message.starts_with("Kioku: the ladder did not arrive after the compact: "),
            "{message}"
        );
        assert!(message.contains(cause), "{message}");
        assert!(
            !want.contains(cause) && !want.contains("is not set"),
            "{want}"
        );
    }
    Ok(())
}

// the kind of whoever calls is read from the house: with the base broken it cannot be read, and a worker is taken for
// an agent, so the model reads the missing ladder and the header of the owner, and the person only the ladder.
#[test]
fn a_worker_whose_kind_cannot_be_read_is_taken_for_an_agent() -> TestResult {
    let (sandbox, app) = ready()?;
    agree(&sandbox, "wil", "sw", "focus", "read only the reports")?;
    let notes = said(&sandbox, "wil", "sw", &app, &["session", "show"])?;
    let ladder = said(&sandbox, "wil", "sw", &app, &["ladder"])?;
    assert_eq!(ladder.code, 0, "{ladder:?}");
    std::fs::write(
        sandbox.database(),
        "this is not a database, only text long enough to look like a file",
    )?;
    for extra in ["kioku.db-wal", "kioku.db-shm"] {
        std::fs::remove_file(sandbox.database().with_file_name(extra)).ok();
    }
    let broken = said(&sandbox, "wil", "sw", &app, &["ladder"])?;
    assert_ne!(broken.code, 0, "{broken:?}");
    let first = broken
        .stdout
        .lines()
        .chain(broken.stderr.lines())
        .next()
        .ok_or("a line")?
        .to_owned();
    let input = compact_input(&app, "sw", "compact");
    let out = hook(
        &sandbox,
        &COMPACT,
        Some("wil"),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    let answer = reply(&out)?;
    let want = format!(
        "{FIRST}\n{NO_LADDER}\n\n{HEADER_AGENT}\n{}",
        notes.stdout.trim_end_matches('\n')
    );
    assert_eq!(answer.context.as_deref(), Some(want.as_str()));
    assert!(!want.contains(HEADER_WORKER));
    assert_eq!(
        answer.message,
        Some(format!(
            "Kioku: the ladder did not arrive after the compact: {first}"
        ))
    );
    Ok(())
}
