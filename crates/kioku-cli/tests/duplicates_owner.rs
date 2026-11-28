//! `kioku duplicates --tasks` and the tasks that wait for the owner of the house: the pair that has one says so, and
//! gives the way that the owner accepts to close it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use looks::{TASKS_PATH, lines, read, task};
use tasks::{opened_id, ready, said};

const OWNER_PATH: &str = "a task for the owner is closed only with the owner's word: kioku close <task for the owner> --abandoned --reason <why> --ok <phrase>";

fn owner_task(sandbox: &Sandbox, title: &str) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--new",
            "--why",
            "Because it is needed",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

// the pair that has a task for the owner ends with the mark and the id of that task; a pair of two ordinary tasks has
// no mark, and the line of the way for the owner is there only when some pair that is shown has a mark.
#[test]
fn a_pair_with_a_task_for_the_owner_is_marked_and_gives_the_way_of_the_owner() -> TestResult {
    let (sandbox, _) = ready()?;
    let o1 = owner_task(&sandbox, "Sort the permits")?;
    let x1 = task(&sandbox, "ana", "", "", "Sort the permit")?;
    let a = task(&sandbox, "ana", "", "", "Stack the barrels")?;
    let b = task(&sandbox, "ana", "", "", "Stack the barrel")?;
    let out = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert_eq!(
        lines(&out),
        [
            "pairs of alike tasks: 2 in drawer home, by words".to_owned(),
            format!("{o1} ~ {x1} | 66 % | Sort the permits | Sort the permit | for owner: {o1}"),
            format!("{a} ~ {b} | 66 % | Stack the barrels | Stack the barrel"),
            TASKS_PATH.to_owned(),
            OWNER_PATH.to_owned(),
        ]
    );
    let shown = read(
        &sandbox,
        "ana",
        0,
        &["duplicates", "--tasks", "--limit", "1"],
    )?;
    let cut = lines(&shown);
    assert_eq!(cut.len(), 5, "{shown:?}");
    assert!(
        cut.iter()
            .any(|line| line.starts_with(&format!("{o1} ~ {x1}")))
    );
    assert_eq!(cut.last().map(String::as_str), Some(OWNER_PATH));
    Ok(())
}

// with every drawer, the mark comes before the drawer; two tasks for the owner are both named, the one opened first
// first; closing the ordinary one of a pair takes the pair and its mark away; and the line of the way for the owner is
// not there when the pairs that are shown have no task for the owner.
#[test]
fn the_mark_goes_before_the_drawer_names_both_and_leaves_with_the_pair() -> TestResult {
    let (sandbox, _) = ready()?;
    let o1 = owner_task(&sandbox, "Pay the fees")?;
    let o2 = owner_task(&sandbox, "Pay the fee")?;
    let x = task(&sandbox, "ana", "", "", "Mend the harbor gate")?;
    let y = task(&sandbox, "ana", "", "", "Mend the harbor gates")?;
    let all = read(&sandbox, "ana", 0, &["duplicates", "--tasks", "--all"])?;
    assert!(
        lines(&all).contains(&format!(
            "{o1} ~ {o2} | 66 % | Pay the fees | Pay the fee | for owner: {o1}, {o2} | drawer home"
        )),
        "{all:?}"
    );
    assert!(
        lines(&all).contains(&format!(
            "{x} ~ {y} | 75 % | Mend the harbor gate | Mend the harbor gates | drawer home"
        )),
        "{all:?}"
    );
    let cut = read(
        &sandbox,
        "ana",
        0,
        &["duplicates", "--tasks", "--limit", "1"],
    )?;
    assert!(
        lines(&cut).contains(&format!(
            "{x} ~ {y} | 75 % | Mend the harbor gate | Mend the harbor gates"
        )),
        "{cut:?}"
    );
    assert!(!cut.stdout.contains("for the owner"), "{cut:?}");
    assert!(!cut.stdout.contains("for owner"), "{cut:?}");
    Ok(())
}

// memories never carry the mark, and the way that is given for the pair of the owner works as it is written.
#[test]
fn memories_have_no_mark_and_the_way_for_the_owner_works() -> TestResult {
    let (sandbox, _) = ready()?;
    let o = owner_task(&sandbox, "Renew the licence")?;
    let x = task(&sandbox, "ana", "", "", "Renew the licences")?;
    looks::memory(&sandbox, "ana", "", "Harbor gate latch", "It sticks.")?;
    looks::memory(&sandbox, "bo", "", "Harbor gate latch", "It sticks.")?;
    let memories = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert!(!memories.stdout.contains("owner"), "{memories:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["close", &x, "--abandoned", "--reason", "Same as the other"],
    )?;
    let alone = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert_eq!(
        lines(&alone),
        ["pairs of alike tasks: none in drawer home, by words"]
    );
    let refused = tasks::run(
        &sandbox,
        "ana",
        &["close", &o, "--abandoned", "--reason", "Same as the other"],
    )?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(refused.all().contains("--ok"), "{refused:?}");
    Ok(())
}
