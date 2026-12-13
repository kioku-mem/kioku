//! A memory of another agent that someone corrected says so: `show` names the correction, a search puts the correction
//! first and the memory under it without its text, and the stop of `save` shows the correction in its place. The memory
//! itself stays current and its owner's, and a correction the caller cannot see is never named.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use placing::open_in;
use std::error::Error;
use tasks::said;

const OLD_TITLE: &str = "The queue drops a cut voice note after ten minutes";
const OLD_BODY: &str =
    "A voice note that was cut waits in the queue and the queue drops it after ten minutes.";
const NEW_TITLE: &str = "The queue drops a cut voice note after thirty minutes";
const NEW_BODY: &str =
    "A cut voice note waits in the queue; the queue drops it after thirty minutes now.";
const REASON: &str = "the limit went from ten to thirty minutes";

fn run(sandbox: &Sandbox, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    sandbox.kioku(args).agent(agent).run()
}

fn cell(sandbox: &Sandbox, sql: &str) -> Result<String, Box<dyn Error>> {
    Ok(sandbox
        .raw()?
        .query_row(&format!("SELECT CAST(({sql}) AS TEXT)"), [], |row| {
            row.get(0)
        })?)
}

/// `agent` replaces memory `number` and the answer is a new memory.
fn correct(
    sandbox: &Sandbox,
    agent: &str,
    number: &str,
    title: &str,
    body: &str,
) -> Result<String, Box<dyn Error>> {
    let out = run(
        sandbox,
        agent,
        &["supersede", number, "--reason", REASON, "--", title, body],
    )?;
    assert_eq!(out.code, 0, "{out:?}");
    cell(sandbox, "SELECT max(id) FROM memory")
}

/// A house where `ana` saved memory #1 and `bo` corrected it: the copy is #2 and the correction #3.
fn corrected() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "cy"])?;
    sandbox.save("ana", "decision", OLD_TITLE, OLD_BODY)?;
    assert_eq!(correct(&sandbox, "bo", "1", NEW_TITLE, NEW_BODY)?, "3");
    Ok(sandbox)
}

fn line_of(out: &Out, start: &str) -> Option<usize> {
    out.stdout.lines().position(|line| line.starts_with(start))
}

// show names each agent that corrected the memory, the memory that counts today at the end of its copy, the day and the
// reason; a copy that was only adopted, and a memory nobody corrected, have no such line.
#[test]
fn show_names_who_corrected_it_and_the_memory_that_counts_today() -> TestResult {
    let sandbox = corrected()?;
    let day = cell(
        &sandbox,
        "SELECT substr(at, 1, 10) FROM supersession WHERE old = 2",
    )?;
    let four = correct(
        &sandbox,
        "bo",
        "3",
        NEW_TITLE,
        "Thirty minutes, said again.",
    )?;
    let six = correct(
        &sandbox,
        "cy",
        "1",
        "The queue drops it after one hour",
        "One hour.",
    )?;
    let shown = run(&sandbox, "ana", &["show", "1"])?;
    assert_eq!(shown.code, 0, "{shown:?}");
    assert!(
        shown
            .stdout
            .contains(&format!("corrected by bo in #{four} | {day} | {REASON}\n")),
        "{shown:?}"
    );
    assert!(
        shown
            .stdout
            .contains(&format!("corrected by cy in #{six} | {day} | {REASON}\n")),
        "{shown:?}"
    );
    assert_eq!(shown.stdout.matches("corrected by").count(), 2, "{shown:?}");
    sandbox.save(
        "ana",
        "lesson",
        "Paint dries in a day",
        "The shed paint dries in one day.",
    )?;
    let fresh = cell(&sandbox, "SELECT max(id) FROM memory")?;
    assert_eq!(run(&sandbox, "bo", &["adopt", &fresh])?.code, 0);
    let plain = run(&sandbox, "cy", &["show", &fresh])?;
    assert_eq!(plain.code, 0, "{plain:?}");
    assert!(!plain.stdout.contains("corrected by"), "{plain:?}");
    Ok(())
}

// a search puts the correction before the memory it corrects, and that memory comes as its header and the line that
// names the correction, with no body, leaving the room for whole memories to the others.
#[test]
fn a_search_puts_the_correction_first_and_the_memory_under_it_without_its_text() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo", "cy"])?;
    let long_old = format!(
        "{OLD_BODY} {}",
        "The old rule held for every note. ".repeat(120)
    );
    sandbox.save("ana", "decision", OLD_TITLE, &long_old)?;
    let long_other = format!(
        "Retries of voice notes. {}",
        "Each retry waits a while. ".repeat(110)
    );
    sandbox.save("ana", "lesson", "Retries wait", &long_other)?;
    let third = correct(
        &sandbox,
        "bo",
        "1",
        "Thirty minutes now",
        "The queue keeps it thirty minutes.",
    )?;
    let out = run(&sandbox, "cy", &["search", "queue", "cut", "voice", "note"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let correction = line_of(&out, &format!("#{third} "));
    let original = line_of(&out, "#1 ");
    assert!(
        matches!((correction, original), (Some(c), Some(o)) if c < o),
        "{out:?}"
    );
    let under = original.and_then(|at| out.stdout.lines().nth(at.saturating_add(1)));
    assert_eq!(
        under,
        Some(format!("  corrected by bo in #{third}").as_str()),
        "{out:?}"
    );
    assert!(!out.stdout.contains("The old rule held"), "{out:?}");
    assert!(out.stdout.contains(&format!("> {long_other}")), "{out:?}");
    Ok(())
}

// the stop of save shows the correction in the place of the memory it corrects, once, with the command that corrects
// the correction, and never offers to correct the memory that was already corrected.
#[test]
fn the_stop_of_save_shows_the_correction_in_place_of_the_memory() -> TestResult {
    let sandbox = corrected()?;
    let out = run(
        &sandbox,
        "cy",
        &["save", "--kind", "decision", "--", OLD_TITLE, OLD_BODY],
    )?;
    assert_eq!(out.code, 4, "{out:?}");
    assert_eq!(
        out.stdout.matches("does it correct #3?").count(),
        1,
        "{out:?}"
    );
    assert!(out.stdout.contains(&format!("> {NEW_BODY}")), "{out:?}");
    assert!(out.stdout.contains("kioku supersede 3 "), "{out:?}");
    assert!(
        out.stdout
            .contains("  shown in place of #1 of ana, which bo corrected\n"),
        "{out:?}"
    );
    assert!(!out.stdout.contains("does it correct #1?"), "{out:?}");
    assert!(!out.stdout.contains("kioku supersede 1 "), "{out:?}");
    Ok(())
}

// the corrected memory stays current and its owner's; a correction that lives in a drawer the caller is not tied to is
// not named in show, in a search or in the stop of save, while an agent that sees it is told.
#[test]
fn the_memory_stays_as_it_was_and_a_correction_out_of_sight_is_not_named() -> TestResult {
    let sandbox = corrected()?;
    assert_eq!(
        cell(
            &sandbox,
            "SELECT state || '|' || owner FROM memory WHERE id = 1"
        )?,
        "current|ana"
    );
    let far = Sandbox::new()?;
    far.open_house("pat", &["ana", "bo"])?;
    let app = far.add_drawer("app", "projects/app")?;
    far.add_drawer("dos", "projects/dos")?;
    assert_eq!(
        far.kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
            .run()?
            .code,
        0
    );
    let task = open_in(&far, "ana", "app", "Build the shed")?;
    said(
        &far,
        "ana",
        0,
        &[
            "save",
            "--task",
            &task,
            "--kind",
            "lesson",
            "--",
            "Shed roof",
            "Tin roof.",
        ],
    )?;
    let loose = far
        .kioku(&["save", "--kind", "decision", "--", OLD_TITLE, OLD_BODY])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(loose.code, 0, "{loose:?}");
    let merged = run(
        &far,
        "bo",
        &[
            "supersede",
            "1",
            "--merge",
            "2",
            "--reason",
            REASON,
            "--",
            NEW_TITLE,
            NEW_BODY,
        ],
    )?;
    assert_eq!(merged.code, 0, "{merged:?}");
    let moved = far
        .kioku(&["admin", "relocate", &task, "--to", "dos", "--yes"])
        .run()?;
    assert_eq!(moved.code, 0, "{moved:?}");
    assert_eq!(cell(&far, "SELECT drawer FROM memory WHERE id = 5")?, "dos");
    let seen = run(&far, "bo", &["show", "2"])?;
    assert!(seen.stdout.contains("corrected by bo in #5 |"), "{seen:?}");
    let shown = run(&far, "tia", &["show", "2"])?;
    assert_eq!(shown.code, 0, "{shown:?}");
    let found = run(
        &far,
        "tia",
        &["search", "--drawer", "app", "queue", "voice"],
    )?;
    assert!(found.stdout.contains(&format!("> {OLD_BODY}")), "{found:?}");
    let stop = far
        .kioku(&["save", "--kind", "decision", "--", OLD_TITLE, OLD_BODY])
        .agent("tia")
        .dir(&app)
        .run()?;
    assert_eq!(stop.code, 4, "{stop:?}");
    assert!(stop.stdout.contains("does it correct #2?"), "{stop:?}");
    for out in [&shown, &stop] {
        assert!(!out.stdout.contains("#5"), "{out:?}");
    }
    for out in [&shown, &found, &stop] {
        assert!(
            !out.stdout.contains("corrected by") && !out.stdout.contains("in place of"),
            "{out:?}"
        );
    }
    Ok(())
}
