//! Helpers for the tests of tasks that run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use std::error::Error;
use std::path::PathBuf;

/// A house with the owner `pat`, the agents `ana` and `bo`, `kai` who may write in the personal drawer, the worker
/// `wil` and the drawer `app`, whose folder comes back.
pub fn ready() -> Result<(Sandbox, PathBuf), Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let app = sandbox.add_drawer("app", "projects/app")?;
    Ok((sandbox, app))
}

/// Runs the program as `agent` in the folder of the house.
pub fn run(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    sandbox.kioku(args).agent(agent).run()
}

/// The id a line `opened <id> | ...` names.
pub fn opened_id(out: &Out) -> String {
    out.stdout
        .strip_prefix("opened ")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned()
}

/// Opens a task as `agent` and checks that it was opened; returns its id.
pub fn open(sandbox: &Sandbox, agent: &str, title: &str) -> Result<String, Box<dyn Error>> {
    let out = run(
        sandbox,
        agent,
        &["open", "--why", "Because it is needed", "--", title],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(opened_id(&out))
}

/// Opens a child task as `agent` and checks that it was opened; returns its id.
pub fn open_child(
    sandbox: &Sandbox,
    agent: &str,
    parent: &str,
    title: &str,
) -> Result<String, Box<dyn Error>> {
    let out = run(
        sandbox,
        agent,
        &[
            "open",
            "--parent",
            parent,
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(opened_id(&out))
}

/// The state and the holder of a task, as `state holder`.
pub fn state(sandbox: &Sandbox, id: &str) -> Result<String, Box<dyn Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT state || ' ' || coalesce(holder, '-') FROM task WHERE id = ?1",
        [id],
        |row| row.get(0),
    )?)
}

/// One number from the database.
pub fn count(sandbox: &Sandbox, sql: &str) -> Result<i64, Box<dyn Error>> {
    Ok(sandbox.raw()?.query_row(sql, [], |row| row.get(0))?)
}

/// One text from the database; `-` stands for null.
pub fn text(sandbox: &Sandbox, sql: &str) -> Result<String, Box<dyn Error>> {
    let value: Option<String> = sandbox.raw()?.query_row(sql, [], |row| row.get(0))?;
    Ok(value.unwrap_or_else(|| "-".to_owned()))
}
