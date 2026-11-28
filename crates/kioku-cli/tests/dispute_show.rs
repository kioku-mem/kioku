//! What `kioku show` says about a dispute: both memories and the task they live in tell that the owner decides while
//! the question is open and tell his answer once he closed it, and the same pair is not asked again after that.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use owner::{refuse, save_in};
use tasks::{open, ready, said};

#[test]
fn show_tells_the_question_and_then_the_answer() -> TestResult {
    let (sandbox, _app) = ready()?;
    let work = open(&sandbox, "ana", "Plan the reminders")?;
    let first = save_in(&sandbox, "ana", &work, "knowledge", "Notice a day ahead")?;
    let second = save_in(&sandbox, "bo", &work, "knowledge", "Nudge shortly")?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &["dispute", &second, "--against", &first],
    )?;
    let id = out
        .stdout
        .split("| task ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned();
    let question =
        format!("in dispute: {id} | resolve #{second} against #{first} | the owner decides");
    for (agent, args) in [
        ("ana", vec!["show", &work]),
        ("ana", vec!["show", &first]),
        ("bo", vec!["show", &second]),
    ] {
        let shown = said(&sandbox, agent, 0, &args)?;
        assert!(
            shown.stdout.lines().any(|line| line == question),
            "{args:?}: {shown:?}"
        );
    }
    let card = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        card.stdout
            .starts_with(&format!("{id} | resolve #{second} against #{first}\n")),
        "{card:?}"
    );
    assert!(
        card.stdout.lines().any(|line| line == "for owner: pat"),
        "{card:?}"
    );
    // the owner answers, and the answer is what show says; the pair is not asked again
    said(
        &sandbox,
        "pat",
        0,
        &[
            "close",
            &id,
            "--done",
            "--reason",
            "Use a day before",
            "--ok",
            "A day before is right",
        ],
    )?;
    let answer = format!("resolved in {id}: Use a day before");
    for (agent, args) in [
        ("ana", vec!["show", &first]),
        ("bo", vec!["show", &second]),
        ("ana", vec!["show", &work]),
    ] {
        let shown = said(&sandbox, agent, 0, &args)?;
        assert!(
            shown.stdout.lines().any(|line| line == answer),
            "{args:?}: {shown:?}"
        );
        assert!(!shown.stdout.contains("in dispute:"), "{args:?}: {shown:?}");
    }
    refuse(
        &sandbox,
        "ana",
        1,
        &["dispute", &first, "--against", &second],
        &["Use a day before", &format!("kioku note {id}")],
    )?;
    refuse(
        &sandbox,
        "bo",
        1,
        &["dispute", &second, "--against", &first],
        &["Use a day before"],
    )?;
    Ok(())
}
