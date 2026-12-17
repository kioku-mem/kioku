//! `kioku hook claude-code session-end`: when a session ends its notes are filed away, in silence: the answer is always `{}`
//! with status 0 and nothing on the errors, the tasks of the session are free for another session of the same agent, and
//! with no notes, damaged notes, no house, no session or a broken input nothing happens and nothing is said.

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
    END, agree, end_input, hook, outside_the_database, reply, said, session_files, work_on,
};
use harness::{Sandbox, TestResult};
use std::path::{MAIN_SEPARATOR, Path};
use tasks::ready;

fn archived(sandbox: &Sandbox, session: &str) -> bool {
    let live = sessions::folder(sandbox).join(format!("{session}.json"));
    let filed = sessions::folder(sandbox)
        .join("archive")
        .join(format!("{session}.json"));
    !live.exists() && filed.exists()
}

fn end_as(sandbox: &Sandbox, app: &Path, session: &str, reason: &str) -> TestResult {
    let input = end_input(app, session, reason);
    let out = hook(
        sandbox,
        &END,
        Some("bo"),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    assert!(reply(&out)?.is_empty(), "{out:?}");
    assert_eq!(out.stdout, "{}\n");
    Ok(())
}

// the notes are filed away whatever the reason; the task is free for another session of the agent; taking the session
// up again brings the notes back; nothing but the file of the session moves.
#[test]
fn the_end_files_the_notes_away_and_frees_the_tasks() -> TestResult {
    let (sandbox, app) = ready()?;
    let gate = work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    let held = said(&sandbox, "bo", "s9", &app, &["take", &gate])?;
    assert_ne!(held.code, 0, "{held:?}");
    let before = (trace(&sandbox)?, outside_the_database(&sandbox)?);
    end_as(&sandbox, &app, "s1", "other")?;
    assert!(archived(&sandbox, "s1"));
    assert_eq!(trace(&sandbox)?, before.0);
    let rest = |list: &[String]| {
        list.iter()
            .filter(|line| !line.contains(&format!("{MAIN_SEPARATOR}session")))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(rest(&outside_the_database(&sandbox)?), rest(&before.1));
    let free = said(&sandbox, "bo", "s9", &app, &["take", &gate])?;
    assert_eq!(free.code, 0, "{free:?}");
    let back = said(&sandbox, "bo", "s1", &app, &["session", "show"])?;
    assert!(back.stdout.contains("answer in one line"), "{back:?}");
    assert!(sessions::folder(&sandbox).join("s1.json").exists());
    for (index, reason) in [
        "clear",
        "resume",
        "logout",
        "prompt_input_exit",
        "bypass_permissions_disabled",
        "",
        "zzq",
    ]
    .iter()
    .enumerate()
    {
        let session = format!("r{index}");
        agree(&sandbox, "bo", &session, "one", "a line for the end")?;
        end_as(&sandbox, &app, &session, reason)?;
        assert!(archived(&sandbox, &session), "{reason:?}");
    }
    Ok(())
}

// the session is the one of the input before the one of the environment; the environment gives it when the input does
// not; with neither nothing is filed; the house comes from the folder of the input, and no agent is needed.
#[test]
fn the_session_comes_from_the_input_then_from_the_environment() -> TestResult {
    let (sandbox, app) = ready()?;
    for name in ["e1", "e2", "e3", "e4", "e5"] {
        agree(&sandbox, "bo", name, "one", "a line")?;
    }
    let input = end_input(&app, "e1", "other");
    let out = hook(
        &sandbox,
        &END,
        Some("bo"),
        Some("e2"),
        &sandbox.house(),
        input.as_bytes(),
    )?;
    assert!(reply(&out)?.is_empty());
    assert!(archived(&sandbox, "e1") && !archived(&sandbox, "e2"));
    let without =
        serde_json::json!({"hook_event_name": "SessionEnd", "reason": "other"}).to_string();
    let out = hook(
        &sandbox,
        &END,
        Some("bo"),
        Some("e2"),
        &app,
        without.as_bytes(),
    )?;
    assert!(reply(&out)?.is_empty());
    assert!(archived(&sandbox, "e2"));
    for bad in ["", "a b"] {
        let input = end_input(&app, bad, "other");
        let out = hook(&sandbox, &END, Some("bo"), None, &app, input.as_bytes())?;
        assert!(reply(&out)?.is_empty());
    }
    let out = hook(&sandbox, &END, Some("bo"), None, &app, b"not json")?;
    assert!(reply(&out)?.is_empty());
    assert!(!archived(&sandbox, "e3") && !archived(&sandbox, "e4"));
    let out = hook(&sandbox, &END, Some("bo"), Some("e3"), &app, b"not json")?;
    assert!(reply(&out)?.is_empty());
    assert!(archived(&sandbox, "e3"));
    let input = end_input(&app, "e4", "other");
    let run = sandbox
        .kioku(&END)
        .no_home()
        .dir(&sandbox.outside())
        .stdin(input.as_bytes());
    assert!(reply(&run.run()?)?.is_empty());
    assert!(archived(&sandbox, "e4"));
    let input = end_input(&app, "e5", "other");
    let out = hook(
        &sandbox,
        &END,
        None,
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    assert!(reply(&out)?.is_empty());
    assert!(archived(&sandbox, "e5"));
    Ok(())
}

// no notes: nothing is created; damaged notes are set aside; no house, in four ways: nothing; always `{}`.
#[test]
fn with_nothing_to_file_the_end_says_nothing_and_writes_nothing() -> TestResult {
    let (sandbox, app) = ready()?;
    end_as(&sandbox, &app, "no-notes", "other")?;
    assert!(!archived(&sandbox, "no-notes"));
    assert!(
        session_files(&sandbox)
            .iter()
            .all(|name| !name.starts_with("no-notes"))
    );
    std::fs::create_dir_all(sessions::folder(&sandbox))?;
    std::fs::write(sessions::folder(&sandbox).join("d1.json"), "{broken")?;
    end_as(&sandbox, &app, "d1", "other")?;
    let names = session_files(&sandbox);
    assert!(
        names.iter().any(|name| name.starts_with("d1.damaged-")),
        "{names:?}"
    );
    assert!(!archived(&sandbox, "d1"));
    agree(&sandbox, "bo", "e6", "one", "a line")?;
    let before = trace(&sandbox)?;
    let bare = sandbox.root().join("bare");
    std::fs::create_dir_all(&bare)?;
    let there = sandbox.root().join("not-there").display().to_string();
    let input = end_input(&sandbox.outside(), "e6", "other");
    for (home, dir) in [
        (None, sandbox.outside()),
        (Some(there), sandbox.outside()),
        (Some(bare.display().to_string()), bare.clone()),
        (Some(String::new()), sandbox.outside()),
    ] {
        let run = sandbox
            .kioku(&END)
            .agent("bo")
            .dir(&dir)
            .stdin(input.as_bytes());
        let run = match &home {
            None => run.no_home(),
            Some(value) => run.home_var(value),
        };
        let out = run.run()?;
        assert!(reply(&out)?.is_empty(), "{home:?}: {out:?}");
    }
    assert!(!sandbox.root().join("not-there").exists() && !bare.join(".kioku").exists());
    assert!(!archived(&sandbox, "e6"));
    assert_eq!(trace(&sandbox)?, before);
    let check: String = sandbox
        .raw()?
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
