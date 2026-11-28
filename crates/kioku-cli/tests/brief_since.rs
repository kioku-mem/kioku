//! `kioku brief`: the day an active task last moved. A note and a memory hung from it move it; a question about
//! whether it still lives does not; parked and open lines carry no day.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/quiet.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{brief, day, section};
use harness::TestResult;
use quiet::{asked, old_held_task};
use tasks::{ready, said};

// the day is the one of the last event of the task that is not a question, of its newest note or of the newest memory
// hung from it.
#[test]
fn the_day_is_the_last_move_and_a_question_does_not_move_the_task() -> TestResult {
    let (sandbox, _) = ready()?;
    old_held_task(&sandbox, "home-aaaa", "Dig the well", "ana", 30)?;
    old_held_task(&sandbox, "home-bbbb", "Paint the barn", "bo", 31)?;
    old_held_task(&sandbox, "home-cccc", "Fell the oak", "kai", 40)?;
    let before = brief(&sandbox, "ana", &[])?;
    let rows = section(&before, "active:");
    assert!(
        rows.contains(
            &format!(
                "  home-aaaa | since {} | Dig the well | held by you",
                day(&sandbox, 30)?
            )
            .as_str()
        ),
        "{before:?}"
    );
    // asking about the quiet tasks writes a question for each, and the day does not change
    said(&sandbox, "bo", 0, &["idle"])?;
    assert_eq!(asked(&sandbox)?, 3);
    let asked_out = brief(&sandbox, "ana", &[])?;
    assert_eq!(section(&asked_out, "active:"), rows);
    // a note moves the task to today
    said(
        &sandbox,
        "ana",
        0,
        &["note", "home-aaaa", "Laid the footing"],
    )?;
    // a memory hung from the task moves it too
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            "home-bbbb",
            "--kind",
            "lesson",
            "--",
            "Footing depth",
            "Forty centimetres",
        ],
    )?;
    let today = day(&sandbox, 0)?;
    let after = brief(&sandbox, "ana", &[])?;
    assert_eq!(
        section(&after, "active:"),
        [
            format!("  home-bbbb | since {today} | Paint the barn | held by bo"),
            format!("  home-aaaa | since {today} | Dig the well | held by you"),
            format!(
                "  home-cccc | since {} | Fell the oak | held by kai",
                day(&sandbox, 40)?
            ),
        ]
    );
    Ok(())
}
