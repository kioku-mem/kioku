//! Helpers for the tests of `kioku duplicates` and `kioku review`, which only read.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::tasks::{opened_id, run, said, said_past_the_door};
use rusqlite::types::Value;
use std::error::Error;
use std::fmt::Write as _;

/// Every row of every table of the database, as one text: what a command that only reads must leave as it was.
pub fn whole_house(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    let raw = sandbox.raw()?;
    let mut tables = raw.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let names: Vec<String> = tables
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut text = String::new();
    for name in names {
        let mut rows: Vec<String> = Vec::new();
        let mut select = raw.prepare(&format!("SELECT * FROM \"{name}\""))?;
        let columns = select.column_count();
        let mut found = select.query([])?;
        while let Some(row) = found.next()? {
            let mut line = String::new();
            for column in 0..columns {
                let value: Value = row.get(column)?;
                write!(line, "{value:?}|")?;
            }
            rows.push(line);
        }
        rows.sort();
        writeln!(text, "{name}\n{}", rows.join("\n"))?;
    }
    Ok(text)
}

/// Runs the program as `agent`, checks the exit code and that nothing in the database changed, and returns what it
/// said.
pub fn read(
    sandbox: &Sandbox,
    agent: &str,
    code: i32,
    args: &[&str],
) -> Result<Out, Box<dyn Error>> {
    let before = whole_house(sandbox)?;
    let out = run(sandbox, agent, args)?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    assert_eq!(
        whole_house(sandbox)?,
        before,
        "{args:?} changed the database"
    );
    Ok(out)
}

/// Saves a memory as `agent` in the drawer given (the house folder when empty) and returns its number.
pub fn memory(
    sandbox: &Sandbox,
    agent: &str,
    drawer: &str,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn Error>> {
    let mut args = vec!["save", "--kind", "lesson"];
    if !drawer.is_empty() {
        args.extend(["--drawer", drawer]);
    }
    args.extend(["--", title, body]);
    let out = said_past_the_door(sandbox, agent, &args)?;
    out.stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| "no number in the answer".into())
}

/// Two memories with the same title and body, saved by `ana` and by `bo` in the drawer given (the house folder when
/// empty): their numbers.
pub fn pair(
    sandbox: &Sandbox,
    drawer: &str,
    title: &str,
    body: &str,
) -> Result<(i64, i64), Box<dyn Error>> {
    Ok((
        memory(sandbox, "ana", drawer, title, body)?,
        memory(sandbox, "bo", drawer, title, body)?,
    ))
}

/// Opens a task of the drawer given (the house folder when empty) with `--new`, so that no door stops it, and
/// returns its id.
pub fn task(
    sandbox: &Sandbox,
    agent: &str,
    drawer: &str,
    parent: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let mut args = vec!["open", "--new", "--why", "Because it is needed"];
    if !drawer.is_empty() {
        args.extend(["--drawer", drawer]);
    }
    if !parent.is_empty() {
        args.extend(["--parent", parent]);
    }
    args.extend(["--", title]);
    let out = said(sandbox, agent, 0, &args)?;
    Ok(opened_id(&out))
}

/// The lines of an answer.
pub fn lines(out: &Out) -> Vec<String> {
    out.stdout.lines().map(str::to_owned).collect()
}

/// The paths that `kioku duplicates` gives for memories and for tasks.
pub const MEMORIES_PATH: &str = "if they say the same, merge them: kioku supersede <one> --merge <other> --reason <why> -- <title> <text>; if one is of another agent, adopt it first (kioku adopt <n>) and merge your copy";
pub const TASKS_PATH: &str = "if they are the same task, keep one and close the other: kioku close <one> --abandoned --reason <why>";

/// Sets the language of the house as the owner.
pub fn language(sandbox: &Sandbox, value: &str) -> Result<(), Box<dyn Error>> {
    let set = sandbox.kioku(&["admin", "language", value]).run()?;
    assert_eq!(set.code, 0, "{set:?}");
    Ok(())
}

/// Ties a new agent to the drawers given.
pub fn tied(sandbox: &Sandbox, name: &str, drawers: &[&str]) -> Result<(), Box<dyn Error>> {
    let mut args = vec!["admin", "agent", "add", name];
    for drawer in drawers {
        args.extend(["--drawer", drawer]);
    }
    let added = sandbox.kioku(&args).run()?;
    assert_eq!(added.code, 0, "{added:?}");
    Ok(())
}

/// The indented lines under the heading `name (` of an answer, without their indent.
pub fn section(out: &Out, name: &str) -> Vec<String> {
    let mut inside = false;
    let mut found = Vec::new();
    for line in out.stdout.lines() {
        if !line.starts_with(' ') {
            inside = line.starts_with(&format!("{name} ("));
        } else if inside {
            found.push(line.trim_start().to_owned());
        }
    }
    found
}
