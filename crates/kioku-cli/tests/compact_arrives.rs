//! `kioku hook claude-code session-start-compact`: after a compact the ladder of the session comes first and the notes of
//! the session behind it, each as its command says it, with the session and the folder of the input; only a compact
//! delivers; nothing is written.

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
    COMPACT, FIRST, HEADER_AGENT, agree, compact_input, expected, hook, outside_the_database,
    reply, said, session_files, work_on,
};
use harness::{Sandbox, TestResult};
use std::path::PathBuf;
use tasks::ready;

/// A house where `bo` works in `s1` (a task with a child and two notes) and in `s2` (another task and a note), and does
/// nothing in `s3`.
struct Scene {
    sandbox: Sandbox,
    app: PathBuf,
}

fn scene() -> Result<Scene, Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    let gate = work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    let child = said(
        &sandbox,
        "bo",
        "s1",
        &app,
        &[
            "open",
            "--parent",
            &gate,
            "--why",
            "The hinges squeak",
            "--",
            "Oil rusty hinges",
        ],
    )?;
    assert_eq!(child.code, 0, "{child:?}");
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    let pending = said(
        &sandbox,
        "bo",
        "s1",
        &app,
        &[
            "session",
            "pending",
            "review",
            "read the report",
            "--from",
            "wil",
        ],
    )?;
    assert_eq!(pending.code, 0, "{pending:?}");
    work_on(&sandbox, "bo", "s2", &app, "Paint the fence white")?;
    agree(&sandbox, "bo", "s2", "other", "second session note")?;
    Ok(Scene { sandbox, app })
}

// the ladder comes before the notes, each line as its command says it, with the header of the notes behind a blank
// line; the session is the one of the input and not the one of the environment.
#[test]
fn the_ladder_comes_before_the_notes_and_both_as_they_are() -> TestResult {
    let scene = scene()?;
    let (sandbox, app) = (&scene.sandbox, &scene.app);
    for session in ["s1", "s2"] {
        let want = expected(sandbox, "bo", session, app, false)?.ok_or("something to give")?;
        let other = if session == "s1" { "s2" } else { "s1" };
        let input = compact_input(app, session, "compact");
        let out = hook(
            sandbox,
            &COMPACT,
            Some("bo"),
            Some(other),
            &sandbox.house(),
            input.as_bytes(),
        )?;
        let answer = reply(&out)?;
        assert_eq!(answer.context.as_deref(), Some(want.as_str()), "{session}");
        assert!(answer.message.is_none(), "{out:?}");
        let text = answer.context.ok_or("a context")?;
        assert!(text.starts_with(FIRST), "{text}");
        let ladder = text.find("\nladder ").ok_or("the ladder")?;
        let notes = text.find("\nsession ").ok_or("the notes")?;
        assert!(ladder < notes, "{text}");
        assert!(
            text.contains(&format!("\n\n{HEADER_AGENT}\nsession ")),
            "{text}"
        );
        assert_eq!(
            out.stdout,
            format!(
                "{}\n",
                serde_json::json!({"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": text}})
            )
        );
    }
    let s1 = expected(sandbox, "bo", "s1", app, false)?.ok_or("s1")?;
    assert!(
        s1.contains("Mend the gate") && s1.contains("Oil rusty hinges"),
        "{s1}"
    );
    assert!(
        s1.contains("- brief (agreement): answer in one line"),
        "{s1}"
    );
    assert!(
        s1.contains("- review (pending, from wil): read the report"),
        "{s1}"
    );
    assert!(!s1.contains("second session note"), "{s1}");
    Ok(())
}

// a session of the input that is not a session name is the same as none: the environment gives it, and with neither
// the hook says nothing.
#[test]
fn a_session_that_does_not_serve_is_taken_for_none() -> TestResult {
    let scene = scene()?;
    let (sandbox, app) = (&scene.sandbox, &scene.app);
    let want = expected(sandbox, "bo", "s2", app, false)?.ok_or("s2")?;
    let long = "a".repeat(129);
    for bad in ["a b", "", long.as_str(), "a/b", "a.b"] {
        let input = compact_input(app, bad, "compact");
        let with_env = hook(
            sandbox,
            &COMPACT,
            Some("bo"),
            Some("s2"),
            &sandbox.house(),
            input.as_bytes(),
        )?;
        assert_eq!(
            reply(&with_env)?.context.as_deref(),
            Some(want.as_str()),
            "{bad:?}"
        );
        let without = hook(
            sandbox,
            &COMPACT,
            Some("bo"),
            None,
            &sandbox.house(),
            input.as_bytes(),
        )?;
        assert!(reply(&without)?.is_empty(), "{bad:?}: {without:?}");
    }
    let number =
        serde_json::json!({"cwd": app.display().to_string(), "source": "compact", "session_id": 7})
            .to_string();
    let out = hook(
        sandbox,
        &COMPACT,
        Some("bo"),
        Some("s2"),
        &sandbox.house(),
        number.as_bytes(),
    )?;
    assert_eq!(reply(&out)?.context.as_deref(), Some(want.as_str()));
    let missing =
        serde_json::json!({"cwd": app.display().to_string(), "source": "compact"}).to_string();
    let out = hook(
        sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        missing.as_bytes(),
    )?;
    assert!(reply(&out)?.is_empty(), "{out:?}");
    Ok(())
}

// a session with no notes still gets its ladder, also the one that says there is no rung, and no header for the notes.
#[test]
fn the_ladder_comes_without_notes_and_an_empty_one_has_no_header() -> TestResult {
    let scene = scene()?;
    let (sandbox, app) = (&scene.sandbox, &scene.app);
    let want = expected(sandbox, "bo", "s3", app, false)?.ok_or("s3")?;
    assert!(
        want.lines()
            .nth(1)
            .is_some_and(|line| line.starts_with("ladder | no rung")),
        "{want}"
    );
    let out = hook(
        sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        compact_input(app, "s3", "compact").as_bytes(),
    )?;
    let answer = reply(&out)?;
    assert_eq!(answer.context.as_deref(), Some(want.as_str()));
    assert!(!want.contains("How you and"), "{want}");
    assert!(answer.message.is_none());
    Ok(())
}

// only the way of starting `compact`, written exactly so, delivers; any other, a missing one or one that is not a text
// says nothing.
#[test]
fn only_a_compact_delivers() -> TestResult {
    let scene = scene()?;
    let (sandbox, app) = (&scene.sandbox, &scene.app);
    for source in [
        "startup", "resume", "clear", "fork", "Compact", "COMPACT", "compact ", "", "zzq",
    ] {
        let input = compact_input(app, "s1", source);
        let out = hook(
            sandbox,
            &COMPACT,
            Some("bo"),
            None,
            &sandbox.house(),
            input.as_bytes(),
        )?;
        assert!(reply(&out)?.is_empty(), "{source:?}: {out:?}");
    }
    let folder = app.display().to_string();
    for odd in [
        serde_json::json!({"session_id": "s1", "cwd": folder, "source": 5}),
        serde_json::json!({"session_id": "s1", "cwd": folder, "source": null}),
        serde_json::json!({"session_id": "s1", "cwd": folder, "source": ["compact"]}),
        serde_json::json!({"session_id": "s1", "cwd": folder}),
    ] {
        let out = hook(
            sandbox,
            &COMPACT,
            Some("bo"),
            None,
            &sandbox.house(),
            odd.to_string().as_bytes(),
        )?;
        assert!(reply(&out)?.is_empty(), "{odd}: {out:?}");
    }
    Ok(())
}

// what the platform adds, the event it names and an agent or a house it names do not count; the folder of the input
// gives the house when `KIOKU_HOME` is not set; a folder that does not serve is none.
#[test]
fn what_the_input_adds_does_not_count_and_the_folder_gives_the_house() -> TestResult {
    let scene = scene()?;
    let (sandbox, app) = (&scene.sandbox, &scene.app);
    let want = expected(sandbox, "bo", "s1", app, false)?.ok_or("s1")?;
    let other = Sandbox::new()?;
    other.open_house("zed", &["bo"])?;
    let theirs = other.house().display().to_string();
    let full = serde_json::json!({
        "session_id": "s1", "transcript_path": "/tmp/t.jsonl", "cwd": app.display().to_string(), "permission_mode": "default",
        "hook_event_name": "PostCompact", "source": "compact", "trigger": "auto", "compact_summary": "a long summary",
        "agent": "wil", "KIOKU_AGENT": "zq9", "KIOKU_HOME": theirs, "KIOKU_SESSION": "s2", "new_field": {"a": [1, 2, 3]},
    })
    .to_string();
    let out = hook(
        sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        full.as_bytes(),
    )?;
    assert_eq!(reply(&out)?.context.as_deref(), Some(want.as_str()));
    let input = compact_input(app, "s1", "compact");
    let out = sandbox
        .kioku(&COMPACT)
        .no_home()
        .agent("bo")
        .dir(&sandbox.outside())
        .stdin(input.as_bytes())
        .run()?;
    assert_eq!(reply(&out)?.context.as_deref(), Some(want.as_str()));
    let missing = sandbox.root().join("not-there").display().to_string();
    let file = sandbox.database().display().to_string();
    for bad in [
        serde_json::json!("../other"),
        serde_json::json!(missing),
        serde_json::json!(file),
        serde_json::json!(""),
        serde_json::json!(5),
    ] {
        let input =
            serde_json::json!({"cwd": bad, "session_id": "s1", "source": "compact"}).to_string();
        let out = hook(sandbox, &COMPACT, Some("bo"), None, app, input.as_bytes())?;
        assert_eq!(
            reply(&out)?.context.as_deref(),
            Some(want.as_str()),
            "{input}"
        );
    }
    Ok(())
}

// reading writes nothing: not the database, not the time of a session file, nothing else in the house.
#[test]
fn a_good_run_writes_nothing() -> TestResult {
    let scene = scene()?;
    let (sandbox, app) = (&scene.sandbox, &scene.app);
    expected(sandbox, "bo", "s1", app, false)?;
    let before = (
        trace(sandbox)?,
        outside_the_database(sandbox)?,
        session_files(sandbox),
    );
    let out = hook(
        sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        compact_input(app, "s1", "compact").as_bytes(),
    )?;
    assert!(reply(&out)?.context.is_some());
    let after = (
        trace(sandbox)?,
        outside_the_database(sandbox)?,
        session_files(sandbox),
    );
    assert_eq!(after, before);
    Ok(())
}
