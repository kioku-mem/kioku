//! `kioku search --task <task> <words>`: it looks only in the memories and the unverified jots of one task, from
//! any folder, and says nothing about other tasks or about the personal drawer.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult, numbers};
use std::path::Path;
use tasks::{open, ready, run, said};

fn saved(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<i64, Box<dyn std::error::Error>> {
    let out = said(sandbox, agent, 0, args)?;
    let number = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default();
    Ok(number.parse()?)
}

fn open_in_app(sandbox: &Sandbox, app: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let opened = sandbox
        .kioku(&["open", "--why", "It does not start", "Tune the engine"])
        .agent("ana")
        .dir(app)
        .run()?;
    Ok(tasks::opened_id(&opened))
}

fn jots_of(out: &harness::Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with("jot #"))
        .map(str::to_owned)
        .collect()
}

// only the memories and the jots of the task come out, whatever is searched from, and no task is named.
#[test]
fn only_what_is_of_the_task_comes_out_from_any_folder() -> TestResult {
    let (sandbox, app) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    let engine = open_in_app(&sandbox, &app)?;
    let primer = saved(
        &sandbox,
        "ana",
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "Primer",
            "kappa primer body",
        ],
    )?;
    saved(
        &sandbox,
        "ana",
        &[
            "save",
            "--task",
            &roof,
            "--kind",
            "lesson",
            "Tiles",
            "kappa tiles body",
        ],
    )?;
    saved(
        &sandbox,
        "ana",
        &["save", "--kind", "lesson", "Loose", "kappa loose body"],
    )?;
    let plugs = saved(
        &sandbox,
        "ana",
        &[
            "save",
            "--task",
            &engine,
            "--kind",
            "lesson",
            "Plugs",
            "kappa plugs body",
        ],
    )?;
    said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &fence, "kappa jot in the fence task"],
    )?;
    said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &roof, "kappa jot in the roof task"],
    )?;
    said(&sandbox, "wil", 0, &["jot", "kappa loose jot"])?;
    let out = said(&sandbox, "bo", 0, &["search", "--task", &fence, "kappa"])?;
    assert_eq!(numbers(&out), [primer], "{out:?}");
    let jots = jots_of(&out);
    assert_eq!(jots.len(), 1, "{out:?}");
    assert!(
        jots[0].starts_with("jot #1 | wil | ")
            && jots[0].ends_with(&format!("| drawer home | task {fence}")),
        "{out:?}"
    );
    assert!(!out.stdout.contains("personal"), "{out:?}");
    assert!(
        !out.stdout
            .lines()
            .any(|line| line.starts_with(&format!("{fence} |"))),
        "{out:?}"
    );
    assert!(
        out.stdout
            .lines()
            .next()
            .is_some_and(|line| line.contains(&fence)),
        "{out:?}"
    );
    let from_app = sandbox
        .kioku(&["search", "--task", &fence, "kappa"])
        .agent("bo")
        .dir(&app)
        .run()?;
    assert_eq!(numbers(&from_app), [primer], "{from_app:?}");
    let from_outside = sandbox
        .kioku(&["search", "--task", &engine, "kappa"])
        .agent("bo")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(numbers(&from_outside), [plugs], "{from_outside:?}");
    Ok(())
}

// a task that does not exist is code 1 with its id and no word about the personal drawer; --drawer and --all say
// that --task already narrows the search.
#[test]
fn a_missing_task_and_what_does_not_combine_are_refused() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let missing = said(
        &sandbox,
        "bo",
        1,
        &["search", "--task", "home-zzzz", "kappa"],
    )?;
    assert!(missing.stderr.contains("home-zzzz"), "{missing:?}");
    assert!(!missing.all().contains("personal"), "{missing:?}");
    let refused = said(
        &sandbox,
        "bo",
        2,
        &["search", "--task", &fence, "--all", "kappa"],
    )?;
    assert!(refused.stderr.contains("--task"), "{refused:?}");
    let refused = said(
        &sandbox,
        "bo",
        2,
        &["search", "--task", &fence, "--drawer", "home", "kappa"],
    )?;
    assert!(refused.stderr.contains("--task"), "{refused:?}");
    Ok(())
}

// what is only in the personal drawer neither comes out nor is hinted at, and an empty task says nothing was found.
#[test]
fn the_personal_drawer_is_neither_shown_nor_hinted_at() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    said(
        &sandbox,
        "kai",
        0,
        &[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "Hidden",
            "lambda only personal",
        ],
    )?;
    let out = said(&sandbox, "kai", 0, &["search", "--task", &fence, "lambda"])?;
    assert!(out.stdout.contains("nothing found"), "{out:?}");
    assert!(!out.stdout.contains("personal"), "{out:?}");
    assert!(!out.stdout.contains("--all"), "{out:?}");
    Ok(())
}

// by origin, a memory of another task with the same origin does not come out.
#[test]
fn by_origin_it_stays_in_the_task() -> TestResult {
    let (sandbox, app) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    let engine = open_in_app(&sandbox, &app)?;
    let own = saved(
        &sandbox,
        "ana",
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "--origin",
            "engram:77",
            "--",
            "From before",
            "origin body one",
        ],
    )?;
    saved(
        &sandbox,
        "bo",
        &[
            "save",
            "--task",
            &roof,
            "--kind",
            "lesson",
            "--new",
            "--origin",
            "engram:77",
            "--",
            "From before too",
            "origin body two",
        ],
    )?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &["search", "--task", &fence, "engram:77"],
    )?;
    assert_eq!(numbers(&out), [own], "{out:?}");
    assert!(out.stdout.contains(&fence), "{out:?}");
    let none = said(
        &sandbox,
        "bo",
        0,
        &["search", "--task", &engine, "engram:77"],
    )?;
    assert!(numbers(&none).is_empty(), "{none:?}");
    assert!(none.stdout.contains("nothing found"), "{none:?}");
    Ok(())
}

// an agent tied to another drawer does not search in the task of that drawer and does in the task of its own; a worker
// searches in a task and sees its own jots as its own.
#[test]
fn a_tied_agent_and_a_worker_search_in_a_task() -> TestResult {
    let (sandbox, app) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    let engine = open_in_app(&sandbox, &app)?;
    saved(
        &sandbox,
        "ana",
        &[
            "save",
            "--task",
            &fence,
            "--kind",
            "lesson",
            "Primer",
            "kappa primer body",
        ],
    )?;
    let plugs = saved(
        &sandbox,
        "ana",
        &[
            "save",
            "--task",
            &engine,
            "--kind",
            "lesson",
            "Plugs",
            "kappa plugs body",
        ],
    )?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let refused = run(&sandbox, "tia", &["search", "--task", &fence, "kappa"])?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(!refused.all().contains("Primer"), "{refused:?}");
    let own = said(&sandbox, "tia", 0, &["search", "--task", &engine, "kappa"])?;
    assert_eq!(numbers(&own), [plugs], "{own:?}");
    said(
        &sandbox,
        "wil",
        0,
        &["jot", "--task", &fence, "kappa worker jot"],
    )?;
    let worker = said(&sandbox, "wil", 0, &["search", "--task", &fence, "kappa"])?;
    assert!(
        worker
            .stdout
            .lines()
            .any(|line| line.starts_with("jot #1 | yours | ")),
        "{worker:?}"
    );
    Ok(())
}

// the limit still counts: more memories than the limit say how many more there are and how to see them.
#[test]
fn the_limit_counts_inside_the_task() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = open(&sandbox, "ana", "Paint the fence")?;
    for n in 1..=7 {
        saved(
            &sandbox,
            "ana",
            &[
                "save",
                "--task",
                &fence,
                "--kind",
                "lesson",
                "--new",
                &format!("Note {n}"),
                "kappa body",
            ],
        )?;
    }
    let out = said(&sandbox, "bo", 0, &["search", "--task", &fence, "kappa"])?;
    assert_eq!(numbers(&out).len(), 5, "{out:?}");
    assert!(out.stdout.contains("2 more"), "{out:?}");
    assert!(out.stdout.contains(&format!("--task {fence}")), "{out:?}");
    assert!(out.stdout.contains("--limit 7"), "{out:?}");
    let all = said(
        &sandbox,
        "bo",
        0,
        &["search", "--task", &fence, "--limit", "7", "kappa"],
    )?;
    assert_eq!(numbers(&all).len(), 7, "{all:?}");
    Ok(())
}
