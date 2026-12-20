//! The platform `opencode` of `kioku hook`: its only moment, `session-start`, answers with the opening of the folder of
//! the input in an object that has `additionalContext` and, only when the person has something to read, `systemMessage`.
//! The three failures say what `claude-code session-start` says, the other moments of `claude-code` do not exist here,
//! and a name that does not exist is refused with the names that do.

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
use hooks::{NO_ANSWER, brief_of, reply, start_input};
use serde_json::Value;
use std::path::Path;
use tasks::{open, ready};

const START: [&str; 3] = ["hook", "opencode", "session-start"];

/// What `OpenCode` sends: the folder and the session of the chat.
fn input(dir: &Path, session: &str) -> String {
    serde_json::json!({ "cwd": dir.display().to_string(), "sessionID": session }).to_string()
}

/// Runs the moment as `bo` in `dir` with `input` on the standard input.
fn run(sandbox: &Sandbox, dir: &Path, input: &[u8]) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox
        .kioku(&START)
        .agent("bo")
        .dir(dir)
        .stdin(input)
        .run()
}

/// Checks status 0, nothing on the errors and one line that is one JSON object, and gives the object.
fn answer(out: &Out) -> Result<serde_json::Map<String, Value>, Box<dyn std::error::Error>> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    assert_eq!(out.stdout.matches('\n').count(), 1, "{out:?}");
    match serde_json::from_str::<Value>(&out.stdout)? {
        Value::Object(object) => Ok(object),
        other => Err(format!("the answer is not an object: {other}").into()),
    }
}

/// The text of a field of the answer.
fn text<'a>(
    object: &'a serde_json::Map<String, Value>,
    name: &str,
) -> Result<&'a str, Box<dyn std::error::Error>> {
    Ok(object
        .get(name)
        .and_then(Value::as_str)
        .ok_or("a field is not a text")?)
}

// the folder of the input decides the opening, the answer has only its field, and a session that is good or not does not
// change it.
#[test]
fn the_opening_is_the_one_of_the_folder_of_the_input() -> TestResult {
    let (sandbox, here) = ready()?;
    let there = sandbox.add_drawer("other", "projects/other")?;
    open(&sandbox, "bo", "Mend the gate")?;
    let opened = sandbox
        .kioku(&[
            "open",
            "--why",
            "Because it is needed",
            "--",
            "Paint the fence",
        ])
        .agent("bo")
        .dir(&there)
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let (_, here_brief) = brief_of(&sandbox, "bo", &here)?;
    let (_, there_brief) = brief_of(&sandbox, "bo", &there)?;
    assert_ne!(here_brief, there_brief);
    let before = trace(&sandbox)?;
    for session in ["s1", "run-1_a", "no good", ""] {
        let object = answer(&run(&sandbox, &here, input(&there, session).as_bytes())?)?;
        assert_eq!(
            text(&object, "additionalContext")?,
            there_brief,
            "{session}"
        );
        let names: Vec<&String> = object.keys().collect();
        assert_eq!(names, ["additionalContext"], "{session}");
    }
    let by_here = answer(&run(&sandbox, &there, input(&here, "s1").as_bytes())?)?;
    assert_eq!(text(&by_here, "additionalContext")?, here_brief);
    let session_only = serde_json::json!({ "sessionID": "s1" }).to_string();
    let none = answer(&run(&sandbox, &there, session_only.as_bytes())?)?;
    assert_eq!(text(&none, "additionalContext")?, there_brief);
    assert_eq!(trace(&sandbox)?, before, "the moment wrote something");
    Ok(())
}

// a broken input is an input with no fields: the opening is the one of the folder where the program runs.
#[test]
fn a_broken_input_is_an_input_with_no_fields() -> TestResult {
    let (sandbox, here) = ready()?;
    let (_, here_brief) = brief_of(&sandbox, "bo", &here)?;
    for broken in [&b""[..], b"this is not json", b"[]", b"{\"cwd\":5}"] {
        let object = answer(&run(&sandbox, &here, broken)?)?;
        assert_eq!(text(&object, "additionalContext")?, here_brief);
    }
    Ok(())
}

// the house does not answer in four ways: the texts for the model and for the person are those of claude-code.
#[test]
fn the_house_that_does_not_answer_says_what_claude_code_says() -> TestResult {
    let (sandbox, _) = ready()?;
    let empty = sandbox.root().join("empty");
    std::fs::create_dir_all(&empty)?;
    let broken = sandbox.root().join("broken");
    std::fs::create_dir_all(broken.join(".kioku"))?;
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database, just text that is long enough to be taken for a file",
    )?;
    let missing = sandbox.root().join("missing");
    let outside = sandbox.outside();
    let cases: Vec<(&str, Option<&Path>, &Path)> = vec![
        ("no house", None, &outside),
        ("a house that does not exist", Some(&missing), &outside),
        ("a folder without a base", Some(&empty), &empty),
        ("a base that is damaged", Some(&broken), &broken),
    ];
    for (name, house, dir) in cases {
        let build = |args: &[&str]| {
            let run = sandbox.kioku(args).agent("bo").dir(dir);
            match house {
                None => run.no_home(),
                Some(path) => run.home_var(&path.display().to_string()),
            }
        };
        let mine = answer(&build(&START).stdin(input(dir, "s1").as_bytes()).run()?)?;
        let theirs = build(&hooks::START)
            .stdin(start_input(dir).as_bytes())
            .run()?;
        let theirs = hooks::reply(&theirs)?;
        assert_eq!(text(&mine, "additionalContext")?, theirs.context, "{name}");
        assert_eq!(
            mine.get("systemMessage").and_then(Value::as_str),
            theirs.message.as_deref(),
            "{name}"
        );
        assert!(mine.contains_key("systemMessage"), "{name}");
        assert_eq!(mine.len(), 2, "{name}");
    }
    Ok(())
}

// another writer holds the base: the opening is cut at the deadline and says so, with the text of claude-code.
#[test]
fn an_opening_that_does_not_arrive_is_cut_at_the_deadline() -> TestResult {
    let (sandbox, here) = ready()?;
    let writer = sandbox.raw()?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    let out = sandbox
        .kioku(&START)
        .agent("bo")
        .dir(&here)
        .env("KIOKU_HOOK_DEADLINE", "2")
        .stdin(input(&here, "s1").as_bytes())
        .run()?;
    writer.execute_batch("ROLLBACK")?;
    let object = answer(&out)?;
    assert_eq!(text(&object, "additionalContext")?, NO_ANSWER);
    assert_eq!(
        text(&object, "systemMessage")?,
        "Kioku does not answer: the opening did not arrive in 2 s, so this session goes without memory"
    );
    Ok(())
}

// the other moments of claude-code do not exist in opencode, and opencode is among the names that do exist.
#[test]
fn the_moments_of_claude_code_do_not_exist_here() -> TestResult {
    let (sandbox, here) = ready()?;
    let before = trace(&sandbox)?;
    for name in [
        "session-start-compact",
        "session-end",
        "stop",
        "user-prompt-submit",
        "post-tool-batch",
        "pre-invocation",
        "Session-Start",
    ] {
        let out = sandbox
            .kioku(&["hook", "opencode", name])
            .agent("bo")
            .dir(&here)
            .stdin(input(&here, "s1").as_bytes())
            .run()?;
        assert_eq!(out.code, 1, "{name}: {out:?}");
        assert!(out.stdout.is_empty(), "{name}: {out:?}");
        let first = out.stderr.lines().next().unwrap_or_default();
        assert_eq!(
            first,
            format!("kioku: unknown event '{name}' for platform 'opencode'")
        );
        let rest: Vec<&str> = out.stderr.lines().skip(1).collect();
        assert!(!rest.is_empty() && rest.iter().all(|l| l.starts_with("hint: ")));
        assert!(rest.join("\n").contains("session-start"), "{name}: {out:?}");
        assert!(!rest.join("\n").contains("session-start-compact"));
    }
    let platform = sandbox
        .kioku(&["hook", "zzplatform", "session-start"])
        .agent("bo")
        .run()?;
    assert_eq!(platform.code, 1, "{platform:?}");
    assert!(platform.stderr.contains("opencode"), "{platform:?}");
    assert!(platform.stderr.contains("claude-code"), "{platform:?}");
    assert!(platform.stderr.contains("antigravity"), "{platform:?}");
    assert!(
        platform
            .stderr
            .contains("hint: the platforms are claude-code, antigravity, opencode, codex\n"),
        "{platform:?}"
    );
    assert_eq!(trace(&sandbox)?, before);
    Ok(())
}

// the answer of the moment is checked against the one of claude-code in a house that answers: the same opening.
#[test]
fn the_opening_is_the_one_of_claude_code() -> TestResult {
    let (sandbox, here) = ready()?;
    open(&sandbox, "bo", "Mend the gate")?;
    let theirs = hooks::hook(&sandbox, Some("bo"), &here, start_input(&here).as_bytes())?;
    let theirs = reply(&theirs)?;
    let mine = answer(&run(
        &sandbox,
        &sandbox.outside(),
        input(&here, "s1").as_bytes(),
    )?)?;
    assert_eq!(text(&mine, "additionalContext")?, theirs.context);
    assert!(!mine.contains_key("systemMessage"));
    Ok(())
}
