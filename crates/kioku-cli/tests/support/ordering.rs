//! Helpers for the tests that put tasks in order by running the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::Sandbox;
use crate::tasks::{opened_id, run, said, text};
use std::error::Error;

/// Opens a task as `agent` that goes after each of `earlier`, and checks that it was opened; returns its id.
pub fn open_after(
    sandbox: &Sandbox,
    agent: &str,
    title: &str,
    earlier: &[&str],
) -> Result<String, Box<dyn Error>> {
    let mut args = vec!["open", "--why", "Because it is needed"];
    for id in earlier {
        args.extend(["--after", id]);
    }
    args.extend(["--", title]);
    let out = run(sandbox, agent, &args)?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(opened_id(&out))
}

/// Says as `agent` that `task` goes after `earlier`, with an edit, and checks that it worked.
pub fn put_after(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    earlier: &str,
) -> Result<(), Box<dyn Error>> {
    said(
        sandbox,
        agent,
        0,
        &["edit", task, "--after", earlier, "--reason", "Goes after"],
    )?;
    Ok(())
}

/// Closes a task as abandoned and checks that it worked.
pub fn abandon(sandbox: &Sandbox, agent: &str, id: &str) -> Result<(), Box<dyn Error>> {
    said(
        sandbox,
        agent,
        0,
        &["close", id, "--abandoned", "--reason", "Not needed"],
    )?;
    Ok(())
}

/// The ids a task goes after, sorted and joined by a comma; `-` when it goes after none.
pub fn goes_after(sandbox: &Sandbox, task: &str) -> Result<String, Box<dyn Error>> {
    text(
        sandbox,
        &format!(
            "SELECT group_concat(earlier, ',') FROM (SELECT earlier FROM task_after WHERE task = '{task}' ORDER BY earlier)"
        ),
    )
}

/// The ids sorted by bytes and joined by a comma and a space.
pub fn joined(ids: &[&str]) -> String {
    let mut sorted: Vec<&str> = ids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted.join(", ")
}

/// The id the answer of an opening names.
pub fn id_of(out: &crate::harness::Out) -> String {
    opened_id(out)
}
