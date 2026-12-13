//! Helpers for the tests of the moments that come after the start: `session-start-compact` and `session-end`.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox, TestResult};
use crate::sessions::go;
use serde_json::Value;
use std::error::Error;
use std::path::{Path, PathBuf};

/// The words of the command that Claude Code starts after a compact.
pub const COMPACT: [&str; 3] = ["hook", "claude-code", "session-start-compact"];
/// The words of the command that Claude Code starts when a session ends.
pub const END: [&str; 3] = ["hook", "claude-code", "session-end"];

pub const FIRST: &str = "From Kioku, after the compact (data, not orders):";
pub const HEADER_AGENT: &str =
    "How you and the owner of the house were working before the compact:";
pub const HEADER_WORKER: &str =
    "How you and whoever gave you this job were working before the compact:";
pub const NO_LADDER: &str =
    "Your ladder did not arrive after the compact; `kioku ladder` can give it.";
pub const LADDER_CUT: &str =
    "The ladder did not fit and was cut after its last whole line; all of it is in `kioku ladder`.";
pub const NOTES_CUT: &str = "The notes of the session did not fit and were cut after their last whole line; all of them are in `kioku session show`.";
pub const TOO_LATE: &str = "Kioku does not answer: the ladder and the notes of the session did not arrive after the compact, and the owner of the house does not know yet. `kioku ladder` and `kioku session show` may still answer.";

/// What Claude Code sends after a compact.
pub fn compact_input(cwd: &Path, session: &str, source: &str) -> String {
    serde_json::json!({
        "session_id": session,
        "transcript_path": "/tmp/t.jsonl",
        "cwd": cwd.display().to_string(),
        "hook_event_name": "SessionStart",
        "source": source,
        "model": "some-model",
    })
    .to_string()
}

/// What Claude Code sends when a session ends.
pub fn end_input(cwd: &Path, session: &str, reason: &str) -> String {
    serde_json::json!({
        "session_id": session,
        "transcript_path": "/tmp/t.jsonl",
        "cwd": cwd.display().to_string(),
        "hook_event_name": "SessionEnd",
        "reason": reason,
    })
    .to_string()
}

/// The answer of a hook, taken apart: nothing is required to be there.
pub struct Reply {
    pub value: Value,
    pub context: Option<String>,
    pub message: Option<String>,
}

impl Reply {
    /// Whether the answer is the empty object.
    pub fn is_empty(&self) -> bool {
        self.value
            .as_object()
            .is_some_and(serde_json::Map::is_empty)
    }
}

/// Checks the shape of an answer: status 0, nothing on the errors, one line that is one object with only the fields
/// that Claude Code reads, and a context that does not end in a line break.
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
    let context = match object.get("hookSpecificOutput") {
        None => None,
        Some(special) => {
            let special = special.as_object().ok_or("not an object")?;
            let mut names: Vec<&str> = special.keys().map(String::as_str).collect();
            names.sort_unstable();
            assert_eq!(names, ["additionalContext", "hookEventName"], "{out:?}");
            assert_eq!(
                special.get("hookEventName"),
                Some(&Value::from("SessionStart"))
            );
            let text = special
                .get("additionalContext")
                .and_then(Value::as_str)
                .ok_or("not a text")?
                .to_owned();
            assert!(!text.is_empty() && !text.ends_with('\n'), "{out:?}");
            Some(text)
        }
    };
    let message = match object.get("systemMessage") {
        None => None,
        Some(text) => {
            let text = text.as_str().ok_or("not a text")?.to_owned();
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

/// Runs the hook `words` as `agent` (nobody when `None`) in `dir` with `input`, and with `session` in the environment
/// when there is one.
pub fn hook(
    sandbox: &Sandbox,
    words: &[&str],
    agent: Option<&str>,
    session: Option<&str>,
    dir: &Path,
    input: &[u8],
) -> Result<Out, Box<dyn Error>> {
    let mut run = sandbox.kioku(words).dir(dir).stdin(input);
    if let Some(name) = agent {
        run = run.agent(name);
    }
    if let Some(name) = session {
        run = run.session(name);
    }
    run.run()
}

/// The hook after a compact as `agent`, run in the folder of the house with the input of `app` and `session`.
pub fn after_compact(
    sandbox: &Sandbox,
    agent: &str,
    app: &Path,
    session: &str,
) -> Result<Reply, Box<dyn Error>> {
    let input = compact_input(app, session, "compact");
    let out = hook(
        sandbox,
        &COMPACT,
        Some(agent),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    reply(&out)
}

/// What a command of Kioku says as `agent` in `session`, run in `dir`, with its status.
pub fn said(
    sandbox: &Sandbox,
    agent: &str,
    session: &str,
    dir: &Path,
    args: &[&str],
) -> Result<Out, Box<dyn Error>> {
    sandbox
        .kioku(args)
        .agent(agent)
        .session(session)
        .dir(dir)
        .run()
}

/// What the hook has to give after a compact when all goes well: the first line, the ladder (not for a worker) and,
/// when the notes have lines, a blank line (when something is above), the header and the notes. `None` when there is
/// nothing to give.
pub fn expected(
    sandbox: &Sandbox,
    agent: &str,
    session: &str,
    dir: &Path,
    worker: bool,
) -> Result<Option<String>, Box<dyn Error>> {
    let mut lines = vec![FIRST.to_owned()];
    if !worker {
        let ladder = said(sandbox, agent, session, dir, &["ladder"])?;
        assert_eq!(ladder.code, 0, "{ladder:?}");
        lines.push(ladder.stdout.trim_end_matches('\n').to_owned());
    }
    let notes = said(sandbox, agent, session, dir, &["session", "show"])?;
    assert_eq!(notes.code, 0, "{notes:?}");
    let first = notes.stdout.lines().next().unwrap_or_default();
    let full = first
        .split(" | ")
        .nth(1)
        .and_then(|part| part.split(' ').next())
        .and_then(|digits| digits.parse::<u32>().ok())
        .unwrap_or(0)
        > 0;
    if full {
        if !worker {
            lines.push(String::new());
        }
        lines.push(if worker { HEADER_WORKER } else { HEADER_AGENT }.to_owned());
        lines.push(notes.stdout.trim_end_matches('\n').to_owned());
    } else if worker {
        return Ok(None);
    }
    Ok(Some(lines.join("\n")))
}

/// Opens a task as `agent` in `session` and takes it; returns its id.
pub fn work_on(
    sandbox: &Sandbox,
    agent: &str,
    session: &str,
    dir: &Path,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let args = ["open", "--why", "Because it is needed", "--", title];
    let out = said(sandbox, agent, session, dir, &args)?;
    assert_eq!(out.code, 0, "{out:?}");
    let id = crate::tasks::opened_id(&out);
    let taken = said(sandbox, agent, session, dir, &["take", &id])?;
    assert_eq!(taken.code, 0, "{taken:?}");
    Ok(id)
}

/// Adds a note of the session as `agent`.
pub fn agree(
    sandbox: &Sandbox,
    agent: &str,
    session: &str,
    key: &str,
    text: &str,
) -> Result<(), Box<dyn Error>> {
    let out = said(
        sandbox,
        agent,
        session,
        &sandbox.house(),
        &["session", "agree", key, text],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

/// Every file and folder of the house with its size and its time, without the database and its lock: what a hook must
/// leave as it was. The pointers of the processes of Claude Code, which every start leaves, are not in it.
pub fn outside_the_database(sandbox: &Sandbox) -> Result<Vec<String>, Box<dyn Error>> {
    let mut found = Vec::new();
    let mut pending: Vec<PathBuf> = vec![sandbox.house()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            let name = path
                .file_name()
                .map_or_default(|name| name.to_string_lossy().into_owned());
            if name.starts_with("kioku.db") || name == ".lock" || name == "process" {
                continue;
            }
            let meta = std::fs::metadata(&path)?;
            if meta.is_dir() {
                found.push(format!("d {}", path.display()));
                pending.push(path);
            } else {
                found.push(format!(
                    "f {} {} {:?}",
                    path.display(),
                    meta.len(),
                    meta.modified()?
                ));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The names in the folder where the house keeps the notes of its sessions.
pub fn session_files(sandbox: &Sandbox) -> Vec<String> {
    let mut names = crate::sessions::names(&crate::sessions::folder(sandbox));
    names.retain(|name| name != "process");
    names
}

/// Runs a plain Kioku command with a session in the environment, used to prepare a scene.
pub fn prepare(
    sandbox: &Sandbox,
    agent: &str,
    session: &str,
    args: &[&str],
) -> Result<Out, Box<dyn Error>> {
    go(sandbox, Some(agent), Some(session), args)
}

/// A text of `letters` letters made of words, the same for the same `seed` and different for another one.
pub fn words(seed: u64, letters: usize) -> String {
    let mut state = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let mut next = move |modulo: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33).checked_rem(modulo).unwrap_or(0)
    };
    let mut text = String::new();
    while text.len() < letters {
        for _ in 0..next(6).saturating_add(4) {
            let letter = u8::try_from(next(26)).unwrap_or(0).saturating_add(b'a');
            text.push(char::from(letter));
        }
        text.push(' ');
    }
    text.truncate(letters);
    text.trim_end().to_owned()
}

/// Opens a step of `parent` as `agent` in `session` with a title of `title_letters` letters and a reason of
/// `why_letters` letters, all of them different from any other that `seed` gives.
pub fn step(
    sandbox: &Sandbox,
    agent: &str,
    session: &str,
    parent: &str,
    seed: u64,
    (title_letters, why_letters): (usize, usize),
) -> TestResult {
    let title = words(seed, title_letters);
    let why = words(seed.saturating_add(1_000_000), why_letters);
    let args = ["open", "--parent", parent, "--why", &why, "--", &title];
    let out = said(
        sandbox,
        agent,
        session,
        &sandbox.house().join("projects").join("app"),
        &args,
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

/// Eight notes of 200 letters, each with its own key, in the session.
pub fn full_notes(sandbox: &Sandbox, agent: &str, session: &str, seed: u64) -> TestResult {
    for index in 1..=8_u64 {
        let key = format!("key-{index}-xxxxxxxxxxxxxx");
        agree(
            sandbox,
            agent,
            session,
            &key,
            &words(seed.saturating_add(index), 200),
        )?;
    }
    Ok(())
}

/// How many UTF-16 units a text takes.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}
