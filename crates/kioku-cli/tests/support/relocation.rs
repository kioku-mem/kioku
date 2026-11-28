//! Helpers for the tests of relocations, by running the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use crate::placing::tree;
use crate::tasks::{run, wording};
use rusqlite::types::Value;
use std::error::Error;

/// A house with the owner `pat`, the agents `ana` and `bo`, the worker `wil` and `tia`, tied to the drawer `app`, and
/// the drawers `app`, `dos` and `tres` (with the alias `tr`).
pub fn house() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;
    sandbox.add_drawer("app", "projects/app")?;
    sandbox.add_drawer("dos", "projects/dos")?;
    sandbox.add_drawer("tres", "projects/tres")?;
    let alias = sandbox
        .kioku(&["admin", "drawer", "alias", "tres", "tr"])
        .run()?;
    assert_eq!(alias.code, 0, "{alias:?}");
    let tied = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    Ok(sandbox)
}

/// What a query that gives one cell says, as text: a number as its digits and a null as `-`.
pub fn text(sandbox: &Sandbox, sql: &str) -> Result<String, Box<dyn Error>> {
    let value: Value = sandbox.raw()?.query_row(sql, [], |row| row.get(0))?;
    Ok(match value {
        Value::Null => "-".to_owned(),
        Value::Integer(number) => number.to_string(),
        Value::Text(words) => words,
        other => return Err(format!("a cell that is not text or a number: {other:?}").into()),
    })
}

/// The owner runs the program with no agent declared.
pub fn owner(sandbox: &Sandbox, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    sandbox.kioku(args).run()
}

/// The owner runs the program and the exit code is the one wanted.
pub fn owner_says(sandbox: &Sandbox, code: i32, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let out = owner(sandbox, args)?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    Ok(out)
}

/// What a refusal must not change: everything `wording` and `tree` cover, the drawer of every memory and every jot, and
/// how many relocations and rows there are.
pub fn photo(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    Ok(format!(
        "{} | {} | {}",
        wording(sandbox)?,
        tree(sandbox)?,
        text(
            sandbox,
            "SELECT (SELECT count(*) FROM relocation) || ' ' || (SELECT count(*) FROM relocation_row) || ' ' || \
             coalesce((SELECT group_concat(id || '@' || drawer, ',') FROM (SELECT * FROM memory ORDER BY id)), '') || ' ' || \
             coalesce((SELECT group_concat(id || '@' || drawer, ',') FROM (SELECT * FROM jot ORDER BY id)), '')"
        )?
    ))
}

/// The owner asks for a relocation as a dry run and then for real; both are refused with `code`, the message holds
/// `says`, and nothing is written either time.
pub fn refused_both_ways(
    sandbox: &Sandbox,
    code: i32,
    says: &str,
    args: &[&str],
) -> Result<(), Box<dyn Error>> {
    let before = photo(sandbox)?;
    for yes in [false, true] {
        let mut full = args.to_vec();
        if yes {
            full.push("--yes");
        }
        let out = owner(sandbox, &full)?;
        assert_eq!(out.code, code, "{full:?}: {out:?}");
        assert!(
            out.all().contains(says),
            "{full:?} must say {says}: {out:?}"
        );
        assert_eq!(photo(sandbox)?, before, "{full:?} left something written");
    }
    Ok(())
}

/// Runs the program as `agent`.
pub fn as_agent(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    run(sandbox, agent, args)
}
