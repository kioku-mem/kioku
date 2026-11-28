//! What a session does with the commands that came from the other pieces. Moving a task notes it as the rung, like a
//! take; an idea is never a rung and does not take the place of the work of a session; handing a task over lets go of
//! the rung of the session that pointed at it; and stuck, pin and idle take a session like the rest: they work with a
//! session that is not a name, write nothing about it, and do not note a rung.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use sessions::{folder, go, names, rung, said_in};
use tasks::{open, ready, said, state};

fn idea_in(
    sandbox: &harness::Sandbox,
    session: &str,
    text: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said_in(sandbox, "ana", session, 0, &["open", "--idea", text])?;
    Ok(tasks::opened_id(&out))
}

// moving a task with a session notes the moved task as the rung and fixes it, like a take; a move that is refused,
// a move with no session and a move with a session that is not a name leave the notes as they were.
#[test]
fn moving_a_task_notes_it_as_the_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, c) = (
        open(&sandbox, "ana", "Orchard")?,
        open(&sandbox, "ana", "Barn")?,
        open(&sandbox, "ana", "Prune trees")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    let refused = said_in(
        &sandbox,
        "ana",
        "s1",
        1,
        &["move", &c, "--to", &c, "--reason", "Itself"],
    )?;
    assert!(!refused.stderr.is_empty(), "{refused:?}");
    assert_eq!(rung(&sandbox, "s1")?, a);
    let moved = said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["move", &c, "--to", &b, "--reason", "The barn owns it"],
    )?;
    assert!(moved.stdout.starts_with(&format!("moved {c}")), "{moved:?}");
    assert_eq!(rung(&sandbox, "s1")?, c);
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["note", &a, "back at the orchard"],
    )?;
    assert_eq!(
        rung(&sandbox, "s1")?,
        c,
        "a note does not move a fixed rung"
    );
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["move", &c, "--to", &a, "--reason", "Back"],
    )?;
    assert_eq!(rung(&sandbox, "s1")?, c, "a move moves a fixed rung");
    let before = names(&folder(&sandbox));
    let plain = go(
        &sandbox,
        Some("ana"),
        None,
        &["move", &c, "--to", &b, "--reason", "No session"],
    )?;
    assert_eq!(plain.code, 0, "{plain:?}");
    let bad = go(
        &sandbox,
        Some("ana"),
        Some("a b"),
        &["move", &c, "--to", &a, "--reason", "Bad session"],
    )?;
    assert_eq!(bad.code, 0, "{bad:?}");
    assert_eq!(names(&folder(&sandbox)), before);
    assert_eq!(rung(&sandbox, "s1")?, c);
    Ok(())
}

// an idea is never a rung: opening it, taking it, noting it or saving in it leaves the rung where it was, and a
// session that had none still has none and has no file.
#[test]
fn an_idea_is_never_the_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    let id = idea_in(&sandbox, "s1", "A quieter fan")?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    let taken = said_in(&sandbox, "ana", "s1", 0, &["take", &id])?;
    assert!(
        taken.stdout.starts_with(&format!("taken {id}")),
        "{taken:?}"
    );
    assert_eq!(rung(&sandbox, "s1")?, a);
    said_in(&sandbox, "ana", "s1", 0, &["note", &id, "a word"])?;
    said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["save", "--task", &id, "--kind", "lesson", "Fan", "Quiet"],
    )?;
    said_in(&sandbox, "ana", "s1", 0, &["park", &id, "--note", "Later"])?;
    assert_eq!(rung(&sandbox, "s1")?, a);
    let other = idea_in(&sandbox, "s2", "A louder fan")?;
    said_in(&sandbox, "ana", "s2", 0, &["note", &other, "a word"])?;
    said_in(&sandbox, "ana", "s2", 0, &["take", &other])?;
    assert_eq!(rung(&sandbox, "s2")?, "none");
    assert!(!names(&folder(&sandbox)).contains(&"s2.json".to_owned()));
    Ok(())
}

// an idea in progress is not parked by the task that a session takes next, and does not park the task of its
// session; another session of the agent takes it over only with --relay, like any task.
#[test]
fn an_idea_in_progress_stays_while_a_session_goes_on_with_its_work() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
    );
    let id = idea_in(&sandbox, "s1", "A quieter fan")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    let taken = said_in(&sandbox, "ana", "s1", 0, &["take", &id])?;
    assert!(!taken.stdout.contains("parked"), "{taken:?}");
    assert_eq!(state(&sandbox, &a)?, "active ana");
    assert_eq!(state(&sandbox, &id)?, "active ana");
    let next = said_in(&sandbox, "ana", "s1", 0, &["take", &b])?;
    assert!(
        next.stdout.contains(&format!("parked {a}: took {b}")),
        "{next:?}"
    );
    assert!(!next.stdout.contains(&format!("parked {id}")), "{next:?}");
    assert_eq!(state(&sandbox, &id)?, "active ana");
    let stopped = said_in(&sandbox, "ana", "s2", 1, &["take", &id])?;
    assert!(stopped.stderr.contains("another session"), "{stopped:?}");
    let relayed = said_in(&sandbox, "ana", "s2", 0, &["take", &id, "--relay"])?;
    assert!(
        relayed.stdout.starts_with(&format!("relayed {id}")),
        "{relayed:?}"
    );
    // taking an idea parks nothing, not even with no session
    let plain = go(&sandbox, Some("ana"), None, &["take", &id])?;
    assert_eq!(plain.code, 0, "{plain:?}");
    assert!(!plain.stdout.contains("parked"), "{plain:?}");
    Ok(())
}

// handing a task over lets go of the rung of the session that handed it; the rung of another session is left as it
// was, and handing a task that is not the rung, or handing it with no session, changes nothing in the notes.
#[test]
fn handing_a_task_over_lets_go_of_the_rung_that_pointed_at_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let (a, b, c) = (
        open(&sandbox, "ana", "Mend the gate")?,
        open(&sandbox, "ana", "Paint the shed")?,
        open(&sandbox, "ana", "Dig the well")?,
    );
    said_in(&sandbox, "ana", "s1", 0, &["take", &a])?;
    said_in(
        &sandbox,
        "ana",
        "s2",
        0,
        &["note", &a, "from the other session"],
    )?;
    let handed = said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["edit", &a, "--for", "bo", "--reason", "Bo knows gates"],
    )?;
    assert!(
        handed
            .stdout
            .contains(&format!("rung none | {a} went to bo")),
        "{handed:?}"
    );
    assert_eq!(rung(&sandbox, "s1")?, "none");
    assert_eq!(rung(&sandbox, "s2")?, a);
    said_in(&sandbox, "ana", "s1", 0, &["take", &b])?;
    let kept = said_in(
        &sandbox,
        "ana",
        "s1",
        0,
        &["edit", &c, "--for", "bo", "--reason", "Bo digs"],
    )?;
    assert!(!kept.stdout.contains("rung"), "{kept:?}");
    assert_eq!(rung(&sandbox, "s1")?, b);
    let before = names(&folder(&sandbox));
    let plain = go(
        &sandbox,
        Some("ana"),
        None,
        &["edit", &b, "--for", "bo", "--reason", "No session"],
    )?;
    assert_eq!(plain.code, 0, "{plain:?}");
    assert!(!plain.stdout.contains("rung"), "{plain:?}");
    assert_eq!(names(&folder(&sandbox)), before);
    assert_eq!(rung(&sandbox, "s1")?, b);
    // the task is not the caller's any more
    assert_eq!(state(&sandbox, &a)?, "parked bo");
    Ok(())
}

// stuck, pin and idle work with a session that is not a name, like the commands that write do, and none of them
// notes a rung or makes the folder of the sessions.
#[test]
fn stuck_pin_and_idle_take_a_bad_session_like_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = open(&sandbox, "ana", "Mend the gate")?;
    let saved = said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "Hinges", "Oil them"],
    )?;
    let number = saved
        .stdout
        .split(|c: char| !c.is_ascii_digit())
        .find(|piece| !piece.is_empty())
        .unwrap_or("1")
        .to_owned();
    for (n, session) in ["a b", "", "s1"].into_iter().enumerate() {
        let paper = format!("docs/gate-{n}.md");
        let stuck = go(
            &sandbox,
            Some("ana"),
            Some(session),
            &["stuck", &a, "--missing", "A ladder"],
        )?;
        assert_eq!(stuck.code, 0, "{session:?}: {stuck:?}");
        let cleared = go(
            &sandbox,
            Some("ana"),
            Some(session),
            &["stuck", &a, "--clear"],
        )?;
        assert_eq!(cleared.code, 0, "{session:?}: {cleared:?}");
        let pinned = go(
            &sandbox,
            Some("ana"),
            Some(session),
            &["pin", &number, &paper],
        )?;
        assert_eq!(pinned.code, 0, "{session:?}: {pinned:?}");
        let idle = go(&sandbox, Some("ana"), Some(session), &["idle", "--no-mark"])?;
        assert_eq!(idle.code, 0, "{session:?}: {idle:?}");
        assert!(
            names(&folder(&sandbox)).is_empty(),
            "{session:?} wrote in the notes"
        );
    }
    Ok(())
}
