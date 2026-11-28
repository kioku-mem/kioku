//! What the database refuses about areas and the tasks that wait for the owner: an area is never one of them, an
//! owner task is never made an area, an area is not given to the owner, and an area with a live owner task under it is
//! not closed, whoever writes.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide behind
//! another rule that happens to refuse the same statement.

#[path = "support/areas.rs"]
mod areas;
#[path = "support/house.rs"]
mod house;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use areas::{area, edit_to};
use owner::{owner_task, phrase};
use tasks::{TestResult, abandon, child, hand, ready, refused, scalar, state};

const OWNER_TASK: &str = "owner task";
const TAKEN: &str = "an area is not taken";
const NOT_CLOSED: &str = "an area with a live task that waits for the owner is not closed";

fn owner_child(conn: &rusqlite::Connection, id: &str, mother: &str) -> TestResult {
    conn.execute_batch(&format!(
        "INSERT INTO task (id, drawer, parent, title, why, created_by, for_owner, state, holder) VALUES ('{id}', 'home', '{mother}', 'Ask about {id}', 'Because it is needed', 'bo', 1, 'parked', 'pat');
         INSERT INTO task_note (task, author, text, parking) VALUES ('{id}', 'bo', 'waiting for the owner', 1)"
    ))?;
    Ok(())
}

// an area is not born as a task of the owner, whoever writes it, and nothing is written.
#[test]
fn an_area_is_not_born_an_owner_task() -> TestResult {
    let (_temp, conn) = ready()?;
    for by in ["ana", "pat"] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task (id, drawer, title, why, created_by, area, name, for_owner, state, holder) VALUES ('home-aaaa', 'home', 'Billing', 'x', '{by}', 1, 'Bill', 1, 'parked', 'pat')"
            ),
            "an area is not an owner task",
        );
    }
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task")?, "0");
    Ok(())
}

// an edit that makes an area of a task of the owner is refused for the owner task, with the phrase of the owner and
// without it, for an agent and for the owner, and it leaves the task as it was.
#[test]
fn an_owner_task_is_not_made_an_area() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "ana")?;
    let edits = scalar(&conn, "SELECT count(*) FROM task_edit")?;
    for by in ["ana", "pat"] {
        refused(
            &conn,
            &edit_to("home-oaaa", by, "A department", "'Rent'", 1),
            OWNER_TASK,
        );
    }
    phrase(&conn, "home-oaaa", "ana", "Make it so")?;
    refused(
        &conn,
        &edit_to("home-oaaa", "ana", "A department", "'Rent'", 1),
        OWNER_TASK,
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_edit")?, edits);
    assert_eq!(
        scalar(
            &conn,
            "SELECT area || for_owner FROM task WHERE id = 'home-oaaa'"
        )?,
        "01"
    );
    Ok(())
}

// an area is not handed over to the owner, with the phrase of the owner and without it.
#[test]
fn an_area_is_not_given_to_the_owner() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&area("home-aaaa", "Billing", "Bill", "ana"))?;
    refused(&conn, &hand("home-aaaa", "ana", "pat", "Give it"), TAKEN);
    phrase(&conn, "home-aaaa", "ana", "Take it")?;
    refused(&conn, &hand("home-aaaa", "ana", "pat", "Give it"), TAKEN);
    assert_eq!(
        scalar(
            &conn,
            "SELECT area || for_owner FROM task WHERE id = 'home-aaaa'"
        )?,
        "10"
    );
    Ok(())
}

// an area with a live task of the owner under it, at any level, is not closed by anybody; when the owner task is
// closed, the area closes.
#[test]
fn an_area_with_a_live_owner_task_under_it_is_not_closed() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&area("home-aaaa", "Billing", "Bill", "ana"))?;
    conn.execute_batch(&child("home-bbbb", "home-aaaa", "Pay the bills", "ana"))?;
    owner_child(&conn, "home-oaaa", "home-bbbb")?;
    for by in ["ana", "pat"] {
        refused(
            &conn,
            &abandon("home-aaaa", by, "No more bills"),
            NOT_CLOSED,
        );
    }
    refused(
        &conn,
        &abandon("home-aaaa", "ana", "No more bills"),
        "home-oaaa",
    );
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    assert_eq!(state(&conn, "home-oaaa")?, "parked pat");
    // the owner closes the task that waits for him, and then the area is no longer held by it
    conn.execute_batch(&abandon("home-oaaa", "pat", "Not needed"))?;
    conn.execute_batch(&abandon("home-bbbb", "ana", "Paid"))?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "No more bills"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "closed ana");
    Ok(())
}
