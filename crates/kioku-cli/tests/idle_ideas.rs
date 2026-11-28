//! The quiet tasks next to ideas and short names: an idea is not work, so it is neither listed nor asked about, and
//! a task with a short name says it in the line, where the list of tasks says it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/quiet.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use quiet::{asked, old_marked_task, old_task};
use tasks::{ready, said};

// an idea and the parent of the ideas that stood quiet for a month are not listed, are not counted and are not asked
// about, with or without marking; the task of work that stood as long is.
#[test]
fn an_idea_and_the_parent_of_the_ideas_are_not_listed_or_asked_about() -> TestResult {
    let (sandbox, _) = ready()?;
    old_task(&sandbox, "home-aaaa", "Dig the well", "ana", 30)?;
    old_marked_task(&sandbox, "home-bbbb", "Try a kite", (1, None), 30)?;
    old_marked_task(&sandbox, "home-cccc", "Ideas of home", (2, None), 30)?;
    let looked = said(&sandbox, "bo", 0, &["idle", "--no-mark"])?;
    assert_eq!(
        looked.stdout.lines().next(),
        Some("idle tasks: 1 in drawer home, quiet for more than 14 days"),
        "{looked:?}"
    );
    assert!(
        !looked.stdout.contains("home-bbbb") && !looked.stdout.contains("home-cccc"),
        "{looked:?}"
    );
    let every = said(&sandbox, "bo", 0, &["idle", "--all", "--no-mark"])?;
    assert_eq!(
        every.stdout.lines().next(),
        Some("idle tasks: 1 in every drawer, quiet for more than 14 days"),
        "{every:?}"
    );
    said(&sandbox, "bo", 0, &["idle"])?;
    assert_eq!(asked(&sandbox)?, 1);
    let only_ideas = sandbox.raw()?.query_row(
        "SELECT count(*) FROM event WHERE action = 'asked' AND task IN ('home-bbbb', 'home-cccc')",
        [],
        |row| row.get::<_, i64>(0),
    )?;
    assert_eq!(only_ideas, 0);
    Ok(())
}

// a task with a short name says it after its title, as the list of tasks does; one without a name says nothing.
#[test]
fn a_short_name_is_said_after_the_title_as_in_the_list() -> TestResult {
    let (sandbox, _) = ready()?;
    old_marked_task(&sandbox, "home-aaaa", "Dig the well", (0, Some("Well")), 25)?;
    old_task(&sandbox, "home-bbbb", "Fell the oak", "ana", 24)?;
    let looked = said(&sandbox, "bo", 0, &["idle", "--no-mark"])?;
    let lines: Vec<&str> = looked.stdout.lines().collect();
    assert_eq!(
        lines.get(1),
        Some(&"home-aaaa | open | Dig the well | name Well | quiet 25 days"),
        "{looked:?}"
    );
    assert_eq!(
        lines.get(2),
        Some(&"home-bbbb | open | Fell the oak | quiet 24 days"),
        "{looked:?}"
    );
    let listed = said(&sandbox, "bo", 0, &["list"])?.stdout;
    assert!(
        listed
            .lines()
            .any(|line| line.starts_with("home-aaaa | open | Dig the well | name Well")),
        "{listed}"
    );
    Ok(())
}
