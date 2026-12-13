//! `kioku search <words>` also finds tasks, by their title, their reason and their notes, alive or closed, in a block
//! of their own after the memories and the jots, with a limit of their own.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult, numbers};
use std::path::Path;
use tasks::{open, ready, said};

fn found(out: &Out) -> Vec<String> {
    let mut ids: Vec<String> = out
        .stdout
        .lines()
        .filter_map(|line| {
            let (id, _) = line.split_once(" | ")?;
            let (name, tail) = id.rsplit_once('-')?;
            let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
            (tail.len() == 4
                && tail.chars().all(plain)
                && !name.is_empty()
                && name.chars().all(|c| plain(c) || c == '_'))
            .then(|| id.to_owned())
        })
        .collect();
    ids.sort();
    ids
}

fn sorted(ids: &[&String]) -> Vec<String> {
    let mut all: Vec<String> = ids.iter().map(|id| (*id).clone()).collect();
    all.sort();
    all
}

fn open_with(
    sandbox: &Sandbox,
    dir: &Path,
    agent: &str,
    args: &[&str],
) -> Result<String, Box<dyn std::error::Error>> {
    let out = sandbox.kioku(args).agent(agent).dir(dir).run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(tasks::opened_id(&out))
}

struct World {
    sandbox: Sandbox,
    fence: String,
    roof: String,
    engine: String,
    attic: String,
    valve: String,
    chore: String,
    errand: String,
}

fn world() -> Result<World, Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    let house = sandbox.house();
    let fence = open_with(
        &sandbox,
        &house,
        "ana",
        &["open", "--why", "The sigma reason", "--", "Paint the fence"],
    )?;
    let roof = open(&sandbox, "ana", "Sigma roof repair")?;
    let engine = open(&sandbox, "ana", "Tune the engine")?;
    said(
        &sandbox,
        "ana",
        0,
        &["note", &engine, "Remember the sigma gasket"],
    )?;
    let attic = open(&sandbox, "ana", "Sweep the attic")?;
    let valve = open_with(
        &sandbox,
        &app,
        "ana",
        &["open", "--why", "Because it is needed", "--", "Sigma valve"],
    )?;
    let chore = open_with(
        &sandbox,
        &house,
        "kai",
        &[
            "open",
            "--drawer",
            "personal",
            "--why",
            "Because it is needed",
            "--",
            "Sigma private chore",
        ],
    )?;
    let errand = open(&sandbox, "ana", "Sigma closed errand")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &errand, "--abandoned", "--reason", "Gone"],
    )?;
    Ok(World {
        sandbox,
        fence,
        roof,
        engine,
        attic,
        valve,
        chore,
        errand,
    })
}

// the tasks that have the word in their title, their reason or a note come out, alive or closed, as lines of a
// list; the closed one says how it ended; with no option the drawer of the folder and the rest of the house are searched.
#[test]
fn tasks_are_found_by_title_reason_and_notes_in_the_drawer_searched() -> TestResult {
    let w = world()?;
    let out = said(&w.sandbox, "bo", 0, &["search", "sigma"])?;
    assert_eq!(
        found(&out),
        sorted(&[&w.fence, &w.roof, &w.engine, &w.errand, &w.valve]),
        "{out:?}"
    );
    assert!(!out.stdout.contains("nothing found"), "{out:?}");
    assert!(
        out.stdout.lines().any(
            |line| line.starts_with(&format!("{} | closed | ", w.errand))
                && line.contains("abandoned")
        ),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .any(|line| line.starts_with(&format!("{} | open | Sigma roof repair", w.roof))),
        "{out:?}"
    );
    assert!(!out.stdout.contains(&w.attic), "{out:?}");
    let everywhere = said(&w.sandbox, "bo", 0, &["search", "--all", "sigma"])?;
    assert_eq!(
        found(&everywhere),
        sorted(&[&w.fence, &w.roof, &w.engine, &w.errand, &w.valve]),
        "{everywhere:?}"
    );
    assert!(
        everywhere
            .stdout
            .lines()
            .any(|line| line.starts_with(&format!("{} | ", w.valve)) && line.contains("drawer app")),
        "{everywhere:?}"
    );
    let personal = said(
        &w.sandbox,
        "kai",
        0,
        &["search", "--drawer", "personal", "sigma"],
    )?;
    assert_eq!(found(&personal), sorted(&[&w.chore]), "{personal:?}");
    Ok(())
}

// an agent tied to a drawer finds the tasks of its drawer only, and a worker finds tasks too.
#[test]
fn a_tied_agent_and_a_worker_find_tasks() -> TestResult {
    let w = world()?;
    let added = w
        .sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let tied = said(&w.sandbox, "tia", 0, &["search", "--all", "sigma"])?;
    assert_eq!(found(&tied), sorted(&[&w.valve]), "{tied:?}");
    let worker = said(&w.sandbox, "wil", 0, &["search", "sigma"])?;
    assert!(
        worker
            .stdout
            .lines()
            .any(|line| line.starts_with(&format!("{} | ", w.roof))),
        "{worker:?}"
    );
    let none = said(&w.sandbox, "bo", 0, &["search", "omicron"])?;
    assert!(none.stdout.contains("nothing found"), "{none:?}");
    assert!(found(&none).is_empty(), "{none:?}");
    Ok(())
}

// the tasks come after the memories and after the jots, and a search that finds only tasks does not say that nothing
// was found.
#[test]
fn the_tasks_come_after_the_memories_and_the_jots() -> TestResult {
    let w = world()?;
    said(
        &w.sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "Sigma note", "sigma body"],
    )?;
    said(&w.sandbox, "wil", 0, &["jot", "a sigma jot"])?;
    let out = said(&w.sandbox, "bo", 0, &["search", "sigma"])?;
    let line_of = |start: &str| out.stdout.lines().position(|line| line.starts_with(start));
    let memory = line_of("#1 ");
    let jot = line_of("jot #1 ");
    let task = line_of(&format!("{} | ", w.roof));
    assert!(
        memory.is_some() && jot.is_some() && task.is_some(),
        "{out:?}"
    );
    assert!(memory < jot && jot < task, "{out:?}");
    assert_eq!(numbers(&out), [1], "{out:?}");
    Ok(())
}

// five tasks by default and how many more there are; --limit raises it and counts tasks apart from memories.
#[test]
fn the_tasks_have_a_limit_of_their_own() -> TestResult {
    let w = world()?;
    for title in [
        "Sigma lantern",
        "Sigma kettle",
        "Sigma anchor",
        "Sigma basket",
        "Sigma ladder",
    ] {
        open(&w.sandbox, "ana", title)?;
    }
    let out = said(&w.sandbox, "bo", 0, &["search", "sigma"])?;
    assert_eq!(found(&out).len(), 5, "{out:?}");
    assert!(out.stdout.contains("5 more"), "{out:?}");
    assert!(out.stdout.contains("--limit 10"), "{out:?}");
    let all = said(&w.sandbox, "bo", 0, &["search", "--limit", "20", "sigma"])?;
    assert_eq!(found(&all).len(), 10, "{all:?}");
    assert!(!all.stdout.contains(" more"), "{all:?}");
    Ok(())
}

// tasks are found with the splitter of pieces and again with the splitter of words; a new task, a new note and a task
// that was reopened are found at once.
#[test]
fn tasks_are_found_with_either_splitter_and_at_once() -> TestResult {
    let w = world()?;
    let admin = |args: &[&str]| -> TestResult {
        let out = w.sandbox.kioku(args).run()?;
        assert_eq!(out.code, 0, "{out:?}");
        Ok(())
    };
    admin(&["admin", "search", "tokenizer", "trigram"])?;
    let pieces = said(&w.sandbox, "bo", 0, &["search", "--limit", "20", "igma"])?;
    assert!(found(&pieces).contains(&w.roof), "{pieces:?}");
    admin(&["admin", "search", "tokenizer", "unicode61"])?;
    let words = said(&w.sandbox, "bo", 0, &["search", "--limit", "20", "sigma"])?;
    assert!(found(&words).contains(&w.roof), "{words:?}");
    let part = said(&w.sandbox, "bo", 0, &["search", "igma"])?;
    assert!(part.stdout.contains("nothing found"), "{part:?}");
    said(
        &w.sandbox,
        "ana",
        0,
        &["note", &w.attic, "The tau beam is cracked"],
    )?;
    let noted = said(&w.sandbox, "bo", 0, &["search", "tau"])?;
    assert_eq!(found(&noted), sorted(&[&w.attic]), "{noted:?}");
    let fresh = open(&w.sandbox, "ana", "Hang the upsilon lamp")?;
    let opened = said(&w.sandbox, "bo", 0, &["search", "upsilon"])?;
    assert_eq!(found(&opened), sorted(&[&fresh]), "{opened:?}");
    Ok(())
}

// a search with no word of a task and no memory still says nothing was found, and when only the personal drawer
// has what is looked for, the hint counts a task of that drawer too.
#[test]
fn the_personal_hint_counts_the_tasks_of_that_drawer() -> TestResult {
    let w = world()?;
    let out = said(&w.sandbox, "kai", 0, &["search", "private"])?;
    assert!(out.stdout.contains("nothing found"), "{out:?}");
    assert!(
        out.stdout.contains("note: 1 in the personal drawer"),
        "{out:?}"
    );
    Ok(())
}
