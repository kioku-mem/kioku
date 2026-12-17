//! What the database refuses and does by itself for the rows of a dispute and for the phrase of the owner: a dispute
//! links two current memories to one task of the owner, once for the task and once for the pair, in any order, and
//! neither a dispute nor a phrase is changed or deleted afterwards.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use owner::{decide, owner_task};
use tasks::{TestResult, ready, refused, scalar, task};

fn dispute(task: &str, first: &str, second: &str) -> String {
    format!("INSERT INTO dispute (task, memory_a, memory_b) VALUES ('{task}', {first}, {second})")
}

fn memory(
    conn: &rusqlite::Connection,
    owner: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    conn.execute_batch(&format!(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'knowledge', '{title}', 'Body of {title}', '{owner}')"
    ))?;
    scalar(conn, "SELECT max(id) FROM memory")
}

// a dispute is a row for a task of the owner and two memories that are current and are not the same; a second row for
// the task, or for the pair in any order, is refused with the number of the task that has it.
#[test]
fn a_dispute_links_two_current_memories_to_one_task_of_the_owner() -> TestResult {
    let (_temp, conn) = ready()?;
    let a = memory(&conn, "ana", "Left claim")?;
    let b = memory(&conn, "bo", "Right claim")?;
    let c = memory(&conn, "bo", "Third claim")?;
    let d = memory(&conn, "ana", "Fourth claim")?;
    let newer = memory(&conn, "ana", "Fourth claim now")?;
    conn.execute_batch(&format!(
        "INSERT INTO supersession (old, new, agent, reason) VALUES ({d}, {newer}, 'ana', 'Repainted')"
    ))?;
    conn.execute_batch(&task("home-aaaa", "An ordinary one", "ana"))?;
    owner_task(&conn, "home-oaaa", "bo")?;
    owner_task(&conn, "home-oaab", "bo")?;
    refused(&conn, &dispute("home-aaaa", &a, &b), "owner task");
    refused(&conn, &dispute("home-oaaa", &a, &d), "current");
    refused(&conn, &dispute("home-oaaa", &a, "99999"), "current");
    refused(&conn, &dispute("home-oaaa", &a, &a), "itself");
    conn.execute_batch(&dispute("home-oaaa", &a, &b))?;
    refused(
        &conn,
        &dispute("home-oaaa", &a, &c),
        "this dispute is already open or answered in home-oaaa",
    );
    refused(
        &conn,
        &dispute("home-oaab", &b, &a),
        "this dispute is already open or answered in home-oaaa",
    );
    conn.execute_batch(&dispute("home-oaab", &a, &c))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM dispute")?, "2");
    Ok(())
}

// a dispute cannot be changed or deleted, and the memories it names keep their state.
#[test]
fn a_dispute_is_kept_as_it_was_written() -> TestResult {
    let (_temp, conn) = ready()?;
    let a = memory(&conn, "ana", "Left claim")?;
    let b = memory(&conn, "bo", "Right claim")?;
    let c = memory(&conn, "bo", "Third claim")?;
    owner_task(&conn, "home-oaaa", "bo")?;
    conn.execute_batch(&dispute("home-oaaa", &a, &b))?;
    refused(
        &conn,
        &format!("UPDATE dispute SET memory_b = {c} WHERE task = 'home-oaaa'"),
        "a dispute cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM dispute WHERE task = 'home-oaaa'",
        "a dispute cannot be deleted",
    );
    assert_eq!(
        scalar(
            &conn,
            &format!("SELECT group_concat(state, ',') FROM memory WHERE id IN ({a}, {b})")
        )?,
        "current,current"
    );
    Ok(())
}

// the phrase of the owner is a decision of the task written by the one who gives it, it is the newest memory of the
// house when it is linked, and it is only closed afterwards, once, and never deleted.
#[test]
fn a_phrase_is_a_decision_of_the_task_that_is_the_newest_memory() -> TestResult {
    let (_temp, conn) = ready()?;
    owner_task(&conn, "home-oaaa", "bo")?;
    owner_task(&conn, "home-oaab", "bo")?;
    let link = |agent: &str, task: &str, memory: &str| {
        format!(
            "INSERT INTO owner_phrase (task, agent, memory) VALUES ('{task}', '{agent}', {memory})"
        )
    };
    conn.execute_batch(
        "INSERT INTO memory (drawer, task, kind, title, body, owner) VALUES ('home', 'home-oaaa', 'lesson', 'A lesson', 'Not a decision', 'bo')",
    )?;
    let lesson = scalar(&conn, "SELECT max(id) FROM memory")?;
    let said = "a phrase is a decision of the task, written by the agent that gives it";
    refused(&conn, &link("bo", "home-oaaa", &lesson), said);
    let other = decide(&conn, "home-oaab", "bo", "For the other task")?;
    refused(&conn, &link("bo", "home-oaaa", &other), said);
    let ana = decide(&conn, "home-oaaa", "ana", "Said by ana")?;
    refused(&conn, &link("bo", "home-oaaa", &ana), said);
    refused(
        &conn,
        &link("bo", "home-oaaa", "99999"),
        "a phrase is the newest memory of the house",
    );
    let older = decide(&conn, "home-oaaa", "bo", "Said before")?;
    decide(&conn, "home-oaaa", "bo", "Said after")?;
    refused(
        &conn,
        &link("bo", "home-oaaa", &older),
        "a phrase is the newest memory of the house",
    );
    let newest = decide(&conn, "home-oaaa", "bo", "Said now")?;
    conn.execute_batch(&link("bo", "home-oaaa", &newest))?;
    refused(
        &conn,
        &format!("UPDATE owner_phrase SET agent = 'ana' WHERE memory = {newest}"),
        "a phrase is only closed, once",
    );
    refused(
        &conn,
        &format!("UPDATE owner_phrase SET closed = 0 WHERE memory = {newest}"),
        "a phrase is only closed, once",
    );
    conn.execute_batch(&format!(
        "UPDATE owner_phrase SET closed = 1 WHERE memory = {newest}"
    ))?;
    refused(
        &conn,
        &format!("UPDATE owner_phrase SET closed = 0 WHERE memory = {newest}"),
        "a phrase is only closed, once",
    );
    refused(
        &conn,
        &format!("DELETE FROM owner_phrase WHERE memory = {newest}"),
        "a phrase cannot be deleted",
    );
    Ok(())
}
