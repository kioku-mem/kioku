//! The rules that guard an update of a task keep the order in which they answer when one update breaks several of them
//! at once: the migration of the moves recreates the rule of the state, and the rules created after it come back after
//! it, so the message that comes out is the one of the rule created last, as before the migration.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, ready, refused, scalar, task};

const STATE: &str = "a task changes state only through its steps or a handing over";

// an update that changes the state and the done-when answers with the rule of the done-when, which is newer.
#[test]
fn the_done_when_answers_before_the_state() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET state = 'closed', done_when = 'It rains no more' WHERE id = 'home-aaaa'",
        "a task changes its done-when only through kioku edit",
    );
    Ok(())
}

// an update that changes the state and the memory the task comes from answers with the rule of the memory.
#[test]
fn the_memory_answers_before_the_state() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET state = 'closed', decision = 1 WHERE id = 'home-aaaa'",
        "a task changes the memory it comes from only through kioku edit",
    );
    Ok(())
}

// an update that changes the state and the stuck mark answers with the rule of the mark, the newest of all.
#[test]
fn the_stuck_mark_answers_before_the_state() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET state = 'closed', stuck = 'A ladder' WHERE id = 'home-aaaa'",
        "a task is marked stuck or cleared only through kioku stuck",
    );
    Ok(())
}

// an update that changes the state and the idea mark answers with the rule of the mark.
#[test]
fn the_idea_mark_answers_before_the_state() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET state = 'closed', idea = 1 WHERE id = 'home-aaaa'",
        "the idea mark of a task cannot change",
    );
    Ok(())
}

// the state alone is still refused by its own rule, so the three above are not the rule of the state in disguise.
#[test]
fn the_state_alone_is_still_refused_by_its_own_rule() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET state = 'closed' WHERE id = 'home-aaaa'",
        STATE,
    );
    assert_eq!(
        scalar(&conn, "SELECT state FROM task WHERE id = 'home-aaaa'")?,
        "open"
    );
    Ok(())
}
