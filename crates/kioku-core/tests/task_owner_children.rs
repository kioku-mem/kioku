//! A task of the owner does not change mother as the effect of closing its mother: passing the children of a task on
//! with `children_to` moves every live child, and for a child that waits for the owner that is a move that needs his
//! phrase. The database refuses it for an agent and lets the owner do it.

#[path = "support/house.rs"]
mod house;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, child, ready, refused, scalar, task};

const PASS_ON: &str = "a task that waits for the owner is not passed on with children_to";

fn close_passing(mother: &str, agent: &str, to: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, result, reason, children_to) VALUES ('{mother}', '{agent}', 'close', 'abandoned', 'By hand', '{to}')"
    )
}

fn parent_of(conn: &rusqlite::Connection, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    scalar(
        conn,
        &format!("SELECT coalesce(parent, '-') FROM task WHERE id = '{id}'"),
    )
}

fn owner_child(conn: &rusqlite::Connection, id: &str, mother: &str) -> TestResult {
    conn.execute_batch(&format!(
        "INSERT INTO task (id, drawer, parent, title, why, created_by, for_owner, state, holder) VALUES ('{id}', 'home', '{mother}', 'Ask about {id}', 'Because it is needed', 'bo', 1, 'parked', 'pat');
         INSERT INTO task_note (task, author, text, parking) VALUES ('{id}', 'bo', 'waiting for the owner', 1)"
    ))?;
    Ok(())
}

// the owner child of a mother is not passed on by an agent, whatever the closing says; the refusal leaves nothing
// written, and the owner passes it on himself.
#[test]
fn a_child_that_waits_for_the_owner_is_not_passed_on_by_an_agent() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "A mother", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Another mother", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-aaaa", "A plain child", "ana"))?;
    owner_child(&conn, "home-oaaa", "home-aaaa")?;
    refused(
        &conn,
        &close_passing("home-aaaa", "ana", "home-bbbb"),
        PASS_ON,
    );
    refused(
        &conn,
        &close_passing("home-aaaa", "bo", "home-bbbb"),
        "home-oaaa",
    );
    assert_eq!(parent_of(&conn, "home-oaaa")?, "home-aaaa");
    assert_eq!(parent_of(&conn, "home-cccc")?, "home-aaaa");
    assert_eq!(
        scalar(&conn, "SELECT state FROM task WHERE id = 'home-aaaa'")?,
        "open"
    );
    // the owner passes the children on, the owner child among them
    conn.execute_batch(&close_passing("home-aaaa", "pat", "home-bbbb"))?;
    assert_eq!(parent_of(&conn, "home-oaaa")?, "home-bbbb");
    assert_eq!(parent_of(&conn, "home-cccc")?, "home-bbbb");
    Ok(())
}

// only a live child that waits for the owner stops the passing on: ordinary children, and an owner child that is
// already closed, go with the agent.
#[test]
fn other_children_are_passed_on_by_an_agent() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "A mother", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Another mother", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-aaaa", "A plain child", "ana"))?;
    owner_child(&conn, "home-oaaa", "home-aaaa")?;
    conn.execute_batch(
        "INSERT INTO task_step (task, agent, action, result, reason) VALUES ('home-oaaa', 'pat', 'close', 'abandoned', 'Not needed')",
    )?;
    conn.execute_batch(&close_passing("home-aaaa", "ana", "home-bbbb"))?;
    assert_eq!(parent_of(&conn, "home-cccc")?, "home-bbbb");
    assert_eq!(parent_of(&conn, "home-oaaa")?, "home-aaaa");
    Ok(())
}
