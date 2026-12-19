//! The deadline of the hook: everything it does, reading the input included, fits in the seconds of
//! `KIOKU_HOOK_DEADLINE` (whole numbers from 1 to 600, written with digits only) or, when that is not good, in the
//! seconds of its moment. An opening that does not arrive in time is cut, said, and leaves nothing written or broken.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::trace;
use harness::{Out, Sandbox, TestResult};
use hooks::{NO_ANSWER, START, brief_of, reply, start_input};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tasks::{open, ready};

/// Runs the hook with `KIOKU_HOOK_DEADLINE=value` and `input`, and says how long it took.
fn timed(
    sandbox: &Sandbox,
    value: &str,
    input: &[u8],
) -> Result<(Out, Duration), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let out = sandbox
        .kioku(&START)
        .agent("bo")
        .env("KIOKU_HOOK_DEADLINE", value)
        .stdin(input)
        .run()?;
    Ok((out, started.elapsed()))
}

fn too_late(out: &Out, seconds: u64) -> TestResult {
    let answer = reply(out)?;
    assert_eq!(answer.context, NO_ANSWER);
    assert_eq!(
        answer.message,
        Some(format!(
            "Kioku does not answer: the opening did not arrive in {seconds} s, so this session goes without memory"
        ))
    );
    Ok(())
}

// another writer holds the base and the opening waits for its turn: the hook cuts it at the deadline, says so, and the
// base is neither written nor broken.
#[test]
fn an_opening_that_does_not_arrive_is_cut_at_the_deadline() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "bo", "Keep this one")?;
    let before = trace(&sandbox)?;
    let writer = sandbox.raw()?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    let (out, took) = timed(&sandbox, "2", start_input(&sandbox.house()).as_bytes())?;
    writer.execute_batch("ROLLBACK")?;
    too_late(&out, 2)?;
    assert!(took >= Duration::from_millis(1500), "{took:?}");
    assert!(took < Duration::from_secs(7), "{took:?}");
    let check: String = sandbox
        .raw()?
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    assert_eq!(trace(&sandbox)?, before);
    let (out, took) = timed(&sandbox, "2", start_input(&sandbox.house()).as_bytes())?;
    let (_, expected) = brief_of(&sandbox, "bo", &sandbox.house())?;
    assert_eq!(reply(&out)?.context, expected);
    assert!(took < Duration::from_secs(8), "{took:?}");
    Ok(())
}

// an input that does not finish arriving spends the same deadline.
#[test]
fn an_input_that_never_ends_spends_the_deadline() -> TestResult {
    let (sandbox, _) = ready()?;
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_kioku"));
    harness::emptied(&mut cmd);
    let mut child = cmd
        .args(START)
        .env(kioku_core::platform::USER_HOME_VAR, sandbox.user_home())
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", "bo")
        .env("KIOKU_HOOK_DEADLINE", "2")
        .current_dir(sandbox.house())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut held = child.stdin.take().ok_or("the pipe")?;
    held.write_all(b"{\"cwd\":")?;
    let started = Instant::now();
    let done = child.wait_with_output()?;
    let took = started.elapsed();
    drop(held);
    let out = Out {
        code: done.status.code().unwrap_or(-1),
        stdout: String::from_utf8(done.stdout)?,
        stderr: String::from_utf8(done.stderr)?,
    };
    too_late(&out, 2)?;
    assert!(took >= Duration::from_millis(1500), "{took:?}");
    assert!(took < Duration::from_secs(7), "{took:?}");
    Ok(())
}

// a deadline that is not a whole number of 1 to 600 written with digits is not read: the one of the moment applies, and
// the opening arrives.
#[test]
fn a_deadline_that_is_not_good_is_not_read() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "bo", "Keep this one")?;
    let (_, expected) = brief_of(&sandbox, "bo", &sandbox.house())?;
    let input = start_input(&sandbox.house());
    for value in [
        "0",
        "abc",
        "-3",
        "601",
        "",
        "2.5",
        " 2",
        "+5",
        "99999999999999999999",
        "1",
        "600",
    ] {
        let (out, took) = timed(&sandbox, value, input.as_bytes())?;
        assert_eq!(reply(&out)?.context, expected, "{value:?}");
        assert!(took < Duration::from_secs(8), "{value:?}: {took:?}");
    }
    Ok(())
}

/// With the base held by another writer, the opening of `brief` gives up after its own wait of 10 seconds and says that
/// writing failed. A deadline of the moment (20 seconds) lets that line arrive; a deadline read from `value` would cut.
fn held_with(value: &str) -> TestResult {
    let (sandbox, _) = ready()?;
    let writer = sandbox.raw()?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    let (out, took) = timed(&sandbox, value, start_input(&sandbox.house()).as_bytes())?;
    writer.execute_batch("ROLLBACK")?;
    at_the_deadline_of_the_moment(&out, took)
}

/// What a hook held behind another writer answers when its deadline is the one of the moment, 20 seconds. The wait of
/// the base is 10 seconds as SQLite counts them, by the sleeps it asks for: on a machine that sleeps longer than asked
/// the wait is longer, so the line that writing failed may arrive late, or be cut at the 20 seconds. Either way the
/// hook did not stop before the wait of the base ended, which a shorter deadline would have made it do.
fn at_the_deadline_of_the_moment(out: &Out, took: Duration) -> TestResult {
    assert!(took >= Duration::from_secs(8), "{took:?}");
    let answer = reply(out)?;
    if answer.context == NO_ANSWER {
        assert!(took >= Duration::from_secs(19), "{took:?}");
        return too_late(out, 20);
    }
    assert!(
        answer.context.starts_with("kioku fails | write"),
        "{}",
        answer.context
    );
    assert!(answer.message.is_none(), "{out:?}");
    Ok(())
}

#[test]
fn a_plus_sign_does_not_make_a_deadline() -> TestResult {
    held_with("+5")
}

#[test]
fn a_decimal_does_not_make_a_deadline() -> TestResult {
    held_with("2.5")
}

#[test]
fn with_no_deadline_the_one_of_the_moment_is_twenty_seconds() -> TestResult {
    let (sandbox, _) = ready()?;
    let writer = sandbox.raw()?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    let started = Instant::now();
    let out = sandbox
        .kioku(&START)
        .agent("bo")
        .stdin(start_input(&sandbox.house()).as_bytes())
        .run()?;
    let took = started.elapsed();
    writer.execute_batch("ROLLBACK")?;
    at_the_deadline_of_the_moment(&out, took)
}
