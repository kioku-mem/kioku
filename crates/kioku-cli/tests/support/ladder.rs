//! Helpers for the tests of `kioku ladder`.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::sessions::go;
use std::error::Error;

/// Runs `kioku ladder` as `agent`, in `session` when there is one, for `task` when there is one.
pub fn ask(
    sandbox: &Sandbox,
    agent: &str,
    session: Option<&str>,
    task: Option<&str>,
) -> Result<Out, Box<dyn Error>> {
    match task {
        Some(task) => go(sandbox, Some(agent), session, &["ladder", task]),
        None => go(sandbox, Some(agent), session, &["ladder"]),
    }
}

/// The ladder as `ana`, which must come out well.
pub fn show(
    sandbox: &Sandbox,
    session: Option<&str>,
    task: Option<&str>,
) -> Result<Out, Box<dyn Error>> {
    let out = ask(sandbox, "ana", session, task)?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(out)
}

/// Opens a task with the reason given, under `parent` when there is one, and returns its id.
pub fn open_as(
    sandbox: &Sandbox,
    agent: &str,
    parent: Option<&str>,
    why: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let mut args = vec!["open", "--why", why];
    if let Some(parent) = parent {
        args.extend(["--parent", parent]);
    }
    args.extend(["--", title]);
    let out = go(sandbox, Some(agent), None, &args)?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(crate::tasks::opened_id(&out))
}

/// Opens a task as `ana` with a plain reason.
pub fn open_plain(
    sandbox: &Sandbox,
    parent: Option<&str>,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    open_as(sandbox, "ana", parent, "Because it is needed", title)
}

/// The number a `saved #<n> | ...` line names.
fn saved_number(out: &Out) -> i64 {
    out.stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .unwrap_or_default()
}

/// Saves a memory of `kind` in a task as `ana` and returns its number. The texts must not look like the other
/// memories of the house, or the guard of saving stops the command.
pub fn save_kind(
    sandbox: &Sandbox,
    task: &str,
    kind: &str,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn Error>> {
    let out = go(
        sandbox,
        Some("ana"),
        None,
        &["save", "--task", task, "--kind", kind, "--", title, body],
    )?;
    assert_eq!(out.code, 0, "{title}: {out:?}");
    Ok(saved_number(&out))
}

/// Saves a decision in a task as `ana` and returns its number.
pub fn decide(
    sandbox: &Sandbox,
    task: &str,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn Error>> {
    save_kind(sandbox, task, "decision", title, body)
}

/// Writes a decision of `ana` by hand with the date given, and returns its number.
pub fn decide_on(
    sandbox: &Sandbox,
    task: &str,
    title: &str,
    body: &str,
    day: &str,
) -> Result<i64, Box<dyn Error>> {
    let raw = sandbox.raw()?;
    // the database dates a memory; a test that needs an old one takes the rule away first
    raw.execute_batch("DROP TRIGGER IF EXISTS memory_dated_by_database")?;
    raw.execute(
        "INSERT INTO memory (drawer, task, kind, title, body, owner, created_at) \
         VALUES ((SELECT drawer FROM task WHERE id = ?1), ?1, 'decision', ?2, ?3, 'ana', ?4)",
        (task, title, body, format!("{day}T10:00:00.000Z")),
    )?;
    Ok(raw.last_insert_rowid())
}

/// Replaces memories of `ana` with a new decision, as `kioku supersede`, and returns its number. `also` are the
/// numbers merged with `--merge`.
pub fn replace(
    sandbox: &Sandbox,
    old: i64,
    also: &[i64],
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn Error>> {
    let old = old.to_string();
    let mut args = vec!["supersede", old.as_str()];
    let merged: Vec<String> = also.iter().map(ToString::to_string).collect();
    for number in &merged {
        args.extend(["--merge", number.as_str()]);
    }
    args.extend(["--reason", "Relabelled", "--", title, body]);
    let out = go(sandbox, Some("ana"), None, &args)?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(saved_number(&out))
}

/// How many lines of the answer hold the text.
pub fn lines_with(out: &Out, text: &str) -> usize {
    out.stdout
        .lines()
        .filter(|line| line.contains(text))
        .count()
}

/// The lines of the answer.
pub fn lines(out: &Out) -> Vec<&str> {
    out.stdout.lines().collect()
}

/// The numbers of the decisions of the answer, in the order they come.
pub fn decision_numbers(out: &Out) -> Vec<i64> {
    out.stdout
        .lines()
        .filter_map(|line| line.strip_prefix("  #"))
        .filter_map(|rest| rest.split(' ').next())
        .filter_map(|digits| digits.parse().ok())
        .collect()
}
