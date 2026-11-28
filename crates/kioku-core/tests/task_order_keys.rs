//! The event that says an order was taken away is the only key to delete that order, and each part of that key is
//! checked on its own: that it is the newest event, that it says an order was dropped, that it is of this task and
//! that it is about this earlier task.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/moves.rs"]
mod moves;
#[path = "support/tasks.rs"]
mod tasks;

use moves::{after, unorder};
use tasks::{TestResult, ready, refused, scalar, task};

const ONLY_WITH_A_REASON: &str = "kioku edit --drop-after";

fn three_tasks(conn: &rusqlite::Connection) -> TestResult {
    for (id, title) in [
        ("home-aaaa", "Mow the meadow"),
        ("home-bbbb", "Rake the straw"),
        ("home-cccc", "Turn the stalks"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    Ok(())
}

// the newest event has to say that an order was dropped: an order that was just put is not deleted.
#[test]
fn an_order_just_put_is_not_deleted() -> TestResult {
    let (_temp, conn) = ready()?;
    three_tasks(&conn)?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    refused(
        &conn,
        "DELETE FROM task_after WHERE task = 'home-bbbb'",
        ONLY_WITH_A_REASON,
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "1");
    Ok(())
}

// the event of another task is no key, even when it is about the same earlier task.
#[test]
fn the_drop_of_another_task_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    three_tasks(&conn)?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch(&after("home-cccc", "home-aaaa", "ana"))?;
    conn.execute_batch(&unorder("home-cccc", "home-aaaa", "ana", "Not needed"))?;
    refused(
        &conn,
        "DELETE FROM task_after WHERE task = 'home-bbbb'",
        ONLY_WITH_A_REASON,
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "1");
    Ok(())
}

// the event about another earlier task is no key, even when it is of the same task.
#[test]
fn the_drop_of_another_earlier_task_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    three_tasks(&conn)?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch(&after("home-bbbb", "home-cccc", "ana"))?;
    conn.execute_batch(&unorder("home-bbbb", "home-cccc", "ana", "Not needed"))?;
    refused(
        &conn,
        "DELETE FROM task_after WHERE task = 'home-bbbb'",
        ONLY_WITH_A_REASON,
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "1");
    Ok(())
}
