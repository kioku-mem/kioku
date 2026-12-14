//! Writing in an open task that nobody holds: `kioku save --task` and `kioku note` answer, besides, with the order
//! that takes it. Such a task is in progress for nobody, so the brief of the next session has no row that says so.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{area, for_owner};
use harness::{Out, Sandbox, TestResult};
use tasks::{open, ready, said, state, take};

fn hint(id: &str) -> String {
    format!("nobody holds {id} | when you work on it: kioku take {id}")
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

fn save(
    sandbox: &Sandbox,
    agent: &str,
    task: &str,
    title: &str,
) -> Result<Out, Box<dyn std::error::Error>> {
    let body = body_of(title);
    said(
        sandbox,
        agent,
        0,
        &[
            "save",
            "--task",
            task,
            "--kind",
            "knowledge",
            "--",
            title,
            &body,
        ],
    )
}

fn lines(out: &Out) -> Vec<&str> {
    out.stdout.lines().collect()
}

// a memory or a note in an open task that nobody holds says so, with the order that takes it; the task stays as it
// was, because writing is not taking.
#[test]
fn saving_or_noting_in_a_task_nobody_holds_tells_how_to_take_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Move the workshop")?;
    let saved = save(&sandbox, "ana", &id, "The new workshop is wired")?;
    assert_eq!(
        lines(&saved),
        [
            format!("saved #1 | drawer home | task {id} | kind knowledge"),
            "names: none of its words is a thing of home".to_owned(),
            hint(&id)
        ],
        "{saved:?}"
    );
    let noted = said(&sandbox, "ana", 0, &["note", &id, "The lights are next"])?;
    assert_eq!(
        lines(&noted),
        [format!("noted {id}"), hint(&id)],
        "{noted:?}"
    );
    assert_eq!(state(&sandbox, &id)?, "open -");
    Ok(())
}

// a task that somebody holds, an area, a task that waits for the owner and a loose memory have no such line.
#[test]
fn what_is_held_or_is_not_work_has_no_line_about_taking() -> TestResult {
    let (sandbox, _) = ready()?;
    let mine = open(&sandbox, "ana", "Paint the gate")?;
    take(&sandbox, "ana", &mine)?;
    let theirs = open(&sandbox, "bo", "Tile the hall")?;
    take(&sandbox, "bo", &theirs)?;
    let place = area(&sandbox, "home", "What is known of the garden", "garden")?;
    let asked = for_owner(&sandbox, "ana", "home", "Sign the lease")?;
    for (task, title) in [
        (&mine, "The gate has its primer"),
        (&theirs, "The tiles come on Monday"),
        (&place, "The garden faces north"),
        (&asked, "The lease has two pages"),
    ] {
        let saved = save(&sandbox, "ana", task, title)?;
        assert!(!saved.stdout.contains("nobody holds"), "{task}: {saved:?}");
        let noted = said(&sandbox, "ana", 0, &["note", task, "One more word"])?;
        assert!(!noted.stdout.contains("nobody holds"), "{task}: {noted:?}");
    }
    let loose = said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--kind",
            "knowledge",
            "--",
            "A loose one",
            "With its text",
        ],
    )?;
    assert!(!loose.stdout.contains("nobody holds"), "{loose:?}");
    Ok(())
}
