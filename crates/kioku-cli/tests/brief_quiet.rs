//! `kioku brief`: the quiet tasks. They are the ones `kioku idle` picks, in its order, three at most; the brief writes
//! the question for the ones it shows, as its last step and only for who writes; and two briefs never ask the same task.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/quiet.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{agents, brief, ids, lines, section, trace};
use harness::{Sandbox, TestResult};
use quiet::{asked, old_held_task};
use std::thread;
use std::time::Duration;
use tasks::{ready, run, said};

const QUIET: &str = "quiet: ";

/// Five quiet tasks, the oldest first, and one that moved ten days ago.
fn quiet_house() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let (sandbox, _) = ready()?;
    agents(&sandbox, &["h1", "h2", "h3", "h4", "h5", "h6"])?;
    for (id, title, days) in [
        ("home-q001", "Paint the gate", 24),
        ("home-q002", "Fix the roof", 23),
        ("home-q003", "Wire the shed", 22),
        ("home-q004", "Sweep the yard", 21),
        ("home-q005", "Oil the hinges", 20),
        ("home-q006", "Order cement bags", 10),
    ] {
        let holder = format!("h{}", id.trim_start_matches("home-q00"));
        old_held_task(&sandbox, id, title, &holder, days)?;
    }
    Ok(sandbox)
}

/// The ids that `kioku idle --no-mark` lists, in its order.
fn idle_ids(sandbox: &Sandbox) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let out = said(sandbox, "ana", 0, &["idle", "--no-mark"])?;
    Ok(out
        .stdout
        .lines()
        .filter(|line| line.contains(" | quiet "))
        .filter_map(|line| line.split(' ').next())
        .map(str::to_owned)
        .collect())
}

fn header(out: &harness::Out) -> String {
    out.stdout
        .lines()
        .find(|line| line.starts_with(QUIET))
        .unwrap_or_default()
        .to_owned()
}

// the quiet tasks are the ones of `kioku idle`, three, in its order and with its days; the question is written for the
// three shown and for no other; the next brief shows the rest, and one more shows none.
#[test]
fn the_quiet_tasks_are_the_ones_of_idle_and_are_asked_at_the_end() -> TestResult {
    let sandbox = quiet_house()?;
    let order = idle_ids(&sandbox)?;
    assert_eq!(order.len(), 5, "{order:?}");
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        header(&out),
        "quiet: 5 tasks, more than 14 days without moving | ask pat if they still stand"
    );
    assert_eq!(ids(&out, &header(&out)), order[..3], "{out:?}");
    let rows = section(&out, &header(&out));
    assert!(rows[0].ends_with(" | quiet 24 days"), "{out:?}");
    assert_eq!(rows[3], "  and 2 more | kioku idle --no-mark");
    assert_eq!(asked(&sandbox)?, 3);
    let at = |text: &str| out.stdout.find(text).unwrap_or(usize::MAX);
    assert!(at(QUIET) < at("kioku search"), "{out:?}");
    let next = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        header(&next),
        "quiet: 2 tasks, more than 14 days without moving | ask pat if they still stand"
    );
    assert_eq!(ids(&next, &header(&next)), order[3..], "{next:?}");
    assert_eq!(asked(&sandbox)?, 5);
    let last = brief(&sandbox, "ana", &[])?;
    assert!(!last.stdout.contains(QUIET), "{last:?}");
    assert_eq!(asked(&sandbox)?, 5);
    Ok(())
}

// who does not write is only told how many there are, and nothing is written; one task is told in the singular, with the
// drawer named when it was asked for.
#[test]
fn a_worker_is_only_told_and_one_task_is_said_in_the_singular() -> TestResult {
    let sandbox = quiet_house()?;
    let before = trace(&sandbox)?;
    let out = brief(&sandbox, "wil", &[])?;
    assert_eq!(section(&out, &header(&out)), Vec::<&str>::new(), "{out:?}");
    assert_eq!(
        header(&out),
        "quiet: 5 tasks, more than 14 days without moving | count only"
    );
    assert_eq!(trace(&sandbox)?, before);
    let several = brief(&sandbox, "ana", &[])?;
    assert_eq!(asked(&sandbox)?, 3, "{several:?}");
    brief(&sandbox, "ana", &["--drawer", "home"])?;
    let single = sandbox_with_one()?;
    let out = brief(&single, "ana", &["--drawer", "home"])?;
    assert_eq!(
        header(&out),
        "quiet: 1 task, more than 14 days without moving | ask pat if it still stands"
    );
    assert_eq!(
        section(&out, &header(&out))[0].split(" | ").next(),
        Some("  home-q001")
    );
    assert_eq!(asked(&single)?, 1);
    Ok(())
}

fn sandbox_with_one() -> Result<Sandbox, Box<dyn std::error::Error>> {
    let (sandbox, _) = ready()?;
    old_held_task(&sandbox, "home-q001", "Paint the gate", "ana", 30)?;
    Ok(sandbox)
}

/// Writes the question for `ids` the way another brief does, holding the turn for `seconds` first.
fn another_brief_asks(
    sandbox: &Sandbox,
    asked_ids: &[&str],
    seconds: u64,
) -> Result<thread::JoinHandle<Result<(), String>>, Box<dyn std::error::Error>> {
    let holder = sandbox.raw()?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    for id in asked_ids {
        holder.execute(
            "INSERT INTO event (at, agent, action, task, detail) VALUES \
             (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 'bo', 'asked', ?1, \
              'quiet for a while: is this task dead? close it or leave a note')",
            [id],
        )?;
    }
    Ok(thread::spawn(move || {
        thread::sleep(Duration::from_secs(seconds));
        holder
            .execute_batch("COMMIT")
            .map_err(|error| error.to_string())
    }))
}

// another brief asks while this one is put together: this one shows and asks only what is left, and its header counts
// what is still to ask; with all asked there is no line and the header says another session did it.
#[test]
fn two_briefs_never_ask_the_same_task() -> TestResult {
    let sandbox = quiet_house()?;
    let order = idle_ids(&sandbox)?;
    let wait = another_brief_asks(&sandbox, &[&order[0], &order[3]], 4)?;
    thread::sleep(Duration::from_millis(500));
    let out = brief(&sandbox, "ana", &["--drawer", "home"])?;
    wait.join().map_err(|_| "the writer panicked")??;
    assert_eq!(
        header(&out),
        "quiet: 3 tasks, more than 14 days without moving | ask pat if they still stand | already asked by another session"
    );
    assert_eq!(
        ids(&out, &header(&out)),
        [order[1].clone(), order[2].clone()],
        "{out:?}"
    );
    assert_eq!(
        section(&out, &header(&out)).last().copied(),
        Some("  and 1 more | kioku idle --no-mark --drawer home")
    );
    assert_eq!(asked(&sandbox)?, 4);
    // only one is left and another brief asks it too
    let wait = another_brief_asks(&sandbox, &[&order[4]], 4)?;
    thread::sleep(Duration::from_millis(500));
    let none = brief(&sandbox, "ana", &["--drawer", "home"])?;
    wait.join().map_err(|_| "the writer panicked")??;
    assert_eq!(
        header(&none),
        "quiet: 0 tasks, more than 14 days without moving | already asked by another session"
    );
    assert!(ids(&none, &header(&none)).is_empty(), "{none:?}");
    assert_eq!(asked(&sandbox)?, 5);
    Ok(())
}

// two quiet tasks and another brief asks one: one task, in the singular, and the one that is left.
#[test]
fn one_left_after_another_brief_is_said_in_the_singular() -> TestResult {
    let (sandbox, _) = ready()?;
    agents(&sandbox, &["h1", "h2"])?;
    old_held_task(&sandbox, "home-q001", "Paint the gate", "h1", 24)?;
    old_held_task(&sandbox, "home-q002", "Fix the roof", "h2", 23)?;
    let wait = another_brief_asks(&sandbox, &["home-q001"], 4)?;
    thread::sleep(Duration::from_millis(500));
    let out = brief(&sandbox, "ana", &[])?;
    wait.join().map_err(|_| "the writer panicked")??;
    assert_eq!(
        header(&out),
        "quiet: 1 task, more than 14 days without moving | ask pat if it still stands | already asked by another session"
    );
    assert_eq!(ids(&out, &header(&out)), ["home-q002"]);
    assert_eq!(asked(&sandbox)?, 2);
    Ok(())
}

// with the turn held longer than a command waits, the brief says the questions were not written, shows the quiet
// tasks all the same, and writes nothing.
#[test]
fn when_the_questions_cannot_be_written_the_brief_says_so_and_burns_none() -> TestResult {
    let sandbox = quiet_house()?;
    let order = idle_ids(&sandbox)?;
    let holder = sandbox.raw()?;
    holder.execute_batch("BEGIN IMMEDIATE")?;
    let wait = thread::spawn(move || {
        thread::sleep(Duration::from_secs(24));
        holder
            .execute_batch("ROLLBACK")
            .map_err(|error| error.to_string())
    });
    let out = brief(&sandbox, "ana", &[])?;
    wait.join().map_err(|_| "the writer panicked")??;
    assert_eq!(
        header(&out),
        "quiet: 5 tasks, more than 14 days without moving | not written down"
    );
    assert_eq!(ids(&out, &header(&out)), order[..3], "{out:?}");
    assert_eq!(asked(&sandbox)?, 0);
    let again = run(&sandbox, "ana", &["brief"])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert_eq!(asked(&sandbox)?, 3);
    assert_eq!(
        lines(&again)
            .first()
            .map(|line| line.starts_with("kioku ok")),
        Some(true)
    );
    Ok(())
}
