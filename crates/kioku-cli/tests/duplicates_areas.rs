//! `kioku duplicates --tasks` and the areas of a drawer: an area is a place where the work of a kind hangs, not a task
//! that is alive, so it is not compared with the tasks or with other areas, as `kioku list` and `kioku idle` leave it
//! out.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use looks::{lines, read, task};
use tasks::{opened_id, ready, said};

fn area(sandbox: &Sandbox, title: &str, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--area",
            title,
            "--name",
            name,
            "--new",
            "--why",
            "Because it is needed",
        ],
    )?;
    Ok(opened_id(&out))
}

// an area whose title is alike to the title of a task, or to the title of another area, is in no pair; the tasks that
// hang from it are compared as any others.
#[test]
fn an_area_is_not_compared_with_the_tasks_or_with_the_other_areas() -> TestResult {
    let (sandbox, _) = ready()?;
    area(&sandbox, "Bills of the workshop", "Shed")?;
    area(&sandbox, "Bills of the workshops", "Yard")?;
    task(&sandbox, "ana", "", "", "Bills of the workshop today")?;
    let out = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert_eq!(
        lines(&out),
        ["pairs of alike tasks: none in drawer home, by words"]
    );
    let every = read(&sandbox, "ana", 0, &["duplicates", "--tasks", "--all"])?;
    assert_eq!(
        lines(&every),
        ["pairs of alike tasks: none in every drawer, by words"]
    );
    Ok(())
}

// the tasks of an area are tasks: two alike ones that hang from the same area still make a pair, and the area itself
// is not in the line.
#[test]
fn the_tasks_that_hang_from_an_area_are_compared_and_the_area_is_not_named() -> TestResult {
    let (sandbox, _) = ready()?;
    let shed = area(&sandbox, "Bills of the workshop", "Shed")?;
    let one = task(&sandbox, "ana", "", &shed, "Pay the water bill")?;
    let two = task(&sandbox, "ana", "", &shed, "Pay the water bills")?;
    let out = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert_eq!(
        lines(&out)[..2],
        [
            "pairs of alike tasks: 1 in drawer home, by words".to_owned(),
            format!("{one} ~ {two} | 75 % | Pay the water bill | Pay the water bills"),
        ]
    );
    assert!(!out.stdout.contains(&shed), "{out:?}");
    Ok(())
}
