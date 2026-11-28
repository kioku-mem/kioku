//! `kioku brief`: the mothers whose parts are all closed, for the owner to decide, and the tasks that come from a
//! memory that does not count any more, in the three ways it can happen.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{area, brief, brief_in, for_owner, hung, ids, listed, section};
use harness::TestResult;
use tasks::{open, ready, said};

const MOTHERS: &str = "decide, all their parts are closed:";
const STALE: &str = "decisions that changed:";

fn close(sandbox: &harness::Sandbox, id: &str) -> TestResult {
    said(
        sandbox,
        "ana",
        0,
        &["close", id, "--abandoned", "--reason", "Gone"],
    )?;
    Ok(())
}

// the mothers with no living part come newest first, three at most, with the order that lists them all; a mother with
// a living part, a task with no part, an idea and an area are not there; the list shows the same tasks.
#[test]
fn the_mothers_without_living_parts_are_there_for_the_owner_to_decide() -> TestResult {
    let (sandbox, _) = ready()?;
    let mut mothers = Vec::new();
    for title in [
        "Build the wall",
        "Lay the floor",
        "Hang the shelves",
        "Bake the bread",
        "Mow the meadow",
        "Stack the logs",
    ] {
        mothers.push(open(&sandbox, "ana", title)?);
    }
    for (mother, part) in mothers.iter().zip([
        "Mix the mortar",
        "Sand the planks",
        "Drill the brackets",
        "Knead the dough",
        "Rake the clippings",
    ]) {
        let child = hung(&sandbox, "ana", "home", mother, part)?;
        if part != "Rake the clippings" {
            close(&sandbox, &child)?;
        }
    }
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "A mother of ideas stays out"],
    )?;
    let billing = area(&sandbox, "home", "Billing work", "Billing")?;
    let sent = hung(&sandbox, "ana", "home", &billing, "Send the invoices")?;
    close(&sandbox, &sent)?;
    let out = brief(&sandbox, "ana", &[])?;
    let newest: Vec<String> = [3, 2, 1].iter().map(|n| mothers[*n].clone()).collect();
    assert_eq!(ids(&out, MOTHERS), newest, "{out:?}");
    assert_eq!(
        section(&out, MOTHERS),
        [
            format!("  {} | Bake the bread", mothers[3]),
            format!("  {} | Hang the shelves", mothers[2]),
            format!("  {} | Lay the floor", mothers[1]),
            "  and 1 more | kioku list --no-live-children".to_owned(),
        ]
    );
    for out_of_it in [
        "Mow the meadow",
        "Stack the logs",
        "mother of ideas",
        "Billing work",
    ] {
        assert!(
            !section(&out, MOTHERS).join("\n").contains(out_of_it),
            "{out_of_it}"
        );
    }
    let at = |text: &str| out.stdout.find(text).unwrap_or(usize::MAX);
    assert!(
        at("open:") < at(MOTHERS) && at(MOTHERS) < at("kioku search"),
        "{out:?}"
    );
    let list = said(&sandbox, "ana", 0, &["list", "--no-live-children"])?;
    let mut all: Vec<String> = mothers[..4].to_vec();
    all.sort();
    assert_eq!(listed(&list), all, "{list:?}");
    Ok(())
}

/// The number a `saved #<n>` answer says.
fn number(out: &harness::Out) -> String {
    out.stdout
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned()
}

/// Saves a decision of the drawer `app` as `agent` and returns its number.
fn decision(
    sandbox: &harness::Sandbox,
    agent: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let args = [
        "save", "--drawer", "app", "--kind", "decision", "--", title, "Body",
    ];
    Ok(number(&said(sandbox, agent, 0, &args)?))
}

/// Replaces the memory `old` as `agent` and returns the number of the new one.
fn replace(
    sandbox: &harness::Sandbox,
    agent: &str,
    old: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let args = [
        "supersede",
        old,
        "--reason",
        "It changed",
        "--",
        title,
        "Body",
    ];
    Ok(number(&said(sandbox, agent, 0, &args)?))
}

/// Opens a task of the drawer `app` that comes from the memory `memory`.
fn from_memory(
    sandbox: &harness::Sandbox,
    memory: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let args = [
        "open",
        "--drawer",
        "app",
        "--decision",
        memory,
        "--why",
        "Because it is needed",
        "--",
        title,
    ];
    Ok(tasks::opened_id(&said(sandbox, "ana", 0, &args)?))
}

// a task comes back in the brief when the memory it comes from was replaced (with the one that counts today, at the end
// of a chain of two) or when it is of another agent and a copy was made; the newest first.
#[test]
fn the_tasks_that_come_from_a_replaced_or_copied_memory_are_remembered() -> TestResult {
    let (sandbox, app) = ready()?;
    let (white, flat) = (
        decision(&sandbox, "ana", "Gate stays white")?,
        decision(&sandbox, "bo", "Roof is flat")?,
    );
    let gate = from_memory(&sandbox, &white, "Paint the gate")?;
    let roof = from_memory(&sandbox, &white, "Fix the roof")?;
    let shed = from_memory(&sandbox, &flat, "Wire the shed")?;
    let quiet = brief_in(&sandbox, "ana", &app, &[])?;
    assert!(!quiet.stdout.contains(STALE), "{quiet:?}");
    // the chain has two steps: the task says the memory that counts at its end, not the next one
    let middle = replace(&sandbox, "ana", &white, "Blue paint wins")?;
    let today = replace(&sandbox, "ana", &middle, "Green paint wins")?;
    let out = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(
        section(&out, STALE),
        [
            format!("  {roof} | Fix the roof | decision #{white} now #{today}"),
            format!("  {gate} | Paint the gate | decision #{white} now #{today}"),
        ],
        "{out:?}"
    );
    // a memory of another agent that someone copied stays current and the task comes out all the same
    replace(&sandbox, "ana", &flat, "Ridge beam chosen")?;
    let copy = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(
        section(&copy, STALE)[0],
        format!("  {shed} | Wire the shed | decision #{flat} copied by ana"),
        "{copy:?}"
    );
    // the task leaves when it is pinned to a memory that counts
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &gate,
            "--decision",
            &today,
            "--reason",
            "The new gate decision",
        ],
    )?;
    let after = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(ids(&after, STALE), [shed, roof], "{after:?}");
    Ok(())
}

// a task of a memory of the archive comes back too; three at most with the order that lists them all, the whole house
// with the drawer in front, the same ones in the list; and a task that is closed is not there.
#[test]
fn the_archive_the_limit_the_whole_house_and_the_closing() -> TestResult {
    let (sandbox, app) = ready()?;
    let mut tasks = Vec::new();
    let mut numbers = Vec::new();
    for (title, work) in [
        ("Door is oak", "Oil the hinges"),
        ("Floor is tile", "Wax the floor"),
        ("Wall is brick", "Mend the fence"),
        ("Roof is slate", "Clear the gutter"),
    ] {
        let memory = decision(&sandbox, "ana", title)?;
        tasks.push(from_memory(&sandbox, &memory, work)?);
        numbers.push(memory);
    }
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS memory_keep")?;
    for memory in &numbers {
        raw.execute(
            "UPDATE memory SET state = 'archived' WHERE id = ?1",
            [memory],
        )?;
    }
    let out = brief_in(&sandbox, "ana", &app, &[])?;
    let newest: Vec<String> = tasks.iter().rev().take(3).cloned().collect();
    assert_eq!(ids(&out, STALE), newest, "{out:?}");
    assert_eq!(
        section(&out, STALE)[0],
        format!(
            "  {} | Clear the gutter | decision #{} in the archive",
            tasks[3], numbers[3]
        )
    );
    assert_eq!(
        section(&out, STALE)[3],
        "  and 1 more | kioku list --stale-decision"
    );
    let list = said(
        &sandbox,
        "ana",
        0,
        &["list", "--drawer", "app", "--stale-decision"],
    )?;
    let mut every = tasks.clone();
    every.sort();
    assert_eq!(listed(&list), every, "{list:?}");
    let all = brief(&sandbox, "ana", &["--all"])?;
    assert!(
        section(&all, STALE)[0].starts_with(&format!("  [app] {} | ", tasks[3])),
        "{all:?}"
    );
    assert_eq!(
        section(&all, STALE)[3],
        "  and 1 more | kioku list --stale-decision --all"
    );
    close(&sandbox, &tasks[3])?;
    let after = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(
        ids(&after, STALE),
        [tasks[2].clone(), tasks[1].clone(), tasks[0].clone()],
        "{after:?}"
    );
    assert!(
        !section(&after, STALE).join("\n").contains("and "),
        "{after:?}"
    );
    Ok(())
}

// a task of the owner is not a mother even when all its parts are closed, and is not a task to look at again either: it has
// its own section.
#[test]
fn a_task_of_the_owner_is_not_decided_on() -> TestResult {
    let (sandbox, app) = ready()?;
    let waiting = for_owner(&sandbox, "bo", "app", "Approve the roof budget")?;
    let part = hung(&sandbox, "bo", "app", &waiting, "Collect the quotes")?;
    close(&sandbox, &part)?;
    let door = decision(&sandbox, "ana", "Door is oak")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "edit",
            &waiting,
            "--decision",
            &door,
            "--reason",
            "It comes from the door",
            "--ok",
            "Go on",
        ],
    )?;
    replace(&sandbox, "ana", &door, "Door is pine")?;
    let out = brief_in(&sandbox, "ana", &app, &[])?;
    assert!(!out.stdout.contains(MOTHERS), "{out:?}");
    assert!(!out.stdout.contains(STALE), "{out:?}");
    assert_eq!(ids(&out, "waiting for pat:"), [waiting], "{out:?}");
    Ok(())
}
