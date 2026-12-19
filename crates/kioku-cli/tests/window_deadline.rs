//! The deadline of the two moments that warn: 5 seconds when nothing says otherwise, the seconds of `KIOKU_HOOK_DEADLINE`
//! when they are digits from 1 to 600, and a warning that is not spent when the deadline cuts: a record that cannot be
//! opened, an input that does not end, or a database that another writer holds all say nothing and leave no mark.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use window::{BATCH, PROMPT, Record, Res, Window, said};

/// A record that is a pipe with nobody on the other side: opening it waits.
#[cfg(unix)]
fn pipe(win: &Window) -> Res<std::path::PathBuf> {
    let path = win.sandbox.root().join("pipe.jsonl");
    let made = Command::new("mkfifo").arg(&path).status()?;
    assert!(made.success());
    Ok(path)
}

#[cfg(unix)]
fn took(win: &Window, moment: &str, path: &std::path::Path, env: &[(&str, &str)]) -> Res<Duration> {
    let mut call = win.call(moment, path);
    call.env = env
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    let session = call.session.clone().ok_or("s")?;
    let started = Instant::now();
    let answer = win.answer(&call)?;
    let elapsed = started.elapsed();
    assert!(!answer.warned());
    assert!(!win.mark(&session).exists());
    Ok(elapsed)
}

// a record that cannot be opened is cut at 5 seconds in each of the two moments, before the 10 that the platform waits;
// with a deadline of 2 it is cut at about 2; a value that is not digits from 1 to 600 is the one of the moment.
#[cfg(unix)]
#[test]
fn the_deadline_of_the_moment_is_five_seconds() -> Res<()> {
    let win = Window::new()?;
    let path = pipe(&win)?;
    for moment in [PROMPT, BATCH] {
        let time = took(&win, moment, &path, &[])?;
        assert!(
            time >= Duration::from_secs(4) && time < Duration::from_millis(9_500),
            "{moment}: {time:?}"
        );
    }
    let time = took(&win, PROMPT, &path, &[("KIOKU_HOOK_DEADLINE", "2")])?;
    assert!(
        time >= Duration::from_millis(1_500) && time < Duration::from_millis(4_500),
        "{time:?}"
    );
    for bad in ["abc", "+5", "2.5", " 2", "0", "601", ""] {
        let time = took(&win, PROMPT, &path, &[("KIOKU_HOOK_DEADLINE", bad)])?;
        assert!(
            time >= Duration::from_secs(4) && time < Duration::from_millis(9_500),
            "{bad:?}: {time:?}"
        );
    }
    Ok(())
}

// an input that does not end is cut at the deadline; a deadline of 600 does not cut the warning that is ready.
#[test]
fn an_input_that_does_not_end_is_cut() -> Res<()> {
    let win = Window::new()?;
    let path = win.record(&Record::default().with(&said(370_000)))?;
    for (moment, event) in [(PROMPT, "UserPromptSubmit"), (BATCH, "PostToolBatch")] {
        let call = win.call(moment, &path);
        let session = call.session.clone().ok_or("s")?;
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_kioku"));
        harness::emptied(&mut cmd);
        let mut child = cmd
            .args(["hook", "claude-code", moment])
            .env(kioku_core::platform::USER_HOME_VAR, win.sandbox.user_home())
            .env("KIOKU_HOME", win.sandbox.house())
            .env("KIOKU_AGENT", "bo")
            .env("KIOKU_HOOK_DEADLINE", "2")
            .env("CLAUDE_CONFIG_DIR", &win.config)
            .env("CLAUDE_PROJECT_DIR", &win.project)
            .env("KIOKU_MANAGED_SETTINGS", &win.managed)
            .current_dir(win.sandbox.house())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut held = child.stdin.take().ok_or("pipe")?;
        std::io::Write::write_all(&mut held, b"{\"cwd\":")?;
        let started = Instant::now();
        let done = child.wait_with_output()?;
        let time = started.elapsed();
        drop(held);
        let out = harness::Out {
            code: done.status.code().unwrap_or(-1),
            stdout: String::from_utf8(done.stdout)?,
            stderr: String::from_utf8(done.stderr)?,
        };
        assert!(!window::parse(&out, event)?.warned());
        assert!(
            time >= Duration::from_millis(1_500) && time < Duration::from_millis(4_500),
            "{time:?}"
        );
        assert!(!win.mark(&session).exists());
    }
    let mut call = win.call(PROMPT, &path);
    call.env = vec![("KIOKU_HOOK_DEADLINE".to_owned(), "600".to_owned())];
    assert!(win.answer(&call)?.warned());
    Ok(())
}

// the mark is left just before the answer is written: with the database held by another writer the class of the agent
// waits, the deadline cuts it, the answer is empty and there is no mark; once the writer lets go the next call warns.
#[test]
fn the_mark_is_left_after_the_class_of_the_agent_is_read() -> Res<()> {
    let mut win = Window::new()?;
    win.agent = Some("wil".to_owned());
    let path = win.record(&Record::default().with(&said(370_000)))?;
    let mut call = win.call(PROMPT, &path);
    call.env = vec![("KIOKU_HOOK_DEADLINE".to_owned(), "2".to_owned())];
    let session = call.session.clone().ok_or("s")?;
    let writer = win.sandbox.raw()?;
    writer.execute_batch(
        "PRAGMA locking_mode=exclusive; BEGIN EXCLUSIVE; SELECT count(*) FROM agent;",
    )?;
    let started = Instant::now();
    let held = win.answer(&call)?;
    let time = started.elapsed();
    writer.execute_batch("ROLLBACK")?;
    drop(writer);
    assert!(!held.warned());
    assert!(
        time >= Duration::from_millis(1_500) && time < Duration::from_millis(4_500),
        "{time:?}"
    );
    assert!(!win.mark(&session).exists());
    let answer = win.answer(&call)?;
    assert!(
        answer
            .context
            .is_some_and(|text| text.contains("whoever gave you the job"))
    );
    assert!(win.mark(&session).exists());
    Ok(())
}
