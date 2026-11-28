//! Helpers for the tests of `kioku brief`, which run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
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
