//! Helpers for the tests of `kioku hook`, which run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use serde_json::Value;
use std::error::Error;
use std::path::Path;

/// The words of the command that Claude Code starts when a session begins.
pub const START: [&str; 3] = ["hook", "claude-code", "session-start"];

/// The text the model reads when the house does not answer.
pub const NO_ANSWER: &str = "Kioku does not answer: this session runs without memory, and the owner of the house does not know yet. Whether something is in Kioku cannot be known today.";

/// What Claude Code sends when a session starts, with `cwd` as the folder.
pub fn start_input(cwd: &Path) -> String {
    serde_json::json!({
        "session_id": "abc123",
        "transcript_path": "/tmp/t.jsonl",
        "cwd": cwd.display().to_string(),
        "hook_event_name": "SessionStart",
        "source": "startup",
        "model": "some-model",
    })
    .to_string()
}

/// The answer of the hook, taken apart.
pub struct Reply {
    pub value: Value,
    pub context: String,
    pub message: Option<String>,
}

/// Checks the answer of a hook of the moment `session-start`: status 0, nothing on the errors, one line that is one JSON
/// object and has only the fields that Claude Code reads.
pub fn reply(out: &Out) -> Result<Reply, Box<dyn Error>> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    assert_eq!(out.stdout.matches('\n').count(), 1, "{out:?}");
    let value: Value = serde_json::from_str(&out.stdout)?;
    let object = value.as_object().ok_or("the answer is not an object")?;
    for key in object.keys() {
        assert!(
            key == "hookSpecificOutput" || key == "systemMessage",
            "{out:?}"
        );
    }
    let special = object
        .get("hookSpecificOutput")
        .and_then(Value::as_object)
        .ok_or("hookSpecificOutput is not an object")?;
    let mut names: Vec<&str> = special.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["additionalContext", "hookEventName"], "{out:?}");
    assert_eq!(
        special.get("hookEventName"),
        Some(&Value::from("SessionStart"))
    );
    let context = special
        .get("additionalContext")
        .and_then(Value::as_str)
        .ok_or("additionalContext is not a text")?
        .to_owned();
    assert!(!context.is_empty(), "{out:?}");
    assert!(!context.ends_with('\n'), "{out:?}");
    let message = match object.get("systemMessage") {
        None => None,
        Some(text) => {
            let text = text
                .as_str()
                .ok_or("systemMessage is not a text")?
                .to_owned();
            assert!(!text.is_empty(), "{out:?}");
            Some(text)
        }
    };
    Ok(Reply {
        value,
        context,
        message,
    })
}

/// Runs the hook as `agent` (nobody when `None`) in `dir` with `input` on its standard input.
pub fn hook(
    sandbox: &Sandbox,
    agent: Option<&str>,
    dir: &Path,
    input: &[u8],
) -> Result<Out, Box<dyn Error>> {
    let run = sandbox.kioku(&START).dir(dir).stdin(input);
    match agent {
        Some(name) => run.agent(name).run(),
        None => run.run(),
    }
}

/// What `kioku brief` says to `agent` in `dir`, without its last line break, and its status.
pub fn brief_of(
    sandbox: &Sandbox,
    agent: &str,
    dir: &Path,
) -> Result<(i32, String), Box<dyn Error>> {
    let out = sandbox.kioku(&["brief"]).agent(agent).dir(dir).run()?;
    let said = &out.stdout;
    Ok((out.code, said.strip_suffix('\n').unwrap_or(said).to_owned()))
}
