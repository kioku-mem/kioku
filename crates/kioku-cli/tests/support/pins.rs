//! Helpers for the tests of pinned memories that run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::Sandbox;
use crate::tasks::{run, said_past_the_door, text};
use std::error::Error;

/// Saves a memory as `agent` in the drawer given (the house folder when empty) and returns its number.
pub fn save_in(
    sandbox: &Sandbox,
    agent: &str,
    drawer: &str,
    title: &str,
) -> Result<i64, Box<dyn Error>> {
    let mut args = vec!["save", "--kind", "lesson"];
    if !drawer.is_empty() {
        args.extend(["--drawer", drawer]);
    }
    args.extend(["--", title, "A rule worth keeping"]);
    let out = said_past_the_door(sandbox, agent, &args)?;
    let number = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or("no number in the answer")?;
    Ok(number)
}

/// Saves a memory as `agent` in the house folder and returns its number.
pub fn save(sandbox: &Sandbox, agent: &str, title: &str) -> Result<i64, Box<dyn Error>> {
    save_in(sandbox, agent, "", title)
}

/// What a refusal must not change: the pins and the events, and for each pin where it lives.
pub fn pinned(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    text(
        sandbox,
        "SELECT (SELECT count(*) FROM pin) || ' ' || (SELECT count(*) FROM event) || ' ' || \
         coalesce((SELECT group_concat(memory || '~' || paper || '~' || agent, ';') FROM (SELECT * FROM pin ORDER BY id)), '')",
    )
}

/// Runs the program as `agent`, checks that it was refused with `code` and that it left no pin and no event
/// written, and returns everything it said.
pub fn refused_pin(
    sandbox: &Sandbox,
    agent: &str,
    code: i32,
    args: &[&str],
) -> Result<String, Box<dyn Error>> {
    let before = pinned(sandbox)?;
    let out = run(sandbox, agent, args)?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    assert_eq!(pinned(sandbox)?, before, "{args:?} left something written");
    Ok(out.all())
}
