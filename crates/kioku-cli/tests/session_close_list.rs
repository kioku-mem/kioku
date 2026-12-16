//! `kioku session close` answers what the session leaves open before it archives: each pending line, and the task the
//! session holds with nothing written on it since the session began, each with the command that settles it; the
//! agreements that die with the session are told without stopping it. The hook at the end of a session archives
//! anyway, by a path that no command of an agent reaches.

#[path = "support/compact.rs"]
mod compacts;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use compacts::{END, end_input, hook, said, work_on};
use harness::{Out, Sandbox, TestResult};
use sessions::folder;
use std::error::Error;
use std::path::Path;
use tasks::ready;

const ARCHIVED: &str = "session archived | it comes back if the session is resumed\n";

/// Runs a command as `bo` in `session` and checks that it worked.
fn fine(sandbox: &Sandbox, app: &Path, session: &str, args: &[&str]) -> Result<(), Box<dyn Error>> {
    let out = said(sandbox, "bo", session, app, args)?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(())
}

/// Closes `session` as `bo`, checks the status, and gives what it printed.
fn close(
    sandbox: &Sandbox,
    app: &Path,
    session: &str,
    code: i32,
) -> Result<String, Box<dyn Error>> {
    let out: Out = said(sandbox, "bo", session, app, &["session", "close"])?;
    assert_eq!(out.code, code, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    Ok(out.stdout)
}

fn holds(text: &str, pieces: &[&str]) {
    for piece in pieces {
        assert!(text.contains(piece), "{piece}: {text}");
    }
}

fn live(sandbox: &Sandbox, session: &str) -> bool {
    folder(sandbox).join(format!("{session}.json")).exists()
}

/// A pending line stops the close, with the commands that settle it, and the agreement that dies is told.
fn a_pending_line_stops(sandbox: &Sandbox, app: &Path) -> TestResult {
    fine(
        sandbox,
        app,
        "s1",
        &["session", "agree", "tone", "answer in one line"],
    )?;
    let pending = [
        "session",
        "pending",
        "check-tests",
        "Run the slow tests again",
    ];
    fine(sandbox, app, "s1", &pending)?;
    let text = close(sandbox, app, "s1", 4)?;
    assert!(
        text.starts_with("session s1 | not archived: 1 thing is open\n"),
        "{text}"
    );
    holds(
        &text,
        &[
            "1. pending check-tests: Run the slow tests again\n",
            "kioku open --why 'left to check at the end of a session' -- 'Run the slow tests again'",
            "kioku session drop check-tests",
            "- agreement tone dies with the session: answer in one line\n",
        ],
    );
    assert!(
        text.ends_with("then run kioku session close again\n"),
        "{text}"
    );
    assert!(live(sandbox, "s1"));
    Ok(())
}

/// A task taken over from another session, with only a note of that session, stops the close; a note of this one
/// settles it, and the agreement that dies is still told.
fn a_task_with_nothing_written_stops(sandbox: &Sandbox, app: &Path, gate: &str) -> TestResult {
    fine(sandbox, app, "s1", &["session", "drop", "check-tests"])?;
    fine(sandbox, app, "s1", &["take", gate, "--relay"])?;
    let text = close(sandbox, app, "s1", 4)?;
    holds(
        &text,
        &[
            &format!("1. task {gate} | Mend the gate | taken by this session"),
            &format!("kioku note {gate} '<where it stands>'"),
            &format!("kioku park {gate} --note '<where it stands>'"),
        ],
    );
    fine(
        sandbox,
        app,
        "s1",
        &["note", gate, "The hinge is in, the paint is not."],
    )?;
    let text = close(sandbox, app, "s1", 0)?;
    holds(&text, &["- agreement tone dies with the session"]);
    assert!(text.ends_with(ARCHIVED), "{text}");
    assert!(!live(sandbox, "s1"));
    Ok(())
}

/// An agreement kept in the task is not told and is not a write on the task; a memory of the task settles it; a task
/// closed by the session is not open.
fn a_memory_settles_the_task(sandbox: &Sandbox, app: &Path) -> TestResult {
    let fence = work_on(sandbox, "bo", "s2", app, "Paint the fence")?;
    fine(
        sandbox,
        app,
        "s2",
        &["session", "agree", "tone", "answer in one line"],
    )?;
    close(sandbox, app, "s2", 4)?;
    let save = [
        "save",
        "--task",
        &fence,
        "--kind",
        "lesson",
        "--",
        "Fence paint",
        "The fence takes two coats of paint.",
    ];
    fine(sandbox, app, "s2", &save)?;
    assert_eq!(close(sandbox, app, "s2", 0)?, ARCHIVED);
    let shed = work_on(sandbox, "bo", "s3", app, "Sweep the shed")?;
    let gave_up = [
        "close",
        &shed,
        "--abandoned",
        "--reason",
        "The shed was sold.",
    ];
    fine(sandbox, app, "s3", &gave_up)?;
    assert_eq!(close(sandbox, app, "s3", 0)?, ARCHIVED);
    Ok(())
}

// a pending line and a task taken with nothing written on it stop the close with 4 and the command of each; a note of
// another session does not count, a note or a memory of this one does; an agreement that dies with the session is told
// and does not stop it; with nothing open the close archives as always.
#[test]
fn the_close_lists_what_is_open_and_archives_only_when_nothing_is() -> TestResult {
    let (sandbox, app) = ready()?;
    let gate = work_on(&sandbox, "bo", "s0", &app, "Mend the gate")?;
    fine(
        &sandbox,
        &app,
        "s0",
        &["note", &gate, "Half done in the first run."],
    )?;
    a_pending_line_stops(&sandbox, &app)?;
    a_task_with_nothing_written_stops(&sandbox, &app, &gate)?;
    a_memory_settles_the_task(&sandbox, &app)
}

// the hook at the end of a session archives the notes even when the close of an agent would stop, and the command
// of an agent has no way to skip the list.
#[test]
fn the_end_of_a_session_archives_without_the_list() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    fine(
        &sandbox,
        &app,
        "s1",
        &[
            "session",
            "pending",
            "check-tests",
            "Run the slow tests again",
        ],
    )?;
    for words in [
        &["session", "close", "--force"][..],
        &["session", "close", "now"],
    ] {
        assert_eq!(
            said(&sandbox, "bo", "s1", &app, words)?.code,
            2,
            "{words:?}"
        );
    }
    close(&sandbox, &app, "s1", 4)?;
    let input = end_input(&app, "s1", "other");
    let out = hook(
        &sandbox,
        &END,
        Some("bo"),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    assert_eq!(out.stdout, "{}\n", "{out:?}");
    assert!(!live(&sandbox, "s1"));
    assert!(folder(&sandbox).join("archive").join("s1.json").exists());
    Ok(())
}

// the page of sessions says where the session comes from, the list of the close with its last line, the end that
// archives anyway and the refusal of a note that does not fit with its command.
#[test]
fn the_page_says_how_the_session_is_found_and_closed() {
    let readme = include_str!("../../../docs/concepts/sessions.md");
    for text in [
        "CLAUDE_CODE_SESSION_ID",
        "<house>/.kioku/session/process/<pid>",
        "then run kioku session close again",
        "session <session> | not archived: <n> things are open",
        "dies with the session",
        "archives the notes by itself",
        "cut at its last whole word that fits",
    ] {
        assert!(readme.contains(text), "{text}");
    }
}
