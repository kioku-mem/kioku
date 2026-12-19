//! The quiet tasks from the terminal: what the list says, in which order, who holds each task, the question that is
//! written once, the limit and the way to see the rest, and what a task needs to count as moved.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/quiet.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use quiet::{asked, old_held_task, old_task};
use tasks::{open, ready, refused, said};

const DIED: &str = "Did this die? Close it: kioku close <id> --abandoned --reason <why>; or leave a note: kioku note <id> <text>";

// the list is told in the order of the quietest first, with the whole days, who holds a task, the question once at
// the end, and without the closed ones or the recent ones; asking is written to the history of each task.
#[test]
fn the_quiet_tasks_come_quietest_first_with_the_question_once_at_the_end() -> TestResult {
    let (sandbox, _) = ready()?;
    old_task(&sandbox, "home-aaaa", "Dig the well", "ana", 25)?;
    old_held_task(&sandbox, "home-bbbb", "Paint the barn", "ana", 23)?;
    old_task(&sandbox, "home-cccc", "Fell the oak", "ana", 40)?;
    sandbox.raw()?.execute_batch(
        "INSERT INTO task_step (task, agent, action, result, reason) VALUES ('home-cccc', 'ana', 'close', 'abandoned', 'Healthy')",
    )?;
    open(&sandbox, "bo", "Sweep the attic")?;
    let out = said(&sandbox, "kai", 0, &["idle"])?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines,
        [
            "idle tasks: 2 in drawer home, quiet for more than 14 days",
            "home-aaaa | open | Dig the well | quiet 25 days",
            "home-bbbb | active | Paint the barn | quiet 23 days | held by ana",
            DIED,
        ]
    );
    assert_eq!(asked(&sandbox)?, 2);
    let history = said(&sandbox, "bo", 0, &["history", "home-aaaa"])?.stdout;
    assert!(
        history.lines().any(|line| line.contains(" | kai | asked")),
        "{history}"
    );
    // once asked, a task does not come again, and a look with nothing to show has no question either
    let again = said(&sandbox, "kai", 0, &["idle"])?;
    assert_eq!(
        again.stdout,
        "idle tasks: 0 in drawer home, quiet for more than 14 days\n"
    );
    assert_eq!(asked(&sandbox)?, 2);
    Ok(())
}

// a look that is not marked writes nothing, and the days are the ones given.
#[test]
fn a_look_without_marking_writes_nothing_and_the_days_are_the_ones_given() -> TestResult {
    let (sandbox, _) = ready()?;
    old_task(&sandbox, "home-aaaa", "Dig the well", "ana", 5)?;
    let none = said(&sandbox, "bo", 0, &["idle", "--no-mark"])?;
    assert_eq!(
        none.stdout,
        "idle tasks: 0 in drawer home, quiet for more than 14 days\n"
    );
    let some = said(&sandbox, "bo", 0, &["idle", "--days", "2", "--no-mark"])?;
    assert_eq!(
        some.stdout.lines().next(),
        Some("idle tasks: 1 in drawer home, quiet for more than 2 days")
    );
    assert!(
        some.stdout
            .contains("home-aaaa | open | Dig the well | quiet 5 days\n"),
        "{some:?}"
    );
    assert_eq!(asked(&sandbox)?, 0);
    Ok(())
}

// what happens to a task moves it, here a note and a memory saved in it.
#[test]
fn a_note_or_a_memory_in_the_task_moves_it() -> TestResult {
    let (sandbox, _) = ready()?;
    old_task(&sandbox, "home-aaaa", "Dig the well", "ana", 30)?;
    old_task(&sandbox, "home-bbbb", "Paint the barn", "ana", 30)?;
    old_task(&sandbox, "home-cccc", "Tile the roof", "ana", 30)?;
    said(&sandbox, "bo", 0, &["note", "home-aaaa", "Still digging"])?;
    said(
        &sandbox,
        "bo",
        0,
        &[
            "save",
            "--task",
            "home-bbbb",
            "--kind",
            "lesson",
            "--",
            "Colour",
            "The barn is red",
        ],
    )?;
    let out = said(&sandbox, "bo", 0, &["idle", "--no-mark"])?;
    assert_eq!(
        out.stdout.lines().next(),
        Some("idle tasks: 1 in drawer home, quiet for more than 14 days")
    );
    assert!(
        out.stdout
            .contains("home-cccc | open | Tile the roof | quiet 30 days\n")
    );
    let marked = said(&sandbox, "bo", 0, &["idle"])?;
    assert!(
        marked
            .stdout
            .contains("home-cccc | open | Tile the roof | quiet 30 days\n"),
        "{marked:?}"
    );
    assert_eq!(asked(&sandbox)?, 1);
    Ok(())
}

// the limit shows that many, says how many more there are and how to see them, and writes the question only for
// the tasks that were shown.
#[test]
fn the_limit_shows_that_many_says_the_rest_and_asks_only_about_what_it_shows() -> TestResult {
    let (sandbox, _) = ready()?;
    for n in 0..12 {
        old_task(
            &sandbox,
            &format!("home-a{n:03}"),
            &format!("Task {n}"),
            "ana",
            20,
        )?;
    }
    let out = said(&sandbox, "bo", 0, &["idle", "--limit", "3", "--no-mark"])?;
    assert_eq!(
        out.stdout.lines().next(),
        Some("idle tasks: 12 in drawer home, quiet for more than 14 days")
    );
    assert_eq!(
        out.stdout
            .lines()
            .filter(|line| line.starts_with("home-"))
            .count(),
        3
    );
    assert_eq!(
        out.stdout.lines().last(),
        Some("and 9 more: kioku idle --days 14 --no-mark --limit 12")
    );
    assert_eq!(asked(&sandbox)?, 0);
    let by_default = said(&sandbox, "bo", 0, &["idle"])?;
    assert_eq!(
        by_default
            .stdout
            .lines()
            .filter(|line| line.starts_with("home-"))
            .count(),
        10
    );
    assert_eq!(
        by_default.stdout.lines().last(),
        Some("and 2 more: kioku idle --days 14 --limit 12")
    );
    assert_eq!(asked(&sandbox)?, 10);
    let rest = said(&sandbox, "bo", 0, &["idle"])?;
    assert_eq!(
        rest.stdout
            .lines()
            .filter(|line| line.starts_with("home-"))
            .count(),
        2
    );
    assert!(!rest.stdout.contains(" more: "), "{rest:?}");
    assert_eq!(asked(&sandbox)?, 12);
    Ok(())
}

// the drawer is the one of the folder, the one asked for, or every drawer but the personal one with its name on each
// line, and the way to see the rest repeats what was asked.
#[test]
fn the_drawer_is_the_folder_one_the_one_named_or_all() -> TestResult {
    let (sandbox, app) = ready()?;
    old_task(&sandbox, "home-aaaa", "Dig the well", "ana", 20)?;
    old_task(&sandbox, "home-bbbb", "Paint the barn", "ana", 20)?;
    old_task(&sandbox, "app-aaaa", "Ship the app", "ana", 20)?;
    old_task(&sandbox, "personal-aaaa", "Private chore", "kai", 20)?;
    let named = said(&sandbox, "bo", 0, &["idle", "--drawer", "app", "--no-mark"])?;
    assert_eq!(
        named.stdout.lines().take(2).collect::<Vec<_>>(),
        [
            "idle tasks: 1 in drawer app, quiet for more than 14 days",
            "app-aaaa | open | Ship the app | quiet 20 days"
        ]
    );
    let here = sandbox
        .kioku(&["idle", "--no-mark"])
        .agent("bo")
        .dir(&app)
        .run()?;
    assert_eq!(here.code, 0, "{here:?}");
    assert!(
        here.stdout.starts_with("idle tasks: 1 in drawer app,"),
        "{here:?}"
    );
    let every = said(&sandbox, "bo", 0, &["idle", "--all", "--no-mark"])?;
    assert!(
        every.stdout.starts_with("idle tasks: 3 in every drawer,"),
        "{every:?}"
    );
    assert!(
        every
            .stdout
            .contains("app-aaaa | open | Ship the app | quiet 20 days | drawer app\n")
    );
    assert!(!every.stdout.contains("Private chore"));
    let capped = said(
        &sandbox,
        "bo",
        0,
        &["idle", "--all", "--no-mark", "--limit", "2"],
    )?;
    assert_eq!(
        capped.stdout.lines().last(),
        Some("and 1 more: kioku idle --all --days 14 --no-mark --limit 3")
    );
    let other = said(
        &sandbox,
        "bo",
        0,
        &["idle", "--drawer", "app", "--limit", "1", "--days", "3"],
    )?;
    assert!(other.stdout.contains("quiet 20 days"), "{other:?}");
    let outside = sandbox
        .kioku(&["idle", "--no-mark"])
        .agent("bo")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    assert!(outside.stderr.contains("--drawer"), "{outside:?}");
    Ok(())
}

// an agent tied to other drawers sees only its own: it is told to name the drawer, and with --all gets its own.
#[test]
fn an_agent_tied_to_a_drawer_sees_only_its_own() -> TestResult {
    let (sandbox, _) = ready()?;
    said(
        &sandbox,
        "pat",
        0,
        &["admin", "agent", "add", "tia", "--drawer", "app"],
    )?;
    old_task(&sandbox, "home-aaaa", "Dig the well", "ana", 20)?;
    old_task(&sandbox, "app-aaaa", "Ship the app", "ana", 20)?;
    let lost = refused(&sandbox, "tia", 1, &["idle", "--no-mark"])?;
    assert!(lost.stderr.contains("--drawer"), "{lost:?}");
    let own = said(&sandbox, "tia", 0, &["idle", "--all", "--no-mark"])?;
    assert!(
        own.stdout.starts_with("idle tasks: 1 in every drawer,"),
        "{own:?}"
    );
    assert!(!own.stdout.contains("home-"), "{own:?}");
    Ok(())
}

// who may look and who may ask: a worker only looks, nobody is not an agent, and the personal drawer is read and asked
// about only by who has permission in it.
#[test]
fn a_worker_only_looks_nobody_is_refused_and_the_personal_drawer_is_asked_by_who_may() -> TestResult
{
    let (sandbox, _) = ready()?;
    old_task(&sandbox, "app-aaaa", "Ship the app", "ana", 20)?;
    old_task(&sandbox, "personal-aaaa", "Private chore", "kai", 20)?;
    let worker = refused(&sandbox, "wil", 1, &["idle", "--drawer", "app"])?;
    assert!(worker.stderr.contains("--no-mark"), "{worker:?}");
    let looked = said(
        &sandbox,
        "wil",
        0,
        &["idle", "--drawer", "app", "--no-mark"],
    )?;
    assert!(looked.stdout.contains("app-aaaa"), "{looked:?}");
    let marked: &[&str] = &["idle", "--drawer", "app", "--days", "14"];
    let unmarked: &[&str] = &["idle", "--drawer", "app", "--no-mark"];
    for args in [unmarked, marked] {
        let nobody = sandbox.kioku(args).run()?;
        assert_eq!(nobody.code, 2, "{nobody:?}");
        assert!(nobody.all().contains("KIOKU_AGENT"), "{nobody:?}");
    }
    let denied = refused(&sandbox, "bo", 1, &["idle", "--drawer", "personal"])?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    let denied_look = refused(
        &sandbox,
        "bo",
        1,
        &["idle", "--drawer", "personal", "--no-mark"],
    )?;
    assert!(denied_look.stderr.contains("personal"), "{denied_look:?}");
    let seen = said(
        &sandbox,
        "kai",
        0,
        &["idle", "--drawer", "personal", "--no-mark"],
    )?;
    assert!(
        seen.stdout
            .contains("personal-aaaa | open | Private chore | quiet 20 days\n"),
        "{seen:?}"
    );
    assert_eq!(asked(&sandbox)?, 0);
    said(&sandbox, "kai", 0, &["idle", "--drawer", "personal"])?;
    assert_eq!(asked(&sandbox)?, 1);
    Ok(())
}

// what is badly written is a usage error that names the option, and writes nothing.
#[test]
fn a_command_badly_written_is_a_usage_error_that_names_the_option() -> TestResult {
    let (sandbox, _) = ready()?;
    old_task(&sandbox, "home-aaaa", "Dig the well", "ana", 20)?;
    for (args, named) in [
        (vec!["idle", "--days", "0"], "--days"),
        (vec!["idle", "--days", "x"], "--days"),
        (vec!["idle", "--days", "-3"], "--days"),
        (vec!["idle", "--days", "3651"], "--days"),
        (vec!["idle", "--days"], "--days"),
        (vec!["idle", "--limit", "0"], "--limit"),
        (vec!["idle", "--limit", "x"], "--limit"),
        (vec!["idle", "--all", "--drawer", "app"], "--all"),
        (vec!["idle", "--bogus"], "--bogus"),
        (vec!["idle", "somewhere"], "kioku idle"),
    ] {
        let out = refused(&sandbox, "bo", 2, &args)?;
        assert!(out.stderr.contains(named), "{args:?}: {out:?}");
    }
    assert_eq!(asked(&sandbox)?, 0);
    Ok(())
}
