//! `kioku brief`: where the one who comes in wrote last. Work that was saved in another drawer, or in a task that was
//! opened and never taken, is alive and the rest of the brief does not show it; this section does, whatever the drawer.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{area, assert_fits, brief, brief_in, day, for_owner, ids, section};
use harness::{Sandbox, TestResult};
use tasks::{open, opened_id, ready, said, take};

const LAST: &str = "where you wrote last, in any drawer:";

/// Opens a task of `drawer` as `agent` and returns its id.
fn open_in(
    sandbox: &Sandbox,
    agent: &str,
    drawer: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let args = [
        "open",
        "--drawer",
        drawer,
        "--why",
        "Because it is needed",
        "--",
        title,
    ];
    Ok(opened_id(&said(sandbox, agent, 0, &args)?))
}

/// A text of invented words that only this title has, so that the door of the memories that look alike lets it in.
fn body_of(title: &str) -> String {
    let tag: String = title
        .chars()
        .filter(char::is_ascii_alphabetic)
        .take(8)
        .collect::<String>()
        .to_lowercase();
    (1..=12)
        .map(|n| format!("{tag}{n:02}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Saves a memory in `task` as `agent`.
fn save_in(sandbox: &Sandbox, agent: &str, task: &str, title: &str) -> TestResult {
    let body = body_of(title);
    let args = [
        "save",
        "--task",
        task,
        "--kind",
        "knowledge",
        "--",
        title,
        &body,
    ];
    said(sandbox, agent, 0, &args)?;
    Ok(())
}

/// Moves everything that was written in `task` `days` days into the past.
fn age_writing(sandbox: &Sandbox, task: &str, days: i64) -> TestResult {
    let raw = sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS memory_keep")?;
    let then = format!("strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{days} days')");
    raw.execute(
        &format!("UPDATE memory SET created_at = {then} WHERE task = ?1"),
        [task],
    )?;
    raw.execute(
        &format!("UPDATE task_note SET created_at = {then} WHERE task = ?1"),
        [task],
    )?;
    Ok(())
}

// the session before worked from the folder of one drawer and saved in a task of another, which it opened and never
// took: the brief of the folder tells it, with its state, the day and the note it was left with.
#[test]
fn work_saved_in_another_drawer_is_told_in_the_brief_of_the_folder() -> TestResult {
    let (sandbox, _) = ready()?;
    let leak = open_in(&sandbox, "ana", "app", "The window leaks")?;
    save_in(&sandbox, "ana", &leak, "The leak comes from the frame")?;
    said(
        &sandbox,
        "ana",
        0,
        &["note", &leak, "When back: check the patch held"],
    )?;
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&out, LAST),
        [format!(
            "  {leak} | open, held by nobody | {} | The window leaks | note: When back: check the patch held",
            day(&sandbox, 0)?
        )],
        "{out:?}"
    );
    let at = |text: &str| out.stdout.find(text).unwrap_or(usize::MAX);
    assert!(at(LAST) < at("kioku search"), "{out:?}");
    // the drawer has no work of its own, and the brief does not say that nothing is alive
    assert!(!out.stdout.contains("nothing alive"), "{out:?}");
    // another agent did not write there: its brief does not tell it
    let other = brief(&sandbox, "bo", &[])?;
    assert!(section(&other, LAST).is_empty(), "{other:?}");
    Ok(())
}

// a task of the drawer that was opened and never taken, with newer open tasks in front of it, has no row among the
// open ones: it comes here. What the brief already shows is not told twice.
#[test]
fn a_task_never_taken_comes_when_the_open_rows_hide_it_and_nothing_is_told_twice() -> TestResult {
    let (sandbox, _) = ready()?;
    let hidden = open(&sandbox, "ana", "Move the workshop")?;
    save_in(&sandbox, "ana", &hidden, "The new workshop is wired")?;
    let held = open(&sandbox, "ana", "Paint the gate")?;
    take(&sandbox, "ana", &held)?;
    save_in(&sandbox, "ana", &held, "The gate has its primer")?;
    let newer = [
        open(&sandbox, "ana", "Buy screws")?,
        open(&sandbox, "ana", "Call the plumber")?,
    ];
    save_in(&sandbox, "ana", &newer[1], "The plumber comes on Monday")?;
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(ids(&out, "active:"), std::slice::from_ref(&held), "{out:?}");
    assert_eq!(
        ids(&out, "open:"),
        [newer[1].clone(), newer[0].clone()],
        "{out:?}"
    );
    assert_eq!(
        section(&out, LAST),
        [format!(
            "  {hidden} | open, held by nobody | {} | Move the workshop",
            day(&sandbox, 0)?
        )],
        "{out:?}"
    );
    Ok(())
}

// three rows at most, the one written last first, with who holds each; what is closed, what was written more than
// seven days ago, an area, a task of the owner and the personal drawer are left out.
#[test]
fn the_newest_three_come_and_what_is_closed_old_or_not_work_is_left_out() -> TestResult {
    let (sandbox, _) = ready()?;
    let mut written = Vec::new();
    for title in [
        "Fix the roof",
        "Clean the well",
        "Trim the hedge",
        "Oil the lock",
    ] {
        let id = open_in(&sandbox, "ana", "app", title)?;
        save_in(&sandbox, "ana", &id, &format!("{title}: first look"))?;
        written.push(id);
    }
    age_writing(&sandbox, &written[1], 2)?;
    age_writing(&sandbox, &written[2], 1)?;
    take(&sandbox, "bo", &written[2])?;
    let closed = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    save_in(&sandbox, "ana", &closed, "The yard is swept")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &closed, "--abandoned", "--reason", "Not needed"],
    )?;
    let old = open_in(&sandbox, "ana", "app", "Count the bricks")?;
    save_in(&sandbox, "ana", &old, "There are many bricks")?;
    age_writing(&sandbox, &old, 8)?;
    let place = area(&sandbox, "app", "What is known of the garden", "garden")?;
    save_in(&sandbox, "ana", &place, "The garden faces north")?;
    let asked = for_owner(&sandbox, "ana", "app", "Choose the paint")?;
    save_in(&sandbox, "ana", &asked, "Two paints fit")?;
    let secret = open_in(&sandbox, "kai", "personal", "Review the will")?;
    save_in(&sandbox, "kai", &secret, "The will has two pages")?;
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&out, LAST),
        [
            format!(
                "  {} | open, held by nobody | {} | Oil the lock",
                written[3],
                day(&sandbox, 0)?
            ),
            format!(
                "  {} | open, held by nobody | {} | Fix the roof",
                written[0],
                day(&sandbox, 0)?
            ),
            format!(
                "  {} | active, held by bo | {} | Trim the hedge",
                written[2],
                day(&sandbox, 1)?
            ),
        ],
        "{out:?}"
    );
    let mine = brief(&sandbox, "kai", &[])?;
    assert!(!mine.stdout.contains("Review the will"), "{mine:?}");
    Ok(())
}

// the section keeps the width of a line with a long title and a long note, and the brief keeps its limits; in the
// folder of the drawer where the work lives the rows of work show it and the section does not come.
#[test]
fn a_long_row_is_cut_to_the_line_and_the_drawer_of_the_work_does_not_repeat_it() -> TestResult {
    let (sandbox, app) = ready()?;
    let long = open_in(&sandbox, "ana", "app", &"t".repeat(300))?;
    save_in(&sandbox, "ana", &long, "A long one")?;
    said(&sandbox, "ana", 0, &["note", &long, &"n".repeat(900)])?;
    let out = brief(&sandbox, "ana", &[])?;
    assert_eq!(ids(&out, LAST), std::slice::from_ref(&long), "{out:?}");
    assert_fits(&out, 62);
    let there = brief_in(&sandbox, "ana", &app, &[])?;
    assert_eq!(
        ids(&there, "open:"),
        std::slice::from_ref(&long),
        "{there:?}"
    );
    assert!(section(&there, LAST).is_empty(), "{there:?}");
    Ok(())
}

// the last thing the caller wrote is in a task that the rows of work do not show, and the drawer has older work of
// its own in course: the section comes before the rows of work, so that what is read first is what was left last.
// Once the caller writes in the work of the drawer, that work comes first again.
#[test]
fn what_was_written_last_outside_the_rows_comes_before_the_work_of_the_drawer() -> TestResult {
    let (sandbox, _) = ready()?;
    let old = open(&sandbox, "ana", "Sort the shelves")?;
    take(&sandbox, "ana", &old)?;
    save_in(&sandbox, "ana", &old, "The shelves have labels")?;
    age_writing(&sandbox, &old, 3)?;
    let leak = open_in(&sandbox, "ana", "app", "The window leaks")?;
    save_in(&sandbox, "ana", &leak, "The leak comes from the frame")?;
    let out = brief(&sandbox, "ana", &[])?;
    let at = |text: &str| out.stdout.find(text).unwrap_or(usize::MAX);
    assert_eq!(ids(&out, "active:"), std::slice::from_ref(&old), "{out:?}");
    assert_eq!(section(&out, LAST).len(), 1, "{out:?}");
    assert!(at(LAST) < at("active:"), "{out:?}");
    said(&sandbox, "ana", 0, &["note", &old, "The top shelf is done"])?;
    let out = brief(&sandbox, "ana", &[])?;
    let at = |text: &str| out.stdout.find(text).unwrap_or(usize::MAX);
    assert_eq!(section(&out, LAST).len(), 1, "{out:?}");
    assert!(at("active:") < at(LAST), "{out:?}");
    Ok(())
}
