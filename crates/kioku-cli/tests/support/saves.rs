//! Helpers for the tests of the door of saving into a task.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::tasks::{run, text};
use std::error::Error;

/// Invented words that are not in any language: `w("ka", 1, 3)` is `ka01 ka02 ka03`.
pub fn w(prefix: &str, from: u32, to: u32) -> String {
    (from..=to)
        .map(|n| format!("{prefix}{n:02}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Runs `kioku save --task` as `agent`, with the given flags before the title and the body.
pub fn save(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    flags: &[&str],
    title: &str,
    body: &str,
) -> Result<Out, Box<dyn Error>> {
    let mut args = vec!["save", "--task", task, "--kind", "lesson"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--", title, body]);
    run(sandbox, agent, &args)
}

/// The number of a memory in the answer `saved #<n> | ...`.
pub fn number(out: &Out) -> i64 {
    out.stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(-1)
}

/// Saves into a task, checks that it was saved and returns the number of the memory.
pub fn saved(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    flags: &[&str],
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn Error>> {
    let out = save(sandbox, agent, task, flags, title, body)?;
    assert_eq!(out.code, 0, "{title}: {out:?}");
    assert!(out.stderr.is_empty(), "{title}: {out:?}");
    Ok(number(&out))
}

/// Saves into a task past the door, with the ticket of the stop when it stops, and returns the number of the memory.
pub fn saved_anyway(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn Error>> {
    let out = sandbox
        .kioku(&[
            "save", "--task", task, "--kind", "lesson", "--", title, body,
        ])
        .agent(agent)
        .past_the_door()?;
    assert_eq!(out.code, 0, "{title}: {out:?}");
    Ok(number(&out))
}

/// The ticket that the last line of a stop gives.
pub fn ticket(out: &Out) -> String {
    out.stdout
        .lines()
        .last()
        .and_then(|line| {
            line.strip_prefix("if it is another matter, repeat the command with --new ")
        })
        .unwrap_or_default()
        .to_owned()
}

/// Saves into a task and checks that the door stopped it: code 4, the answer on the standard output and nothing on
/// the error output, nothing written.
pub fn stopped(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    title: &str,
    body: &str,
) -> Result<Out, Box<dyn Error>> {
    let before = everything(sandbox)?;
    let out = save(sandbox, agent, task, &[], title, body)?;
    assert_eq!(out.code, 4, "{title}: {out:?}");
    assert_eq!(out.stderr, "", "{title}: {out:?}");
    assert_eq!(
        everything(sandbox)?,
        before,
        "{title} left something written"
    );
    Ok(out)
}

/// Saves into a task and checks that the door let it pass.
pub fn passes(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn Error>> {
    let out = save(sandbox, agent, task, &[], title, body)?;
    assert_eq!(out.code, 0, "{title}: {out:?}");
    assert!(!out.all().contains("stopped"), "{title}: {out:?}");
    Ok(number(&out))
}

/// What a stop must not change: every memory with its state, the events, the tasks and the setting.
pub fn everything(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    text(
        sandbox,
        "SELECT (SELECT count(*) FROM memory) || '|' || (SELECT count(*) FROM event) || '|' || \
         (SELECT count(*) FROM jot) || '|' || (SELECT count(*) FROM task) || '|' || \
         (SELECT count(*) FROM memory_fts) || '|' || \
         coalesce((SELECT group_concat(id || state || owner || title, ';') FROM memory), '') || '|' || \
         (SELECT value FROM meta WHERE key = 'language')",
    )
}

/// Sets the language of the house as the owner.
pub fn language(sandbox: &Sandbox, value: &str) -> Result<(), Box<dyn Error>> {
    let set = sandbox.kioku(&["admin", "language", value]).run()?;
    assert_eq!(set.code, 0, "{set:?}");
    Ok(())
}

/// The lines of the answer of a stop that show a memory.
pub fn memory_lines(out: &Out) -> Vec<&str> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with("  does it correct #"))
        .collect()
}
