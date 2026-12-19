//! The deadline of the two new moments: an input that does not finish arriving spends it. After a compact the model reads
//! the fixed text of the deadline and the person the seconds; at the end of a session the answer is `{}`, nothing is filed
//! and, with no deadline given, the hook takes its own 3 seconds. Nothing is left written or broken.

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
    COMPACT, END, TOO_LATE, agree, compact_input, expected, outside_the_database, reply, work_on,
};
use harness::{Out, Sandbox, TestResult};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tasks::ready;

/// Runs the hook `words` as `bo` with an input that starts and never ends (the pipe stays open until the hook is over),
/// with `KIOKU_HOOK_DEADLINE` when `deadline` is given, and says how long it took.
fn stuck(
    sandbox: &Sandbox,
    words: &[&str],
    deadline: Option<&str>,
    dir: &Path,
) -> Result<(Out, Duration), Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kioku"));
    harness::emptied(&mut command);
    command
        .args(words)
        .env(kioku_core::platform::USER_HOME_VAR, sandbox.user_home())
        .env("KIOKU_HOME", sandbox.house())
        .env("KIOKU_AGENT", "bo")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(value) = deadline {
        command.env("KIOKU_HOOK_DEADLINE", value);
    }
    let mut child = command.spawn()?;
    let mut held = child.stdin.take().ok_or("the pipe")?;
    held.write_all(b"{\"session_id\":")?;
    let started = Instant::now();
    let done = child.wait_with_output()?;
    let took = started.elapsed();
    drop(held);
    let out = Out {
        code: done.status.code().unwrap_or(-1),
        stdout: String::from_utf8(done.stdout)?,
        stderr: String::from_utf8(done.stderr)?,
    };
    Ok((out, took))
}

// after a compact: the model reads the fixed text, the person the seconds; the deadline is the one that was said.
#[test]
fn an_input_that_never_ends_spends_the_deadline_after_a_compact() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    let want = expected(&sandbox, "bo", "s1", &app, false)?.ok_or("something")?;
    let before = (trace(&sandbox)?, outside_the_database(&sandbox)?);
    let (out, took) = stuck(&sandbox, &COMPACT, Some("2"), &app)?;
    let answer = reply(&out)?;
    assert_eq!(answer.context.as_deref(), Some(TOO_LATE));
    assert_eq!(
        answer.message.as_deref(),
        Some(
            "Kioku does not answer: the ladder and the notes of the session did not arrive in 2 s after the compact"
        )
    );
    assert!(
        took >= Duration::from_millis(1500) && took < Duration::from_secs(7),
        "{took:?}"
    );
    assert_eq!((trace(&sandbox)?, outside_the_database(&sandbox)?), before);
    let check: String = sandbox
        .raw()?
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    let input = compact_input(&app, "s1", "compact");
    let good = compacts::hook(&sandbox, &COMPACT, Some("bo"), None, &app, input.as_bytes())?;
    assert_eq!(reply(&good)?.context.as_deref(), Some(want.as_str()));
    Ok(())
}

// a deadline that is not a whole number of 1 to 600 written with digits is not read: the one of the moment applies and the
// answer arrives.
#[test]
fn a_deadline_that_is_not_good_is_not_read() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    let want = expected(&sandbox, "bo", "s1", &app, false)?.ok_or("something")?;
    let input = compact_input(&app, "s1", "compact");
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
        let out = sandbox
            .kioku(&COMPACT)
            .agent("bo")
            .env("KIOKU_HOOK_DEADLINE", value)
            .stdin(input.as_bytes())
            .run()?;
        assert_eq!(
            reply(&out)?.context.as_deref(),
            Some(want.as_str()),
            "{value:?}"
        );
    }
    Ok(())
}

// at the end of a session: `{}`, nothing filed, in the seconds that were said.
#[test]
fn an_input_that_never_ends_spends_the_deadline_at_the_end() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    let before = (trace(&sandbox)?, outside_the_database(&sandbox)?);
    let (out, took) = stuck(&sandbox, &END, Some("2"), &app)?;
    assert!(reply(&out)?.is_empty(), "{out:?}");
    assert!(
        took >= Duration::from_millis(1500) && took < Duration::from_secs(7),
        "{took:?}"
    );
    assert_eq!((trace(&sandbox)?, outside_the_database(&sandbox)?), before);
    assert!(sessions::folder(&sandbox).join("s1.json").exists());
    Ok(())
}

// with no deadline said, the moment of the end takes its own 3 seconds and not 20.
#[test]
fn the_end_of_a_session_takes_three_seconds_when_no_deadline_is_given() -> TestResult {
    let (sandbox, app) = ready()?;
    let (out, took) = stuck(&sandbox, &END, None, &app)?;
    assert!(reply(&out)?.is_empty(), "{out:?}");
    assert!(
        took >= Duration::from_millis(2500) && took < Duration::from_secs(6),
        "{took:?}"
    );
    Ok(())
}
