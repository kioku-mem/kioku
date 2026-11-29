//! What goes wrong after a compact is said and the rest comes: a ladder that does not come is a fixed line for the model and
//! the cause for the person, and the notes come; notes that do not come are not injected and the person reads why; a
//! house that is not there, a broken input or no session say nothing; the first line of a failure is cut to 500 letters.

#[path = "support/compact.rs"]
mod compacts;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use compacts::{
    COMPACT, FIRST, HEADER_AGENT, NO_LADDER, agree, compact_input, hook, reply, said, work_on,
};
use harness::{Out, Sandbox, TestResult};
use std::path::{Path, PathBuf};
use tasks::ready;

/// The first line that a failed command wrote, as the terminal would show it.
fn first_failure(out: &Out) -> String {
    let text = if out.stderr.trim().is_empty() {
        &out.stdout
    } else {
        &out.stderr
    };
    text.lines().next().unwrap_or_default().trim().to_owned()
}

/// A house with the notes of `bo` in `s1` and its task.
fn house_with_notes() -> Result<(Sandbox, PathBuf), Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    Ok((sandbox, app))
}

fn forget_the_base(sandbox: &Sandbox, how: &str) -> TestResult {
    let base = sandbox.database();
    match how {
        "broken" => std::fs::write(
            &base,
            "this is not a database, only text long enough to look like a file",
        )?,
        "empty" => std::fs::write(&base, "")?,
        _ => std::fs::remove_file(&base)?,
    }
    for extra in ["kioku.db-wal", "kioku.db-shm"] {
        std::fs::remove_file(base.with_file_name(extra)).ok();
    }
    Ok(())
}

// the base does not answer but the house is there: the notes need no base, so they come; the model reads that its
// ladder did not come and nothing of why; the person reads the first line of the failure.
#[test]
fn a_ladder_that_does_not_come_is_said_and_the_notes_come() -> TestResult {
    for how in ["broken", "empty", "missing"] {
        let (sandbox, app) = house_with_notes()?;
        forget_the_base(&sandbox, how)?;
        let ladder = said(&sandbox, "bo", "s1", &app, &["ladder"])?;
        assert_ne!(ladder.code, 0, "{how}: {ladder:?}");
        let notes = said(&sandbox, "bo", "s1", &app, &["session", "show"])?;
        assert_eq!(notes.code, 0, "{how}: {notes:?}");
        let input = compact_input(&app, "s1", "compact");
        let out = hook(
            &sandbox,
            &COMPACT,
            Some("bo"),
            None,
            &sandbox.house(),
            input.as_bytes(),
        )?;
        let answer = reply(&out)?;
        let want = format!(
            "{FIRST}\n{NO_LADDER}\n\n{HEADER_AGENT}\n{}",
            notes.stdout.trim_end_matches('\n')
        );
        assert_eq!(answer.context.as_deref(), Some(want.as_str()), "{how}");
        for leak in ["kioku.db", "database", "unreachable", "/"] {
            assert!(!want.contains(leak), "{how}: {leak}");
        }
        assert_eq!(
            answer.message,
            Some(format!(
                "Kioku: the ladder did not arrive after the compact: {}",
                first_failure(&ladder)
            )),
            "{how}"
        );
    }
    Ok(())
}

// with no notes in the session and the base not answering, only the first line and the missing ladder come.
#[test]
fn a_missing_ladder_alone_still_comes_with_the_first_line() -> TestResult {
    let (sandbox, app) = house_with_notes()?;
    forget_the_base(&sandbox, "broken")?;
    let input = compact_input(&app, "s-without-notes", "compact");
    let out = hook(
        &sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    let answer = reply(&out)?;
    assert_eq!(answer.context, Some(format!("{FIRST}\n{NO_LADDER}")));
    assert!(
        answer
            .message
            .is_some_and(|text| text.starts_with("Kioku: the ladder did not arrive"))
    );
    Ok(())
}

/// Damages the notes of `session`.
fn damage(sandbox: &Sandbox, session: &str) -> TestResult {
    std::fs::write(
        sessions::folder(sandbox).join(format!("{session}.json")),
        "{broken",
    )?;
    Ok(())
}

// damaged notes are not injected and are set aside; the person reads both failures in one line; the model reads the
// first line and the missing ladder; the second time the session goes on with empty notes.
#[test]
fn damaged_notes_are_not_injected_and_the_person_reads_why() -> TestResult {
    let (sandbox, app) = house_with_notes()?;
    damage(&sandbox, "s1")?;
    let ladder = said(&sandbox, "bo", "s1", &app, &["ladder"])?;
    assert_eq!(ladder.code, 1, "{ladder:?}");
    let input = compact_input(&app, "s1", "compact");
    let out = hook(
        &sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    let answer = reply(&out)?;
    assert_eq!(answer.context, Some(format!("{FIRST}\n{NO_LADDER}")));
    let message = answer.message.ok_or("a message")?;
    let start = format!(
        "Kioku: the ladder did not arrive after the compact: {}; the notes of the session did not arrive after the compact: ",
        first_failure(&ladder)
    );
    assert!(message.starts_with(&start), "{message}");
    assert!(
        message.contains("damaged") && !message.contains("anyway"),
        "{message}"
    );
    assert!(!message.contains('\n'), "{message}");
    let aside = sessions::names(&sessions::folder(&sandbox));
    assert!(
        aside.iter().any(|name| name.starts_with("s1.damaged-")),
        "{aside:?}"
    );
    let again = hook(
        &sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    let second = reply(&again)?;
    assert!(
        second
            .context
            .is_some_and(|text| text.contains("ladder | no rung"))
    );
    assert!(second.message.is_none(), "{again:?}");
    Ok(())
}

// the damaged notes of a worker: there is no ladder to ask for and no notes to give, so the model reads nothing and the
// person reads why, in an answer that has no `hookSpecificOutput`.
#[test]
fn damaged_notes_of_a_worker_only_tell_the_person() -> TestResult {
    let (sandbox, app) = ready()?;
    agree(&sandbox, "wil", "sw", "focus", "read only the reports")?;
    damage(&sandbox, "sw")?;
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
    assert!(
        answer.context.is_none() && answer.value.get("hookSpecificOutput").is_none(),
        "{out:?}"
    );
    let message = answer.message.ok_or("a message")?;
    assert!(
        message.starts_with("Kioku: the notes of the session did not arrive after the compact: "),
        "{message}"
    );
    assert!(message.contains("damaged"), "{message}");
    Ok(())
}

/// The first line of the failure of `kioku ladder` for an agent with a name of `letters` letters, and the name.
fn long_name_failure(
    sandbox: &Sandbox,
    app: &Path,
    letters: usize,
) -> Result<(String, String), Box<dyn std::error::Error>> {
    let name = "a".repeat(letters);
    let out = said(sandbox, &name, "s1", app, &["ladder"])?;
    assert_eq!(out.code, 1, "{out:?}");
    Ok((name, first_failure(&out)))
}

// the first line of a failure is cut to 500 letters, the last three being points; with 500 it goes whole; the whole
// message of the person stays within 10000 units.
#[test]
fn the_first_line_of_a_failure_is_cut_to_500_letters() -> TestResult {
    let (sandbox, app) = house_with_notes()?;
    let (_, short) = long_name_failure(&sandbox, &app, 10)?;
    let around = short.chars().count().saturating_sub(10);
    for target in [500_usize, 501, 12_000] {
        let (name, line) = long_name_failure(&sandbox, &app, target.saturating_sub(around))?;
        if target < 12_000 {
            assert_eq!(line.chars().count(), target);
        }
        let shown = if line.chars().count() > 500 {
            format!("{}...", line.chars().take(497).collect::<String>())
        } else {
            line.clone()
        };
        let input = compact_input(&app, "s1", "compact");
        let out = hook(
            &sandbox,
            &COMPACT,
            Some(&name),
            None,
            &sandbox.house(),
            input.as_bytes(),
        )?;
        let answer = reply(&out)?;
        let message = answer.message.ok_or("a message")?;
        assert_eq!(
            message,
            format!("Kioku: the ladder did not arrive after the compact: {shown}"),
            "{target}"
        );
        assert!(message.encode_utf16().count() <= 10_000);
        assert!(answer.context.is_some_and(|text| !text.contains(&name)));
    }
    Ok(())
}

// no house, in four ways: the hook says `{}`, with status 0, nothing on the errors, and creates nothing; the same with a
// house that is there when the input is right.
#[test]
fn no_house_says_nothing_and_creates_nothing() -> TestResult {
    let (sandbox, app) = house_with_notes()?;
    let outside = sandbox.outside();
    let bare = sandbox.root().join("bare");
    std::fs::create_dir_all(&bare)?;
    let not_there = sandbox.root().join("not-there");
    let input = compact_input(&outside, "s1", "compact");
    let there = not_there.display().to_string();
    let ways: [(Option<&str>, &Path); 4] = [
        (None, &outside),
        (Some(there.as_str()), &outside),
        (Some(bare.to_str().ok_or("path")?), &bare),
        (Some(""), &outside),
    ];
    for (home, dir) in ways {
        let run = sandbox
            .kioku(&COMPACT)
            .agent("bo")
            .dir(dir)
            .stdin(input.as_bytes());
        let run = match home {
            None => run.no_home(),
            Some(value) => run.home_var(value),
        };
        let out = run.run()?;
        assert!(reply(&out)?.is_empty(), "{home:?}: {out:?}");
    }
    assert!(!not_there.exists() && !bare.join(".kioku").exists());
    let out = hook(
        &sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &app,
        compact_input(&app, "s1", "compact").as_bytes(),
    )?;
    assert!(reply(&out)?.context.is_some());
    Ok(())
}

// a broken input has no `source`, so nothing is given, whatever the environment says.
#[test]
fn a_broken_input_says_nothing() -> TestResult {
    let (sandbox, app) = house_with_notes()?;
    let good = compact_input(&app, "s1", "compact");
    let cut = good.trim_end_matches('}').to_owned();
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("text", b"this is not json".to_vec()),
        ("list", b"[]".to_vec()),
        ("list with an object", format!("[{good}]").into_bytes()),
        ("null", b"null".to_vec()),
        ("cut", cut.into_bytes()),
        ("tail", format!("{good} and something behind").into_bytes()),
        ("two objects", format!("{good}{good}").into_bytes()),
        (
            "not UTF-8",
            [b"\xff\xfe".as_slice(), good.as_bytes()].concat(),
        ),
    ];
    let pad = "x".repeat(2_097_152);
    cases.push((
        "too big",
        format!("{{\"session_id\":\"s1\",\"source\":\"compact\",\"pad\":\"{pad}\"}}").into_bytes(),
    ));
    cases.push((
        "too deep",
        format!(
            "{{\"session_id\":\"s1\",\"source\":\"compact\",\"x\":{}{}}}",
            "[".repeat(20_000),
            "]".repeat(20_000)
        )
        .into_bytes(),
    ));
    for (name, bytes) in &cases {
        for session in [None, Some("s1")] {
            let out = hook(&sandbox, &COMPACT, Some("bo"), session, &app, bytes)?;
            assert!(reply(&out)?.is_empty(), "{name} {session:?}: {out:?}");
        }
    }
    Ok(())
}
