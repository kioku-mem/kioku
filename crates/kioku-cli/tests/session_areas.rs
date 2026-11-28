//! The areas and the rung of a session. Nobody holds an area, so a session never goes to one: making an area of the
//! task that is the rung takes the rung away and the answer says so, and what touches an area does not note it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use sessions::{rung, said_in};
use tasks::{open, ready};

// the edit that makes an area of the rung of the session takes the rung away and says it; a rung that is another task
// stays, and so does the rung of another session that never went there.
#[test]
fn making_an_area_of_the_rung_takes_the_rung_away() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Order the workshop")?;
    let other = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &work])?;
    said_in(&sandbox, "ana", "s2", 0, &["take", &other])?;
    assert_eq!(rung(&sandbox, "s1")?, work);
    let made = [
        "edit",
        &work,
        "--area",
        "--name",
        "Workshop",
        "--reason",
        "A department",
    ];
    let out = said_in(&sandbox, "ana", "s1", 0, &made)?;
    assert!(
        out.stdout
            .lines()
            .any(|line| line == format!("rung none | {work} is an area now")),
        "{out:?}"
    );
    assert_eq!(rung(&sandbox, "s1")?, "none");
    assert_eq!(rung(&sandbox, "s2")?, other);
    Ok(())
}

// a rung that is another task stays when an area is made, and what touches an area afterwards does not note it.
#[test]
fn an_area_is_never_noted_as_a_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Order the workshop")?;
    let mine = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &mine])?;
    let made = [
        "edit",
        &work,
        "--area",
        "--name",
        "Workshop",
        "--reason",
        "A department",
    ];
    let out = said_in(&sandbox, "ana", "s1", 0, &made)?;
    assert!(!out.stdout.contains("rung none"), "{out:?}");
    assert_eq!(rung(&sandbox, "s1")?, mine);
    said_in(&sandbox, "ana", "s1", 0, &["note", &work, "Still a topic"])?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["edit", &work, "--name", "Shop", "--reason", "Shorter"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, mine);
    // with no take at all, touching the area leaves no rung either
    said_in(
        &sandbox,
        "ana",
        "s3",
        0,
        &["note", &work, "From another session"],
    )?;
    assert_eq!(rung(&sandbox, "s3")?, "none");
    Ok(())
}
