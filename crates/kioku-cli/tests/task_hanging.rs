//! The tasks that hang from a memory: showing a memory tells them, replacing a memory lists the alive ones without
//! closing or changing any, and `list --old-decision` finds the ones that hang from a memory that no longer counts.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use tasks::{count, open, opened_id, ready, said, said_past_the_door, take, text};

fn has_line(out: &Out, line: &str) -> bool {
    out.stdout.lines().any(|found| found == line)
}

fn saved_number(out: &Out) -> Result<i64, Box<dyn std::error::Error>> {
    out.stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| format!("no number in {out:?}").into())
}

fn memory(sandbox: &Sandbox, agent: &str, title: &str) -> Result<i64, Box<dyn std::error::Error>> {
    let out = said_past_the_door(
        sandbox,
        agent,
        &["save", "--kind", "decision", "--", title, "A body"],
    )?;
    saved_number(&out)
}

/// Opens a task of `agent` that comes from `number`.
fn open_from(
    sandbox: &Sandbox,
    agent: &str,
    number: i64,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        agent,
        0,
        &[
            "open",
            "--decision",
            &number.to_string(),
            "--why",
            "Because of it",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

fn replace(
    sandbox: &Sandbox,
    agent: &str,
    old: &[i64],
    title: &str,
) -> Result<Out, Box<dyn std::error::Error>> {
    let (first, others) = old.split_first().ok_or("name a memory to replace")?;
    let first = first.to_string();
    let others: Vec<String> = others.iter().map(i64::to_string).collect();
    let mut args = vec!["supersede", first.as_str()];
    for other in &others {
        args.extend(["--merge", other.as_str()]);
    }
    args.extend(["--reason", "It changed", "--", title, "A new body"]);
    said(sandbox, agent, 0, &args)
}

/// The ids of the lines that start with the indentation of a listed task.
fn listed(out: &Out) -> Vec<String> {
    let mut found: Vec<String> = out
        .stdout
        .lines()
        .filter(|line| line.starts_with("  ") && line.contains(" | "))
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect();
    found.sort();
    found
}

fn sorted(ids: &[&String]) -> Vec<String> {
    let mut all: Vec<String> = ids.iter().map(|id| (*id).clone()).collect();
    all.sort();
    all
}

// showing a memory ends with a line for each task pinned to it, alive or closed, and none for a loose task; a memory
// nobody pinned to has no such line.
#[test]
fn showing_a_memory_tells_the_tasks_that_come_from_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = memory(&sandbox, "ana", "Fence is green")?;
    let first = open_from(&sandbox, "ana", fence, "Paint the fence")?;
    let second = open_from(&sandbox, "ana", fence, "Order the lumber")?;
    take(&sandbox, "ana", &second)?;
    let third = open_from(&sandbox, "ana", fence, "Old chore")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &third, "--abandoned", "--reason", "Gone"],
    )?;
    let loose = open(&sandbox, "ana", "A loose task")?;
    let shown = said(&sandbox, "bo", 0, &["show", &fence.to_string()])?;
    assert!(
        has_line(
            &shown,
            &format!("from this: {first} | open | Paint the fence")
        ),
        "{shown:?}"
    );
    assert!(
        has_line(
            &shown,
            &format!("from this: {second} | active | Order the lumber")
        ),
        "{shown:?}"
    );
    assert!(
        has_line(&shown, &format!("from this: {third} | closed | Old chore")),
        "{shown:?}"
    );
    assert!(!shown.stdout.contains(&loose), "{shown:?}");
    let alone = memory(&sandbox, "ana", "Nobody pinned to this")?;
    let plain = said(&sandbox, "ana", 0, &["show", &alone.to_string()])?;
    assert!(!plain.stdout.contains("from this:"), "{plain:?}");
    Ok(())
}

// replacing a memory lists the alive tasks pinned to it, with the two ways to go on, and closes nothing and changes
// no task; the closed ones do not come out; without pinned tasks the answer is the one line it always was.
#[test]
fn replacing_a_memory_lists_the_alive_tasks_and_changes_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = memory(&sandbox, "ana", "Fence is green")?;
    let first = open_from(&sandbox, "ana", fence, "Paint the fence")?;
    let second = open_from(&sandbox, "ana", fence, "Order the lumber")?;
    take(&sandbox, "ana", &second)?;
    let third = open_from(&sandbox, "ana", fence, "Old chore")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &third, "--abandoned", "--reason", "Gone"],
    )?;
    open(&sandbox, "ana", "A loose task")?;
    let out = replace(&sandbox, "ana", &[fence], "Fence is blue")?;
    let blue = saved_number(&out)?;
    assert!(
        out.stdout.starts_with(&format!("saved #{blue} ")),
        "{out:?}"
    );
    assert_eq!(listed(&out), sorted(&[&first, &second]), "{out:?}");
    assert!(
        has_line(&out, &format!("  {first} | open | Paint the fence")),
        "{out:?}"
    );
    assert!(
        has_line(&out, &format!("  {second} | active | Order the lumber")),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("kioku close <id> --abandoned --reason <why>"),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains(&format!("kioku edit <id> --decision {blue} --reason <why>")),
        "{out:?}"
    );
    assert_eq!(tasks::state(&sandbox, &first)?, "open -");
    assert_eq!(tasks::state(&sandbox, &second)?, "active ana");
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT CAST(decision AS TEXT) FROM task WHERE id = '{first}'")
        )?,
        fence.to_string()
    );
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM task WHERE state = 'closed'")?,
        1
    );
    let roof = memory(&sandbox, "ana", "Roof is flat")?;
    let single = replace(&sandbox, "ana", &[roof], "Roof is pitched")?;
    assert_eq!(single.stdout.lines().count(), 2, "{single:?}");
    Ok(())
}

// more than ten tasks: showing the memory and replacing it list ten and count the rest.
#[test]
fn ten_tasks_are_listed_and_the_rest_counted() -> TestResult {
    let (sandbox, _) = ready()?;
    let many = memory(&sandbox, "ana", "Many chores")?;
    for name in [
        "Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India",
        "Juliet", "Kilo", "Lima",
    ] {
        open_from(&sandbox, "ana", many, name)?;
    }
    let shown = said(&sandbox, "ana", 0, &["show", &many.to_string()])?;
    let lines = shown
        .stdout
        .lines()
        .filter(|line| line.starts_with("from this: "))
        .count();
    assert_eq!(lines, 10, "{shown:?}");
    assert!(has_line(&shown, "2 more"), "{shown:?}");
    let out = replace(&sandbox, "ana", &[many], "Few chores")?;
    assert_eq!(listed(&out).len(), 10, "{out:?}");
    assert!(has_line(&out, "  2 more"), "{out:?}");
    Ok(())
}

// merging memories lists the tasks of all of them, and each one says which memory it was pinned to.
#[test]
fn merging_memories_says_which_one_each_task_hangs_from() -> TestResult {
    let (sandbox, _) = ready()?;
    let oak = memory(&sandbox, "ana", "Door is oak")?;
    let pine = memory(&sandbox, "ana", "Door is pine")?;
    let hang = open_from(&sandbox, "ana", oak, "Hang the door")?;
    let varnish = open_from(&sandbox, "ana", pine, "Varnish frame")?;
    let out = replace(&sandbox, "ana", &[oak, pine], "Door is ash")?;
    assert_eq!(listed(&out), sorted(&[&hang, &varnish]), "{out:?}");
    assert!(
        has_line(
            &out,
            &format!("  {hang} | open | Hang the door | from #{oak}")
        ),
        "{out:?}"
    );
    assert!(
        has_line(
            &out,
            &format!("  {varnish} | open | Varnish frame | from #{pine}")
        ),
        "{out:?}"
    );
    Ok(())
}

// replacing the memory of another agent makes a copy for the caller and leaves the original current; the tasks pinned
// to the original are listed, the answer says whose the original is and gives the way to follow the copy; when the
// owner replaces it, the answer is the usual one.
#[test]
fn the_memory_of_another_agent_stays_and_its_tasks_are_listed() -> TestResult {
    let (sandbox, _) = ready()?;
    let rust = memory(&sandbox, "bo", "Bo says rust")?;
    let sand = open_from(&sandbox, "ana", rust, "Sand the rust")?;
    let out = replace(&sandbox, "ana", &[rust], "Ana says rust")?;
    let mine = saved_number(&out)?;
    assert_eq!(listed(&out), vec![sand.clone()], "{out:?}");
    assert!(
        out.stdout
            .contains(&format!("memory #{rust} is bo's and stays current")),
        "{out:?}"
    );
    assert!(
        out.stdout.contains(&format!("--decision {mine}")),
        "{out:?}"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT state FROM memory WHERE id = {rust}")
        )?,
        "current"
    );
    let owner = replace(&sandbox, "bo", &[rust], "Bo says paint")?;
    let theirs = saved_number(&owner)?;
    assert_eq!(listed(&owner), vec![sand], "{owner:?}");
    assert!(!owner.stdout.contains("stays current"), "{owner:?}");
    assert!(
        owner.stdout.contains(&format!("--decision {theirs}")),
        "{owner:?}"
    );
    Ok(())
}

// an agent tied to some drawers is not told about the tasks of the others.
#[test]
fn a_tied_agent_is_not_told_about_tasks_of_other_drawers() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let plan = said(
        &sandbox,
        "ana",
        0,
        &[
            "save", "--kind", "decision", "--drawer", "app", "--", "App plan", "A body",
        ],
    )?;
    let plan = saved_number(&plan)?;
    let in_app = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--drawer",
            "app",
            "--decision",
            &plan.to_string(),
            "--why",
            "x",
            "--",
            "In the app",
        ],
    )?;
    let in_app = opened_id(&in_app);
    let in_home = open_from(&sandbox, "ana", plan, "In the house")?;
    let shown = said(&sandbox, "tia", 0, &["show", &plan.to_string()])?;
    assert!(shown.stdout.contains(&in_app), "{shown:?}");
    assert!(!shown.stdout.contains(&in_home), "{shown:?}");
    let out = replace(&sandbox, "tia", &[plan], "App plan, again")?;
    assert_eq!(listed(&out), vec![in_app], "{out:?}");
    assert!(!out.stdout.contains(&in_home), "{out:?}");
    Ok(())
}

// `list --old-decision` shows the alive tasks pinned to a memory that no longer counts, in the usual form of a list,
// and says none when there are none.
#[test]
fn listing_the_tasks_of_old_decisions() -> TestResult {
    let (sandbox, _) = ready()?;
    let fence = memory(&sandbox, "ana", "Fence is green")?;
    let first = open_from(&sandbox, "ana", fence, "Paint the fence")?;
    let second = open_from(&sandbox, "ana", fence, "Order the lumber")?;
    take(&sandbox, "ana", &second)?;
    let third = open_from(&sandbox, "ana", fence, "Old chore")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &third, "--abandoned", "--reason", "Gone"],
    )?;
    let loose = open(&sandbox, "ana", "A loose task")?;
    let before = said(&sandbox, "ana", 0, &["list", "--old-decision"])?;
    assert!(before.stdout.contains("none"), "{before:?}");
    assert!(!before.stdout.contains(&first), "{before:?}");
    replace(&sandbox, "ana", &[fence], "Fence is blue")?;
    let after = said(&sandbox, "ana", 0, &["list", "--old-decision"])?;
    assert!(
        after
            .stdout
            .contains(&format!("{first} | open | Paint the fence")),
        "{after:?}"
    );
    assert!(
        after.stdout.contains(&format!("{second} | active")),
        "{after:?}"
    );
    assert!(!after.stdout.contains(&third), "{after:?}");
    assert!(!after.stdout.contains(&loose), "{after:?}");
    Ok(())
}
