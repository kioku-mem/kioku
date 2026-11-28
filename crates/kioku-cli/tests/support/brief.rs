//! Helpers for the tests of `kioku brief`, which run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::tasks::{opened_id, said};
use std::error::Error;
use std::path::Path;

/// The lines of what a command said.
pub fn lines(out: &Out) -> Vec<&str> {
    out.stdout.lines().collect()
}

/// The lines that hang, indented by two spaces, from the line `header`.
pub fn section<'a>(out: &'a Out, header: &str) -> Vec<&'a str> {
    let mut found = false;
    let mut rows = Vec::new();
    for line in out.stdout.lines() {
        if line == header {
            found = true;
        } else if found && line.starts_with("  ") {
            rows.push(line);
        } else if found {
            break;
        }
    }
    rows
}

/// Runs `kioku brief` as `agent` in `dir`.
pub fn brief_in(
    sandbox: &Sandbox,
    agent: &str,
    dir: &Path,
    args: &[&str],
) -> Result<Out, Box<dyn Error>> {
    let mut all = vec!["brief"];
    all.extend_from_slice(args);
    sandbox.kioku(&all).agent(agent).dir(dir).run()
}

/// Runs `kioku brief` as `agent` in the folder of the house and checks that it ended well.
pub fn brief(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let out = brief_in(sandbox, agent, &sandbox.house(), args)?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(out)
}

/// How many UTF-16 units a text takes: the way a hook counts it.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Checks the shape every brief keeps: at most `max_lines` lines of at most 160 units, 10000 units in all, and not
/// one control character besides the line breaks.
pub fn assert_fits(out: &Out, max_lines: usize) {
    assert!(out.stdout.lines().count() <= max_lines, "{}", out.stdout);
    assert!(units(&out.stdout) <= 10_000, "{}", out.stdout);
    for line in out.stdout.lines() {
        assert!(units(line) <= 160, "{} units: {line}", units(line));
    }
    assert!(
        !out.stdout.chars().any(|c| c.is_control() && c != '\n'),
        "{}",
        out.stdout
    );
}

/// The UTC day that is `ago` days before today, as the database tells it.
pub fn day(sandbox: &Sandbox, ago: i64) -> Result<String, Box<dyn Error>> {
    Ok(sandbox.raw()?.query_row(
        &format!("SELECT strftime('%Y-%m-%d', 'now', '-{ago} days')"),
        [],
        |row| row.get(0),
    )?)
}

/// Every row and word a read must not change: counts of the tables a brief could touch.
pub fn trace(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT (SELECT count(*) FROM memory) || ' ' || (SELECT count(*) FROM event) || ' ' || \
         (SELECT count(*) FROM task) || ' ' || (SELECT count(*) FROM task_note) || ' ' || (SELECT count(*) FROM jot) \
         || ' ' || coalesce((SELECT group_concat(name || '=' || seq, ',') FROM (SELECT name, seq FROM sqlite_sequence ORDER BY name)), '')",
        [],
        |row| row.get(0),
    )?)
}

/// Registers agents that hold work: an agent holds one active task at a time in a drawer.
pub fn agents(sandbox: &Sandbox, names: &[&str]) -> Result<(), Box<dyn Error>> {
    for name in names {
        let added = sandbox.kioku(&["admin", "agent", "add", name]).run()?;
        assert_eq!(added.code, 0, "{added:?}");
    }
    Ok(())
}

/// Opens a task of the owner as `agent` in `drawer` and returns its id.
pub fn for_owner(
    sandbox: &Sandbox,
    agent: &str,
    drawer: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let out = said(
        sandbox,
        agent,
        0,
        &[
            "open",
            "--for",
            "owner",
            "--drawer",
            drawer,
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

/// Closes a task of the owner as done with the phrase of the owner.
pub fn close_ok(
    sandbox: &Sandbox,
    agent: &str,
    id: &str,
    phrase: &str,
) -> Result<(), Box<dyn Error>> {
    said(
        sandbox,
        agent,
        0,
        &[
            "close",
            id,
            "--done",
            "--reason",
            "The owner said so",
            "--ok",
            phrase,
        ],
    )?;
    Ok(())
}

/// Moves the closing of a task `days` days into the past.
pub fn age_closing(sandbox: &Sandbox, id: &str, days: i64) -> Result<(), Box<dyn Error>> {
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS task_step_keep")?;
    raw.execute(
        &format!(
            "UPDATE task_step SET at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{days} days') \
             WHERE task = ?1 AND action = 'close'"
        ),
        [id],
    )?;
    Ok(())
}

/// Opens an area of `drawer` with its short name and returns its id.
pub fn area(
    sandbox: &Sandbox,
    drawer: &str,
    title: &str,
    name: &str,
) -> Result<String, Box<dyn Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            title,
            "--name",
            name,
            "--drawer",
            drawer,
            "--why",
            "Because it is needed",
        ],
    )?;
    Ok(opened_id(&out))
}

/// Opens a task of `drawer` that hangs from `parent` and returns its id.
pub fn hung(
    sandbox: &Sandbox,
    agent: &str,
    drawer: &str,
    parent: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let out = said(
        sandbox,
        agent,
        0,
        &[
            "open",
            "--drawer",
            drawer,
            "--parent",
            parent,
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

/// The ids of the rows that hang, indented by two spaces, from the line `header`, in the order they come.
pub fn ids(out: &Out, header: &str) -> Vec<String> {
    section(out, header)
        .iter()
        .filter_map(|row| {
            let mut words = row.trim_start().split(' ');
            let first = words.next()?;
            if first.starts_with('[') {
                words.next()
            } else {
                Some(first)
            }
        })
        .filter(|word| !word.is_empty() && *word != "and")
        .map(str::to_owned)
        .collect()
}

/// The ids that a list shows, one for each line that starts with one, sorted.
pub fn listed(out: &Out) -> Vec<String> {
    let mut found: Vec<String> = out
        .stdout
        .lines()
        .filter_map(|line| line.split(" | ").next())
        .filter(|word| {
            word.rsplit_once('-').is_some_and(|(drawer, tail)| {
                !drawer.is_empty()
                    && tail.len() == 4
                    && word.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'
                    })
            })
        })
        .map(str::to_owned)
        .collect();
    found.sort();
    found
}
