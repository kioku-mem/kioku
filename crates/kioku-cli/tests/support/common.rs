//! Helpers for the tests of common areas that run the executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use std::error::Error;
use std::path::{Path, PathBuf};

pub type Res<T> = Result<T, Box<dyn Error>>;

/// A house with the owner `pat`, the agents `ana` and `bo`, the worker `wil`, and `tim`, who is tied to `motos`. The
/// drawers `motos` and `bikes` hang from the folder `clients`; `shop` and `old` (under `clients-old`) do not.
pub struct World {
    pub sandbox: Sandbox,
    pub motos: PathBuf,
    pub bikes: PathBuf,
    pub shop: PathBuf,
}

pub fn world() -> Res<World> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "wil:worker"])?;
    let motos = sandbox.add_drawer("motos", "clients/motos")?;
    let bikes = sandbox.add_drawer("bikes", "clients/bikes")?;
    let shop = sandbox.add_drawer("shop", "shop")?;
    sandbox.add_drawer("old", "clients-old/yard")?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tim", "--drawer", "motos"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    Ok(World {
        sandbox,
        motos,
        bikes,
        shop,
    })
}

/// Runs the program as `who` (nobody for the person at the terminal) in `dir` (the house when none) and checks the
/// exit status. A `save` that has to succeed goes past the door of saving with the ticket of its stop.
pub fn go(
    sandbox: &Sandbox,
    who: Option<&str>,
    dir: Option<&Path>,
    code: i32,
    args: &[&str],
) -> Res<Out> {
    let mut run = sandbox.kioku(args);
    if let Some(who) = who {
        run = run.agent(who);
    }
    if let Some(dir) = dir {
        run = run.dir(dir);
    }
    let out = if code == 0 && args.first() == Some(&"save") {
        run.past_the_door()?
    } else {
        run.run()?
    };
    assert_eq!(out.code, code, "kioku {args:?} as {who:?}: {out:?}");
    Ok(out)
}

/// The owner at the terminal runs a command that has to succeed.
pub fn owner(sandbox: &Sandbox, args: &[&str]) -> Res<Out> {
    go(sandbox, None, None, 0, args)
}

/// The owner at the terminal runs a command that has to be refused with `code`; the message says `words`.
pub fn owner_refused(sandbox: &Sandbox, code: i32, args: &[&str], words: &[&str]) -> Res<Out> {
    let out = go(sandbox, None, None, code, args)?;
    for word in words {
        assert!(out.all().contains(word), "{args:?} lacks {word}: {out:?}");
    }
    Ok(out)
}

fn id_of(out: &Out) -> String {
    out.stdout
        .strip_prefix("opened ")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned()
}

/// Opens an area as `ana` in `dir` and returns its id.
pub fn area(sandbox: &Sandbox, dir: Option<&Path>, title: &str, name: &str) -> Res<String> {
    let out = go(
        sandbox,
        Some("ana"),
        dir,
        0,
        &["open", "--area", title, "--name", name, "--why", "x"],
    )?;
    Ok(id_of(&out))
}

/// Opens a task under `parent` as `ana` and returns its id.
pub fn child(sandbox: &Sandbox, parent: &str, title: &str) -> Res<String> {
    let out = go(
        sandbox,
        Some("ana"),
        None,
        0,
        &["open", "--parent", parent, "--why", "x", "--", title],
    )?;
    Ok(id_of(&out))
}

/// Saves a lesson in a task as `ana` and returns its number.
pub fn lesson(sandbox: &Sandbox, task: &str, title: &str, body: &str) -> Res<String> {
    let out = go(
        sandbox,
        Some("ana"),
        None,
        0,
        &[
            "save", "--task", task, "--kind", "lesson", "--", title, body,
        ],
    )?;
    Ok(out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned())
}

/// The ids of the areas that `kioku common` shows for a drawer, as one text, and the first line.
pub fn seen(sandbox: &Sandbox, who: &str, drawer: &str) -> Res<(String, Vec<String>)> {
    let out = go(sandbox, Some(who), None, 0, &["common", "--drawer", drawer])?;
    let mut lines = out.stdout.lines();
    let first = lines.next().unwrap_or_default().to_owned();
    let ids = lines
        .map(|line| line.split(' ').next().unwrap_or_default().to_owned())
        .collect();
    Ok((first, ids))
}

/// Checks that an area is common to the drawer, and that these are all the areas that are.
pub fn is_common(sandbox: &Sandbox, drawer: &str, wanted: &[&str]) -> Res<()> {
    let (first, mut ids) = seen(sandbox, "ana", drawer)?;
    ids.sort();
    let mut wanted: Vec<String> = wanted.iter().map(|id| (*id).to_owned()).collect();
    wanted.sort();
    assert_eq!(ids, wanted, "common to {drawer}");
    let count = if wanted.is_empty() {
        "none".to_owned()
    } else {
        wanted.len().to_string()
    };
    assert_eq!(first, format!("drawer {drawer}: common areas: {count}"));
    Ok(())
}

/// How much the database holds that a refused command must not touch, as one text.
pub fn snapshot(sandbox: &Sandbox) -> Res<String> {
    let raw = sandbox.raw()?;
    Ok(raw.query_row(
        "SELECT (SELECT count(*) FROM common_area) || ' ' || (SELECT count(*) FROM event) || ' ' || (SELECT count(*) FROM task) || ' ' || (SELECT count(*) FROM memory)",
        [],
        |row| row.get(0),
    )?)
}

/// Opens a task as `ana` in the drawer of `dir` and returns its id.
pub fn open_in(sandbox: &Sandbox, dir: &Path, title: &str) -> Res<String> {
    let out = go(
        sandbox,
        Some("ana"),
        Some(dir),
        0,
        &["open", "--why", "x", "--", title],
    )?;
    Ok(id_of(&out))
}

/// Saves a loose lesson as `ana` in the drawer of `dir`.
pub fn loose(sandbox: &Sandbox, dir: &Path, title: &str, body: &str) -> Res<()> {
    let out = sandbox
        .kioku(&["save", "--kind", "lesson", "--", title, body])
        .agent("ana")
        .dir(dir)
        .past_the_door()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

/// The opening of the drawer of `dir` as `who` reads it, one text.
pub fn brief(sandbox: &Sandbox, who: &str, dir: &Path) -> Res<String> {
    Ok(go(sandbox, Some(who), Some(dir), 0, &["brief"])?.stdout)
}

/// The lines of the section `name:` of an opening, the ones that begin with two spaces after it.
pub fn section(text: &str, name: &str) -> Vec<String> {
    let head = format!("{name}:");
    text.lines()
        .skip_while(|line| *line != head)
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .map(str::to_owned)
        .collect()
}
