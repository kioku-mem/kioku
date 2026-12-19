//! The session of the chat of Antigravity reaches what its process launches: `session-start` and `pre-invocation` leave
//! the pointer from the process that launched them to the `conversationId` of their input, and a command launched by the
//! same process with no session of its own works in that session.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{CHAT, chat_input, expected_start, hook, injected, is_empty};
use harness::{Out, Sandbox, TestResult};
use serde_json::json;
use sessions::{first_line, folder};
use std::path::Path;
use tasks::ready;

const OTHER: &str = "5d1e7c2a-0b3f-4c8d-9e6a-7f2b1c0d3e4a";

fn show(sandbox: &Sandbox, app: &Path) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox
        .kioku(&["session", "show"])
        .agent("bo")
        .dir(app)
        .run()
}

fn in_session(sandbox: &Sandbox, app: &Path, session: &str) -> TestResult {
    let out = show(sandbox, app)?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        first_line(&out),
        format!("session {session} | 0 of 8 | rung none")
    );
    Ok(())
}

// both moments that start a chat leave the pointer of the process that launched them, with the folder and the session of
// the input, and the session follows the last chat; an input without its folder, or with a session that is not a name,
// moves nothing; a pointer that cannot be written changes nothing else of the answer. A system that is neither Linux nor
// macOS has neither `/proc` nor the `/bin/ps` table and neither writes nor reads the pointer: there the start still
// answers, and the command stays without a session. The system is the one the test was built for, so that Linux or macOS
// losing its process lookup fails the test.
#[test]
fn the_moments_of_the_start_carry_the_chat_to_what_the_process_launches() -> TestResult {
    let (sandbox, app) = ready()?;
    assert_eq!(show(&sandbox, &app)?.code, 2);
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        let input = chat_input("SessionStart", &app, CHAT, "/nowhere/record.jsonl");
        let out = hook(
            &sandbox,
            "session-start",
            Some("bo"),
            &app,
            input.as_bytes(),
        )?;
        let (text, notice) = injected(&out)?;
        assert_eq!(text, expected_start(&sandbox, "bo", &app)?);
        assert_eq!(notice, None);
        assert_eq!(show(&sandbox, &app)?.code, 2);
        eprintln!(
            "SKIPPED the pointer of the_moments_of_the_start_carry_the_chat_to_what_the_process_launches: this system is neither Linux nor macOS"
        );
        return Ok(());
    }

    let input = chat_input("SessionStart", &app, CHAT, "/nowhere/record.jsonl");
    let out = hook(
        &sandbox,
        "session-start",
        Some("bo"),
        &app,
        input.as_bytes(),
    )?;
    let (text, notice) = injected(&out)?;
    assert_eq!(text, expected_start(&sandbox, "bo", &app)?);
    assert_eq!(notice, None);
    in_session(&sandbox, &app, CHAT)?;

    let input = chat_input("PreInvocation", &app, OTHER, "/nowhere/record.jsonl");
    let out = hook(
        &sandbox,
        "pre-invocation",
        Some("bo"),
        &app,
        input.as_bytes(),
    )?;
    assert!(is_empty(&out)?, "{out:?}");
    in_session(&sandbox, &app, OTHER)?;

    for input in [
        json!({ "conversationId": CHAT }),
        json!({ "conversationId": "not a name", "cwd": app.display().to_string() }),
    ] {
        let out = hook(
            &sandbox,
            "session-start",
            Some("bo"),
            &app,
            input.to_string().as_bytes(),
        )?;
        injected(&out)?;
        in_session(&sandbox, &app, OTHER)?;
    }

    let pointers = folder(&sandbox).join("process");
    std::fs::remove_dir_all(&pointers)?;
    std::fs::write(&pointers, "not a folder")?;
    let input = chat_input("SessionStart", &app, CHAT, "/nowhere/record.jsonl");
    let out = hook(
        &sandbox,
        "session-start",
        Some("bo"),
        &app,
        input.as_bytes(),
    )?;
    let (text, notice) = injected(&out)?;
    assert_eq!(text, expected_start(&sandbox, "bo", &app)?);
    assert_eq!(notice, None);
    assert_eq!(show(&sandbox, &app)?.code, 2);
    Ok(())
}

// the library says that the two moments leave the pointer, and that the pointer is not only the one of Claude Code.
#[test]
fn the_library_says_that_the_chat_reaches_what_its_process_launches() {
    let pages = [
        include_str!("../../../docs/reference/hooks-antigravity.md"),
        include_str!("../../../docs/concepts/sessions.md"),
    ]
    .concat();
    for text in [
        "and leaves the pointer of the session (see Sessions) from the process that launched it to the `conversationId`",
        "`pre-invocation` leaves the same pointer before anything else, on every call",
        "Antigravity leave the same pointer, from the process of the chat to its `conversationId`",
    ] {
        assert!(pages.contains(text), "{text}");
    }
}
