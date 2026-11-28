//! Helpers for the tests that move tasks and put them in order, by running the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::tasks::{opened_id, run, wording};
use std::error::Error;

/// Opens a task as `agent` in the drawer `drawer` and checks that it was opened; returns its id.
pub fn open_in(
    sandbox: &Sandbox,
    agent: &str,
    drawer: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let out = run(
        sandbox,
        agent,
        &[
            "open",
            "--drawer",
            drawer,
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(opened_id(&out))
}

/// Saves a memory of kind lesson in a task as `agent` and checks that it was saved.
pub fn save_in(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    title: &str,
) -> Result<(), Box<dyn Error>> {
    let out = run(
        sandbox,
        agent,
        &[
            "save", "--task", task, "--kind", "lesson", "--", title, "A body",
        ],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

/// What a refusal must not change besides what `wording` covers: the parent of every task and every order.
pub fn tree(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    let raw = sandbox.raw()?;
    let text: String = raw.query_row(
        "SELECT coalesce((SELECT group_concat(id || '<' || coalesce(parent, '-') || '@' || drawer, ',') \
         FROM (SELECT * FROM task ORDER BY id)), '') || '/' || \
         coalesce((SELECT group_concat(task || '>' || earlier, ',') FROM (SELECT * FROM task_after ORDER BY id)), '') \
         || '/' || (SELECT count(*) FROM task_move)",
        [],
        |row| row.get(0),
    )?;
    Ok(text)
}

/// Runs the program as `agent`, checks that it was refused with `code` and that it left nothing written, not even the
/// parent of a task or an order, and returns what it said.
pub fn rejected(
    sandbox: &Sandbox,
    agent: &str,
    code: i32,
    args: &[&str],
) -> Result<Out, Box<dyn Error>> {
    let (words, shape) = (wording(sandbox)?, tree(sandbox)?);
    let out = run(sandbox, agent, args)?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    assert_eq!(wording(sandbox)?, words, "{args:?} left something written");
    assert_eq!(tree(sandbox)?, shape, "{args:?} left a parent or an order");
    Ok(out)
}
